//! Security settings overlay: change master password with wrapped-key rekey.

use std::time::Duration;

use crate::theme::MotionExt as _;

use av_core::{LanguagePreference, ThemePreference};
use gpui::{
    Animation, AnyElement, ClickEvent, Context, CursorStyle, MouseButton, Role, SharedString, div,
    ease_out_quint, prelude::*, px, rgb,
};
use zeroize::{Zeroize, Zeroizing};

use super::{AppView, components, password_strength};
use crate::{i18n::t, t_fmt, theme};

#[derive(Default)]
pub(crate) struct ChangePasswordState {
    pub(crate) current: String,
    pub(crate) new: String,
    pub(crate) confirm: String,
    pub(crate) active: usize,
    pub(crate) show: bool,
    pub(crate) error: Option<String>,
    pub(crate) busy: bool,
}

impl Drop for ChangePasswordState {
    fn drop(&mut self) {
        self.current.zeroize();
        self.new.zeroize();
        self.confirm.zeroize();
    }
}

impl AppView {
    pub(crate) fn open_change_password(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if self.screen != super::Screen::Unlocked {
            return;
        }
        self.change_password = Some(ChangePasswordState::default());
        self.generator = None;
        self.command_palette = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn close_change_password(&mut self, cx: &mut Context<Self>) {
        if self
            .change_password
            .as_ref()
            .is_some_and(|state| state.busy)
        {
            return;
        }
        self.change_password = None;
        cx.notify();
    }

    pub(crate) fn handle_change_password_key(
        &mut self,
        key: &str,
        key_char: Option<&str>,
        shift: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(state) = self.change_password.as_mut() else {
            return false;
        };
        if state.busy {
            return true;
        }
        match key {
            "escape" => self.close_change_password(cx),
            "tab" => {
                state.active = if shift {
                    (state.active + 2) % 3
                } else {
                    (state.active + 1) % 3
                };
                cx.notify();
            }
            "enter" => self.submit_change_password(cx),
            "backspace" => {
                let value = match state.active {
                    0 => &mut state.current,
                    1 => &mut state.new,
                    _ => &mut state.confirm,
                };
                value.pop();
                state.error = None;
                cx.notify();
            }
            "space" | " " => {
                let value = match state.active {
                    0 => &mut state.current,
                    1 => &mut state.new,
                    _ => &mut state.confirm,
                };
                value.push(' ');
                state.error = None;
                cx.notify();
            }
            _ => {
                if let Some(ch) = key_char {
                    let value = match state.active {
                        0 => &mut state.current,
                        1 => &mut state.new,
                        _ => &mut state.confirm,
                    };
                    value.push_str(ch);
                    state.error = None;
                    cx.notify();
                }
            }
        }
        true
    }

    pub(crate) fn submit_change_password(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.change_password.as_mut() else {
            return;
        };
        if state.busy {
            return;
        }
        if state.current.is_empty() {
            state.error = Some(
                t(
                    "Introduce tu contraseña maestra actual.",
                    "Enter your current master password.",
                )
                .to_string(),
            );
            state.active = 0;
            cx.notify();
            return;
        }
        if state.new.chars().count() < 8 {
            state.error = Some(
                t(
                    "La nueva contraseña debe tener al menos 8 caracteres.",
                    "The new password must be at least 8 characters long.",
                )
                .to_string(),
            );
            state.active = 1;
            cx.notify();
            return;
        }
        if state.new != state.confirm {
            state.error = Some(
                t(
                    "Las contraseñas nuevas no coinciden.",
                    "The new passwords do not match.",
                )
                .to_string(),
            );
            state.active = 2;
            cx.notify();
            return;
        }
        if password_strength(&state.new).score < 2 {
            state.error = Some(
                t(
                    "Elige una contraseña más fuerte: mezcla mayúsculas, números y símbolos.",
                    "Choose a stronger password: mix uppercase, numbers and symbols.",
                )
                .to_string(),
            );
            state.active = 1;
            cx.notify();
            return;
        }
        let Some(mut session) = self.session.take() else {
            state.error = Some(t("La bóveda está bloqueada.", "The vault is locked.").to_string());
            cx.notify();
            return;
        };
        let current = Zeroizing::new(state.current.clone());
        let new = Zeroizing::new(state.new.clone());
        let new_for_keychain = Zeroizing::new(state.new.clone());
        state.busy = true;
        state.error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (session, result) = cx
                .background_executor()
                .spawn(async move {
                    let result = session.change_password(&current, &new);
                    (session, result)
                })
                .await;
            this.update(cx, |app, cx| {
                app.session = Some(session);
                let success = result.is_ok();
                if let Some(state) = app.change_password.as_mut() {
                    state.busy = false;
                    state.current.zeroize();
                    state.current.clear();
                    state.new.zeroize();
                    state.new.clear();
                    state.confirm.zeroize();
                    state.confirm.clear();
                    if let Err(err) = result {
                        state.error = Some(match err {
                            av_core::VaultError::InvalidPassword => t(
                                "La contraseña maestra actual no es correcta.",
                                "The current master password is incorrect.",
                            )
                            .to_string(),
                            av_core::VaultError::InvalidInput(message) => message,
                            other => other.to_string(),
                        });
                    }
                }
                if success {
                    app.change_password = None;
                    super::store_keychain_credential(
                        app,
                        &app.vault_path.clone(),
                        Some(new_for_keychain.as_str()),
                        cx,
                    );
                    app.show_toast(
                        t(
                            "Contraseña maestra actualizada.",
                            "Master password updated.",
                        ),
                        cx,
                    );
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn render_change_password(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = self.change_password.as_ref() else {
            return div().into_any_element();
        };
        let fields = [
            (
                t("CONTRASEÑA ACTUAL", "CURRENT PASSWORD"),
                "change-current",
                &state.current,
                t(
                    "Tu contraseña maestra actual",
                    "Your current master password",
                ),
            ),
            (
                t("NUEVA CONTRASEÑA", "NEW PASSWORD"),
                "change-new",
                &state.new,
                t(
                    "Mínimo 8 caracteres; mejor 12 o más",
                    "At least 8 characters; 12+ is better",
                ),
            ),
            (
                t("REPETIR NUEVA CONTRASEÑA", "REPEAT NEW PASSWORD"),
                "change-confirm",
                &state.confirm,
                t("Repite la nueva contraseña", "Repeat the new password"),
            ),
        ];
        let field_count = fields.len();

        let error_box = state.error.as_ref().map(|error| {
            div()
                .flex()
                .items_start()
                .gap(px(9.0))
                .px(px(12.0))
                .py(px(10.0))
                .rounded(px(12.0))
                .bg(theme::alpha(theme::danger(), 0.10))
                .border_1()
                .border_color(theme::alpha(theme::danger(), 0.26))
                .child(components::icon(
                    "icons/alert.svg",
                    15.0,
                    rgb(theme::danger()),
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .text_color(rgb(theme::danger_soft()))
                        .child(error.clone()),
                )
        });

        let card = div()
            .id("change-password-modal")
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w(px(520.0))
            .p(px(26.0))
            .rounded(px(24.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::tint(0.11))
            .shadow(theme::shadow_modal())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(42.0))
                                    .rounded(px(13.0))
                                    .bg(theme::alpha(theme::mint(), 0.11))
                                    .border_1()
                                    .border_color(theme::alpha(theme::mint(), 0.22))
                                    .child(components::icon(
                                        "icons/settings.svg",
                                        19.0,
                                        rgb(theme::mint()),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(19.0))
                                            .font_weight(theme::WEIGHT_SEMIBOLD)
                                            .text_color(rgb(theme::text()))
                                            .child(t(
                                                "Cambiar contraseña maestra",
                                                "Change master password",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgb(theme::muted()))
                                            .child(t(
                                                "La clave de datos se vuelve a envolver sin re-cifrar la bóveda.",
                                                "The data key is re-wrapped without re-encrypting the vault.",
                                            )),
                                    ),
                            ),
                    )
                    .child(components::icon_button(
                        "change-close",
                        "icons/close.svg",
                        16.0,
                        rgb(theme::muted()),
                        cx.listener(|this, _, _, cx| this.close_change_password(cx)),
                    )),
            )
            .children(fields.iter().enumerate().map(|(index, (label, id, value, placeholder))| {
                let active = state.active == index;
                let display = if value.is_empty() {
                    div()
                        .text_size(px(14.0))
                        .text_color(rgb(theme::faint()))
                        .child(*placeholder)
                        .into_any_element()
                } else if state.show {
                    div()
                        .text_size(px(14.5))
                        .text_color(rgb(theme::text()))
                        .whitespace_nowrap()
                        .child(value.to_string())
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(15.0))
                        .text_color(rgb(theme::text()))
                        .whitespace_nowrap()
                        .child("•".repeat(value.chars().count()))
                        .into_any_element()
                };
                let mut shell = components::input_shell(active, state.error.is_some())
                    .id(SharedString::from(*id))
                    .cursor(CursorStyle::IBeam)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(state) = this.change_password.as_mut() {
                                state.active = index;
                                state.error = None;
                            }
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .child(display)
                            .when(active && !value.is_empty(), |element| {
                                element.child(
                                    div()
                                        .w(px(1.5))
                                        .h(px(18.0))
                                        .rounded_full()
                                        .bg(rgb(theme::mint())),
                                )
                            }),
                    );
                if index == 0 {
                    shell = shell.child(components::icon_button(
                        "change-toggle-show",
                        if state.show {
                            "icons/eye-off.svg"
                        } else {
                            "icons/eye.svg"
                        },
                        16.0,
                        rgb(theme::muted()),
                        cx.listener(|this, _, _, cx| {
                            if let Some(state) = this.change_password.as_mut() {
                                state.show = !state.show;
                            }
                            cx.notify();
                        }),
                    ));
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(components::field_label(*label))
                    .child(shell)
                    .into_any_element()
            }))
            .children(error_box)
            .child(components::divider())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::faint()))
                            .child(t_fmt!(
                                "{} de 3 campos · Esc para cerrar",
                                "{} of 3 fields · Esc to close",
                                (state.active + 1).min(field_count)
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(components::ghost_button(
                        "change-cancel",
                        t("Cancelar", "Cancel"),
                                cx.listener(|this, _, _, cx| this.close_change_password(cx)),
                            ))
                            .child(div().w(px(222.0)).child(components::primary_button(
                        "change-submit",
                        t("Actualizar contraseña", "Update password"),
                                Some("icons/shield.svg"),
                                !state.busy && !state.new.is_empty() && !state.current.is_empty(),
                                state.busy,
                                cx.listener(|this, _, _, cx| this.submit_change_password(cx)),
                            ))),
                    ),
            )
            .motion(
                "change-password-enter",
                Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(8.0 * (1.0 - delta))),
            );

        div()
            .id("change-password-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.0))
            .bg(theme::scrim(0.74))
            .on_click(cx.listener(|this, _, _, cx| this.close_change_password(cx)))
            .child(card)
            .into_any_element()
    }
}

impl AppView {
    pub(crate) fn open_settings(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if self.screen != super::Screen::Unlocked {
            return;
        }
        self.settings_open = true;
        self.generator = None;
        self.command_palette = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = false;
        cx.notify();
    }

