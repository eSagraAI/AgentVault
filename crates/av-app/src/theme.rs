#![allow(dead_code)] // full design-token palette, even tokens reserved for upcoming screens

use gpui::{
    Background, BoxShadow, FontWeight, Hsla, Rgba, linear_color_stop, linear_gradient, px, rgb,
};

// Core palette: deep ink + calm aurora accents.
pub const INK: u32 = 0x060B14;
pub const BG: u32 = 0x080D17;
pub const SURFACE: u32 = 0x0E1626;
pub const SURFACE_HI: u32 = 0x131F33;
pub const TEXT: u32 = 0xEDF4FC;
pub const TEXT_SOFT: u32 = 0xB8C8DC;
pub const MUTED: u32 = 0x8194AC;
pub const FAINT: u32 = 0x5C6E86;

pub const MINT: u32 = 0x7DF3E4;
pub const SKY: u32 = 0x7DD3FC;
pub const IRIS: u32 = 0x9AA8FF;
pub const VIOLET: u32 = 0xB8A2FF;
pub const AMBER: u32 = 0xFDBA74;
pub const ROSE: u32 = 0xFDA4AF;
pub const DANGER: u32 = 0xFB7185;
pub const SUCCESS: u32 = 0x4ADE80;

pub const WEIGHT_NORMAL: FontWeight = FontWeight::NORMAL;
pub const WEIGHT_MEDIUM: FontWeight = FontWeight::MEDIUM;
pub const WEIGHT_SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;
pub const WEIGHT_BOLD: FontWeight = FontWeight::BOLD;

/// Bundled UI typeface (Geist, SIL OFL 1.1). Loaded at startup in `main.rs`.
pub fn ui_font() -> &'static str {
    "Geist"
}

/// Bundled monospace typeface (Geist Mono, SIL OFL 1.1).
pub fn mono_font() -> &'static str {
    "Geist Mono"
}

pub fn alpha(hex: u32, opacity: f32) -> Rgba {
    rgb(hex).opacity(opacity)
}

pub fn hsla(hex: u32, opacity: f32) -> Hsla {
    rgb(hex).opacity(opacity).into()
}

/// Warm iris → mint → sky gradient used for primary actions.
pub fn primary_gradient() -> Background {
    linear_gradient(
        108.0,
        linear_color_stop(rgb(0x8FF6E8), 0.0),
        linear_color_stop(rgb(SKY), 1.0),
    )
}

/// Subtle gradient used on glass cards.
pub fn card_gradient() -> Background {
    linear_gradient(
        152.0,
        linear_color_stop(rgb(0x162338).opacity(0.92), 0.0),
        linear_color_stop(rgb(0x0C1424).opacity(0.94), 1.0),
    )
}

/// Sidebar surface gradient.
pub fn sidebar_gradient() -> Background {
    linear_gradient(
        180.0,
        linear_color_stop(rgb(0x0C1424).opacity(0.97), 0.0),
        linear_color_stop(rgb(0x090F1B).opacity(0.97), 1.0),
    )
}

pub fn shadow_card() -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.0), px(34.0), hsla(0x000000, 0.52))
            .blur_radius(px(84.0))
            .spread_radius(px(-18.0)),
        BoxShadow::new(px(0.0), px(4.0), hsla(0x000000, 0.32)).blur_radius(px(14.0)),
    ]
}

pub fn shadow_modal() -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.0), px(40.0), hsla(0x000000, 0.62))
            .blur_radius(px(100.0))
            .spread_radius(px(-20.0)),
        BoxShadow::new(px(0.0), px(0.0), hsla(MINT, 0.08))
            .blur_radius(px(48.0))
            .spread_radius(px(-8.0)),
    ]
}

pub fn glow(hex: u32, opacity: f32) -> BoxShadow {
    BoxShadow::new(px(0.0), px(8.0), hsla(hex, opacity))
        .blur_radius(px(32.0))
        .spread_radius(px(-8.0))
}

/// Accent color for each item kind (icon tile + detail accents).
pub fn kind_color(kind: av_core::ItemKind) -> u32 {
    use av_core::ItemKind;
    match kind {
        ItemKind::Login => MINT,
        ItemKind::ApiKey => IRIS,
        ItemKind::SecureNote => AMBER,
        ItemKind::CreditCard => ROSE,
        ItemKind::Identity => SKY,
        ItemKind::SshKey => VIOLET,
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
