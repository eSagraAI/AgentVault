use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;
use zeroize::Zeroize;

/// The plaintext schema version stored inside the encrypted payload.
pub const VAULT_SCHEMA_VERSION: u32 = 1;

/// A string that zeroizes its heap buffer on drop and never prints its contents.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct SecretString(String);

impl SecretString {
    /// Wraps a secret value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Exposes the secret. Callers must avoid logging or copying the result.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Returns true when the secret is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretString([REDACTED])")
    }
}

impl From<&str> for SecretString {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for SecretString {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl Drop for SecretString {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl Serialize for SecretString {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for SecretString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        String::deserialize(deserializer).map(Self::new)
    }
}

/// The decrypted contents of a vault.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Vault {
    /// Plaintext schema version.
    pub schema_version: u32,
    /// Stable identifier shared with the outer envelope.
    pub id: Uuid,
    /// Human-readable vault name.
    pub name: String,
    /// All encrypted items, in insertion order.
    pub items: Vec<Item>,
    /// Soft-deleted items awaiting permanent deletion or restoration.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trash: Vec<TrashedItem>,
    /// Permanent-deletion tombstones used to converge sync across devices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tombstones: Vec<Tombstone>,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp (UTC).
    pub updated_at: DateTime<Utc>,
}

impl Vault {
    /// Creates an empty vault.
    pub fn new(name: impl Into<String>) -> Self {
        let now = Utc::now();
        let name = name.into();
        let name = if name.trim().is_empty() {
            "Personal".to_string()
        } else {
            name.trim().to_string()
        };
        Self {
            schema_version: VAULT_SCHEMA_VERSION,
            id: Uuid::new_v4(),
            name,
            items: Vec::new(),
            trash: Vec::new(),
            tombstones: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }
}

/// A soft-deleted item kept in the encrypted vault until purged or restored.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrashedItem {
    /// The item payload, kept encrypted at rest with the vault.
    pub item: Item,
    /// When the item was moved to the trash (UTC).
    pub deleted_at: DateTime<Utc>,
}

/// Permanent-deletion marker synchronized between devices.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tombstone {
    /// Identifier of the purged item.
    pub id: Uuid,
    /// When the item was permanently purged (UTC).
    pub deleted_at: DateTime<Utc>,
}

/// A stored item with metadata and kind-specific encrypted fields.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Item {
    /// Stable item identifier.
    pub id: Uuid,
    /// Display title.
    pub title: String,
    /// Whether the user pinned this item.
    pub favorite: bool,
    /// Free-form tags for filtering.
    pub tags: Vec<String>,
    /// Optional secret notes (recovery codes, hints, etc.).
    pub notes: Option<SecretString>,
    /// Kind-specific payload.
    pub data: ItemData,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp (UTC).
    pub updated_at: DateTime<Utc>,
}

/// Caller-provided fields used to create or replace an item.
#[derive(Debug, Clone)]
pub struct ItemDraft {
    /// Display title.
    pub title: String,
    /// Whether the item is pinned.
    pub favorite: bool,
    /// Free-form tags.
    pub tags: Vec<String>,
    /// Optional notes.
    pub notes: Option<String>,
    /// Kind-specific payload.
    pub data: ItemData,
}

impl ItemDraft {
    /// Creates a draft with safe defaults for metadata.
    pub fn new(title: impl Into<String>, data: ItemData) -> Self {
        Self {
            title: title.into(),
            favorite: false,
            tags: Vec::new(),
            notes: None,
            data,
        }
    }
}

/// Discriminant and category of an item.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    /// Website or application login.
    Login,
    /// API key or token.
    ApiKey,
    /// Encrypted note.
    SecureNote,
    /// Payment card.
    CreditCard,
    /// Personal identity record.
    Identity,
    /// SSH key pair.
    SshKey,
}

