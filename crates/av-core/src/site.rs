//! Website host helpers used for visual site icons.
//!
//! These functions only extract and validate public website hostnames. They
//! never perform network I/O and are intentionally limited to public domains
//! (IP literals, localhost and internal names are rejected).

use url::{Host, Url};

/// Validates and normalizes a public domain, preserving any `www.` prefix.
///
/// IP literals, single-label hosts and local/internal names return `None`.
pub fn normalize_public_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('.');
    if trimmed.is_empty() || trimmed.len() > 253 || trimmed.contains(['/', '@', ':', '?', '#', ' '])
    {
        return None;
    }

    let parsed = Url::parse(&format!("https://{trimmed}")).ok()?;
    let Host::Domain(domain) = parsed.host()? else {
        return None;
    };
    if parsed.port().is_some() {
        return None;
    }

    let mut host = domain.to_ascii_lowercase();
    while host.ends_with('.') {
        host.pop();
    }
    if host.is_empty()
        || host.len() > 253
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".home.arpa")
    {
        return None;
    }

    if !host.contains('.')
        || host
            .split('.')
            .any(|label| label.is_empty() || label.starts_with('-') || label.ends_with('-'))
    {
        return None;
    }
    Some(host)
}

/// Normalizes a bare or full website host into a lowercase public domain.
///
/// Leading `www.` is removed so `www.example.com` and `example.com` share the
/// same icon cache entry. IP literals, single-label hosts and local/internal
/// names return `None`.
pub fn normalize_site_host(raw: &str) -> Option<String> {
    let host = normalize_public_host(raw)?;
    Some(
        host.strip_prefix("www.")
            .filter(|rest| rest.contains('.'))
            .unwrap_or(&host)
            .to_string(),
    )
}

/// Extracts a normalized public website host from a user-supplied URL.
///
/// URLs without a scheme are treated as `https://`. Only `http` and `https`
/// URLs are accepted; the path, query and fragment are ignored for icon lookup.
pub fn host_from_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let url = Url::parse(&candidate).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let Host::Domain(domain) = url.host()? else {
        return None;
    };
    normalize_site_host(domain)
}

/// Returns the first valid public host from a login's URL list.
pub fn host_from_urls(urls: &[String]) -> Option<String> {
    urls.iter().find_map(|url| host_from_url(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_and_normalizes_website_hosts() {
        assert_eq!(
            host_from_url("https://www.NordVPN.com/es/?ref=1#top"),
            Some("nordvpn.com".to_string())
        );
        assert_eq!(
            host_from_url("gemini.google.com/app"),
            Some("gemini.google.com".to_string())
        );
        assert_eq!(
            host_from_url("http://github.com/login"),
            Some("github.com".to_string())
        );
        assert_eq!(
            host_from_url("www.example.test."),
            Some("example.test".to_string())
        );
    }

    #[test]
    fn rejects_non_public_or_unsupported_urls() {
        assert_eq!(host_from_url(""), None);
        assert_eq!(host_from_url("ftp://example.test"), None);
        assert_eq!(host_from_url("javascript:alert(1)"), None);
        assert_eq!(host_from_url("http://localhost:8080"), None);
        assert_eq!(host_from_url("http://127.0.0.1"), None);
        assert_eq!(host_from_url("http://[::1]"), None);
        assert_eq!(host_from_url("https://intranet.local"), None);
        assert_eq!(host_from_url("https://mail.internal"), None);
        assert_eq!(host_from_url("not a url"), None);
    }

    #[test]
    fn picks_first_valid_url() {
        let urls = vec![
            "not a url".to_string(),
            "https://www.nordvpn.com/login".to_string(),
            "https://example.test".to_string(),
        ];
        assert_eq!(host_from_urls(&urls), Some("nordvpn.com".to_string()));
        assert_eq!(host_from_urls(&[]), None);
    }
}
