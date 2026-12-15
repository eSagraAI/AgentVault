use std::time::{Duration, Instant};

use av_core::ItemData;
use gpui::{
    Animation, AnyElement, Context, SharedString, div, ease_out_quint, prelude::*, px, rgb,
};
use uuid::Uuid;

use super::{AppView, Screen, components};
use crate::autofill::{AutofillCandidate, rank_candidates};
use crate::theme::MotionExt as _;
use crate::typing::WindowTarget;
use crate::{i18n::t, t_fmt, theme};

pub(crate) struct AutofillPicker {
    pub(crate) target: WindowTarget,
    pub(crate) candidates: Vec<AutofillCandidate>,
    pub(crate) selected: usize,
}

impl AppView {
    fn recent_external_target(&self) -> Option<WindowTarget> {
        self.last_target
            .as_ref()
            .filter(|(_, captured_at)| captured_at.elapsed() < Duration::from_secs(300))
            .map(|(target, _)| target.clone())
    }

    pub(crate) fn handle_autofill_hotkey(&mut self, cx: &mut Context<Self>) {
        if !self.preferences.autofill_enabled {
            return;
        }
        let Some(target) = crate::typing::foreground_target() else {
            return;
        };
        self.last_target = Some((target.clone(), Instant::now()));
        if self.screen != Screen::Unlocked || self.session.is_none() {
            self.show_from_tray(cx);
            self.show_toast(
                t(
                    "Desbloquea AgentVault para autocompletar.",
                    "Unlock AgentVault to autofill.",
                ),
                cx,
            );
            return;
        }
        self.autofill_for_target(target, true, cx);
    }

    pub(crate) fn autofill_recent_target(&mut self, cx: &mut Context<Self>) {
        if !self.preferences.autofill_enabled {
            self.show_toast(
                t(
                    "El autocompletado está desactivado en Ajustes.",
                    "Autofill is disabled in Settings.",
                ),
                cx,
            );
            return;
        }
        let Some(target) = self.recent_external_target() else {
            self.show_toast(
                t(
                    "Enfoca primero el formulario de inicio de sesión en tu navegador o app.",
                    "First focus the login form in your browser or app.",
                ),
                cx,
            );
            return;
        };
        self.autofill_for_target(target, false, cx);
    }

    pub(crate) fn autofill_for_target(
        &mut self,
        target: WindowTarget,
        auto_fill: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.session.as_ref() else {
            self.show_toast(t("La bóveda está bloqueada.", "The vault is locked."), cx);
            return;
        };
        let candidates = rank_candidates(session, &target);
        if candidates.is_empty() {
            if auto_fill {
                self.show_from_tray(cx);
            }
            self.show_toast(
                t(
                    "No hay logins guardados para completar.",
                    "There are no saved logins to fill.",
                ),
                cx,
            );
            return;
        }
        if auto_fill {
            if let Some(id) = crate::autofill::confident_match(&candidates) {
                if self.fill_item_into_target(id, &target, cx) {
                    return;
                }
                // Keep the error visible instead of offering a picker whose
                // insertion would fail for the same unverified focus.
                self.show_from_tray(cx);
                return;
            }
            self.show_from_tray(cx);
        }
        self.active_field = None;
        self.autofill_picker = Some(AutofillPicker {
            target,
            candidates,
            selected: 0,
        });
        cx.notify();
    }

    fn fill_item_into_target(
        &mut self,
        id: Uuid,
        target: &WindowTarget,
        cx: &mut Context<Self>,
    ) -> bool {
        let result = match self.session.as_ref().and_then(|session| session.item(id)) {
            Some(item) => match &item.data {
                ItemData::Login(login) => {
                    crate::typing::type_login(target, &login.username, login.password.expose())
                }
                _ => Err(t("El elemento no es un login.", "Item is not a login.").to_string()),
            },
            None => Err(t("Elemento no disponible.", "Item not available.").to_string()),
        };
        match result {
            Ok(()) => {
                self.autofill_picker = None;
                self.last_target = Some((target.clone(), Instant::now()));
                self.last_activity = Instant::now();
                self.show_toast(
                    t_fmt!(
                        "Login insertado en «{}».",
                        "Login filled into “{}”.",
                        target.title
                    ),
                    cx,
                );
                cx.notify();
                true
            }
            Err(message) => {
                self.show_toast(message, cx);
                cx.notify();
                false
            }
        }
    }

    pub(crate) fn autofill_selected_item(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let Some(target) = self.recent_external_target() else {
            self.show_toast(
                t(
                    "Enfoca el formulario de inicio de sesión en tu navegador o app y vuelve a pulsar Autocompletar.",
                    "Focus the login form in your browser or app, then press Autofill again.",
                ),
                cx,
            );
            return;
        };
        self.fill_item_into_target(id, &target, cx);
    }