impl ItemKind {
    /// Stable machine-readable name used by serialization, search and filters.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Login => "login",
            Self::ApiKey => "api_key",
            Self::SecureNote => "secure_note",
            Self::CreditCard => "credit_card",
            Self::Identity => "identity",
            Self::SshKey => "ssh_key",
        }
    }

    /// Every supported kind, in display order.
    pub fn all() -> &'static [ItemKind] {
        &[
            Self::Login,
            Self::ApiKey,
            Self::SecureNote,
            Self::CreditCard,
            Self::Identity,
            Self::SshKey,
        ]
    }
}

/// Kind-specific item payload. Secrets are wrapped in [`SecretString`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "fields", rename_all = "snake_case")]
pub enum ItemData {
    /// Login credentials.
    Login(LoginData),
    /// API key or access token.
    ApiKey(ApiKeyData),
    /// Encrypted free-form note.
    SecureNote(SecureNoteData),
    /// Payment card details.
    CreditCard(CreditCardData),
    /// Identity record.
    Identity(IdentityData),
    /// SSH key pair.
    SshKey(SshKeyData),
}

impl ItemData {
    /// Returns the item kind for this payload.
    pub fn kind(&self) -> ItemKind {
        match self {
            Self::Login(_) => ItemKind::Login,
            Self::ApiKey(_) => ItemKind::ApiKey,
            Self::SecureNote(_) => ItemKind::SecureNote,
            Self::CreditCard(_) => ItemKind::CreditCard,
            Self::Identity(_) => ItemKind::Identity,
            Self::SshKey(_) => ItemKind::SshKey,
        }
    }
}

/// Short alias for a redacted secret value.
pub type Secret = SecretString;

/// Login credentials.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LoginData {
    /// Username or email.
    pub username: String,
    /// Password.
    pub password: Secret,
    /// One or more URLs.
    #[serde(default)]
    pub urls: Vec<String>,
    /// Optional TOTP shared secret (base32).
    #[serde(default)]
    pub totp_secret: Option<SecretString>,
}

impl LoginData {
    /// Builds login credentials from a username, secret and URL list.
    pub fn new(username: impl Into<String>, password: Secret, urls: Vec<String>) -> Self {
        Self {
            username: username.into(),
            password,
            urls,
            totp_secret: None,
        }
    }
}

/// API key or token.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiKeyData {
    /// Service or provider name.
    pub provider: String,
    /// Secret key material.
    pub key: SecretString,
    /// Granted scopes.
    #[serde(default)]
    pub scopes: Vec<String>,
    /// Optional expiration date.
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
}

/// Encrypted note.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecureNoteData {
    /// Note body.
    pub body: SecretString,
}

/// Payment card.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreditCardData {
    /// Cardholder name.
    pub cardholder: String,
    /// Card number.
    pub number: SecretString,
    /// Expiry in MM/YY or MM/YYYY.
    pub expiry: String,
    /// Security code.
    pub cvv: SecretString,
    /// Optional issuer label.
    #[serde(default)]
    pub issuer: Option<String>,
    /// Optional billing address or notes.
    #[serde(default)]
    pub billing_address: Option<String>,
}

/// Identity attributes. Encrypted at rest with the rest of the vault.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IdentityData {
    /// Full legal name.
    pub full_name: String,
    /// Email address.
    #[serde(default)]
    pub email: String,
    /// Phone number.
    #[serde(default)]
    pub phone: String,
    /// Postal address.
    #[serde(default)]
    pub address: String,
    /// Optional company or organization.
    #[serde(default)]
    pub company: Option<String>,
}

/// SSH key pair.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SshKeyData {
    /// Public key text.
    pub public_key: String,
    /// Private key text.
    pub private_key: SecretString,
    /// Optional passphrase protecting the private key.
    #[serde(default)]
    pub passphrase: Option<SecretString>,
    /// Optional comment (fingerprint, host, etc.).
    #[serde(default)]
    pub comment: Option<String>,
}

