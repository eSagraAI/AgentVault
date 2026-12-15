//! Smart autofill matching and optional global hotkey support.
//!
//! Candidate scoring is metadata-only (window title, process name and saved
//! login URLs/titles); secret values are read only at insertion time after the
//! user triggers autofill or picks a candidate.

use std::collections::BTreeSet;

use av_core::{ItemData, VaultSession};
use uuid::Uuid;

use crate::typing::WindowTarget;

/// Minimum score required for hands-free autofill from the global shortcut.
pub(crate) const AUTO_FILL_THRESHOLD: i32 = 70;

/// A login that can be filled into the captured target window.
#[derive(Debug, Clone)]
pub(crate) struct AutofillCandidate {
    pub(crate) id: Uuid,
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) score: i32,
    pub(crate) favorite: bool,
}

/// Ranks login items for a captured external window.
pub(crate) fn rank_candidates(
    session: &VaultSession,
    target: &WindowTarget,
) -> Vec<AutofillCandidate> {
    let page_title = clean_window_title(&target.title);
    let window_lower = format!(
        "{} {}",
        page_title.to_lowercase(),
        target.app_name.to_lowercase()
    );
    let window_tokens = tokenize(&page_title);
    let browser = is_browser_app(&target.app_name) || is_browser_title(&target.title);
    let app_stem = normalize_app_name(&target.app_name);

    let mut candidates = Vec::new();
    for item in session.items() {
        let ItemData::Login(login) = &item.data else {
            continue;
        };
        let mut score = 0;
        let title_lower = item.title.trim().to_lowercase();
        let title_tokens = tokenize(&item.title);
        if title_lower.chars().count() >= 3 && window_lower.contains(&title_lower) {
            score += 100;
        } else if !title_tokens.is_empty() {
            let matched = title_tokens
                .iter()
                .filter(|token| window_tokens.contains(*token))
                .count();
            if matched == title_tokens.len() {
                score += 90;
            } else if matched > 0 {
                score += 25 * matched as i32;
            }
        }

        let mut url_score = 0;
        for url in &login.urls {
            let (host, labels) = host_and_labels(url);
            if !host.is_empty() && window_lower.contains(&host) {
                url_score = url_score.max(120);
                continue;
            }
            for label in labels {
                if window_lower.contains(&label) {
                    url_score = url_score.max(55);
                }
            }
        }
        score += url_score;

        if !browser && app_stem.chars().count() >= 3 {
            let app_matches_item = title_lower == app_stem
                || title_tokens.contains(&app_stem)
                || login
                    .urls
                    .iter()
                    .any(|url| host_and_labels(url).1.contains(&app_stem));
            if app_matches_item {
                score += 85;
            }
        }

        let subtitle = if !login.username.trim().is_empty() {
            login.username.trim().to_string()
        } else {
            login.urls.first().cloned().unwrap_or_default()
        };
        candidates.push(AutofillCandidate {
            id: item.id,
            title: item.title.clone(),
            subtitle,
            score,
            favorite: item.favorite,
        });
    }

    candidates.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.favorite.cmp(&a.favorite))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    candidates.truncate(24);
    candidates
}

/// Returns the single confident match, if any, for hands-free autofill.
pub(crate) fn confident_match(candidates: &[AutofillCandidate]) -> Option<Uuid> {
    let first = candidates.first()?;
    if first.score < AUTO_FILL_THRESHOLD {
        return None;
    }
    if candidates
        .get(1)
        .is_some_and(|second| second.score + 15 >= first.score)
    {
        return None;
    }
    Some(first.id)
}

fn clean_window_title(title: &str) -> String {
    let lower = title.trim().to_lowercase();
    for separator in [" - ", " — ", " | "] {
        if let Some((head, tail)) = lower.rsplit_once(separator)
            && is_browser_title(tail)
        {
            return head.trim().to_string();
        }
    }
    lower
}

fn is_browser_title(title: &str) -> bool {
    let lower = title.to_lowercase();
    [
        "google chrome",
        "chromium",
        "microsoft edge",
        "mozilla firefox",
        "firefox",
        "brave",
        "opera",
        "vivaldi",
        "safari",
    ]
    .iter()
    .any(|browser| lower.contains(browser))
}

fn is_browser_app(app_name: &str) -> bool {
    let stem = normalize_app_name(app_name);
    [
        "chrome", "chromium", "msedge", "edge", "firefox", "brave", "opera", "vivaldi", "safari",
    ]
    .contains(&stem.as_str())
}

fn normalize_app_name(app_name: &str) -> String {
    let lower = app_name.trim().to_lowercase();
    lower
        .strip_suffix(".exe")
        .unwrap_or(&lower)
        .trim()
        .to_string()
}

fn tokenize(text: &str) -> BTreeSet<String> {
    const STOP_WORDS: &[&str] = &[
        "the",
        "and",
        "for",
        "with",
        "your",
        "you",
        "sign",
        "login",
        "log",
        "in",
        "account",
        "accounts",
        "page",
        "home",
        "app",
        "application",
        "window",
        "new",
        "tab",
        "profile",
        "dashboard",
        "portal",
        "google",
        "chrome",
        "chromium",
        "microsoft",
        "edge",
        "mozilla",
        "firefox",
        "brave",
        "opera",
        "vivaldi",
        "safari",
    ];
    text.split(|ch: char| !ch.is_alphanumeric())
        .map(|token| token.to_lowercase())
        .filter(|token| token.chars().count() >= 2 && !STOP_WORDS.contains(&token.as_str()))
        .collect()
}

