//! # AgentVault MCP
//!
//! Local Model Context Protocol server for AgentVault, built on the official
//! `rmcp` SDK (dual-era: current `2026-07-28` and legacy initialization-based
//! protocol revisions).
//!
//! Offline tools (`generate_password`, `generate_passphrase`) work without the
//! desktop app. Vault tools act as a bridge over the local IPC endpoint owned
//! by AgentVault Desktop; the MCP process never opens the vault or receives
//! the master password. Agents never receive stored secret values:
//! `use_secret` only asks the desktop app to copy or insert a secret after
//! explicit time-limited user approval and returns a confirmation.

/// Optional remote Streamable HTTP transport.
pub mod http;

use std::path::Path;

use av_core::{
    HealthReport, ItemSummary, PassphraseOptions, PasswordOptions, generate_passphrase,
    generate_password, redact_text, resolve_vault_path,
};
use av_ipc::{AppError, AppRequest, AppResponse, ItemDetail, SecretAction, transport::IpcClient};
use rmcp::{
    ErrorData as McpError, Json, RoleServer, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{Implementation, ServerCapabilities, ServerConfig},
    schemars::{self, JsonSchema},
    service::RequestContext,
    tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};

/// Server identity advertised during discovery/initialization.
pub const SERVER_NAME: &str = "agentvault-mcp";
/// Human-readable server title.
pub const SERVER_TITLE: &str = "AgentVault MCP";
/// Server version.
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Input for the `generate_password` tool. Omitted fields use secure defaults.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct GeneratePasswordArgs {
    /// Password length, 8-256 characters. Defaults to 24.
    #[serde(default)]
    pub length: Option<u16>,
    /// Include uppercase letters (A-Z). Defaults to true.
    #[serde(default)]
    pub uppercase: Option<bool>,
    /// Include lowercase letters (a-z). Defaults to true.
    #[serde(default)]
    pub lowercase: Option<bool>,
    /// Include digits (0-9). Defaults to true.
    #[serde(default)]
    pub digits: Option<bool>,
    /// Include symbols. Defaults to true.
    #[serde(default)]
    pub symbols: Option<bool>,
    /// Remove visually ambiguous characters (0 O o 1 l I |). Defaults to true.
    #[serde(default)]
    pub exclude_ambiguous: Option<bool>,
    /// Guarantee at least one character per enabled class. Defaults to true.
    #[serde(default)]
    pub require_each: Option<bool>,
}

impl GeneratePasswordArgs {
    fn into_options(self) -> Result<PasswordOptions, McpError> {
        let defaults = PasswordOptions::default();
        let length = self.length.map(usize::from).unwrap_or(defaults.length);
        let options = PasswordOptions {
            length,
            uppercase: self.uppercase.unwrap_or(defaults.uppercase),
            lowercase: self.lowercase.unwrap_or(defaults.lowercase),
            digits: self.digits.unwrap_or(defaults.digits),
            symbols: self.symbols.unwrap_or(defaults.symbols),
            exclude_ambiguous: self.exclude_ambiguous.unwrap_or(defaults.exclude_ambiguous),
            require_each: self.require_each.unwrap_or(defaults.require_each),
        };
        options
            .validate()
            .map_err(|err| McpError::invalid_params(err.to_string(), None))?;
        Ok(options)
    }
}

/// Input for `generate_passphrase`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct GeneratePassphraseArgs {
    /// Number of words (3-12). Defaults to 6.
    #[serde(default)]
    pub word_count: Option<u8>,
    /// Word separator. Defaults to "-".
    #[serde(default)]
    pub separator: Option<String>,
    /// Capitalize each word. Defaults to false.
    #[serde(default)]
    pub capitalize: Option<bool>,
    /// Append a random two-digit number. Defaults to false.
    #[serde(default)]
    pub include_number: Option<bool>,
}

impl GeneratePassphraseArgs {
    fn into_options(self) -> Result<PassphraseOptions, McpError> {
        let defaults = PassphraseOptions::default();
        let options = PassphraseOptions {
            word_count: self
                .word_count
                .map(usize::from)
                .unwrap_or(defaults.word_count),
            separator: self.separator.unwrap_or(defaults.separator),
            capitalize: self.capitalize.unwrap_or(defaults.capitalize),
            include_number: self.include_number.unwrap_or(defaults.include_number),
        };
        options
            .validate()
            .map_err(|err| McpError::invalid_params(err.to_string(), None))?;
        Ok(options)
    }
}

