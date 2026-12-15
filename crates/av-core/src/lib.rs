//! # AgentVault Core
//!
//! Local-first, zero-knowledge vault engine. This crate owns the domain model,
//! cryptography, encrypted file format, item operations and password generator.
//!
//! Design invariants:
//!
//! - The vault file contains only an Argon2id header and an XChaCha20-Poly1305
//!   ciphertext. Titles, usernames, URLs, notes and secrets stay encrypted.
//! - Secrets use [`model::SecretString`], which redacts `Debug` output and
//!   zeroizes memory on drop.
//! - Wrong password and tampering are indistinguishable to callers.
//! - Saves are atomic: write a sibling temp file, fsync, replace.

pub mod crypto;
pub mod error;
pub mod generator;
pub mod model;
pub mod paths;
pub mod vault;

pub use error::VaultError;
pub use generator::{GeneratedPassword, PasswordOptions, generate_password};
pub use model::{
    ApiKeyData, CreditCardData, IdentityData, Item, ItemData, ItemDraft, ItemKind, ItemSummary,
    LoginData, SecretString, SecureNoteData, SshKeyData, VAULT_SCHEMA_VERSION, Vault,
};
pub use paths::{default_data_dir, default_vault_path, resolve_vault_path};
pub use vault::{VaultSession, VaultStats};
