use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::{Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::{
    crypto::{
        KEY_LEN, KdfParams, NONCE_LEN, SALT_LEN, VAULT_FORMAT, VAULT_FORMAT_VERSION,
        decrypt_payload, derive_key, encrypt_payload, random_bytes,
    },
    error::VaultError,
    health::{HealthReport, analyze_health},
    model::{
        Item, ItemData, ItemDraft, ItemKind, ItemSummary, SecretString, Tombstone, TrashedItem,
        VAULT_SCHEMA_VERSION, Vault,
    },
};

const KDF_ALGORITHM: &str = "argon2id";
const MIN_MASTER_PASSWORD_CHARS: usize = 8;

/// Aggregate counts used by the dashboard and health views.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultStats {
    /// Total number of items.
    pub total_items: usize,
    /// Number of pinned items.
    pub favorites: usize,
    /// Number of logins.
    pub logins: usize,
    /// Number of API keys.
    pub api_keys: usize,
    /// Number of secure notes.
    pub secure_notes: usize,
    /// Number of payment cards.
    pub credit_cards: usize,
    /// Number of identity records.
    pub identities: usize,
    /// Number of SSH keys.
    pub ssh_keys: usize,
}

impl VaultStats {
    /// Computes stats from a vault.
    pub fn from_vault(vault: &Vault) -> Self {
        let mut stats = Self {
            total_items: vault.items.len(),
            favorites: 0,
            logins: 0,
            api_keys: 0,
            secure_notes: 0,
            credit_cards: 0,
            identities: 0,
            ssh_keys: 0,
        };
        for item in &vault.items {
            if item.favorite {
                stats.favorites += 1;
            }
            match item.kind() {
                ItemKind::Login => stats.logins += 1,
                ItemKind::ApiKey => stats.api_keys += 1,
                ItemKind::SecureNote => stats.secure_notes += 1,
                ItemKind::CreditCard => stats.credit_cards += 1,
                ItemKind::Identity => stats.identities += 1,
                ItemKind::SshKey => stats.ssh_keys += 1,
            }
        }
        stats
    }

    /// Number of items in the given category.
    pub fn count_for(&self, kind: ItemKind) -> usize {
        match kind {
            ItemKind::Login => self.logins,
            ItemKind::ApiKey => self.api_keys,
            ItemKind::SecureNote => self.secure_notes,
            ItemKind::CreditCard => self.credit_cards,
            ItemKind::Identity => self.identities,
            ItemKind::SshKey => self.ssh_keys,
        }
    }
}

/// JSON envelope stored on disk. Only metadata and ciphertext live here.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct VaultFile {
    format: String,
    version: u32,
    vault_id: Uuid,
    kdf: KdfHeader,
    /// V2 only: data encryption key wrapped by the password-derived KEK.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wrapped_key: Option<WrappedKeyHeader>,
    nonce: String,
    ciphertext: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WrappedKeyHeader {
    nonce: String,
    ciphertext: String,
}

#[derive(Debug, Clone)]
struct WrappedKey {
    nonce: [u8; NONCE_LEN],
    ciphertext: Vec<u8>,
}

impl WrappedKey {
    fn to_header(&self) -> WrappedKeyHeader {
        WrappedKeyHeader {
            nonce: STANDARD.encode(self.nonce),
            ciphertext: STANDARD.encode(&self.ciphertext),
        }
    }

