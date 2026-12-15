use crate::theme::MotionExt as _;
use std::time::Duration;

use super::{AppView, Field, Filter, components};
use crate::{
    i18n::{locale, t},
    t_fmt, theme,
};
use av_core::{Item, ItemData, ItemKind, ItemSummary, VaultStats};
use gpui::{
    Animation, AnyElement, Context, Div, MouseButton, Role, SharedString, div, ease_out_quint,
    prelude::*, pulsating_between, px, rgb,
};

impl AppView {
    pub(super) fn render_shell(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.session.as_ref() else {
            if self.sync_busy {
                return div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.0))
                    .text_color(rgb(theme::text_soft()))
                    .child(t("Sincronizando bóveda…", "Syncing vault…"))
                    .into_any_element();
            }
            return div().into_any_element();
        };
        let stats = session.stats();
        let sidebar = self.render_sidebar(&stats, cx);
        let body = if self.selected_filter == Filter::Trash {
            self.render_trash_view(cx)
        } else if self.selected_filter == Filter::Agents {
            self.render_agents_view(cx)
        } else if stats.total_items == 0 {
            self.render_empty_vault(cx)
        } else if self.selected_filter == Filter::Overview {
            self.render_overview(session, &stats, cx)
        } else {
            let filtered: Vec<ItemSummary> = session
                .search(&self.search_query)
                .into_iter()
                .filter(|summary| match self.selected_filter {
                    Filter::Overview | Filter::Agents | Filter::Trash => false,
                    Filter::All => true,
                    Filter::Favorites => summary.favorite,
                    Filter::Kind(kind) => summary.kind == kind,
                })
                .collect();
            let list = self.render_list_pane(&filtered, cx);
            let detail = match self.selected_item.and_then(|id| session.item(id)) {
                Some(item) => self.render_item_detail(item, cx),
                None => self.render_detail_placeholder(),
            };
            let row = div().flex().flex_row().flex_1().min_h(px(0.0));
            if self.narrow_layout() {
                if self.selected_item.is_some() {
                    row.child(detail).into_any_element()
                } else {
                    row.child(list).into_any_element()
                }
            } else {
                row.child(list).child(detail).into_any_element()
            }
        };

        div()
            .flex()
            .flex_row()
            .size_full()
            .child(sidebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .child(self.render_topbar(cx))
                    .child(body),
            )
            .motion(
                "shell-enter",
                Animation::new(Duration::from_millis(420)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta),
            )
            .into_any_element()
    }

    fn render_sidebar(&self, stats: &VaultStats, cx: &mut Context<Self>) -> AnyElement {
        if self.compact_layout() {
            return self.render_sidebar_rail(cx);
        }

        let mut sidebar = div()
            .w(px(246.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .px(px(14.0))
            .py(px(18.0))
            .bg(theme::sidebar_gradient())
            .border_r_1()
            .border_color(theme::tint(0.06))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(6.0))
                    .child(components::brand_mark(36.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(16.5))
                                    .font_weight(theme::WEIGHT_BOLD)
                                    .text_color(rgb(theme::text()))
                                    .child("Agent"),
                            )
                            .child(
                                div()
                                    .text_size(px(16.5))
                                    .font_weight(theme::WEIGHT_BOLD)
                                    .text_color(rgb(theme::mint()))
                                    .child("Vault"),
                            ),
                    ),
            )
            .child(
                div()
                    .mt(px(16.0))
                    .mx(px(2.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(11.0))
                    .bg(theme::alpha(theme::mint(), 0.06))
                    .border_1()
                    .border_color(theme::alpha(theme::mint(), 0.14))
                    .child(
                        div()
                            .size(px(6.0))
                            .rounded_full()
                            .bg(rgb(theme::mint()))
                            .motion(
                                "sidebar-status-pulse",
                                Animation::new(Duration::from_secs(3))
                                    .repeat()
                                    .with_easing(pulsating_between(0.4, 1.0))
                                    .with_max_fps(12.0),
                                |element, delta| element.opacity(delta),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text_soft()))
                            .child(
                                self.session
                                    .as_ref()
                                    .map(|session| session.name().to_string())
                                    .unwrap_or_else(|| t("Bóveda", "Vault").to_string()),
                            ),
                    ),
            )
            .child(
                div()
                    .mt(px(22.0))
                    .px(px(8.0))
                    .child(components::section_label(t("BÓVEDA", "VAULT"))),
            )
            .child(
                div()
                    .mt(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(self.nav_item(
                        "nav-overview",
                        "icons/shield.svg",
                        t("Resumen", "Overview"),
                        None,
                        Filter::Overview,
                        theme::mint(),
                        cx,
                    ))
                    .child(self.nav_item(
                        "nav-all",
                        "icons/grid.svg",
                        t("Todos", "All"),
                        Some(stats.total_items),
                        Filter::All,
                        theme::sky(),
                        cx,
                    ))
                    .child(self.nav_item(
                        "nav-favorites",
                        "icons/star.svg",
                        t("Favoritos", "Favorites"),
                        Some(stats.favorites),
                        Filter::Favorites,
                        theme::amber(),
                        cx,
                    ))
                    .child(self.nav_item(
                        "nav-trash",
                        "icons/trash.svg",
                        t("Papelera", "Trash"),
                        {
                            let count = self
                                .session
                                .as_ref()
                                .map(|session| session.trash().len())
                                .unwrap_or(0);
                            (count > 0).then_some(count)
                        },
                        Filter::Trash,
                        theme::amber(),
                        cx,
                    ))
                    .child(self.nav_item(
                        "nav-agents",
                        "icons/spark.svg",
                        t("Agentes", "Agents"),
                        None,
                        Filter::Agents,
                        theme::violet(),
                        cx,
                    )),
            )
            .child(
                div()
                    .mt(px(18.0))
                    .px(px(8.0))
                    .child(components::section_label(t("CATEGORÍAS", "CATEGORIES"))),
            )
            .child(div().mt(px(8.0)).flex().flex_col().gap(px(3.0)).children(
                ItemKind::all().iter().map(|kind| {
                    self.nav_item(
                        SharedString::from(format!("nav-{}", kind.as_str())),
                        theme::kind_icon(*kind),
                        theme::category_label(*kind),
                        Some(stats.count_for(*kind)),
                        Filter::Kind(*kind),
                        theme::kind_color(*kind),
                        cx,
                    )
                }),
            ))
            .child(
                div()
                    .mt(px(18.0))
                    .px(px(8.0))
                    .child(components::section_label(t("HERRAMIENTAS", "TOOLS"))),
            )
            .child(
                div()
                    .mt(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .id("nav-generator")
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .h(px(37.0))
                            .px(px(10.0))
                            .rounded(px(11.0))
                            .cursor_pointer()
                            .hover(|style| style.bg(theme::tint(0.045)))
                            .active(|style| style.opacity(0.78))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_generator(window, cx);
                            }))
                            .child(components::icon("icons/key.svg", 16.5, rgb(theme::mint())))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.0))
                                    .font_weight(theme::WEIGHT_MEDIUM)
                                    .text_color(rgb(theme::text_soft()))
                                    .child(t("Generador", "Generator")),
                            ),
                    )
                    .child(
                        div()
                            .id("nav-settings")
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .h(px(37.0))
                            .px(px(10.0))
                            .rounded(px(11.0))
                            .cursor_pointer()
                            .hover(|style| style.bg(theme::tint(0.045)))
                            .active(|style| style.opacity(0.78))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_settings(window, cx);
                            }))
                            .child(components::icon(
                                "icons/settings.svg",
                                16.5,
                                rgb(theme::text_soft()),
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.0))
                                    .font_weight(theme::WEIGHT_MEDIUM)
                                    .text_color(rgb(theme::text_soft()))
                                    .child(t("Ajustes", "Settings")),
                            ),
                    )
                    .child(
                        div()
                            .id("nav-language")
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .h(px(37.0))
                            .px(px(10.0))
                            .rounded(px(11.0))
                            .cursor_pointer()
                            .hover(|style| style.bg(theme::tint(0.045)))
                            .active(|style| style.opacity(0.78))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_locale(cx)))
                            .child(
                                div()
                                    .size(px(17.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(theme::tint(0.14))
                                    .text_size(px(8.5))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text_soft()))
                                    .child(locale().code().to_uppercase()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.0))
                                    .font_weight(theme::WEIGHT_MEDIUM)
                                    .text_color(rgb(theme::text_soft()))
                                    .child(t("Idioma", "Language")),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(theme::faint()))
                                    .child(locale().label()),
                            ),
                    ),
            )
            .child(div().flex_1());

        sidebar = sidebar
            .child(div().mx(px(2.0)).mb(px(10.0)).child(components::divider()))
            .child(
                div()
                    .id("lock-vault")
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .h(px(40.0))
                    .px(px(10.0))
                    .rounded(px(11.0))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::tint(0.055)))
                    .active(|style| style.opacity(0.76))
                    .on_click(cx.listener(|this, _, _, cx| this.lock_vault(cx)))
                    .child(components::icon(
                        "icons/log-out.svg",
                        16.0,
                        rgb(theme::text_soft()),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.0))
                            .font_weight(theme::WEIGHT_MEDIUM)
                            .text_color(rgb(theme::text_soft()))
                            .child(t("Bloquear bóveda", "Lock vault")),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(rgb(theme::faint()))
                            .child("Ctrl+L"),
                    ),
            );

        sidebar.into_any_element()
    }

    fn render_sidebar_rail(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .w(px(64.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(7.0))
            .px(px(10.0))
            .py(px(14.0))
            .bg(theme::sidebar_gradient())
            .border_r_1()
            .border_color(theme::tint(0.06))
            .child(div().mb(px(4.0)).child(components::brand_mark(34.0)))
            .child(self.rail_nav(
                "rail-overview",
                "icons/shield.svg",
                Filter::Overview,
                theme::mint(),
                cx,
            ))
            .child(self.rail_nav("rail-all", "icons/grid.svg", Filter::All, theme::sky(), cx))
            .child(self.rail_nav(
                "rail-favorites",
                "icons/star.svg",
                Filter::Favorites,
                theme::amber(),
                cx,
            ))
            .child(self.rail_nav(
                "rail-trash",
                "icons/trash.svg",
                Filter::Trash,
                theme::amber(),
                cx,
            ))
            .child(self.rail_nav(
                "rail-agents",
                "icons/spark.svg",
                Filter::Agents,
                theme::violet(),
                cx,
            ))
            .child(
                div()
                    .id("rail-generator")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(42.0))
                    .rounded(px(12.0))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::alpha(theme::mint(), 0.10)))
                    .active(|style| style.opacity(0.78))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_generator(window, cx);
                    }))
                    .child(components::icon("icons/key.svg", 18.0, rgb(theme::mint()))),
            )
            .child(
                div()
                    .id("rail-language")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(42.0))
                    .rounded(px(12.0))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::tint(0.07)))
                    .active(|style| style.opacity(0.78))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_locale(cx)))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text_soft()))
                            .child(locale().code().to_uppercase()),
                    ),
            )
            .child(
                div()
                    .id("rail-settings")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(42.0))
                    .rounded(px(12.0))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::tint(0.07)))
                    .active(|style| style.opacity(0.78))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_settings(window, cx);
                    }))
                    .child(components::icon(
                        "icons/settings.svg",
                        18.0,
                        rgb(theme::text_soft()),
                    )),
            )
            .child(
                div()
                    .my(px(2.0))
                    .w(px(26.0))
                    .h(px(1.0))
                    .bg(theme::tint(0.07)),
            )
            .children(ItemKind::all().iter().map(|kind| {
                self.rail_nav(
                    SharedString::from(format!("rail-{}", kind.as_str())),
                    theme::kind_icon(*kind),
                    Filter::Kind(*kind),
                    theme::kind_color(*kind),
                    cx,
                )
            }))
            .child(div().flex_1())
            .child(div().w(px(26.0)).h(px(1.0)).bg(theme::tint(0.07)))
            .child(
                div()
                    .id("rail-lock")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(42.0))
                    .rounded(px(12.0))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::alpha(theme::danger(), 0.10)))
                    .active(|style| style.opacity(0.75))
                    .on_click(cx.listener(|this, _, _, cx| this.lock_vault(cx)))
                    .child(components::icon(
                        "icons/log-out.svg",
                        17.0,
                        rgb(theme::text_soft()),
                    )),
            )
            .into_any_element()
    }

    fn rail_nav(
        &self,
        id: impl Into<SharedString>,
        icon_path: &'static str,
        filter: Filter,
        accent: u32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.selected_filter == filter;
        let id: SharedString = id.into();
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(filter.title())
            .aria_selected(active)
            .flex()
            .items_center()
            .justify_center()
            .size(px(42.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(if active {
                theme::alpha(accent, 0.22)
            } else {
                theme::tint(0.0)
            })
            .bg(if active {
                theme::alpha(accent, 0.11)
            } else {
                theme::tint(0.0)
            })
            .cursor_pointer()
            .hover(|style| {
                style.bg(if active {
                    theme::alpha(accent, 0.15)
                } else {
                    theme::tint(0.05)
                })
            })
            .active(|style| style.opacity(0.78))
            .on_click(cx.listener(move |this, _, _, cx| this.set_filter(filter, cx)))
            .child(components::icon(
                icon_path,
                18.0,
                if active {
                    rgb(accent)
                } else {
                    rgb(theme::muted())
                },
            ))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn nav_item(
        &self,
        id: impl Into<SharedString>,
        icon_path: &'static str,
        label: impl Into<SharedString>,
        count: Option<usize>,
        filter: Filter,
        accent: u32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.selected_filter == filter;
        let id: SharedString = id.into();
        let label: SharedString = label.into();
        let fg = if active {
            rgb(accent)
        } else {
            rgb(theme::muted())
        };
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_selected(active)
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(37.0))
            .px(px(10.0))
            .rounded(px(11.0))
            .border_1()
            .border_color(if active {
                theme::alpha(accent, 0.20)
            } else {
                theme::tint(0.0)
            })
            .bg(if active {
                theme::alpha(accent, 0.10)
            } else {
                theme::tint(0.0)
            })
            .cursor_pointer()
            .hover(|style| {
                style.bg(if active {
                    theme::alpha(accent, 0.14)
                } else {
                    theme::tint(0.045)
                })
            })
            .active(|style| style.opacity(0.78))
            .on_click(cx.listener(move |this, _, _, cx| this.set_filter(filter, cx)))
            .child(components::icon(icon_path, 16.5, fg))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(13.0))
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
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label),
            )
            .children(count.map(|count| {
                div()
                    .text_size(px(11.0))
                    .text_color(if active {
                        theme::alpha(accent, 0.85)
                    } else {
                        theme::alpha(theme::faint(), 0.9)
                    })
                    .child(count.to_string())
            }))
            .into_any_element()
    }

    fn render_topbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let compact = self.compact_layout();
        let narrow = self.narrow_layout();
        let search_active = self.active_field == Some(Field::Search);
        let mut search = components::input_shell(search_active, false)
            .id("search-input")
            .role(Role::TextInput)
            .aria_label(t("Buscar en la bóveda", "Search the vault"))
            .aria_placeholder(t("Buscar en la bóveda…", "Search the vault…"))
            .h(px(40.0))
            .flex_1()
            .min_w(px(140.0))
            .max_w(px(720.0))
            .px(px(12.0))
            .rounded(px(12.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.activate_field(Field::Search, window, cx);
                }),
            )
            .child(components::icon(
                "icons/search.svg",
                16.0,
                if search_active {
                    rgb(theme::mint())
                } else {
                    rgb(theme::muted())
                },
            ));

        let search_content: AnyElement = if self.search_query.is_empty() {
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(13.0))
                .text_color(rgb(theme::faint()))
                .whitespace_nowrap()
                .text_ellipsis()
                .child(if compact {
                    t("Buscar…", "Search…")
                } else {
                    t("Buscar en la bóveda…", "Search the vault…")
                })
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(rgb(theme::text()))
                        .whitespace_nowrap()
                        .child(self.search_query.clone()),
                )
                .when(search_active, |element| {
                    element.child(
                        div()
                            .w(px(1.5))
                            .h(px(16.0))
                            .rounded_full()
                            .bg(rgb(theme::mint())),
                    )
                })
                .into_any_element()
        };
        search = search.child(search_content);
        if !compact && self.search_query.is_empty() && !search_active {
            search = search.child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(theme::tint(0.09))
                    .text_size(px(10.0))
                    .text_color(rgb(theme::faint()))
                    .child("/"),
            );
        }

        let command_button = div()
            .id("open-command-palette")
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .h(px(40.0))
            .when(narrow, |element| element.w(px(40.0)))
            .when(!narrow, |element| element.px(px(11.0)))
            .rounded(px(12.0))
            .bg(theme::tint(0.035))
            .border_1()
            .border_color(theme::tint(0.08))
            .cursor_pointer()
            .hover(|style| style.bg(theme::tint(0.07)))
            .active(|style| style.opacity(0.78))
            .on_click(cx.listener(|this, _, window, cx| {
                this.open_command_palette(window, cx);
            }))
            .child(components::icon(
                "icons/spark.svg",
                14.0,
                rgb(theme::violet()),
            ))
            .when(!narrow, |element| {
                element.child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::muted()))
                        .child("Ctrl K"),
                )
            });

        let agent_pill = div()
            .id("topbar-agent-pill")
            .flex()
            .items_center()
            .justify_center()
            .gap(px(7.0))
            .h(px(40.0))
            .when(narrow, |element| element.w(px(40.0)))
            .when(!narrow, |element| element.px(px(11.0)))
            .rounded(px(12.0))
            .bg(theme::alpha(theme::violet(), 0.09))
            .border_1()
            .border_color(theme::alpha(theme::violet(), 0.20))
            .cursor_pointer()
            .hover(|style| style.bg(theme::alpha(theme::violet(), 0.15)))
            .active(|style| style.opacity(0.78))
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_filter(Filter::Agents, cx);
            }))
            .child(components::icon(
                "icons/spark.svg",
                14.0,
                rgb(theme::violet()),
            ))
            .when(!narrow, |element| {
                element.child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::text_soft()))
                        .child(t("Agentes", "Agents")),
                )
            })
            .child(div().size(px(5.0)).rounded_full().bg(rgb(theme::mint())));

        let new_button = div()
            .id("new-login")
            .flex()
            .items_center()
            .justify_center()
            .gap(px(7.0))
            .h(px(40.0))
            .when(narrow, |element| element.w(px(40.0)))
            .when(!narrow, |element| element.px(px(15.0)))
            .rounded(px(12.0))
            .bg(theme::primary_gradient())
            .text_color(rgb(theme::ink()))
            .text_size(px(13.0))
            .font_weight(theme::WEIGHT_SEMIBOLD)
            .shadow(vec![theme::glow(theme::mint(), 0.18)])
            .cursor_pointer()
            .hover(|style| style.opacity(0.93))
            .active(|style| style.opacity(0.84))
            .on_click(cx.listener(|this, _, window, cx| {
                this.open_add_modal(window, cx);
            }))
            .child(components::icon("icons/plus.svg", 15.0, rgb(theme::ink())))
            .when(!narrow, |element| {
                element.child(t("Nuevo acceso", "New login"))
            });

        let update_version = self
            .update_available
            .as_ref()
            .map(|update| update.version.clone());
        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(if compact { 8.0 } else { 10.0 }))
            .child(command_button)
            .child(agent_pill)
            .when_some(update_version, |element, version| {
                element.child(
                    div()
                        .id("topbar-update")
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.0))
                        .h(px(40.0))
                        .px(px(11.0))
                        .rounded(px(12.0))
                        .bg(theme::alpha(theme::amber(), 0.12))
                        .border_1()
                        .border_color(theme::alpha(theme::amber(), 0.26))
                        .text_size(px(11.5))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::amber()))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme::alpha(theme::amber(), 0.18)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_settings(window, cx);
                        }))
                        .child(components::icon(
                            "icons/refresh.svg",
                            13.0,
                            rgb(theme::amber()),
                        ))
                        .when(!narrow, |element| {
                            element.child(t_fmt!("Actualizar {}", "Update {}", version))
                        }),
                )
            })
            .child(new_button);

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .h(px(if compact { 64.0 } else { 72.0 }))
            .flex_none()
            .px(px(if narrow { 14.0 } else { 24.0 }))
            .border_b_1()
            .border_color(theme::tint(0.06))
            .child(search)
            .child(controls)
            .into_any_element()
    }

    fn render_empty_vault(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .p(px(28.0))
            .child(
                components::glass_card()
                    .max_w(px(560.0))
                    .w_full()
                    .p(px(40.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(94.0))
                            .rounded(px(28.0))
                            .bg(theme::alpha(theme::mint(), 0.07))
                            .border_1()
                            .border_color(theme::alpha(theme::mint(), 0.16))
                            .child(components::brand_mark(66.0)),
                    )
                    .child(
                        div()
                            .text_size(px(28.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child(t("Tu bóveda está lista", "Your vault is ready")),
                    )
                    .child(
                        div()
                            .max_w(px(410.0))
                            .text_align(gpui::TextAlign::Center)
                            .text_size(px(13.5))
                            .line_height(px(22.0))
                            .text_color(rgb(theme::text_soft()))
                            .child(
                                t(
                                    "Guarda tu primer acceso. Tus agentes solo verán lo que tú autorices.",
                                    "Save your first login. Your agents will only see what you allow.",
                                ),
                            ),
                    )
                    .child(
                        div().w(px(260.0)).mt(px(6.0)).child(components::primary_button(
                            "empty-create-first",
                            t("Crear primer acceso", "Create first login"),
                            Some("icons/plus.svg"),
                            true,
                            false,
                            cx.listener(|this, _, window, cx| {
                                this.open_add_modal(window, cx);
                            }),
                        )),
                    )
            )
            .motion(
                "empty-vault-enter",
                Animation::new(Duration::from_millis(460)).with_easing(ease_out_quint()),
                |element, delta| element.opacity(delta).mt(px(12.0 * (1.0 - delta))),
            )
            .into_any_element()
    }

    fn render_list_pane(&self, filtered: &[ItemSummary], cx: &mut Context<Self>) -> AnyElement {
        let active_count = filtered.len();
        let list_body: AnyElement = if filtered.is_empty() {
            div()
                .flex()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .px(px(24.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(46.0))
                        .rounded(px(14.0))
                        .bg(theme::tint(0.04))
                        .child(components::icon(
                            "icons/search.svg",
                            20.0,
                            rgb(theme::muted()),
                        )),
                )
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(if self.search_query.is_empty() {
                            t("Nada por aquí todavía", "Nothing here yet")
                        } else {
                            t("Sin resultados", "No results")
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_align(gpui::TextAlign::Center)
                        .text_color(rgb(theme::muted()))
                        .child(if self.search_query.is_empty() {
                            t(
                                "No hay elementos en esta categoría.",
                                "There are no items in this category.",
                            )
                        } else {
                            t(
                                "Prueba con otro término o cambia de categoría.",
                                "Try another term or change category.",
                            )
                        }),
                )
                .into_any_element()
        } else {
            div()
                .id("items-list")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .px(px(9.0))
                .pb(px(14.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .children(
                    filtered
                        .iter()
                        .map(|summary| self.render_list_item(summary, cx)),
                )
                .into_any_element()
        };

        let pane = div()
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(theme::tint(0.06))
            .bg(theme::inset(0.58));
        let pane = if self.narrow_layout() {
            pane.w_full().flex_1().min_w(px(0.0))
        } else if self.compact_layout() {
            pane.w(px(304.0))
        } else {
            pane.w(px(354.0))
        };
        pane.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(20.0))
                .pt(px(18.0))
                .pb(px(12.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(self.selected_filter.title()),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(theme::faint()))
                        .child(t_fmt!(
                            "{} {}",
                            "{} {}",
                            active_count,
                            if active_count == 1 {
                                t("elemento", "item")
                            } else {
                                t("elementos", "items")
                            }
                        )),
                ),
        )
        .child(list_body)
        .into_any_element()
    }

    fn render_list_item(&self, summary: &ItemSummary, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.selected_item == Some(summary.id);
        let id = summary.id;
        let subtitle = summary
            .subtitle
            .clone()
            .unwrap_or_else(|| theme::kind_label(summary.kind).to_string());

        div()
            .id(SharedString::from(format!("item-{id}")))
            .flex()
            .items_center()
            .gap(px(12.0))
            .p(px(11.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(if selected {
                theme::alpha(theme::mint(), 0.18)
            } else {
                theme::tint(0.0)
            })
            .bg(if selected {
                theme::tint(0.065)
            } else {
                theme::tint(0.0)
            })
            .cursor_pointer()
            .hover(|style| style.bg(theme::tint(0.045)))
            .active(|style| style.opacity(0.82))
            .on_click(cx.listener(move |this, _, _, cx| this.select_item(id, cx)))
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
                            .child(summary.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(theme::muted()))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(subtitle),
                    ),
            )
            .when(summary.favorite, |element| {
                element.child(components::icon(
                    "icons/star.svg",
                    14.0,
                    rgb(theme::amber()),
                ))
            })
            .into_any_element()
    }

    fn render_detail_placeholder(&self) -> AnyElement {
        div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .child(components::icon(
                "icons/shield.svg",
                32.0,
                rgb(theme::faint()),
            ))
            .child(
                div()
                    .text_size(px(15.0))
                    .font_weight(theme::WEIGHT_SEMIBOLD)
                    .text_color(rgb(theme::text_soft()))
                    .child(t("Selecciona un elemento", "Select an item")),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme::muted()))
                    .child(t(
                        "Elige un acceso de la lista para ver sus campos cifrados.",
                        "Choose a login from the list to view its encrypted fields.",
                    )),
            )
            .into_any_element()
    }

    fn render_item_detail(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let reveal = self.reveal_current;
        let kind = item.kind();
        let accent = theme::kind_color(kind);
        let item_id = item.id;
        let delete_title = item.title.clone();
        let site = item.to_summary().site;
        let site_icon = self.site_icon_for(site.as_deref());

        let mut rows: Vec<Div> = Vec::new();
        let mut extra_sections: Vec<AnyElement> = Vec::new();
        match &item.data {
            ItemData::Login(login) => {
                rows.push(detail_row(
                    t("USUARIO", "USERNAME"),
                    &login.username,
                    false,
                    reveal,
                    false,
                    true,
                    format!("copy-user-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    t("CONTRASEÑA", "PASSWORD"),
                    login.password.expose(),
                    true,
                    reveal,
                    true,
                    false,
                    format!("copy-pass-{item_id}"),
                    cx,
                ));
                if !login.urls.is_empty() {
                    rows.push(detail_row(
                        "URL",
                        &login.urls.join("  ·  "),
                        false,
                        reveal,
                        false,
                        false,
                        format!("copy-url-{item_id}"),
                        cx,
                    ));
                }
                if let Some(totp) = &login.totp_secret {
                    rows.push(detail_row(
                        t("SECRETO TOTP", "TOTP SECRET"),
                        totp.expose(),
                        true,
                        reveal,
                        true,
                        false,
                        format!("copy-totp-{item_id}"),
                        cx,
                    ));
                    if let Ok(code) = av_core::totp_code(
                        totp.expose(),
                        av_core::now_unix_secs(),
                        av_core::TotpConfig::default(),
                    ) {
                        extra_sections.push(detail_section(
                            t("CÓDIGO TOTP", "TOTP CODE"),
                            vec![totp_row(&code, item_id, cx)],
                        ));
                    }
                }
            }
            ItemData::ApiKey(api_key) => {
                rows.push(detail_row(
                    t("PROVEEDOR", "PROVIDER"),
                    &api_key.provider,
                    false,
                    reveal,
                    false,
                    true,
                    format!("copy-provider-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    t("CLAVE", "KEY"),
                    api_key.key.expose(),
                    true,
                    reveal,
                    true,
                    false,
                    format!("copy-key-{item_id}"),
                    cx,
                ));
                if !api_key.scopes.is_empty() {
                    rows.push(detail_row(
                        "SCOPES",
                        &api_key.scopes.join(", "),
                        false,
                        reveal,
                        false,
                        false,
                        format!("copy-scopes-{item_id}"),
                        cx,
                    ));
                }
                if let Some(expires_at) = &api_key.expires_at {
                    rows.push(detail_row(
                        t("CADUCA", "EXPIRES"),
                        &expires_at.format("%Y-%m-%d %H:%M UTC").to_string(),
                        false,
                        reveal,
                        false,
                        false,
                        format!("copy-expiry-{item_id}"),
                        cx,
                    ));
                }
            }
            ItemData::SecureNote(note) => {
                rows.push(detail_row(
                    t("CONTENIDO", "CONTENT"),
                    note.body.expose(),
                    true,
                    reveal,
                    false,
                    true,
                    format!("copy-note-{item_id}"),
                    cx,
                ));
            }
            ItemData::CreditCard(card) => {
                rows.push(detail_row(
                    t("TITULAR", "CARDHOLDER"),
                    &card.cardholder,
                    false,
                    reveal,
                    false,
                    true,
                    format!("copy-holder-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    t("NÚMERO", "NUMBER"),
                    card.number.expose(),
                    true,
                    reveal,
                    true,
                    false,
                    format!("copy-number-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    t("CADUCIDAD", "EXPIRY"),
                    &card.expiry,
                    false,
                    reveal,
                    false,
                    false,
                    format!("copy-expiry-card-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    "CVV",
                    card.cvv.expose(),
                    true,
                    reveal,
                    true,
                    false,
                    format!("copy-cvv-{item_id}"),
                    cx,
                ));
                if let Some(issuer) = &card.issuer {
                    rows.push(detail_row(
                        t("EMISOR", "ISSUER"),
                        issuer,
                        false,
                        reveal,
                        false,
                        false,
                        format!("copy-issuer-{item_id}"),
                        cx,
                    ));
                }
            }
            ItemData::Identity(identity) => {
                rows.push(detail_row(
                    t("NOMBRE COMPLETO", "FULL NAME"),
                    &identity.full_name,
                    false,
                    reveal,
                    false,
                    true,
                    format!("copy-name-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    "EMAIL",
                    &identity.email,
                    false,
                    reveal,
                    false,
                    false,
                    format!("copy-email-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    t("TELÉFONO", "PHONE"),
                    &identity.phone,
                    false,
                    reveal,
                    false,
                    false,
                    format!("copy-phone-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    t("DIRECCIÓN", "ADDRESS"),
                    &identity.address,
                    false,
                    reveal,
                    false,
                    false,
                    format!("copy-address-{item_id}"),
                    cx,
                ));
                if let Some(company) = &identity.company {
                    rows.push(detail_row(
                        t("EMPRESA", "COMPANY"),
                        company,
                        false,
                        reveal,
                        false,
                        false,
                        format!("copy-company-{item_id}"),
                        cx,
                    ));
                }
            }
            ItemData::SshKey(key) => {
                if let Some(comment) = &key.comment {
                    rows.push(detail_row(
                        t("COMENTARIO", "COMMENT"),
                        comment,
                        false,
                        reveal,
                        false,
                        true,
                        format!("copy-comment-{item_id}"),
                        cx,
                    ));
                }
                rows.push(detail_row(
                    t("CLAVE PÚBLICA", "PUBLIC KEY"),
                    &key.public_key,
                    false,
                    reveal,
                    true,
                    true,
                    format!("copy-pubkey-{item_id}"),
                    cx,
                ));
                rows.push(detail_row(
                    t("CLAVE PRIVADA", "PRIVATE KEY"),
                    key.private_key.expose(),
                    true,
                    reveal,
                    true,
                    false,
                    format!("copy-privkey-{item_id}"),
                    cx,
                ));
                if let Some(passphrase) = &key.passphrase {
                    rows.push(detail_row(
                        t("FRASE DE PASO", "PASSPHRASE"),
                        passphrase.expose(),
                        true,
                        reveal,
                        true,
                        false,
                        format!("copy-passphrase-{item_id}"),
                        cx,
                    ));
                }
            }
        }

        let subtitle_line = match item.subtitle() {
            Some(subtitle) => format!("{} · {subtitle}", theme::kind_label(kind)),
            None => theme::kind_label(kind).to_string(),
        };
        let reveal_label = if reveal {
            t("Ocultar secretos", "Hide secrets")
        } else {
            t("Mostrar secretos", "Show secrets")
        };
        let reveal_icon = if reveal {
            "icons/eye-off.svg"
        } else {
            "icons/eye.svg"
        };

        let mut detail = div()
            .id("detail-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .overflow_y_scroll()
            .px(px(30.0))
            .py(px(26.0))
            .gap(px(22.0));

        detail = detail.child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(18.0))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .gap(px(14.0))
                        .min_w(px(0.0))
                        .when(self.narrow_layout(), |element| {
                            element.child(components::icon_button(
                                "detail-back",
                                "icons/arrow-left.svg",
                                18.0,
                                rgb(theme::text_soft()),
                                cx.listener(|this, _, _, cx| {
                                    this.selected_item = None;
                                    this.reveal_current = false;
                                    cx.notify();
                                }),
                            ))
                        })
                        .child(components::item_tile(
                            kind,
                            site.as_deref(),
                            &item.title,
                            site_icon,
                            48.0,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .flex_col()
                                .gap(px(4.0))
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_size(px(24.0))
                                        .font_weight(theme::WEIGHT_SEMIBOLD)
                                        .text_color(rgb(theme::text()))
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(item.title.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .min_w(px(0.0))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(12.5))
                                        .text_color(rgb(theme::muted()))
                                        .child(div().size(px(5.0)).rounded_full().bg(rgb(accent)))
                                        .child(subtitle_line),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .when(kind == ItemKind::Login, |controls| {
                            controls.child(
                                div()
                                    .id("detail-autofill")
                                    .role(Role::Button)
                                    .aria_label(t("Autocompletar login", "Autofill login"))
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .h(px(36.0))
                                    .px(px(12.0))
                                    .rounded(px(11.0))
                                    .bg(theme::alpha(theme::mint(), 0.10))
                                    .border_1()
                                    .border_color(theme::alpha(theme::mint(), 0.24))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(theme::alpha(theme::mint(), 0.16)))
                                    .active(|style| style.opacity(0.78))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.autofill_selected_item(item_id, cx);
                                    }))
                                    .child(components::icon(
                                        "icons/spark.svg",
                                        15.0,
                                        rgb(theme::mint()),
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(theme::WEIGHT_MEDIUM)
                                            .text_color(rgb(theme::mint()))
                                            .child(t("Autocompletar", "Autofill")),
                                    ),
                            )
                        })
                        .child(components::icon_button(
                            "detail-toggle-favorite",
                            "icons/star.svg",
                            16.0,
                            if item.favorite {
                                rgb(theme::amber())
                            } else {
                                rgb(theme::muted())
                            },
                            cx.listener(|this, _, _, cx| this.toggle_favorite_selected(cx)),
                        ))
                        .child(components::icon_button(
                            "detail-edit",
                            "icons/edit.svg",
                            16.0,
                            rgb(theme::text_soft()),
                            cx.listener(move |this, _, window, cx| {
                                this.open_edit_modal(item_id, window, cx);
                            }),
                        ))
                        .child(components::icon_button(
                            "detail-delete",
                            "icons/trash.svg",
                            16.0,
                            rgb(theme::danger()),
                            cx.listener(move |this, _, _, cx| {
                                this.request_delete(item_id, delete_title.clone(), cx);
                            }),
                        ))
                        .child(
                            div()
                                .id("detail-toggle-reveal")
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .h(px(36.0))
                                .px(px(12.0))
                                .rounded(px(11.0))
                                .bg(theme::tint(if reveal { 0.075 } else { 0.04 }))
                                .border_1()
                                .border_color(if reveal {
                                    theme::alpha(theme::mint(), 0.36)
                                } else {
                                    theme::tint(0.08)
                                })
                                .cursor_pointer()
                                .hover(|style| style.bg(theme::tint(0.085)))
                                .active(|style| style.opacity(0.78))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.reveal_current = !this.reveal_current;
                                    cx.notify();
                                }))
                                .child(components::icon(
                                    reveal_icon,
                                    15.0,
                                    if reveal {
                                        rgb(theme::mint())
                                    } else {
                                        rgb(theme::text_soft())
                                    },
                                ))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(theme::WEIGHT_MEDIUM)
                                        .text_color(if reveal {
                                            rgb(theme::mint())
                                        } else {
                                            rgb(theme::text_soft())
                                        })
                                        .child(reveal_label),
                                ),
                        ),
                ),
        );

        if !item.tags.is_empty() {
            detail = detail.child(
                div().flex().flex_wrap().gap(px(7.0)).children(
                    item.tags
                        .iter()
                        .map(|tag| components::tag_chip(tag.clone())),
                ),
            );
        }

        detail = detail
            .child(detail_section(
                if matches!(kind, ItemKind::SecureNote) {
                    t("CONTENIDO", "CONTENT")
                } else {
                    t("CREDENCIALES", "CREDENTIALS")
                },
                rows,
            ))
            .when(!extra_sections.is_empty(), |element| {
                element.children(extra_sections)
            })
            .child(if let Some(notes) = &item.notes {
                detail_section(
                    t("NOTAS", "NOTES"),
                    vec![detail_row(
                        t("NOTA", "NOTE"),
                        notes.expose(),
                        true,
                        reveal,
                        false,
                        true,
                        format!("copy-notes-{item_id}"),
                        cx,
                    )],
                )
            } else {
                div().into_any_element()
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .pt(px(2.0))
                    .child(components::icon(
                        "icons/lock.svg",
                        13.0,
                        rgb(theme::faint()),
                    ))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(theme::faint()))
                            .child(t(
                                "Cifrado con XChaCha20-Poly1305 · el portapapeles se limpia a los 20 s.",
                                "Encrypted with XChaCha20-Poly1305 · the clipboard clears after 20 s.",
                            )),
                    ),
            );

        detail.into_any_element()
    }
}

