//! Persisted remote MCP settings (`mcp.json` next to the vault).

use std::{
    fmt,
    fs::{self, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// Schema version of `mcp.json`.
pub const MCP_CONFIG_SCHEMA_VERSION: u32 = 1;
/// Default loopback port for the in-app MCP Streamable HTTP listener.
pub const DEFAULT_MCP_HTTP_PORT: u16 = 8788;
/// Default Tailscale Serve HTTPS port used to publish the local listener.
pub const DEFAULT_TAILSCALE_HTTPS_PORT: u16 = 8443;

fn default_schema_version() -> u32 {
    MCP_CONFIG_SCHEMA_VERSION
}

fn default_port() -> u16 {
    DEFAULT_MCP_HTTP_PORT
}

fn default_true() -> bool {
    true
}

/// MCP listener scope selected in Settings.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpMode {
    /// Local agents only: stdio MCP server and loopback IPC bridge.
    #[default]
    Local,
    /// Streamable HTTP MCP on loopback with mandatory bearer token, optionally
    /// published to a tailnet through `tailscale serve` or a tunnel.
    Remote,
}

/// Persisted remote MCP configuration. `token` is redacted from `Debug`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpRemoteConfig {
    /// Schema version.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Local or remote access.
    #[serde(default)]
    pub mode: McpMode,
    /// Loopback port for the HTTP MCP listener.
    #[serde(default = "default_port")]
    pub port: u16,
    /// Mandatory bearer token for remote HTTP MCP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Automatically run `tailscale serve` while remote mode is active.
    #[serde(default = "default_true")]
    pub tailscale_serve: bool,
    /// Optional Host allowlist entries for tunnels. Empty means the listener
    /// accepts any Host while still requiring the bearer token and rejecting
    /// browser Origin headers.
    #[serde(default)]
    pub allowed_hosts: Vec<String>,
}

impl Default for McpRemoteConfig {
    fn default() -> Self {
        Self {
            schema_version: MCP_CONFIG_SCHEMA_VERSION,
            mode: McpMode::Local,
            port: DEFAULT_MCP_HTTP_PORT,
            token: None,
            tailscale_serve: true,
            allowed_hosts: Vec::new(),
        }
    }
}

impl fmt::Debug for McpRemoteConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpRemoteConfig")
            .field("schema_version", &self.schema_version)
            .field("mode", &self.mode)
            .field("port", &self.port)
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .field("tailscale_serve", &self.tailscale_serve)
            .field("allowed_hosts", &self.allowed_hosts)
            .finish()
    }
}

impl McpRemoteConfig {
    /// Validates schema and port.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != MCP_CONFIG_SCHEMA_VERSION {
            return Err(format!(
                "versión de mcp.json no soportada: {}",
                self.schema_version
            ));
        }
        if self.port < 1024 {
            return Err("el puerto MCP debe ser >= 1024".to_string());
        }
        Ok(())
    }

    /// Returns the existing token or generates a new 256-bit hex token.
    pub fn ensure_token(&mut self) -> Result<String, String> {
        if let Some(token) = self.token.as_ref().filter(|token| !token.trim().is_empty()) {
            return Ok(token.clone());
        }
        let bytes = av_core::crypto::random_bytes::<32>()
            .map_err(|err| format!("no se pudo generar el token MCP: {err}"))?;
        let mut token = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            use std::fmt::Write as _;
            let _ = write!(token, "{byte:02x}");
        }
        self.token = Some(token.clone());
        Ok(token)
    }
}

/// Path of `mcp.json` next to the encrypted vault.
pub fn mcp_config_path(vault_path: &Path) -> PathBuf {
    vault_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join("mcp.json"))
        .unwrap_or_else(|| PathBuf::from("mcp.json"))
}

/// Loads `mcp.json`, returning `None` when the file does not exist.
pub fn load_mcp_config(path: &Path) -> Result<Option<McpRemoteConfig>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("no se pudo leer mcp.json: {err}")),
    };
    let config: McpRemoteConfig =
        serde_json::from_str(&text).map_err(|err| format!("mcp.json inválido: {err}"))?;
    config.validate()?;
    Ok(Some(config))
}

/// Saves `mcp.json` atomically with owner-only permissions on Unix.
pub fn save_mcp_config(path: &Path, config: &McpRemoteConfig) -> Result<(), String> {
    config.validate()?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| format!("no se pudo crear el directorio: {err}"))?;
    }
    let bytes = serde_json::to_vec_pretty(config)
        .map_err(|err| format!("no se pudo serializar mcp.json: {err}"))?;
    let tmp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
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
            .map_err(|err| format!("no se pudo escribir mcp.json: {err}"))?;
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .map_err(|err| format!("no se pudo escribir mcp.json: {err}"))?;
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("no se pudo guardar mcp.json: {err}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_generates_token_and_redacts_debug() {
        let dir = tempfile::tempdir().unwrap();
        let path = mcp_config_path(&dir.path().join("vault.avault"));
        assert_eq!(path, dir.path().join("mcp.json"));

        let mut config = McpRemoteConfig {
            mode: McpMode::Remote,
            ..McpRemoteConfig::default()
        };
        let token = config.ensure_token().unwrap();
        assert_eq!(token.len(), 64);
        assert_eq!(config.ensure_token().unwrap(), token);
        save_mcp_config(&path, &config).unwrap();
        let loaded = load_mcp_config(&path).unwrap().unwrap();
        assert_eq!(loaded, config);
        assert!(!format!("{config:?}").contains(&token));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        config.port = 80;
        assert!(config.validate().is_err());
    }
}
