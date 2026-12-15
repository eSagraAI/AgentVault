//! Local IPC contract between the AgentVault desktop session and local
//! clients such as the MCP bridge and CLI.
//!
//! The transport is a per-user local endpoint (Windows named pipe or Unix
//! domain socket) carrying newline-delimited JSON messages. The desktop app is
//! the only process that owns the unlocked vault key; MCP clients never
//! receive the master password.

use std::{collections::BTreeSet, fmt};

use av_core::{
    HealthReport, Item, ItemData, ItemKind, ItemSummary, PasswordOptions, TotpConfig, totp_code,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;
use uuid::Uuid;

pub mod transport;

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
    /// Returns a single item with every secret field redacted.
    pub const GET_ITEM: &str = "get_item";
    /// Copies or inserts one secret field after user approval. The agent never
    /// receives the secret value.
    pub const USE_SECRET: &str = "use_secret";
    /// Returns aggregate health metrics (no secrets).
    pub const VAULT_HEALTH: &str = "vault_health";
    /// Lists items with pagination limit (metadata only).
    pub const LIST_ITEMS: &str = "list_items";
    /// Generates a passphrase offline.
    pub const GENERATE_PASSPHRASE: &str = "generate_passphrase";
}

/// Stable field names accepted by [`AppRequest::UseSecret`].
pub mod secret_fields {
    /// Login password.
    pub const PASSWORD: &str = "password";
    /// Current TOTP code for a login (never the raw base32 seed).
    pub const TOTP: &str = "totp";
    /// Login TOTP base32 seed (redacted field in item details; not usable by agents).
    pub const TOTP_SECRET: &str = "totp_secret";
    /// API key material.
    pub const KEY: &str = "key";
    /// Secure note body.
    pub const BODY: &str = "body";
    /// Payment card number.
    pub const CARD_NUMBER: &str = "number";
    /// Payment card security code.
    pub const CVV: &str = "cvv";
    /// SSH private key.
    pub const PRIVATE_KEY: &str = "private_key";
    /// SSH key passphrase.
    pub const PASSPHRASE: &str = "passphrase";
    /// Item notes.
    pub const NOTES: &str = "notes";
}

/// How the desktop app should deliver a secret on the agent's behalf.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SecretAction {
    /// Type the secret directly into the previously focused window.
    #[default]
    Type,
    /// Copy the secret to the clipboard with automatic clearing.
    Clipboard,
}

impl SecretAction {
    /// Stable machine-readable name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Clipboard => "clipboard",
        }
    }
}

/// Client handshake information sent on connection start.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClientHello {
    /// Protocol version the client speaks.
    pub protocol_version: u32,
    /// Human-readable client/agent name shown in approvals.
    pub client_name: String,
    /// Client process id when available.
    pub client_pid: u32,
}

/// One item field rendered in an item detail response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemField {
    /// Stable field name.
    pub name: String,
    /// Human-readable label.
    pub label: String,
    /// Field value, or `None` when the field is secret and not revealed.
    pub value: Option<String>,
    /// Whether the field is secret.
    pub secret: bool,
}

/// Redacted-by-default item detail returned by the IPC bridge.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemDetail {
    /// Item identifier.
    pub id: Uuid,
    /// Display title.
    pub title: String,
    /// Item category.
    pub kind: ItemKind,
    /// Non-secret subtitle.
    pub subtitle: Option<String>,
    /// Favorite flag.
    pub favorite: bool,
    /// Tags.
    pub tags: Vec<String>,
    /// Secret notes, only present when explicitly revealed.
    pub notes: Option<String>,
    /// Metadata fields plus redacted secret fields.
    pub fields: Vec<ItemField>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Local audit record for agent operations (never contains secret values).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentAuditEntry {
    /// Operation timestamp.
    pub timestamp: DateTime<Utc>,
    /// Client/agent name.
    pub client: String,
    /// Tool name.
    pub tool: String,
    /// Affected item id when relevant.
    pub item_id: Option<Uuid>,
    /// Outcome (`allowed`, `denied`, `expired`, `error`, `locked`).
    pub outcome: String,
}