fn totp_row(code: &av_core::TotpCode, item_id: uuid::Uuid, cx: &mut Context<AppView>) -> Div {
    let formatted = if code.code.len() == 6 {
        format!("{} {}", &code.code[..3], &code.code[3..])
    } else {
        code.code.clone()
    };
    let copy_value = code.code.clone();
    let progress = (code.seconds_remaining as f32 / code.period.max(1) as f32).clamp(0.0, 1.0);
    div()
        .flex()
        .items_center()
        .gap(px(14.0))
        .px(px(16.0))
        .py(px(13.0))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::faint()))
                        .child(t_fmt!(
                            "CÓDIGO ACTUAL · caduca en {} s",
                            "CURRENT CODE · expires in {} s",
                            code.seconds_remaining
                        )),
                )
                .child(
                    div()
                        .font_family(theme::mono_font())
                        .text_size(px(24.0))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::mint()))
                        .child(formatted),
                )
                .child(
                    div()
                        .w(px(220.0))
                        .h(px(4.0))
                        .rounded_full()
                        .bg(theme::tint(0.07))
                        .child(
                            div()
                                .w(px(220.0 * progress))
                                .h_full()
                                .rounded_full()
                                .bg(theme::primary_gradient()),
                        ),
                ),
        )
        .child(components::icon_button(
            SharedString::from(format!("copy-totp-code-{item_id}")),
            "icons/copy.svg",
            16.0,
            rgb(theme::muted()),
            cx.listener(move |this, _, _, cx| {
                this.copy_value(copy_value.clone(), true, cx);
            }),
        ))
}

