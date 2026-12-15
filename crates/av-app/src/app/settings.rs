//! Security settings overlay: change master password with wrapped-key rekey.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, CursorStyle, MouseButton, SharedString, div,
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
                .bg(theme::alpha(theme::DANGER, 0.10))
                .border_1()
                .border_color(theme::alpha(theme::DANGER, 0.26))
                .child(components::icon(
                    "icons/alert.svg",
                    15.0,
                    rgb(theme::DANGER),
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .text_color(rgb(0xFFC2CC))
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
            .border_color(theme::alpha(0xFFFFFF, 0.11))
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
                                    .bg(theme::alpha(theme::MINT, 0.11))
                                    .border_1()
                                    .border_color(theme::alpha(theme::MINT, 0.22))
                                    .child(components::icon(
                                        "icons/settings.svg",
                                        19.0,
                                        rgb(theme::MINT),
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
                                            .text_color(rgb(theme::TEXT))
                                            .child(t(
                                                "Cambiar contraseña maestra",
                                                "Change master password",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgb(theme::MUTED))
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
                        rgb(theme::MUTED),
                        cx.listener(|this, _, _, cx| this.close_change_password(cx)),
                    )),
            )
            .children(fields.iter().enumerate().map(|(index, (label, id, value, placeholder))| {
                let active = state.active == index;
                let display = if value.is_empty() {
                    div()
                        .text_size(px(14.0))
                        .text_color(rgb(theme::FAINT))
                        .child(*placeholder)
                        .into_any_element()
                } else if state.show {
                    div()
                        .text_size(px(14.5))
                        .text_color(rgb(theme::TEXT))
                        .whitespace_nowrap()
                        .child(value.to_string())
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(15.0))
                        .text_color(rgb(theme::TEXT))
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
                                        .bg(rgb(theme::MINT)),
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
                        rgb(theme::MUTED),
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
                            .text_color(rgb(theme::FAINT))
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
            .with_animation(
                "change-password-enter",
                Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(8.0 * (1.0 - delta))),
            );

        div()
            .id("change-password-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.0))
            .bg(theme::alpha(0x040811, 0.74))
            .on_click(cx.listener(|this, _, _, cx| this.close_change_password(cx)))
            .child(card)
            .into_any_element()
    }
}