    pub(crate) fn close_autofill_picker(&mut self, cx: &mut Context<Self>) {
        self.autofill_picker = None;
        cx.notify();
    }

    pub(crate) fn handle_autofill_picker_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(picker) = self.autofill_picker.as_mut() else {
            return false;
        };
        let len = picker.candidates.len();
        match key {
            "escape" => self.close_autofill_picker(cx),
            "down" => {
                if len > 0 {
                    picker.selected = (picker.selected + 1) % len;
                }
                cx.notify();
            }
            "up" => {
                if len > 0 {
                    picker.selected = (picker.selected + len - 1) % len;
                }
                cx.notify();
            }
            "enter" => {
                let Some((id, target)) = self.autofill_picker.as_ref().and_then(|picker| {
                    picker
                        .candidates
                        .get(picker.selected)
                        .map(|candidate| (candidate.id, picker.target.clone()))
                }) else {
                    return true;
                };
                self.fill_item_into_target(id, &target, cx);
            }
            _ => {}
        }
        true
    }

    pub(super) fn render_autofill_picker(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(picker) = self.autofill_picker.as_ref() else {
            return div().into_any_element();
        };
        let target_label = if picker.target.app_name.trim().is_empty() {
            picker.target.title.clone()
        } else {
            format!("{} · {}", picker.target.title, picker.target.app_name)
        };
        let list_rows = picker
            .candidates
            .iter()
            .enumerate()
            .map(|(index, candidate)| {
                let selected = index == picker.selected;
                let id = candidate.id;
                let target = picker.target.clone();
                div()
                    .id(SharedString::from(format!("autofill-candidate-{id}")))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(13.0))
                    .bg(if selected {
                        theme::alpha(theme::mint(), 0.11)
                    } else {
                        theme::tint(0.025)
                    })
                    .border_1()
                    .border_color(if selected {
                        theme::alpha(theme::mint(), 0.32)
                    } else {
                        theme::tint(0.06)
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::tint(0.06)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.fill_item_into_target(id, &target, cx);
                    }))
                    .child(components::icon(
                        "icons/spark.svg",
                        15.0,
                        if selected {
                            rgb(theme::mint())
                        } else {
                            rgb(theme::muted())
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .gap(px(2.0))
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(candidate.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme::muted()))
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(candidate.subtitle.clone()),
                            ),
                    )
                    .when(candidate.favorite, |row| {
                        row.child(components::icon(
                            "icons/star.svg",
                            13.0,
                            rgb(theme::amber()),
                        ))
                    })
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(if selected {
                                rgb(theme::mint())
                            } else {
                                rgb(theme::faint())
                            })
                            .child(t("Rellenar", "Fill")),
                    )
            });

        let card = div()
            .id("autofill-picker-card")
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w(px(520.0))
            .p(px(24.0))
            .rounded(px(24.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::alpha(theme::mint(), 0.20))
            .shadow(theme::shadow_modal())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(40.0))
                                    .rounded(px(13.0))
                                    .bg(theme::alpha(theme::mint(), 0.12))
                                    .border_1()
                                    .border_color(theme::alpha(theme::mint(), 0.24))
                                    .child(components::icon(
                                        "icons/spark.svg",
                                        18.0,
                                        rgb(theme::mint()),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .text_size(px(19.0))
                                            .font_weight(theme::WEIGHT_SEMIBOLD)
                                            .text_color(rgb(theme::text()))
                                            .child(t("Autocompletar", "Autofill")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgb(theme::muted()))
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(target_label),
                                    ),
                            ),
                    )
                    .child(components::icon_button(
                        "autofill-close",
                        "icons/close.svg",
                        16.0,
                        rgb(theme::muted()),
                        cx.listener(|this, _, _, cx| this.close_autofill_picker(cx)),
                    )),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(rgb(theme::text_soft()))
                    .child(t(
                        "Elige un login para insertar usuario y contraseña en el formulario enfocado, sin usar el portapapeles. En Windows se verifica el campo de usuario y que el siguiente sea de contraseña antes de escribir; la contraseña nunca se escribe en un campo normal.",
                        "Pick a login to insert username and password into the focused form without using the clipboard. On Windows the username field and the next password field are verified before typing; the password is never typed into a plain field.",
                    )),
            )
            .child(
                div()
                    .id("autofill-candidates")
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .max_h(px(360.0))
                    .overflow_y_scroll()
                    .children(list_rows),
            )
            .motion(
                "autofill-picker-enter",
                Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(8.0 * (1.0 - delta))),
            );

        div()
            .id("autofill-backdrop")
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
            .on_click(cx.listener(|this, _, _, cx| this.close_autofill_picker(cx)))
            .child(card)
            .into_any_element()
    }
}