/// Builds an item detail with every secret field redacted. No IPC response
/// ever includes secret values. Metadata strings are additionally scrubbed by
/// the defense-in-depth redactor so a credential accidentally stored as a
/// title, tag or plain field cannot cross the agent boundary.
pub fn item_detail(item: &Item) -> ItemDetail {
    let mut fields = Vec::new();
    let push_plain = |fields: &mut Vec<ItemField>, name: &str, label: &str, value: String| {
        let value = av_core::redact_text(&value);
        fields.push(ItemField {
            name: name.to_string(),
            label: label.to_string(),
            value: (!value.trim().is_empty()).then_some(value),
            secret: false,
        });
    };
    let push_secret = |fields: &mut Vec<ItemField>, name: &str, label: &str, _value: &str| {
        fields.push(ItemField {
            name: name.to_string(),
            label: label.to_string(),
            value: None,
            secret: true,
        });
    };

    match &item.data {
        ItemData::Login(login) => {
            push_plain(&mut fields, "username", "Usuario", login.username.clone());
            push_plain(&mut fields, "urls", "URL", login.urls.join(" · "));
            push_secret(
                &mut fields,
                secret_fields::PASSWORD,
                "Contraseña",
                login.password.expose(),
            );
            push_secret(
                &mut fields,
                secret_fields::TOTP_SECRET,
                "Secreto TOTP",
                login.totp_secret.as_ref().map(|s| s.expose()).unwrap_or(""),
            );
        }
        ItemData::ApiKey(api_key) => {
            push_plain(
                &mut fields,
                "provider",
                "Proveedor",
                api_key.provider.clone(),
            );
            push_plain(&mut fields, "scopes", "Scopes", api_key.scopes.join(", "));
            push_plain(
                &mut fields,
                "expires_at",
                "Caduca",
                api_key
                    .expires_at
                    .map(|value| value.to_rfc3339())
                    .unwrap_or_default(),
            );
            push_secret(
                &mut fields,
                secret_fields::KEY,
                "Clave",
                api_key.key.expose(),
            );
        }
        ItemData::SecureNote(note) => {
            push_secret(
                &mut fields,
                secret_fields::BODY,
                "Contenido",
                note.body.expose(),
            );
        }
        ItemData::CreditCard(card) => {
            push_plain(
                &mut fields,
                "cardholder",
                "Titular",
                card.cardholder.clone(),
            );
            push_plain(&mut fields, "expiry", "Caducidad", card.expiry.clone());
            push_plain(
                &mut fields,
                "issuer",
                "Emisor",
                card.issuer.clone().unwrap_or_default(),
            );
            push_plain(
                &mut fields,
                "billing_address",
                "Dirección",
                card.billing_address.clone().unwrap_or_default(),
            );
            push_secret(
                &mut fields,
                secret_fields::CARD_NUMBER,
                "Número",
                card.number.expose(),
            );
            push_secret(&mut fields, secret_fields::CVV, "CVV", card.cvv.expose());
        }
        ItemData::Identity(identity) => {
            push_plain(
                &mut fields,
                "full_name",
                "Nombre completo",
                identity.full_name.clone(),
            );
            push_plain(&mut fields, "email", "Email", identity.email.clone());
            push_plain(&mut fields, "phone", "Teléfono", identity.phone.clone());
            push_plain(
                &mut fields,
                "address",
                "Dirección",
                identity.address.clone(),
            );
            push_plain(
                &mut fields,
                "company",
                "Empresa",
                identity.company.clone().unwrap_or_default(),
            );
        }
        ItemData::SshKey(key) => {
            push_plain(
                &mut fields,
                "public_key",
                "Clave pública",
                key.public_key.clone(),
            );
            push_plain(
                &mut fields,
                "comment",
                "Comentario",
                key.comment.clone().unwrap_or_default(),
            );
            push_secret(
                &mut fields,
                secret_fields::PRIVATE_KEY,
                "Clave privada",
                key.private_key.expose(),
            );
            push_secret(
                &mut fields,
                secret_fields::PASSPHRASE,
                "Frase de paso",
                key.passphrase.as_ref().map(|s| s.expose()).unwrap_or(""),
            );
        }
    }

    ItemDetail {
        id: item.id,
        title: av_core::redact_text(&item.title),
        kind: item.kind(),
        subtitle: item.subtitle().map(|value| av_core::redact_text(&value)),
        favorite: item.favorite,
        tags: item
            .tags
            .iter()
            .map(|tag| av_core::redact_text(tag))
            .collect(),
        notes: None,
        fields,
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}

/// Extracts a secret field for internal desktop use (clipboard/insertion).
/// This value must never be serialized to an IPC response.
pub fn secret_field_value(item: &Item, field: &str) -> Option<String> {
    let value = match (&item.data, field) {
        (ItemData::Login(login), secret_fields::PASSWORD) => Some(login.password.expose()),
        (ItemData::Login(login), secret_fields::TOTP_SECRET) => {
            login.totp_secret.as_ref().map(|secret| secret.expose())
        }
        (ItemData::ApiKey(api_key), secret_fields::KEY) => Some(api_key.key.expose()),
        (ItemData::SecureNote(note), secret_fields::BODY) => Some(note.body.expose()),
        (ItemData::CreditCard(card), secret_fields::CARD_NUMBER) => Some(card.number.expose()),
        (ItemData::CreditCard(card), secret_fields::CVV) => Some(card.cvv.expose()),
        (ItemData::SshKey(key), secret_fields::PRIVATE_KEY) => Some(key.private_key.expose()),
        (ItemData::SshKey(key), secret_fields::PASSPHRASE) => {
            key.passphrase.as_ref().map(|secret| secret.expose())
        }
        (_, secret_fields::NOTES) => item.notes.as_ref().map(|notes| notes.expose()),
        _ => None,
    };
    value.filter(|value| !value.is_empty()).map(str::to_string)
}

/// Returns the list of secret field names supported by an item kind.
pub fn secret_field_names(item: &Item) -> Vec<&'static str> {
    match &item.data {
        ItemData::Login(login) => {
            let mut names = vec![secret_fields::PASSWORD];
            if login.totp_secret.is_some() {
                names.push(secret_fields::TOTP_SECRET);
            }
            names
        }
        ItemData::ApiKey(_) => vec![secret_fields::KEY],
        ItemData::SecureNote(_) => vec![secret_fields::BODY],
        ItemData::CreditCard(_) => vec![secret_fields::CARD_NUMBER, secret_fields::CVV],
        ItemData::Identity(_) => Vec::new(),
        ItemData::SshKey(key) => {
            let mut names = vec![secret_fields::PRIVATE_KEY];
            if key.passphrase.is_some() {
                names.push(secret_fields::PASSPHRASE);
            }
            names
        }
    }
}

