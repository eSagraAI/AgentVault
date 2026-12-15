//! Zero-knowledge vault synchronization against an AgentVault relay.
//!
//! Only the encrypted `.avault` envelope leaves the machine. When the remote
//! revision differs from the local one, both payloads are decrypted in memory
//! with the unlocked session key, merged item-by-item (newest timestamp wins,
//! including trash and permanent-deletion tombstones), re-encrypted, and
//! pushed with optimistic concurrency (`If-Match` on the remote ETag).

use av_sync::SyncClient;
use sha2::{Digest, Sha256};

use crate::vault::VaultSession;

pub use av_sync::{
    DEFAULT_RELAY_URL, DownloadedBlob, MAX_BLOB_BYTES, SYNC_CONFIG_FILE,
    SYNC_CONFIG_SCHEMA_VERSION, SYNC_TOKEN_ENV, SyncConfig, SyncError, VaultMeta, load_sync_config,
    save_sync_config, sync_config_path,
};

/// Result of one local synchronization run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReport {
    /// Whether a new encrypted revision was uploaded.
    pub pushed: bool,
    /// Whether a remote encrypted revision was downloaded and merged.
    pub pulled: bool,
    /// Number of active item changes merged from the remote side.
    pub merged_items: usize,
    /// Revision number of the remote blob after the run.
    pub remote_version: u64,
    /// ETag of the remote blob after the run.
    pub etag: String,
}

/// Synchronizes an unlocked vault with the configured relay.
///
/// The local session is saved first. If the remote changed, its encrypted
/// envelope is downloaded and merged into the session; the merged revision is
/// then uploaded with `If-Match` and retried on concurrent modification.
pub fn sync_vault(
    session: &mut VaultSession,
    config: &SyncConfig,
) -> Result<SyncReport, SyncError> {
    if !config.enabled {
        return Err(SyncError::Config(
            "sync is disabled in sync.json".to_string(),
        ));
    }
    session
        .save()
        .map_err(|err| SyncError::Vault(err.to_string()))?;
    let client = SyncClient::new(config)?;
    let vault_id = session.vault_id();
    let mut pushed = false;
    let mut pulled = false;
    let mut merged_items = 0usize;

    for attempt in 0..5 {
        let Some(meta) = client.fetch_meta(vault_id)? else {
            let bytes = session
                .encrypted_bytes()
                .map_err(|err| SyncError::Vault(err.to_string()))?;
            let created = client.put(vault_id, &bytes, None)?;
            return Ok(SyncReport {
                pushed: true,
                pulled: false,
                merged_items,
                remote_version: created.version,
                etag: created.etag,
            });
        };

        let local_bytes = session
            .encrypted_bytes()
            .map_err(|err| SyncError::Vault(err.to_string()))?;
        if sha256_hex(&local_bytes) == meta.etag {
            return Ok(SyncReport {
                pushed,
                pulled,
                merged_items,
                remote_version: meta.version,
                etag: meta.etag,
            });
        }

        let remote = client.download_latest(vault_id)?;
        pulled = true;
        let summary = session
            .merge_remote_encrypted(&remote.bytes)
            .map_err(|err| SyncError::Vault(err.to_string()))?;
        merged_items += summary.changed_items();
        if summary.changed {
            session
                .save()
                .map_err(|err| SyncError::Vault(err.to_string()))?;
        }

        let merged_bytes = session
            .encrypted_bytes()
            .map_err(|err| SyncError::Vault(err.to_string()))?;
        let merged_etag = sha256_hex(&merged_bytes);
        if merged_etag == remote.meta.etag {
            return Ok(SyncReport {
                pushed,
                pulled,
                merged_items,
                remote_version: remote.meta.version,
                etag: remote.meta.etag,
            });
        }

        match client.put(vault_id, &merged_bytes, Some(&remote.meta.etag)) {
            Ok(uploaded) => {
                pushed = true;
                return Ok(SyncReport {
                    pushed,
                    pulled,
                    merged_items,
                    remote_version: uploaded.version,
                    etag: uploaded.etag,
                });
            }
            Err(SyncError::Conflict(_)) if attempt < 4 => continue,
            Err(err) => return Err(err),
        }
    }

    Err(SyncError::Http(
        "sync conflict persisted after multiple retries".to_string(),
    ))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ItemData, ItemDraft, SecretString, SecureNoteData};

    #[test]
    fn merge_prefers_newer_edit_and_propagates_tombstones() {
        let dir = tempfile::tempdir().unwrap();
        let path_a = dir.path().join("a.avault");
        let path_b = dir.path().join("b.avault");
        let master = "CorrectHorse!2026";
        let mut a = VaultSession::create(&path_a, "Personal", master).unwrap();
        let id = a
            .add_item(ItemDraft::new(
                "Item",
                ItemData::SecureNote(SecureNoteData {
                    body: SecretString::from("original"),
                }),
            ))
            .unwrap();
        a.save().unwrap();
        std::fs::copy(&path_a, &path_b).unwrap();

        // Device B moves the item to trash.
        let mut b = VaultSession::open(&path_b, master).unwrap();
        b.delete_item(id).unwrap();
        b.save().unwrap();

        // A newer edit on device A must win over B's older deletion.
        std::thread::sleep(std::time::Duration::from_millis(10));
        let mut a = VaultSession::open(&path_a, master).unwrap();
        a.update_item(
            id,
            ItemDraft::new(
                "Item updated on A",
                ItemData::SecureNote(SecureNoteData {
                    body: SecretString::from("newer"),
                }),
            ),
        )
        .unwrap();
        a.save().unwrap();
        let newer_edit = a.encrypted_bytes().unwrap();

        let mut b = VaultSession::open(&path_b, master).unwrap();
        let summary = b.merge_remote_encrypted(&newer_edit).unwrap();
        assert!(summary.changed);
        assert_eq!(b.item(id).unwrap().title, "Item updated on A");
        assert!(b.trashed_item(id).is_none());
        b.save().unwrap();

        // Purging on A leaves a tombstone newer than the active edit.
        a.delete_item(id).unwrap();
        a.purge_item(id).unwrap();
        a.save().unwrap();
        let purged = a.encrypted_bytes().unwrap();

        let mut b = VaultSession::open(&path_b, master).unwrap();
        b.merge_remote_encrypted(&purged).unwrap();
        assert!(b.item(id).is_none());
        assert!(b.trashed_item(id).is_none());
        assert!(
            b.vault()
                .tombstones
                .iter()
                .any(|tombstone| tombstone.id == id)
        );

        let mut tampered = purged.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(b.merge_remote_encrypted(&tampered).is_err());
    }
}