    fn from_header(header: &WrappedKeyHeader) -> Result<Self, VaultError> {
        let nonce_bytes = STANDARD.decode(&header.nonce).map_err(|_| {
            VaultError::InvalidFormat("wrapped key nonce is not valid base64".to_string())
        })?;
        let nonce: [u8; NONCE_LEN] = nonce_bytes.try_into().map_err(|_| {
            VaultError::InvalidFormat(format!("wrapped key nonce must be {NONCE_LEN} bytes"))
        })?;
        let ciphertext = STANDARD.decode(&header.ciphertext).map_err(|_| {
            VaultError::InvalidFormat("wrapped key ciphertext is not valid base64".to_string())
        })?;
        Ok(Self { nonce, ciphertext })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KdfHeader {
    algorithm: String,
    salt: String,
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
}

impl KdfHeader {
    fn new(params: KdfParams, salt: &[u8; SALT_LEN]) -> Self {
        Self {
            algorithm: KDF_ALGORITHM.to_string(),
            salt: STANDARD.encode(salt),
            m_cost_kib: params.m_cost_kib,
            t_cost: params.t_cost,
            p_cost: params.p_cost,
        }
    }

    fn parse(&self) -> Result<(KdfParams, [u8; SALT_LEN]), VaultError> {
        if self.algorithm != KDF_ALGORITHM {
            return Err(VaultError::InvalidFormat(format!(
                "unsupported KDF algorithm '{}'",
                self.algorithm
            )));
        }
        let salt_bytes = STANDARD
            .decode(&self.salt)
            .map_err(|_| VaultError::InvalidFormat("KDF salt is not valid base64".to_string()))?;
        let salt_len = salt_bytes.len();
        let salt: [u8; SALT_LEN] = salt_bytes.try_into().map_err(|_| {
            VaultError::InvalidFormat(format!("KDF salt must be {SALT_LEN} bytes, got {salt_len}"))
        })?;
        let params = KdfParams {
            m_cost_kib: self.m_cost_kib,
            t_cost: self.t_cost,
            p_cost: self.p_cost,
        };
        params.validate()?;
        Ok((params, salt))
    }
}

#[derive(Debug, Clone)]
struct VaultHeader {
    vault_id: Uuid,
    kdf: KdfParams,
    salt: [u8; SALT_LEN],
    version: u32,
}

fn kdf_associated_data(version: u32, vault_id: Uuid, kdf: &KdfHeader) -> Vec<u8> {
    format!(
        "{VAULT_FORMAT}|{version}|{vault_id}|{}|{}|{}|{}|{}",
        kdf.algorithm, kdf.salt, kdf.m_cost_kib, kdf.t_cost, kdf.p_cost
    )
    .into_bytes()
}

fn wrap_associated_data(version: u32, vault_id: Uuid, kdf: &KdfHeader) -> Vec<u8> {
    let mut aad = kdf_associated_data(version, vault_id, kdf);
    aad.extend_from_slice(b"|wrap-key");
    aad
}

fn payload_associated_data(
    version: u32,
    vault_id: Uuid,
    kdf: &KdfHeader,
    wrapped_key: Option<&WrappedKeyHeader>,
) -> Vec<u8> {
    let mut aad = kdf_associated_data(version, vault_id, kdf);
    if let Some(wrapped) = wrapped_key {
        aad.extend_from_slice(b"|keys:");
        aad.extend_from_slice(wrapped.nonce.as_bytes());
        aad.push(b':');
        aad.extend_from_slice(wrapped.ciphertext.as_bytes());
    }
    aad
}

/// An unlocked vault session. Dropping it zeroizes the derived key.
///
/// The session keeps the decrypted vault in memory so the UI and local bridge
/// can query it without re-running Argon2. Persist changes with [`Self::save`].
pub struct VaultSession {
    path: PathBuf,
    vault: Vault,
    header: VaultHeader,
    /// Payload encryption key (the DEK for v2 vaults, the direct derived key for v1).
    key: Zeroizing<[u8; KEY_LEN]>,
    /// Present for v2 vaults: the DEK wrapped with the password-derived KEK.
    wrapped_key: Option<WrappedKey>,
    dirty: bool,
}

impl Drop for VaultSession {
    fn drop(&mut self) {
        // `key` is a Zeroizing buffer and `Vault`'s secret fields implement
        // Drop-based zeroization. Nothing else to do here, but keeping an
        // explicit Drop makes lock semantics obvious in reviews.
        self.dirty = false;
    }
}

impl VaultSession {
    /// Creates a new encrypted vault at `path` with production KDF parameters.
    pub fn create(path: impl AsRef<Path>, name: &str, password: &str) -> Result<Self, VaultError> {
        Self::create_with_kdf(path, name, password, KdfParams::default())
    }

    pub(crate) fn create_with_kdf(
        path: impl AsRef<Path>,
        name: &str,
        password: &str,
        kdf: KdfParams,
    ) -> Result<Self, VaultError> {
        let path = path.as_ref().to_path_buf();
        if path.exists() {
            return Err(VaultError::AlreadyExists(path));
        }
        if password.chars().count() < MIN_MASTER_PASSWORD_CHARS {
            return Err(VaultError::InvalidInput(format!(
                "master password must contain at least {MIN_MASTER_PASSWORD_CHARS} characters"
            )));
        }
        kdf.validate()?;

        let salt = random_bytes::<SALT_LEN>()?;
        let kek = Zeroizing::new(derive_key(password, &salt, &kdf)?);
        let dek = Zeroizing::new(random_bytes::<KEY_LEN>()?);
        let vault = Vault::new(name);
        let kdf_header = KdfHeader::new(kdf, &salt);
        let wrap_aad = wrap_associated_data(VAULT_FORMAT_VERSION, vault.id, &kdf_header);
        let (wrapped_nonce, wrapped_ciphertext) = encrypt_payload(&(*dek), &kek, &wrap_aad)?;
        let wrapped_key = WrappedKey {
            nonce: wrapped_nonce,
            ciphertext: wrapped_ciphertext,
        };
        let header = VaultHeader {
            vault_id: vault.id,
            kdf,
            salt,
            version: VAULT_FORMAT_VERSION,
        };

        let mut session = Self {
            path,
            vault,
            header,
            key: dek,
            wrapped_key: Some(wrapped_key),
            dirty: true,
        };
        session.save()?;
        Ok(session)
    }

    /// Opens and decrypts an existing vault.
    pub fn open(path: impl AsRef<Path>, password: &str) -> Result<Self, VaultError> {
        let path = path.as_ref().to_path_buf();
        let bytes = fs::read(&path).map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                VaultError::NotFound(path.clone())
            } else {
                VaultError::Io(err)
            }
        })?;

        let file: VaultFile = serde_json::from_slice(&bytes).map_err(|err| {
            VaultError::InvalidFormat(format!("envelope is not valid JSON: {err}"))
        })?;

        if file.format != VAULT_FORMAT {
            return Err(VaultError::InvalidFormat(format!(
                "unexpected vault format '{}'",
                file.format
            )));
        }
        if !matches!(file.version, 1 | VAULT_FORMAT_VERSION) {
            return Err(VaultError::UnsupportedVersion(file.version));
        }

        let (params, salt) = file.kdf.parse()?;
        let kek = Zeroizing::new(derive_key(password, &salt, &params)?);

        let nonce_bytes = STANDARD
            .decode(&file.nonce)
            .map_err(|_| VaultError::InvalidFormat("nonce is not valid base64".to_string()))?;
        let nonce: [u8; NONCE_LEN] = nonce_bytes
            .try_into()
            .map_err(|_| VaultError::InvalidFormat(format!("nonce must be {NONCE_LEN} bytes")))?;
        let ciphertext = STANDARD
            .decode(&file.ciphertext)
            .map_err(|_| VaultError::InvalidFormat("ciphertext is not valid base64".to_string()))?;

        let (key, wrapped_key, plaintext) = if file.version == 1 {
            let aad = kdf_associated_data(1, file.vault_id, &file.kdf);
            let plaintext = decrypt_payload(&nonce, &ciphertext, &kek, &aad)?;
            (kek, None, plaintext)
        } else {
            let wrapped_header = file.wrapped_key.as_ref().ok_or_else(|| {
                VaultError::InvalidFormat("v2 vault is missing wrapped_key".to_string())
            })?;
            let wrapped = WrappedKey::from_header(wrapped_header)?;
            let wrap_aad = wrap_associated_data(file.version, file.vault_id, &file.kdf);
            let dek_bytes = decrypt_payload(&wrapped.nonce, &wrapped.ciphertext, &kek, &wrap_aad)?;
            let dek: [u8; KEY_LEN] = dek_bytes.as_slice().try_into().map_err(|_| {
                VaultError::InvalidFormat(format!("unwrapped data key must be {KEY_LEN} bytes"))
            })?;
            let payload_aad = payload_associated_data(
                file.version,
                file.vault_id,
                &file.kdf,
                Some(wrapped_header),
            );
            let plaintext = decrypt_payload(&nonce, &ciphertext, &dek, &payload_aad)?;
            (Zeroizing::new(dek), Some(wrapped), plaintext)
        };
        let vault: Vault = serde_json::from_slice(&plaintext)
            .map_err(|err| VaultError::InvalidFormat(format!("payload is not valid: {err}")))?;