/// Non-secret metadata safe to list, search, show or share with agents.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemSummary {
    /// Item identifier.
    pub id: Uuid,
    /// Display title.
    pub title: String,
    /// Item category.
    pub kind: ItemKind,
    /// Non-secret hint (username, provider, email, URL). Never a password or key.
    pub subtitle: Option<String>,
    /// Normalized public website host for login icons (non-secret metadata).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    /// Whether the item is pinned.
    pub favorite: bool,
    /// Tags.
    pub tags: Vec<String>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}

impl Item {
    /// Returns the item category.
    pub fn kind(&self) -> ItemKind {
        self.data.kind()
    }

    /// Builds a non-secret summary. Secrets and notes are never included.
    pub fn to_summary(&self) -> ItemSummary {
        let site = match &self.data {
            ItemData::Login(login) => crate::site::host_from_urls(&login.urls),
            _ => None,
        };
        ItemSummary {
            id: self.id,
            title: self.title.clone(),
            kind: self.kind(),
            subtitle: self.subtitle(),
            site,
            favorite: self.favorite,
            tags: self.tags.clone(),
            updated_at: self.updated_at,
        }
    }

    /// Non-secret hint derived from the item payload.
    pub fn subtitle(&self) -> Option<String> {
        let non_empty = |value: &str| {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        };

        match &self.data {
            ItemData::Login(login) => non_empty(&login.username)
                .or_else(|| login.urls.iter().find_map(|url| non_empty(url))),
            ItemData::ApiKey(api_key) => non_empty(&api_key.provider),
            ItemData::SecureNote(_) => None,
            ItemData::CreditCard(card) => {
                non_empty(&card.cardholder).or_else(|| card.issuer.as_deref().and_then(non_empty))
            }
            ItemData::Identity(identity) => {
                non_empty(&identity.email).or_else(|| non_empty(&identity.full_name))
            }
            ItemData::SshKey(key) => key
                .comment
                .as_deref()
                .and_then(non_empty)
                .or_else(|| Some("SSH key".to_string())),
        }
    }

    /// Searchable, non-secret text for local and agent metadata search.
    pub fn searchable_text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        parts.push(self.title.clone());
        parts.push(self.kind().as_str().to_string());
        parts.extend(self.tags.iter().cloned());

        match &self.data {
            ItemData::Login(login) => {
                parts.push(login.username.clone());
                parts.extend(login.urls.iter().cloned());
            }
            ItemData::ApiKey(api_key) => {
                parts.push(api_key.provider.clone());
                parts.extend(api_key.scopes.iter().cloned());
            }
            ItemData::SecureNote(_) => {}
            ItemData::CreditCard(card) => {
                parts.push(card.cardholder.clone());
                if let Some(issuer) = &card.issuer {
                    parts.push(issuer.clone());
                }
            }
            ItemData::Identity(identity) => {
                parts.push(identity.full_name.clone());
                parts.push(identity.email.clone());
                parts.push(identity.phone.clone());
                parts.push(identity.address.clone());
                if let Some(company) = &identity.company {
                    parts.push(company.clone());
                }
            }
            ItemData::SshKey(key) => {
                if let Some(comment) = &key.comment {
                    parts.push(comment.clone());
                }
            }
        }

        parts
            .into_iter()
            .filter(|part| !part.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
            .to_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_exposes_normalized_site_for_login() {
        let item = Item {
            id: Uuid::nil(),
            title: "NordVPN".to_string(),
            favorite: false,
            tags: Vec::new(),
            notes: None,
            data: ItemData::Login(LoginData::new(
                "user@example.test",
                SecretString::from("pw"),
                vec!["https://www.nordvpn.com/login".to_string()],
            )),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        assert_eq!(item.to_summary().site.as_deref(), Some("nordvpn.com"));

        let note = Item {
            data: ItemData::SecureNote(SecureNoteData {
                body: SecretString::from("note"),
            }),
            ..item
        };
        assert_eq!(note.to_summary().site, None);
    }
}
