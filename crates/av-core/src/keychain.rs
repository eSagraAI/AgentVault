//! Optional OS keychain integration for unlocking the vault.
//!
//! The master password is only stored when the user explicitly enables the
//! keychain preference. The account name is derived from a hash of the vault
//! path so personal paths are not exposed in credential managers.
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::{error::VaultError, model::SecretString};

/// Service name used in OS credential stores.
pub const KEYCHAIN_SERVICE: &str = "AgentVault";

fn account_id(vault_path: &Path) -> String {
    let normalized = vault_path.to_string_lossy();
    let digest = Sha256::digest(normalized.as_bytes());
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("vault-unlock-{}", &hex[..24])
}

fn entry_for(vault_path: &Path) -> Result<keyring::Entry, VaultError> {
    keyring::Entry::new(KEYCHAIN_SERVICE, &account_id(vault_path))
        .map_err(|err| VaultError::Keychain(err.to_string()))
}

/// Stores the master password for the given vault in the OS keychain.
pub fn store_vault_password(vault_path: &Path, password: &str) -> Result<(), VaultError> {
    entry_for(vault_path)?
        .set_password(password)
        .map_err(|err| VaultError::Keychain(err.to_string()))
}

/// Loads the stored master password, or `None` when no credential exists.
pub fn load_vault_password(vault_path: &Path) -> Result<Option<SecretString>, VaultError> {
    match entry_for(vault_path)?.get_password() {
        Ok(password) => Ok(Some(SecretString::new(password))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(VaultError::Keychain(err.to_string())),
    }
}

/// Deletes the stored credential. Missing entries are treated as success.
pub fn delete_vault_password(vault_path: &Path) -> Result<(), VaultError> {
    match entry_for(vault_path)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(VaultError::Keychain(err.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_id_is_deterministic_and_does_not_leak_path() {
        let path = Path::new("C:/Users/alice/Secret/vault.avault");
        let id = account_id(path);
        assert!(id.starts_with("vault-unlock-"));
        assert_eq!(id.len(), "vault-unlock-".len() + 24);
        assert!(!id.contains("alice"));
        assert_eq!(id, account_id(path));
        assert_ne!(id, account_id(Path::new("D:/other/vault.avault")));
    }
}
