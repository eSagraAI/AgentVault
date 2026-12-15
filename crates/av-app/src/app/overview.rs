use std::time::Duration;

use av_core::{ItemKind, ItemSummary, VaultSession, VaultStats};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, SharedString, div, ease_out_quint,
    linear_color_stop, linear_gradient, prelude::*, px, relative, rgb,
};

use super::{AppView, Filter, components};
use crate::{i18n::t, t_fmt, theme};

pub(crate) struct HealthSummary {
    pub(crate) logins: usize,
    pub(crate) weak: usize,
    pub(crate) reused: usize,
    pub(crate) score: u8,
    pub(crate) label: &'static str,
    pub(crate) color: u32,
}

/// Computes a local, privacy-preserving health snapshot.
///
/// Passwords are hashed with a non-cryptographic hasher only to count duplicates
/// in memory; raw secret values are never copied or exposed.
pub(crate) fn vault_health(session: &VaultSession) -> HealthSummary {
    let report = session.health_report();
    if report.total_logins == 0 {
        return HealthSummary {
            logins: 0,
            weak: 0,
            reused: 0,
            score: 0,
            label: t("Sin accesos aún", "No logins yet"),
            color: theme::FAINT,
        };
    }
    let (label, color) = match report.score {
        85..=100 => (t("Excelente", "Excellent"), theme::MINT),
        65..=84 => (t("Buena", "Good"), theme::SKY),
        _ => (t("Mejorable", "Needs work"), theme::AMBER),
    };
    HealthSummary {
        logins: report.total_logins,
        weak: report.weak,
        reused: report.reused,
        score: report.score,
        label,
        color,
    }
}

