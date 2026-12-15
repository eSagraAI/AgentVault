//! Plaintext import and export helpers for user-controlled backups and
//! migrations. Exports are intentionally explicit: callers must warn the user
//! before writing decrypted data to disk. Encrypted backups are the `.avault`
//! file itself.

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::{
    error::VaultError,
    model::{
        ApiKeyData, CreditCardData, IdentityData, ItemData, ItemDraft, ItemKind, LoginData,
        SecretString, SecureNoteData, SshKeyData, Vault,
    },
};

/// Format identifier for the portable plaintext JSON export.
pub const EXPORT_FORMAT: &str = "agentvault-export";
/// Current portable export version.
pub const EXPORT_VERSION: u32 = 1;

/// Portable representation of one item for plaintext JSON export.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportItem {
    /// Display title.
    pub title: String,
    /// Pinned flag.
    #[serde(default)]
    pub favorite: bool,
    /// Free-form tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Secret notes.
    #[serde(default)]
    pub notes: Option<String>,
    /// Kind-specific payload.
    pub data: ItemData,
}

/// Plaintext JSON export envelope.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultExport {
    /// Format identifier.
    pub format: String,
    /// Export version.
    pub version: u32,
    /// UTC export timestamp.
    pub exported_at: chrono::DateTime<Utc>,
    /// Vault name.
    pub vault_name: String,
    /// Exported items.
    pub items: Vec<ExportItem>,
}

/// Result of an import operation.
#[derive(Debug, Clone, Default)]
pub struct ImportResult {
    /// Importable drafts (non-secret metadata plus payloads).
    pub drafts: Vec<ItemDraft>,
    /// Number of source rows that could not be mapped.
    pub skipped: usize,
    /// Human-readable warnings (never include secret values).
    pub warnings: Vec<String>,
}

/// Column mapping for the interactive CSV import wizard. Indices refer to the
/// original header order of the CSV file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CsvMapping {
    pub title: Option<usize>,
    pub kind: Option<usize>,
    pub username: Option<usize>,
    pub secret: Option<usize>,
    pub url: Option<usize>,
    pub totp: Option<usize>,
    pub notes: Option<usize>,
    pub favorite: Option<usize>,
    pub tags: Option<usize>,
}

impl CsvMapping {
    /// Builds a mapping by matching common English/Spanish header aliases.
    pub fn detect(headers: &[String]) -> Self {
        let lower: Vec<String> = headers.iter().map(|h| h.to_ascii_lowercase()).collect();
        let find = |names: &[&str]| {
            lower
                .iter()
                .position(|header| names.iter().any(|name| header == name))
        };
        Self {
            title: find(&["title", "name", "item", "titulo", "nombre"]),
            kind: find(&["type", "kind", "tipo"]),
            username: find(&["username", "user", "login", "usuario"]),
            secret: find(&[
                "password",
                "secret",
                "body",
                "clave",
                "contrasena",
                "contraseña",
            ]),
            url: find(&["url", "website", "uri", "web"]),
            totp: find(&["totp_secret", "totp", "otpauth", "otp"]),
            notes: find(&["notes", "note", "notas"]),
            favorite: find(&["favorite", "starred", "favorito"]),
            tags: find(&["tags", "folder", "folders", "etiquetas"]),
        }
    }
}

/// Non-secret preview of a CSV file for the mapping wizard.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CsvPreview {
    /// Original headers in file order.
    pub headers: Vec<String>,
    /// First rows as raw strings.
    pub rows: Vec<Vec<String>>,
    /// Total number of data rows.
    pub total_rows: usize,
}

/// Reads CSV headers and a few preview rows without exposing anything to agents.
pub fn preview_csv(csv_text: &str, max_rows: usize) -> Result<CsvPreview, VaultError> {
    let text = csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = reader
        .headers()
        .map_err(csv_error)?
        .iter()
        .map(|header| header.trim().to_string())
        .collect();
    let mut rows = Vec::new();
    let mut total_rows = 0usize;
    for record in reader.records() {
        let record = record.map_err(csv_error)?;
        total_rows += 1;
        if rows.len() < max_rows {
            rows.push(
                record
                    .iter()
                    .map(|value| value.trim().to_string())
                    .collect(),
            );
        }
    }
    Ok(CsvPreview {
        headers,
        rows,
        total_rows,
    })
}

/// Builds the portable plaintext JSON export for a decrypted vault.
pub fn export_vault_json(vault: &Vault) -> Result<String, VaultError> {
    let export = VaultExport {
        format: EXPORT_FORMAT.to_string(),
        version: EXPORT_VERSION,
        exported_at: Utc::now(),
        vault_name: vault.name.clone(),
        items: vault
            .items
            .iter()
            .map(|item| ExportItem {
                title: item.title.clone(),
                favorite: item.favorite,
                tags: item.tags.clone(),
                notes: item.notes.as_ref().map(|notes| notes.expose().to_string()),
                data: item.data.clone(),
            })
            .collect(),
    };
    Ok(serde_json::to_string_pretty(&export)?)
}