        if vault.schema_version != VAULT_SCHEMA_VERSION {
            return Err(VaultError::UnsupportedVersion(vault.schema_version));
        }
        if vault.id != file.vault_id {
            return Err(VaultError::InvalidFormat(
                "vault id does not match the envelope header".to_string(),
            ));
        }

        Ok(Self {
            path,
            vault,
            header: VaultHeader {
                vault_id: file.vault_id,
                kdf: params,
                salt,
                version: file.version,
            },
            key,
            wrapped_key,
            dirty: false,
        })
    }

    /// Path of the encrypted vault file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read-only access to the decrypted vault.
    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    /// Vault display name.
    pub fn name(&self) -> &str {
        &self.vault.name
    }

    /// Number of items.
    pub fn len(&self) -> usize {
        self.vault.items.len()
    }

    /// True when the vault has no items.
    pub fn is_empty(&self) -> bool {
        self.vault.items.is_empty()
    }

    /// Category counts and totals.
    pub fn stats(&self) -> VaultStats {
        VaultStats::from_vault(&self.vault)
    }

    /// Local health summary (weak, reused, old, missing TOTP).
    pub fn health_report(&self) -> HealthReport {
        analyze_health(&self.vault)
    }

    /// Updates the favorite flag for an existing item.
    pub fn set_favorite(&mut self, id: Uuid, favorite: bool) -> Result<(), VaultError> {
        let item = self
            .vault
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or(VaultError::ItemNotFound(id))?;
        item.favorite = favorite;
        item.updated_at = Utc::now();
        self.touch();
        Ok(())
    }

    /// Changes the master password without re-encrypting the vault payload.
    ///
    /// V1 vaults are upgraded to the wrapped-key format on the next save. The
    /// current password is verified before deriving the new wrapping key.
    pub fn change_password(
        &mut self,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), VaultError> {
        if new_password.chars().count() < MIN_MASTER_PASSWORD_CHARS {
            return Err(VaultError::InvalidInput(format!(
                "master password must contain at least {MIN_MASTER_PASSWORD_CHARS} characters"
            )));
        }
        let current_kdf_header = KdfHeader::new(self.header.kdf, &self.header.salt);
        let current_kek = Zeroizing::new(derive_key(
            current_password,
            &self.header.salt,
            &self.header.kdf,
        )?);
        match self.header.version {
            1 => {
                if *current_kek != *self.key {
                    return Err(VaultError::InvalidPassword);
                }
            }
            version if version == VAULT_FORMAT_VERSION => {
                let wrapped = self.wrapped_key.as_ref().ok_or_else(|| {
                    VaultError::InvalidFormat("v2 vault is missing wrapped_key".to_string())
                })?;
                let wrap_aad =
                    wrap_associated_data(version, self.header.vault_id, &current_kdf_header);
                let dek_bytes =
                    decrypt_payload(&wrapped.nonce, &wrapped.ciphertext, &current_kek, &wrap_aad)?;
                if dek_bytes.as_slice() != self.key.as_slice() {
                    return Err(VaultError::InvalidPassword);
                }
            }
            version => return Err(VaultError::UnsupportedVersion(version)),
        }

        let kdf = self.header.kdf;
        let salt = random_bytes::<SALT_LEN>()?;
        let new_kek = Zeroizing::new(derive_key(new_password, &salt, &kdf)?);
        let kdf_header = KdfHeader::new(kdf, &salt);
        let wrap_aad =
            wrap_associated_data(VAULT_FORMAT_VERSION, self.header.vault_id, &kdf_header);
        let (wrapped_nonce, wrapped_ciphertext) =
            encrypt_payload(&(*self.key), &new_kek, &wrap_aad)?;
        self.header.version = VAULT_FORMAT_VERSION;
        self.header.kdf = kdf;
        self.header.salt = salt;
        self.wrapped_key = Some(WrappedKey {
            nonce: wrapped_nonce,
            ciphertext: wrapped_ciphertext,
        });
        self.dirty = true;
        self.save()
    }

    /// Finds an item by id.
    pub fn item(&self, id: Uuid) -> Option<&Item> {
        self.vault.items.iter().find(|item| item.id == id)
    }

    /// Returns all active (non-trashed) items.
    pub fn items(&self) -> &[Item] {
        &self.vault.items
    }

    /// Lists non-secret summaries sorted by favorites and title.
    pub fn list_summaries(&self) -> Vec<ItemSummary> {
        self.search("")
    }

    /// Searches non-secret item metadata. Every whitespace-separated token must match.
    pub fn search(&self, query: &str) -> Vec<ItemSummary> {
        let tokens: Vec<String> = query
            .split_whitespace()
            .map(|token| token.to_lowercase())
            .collect();

        let mut matches: Vec<&Item> = self
            .vault
            .items
            .iter()
            .filter(|item| {
                if tokens.is_empty() {
                    return true;
                }
                let haystack = item.searchable_text();
                tokens.iter().all(|token| haystack.contains(token))
            })
            .collect();

        matches.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                .then_with(|| a.id.cmp(&b.id))
        });

        matches.into_iter().map(Item::to_summary).collect()
    }

    /// Adds an item and marks the session dirty.
    pub fn add_item(&mut self, draft: ItemDraft) -> Result<Uuid, VaultError> {
        let draft = normalize_draft(draft)?;
        let now = Utc::now();
        let item = Item {
            id: Uuid::new_v4(),
            title: draft.title,
            favorite: draft.favorite,
            tags: draft.tags,
            notes: draft.notes,
            data: draft.data,
            created_at: now,
            updated_at: now,
        };
        let id = item.id;
        self.vault.items.push(item);
        self.touch();
        Ok(id)
    }

    /// Replaces the editable fields of an existing item.
    pub fn update_item(&mut self, id: Uuid, draft: ItemDraft) -> Result<(), VaultError> {
        let draft = normalize_draft(draft)?;
        let item = self
            .vault
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or(VaultError::ItemNotFound(id))?;
        item.title = draft.title;
        item.favorite = draft.favorite;
        item.tags = draft.tags;
        item.notes = draft.notes;
        item.data = draft.data;
        item.updated_at = Utc::now();
        self.touch();
        Ok(())
    }

    /// Moves an item to the encrypted trash and returns it.
    pub fn delete_item(&mut self, id: Uuid) -> Result<Item, VaultError> {
        let index = self
            .vault
            .items
            .iter()
            .position(|item| item.id == id)
            .ok_or(VaultError::ItemNotFound(id))?;
        let removed = self.vault.items.remove(index);
        self.vault.trash.push(TrashedItem {
            item: removed.clone(),
            deleted_at: Utc::now(),
        });
        self.touch();
        Ok(removed)
    }

    /// Read-only access to trashed items.
    pub fn trash(&self) -> &[TrashedItem] {
        &self.vault.trash
    }

    /// Finds a trashed item by id.
    pub fn trashed_item(&self, id: Uuid) -> Option<&TrashedItem> {
        self.vault.trash.iter().find(|entry| entry.item.id == id)
    }

    /// Restores a trashed item back into the active item list.
    pub fn restore_item(&mut self, id: Uuid) -> Result<Uuid, VaultError> {
        let index = self
            .vault
            .trash
            .iter()
            .position(|entry| entry.item.id == id)
            .ok_or(VaultError::ItemNotFound(id))?;
        let entry = self.vault.trash.remove(index);
        let restored_id = entry.item.id;
        let mut item = entry.item;
        item.updated_at = Utc::now();
        self.vault.items.push(item);
        self.vault
            .tombstones
            .retain(|tombstone| tombstone.id != restored_id);
        self.touch();
        Ok(restored_id)
    }

    /// Permanently deletes one trashed item.
    pub fn purge_item(&mut self, id: Uuid) -> Result<(), VaultError> {
        let index = self
            .vault
            .trash
            .iter()
            .position(|entry| entry.item.id == id)
            .ok_or(VaultError::ItemNotFound(id))?;
        self.vault.trash.remove(index);
        self.record_tombstone(id, Utc::now());
        self.touch();
        Ok(())
    }

    /// Permanently deletes every trashed item and returns how many were removed.
    pub fn empty_trash(&mut self) -> usize {
        let count = self.vault.trash.len();
        if count > 0 {
            let now = Utc::now();
            let ids: Vec<Uuid> = self
                .vault
                .trash
                .drain(..)
                .map(|entry| entry.item.id)
                .collect();
            for id in ids {
                self.record_tombstone(id, now);
            }
            self.touch();
        }
        count
    }

    /// Purges trashed items older than `retention_days` relative to `now`.
    pub fn purge_expired_trash(
        &mut self,
        retention_days: u32,
        now: chrono::DateTime<Utc>,
    ) -> usize {
        let cutoff = now - ChronoDuration::days(i64::from(retention_days.max(1)));
        let mut removed = Vec::new();
        self.vault.trash.retain(|entry| {
            if entry.deleted_at > cutoff {
                true
            } else {
                removed.push(entry.item.id);
                false
            }
        });
        let purged = removed.len();
        if purged > 0 {
            for id in removed {
                self.record_tombstone(id, now);
            }
            self.touch();
        }
        purged
    }

    fn record_tombstone(&mut self, id: Uuid, deleted_at: chrono::DateTime<Utc>) {
        self.vault.tombstones.retain(|tombstone| tombstone.id != id);
        self.vault.tombstones.push(Tombstone { id, deleted_at });
    }

    /// Encrypts and atomically writes the vault if it has unsaved changes.
    pub fn save(&mut self) -> Result<(), VaultError> {
        if !self.dirty {
            return Ok(());
        }
        self.vault.updated_at = Utc::now();
        let plaintext = serde_json::to_vec(&self.vault)?;
        let kdf_header = KdfHeader::new(self.header.kdf, &self.header.salt);
        let (version, wrapped_header) = if self.header.version == VAULT_FORMAT_VERSION {
            let wrapped = self.wrapped_key.as_ref().ok_or_else(|| {
                VaultError::InvalidFormat("v2 vault is missing wrapped_key".to_string())
            })?;
            (VAULT_FORMAT_VERSION, Some(wrapped.to_header()))
        } else {
            (self.header.version, None)
        };
        let aad = payload_associated_data(
            version,
            self.header.vault_id,
            &kdf_header,
            wrapped_header.as_ref(),
        );
        let (nonce, ciphertext) = encrypt_payload(&plaintext, &self.key, &aad)?;
        let file = VaultFile {
            format: VAULT_FORMAT.to_string(),
            version,
            vault_id: self.header.vault_id,
            kdf: kdf_header,
            wrapped_key: wrapped_header,
            nonce: STANDARD.encode(nonce),
            ciphertext: STANDARD.encode(ciphertext),
        };
        let mut serialized = serde_json::to_vec_pretty(&file)?;
        serialized.push(b'\n');
        write_atomic(&self.path, &serialized)?;
        self.dirty = false;
        Ok(())
    }

    /// Stable identifier of this vault, shared with the encrypted envelope.
    pub fn vault_id(&self) -> Uuid {
        self.header.vault_id
    }

    /// Saves pending changes and returns the encrypted envelope bytes.
    pub fn encrypted_bytes(&mut self) -> Result<Vec<u8>, VaultError> {
        self.save()?;
        fs::read(&self.path).map_err(VaultError::Io)
    }

    /// Merges another encrypted envelope of the same vault without exposing
    /// plaintext outside this process.
    ///
    /// The remote envelope is decrypted only with the session's in-memory data
    /// key, validated, merged by item id and newest timestamp (including trash
    /// and permanent-deletion tombstones), and kept dirty for [`Self::save`].
    pub fn merge_remote_encrypted(
        &mut self,
        remote_bytes: &[u8],
    ) -> Result<MergeSummary, VaultError> {
        let file: VaultFile = serde_json::from_slice(remote_bytes).map_err(|err| {
            VaultError::InvalidFormat(format!("remote envelope is not valid JSON: {err}"))
        })?;
        if file.format != VAULT_FORMAT {
            return Err(VaultError::InvalidFormat(format!(
                "unexpected remote vault format '{}'",
                file.format
            )));
        }
        if !matches!(file.version, 1 | VAULT_FORMAT_VERSION) {
            return Err(VaultError::UnsupportedVersion(file.version));
        }
        let _ = file.kdf.parse()?;
        if file.vault_id != self.header.vault_id {
            return Err(VaultError::InvalidInput(
                "remote vault belongs to a different vault".to_string(),
            ));
        }
        let nonce_bytes = STANDARD.decode(&file.nonce).map_err(|_| {
            VaultError::InvalidFormat("remote nonce is not valid base64".to_string())
        })?;
        let nonce: [u8; NONCE_LEN] = nonce_bytes.try_into().map_err(|_| {
            VaultError::InvalidFormat("remote nonce has invalid length".to_string())
        })?;
        let ciphertext = STANDARD.decode(&file.ciphertext).map_err(|_| {
            VaultError::InvalidFormat("remote ciphertext is not valid base64".to_string())
        })?;
        let plaintext = if file.version == 1 {
            if self.header.version != 1 {
                return Err(VaultError::InvalidFormat(
                    "cannot merge a v1 remote vault into a v2 session".to_string(),
                ));
            }
            let aad = kdf_associated_data(1, file.vault_id, &file.kdf);
            decrypt_payload(&nonce, &ciphertext, &self.key, &aad)?
        } else {
            let wrapped = file.wrapped_key.as_ref().ok_or_else(|| {
                VaultError::InvalidFormat("remote v2 vault is missing wrapped_key".to_string())
            })?;
            let _ = WrappedKey::from_header(wrapped)?;
            let aad =
                payload_associated_data(file.version, file.vault_id, &file.kdf, Some(wrapped));
            decrypt_payload(&nonce, &ciphertext, &self.key, &aad)?
        };
        let remote: Vault = serde_json::from_slice(&plaintext).map_err(|err| {
            VaultError::InvalidFormat(format!("remote payload is invalid: {err}"))
        })?;
        if remote.schema_version != VAULT_SCHEMA_VERSION {
            return Err(VaultError::UnsupportedVersion(remote.schema_version));
        }
        if remote.id != file.vault_id {
            return Err(VaultError::InvalidFormat(
                "remote vault id does not match its envelope".to_string(),
            ));
        }
        let (merged, summary) = merge_vaults(&self.vault, &remote);
        if summary.changed {
            self.vault = merged;
            self.touch();
        }
        Ok(summary)
    }

    /// Returns whether the session has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    fn touch(&mut self) {
        self.vault.updated_at = Utc::now();
        self.dirty = true;
    }
}