impl AppView {
    pub(super) fn render_overview(
        &self,
        session: &VaultSession,
        stats: &VaultStats,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let health = vault_health(session);
        let active_categories = ItemKind::all()
            .iter()
            .filter(|kind| stats.count_for(**kind) > 0)
            .count();
        let compact = self.compact_layout();
        let narrow = self.narrow_layout();

        let mut recent: Vec<ItemSummary> = session.list_summaries();
        recent.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        recent.truncate(4);

        let health_value = if health.logins == 0 {
            "—".to_string()
        } else {
            health.score.to_string()
        };
        let health_hint = if health.logins == 0 {
            t("Añade accesos para medirla", "Add logins to measure it").to_string()
        } else if health.weak == 0 && health.reused == 0 {
            t_fmt!("{} · todo en orden", "{} · all clear", health.label)
        } else {
            t_fmt!(
                "{} débiles · {} reutilizadas",
                "{} weak · {} reused",
                health.weak,
                health.reused
            )
        };

        let stat_cards = [
            stat_card(
                "icons/grid.svg",
                theme::MINT,
                t("ELEMENTOS", "ITEMS"),
                stats.total_items.to_string(),
                &format!(
                    "{} {}",
                    stats.favorites,
                    if stats.favorites == 1 {
                        t("favorito", "favorite")
                    } else {
                        t("favoritos", "favorites")
                    }
                ),
                None,
            ),
            stat_card(
                "icons/star.svg",
                theme::AMBER,
                t("FAVORITOS", "FAVORITES"),
                stats.favorites.to_string(),
                t("Marcados con estrella", "Starred items"),
                None,
            ),
            stat_card(
                "icons/shield.svg",
                theme::SKY,
                t("CATEGORÍAS", "CATEGORIES"),
                format!("{active_categories}/6"),
                t("Tipos con contenido", "Kinds in use"),
                Some(active_categories as f32 / 6.0),
            ),
            stat_card(
                "icons/activity.svg",
                health.color,
                t("SALUD", "HEALTH"),
                health_value,
                &health_hint,
                (health.logins > 0).then_some(health.score as f32 / 100.0),
            ),
        ];
        let stats_row: AnyElement = if compact {
            let mut cards = stat_cards.into_iter();
            let first_row = div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                .children(cards.by_ref().take(2));
            let second_row = div().flex().flex_row().gap(px(12.0)).children(cards);
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(first_row)
                .child(second_row)
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                .children(stat_cards)
                .into_any_element()
        };

        let recent_list: AnyElement = if recent.is_empty() {
            div()
                .flex()
                .items_center()
                .justify_center()
                .py(px(28.0))
                .text_size(px(12.5))
                .text_color(rgb(theme::MUTED))
                .child(t("Aún no hay elementos recientes.", "No recent items yet."))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(
                    recent
                        .iter()
                        .map(|summary| self.overview_item_row(summary, cx)),
                )
                .into_any_element()
        };

        let recent_column = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .flex_1()
            .min_w(px(0.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(components::section_label(t("RECIENTES", "RECENT")))
                    .child(
                        div()
                            .id("overview-view-all")
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .cursor_pointer()
                            .hover(|style| style.opacity(0.8))
                            .active(|style| style.opacity(0.65))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_filter(Filter::All, cx);
                            }))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::MINT))
                                    .child(t("Ver todos", "View all")),
                            )
                            .child(components::icon(
                                "icons/chevron-right.svg",
                                12.0,
                                rgb(theme::MINT),
                            )),
                    ),
            )
            .child(recent_list);

        let agent_card = self.render_agent_card(compact, narrow, cx);

        let overview = div()
            .id("overview-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .overflow_y_scroll()
            .px(px(30.0))
            .py(px(22.0))
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::MINT))
                                    .child(t("RESUMEN", "OVERVIEW")),
                            )
                            .child(
                                div()
                                    .text_size(px(28.0))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::TEXT))
                                    .child(session.name().to_string()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(theme::TEXT_SOFT))
                                    .child(t(
                                        "Actividad reciente y acceso de tus agentes.",
                                        "Recent activity and your agents' access.",
                                    )),
                            ),
                    ),
            )
            .child(stats_row)
            .child(if narrow {
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(14.0))
                    .child(recent_column)
                    .child(agent_card)
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(14.0))
                    .child(recent_column)
                    .child(agent_card)
                    .into_any_element()
            });

        overview
            .with_animation(
                "overview-enter",
                Animation::new(Duration::from_millis(380)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta),
            )
            .into_any_element()
    }

    fn overview_item_row(&self, summary: &ItemSummary, cx: &mut Context<Self>) -> AnyElement {
        let id = summary.id;
        let subtitle = summary
            .subtitle
            .clone()
            .unwrap_or_else(|| theme::kind_label(summary.kind).to_string());

        div()
            .id(SharedString::from(format!("overview-item-{id}")))
            .flex()
            .items_center()
            .gap(px(12.0))
            .p(px(11.0))
            .rounded(px(14.0))
            .bg(theme::alpha(0xFFFFFF, 0.03))
            .border_1()
            .border_color(theme::alpha(0xFFFFFF, 0.06))
            .cursor_pointer()
            .hover(|style| style.bg(theme::alpha(0xFFFFFF, 0.06)))
            .active(|style| style.opacity(0.82))
            .on_click(cx.listener(move |this, _, _, cx| this.open_item(id, cx)))
            .child(components::kind_tile(summary.kind, 36.0))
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
                            .text_color(rgb(theme::TEXT))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(summary.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(theme::MUTED))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(subtitle),
                    ),
            )
            .when(summary.favorite, |element| {
                element.child(components::icon("icons/star.svg", 14.0, rgb(theme::AMBER)))
            })
            .child(components::icon(
                "icons/chevron-right.svg",
                14.0,
                rgb(theme::FAINT),
            ))
            .into_any_element()
    }

    fn render_agent_card(&self, compact: bool, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let tool_chip = |name: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(9.0))
                .py(px(5.0))
                .rounded(px(9.0))
                .bg(theme::alpha(0x050A13, 0.42))
                .border_1()
                .border_color(theme::alpha(0xFFFFFF, 0.07))
                .font_family(theme::mono_font())
                .text_size(px(10.5))
                .text_color(rgb(theme::TEXT_SOFT))
                .child(div().size(px(5.0)).rounded_full().bg(rgb(theme::MINT)))
                .child(name)
        };

        div()
            .when(narrow, |element| element.w_full())
            .when(!narrow, |element| {
                element.w(px(if compact { 326.0 } else { 360.0 })).flex_none()
            })
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(11.0))
            .p(px(18.0))
            .rounded(px(22.0))
            .bg(linear_gradient(
                155.0,
                linear_color_stop(theme::alpha(theme::VIOLET, 0.15), 0.0),
                linear_color_stop(theme::alpha(0x0E182A, 0.95), 1.0),
            ))
            .border_1()
            .border_color(theme::alpha(theme::VIOLET, 0.24))
            .shadow(vec![theme::glow(theme::VIOLET, 0.12)])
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
                            .bg(theme::alpha(theme::VIOLET, 0.14))
                            .border_1()
                            .border_color(theme::alpha(theme::VIOLET, 0.26))
                            .shadow(vec![theme::glow(theme::VIOLET, 0.18)])
                            .child(components::icon(
                                "icons/spark.svg",
                                18.0,
                                rgb(theme::VIOLET),
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(15.5))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::TEXT))
                            .child(t("Acceso de agentes", "Agent access")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .px(px(9.0))
                            .py(px(5.0))
                            .rounded(px(999.0))
                            .bg(theme::alpha(0xFFFFFF, 0.045))
                            .border_1()
                            .border_color(theme::alpha(0xFFFFFF, 0.09))
                            .child(div().size(px(5.0)).rounded_full().bg(rgb(theme::MINT)))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_SOFT))
                                    .child("MCP"),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .line_height(px(17.5))
                    .text_color(rgb(theme::TEXT_SOFT))
                    .child(
                        t(
                            "Conecta tus agentes por MCP. Solo ven metadatos; nunca reciben secretos, solo pueden pedir que se copien o inserten con tu aprobación.",
                            "Connect your agents over MCP. They only see metadata and never receive secrets; they can only ask for a secret to be copied or inserted with your approval.",
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .p(px(3.0))
                    .rounded(px(14.0))
                    .bg(theme::alpha(0x050A13, 0.38))
                    .border_1()
                    .border_color(theme::alpha(0xFFFFFF, 0.06))
                    .child(scope_row(
                        "icons/shield.svg",
                        t("Leer metadatos", "Read metadata"),
                        t("Permitido", "Allowed"),
                        theme::MINT,
                    ))
                    .child(scope_row(
                        "icons/eye.svg",
                        t("Usar secretos en tu nombre", "Use secrets on your behalf"),
                        t("Con aprobación", "With approval"),
                        theme::AMBER,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(9.5))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::FAINT))
                            .child(t("HERRAMIENTAS", "TOOLS")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .child(tool_chip("search_items"))
                            .child(tool_chip("get_item"))
                            .child(tool_chip("use_secret"))
                            .child(tool_chip("vault_health"))
                            .child(tool_chip("generate_password")),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .line_height(px(14.5))
                            .text_color(rgb(theme::FAINT))
                            .child(t(
                                "El puente local responde mientras la bóveda esté desbloqueada.",
                                "The local bridge responds while the vault is unlocked.",
                            )),
                    ),
            )
            .child(
                div()
                    .id("overview-copy-mcp")
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .h(px(38.0))
                    .w_full()
                    .rounded(px(11.0))
                    .bg(theme::alpha(0xFFFFFF, 0.055))
                    .border_1()
                    .border_color(theme::alpha(0xFFFFFF, 0.10))
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(theme::alpha(theme::VIOLET, 0.14))
                            .border_color(theme::alpha(theme::VIOLET, 0.28))
                    })
                    .active(|style| style.opacity(0.78))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_mcp_config(cx)))
                    .child(components::icon(
                        "icons/copy.svg",
                        14.0,
                        rgb(theme::VIOLET),
                    ))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::TEXT))
                            .child(t(
                                "Copiar configuración MCP",
                                "Copy MCP configuration",
                            )),
                    ),
            )
            .into_any_element()
    }
}