/// Imports an AgentVault portable JSON export.
pub fn import_vault_json(json: &str) -> Result<ImportResult, VaultError> {
    let export: VaultExport = serde_json::from_str(json)
        .map_err(|err| VaultError::InvalidInput(format!("export JSON is not valid: {err}")))?;
    if export.format != EXPORT_FORMAT {
        return Err(VaultError::InvalidInput(
            "unrecognized export format".to_string(),
        ));
    }
    if export.version != EXPORT_VERSION {
        return Err(VaultError::UnsupportedVersion(export.version));
    }
    let drafts = export
        .items
        .into_iter()
        .map(|item| {
            let mut draft = ItemDraft::new(item.title, item.data);
            draft.favorite = item.favorite;
            draft.tags = item.tags;
            draft.notes = item.notes;
            draft
        })
        .collect();
    Ok(ImportResult {
        drafts,
        skipped: 0,
        warnings: Vec::new(),
    })
}

/// Exports logins and secure notes as CSV. Secrets are written in plaintext.
pub fn export_csv(vault: &Vault) -> Result<String, VaultError> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record([
            "type",
            "title",
            "username",
            "password",
            "url",
            "totp_secret",
            "notes",
            "favorite",
            "tags",
        ])
        .map_err(csv_error)?;
    for item in &vault.items {
        let (kind, username, secret_value, url, totp_secret) = match &item.data {
            ItemData::Login(login) => (
                "login",
                login.username.clone(),
                login.password.expose().to_string(),
                login.urls.first().cloned().unwrap_or_default(),
                login
                    .totp_secret
                    .as_ref()
                    .map(|secret| secret.expose().to_string())
                    .unwrap_or_default(),
            ),
            ItemData::SecureNote(note) => (
                "secure_note",
                String::new(),
                note.body.expose().to_string(),
                String::new(),
                String::new(),
            ),
            _ => continue,
        };
        writer
            .write_record([
                kind,
                item.title.as_str(),
                username.as_str(),
                secret_value.as_str(),
                url.as_str(),
                totp_secret.as_str(),
                item.notes
                    .as_ref()
                    .map(|notes| notes.expose().to_string())
                    .unwrap_or_default()
                    .as_str(),
                if item.favorite { "true" } else { "false" },
                &item.tags.join(","),
            ])
            .map_err(csv_error)?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|err| VaultError::InvalidInput(format!("could not finish CSV export: {err}")))?;
    String::from_utf8(bytes)
        .map_err(|_| VaultError::InvalidInput("CSV export is not valid UTF-8".to_string()))
}

/// Imports AgentVault or generic CSV logins/notes using auto-detected headers.
pub fn import_csv(csv_text: &str) -> Result<ImportResult, VaultError> {
    let preview = preview_csv(csv_text, 0)?;
    let mapping = CsvMapping::detect(&preview.headers);
    import_csv_with_mapping(csv_text, &mapping)
}

/// Imports a CSV file using an explicit column mapping from the wizard.
pub fn import_csv_with_mapping(
    csv_text: &str,
    mapping: &CsvMapping,
) -> Result<ImportResult, VaultError> {
    let text = csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let header_count = reader.headers().map_err(csv_error)?.len();
    let validate = |index: Option<usize>| -> Result<Option<usize>, VaultError> {
        match index {
            Some(index) if index < header_count => Ok(Some(index)),
            Some(index) => Err(VaultError::InvalidInput(format!(
                "CSV column index {index} is out of range (headers: {header_count})"
            ))),
            None => Ok(None),
        }
    };
    let idx_title = validate(mapping.title)?.ok_or_else(|| {
        VaultError::InvalidInput("CSV mapping must select a title column".to_string())
    })?;
    let idx_type = validate(mapping.kind)?;
    let idx_username = validate(mapping.username)?;
    let idx_secret = validate(mapping.secret)?;
    let idx_url = validate(mapping.url)?;
    let idx_totp = validate(mapping.totp)?;
    let idx_notes = validate(mapping.notes)?;
    let idx_favorite = validate(mapping.favorite)?;
    let idx_tags = validate(mapping.tags)?;

    let mut result = ImportResult::default();
    for record in reader.records() {
        let record = record.map_err(csv_error)?;
        let get = |index: Option<usize>| {
            index
                .and_then(|index| record.get(index))
                .map(str::trim)
                .unwrap_or_default()
                .to_string()
        };
        let title = get(Some(idx_title));
        if title.is_empty() {
            result.skipped += 1;
            continue;
        }
        let kind = get(idx_type).to_ascii_lowercase();
        let secret_value = get(idx_secret);
        let notes = get(idx_notes);
        let data = if kind == "secure_note" || kind == "note" || kind == "securenote" {
            ItemData::SecureNote(SecureNoteData {
                body: SecretString::new(secret_value),
            })
        } else {
            let username = get(idx_username);
            let url = get(idx_url);
            let totp = extract_totp_secret(&get(idx_totp));
            if username.is_empty() && secret_value.is_empty() && url.is_empty() && totp.is_none() {
                ItemData::SecureNote(SecureNoteData {
                    body: SecretString::new(notes.clone()),
                })
            } else {
                let mut login = LoginData::new(
                    username,
                    SecretString::new(secret_value),
                    if url.is_empty() {
                        Vec::new()
                    } else {
                        vec![url]
                    },
                );
                login.totp_secret = totp.map(SecretString::new);
                ItemData::Login(login)
            }
        };
        let mut draft = ItemDraft::new(title, data);
        draft.favorite = matches!(
            get(idx_favorite).to_ascii_lowercase().as_str(),
            "true" | "1" | "yes"
        );
        draft.tags = split_tags(&get(idx_tags));
        let notes_value = get(idx_notes);
        if !notes_value.is_empty() && !matches!(draft.data, ItemData::SecureNote(_)) {
            draft.notes = Some(notes_value);
        }
        result.drafts.push(draft);
    }
    Ok(result)
}