/// Input for `search_items` and `list_items`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SearchItemsArgs {
    /// Search query over non-secret metadata. Empty lists everything.
    #[serde(default)]
    pub query: Option<String>,
    /// Maximum results (1-50). Defaults to 20.
    #[serde(default)]
    pub limit: Option<u16>,
}

/// Input for `get_item`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetItemArgs {
    /// Item UUID.
    pub id: String,
}

/// Input for `use_secret`. The agent never receives the secret value: the
/// desktop app copies/inserts it after explicit user approval.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct UseSecretArgs {
    /// Item UUID.
    pub id: String,
    /// Field name: password, totp, key, body, number, cvv, private_key,
    /// passphrase or notes.
    pub field: String,
    /// Optional short purpose shown to the user in the approval prompt.
    #[serde(default)]
    pub reason: Option<String>,
    /// Delivery action: "type" (default, direct insertion into the previously
    /// focused window) or "clipboard" (explicit fallback, clears after 20 s).
    #[serde(default)]
    pub action: Option<String>,
}

/// Output of the `generate_password` tool.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GeneratePasswordOutput {
    /// Generated password. Treat as a secret.
    pub password: String,
    /// Number of characters in the password.
    pub length: usize,
    /// Estimated entropy in bits for a uniformly random password.
    pub entropy_bits: f64,
    /// Character classes included in the alphabet.
    pub character_classes: Vec<String>,
}

/// Output of the `generate_passphrase` tool.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GeneratePassphraseOutput {
    /// Generated passphrase. Treat as a secret.
    pub passphrase: String,
    /// Number of words.
    pub word_count: usize,
    /// Estimated entropy in bits.
    pub entropy_bits: f64,
}

/// Output of the `vault_status` tool.
#[derive(Debug, Serialize, JsonSchema)]
pub struct VaultStatusOutput {
    /// Whether an encrypted vault file exists at `vault_path`.
    pub vault_exists: bool,
    /// Resolved vault path (honors `AGENTVAULT_PATH`).
    pub vault_path: String,
    /// True only when an unlocked desktop session is connected.
    pub unlocked: bool,
    /// Whether the desktop session bridge is available.
    pub bridge_available: bool,
    /// Number of items when an unlocked session is connected.
    pub item_count: Option<usize>,
    /// Actionable status explanation.
    pub message: String,
}

/// Non-secret item summary exposed to agents.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ItemSummaryOutput {
    /// Item UUID.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Category.
    pub kind: String,
    /// Non-secret subtitle.
    pub subtitle: Option<String>,
    /// Favorite flag.
    pub favorite: bool,
    /// Tags.
    pub tags: Vec<String>,
    /// Last update (RFC 3339).
    pub updated_at: String,
}

impl From<ItemSummary> for ItemSummaryOutput {
    fn from(summary: ItemSummary) -> Self {
        Self {
            id: summary.id.to_string(),
            title: redact_text(&summary.title),
            kind: summary.kind.as_str().to_string(),
            subtitle: summary.subtitle.map(|value| redact_text(&value)),
            favorite: summary.favorite,
            tags: summary.tags.iter().map(|tag| redact_text(tag)).collect(),
            updated_at: summary.updated_at.to_rfc3339(),
        }
    }
}

/// Output of `search_items` / `list_items`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchItemsOutput {
    /// Matching items, metadata only.
    pub items: Vec<ItemSummaryOutput>,
    /// Number of items returned.
    pub count: usize,
}

/// One field in an item detail response.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ItemFieldOutput {
    /// Stable field name.
    pub name: String,
    /// Human-readable label.
    pub label: String,
    /// Value, or null when redacted.
    pub value: Option<String>,
    /// Whether the field is secret.
    pub secret: bool,
}

/// Output of `get_item`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GetItemOutput {
    /// Item UUID.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Category.
    pub kind: String,
    /// Non-secret subtitle.
    pub subtitle: Option<String>,
    /// Favorite flag.
    pub favorite: bool,
    /// Tags.
    pub tags: Vec<String>,
    /// Notes are never included for agents.
    pub notes: Option<String>,
    /// Item fields; secret values are always null.
    pub fields: Vec<ItemFieldOutput>,
    /// Creation timestamp (RFC 3339).
    pub created_at: String,
    /// Last update timestamp (RFC 3339).
    pub updated_at: String,
}