fn stat_card(
    icon_path: &'static str,
    accent: u32,
    label: &'static str,
    value: String,
    hint: &str,
    progress: Option<f32>,
) -> AnyElement {
    let mut card = div()
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .p(px(18.0))
        .rounded(px(20.0))
        .bg(linear_gradient(
            142.0,
            linear_color_stop(theme::alpha(accent, 0.13), 0.0),
            linear_color_stop(theme::alpha(0x0B1322, 0.95), 1.0),
        ))
        .border_1()
        .border_color(theme::alpha(accent, 0.20))
        .shadow(vec![theme::glow(accent, 0.09)])
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(9.5))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(theme::alpha(theme::TEXT_SOFT, 0.78))
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(label),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(35.0))
                        .rounded(px(11.0))
                        .bg(theme::alpha(accent, 0.14))
                        .border_1()
                        .border_color(theme::alpha(accent, 0.24))
                        .child(components::icon(icon_path, 16.0, rgb(accent))),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .text_size(px(32.0))
                        .line_height(px(34.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::TEXT))
                        .child(value),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(theme::MUTED))
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(hint.to_string()),
                ),
        );

    if let Some(progress) = progress {
        let fraction = progress.clamp(0.0, 1.0);
        card =
            card.child(
                div()
                    .h(px(3.0))
                    .w_full()
                    .rounded_full()
                    .bg(theme::alpha(0xFFFFFF, 0.07))
                    .child(div().h_full().w(relative(fraction)).rounded_full().bg(
                        linear_gradient(
                            90.0,
                            linear_color_stop(theme::alpha(accent, 0.55), 0.0),
                            linear_color_stop(rgb(accent), 1.0),
                        ),
                    )),
            );
    }

    card.into_any_element()
}

fn scope_row(
    icon_path: &'static str,
    label: &'static str,
    state: &'static str,
    color: u32,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(9.0))
        .py(px(6.0))
        .child(components::icon(icon_path, 13.5, rgb(theme::MUTED)))
        .child(
            div()
                .flex_1()
                .text_size(px(12.0))
                .text_color(rgb(theme::TEXT_SOFT))
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(div().size(px(5.0)).rounded_full().bg(rgb(color)))
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(color))
                        .child(state),
                ),
        )
        .into_any_element()
}
