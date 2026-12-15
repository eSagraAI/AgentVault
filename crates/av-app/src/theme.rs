#![allow(dead_code)] // full design-token palette, even tokens reserved for upcoming screens

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{
    Animation, AnimationExt as _, AnyElement, Background, BoxShadow, ElementId, FontWeight, Hsla,
    IntoElement, Rgba, linear_color_stop, linear_gradient, px, rgb,
};

// Theme state is toggled by the app before rendering each frame.
static LIGHT: AtomicBool = AtomicBool::new(false);
static REDUCE_MOTION: AtomicBool = AtomicBool::new(false);

/// Sets the active render theme.
pub fn set_light(light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
}

/// Returns true when the light theme is active.
pub fn is_light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

/// Sets whether decorative motion/animations should be reduced.
pub fn set_reduce_motion(reduce: bool) {
    REDUCE_MOTION.store(reduce, Ordering::Relaxed);
}

/// Returns true when reduced motion is enabled.
pub fn reduce_motion() -> bool {
    REDUCE_MOTION.load(Ordering::Relaxed)
}

/// Animation helper that skips transitions when reduced motion is enabled.
pub trait MotionExt: IntoElement + Sized + 'static {
    fn motion(
        self,
        id: impl Into<ElementId>,
        animation: Animation,
        animator: impl Fn(Self, f32) -> Self + 'static,
    ) -> AnyElement {
        if reduce_motion() {
            self.into_any_element()
        } else {
            self.with_animation(id, animation, animator)
                .into_any_element()
        }
    }
}

impl<T: IntoElement + 'static> MotionExt for T {}

fn pick(dark: u32, light: u32) -> u32 {
    if is_light() { light } else { dark }
}

pub fn ink() -> u32 {
    pick(0x060B14, 0x0B1420)
}

pub fn bg() -> u32 {
    pick(0x080D17, 0xF3F7FC)
}

pub fn surface() -> u32 {
    pick(0x0E1626, 0xFFFFFF)
}

pub fn surface_hi() -> u32 {
    pick(0x131F33, 0xEAF1F9)
}

pub fn text() -> u32 {
    pick(0xEDF4FC, 0x0E1A2B)
}

pub fn text_soft() -> u32 {
    pick(0xB8C8DC, 0x31465D)
}

pub fn muted() -> u32 {
    pick(0x8194AC, 0x5E7188)
}

pub fn faint() -> u32 {
    pick(0x5C6E86, 0x7E90A6)
}

pub fn mint() -> u32 {
    pick(0x7DF3E4, 0x0B7C74)
}

pub fn sky() -> u32 {
    pick(0x7DD3FC, 0x0B6FA4)
}

pub fn iris() -> u32 {
    pick(0x9AA8FF, 0x4A55C7)
}

pub fn violet() -> u32 {
    pick(0xB8A2FF, 0x674FC4)
}

pub fn amber() -> u32 {
    pick(0xFDBA74, 0xA5570A)
}

pub fn rose() -> u32 {
    pick(0xFDA4AF, 0xB03E60)
}

pub fn danger() -> u32 {
    pick(0xFB7185, 0xC22E43)
}

pub fn success() -> u32 {
    pick(0x4ADE80, 0x147A3A)
}

pub fn danger_soft() -> u32 {
    pick(0xFFC2CC, 0xA51B32)
}

pub fn input_bg() -> u32 {
    pick(0x0F1B2D, 0xFFFFFF)
}

pub const WEIGHT_NORMAL: FontWeight = FontWeight::NORMAL;
pub const WEIGHT_MEDIUM: FontWeight = FontWeight::MEDIUM;
pub const WEIGHT_SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;
pub const WEIGHT_BOLD: FontWeight = FontWeight::BOLD;

/// Bundled UI typeface (Geist, SIL OFL 1.1). Loaded at startup in `main.rs`.
pub fn ui_font() -> &'static str {
    "Geist"
}

/// Bundled monospace typeface (Geist Mono, SIL OFL 1.1). Loaded at startup in `main.rs`.
pub fn mono_font() -> &'static str {
    "Geist Mono"
}

pub fn alpha(hex: u32, opacity: f32) -> Rgba {
    rgb(hex).opacity(opacity)
}