/// Result of merging a remote encrypted vault revision.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MergeSummary {
    /// Whether the local vault changed.
    pub changed: bool,
    /// New active items pulled from the remote side.
    pub added: usize,
    /// Existing active items whose content was updated.
    pub updated: usize,
    /// Active items removed locally (trashed or purged remotely).
    pub removed: usize,
}

impl MergeSummary {
    /// Total number of active item changes.
    pub fn changed_items(&self) -> usize {
        self.added + self.updated + self.removed
    }
}

#[derive(Clone)]
enum SyncState {
    Active(Item),
    Trash(TrashedItem),
    Tombstone(Tombstone),
}

impl SyncState {
    fn timestamp(&self) -> chrono::DateTime<Utc> {
        match self {
            Self::Active(item) => item.updated_at,
            Self::Trash(entry) => entry.deleted_at,
            Self::Tombstone(tombstone) => tombstone.deleted_at,
        }
    }

    fn priority(&self) -> u8 {
        match self {
            Self::Active(_) => 0,
            Self::Trash(_) => 1,
            Self::Tombstone(_) => 2,
        }
    }

    fn tie_breaker(&self) -> Vec<u8> {
        match self {
            Self::Active(item) => serde_json::to_vec(item).unwrap_or_default(),
            Self::Trash(entry) => serde_json::to_vec(entry).unwrap_or_default(),
            Self::Tombstone(_) => Vec::new(),
        }
    }

