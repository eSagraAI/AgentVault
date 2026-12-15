//! Agent access bridge: IPC request handling, approvals, temporary grants,
//! local audit log and the Agents activity screen.

use std::{
    fs::OpenOptions,
    io::Write,
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};

use av_core::{ItemData, Redactor, redact_text};
use av_ipc::{
    AgentAuditEntry, AgentScope, AppError, AppRequest, AppResponse, SecretAction,
    VaultStatusPayload, item_detail, secret_fields, transport::IncomingRequest,
    usable_secret_value,
};
use chrono::Utc;
use gpui::{AnyElement, Context, div, prelude::*, px, rgb};
use uuid::Uuid;

use super::{AppView, Filter, components};
use crate::{
    i18n::t,
    t_fmt, theme,
    typing::{self, WindowTarget},
};

/// Default lifetime of an approved grant in seconds.
pub(crate) const APPROVAL_TTL_SECS: u64 = 60;

pub(crate) enum PendingAction {
    UseSecret { id: Uuid, field: String },
}

pub(crate) struct PendingApproval {
    pub(crate) client_name: String,
    pub(crate) tool: &'static str,
    pub(crate) tool_label: &'static str,
    pub(crate) item_id: Uuid,
    pub(crate) item_title: String,
    pub(crate) field_label: String,
    pub(crate) reason: Option<String>,
    pub(crate) scope: AgentScope,
    pub(crate) secret_action: SecretAction,
    pub(crate) target: Option<WindowTarget>,
    pub(crate) action: PendingAction,
    pub(crate) respond: mpsc::SyncSender<AppResponse>,
    pub(crate) created_at: Instant,
    pub(crate) ttl_secs: u64,
}

pub(crate) struct AgentGrant {
    pub(crate) client: String,
    pub(crate) item_id: Uuid,
    pub(crate) field: String,
    pub(crate) secret_action: SecretAction,
    pub(crate) target_hwnd: Option<isize>,
    pub(crate) scope: AgentScope,
    pub(crate) expires_at: Instant,
}

fn audit_path(vault_path: &Path) -> std::path::PathBuf {
    vault_path.with_extension("audit.jsonl")
}

pub(crate) fn load_audit_log(vault_path: &Path) -> Vec<AgentAuditEntry> {
    let Ok(text) = std::fs::read_to_string(audit_path(vault_path)) else {
        return Vec::new();
    };
    let mut entries: Vec<AgentAuditEntry> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<AgentAuditEntry>(line).ok())
        .map(|mut entry| {
            entry.client = redact_text(&entry.client);
            entry.tool = redact_text(&entry.tool);
            entry.outcome = redact_text(&entry.outcome);
            entry
        })
        .collect();
    entries.reverse();
    entries.truncate(200);
    entries
}

fn push_audit_file(vault_path: &Path, entry: &AgentAuditEntry) {
    let path = audit_path(vault_path);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path)
        && let Ok(line) = serde_json::to_string(entry)
    {
        let _ = writeln!(file, "{line}");
    }
}

fn parse_item_id(id: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(id).map_err(|_| AppError {
        code: "invalid_id".to_string(),
        message: t(
            "El identificador del elemento no es válido.",
            "The item identifier is not valid.",
        )
        .to_string(),
    })
}

fn locked_error() -> AppResponse {
    AppResponse::Error(AppError {
        code: "locked".to_string(),
        message: t(
            "La bóveda está bloqueada. Desbloquéala en AgentVault Desktop.",
            "The vault is locked. Unlock it in AgentVault Desktop.",
        )
        .to_string(),
    })
}

fn error_response(code: &str, message: impl Into<String>) -> AppResponse {
    AppResponse::Error(AppError {
        code: code.to_string(),
        message: message.into(),
    })
}

/// Scrubs every string in an agent-facing response immediately before it
/// leaves the desktop app. Known vault secret values and their common
/// encodings are removed first, then pattern-based redaction runs. The
/// generated-password response is intentionally untouched: it is a brand-new
/// secret returned by the `generate_password` tool, not a stored vault value.
fn sanitize_agent_response(response: AppResponse, redactor: &Redactor) -> AppResponse {
    match response {
        AppResponse::Error(mut error) => {
            error.code = redactor.redact(&error.code);
            error.message = redactor.redact(&error.message);
            AppResponse::Error(error)
        }
        AppResponse::Status(mut status) => {
            status.vault_path = redactor.redact(&status.vault_path);
            status.vault_name = status
                .vault_name
                .as_deref()
                .map(|name| redactor.redact(name));
            AppResponse::Status(status)
        }
        AppResponse::Items(items) => AppResponse::Items(
            items
                .into_iter()
                .map(|mut item| {
                    item.title = redactor.redact(&item.title);
                    item.subtitle = item.subtitle.as_deref().map(|value| redactor.redact(value));
                    item.site = item.site.as_deref().map(|value| redactor.redact(value));
                    item.tags = item.tags.iter().map(|tag| redactor.redact(tag)).collect();
                    item
                })
                .collect(),
        ),
        AppResponse::Item(mut detail) => {
            detail.title = redactor.redact(&detail.title);
            detail.subtitle = detail
                .subtitle
                .as_deref()
                .map(|value| redactor.redact(value));
            detail.tags = detail.tags.iter().map(|tag| redactor.redact(tag)).collect();
            detail.notes = detail.notes.as_deref().map(|value| redactor.redact(value));
            for field in &mut detail.fields {
                field.name = redactor.redact(&field.name);
                field.label = redactor.redact(&field.label);
                field.value = field.value.as_deref().map(|value| redactor.redact(value));
            }
            AppResponse::Item(detail)
        }
        AppResponse::SecretUsed {
            id,
            field,
            action,
            clipboard_clear_seconds,
        } => AppResponse::SecretUsed {
            id,
            field: redactor.redact(&field),
            action: redactor.redact(&action),
            clipboard_clear_seconds,
        },
        other => other,
    }
}

