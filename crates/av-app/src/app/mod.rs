use crate::theme::MotionExt as _;
mod agents;
mod auth;
mod autofill;
mod components;
mod editing;
mod generator;
mod import;
mod mcp_settings;
mod modal;
mod overview;
mod palette;
mod settings;
mod shell;
mod trash;

use std::{path::PathBuf, time::Duration};

use av_core::{
    AppPreferences, ItemData, ItemDraft, ItemKind, LanguagePreference, LoginData, SecretString,
    ThemePreference, VaultError, VaultSession, load_preferences, resolve_preferences_path,
    save_preferences,
};
use gpui::{
    Animation, ClipboardItem, Context, FocusHandle, KeyDownEvent, MouseButton, ObjectFit, Render,
    Window, WindowAppearance, div, img, prelude::*, px, rgb,
};
use zeroize::Zeroize;

use crate::{
    i18n::{Locale, apply_language, locale, set_locale, t},
    t_fmt, theme,
};

const STRENGTH_MIN_SCORE: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Onboarding,
    Locked,
    Unlocked,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Filter {
    Overview,
    All,
    Favorites,
    Trash,
    Kind(ItemKind),
    Agents,
}

#[derive(Clone)]
pub(crate) enum TrashConfirm {
    Item(uuid::Uuid, String),
    Empty(usize),
}