    fn key(&self) -> (chrono::DateTime<Utc>, u8, Vec<u8>) {
        (self.timestamp(), self.priority(), self.tie_breaker())
    }
}

fn merge_vaults(local: &Vault, remote: &Vault) -> (Vault, MergeSummary) {
    use std::collections::BTreeMap;

    let mut states: BTreeMap<Uuid, SyncState> = BTreeMap::new();
    let mut insert = |state: SyncState| {
        let id = match &state {
            SyncState::Active(item) => item.id,
            SyncState::Trash(entry) => entry.item.id,
            SyncState::Tombstone(tombstone) => tombstone.id,
        };
        match states.get(&id) {
            Some(existing) if existing.key() >= state.key() => {}
            _ => {
                states.insert(id, state);
            }
        }
    };

    for item in &local.items {
        insert(SyncState::Active(item.clone()));
    }
    for entry in &local.trash {
        insert(SyncState::Trash(entry.clone()));
    }
    for tombstone in &local.tombstones {
        insert(SyncState::Tombstone(tombstone.clone()));
    }
    for item in &remote.items {
        insert(SyncState::Active(item.clone()));
    }
    for entry in &remote.trash {
        insert(SyncState::Trash(entry.clone()));
    }
    for tombstone in &remote.tombstones {
        insert(SyncState::Tombstone(tombstone.clone()));
    }

    let mut items = Vec::new();
    let mut trash = Vec::new();
    let mut tombstones = Vec::new();
    for state in states.into_values() {
        match state {
            SyncState::Active(item) => items.push(item),
            SyncState::Trash(entry) => trash.push(entry),
            SyncState::Tombstone(tombstone) => tombstones.push(tombstone),
        }
    }
    items.sort_by_key(|item| item.id);
    trash.sort_by_key(|entry| entry.item.id);
    tombstones.sort_by_key(|tombstone| tombstone.id);

    let merged = Vault {
        schema_version: local.schema_version,
        id: local.id,
        name: local.name.clone(),
        items,
        trash,
        tombstones,
        created_at: local.created_at.min(remote.created_at),
        updated_at: local.updated_at.max(remote.updated_at),
    };

    let before: BTreeMap<Uuid, &Item> = local.items.iter().map(|item| (item.id, item)).collect();
    let after: BTreeMap<Uuid, &Item> = merged.items.iter().map(|item| (item.id, item)).collect();
    let added = after.keys().filter(|id| !before.contains_key(id)).count();
    let removed = before.keys().filter(|id| !after.contains_key(id)).count();
    let updated = after
        .iter()
        .filter(|(id, item)| before.get(id).is_some_and(|old| old != *item))
        .count();
    let changed = local.items != merged.items
        || local.trash != merged.trash
        || local.tombstones != merged.tombstones;
    (
        merged,
        MergeSummary {
            changed,
            added,
            updated,
            removed,
        },
    )
}

