//! Plaintext desktop preferences stored next to the vault.
//!
//! Preferences never contain secrets. They are validated on load/save and
//! written atomically so a crash cannot leave a half-written config.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{error::VaultError, paths::resolve_vault_path};

/// Environment override for the preferences file (tests and portable setups).
pub const PREFERENCES_PATH_ENV: &str = "AGENTVAULT_PREFERENCES_PATH";
/// Current preferences schema version.
pub const PREFERENCES_SCHEMA_VERSION: u32 = 1;
/// Default auto-lock timeout in seconds (5 minutes).
pub const DEFAULT_AUTO_LOCK_SECS: u64 = 300;
/// Default trash retention in days.
pub const DEFAULT_TRASH_RETENTION_DAYS: u32 = 30;

/// Visual theme preference.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    /// Aurora Calm dark theme.
    #[default]
    Dark,
    /// Light theme.
    Light,
    /// Follow the operating system appearance.
    System,
}

/// UI language preference.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LanguagePreference {
    /// Follow the operating system locale (Spanish or English).
    #[default]
    Auto,
    /// Spanish.
    Es,
    /// English.
    En,
}

/// Non-secret desktop preferences.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppPreferences {
    /// Schema version.
    pub schema_version: u32,
    /// Auto-lock timeout in seconds; `0` disables automatic locking.
    pub auto_lock_secs: u64,
    /// Days a deleted item remains in the trash before automatic purge.
    pub trash_retention_days: u32,
    /// Theme preference.
    pub theme: ThemePreference,
    /// Minimize/disable animations.
    pub reduce_motion: bool,
    /// UI language preference.
    pub language: LanguagePreference,
    /// Allow unlocking through the OS keychain.
    pub keychain_unlock: bool,
    /// Closing the window keeps AgentVault running in the background.
    pub background_on_close: bool,
    /// Check GitHub Releases for new versions.
    pub check_updates: bool,
    /// Download and install updates automatically when detected (opt-in).
    pub auto_update: bool,
    /// Fetch website icons directly from saved login origins and cache them.
    pub fetch_site_icons: bool,
    /// Enable smart autofill from the focused browser or application.
    pub autofill_enabled: bool,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            schema_version: PREFERENCES_SCHEMA_VERSION,
            auto_lock_secs: DEFAULT_AUTO_LOCK_SECS,
            trash_retention_days: DEFAULT_TRASH_RETENTION_DAYS,
            theme: ThemePreference::Dark,
            reduce_motion: false,
            language: LanguagePreference::Auto,
            keychain_unlock: false,
            background_on_close: false,
            check_updates: true,
            auto_update: false,
            fetch_site_icons: true,
            autofill_enabled: true,
        }
    }
}

impl AppPreferences {
    /// Clamps values into supported ranges and normalizes the schema version.
    pub fn validate(&mut self) {
        self.schema_version = PREFERENCES_SCHEMA_VERSION;
        if self.auto_lock_secs != 0 && self.auto_lock_secs < 30 {
            self.auto_lock_secs = 30;
        }
        self.auto_lock_secs = self.auto_lock_secs.min(24 * 60 * 60);
        self.trash_retention_days = self.trash_retention_days.clamp(1, 365);
    }
}

/// Resolves the preferences path honoring `AGENTVAULT_PREFERENCES_PATH` and
/// otherwise placing `preferences.json` next to the resolved vault file.
pub fn resolve_preferences_path() -> PathBuf {
    if let Some(path) = std::env::var_os(PREFERENCES_PATH_ENV)
        && !path.is_empty()
    {
        return PathBuf::from(path);
    }
    let vault = resolve_vault_path();
    match vault.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join("preferences.json"),
        _ => PathBuf::from("preferences.json"),
    }
}

/// Loads preferences from disk. Missing files yield defaults; malformed files
/// return an error so callers can decide whether to surface or reset them.
pub fn load_preferences(path: &Path) -> Result<AppPreferences, VaultError> {
    if !path.exists() {
        return Ok(AppPreferences::default());
    }
    let bytes = fs::read(path)?;
    let mut prefs: AppPreferences = serde_json::from_slice(&bytes).map_err(|err| {
        VaultError::InvalidFormat(format!("preferences file is not valid JSON: {err}"))
    })?;
    prefs.validate();
    Ok(prefs)
}

/// Saves preferences atomically as pretty JSON.
pub fn save_preferences(path: &Path, preferences: &AppPreferences) -> Result<(), VaultError> {
    let mut prefs = preferences.clone();
    prefs.validate();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let serialized = serde_json::to_vec_pretty(&prefs)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("preferences.json");
    let temp_path = path.with_file_name(format!(".{file_name}.{}.tmp", Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)?;
    file.write_all(&serialized)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temp_path, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn defaults_are_safe_and_valid() {
        let prefs = AppPreferences::default();
        assert_eq!(prefs.auto_lock_secs, 300);
        assert_eq!(prefs.trash_retention_days, 30);
        assert!(!prefs.keychain_unlock);
        assert!(!prefs.background_on_close);
        assert!(prefs.check_updates);
        assert!(!prefs.auto_update);
        assert!(prefs.fetch_site_icons);
        assert!(prefs.autofill_enabled);
        assert_eq!(prefs.theme, ThemePreference::Dark);
        assert_eq!(prefs.language, LanguagePreference::Auto);
    }

    #[test]
    fn missing_file_returns_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        assert_eq!(load_preferences(&path).unwrap(), AppPreferences::default());
    }

    #[test]
    fn roundtrip_and_clamp_values() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        let mut prefs = AppPreferences {
            auto_lock_secs: 5,
            trash_retention_days: 9999,
            theme: ThemePreference::Light,
            reduce_motion: true,
            language: LanguagePreference::En,
            keychain_unlock: true,
            background_on_close: true,
            check_updates: false,
            auto_update: true,
            fetch_site_icons: false,
            autofill_enabled: false,
            ..AppPreferences::default()
        };
        save_preferences(&path, &prefs).unwrap();
        let loaded = load_preferences(&path).unwrap();
        assert_eq!(loaded.auto_lock_secs, 30);
        assert_eq!(loaded.trash_retention_days, 365);
        assert_eq!(loaded.theme, ThemePreference::Light);
        assert!(loaded.reduce_motion);
        assert_eq!(loaded.language, LanguagePreference::En);
        assert!(loaded.keychain_unlock);
        assert!(loaded.background_on_close);
        assert!(!loaded.check_updates);
        assert!(loaded.auto_update);
        assert!(!loaded.fetch_site_icons);
        assert!(!loaded.autofill_enabled);

        prefs.auto_lock_secs = 0;
        save_preferences(&path, &prefs).unwrap();
        assert_eq!(load_preferences(&path).unwrap().auto_lock_secs, 0);
    }

    #[test]
    fn malformed_file_is_rejected() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        fs::write(&path, b"not json").unwrap();
        assert!(load_preferences(&path).is_err());
    }
}