pub fn hsla(hex: u32, opacity: f32) -> Hsla {
    rgb(hex).opacity(opacity).into()
}

/// Subtle white/dark overlay used for borders and translucent fills.
pub fn tint(opacity: f32) -> Rgba {
    if is_light() {
        rgb(0x0E1A2B).opacity(opacity)
    } else {
        rgb(0xFFFFFF).opacity(opacity)
    }
}

/// Darkened backdrop behind modals.
pub fn scrim(opacity: f32) -> Rgba {
    if is_light() {
        rgb(0x1B2838).opacity(opacity * 0.55)
    } else {
        rgb(0x040811).opacity(opacity)
    }
}

/// Recessed shade used in footers and overlays.
pub fn shade(opacity: f32) -> Rgba {
    if is_light() {
        rgb(0x0E1A2B).opacity(opacity * 0.65)
    } else {
        rgb(0x000000).opacity(opacity)
    }
}

/// Inset surface tint for nested controls.
pub fn inset(opacity: f32) -> Rgba {
    if is_light() {
        rgb(0x0E1A2B).opacity(opacity * 0.55)
    } else {
        rgb(0x050A13).opacity(opacity)
    }
}

/// Warm iris → mint → sky gradient used for primary actions.
pub fn primary_gradient() -> Background {
    if is_light() {
        linear_gradient(
            108.0,
            linear_color_stop(rgb(0x4AD8C7), 0.0),
            linear_color_stop(rgb(0x59B9E5), 1.0),
        )
    } else {
        linear_gradient(
            108.0,
            linear_color_stop(rgb(0x8FF6E8), 0.0),
            linear_color_stop(rgb(sky()), 1.0),
        )
    }
}

/// Subtle gradient used on glass cards.
pub fn card_gradient() -> Background {
    if is_light() {
        linear_gradient(
            152.0,
            linear_color_stop(rgb(0xFFFFFF).opacity(0.98), 0.0),
            linear_color_stop(rgb(0xF5F9FF).opacity(0.98), 1.0),
        )
    } else {
        linear_gradient(
            152.0,
            linear_color_stop(rgb(0x162338).opacity(0.92), 0.0),
            linear_color_stop(rgb(0x0C1424).opacity(0.94), 1.0),
        )
    }
}

/// Sidebar surface gradient.
pub fn sidebar_gradient() -> Background {
    if is_light() {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0xFAFCFF).opacity(0.98), 0.0),
            linear_color_stop(rgb(0xEEF4FB).opacity(0.98), 1.0),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0x0C1424).opacity(0.97), 0.0),
            linear_color_stop(rgb(0x090F1B).opacity(0.97), 1.0),
        )
    }
}

/// Full-window background gradient for light mode.
pub fn light_background_gradient() -> Background {
    linear_gradient(
        155.0,
        linear_color_stop(rgb(0xF8FBFF), 0.0),
        linear_color_stop(rgb(0xE7EFF9), 1.0),
    )
}

/// Agent card gradient (violet glow over surface).
pub fn agent_card_gradient() -> Background {
    if is_light() {
        linear_gradient(
            155.0,
            linear_color_stop(rgb(0x6D5BD0).opacity(0.10), 0.0),
            linear_color_stop(rgb(0xFFFFFF).opacity(0.98), 1.0),
        )
    } else {
        linear_gradient(
            155.0,
            linear_color_stop(alpha(violet(), 0.15), 0.0),
            linear_color_stop(alpha(0x0E182A, 0.95), 1.0),
        )
    }
}

/// Stat card gradient tinted by the card accent.
pub fn stat_card_gradient(accent: u32) -> Background {
    if is_light() {
        linear_gradient(
            142.0,
            linear_color_stop(alpha(accent, 0.10), 0.0),
            linear_color_stop(rgb(0xFFFFFF).opacity(0.97), 1.0),
        )
    } else {
        linear_gradient(
            142.0,
            linear_color_stop(alpha(accent, 0.13), 0.0),
            linear_color_stop(alpha(0x0B1322, 0.95), 1.0),
        )
    }
}