    pub(crate) fn set_auto_lock_pref(&mut self, secs: u64, cx: &mut Context<Self>) {
        self.preferences.auto_lock_secs = secs;
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn set_trash_retention_pref(&mut self, days: u32, cx: &mut Context<Self>) {
        self.preferences.trash_retention_days = days;
        self.persist_preferences(cx);
        if let Some(session) = self.session.as_mut() {
            let purged = session.purge_expired_trash(days, chrono::Utc::now());
            if purged > 0 {
                let _ = session.save();
            }
        }
        cx.notify();
    }

    pub(crate) fn set_theme_pref(&mut self, theme: ThemePreference, cx: &mut Context<Self>) {
        self.preferences.theme = theme;
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn set_reduce_motion_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.preferences.reduce_motion = enabled;
        theme::set_reduce_motion(enabled);
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn set_language_pref(
        &mut self,
        language: LanguagePreference,
        cx: &mut Context<Self>,
    ) {
        self.preferences.language = language;
        crate::i18n::apply_language(language);
        if let Some(tray) = &self.tray {
            tray.refresh_labels();
        }
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn set_keychain_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.preferences.keychain_unlock = enabled;
        if enabled {
            self.keychain_available = false;
            if self.screen == super::Screen::Unlocked {
                self.show_toast(
                    t(
                        "Llavero activado · la contraseña se guardará en el próximo desbloqueo.",
                        "Keychain enabled · the password will be saved on the next unlock.",
                    ),
                    cx,
                );
            }
        } else {
            if let Err(err) = av_core::delete_vault_password(&self.vault_path) {
                self.show_toast(
                    t_fmt!(
                        "No se pudo borrar la entrada del llavero: {}",
                        "Could not delete the keychain entry: {}",
                        err
                    ),
                    cx,
                );
            }
            self.keychain_available = false;
        }
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn set_background_on_close_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.preferences.background_on_close = enabled;
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn set_autofill_enabled_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.preferences.autofill_enabled = enabled;
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn set_check_updates_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.preferences.check_updates = enabled;
        self.persist_preferences(cx);
        if enabled && self.update_available.is_none() && !self.update_checking {
            self.check_for_updates(cx);
        }
        cx.notify();
    }

    fn persist_sync_config(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = av_core::save_sync_config(&self.sync_config_path, &self.sync_config) {
            self.sync_status = Some(format!(
                "{}: {err}",
                t("Error de configuración de sync", "Sync config error")
            ));
        }
        cx.notify();
    }

    pub(crate) fn set_sync_enabled_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.sync_config.enabled = enabled;
        if !enabled {
            self.sync_config.auto_sync = false;
        }
        self.persist_sync_config(cx);
    }

    pub(crate) fn set_sync_auto_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.sync_config.auto_sync = enabled;
        if enabled {
            self.sync_config.enabled = true;
        }
        self.persist_sync_config(cx);
    }

