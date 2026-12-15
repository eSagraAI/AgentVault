//! Zero-knowledge sync protocol shared by the AgentVault client and relay.
//!
//! The relay only ever handles the already-encrypted `.avault` envelope and
//! minimal concurrency metadata (`version` + `etag`). Master passwords, KEKs
//! and decrypted payloads never leave the client.

use std::{
    fmt,
    fs::{self, OpenOptions},
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Schema version of `sync.json`.
pub const SYNC_CONFIG_SCHEMA_VERSION: u32 = 1;
/// Default local private relay address.
pub const DEFAULT_RELAY_URL: &str = "http://127.0.0.1:8787";
/// Environment variable that overrides the token stored in `sync.json`.
pub const SYNC_TOKEN_ENV: &str = "AGENTVAULT_SYNC_TOKEN";
/// Maximum accepted encrypted vault size (32 MiB).
pub const MAX_BLOB_BYTES: usize = 32 * 1024 * 1024;
/// Name of the sync config file next to the vault.
pub const SYNC_CONFIG_FILE: &str = "sync.json";

/// Metadata for the latest encrypted blob stored in the relay.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultMeta {
    /// Stable vault identifier.
    pub vault_id: Uuid,
    /// Monotonic revision counter.
    pub version: u64,
    /// SHA-256 of the encrypted envelope (hex).
    pub etag: String,
    /// Encrypted blob size in bytes.
    pub size: u64,
    /// Server timestamp of the revision (UTC).
    pub updated_at: DateTime<Utc>,
}

/// Encrypted blob downloaded from the relay.
#[derive(Debug, Clone)]
pub struct DownloadedBlob {
    /// Revision metadata.
    pub meta: VaultMeta,
    /// Opaque encrypted vault bytes.
    pub bytes: Vec<u8>,
}

/// Sync client configuration stored in `sync.json`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncConfig {
    /// Schema version.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Whether sync is enabled.
    #[serde(default)]
    pub enabled: bool,
    /// Relay base URL, e.g. `http://127.0.0.1:8787` or a Cloudflare Tunnel URL.
    #[serde(default = "default_relay_url")]
    pub relay_url: String,
    /// Optional bearer token for the relay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Sync automatically after local changes when the app is unlocked.
    #[serde(default)]
    pub auto_sync: bool,
}

fn default_schema_version() -> u32 {
    SYNC_CONFIG_SCHEMA_VERSION
}

fn default_relay_url() -> String {
    DEFAULT_RELAY_URL.to_string()
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            schema_version: SYNC_CONFIG_SCHEMA_VERSION,
            enabled: false,
            relay_url: default_relay_url(),
            token: None,
            auto_sync: false,
        }
    }
}

impl fmt::Debug for SyncConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncConfig")
            .field("schema_version", &self.schema_version)
            .field("enabled", &self.enabled)
            .field("relay_url", &self.relay_url)
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .field("auto_sync", &self.auto_sync)
            .finish()
    }
}

impl SyncConfig {
    /// Validates the relay URL and schema.
    pub fn validate(&self) -> Result<(), SyncError> {
        if self.schema_version != SYNC_CONFIG_SCHEMA_VERSION {
            return Err(SyncError::Config(format!(
                "unsupported sync config schema {}",
                self.schema_version
            )));
        }
        let url = self.relay_url.trim();
        if url.is_empty() {
            return Err(SyncError::Config("relay URL cannot be empty".to_string()));
        }
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(SyncError::Config(
                "relay URL must start with http:// or https://".to_string(),
            ));
        }
        Ok(())
    }

    /// Returns the effective bearer token, honoring [`SYNC_TOKEN_ENV`] first.
    pub fn effective_token(&self) -> Option<String> {
        match std::env::var(SYNC_TOKEN_ENV) {
            Ok(value) if !value.trim().is_empty() => Some(value),
            _ => self.token.clone().filter(|value| !value.trim().is_empty()),
        }
    }
}

/// Path of `sync.json` next to the vault file.
pub fn sync_config_path(vault_path: &Path) -> PathBuf {
    vault_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join(SYNC_CONFIG_FILE))
        .unwrap_or_else(|| PathBuf::from(SYNC_CONFIG_FILE))
}

