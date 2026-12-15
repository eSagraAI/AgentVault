//! Integrated password and passphrase generator overlay.

use std::time::Duration;

use av_core::{
    MAX_PASSPHRASE_WORDS, MAX_PASSWORD_LENGTH, MIN_PASSPHRASE_WORDS, MIN_PASSWORD_LENGTH,
    PassphraseOptions, PasswordOptions, generate_passphrase, generate_password,
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, SharedString, div, ease_out_quint,
    prelude::*, px, rgb,
};
use zeroize::Zeroize;

use super::{AppView, Field, components};
use crate::{i18n::t, t_fmt, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GeneratorMode {
    Password,
    Passphrase,
}

pub(crate) struct GeneratorState {
    pub(crate) mode: GeneratorMode,
    pub(crate) length: usize,
    pub(crate) uppercase: bool,
    pub(crate) lowercase: bool,
    pub(crate) digits: bool,
    pub(crate) symbols: bool,
    pub(crate) exclude_ambiguous: bool,
    pub(crate) word_count: usize,
    pub(crate) capitalize: bool,
    pub(crate) include_number: bool,
    pub(crate) output: String,
    pub(crate) entropy_bits: f64,
    pub(crate) error: Option<String>,
}

impl Default for GeneratorState {
    fn default() -> Self {
        let defaults = PasswordOptions::default();
        let mut state = Self {
            mode: GeneratorMode::Password,
            length: defaults.length,
            uppercase: defaults.uppercase,
            lowercase: defaults.lowercase,
            digits: defaults.digits,
            symbols: defaults.symbols,
            exclude_ambiguous: defaults.exclude_ambiguous,
            word_count: 6,
            capitalize: false,
            include_number: false,
            output: String::new(),
            entropy_bits: 0.0,
            error: None,
        };
        state.regenerate();
        state
    }
}

impl GeneratorState {
    pub(crate) fn regenerate(&mut self) {
        self.error = None;
        match self.mode {
            GeneratorMode::Password => {
                let options = PasswordOptions {
                    length: self.length,
                    uppercase: self.uppercase,
                    lowercase: self.lowercase,
                    digits: self.digits,
                    symbols: self.symbols,
                    exclude_ambiguous: self.exclude_ambiguous,
                    require_each: true,
                };
                match generate_password(&options) {
                    Ok(generated) => {
                        self.output = generated.password;
                        self.entropy_bits = generated.entropy_bits;
                    }
                    Err(err) => {
                        self.error = Some(err.to_string());
                    }
                }
            }
            GeneratorMode::Passphrase => {
                let options = PassphraseOptions {
                    word_count: self.word_count,
                    separator: "-".to_string(),
                    capitalize: self.capitalize,
                    include_number: self.include_number,
                };
                match generate_passphrase(&options) {
                    Ok(generated) => {
                        self.output = generated.passphrase;
                        self.entropy_bits = generated.entropy_bits;
                    }
                    Err(err) => {
                        self.error = Some(err.to_string());
                    }
                }
            }
        }
    }
}

impl Drop for GeneratorState {
    fn drop(&mut self) {
        self.output.zeroize();
    }
}

impl AppView {
    pub(crate) fn open_generator(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if self.screen != super::Screen::Unlocked {
            return;
        }
        self.generator = Some(GeneratorState::default());
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn close_generator(&mut self, cx: &mut Context<Self>) {
        self.generator = None;
        cx.notify();
    }

    pub(crate) fn regenerate_generator(&mut self, cx: &mut Context<Self>) {
        if let Some(generator) = self.generator.as_mut() {
            generator.regenerate();
        }
        cx.notify();
    }

    fn regenerate_if_open(&mut self, cx: &mut Context<Self>) {
        self.regenerate_generator(cx);
    }

    fn use_generated_in_modal(&mut self, cx: &mut Context<Self>) {
        let Some(generator) = self.generator.as_ref() else {
            return;
        };
        let value = generator.output.clone();
        if let Some(modal) = self.modal.as_mut()
            && let Some(field) = modal
                .fields
                .iter_mut()
                .find(|field| field.key == "password")
        {
            field.value = value;
            modal.show_secrets = true;
            modal.error = None;
        }
        self.generator = None;
        self.active_field = Some(Field::ModalTitle);
        self.show_toast(
            t(
                "Contraseña aplicada al formulario.",
                "Password applied to the form.",
            ),
            cx,
        );
    }

    pub(crate) fn render_generator(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(generator) = self.generator.as_ref() else {
            return div().into_any_element();
        };
        let password_mode = generator.mode == GeneratorMode::Password;

        let mode_tab = |mode: GeneratorMode, label: &'static str| -> AnyElement {
            let active = generator.mode == mode;
            div()
                .id(SharedString::from(format!("state-mode-{label}")))
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .h(px(36.0))
                .rounded(px(10.0))
                .bg(if active {
                    theme::alpha(theme::MINT, 0.14)
                } else {
                    theme::alpha(0xFFFFFF, 0.0)
                })
                .border_1()
                .border_color(if active {
                    theme::alpha(theme::MINT, 0.28)
                } else {
                    theme::alpha(0xFFFFFF, 0.0)
                })
                .text_size(px(12.5))
                .font_weight(theme::WEIGHT_SEMIBOLD)
                .text_color(if active {
                    rgb(theme::MINT)
                } else {
                    rgb(theme::TEXT_SOFT)
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(state) = this.generator.as_mut() {
                        state.mode = mode;
                        state.regenerate();
                    }
                    cx.notify();
                }))
                .child(label)
                .into_any_element()
        };

        let mut options: Vec<AnyElement> = Vec::new();
        if password_mode {
            options.push(stepper_row(
                t("Longitud", "Length"),
                t_fmt!("{} caracteres", "{} characters", generator.length),
                generator.length > MIN_PASSWORD_LENGTH,
                generator.length < MAX_PASSWORD_LENGTH,
                cx.listener(|this, _, _, cx| {
                    if let Some(state) = this.generator.as_mut() {
                        state.length = (state.length - 1).max(MIN_PASSWORD_LENGTH);
                    }
                    this.regenerate_if_open(cx);
                }),
                cx.listener(|this, _, _, cx| {
                    if let Some(state) = this.generator.as_mut() {
                        state.length = (state.length + 1).min(MAX_PASSWORD_LENGTH);
                    }
                    this.regenerate_if_open(cx);
                }),
            ));
            let mut chips: Vec<AnyElement> = Vec::new();
            type GeneratorToggle = (&'static str, &'static str, bool, fn(&mut GeneratorState));
            let toggles: [GeneratorToggle; 5] = [
                (
                    "state-upper",
                    t("Mayúsculas", "Uppercase"),
                    generator.uppercase,
                    |s| s.uppercase = !s.uppercase,
                ),
                (
                    "state-lower",
                    t("Minúsculas", "Lowercase"),
                    generator.lowercase,
                    |s| s.lowercase = !s.lowercase,
                ),
                (
                    "state-digits",
                    t("Números", "Numbers"),
                    generator.digits,
                    |s| s.digits = !s.digits,
                ),
                (
                    "state-symbols",
                    t("Símbolos", "Symbols"),
                    generator.symbols,
                    |s| s.symbols = !s.symbols,
                ),
                (
                    "state-ambiguous",
                    t("Sin ambiguos", "No ambiguous"),
                    generator.exclude_ambiguous,
                    |s| s.exclude_ambiguous = !s.exclude_ambiguous,
                ),
            ];
            for (id, label, active, toggle) in toggles {
                chips.push(option_chip(
                    id,
                    label,
                    active,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(state) = this.generator.as_mut() {
                            toggle(state);
                        }
                        this.regenerate_if_open(cx);
                    }),
                ));
            }
            options.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(components::field_label(t("INCLUIR", "INCLUDE")))
                    .child(div().flex().flex_wrap().gap(px(7.0)).children(chips))
                    .into_any_element(),
            );
        } else {
            options.push(stepper_row(
                t("Palabras", "Words"),
                t_fmt!("{} palabras", "{} words", generator.word_count),
                generator.word_count > MIN_PASSPHRASE_WORDS,
                generator.word_count < MAX_PASSPHRASE_WORDS,
                cx.listener(|this, _, _, cx| {
                    if let Some(state) = this.generator.as_mut() {
                        state.word_count =
                            state.word_count.saturating_sub(1).max(MIN_PASSPHRASE_WORDS);
                    }
                    this.regenerate_if_open(cx);
                }),
                cx.listener(|this, _, _, cx| {
                    if let Some(state) = this.generator.as_mut() {
                        state.word_count = (state.word_count + 1).min(MAX_PASSPHRASE_WORDS);
                    }
                    this.regenerate_if_open(cx);
                }),
            ));
            let mut chips: Vec<AnyElement> = Vec::new();
            chips.push(option_chip(
                "state-capitalize",
                t("Capitalizar", "Capitalize"),
                generator.capitalize,
                cx.listener(|this, _, _, cx| {
                    if let Some(state) = this.generator.as_mut() {
                        state.capitalize = !state.capitalize;
                    }
                    this.regenerate_if_open(cx);
                }),
            ));
            chips.push(option_chip(
                "state-number",
                t("Añadir número", "Add number"),
                generator.include_number,
                cx.listener(|this, _, _, cx| {
                    if let Some(state) = this.generator.as_mut() {
                        state.include_number = !state.include_number;
                    }
                    this.regenerate_if_open(cx);
                }),
            ));
            options.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(components::field_label(t("OPCIONES", "OPTIONS")))
                    .child(div().flex().flex_wrap().gap(px(7.0)).children(chips))
                    .into_any_element(),
            );
        }

        let output_value = generator.output.clone();
        let copy_output = output_value.clone();

        let card = div()
            .id("generator-modal")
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
                                        "icons/key.svg",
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
                                            .child(t("Generador", "Generator")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgb(theme::MUTED))
                                            .child(t(
                                                "Generado en tu dispositivo con el CSPRNG del sistema.",
                                                "Generated on your device with the system CSPRNG.",
                                            )),
                                    ),
                            ),
                    )
                    .child(components::icon_button(
                        "generator-close",
                        "icons/close.svg",
                        16.0,
                        rgb(theme::MUTED),
                        cx.listener(|this, _, _, cx| this.close_generator(cx)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .p(px(4.0))
                    .rounded(px(12.0))
                    .bg(theme::alpha(0xFFFFFF, 0.035))
                    .border_1()
                    .border_color(theme::alpha(0xFFFFFF, 0.07))
                    .child(mode_tab(
                        GeneratorMode::Password,
                        t("Contraseña", "Password"),
                    ))
                    .child(mode_tab(
                        GeneratorMode::Passphrase,
                        t("Frase de paso", "Passphrase"),
                    )),
            )
            .children(options)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .p(px(16.0))
                    .rounded(px(16.0))
                    .bg(theme::alpha(0x060B14, 0.55))
                    .border_1()
                    .border_color(theme::alpha(theme::MINT, 0.20))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::FAINT))
                            .child(t("RESULTADO", "RESULT")),
                    )
                    .child(
                        div()
                            .font_family(theme::mono_font())
                            .text_size(if password_mode { px(16.0) } else { px(15.0) })
                            .line_height(px(24.0))
                            .text_color(rgb(theme::TEXT))
                            .whitespace_normal()
                            .child(if generator.output.is_empty() {
                                "—".to_string()
                            } else {
                                output_value.clone()
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme::MUTED))
                                    .child(t_fmt!(
                                        "Entropía estimada: {:.1} bits{}",
                                        "Estimated entropy: {:.1} bits{}",
                                        generator.entropy_bits,
                                        generator
                                            .error
                                            .as_ref()
                                            .map(|error| format!(" · {error}"))
                                            .unwrap_or_default()
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(components::icon_button(
                                        "generator-regenerate",
                                        "icons/refresh.svg",
                                        16.0,
                                        rgb(theme::TEXT_SOFT),
                                        cx.listener(|this, _, _, cx| this.regenerate_generator(cx)),
                                    ))
                                    .child(components::icon_button(
                                        "generator-copy",
                                        "icons/copy.svg",
                                        16.0,
                                        rgb(theme::TEXT_SOFT),
                                        cx.listener(move |this, _, _, cx| {
                                            this.copy_value(copy_output.clone(), true, cx);
                                        }),
                                    )),
                            ),
                    ),
            )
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
                            .child(t("Esc para cerrar", "Esc to close")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .when(self.modal.is_some(), |element| {
                                element.child(components::ghost_button(
                                    "generator-use",
                                    t("Usar en el formulario", "Use in form"),
                                    cx.listener(|this, _, _, cx| this.use_generated_in_modal(cx)),
                                ))
                            })
                            .child(components::ghost_button(
                                "generator-done",
                                t("Cerrar", "Close"),
                                cx.listener(|this, _, _, cx| this.close_generator(cx)),
                            )),
                    ),
            )
            .with_animation(
                "generator-enter",
                Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(8.0 * (1.0 - delta))),
            );

        div()
            .id("generator-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.0))
            .bg(theme::alpha(0x040811, 0.74))
            .on_click(cx.listener(|this, _, _, cx| this.close_generator(cx)))
            .child(card)
            .into_any_element()
    }
}

