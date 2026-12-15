use crate::theme::MotionExt as _;
use std::time::Duration;

use av_core::{ItemKind, PasswordOptions, generate_password};
use gpui::{
    Animation, AnyElement, Context, CursorStyle, MouseButton, SharedString, TextRun, Window, div,
    ease_out_quint, font, prelude::*, px, rgb,
};

use super::{AppView, Field, ModalPurpose, components};
use crate::{i18n::t, t_fmt, theme};

impl AppView {
    pub(super) fn render_modal(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(modal) = self.modal.as_ref() else {
            return div().into_any_element();
        };
        let stack_fields = self.viewport_width < 960.0 || self.short_layout();
        let card_width: f32 = if stack_fields { 480.0 } else { 600.0 };
        let card_gap = if self.short_layout() { 13.0 } else { 16.0 };
        let card_pad = if self.short_layout() { 22.0 } else { 28.0 };
        let text_width_base = (card_width - card_pad * 2.0 - 50.0).max(120.0);

        let title_field = modal_field(
            window,
            t("TÍTULO", "TITLE"),
            SharedString::from("modal-title"),
            &modal.title,
            t(
                "Ej. GitHub, correo del trabajo…",
                "e.g. GitHub, work email…",
            ),
            Field::ModalTitle,
            self.active_field == Some(Field::ModalTitle),
            false,
            true,
            false,
            false,
            false,
            None,
            text_width_base,
            cx,
        );

        let kind_selector = if modal.purpose == ModalPurpose::Create {
            let chips = ItemKind::all().iter().map(|kind| {
                let kind = *kind;
                let active = modal.kind == kind;
                let accent = theme::kind_color(kind);
                div()
                    .id(SharedString::from(format!("modal-kind-{}", kind.as_str())))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(9.0))
                    .py(px(6.0))
                    .rounded(px(10.0))
                    .bg(if active {
                        theme::alpha(accent, 0.14)
                    } else {
                        theme::tint(0.035)
                    })
                    .border_1()
                    .border_color(if active {
                        theme::alpha(accent, 0.34)
                    } else {
                        theme::tint(0.07)
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::tint(0.07)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(modal) = this.modal.as_mut() {
                            modal.set_kind(kind);
                        }
                        this.active_field = Some(Field::ModalTitle);
                        cx.notify();
                    }))
                    .child(components::icon(
                        theme::kind_icon(kind),
                        13.0,
                        if active {
                            rgb(accent)
                        } else {
                            rgb(theme::muted())
                        },
                    ))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(if active {
                                theme::WEIGHT_SEMIBOLD
                            } else {
                                theme::WEIGHT_MEDIUM
                            })
                            .text_color(if active {
                                rgb(theme::text())
                            } else {
                                rgb(theme::text_soft())
                            })
                            .child(theme::category_label(kind)),
                    )
                    .into_any_element()
            });
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(components::field_label(t("TIPO", "TYPE")))
                    .child(div().flex().flex_wrap().gap(px(6.0)).children(chips)),
            )
        } else {
            None
        };

        let fields: Vec<AnyElement> = modal
            .fields
            .iter()
            .enumerate()
            .map(|(index, field)| {
                let active = self.active_field == Some(Field::ModalInput(index));
                let mut suffix = div().flex().items_center().gap(px(6.0));
                if field.key == "password" {
                    suffix = suffix.child(generate_button(index, cx));
                }
                if field.secret {
                    suffix = suffix.child(components::icon_button(
                        SharedString::from(format!("modal-eye-{index}")),
                        if modal.show_secrets {
                            "icons/eye-off.svg"
                        } else {
                            "icons/eye.svg"
                        },
                        16.0,
                        rgb(theme::muted()),
                        cx.listener(|this, _, _, cx| {
                            if let Some(modal) = this.modal.as_mut() {
                                modal.show_secrets = !modal.show_secrets;
                            }
                            cx.notify();
                        }),
                    ));
                }
                let has_suffix = field.key == "password" || field.secret;
                let suffix_width: f32 = match (field.key == "password", field.secret) {
                    (true, true) => 140.0,
                    (true, false) => 100.0,
                    (false, true) => 44.0,
                    (false, false) => 0.0,
                };
                modal_field(
                    window,
                    field.label,
                    SharedString::from(format!("modal-field-{index}")),
                    &field.value,
                    field.placeholder,
                    Field::ModalInput(index),
                    active,
                    field.value.is_empty(),
                    true,
                    field.secret,
                    modal.show_secrets,
                    field.multiline,
                    has_suffix.then(|| suffix.into_any_element()),
                    (text_width_base - suffix_width).max(96.0),
                    cx,
                )
            })
            .collect();

        let tags_field = modal_field(
            window,
            t(
                "ETIQUETAS (OPCIONAL, SEPARADAS POR COMAS)",
                "TAGS (OPTIONAL, COMMA-SEPARATED)",
            ),
            SharedString::from("modal-tags"),
            &modal.tags,
            t("trabajo, personal", "work, personal"),
            Field::ModalTags,
            self.active_field == Some(Field::ModalTags),
            false,
            true,
            false,
            false,
            false,
            None,
            text_width_base,
            cx,
        );
        let notes_field = modal_field(
            window,
            t("NOTAS (OPCIONAL)", "NOTES (OPTIONAL)"),
            SharedString::from("modal-notes"),
            &modal.notes,
            t("Notas cifradas opcionales…", "Optional encrypted notes…"),
            Field::ModalNotes,
            self.active_field == Some(Field::ModalNotes),
            false,
            true,
            false,
            false,
            true,
            None,
            text_width_base,
            cx,
        );

        let error_box = modal.error.as_ref().map(|error| {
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

        let header_title = match modal.purpose {
            ModalPurpose::Create => t("Nuevo elemento", "New item"),
            ModalPurpose::Edit(_) => t("Editar elemento", "Edit item"),
        };
        let header_subtitle = match modal.purpose {
            ModalPurpose::Create => t(
                "Se cifrará en tu bóveda al guardar.",
                "It will be encrypted in your vault when saved.",
            ),
            ModalPurpose::Edit(_) => t(
                "Los cambios se cifrarán al guardar.",
                "Changes will be encrypted when saved.",
            ),
        };
        let save_label = match modal.purpose {
            ModalPurpose::Create => t("Guardar", "Save"),
            ModalPurpose::Edit(_) => t("Guardar cambios", "Save changes"),
        };

        let body_max = (self.viewport_height - 330.0).max(220.0);
        let scroll_body = div()
            .id("modal-form-scroll")
            .flex()
            .flex_col()
            .gap(px(card_gap))
            .max_h(px(body_max))
            .overflow_y_scroll()
            .pr(px(4.0))
            .child(title_field)
            .when(kind_selector.is_some(), |element| {
                element.children(kind_selector)
            })
            .children(fields)
            .child(tags_field)
            .child(notes_field);

        let card = div()
            .id("item-modal")
            .flex()
            .flex_col()
            .gap(px(card_gap))
            .w(px(card_width))
            .p(px(card_pad))
            .rounded(px(24.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::tint(0.11))
            .shadow(theme::shadow_modal())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(13.0))
                            .child(components::item_tile(
                                modal.kind,
                                None,
                                &modal.title,
                                None,
                                44.0,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(21.0))
                                            .font_weight(theme::WEIGHT_SEMIBOLD)
                                            .text_color(rgb(theme::text()))
                                            .child(header_title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(rgb(theme::muted()))
                                            .child(header_subtitle),
                                    ),
                            ),
                    )
                    .child(components::icon_button(
                        "modal-close",
                        "icons/close.svg",
                        16.0,
                        rgb(theme::muted()),
                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                    )),
            )
            .child(scroll_body)
            .when(error_box.is_some(), |element| element.children(error_box))
            .child(components::divider())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.0))
                            .text_color(rgb(theme::faint()))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(t("Ctrl+Enter para guardar", "Ctrl+Enter to save")),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(components::ghost_button(
                                "modal-cancel",
                                t("Cancelar", "Cancel"),
                                cx.listener(|this, _, _, cx| this.close_modal(cx)),
                            ))
                            .child(div().w(px(184.0)).child(components::primary_button(
                                "modal-save",
                                save_label,
                                Some(if modal.purpose == ModalPurpose::Create {
                                    "icons/plus.svg"
                                } else {
                                    "icons/check.svg"
                                }),
                                !modal.title.trim().is_empty(),
                                false,
                                cx.listener(|this, _, _, cx| this.submit_modal(cx)),
                            ))),
                    ),
            )
            .motion(
                "modal-card-enter",
                Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(10.0 * (1.0 - delta))),
            );

        div()
            .id("modal-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.0))
            .py(px(16.0))
            .bg(theme::scrim(0.74))
            .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
            .child(card)
            .into_any_element()
    }

    pub(super) fn render_delete_confirm(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some((_, title)) = self.confirm_delete.as_ref() else {
            return div().into_any_element();
        };
        let card = div()
            .id("delete-confirm-modal")
            .flex()
            .flex_col()
            .gap(px(18.0))
            .w(px(430.0))
            .p(px(26.0))
            .rounded(px(22.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::alpha(theme::danger(), 0.24))
            .shadow(theme::shadow_modal())
            .on_click(|_, _, cx| cx.stop_propagation())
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
                            .bg(theme::alpha(theme::danger(), 0.12))
                            .border_1()
                            .border_color(theme::alpha(theme::danger(), 0.24))
                            .child(components::icon(
                                "icons/trash.svg",
                                19.0,
                                rgb(theme::danger()),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(19.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child(t("Eliminar elemento", "Delete item")),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(rgb(theme::text_soft()))
                    .child(t_fmt!(
                        "Se eliminará «{}» de la bóveda de forma permanente. Esta acción no se puede deshacer.",
                        "“{}” will be permanently removed from the vault. This action cannot be undone.",
                        title
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(10.0))
                    .child(components::ghost_button(
                        "delete-cancel",
                        t("Cancelar", "Cancel"),
                        cx.listener(|this, _, _, cx| this.cancel_delete(cx)),
                    ))
                    .child(
                        div()
                            .id("delete-confirm")
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(46.0))
                            .px(px(18.0))
                            .rounded(px(12.0))
                            .bg(theme::alpha(theme::danger(), 0.90))
                            .text_size(px(14.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .cursor_pointer()
                            .hover(|style| style.opacity(0.92))
                            .active(|style| style.opacity(0.82))
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_delete(cx)))
                            .child(t("Eliminar", "Delete")),
                    ),
            )
            .motion(
                "delete-modal-enter",
                Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(8.0 * (1.0 - delta))),
            );

        div()
            .id("delete-backdrop")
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
            .on_click(cx.listener(|this, _, _, cx| this.cancel_delete(cx)))
            .child(card)
            .into_any_element()
    }
}

fn generate_button(index: usize, cx: &mut Context<AppView>) -> AnyElement {
    div()
        .id("modal-generate-password")
        .flex()
        .items_center()
        .gap(px(5.0))
        .px(px(9.0))
        .py(px(5.0))
        .rounded(px(9.0))
        .bg(theme::alpha(theme::mint(), 0.11))
        .border_1()
        .border_color(theme::alpha(theme::mint(), 0.22))
        .cursor_pointer()
        .hover(|style| style.bg(theme::alpha(theme::mint(), 0.18)))
        .active(|style| style.opacity(0.75))
        .on_click(cx.listener(move |this, _, _, cx| {
            match generate_password(&PasswordOptions::default()) {
                Ok(generated) => {
                    if let Some(modal) = this.modal.as_mut()
                        && let Some(field) = modal.fields.get_mut(index)
                    {
                        field.value = generated.password;
                        modal.show_secrets = true;
                        modal.error = None;
                    }
                }
                Err(err) => {
                    if let Some(modal) = this.modal.as_mut() {
                        modal.error = Some(t_fmt!(
                            "No se pudo generar la contraseña: {}",
                            "Could not generate password: {}",
                            err
                        ));
                    }
                }
            }
            cx.notify();
        }))
        .child(components::icon(
            "icons/spark.svg",
            13.0,
            rgb(theme::mint()),
        ))
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(theme::WEIGHT_SEMIBOLD)
                .text_color(rgb(theme::mint()))
                .child(t("Generar", "Generate")),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn modal_field(
    window: &Window,
    label: &'static str,
    id: impl Into<SharedString>,
    value: &str,
    placeholder: &'static str,
    field: Field,
    active: bool,
    placeholder_mode: bool,
    enabled: bool,
    secret: bool,
    show_secret: bool,
    multiline: bool,
    suffix: Option<AnyElement>,
    text_width: f32,
    cx: &mut Context<AppView>,
) -> AnyElement {
    let display_text = if placeholder_mode || value.is_empty() {
        None
    } else {
        let text = if secret && !show_secret {
            "•".repeat(value.chars().count())
        } else {
            value.to_string()
        };
        Some(if !multiline && active {
            visible_tail(window, &text, text_width)
        } else {
            text
        })
    };
    let display: AnyElement = match display_text {
        None => div()
            .text_size(px(14.0))
            .text_color(rgb(theme::faint()))
            .whitespace_nowrap()
            .child(placeholder)
            .into_any_element(),
        Some(text) => div()
            .text_size(px(14.0))
            .line_height(px(20.0))
            .text_color(if enabled {
                rgb(theme::text())
            } else {
                rgb(theme::faint())
            })
            .when(multiline, |element| element.whitespace_normal())
            .when(!multiline, |element| element.whitespace_nowrap())
            .child(text)
            .into_any_element(),
    };

    let shell = components::input_shell(active, false)
        .id(gpui::ElementId::Name(id.into()))
        .role(gpui::Role::TextInput)
        .aria_label(label)
        .aria_placeholder(placeholder)
        .cursor(CursorStyle::IBeam)
        .when(multiline, |element| {
            element.h(px(96.0)).items_start().py(px(10.0))
        })
        .when(enabled, |element| {
            element.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.activate_field(field, window, cx);
                }),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .child(display)
                .when(
                    active && !value.is_empty() && !placeholder_mode,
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
        )
        .when(suffix.is_some(), |element| element.children(suffix));

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(components::field_label(label))
        .child(shell)
        .into_any_element()
}

fn measure_line_width(window: &Window, text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let normalized: String = text
        .chars()
        .map(|ch| if ch == '\n' || ch == '\r' { ' ' } else { ch })
        .collect();
    let run = TextRun {
        len: normalized.len(),
        font: font(theme::ui_font()),
        color: theme::hsla(theme::text(), 1.0),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(SharedString::from(normalized), px(14.0), &[run], None)
        .width()
        .as_f32()
}

fn visible_tail(window: &Window, text: &str, max_width: f32) -> String {
    if measure_line_width(window, text) <= max_width {
        return text.to_string();
    }
    let ellipsis = "…";
    let budget = (max_width - measure_line_width(window, ellipsis) - 4.0).max(0.0);
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        let candidate: String = chars[mid..].iter().collect();
        if measure_line_width(window, &candidate) <= budget {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let mut result = String::from(ellipsis);
    result.extend(&chars[lo..]);
    result
}