/// Loads `sync.json`; returns `None` when the file does not exist.
pub fn load_sync_config(path: &Path) -> Result<Option<SyncConfig>, SyncError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(SyncError::Io(err.to_string())),
    };
    let config: SyncConfig = serde_json::from_str(&text)
        .map_err(|err| SyncError::Config(format!("invalid sync.json: {err}")))?;
    config.validate()?;
    Ok(Some(config))
}

/// Saves `sync.json` atomically with owner-only permissions on Unix.
pub fn save_sync_config(path: &Path, config: &SyncConfig) -> Result<(), SyncError> {
    config.validate()?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| SyncError::Io(err.to_string()))?;
    }
    let bytes = serde_json::to_vec_pretty(config)
        .map_err(|err| SyncError::Config(format!("serialize sync.json: {err}")))?;
    let tmp = path.with_extension(format!("tmp-{}", Uuid::new_v4()));
    {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&tmp)
            .map_err(|err| SyncError::Io(err.to_string()))?;
        use std::io::Write as _;
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .map_err(|err| SyncError::Io(err.to_string()))?;
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(SyncError::Io(err.to_string()));
    }
    Ok(())
}

/// Errors returned by the sync client and config loader.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// Invalid local configuration.
    #[error("sync config error: {0}")]
    Config(String),
    /// Filesystem error.
    #[error("sync I/O error: {0}")]
    Io(String),
    /// Transport or unexpected HTTP error.
    #[error("sync request failed: {0}")]
    Http(String),
    /// Relay rejected the bearer token.
    #[error("relay authentication failed")]
    Auth,
    /// Optimistic concurrency conflict.
    #[error("sync conflict; remote moved to version {}", .0.version)]
    Conflict(VaultMeta),
    /// Relay returned malformed data.
    #[error("invalid relay response: {0}")]
    Protocol(String),
    /// Local vault operation failed.
    #[error("vault operation failed: {0}")]
    Vault(String),
}

/// Blocking HTTP client for the encrypted relay protocol.
pub struct SyncClient {
    base_url: String,
    token: Option<String>,
    agent: ureq::Agent,
}

impl SyncClient {
    /// Creates a client from validated config.
    pub fn new(config: &SyncConfig) -> Result<Self, SyncError> {
        config.validate()?;
        let base_url = config.relay_url.trim().trim_end_matches('/').to_string();
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build();
        Ok(Self {
            base_url,
            token: config.effective_token(),
            agent,
        })
    }

    fn request(&self, method: &str, path: &str) -> ureq::Request {
        let url = format!("{}{}", self.base_url, path);
        let mut request = match method {
            "GET" => self.agent.get(&url),
            "PUT" => self.agent.put(&url),
            _ => self.agent.request(method, &url),
        };
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        request
    }

    fn map_error(status: u16, response: ureq::Response) -> SyncError {
        if status == 401 || status == 403 {
            return SyncError::Auth;
        }
        let body = response
            .into_string()
            .unwrap_or_else(|_| String::from("<unreadable body>"));
        SyncError::Http(format!("relay returned HTTP {status}: {body}"))
    }

    fn vault_path(vault_id: Uuid) -> String {
        format!("/v1/vaults/{vault_id}")
    }

    /// Fetches the latest metadata, or `None` when the relay has no blob yet.
    pub fn fetch_meta(&self, vault_id: Uuid) -> Result<Option<VaultMeta>, SyncError> {
        match self.request("GET", &Self::vault_path(vault_id)).call() {
            Ok(response) => {
                let text = response
                    .into_string()
                    .map_err(|err| SyncError::Protocol(err.to_string()))?;
                let meta: VaultMeta = serde_json::from_str(&text)
                    .map_err(|err| SyncError::Protocol(err.to_string()))?;
                if meta.vault_id != vault_id {
                    return Err(SyncError::Protocol("vault id mismatch".to_string()));
                }
                Ok(Some(meta))
            }
            Err(ureq::Error::Status(404, _)) => Ok(None),
            Err(ureq::Error::Status(status, response)) => Err(Self::map_error(status, response)),
            Err(err) => Err(SyncError::Http(err.to_string())),
        }
    }

