use std::path::PathBuf;

use thiserror::Error;
use uuid::Uuid;

/// Errors returned by the AgentVault core engine.
#[derive(Debug, Error)]
pub enum VaultError {
    /// Wrong master password, corrupted ciphertext, or tampered header.
    #[error("the master password is incorrect or the vault was tampered with")]
    InvalidPassword,

    /// A new vault cannot overwrite an existing file.
    #[error("a vault already exists at {0}")]
    AlreadyExists(PathBuf),

    /// The requested vault file does not exist.
    #[error("no vault found at {0}")]
    NotFound(PathBuf),

    /// The envelope is malformed or uses an unexpected header.
    #[error("invalid vault format: {0}")]
    InvalidFormat(String),

    /// The file version or the encrypted schema version is unsupported.
    #[error("unsupported vault version: {0}")]
    UnsupportedVersion(u32),

    /// The requested item id is not present in the vault.
    #[error("item not found: {0}")]
    ItemNotFound(Uuid),

    /// Caller-provided data is invalid.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Cryptographic parameter or operation failure.
    #[error("cryptography error: {0}")]
    Crypto(String),

    /// OS keychain credential store failure.
    #[error("keychain error: {0}")]
    Keychain(String),

    /// Filesystem failure.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON encoding or decoding failure.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