impl From<ItemDetail> for GetItemOutput {
    fn from(detail: ItemDetail) -> Self {
        Self {
            id: detail.id.to_string(),
            title: redact_text(&detail.title),
            kind: detail.kind.as_str().to_string(),
            subtitle: detail.subtitle.map(|value| redact_text(&value)),
            favorite: detail.favorite,
            tags: detail.tags.iter().map(|tag| redact_text(tag)).collect(),
            notes: detail.notes.map(|value| redact_text(&value)),
            fields: detail
                .fields
                .into_iter()
                .map(|field| ItemFieldOutput {
                    name: redact_text(&field.name),
                    label: redact_text(&field.label),
                    value: field.value.map(|value| redact_text(&value)),
                    secret: field.secret,
                })
                .collect(),
            created_at: detail.created_at.to_rfc3339(),
            updated_at: detail.updated_at.to_rfc3339(),
        }
    }
}

/// Output of `use_secret`. Contains no secret value.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SecretUsedOutput {
    /// Item UUID.
    pub id: String,
    /// Field that was copied or inserted.
    pub field: String,
    /// Action performed (`clipboard`).
    pub action: String,
    /// Seconds until the clipboard is cleared.
    pub clipboard_clear_seconds: u64,
    /// Human-readable confirmation.
    pub message: String,
}

/// Output of `vault_health`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct VaultHealthOutput {
    /// Number of logins analyzed.
    pub total_logins: usize,
    /// Weak passwords.
    pub weak: usize,
    /// Reused passwords.
    pub reused: usize,
    /// Old passwords.
    pub old: usize,
    /// Logins missing TOTP.
    pub missing_totp: usize,
    /// Overall score (0-100).
    pub score: u8,
}

impl From<HealthReport> for VaultHealthOutput {
    fn from(report: HealthReport) -> Self {
        Self {
            total_logins: report.total_logins,
            weak: report.weak,
            reused: report.reused,
            old: report.old,
            missing_totp: report.missing_totp,
            score: report.score,
        }
    }
}

/// Builds the offline status payload for a given vault path.
pub fn vault_status_for_path(path: &Path) -> VaultStatusOutput {
    let vault_exists = path.is_file();
    let vault_path = redact_text(&path.to_string_lossy());
    let message = if !vault_exists {
        format!(
            "No vault file found at {vault_path}. Create one in AgentVault Desktop or set AGENTVAULT_PATH."
        )
    } else {
        "Vault file found, but no unlocked session bridge is connected. Offline tools such as generate_password remain available.".to_string()
    };
    VaultStatusOutput {
        vault_exists,
        vault_path,
        unlocked: false,
        bridge_available: false,
        item_count: None,
        message,
    }
}

fn client_name() -> String {
    std::env::var("AGENTVAULT_AGENT_NAME")
        .ok()
        .map(|name| name.trim().chars().take(80).collect::<String>())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "MCP local (agentvault-mcp)".to_string())
}

fn bridge_error(error: impl std::fmt::Display) -> McpError {
    McpError::internal_error(
        redact_text(&format!(
            "AgentVault Desktop bridge unavailable: {error}. Open AgentVault Desktop and unlock the vault, then retry."
        )),
        None,
    )
}

fn response_error(error: AppError) -> McpError {
    McpError::internal_error(
        redact_text(&format!("{}: {}", error.code, error.message)),
        None,
    )
}

fn call_bridge(request: AppRequest, agent_name: &str) -> Result<AppResponse, McpError> {
    let endpoint = av_ipc::endpoint_name();
    let response = IpcClient::call(&endpoint, agent_name, &request).map_err(bridge_error)?;
    match response {
        AppResponse::Error(error) => Err(response_error(error)),
        other => Ok(other),
    }
}

async fn call_bridge_blocking(
    request: AppRequest,
    agent_name: String,
) -> Result<AppResponse, McpError> {
    tokio::task::spawn_blocking(move || call_bridge(request, &agent_name))
        .await
        .map_err(|err| {
            McpError::internal_error(redact_text(&format!("bridge task failed: {err}")), None)
        })?
}

/// The AgentVault MCP server.
#[derive(Clone)]
pub struct AgentVaultServer {
    tool_router: ToolRouter<Self>,
    remote: bool,
}