pub fn shadow_card() -> Vec<BoxShadow> {
    if is_light() {
        vec![
            BoxShadow::new(px(0.0), px(24.0), hsla(0x0E1A2B, 0.14))
                .blur_radius(px(64.0))
                .spread_radius(px(-16.0)),
            BoxShadow::new(px(0.0), px(3.0), hsla(0x0E1A2B, 0.09)).blur_radius(px(12.0)),
        ]
    } else {
        vec![
            BoxShadow::new(px(0.0), px(34.0), hsla(0x000000, 0.52))
                .blur_radius(px(84.0))
                .spread_radius(px(-18.0)),
            BoxShadow::new(px(0.0), px(4.0), hsla(0x000000, 0.32)).blur_radius(px(14.0)),
        ]
    }
}

pub fn shadow_modal() -> Vec<BoxShadow> {
    if is_light() {
        vec![
            BoxShadow::new(px(0.0), px(30.0), hsla(0x0E1A2B, 0.20))
                .blur_radius(px(80.0))
                .spread_radius(px(-18.0)),
            BoxShadow::new(px(0.0), px(0.0), hsla(mint(), 0.12))
                .blur_radius(px(40.0))
                .spread_radius(px(-8.0)),
        ]
    } else {
        vec![
            BoxShadow::new(px(0.0), px(40.0), hsla(0x000000, 0.62))
                .blur_radius(px(100.0))
                .spread_radius(px(-20.0)),
            BoxShadow::new(px(0.0), px(0.0), hsla(mint(), 0.08))
                .blur_radius(px(48.0))
                .spread_radius(px(-8.0)),
        ]
    }
}

pub fn glow(hex: u32, opacity: f32) -> BoxShadow {
    let opacity = if is_light() { opacity * 0.65 } else { opacity };
    BoxShadow::new(px(0.0), px(8.0), hsla(hex, opacity))
        .blur_radius(px(32.0))
        .spread_radius(px(-8.0))
}

/// Accent color for each item kind (icon tile + detail accents).
pub fn kind_color(kind: av_core::ItemKind) -> u32 {
    use av_core::ItemKind;
    match kind {
        ItemKind::Login => mint(),
        ItemKind::ApiKey => iris(),
        ItemKind::SecureNote => amber(),
        ItemKind::CreditCard => rose(),
        ItemKind::Identity => sky(),
        ItemKind::SshKey => violet(),
    }
}

pub fn kind_icon(kind: av_core::ItemKind) -> &'static str {
    use av_core::ItemKind;
    match kind {
        ItemKind::Login => "icons/key.svg",
        ItemKind::ApiKey => "icons/spark.svg",
        ItemKind::SecureNote => "icons/note.svg",
        ItemKind::CreditCard => "icons/card.svg",
        ItemKind::Identity => "icons/identity.svg",
        ItemKind::SshKey => "icons/terminal.svg",
    }
}

pub fn kind_label(kind: av_core::ItemKind) -> &'static str {
    use av_core::ItemKind;
    match kind {
        ItemKind::Login => crate::i18n::t("Inicio de sesión", "Login"),
        ItemKind::ApiKey => crate::i18n::t("Clave API", "API key"),
        ItemKind::SecureNote => crate::i18n::t("Nota segura", "Secure note"),
        ItemKind::CreditCard => crate::i18n::t("Tarjeta", "Card"),
        ItemKind::Identity => crate::i18n::t("Identidad", "Identity"),
        ItemKind::SshKey => crate::i18n::t("Clave SSH", "SSH key"),
    }
}

pub fn category_label(kind: av_core::ItemKind) -> &'static str {
    use av_core::ItemKind;
    match kind {
        ItemKind::Login => crate::i18n::t("Accesos", "Logins"),
        ItemKind::ApiKey => crate::i18n::t("Claves API", "API keys"),
        ItemKind::SecureNote => crate::i18n::t("Notas", "Notes"),
        ItemKind::CreditCard => crate::i18n::t("Tarjetas", "Cards"),
        ItemKind::Identity => crate::i18n::t("Identidades", "Identities"),
        ItemKind::SshKey => "SSH",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_switches_between_dark_and_light() {
        set_light(false);
        let dark_text = text();
        set_light(true);
        assert_ne!(dark_text, text());
        assert!(is_light());
        set_light(false);
        assert_eq!(dark_text, text());
    }

    #[test]
    fn motion_flag_roundtrips() {
        set_reduce_motion(true);
        assert!(reduce_motion());
        set_reduce_motion(false);
        assert!(!reduce_motion());
    }
}