/// Resolves a secret the desktop app may copy or insert on behalf of an
/// approved agent. Raw TOTP seeds are never usable; agents can only request
/// the current `totp` code. The returned value must never be sent back to the
/// agent in an IPC response.
pub fn usable_secret_value(item: &Item, field: &str, timestamp_secs: u64) -> Option<String> {
    if field == secret_fields::TOTP {
        let ItemData::Login(login) = &item.data else {
            return None;
        };
        let secret = login.totp_secret.as_ref()?.expose();
        return totp_code(secret, timestamp_secs, TotpConfig::default())
            .ok()
            .map(|code| code.code);
    }
    if field == secret_fields::TOTP_SECRET {
        return None;
    }
    secret_field_value(item, field)
}

/// Permission scopes an agent session may hold.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AgentScope {
    /// Read locked/unlocked status.
    VaultStatus,
    /// Search non-secret metadata (titles, usernames, tags, providers).
    VaultSearch,
    /// Copy or insert a secret on the user's behalf without exposing its value
    /// to the agent. Requires explicit time-limited approval.
    SecretUse,
    /// Create or update items. Requires an explicit user grant.
    VaultWrite,
}

impl AgentScope {
    /// Every scope, ordered from least to most sensitive.
    pub fn all() -> &'static [AgentScope] {
        &[
            AgentScope::VaultStatus,
            AgentScope::VaultSearch,
            AgentScope::SecretUse,
            AgentScope::VaultWrite,
        ]
    }

    /// Stable machine-readable name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultStatus => "vault_status",
            Self::VaultSearch => "vault_search",
            Self::SecretUse => "secret_use",
            Self::VaultWrite => "vault_write",
        }
    }

    /// Human-readable description shown in settings and approval prompts.
    pub fn description(self) -> &'static str {
        match self {
            Self::VaultStatus => "Ver si la bóveda está disponible y desbloqueada.",
            Self::VaultSearch => "Buscar elementos por metadatos que no son secretos.",
            Self::SecretUse => {
                "Copiar o insertar un secreto en tu nombre sin mostrar su valor al agente."
            }
            Self::VaultWrite => "Crear, editar o eliminar elementos.",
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
    /// Maximum lifetime of a secret-use grant in seconds.
    pub reveal_ttl_secs: u64,
}

