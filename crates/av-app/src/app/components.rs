use crate::theme::MotionExt as _;
use std::time::Duration;

use av_core::ItemKind;
use gpui::{
    Animation, AnyElement, App, ClickEvent, Div, Rgba, Role, SharedString, Svg, Transformation,
    Window, div, img, percentage, prelude::*, px, rgb, svg,
};

use crate::theme;

pub(crate) fn icon(path: &'static str, size: f32, color: Rgba) -> Svg {
    svg().path(path).size(px(size)).text_color(color)
}

pub(crate) fn brand_mark(size: f32) -> impl IntoElement {
    img("branding/agentvault-mark.png").size(px(size))
}

pub(crate) fn glass_card() -> Div {
    div()
        .bg(theme::card_gradient())
        .border_1()
        .border_color(theme::tint(0.09))
        .rounded(px(28.0))
        .shadow(theme::shadow_card())
}

pub(crate) fn input_shell(active: bool, error: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(50.0))
        .px(px(14.0))
        .rounded(px(14.0))
        .bg(theme::field_bg(active))
        .border_1()
        .border_color(if error {
            theme::alpha(theme::danger(), 0.66)
        } else if active {
            theme::alpha(theme::mint(), 0.68)
        } else {
            theme::field_border()
        })
        .when(active, |element| {
            element.shadow(vec![theme::glow(theme::mint(), 0.16)])
        })
}

pub(crate) fn field_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.0))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(rgb(theme::muted()))
        .child(text.into())
}

pub(crate) fn section_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(10.5))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(rgb(theme::faint()))
        .child(text.into())
}

pub(crate) fn icon_button(
    id: impl Into<SharedString>,
    path: &'static str,
    icon_size: f32,
    color: Rgba,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let id: SharedString = id.into();
    div()
        .id(id.clone())
        .role(Role::Button)
        .aria_label(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .rounded(px(10.0))
        .cursor_pointer()
        .hover(|style| style.bg(theme::tint(0.07)))
        .active(|style| style.opacity(0.72))
        .on_click(on_click)
        .child(icon(path, icon_size, color))
        .into_any_element()
}

pub(crate) fn primary_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    leading_icon: Option<&'static str>,
    enabled: bool,
    busy: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let id: SharedString = id.into();
    let animation_id = SharedString::from(format!("spinner-{id}"));
    let label = label.into();
    let clickable = enabled && !busy;

    let base = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .gap(px(9.0))
        .h(px(52.0))
        .w_full()
        .rounded(px(14.0))
        .text_size(px(15.0))
        .font_weight(theme::WEIGHT_SEMIBOLD);

    let base = if enabled {
        base.bg(theme::primary_gradient())
            .text_color(rgb(theme::ink()))
            .shadow(vec![theme::glow(theme::mint(), 0.22)])
            .when(clickable, |element| {
                element
                    .cursor_pointer()
                    .hover(|style| style.opacity(0.94))
                    .active(|style| style.opacity(0.84))
                    .on_click(on_click)
            })
    } else {
        base.bg(theme::alpha(theme::mint(), 0.14))
            .text_color(theme::alpha(theme::mint(), 0.55))
    };

    let leading: Option<AnyElement> = if busy {
        Some(
            icon("icons/spinner.svg", 18.0, rgb(theme::ink()))
                .motion(
                    animation_id,
                    Animation::new(Duration::from_millis(850))
                        .repeat()
                        .with_easing(gpui::linear),
                    |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
                )
                .into_any_element(),
        )
    } else {
        leading_icon.map(|path| icon(path, 17.0, rgb(theme::ink())).into_any_element())
    };

    base.children(leading).child(label).into_any_element()
}

pub(crate) fn ghost_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let id: SharedString = id.into();
    let label: SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .h(px(46.0))
        .px(px(16.0))
        .rounded(px(12.0))
        .text_size(px(14.0))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(rgb(theme::text_soft()))
        .cursor_pointer()
        .hover(|style| style.bg(theme::tint(0.06)).text_color(rgb(theme::text())))
        .active(|style| style.opacity(0.78))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

pub(crate) fn kind_tile(kind: ItemKind, size: f32) -> Div {
    let color = theme::kind_color(kind);
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(size * 0.30))
        .bg(theme::alpha(color, 0.13))
        .border_1()
        .border_color(theme::alpha(color, 0.18))
        .child(icon(theme::kind_icon(kind), size * 0.48, rgb(color)))
}

pub(crate) fn tag_chip(text: impl Into<SharedString>) -> Div {
    div()
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(999.0))
        .bg(theme::tint(0.05))
        .border_1()
        .border_color(theme::tint(0.07))
        .text_size(px(11.0))
        .font_weight(theme::WEIGHT_MEDIUM)
        .text_color(rgb(theme::text_soft()))
        .child(text.into())
}

pub(crate) fn divider() -> Div {
    div().h(px(1.0)).w_full().bg(theme::tint(0.06))
}
