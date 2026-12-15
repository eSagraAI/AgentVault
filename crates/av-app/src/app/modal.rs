use std::time::Duration;

use av_core::{PasswordOptions, generate_password};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, CursorStyle, MouseButton, div,
    ease_out_quint, prelude::*, px, rgb,
};

use super::{AppView, Field, components};
use crate::theme;

impl AppView {
    pub(super) fn render_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(modal) = self.modal.as_ref() else {
            return div().into_any_element();
        };

        let password_display = if modal.password.is_empty() {
            "Genera o escribe una contraseña".to_string()
        } else if modal.show_password {
            modal.password.clone()
        } else {
            "•".repeat(modal.password.chars().count())
        };
        let password_is_placeholder = modal.password.is_empty();

        let title_field = modal_field(
            "TÍTULO",
            "modal-title",
            &modal.title,
            "Ej. GitHub, correo del trabajo…",
            Field::AddTitle,
            self.active_field == Some(Field::AddTitle),
            false,
            false,
            None,
            cx,
        );
        let username_field = modal_field(
            "USUARIO O EMAIL",
            "modal-username",
            &modal.username,
            "tu@ejemplo.com",
            Field::AddUsername,
            self.active_field == Some(Field::AddUsername),
            false,
            false,
            None,
            cx,
        );

        let generate_button = div()
            .id("modal-generate-password")
            .flex()
            .items_center()
            .gap(px(5.0))
            .px(px(9.0))
            .py(px(5.0))
            .rounded(px(9.0))
            .bg(theme::alpha(theme::MINT, 0.11))
            .border_1()
            .border_color(theme::alpha(theme::MINT, 0.22))
            .cursor_pointer()
            .hover(|style| style.bg(theme::alpha(theme::MINT, 0.18)))
            .active(|style| style.opacity(0.75))
            .on_click(cx.listener(|this, _, _, cx| {
                match generate_password(&PasswordOptions::default()) {
                    Ok(generated) => {
                        if let Some(modal) = this.modal.as_mut() {
                            modal.set_password(generated.password);
                            modal.show_password = true;
                            modal.error = None;
                        }
                    }
                    Err(err) => {
                        if let Some(modal) = this.modal.as_mut() {
                            modal.error = Some(format!("No se pudo generar la contraseña: {err}"));
                        }
                    }
                }
                cx.notify();
            }))
            .child(components::icon("icons/spark.svg", 13.0, rgb(theme::MINT)))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(theme::WEIGHT_SEMIBOLD)
                    .text_color(rgb(theme::MINT))
                    .child("Generar"),
            )
            .into_any_element();

        let mut password_suffix = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(generate_button);
        if !modal.password.is_empty() {
            password_suffix = password_suffix.child(components::icon_button(
                "modal-toggle-password",
                if modal.show_password {
                    "icons/eye-off.svg"
                } else {
                    "icons/eye.svg"
                },
                16.0,
                rgb(theme::MUTED),
                cx.listener(|this, _, _, cx| {
                    if let Some(modal) = this.modal.as_mut() {
                        modal.show_password = !modal.show_password;
                    }
                    cx.notify();
                }),
            ));
        }

        let password_field = modal_field(
            "CONTRASEÑA",
            "modal-password",
            &password_display,
            "Genera o escribe una contraseña",
            Field::AddPassword,
            self.active_field == Some(Field::AddPassword),
            password_is_placeholder,
            false,
            Some(password_suffix.into_any_element()),
            cx,
        );
        let url_field = modal_field(
            "URL (OPCIONAL)",
            "modal-url",
            &modal.url,
            "https://…",
            Field::AddUrl,
            self.active_field == Some(Field::AddUrl),
            false,
            false,
            None,
            cx,
        );
        let notes_field = modal_field(
            "NOTAS (OPCIONAL)",
            "modal-notes",
            &modal.notes,
            "Notas opcionales…",
            Field::AddNotes,
            self.active_field == Some(Field::AddNotes),
            false,
            false,
            None,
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

        let stack_fields = self.viewport_width < 960.0;
        let compact_modal = stack_fields || self.short_layout();
        let card_width = if stack_fields { 470.0 } else { 530.0 };
        let save_width = if stack_fields { 168.0 } else { 188.0 };
        let card_gap = if compact_modal { 13.0 } else { 17.0 };
        let card_pad = if compact_modal { 22.0 } else { 28.0 };

        let url_notes = if stack_fields {
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(url_field)
                .child(notes_field)
        } else {
            div()
                .flex()
                .gap(px(14.0))
                .child(div().flex_1().child(url_field))
                .child(div().flex_1().child(notes_field))
        };

        let card = div()
            .id("add-login-modal")
            .flex()
            .flex_col()
            .gap(px(card_gap))
            .w(px(card_width))
            .p(px(card_pad))
            .rounded(px(24.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::alpha(0xFFFFFF, 0.11))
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
                            .child(components::kind_tile(av_core::ItemKind::Login, 44.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(21.0))
                                            .font_weight(theme::WEIGHT_SEMIBOLD)
                                            .text_color(rgb(theme::TEXT))
                                            .child("Nuevo acceso"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(rgb(theme::MUTED))
                                            .child("Se cifrará en tu bóveda."),
                                    ),
                            ),
                    )
                    .child(components::icon_button(
                        "modal-close",
                        "icons/close.svg",
                        16.0,
                        rgb(theme::MUTED),
                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                    )),
            )
            .child(title_field)
            .child(username_field)
            .child(password_field)
            .child(url_notes)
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
                            .text_color(rgb(theme::FAINT))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child("Ctrl+Enter para guardar"),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(components::ghost_button(
                                "modal-cancel",
                                "Cancelar",
                                cx.listener(|this, _, _, cx| this.close_modal(cx)),
                            ))
                            .child(div().w(px(save_width)).child(components::primary_button(
                                "modal-save",
                                "Guardar acceso",
                                Some("icons/plus.svg"),
                                !modal.title.trim().is_empty(),
                                false,
                                cx.listener(|this, _, _, cx| this.submit_modal(cx)),
                            ))),
                    ),
            )
            .with_animation(
                "modal-card-enter",
                Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(10.0 * (1.0 - delta))),
            );

        div()
            .id("modal-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.0))
            .py(px(16.0))
            .bg(theme::alpha(0x040811, 0.74))
            .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
            .child(card)
            .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn modal_field(
    label: &'static str,
    id: &'static str,
    value: &str,
    placeholder: &'static str,
    field: Field,
    active: bool,
    placeholder_mode: bool,
    error: bool,
    suffix: Option<AnyElement>,
    cx: &mut Context<AppView>,
) -> AnyElement {
    let display: AnyElement = if placeholder_mode || value.is_empty() {
        div()
            .text_size(px(14.0))
            .text_color(rgb(theme::FAINT))
            .whitespace_nowrap()
            .child(placeholder)
            .into_any_element()
    } else {
        div()
            .text_size(px(14.5))
            .text_color(rgb(theme::TEXT))
            .whitespace_nowrap()
            .child(value.to_string())
            .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(components::field_label(label))
        .child(
            components::input_shell(active, error)
                .id(id)
                .cursor(CursorStyle::IBeam)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.activate_field(field, window, cx);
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
                        .when(
                            active && !value.is_empty() && !placeholder_mode,
                            |element| {
                                element.child(
                                    div()
                                        .w(px(1.5))
                                        .h(px(18.0))
                                        .rounded_full()
                                        .bg(rgb(theme::MINT)),
                                )
                            },
                        ),
                )
                .children(suffix),
        )
        .into_any_element()
}