    /// Downloads the latest encrypted blob and its concurrency metadata.
    pub fn download_latest(&self, vault_id: Uuid) -> Result<DownloadedBlob, SyncError> {
        let path = format!("{}/blob", Self::vault_path(vault_id));
        match self.request("GET", &path).call() {
            Ok(response) => {
                let version = response
                    .header("x-av-version")
                    .and_then(|value| value.parse::<u64>().ok())
                    .ok_or_else(|| {
                        SyncError::Protocol("missing X-AV-Version header".to_string())
                    })?;
                let etag = response
                    .header("x-av-etag")
                    .or_else(|| response.header("etag"))
                    .map(|value| value.trim_matches('"').to_string())
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| SyncError::Protocol("missing ETag header".to_string()))?;
                let size = response
                    .header("content-length")
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(0);
                let mut bytes = Vec::with_capacity(size.min(MAX_BLOB_BYTES as u64) as usize);
                response
                    .into_reader()
                    .take((MAX_BLOB_BYTES + 1) as u64)
                    .read_to_end(&mut bytes)
                    .map_err(|err| SyncError::Http(err.to_string()))?;
                if bytes.len() > MAX_BLOB_BYTES {
                    return Err(SyncError::Protocol(
                        "remote blob exceeds maximum size".to_string(),
                    ));
                }
                let meta = VaultMeta {
                    vault_id,
                    version,
                    etag,
                    size: bytes.len() as u64,
                    updated_at: Utc::now(),
                };
                Ok(DownloadedBlob { meta, bytes })
            }
            Err(ureq::Error::Status(404, _)) => {
                Err(SyncError::Protocol("relay blob is missing".to_string()))
            }
            Err(ureq::Error::Status(status, response)) => Err(Self::map_error(status, response)),
            Err(err) => Err(SyncError::Http(err.to_string())),
        }
    }

    /// Uploads an encrypted envelope using optimistic concurrency.
    ///
    /// Pass `None` as `expected_etag` when creating the remote blob. When the
    /// remote changed since `expected_etag`, [`SyncError::Conflict`] carries
    /// the current remote metadata.
    pub fn put(
        &self,
        vault_id: Uuid,
        bytes: &[u8],
        expected_etag: Option<&str>,
    ) -> Result<VaultMeta, SyncError> {
        if bytes.is_empty() || bytes.len() > MAX_BLOB_BYTES {
            return Err(SyncError::Config(format!(
                "encrypted blob size {} is outside 1..={MAX_BLOB_BYTES}",
                bytes.len()
            )));
        }
        let if_match = expected_etag.unwrap_or("*");
        let request = self
            .request("PUT", &Self::vault_path(vault_id))
            .set("If-Match", if_match)
            .set("Content-Type", "application/octet-stream");
        match request.send_bytes(bytes) {
            Ok(response) => {
                let text = response
                    .into_string()
                    .map_err(|err| SyncError::Protocol(err.to_string()))?;
                serde_json::from_str(&text)
                    .map_err(|err| SyncError::Protocol(format!("invalid upload response: {err}")))
            }
            Err(ureq::Error::Status(409, response)) => {
                let text = response
                    .into_string()
                    .map_err(|err| SyncError::Protocol(err.to_string()))?;
                let meta: VaultMeta = serde_json::from_str(&text).map_err(|err| {
                    SyncError::Protocol(format!("invalid conflict response: {err}"))
                })?;
                Err(SyncError::Conflict(meta))
            }
            Err(ureq::Error::Status(status, response)) => Err(Self::map_error(status, response)),
            Err(err) => Err(SyncError::Http(err.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_and_redaction() {
        let dir = tempfile::tempdir().unwrap();
        let vault = dir.path().join("vault.avault");
        let path = sync_config_path(&vault);
        assert_eq!(path, dir.path().join("sync.json"));

        let mut config = SyncConfig {
            enabled: true,
            relay_url: "https://vault.example.com".to_string(),
            token: Some("super-secret-relay-token".to_string()),
            auto_sync: true,
            ..SyncConfig::default()
        };
        save_sync_config(&path, &config).unwrap();
        let loaded = load_sync_config(&path).unwrap().unwrap();
        assert_eq!(loaded, config);
        let debug = format!("{config:?}");
        assert!(!debug.contains("super-secret-relay-token"));
        assert!(debug.contains("redacted"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        config.relay_url = "ftp://invalid".to_string();
        assert!(config.validate().is_err());
        assert!(save_sync_config(&path, &config).is_err());
    }
}