impl Default for AgentVaultServer {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentVaultServer {
    fn client_label(&self, context: &RequestContext<RoleServer>) -> String {
        let base = context
            .client_info()
            .and_then(|info| {
                let name: String = info.name.trim().chars().take(64).collect();
                if name.is_empty() {
                    return None;
                }
                let version: String = info.version.trim().chars().take(24).collect();
                Some(if version.is_empty() {
                    name
                } else {
                    format!("{name} v{version}")
                })
            })
            .unwrap_or_else(client_name);
        if self.remote {
            format!("{base} (MCP HTTP remoto)")
        } else {
            base
        }
    }
}

#[tool_router]
impl AgentVaultServer {
    /// Creates a server with all tools registered.
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
            remote: false,
        }
    }

    /// Creates a server instance exposed through the remote HTTP transport.
    pub fn remote() -> Self {
        Self {
            tool_router: Self::tool_router(),
            remote: true,
        }
    }

    /// Access to the registered tool router (used by tests and diagnostics).
    pub fn router(&self) -> &ToolRouter<Self> {
        &self.tool_router
    }

    /// Reports vault file presence and unlocked session status.
    #[tool(
        name = "vault_status",
        description = "Report whether an AgentVault vault file exists at the configured path and whether an unlocked desktop session is available for agent queries. Does not reveal secrets."
    )]
    pub fn vault_status(&self, context: RequestContext<RoleServer>) -> Json<VaultStatusOutput> {
        let path = resolve_vault_path();
        let mut output = vault_status_for_path(&path);
        if let Ok(AppResponse::Status(status)) = IpcClient::call(
            &av_ipc::endpoint_name(),
            &self.client_label(&context),
            &AppRequest::Status,
        ) {
            output.vault_exists = status.vault_exists;
            output.vault_path = redact_text(&status.vault_path);
            output.unlocked = status.unlocked;
            output.bridge_available = true;
            output.item_count = status.item_count;
            output.message = if !status.vault_exists {
                format!(
                    "No vault file found at {}. Create one in AgentVault Desktop.",
                    output.vault_path
                )
            } else if status.unlocked {
                format!(
                    "AgentVault Desktop is unlocked and connected ({} items).",
                    status.item_count.unwrap_or(0)
                )
            } else {
                "AgentVault Desktop is connected but the vault is locked. Unlock it to query items."
                    .to_string()
            };
        }
        Json(output)
    }

    /// Generates a cryptographically secure random password locally.
    #[tool(
        name = "generate_password",
        description = "Generate a cryptographically secure random password with the OS CSPRNG. Works offline and never reads or modifies the vault. Defaults: 24 characters, upper/lower/digits/symbols enabled, ambiguous characters excluded, every enabled class guaranteed."
    )]
    pub fn generate_password(
        &self,
        Parameters(args): Parameters<GeneratePasswordArgs>,
    ) -> Result<Json<GeneratePasswordOutput>, McpError> {
        let options = args.into_options()?;
        let mut character_classes = Vec::new();
        if options.lowercase {
            character_classes.push("lowercase".to_string());
        }
        if options.uppercase {
            character_classes.push("uppercase".to_string());
        }
        if options.digits {
            character_classes.push("digits".to_string());
        }
        if options.symbols {
            character_classes.push("symbols".to_string());
        }
        let generated = generate_password(&options)
            .map_err(|err| McpError::internal_error(err.to_string(), None))?;
        let value = generated.password;
        Ok(Json(GeneratePasswordOutput {
            length: value.chars().count(),
            password: value,
            entropy_bits: generated.entropy_bits,
            character_classes,
        }))
    }

    /// Generates a cryptographically secure passphrase locally.
    #[tool(
        name = "generate_passphrase",
        description = "Generate a cryptographically secure passphrase from the embedded BIP-39 English wordlist. Works offline. Defaults: 6 unique words separated by '-'."
    )]
    pub fn generate_passphrase(
        &self,
        Parameters(args): Parameters<GeneratePassphraseArgs>,
    ) -> Result<Json<GeneratePassphraseOutput>, McpError> {
        let options = args.into_options()?;
        let generated = generate_passphrase(&options)
            .map_err(|err| McpError::internal_error(err.to_string(), None))?;
        Ok(Json(GeneratePassphraseOutput {
            passphrase: generated.passphrase,
            word_count: generated.word_count,
            entropy_bits: generated.entropy_bits,
        }))
    }

    /// Searches vault metadata (titles, usernames, URLs, tags); never secrets.
    #[tool(
        name = "search_items",
        description = "Search vault items by non-secret metadata (title, username, URL, provider, tags). Requires an unlocked AgentVault Desktop session. Never returns passwords or secret fields."
    )]
    pub async fn search_items(
        &self,
        Parameters(args): Parameters<SearchItemsArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<SearchItemsOutput>, McpError> {
        let limit = args.limit.unwrap_or(20).clamp(1, 50) as usize;
        let agent = self.client_label(&context);
        let response = call_bridge_blocking(
            AppRequest::SearchItems {
                query: args.query.unwrap_or_default(),
                limit: Some(limit),
            },
            agent,
        )
        .await?;
        let AppResponse::Items(items) = response else {
            return Err(McpError::internal_error(
                "unexpected bridge response for search_items",
                None,
            ));
        };
        let items: Vec<ItemSummaryOutput> = items.into_iter().map(Into::into).collect();
        Ok(Json(SearchItemsOutput {
            count: items.len(),
            items,
        }))
    }

    /// Lists items with metadata only.
    #[tool(
        name = "list_items",
        description = "List vault items (metadata only, no secrets), up to 50 at a time. Requires an unlocked AgentVault Desktop session."
    )]
    pub async fn list_items(
        &self,
        Parameters(args): Parameters<SearchItemsArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<SearchItemsOutput>, McpError> {
        let limit = args.limit.unwrap_or(20).clamp(1, 50) as usize;
        let agent = self.client_label(&context);
        let response = call_bridge_blocking(
            AppRequest::SearchItems {
                query: String::new(),
                limit: Some(limit),
            },
            agent,
        )
        .await?;
        let AppResponse::Items(items) = response else {
            return Err(McpError::internal_error(
                "unexpected bridge response for list_items",
                None,
            ));
        };
        let items: Vec<ItemSummaryOutput> = items.into_iter().map(Into::into).collect();
        Ok(Json(SearchItemsOutput {
            count: items.len(),
            items,
        }))
    }

    /// Returns one item with every secret field redacted.
    #[tool(
        name = "get_item",
        description = "Return one item by UUID as metadata only. Secret values are always redacted and can never be read by the agent; use use_secret when the user authorizes copying or inserting a field."
    )]
    pub async fn get_item(
        &self,
        Parameters(args): Parameters<GetItemArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<GetItemOutput>, McpError> {
        let agent = self.client_label(&context);
        let response = call_bridge_blocking(AppRequest::GetItem { id: args.id }, agent).await?;
        let AppResponse::Item(detail) = response else {
            return Err(McpError::internal_error(
                "unexpected bridge response for get_item",
                None,
            ));
        };
        Ok(Json(detail.into()))
    }

    /// Copies or inserts one secret field after explicit user approval. The
    /// secret value never leaves AgentVault Desktop.
    #[tool(
        name = "use_secret",
        description = "Ask AgentVault Desktop to insert one secret field directly into the previously focused window (default action=type), or to copy it to the clipboard with automatic clearing if action=clipboard is explicitly requested. Requires explicit time-limited user approval. The tool returns only a confirmation; the agent never receives the secret value. Requires an unlocked desktop session."
    )]
    pub async fn use_secret(
        &self,
        Parameters(args): Parameters<UseSecretArgs>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<SecretUsedOutput>, McpError> {
        let agent = self.client_label(&context);
        let action = match args.action.as_deref() {
            None | Some("type") => SecretAction::Type,
            Some("clipboard") => SecretAction::Clipboard,
            Some(other) => {
                return Err(McpError::invalid_params(
                    redact_text(&format!(
                        "unsupported use_secret action '{other}' (expected 'type' or 'clipboard')"
                    )),
                    None,
                ));
            }
        };
        let response = call_bridge_blocking(
            AppRequest::UseSecret {
                id: args.id,
                field: args.field,
                reason: args.reason,
                action,
            },
            agent,
        )
        .await?;
        let AppResponse::SecretUsed {
            id,
            field,
            action,
            clipboard_clear_seconds,
        } = response
        else {
            return Err(McpError::internal_error(
                "unexpected bridge response for use_secret",
                None,
            ));
        };
        Ok(Json(SecretUsedOutput {
            id: id.to_string(),
            field,
            action: action.clone(),
            clipboard_clear_seconds,
            message: redact_text(&if action == "type" {
                "Aprobado por el usuario: el secreto se insertó directamente en la ventana destino. El agente no ha recibido el valor."
                    .to_string()
            } else {
                format!(
                    "Aprobado por el usuario: el secreto se movió al portapapeles y se borrará a los {clipboard_clear_seconds} s. El agente no ha recibido el valor."
                )
            }),
        }))
    }

    /// Returns aggregate vault health metrics without secrets.
    #[tool(
        name = "vault_health",
        description = "Return aggregate password health metrics (weak, reused, old, missing TOTP, score) without exposing any secrets. Requires an unlocked AgentVault Desktop session."
    )]
    pub async fn vault_health(
        &self,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<VaultHealthOutput>, McpError> {
        let agent = self.client_label(&context);
        let response = call_bridge_blocking(AppRequest::VaultHealth, agent).await?;
        let AppResponse::Health(report) = response else {
            return Err(McpError::internal_error(
                "unexpected bridge response for vault_health",
                None,
            ));
        };
        Ok(Json(report.into()))
    }
}

