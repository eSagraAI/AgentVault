//! Minimal bundled localization for the desktop shell.
//!
//! The active locale is detected from the operating system on startup
//! (`sys-locale`) and can be overridden with `AGENTVAULT_LANG=es|en` or from
//! Settings. Every user-facing string passes through [`t`] or [`t_fmt!`].
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Locale {
    Es,
    En,
}

impl Locale {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Locale::Es => "es",
            Locale::En => "en",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Locale::Es => "Español",
            Locale::En => "English",
        }
    }
}

static LOCALE: AtomicU8 = AtomicU8::new(1);

fn from_tag(tag: &str) -> Option<Locale> {
    let tag = tag.trim().to_ascii_lowercase();
    if tag.starts_with("es") {
        Some(Locale::Es)
    } else if tag.starts_with("en") {
        Some(Locale::En)
    } else {
        None
    }
}

pub(crate) fn init() {
    set_locale(resolve_language(av_core::LanguagePreference::Auto));
}

/// Resolves the effective UI locale: explicit env override, then the user's
/// preference, then the operating system locale, falling back to English.
pub(crate) fn resolve_language(preference: av_core::LanguagePreference) -> Locale {
    if let Some(locale) = std::env::var("AGENTVAULT_LANG")
        .ok()
        .as_deref()
        .and_then(from_tag)
    {
        return locale;
    }
    match preference {
        av_core::LanguagePreference::Es => Locale::Es,
        av_core::LanguagePreference::En => Locale::En,
        av_core::LanguagePreference::Auto => sys_locale::get_locale()
            .as_deref()
            .and_then(from_tag)
            .unwrap_or(Locale::En),
    }
}

/// Applies a persisted language preference and returns the resolved locale.
pub(crate) fn apply_language(preference: av_core::LanguagePreference) -> Locale {
    let locale = resolve_language(preference);
    set_locale(locale);
    locale
}

pub(crate) fn locale() -> Locale {
    match LOCALE.load(Ordering::Relaxed) {
        0 => Locale::Es,
        _ => Locale::En,
    }
}

pub(crate) fn set_locale(locale: Locale) {
    LOCALE.store(
        match locale {
            Locale::Es => 0,
            Locale::En => 1,
        },
        Ordering::Relaxed,
    );
}

pub(crate) fn t(es: &'static str, en: &'static str) -> &'static str {
    match locale() {
        Locale::Es => es,
        Locale::En => en,
    }
}

/// Formats a localized string with the same positional arguments for both
/// languages. Keep argument order identical in both templates.
#[macro_export]
macro_rules! t_fmt {
    ($es:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $crate::i18n::locale() {
            $crate::i18n::Locale::Es => format!($es $(, $arg)*),
            $crate::i18n::Locale::En => format!($en $(, $arg)*),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_map_to_supported_locales() {
        assert_eq!(from_tag("es-ES"), Some(Locale::Es));
        assert_eq!(from_tag("en_US"), Some(Locale::En));
        assert_eq!(from_tag("zh-CN"), None);
    }
}
