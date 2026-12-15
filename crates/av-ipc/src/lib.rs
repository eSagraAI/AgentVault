//! Local IPC contract between the AgentVault desktop session and local
//! clients such as the MCP bridge and CLI.
//!
//! The transport is a per-user local endpoint (Windows named pipe or Unix
//! domain socket) carrying newline-delimited JSON messages. The desktop app is
//! the only process that owns the unlocked vault key; MCP clients never
//! receive the master password.

use std::{collections::BTreeSet, fmt};

use av_core::PasswordOptions;
use av_core::model::ItemSummary;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

/// IPC protocol version carried by the handshake.
pub const IPC_PROTOCOL_VERSION: u32 = 1;
/// Maximum accepted frame size for a single IPC message.
pub const IPC_MAX_FRAME_BYTES: usize = 1024 * 1024;
/// Base name of the local endpoint.
pub const IPC_PIPE_NAME: &str = "agentvault-ipc-v1";

/// Stable MCP/tool identifiers shared with the bridge.
pub mod tools {
    /// Reports vault presence and session status.
    pub const VAULT_STATUS: &str = "vault_status";
    /// Generates a random password without touching the vault.
    pub const GENERATE_PASSWORD: &str = "generate_password";
    /// Searches non-secret item metadata (requires session bridge).
    pub const SEARCH_ITEMS: &str = "search_items";
    /// Returns a single item (requires session bridge and reveal grant).
    pub const GET_ITEM: &str = "get_item";
}

/// Permission scopes an agent session may hold.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AgentScope {
    /// Read locked/unlocked status.
    VaultStatus,
    /// Search non-secret metadata (titles, usernames, tags, providers).
    VaultSearch,
    /// Reveal a secret field. Requires an explicit, time-limited user grant.
    VaultReveal,
    /// Read a current TOTP code. Requires an explicit, time-limited user grant.
    TotpRead,
    /// Create or update items. Requires an explicit user grant.
    VaultWrite,
    /// Place a secret on the system clipboard. Requires an explicit grant.
    ClipboardWrite,
}

impl AgentScope {
    /// Every scope, ordered from least to most sensitive.
    pub fn all() -> &'static [AgentScope] {
        &[
            AgentScope::VaultStatus,
            AgentScope::VaultSearch,
            AgentScope::VaultReveal,
            AgentScope::TotpRead,
            AgentScope::VaultWrite,
            AgentScope::ClipboardWrite,
        ]
    }

    /// Stable machine-readable name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultStatus => "vault_status",
            Self::VaultSearch => "vault_search",
            Self::VaultReveal => "vault_reveal",
            Self::TotpRead => "totp_read",
            Self::VaultWrite => "vault_write",
            Self::ClipboardWrite => "clipboard_write",
        }
    }

    /// Human-readable description shown in settings and approval prompts.
    pub fn description(self) -> &'static str {
        match self {
            Self::VaultStatus => "Ver si la bóveda está disponible y desbloqueada.",
            Self::VaultSearch => "Buscar elementos por metadatos que no son secretos.",
            Self::VaultReveal => "Revelar contraseñas, claves o notas secretas.",
            Self::TotpRead => "Leer códigos TOTP vigentes.",
            Self::VaultWrite => "Crear, editar o eliminar elementos.",
            Self::ClipboardWrite => "Copiar secretos al portapapeles del sistema.",
        }
    }
}

impl fmt::Display for AgentScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Security policy applied to local agent access.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentPolicy {
    /// Scopes currently allowed for connected agents.
    pub scopes: BTreeSet<AgentScope>,
    /// Maximum lifetime of a reveal grant in seconds.
    pub reveal_ttl_secs: u64,
}

impl Default for AgentPolicy {
    fn default() -> Self {
        // Safe default: metadata-only access; revealing secrets is opt-in.
        Self {
            scopes: BTreeSet::from([AgentScope::VaultStatus, AgentScope::VaultSearch]),
            reveal_ttl_secs: 60,
        }
    }
}

impl AgentPolicy {
    /// Returns true when the policy grants `scope`.
    pub fn allows(&self, scope: AgentScope) -> bool {
        self.scopes.contains(&scope)
    }
}

/// Status snapshot returned by the desktop session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultStatusPayload {
    /// Whether an encrypted vault file exists at `vault_path`.
    pub vault_exists: bool,
    /// Resolved vault path.
    pub vault_path: String,
    /// Whether an unlocked session is active in the desktop app.
    pub unlocked: bool,
    /// Vault display name when unlocked.
    pub vault_name: Option<String>,
    /// Item count when unlocked.
    pub item_count: Option<usize>,
}

/// Requests sent from local clients to the desktop session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum AppRequest {
    /// Status handshake.
    Status,
    /// Metadata search with optional result limit.
    SearchItems {
        /// Query string.
        query: String,
        /// Optional maximum number of results.
        limit: Option<usize>,
    },
    /// Retrieve one item; `reveal` requires the corresponding grant.
    GetItem {
        /// Item id (UUID string).
        id: String,
        /// Whether secret fields should be revealed.
        reveal: bool,
    },
    /// Generate a password without touching the vault.
    GeneratePassword(PasswordOptions),
}

/// Structured error response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppError {
    /// Stable error code.
    pub code: String,
    /// Human-readable message.
    pub message: String,
}