fn detail_section(title: &'static str, rows: Vec<Div>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(components::section_label(title))
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(px(18.0))
                .bg(theme::tint(0.03))
                .border_1()
                .border_color(theme::tint(0.06))
                .overflow_hidden()
                .children(rows),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn detail_row(
    label: &'static str,
    actual: &str,
    secret: bool,
    reveal: bool,
    mono: bool,
    first: bool,
    copy_id: String,
    cx: &mut Context<AppView>,
) -> Div {
    let has_value = !actual.is_empty();
    let display = if !has_value {
        "—".to_string()
    } else if secret && !reveal {
        "•".repeat(12)
    } else {
        actual.to_string()
    };

    let mut value = div()
        .text_size(px(13.5))
        .line_height(px(20.0))
        .whitespace_normal()
        .text_color(if has_value {
            rgb(theme::text())
        } else {
            rgb(theme::faint())
        })
        .child(display);
    if mono {
        value = value.font_family(theme::mono_font());
    }

    let mut row = div()
        .flex()
        .items_center()
        .gap(px(14.0))
        .px(px(16.0))
        .py(px(12.0))
        .when(!first, |element| {
            element.border_t_1().border_color(theme::tint(0.05))
        })
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(theme::WEIGHT_SEMIBOLD)
                        .text_color(rgb(theme::faint()))
                        .child(label),
                )
                .child(value),
        );

    if has_value {
        let copy_value = actual.to_string();
        row = row.child(components::icon_button(
            copy_id,
            "icons/copy.svg",
            16.0,
            rgb(theme::muted()),
            cx.listener(move |this, _, _, cx| {
                this.copy_value(copy_value.clone(), secret, cx);
            }),
        ));
    }
    row
}