fn tool_for_request(request: &AppRequest) -> &'static str {
    match request {
        AppRequest::Hello { .. } => "hello",
        AppRequest::Status => av_ipc::tools::VAULT_STATUS,
        AppRequest::SearchItems { .. } => av_ipc::tools::SEARCH_ITEMS,
        AppRequest::GetItem { .. } => av_ipc::tools::GET_ITEM,
        AppRequest::UseSecret { .. } => av_ipc::tools::USE_SECRET,
        AppRequest::VaultHealth => av_ipc::tools::VAULT_HEALTH,
        AppRequest::Lock => "lock",
        AppRequest::GeneratePassword(_) => av_ipc::tools::GENERATE_PASSWORD,
    }
}

fn field_label(field: &str) -> String {
    match field {
        secret_fields::PASSWORD => t("Contraseña", "Password").to_string(),
        secret_fields::TOTP => t("Código TOTP", "TOTP code").to_string(),
        secret_fields::TOTP_SECRET => t("Secreto TOTP", "TOTP secret").to_string(),
        secret_fields::KEY => t("Clave API", "API key").to_string(),
        secret_fields::BODY => t("Contenido de nota", "Note body").to_string(),
        secret_fields::CARD_NUMBER => t("Número de tarjeta", "Card number").to_string(),
        secret_fields::CVV => "CVV".to_string(),
        secret_fields::PRIVATE_KEY => t("Clave privada SSH", "SSH private key").to_string(),
        secret_fields::PASSPHRASE => t("Frase de paso SSH", "SSH passphrase").to_string(),
        secret_fields::NOTES => t("Notas", "Notes").to_string(),
        other => other.to_string(),
    }
}

impl AppView {
    fn redactor_for_items(&self, ids: &[Uuid]) -> Redactor {
        let Some(session) = self.session.as_ref() else {
            return Redactor::new();
        };
        if ids.is_empty() {
            return Redactor::from_vault(session.vault());
        }
        let mut redactor = Redactor::new();
        for item in &session.vault().items {
            if ids.contains(&item.id) {
                redactor.register_item(item);
            }
        }
        redactor
    }

    fn sanitize_response(&self, response: AppResponse) -> AppResponse {
        if matches!(
            &response,
            AppResponse::Hello { .. }
                | AppResponse::Health(_)
                | AppResponse::GeneratedPassword { .. }
        ) {
            return response;
        }
        let ids: Vec<Uuid> = match &response {
            AppResponse::Items(items) => items.iter().map(|item| item.id).collect(),
            AppResponse::Item(detail) => vec![detail.id],
            AppResponse::SecretUsed { id, .. } => vec![*id],
            _ => Vec::new(),
        };
        let redactor = self.redactor_for_items(&ids);
        sanitize_agent_response(response, &redactor)
    }

    pub(crate) fn record_audit(
        &mut self,
        client: String,
        tool: &'static str,
        item_id: Option<Uuid>,
        outcome: &str,
    ) {
        let entry = AgentAuditEntry {
            timestamp: Utc::now(),
            client: redact_text(&client),
            tool: redact_text(tool),
            item_id,
            outcome: redact_text(outcome),
        };
        push_audit_file(&self.vault_path, &entry);
        self.audit_log.insert(0, entry);
        self.audit_log.truncate(200);
    }

    #[allow(clippy::too_many_arguments)]
    fn reply_ipc(
        &mut self,
        respond: mpsc::SyncSender<AppResponse>,
        client: &str,
        tool: &'static str,
        item_id: Option<Uuid>,
        response: AppResponse,
        outcome: &str,
        cx: &mut Context<Self>,
    ) {
        let response = self.sanitize_response(response);
        self.record_audit(client.to_string(), tool, item_id, outcome);
        let _ = respond.try_send(response);
        cx.notify();
    }