impl Filter {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Overview => t("Resumen", "Overview"),
            Self::All => t("Todos los elementos", "All items"),
            Self::Favorites => t("Favoritos", "Favorites"),
            Self::Trash => t("Papelera", "Trash"),
            Self::Kind(kind) => theme::kind_label(kind),
            Self::Agents => t("Actividad de agentes", "Agent activity"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Field {
    MasterPassword,
    ConfirmPassword,
    Search,
    ModalTitle,
    ModalInput(usize),
    ModalTags,
    ModalNotes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModalPurpose {
    Create,
    Edit(uuid::Uuid),
}

pub(crate) struct ModalInput {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) placeholder: &'static str,
    pub(crate) value: String,
    pub(crate) secret: bool,
    pub(crate) multiline: bool,
}

pub(crate) struct ItemModal {
    pub(crate) purpose: ModalPurpose,
    pub(crate) kind: ItemKind,
    pub(crate) title: String,
    pub(crate) tags: String,
    pub(crate) notes: String,
    pub(crate) fields: Vec<ModalInput>,
    pub(crate) show_secrets: bool,
    pub(crate) error: Option<String>,
}

fn modal_fields_for(kind: ItemKind) -> Vec<ModalInput> {
    let field = |key, label, placeholder, secret, multiline| ModalInput {
        key,
        label,
        placeholder,
        value: String::new(),
        secret,
        multiline,
    };
    match kind {
        ItemKind::Login => vec![
            field(
                "username",
                t("USUARIO O EMAIL", "USERNAME OR EMAIL"),
                t("tu@ejemplo.com", "you@example.com"),
                false,
                false,
            ),
            field(
                "password",
                t("CONTRASEÑA", "PASSWORD"),
                t(
                    "Genera o escribe una contraseña",
                    "Generate or type a password",
                ),
                true,
                false,
            ),
            field(
                "urls",
                t("URL (OPCIONAL)", "URL (OPTIONAL)"),
                "https://…",
                false,
                false,
            ),
            field(
                "totp_secret",
                t("SECRETO TOTP (OPCIONAL)", "TOTP SECRET (OPTIONAL)"),
                t("Base32, p. ej. JBSWY3DP…", "Base32, e.g. JBSWY3DP…"),
                true,
                false,
            ),
        ],
        ItemKind::ApiKey => vec![
            field(
                "provider",
                t("PROVEEDOR", "PROVIDER"),
                "OpenAI, Stripe…",
                false,
                false,
            ),
            field("key", t("CLAVE API", "API KEY"), "sk-…", true, false),
            field(
                "scopes",
                t("SCOPES (OPCIONAL)", "SCOPES (OPTIONAL)"),
                "chat, read:user",
                false,
                false,
            ),
            field(
                "expires_at",
                t("CADUCA (OPCIONAL)", "EXPIRES (OPTIONAL)"),
                t("AAAA-MM-DD", "YYYY-MM-DD"),
                false,
                false,
            ),
        ],
        ItemKind::SecureNote => vec![field(
            "body",
            t("CONTENIDO", "CONTENT"),
            t("Escribe la nota cifrada…", "Write the encrypted note…"),
            true,
            true,
        )],
        ItemKind::CreditCard => vec![
            field(
                "cardholder",
                t("TITULAR", "CARDHOLDER"),
                t("Nombre en la tarjeta", "Name on card"),
                false,
                false,
            ),
            field(
                "number",
                t("NÚMERO", "CARD NUMBER"),
                "•••• •••• •••• ••••",
                true,
                false,
            ),
            field(
                "expiry",
                t("CADUCIDAD", "EXPIRY"),
                t("MM/AA", "MM/YY"),
                false,
                false,
            ),
            field("cvv", "CVV", "123", true, false),
            field(
                "issuer",
                t("EMISOR (OPCIONAL)", "ISSUER (OPTIONAL)"),
                "Visa, Mastercard…",
                false,
                false,
            ),
            field(
                "billing_address",
                t(
                    "DIRECCIÓN DE FACTURACIÓN (OPCIONAL)",
                    "BILLING ADDRESS (OPTIONAL)",
                ),
                t("Calle, ciudad, país", "Street, city, country"),
                false,
                true,
            ),
        ],
        ItemKind::Identity => vec![
            field(
                "full_name",
                t("NOMBRE COMPLETO", "FULL NAME"),
                t("Nombre y apellidos", "First and last name"),
                false,
                false,
            ),
            field(
                "email",
                "EMAIL",
                t("tu@ejemplo.com", "you@example.com"),
                false,
                false,
            ),
            field("phone", t("TELÉFONO", "PHONE"), "+34…", false, false),
            field(
                "address",
                t("DIRECCIÓN", "ADDRESS"),
                t("Calle, ciudad, país", "Street, city, country"),
                false,
                true,
            ),
            field(
                "company",
                t("EMPRESA (OPCIONAL)", "COMPANY (OPTIONAL)"),
                t("Organización", "Organization"),
                false,
                false,
            ),
        ],
        ItemKind::SshKey => vec![
            field(
                "public_key",
                t("CLAVE PÚBLICA", "PUBLIC KEY"),
                "ssh-ed25519 AAAA…",
                false,
                true,
            ),
            field(
                "private_key",
                t("CLAVE PRIVADA", "PRIVATE KEY"),
                concat!("-----BEGIN ", "OPENSSH PRIVATE KEY-----"),
                true,
                true,
            ),
            field(
                "passphrase",
                t("FRASE DE PASO (OPCIONAL)", "PASSPHRASE (OPTIONAL)"),
                t("Passphrase de la clave", "Key passphrase"),
                true,
                false,
            ),
            field(
                "comment",
                t("COMENTARIO (OPCIONAL)", "COMMENT (OPTIONAL)"),
                t("Fingerprint, host…", "Fingerprint, host…"),
                false,
                false,
            ),
        ],
    }
}

impl ItemModal {
    pub(crate) fn new(kind: ItemKind) -> Self {
        Self {
            purpose: ModalPurpose::Create,
            kind,
            title: String::new(),
            tags: String::new(),
            notes: String::new(),
            fields: modal_fields_for(kind),
            show_secrets: false,
            error: None,
        }
    }

    pub(crate) fn from_item(item: &av_core::Item) -> Self {
        let mut modal = Self::new(item.kind());
        modal.purpose = ModalPurpose::Edit(item.id);
        modal.title = item.title.clone();
        modal.tags = item.tags.join(", ");
        modal.notes = item
            .notes
            .as_ref()
            .map(|notes| notes.expose().to_string())
            .unwrap_or_default();
        let set = |fields: &mut [ModalInput], key: &str, value: String| {
            if let Some(field) = fields.iter_mut().find(|field| field.key == key) {
                field.value = value;
            }
        };
        match &item.data {
            ItemData::Login(data) => {
                set(&mut modal.fields, "username", data.username.clone());
                set(
                    &mut modal.fields,
                    "password",
                    data.password.expose().to_string(),
                );
                set(&mut modal.fields, "urls", data.urls.join(", "));
                set(
                    &mut modal.fields,
                    "totp_secret",
                    data.totp_secret
                        .as_ref()
                        .map(|secret| secret.expose().to_string())
                        .unwrap_or_default(),
                );
            }
            ItemData::ApiKey(data) => {
                set(&mut modal.fields, "provider", data.provider.clone());
                set(&mut modal.fields, "key", data.key.expose().to_string());
                set(&mut modal.fields, "scopes", data.scopes.join(", "));
                set(
                    &mut modal.fields,
                    "expires_at",
                    data.expires_at
                        .map(|value| value.format("%Y-%m-%d").to_string())
                        .unwrap_or_default(),
                );
            }
            ItemData::SecureNote(data) => {
                set(&mut modal.fields, "body", data.body.expose().to_string());
            }
            ItemData::CreditCard(data) => {
                set(&mut modal.fields, "cardholder", data.cardholder.clone());
                set(
                    &mut modal.fields,
                    "number",
                    data.number.expose().to_string(),
                );
                set(&mut modal.fields, "expiry", data.expiry.clone());
                set(&mut modal.fields, "cvv", data.cvv.expose().to_string());
                set(
                    &mut modal.fields,
                    "issuer",
                    data.issuer.clone().unwrap_or_default(),
                );
                set(
                    &mut modal.fields,
                    "billing_address",
                    data.billing_address.clone().unwrap_or_default(),
                );
            }
            ItemData::Identity(data) => {
                set(&mut modal.fields, "full_name", data.full_name.clone());
                set(&mut modal.fields, "email", data.email.clone());
                set(&mut modal.fields, "phone", data.phone.clone());
                set(&mut modal.fields, "address", data.address.clone());
                set(
                    &mut modal.fields,
                    "company",
                    data.company.clone().unwrap_or_default(),
                );
            }
            ItemData::SshKey(data) => {
                set(&mut modal.fields, "public_key", data.public_key.clone());
                set(
                    &mut modal.fields,
                    "private_key",
                    data.private_key.expose().to_string(),
                );
                set(
                    &mut modal.fields,
                    "passphrase",
                    data.passphrase
                        .as_ref()
                        .map(|secret| secret.expose().to_string())
                        .unwrap_or_default(),
                );
                set(
                    &mut modal.fields,
                    "comment",
                    data.comment.clone().unwrap_or_default(),
                );
            }
        }
        modal
    }

    pub(crate) fn value(&self, key: &str) -> &str {
        self.fields
            .iter()
            .find(|field| field.key == key)
            .map(|field| field.value.as_str())
            .unwrap_or("")
    }

    pub(crate) fn set_kind(&mut self, kind: ItemKind) {
        if self.purpose != ModalPurpose::Create || self.kind == kind {
            return;
        }
        self.kind = kind;
        self.fields = modal_fields_for(kind);
        self.show_secrets = false;
        self.error = None;
    }

    pub(crate) fn is_multiline_field(&self, field: Field) -> bool {
        match field {
            Field::ModalNotes => true,
            Field::ModalInput(index) => self.fields.get(index).is_some_and(|field| field.multiline),
            _ => false,
        }
    }

    pub(crate) fn next_focus(&self, current: Field, backward: bool) -> Field {
        let mut order = vec![Field::ModalTitle];
        order.extend((0..self.fields.len()).map(Field::ModalInput));
        order.push(Field::ModalTags);
        order.push(Field::ModalNotes);
        let index = order
            .iter()
            .position(|field| *field == current)
            .unwrap_or(0);
        let len = order.len();
        let next = if backward {
            (index + len - 1) % len
        } else {
            (index + 1) % len
        };
        order[next]
    }

    pub(crate) fn to_draft(&self) -> Result<ItemDraft, String> {
        let title = self.title.trim();
        if title.is_empty() {
            return Err(t("El título es obligatorio.", "Title is required.").to_string());
        }
        let tags = self
            .tags
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        let notes = {
            let trimmed = self.notes.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        };
        let opt = |value: &str| {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        };
        let data = match self.kind {
            ItemKind::Login => {
                let urls = self
                    .value("urls")
                    .split([',', '\n'])
                    .map(str::trim)
                    .filter(|url| !url.is_empty())
                    .map(str::to_string)
                    .collect();
                let mut data = LoginData::new(
                    self.value("username").trim().to_string(),
                    SecretString::new(self.value("password")),
                    urls,
                );
                data.totp_secret = opt(self.value("totp_secret")).map(SecretString::new);
                ItemData::Login(data)
            }
            ItemKind::ApiKey => {
                let expires_at = match opt(self.value("expires_at")) {
                    Some(value) => {
                        let date = chrono::NaiveDate::parse_from_str(&value, "%Y-%m-%d").map_err(
                            |_| {
                                t(
                                    "La fecha de caducidad debe tener el formato AAAA-MM-DD.",
                                    "The expiry date must use the YYYY-MM-DD format.",
                                )
                                .to_string()
                            },
                        )?;
                        Some(chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(
                            date.and_hms_opt(0, 0, 0).unwrap_or_default(),
                            chrono::Utc,
                        ))
                    }
                    None => None,
                };
                ItemData::ApiKey(av_core::ApiKeyData {
                    provider: self.value("provider").trim().to_string(),
                    key: SecretString::new(self.value("key")),
                    scopes: self
                        .value("scopes")
                        .split(',')
                        .map(str::trim)
                        .filter(|scope| !scope.is_empty())
                        .map(str::to_string)
                        .collect(),
                    expires_at,
                })
            }
            ItemKind::SecureNote => ItemData::SecureNote(av_core::SecureNoteData {
                body: SecretString::new(self.value("body")),
            }),
            ItemKind::CreditCard => ItemData::CreditCard(av_core::CreditCardData {
                cardholder: self.value("cardholder").trim().to_string(),
                number: SecretString::new(self.value("number")),
                expiry: self.value("expiry").trim().to_string(),
                cvv: SecretString::new(self.value("cvv")),
                issuer: opt(self.value("issuer")),
                billing_address: opt(self.value("billing_address")),
            }),
            ItemKind::Identity => ItemData::Identity(av_core::IdentityData {
                full_name: self.value("full_name").trim().to_string(),
                email: self.value("email").trim().to_string(),
                phone: self.value("phone").trim().to_string(),
                address: self.value("address").trim().to_string(),
                company: opt(self.value("company")),
            }),
            ItemKind::SshKey => ItemData::SshKey(av_core::SshKeyData {
                public_key: self.value("public_key").trim().to_string(),
                private_key: SecretString::new(self.value("private_key")),
                passphrase: opt(self.value("passphrase")).map(SecretString::new),
                comment: opt(self.value("comment")),
            }),
        };
        let mut draft = ItemDraft::new(title.to_string(), data);
        draft.tags = tags;
        draft.notes = notes;
        Ok(draft)
    }
}

impl Drop for ItemModal {
    fn drop(&mut self) {
        self.notes.zeroize();
        for field in &mut self.fields {
            if field.secret {
                field.value.zeroize();
            }
        }
    }
}

pub(crate) struct Toast {
    pub(crate) message: String,
    pub(crate) ticket: u64,
}

#[derive(Clone)]
pub(crate) enum PaletteAction {
    NewLogin,
    OpenSettings,
    Lock,
    ShowOverview,
    ShowAll,
    ShowFavorites,
    ShowTrash,
    ShowKind(ItemKind),
    ShowAgents,
    OpenGenerator,
    ChangePassword,
    CopyMcpConfig,
    Autofill,
    OpenItem(uuid::Uuid),
}

#[derive(Clone)]
pub(crate) struct PaletteEntry {
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) icon_path: &'static str,
    pub(crate) accent: u32,
    pub(crate) action: PaletteAction,
}

pub(crate) struct CommandPalette {
    pub(crate) query: String,
    pub(crate) selected: usize,
}

pub(crate) struct Strength {
    pub(crate) score: u8,
    pub(crate) label: &'static str,
    pub(crate) color: u32,
}

pub(crate) fn password_strength(password: &str) -> Strength {
    if password.is_empty() {
        return Strength {
            score: 0,
            label: t("Sin contraseña", "No password"),
            color: theme::faint(),
        };
    }
    let length = password.chars().count();
    let mut score = 0u8;
    if length >= 8 {
        score += 1;
    }
    if length >= 12 {
        score += 1;
    }
    if length >= 16 {
        score += 1;
    }
    let mut classes = 0u8;
    if password.chars().any(|c| c.is_ascii_lowercase()) {
        classes += 1;
    }
    if password.chars().any(|c| c.is_ascii_uppercase()) {
        classes += 1;
    }
    if password.chars().any(|c| c.is_ascii_digit()) {
        classes += 1;
    }
    if password.chars().any(|c| !c.is_ascii_alphanumeric()) {
        classes += 1;
    }
    if classes >= 3 {
        score += 1;
    }
    let score = score.min(4);
    let (label, color) = match score {
        0 | 1 => (t("Débil", "Weak"), theme::danger()),
        2 => (t("Aceptable", "Fair"), theme::amber()),
        3 => (t("Buena", "Good"), theme::sky()),
        _ => (t("Excelente", "Excellent"), theme::mint()),
    };
    Strength {
        score,
        label,
        color,
    }
}

pub(crate) fn friendly_error(error: &VaultError) -> String {
    match error {
        VaultError::InvalidPassword => t(
            "Contraseña maestra incorrecta o la bóveda fue alterada.",
            "Incorrect master password or the vault was tampered with.",
        )
        .to_string(),
        VaultError::AlreadyExists(_) => t(
            "Ya existe una bóveda en esa ruta.",
            "A vault already exists at that path.",
        )
        .to_string(),
        VaultError::InvalidInput(message) if message.contains("master password") => t(
            "La contraseña maestra debe tener al menos 8 caracteres.",
            "The master password must be at least 8 characters long.",
        )
        .to_string(),
        VaultError::InvalidInput(message) => message.clone(),
        VaultError::Io(err) => t_fmt!(
            "No se pudo acceder al archivo de la bóveda: {}",
            "Could not access the vault file: {}",
            err
        ),
        other => other.to_string(),
    }
}

fn store_keychain_credential(
    app: &mut AppView,
    vault_path: &std::path::Path,
    password: Option<&str>,
    cx: &mut Context<AppView>,
) {
    if !app.preferences.keychain_unlock {
        return;
    }
    let Some(password) = password else {
        return;
    };
    match av_core::store_vault_password(vault_path, password) {
        Ok(()) => app.keychain_available = true,
        Err(err) => {
            app.keychain_available = false;
            app.show_toast(
                t_fmt!(
                    "No se pudo guardar la contraseña en el llavero del sistema: {}",
                    "Could not save the password in the system keychain: {}",
                    err
                ),
                cx,
            );
        }
    }
}

pub struct AppView {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) vault_path: PathBuf,
    pub(crate) screen: Screen,
    pub(crate) password: String,
    pub(crate) confirm_password: String,
    pub(crate) show_password: bool,
    pub(crate) error: Option<String>,
    pub(crate) busy: bool,
    pub(crate) active_field: Option<Field>,
    pub(crate) edit: editing::EditState,
    pub(crate) selected_filter: Filter,
    pub(crate) search_query: String,
    pub(crate) selected_item: Option<uuid::Uuid>,
    pub(crate) reveal_current: bool,
    pub(crate) modal: Option<ItemModal>,
    pub(crate) confirm_delete: Option<(uuid::Uuid, String)>,
    pub(crate) trash_confirm: Option<TrashConfirm>,
    pub(crate) import_wizard: Option<import::ImportWizardState>,
    pub(crate) generator: Option<generator::GeneratorState>,
    pub(crate) change_password: Option<settings::ChangePasswordState>,
    pub(crate) command_palette: Option<CommandPalette>,
    pub(crate) toast: Option<Toast>,
    pub(crate) session: Option<VaultSession>,
    pub(crate) viewport_width: f32,
    pub(crate) viewport_height: f32,
    _bounds_subscription: Option<gpui::Subscription>,
    _activation_subscription: Option<gpui::Subscription>,
    pub(crate) pending_approvals: std::collections::VecDeque<agents::PendingApproval>,
    pub(crate) grants: Vec<agents::AgentGrant>,
    pub(crate) audit_log: Vec<av_ipc::AgentAuditEntry>,
    pub(crate) agent_access_enabled: bool,
    pub(crate) clock_tick: u64,
    pub(crate) last_activity: std::time::Instant,
    pub(crate) last_target: Option<(crate::typing::WindowTarget, std::time::Instant)>,
    _ipc_server: Option<av_ipc::transport::IpcServer>,
    next_ticket: u64,
    pub(crate) preferences: AppPreferences,
    pub(crate) preferences_path: PathBuf,
    pub(crate) sync_config: av_core::SyncConfig,
    pub(crate) sync_config_path: PathBuf,
    pub(crate) sync_busy: bool,
    pub(crate) sync_status: Option<String>,
    pub(crate) mcp_config: crate::mcp_remote::McpRemoteConfig,
    pub(crate) mcp_config_path: PathBuf,
    pub(crate) mcp_server: Option<av_mcp::http::HttpServerHandle>,
    pub(crate) mcp_status: Option<String>,
    pub(crate) mcp_remote_url: Option<String>,
    pub(crate) mcp_tailscale_url: Option<String>,
    pub(crate) mcp_tailscale_busy: bool,
    pub(crate) mcp_tailscale_active: bool,
    pub(crate) mcp_show_token: bool,
    pub(crate) settings_open: bool,
    pub(crate) keychain_available: bool,
    pub(crate) quitting: bool,
    pub(crate) main_window: Option<gpui::AnyWindowHandle>,
    pub(crate) tray: Option<crate::tray::TrayController>,
    pub(crate) tray_error: Option<String>,
    pub(crate) update_available: Option<crate::update::AvailableUpdate>,
    pub(crate) update_checking: bool,
    pub(crate) update_installing: bool,
    pub(crate) update_message: Option<String>,
    pub(crate) site_icons: crate::site_icons::SiteIconState,
    pub(crate) autofill_picker: Option<autofill::AutofillPicker>,
}