#[tool_handler]
impl ServerHandler for AgentVaultServer {
    fn get_info(&self) -> ServerConfig {
        let mut server_info = Implementation::new(SERVER_NAME, SERVER_VERSION);
        server_info.title = Some(SERVER_TITLE.to_string());
        server_info.description = Some(
            "Local MCP server for AgentVault, the agent-ready password and secret vault."
                .to_string(),
        );
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(server_info)
            .with_instructions(
                "AgentVault MCP exposes local vault tooling. generate_password and generate_passphrase work offline. Vault tools require AgentVault Desktop to be open and unlocked. Agents can read non-secret metadata, search, and read aggregate health. Stored passwords, TOTP codes, API keys, notes, card data and SSH keys are NEVER returned to agents: use use_secret to ask the user to copy or insert one field; the desktop app prompts for time-limited approval and returns only a confirmation. Prefer metadata and request only what is truly needed.",
            )
    }
}

/// Names of tools currently registered in this build.
pub fn registered_tool_names() -> Vec<&'static str> {
    vec![
        av_ipc::tools::VAULT_STATUS,
        av_ipc::tools::GENERATE_PASSWORD,
        av_ipc::tools::GENERATE_PASSPHRASE,
        av_ipc::tools::SEARCH_ITEMS,
        av_ipc::tools::LIST_ITEMS,
        av_ipc::tools::GET_ITEM,
        av_ipc::tools::USE_SECRET,
        av_ipc::tools::VAULT_HEALTH,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rmcp::handler::server::wrapper::Parameters;
    use tempfile::tempdir;

    #[test]
    fn server_advertises_expected_identity_and_tools() {
        let server = AgentVaultServer::new();
        let info = server.get_info();
        assert_eq!(info.server_info.name, SERVER_NAME);
        assert_eq!(info.server_info.version, SERVER_VERSION);
        assert!(info.capabilities.tools.is_some());
        assert!(info.instructions.is_some());

        let mut names: Vec<String> = server
            .router()
            .list_all()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect();
        names.sort();
        let mut expected: Vec<String> = registered_tool_names()
            .into_iter()
            .map(str::to_string)
            .collect();
        expected.sort();
        assert_eq!(names, expected);
        assert_eq!(names.len(), 8);
        for name in [
            "vault_status",
            "generate_password",
            "generate_passphrase",
            "search_items",
            "list_items",
            "get_item",
            "use_secret",
            "vault_health",
        ] {
            assert!(names.iter().any(|candidate| candidate == name));
        }
    }

    #[test]
    fn vault_status_reports_missing_and_existing_files() {
        let dir = tempdir().unwrap();
        let missing = dir.path().join("missing.avault");
        let missing_status = vault_status_for_path(&missing);
        assert!(!missing_status.vault_exists);
        assert!(!missing_status.unlocked);
        assert!(!missing_status.bridge_available);
        assert!(missing_status.item_count.is_none());
        assert!(missing_status.message.contains("No vault file found"));

        let existing = dir.path().join("vault.avault");
        std::fs::write(&existing, b"{}").unwrap();
        let status = vault_status_for_path(&existing);
        assert!(status.vault_exists);
        assert!(!status.unlocked);
        assert!(!status.bridge_available);
        assert!(status.message.contains("no unlocked session bridge"));
    }

    #[test]
    fn generate_password_tool_uses_defaults_and_options() {
        let server = AgentVaultServer::new();

        let Json(output) = server
            .generate_password(Parameters(GeneratePasswordArgs::default()))
            .expect("default generation succeeds");
        assert_eq!(output.length, 24);
        assert_eq!(output.password.chars().count(), 24);
        assert!(output.entropy_bits > 100.0);
        assert_eq!(
            output.character_classes,
            vec!["lowercase", "uppercase", "digits", "symbols"]
        );

        let args = GeneratePasswordArgs {
            length: Some(32),
            uppercase: Some(true),
            lowercase: Some(true),
            digits: Some(true),
            symbols: Some(false),
            exclude_ambiguous: Some(true),
            require_each: Some(true),
        };
        let Json(output) = server
            .generate_password(Parameters(args))
            .expect("custom generation succeeds");
        assert_eq!(output.length, 32);
        assert!(output.password.chars().all(|c| c.is_ascii_alphanumeric()));
        assert!(!output.character_classes.contains(&"symbols".to_string()));
    }

    #[test]
    fn generate_password_rejects_invalid_options() {
        let server = AgentVaultServer::new();
        let too_short = GeneratePasswordArgs {
            length: Some(3),
            ..GeneratePasswordArgs::default()
        };
        let error = server
            .generate_password(Parameters(too_short))
            .err()
            .expect("short length fails");
        assert_eq!(error.code, rmcp::model::ErrorCode::INVALID_PARAMS);
    }

    #[test]
    fn generate_passphrase_tool_uses_defaults_and_options() {
        let server = AgentVaultServer::new();
        let Json(output) = server
            .generate_passphrase(Parameters(GeneratePassphraseArgs::default()))
            .expect("default passphrase");
        assert_eq!(output.word_count, 6);
        assert_eq!(output.passphrase.split('-').count(), 6);
        assert!(output.entropy_bits >= 66.0);

        let error = server
            .generate_passphrase(Parameters(GeneratePassphraseArgs {
                word_count: Some(2),
                ..GeneratePassphraseArgs::default()
            }))
            .err()
            .expect("invalid word count fails");
        assert_eq!(error.code, rmcp::model::ErrorCode::INVALID_PARAMS);
    }

    #[test]
    fn response_error_redacts_secret_like_messages() {
        let jwt = concat!(
            "eyJhbGciOiJIUzI1NiJ9",
            ".",
            "eyJzdWIiOiIxMjM0NTY3ODkwIn0",
            ".",
            "signature"
        );
        let error = response_error(AppError {
            code: "failed".to_string(),
            message: format!("upstream rejected Bearer {jwt}"),
        });
        assert!(!error.message.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(error.message.contains("[REDACTED:SECRET_TOKEN]"));
    }

    #[test]
    fn item_detail_mapping_redacts_secrets_and_metadata_tokens() {
        let detail = av_ipc::item_detail(&av_core::Item {
            id: uuid::Uuid::nil(),
            title: format!("Test {}", concat!("sk-", "live-1234567890abcdef")),
            favorite: false,
            tags: vec![format!(
                "token={}",
                concat!("ghp_", "abcdefghijklmnopqrstuvwxyz123456")
            )],
            notes: Some(av_core::SecretString::new("secret note")),
            data: av_core::ItemData::Login(av_core::LoginData::new(
                "user",
                av_core::SecretString::new("pass-123456"),
                vec![],
            )),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
        let output: GetItemOutput = detail.into();
        assert!(output.notes.is_none());
        assert!(
            !output
                .title
                .contains(concat!("sk-", "live-1234567890abcdef"))
        );
        assert!(output.title.contains("[REDACTED:SECRET_TOKEN]"));
        assert!(!output.tags[0].contains(concat!("ghp_", "abcdefghijklmnopqrstuvwxyz123456")));
        assert!(output.tags[0].contains("[REDACTED:SECRET_TOKEN]"));
        let password = output
            .fields
            .iter()
            .find(|field| field.name == "password")
            .unwrap();
        assert!(password.value.is_none());
        assert!(password.secret);
    }
}