impl Default for AgentPolicy {
    fn default() -> Self {
        // Safe default: metadata-only access; secret use is opt-in.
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
    /// Client handshake; must be the first frame on a connection.
    Hello {
        /// Protocol version spoken by the client.
        protocol_version: u32,
        /// Human-readable client/agent name.
        client_name: String,
        /// Client process id.
        client_pid: u32,
    },
    /// Status handshake.
    Status,
    /// Metadata search with optional result limit.
    SearchItems {
        /// Query string.
        query: String,
        /// Optional maximum number of results.
        limit: Option<usize>,
    },
    /// Retrieve one item. Every secret field is always redacted.
    GetItem {
        /// Item id (UUID string).
        id: String,
    },
    /// Copy or insert one secret field on the user's behalf after approval.
    /// The response never contains the secret value.
    UseSecret {
        /// Item id (UUID string).
        id: String,
        /// Stable secret field name (see [`secret_fields`]).
        field: String,
        /// Optional short purpose shown in the approval prompt.
        reason: Option<String>,
        /// Delivery action requested by the client. Defaults to direct typing.
        #[serde(default)]
        action: SecretAction,
    },
    /// Aggregate health metrics; never exposes secrets.
    VaultHealth,
    /// Locks the desktop vault and clears all temporary agent grants.
    Lock,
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
    /// Handshake accepted.
    Hello {
        /// Protocol version negotiated.
        protocol_version: u32,
    },
    /// Result for [`AppRequest::Status`].
    Status(VaultStatusPayload),
    /// Result for [`AppRequest::SearchItems`]; never contains secrets.
    Items(Vec<ItemSummary>),
    /// Result for [`AppRequest::GetItem`], always fully redacted.
    Item(ItemDetail),
    /// Result for [`AppRequest::UseSecret`]. Never contains a secret value.
    SecretUsed {
        /// Item id acted on.
        id: Uuid,
        /// Field copied or inserted.
        field: String,
        /// Action performed (`clipboard`).
        action: String,
        /// Seconds until the clipboard is cleared.
        clipboard_clear_seconds: u64,
    },
    /// Result for [`AppRequest::VaultHealth`].
    Health(HealthReport),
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
        assert!(!policy.allows(AgentScope::SecretUse));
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
            AppRequest::Hello {
                protocol_version: IPC_PROTOCOL_VERSION,
                client_name: "mcp".to_string(),
                client_pid: 42,
            },
            AppRequest::Status,
            AppRequest::SearchItems {
                query: "github".to_string(),
                limit: Some(5),
            },
            AppRequest::GetItem {
                id: "00000000-0000-0000-0000-000000000001".to_string(),
            },
            AppRequest::UseSecret {
                id: "00000000-0000-0000-0000-000000000001".to_string(),
                field: "password".to_string(),
                reason: Some("iniciar sesión en GitHub".to_string()),
                action: SecretAction::Type,
            },
            AppRequest::UseSecret {
                id: "00000000-0000-0000-0000-000000000001".to_string(),
                field: "totp".to_string(),
                reason: None,
                action: SecretAction::Clipboard,
            },
            AppRequest::Lock,
            AppRequest::VaultHealth,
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

    fn login_item() -> Item {
        let mut login = av_core::LoginData::new(
            "octocat",
            av_core::SecretString::new("super-secret-pass"),
            vec!["https://github.com".to_string()],
        );
        login.totp_secret = Some(av_core::SecretString::new("JBSWY3DPEHPK3PXP"));
        Item {
            id: Uuid::new_v4(),
            title: "GitHub".to_string(),
            favorite: true,
            tags: vec!["work".to_string()],
            notes: Some(av_core::SecretString::new("backup-code")),
            data: ItemData::Login(login),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn item_detail_always_redacts_secret_fields_and_notes() {
        let item = login_item();
        let detail = item_detail(&item);
        assert!(detail.notes.is_none());
        let password = detail
            .fields
            .iter()
            .find(|field| field.name == secret_fields::PASSWORD)
            .unwrap();
        assert!(password.secret);
        assert!(password.value.is_none());
        let totp = detail
            .fields
            .iter()
            .find(|field| field.name == secret_fields::TOTP_SECRET)
            .unwrap();
        assert!(totp.value.is_none());
        assert!(
            !serde_json::to_string(&detail)
                .unwrap()
                .contains("super-secret-pass")
        );
    }

    #[test]
    fn usable_secret_value_handles_password_and_totp_but_not_seed() {
        let item = login_item();
        assert_eq!(
            usable_secret_value(&item, secret_fields::PASSWORD, 59).as_deref(),
            Some("super-secret-pass")
        );
        let totp = usable_secret_value(&item, secret_fields::TOTP, 59).unwrap();
        assert_eq!(totp.len(), 6);
        assert!(totp.chars().all(|ch| ch.is_ascii_digit()));
        assert!(usable_secret_value(&item, secret_fields::TOTP_SECRET, 59).is_none());
        assert!(usable_secret_value(&item, "unknown", 59).is_none());
    }

    #[test]
    fn secret_used_response_never_contains_a_value_field() {
        let response = AppResponse::SecretUsed {
            id: Uuid::new_v4(),
            field: "password".to_string(),
            action: "clipboard".to_string(),
            clipboard_clear_seconds: 20,
        };
        let value = serde_json::to_value(&response).unwrap();
        let data = value.get("data").unwrap();
        assert!(data.get("value").is_none());
        assert_eq!(data["action"], "clipboard");
        assert_eq!(data["clipboard_clear_seconds"], 20);
    }
}