impl AppView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::new_internal(
            cx,
            av_core::resolve_vault_path(),
            resolve_preferences_path(),
            true,
            true,
        )
    }

    pub(crate) fn new_internal(
        cx: &mut Context<Self>,
        vault_path: PathBuf,
        preferences_path: PathBuf,
        start_ipc: bool,
        start_updates: bool,
    ) -> Self {
        let mut preferences = load_preferences(&preferences_path).unwrap_or_default();
        preferences.validate();
        apply_language(preferences.language);
        theme::set_reduce_motion(preferences.reduce_motion);
        let screen = if vault_path.exists() {
            Screen::Locked
        } else {
            Screen::Onboarding
        };
        let keychain_available = preferences.keychain_unlock
            && av_core::load_vault_password(&vault_path)
                .ok()
                .flatten()
                .is_some();
        let empty = String::new();
        let audit_log = agents::load_audit_log(&vault_path);
        let sync_config_path = av_core::sync_config_path(&vault_path);
        let sync_config = av_core::load_sync_config(&sync_config_path)
            .ok()
            .flatten()
            .unwrap_or_default();
        let mcp_config_path = crate::mcp_remote::mcp_config_path(&vault_path);
        let mcp_config = crate::mcp_remote::load_mcp_config(&mcp_config_path)
            .ok()
            .flatten()
            .unwrap_or_default();
        let (ipc_tx, ipc_rx) = std::sync::mpsc::channel::<av_ipc::transport::IncomingRequest>();
        let ipc_server = if start_ipc {
            av_ipc::transport::IpcServer::spawn(av_ipc::endpoint_name(), ipc_tx).ok()
        } else {
            None
        };
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            vault_path,
            screen,
            password: empty,
            confirm_password: String::new(),
            show_password: false,
            error: None,
            busy: false,
            active_field: Some(Field::MasterPassword),
            edit: editing::EditState::default(),
            selected_filter: Filter::All,
            search_query: String::new(),
            selected_item: None,
            reveal_current: false,
            modal: None,
            confirm_delete: None,
            trash_confirm: None,
            import_wizard: None,
            generator: None,
            change_password: None,
            command_palette: None,
            toast: None,
            session: None,
            viewport_width: 1240.0,
            viewport_height: 800.0,
            _bounds_subscription: None,
            _activation_subscription: None,
            pending_approvals: std::collections::VecDeque::new(),
            grants: Vec::new(),
            audit_log,
            agent_access_enabled: true,
            clock_tick: 0,
            last_activity: std::time::Instant::now(),
            last_target: None,
            _ipc_server: ipc_server,
            next_ticket: 0,
            preferences,
            preferences_path,
            sync_config,
            sync_config_path,
            sync_busy: false,
            sync_status: None,
            mcp_config,
            mcp_config_path,
            mcp_server: None,
            mcp_status: None,
            mcp_remote_url: None,
            mcp_tailscale_url: None,
            mcp_tailscale_busy: false,
            mcp_tailscale_active: false,
            mcp_show_token: false,
            settings_open: false,
            keychain_available,
            quitting: false,
            main_window: None,
            tray: None,
            tray_error: None,
            update_available: None,
            update_checking: false,
            update_installing: false,
            update_message: None,
            site_icons: crate::site_icons::SiteIconState::default(),
            autofill_picker: None,
        };
        crate::autofill::start_global_hotkey();

        cx.spawn(async move |this, cx| {
            loop {
                let mut events = Vec::new();
                loop {
                    match ipc_rx.try_recv() {
                        Ok(event) => events.push(event),
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                    }
                }
                let tray_actions = crate::tray::poll_events();
                let hotkey_pressed = crate::autofill::poll_global_hotkey();
                if (!events.is_empty() || !tray_actions.is_empty() || hotkey_pressed)
                    && this
                        .update(cx, |app, cx| {
                            for event in events {
                                app.handle_ipc_request(event, cx);
                            }
                            for action in tray_actions {
                                app.handle_tray_action(action, cx);
                            }
                            if hotkey_pressed {
                                app.handle_autofill_hotkey(cx);
                            }
                        })
                        .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(70))
                    .await;
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |app, cx| app.on_tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        if view.screen == Screen::Locked
            && view.preferences.keychain_unlock
            && view.keychain_available
        {
            view.unlock_with_keychain(cx);
        }
        if start_updates && view.preferences.check_updates {
            view.check_for_updates(cx);
        }
        if start_ipc && view.mcp_config.mode == crate::mcp_remote::McpMode::Remote {
            view.start_remote_mcp(cx);
        }
        view
    }

    pub(crate) fn observe_bounds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.main_window = Some(window.window_handle());
        let view = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let Some(view) = view.upgrade() else {
                return true;
            };
            let background = {
                let app = view.read(cx);
                should_background_on_close(
                    app.quitting,
                    app.preferences.background_on_close,
                    app.screen,
                )
            };
            if background {
                view.update(cx, |app, cx| app.hide_to_tray(window, cx));
                false
            } else {
                true
            }
        });
        self._bounds_subscription = Some(cx.observe_window_bounds(window, |view, window, cx| {
            let width = window.viewport_size().width / px(1.0);
            let height = window.viewport_size().height / px(1.0);
            if (view.viewport_width - width).abs() > 0.5
                || (view.viewport_height - height).abs() > 0.5
            {
                view.viewport_width = width;
                view.viewport_height = height;
                cx.notify();
            }
        }));
        self._activation_subscription =
            Some(cx.observe_window_activation(window, |view, window, cx| {
                if window.is_window_active() {
                    window.focus(&view.focus_handle, cx);
                    cx.notify();
                }
            }));
    }

    pub(crate) fn focus_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
    }

    pub(crate) fn hide_to_tray(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tooltip = t(
            "AgentVault — en segundo plano",
            "AgentVault — running in background",
        );
        let tray_visible = if let Some(tray) = &self.tray {
            match tray.set_visible(true, tooltip) {
                Ok(()) => true,
                Err(err) => {
                    self.tray_error = Some(err);
                    false
                }
            }
        } else {
            match crate::tray::TrayController::new() {
                Ok(tray) => {
                    let result = tray.set_visible(true, tooltip);
                    self.tray = Some(tray);
                    if let Err(err) = result {
                        self.tray_error = Some(err);
                        false
                    } else {
                        true
                    }
                }
                Err(err) => {
                    self.tray_error = Some(err);
                    false
                }
            }
        };
        if !tray_visible {
            window.minimize_window();
            self.show_toast(
                t(
                    "No se pudo usar la bandeja del sistema; ventana minimizada.",
                    "Could not use the system tray; window minimized.",
                ),
                cx,
            );
            return;
        }
        crate::tray::hide_window(window);
        self.last_activity = std::time::Instant::now();
        cx.notify();
    }

    pub(crate) fn show_from_tray(&mut self, cx: &mut Context<Self>) {
        if let Some(tray) = &self.tray {
            let _ = tray.set_visible(false, "AgentVault");
        }
        self.last_activity = std::time::Instant::now();
        if let Some(handle) = self.main_window {
            let _ = handle.update(cx, |_, window, cx| {
                crate::tray::show_window(window);
                cx.activate(true);
            });
        }
        cx.notify();
    }

    pub(crate) fn handle_tray_action(
        &mut self,
        action: crate::tray::TrayAction,
        cx: &mut Context<Self>,
    ) {
        match action {
            crate::tray::TrayAction::Show => self.show_from_tray(cx),
            crate::tray::TrayAction::Quit => self.quit_application(cx),
        }
    }

    pub(crate) fn compact_layout(&self) -> bool {
        self.viewport_width < 1180.0
    }

    pub(crate) fn narrow_layout(&self) -> bool {
        self.viewport_width < 900.0
    }

    pub(crate) fn short_layout(&self) -> bool {
        self.viewport_height < 730.0
    }

    pub(crate) fn activate_field(
        &mut self,
        field: Field,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_field = Some(field);
        self.sync_edit_state(field.into());
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.selected_filter = filter;
        self.active_field = None;
        if matches!(filter, Filter::Overview | Filter::Agents | Filter::Trash) {
            self.selected_item = None;
            self.reveal_current = false;
            cx.notify();
            return;
        }
        let still_visible = self.selected_item.is_some_and(|id| {
            self.session
                .as_ref()
                .and_then(|session| session.item(id))
                .is_some_and(|item| match filter {
                    Filter::All => true,
                    Filter::Favorites => item.favorite,
                    Filter::Kind(kind) => item.kind() == kind,
                    Filter::Overview | Filter::Agents | Filter::Trash => false,
                })
        });
        if !still_visible {
            self.selected_item = None;
        }
        self.reveal_current = false;
        cx.notify();
    }

    pub(crate) fn open_item(&mut self, id: uuid::Uuid, cx: &mut Context<Self>) {
        self.selected_filter = Filter::All;
        self.selected_item = Some(id);
        self.reveal_current = false;
        self.active_field = None;
        cx.notify();
    }

    pub(crate) fn select_item(&mut self, id: uuid::Uuid, cx: &mut Context<Self>) {
        self.selected_item = Some(id);
        self.reveal_current = false;
        self.active_field = None;
        cx.notify();
    }

    pub(crate) fn open_add_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != Screen::Unlocked {
            return;
        }
        self.modal = Some(ItemModal::new(ItemKind::Login));
        self.active_field = Some(Field::ModalTitle);
        self.sync_edit_state(Field::ModalTitle.into());
        self.confirm_delete = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn open_edit_modal(
        &mut self,
        id: uuid::Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.screen != Screen::Unlocked {
            return;
        }
        let Some(item) = self
            .session
            .as_ref()
            .and_then(|session| session.item(id))
            .cloned()
        else {
            return;
        };
        self.modal = Some(ItemModal::from_item(&item));
        self.active_field = Some(Field::ModalTitle);
        self.sync_edit_state(Field::ModalTitle.into());
        self.confirm_delete = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        self.active_field = None;
        cx.notify();
    }

    pub(crate) fn request_delete(&mut self, id: uuid::Uuid, title: String, cx: &mut Context<Self>) {
        self.confirm_delete = Some((id, title));
        self.active_field = None;
        cx.notify();
    }

    pub(crate) fn cancel_delete(&mut self, cx: &mut Context<Self>) {
        self.confirm_delete = None;
        cx.notify();
    }

    pub(crate) fn restore_trash_item(&mut self, id: uuid::Uuid, cx: &mut Context<Self>) {
        let result = match self.session.as_mut() {
            Some(session) => session.restore_item(id).and_then(|_| session.save()),
            None => Err(VaultError::InvalidInput(
                t("la bóveda está bloqueada", "the vault is locked").to_string(),
            )),
        };
        match result {
            Ok(_) => {
                self.selected_filter = Filter::All;
                self.selected_item = Some(id);
                self.reveal_current = false;
                self.show_toast(t("Elemento restaurado.", "Item restored."), cx);
            }
            Err(err) => self.show_toast(friendly_error(&err), cx),
        }
        cx.notify();
    }

    pub(crate) fn request_purge_item(
        &mut self,
        id: uuid::Uuid,
        title: String,
        cx: &mut Context<Self>,
    ) {
        self.trash_confirm = Some(TrashConfirm::Item(id, title));
        self.active_field = None;
        cx.notify();
    }

    pub(crate) fn request_empty_trash(&mut self, count: usize, cx: &mut Context<Self>) {
        if count == 0 {
            return;
        }
        self.trash_confirm = Some(TrashConfirm::Empty(count));
        self.active_field = None;
        cx.notify();
    }

    pub(crate) fn cancel_trash_confirm(&mut self, cx: &mut Context<Self>) {
        self.trash_confirm = None;
        cx.notify();
    }

    pub(crate) fn confirm_trash_action(&mut self, cx: &mut Context<Self>) {
        let Some(action) = self.trash_confirm.take() else {
            return;
        };
        let result = match (self.session.as_mut(), action) {
            (Some(session), TrashConfirm::Item(id, _)) => {
                session.purge_item(id).and_then(|_| session.save())
            }
            (Some(session), TrashConfirm::Empty(_)) => {
                let purged = session.empty_trash();
                if purged > 0 { session.save() } else { Ok(()) }
            }
            (None, _) => Err(VaultError::InvalidInput(
                t("la bóveda está bloqueada", "the vault is locked").to_string(),
            )),
        };
        match result {
            Ok(()) => {
                self.show_toast(t("Eliminado definitivamente.", "Permanently deleted."), cx);
            }
            Err(err) => self.show_toast(friendly_error(&err), cx),
        }
        cx.notify();
    }

    pub(crate) fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        let Some((id, _)) = self.confirm_delete.take() else {
            return;
        };
        let result = match self.session.as_mut() {
            Some(session) => session.delete_item(id).and_then(|_| session.save()),
            None => Err(VaultError::InvalidInput(
                t("la bóveda está bloqueada", "the vault is locked").to_string(),
            )),
        };
        match result {
            Ok(()) => {
                if self.selected_item == Some(id) {
                    self.selected_item = None;
                }
                self.reveal_current = false;
                self.show_toast(
                    t("Elemento movido a la papelera.", "Item moved to trash."),
                    cx,
                );
            }
            Err(err) => self.show_toast(friendly_error(&err), cx),
        }
        cx.notify();
    }

    pub(crate) fn toggle_favorite_selected(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_item else {
            return;
        };
        let Some(current) = self
            .session
            .as_ref()
            .and_then(|session| session.item(id))
            .map(|item| item.favorite)
        else {
            return;
        };
        let result = match self.session.as_mut() {
            Some(session) => session
                .set_favorite(id, !current)
                .and_then(|_| session.save()),
            None => Ok(()),
        };
        if let Err(err) = result {
            self.show_toast(friendly_error(&err), cx);
        }
        cx.notify();
    }

    pub(crate) fn submit_auth(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match self.screen {
            Screen::Onboarding => {
                if self.password.chars().count() < 8 {
                    self.error = Some(
                        t(
                            "La contraseña maestra debe tener al menos 8 caracteres.",
                            "The master password must be at least 8 characters long.",
                        )
                        .to_string(),
                    );
                    cx.notify();
                    return;
                }
                if self.password != self.confirm_password {
                    self.error = Some(
                        t("Las contraseñas no coinciden.", "Passwords do not match.").to_string(),
                    );
                    cx.notify();
                    return;
                }
                if password_strength(&self.password).score < STRENGTH_MIN_SCORE {
                    self.error = Some(
                        t(
                            "Elige una contraseña maestra más fuerte: mezcla mayúsculas, números y símbolos.",
                            "Choose a stronger master password: mix uppercase, numbers and symbols.",
                        )
                        .to_string(),
                    );
                    cx.notify();
                    return;
                }
                let path = self.vault_path.clone();
                let path_for_keychain = path.clone();
                let master = zeroize::Zeroizing::new(self.password.clone());
                let keychain_secret = self
                    .preferences
                    .keychain_unlock
                    .then(|| zeroize::Zeroizing::new(self.password.clone()));
                self.busy = true;
                self.error = None;
                cx.notify();

                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(
                            async move { VaultSession::create(&path, "Personal", master.as_str()) },
                        )
                        .await;
                    this.update(cx, |app, cx| {
                        app.busy = false;
                        match result {
                            Ok(session) => {
                                store_keychain_credential(
                                    app,
                                    &path_for_keychain,
                                    keychain_secret.as_ref().map(|secret| secret.as_str()),
                                    cx,
                                );
                                app.on_unlocked(session, cx);
                            }
                            Err(err) => app.error = Some(friendly_error(&err)),
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
            Screen::Locked => {
                if self.password.is_empty() {
                    self.error = Some(
                        t(
                            "Introduce tu contraseña maestra.",
                            "Enter your master password.",
                        )
                        .to_string(),
                    );
                    cx.notify();
                    return;
                }
                let path = self.vault_path.clone();
                let path_for_keychain = path.clone();
                let master = zeroize::Zeroizing::new(self.password.clone());
                let keychain_secret = self
                    .preferences
                    .keychain_unlock
                    .then(|| zeroize::Zeroizing::new(self.password.clone()));
                self.busy = true;
                self.error = None;
                cx.notify();

                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async move { VaultSession::open(&path, master.as_str()) })
                        .await;
                    this.update(cx, |app, cx| {
                        app.busy = false;
                        match result {
                            Ok(session) => {
                                store_keychain_credential(
                                    app,
                                    &path_for_keychain,
                                    keychain_secret.as_ref().map(|secret| secret.as_str()),
                                    cx,
                                );
                                app.on_unlocked(session, cx);
                            }
                            Err(err) => app.error = Some(friendly_error(&err)),
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
            Screen::Unlocked => {}
        }
    }

    pub(crate) fn unlock_with_keychain(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.screen != Screen::Locked {
            return;
        }
        match av_core::load_vault_password(&self.vault_path) {
            Ok(Some(secret)) => {
                self.password.clear();
                self.password.push_str(secret.expose());
                self.submit_auth(cx);
            }
            Ok(None) => {
                self.keychain_available = false;
                self.error = Some(
                    t(
                        "No hay ninguna contraseña guardada en el llavero del sistema.",
                        "No password is stored in the system keychain.",
                    )
                    .to_string(),
                );
                cx.notify();
            }
            Err(err) => {
                self.keychain_available = false;
                self.error = Some(t_fmt!(
                    "No se pudo leer el llavero del sistema: {}",
                    "Could not read the system keychain: {}",
                    err
                ));
                cx.notify();
            }
        }
    }

    pub(crate) fn persist_preferences(&mut self, cx: &mut Context<Self>) {
        self.preferences.validate();
        if let Err(err) = save_preferences(&self.preferences_path, &self.preferences) {
            self.show_toast(
                t_fmt!(
                    "No se pudieron guardar las preferencias: {}",
                    "Could not save preferences: {}",
                    err
                ),
                cx,
            );
        }
    }

    fn on_unlocked(&mut self, mut session: VaultSession, cx: &mut Context<Self>) {
        let purged =
            session.purge_expired_trash(self.preferences.trash_retention_days, chrono::Utc::now());
        if purged > 0 {
            let _ = session.save();
        }
        self.password.zeroize();
        self.password.clear();
        self.confirm_password.zeroize();
        self.confirm_password.clear();
        self.error = None;
        self.busy = false;
        self.active_field = None;
        self.search_query.clear();
        self.selected_filter = Filter::Overview;
        self.reveal_current = false;
        self.modal = None;
        self.command_palette = None;
        self.selected_item = None;
        self.confirm_delete = None;
        self.trash_confirm = None;
        self.generator = None;
        self.change_password = None;
        self.autofill_picker = None;
        self.last_target = None;
        self.grants.clear();
        self.session = Some(session);
        self.screen = Screen::Unlocked;
        self.last_activity = std::time::Instant::now();
        self.site_icons.failed.clear();
        self.queue_site_icons(cx);
    }

    pub(crate) fn toggle_locale(&mut self, cx: &mut Context<Self>) {
        let next = match locale() {
            Locale::Es => Locale::En,
            Locale::En => Locale::Es,
        };
        set_locale(next);
        self.preferences.language = match next {
            Locale::Es => LanguagePreference::Es,
            Locale::En => LanguagePreference::En,
        };
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn lock_vault(&mut self, cx: &mut Context<Self>) {
        self.deny_all_pending_on_lock(cx);
        self.grants.clear();
        self.autofill_picker = None;
        self.site_icons.generation = self.site_icons.generation.wrapping_add(1);
        self.site_icons.images.clear();
        self.site_icons.queue.clear();
        self.site_icons.queued.clear();
        self.site_icons.failed.clear();
        self.session = None;
        self.password.zeroize();
        self.password.clear();
        self.confirm_password.zeroize();
        self.confirm_password.clear();
        self.show_password = false;
        self.search_query.clear();
        self.modal = None;
        self.confirm_delete = None;
        self.trash_confirm = None;
        self.import_wizard = None;
        self.generator = None;
        self.change_password = None;
        self.command_palette = None;
        self.reveal_current = false;
        self.selected_item = None;
        self.toast = None;
        self.error = None;
        self.screen = if self.vault_path.exists() {
            Screen::Locked
        } else {
            Screen::Onboarding
        };
        self.active_field = Some(Field::MasterPassword);
        cx.notify();
    }

    pub(crate) fn submit_modal(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.modal.as_ref() else {
            return;
        };
        let mut draft = match modal.to_draft() {
            Ok(draft) => draft,
            Err(message) => {
                if let Some(modal) = self.modal.as_mut() {
                    modal.error = Some(message);
                }
                self.active_field = Some(Field::ModalTitle);
                cx.notify();
                return;
            }
        };
        let purpose = modal.purpose;

        let result = match self.session.as_mut() {
            Some(session) => match purpose {
                ModalPurpose::Create => session
                    .add_item(draft.clone())
                    .and_then(|id| session.save().map(|_| id)),
                ModalPurpose::Edit(id) => {
                    if let Some(existing) = session.item(id) {
                        draft.favorite = existing.favorite;
                    }
                    session
                        .update_item(id, draft)
                        .and_then(|_| session.save().map(|_| id))
                }
            },
            None => Err(VaultError::InvalidInput(
                t("la bóveda está bloqueada", "the vault is locked").to_string(),
            )),
        };

        match result {
            Ok(id) => {
                self.modal = None;
                self.active_field = None;
                self.selected_item = Some(id);
                self.selected_filter = Filter::All;
                self.search_query.clear();
                self.reveal_current = false;
                self.queue_site_icons(cx);
                self.show_toast(
                    match purpose {
                        ModalPurpose::Create => t("Elemento guardado.", "Item saved."),
                        ModalPurpose::Edit(_) => t("Cambios guardados.", "Changes saved."),
                    },
                    cx,
                );
            }
            Err(err) => {
                if let Some(modal) = self.modal.as_mut() {
                    modal.error = Some(friendly_error(&err));
                }
            }
        }
        cx.notify();
    }

    #[cfg(target_os = "windows")]
    fn titlebar_context(&self) -> String {
        if self.confirm_delete.is_some() {
            return t("Eliminar elemento", "Delete item").to_string();
        }
        if self.trash_confirm.is_some() {
            return t("Papelera", "Trash").to_string();
        }
        if !self.pending_approvals.is_empty() {
            return t("Solicitud de agente", "Agent request").to_string();
        }
        if self.change_password.is_some() {
            return t("Cambiar contraseña", "Change password").to_string();
        }
        if let Some(modal) = self.modal.as_ref() {
            return match modal.purpose {
                ModalPurpose::Create => t("Nuevo acceso", "New login").to_string(),
                ModalPurpose::Edit(_) => t("Editar acceso", "Edit login").to_string(),
            };
        }
        if self.command_palette.is_some() {
            return t("Comandos", "Commands").to_string();
        }
        match self.screen {
            Screen::Onboarding => t("Nueva bóveda", "New vault").to_string(),
            Screen::Locked => t("Bloqueada", "Locked").to_string(),
            Screen::Unlocked => self.selected_filter.title().to_string(),
        }
    }

    #[cfg(target_os = "windows")]
    fn render_titlebar(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::WindowControlArea;

        div()
            .h(px(40.0))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .bg(theme::inset(0.74))
            .border_b_1()
            .border_color(theme::tint(0.05))
            .child(
                div()
                    .id("titlebar-drag")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .pl(px(13.0))
                    .window_control_area(WindowControlArea::Drag)
                    .child(components::brand_mark(20.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text_soft()))
                            .child("AgentVault"),
                    )
                    .child(div().size(px(3.0)).rounded_full().bg(rgb(theme::faint())))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::muted()))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(self.titlebar_context()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .child(titlebar_button(
                        "titlebar-min",
                        "icons/win-minimize.svg",
                        10.0,
                        WindowControlArea::Min,
                        false,
                    ))
                    .child(titlebar_button(
                        "titlebar-max",
                        "icons/win-maximize.svg",
                        10.5,
                        WindowControlArea::Max,
                        false,
                    ))
                    .child(titlebar_button(
                        "titlebar-close",
                        "icons/close.svg",
                        11.0,
                        WindowControlArea::Close,
                        true,
                    )),
            )
    }

    pub(crate) fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != Screen::Unlocked || self.modal.is_some() {
            return;
        }
        self.command_palette = Some(CommandPalette {
            query: String::new(),
            selected: 0,
        });
        self.active_field = None;
        self.sync_edit_state(editing::EditTarget::PaletteQuery);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn close_command_palette(&mut self, cx: &mut Context<Self>) {
        self.command_palette = None;
        cx.notify();
    }

    pub(crate) fn palette_entries(&self) -> Vec<PaletteEntry> {
        let query = self
            .command_palette
            .as_ref()
            .map(|palette| palette.query.trim().to_lowercase())
            .unwrap_or_default();
        let tokens: Vec<&str> = query.split_whitespace().collect();
        let matches = |title: &str, subtitle: &str| -> bool {
            if tokens.is_empty() {
                return true;
            }
            let haystack = format!("{title}\n{subtitle}").to_lowercase();
            tokens.iter().all(|token| haystack.contains(token))
        };

        let mut entries: Vec<PaletteEntry> = Vec::new();

        if let Some(session) = &self.session {
            let summaries = if query.is_empty() {
                let mut recent = session.list_summaries();
                recent.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
                recent.into_iter().take(4).collect::<Vec<_>>()
            } else {
                session.search(&query).into_iter().take(6).collect()
            };
            for summary in summaries {
                entries.push(PaletteEntry {
                    title: summary.title.clone(),
                    subtitle: summary
                        .subtitle
                        .clone()
                        .unwrap_or_else(|| theme::kind_label(summary.kind).to_string()),
                    icon_path: theme::kind_icon(summary.kind),
                    accent: theme::kind_color(summary.kind),
                    action: PaletteAction::OpenItem(summary.id),
                });
            }
        }

        let commands: [(&str, &str, &'static str, u32, PaletteAction); 12] = [
            (
                t("Nuevo acceso", "New login"),
                t("Crear un acceso nuevo", "Create a new login"),
                "icons/plus.svg",
                theme::mint(),
                PaletteAction::NewLogin,
            ),
            (
                t(
                    "Autocompletar en la última ventana",
                    "Autofill into last window",
                ),
                t(
                    "Elegir un login e insertarlo sin portapapeles",
                    "Pick a login and insert it without the clipboard",
                ),
                "icons/spark.svg",
                theme::mint(),
                PaletteAction::Autofill,
            ),
            (
                t("Ver resumen", "View overview"),
                t(
                    "Vista general y acceso de agentes",
                    "General overview and agent access",
                ),
                "icons/shield.svg",
                theme::mint(),
                PaletteAction::ShowOverview,
            ),
            (
                t("Ver todos los elementos", "View all items"),
                t("Mostrar la lista completa", "Show the full list"),
                "icons/grid.svg",
                theme::sky(),
                PaletteAction::ShowAll,
            ),
            (
                t("Ver favoritos", "View favorites"),
                t("Elementos marcados con estrella", "Starred items"),
                "icons/star.svg",
                theme::amber(),
                PaletteAction::ShowFavorites,
            ),
            (
                t("Abrir papelera", "Open trash"),
                t(
                    "Elementos borrados antes de eliminarse definitivamente",
                    "Deleted items awaiting permanent removal",
                ),
                "icons/trash.svg",
                theme::amber(),
                PaletteAction::ShowTrash,
            ),
            (
                t("Actividad de agentes", "Agent activity"),
                t(
                    "Permisos temporales e historial",
                    "Temporary permissions and history",
                ),
                "icons/spark.svg",
                theme::violet(),
                PaletteAction::ShowAgents,
            ),
            (
                t("Abrir generador", "Open generator"),
                t("Contraseñas y frases de paso", "Passwords and passphrases"),
                "icons/key.svg",
                theme::mint(),
                PaletteAction::OpenGenerator,
            ),
            (
                t("Cambiar contraseña maestra", "Change master password"),
                t(
                    "Volver a envolver la clave de la bóveda",
                    "Re-wrap the vault key",
                ),
                "icons/shield.svg",
                theme::mint(),
                PaletteAction::ChangePassword,
            ),
            (
                t("Copiar prompt MCP", "Copy MCP prompt"),
                t(
                    "Configuración de MCP local/remoto, seguridad y sync, en el idioma de la app",
                    "Local/remote MCP setup, security and sync, in the app language",
                ),
                "icons/spark.svg",
                theme::violet(),
                PaletteAction::CopyMcpConfig,
            ),
            (
                t("Abrir ajustes", "Open settings"),
                t(
                    "Tema, idioma, seguridad y actualizaciones",
                    "Theme, language, security and updates",
                ),
                "icons/settings.svg",
                theme::sky(),
                PaletteAction::OpenSettings,
            ),
            (
                t("Bloquear bóveda", "Lock vault"),
                t("Cerrar la sesión", "Close the session"),
                "icons/log-out.svg",
                theme::danger(),
                PaletteAction::Lock,
            ),
        ];

        for (title, subtitle, icon_path, accent, action) in commands {
            if matches(title, subtitle) && entries.len() < 10 {
                entries.push(PaletteEntry {
                    title: title.to_string(),
                    subtitle: subtitle.to_string(),
                    icon_path,
                    accent,
                    action,
                });
            }
        }

        if !query.is_empty() {
            for kind in ItemKind::all() {
                if entries.len() >= 10 {
                    break;
                }
                let title = t_fmt!("Ir a {}", "Go to {}", theme::category_label(*kind));
                let subtitle = t_fmt!("Filtrar por {}", "Filter by {}", theme::kind_label(*kind));
                if matches(&title, &subtitle) {
                    entries.push(PaletteEntry {
                        title,
                        subtitle,
                        icon_path: theme::kind_icon(*kind),
                        accent: theme::kind_color(*kind),
                        action: PaletteAction::ShowKind(*kind),
                    });
                }
            }
        }

        entries
    }

    pub(crate) fn execute_palette_action(
        &mut self,
        action: PaletteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.command_palette = None;
        match action {
            PaletteAction::NewLogin => self.open_add_modal(window, cx),
            PaletteAction::OpenSettings => self.open_settings(window, cx),
            PaletteAction::Lock => self.lock_vault(cx),
            PaletteAction::ShowOverview => self.set_filter(Filter::Overview, cx),
            PaletteAction::ShowAll => self.set_filter(Filter::All, cx),
            PaletteAction::ShowFavorites => self.set_filter(Filter::Favorites, cx),
            PaletteAction::ShowTrash => self.set_filter(Filter::Trash, cx),
            PaletteAction::ShowKind(kind) => self.set_filter(Filter::Kind(kind), cx),
            PaletteAction::ShowAgents => self.set_filter(Filter::Agents, cx),
            PaletteAction::OpenGenerator => self.open_generator(window, cx),
            PaletteAction::ChangePassword => self.open_change_password(window, cx),
            PaletteAction::CopyMcpConfig => self.copy_mcp_config(cx),
            PaletteAction::Autofill => self.autofill_recent_target(cx),
            PaletteAction::OpenItem(id) => self.open_item(id, cx),
        }
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn copy_mcp_config(&mut self, cx: &mut Context<Self>) {
        let text = self.mcp_setup_prompt();
        self.copy_value(text, true, cx);
        self.show_toast(
            t(
                "Prompt MCP copiado · se borrará en 20 s",
                "MCP prompt copied · cleared in 20 s",
            ),
            cx,
        );
    }

    pub(crate) fn show_toast(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.next_ticket += 1;
        let ticket = self.next_ticket;
        self.toast = Some(Toast {
            message: message.into(),
            ticket,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            this.update(cx, |app, cx| {
                if app
                    .toast
                    .as_ref()
                    .is_some_and(|toast| toast.ticket == ticket)
                {
                    app.toast = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn copy_value(&mut self, value: String, sensitive: bool, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
        self.next_ticket += 1;
        let ticket = self.next_ticket;
        self.toast = Some(Toast {
            message: if sensitive {
                t(
                    "Secreto copiado · se borrará en 20 s",
                    "Secret copied · cleared in 20 s",
                )
                .to_string()
            } else {
                t("Copiado", "Copied").to_string()
            },
            ticket,
        });

        cx.spawn(async move |this, cx| {
            let delay = if sensitive { 20 } else { 3 };
            cx.background_executor()
                .timer(Duration::from_secs(delay))
                .await;
            if sensitive {
                let secret = value;
                cx.update(|cx| {
                    let matches = cx
                        .read_from_clipboard()
                        .and_then(|item| item.text())
                        .is_some_and(|text| text == secret);
                    if matches {
                        cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
                    }
                });
            }
            this.update(cx, |app, cx| {
                if app
                    .toast
                    .as_ref()
                    .is_some_and(|toast| toast.ticket == ticket)
                {
                    app.toast = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.last_activity = std::time::Instant::now();
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        let secondary = keystroke.modifiers.control || keystroke.modifiers.platform;
        if self.handle_approval_key(key, secondary, cx) {
            return;
        }
        if self.autofill_picker.is_some() {
            self.handle_autofill_picker_key(key, cx);
            return;
        }
        if self.confirm_delete.is_some() {
            match key {
                "escape" => self.cancel_delete(cx),
                "enter" => self.confirm_delete(cx),
                _ => {}
            }
            return;
        }
        if self.trash_confirm.is_some() {
            match key {
                "escape" => self.cancel_trash_confirm(cx),
                "enter" => self.confirm_trash_action(cx),
                _ => {}
            }
            return;
        }
        if self.import_wizard.is_some() {
            if key == "escape" {
                self.close_import_wizard(cx);
            }
            return;
        }
        if self.change_password.is_some() {
            self.handle_change_password_key(event, cx);
            return;
        }
        if self.generator.is_some() {
            if key == "escape" {
                self.close_generator(cx);
            }
            return;
        }
        if self.settings_open {
            if key == "escape" {
                self.close_settings(cx);
            }
            return;
        }
        // Global shortcuts.
        if key == "escape" {
            if self.modal.is_some() {
                self.close_modal(cx);
            } else if self.command_palette.is_some() {
                self.close_command_palette(cx);
            } else if self.screen == Screen::Unlocked {
                if self.active_field == Some(Field::Search) {
                    self.search_query.clear();
                    self.active_field = None;
                    cx.notify();
                }
            } else if self.error.is_some() {
                self.error = None;
                cx.notify();
            }
            return;
        }
        if secondary && key.eq_ignore_ascii_case("k") && self.screen == Screen::Unlocked {
            if self.modal.is_none() {
                if self.command_palette.is_some() {
                    self.close_command_palette(cx);
                } else {
                    self.open_command_palette(window, cx);
                }
            }
            return;
        }
        if secondary && key.eq_ignore_ascii_case("l") && self.screen == Screen::Unlocked {
            self.lock_vault(cx);
            return;
        }

        // Command palette capture.
        if self.command_palette.is_some() {
            match key {
                "down" | "up" => {
                    let len = self.palette_entries().len();
                    if len > 0
                        && let Some(palette) = self.command_palette.as_mut()
                    {
                        palette.selected = if key == "down" {
                            (palette.selected + 1) % len
                        } else {
                            (palette.selected + len - 1) % len
                        };
                    }
                    cx.notify();
                }
                "enter" => {
                    let selected = self
                        .command_palette
                        .as_ref()
                        .map(|palette| palette.selected)
                        .unwrap_or(0);
                    if let Some(entry) = self.palette_entries().get(selected).cloned() {
                        let action = entry.action.clone();
                        self.execute_palette_action(action, window, cx);
                    }
                }
                _ => {
                    let _ = self.handle_text_edit_key(
                        editing::EditTarget::PaletteQuery,
                        event,
                        false,
                        cx,
                    );
                }
            }
            return;
        }

        if secondary && key == "enter" && self.modal.is_some() {
            self.submit_modal(cx);
            return;
        }

        // Modal form capture.
        if self.modal.is_some() {
            let field = self.active_field.unwrap_or(Field::ModalTitle);
            match key {
                "tab" => {
                    let next = self
                        .modal
                        .as_ref()
                        .map(|modal| modal.next_focus(field, keystroke.modifiers.shift))
                        .unwrap_or(Field::ModalTitle);
                    self.active_field = Some(next);
                    self.sync_edit_state(next.into());
                    window.focus(&self.focus_handle, cx);
                    cx.notify();
                    return;
                }
                "enter" => {
                    let multiline = self
                        .modal
                        .as_ref()
                        .is_some_and(|modal| modal.is_multiline_field(field));
                    if !multiline {
                        self.submit_modal(cx);
                        return;
                    }
                    self.insert_edit_text(field.into(), "\n", true, cx);
                    return;
                }
                _ => {}
            }
            let multiline = self
                .modal
                .as_ref()
                .is_some_and(|modal| modal.is_multiline_field(field));
            let _ = self.handle_text_edit_key(field.into(), event, multiline, cx);
            return;
        }

        match self.screen {
            Screen::Onboarding | Screen::Locked => {
                let field = self.active_field.unwrap_or(Field::MasterPassword);
                match key {
                    "tab" => {
                        if self.screen == Screen::Onboarding {
                            let next = match field {
                                Field::ConfirmPassword => Field::MasterPassword,
                                _ => Field::ConfirmPassword,
                            };
                            self.active_field = Some(next);
                            self.sync_edit_state(next.into());
                            cx.notify();
                        }
                        return;
                    }
                    "enter" => {
                        self.submit_auth(cx);
                        return;
                    }
                    _ => {}
                }
                let _ = self.handle_text_edit_key(field.into(), event, false, cx);
            }
            Screen::Unlocked => {
                if key == "tab" {
                    self.active_field = Some(Field::Search);
                    self.sync_edit_state(Field::Search.into());
                    cx.notify();
                    return;
                }
                if self.active_field == Some(Field::Search) {
                    if self.selected_filter == Filter::Overview {
                        self.selected_filter = Filter::All;
                    }
                    let _ = self.handle_text_edit_key(Field::Search.into(), event, false, cx);
                } else if !secondary && (key == "/" || keystroke.key_char.as_deref() == Some("/")) {
                    self.active_field = Some(Field::Search);
                    self.sync_edit_state(Field::Search.into());
                    cx.notify();
                } else if !secondary
                    && let Some(ch) = keystroke
                        .key_char
                        .as_deref()
                        .filter(|ch| !ch.is_empty() && !ch.chars().any(char::is_control))
                {
                    self.active_field = Some(Field::Search);
                    if matches!(
                        self.selected_filter,
                        Filter::Overview | Filter::Trash | Filter::Agents
                    ) {
                        self.selected_filter = Filter::All;
                    }
                    self.sync_edit_state(Field::Search.into());
                    self.insert_edit_text(Field::Search.into(), ch, false, cx);
                }
            }
        }
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport_width = window.viewport_size().width / px(1.0);
        self.viewport_height = window.viewport_size().height / px(1.0);

        let is_light = match self.preferences.theme {
            ThemePreference::Dark => false,
            ThemePreference::Light => true,
            ThemePreference::System => matches!(
                window.appearance(),
                WindowAppearance::Light | WindowAppearance::VibrantLight
            ),
        };
        theme::set_light(is_light);
        theme::set_reduce_motion(self.preferences.reduce_motion);
        cx.set_window_appearance(Some(if is_light {
            WindowAppearance::Light
        } else {
            WindowAppearance::Dark
        }));

        let mut root = div()
            .id("agentvault-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.focus_root(window, cx)),
            )
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(theme::bg()))
            .font_family(theme::ui_font())
            .text_color(rgb(theme::text()))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .when(is_light, |element| {
                        element.bg(theme::light_background_gradient())
                    })
                    .when(!is_light, |element| {
                        element
                            .child(
                                img("branding/aurora-bg.png")
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full()
                                    .bg(theme::shade(0.30)),
                            )
                    }),
            );

        let content = match self.screen {
            Screen::Onboarding => self.render_auth(true, window, cx),
            Screen::Locked => self.render_auth(false, window, cx),
            Screen::Unlocked => self.render_shell(window, cx),
        };

        #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
        let mut stage = div().relative().size_full().flex().flex_col();
        #[cfg(target_os = "windows")]
        {
            stage = stage.child(self.render_titlebar(cx));
        }

        let mut body = div().relative().flex_1().min_h(px(0.0)).child(content);
        if self.command_palette.is_some() {
            body = body.child(self.render_command_palette(window, cx));
        }
        if self.modal.is_some() {
            body = body.child(self.render_modal(window, cx));
        }
        if self.confirm_delete.is_some() {
            body = body.child(self.render_delete_confirm(cx));
        }
        if self.trash_confirm.is_some() {
            body = body.child(self.render_trash_confirm(cx));
        }
        if !self.pending_approvals.is_empty() {
            body = body.child(self.render_approval_modal(cx));
        }
        if self.generator.is_some() {
            body = body.child(self.render_generator(cx));
        }
        if self.settings_open {
            body = body.child(self.render_settings(cx));
        }
        if self.change_password.is_some() {
            body = body.child(self.render_change_password(window, cx));
        }
        if self.import_wizard.is_some() {
            body = body.child(self.render_import_wizard(cx));
        }
        if self.autofill_picker.is_some() {
            body = body.child(self.render_autofill_picker(cx));
        }
        if let Some(toast) = self.toast.as_ref() {
            body = body.child(self.render_toast(toast));
        }
        root = root.child(stage.child(body));
        root
    }
}

fn should_background_on_close(quitting: bool, background_on_close: bool, screen: Screen) -> bool {
    !quitting && background_on_close && screen == Screen::Unlocked
}

#[cfg(target_os = "windows")]
fn titlebar_button(
    id: &'static str,
    icon_path: &'static str,
    icon_size: f32,
    area: gpui::WindowControlArea,
    danger: bool,
) -> impl IntoElement {
    let label = match id {
        "titlebar-min" => t("Minimizar", "Minimize"),
        "titlebar-max" => t("Maximizar", "Maximize"),
        _ => t("Cerrar", "Close"),
    };
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .w(px(46.0))
        .h(px(40.0))
        .cursor_pointer()
        .hover(move |style| {
            if danger {
                style.bg(rgb(0xC43B45))
            } else {
                style.bg(theme::tint(0.07))
            }
        })
        .window_control_area(area)
        .child(components::icon(
            icon_path,
            icon_size,
            if danger {
                rgb(theme::text())
            } else {
                rgb(theme::text_soft())
            },
        ))
}

impl AppView {
    fn render_toast(&self, toast: &Toast) -> impl IntoElement {
        div()
            .absolute()
            .bottom(px(24.0))
            .right(px(28.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(16.0))
            .py(px(12.0))
            .rounded(px(14.0))
            .bg(rgb(theme::input_bg()))
            .border_1()
            .border_color(theme::alpha(theme::mint(), 0.28))
            .shadow(theme::shadow_card())
            .child(components::icon(
                "icons/check.svg",
                16.0,
                rgb(theme::mint()),
            ))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(theme::WEIGHT_MEDIUM)
                    .child(toast.message.clone()),
            )
            .motion(
                "toast-in",
                Animation::new(Duration::from_millis(260)).with_easing(gpui::ease_out_quint()),
                |element, delta| element.opacity(delta),
            )
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::app::generator::GeneratorState;
    use crate::app::import::ImportWizardState;
    use crate::mcp_remote::McpMode;
    use av_core::{SecretString, SecureNoteData};
    use gpui::VisualTestContext;

    fn wait_for_unlock(vcx: &mut VisualTestContext, app: &gpui::Entity<AppView>) {
        for _ in 0..400 {
            vcx.run_until_parked();
            if app.read_with(vcx, |app, _| app.session.is_some()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    const TEST_MASTER_PASSWORD: &str = "CorrectHorse!2026";

    #[test]
    fn close_to_tray_respects_quit_and_preferences() {
        assert!(should_background_on_close(false, true, Screen::Unlocked));
        assert!(!should_background_on_close(false, false, Screen::Unlocked));
        assert!(!should_background_on_close(true, true, Screen::Unlocked));
        assert!(!should_background_on_close(false, true, Screen::Locked));
    }

    #[gpui::test]
    async fn text_fields_support_typing_navigation_and_clipboard(cx: &mut gpui::TestAppContext) {
        use gpui::ClipboardItem;

        let dir = tempfile::tempdir().unwrap();
        let vault_path = dir.path().join("vault.avault");
        let preferences_path = dir.path().join("preferences.json");
        let preferences = AppPreferences {
            language: LanguagePreference::En,
            auto_lock_secs: 0,
            check_updates: false,
            keychain_unlock: false,
            ..AppPreferences::default()
        };
        av_core::save_preferences(&preferences_path, &preferences).unwrap();
        VaultSession::create(&vault_path, "Personal", TEST_MASTER_PASSWORD).unwrap();

        let app_vault_path = vault_path.clone();
        let app_preferences_path = preferences_path.clone();
        let window = cx
            .update(move |cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    let vault_path = app_vault_path.clone();
                    let preferences_path = app_preferences_path.clone();
                    cx.new(move |cx| {
                        AppView::new_internal(cx, vault_path, preferences_path, false, false)
                    })
                })
            })
            .await
            .unwrap();
        let mut vcx = VisualTestContext::from_window(window.into(), cx);
        let app = window.root(&mut vcx).unwrap();
        vcx.run_until_parked();

        let focus = app.read_with(&vcx, |app, _| app.focus_handle.clone());
        vcx.update_window(window.into(), |_, window, cx| {
            window.focus(&focus, cx);
        })
        .ok();
        vcx.simulate_input(TEST_MASTER_PASSWORD);
        assert_eq!(
            app.read_with(&vcx, |app, _| app.password.clone()),
            TEST_MASTER_PASSWORD,
            "typing must insert characters into the active field"
        );

        vcx.simulate_keystrokes("ctrl-a ctrl-c");
        assert_eq!(
            vcx.read_from_clipboard().and_then(|item| item.text()),
            Some(TEST_MASTER_PASSWORD.to_string()),
            "select all + copy must write the field value to the clipboard"
        );

        vcx.write_to_clipboard(ClipboardItem::new_string("Pasted!Pass9\n".to_string()));
        vcx.simulate_keystrokes("ctrl-v");
        assert_eq!(
            app.read_with(&vcx, |app, _| app.password.clone()),
            "Pasted!Pass9",
            "paste must replace the selection and strip newlines in single-line fields"
        );

        vcx.simulate_keystrokes("ctrl-a");
        vcx.simulate_input(TEST_MASTER_PASSWORD);
        app.update(&mut vcx, |app, cx| app.submit_auth(cx));
        wait_for_unlock(&mut vcx, &app);

        app.update(&mut vcx, |app, cx| {
            app.selected_filter = Filter::All;
            app.active_field = Some(Field::Search);
            app.sync_edit_state(Field::Search.into());
            cx.notify();
        });
        vcx.update_window(window.into(), |_, window, cx| window.focus(&focus, cx))
            .ok();
        vcx.simulate_input("GitHub");
        vcx.simulate_keystrokes("left left backspace");
        assert_eq!(
            app.read_with(&vcx, |app, _| app.search_query.clone()),
            "Gitub",
            "arrow navigation and backspace must edit at the cursor"
        );

        vcx.simulate_keystrokes("home shift-right shift-right");
        assert_eq!(
            app.read_with(&vcx, |app, _| app
                .edit_selection_for(Field::Search.into(), &app.search_query)),
            Some((0, 2)),
            "shift+arrow must extend the selection"
        );
        vcx.simulate_keystrokes("ctrl-c");
        assert_eq!(
            vcx.read_from_clipboard().and_then(|item| item.text()),
            Some("Gi".to_string())
        );
        vcx.write_to_clipboard(ClipboardItem::new_string("XX".to_string()));
        vcx.simulate_keystrokes("ctrl-v");
        assert_eq!(
            app.read_with(&vcx, |app, _| app.search_query.clone()),
            "XXtub",
            "paste must replace the selected range"
        );
    }

    #[gpui::test]
    async fn wizard_settings_trash_and_overlays_render(cx: &mut gpui::TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let vault_path = dir.path().join("vault.avault");
        let preferences_path = dir.path().join("preferences.json");

        let preferences = AppPreferences {
            theme: ThemePreference::Light,
            language: LanguagePreference::En,
            auto_lock_secs: 0,
            check_updates: false,
            keychain_unlock: false,
            ..AppPreferences::default()
        };
        av_core::save_preferences(&preferences_path, &preferences).unwrap();

        VaultSession::create(&vault_path, "Personal", TEST_MASTER_PASSWORD).unwrap();

        let app_vault_path = vault_path.clone();
        let app_preferences_path = preferences_path.clone();
        let window = cx
            .update(move |cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    let vault_path = app_vault_path.clone();
                    let preferences_path = app_preferences_path.clone();
                    cx.new(move |cx| {
                        AppView::new_internal(cx, vault_path, preferences_path, false, false)
                    })
                })
            })
            .await
            .unwrap();
        let mut vcx = VisualTestContext::from_window(window.into(), cx);
        let app = window.root(&mut vcx).unwrap();

        vcx.run_until_parked();
        assert_eq!(
            app.read_with(&vcx, |app, _| app.screen),
            Screen::Locked,
            "existing vault must open locked"
        );

        app.update(&mut vcx, |app, cx| {
            app.password.push_str(TEST_MASTER_PASSWORD);
            app.submit_auth(cx);
        });
        wait_for_unlock(&mut vcx, &app);
        assert!(
            app.read_with(&vcx, |app, _| app.session.is_some()),
            "unlock must succeed with the master password"
        );

        app.update(&mut vcx, |app, cx| {
            app.set_theme_pref(ThemePreference::Dark, cx);
            app.set_auto_lock_pref(120, cx);
            app.set_background_on_close_pref(true, cx);
            app.settings_open = true;
            cx.notify();
        });
        vcx.run_until_parked();

        let saved = av_core::load_preferences(&preferences_path).unwrap();
        assert_eq!(saved.theme, ThemePreference::Dark);
        assert_eq!(saved.auto_lock_secs, 120);
        assert!(saved.background_on_close);
        assert!(saved.fetch_site_icons);

        app.update(&mut vcx, |app, cx| {
            app.set_fetch_site_icons_pref(false, cx);
            app.refresh_site_icons(cx);
        });
        assert!(
            !av_core::load_preferences(&preferences_path)
                .unwrap()
                .fetch_site_icons
        );
        app.update(&mut vcx, |app, cx| {
            app.set_fetch_site_icons_pref(true, cx);
        });
        assert!(
            av_core::load_preferences(&preferences_path)
                .unwrap()
                .fetch_site_icons
        );
        app.update(&mut vcx, |app, cx| {
            app.set_autofill_enabled_pref(false, cx);
        });
        assert!(
            !av_core::load_preferences(&preferences_path)
                .unwrap()
                .autofill_enabled
        );
        app.update(&mut vcx, |app, cx| {
            app.set_autofill_enabled_pref(true, cx);
        });
        assert!(
            av_core::load_preferences(&preferences_path)
                .unwrap()
                .autofill_enabled
        );

        app.update(&mut vcx, |app, cx| {
            app.set_sync_auto_pref(true, cx);
        });
        let sync_path = av_core::sync_config_path(&vault_path);
        let sync_config = av_core::load_sync_config(&sync_path)
            .unwrap()
            .expect("sync.json must be created");
        assert!(sync_config.enabled);
        assert!(sync_config.auto_sync);
        app.update(&mut vcx, |app, cx| {
            app.set_sync_enabled_pref(false, cx);
        });
        let sync_config = av_core::load_sync_config(&sync_path).unwrap().unwrap();
        assert!(!sync_config.enabled);
        assert!(!sync_config.auto_sync);

        let mcp_port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        app.update(&mut vcx, |app, cx| {
            app.mcp_config.port = mcp_port;
            app.mcp_config.tailscale_serve = false;
            app.set_mcp_mode(McpMode::Remote, cx);
        });
        vcx.run_until_parked();
        let remote_url = app.read_with(&vcx, |app, _| app.mcp_remote_url.clone());
        assert_eq!(remote_url, Some(format!("http://127.0.0.1:{mcp_port}/mcp")));
        let health = ureq::get(&format!("http://127.0.0.1:{mcp_port}/health"))
            .call()
            .expect("remote MCP health endpoint must respond");
        assert_eq!(health.status(), 200);
        app.update(&mut vcx, |app, cx| {
            app.settings_open = true;
            cx.notify();
        });
        vcx.run_until_parked();
        let mcp_config = crate::mcp_remote::load_mcp_config(
            &app.read_with(&vcx, |app, _| app.mcp_config_path.clone()),
        )
        .unwrap()
        .expect("mcp.json must exist");
        assert_eq!(mcp_config.mode, McpMode::Remote);
        assert!(
            mcp_config
                .token
                .as_ref()
                .is_some_and(|token| token.len() == 64)
        );
        let prompt_en = app.read_with(&vcx, |app, _| app.mcp_setup_prompt());
        assert!(prompt_en.contains("# AgentVault setup prompt"));
        assert!(prompt_en.contains("Zero-knowledge sync"));
        assert!(prompt_en.contains("Authorization"));
        assert!(prompt_en.contains(&format!("127.0.0.1:{mcp_port}")));
        app.update(&mut vcx, |app, cx| {
            app.set_language_pref(LanguagePreference::Es, cx);
        });
        let prompt_es = app.read_with(&vcx, |app, _| app.mcp_setup_prompt());
        assert!(prompt_es.contains("# Prompt de configuración de AgentVault"));
        assert!(prompt_es.contains("Sync zero-knowledge"));
        assert!(prompt_es.contains("Authorization"));
        app.update(&mut vcx, |app, cx| {
            app.set_language_pref(LanguagePreference::En, cx);
        });
        app.update(&mut vcx, |app, cx| {
            app.set_mcp_mode(McpMode::Local, cx);
            app.settings_open = false;
        });
        vcx.run_until_parked();
        assert!(app.read_with(&vcx, |app, _| app.mcp_server.is_none()));
        let mcp_config = crate::mcp_remote::load_mcp_config(
            &app.read_with(&vcx, |app, _| app.mcp_config_path.clone()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(mcp_config.mode, McpMode::Local);

        app.update(&mut vcx, |app, cx| {
            app.settings_open = false;
            app.import_wizard = Some(ImportWizardState::default());
            cx.notify();
        });
        vcx.run_until_parked();

        app.update(&mut vcx, |app, cx| {
            app.import_wizard = None;
            app.generator = Some(GeneratorState::default());
            cx.notify();
        });
        vcx.run_until_parked();

        app.update(&mut vcx, |app, cx| {
            app.generator = None;
            cx.notify();
        });

        app.update(&mut vcx, |app, cx| {
            app.autofill_picker = Some(autofill::AutofillPicker {
                target: crate::typing::WindowTarget {
                    hwnd: 1,
                    title: "Example login - Browser".to_string(),
                    native_id: String::new(),
                    process_id: 1,
                    app_name: "chrome.exe".to_string(),
                },
                candidates: vec![crate::autofill::AutofillCandidate {
                    id: uuid::Uuid::new_v4(),
                    title: "Example".to_string(),
                    subtitle: "demo@example.com".to_string(),
                    score: 120,
                    favorite: true,
                }],
                selected: 0,
            });
            cx.notify();
        });
        vcx.run_until_parked();
        app.update(&mut vcx, |app, cx| {
            app.autofill_picker = None;
            cx.notify();
        });

        let id = app.update(&mut vcx, |app, cx| {
            let session = app.session.as_mut().unwrap();
            let id = session
                .add_item(ItemDraft::new(
                    "Demo note",
                    ItemData::SecureNote(SecureNoteData {
                        body: SecretString::from("hello"),
                    }),
                ))
                .unwrap();
            session.save().unwrap();
            app.request_delete(id, "Demo note".to_string(), cx);
            app.confirm_delete(cx);
            assert!(app.session.as_ref().unwrap().item(id).is_none());
            app.restore_trash_item(id, cx);
            assert!(app.session.as_ref().unwrap().item(id).is_some());
            app.request_delete(id, "Demo note".to_string(), cx);
            app.confirm_delete(cx);
            app.request_purge_item(id, "Demo note".to_string(), cx);
            app.confirm_trash_action(cx);
            cx.notify();
            id
        });
        vcx.run_until_parked();
        assert!(
            app.read_with(&vcx, |app, _| app
                .session
                .as_ref()
                .unwrap()
                .item(id)
                .is_none()),
            "purged item must be gone"
        );
    }
}
