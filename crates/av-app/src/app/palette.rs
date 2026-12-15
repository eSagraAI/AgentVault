use crate::theme::MotionExt as _;
use std::time::Duration;

use gpui::{
    Animation, AnyElement, Context, SharedString, div, ease_out_quint, prelude::*, px, rgb,
};

use super::{AppView, PaletteEntry, components};
use crate::{i18n::t, t_fmt, theme};

impl AppView {
    pub(super) fn render_command_palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.palette_entries();
        let (query, selected) = self
            .command_palette
            .as_ref()
            .map(|palette| (palette.query.clone(), palette.selected))
            .unwrap_or_default();
        let selected = if entries.is_empty() {
            0
        } else {
            selected.min(entries.len() - 1)
        };
        let result_count = entries.len();

        let list: AnyElement = if entries.is_empty() {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .py(px(36.0))
                .child(components::icon(
                    "icons/search.svg",
                    22.0,
                    rgb(theme::faint()),
                ))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(t("Sin resultados", "No results")),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(theme::muted()))
                        .child(t(
                            "Prueba con otro término o comando.",
                            "Try another term or command.",
                        )),
                )
                .into_any_element()
        } else {
            div()
                .id("palette-results")
                .flex()
                .flex_col()
                .gap(px(3.0))
                .px(px(8.0))
                .py(px(8.0))
                .max_h(px(380.0))
                .overflow_y_scroll()
                .children(entries.into_iter().enumerate().map(|(index, entry)| {
                    self.render_palette_row(index, entry, index == selected, cx)
                }))
                .into_any_element()
        };

        let query_display: AnyElement = if query.is_empty() {
            div()
                .text_size(px(14.5))
                .text_color(rgb(theme::faint()))
                .child(t(
                    "Buscar accesos o ejecutar un comando…",
                    "Search items or run a command…",
                ))
                .into_any_element()
        } else {
            div()
                .text_size(px(14.5))
                .text_color(rgb(theme::text()))
                .whitespace_nowrap()
                .child(query)
                .into_any_element()
        };

        let card = div()
            .id("command-palette-card")
            .w(px(620.0))
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(22.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::tint(0.12))
            .shadow(theme::shadow_modal())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(11.0))
                    .h(px(58.0))
                    .px(px(18.0))
                    .border_b_1()
                    .border_color(theme::tint(0.06))
                    .child(components::icon(
                        "icons/search.svg",
                        17.0,
                        rgb(theme::mint()),
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .child(query_display)
                            .child(
                                div()
                                    .w(px(1.5))
                                    .h(px(18.0))
                                    .rounded_full()
                                    .bg(rgb(theme::mint())),
                            ),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(theme::tint(0.10))
                            .text_size(px(10.0))
                            .text_color(rgb(theme::muted()))
                            .child("ESC"),
                    ),
            )
            .child(list)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(16.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(theme::tint(0.06))
                    .bg(theme::shade(0.14))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(rgb(theme::faint()))
                            .child(t(
                                "↑↓ navegar · Enter ejecutar · Esc cerrar",
                                "↑↓ navigate · Enter run · Esc close",
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(rgb(theme::faint()))
                            .child(t_fmt!(
                                "{result_count} {}",
                                "{result_count} {}",
                                if result_count == 1 {
                                    t("resultado", "result")
                                } else {
                                    t("resultados", "results")
                                }
                            )),
                    ),
            )
            .motion(
                "palette-enter",
                Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(8.0 * (1.0 - delta))),
            );

        div()
            .id("palette-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .bg(theme::scrim(0.66))
            .pt(px(86.0))
            .on_click(cx.listener(|this, _, _, cx| this.close_command_palette(cx)))
            .child(card)
            .into_any_element()
    }

    fn render_palette_row(
        &self,
        index: usize,
        entry: PaletteEntry,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let action = entry.action.clone();
        div()
            .id(SharedString::from(format!("palette-entry-{index}")))
            .flex()
            .items_center()
            .gap(px(11.0))
            .px(px(11.0))
            .py(px(9.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(if selected {
                theme::alpha(theme::mint(), 0.22)
            } else {
                theme::tint(0.0)
            })
            .bg(if selected {
                theme::alpha(theme::mint(), 0.10)
            } else {
                theme::tint(0.0)
            })
            .cursor_pointer()
            .hover(|style| style.bg(theme::tint(0.055)))
            .active(|style| style.opacity(0.82))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.execute_palette_action(action.clone(), window, cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(32.0))
                    .rounded(px(10.0))
                    .bg(theme::alpha(entry.accent, 0.12))
                    .border_1()
                    .border_color(theme::alpha(entry.accent, 0.20))
                    .child(components::icon(entry.icon_path, 16.0, rgb(entry.accent))),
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
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(entry.title),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::muted()))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(entry.subtitle),
                    ),
            )
            .when(selected, |element| {
                element.child(
                    div()
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(theme::alpha(theme::mint(), 0.28))
                        .text_size(px(9.5))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::mint()))
                        .child("Enter"),
                )
            })
            .into_any_element()
    }
}