fn stepper_row(
    label: &'static str,
    value: String,
    can_dec: bool,
    can_inc: bool,
    on_dec: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_inc: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .h(px(44.0))
        .px(px(12.0))
        .rounded(px(12.0))
        .bg(theme::alpha(0xFFFFFF, 0.035))
        .border_1()
        .border_color(theme::alpha(0xFFFFFF, 0.07))
        .child(
            div()
                .text_size(px(12.5))
                .text_color(rgb(theme::TEXT_SOFT))
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(step_button("state-dec", "−", can_dec, on_dec))
                .child(
                    div()
                        .w(px(118.0))
                        .text_align(gpui::TextAlign::Center)
                        .text_size(px(12.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::TEXT))
                        .child(value),
                )
                .child(step_button("state-inc", "+", can_inc, on_inc)),
        )
        .into_any_element()
}

fn step_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(8.0))
        .bg(theme::alpha(0xFFFFFF, if enabled { 0.06 } else { 0.025 }))
        .text_size(px(15.0))
        .text_color(if enabled {
            rgb(theme::TEXT_SOFT)
        } else {
            rgb(theme::FAINT)
        })
        .when(enabled, |element| {
            element
                .cursor_pointer()
                .hover(|style| style.bg(theme::alpha(0xFFFFFF, 0.11)))
                .on_click(on_click)
        })
        .child(label)
        .into_any_element()
}

fn option_chip(
    id: &'static str,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(34.0))
        .px(px(11.0))
        .rounded(px(10.0))
        .bg(if active {
            theme::alpha(theme::MINT, 0.13)
        } else {
            theme::alpha(0xFFFFFF, 0.035)
        })
        .border_1()
        .border_color(if active {
            theme::alpha(theme::MINT, 0.30)
        } else {
            theme::alpha(0xFFFFFF, 0.07)
        })
        .text_size(px(11.5))
        .font_weight(theme::WEIGHT_MEDIUM)
        .text_color(if active {
            rgb(theme::MINT)
        } else {
            rgb(theme::TEXT_SOFT)
        })
        .cursor_pointer()
        .hover(|style| style.bg(theme::alpha(0xFFFFFF, 0.07)))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
