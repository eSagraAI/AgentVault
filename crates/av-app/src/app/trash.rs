//! Encrypted trash view with restore, permanent delete and TTL information.
use std::cmp::Reverse;

use gpui::{AnyElement, Context, div, prelude::*, px, rgb};

use super::{AppView, TrashConfirm, components};
use crate::{i18n::t, t_fmt, theme};

impl AppView {
    pub(crate) fn render_trash_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.session.as_ref() else {
            return div().into_any_element();
        };
        let retention = self.preferences.trash_retention_days;
        let mut entries: Vec<_> = session.trash().iter().collect();
        entries.sort_by_key(|entry| Reverse(entry.deleted_at));
        let now = chrono::Utc::now();

        let rows: Vec<AnyElement> = entries
            .iter()
            .map(|entry| {
                let item = &entry.item;
                let id = item.id;
                let title = item.title.clone();
                let summary = item.to_summary();
                let subtitle = summary
                    .subtitle
                    .unwrap_or_else(|| theme::kind_label(summary.kind).to_string());
                let expires_at = entry.deleted_at + chrono::Duration::days(i64::from(retention));
                let remaining = (expires_at - now).num_days();
                let remaining_text = if remaining <= 0 {
                    t("caduca hoy", "expires today").to_string()
                } else if remaining == 1 {
                    t("1 día restante", "1 day left").to_string()
                } else {
                    t_fmt!("{} días restantes", "{} days left", remaining)
                };
                let deleted_label = t_fmt!(
                    "Eliminado el {}",
                    "Deleted on {}",
                    entry.deleted_at.format("%d/%m/%Y")
                );
                div()
                    .id(gpui::SharedString::from(format!("trash-item-{id}")))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .p(px(12.0))
                    .rounded(px(14.0))
                    .bg(theme::tint(0.03))
                    .border_1()
                    .border_color(theme::tint(0.06))
                    .child(components::item_tile(
                        summary.kind,
                        summary.site.as_deref(),
                        &summary.title,
                        self.site_icon_for(summary.site.as_deref()),
                        38.0,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme::muted()))
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(format!("{subtitle} · {deleted_label}")),
                            ),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .bg(theme::alpha(theme::amber(), 0.12))
                            .text_size(px(10.5))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::amber()))
                            .child(remaining_text),
                    )
                    .child(trash_action_button(
                        "trash-restore",
                        id,
                        t("Restaurar", "Restore"),
                        cx.listener(move |this, _, _, cx| this.restore_trash_item(id, cx)),
                    ))
                    .child(trash_action_button(
                        "trash-purge",
                        id,
                        t("Eliminar", "Delete"),
                        cx.listener(move |this, _, _, cx| {
                            this.request_purge_item(id, title.clone(), cx)
                        }),
                    ))
                    .into_any_element()
            })
            .collect();

        let header = div()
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
                            .text_color(rgb(theme::amber()))
                            .child(t("PAPELERA", "TRASH")),
                    )
                    .child(
                        div()
                            .text_size(px(24.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child(t("Papelera", "Trash")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(theme::muted()))
                            .child(t_fmt!(
                                "Los elementos se eliminan definitivamente {} días después de borrarlos.",
                                "Items are permanently deleted {} days after deletion.",
                                retention
                            )),
                    ),
            )
            .when(!entries.is_empty(), |element| {
                let count = entries.len();
                element.child(components::ghost_button(
                    "trash-empty",
                    t("Vaciar papelera", "Empty trash"),
                    cx.listener(move |this, _, _, cx| this.request_empty_trash(count, cx)),
                ))
            });

        let content = if entries.is_empty() {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .py(px(48.0))
                .rounded(px(18.0))
                .bg(theme::tint(0.025))
                .border_1()
                .border_color(theme::tint(0.06))
                .child(components::icon(
                    "icons/trash.svg",
                    28.0,
                    rgb(theme::faint()),
                ))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::text_soft()))
                        .child(t("La papelera está vacía", "Trash is empty")),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(rgb(theme::muted()))
                        .child(t(
                            "Los elementos que borres aparecerán aquí antes de eliminarse definitivamente.",
                            "Items you delete will appear here before being permanently removed.",
                        )),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(rows)
                .into_any_element()
        };

        div()
            .id("trash-view-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .px(px(30.0))
            .py(px(26.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(header)
            .child(content)
            .into_any_element()
    }

    pub(crate) fn render_trash_confirm(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(action) = self.trash_confirm.as_ref() else {
            return div().into_any_element();
        };
        let (title, body) = match action {
            TrashConfirm::Item(_, title) => (
                t("Eliminar definitivamente", "Delete permanently").to_string(),
                t_fmt!(
                    "Se eliminará «{}» de forma permanente. Esta acción no se puede deshacer.",
                    "“{}” will be permanently deleted. This cannot be undone.",
                    title
                ),
            ),
            TrashConfirm::Empty(count) => (
                t("Vaciar papelera", "Empty trash").to_string(),
                t_fmt!(
                    "Se eliminarán {} elementos de forma permanente. Esta acción no se puede deshacer.",
                    "{} items will be permanently deleted. This cannot be undone.",
                    count
                ),
            ),
        };
        let confirm_label = match action {
            TrashConfirm::Item(_, _) => t("Eliminar", "Delete"),
            TrashConfirm::Empty(_) => t("Vaciar papelera", "Empty trash"),
        };
        let card = div()
            .id("trash-confirm-modal")
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w_full()
            .max_w(px(440.0))
            .p(px(26.0))
            .rounded(px(22.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::alpha(theme::danger(), 0.26))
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
                            .border_color(theme::alpha(theme::danger(), 0.25))
                            .child(components::icon(
                                "icons/trash.svg",
                                19.0,
                                rgb(theme::danger()),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child(title),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(rgb(theme::text_soft()))
                    .child(body),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(9.0))
                    .child(components::ghost_button(
                        "trash-confirm-cancel",
                        t("Cancelar", "Cancel"),
                        cx.listener(|this, _, _, cx| this.cancel_trash_confirm(cx)),
                    ))
                    .child(div().w(px(150.0)).child(components::primary_button(
                        "trash-confirm-action",
                        confirm_label,
                        Some("icons/trash.svg"),
                        true,
                        false,
                        cx.listener(|this, _, _, cx| this.confirm_trash_action(cx)),
                    ))),
            );

        div()
            .id("trash-confirm-backdrop")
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
            .on_click(cx.listener(|this, _, _, cx| this.cancel_trash_confirm(cx)))
            .child(card)
            .into_any_element()
    }
}

fn trash_action_button(
    prefix: &'static str,
    id: uuid::Uuid,
    label: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(gpui::SharedString::from(format!("{prefix}-{id}")))
        .role(gpui::Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.0))
        .px(px(11.0))
        .rounded(px(9.0))
        .bg(theme::tint(0.05))
        .border_1()
        .border_color(theme::tint(0.08))
        .text_size(px(11.5))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(rgb(theme::text_soft()))
        .cursor_pointer()
        .hover(|style| style.bg(theme::tint(0.09)))
        .active(|style| style.opacity(0.78))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