/// Minimal Bitwarden JSON structures needed for import.
#[derive(Debug, Deserialize)]
struct BitwardenExport {
    #[serde(default)]
    items: Vec<BitwardenItem>,
    #[serde(default)]
    folders: Vec<BitwardenFolder>,
}

#[derive(Debug, Deserialize)]
struct BitwardenFolder {
    id: Option<String>,
    name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BitwardenItem {
    #[serde(rename = "type")]
    kind: u8,
    name: Option<String>,
    notes: Option<String>,
    favorite: Option<bool>,
    folder_id: Option<String>,
    login: Option<BitwardenLogin>,
    card: Option<BitwardenCard>,
    identity: Option<BitwardenIdentity>,
    ssh_key: Option<BitwardenSshKey>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BitwardenLogin {
    username: Option<String>,
    password: Option<String>,
    totp: Option<String>,
    uris: Option<Vec<BitwardenUri>>,
}

#[derive(Debug, Deserialize)]
struct BitwardenUri {
    uri: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BitwardenCard {
    cardholder_name: Option<String>,
    number: Option<String>,
    exp_month: Option<String>,
    exp_year: Option<String>,
    code: Option<String>,
    brand: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BitwardenIdentity {
    first_name: Option<String>,
    last_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    address1: Option<String>,
    city: Option<String>,
    state: Option<String>,
    postal_code: Option<String>,
    company: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BitwardenSshKey {
    public_key: Option<String>,
    private_key: Option<String>,
    key_fingerprint: Option<String>,
}

/// Imports a Bitwarden JSON export (types 1-5) into drafts.
pub fn import_bitwarden_json(json: &str) -> Result<ImportResult, VaultError> {
    let export: BitwardenExport = serde_json::from_str(json)
        .map_err(|err| VaultError::InvalidInput(format!("Bitwarden JSON is not valid: {err}")))?;
    let folder_names: std::collections::HashMap<String, String> = export
        .folders
        .into_iter()
        .filter_map(|folder| Some((folder.id?, folder.name?)))
        .collect();
    let mut result = ImportResult::default();
    for item in export.items {
        let title = item.name.unwrap_or_default().trim().to_string();
        if title.is_empty() {
            result.skipped += 1;
            continue;
        }
        let data = match item.kind {
            1 => {
                let Some(login) = item.login else {
                    result.skipped += 1;
                    continue;
                };
                let urls = login
                    .uris
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|uri| uri.uri)
                    .filter(|uri| !uri.trim().is_empty())
                    .collect();
                let totp_secret = extract_totp_secret(login.totp.as_deref().unwrap_or(""));
                let mut data = LoginData::new(
                    login.username.unwrap_or_default(),
                    SecretString::new(login.password.unwrap_or_default()),
                    urls,
                );
                data.totp_secret = totp_secret.map(SecretString::new);
                ItemData::Login(data)
            }
            2 => ItemData::SecureNote(SecureNoteData {
                body: SecretString::new(item.notes.clone().unwrap_or_default()),
            }),
            3 => {
                let Some(card) = item.card else {
                    result.skipped += 1;
                    continue;
                };
                let expiry = match (card.exp_month, card.exp_year) {
                    (Some(month), Some(year)) if !month.is_empty() && !year.is_empty() => {
                        let month = month.trim_start_matches('0');
                        let month = if month.is_empty() { "0" } else { month };
                        let year = if year.len() >= 4 {
                            year
                        } else {
                            format!("{year:0>4}")
                        };
                        format!("{month:0>2}/{year}")
                    }
                    _ => String::new(),
                };
                ItemData::CreditCard(CreditCardData {
                    cardholder: card.cardholder_name.unwrap_or_default(),
                    number: SecretString::new(card.number.unwrap_or_default()),
                    expiry,
                    cvv: SecretString::new(card.code.unwrap_or_default()),
                    issuer: card.brand,
                    billing_address: None,
                })
            }
            4 => {
                let Some(identity) = item.identity else {
                    result.skipped += 1;
                    continue;
                };
                let full_name = format!(
                    "{} {}",
                    identity.first_name.unwrap_or_default(),
                    identity.last_name.unwrap_or_default()
                )
                .trim()
                .to_string();
                let address = [
                    identity.address1,
                    identity.city,
                    identity.state,
                    identity.postal_code,
                ]
                .into_iter()
                .flatten()
                .filter(|part| !part.trim().is_empty())
                .collect::<Vec<_>>()
                .join(", ");
                ItemData::Identity(IdentityData {
                    full_name,
                    email: identity.email.unwrap_or_default(),
                    phone: identity.phone.unwrap_or_default(),
                    address,
                    company: identity.company.filter(|value| !value.trim().is_empty()),
                })
            }
            5 => {
                let Some(key) = item.ssh_key else {
                    result.skipped += 1;
                    continue;
                };
                ItemData::SshKey(SshKeyData {
                    public_key: key.public_key.unwrap_or_default(),
                    private_key: SecretString::new(key.private_key.unwrap_or_default()),
                    passphrase: None,
                    comment: key.key_fingerprint,
                })
            }
            _ => {
                result.skipped += 1;
                continue;
            }
        };
        let mut draft = ItemDraft::new(title, data);
        draft.favorite = item.favorite.unwrap_or(false);
        if let Some(folder) = item
            .folder_id
            .and_then(|id| folder_names.get(&id).cloned())
            .filter(|name| !name.trim().is_empty())
        {
            draft.tags.push(folder);
        }
        if let Some(notes) = item.notes.filter(|notes| !notes.trim().is_empty())
            && !matches!(draft.data, ItemData::SecureNote(_))
        {
            draft.notes = Some(notes);
        }
        result.drafts.push(draft);
    }
    Ok(result)
}

/// Imports a 1Password CSV export (Title, Url/Website, Username, Password, OTPAuth, Notes).
pub fn import_1password_csv(csv_text: &str) -> Result<ImportResult, VaultError> {
    let text = csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers = reader
        .headers()
        .map_err(csv_error)?
        .iter()
        .map(|header| header.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let find = |names: &[&str]| {
        headers
            .iter()
            .position(|header| names.iter().any(|name| header == name))
    };
    let idx_title = find(&["title", "name"]);
    let idx_url = find(&["url", "website"]);
    let idx_username = find(&["username"]);
    let idx_password = find(&["password"]);
    let idx_totp = find(&["otpauth", "totp", "totp_secret"]);
    let idx_notes = find(&["notes", "note"]);
    let Some(idx_title) = idx_title else {
        return Err(VaultError::InvalidInput(
            "1Password CSV must include a Title column".to_string(),
        ));
    };
    let mut result = ImportResult::default();
    for record in reader.records() {
        let record = record.map_err(csv_error)?;
        let get = |index: Option<usize>| {
            index
                .and_then(|index| record.get(index))
                .map(str::trim)
                .unwrap_or_default()
                .to_string()
        };
        let title = get(Some(idx_title));
        if title.is_empty() {
            result.skipped += 1;
            continue;
        }
        let username = get(idx_username);
        let secret_value = get(idx_password);
        let url = get(idx_url);
        let notes = get(idx_notes);
        let totp = extract_totp_secret(&get(idx_totp));
        let data =
            if username.is_empty() && secret_value.is_empty() && url.is_empty() && totp.is_none() {
                ItemData::SecureNote(SecureNoteData {
                    body: SecretString::new(notes.clone()),
                })
            } else {
                let mut login = LoginData::new(
                    username,
                    SecretString::new(secret_value),
                    if url.is_empty() {
                        Vec::new()
                    } else {
                        vec![url]
                    },
                );
                login.totp_secret = totp.map(SecretString::new);
                ItemData::Login(login)
            };
        let mut draft = ItemDraft::new(title, data);
        if !notes.is_empty() && !matches!(draft.data, ItemData::SecureNote(_)) {
            draft.notes = Some(notes);
        }
        result.drafts.push(draft);
    }
    Ok(result)
}

/// Imports a Bitwarden CSV export (login/note columns).
pub fn import_bitwarden_csv(csv_text: &str) -> Result<ImportResult, VaultError> {
    let text = csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers = reader
        .headers()
        .map_err(csv_error)?
        .iter()
        .map(|header| header.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let find = |names: &[&str]| {
        headers
            .iter()
            .position(|header| names.iter().any(|name| header == name))
    };
    let idx_title = find(&["name", "title"]);
    let idx_username = find(&["login_username", "username"]);
    let idx_password = find(&["login_password", "password"]);
    let idx_uri = find(&["login_uri", "url"]);
    let idx_totp = find(&["login_totp", "totp"]);
    let idx_notes = find(&["notes"]);
    let idx_favorite = find(&["favorite"]);
    let idx_type = find(&["type"]);
    let idx_folder = find(&["folder"]);
    let Some(idx_title) = idx_title else {
        return Err(VaultError::InvalidInput(
            "Bitwarden CSV must include a Name column".to_string(),
        ));
    };
    let mut result = ImportResult::default();
    for record in reader.records() {
        let record = record.map_err(csv_error)?;
        let get = |index: Option<usize>| {
            index
                .and_then(|index| record.get(index))
                .map(str::trim)
                .unwrap_or_default()
                .to_string()
        };
        let title = get(Some(idx_title));
        if title.is_empty() {
            result.skipped += 1;
            continue;
        }
        let kind = get(idx_type).to_ascii_lowercase();
        let notes = get(idx_notes);
        let data = if kind.contains("note") {
            ItemData::SecureNote(SecureNoteData {
                body: SecretString::new(notes.clone()),
            })
        } else {
            let username = get(idx_username);
            let secret_value = get(idx_password);
            let uri = get(idx_uri);
            let totp = extract_totp_secret(&get(idx_totp));
            let mut login = LoginData::new(
                username,
                SecretString::new(secret_value),
                if uri.is_empty() {
                    Vec::new()
                } else {
                    vec![uri]
                },
            );
            login.totp_secret = totp.map(SecretString::new);
            ItemData::Login(login)
        };
        let mut draft = ItemDraft::new(title, data);
        draft.favorite = matches!(
            get(idx_favorite).to_ascii_lowercase().as_str(),
            "true" | "1"
        );
        let folder = get(idx_folder);
        if !folder.is_empty() {
            draft.tags.push(folder);
        }
        if !notes.is_empty() && !matches!(draft.data, ItemData::SecureNote(_)) {
            draft.notes = Some(notes);
        }
        result.drafts.push(draft);
    }
    Ok(result)
}

/// Imports a 1Password `.1pux` export (ZIP containing `export.data`).
///
/// The parser is intentionally tolerant: unknown categories are skipped with a
/// warning, and only non-secret warnings are produced.
pub fn import_1pux(bytes: &[u8]) -> Result<ImportResult, VaultError> {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|err| {
        VaultError::InvalidInput(format!("1PUX is not a valid ZIP archive: {err}"))
    })?;
    let data_index = (0..archive.len()).find_map(|index| {
        let file = archive.by_index(index).ok()?;
        let name = file.name().to_string();
        (name == "export.data" || name.ends_with("/export.data")).then_some(index)
    });
    let Some(data_index) = data_index else {
        return Err(VaultError::InvalidInput(
            "1PUX archive does not contain export.data".to_string(),
        ));
    };
    let mut text = String::new();
    use std::io::Read as _;
    archive
        .by_index(data_index)
        .map_err(|err| VaultError::InvalidInput(format!("could not read export.data: {err}")))?
        .read_to_string(&mut text)
        .map_err(|err| VaultError::InvalidInput(format!("export.data is not UTF-8: {err}")))?;
    let root: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| VaultError::InvalidInput(format!("export.data is not valid JSON: {err}")))?;
    let mut result = ImportResult::default();

    let accounts = root["accounts"].as_array().cloned().unwrap_or_default();
    for account in &accounts {
        let vaults = account["data"].as_array().cloned().unwrap_or_default();
        for vault in &vaults {
            let items = vault["items"].as_array().cloned().unwrap_or_default();
            for item in &items {
                parse_1pux_item(item, &mut result);
            }
        }
    }
    if accounts.is_empty() && root.get("items").is_some() {
        for item in root["items"].as_array().cloned().unwrap_or_default() {
            parse_1pux_item(&item, &mut result);
        }
    }
    Ok(result)
}

fn one_field_value(value: &serde_json::Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return (!text.is_empty()).then(|| text.to_string());
    }
    if let Some(object) = value.as_object() {
        for key in [
            "string",
            "concealed",
            "totp",
            "date",
            "url",
            "email",
            "phone",
            "creditCardNumber",
            "number",
            "cvv",
            "month",
            "year",
            "name",
            "address",
        ] {
            if let Some(inner) = object.get(key) {
                if let Some(text) = inner.as_str() {
                    if !text.is_empty() {
                        return Some(text.to_string());
                    }
                } else if let Some(number) = inner.as_i64() {
                    return Some(number.to_string());
                }
            }
        }
    }
    value
        .as_i64()
        .map(|number| number.to_string())
        .filter(|text| !text.is_empty())
}

fn parse_1pux_fields(details: &serde_json::Value) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    let mut push_fields = |list: &serde_json::Value| {
        if let Some(array) = list.as_array() {
            for field in array {
                let key = field["designation"]
                    .as_str()
                    .or_else(|| field["name"].as_str())
                    .or_else(|| field["label"].as_str())
                    .or_else(|| field["id"].as_str())
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                if key.is_empty() {
                    continue;
                }
                if let Some(value) = one_field_value(&field["value"]) {
                    fields.push((key, value));
                }
            }
        }
    };
    push_fields(&details["loginFields"]);
    if let Some(sections) = details["sections"].as_array() {
        for section in sections {
            push_fields(&section["fields"]);
        }
    }
    fields
}

fn find_1pux_field<'a>(fields: &'a [(String, String)], aliases: &[&str]) -> Option<&'a str> {
    for alias in aliases {
        if let Some((_, value)) = fields
            .iter()
            .find(|(key, value)| key == alias && !value.is_empty())
        {
            return Some(value.as_str());
        }
    }
    for alias in aliases {
        if let Some((_, value)) = fields
            .iter()
            .find(|(key, value)| key.contains(alias) && !value.is_empty())
        {
            return Some(value.as_str());
        }
    }
    None
}