/// Responses returned by the desktop session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum AppResponse {
    /// Result for [`AppRequest::Status`].
    Status(VaultStatusPayload),
    /// Result for [`AppRequest::SearchItems`]; never contains secrets.
    Items(Vec<ItemSummary>),
    /// Result for [`AppRequest::GetItem`]. The shape is finalized with the bridge.
    Item(serde_json::Value),
    /// Result for [`AppRequest::GeneratePassword`].
    GeneratedPassword {
        /// Generated secret.
        password: String,
        /// Estimated entropy in bits.
        entropy_bits: f64,
    },
    /// Error response; avoid echoing secrets.
    Error(AppError),
}

/// IPC framing error.
#[derive(Debug, Error)]
pub enum IpcError {
    /// Frame is empty or above [`IPC_MAX_FRAME_BYTES`].
    #[error("frame length is invalid (must be 1..={IPC_MAX_FRAME_BYTES} bytes)")]
    InvalidFrameLength,
    /// Newline-delimited framing forbids embedded newlines.
    #[error("message contains an embedded newline")]
    EmbeddedNewline,
    /// JSON encoding/decoding failure.
    #[error("invalid IPC JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// Encodes one newline-delimited JSON frame.
pub fn encode_message<T: Serialize>(message: &T) -> Result<Vec<u8>, IpcError> {
    let mut bytes = serde_json::to_vec(message)?;
    if bytes.is_empty() || bytes.len() > IPC_MAX_FRAME_BYTES {
        return Err(IpcError::InvalidFrameLength);
    }
    if bytes.iter().any(|byte| *byte == b'\n' || *byte == b'\r') {
        return Err(IpcError::EmbeddedNewline);
    }
    bytes.push(b'\n');
    Ok(bytes)
}

/// Decodes one newline-delimited JSON frame (with or without the trailing newline).
pub fn decode_message<T: DeserializeOwned>(line: &[u8]) -> Result<T, IpcError> {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    if line.is_empty() || line.len() > IPC_MAX_FRAME_BYTES {
        return Err(IpcError::InvalidFrameLength);
    }
    if line.iter().any(|byte| *byte == b'\n' || *byte == b'\r') {
        return Err(IpcError::EmbeddedNewline);
    }
    Ok(serde_json::from_slice(line)?)
}

/// Returns the per-user local endpoint name.
///
/// Windows uses a named pipe; Unix uses a socket inside the runtime directory
/// (or a private temp directory fallback).
pub fn endpoint_name() -> String {
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\{IPC_PIPE_NAME}")
    }
    #[cfg(not(windows))]
    {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        dir.join(format!("{IPC_PIPE_NAME}.sock"))
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_is_metadata_only() {
        let policy = AgentPolicy::default();
        assert!(policy.allows(AgentScope::VaultStatus));
        assert!(policy.allows(AgentScope::VaultSearch));
        assert!(!policy.allows(AgentScope::VaultReveal));
        assert!(!policy.allows(AgentScope::VaultWrite));
        assert_eq!(policy.reveal_ttl_secs, 60);
    }

    #[test]
    fn scopes_have_unique_stable_names() {
        let mut names = BTreeSet::new();
        for scope in AgentScope::all() {
            assert!(names.insert(scope.as_str()));
            assert!(!scope.description().is_empty());
            assert_eq!(scope.to_string(), scope.as_str());
        }
        assert_eq!(names.len(), AgentScope::all().len());
    }

    #[test]
    fn roundtrips_requests_and_responses() {
        let requests = [
            AppRequest::Status,
            AppRequest::SearchItems {
                query: "github".to_string(),
                limit: Some(5),
            },
            AppRequest::GetItem {
                id: "00000000-0000-0000-0000-000000000001".to_string(),
                reveal: false,
            },
            AppRequest::GeneratePassword(PasswordOptions::default()),
        ];
        for request in requests {
            let encoded = encode_message(&request).expect("encode");
            assert_eq!(encoded.last(), Some(&b'\n'));
            let decoded: AppRequest = decode_message(&encoded).expect("decode");
            assert_eq!(decoded, request);
        }

        let response = AppResponse::Status(VaultStatusPayload {
            vault_exists: true,
            vault_path: "C:/vault.avault".to_string(),
            unlocked: true,
            vault_name: Some("Personal".to_string()),
            item_count: Some(4),
        });
        let encoded = encode_message(&response).expect("encode");
        let decoded: AppResponse = decode_message(encoded.trim_ascii()).expect("decode");
        assert_eq!(decoded, response);
    }

    #[test]
    fn rejects_empty_and_oversized_frames() {
        assert!(matches!(
            decode_message::<AppRequest>(b""),
            Err(IpcError::InvalidFrameLength)
        ));
        assert!(matches!(
            decode_message::<AppRequest>(b"{\"method\":\"status\"}\n\n"),
            Err(IpcError::EmbeddedNewline)
        ));
        let huge = vec![b'a'; IPC_MAX_FRAME_BYTES + 1];
        assert!(matches!(
            encode_message(&String::from_utf8(huge).unwrap()),
            Err(IpcError::InvalidFrameLength)
        ));
    }

    #[test]
    fn endpoint_name_is_local() {
        let endpoint = endpoint_name();
        assert!(endpoint.contains("agentvault"));
        if cfg!(windows) {
            assert!(endpoint.starts_with(r"\\.\pipe\"));
        }
    }
}