fn host_and_labels(raw: &str) -> (String, Vec<String>) {
    const GENERIC: &[&str] = &[
        "www", "com", "net", "org", "io", "co", "app", "login", "signin", "accounts", "account",
        "auth", "secure", "web", "site", "page", "index",
    ];
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (String::new(), Vec::new());
    }
    let parsed = url::Url::parse(trimmed)
        .or_else(|_| url::Url::parse(&format!("https://{trimmed}")))
        .ok();
    let host = parsed
        .and_then(|url| url.host_str().map(str::to_string))
        .unwrap_or_else(|| trimmed.split('/').next().unwrap_or_default().to_lowercase());
    let host = host.trim_start_matches("www.").to_string();
    let labels = host
        .split('.')
        .filter(|label| label.chars().count() >= 3 && !GENERIC.contains(label))
        .map(str::to_string)
        .collect();
    (host, labels)
}

pub(crate) fn start_global_hotkey() {
    hotkey::start();
}

pub(crate) fn poll_global_hotkey() -> bool {
    hotkey::poll()
}

#[cfg(target_os = "windows")]
mod hotkey {
    use std::sync::{
        Once,
        atomic::{AtomicBool, Ordering},
    };

    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{
            MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_L,
        },
        WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
    };

    const HOTKEY_ID: i32 = 0x4156;
    static START: Once = Once::new();
    static PRESSED: AtomicBool = AtomicBool::new(false);

    pub(super) fn start() {
        START.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("agentvault-autofill-hotkey".to_string())
                .spawn(|| {
                    // SAFETY: this thread owns its message queue and only uses
                    // the registered hotkey id until shutdown.
                    unsafe {
                        let registered = RegisterHotKey(
                            std::ptr::null_mut(),
                            HOTKEY_ID,
                            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                            u32::from(VK_L),
                        );
                        if registered == 0 {
                            return;
                        }
                        let mut msg: MSG = std::mem::zeroed();
                        loop {
                            let result = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
                            if result <= 0 {
                                break;
                            }
                            if msg.message == WM_HOTKEY && msg.wParam == HOTKEY_ID as usize {
                                PRESSED.store(true, Ordering::SeqCst);
                            }
                        }
                        UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
                    }
                });
        });
    }

    pub(super) fn poll() -> bool {
        PRESSED.swap(false, Ordering::SeqCst)
    }
}

#[cfg(not(target_os = "windows"))]
mod hotkey {
    pub(super) fn start() {}
    pub(super) fn poll() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use av_core::{ItemDraft, LoginData, SecretString, VaultSession};
    use tempfile::tempdir;

    fn target(title: &str, app_name: &str) -> WindowTarget {
        WindowTarget {
            hwnd: 1,
            title: title.to_string(),
            native_id: String::new(),
            process_id: 1,
            app_name: app_name.to_string(),
        }
    }

    #[test]
    fn ranks_browser_login_without_matching_browser_vendor() {
        let dir = tempdir().unwrap();
        let mut session =
            VaultSession::create(dir.path().join("v.avault"), "Test", "Master!2026").unwrap();
        let github = session
            .add_item(ItemDraft::new(
                "GitHub",
                ItemData::Login(LoginData::new(
                    "octocat",
                    SecretString::from("secret"),
                    vec!["https://github.com/login".to_string()],
                )),
            ))
            .unwrap();
        session
            .add_item(ItemDraft::new(
                "Google",
                ItemData::Login(LoginData::new(
                    "me@example.com",
                    SecretString::from("secret"),
                    vec!["https://accounts.google.com".to_string()],
                )),
            ))
            .unwrap();

        let ranked = rank_candidates(
            &session,
            &target("Sign in to GitHub - Google Chrome", "chrome.exe"),
        );
        assert_eq!(ranked[0].id, github);
        assert!(ranked[0].score >= AUTO_FILL_THRESHOLD);
        assert_eq!(confident_match(&ranked), Some(github));
    }

    #[test]
    fn matches_desktop_app_name() {
        let dir = tempdir().unwrap();
        let mut session =
            VaultSession::create(dir.path().join("v.avault"), "Test", "Master!2026").unwrap();
        let slack = session
            .add_item(ItemDraft::new(
                "Work Slack",
                ItemData::Login(LoginData::new(
                    "team@example.com",
                    SecretString::from("secret"),
                    vec![],
                )),
            ))
            .unwrap();
        let ranked = rank_candidates(&session, &target("general - work", "slack.exe"));
        assert_eq!(ranked[0].id, slack);
        assert!(ranked[0].score >= AUTO_FILL_THRESHOLD);
    }

    #[test]
    fn ambiguous_matches_require_user_choice() {
        let dir = tempdir().unwrap();
        let mut session =
            VaultSession::create(dir.path().join("v.avault"), "Test", "Master!2026").unwrap();
        for user in ["one@example.com", "two@example.com"] {
            session
                .add_item(ItemDraft::new(
                    "Example",
                    ItemData::Login(LoginData::new(
                        user,
                        SecretString::from("secret"),
                        vec!["https://example.com".to_string()],
                    )),
                ))
                .unwrap();
        }
        let ranked = rank_candidates(&session, &target("Sign in - Example", "chrome.exe"));
        assert_eq!(confident_match(&ranked), None);
    }
}