fn parse_1pux_item(item: &serde_json::Value, result: &mut ImportResult) {
    let overview = &item["overview"];
    let details = &item["details"];
    let title = overview["title"].as_str().unwrap_or_default().trim();
    if title.is_empty() {
        result.skipped += 1;
        return;
    }
    let title = title.to_string();
    let category = item["categoryUuid"].as_str().unwrap_or_default();
    let notes = details["notesPlain"]
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let fields = parse_1pux_fields(details);
    let mut urls: Vec<String> = overview["urls"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|entry| {
                    entry["href"]
                        .as_str()
                        .or_else(|| entry["url"].as_str())
                        .map(str::trim)
                        .filter(|url| !url.is_empty())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(url) = overview["url"]
        .as_str()
        .map(str::trim)
        .filter(|url| !url.is_empty())
        && !urls.iter().any(|existing| existing == url)
    {
        urls.push(url.to_string());
    }
    if urls.is_empty()
        && let Some(url) = find_1pux_field(&fields, &["website", "url"]).map(str::to_string)
    {
        urls.push(url);
    }
    let tags: Vec<String> = overview["tags"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|tag| tag.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let favorite = overview["favorite"].as_bool().unwrap_or(false);
    let totp_raw = find_1pux_field(
        &fields,
        &[
            "totp",
            "otp",
            "otpauth",
            "one-time password",
            "one time password",
        ],
    )
    .and_then(extract_totp_secret);

    let has_ssh = find_1pux_field(&fields, &["private key", "public key"]).is_some();
    let has_card = find_1pux_field(&fields, &["card number", "credit card number"]).is_some();
    let has_api = find_1pux_field(
        &fields,
        &["api key", "api_key", "token", "secret key", "credential"],
    )
    .is_some();

    let kind = match category {
        "001" | "005" => "login",
        "002" => "credit_card",
        "003" => "secure_note",
        "004" => "identity",
        "013" => "ssh_key",
        _ if has_ssh => "ssh_key",
        _ if has_card => "credit_card",
        _ if has_api && find_1pux_field(&fields, &["password", "username"]).is_none() => "api_key",
        _ if find_1pux_field(&fields, &["password", "username"]).is_some() || !urls.is_empty() => {
            "login"
        }
        _ if notes.is_some() => "secure_note",
        _ => {
            result.skipped += 1;
            result.warnings.push(format!(
                "elemento omitido: {title} (categoría {category} no soportada)"
            ));
            return;
        }
    };

    let data = match kind {
        "login" => {
            let mut login = LoginData::new(
                find_1pux_field(&fields, &["username", "user", "login"]).unwrap_or_default(),
                SecretString::new(find_1pux_field(&fields, &["password"]).unwrap_or_default()),
                urls,
            );
            login.totp_secret = totp_raw.map(SecretString::new);
            ItemData::Login(login)
        }
        "credit_card" => {
            let expiry = if let Some(value) =
                find_1pux_field(&fields, &["expiry", "expiration", "expiry date"])
            {
                value.to_string()
            } else {
                let month = find_1pux_field(&fields, &["month", "expiry month"]);
                let year = find_1pux_field(&fields, &["year", "expiry year"]);
                match (month, year) {
                    (Some(month), Some(year)) => {
                        let month: u32 = month.parse().unwrap_or(0);
                        let year_short = year
                            .chars()
                            .rev()
                            .take(2)
                            .collect::<String>()
                            .chars()
                            .rev()
                            .collect::<String>();
                        if month > 0 {
                            format!("{month:02}/{year_short}")
                        } else {
                            String::new()
                        }
                    }
                    _ => String::new(),
                }
            };
            ItemData::CreditCard(CreditCardData {
                cardholder: find_1pux_field(
                    &fields,
                    &["cardholder name", "cardholder", "name on card", "titular"],
                )
                .unwrap_or_default()
                .to_string(),
                number: SecretString::new(
                    find_1pux_field(&fields, &["card number", "credit card number", "number"])
                        .unwrap_or_default(),
                ),
                expiry,
                cvv: SecretString::new(
                    find_1pux_field(&fields, &["cvv", "verification number", "security code"])
                        .unwrap_or_default(),
                ),
                issuer: find_1pux_field(&fields, &["issuer", "bank", "card type"])
                    .map(str::to_string),
                billing_address: find_1pux_field(&fields, &["billing address", "address"])
                    .map(str::to_string),
            })
        }
        "secure_note" => ItemData::SecureNote(SecureNoteData {
            body: SecretString::new(
                notes
                    .clone()
                    .or_else(|| find_1pux_field(&fields, &["notes", "body"]).map(str::to_string))
                    .unwrap_or_default(),
            ),
        }),
        "identity" => ItemData::Identity(IdentityData {
            full_name: find_1pux_field(&fields, &["full name", "name"])
                .unwrap_or_default()
                .to_string(),
            email: find_1pux_field(&fields, &["email", "e-mail"])
                .unwrap_or_default()
                .to_string(),
            phone: find_1pux_field(&fields, &["phone", "phone number"])
                .unwrap_or_default()
                .to_string(),
            address: find_1pux_field(&fields, &["address", "street address"])
                .unwrap_or_default()
                .to_string(),
            company: find_1pux_field(&fields, &["company", "organization"]).map(str::to_string),
        }),
        "ssh_key" => ItemData::SshKey(SshKeyData {
            public_key: find_1pux_field(&fields, &["public key", "public_key"])
                .unwrap_or_default()
                .to_string(),
            private_key: SecretString::new(
                find_1pux_field(&fields, &["private key", "private_key"]).unwrap_or_default(),
            ),
            passphrase: find_1pux_field(&fields, &["passphrase"]).map(SecretString::new),
            comment: find_1pux_field(&fields, &["comment", "fingerprint"]).map(str::to_string),
        }),
        "api_key" => {
            let scopes = find_1pux_field(&fields, &["scopes", "scope"])
                .map(split_tags)
                .unwrap_or_default();
            ItemData::ApiKey(ApiKeyData {
                provider: title.clone(),
                key: SecretString::new(
                    find_1pux_field(
                        &fields,
                        &["api key", "api_key", "token", "secret key", "credential"],
                    )
                    .unwrap_or_default(),
                ),
                scopes,
                expires_at: None,
            })
        }
        _ => unreachable!(),
    };

    let mut draft = ItemDraft::new(title, data);
    draft.favorite = favorite;
    draft.tags = tags;
    if !matches!(draft.data, ItemData::SecureNote(_)) {
        draft.notes = notes;
    }
    result.drafts.push(draft);
}

/// Returns the first login summary title by kind, used by tests/diagnostics.
pub fn exportable_kinds() -> &'static [ItemKind] {
    ItemKind::all()
}

fn csv_error(err: csv::Error) -> VaultError {
    VaultError::InvalidInput(format!("CSV error: {err}"))
}

fn split_tags(value: &str) -> Vec<String> {
    value
        .split([',', ';'])
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_string)
        .collect()
}

fn extract_totp_secret(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(rest) = raw.strip_prefix("otpauth://") {
        let query = rest.split_once('?').map(|(_, query)| query)?;
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=')?;
            if key.eq_ignore_ascii_case("secret") {
                let value = value.trim();
                return (!value.is_empty()).then(|| value.to_string());
            }
        }
        return None;
    }
    Some(raw.to_string())
}

