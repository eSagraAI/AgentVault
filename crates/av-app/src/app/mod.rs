mod auth;
mod components;
mod modal;
mod overview;
mod palette;
mod shell;

use std::{path::PathBuf, time::Duration};

use av_core::{ItemData, ItemDraft, ItemKind, LoginData, SecretString, VaultError, VaultSession};
use gpui::{
    Animation, AnimationExt as _, ClipboardItem, Context, FocusHandle, KeyDownEvent, ObjectFit,
    Render, Window, div, img, prelude::*, px, rgb,
};
use zeroize::Zeroize;

use crate::theme;

const STRENGTH_MIN_SCORE: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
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
    Kind(ItemKind),
}

impl Filter {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Overview => "Resumen",
            Self::All => "Todos los elementos",
            Self::Favorites => "Favoritos",
            Self::Kind(kind) => theme::kind_label(kind),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    MasterPassword,
    ConfirmPassword,
    Search,
    AddTitle,
    AddUsername,
    AddPassword,
    AddUrl,
    AddNotes,
}

impl Field {
    fn next_modal(self) -> Self {
        match self {
            Self::AddTitle => Self::AddUsername,
            Self::AddUsername => Self::AddPassword,
            Self::AddPassword => Self::AddUrl,
            Self::AddUrl => Self::AddNotes,
            Self::AddNotes => Self::AddTitle,
            other => other,
        }
    }

    fn prev_modal(self) -> Self {
        match self {
            Self::AddTitle => Self::AddNotes,
            Self::AddUsername => Self::AddTitle,
            Self::AddPassword => Self::AddUsername,
            Self::AddUrl => Self::AddPassword,
            Self::AddNotes => Self::AddUrl,
            other => other,
        }
    }
}

#[derive(Default)]
pub(crate) struct AddLoginModal {
    pub(crate) title: String,
    pub(crate) username: String,
    pub(crate) password: String,
    pub(crate) url: String,
    pub(crate) notes: String,
    pub(crate) show_password: bool,
    pub(crate) error: Option<String>,
}

impl Drop for AddLoginModal {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}

impl AddLoginModal {
    fn set_password(&mut self, value: String) {
        self.password = value;
    }

    fn field_mut(&mut self, field: Field) -> Option<&mut String> {
        match field {
            Field::AddTitle => Some(&mut self.title),
            Field::AddUsername => Some(&mut self.username),
            Field::AddPassword => Some(&mut self.password),
            Field::AddUrl => Some(&mut self.url),
            Field::AddNotes => Some(&mut self.notes),
            _ => None,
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
    Lock,
    ShowOverview,
    ShowAll,
    ShowFavorites,
    ShowKind(ItemKind),
    CopyMcpConfig,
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
            label: "Sin contraseña",
            color: theme::FAINT,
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
        0 | 1 => ("Débil", theme::DANGER),
        2 => ("Aceptable", theme::AMBER),
        3 => ("Buena", theme::SKY),
        _ => ("Excelente", theme::MINT),
    };
    Strength {
        score,
        label,
        color,
    }
}

pub(crate) fn friendly_error(error: &VaultError) -> String {
    match error {
        VaultError::InvalidPassword => {
            "Contraseña maestra incorrecta o la bóveda fue alterada.".to_string()
        }
        VaultError::AlreadyExists(_) => "Ya existe una bóveda en esa ruta.".to_string(),
        VaultError::InvalidInput(message) if message.contains("master password") => {
            "La contraseña maestra debe tener al menos 8 caracteres.".to_string()
        }
        VaultError::InvalidInput(message) => message.clone(),
        VaultError::Io(err) => format!("No se pudo acceder al archivo de la bóveda: {err}"),
        other => other.to_string(),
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
    pub(crate) selected_filter: Filter,
    pub(crate) search_query: String,
    pub(crate) selected_item: Option<uuid::Uuid>,
    pub(crate) reveal_current: bool,
    pub(crate) modal: Option<AddLoginModal>,
    pub(crate) command_palette: Option<CommandPalette>,
    pub(crate) toast: Option<Toast>,
    pub(crate) session: Option<VaultSession>,
    pub(crate) viewport_width: f32,
    pub(crate) viewport_height: f32,
    _bounds_subscription: Option<gpui::Subscription>,
    next_ticket: u64,
}

impl AppView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let vault_path = av_core::resolve_vault_path();
        let screen = if vault_path.exists() {
            Screen::Locked
        } else {
            Screen::Onboarding
        };
        let empty = String::new();
        Self {
            focus_handle: cx.focus_handle(),
            vault_path,
            screen,
            password: empty,
            confirm_password: String::new(),
            show_password: false,
            error: None,
            busy: false,
            active_field: Some(Field::MasterPassword),
            selected_filter: Filter::All,
            search_query: String::new(),
            selected_item: None,
            reveal_current: false,
            modal: None,
            command_palette: None,
            toast: None,
            session: None,
            viewport_width: 1240.0,
            viewport_height: 800.0,
            _bounds_subscription: None,
            next_ticket: 0,
        }
    }

