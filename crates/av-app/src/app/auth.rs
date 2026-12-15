use crate::theme::MotionExt as _;
use std::time::Duration;

use gpui::{
    Animation, AnyElement, Context, CursorStyle, MouseButton, div, ease_out_quint, prelude::*,
    pulsating_between, px, rgb,
};

use super::{AppView, Field, components, password_strength};
use crate::{i18n::t, theme};

impl AppView {
    pub(super) fn render_auth(&self, onboarding: bool, cx: &mut Context<Self>) -> AnyElement {
        let narrow = self.viewport_width < 1060.0;
        let mut root = div().size_full().flex().flex_row();
        if !narrow {
            root = root.child(self.render_auth_hero(cx));
        }
        root.child(self.render_auth_card(onboarding, narrow, cx))
            .into_any_element()
    }

    fn render_auth_hero(&self, cx: &mut Context<Self>) -> AnyElement {
        let _ = cx;
        div()
            .flex()
            .flex_col()
            .justify_between()
            .h_full()
            .flex_1()
            .min_w(px(0.0))
            .px(px(64.0))
            .py(px(46.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(52.0))
                            .child(
                                div()
                                    .absolute()
                                    .size(px(60.0))
                                    .rounded(px(19.0))
                                    .bg(theme::alpha(theme::mint(), 0.16))
                                    .shadow(vec![theme::glow(theme::mint(), 0.40)])
                                    .motion(
                                        "brand-halo",
                                        Animation::new(Duration::from_secs(4))
                                            .repeat()
                                            .with_easing(pulsating_between(0.32, 0.78))
                                            .with_max_fps(15.0),
                                        |element, delta| element.opacity(delta),
                                    ),
                            )
                            .child(
                                div()
                                    .relative()
                                    .rounded(px(15.0))
                                    .shadow(vec![theme::glow(theme::mint(), 0.28)])
                                    .child(components::brand_mark(50.0)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(23.0))
                                    .font_weight(theme::WEIGHT_BOLD)
                                    .text_color(rgb(theme::text()))
                                    .child("Agent"),
                            )
                            .child(
                                div()
                                    .text_size(px(23.0))
                                    .font_weight(theme::WEIGHT_BOLD)
                                    .text_color(rgb(theme::mint()))
                                    .child("Vault"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(24.0))
                    .max_w(px(560.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .text_size(px(62.0))
                            .font_weight(theme::WEIGHT_BOLD)
                            .line_height(px(66.0))
                            .child(
                                div()
                                    .text_color(rgb(theme::text()))
                                    .child(t("Tus secretos,", "Your secrets,")),
                            )
                            .child(
                                div()
                                    .text_color(rgb(theme::mint()))
                                    .child(t("en calma.", "at peace.")),
                            ),
                    )
                    .child(
                        div()
                            .max_w(px(480.0))
                            .text_size(px(17.0))
                            .line_height(px(29.0))
                            .text_color(rgb(theme::text_soft()))
                            .child(t(
                                "Contraseñas, claves y notas cifradas en tu equipo. Tus agentes solo ven lo que tú autorizas.",
                                "Passwords, keys and notes encrypted on your device. Your agents only see what you allow.",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(13.0))
                            .max_w(px(470.0))
                            .p(px(15.0))
                            .rounded(px(16.0))
                            .bg(theme::tint(0.035))
                            .border_1()
                            .border_color(theme::tint(0.07))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(36.0))
                                    .rounded(px(11.0))
                                    .bg(theme::alpha(theme::mint(), 0.10))
                                    .child(components::icon(
                                        "icons/shield.svg",
                                        18.0,
                                        rgb(theme::mint()),
                                    )),
                            )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                            .font_weight(theme::WEIGHT_SEMIBOLD)
                                            .text_color(rgb(theme::text()))
                                            .child(t(
                                                "Elige una contraseña que recuerdes.",
                                                "Choose a password you can remember.",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgb(theme::muted()))
                                            .child(t(
                                                "Si la olvidas, nadie puede recuperar tu bóveda.",
                                                "If you forget it, nobody can recover your vault.",
                                            )),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .text_size(px(11.5))
                    .text_color(rgb(theme::faint()))
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            )
            .motion(
                "auth-hero-enter",
                Animation::new(Duration::from_millis(720)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta),
            )
            .into_any_element()
    }

    fn render_auth_card(
        &self,
        onboarding: bool,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let strength = password_strength(&self.password);
        let master_active = self.active_field == Some(Field::MasterPassword);
        let confirm_active = self.active_field == Some(Field::ConfirmPassword);

        let (title, subtitle) = if onboarding {
            (
                t("Crea tu bóveda", "Create your vault"),
                t(
                    "Elige una contraseña maestra. Se cifra en tu dispositivo antes de guardarse.",
                    "Choose a master password. It is encrypted on your device before being saved.",
                ),
            )
        } else {
            (
                t("Bienvenido de nuevo", "Welcome back"),
                t(
                    "Introduce tu contraseña maestra para abrir la bóveda.",
                    "Enter your master password to open the vault.",
                ),
            )
        };

        let master_value = if self.password.is_empty() {
            None
        } else if self.show_password {
            Some(self.password.clone())
        } else {
            Some("•".repeat(self.password.chars().count()))
        };
        let confirm_value = if self.confirm_password.is_empty() {
            None
        } else {
            Some("•".repeat(self.confirm_password.chars().count()))
        };

        let mut field_column =
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(components::field_label(t(
                    "CONTRASEÑA MAESTRA",
                    "MASTER PASSWORD",
                )));

        let master_display: AnyElement = match master_value {
            Some(text) => div()
                .text_size(px(15.5))
                .text_color(rgb(theme::text()))
                .whitespace_nowrap()
                .child(text)
                .into_any_element(),
            None => div()
                .text_size(px(14.0))
                .text_color(rgb(theme::faint()))
                .child(t(
                    "Introduce tu contraseña maestra",
                    "Enter your master password",
                ))
                .into_any_element(),
        };

        let mut master_input = components::input_shell(master_active, self.error.is_some())
            .id("master-password-input")
            .role(gpui::Role::TextInput)
            .aria_label(t("Contraseña maestra", "Master password"))
            .aria_placeholder(t(
                "Introduce tu contraseña maestra",
                "Enter your master password",
            ))
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.activate_field(Field::MasterPassword, window, cx);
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
                    .child(master_display)
                    .when(master_active && !self.password.is_empty(), |element| {
                        element.child(
                            div()
                                .w(px(1.5))
                                .h(px(18.0))
                                .rounded_full()
                                .bg(rgb(theme::mint())),
                        )
                    }),
            );
        if !self.password.is_empty() {
            master_input = master_input.child(components::icon_button(
                "toggle-master-password",
                if self.show_password {
                    "icons/eye-off.svg"
                } else {
                    "icons/eye.svg"
                },
                17.0,
                rgb(theme::muted()),
                cx.listener(|this, _, _, cx| {
                    this.show_password = !this.show_password;
                    cx.notify();
                }),
            ));
        }
        field_column = field_column.child(master_input);

        if onboarding {
            let confirm_display: AnyElement = match confirm_value {
                Some(text) => div()
                    .text_size(px(15.5))
                    .text_color(rgb(theme::text()))
                    .whitespace_nowrap()
                    .child(text)
                    .into_any_element(),
                None => div()
                    .text_size(px(14.0))
                    .text_color(rgb(theme::faint()))
                    .child(t(
                        "Repite tu contraseña maestra",
                        "Repeat your master password",
                    ))
                    .into_any_element(),
            };

            field_column =
                field_column
                    .child(div().mt(px(4.0)).child(components::field_label(t(
                        "CONFIRMAR CONTRASEÑA",
                        "CONFIRM PASSWORD",
                    ))))
                    .child(
                        components::input_shell(confirm_active, self.error.is_some())
                            .id("confirm-password-input")
                            .role(gpui::Role::TextInput)
                            .aria_label(t("Confirmar contraseña", "Confirm password"))
                            .aria_placeholder(t(
                                "Repite tu contraseña maestra",
                                "Repeat your master password",
                            ))
                            .cursor(CursorStyle::IBeam)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    this.activate_field(Field::ConfirmPassword, window, cx);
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
                                    .child(confirm_display)
                                    .when(
                                        confirm_active && !self.confirm_password.is_empty(),
                                        |element| {
                                            element.child(
                                                div()
                                                    .w(px(1.5))
                                                    .h(px(18.0))
                                                    .rounded_full()
                                                    .bg(rgb(theme::mint())),
                                            )
                                        },
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .mt(px(2.0))
                            .child(div().flex().flex_1().gap(px(5.0)).children((0u8..4).map(
                                |index| {
                                    div().flex_1().h(px(4.0)).rounded_full().bg(
                                        if index < strength.score {
                                            rgb(strength.color)
                                        } else {
                                            theme::tint(0.08)
                                        },
                                    )
                                },
                            )))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(strength.color))
                                    .child(strength.label),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(17.0))
                            .text_color(rgb(theme::muted()))
                            .child(t(
                                "Mínimo 8 caracteres. Mejor 12 o más, con variedad.",
                                "At least 8 characters. 12+ with variety is better.",
                            )),
                    );
        }

        let compact_height = self.short_layout();
        let card_pad = if compact_height { 26.0 } else { 36.0 };
        let card_gap = if compact_height { 15.0 } else { 22.0 };

        let card = components::glass_card()
            .w(px(452.0))
            .p(px(card_pad))
            .flex()
            .flex_col()
            .gap(px(card_gap))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(46.0))
                            .rounded(px(14.0))
                            .bg(theme::alpha(theme::mint(), 0.11))
                            .border_1()
                            .border_color(theme::alpha(theme::mint(), 0.22))
                            .child(components::icon(
                                if onboarding {
                                    "icons/shield.svg"
                                } else {
                                    "icons/lock.svg"
                                },
                                21.0,
                                rgb(theme::mint()),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(25.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child(title),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.5))
                    .line_height(px(21.0))
                    .text_color(rgb(theme::text_soft()))
                    .child(subtitle),
            )
            .child(field_column)
            .when(self.error.is_some(), |element| {
                element.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(9.0))
                        .px(px(13.0))
                        .py(px(11.0))
                        .rounded(px(12.0))
                        .bg(theme::alpha(theme::danger(), 0.10))
                        .border_1()
                        .border_color(theme::alpha(theme::danger(), 0.26))
                        .child(div().mt(px(1.0)).child(components::icon(
                            "icons/alert.svg",
                            15.0,
                            rgb(theme::danger()),
                        )))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.5))
                                .line_height(px(18.0))
                                .text_color(rgb(theme::danger_soft()))
                                .child(self.error.clone().unwrap_or_default()),
                        ),
                )
            })
            .child({
                let label = if self.busy {
                    if onboarding {
                        t("Creando bóveda…", "Creating vault…")
                    } else {
                        t("Descifrando…", "Decrypting…")
                    }
                } else if onboarding {
                    t("Crear bóveda", "Create vault")
                } else {
                    t("Desbloquear bóveda", "Unlock vault")
                };
                let enabled = if onboarding {
                    !self.password.is_empty() && !self.confirm_password.is_empty()
                } else {
                    !self.password.is_empty()
                };
                components::primary_button(
                    "auth-submit",
                    label,
                    Some(if onboarding {
                        "icons/shield.svg"
                    } else {
                        "icons/lock.svg"
                    }),
                    enabled,
                    self.busy,
                    cx.listener(|this, _, _, cx| this.submit_auth(cx)),
                )
            })
            .when(!onboarding && self.keychain_available, |element| {
                element.child(components::ghost_button(
                    "auth-keychain",
                    t(
                        "Desbloquear con el llavero del sistema",
                        "Unlock with the system keychain",
                    ),
                    cx.listener(|this, _, _, cx| this.unlock_with_keychain(cx)),
                ))
            })
            .child(components::divider())
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.0))
                    .child(div().mt(px(1.0)).child(components::icon(
                        "icons/shield.svg",
                        15.0,
                        rgb(theme::mint()),
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.5))
                            .line_height(px(18.0))
                            .text_color(rgb(theme::muted()))
                            .child(t(
                                "Argon2id + XChaCha20-Poly1305. Cifrado en tu dispositivo.",
                                "Argon2id + XChaCha20-Poly1305. Encrypted on your device.",
                            )),
                    ),
            )
            .motion(
                if onboarding {
                    "auth-card-onboarding"
                } else {
                    "auth-card-locked"
                },
                Animation::new(Duration::from_millis(560)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(16.0 * (1.0 - delta))),
            );

        let container = div()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap(px(16.0))
            .h_full()
            .py(px(if compact_height { 8.0 } else { 32.0 }));
        let container = if narrow {
            container.w_full().flex_1().px(px(24.0))
        } else {
            container.w(px(560.0)).flex_none().px(px(48.0))
        };
        container.child(card).into_any_element()
    }
}