/// Convenience helper used by callers that want an `ApiKeyData` draft.
pub fn api_key_draft(title: &str, provider: &str, key: &str) -> ItemDraft {
    ItemDraft::new(
        title,
        ItemData::ApiKey(ApiKeyData {
            provider: provider.to_string(),
            key: SecretString::new(key),
            scopes: Vec::new(),
            expires_at: None,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Vault;

    fn sample_vault() -> Vault {
        let mut vault = Vault::new("Personal");
        let now = Utc::now();
        vault.items.push(crate::model::Item {
            id: uuid::Uuid::new_v4(),
            title: "GitHub".to_string(),
            favorite: true,
            tags: vec!["work".to_string()],
            notes: Some(SecretString::new("recovery codes")),
            data: ItemData::Login(LoginData::new(
                "octocat",
                SecretString::new("s3cret-pass"),
                vec!["https://github.com".to_string()],
            )),
            created_at: now,
            updated_at: now,
        });
        vault.items.push(crate::model::Item {
            id: uuid::Uuid::new_v4(),
            title: "Recovery".to_string(),
            favorite: false,
            tags: Vec::new(),
            notes: None,
            data: ItemData::SecureNote(SecureNoteData {
                body: SecretString::new("backup codes"),
            }),
            created_at: now,
            updated_at: now,
        });
        vault
    }

    #[test]
    fn json_export_import_roundtrip() {
        let vault = sample_vault();
        let json = export_vault_json(&vault).unwrap();
        let result = import_vault_json(&json).unwrap();
        assert_eq!(result.drafts.len(), 2);
        assert_eq!(result.drafts[0].title, "GitHub");
        assert!(result.drafts[0].favorite);
        assert_eq!(result.drafts[0].tags, vec!["work"]);
        let ItemData::Login(login) = &result.drafts[0].data else {
            panic!("expected login");
        };
        assert_eq!(login.password.expose(), "s3cret-pass");
        let ItemData::SecureNote(note) = &result.drafts[1].data else {
            panic!("expected note");
        };
        assert_eq!(note.body.expose(), "backup codes");
    }

    #[test]
    fn csv_export_import_roundtrip() {
        let vault = sample_vault();
        let csv = export_csv(&vault).unwrap();
        let result = import_csv(&csv).unwrap();
        assert_eq!(result.drafts.len(), 2);
        let ItemData::Login(login) = &result.drafts[0].data else {
            panic!("expected login");
        };
        assert_eq!(login.username, "octocat");
        assert_eq!(login.urls, vec!["https://github.com"]);
        assert_eq!(login.password.expose(), "s3cret-pass");
        assert_eq!(result.drafts[0].tags, vec!["work"]);
        let ItemData::SecureNote(note) = &result.drafts[1].data else {
            panic!("expected note");
        };
        assert_eq!(note.body.expose(), "backup codes");
    }

    #[test]
    fn bitwarden_json_maps_login_note_and_folder() {
        let json = r#"{
          "folders": [{"id": "f1", "name": "Trabajo"}],
          "items": [
            {"type": 1, "name": "Correo", "favorite": true, "folderId": "f1",
             "notes": "personal", "login": {"username": "me@example.test",
             "password": "pw-123456", "totp": "JBSWY3DPEHPK3PXP",
             "uris": [{"uri": "https://mail.example.test"}]}},
            {"type": 2, "name": "Nota", "notes": "contenido"},
            {"type": 99, "name": "Desconocido"}
          ]
        }"#;
        let result = import_bitwarden_json(json).unwrap();
        assert_eq!(result.drafts.len(), 2);
        assert_eq!(result.skipped, 1);
        assert_eq!(result.drafts[0].tags, vec!["Trabajo"]);
        let ItemData::Login(login) = &result.drafts[0].data else {
            panic!("expected login");
        };
        assert_eq!(login.username, "me@example.test");
        assert_eq!(login.password.expose(), "pw-123456");
        assert!(login.totp_secret.is_some());
        let ItemData::SecureNote(note) = &result.drafts[1].data else {
            panic!("expected note");
        };
        assert_eq!(note.body.expose(), "contenido");
    }

    #[test]
    fn onepassword_csv_maps_login_and_notes() {
        let csv = "Title,Website,Username,Password,OTPAuth,Notes\nGitHub,https://github.com,octo,pass-123456,,nota\nSolo nota,,,,,contenido\n";
        let result = import_1password_csv(csv).unwrap();
        assert_eq!(result.drafts.len(), 2);
        let ItemData::Login(login) = &result.drafts[0].data else {
            panic!("expected login");
        };
        assert_eq!(login.username, "octo");
        assert_eq!(login.password.expose(), "pass-123456");
        let ItemData::SecureNote(note) = &result.drafts[1].data else {
            panic!("expected note");
        };
        assert_eq!(note.body.expose(), "contenido");
    }

    #[test]
    fn rejects_wrong_export_format() {
        assert!(import_vault_json(r#"{"format":"other","version":1,"items":[]}"#).is_err());
    }

    #[test]
    fn csv_mapping_wizard_previews_and_imports_custom_headers() {
        let csv = "Nombre,Usuario,Clave,Web,Etiquetas\nCorreo,me@example.test,pw-123456,https://mail.example.test,\"personal,work\"\n";
        let preview = preview_csv(csv, 5).unwrap();
        assert_eq!(
            preview.headers,
            vec!["Nombre", "Usuario", "Clave", "Web", "Etiquetas"]
        );
        assert_eq!(preview.total_rows, 1);
        let mapping = CsvMapping::detect(&preview.headers);
        assert_eq!(mapping.title, Some(0));
        assert_eq!(mapping.username, Some(1));
        assert_eq!(mapping.secret, Some(2));
        assert_eq!(mapping.url, Some(3));
        assert_eq!(mapping.tags, Some(4));
        let result = import_csv_with_mapping(csv, &mapping).unwrap();
        assert_eq!(result.drafts.len(), 1);
        let ItemData::Login(login) = &result.drafts[0].data else {
            panic!("expected login");
        };
        assert_eq!(login.username, "me@example.test");
        assert_eq!(login.password.expose(), "pw-123456");
        assert_eq!(result.drafts[0].tags, vec!["personal", "work"]);
        assert!(import_csv_with_mapping(csv, &CsvMapping::default()).is_err());
        let out_of_range = CsvMapping {
            title: Some(0),
            username: Some(99),
            ..CsvMapping::default()
        };
        assert!(import_csv_with_mapping(csv, &out_of_range).is_err());
    }

    #[test]
    fn onepux_imports_login_and_skips_unknown_items() {
        use std::io::{Cursor, Write as _};
        let json = r#"{
          "accounts": [{
            "attrs": {"name": "Cuenta", "uuid": "a1"},
            "data": [{
              "attrs": {"name": "Personal", "uuid": "v1"},
              "items": [
                {
                  "uuid": "i1",
                  "categoryUuid": "001",
                  "overview": {
                    "title": "GitHub",
                    "favorite": true,
                    "tags": ["work"],
                    "urls": [{"href": "https://github.com"}]
                  },
                  "details": {
                    "notesPlain": "2FA activo",
                    "loginFields": [
                      {"designation": "username", "value": "octocat"},
                      {"designation": "password", "value": "s3cret-pass"}
                    ],
                    "sections": [
                      {"title": "OTP", "fields": [
                        {"label": "one-time password", "value": "JBSWY3DPEHPK3PXP"}
                      ]}
                    ]
                  }
                },
                {
                  "uuid": "i2",
                  "categoryUuid": "999",
                  "overview": {"title": "Raro"},
                  "details": {}
                }
              ]
            }]
          }]
        }"#;
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("export.data", options).unwrap();
            zip.write_all(json.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        let bytes = cursor.into_inner();
        let result = import_1pux(&bytes).unwrap();
        assert_eq!(result.drafts.len(), 1);
        assert_eq!(result.skipped, 1);
        assert_eq!(result.drafts[0].title, "GitHub");
        assert!(result.drafts[0].favorite);
        assert_eq!(result.drafts[0].tags, vec!["work"]);
        let ItemData::Login(login) = &result.drafts[0].data else {
            panic!("expected login");
        };
        assert_eq!(login.username, "octocat");
        assert_eq!(login.password.expose(), "s3cret-pass");
        assert_eq!(login.urls, vec!["https://github.com"]);
        assert!(login.totp_secret.is_some());
        assert_eq!(result.drafts[0].notes.as_deref(), Some("2FA activo"));
        assert!(import_1pux(b"not a zip").is_err());
    }
}
