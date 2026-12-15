//! # AgentVault MCP
//!
//! Local Model Context Protocol server for AgentVault, built on the official
//! `rmcp` SDK (dual-era: current `2026-07-28` and legacy initialization-based
//! protocol revisions).
//!
//! This foundation build exposes offline-safe tools:
//!
//! - `vault_status`: checks vault presence and session availability.
//! - `generate_password`: local CSPRNG generation, independent of vault state.
//!
//! Vault metadata search and secret reveal tools are added once the desktop
//! session bridge (named pipe / Unix socket) lands; the desktop app remains the
//! only owner of the unlocked key and reveal operations require explicit,
//! time-limited user approval.

use std::path::Path;

use av_core::{PasswordOptions, generate_password, resolve_vault_path};
use av_ipc::tools;
use rmcp::{
    ErrorData as McpError, Json, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{Implementation, ServerCapabilities, ServerConfig},
    schemars::{self, JsonSchema},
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

/// Output of the `vault_status` tool.
#[derive(Debug, Serialize, JsonSchema)]
pub struct VaultStatusOutput {
    /// Whether an encrypted vault file exists at `vault_path`.
    pub vault_exists: bool,
    /// Resolved vault path (honors `AGENTVAULT_PATH`).
    pub vault_path: String,
    /// True only when an unlocked desktop session is connected.
    pub unlocked: bool,
    /// Whether the desktop session bridge is available in this build.
    pub bridge_available: bool,
    /// Number of items when an unlocked session is connected.
    pub item_count: Option<usize>,
    /// Actionable status explanation.
    pub message: String,
}

/// Builds the status payload for a given vault path.
pub fn vault_status_for_path(path: &Path) -> VaultStatusOutput {
    let vault_exists = path.is_file();
    let vault_path = path.to_string_lossy().into_owned();
    let message = if !vault_exists {
        format!(
            "No vault file found at {vault_path}. Create one in AgentVault Desktop or set AGENTVAULT_PATH."
        )
    } else {
        "Vault file found, but no unlocked session bridge is connected in this build. Offline tools such as generate_password remain available.".to_string()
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

/// The AgentVault MCP server.
#[derive(Clone)]
pub struct AgentVaultServer {
    tool_router: ToolRouter<Self>,
}

impl Default for AgentVaultServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router]
impl AgentVaultServer {
    /// Creates a server with all tools registered.
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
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
    pub fn vault_status(&self) -> Json<VaultStatusOutput> {
        Json(vault_status_for_path(&resolve_vault_path()))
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
                "AgentVault MCP exposes local secret tooling. `generate_password` works offline. `vault_status` checks vault presence; vault search and secret reveal require an unlocked AgentVault desktop session with explicit, time-limited user approval. Never paste secrets into logs or commit them to files.",
            )
    }
}

/// Names of tools currently registered in this build.
pub fn registered_tool_names() -> Vec<&'static str> {
    vec![tools::VAULT_STATUS, tools::GENERATE_PASSWORD]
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
        assert!(names.iter().any(|name| name == "vault_status"));
        assert!(names.iter().any(|name| name == "generate_password"));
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
}