    fn has_grant(
        &mut self,
        client: &str,
        item_id: Uuid,
        field: &str,
        secret_action: SecretAction,
        target_hwnd: Option<isize>,
    ) -> bool {
        let now = Instant::now();
        self.grants.retain(|grant| grant.expires_at > now);
        self.grants.iter().any(|grant| {
            grant.client == client
                && grant.item_id == item_id
                && grant.field == field
                && grant.secret_action == secret_action
                && grant.target_hwnd == target_hwnd
                && grant.scope == AgentScope::SecretUse
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn add_grant(
        &mut self,
        client: String,
        item_id: Uuid,
        field: String,
        secret_action: SecretAction,
        target_hwnd: Option<isize>,
        ttl_secs: u64,
    ) {
        let now = Instant::now();
        self.grants.retain(|grant| grant.expires_at > now);
        self.grants.retain(|grant| {
            !(grant.client == client
                && grant.item_id == item_id
                && grant.field == field
                && grant.secret_action == secret_action
                && grant.target_hwnd == target_hwnd)
        });
        self.grants.push(AgentGrant {
            client,
            item_id,
            field,
            secret_action,
            target_hwnd,
            scope: AgentScope::SecretUse,
            expires_at: now + Duration::from_secs(ttl_secs),
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn queue_approval(
        &mut self,
        client_name: String,
        tool: &'static str,
        tool_label: &'static str,
        item_id: Uuid,
        item_title: String,
        field_label: String,
        reason: Option<String>,
        scope: AgentScope,
        secret_action: SecretAction,
        target: Option<WindowTarget>,
        action: PendingAction,
        respond: mpsc::SyncSender<AppResponse>,
        cx: &mut Context<Self>,
    ) {
        let redactor = self.redactor_for_items(&[item_id]);
        let client_name = redactor.redact(&client_name);
        let item_title = redactor.redact(&item_title);
        let reason = reason
            .map(|reason| redactor.redact(reason.trim()))
            .map(|reason| reason.chars().take(220).collect::<String>())
            .filter(|reason| !reason.is_empty());
        self.record_audit(client_name.clone(), tool, Some(item_id), "pending");
        self.pending_approvals.push_back(PendingApproval {
            client_name,
            tool,
            tool_label,
            item_id,
            item_title,
            field_label,
            reason,
            scope,
            secret_action,
            target,
            action,
            respond,
            created_at: Instant::now(),
            ttl_secs: APPROVAL_TTL_SECS,
        });
        cx.notify();
    }

    fn recent_target(&self) -> Option<WindowTarget> {
        self.last_target
            .as_ref()
            .filter(|(_, captured_at)| captured_at.elapsed() < Duration::from_secs(300))
            .map(|(target, _)| target.clone())
    }

    pub(crate) fn handle_ipc_request(&mut self, event: IncomingRequest, cx: &mut Context<Self>) {
        let IncomingRequest {
            client_name,
            request,
            respond,
            ..
        } = event;
        let client_name = redact_text(&client_name);
        let tool = tool_for_request(&request);

        if !self.agent_access_enabled
            && !matches!(
                request,
                AppRequest::Status
                    | AppRequest::Lock
                    | AppRequest::GeneratePassword(_)
                    | AppRequest::Hello { .. }
            )
        {
            let response = error_response(
                "agent_access_disabled",
                t(
                    "El acceso de agentes está desactivado en AgentVault Desktop.",
                    "Agent access is disabled in AgentVault Desktop.",
                ),
            );
            self.reply_ipc(respond, &client_name, tool, None, response, "denied", cx);
            return;
        }

        match request {
            AppRequest::Hello {
                protocol_version, ..
            } => {
                let response = if protocol_version == av_ipc::IPC_PROTOCOL_VERSION {
                    AppResponse::Hello { protocol_version }
                } else {
                    error_response(
                        "protocol_mismatch",
                        t(
                            "Versión de protocolo no soportada.",
                            "Unsupported protocol version.",
                        ),
                    )
                };
                self.reply_ipc(respond, &client_name, tool, None, response, "allowed", cx);
            }
            AppRequest::Status => {
                let response = AppResponse::Status(VaultStatusPayload {
                    vault_exists: self.vault_path.is_file(),
                    vault_path: self.vault_path.to_string_lossy().into_owned(),
                    unlocked: self.session.is_some(),
                    vault_name: self
                        .session
                        .as_ref()
                        .map(|session| session.name().to_string()),
                    item_count: self.session.as_ref().map(|session| session.len()),
                });
                self.reply_ipc(respond, &client_name, tool, None, response, "allowed", cx);
            }
            AppRequest::SearchItems { query, limit } => {
                let Some(session) = self.session.as_ref() else {
                    let response = locked_error();
                    self.reply_ipc(respond, &client_name, tool, None, response, "locked", cx);
                    return;
                };
                let limit = limit.unwrap_or(20).clamp(1, 50);
                let mut items = session.search(&query);
                items.truncate(limit);
                let response = AppResponse::Items(items);
                self.reply_ipc(respond, &client_name, tool, None, response, "allowed", cx);
            }
            AppRequest::VaultHealth => {
                let Some(session) = self.session.as_ref() else {
                    let response = locked_error();
                    self.reply_ipc(respond, &client_name, tool, None, response, "locked", cx);
                    return;
                };
                let response = AppResponse::Health(session.health_report());
                self.reply_ipc(respond, &client_name, tool, None, response, "allowed", cx);
            }
            AppRequest::Lock => {
                let response = AppResponse::Status(VaultStatusPayload {
                    vault_exists: self.vault_path.is_file(),
                    vault_path: self.vault_path.to_string_lossy().into_owned(),
                    unlocked: false,
                    vault_name: None,
                    item_count: None,
                });
                self.reply_ipc(respond, &client_name, tool, None, response, "allowed", cx);
                self.lock_vault(cx);
            }
            AppRequest::GeneratePassword(options) => {
                let response = match av_core::generate_password(&options) {
                    Ok(generated) => {
                        let value = generated.password;
                        AppResponse::GeneratedPassword {
                            password: value,
                            entropy_bits: generated.entropy_bits,
                        }
                    }
                    Err(err) => error_response("invalid_options", err.to_string()),
                };
                let outcome = if matches!(response, AppResponse::GeneratedPassword { .. }) {
                    "allowed"
                } else {
                    "error"
                };
                self.reply_ipc(respond, &client_name, tool, None, response, outcome, cx);
            }
            AppRequest::GetItem { id } => {
                let Some(session) = self.session.as_ref() else {
                    let response = locked_error();
                    self.reply_ipc(respond, &client_name, tool, None, response, "locked", cx);
                    return;
                };
                let id = match parse_item_id(&id) {
                    Ok(id) => id,
                    Err(err) => {
                        let response = AppResponse::Error(err);
                        self.reply_ipc(respond, &client_name, tool, None, response, "error", cx);
                        return;
                    }
                };
                let Some(item) = session.item(id).cloned() else {
                    let response = error_response(
                        "not_found",
                        t("Elemento no disponible.", "Item not available."),
                    );
                    self.reply_ipc(respond, &client_name, tool, Some(id), response, "error", cx);
                    return;
                };
                let response = AppResponse::Item(item_detail(&item));
                self.reply_ipc(
                    respond,
                    &client_name,
                    tool,
                    Some(id),
                    response,
                    "allowed",
                    cx,
                );
            }
            AppRequest::UseSecret {
                id,
                field,
                reason,
                action,
            } => {
                let Some(session) = self.session.as_ref() else {
                    let response = locked_error();
                    self.reply_ipc(respond, &client_name, tool, None, response, "locked", cx);
                    return;
                };
                let id = match parse_item_id(&id) {
                    Ok(id) => id,
                    Err(err) => {
                        let response = AppResponse::Error(err);
                        self.reply_ipc(respond, &client_name, tool, None, response, "error", cx);
                        return;
                    }
                };
                let Some(item) = session.item(id).cloned() else {
                    let response = error_response(
                        "not_found",
                        t("Elemento no disponible.", "Item not available."),
                    );
                    self.reply_ipc(respond, &client_name, tool, Some(id), response, "error", cx);
                    return;
                };
                let Some(value) = usable_secret_value(&item, &field, av_core::now_unix_secs())
                else {
                    let response = error_response(
                        "field_unavailable",
                        t("Campo no disponible.", "Field not available."),
                    );
                    self.reply_ipc(respond, &client_name, tool, Some(id), response, "error", cx);
                    return;
                };

                let target = if action == SecretAction::Type {
                    typing::foreground_target().or_else(|| self.recent_target())
                } else {
                    None
                };
                if action == SecretAction::Type && target.is_none() {
                    let response = error_response(
                        "no_target_window",
                        t(
                            "No hay una ventana externa enfocada para insertar. Enfoca la aplicación de destino y reintenta, o solicita action=clipboard.",
                            "No external window is focused for insertion. Focus the target application and retry, or request action=clipboard.",
                        ),
                    );
                    self.reply_ipc(respond, &client_name, tool, Some(id), response, "error", cx);
                    return;
                }
                if let Some(target) = target.as_ref() {
                    self.last_target = Some((target.clone(), Instant::now()));
                }
                let target_hwnd = target.as_ref().map(WindowTarget::key);
                if self.has_grant(&client_name, id, &field, action, target_hwnd) {
                    let response =
                        self.execute_secret_action(id, &field, action, value, target.as_ref(), cx);
                    let outcome = if matches!(response, AppResponse::Error(_)) {
                        "error"
                    } else {
                        "allowed"
                    };
                    self.reply_ipc(respond, &client_name, tool, Some(id), response, outcome, cx);
                    return;
                }
                let item_title = item.title.clone();
                let label = field_label(&field);
                let tool_label = match action {
                    SecretAction::Type => t(
                        "Insertar secreto en la ventana",
                        "Insert secret into window",
                    ),
                    SecretAction::Clipboard => {
                        t("Copiar secreto al portapapeles", "Copy secret to clipboard")
                    }
                };
                self.queue_approval(
                    client_name,
                    tool,
                    tool_label,
                    id,
                    item_title,
                    label,
                    reason,
                    AgentScope::SecretUse,
                    action,
                    target,
                    PendingAction::UseSecret { id, field },
                    respond,
                    cx,
                );
            }
        }
    }

    fn execute_secret_action(
        &mut self,
        id: Uuid,
        field: &str,
        secret_action: SecretAction,
        value: String,
        target: Option<&WindowTarget>,
        cx: &mut Context<Self>,
    ) -> AppResponse {
        match secret_action {
            SecretAction::Type => match target {
                Some(target) => match typing::type_text(target, &value) {
                    Ok(()) => AppResponse::SecretUsed {
                        id,
                        field: field.to_string(),
                        action: SecretAction::Type.as_str().to_string(),
                        clipboard_clear_seconds: 0,
                    },
                    Err(message) => error_response("insert_failed", message),
                },
                None => error_response(
                    "no_target_window",
                    t(
                        "No hay una ventana destino disponible para insertar.",
                        "No target window is available for insertion.",
                    ),
                ),
            },
            SecretAction::Clipboard => {
                self.copy_value(value, true, cx);
                AppResponse::SecretUsed {
                    id,
                    field: field.to_string(),
                    action: SecretAction::Clipboard.as_str().to_string(),
                    clipboard_clear_seconds: 20,
                }
            }
        }
    }

    pub(crate) fn approve_front_approval(&mut self, remember: bool, cx: &mut Context<Self>) {
        let Some(approval) = self.pending_approvals.pop_front() else {
            return;
        };
        let response = match &approval.action {
            PendingAction::UseSecret { id, field } => {
                let item = self
                    .session
                    .as_ref()
                    .and_then(|session| session.item(*id).cloned());
                match item
                    .and_then(|item| usable_secret_value(&item, field, av_core::now_unix_secs()))
                {
                    Some(value) => self.execute_secret_action(
                        *id,
                        field,
                        approval.secret_action,
                        value,
                        approval.target.as_ref(),
                        cx,
                    ),
                    None => error_response(
                        "field_unavailable",
                        t("Campo no disponible.", "Field not available."),
                    ),
                }
            }
        };

        let allowed = !matches!(response, AppResponse::Error(_));
        if allowed && remember {
            let field = match &approval.action {
                PendingAction::UseSecret { field, .. } => field.clone(),
            };
            self.add_grant(
                approval.client_name.clone(),
                approval.item_id,
                field,
                approval.secret_action,
                approval.target.as_ref().map(WindowTarget::key),
                approval.ttl_secs,
            );
        }
        self.record_audit(
            approval.client_name,
            approval.tool,
            Some(approval.item_id),
            if allowed { "allowed" } else { "error" },
        );
        let _ = approval.respond.try_send(response);
        cx.notify();
    }

    pub(crate) fn deny_front_approval(&mut self, cx: &mut Context<Self>) {
        let Some(approval) = self.pending_approvals.pop_front() else {
            return;
        };
        self.record_audit(
            approval.client_name,
            approval.tool,
            Some(approval.item_id),
            "denied",
        );
        let _ = approval.respond.try_send(error_response(
            "denied",
            t(
                "El usuario denegó la solicitud.",
                "The user denied the request.",
            ),
        ));
        cx.notify();
    }

    fn expire_front_approval(&mut self, cx: &mut Context<Self>) {
        let Some(approval) = self.pending_approvals.pop_front() else {
            return;
        };
        self.record_audit(
            approval.client_name,
            approval.tool,
            Some(approval.item_id),
            "expired",
        );
        let _ = approval.respond.try_send(error_response(
            "expired",
            t(
                "La solicitud de aprobación caducó.",
                "The approval request expired.",
            ),
        ));
        cx.notify();
    }

    pub(crate) fn deny_all_pending_on_lock(&mut self, cx: &mut Context<Self>) {
        while let Some(approval) = self.pending_approvals.pop_front() {
            self.record_audit(
                approval.client_name,
                approval.tool,
                Some(approval.item_id),
                "locked",
            );
            let _ = approval.respond.try_send(error_response(
                "locked",
                t(
                    "La bóveda se bloqueó antes de responder.",
                    "The vault was locked before a response could be sent.",
                ),
            ));
        }
        cx.notify();
    }

    pub(crate) fn handle_approval_key(
        &mut self,
        key: &str,
        secondary: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.pending_approvals.is_empty() {
            return false;
        }
        match key {
            "escape" => self.deny_front_approval(cx),
            "enter" => self.approve_front_approval(secondary, cx),
            _ => {}
        }
        true
    }

    pub(crate) fn on_tick(&mut self, cx: &mut Context<Self>) {
        self.clock_tick = self.clock_tick.wrapping_add(1);
        if self.screen == super::Screen::Unlocked
            && let Some(target) = typing::foreground_target()
        {
            self.last_target = Some((target, Instant::now()));
        }
        let mut changed = false;
        while self.pending_approvals.front().is_some_and(|approval| {
            approval.created_at.elapsed() >= Duration::from_secs(approval.ttl_secs)
        }) {
            self.expire_front_approval(cx);
            changed = true;
        }
        let before = self.grants.len();
        let now = Instant::now();
        self.grants.retain(|grant| grant.expires_at > now);
        if self.grants.len() != before {
            changed = true;
        }
        let auto_lock_secs = self.preferences.auto_lock_secs;
        if self.screen == super::Screen::Unlocked
            && auto_lock_secs > 0
            && self.last_activity.elapsed() >= Duration::from_secs(auto_lock_secs)
        {
            self.lock_vault(cx);
            return;
        }
        let mut purged_trash = 0usize;
        let mut purge_error = None;
        if let Some(session) = self.session.as_mut() {
            purged_trash = session
                .purge_expired_trash(self.preferences.trash_retention_days, chrono::Utc::now());
            if purged_trash > 0
                && let Err(err) = session.save()
            {
                purge_error = Some(super::friendly_error(&err));
            }
        }
        if purged_trash > 0 {
            changed = true;
            self.show_toast(
                t_fmt!(
                    "{} elementos eliminados definitivamente de la papelera.",
                    "{} items permanently deleted from trash.",
                    purged_trash
                ),
                cx,
            );
        }
        if let Some(err) = purge_error {
            self.show_toast(err, cx);
        }
        if self.screen == super::Screen::Unlocked
            && self.sync_config.enabled
            && self.sync_config.auto_sync
            && !self.sync_busy
            && self.session.is_some()
            && self.clock_tick.is_multiple_of(60)
        {
            self.start_sync_now(cx);
        }
        let has_totp = self.selected_item.is_some_and(|id| {
            self.session
                .as_ref()
                .and_then(|session| session.item(id))
                .is_some_and(|item| {
                    matches!(&item.data, ItemData::Login(login) if login.totp_secret.is_some())
                })
        });
        if changed
            || has_totp
            || !self.pending_approvals.is_empty()
            || self.selected_filter == Filter::Agents
            || self.selected_filter == Filter::Trash
        {
            cx.notify();
        }
    }

    pub(crate) fn toggle_agent_access(&mut self, cx: &mut Context<Self>) {
        self.agent_access_enabled = !self.agent_access_enabled;
        if !self.agent_access_enabled {
            self.grants.clear();
        }
        cx.notify();
    }

    pub(crate) fn revoke_all_grants(&mut self, cx: &mut Context<Self>) {
        self.grants.clear();
        cx.notify();
    }

    pub(crate) fn render_approval_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(approval) = self.pending_approvals.front() else {
            return div().into_any_element();
        };
        let remaining = approval
            .ttl_secs
            .saturating_sub(approval.created_at.elapsed().as_secs());

        let action_label = match approval.secret_action {
            SecretAction::Type => t(
                "Insertar en la ventana destino",
                "Insert into the target window",
            ),
            SecretAction::Clipboard => t(
                "Copiar al portapapeles (borrado a 20 s)",
                "Copy to clipboard (cleared after 20 s)",
            ),
        };
        let card = div()
            .id("agent-approval-modal")
            .flex()
            .flex_col()
            .gap(px(18.0))
            .w(px(560.0))
            .p(px(28.0))
            .rounded(px(24.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::alpha(theme::violet(), 0.28))
            .shadow(theme::shadow_modal())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(13.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(46.0))
                            .rounded(px(14.0))
                            .bg(theme::alpha(theme::violet(), 0.14))
                            .border_1()
                            .border_color(theme::alpha(theme::violet(), 0.24))
                            .child(components::icon(
                                "icons/spark.svg",
                                21.0,
                                rgb(theme::violet()),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::violet()))
                                    .child(t("SOLICITUD DE AGENTE", "AGENT REQUEST")),
                            )
                            .child(
                                div()
                                    .text_size(px(21.0))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child(approval.tool_label),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .p(px(16.0))
                    .rounded(px(16.0))
                    .bg(theme::tint(0.035))
                    .border_1()
                    .border_color(theme::tint(0.07))
                    .child(approval_detail_row(
                        t("Agente", "Agent"),
                        approval.client_name.clone(),
                    ))
                    .child(approval_detail_row(
                        t("Elemento", "Item"),
                        approval.item_title.clone(),
                    ))
                    .child(approval_detail_row(
                        t("Campo", "Field"),
                        approval.field_label.clone(),
                    ))
                    .child(approval_detail_row(
                        t("Acción", "Action"),
                        action_label.to_string(),
                    ))
                    .when(
                        approval.secret_action == SecretAction::Type,
                        |element| {
                            element.child(approval_detail_row(
                                t("Destino", "Target"),
                                approval
                                    .target
                                    .as_ref()
                                    .map(|target| target.title.clone())
                                    .unwrap_or_else(|| {
                                        t("Ventana no detectada", "Window not detected").to_string()
                                    }),
                            ))
                        },
                    )
                    .when(approval.reason.is_some(), |element| {
                        element.child(approval_detail_row(
                            t("Motivo", "Reason"),
                            approval.reason.clone().unwrap_or_default(),
                        ))
                    })
                    .child(approval_detail_row(
                        t("Permiso", "Permission"),
                        match approval.scope {
                            AgentScope::VaultStatus => t(
                                "Ver si la bóveda está disponible y desbloqueada.",
                                "Check whether the vault is available and unlocked.",
                            ),
                            AgentScope::VaultSearch => t(
                                "Buscar elementos por metadatos que no son secretos.",
                                "Search items by non-secret metadata.",
                            ),
                            AgentScope::SecretUse => t(
                                "Copiar o insertar un secreto en tu nombre sin mostrar su valor al agente.",
                                "Copy or insert a secret on your behalf without showing its value to the agent.",
                            ),
                            AgentScope::VaultWrite => t(
                                "Crear, editar o eliminar elementos.",
                                "Create, edit or delete items.",
                            ),
                        }
                        .to_string(),
                    )),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(rgb(theme::muted()))
                    .child(match approval.secret_action {
                        SecretAction::Type => t_fmt!(
                            "Si permites, AgentVault enfocará la ventana destino e insertará el valor directamente, sin pasar por el portapapeles. El agente solo recibe una confirmación: nunca ve el secreto. Caduca en {} s.",
                            "If you allow it, AgentVault will focus the target window and type the value directly, without using the clipboard. The agent only receives a confirmation and never sees the secret. Expires in {} s.",
                            remaining
                        ),
                        SecretAction::Clipboard => t_fmt!(
                            "Si permites, AgentVault copiará el valor al portapapeles y lo borrará a los 20 s. El agente solo recibe una confirmación: nunca ve el secreto. Caduca en {} s.",
                            "If you allow it, AgentVault will copy the value to the clipboard and clear it after 20 s. The agent only receives a confirmation and never sees the secret. Expires in {} s.",
                            remaining
                        ),
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(9.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::faint()))
                            .child(t(
                                "Esc deniega · Enter permite una vez · Ctrl+Enter permite 1 min solo para este agente, elemento, campo y ventana",
                                "Esc denies · Enter allows once · Ctrl+Enter allows 1 min for this agent, item, field and window only",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(9.0))
                            .child(components::ghost_button(
                                "approval-deny",
                                t("Denegar", "Deny"),
                                cx.listener(|this, _, _, cx| this.deny_front_approval(cx)),
                            ))
                            .child(components::ghost_button(
                                "approval-once",
                                t("Solo una vez", "Once only"),
                                cx.listener(|this, _, _, cx| {
                                    this.approve_front_approval(false, cx)
                                }),
                            ))
                            .child(
                                div().w(px(188.0)).child(components::primary_button(
                                    "approval-allow",
                                    t("Permitir 1 min", "Allow 1 min"),
                                    Some("icons/check.svg"),
                                    true,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.approve_front_approval(true, cx)
                                    }),
                                )),
                            ),
                    ),
            )
            .into_any_element();

        div()
            .id("approval-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.0))
            .bg(theme::scrim(0.78))
            .child(card)
            .into_any_element()
    }

    pub(crate) fn render_agents_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let active_grants = self
            .grants
            .iter()
            .filter(|grant| grant.expires_at > Instant::now())
            .count();
        let enabled = self.agent_access_enabled;

        let mut entries: Vec<AnyElement> = self
            .audit_log
            .iter()
            .map(|entry| {
                let outcome_color = match entry.outcome.as_str() {
                    "allowed" => theme::mint(),
                    "denied" => theme::danger(),
                    "pending" => theme::amber(),
                    "expired" => theme::iris(),
                    _ => theme::muted(),
                };
                let outcome_label = match entry.outcome.as_str() {
                    "allowed" => t("Permitido", "Allowed"),
                    "denied" => t("Denegado", "Denied"),
                    "pending" => t("Pendiente", "Pending"),
                    "expired" => t("Caducado", "Expired"),
                    "locked" => t("Bóveda bloqueada", "Vault locked"),
                    _ => t("Error", "Error"),
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .px(px(14.0))
                    .py(px(11.0))
                    .rounded(px(12.0))
                    .bg(theme::tint(0.03))
                    .border_1()
                    .border_color(theme::tint(0.06))
                    .child(div().size(px(7.0)).rounded_full().bg(rgb(outcome_color)))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child(format!("{} · {}", entry.tool, entry.client)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme::muted()))
                                    .child(format!(
                                        "{} · {}",
                                        entry.timestamp.format("%d/%m %H:%M:%S"),
                                        entry
                                            .item_id
                                            .map(|id| {
                                                t_fmt!(
                                                    "elemento {}",
                                                    "item {}",
                                                    &id.to_string()[..8]
                                                )
                                            })
                                            .unwrap_or_else(|| {
                                                t("sin elemento", "no item").to_string()
                                            }),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .bg(theme::alpha(outcome_color, 0.12))
                            .text_size(px(10.5))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(outcome_color))
                            .child(outcome_label),
                    )
                    .into_any_element()
            })
            .collect();

        if entries.is_empty() {
            entries.push(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .py(px(44.0))
                    .child(components::icon(
                        "icons/spark.svg",
                        28.0,
                        rgb(theme::faint()),
                    ))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text_soft()))
                            .child(t(
                                "Todavía no hay actividad de agentes",
                                "No agent activity yet",
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgb(theme::muted()))
                            .child(
                                t(
                                    "Cuando un agente conectado consulte o pida un secreto, aparecerá aquí.",
                                    "When a connected agent queries or requests a secret, it will show up here.",
                                ),
                            ),
                    )
                    .into_any_element(),
            );
        }

        let grant_rows: Vec<AnyElement> = self
            .grants
            .iter()
            .filter(|grant| grant.expires_at > Instant::now())
            .map(|grant| {
                let remaining = grant
                    .expires_at
                    .saturating_duration_since(Instant::now())
                    .as_secs();
                let action = match grant.secret_action {
                    SecretAction::Type => t("insertar", "insert"),
                    SecretAction::Clipboard => t("portapapeles", "clipboard"),
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(12.0))
                    .bg(theme::alpha(theme::violet(), 0.06))
                    .border_1()
                    .border_color(theme::alpha(theme::violet(), 0.16))
                    .child(div().size(px(6.0)).rounded_full().bg(rgb(theme::violet())))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(12.0))
                            .text_color(rgb(theme::text()))
                            .child(format!(
                                "{} · {} · {} ({})",
                                grant.client,
                                field_label(&grant.field),
                                action,
                                if grant.target_hwnd.is_some() {
                                    t("ventana concreta", "specific window")
                                } else {
                                    t("sin ventana", "no window")
                                }
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::mint()))
                            .child(format!("{remaining} s")),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .id("agents-view-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .px(px(30.0))
            .py(px(26.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::violet()))
                                    .child(t("AGENTES", "AGENTS")),
                            )
                            .child(
                                div()
                                    .text_size(px(24.0))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child(t("Actividad de agentes", "Agent activity")),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(theme::muted()))
                                    .child(
                                        t(
                                            "Consulta qué ha pedido cada agente y controla los permisos temporales.",
                                            "See what each agent has requested and manage temporary permissions.",
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(components::ghost_button(
                                "agents-refresh",
                                if active_grants > 0 {
                                    t("Revocar permisos", "Revoke permissions")
                                } else {
                                    t("Sin permisos activos", "No active permissions")
                                },
                                cx.listener(|this, _, _, cx| this.revoke_all_grants(cx)),
                            )),
                    ),
            )
            .child(
                components::glass_card()
                    .p(px(18.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child(t("Acceso de agentes", "Agent access")),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme::muted()))
                                    .child(if enabled {
                                        t(
                                            "Activo · metadatos por defecto; los secretos requieren aprobación.",
                                            "Enabled · metadata by default; secrets require approval.",
                                        )
                                    } else {
                                        t(
                                            "Desactivado · solo se responde al estado de la bóveda.",
                                            "Disabled · only vault status is answered.",
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("agents-toggle-access")
                            .h(px(36.0))
                            .px(px(14.0))
                            .rounded(px(11.0))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .bg(if enabled {
                                theme::alpha(theme::mint(), 0.14)
                            } else {
                                theme::alpha(theme::danger(), 0.14)
                            })
                            .border_1()
                            .border_color(if enabled {
                                theme::alpha(theme::mint(), 0.28)
                            } else {
                                theme::alpha(theme::danger(), 0.28)
                            })
                            .text_size(px(12.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(if enabled {
                                rgb(theme::mint())
                            } else {
                                rgb(theme::danger())
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_agent_access(cx)))
                            .child(if enabled {
                                t("Desactivar", "Disable")
                            } else {
                                t("Activar", "Enable")
                            }),
                    ),
            )
            .when(!grant_rows.is_empty(), |element| {
                element
                    .child(components::section_label(t(
                        "PERMISOS ACTIVOS · 1 MIN",
                        "ACTIVE PERMISSIONS · 1 MIN",
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .children(grant_rows),
                    )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(components::section_label(t(
                        "HISTORIAL LOCAL",
                        "LOCAL HISTORY",
                    )))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::faint()))
                            .child(t_fmt!(
                                "{} registros",
                                "{} records",
                                self.audit_log.len()
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(entries),
            )
            .into_any_element()
    }
}

fn approval_detail_row(label: &'static str, value: String) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(12.0))
        .child(
            div()
                .w(px(82.0))
                .flex_none()
                .text_size(px(10.5))
                .font_weight(theme::WEIGHT_SEMIBOLD)
                .text_color(rgb(theme::faint()))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(12.5))
                .text_color(rgb(theme::text()))
                .child(value),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use av_core::{ItemKind, ItemSummary, REDACTED_SECRET};

    #[test]
    fn sanitize_agent_response_redacts_known_values_and_patterns() {
        let mut redactor = Redactor::new();
        redactor.register_secret("hunter2-uncommon");

        let error = sanitize_agent_response(
            AppResponse::Error(AppError {
                code: "upstream".to_string(),
                message: format!(
                    "leaked hunter2-uncommon and {}",
                    concat!("sk-", "live-1234567890abcdef")
                ),
            }),
            &redactor,
        );
        let AppResponse::Error(error) = error else {
            panic!("expected error response");
        };
        assert!(!error.message.contains("hunter2-uncommon"));
        assert!(
            !error
                .message
                .contains(concat!("sk-", "live-1234567890abcdef"))
        );
        assert_eq!(error.message.matches(REDACTED_SECRET).count(), 2);

        let items = sanitize_agent_response(
            AppResponse::Items(vec![ItemSummary {
                id: Uuid::nil(),
                title: "hunter2-uncommon".to_string(),
                kind: ItemKind::Login,
                subtitle: Some(format!(
                    "token={}",
                    concat!("ghp_", "abcdefghijklmnopqrstuvwxyz123456")
                )),
                site: None,
                favorite: false,
                tags: vec!["hunter2-uncommon".to_string()],
                updated_at: Utc::now(),
            }]),
            &redactor,
        );
        let AppResponse::Items(items) = items else {
            panic!("expected items response");
        };
        assert!(!items[0].title.contains("hunter2-uncommon"));
        assert!(
            !items[0]
                .subtitle
                .as_deref()
                .unwrap()
                .contains(concat!("ghp_", "abcdefghijklmnopqrstuvwxyz123456"))
        );
        assert!(!items[0].tags[0].contains("hunter2-uncommon"));
    }

    #[test]
    fn generated_password_response_is_not_redacted() {
        let redactor = Redactor::new();
        let generated = concat!("AbCdEfGhIjKlMnOpQrStUvWx", "12345678").to_string();
        let mut payload = serde_json::Map::new();
        payload.insert(
            "password".to_string(),
            serde_json::Value::String(generated.clone()),
        );
        payload.insert("entropy_bits".to_string(), serde_json::json!(150.0));
        let response: AppResponse = serde_json::from_value(serde_json::json!({
            "kind": "generated_password",
            "data": serde_json::Value::Object(payload),
        }))
        .expect("valid generated password response");
        let response = sanitize_agent_response(response, &redactor);
        let AppResponse::GeneratedPassword { password, .. } = response else {
            panic!("expected generated password response");
        };
        assert_eq!(password, generated);
    }
}
