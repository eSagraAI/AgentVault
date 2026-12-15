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
pub mod health;
pub mod keychain;
pub mod model;
pub mod paths;
pub mod preferences;
pub mod redact;
pub mod site;
pub mod sync;
pub mod totp;
pub mod transfer;
pub mod vault;
pub mod wordlist;

pub use error::VaultError;
pub use generator::{
    GeneratedPassphrase, GeneratedPassword, MAX_PASSPHRASE_WORDS, MAX_PASSWORD_LENGTH,
    MIN_PASSPHRASE_WORDS, MIN_PASSWORD_LENGTH, PassphraseOptions, PasswordOptions,
    generate_passphrase, generate_password,
};
pub use health::{HealthReport, OLD_PASSWORD_DAYS, analyze_health, password_strength_score};
pub use keychain::{delete_vault_password, load_vault_password, store_vault_password};
pub use model::{
    ApiKeyData, CreditCardData, IdentityData, Item, ItemData, ItemDraft, ItemKind, ItemSummary,
    LoginData, Secret, SecretString, SecureNoteData, SshKeyData, Tombstone, TrashedItem,
    VAULT_SCHEMA_VERSION, Vault,
};
pub use paths::{default_data_dir, default_vault_path, resolve_vault_path};
pub use preferences::{
    AppPreferences, LanguagePreference, PREFERENCES_SCHEMA_VERSION, ThemePreference,
    load_preferences, resolve_preferences_path, save_preferences,
};
pub use redact::{REDACTED_SECRET, Redactor, redact_text};
pub use site::{host_from_url, host_from_urls, normalize_public_host, normalize_site_host};
pub use sync::{
    DEFAULT_RELAY_URL, MAX_BLOB_BYTES, SYNC_CONFIG_SCHEMA_VERSION, SYNC_TOKEN_ENV, SyncConfig,
    SyncError, SyncReport, VaultMeta, load_sync_config, save_sync_config, sync_config_path,
    sync_vault,
};
pub use totp::{TotpAlgorithm, TotpCode, TotpConfig, decode_base32, now_unix_secs, totp_code};
pub use transfer::{
    CsvMapping, CsvPreview, EXPORT_FORMAT, EXPORT_VERSION, ExportItem, ImportResult, VaultExport,
    export_csv, export_vault_json, import_1password_csv, import_1pux, import_bitwarden_csv,
    import_bitwarden_json, import_csv, import_csv_with_mapping, import_vault_json, preview_csv,
};
pub use vault::{MergeSummary, VaultSession, VaultStats};