    pub(crate) fn observe_bounds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn auth_field_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::ConfirmPassword => &mut self.confirm_password,
            _ => &mut self.password,
        }
    }

    pub(crate) fn activate_field(
        &mut self,
        field: Field,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_field = Some(field);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.selected_filter = filter;
        self.active_field = None;
        if filter == Filter::Overview {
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
                    Filter::Overview => false,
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
        self.modal = Some(AddLoginModal::default());
        self.active_field = Some(Field::AddTitle);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        self.active_field = None;
        cx.notify();
    }

    pub(crate) fn submit_auth(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match self.screen {
            Screen::Onboarding => {
                if self.password.chars().count() < 8 {
                    self.error =
                        Some("La contraseña maestra debe tener al menos 8 caracteres.".to_string());
                    cx.notify();
                    return;
                }
                if self.password != self.confirm_password {
                    self.error = Some("Las contraseñas no coinciden.".to_string());
                    cx.notify();
                    return;
                }
                if password_strength(&self.password).score < STRENGTH_MIN_SCORE {
                    self.error = Some(
                        "Elige una contraseña maestra más fuerte: mezcla mayúsculas, números y símbolos."
                            .to_string(),
                    );
                    cx.notify();
                    return;
                }
                let path = self.vault_path.clone();
                let master = zeroize::Zeroizing::new(self.password.clone());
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
                            Ok(session) => app.on_unlocked(session),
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
                    self.error = Some("Introduce tu contraseña maestra.".to_string());
                    cx.notify();
                    return;
                }
                let path = self.vault_path.clone();
                let master = zeroize::Zeroizing::new(self.password.clone());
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
                            Ok(session) => app.on_unlocked(session),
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

    fn on_unlocked(&mut self, session: VaultSession) {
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
        self.session = Some(session);
        self.screen = Screen::Unlocked;
    }

    pub(crate) fn lock_vault(&mut self, cx: &mut Context<Self>) {
        self.session = None;
        self.password.zeroize();
        self.password.clear();
        self.confirm_password.zeroize();
        self.confirm_password.clear();
        self.show_password = false;
        self.search_query.clear();
        self.modal = None;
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
        if modal.title.trim().is_empty() {
            if let Some(modal) = self.modal.as_mut() {
                modal.error = Some("El título es obligatorio.".to_string());
            }
            self.active_field = Some(Field::AddTitle);
            cx.notify();
            return;
        }

        let urls = if modal.url.trim().is_empty() {
            Vec::new()
        } else {
            vec![modal.url.trim().to_string()]
        };
        let mut draft = ItemDraft::new(
            modal.title.trim(),
            ItemData::Login(LoginData::new(
                modal.username.trim().to_string(),
                SecretString::new(modal.password.clone()),
                urls,
            )),
        );
        if !modal.notes.trim().is_empty() {
            draft.notes = Some(modal.notes.clone());
        }

        let result = match self.session.as_mut() {
            Some(session) => session
                .add_item(draft)
                .and_then(|id| session.save().map(|_| id)),
            None => Err(VaultError::InvalidInput(
                "la bóveda está bloqueada".to_string(),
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
                self.show_toast("Acceso guardado.", cx);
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
        if self.modal.is_some() {
            return "Nuevo acceso".to_string();
        }
        if self.command_palette.is_some() {
            return "Comandos".to_string();
        }
        match self.screen {
            Screen::Onboarding => "Nueva bóveda".to_string(),
            Screen::Locked => "Bloqueada".to_string(),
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
            .bg(theme::alpha(0x070C16, 0.74))
            .border_b_1()
            .border_color(theme::alpha(0xFFFFFF, 0.05))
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
                            .text_color(rgb(theme::TEXT_SOFT))
                            .child("AgentVault"),
                    )
                    .child(div().size(px(3.0)).rounded_full().bg(rgb(theme::FAINT)))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::MUTED))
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

        let commands: [(&str, &str, &'static str, u32, PaletteAction); 6] = [
            (
                "Nuevo acceso",
                "Crear un acceso nuevo",
                "icons/plus.svg",
                theme::MINT,
                PaletteAction::NewLogin,
            ),
            (
                "Ver resumen",
                "Vista general y acceso de agentes",
                "icons/shield.svg",
                theme::MINT,
                PaletteAction::ShowOverview,
            ),
            (
                "Ver todos los elementos",
                "Mostrar la lista completa",
                "icons/grid.svg",
                theme::SKY,
                PaletteAction::ShowAll,
            ),
            (
                "Ver favoritos",
                "Elementos marcados con estrella",
                "icons/star.svg",
                theme::AMBER,
                PaletteAction::ShowFavorites,
            ),
            (
                "Copiar configuración MCP",
                "JSON para tu cliente de agentes",
                "icons/spark.svg",
                theme::VIOLET,
                PaletteAction::CopyMcpConfig,
            ),
            (
                "Bloquear bóveda",
                "Cerrar la sesión",
                "icons/log-out.svg",
                theme::DANGER,
                PaletteAction::Lock,
            ),
        ];

        for (title, subtitle, icon_path, accent, action) in commands {
            if entries.len() >= 10 {
                break;
            }
            if matches(title, subtitle) {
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
                let title = format!("Ir a {}", theme::category_label(*kind));
                let subtitle = format!("Filtrar por {}", theme::kind_label(*kind));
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
            PaletteAction::Lock => self.lock_vault(cx),
            PaletteAction::ShowOverview => self.set_filter(Filter::Overview, cx),
            PaletteAction::ShowAll => self.set_filter(Filter::All, cx),
            PaletteAction::ShowFavorites => self.set_filter(Filter::Favorites, cx),
            PaletteAction::ShowKind(kind) => self.set_filter(Filter::Kind(kind), cx),
            PaletteAction::CopyMcpConfig => self.copy_mcp_config(cx),
            PaletteAction::OpenItem(id) => self.open_item(id, cx),
        }
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn copy_mcp_config(&mut self, cx: &mut Context<Self>) {
        let binary_name = if cfg!(target_os = "windows") {
            "agentvault-mcp.exe"
        } else {
            "agentvault-mcp"
        };
        let mcp_bin = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join(binary_name)))
            .unwrap_or_else(|| PathBuf::from(binary_name));
        let config = serde_json::json!({
            "mcpServers": {
                "agentvault": {
                    "command": mcp_bin.to_string_lossy().to_string(),
                    "args": ["--stdio"],
                    "env": {
                        "AGENTVAULT_PATH": self.vault_path.to_string_lossy().to_string()
                    }
                }
            }
        });
        let text = serde_json::to_string_pretty(&config).unwrap_or_default();
        cx.write_to_clipboard(ClipboardItem::new_string(text));

        self.next_ticket += 1;
        let ticket = self.next_ticket;
        self.toast = Some(Toast {
            message: "Configuración MCP copiada.".to_string(),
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
                "Secreto copiado · se borrará en 20 s".to_string()
            } else {
                "Copiado".to_string()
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
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        let secondary = keystroke.modifiers.control || keystroke.modifiers.platform;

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
                    return;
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
                    return;
                }
                "backspace" => {
                    if let Some(palette) = self.command_palette.as_mut() {
                        palette.query.pop();
                        palette.selected = 0;
                    }
                    cx.notify();
                    return;
                }
                "space" | " " => {
                    if let Some(palette) = self.command_palette.as_mut() {
                        palette.query.push(' ');
                        palette.selected = 0;
                    }
                    cx.notify();
                    return;
                }
                _ => {}
            }
            if let Some(ch) = keystroke.key_char.as_ref() {
                if let Some(palette) = self.command_palette.as_mut() {
                    palette.query.push_str(ch);
                    palette.selected = 0;
                }
                cx.notify();
            }
            return;
        }

        if secondary && key == "enter" && self.modal.is_some() {
            self.submit_modal(cx);
            return;
        }
        if secondary {
            return;
        }

        // Modal form capture.
        if self.modal.is_some() {
            let field = self.active_field.unwrap_or(Field::AddTitle);
            match key {
                "tab" => {
                    let next = if keystroke.modifiers.shift {
                        field.prev_modal()
                    } else {
                        field.next_modal()
                    };
                    self.active_field = Some(next);
                    cx.notify();
                    return;
                }
                "enter" => {
                    if field != Field::AddNotes {
                        self.submit_modal(cx);
                        return;
                    }
                    if let Some(modal) = self.modal.as_mut() {
                        modal.notes.push('\n');
                    }
                    cx.notify();
                    return;
                }
                "backspace" => {
                    if let Some(modal) = self.modal.as_mut()
                        && let Some(value) = modal.field_mut(field)
                    {
                        value.pop();
                    }
                    cx.notify();
                    return;
                }
                "space" | " " => {
                    if let Some(modal) = self.modal.as_mut()
                        && let Some(value) = modal.field_mut(field)
                    {
                        value.push(' ');
                    }
                    cx.notify();
                    return;
                }
                _ => {}
            }
            if let Some(ch) = keystroke.key_char.as_ref() {
                if let Some(modal) = self.modal.as_mut()
                    && let Some(value) = modal.field_mut(field)
                {
                    value.push_str(ch);
                    modal.error = None;
                }
                cx.notify();
            }
            return;
        }

        match self.screen {
            Screen::Onboarding | Screen::Locked => {
                let field = self.active_field.unwrap_or(Field::MasterPassword);
                match key {
                    "tab" => {
                        if self.screen == Screen::Onboarding {
                            self.active_field = Some(match field {
                                Field::ConfirmPassword => Field::MasterPassword,
                                _ => Field::ConfirmPassword,
                            });
                            cx.notify();
                        }
                        return;
                    }
                    "enter" => {
                        self.submit_auth(cx);
                        return;
                    }
                    "backspace" => {
                        self.auth_field_mut(field).pop();
                        self.error = None;
                        cx.notify();
                        return;
                    }
                    "space" | " " => {
                        self.auth_field_mut(field).push(' ');
                        self.error = None;
                        cx.notify();
                        return;
                    }
                    _ => {}
                }
                if let Some(ch) = keystroke.key_char.as_ref() {
                    self.auth_field_mut(field).push_str(ch);
                    self.error = None;
                    cx.notify();
                }
            }
            Screen::Unlocked => {
                if key == "tab" {
                    self.active_field = Some(Field::Search);
                    cx.notify();
                    return;
                }
                if self.active_field == Some(Field::Search) {
                    if self.selected_filter == Filter::Overview {
                        self.selected_filter = Filter::All;
                    }
                    match key {
                        "backspace" => {
                            self.search_query.pop();
                            cx.notify();
                            return;
                        }
                        "space" | " " => {
                            self.search_query.push(' ');
                            cx.notify();
                            return;
                        }
                        _ => {}
                    }
                    if let Some(ch) = keystroke.key_char.as_ref() {
                        self.search_query.push_str(ch);
                        cx.notify();
                    }
                } else if key == "/" || keystroke.key_char.as_deref() == Some("/") {
                    self.active_field = Some(Field::Search);
                    cx.notify();
                }
            }
        }
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport_width = window.viewport_size().width / px(1.0);
        self.viewport_height = window.viewport_size().height / px(1.0);

        let mut root = div()
            .id("agentvault-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(theme::INK))
            .font_family(theme::ui_font())
            .text_color(rgb(theme::TEXT))
            .child(
                div().absolute().top_0().left_0().size_full().child(
                    img("branding/aurora-bg.png")
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                ),
            );

        let content = match self.screen {
            Screen::Onboarding => self.render_auth(true, cx),
            Screen::Locked => self.render_auth(false, cx),
            Screen::Unlocked => self.render_shell(cx),
        };

        let mut stage = div().relative().size_full().flex().flex_col();
        #[cfg(target_os = "windows")]
        {
            stage = stage.child(self.render_titlebar(cx));
        }

        let mut body = div().relative().flex_1().min_h(px(0.0)).child(content);
        if self.command_palette.is_some() {
            body = body.child(self.render_command_palette(cx));
        }
        if self.modal.is_some() {
            body = body.child(self.render_modal(cx));
        }
        if let Some(toast) = self.toast.as_ref() {
            body = body.child(self.render_toast(toast));
        }
        root = root.child(stage.child(body));
        root
    }
}

#[cfg(target_os = "windows")]
fn titlebar_button(
    id: &'static str,
    icon_path: &'static str,
    icon_size: f32,
    area: gpui::WindowControlArea,
    danger: bool,
) -> impl IntoElement {
    div()
        .id(id)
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
                style.bg(theme::alpha(0xFFFFFF, 0.07))
            }
        })
        .window_control_area(area)
        .child(components::icon(
            icon_path,
            icon_size,
            if danger {
                rgb(theme::TEXT)
            } else {
                rgb(theme::TEXT_SOFT)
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
            .bg(rgb(0x0F1B2D))
            .border_1()
            .border_color(theme::alpha(theme::MINT, 0.28))
            .shadow(theme::shadow_card())
            .child(components::icon("icons/check.svg", 16.0, rgb(theme::MINT)))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(theme::WEIGHT_MEDIUM)
                    .child(toast.message.clone()),
            )
            .with_animation(
                "toast-in",
                Animation::new(Duration::from_millis(260)).with_easing(gpui::ease_out_quint()),
                |element, delta| element.opacity(delta),
            )
    }
}