    pub(crate) fn start_sync_now(&mut self, cx: &mut Context<Self>) {
        if self.sync_busy {
            return;
        }
        if !self.sync_config.enabled {
            self.sync_status = Some(
                t(
                    "Activa la sincronización antes de sincronizar.",
                    "Enable sync before syncing.",
                )
                .to_string(),
            );
            cx.notify();
            return;
        }
        let Some(mut session) = self.session.take() else {
            self.sync_status = Some(
                t(
                    "La bóveda debe estar desbloqueada para sincronizar.",
                    "The vault must be unlocked to sync.",
                )
                .to_string(),
            );
            cx.notify();
            return;
        };
        self.sync_busy = true;
        self.sync_status = None;
        let config = self.sync_config.clone();
        cx.spawn(async move |this, cx| {
            let (session, result) = cx
                .background_executor()
                .spawn(async move {
                    let result =
                        av_core::sync_vault(&mut session, &config).map_err(|err| err.to_string());
                    (session, result)
                })
                .await;
            this.update(cx, |app, cx| {
                app.sync_busy = false;
                if app.screen != super::Screen::Unlocked || app.quitting {
                    // Locked while a background sync was in flight: drop the
                    // returned session instead of resurrecting unlocked state.
                    drop(session);
                    cx.notify();
                    return;
                }
                app.session = Some(session);
                match result {
                    Ok(report) => {
                        app.sync_status = Some(if report.pushed || report.pulled {
                            format!(
                                "{} · rev {}",
                                t("Sincronizado", "Synced"),
                                report.remote_version
                            )
                        } else {
                            t("Sin cambios", "Up to date").to_string()
                        });
                        if let Some(id) = app.selected_item
                            && app
                                .session
                                .as_ref()
                                .is_some_and(|session| session.item(id).is_none())
                        {
                            app.selected_item = None;
                            app.reveal_current = false;
                        }
                    }
                    Err(err) => {
                        app.sync_status = Some(format!(
                            "{}: {err}",
                            t("Error de sincronización", "Sync error")
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn set_auto_update_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.preferences.auto_update = enabled;
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn quit_application(&mut self, cx: &mut Context<Self>) {
        if let Some(tray) = &self.tray {
            let _ = tray.set_visible(false, "AgentVault");
        }
        self.tray = None;
        self.quitting = true;
        cx.quit();
    }

    pub(crate) fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        if self.update_checking || self.update_installing {
            return;
        }
        self.update_checking = true;
        self.update_message =
            Some(t("Buscando actualizaciones…", "Checking for updates…").to_string());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::update::check_for_update(env!("CARGO_PKG_VERSION")) })
                .await;
            this.update(cx, |app, cx| {
                app.update_checking = false;
                match result {
                    Ok(Some(update)) => {
                        let should_install = app.preferences.auto_update;
                        app.update_message = Some(t_fmt!(
                            "Actualización {} disponible.",
                            "Update {} available.",
                            update.version
                        ));
                        app.update_available = Some(update);
                        if should_install {
                            app.install_update(cx);
                        }
                    }
                    Ok(None) => {
                        app.update_available = None;
                        app.update_message =
                            Some(t("Estás al día.", "You are up to date.").to_string());
                    }
                    Err(err) => {
                        app.update_message = Some(t_fmt!(
                            "No se pudo comprobar: {}",
                            "Could not check: {}",
                            err
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn open_update_release(&mut self, cx: &mut Context<Self>) {
        if let Some(update) = &self.update_available {
            cx.open_url(&update.html_url);
        }
    }

    pub(crate) fn install_update(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.update_available.clone() else {
            return;
        };
        if self.update_installing {
            return;
        }
        self.update_installing = true;
        self.update_message = Some(
            t(
                "Descargando y verificando actualización…",
                "Downloading and verifying update…",
            )
            .to_string(),
        );
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let path = crate::update::download_update(&update)?;
                    crate::update::launch_downloaded_installer(&path)?;
                    Ok::<(), String>(())
                })
                .await;
            this.update(cx, |app, cx| {
                app.update_installing = false;
                match result {
                    Ok(()) => {
                        app.quitting = true;
                        cx.quit();
                    }
                    Err(err) => {
                        app.update_message =
                            Some(t_fmt!("Error al actualizar: {}", "Update error: {}", err));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.settings_open {
            return div().into_any_element();
        }
        let prefs = &self.preferences;

        let appearance = pref_section(
            t("APARIENCIA", "APPEARANCE"),
            vec![
                pref_row(
                    t("Tema", "Theme").to_string(),
                    Some(
                        t(
                            "Aurora Calm oscuro, claro o según el sistema.",
                            "Aurora Calm dark, light or following the system.",
                        )
                        .to_string(),
                    ),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(choice_pill(
                            "pref-theme-dark",
                            t("Oscuro", "Dark"),
                            prefs.theme == ThemePreference::Dark,
                            cx.listener(|this, _, _, cx| {
                                this.set_theme_pref(ThemePreference::Dark, cx)
                            }),
                        ))
                        .child(choice_pill(
                            "pref-theme-light",
                            t("Claro", "Light"),
                            prefs.theme == ThemePreference::Light,
                            cx.listener(|this, _, _, cx| {
                                this.set_theme_pref(ThemePreference::Light, cx)
                            }),
                        ))
                        .child(choice_pill(
                            "pref-theme-system",
                            t("Sistema", "System"),
                            prefs.theme == ThemePreference::System,
                            cx.listener(|this, _, _, cx| {
                                this.set_theme_pref(ThemePreference::System, cx)
                            }),
                        ))
                        .into_any_element(),
                ),
                pref_row(
                    t("Iconos de sitios", "Site icons").to_string(),
                    Some(
                        t(
                            "Descarga el icono directamente del dominio del login (sin servicios de terceros) y lo guarda en caché local.",
                            "Fetches the icon directly from the login's domain (no third-party services) and caches it locally.",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        "pref-site-icons",
                        t("Iconos de sitios", "Site icons"),
                        prefs.fetch_site_icons,
                        cx.listener(|this, _, _, cx| {
                            this.set_fetch_site_icons_pref(
                                !this.preferences.fetch_site_icons,
                                cx,
                            )
                        }),
                    ),
                ),
                pref_row(
                    t("Caché de iconos", "Icon cache").to_string(),
                    Some(
                        t(
                            "Borra los iconos descargados y los vuelve a cargar para los accesos actuales.",
                            "Clears downloaded icons and reloads them for current logins.",
                        )
                        .to_string(),
                    ),
                    action_button(
                        "settings-refresh-icons",
                        t("Refrescar", "Refresh"),
                        cx.listener(|this, _, _, cx| this.refresh_site_icons(cx)),
                    ),
                ),
                pref_row(
                    t("Reducir movimiento", "Reduce motion").to_string(),
                    Some(
                        t(
                            "Elimina animaciones de entrada y pulsos decorativos.",
                            "Disables entrance animations and decorative pulses.",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        "pref-reduce-motion",
                        t("Reducir movimiento", "Reduce motion"),
                        prefs.reduce_motion,
                        cx.listener(|this, _, _, cx| {
                            this.set_reduce_motion_pref(!this.preferences.reduce_motion, cx)
                        }),
                    ),
                ),
            ],
        );

        let keychain_description = if self.keychain_available {
            t(
                "Contraseña guardada en el llavero del sistema.",
                "Password saved in the system keychain.",
            )
        } else {
            t(
                "Se guardará en el llavero en el próximo desbloqueo.",
                "It will be saved to the keychain on the next unlock.",
            )
        };
        let security = pref_section(
            t("SEGURIDAD", "SECURITY"),
            vec![
                pref_row(
                    t("Auto-bloqueo", "Auto-lock").to_string(),
                    Some(
                        t(
                            "Tiempo de inactividad antes de bloquear la bóveda.",
                            "Idle time before locking the vault.",
                        )
                        .to_string(),
                    ),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(choice_pill(
                            "pref-lock-60",
                            "1 min",
                            prefs.auto_lock_secs == 60,
                            cx.listener(|this, _, _, cx| this.set_auto_lock_pref(60, cx)),
                        ))
                        .child(choice_pill(
                            "pref-lock-300",
                            "5 min",
                            prefs.auto_lock_secs == 300,
                            cx.listener(|this, _, _, cx| this.set_auto_lock_pref(300, cx)),
                        ))
                        .child(choice_pill(
                            "pref-lock-900",
                            "15 min",
                            prefs.auto_lock_secs == 900,
                            cx.listener(|this, _, _, cx| this.set_auto_lock_pref(900, cx)),
                        ))
                        .child(choice_pill(
                            "pref-lock-1800",
                            "30 min",
                            prefs.auto_lock_secs == 1800,
                            cx.listener(|this, _, _, cx| this.set_auto_lock_pref(1800, cx)),
                        ))
                        .child(choice_pill(
                            "pref-lock-never",
                            t("Nunca", "Never"),
                            prefs.auto_lock_secs == 0,
                            cx.listener(|this, _, _, cx| this.set_auto_lock_pref(0, cx)),
                        ))
                        .into_any_element(),
                ),
                pref_row(
                    t("Papelera", "Trash").to_string(),
                    Some(
                        t(
                            "Días antes de eliminar definitivamente lo borrado.",
                            "Days before permanently deleting trashed items.",
                        )
                        .to_string(),
                    ),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(choice_pill(
                            "pref-trash-7",
                            "7 d",
                            prefs.trash_retention_days == 7,
                            cx.listener(|this, _, _, cx| this.set_trash_retention_pref(7, cx)),
                        ))
                        .child(choice_pill(
                            "pref-trash-30",
                            "30 d",
                            prefs.trash_retention_days == 30,
                            cx.listener(|this, _, _, cx| this.set_trash_retention_pref(30, cx)),
                        ))
                        .child(choice_pill(
                            "pref-trash-90",
                            "90 d",
                            prefs.trash_retention_days == 90,
                            cx.listener(|this, _, _, cx| this.set_trash_retention_pref(90, cx)),
                        ))
                        .child(choice_pill(
                            "pref-trash-365",
                            "365 d",
                            prefs.trash_retention_days == 365,
                            cx.listener(|this, _, _, cx| this.set_trash_retention_pref(365, cx)),
                        ))
                        .into_any_element(),
                ),
                pref_row(
                    t("Llavero del sistema", "System keychain").to_string(),
                    Some(keychain_description.to_string()),
                    toggle_switch(
                        "pref-keychain",
                        t("Llavero del sistema", "System keychain"),
                        prefs.keychain_unlock,
                        cx.listener(|this, _, _, cx| {
                            this.set_keychain_pref(!this.preferences.keychain_unlock, cx)
                        }),
                    ),
                ),
                pref_row(
                    t("Contraseña maestra", "Master password").to_string(),
                    Some(
                        t(
                            "Vuelve a envolver la clave de la bóveda sin re-cifrarla.",
                            "Re-wraps the vault key without re-encrypting it.",
                        )
                        .to_string(),
                    ),
                    action_button(
                        "settings-change-password",
                        t("Cambiar contraseña", "Change password"),
                        cx.listener(|this, _, window, cx| this.open_change_password(window, cx)),
                    ),
                ),
            ],
        );

        let general = pref_section(
            t("GENERAL", "GENERAL"),
            vec![
                pref_row(
                    t("Idioma", "Language").to_string(),
                    Some(
                        t(
                            "Automático detecta el idioma del sistema.",
                            "Auto follows the system language.",
                        )
                        .to_string(),
                    ),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(choice_pill(
                            "pref-lang-auto",
                            t("Automático", "Auto"),
                            prefs.language == LanguagePreference::Auto,
                            cx.listener(|this, _, _, cx| {
                                this.set_language_pref(LanguagePreference::Auto, cx)
                            }),
                        ))
                        .child(choice_pill(
                            "pref-lang-es",
                            "Español",
                            prefs.language == LanguagePreference::Es,
                            cx.listener(|this, _, _, cx| {
                                this.set_language_pref(LanguagePreference::Es, cx)
                            }),
                        ))
                        .child(choice_pill(
                            "pref-lang-en",
                            "English",
                            prefs.language == LanguagePreference::En,
                            cx.listener(|this, _, _, cx| {
                                this.set_language_pref(LanguagePreference::En, cx)
                            }),
                        ))
                        .into_any_element(),
                ),
                pref_row(
                    t("Autocompletado", "Autofill").to_string(),
                    Some(
                        t(
                            "Completa usuario y contraseña en el formulario enfocado. En Windows, Ctrl+Shift+L o el botón Autocompletar verifican que el foco esté en un campo de usuario y que el siguiente sea de contraseña antes de escribir; nunca escriben la contraseña en un campo normal. En macOS/Linux usa los botones de copiar.",
                            "Fills username and password into the focused login form. On Windows, Ctrl+Shift+L or the Autofill button verify focus is in a username field and that the next field is a password field before typing; the password is never typed into a plain field. On macOS/Linux use the copy buttons.",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        "pref-autofill",
                        t("Autocompletado", "Autofill"),
                        prefs.autofill_enabled,
                        cx.listener(|this, _, _, cx| {
                            this.set_autofill_enabled_pref(
                                !this.preferences.autofill_enabled,
                                cx,
                            )
                        }),
                    ),
                ),
                pref_row(
                    t(
                        "Seguir en segundo plano al cerrar",
                        "Keep running in background on close",
                    )
                    .to_string(),
                    Some(if let Some(err) = &self.tray_error {
                        format!(
                            "{}: {err}",
                            t(
                                "Bandeja del sistema no disponible; se minimizará la ventana.",
                                "System tray unavailable; the window will be minimized.",
                            )
                        )
                    } else {
                        t(
                            "Cerrar la ventana la oculta en la bandeja del sistema y mantiene el puente MCP activo. Usa Salir para terminar.",
                            "Closing the window hides AgentVault in the system tray and keeps the MCP bridge active. Use Quit to exit.",
                        )
                        .to_string()
                    }),
                    toggle_switch(
                        "pref-background",
                        t(
                            "Seguir en segundo plano al cerrar",
                            "Keep running in background on close",
                        ),
                        prefs.background_on_close,
                        cx.listener(|this, _, _, cx| {
                            this.set_background_on_close_pref(
                                !this.preferences.background_on_close,
                                cx,
                            )
                        }),
                    ),
                ),
            ],
        );

        let data = pref_section(
            t("DATOS", "DATA"),
            vec![pref_row(
                t("Importar y exportar", "Import and export").to_string(),
                Some(
                    t(
                        "Importa 1PUX, Bitwarden, 1Password o CSV con asistente de mapeo. Las exportaciones contienen secretos en texto plano.",
                        "Import 1PUX, Bitwarden, 1Password or CSV with the mapping wizard. Exports contain plaintext secrets.",
                    )
                    .to_string(),
                ),
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(action_button(
                        "settings-import",
                        t("Importar", "Import"),
                        cx.listener(|this, _, _, cx| this.open_import_wizard(cx)),
                    ))
                    .child(action_button(
                        "settings-export-json",
                        t("Exportar JSON", "Export JSON"),
                        cx.listener(|this, _, _, cx| this.export_vault_dialog(false, cx)),
                    ))
                    .child(action_button(
                        "settings-export-csv",
                        t("Exportar CSV", "Export CSV"),
                        cx.listener(|this, _, _, cx| this.export_vault_dialog(true, cx)),
                    ))
                    .into_any_element(),
            )],
        );

        let mut update_rows = vec![
            pref_row(
                t("Buscar actualizaciones", "Check for updates").to_string(),
                Some(
                    t(
                        "Consulta GitHub Releases al iniciar AgentVault.",
                        "Queries GitHub Releases when AgentVault starts.",
                    )
                    .to_string(),
                ),
                toggle_switch(
                    "pref-check-updates",
                    t("Buscar actualizaciones", "Check for updates"),
                    prefs.check_updates,
                    cx.listener(|this, _, _, cx| {
                        this.set_check_updates_pref(!this.preferences.check_updates, cx)
                    }),
                ),
            ),
            pref_row(
                t("Instalar automáticamente", "Install automatically").to_string(),
                Some(
                    t(
                        "Descarga, verifica el SHA-256 y lanza el instalador al detectar una versión nueva (solo Windows).",
                        "Downloads, verifies SHA-256 and launches the installer when a new version is found (Windows only).",
                    )
                    .to_string(),
                ),
                toggle_switch(
                    "pref-auto-update",
                    t("Instalar automáticamente", "Install automatically"),
                    prefs.auto_update,
                    cx.listener(|this, _, _, cx| {
                        this.set_auto_update_pref(!this.preferences.auto_update, cx)
                    }),
                ),
            ),
        ];
        update_rows.push(update_status_row(
            &self.update_message,
            self.update_available.as_ref(),
            self.update_checking,
            self.update_installing,
            cx,
        ));

        let updates = pref_section(t("ACTUALIZACIONES", "UPDATES"), update_rows);

        let sync_status = if self.sync_busy {
            t("Sincronizando…", "Syncing…").to_string()
        } else {
            self.sync_status
                .clone()
                .unwrap_or_else(|| t("Sin sincronizar", "Not synced yet").to_string())
        };
        let sync_section = pref_section(
            t("SINCRONIZACIÓN", "SYNC"),
            vec![
                pref_row(
                    t("Sync cifrado", "Encrypted sync").to_string(),
                    Some(
                        t(
                            "Solo viaja el archivo .avault cifrado; el relay nunca ve la contraseña maestra. Cambia relay o token con `av sync-config`.",
                            "Only the encrypted .avault file leaves the device; the relay never sees the master password. Change relay or token with `av sync-config`.",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        "pref-sync-enabled",
                        t("Sincronización cifrada", "Encrypted sync"),
                        self.sync_config.enabled,
                        cx.listener(|this, _, _, cx| {
                            this.set_sync_enabled_pref(!this.sync_config.enabled, cx)
                        }),
                    ),
                ),
                pref_row(
                    t("Relay", "Relay").to_string(),
                    Some(format!("{} · {sync_status}", self.sync_config.relay_url)),
                    action_button(
                        "sync-now",
                        if self.sync_busy {
                            t("Sincronizando…", "Syncing…")
                        } else {
                            t("Sincronizar ahora", "Sync now")
                        },
                        cx.listener(|this, _, _, cx| this.start_sync_now(cx)),
                    ),
                ),
                pref_row(
                    t("Sincronización automática", "Automatic sync").to_string(),
                    Some(
                        t(
                            "Cada minuto mientras la bóveda esté desbloqueada.",
                            "Every minute while the vault is unlocked.",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        "pref-sync-auto",
                        t("Sincronización automática", "Automatic sync"),
                        self.sync_config.auto_sync,
                        cx.listener(|this, _, _, cx| {
                            this.set_sync_auto_pref(!this.sync_config.auto_sync, cx)
                        }),
                    ),
                ),
            ],
        );

        let mcp_section = self.render_mcp_settings(cx);
        let card = div()
            .id("settings-card")
            .w_full()
            .max_w(px(700.0))
            .max_h(px((self.viewport_height - 56.0).max(420.0)))
            .flex()
            .flex_col()
            .rounded(px(24.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::tint(0.10))
            .shadow(theme::shadow_modal())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .px(px(24.0))
                    .py(px(18.0))
                    .border_b_1()
                    .border_color(theme::tint(0.06))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(38.0))
                                    .rounded(px(12.0))
                                    .bg(theme::alpha(theme::mint(), 0.11))
                                    .border_1()
                                    .border_color(theme::alpha(theme::mint(), 0.22))
                                    .child(components::icon(
                                        "icons/settings.svg",
                                        18.0,
                                        rgb(theme::mint()),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(theme::WEIGHT_SEMIBOLD)
                                            .text_color(rgb(theme::text()))
                                            .child(t("Ajustes", "Settings")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(rgb(theme::muted()))
                                            .child(t_fmt!(
                                                "AgentVault {}",
                                                "AgentVault {}",
                                                env!("CARGO_PKG_VERSION")
                                            )),
                                    ),
                            ),
                    )
                    .child(components::icon_button(
                        "settings-close",
                        "icons/close.svg",
                        16.0,
                        rgb(theme::muted()),
                        cx.listener(|this, _, _, cx| this.close_settings(cx)),
                    )),
            )
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(24.0))
                    .py(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(appearance)
                    .child(security)
                    .child(general)
                    .child(sync_section)
                    .child(mcp_section)
                    .child(data)
                    .child(updates),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .px(px(24.0))
                    .py(px(14.0))
                    .border_t_1()
                    .border_color(theme::tint(0.06))
                    .child(components::ghost_button(
                        "settings-quit",
                        t("Salir de AgentVault", "Quit AgentVault"),
                        cx.listener(|this, _, _, cx| this.quit_application(cx)),
                    ))
                    .child(components::ghost_button(
                        "settings-done",
                        t("Cerrar", "Close"),
                        cx.listener(|this, _, _, cx| this.close_settings(cx)),
                    )),
            );

        div()
            .id("settings-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.0))
            .bg(theme::scrim(0.74))
            .on_click(cx.listener(|this, _, _, cx| this.close_settings(cx)))
            .child(card)
            .into_any_element()
    }
}

pub(super) fn pref_section(label: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(7.0))
        .child(components::section_label(label))
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(px(16.0))
                .bg(theme::tint(0.03))
                .border_1()
                .border_color(theme::tint(0.07))
                .overflow_hidden()
                .children(rows),
        )
        .into_any_element()
}

pub(super) fn pref_row(
    title: String,
    description: Option<String>,
    control: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .px(px(14.0))
        .py(px(11.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .min_w(px(0.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(title),
                )
                .when_some(description, |element, description| {
                    element.child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(16.0))
                            .text_color(rgb(theme::muted()))
                            .child(description),
                    )
                }),
        )
        .child(div().flex_none().child(control))
        .into_any_element()
}

pub(super) fn choice_pill(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let label: SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_selected(active)
        .flex()
        .items_center()
        .justify_center()
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(9.0))
        .bg(if active {
            theme::alpha(theme::mint(), 0.14)
        } else {
            theme::tint(0.04)
        })
        .border_1()
        .border_color(if active {
            theme::alpha(theme::mint(), 0.30)
        } else {
            theme::tint(0.07)
        })
        .text_size(px(11.0))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(if active {
            rgb(theme::mint())
        } else {
            rgb(theme::text_soft())
        })
        .cursor_pointer()
        .hover(|style| style.bg(theme::tint(0.08)))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

pub(super) fn action_button(
    id: &'static str,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let label: SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.0))
        .px(px(12.0))
        .rounded(px(9.0))
        .bg(theme::tint(0.06))
        .border_1()
        .border_color(theme::tint(0.09))
        .text_size(px(11.5))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(rgb(theme::text_soft()))
        .cursor_pointer()
        .hover(|style| style.bg(theme::tint(0.10)))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

pub(super) fn toggle_switch(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(label.into())
        .aria_toggled(gpui::Toggled::from(active))
        .flex()
        .items_center()
        .w(px(42.0))
        .h(px(24.0))
        .rounded_full()
        .bg(if active {
            theme::alpha(theme::mint(), 0.62)
        } else {
            theme::tint(0.12)
        })
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .size(px(18.0))
                .rounded_full()
                .bg(if active {
                    rgb(theme::ink())
                } else {
                    rgb(theme::text_soft())
                })
                .ml(px(if active { 21.0 } else { 3.0 })),
        )
        .into_any_element()
}

fn update_status_row(
    message: &Option<String>,
    available: Option<&crate::update::AvailableUpdate>,
    checking: bool,
    installing: bool,
    cx: &mut Context<AppView>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(14.0))
        .py(px(10.0))
        .border_t_1()
        .border_color(theme::tint(0.06))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(11.5))
                .text_color(rgb(theme::text_soft()))
                .child(message.clone().unwrap_or_else(|| {
                    t("Comprobación manual disponible.", "Manual check available.").to_string()
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .when(available.is_some() && !installing, |element| {
                    element
                        .child(action_button(
                            "update-open-release",
                            t("Ver release", "View release"),
                            cx.listener(|this, _, _, cx| this.open_update_release(cx)),
                        ))
                        .child(action_button(
                            "update-install",
                            t("Instalar", "Install"),
                            cx.listener(|this, _, _, cx| this.install_update(cx)),
                        ))
                })
                .when(!checking && !installing, |element| {
                    element.child(action_button(
                        "update-check-now",
                        t("Buscar ahora", "Check now"),
                        cx.listener(|this, _, _, cx| this.check_for_updates(cx)),
                    ))
                }),
        )
        .into_any_element()
}