struct NormalizedDraft {
    title: String,
    favorite: bool,
    tags: Vec<String>,
    notes: Option<SecretString>,
    data: ItemData,
}

fn normalize_draft(draft: ItemDraft) -> Result<NormalizedDraft, VaultError> {
    let title = draft.title.trim().to_string();
    if title.is_empty() {
        return Err(VaultError::InvalidInput(
            "item title cannot be empty".to_string(),
        ));
    }
    if title.chars().count() > 200 {
        return Err(VaultError::InvalidInput(
            "item title cannot exceed 200 characters".to_string(),
        ));
    }

    let mut seen = HashSet::new();
    let mut tags = Vec::new();
    for tag in draft.tags {
        let tag = tag.trim().to_string();
        if tag.is_empty() {
            continue;
        }
        if tag.chars().count() > 40 {
            return Err(VaultError::InvalidInput(
                "tags cannot exceed 40 characters".to_string(),
            ));
        }
        if seen.insert(tag.to_lowercase()) {
            tags.push(tag);
        }
        if tags.len() > 32 {
            return Err(VaultError::InvalidInput(
                "an item cannot have more than 32 tags".to_string(),
            ));
        }
    }

    let notes = draft
        .notes
        .filter(|notes| !notes.trim().is_empty())
        .map(SecretString::new);

    Ok(NormalizedDraft {
        title,
        favorite: draft.favorite,
        tags,
        notes,
        data: draft.data,
    })
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| VaultError::InvalidInput("vault path has no file name".to_string()))?;
    let temp_path = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4()));

    let write_result = (|| -> std::io::Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(VaultError::Io(err));
    }

    if let Err(err) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(VaultError::Io(err));
    }

    #[cfg(unix)]
    {
        if let Ok(dir) = fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ApiKeyData, LoginData};
    use tempfile::tempdir;

    const PASSWORD: &str = "correct horse battery staple";

    fn fast_kdf() -> KdfParams {
        KdfParams {
            m_cost_kib: 64,
            t_cost: 1,
            p_cost: 1,
        }
    }

    fn login_draft(title: &str, username: &str, password: &str) -> ItemDraft {
        ItemDraft::new(
            title,
            ItemData::Login(LoginData::new(
                username.to_string(),
                SecretString::new(password),
                vec!["https://github.com".to_string()],
            )),
        )
    }

    #[test]
    fn create_and_open_roundtrip() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("vault.avault");

        let session = VaultSession::create_with_kdf(&path, "Personal", PASSWORD, fast_kdf())
            .expect("create vault");
        let vault_id = session.vault().id;
        assert!(path.exists());
        assert_eq!(session.name(), "Personal");
        assert_eq!(session.len(), 0);
        drop(session);

        assert!(matches!(
            VaultSession::open(&path, "wrong password"),
            Err(VaultError::InvalidPassword)
        ));

        let reopened = VaultSession::open(&path, PASSWORD).expect("open vault");
        assert_eq!(reopened.vault().id, vault_id);
        assert_eq!(reopened.name(), "Personal");
        assert!(!reopened.is_dirty());
    }

    #[test]
    fn create_validates_password_and_existing_file() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("vault.avault");

        assert!(matches!(
            VaultSession::create_with_kdf(&path, "Personal", "short", fast_kdf()),
            Err(VaultError::InvalidInput(_))
        ));
        assert!(!path.exists());

        let _session = VaultSession::create_with_kdf(&path, "Personal", PASSWORD, fast_kdf())
            .expect("create vault");
        assert!(matches!(
            VaultSession::create_with_kdf(&path, "Other", PASSWORD, fast_kdf()),
            Err(VaultError::AlreadyExists(_))
        ));
    }

    #[test]
    fn file_never_contains_plaintext_metadata_or_secrets() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("vault.avault");

        let mut session =
            VaultSession::create_with_kdf(&path, "Personal", PASSWORD, fast_kdf()).unwrap();
        let unique_title = "GitHub Enterprise Production";
        let unique_username = "octocat@example.test";
        let unique_password = "s3cr3t-ultra-unique-password";
        let unique_url = "https://git.example.test/login";
        let unique_note = "recovery-code-xyz-987";
        let draft = ItemDraft {
            title: unique_title.to_string(),
            favorite: true,
            tags: vec!["prod".to_string(), "work".to_string()],
            notes: Some(unique_note.to_string()),
            data: ItemData::Login(LoginData {
                totp_secret: Some(SecretString::new("JBSWY3DPEHPK3PXP")),
                ..LoginData::new(
                    unique_username.to_string(),
                    SecretString::new(unique_password),
                    vec![unique_url.to_string()],
                )
            }),
        };
        session.add_item(draft).unwrap();
        session.save().unwrap();

        let raw = fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&raw);
        for forbidden in [
            unique_title,
            unique_username,
            unique_password,
            unique_url,
            unique_note,
            "JBSWY3DPEHPK3PXP",
            "prod",
        ] {
            assert!(
                !text.contains(forbidden),
                "vault file leaked plaintext value: {forbidden}"
            );
        }
        assert!(text.contains("\"format\": \"agentvault\""));
        assert!(text.contains("\"algorithm\": \"argon2id\""));
    }

    #[test]
    fn tampering_and_wrong_password_fail_without_details() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("vault.avault");
        let session =
            VaultSession::create_with_kdf(&path, "Personal", PASSWORD, fast_kdf()).unwrap();
        drop(session);

        // Ciphertext tampering.
        let mut file: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let encoded = file["ciphertext"].as_str().unwrap().to_string();
        let mut decoded = STANDARD.decode(encoded).unwrap();
        decoded[0] ^= 0x01;
        file["ciphertext"] = serde_json::Value::String(STANDARD.encode(decoded));
        fs::write(&path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        assert!(matches!(
            VaultSession::open(&path, PASSWORD),
            Err(VaultError::InvalidPassword)
        ));

        // KDF header tampering (valid range, wrong key derivation).
        let mut file: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        file["kdf"]["m_cost_kib"] = serde_json::Value::from(128);
        fs::write(&path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        assert!(matches!(
            VaultSession::open(&path, PASSWORD),
            Err(VaultError::InvalidPassword)
        ));

        // Format and version validation happen before decryption.
        let mut file: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        file["version"] = serde_json::Value::from(99);
        fs::write(&path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        assert!(matches!(
            VaultSession::open(&path, PASSWORD),
            Err(VaultError::UnsupportedVersion(99))
        ));

        let mut file: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        file["format"] = serde_json::Value::String("other".to_string());
        fs::write(&path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        assert!(matches!(
            VaultSession::open(&path, PASSWORD),
            Err(VaultError::InvalidFormat(_))
        ));
    }

    #[test]
    fn trash_restore_and_ttl_purge() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.avault");
        let mut session =
            VaultSession::create_with_kdf(&path, "Trash test", "correct horse battery", fast_kdf())
                .unwrap();
        let id = session
            .add_item(ItemDraft::new(
                "Trash me",
                ItemData::SecureNote(crate::model::SecureNoteData {
                    body: SecretString::new("secret"),
                }),
            ))
            .unwrap();
        session.delete_item(id).unwrap();
        assert!(session.item(id).is_none());
        assert_eq!(session.trash().len(), 1);
        assert!(session.trashed_item(id).is_some());
        session.save().unwrap();

        let restored = session.restore_item(id).unwrap();
        assert_eq!(restored, id);
        assert!(session.item(id).is_some());
        assert!(session.trash().is_empty());

        session.delete_item(id).unwrap();
        let deleted_at = session.trash()[0].deleted_at;
        let future = deleted_at + ChronoDuration::days(31);
        assert_eq!(session.purge_expired_trash(30, future), 1);
        assert!(session.trash().is_empty());

        let other = session
            .add_item(ItemDraft::new(
                "Purge me",
                ItemData::SecureNote(crate::model::SecureNoteData {
                    body: SecretString::new("x"),
                }),
            ))
            .unwrap();
        session.delete_item(other).unwrap();
        assert_eq!(session.empty_trash(), 1);
        assert!(session.trash().is_empty());
    }

    #[test]
    fn crud_search_and_persistence() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("vault.avault");

        let mut session =
            VaultSession::create_with_kdf(&path, "Personal", PASSWORD, fast_kdf()).unwrap();
        let mut login = login_draft("GitHub", "octocat", "hunter2-very-strong");
        login.favorite = true;
        login.tags = vec!["Work".to_string(), "work".to_string(), " dev ".to_string()];
        let login_id = session.add_item(login).unwrap();

        let api_key_id = session
            .add_item(ItemDraft::new(
                "OpenAI API",
                ItemData::ApiKey(ApiKeyData {
                    provider: "OpenAI".to_string(),
                    key: SecretString::new("sk-test-123"),
                    scopes: vec!["chat".to_string()],
                    expires_at: None,
                }),
            ))
            .unwrap();

        let note_id = session
            .add_item(ItemDraft::new(
                "Recovery codes",
                ItemData::SecureNote(crate::model::SecureNoteData {
                    body: SecretString::new("code-1\ncode-2"),
                }),
            ))
            .unwrap();

        assert_eq!(session.len(), 3);
        let stats = session.stats();
        assert_eq!(stats.total_items, 3);
        assert_eq!(stats.favorites, 1);
        assert_eq!(stats.logins, 1);
        assert_eq!(stats.api_keys, 1);
        assert_eq!(stats.secure_notes, 1);
        assert_eq!(stats.count_for(ItemKind::Login), 1);

        let summaries = session.list_summaries();
        assert_eq!(summaries.len(), 3);
        assert_eq!(summaries[0].title, "GitHub", "favorites sort first");
        assert_eq!(summaries[0].subtitle.as_deref(), Some("octocat"));

        assert_eq!(session.search("github").len(), 1);
        assert_eq!(session.search("octocat").len(), 1);
        assert_eq!(session.search("openai chat").len(), 1);
        assert_eq!(session.search("work").len(), 1);
        assert_eq!(session.search("missing").len(), 0);

        let item = session.item(login_id).unwrap();
        let ItemData::Login(login_data) = &item.data else {
            panic!("expected login");
        };
        assert_eq!(login_data.password.expose(), "hunter2-very-strong");
        assert_eq!(item.tags, vec!["Work", "dev"]);
        assert_eq!(item.notes, None);

        // Update.
        let mut updated = login_draft("GitHub Personal", "octocat", "rotated-password");
        updated.favorite = true;
        updated.tags = vec!["personal".to_string()];
        session.update_item(login_id, updated).unwrap();
        assert_eq!(session.item(login_id).unwrap().title, "GitHub Personal");

        // Delete.
        let removed = session.delete_item(note_id).unwrap();
        assert_eq!(removed.title, "Recovery codes");
        assert_eq!(session.len(), 2);
        assert!(matches!(
            session.delete_item(note_id),
            Err(VaultError::ItemNotFound(_))
        ));
        assert!(matches!(
            session.update_item(note_id, login_draft("x", "y", "z")),
            Err(VaultError::ItemNotFound(_))
        ));

        session.save().unwrap();
        assert!(!session.is_dirty());
        drop(session);

        let mut reopened = VaultSession::open(&path, PASSWORD).unwrap();
        assert_eq!(reopened.len(), 2);
        assert!(reopened.item(login_id).is_some());
        assert!(reopened.item(api_key_id).is_some());
        assert!(reopened.item(note_id).is_none());
        assert_eq!(
            reopened.search("rotated").len(),
            0,
            "secrets are not searchable"
        );
        assert_eq!(reopened.search("github personal").len(), 1);
        reopened
            .add_item(login_draft("Example", "user", "password-1234"))
            .unwrap();
        reopened.save().unwrap();
        drop(reopened);

        // Atomic save replaces the existing file and leaves no temp files behind.
        let entries: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["vault.avault".to_string()]);

        let final_session = VaultSession::open(&path, PASSWORD).unwrap();
        assert_eq!(final_session.len(), 3);
    }

    #[test]
    fn validation_rejects_empty_titles_and_normalizes_tags() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("vault.avault");
        let mut session =
            VaultSession::create_with_kdf(&path, "Personal", PASSWORD, fast_kdf()).unwrap();

        assert!(matches!(
            session.add_item(ItemDraft::new(
                "   ",
                ItemData::SecureNote(crate::model::SecureNoteData {
                    body: SecretString::new("x"),
                })
            )),
            Err(VaultError::InvalidInput(_))
        ));

        let mut draft = ItemDraft::new(
            "  Trimmed title  ",
            ItemData::SecureNote(crate::model::SecureNoteData {
                body: SecretString::new("body"),
            }),
        );
        draft.tags = vec![
            " alpha ".to_string(),
            "ALPHA".to_string(),
            "".to_string(),
            "beta".to_string(),
        ];
        draft.notes = Some("   ".to_string());
        let id = session.add_item(draft).unwrap();
        let item = session.item(id).unwrap();
        assert_eq!(item.title, "Trimmed title");
        assert_eq!(item.tags, vec!["alpha", "beta"]);
        assert_eq!(item.notes, None);
    }

    #[test]
    fn open_missing_vault_reports_not_found() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("missing.avault");
        assert!(matches!(
            VaultSession::open(&path, PASSWORD),
            Err(VaultError::NotFound(_))
        ));
    }

    #[test]
    fn secret_string_debug_redacts_content() {
        let secret = SecretString::new("super-secret");
        assert_eq!(format!("{secret:?}"), "SecretString([REDACTED])");
        assert!(!format!("{secret:?}").contains("super-secret"));
        assert_eq!(secret.expose(), "super-secret");
    }

    #[test]
    fn production_kdf_default_is_strict() {
        let params = KdfParams::default();
        assert!(params.m_cost_kib >= 65_536);
        assert!(params.t_cost >= 3);
        assert!(params.p_cost >= 4);
        assert!(params.validate().is_ok());
    }

    #[test]
    fn change_password_rewraps_key_without_losing_items() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("vault.avault");
        let mut session =
            VaultSession::create_with_kdf(&path, "Personal", PASSWORD, fast_kdf()).unwrap();
        session
            .add_item(login_draft("GitHub", "octo", "s3cret-pass-2026"))
            .unwrap();
        session.save().unwrap();

        assert!(matches!(
            session.change_password("wrong-password", "N3w-Master-Passw0rd!"),
            Err(VaultError::InvalidPassword)
        ));
        session
            .change_password(PASSWORD, "N3w-Master-Passw0rd!")
            .unwrap();
        assert!(!session.is_dirty());
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(raw["version"], 2);
        assert!(raw["wrapped_key"].is_object());
        drop(session);

        assert!(matches!(
            VaultSession::open(&path, PASSWORD),
            Err(VaultError::InvalidPassword)
        ));
        let reopened = VaultSession::open(&path, "N3w-Master-Passw0rd!").unwrap();
        assert_eq!(reopened.len(), 1);
        assert_eq!(reopened.list_summaries()[0].title, "GitHub");
    }

    #[test]
    fn v2_wrapped_key_tampering_fails_closed() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("vault.avault");
        let session =
            VaultSession::create_with_kdf(&path, "Personal", PASSWORD, fast_kdf()).unwrap();
        drop(session);

        let mut file: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let encoded = file["wrapped_key"]["ciphertext"]
            .as_str()
            .unwrap()
            .to_string();
        let mut decoded = STANDARD.decode(encoded).unwrap();
        decoded[0] ^= 0x01;
        file["wrapped_key"]["ciphertext"] = serde_json::Value::String(STANDARD.encode(decoded));
        fs::write(&path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        assert!(matches!(
            VaultSession::open(&path, PASSWORD),
            Err(VaultError::InvalidPassword)
        ));
    }

    #[test]
    fn v1_envelope_still_opens_and_upgrades_on_password_change() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("legacy.avault");
        let vault = Vault::new("Legacy");
        let params = fast_kdf();
        let salt = random_bytes::<SALT_LEN>().unwrap();
        let key = derive_key(PASSWORD, &salt, &params).unwrap();
        let kdf_header = KdfHeader::new(params, &salt);
        let aad = kdf_associated_data(1, vault.id, &kdf_header);
        let plaintext = serde_json::to_vec(&vault).unwrap();
        let (nonce, ciphertext) = encrypt_payload(&plaintext, &key, &aad).unwrap();
        let file = VaultFile {
            format: VAULT_FORMAT.to_string(),
            version: 1,
            vault_id: vault.id,
            kdf: kdf_header,
            wrapped_key: None,
            nonce: STANDARD.encode(nonce),
            ciphertext: STANDARD.encode(ciphertext),
        };
        fs::write(&path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();

        let mut session = VaultSession::open(&path, PASSWORD).unwrap();
        assert_eq!(session.name(), "Legacy");
        session
            .change_password(PASSWORD, "N3w-Master-Passw0rd!")
            .unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(raw["version"], 2);
        drop(session);
        let reopened = VaultSession::open(&path, "N3w-Master-Passw0rd!").unwrap();
        assert_eq!(reopened.name(), "Legacy");
    }
}
