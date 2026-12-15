use std::path::PathBuf;

/// Name of the encrypted vault file.
pub const VAULT_FILE_NAME: &str = "vault.avault";
/// Application directory name used under the platform data directory.
pub const APP_DIR_NAME: &str = "AgentVault";
/// Environment variable that overrides the vault location for tests and power users.
pub const VAULT_PATH_ENV: &str = "AGENTVAULT_PATH";

/// Returns the per-user data directory that stores the vault.
///
/// - Windows: `%APPDATA%\AgentVault`
/// - macOS: `~/Library/Application Support/AgentVault`
/// - Linux/BSD: `$XDG_DATA_HOME/agentvault` or `~/.local/share/agentvault`
pub fn default_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join(APP_DIR_NAME);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_DIR_NAME);
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("agentvault");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("agentvault");
        }
    }

    PathBuf::from(".agentvault")
}

/// Default vault path inside [`default_data_dir`].
pub fn default_vault_path() -> PathBuf {
    default_data_dir().join(VAULT_FILE_NAME)
}

/// Resolves the vault path honoring `AGENTVAULT_PATH` and then the default location.
pub fn resolve_vault_path() -> PathBuf {
    match std::env::var_os(VAULT_PATH_ENV) {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => default_vault_path(),
    }
}
