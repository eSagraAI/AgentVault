//! Automatic website icons for vault logins.
//!
//! Icons are fetched directly from the saved login's own HTTPS origin and
//! cached locally as normalized 64×64 PNG files keyed by SHA-256(host). No
//! third-party favicon service, cookies, authentication headers or redirects
//! are used. Private, loopback and link-local destinations are rejected before
//! any request is made.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet, VecDeque},
    fs,
    io::{Cursor, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use av_core::{normalize_public_host, normalize_site_host};
use gpui::{Context, Image, ImageFormat};
use image::{DynamicImage, ImageEncoder as _, imageops::FilterType};
use sha2::{Digest, Sha256};
use url::Url;

use crate::app::AppView;

/// Normalized icon edge in pixels.
pub(crate) const ICON_SIZE: u32 = 64;
/// Maximum response body accepted while fetching an icon.
pub(crate) const MAX_ICON_BYTES: usize = 512 * 1024;
/// Maximum HTML prefix inspected when discovering `<link rel="icon">`.
const MAX_HTML_BYTES: usize = 256 * 1024;
/// Fallback paths tried when the homepage does not declare an icon.
const FALLBACK_ICON_PATHS: [&str; 2] =
    ["/apple-touch-icon.png", "/apple-touch-icon-precomposed.png"];
const MAX_SOURCE_EDGE: u32 = 4096;
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Per-session icon state owned by `AppView`.
#[derive(Default)]
pub(crate) struct SiteIconState {
    pub(crate) images: HashMap<String, Arc<Image>>,
    pub(crate) queue: VecDeque<String>,
    pub(crate) queued: HashSet<String>,
    pub(crate) active: usize,
    pub(crate) failed: HashSet<String>,
    pub(crate) generation: u64,
}

/// Resolves the icon cache directory next to the vault file.
pub(crate) fn cache_dir_for_vault(vault_path: &Path) -> PathBuf {
    match vault_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join("icons"),
        _ => PathBuf::from("icons"),
    }
}

/// Returns the SHA-256 cache key for a normalized host.
pub(crate) fn cache_key(host: &str) -> String {
    let digest = Sha256::digest(host.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn cache_path(cache_dir: &Path, host: &str) -> PathBuf {
    cache_dir.join(format!("{}.png", cache_key(host)))
}

/// Loads a cached PNG icon if it exists and looks like a PNG.
pub(crate) fn load_cached(cache_dir: &Path, host: &str) -> Option<Arc<Image>> {
    let bytes = fs::read(cache_path(cache_dir, host)).ok()?;
    if bytes.len() < PNG_MAGIC.len() || !bytes.starts_with(PNG_MAGIC) {
        let _ = fs::remove_file(cache_path(cache_dir, host));
        return None;
    }
    Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
}

/// Loads an icon from disk cache, or fetches it directly from the site when
/// `allow_fetch` is true and writes the normalized PNG to cache.
pub(crate) fn load_or_fetch(cache_dir: &Path, host: &str, allow_fetch: bool) -> Option<Arc<Image>> {
    let host = normalize_site_host(host)?;
    if let Some(image) = load_cached(cache_dir, &host) {
        return Some(image);
    }
    if !allow_fetch {
        return None;
    }
    let png = fetch_remote_icon(&host)?;
    let _ = write_cache(cache_dir, &host, &png);
    Some(Arc::new(Image::from_bytes(ImageFormat::Png, png)))
}

fn write_cache(cache_dir: &Path, host: &str, png: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(cache_dir)?;
    let path = cache_path(cache_dir, host);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("icon.png");
    let temp = cache_dir.join(format!(".{file_name}.{}.tmp", uuid::Uuid::new_v4()));
    let mut file = fs::File::create(&temp)?;
    file.write_all(png)?;
    file.sync_all()?;
    drop(file);
    match fs::rename(&temp, &path) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(&temp);
            Err(err)
        }
    }
}

/// Removes cached icon files from the app-owned cache directory.
pub(crate) fn clear_cache(cache_dir: &Path) {
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_icon = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext == "png" || ext == "tmp");
        if is_icon {
            let _ = fs::remove_file(path);
        }
    }
}

fn addresses_are_public(addrs: &[SocketAddr]) -> bool {
    !addrs.is_empty() && addrs.iter().all(|addr| is_public_ip(addr.ip()))
}

fn resolve_public_host(host: &str) -> Option<String> {
    let host = normalize_public_host(host)?;
    let addrs: Vec<_> = (host.as_str(), 443u16).to_socket_addrs().ok()?.collect();
    addresses_are_public(&addrs).then_some(host)
}

fn remote_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout(Duration::from_secs(4))
        .redirects(0)
        .build()
}

fn site_user_agent() -> String {
    format!("AgentVault/{} (site icon)", env!("CARGO_PKG_VERSION"))
}

fn fetch_remote_icon(host: &str) -> Option<Vec<u8>> {
    let host = resolve_public_host(host)?;
    let agent = remote_agent();
    let mut origins = vec![host.clone()];
    // Apex domains frequently redirect to `www.`; redirects are disabled for
    // safety, so try the canonical `www.` origin explicitly as a fallback.
    if host.split('.').count() == 2 {
        let www_host = format!("www.{host}");
        if resolve_public_host(&www_host).is_some() {
            origins.push(www_host);
        }
    }
    origins
        .iter()
        .find_map(|origin| fetch_from_origin(&agent, origin))
}

fn fetch_from_origin(agent: &ureq::Agent, host: &str) -> Option<Vec<u8>> {
    let referer = format!("https://{host}/");
    let favicon_url = format!("https://{host}/favicon.ico");
    if let Some(png) = fetch_and_normalize_icon(agent, &favicon_url, Some(&referer)) {
        return Some(png);
    }

    let page_url = format!("https://{host}/");
    if let Some(html) = fetch_html(agent, &page_url)
        && let Ok(base) = Url::parse(&page_url)
    {
        for icon_url in parse_icon_links(&html, &base) {
            if let Some(png) = fetch_and_normalize_icon(agent, &icon_url, Some(&referer)) {
                return Some(png);
            }
        }
    }

    for path in FALLBACK_ICON_PATHS {
        let url = format!("https://{host}{path}");
        if let Some(png) = fetch_and_normalize_icon(agent, &url, Some(&referer)) {
            return Some(png);
        }
    }
    None
}

fn fetch_html(agent: &ureq::Agent, url: &str) -> Option<String> {
    let response = agent
        .get(url)
        .set("User-Agent", &site_user_agent())
        .set("Accept", "text/html,application/xhtml+xml")
        .call()
        .ok()?;
    if response.status() != 200 {
        return None;
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take((MAX_HTML_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.is_empty() {
        return None;
    }
    bytes.truncate(MAX_HTML_BYTES);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn fetch_and_normalize_icon(
    agent: &ureq::Agent,
    url: &str,
    referer: Option<&str>,
) -> Option<Vec<u8>> {
    let parsed = Url::parse(url).ok()?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some_and(|port| port != 443)
    {
        return None;
    }
    let host = resolve_public_host(parsed.host_str()?)?;
    if host != parsed.host_str()?.to_ascii_lowercase() {
        return None;
    }
    let mut request = agent.get(url).set("User-Agent", &site_user_agent()).set(
        "Accept",
        "image/avif,image/webp,image/png,image/*;q=0.8,*/*;q=0.5",
    );
    if let Some(referer) = referer {
        request = request.set("Referer", referer);
    }
    let response = request.call().ok()?;
    if response.status() != 200 {
        return None;
    }
    if response
        .header("Content-Length")
        .and_then(|value| value.parse::<usize>().ok())
        .is_some_and(|length| length > MAX_ICON_BYTES)
    {
        return None;
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take((MAX_ICON_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }
    normalize_icon_bytes(&bytes)
}

fn parse_icon_links(html: &str, base: &Url) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found: Vec<(u8, String)> = Vec::new();
    let mut cursor = 0usize;
    while let Some(offset) = lower[cursor..].find("<link") {
        let start = cursor + offset;
        let after_name = start + 5;
        let is_tag_boundary = lower
            .as_bytes()
            .get(after_name)
            .is_none_or(|byte| byte.is_ascii_whitespace() || *byte == b'/' || *byte == b'>');
        let end = lower[start..]
            .find('>')
            .map(|index| start + index)
            .unwrap_or(lower.len());
        cursor = end.saturating_add(1);
        if !is_tag_boundary {
            continue;
        }
        let attributes = parse_attributes(&html[after_name..end]);
        let rel = attributes
            .iter()
            .find(|(name, _)| name == "rel")
            .map(|(_, value)| value.to_ascii_lowercase())
            .unwrap_or_default();
        let href = attributes
            .iter()
            .find(|(name, _)| name == "href")
            .map(|(_, value)| value.replace("&amp;", "&"))
            .unwrap_or_default();
        if href.trim().is_empty() {
            continue;
        }
        let rel_tokens: Vec<&str> = rel.split_whitespace().collect();
        let is_icon = rel_tokens
            .iter()
            .any(|token| *token == "icon" || token.starts_with("apple-touch-icon"));
        if !is_icon {
            continue;
        }
        let Ok(url) = base.join(href.trim()) else {
            continue;
        };
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some_and(|port| port != 443)
            || url.host_str().and_then(normalize_public_host).is_none()
        {
            continue;
        }
        let score = if rel_tokens
            .iter()
            .any(|token| token.starts_with("apple-touch-icon"))
        {
            2
        } else {
            1
        };
        found.push((score, url.to_string()));
    }
    found.sort_by_key(|(score, _)| Reverse(*score));
    let mut seen = HashSet::new();
    let mut urls = Vec::new();
    for (_, url) in found {
        if urls.len() >= 4 {
            break;
        }
        if seen.insert(url.clone()) {
            urls.push(url);
        }
    }
    urls
}

fn parse_attributes(tag: &str) -> Vec<(String, String)> {
    let bytes = tag.as_bytes();
    let mut attributes = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        while index < bytes.len() && (bytes[index].is_ascii_whitespace() || bytes[index] == b'/') {
            index += 1;
        }
        let name_start = index;
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && bytes[index] != b'='
            && bytes[index] != b'/'
            && bytes[index] != b'>'
        {
            index += 1;
        }
        if index == name_start {
            index += 1;
            continue;
        }
        let name = tag[name_start..index].to_ascii_lowercase();
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let mut value = String::new();
        if index < bytes.len() && bytes[index] == b'=' {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            if index < bytes.len() && (bytes[index] == b'"' || bytes[index] == b'\'') {
                let quote = bytes[index];
                index += 1;
                let value_start = index;
                while index < bytes.len() && bytes[index] != quote {
                    index += 1;
                }
                value = tag[value_start..index].to_string();
                if index < bytes.len() {
                    index += 1;
                }
            } else {
                let value_start = index;
                while index < bytes.len()
                    && !bytes[index].is_ascii_whitespace()
                    && bytes[index] != b'>'
                {
                    index += 1;
                }
                value = tag[value_start..index].to_string();
            }
        }
        attributes.push((name, value));
    }
    attributes
}

fn normalize_icon_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let (width, height) = reader.into_dimensions().ok()?;
    if width == 0 || height == 0 || width > MAX_SOURCE_EDGE || height > MAX_SOURCE_EDGE {
        return None;
    }
    let decoded = image::load_from_memory(bytes).ok()?;
    let resized: DynamicImage = decoded.resize_to_fill(ICON_SIZE, ICON_SIZE, FilterType::Lanczos3);
    let rgba = resized.to_rgba8();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(
            rgba.as_raw(),
            ICON_SIZE,
            ICON_SIZE,
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(png)
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_ipv4(ip),
        IpAddr::V6(ip) => is_public_ipv6(ip),
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    if ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || octets[0] >= 240
    {
        return false;
    }
    // Shared address space (CGNAT), benchmark, IETF protocol and TEST-NET ranges.
    !(octets[0] == 100 && (64..=127).contains(&octets[1])
        || octets[0] == 192 && octets[1] == 0 && octets[2] == 0
        || octets[0] == 192 && octets[1] == 0 && octets[2] == 2
        || octets[0] == 198 && (18..=19).contains(&octets[1])
        || octets[0] == 198 && octets[1] == 51 && octets[2] == 100
        || octets[0] == 203 && octets[1] == 0 && octets[2] == 113)
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_public_ipv4(mapped);
    }
    let segments = ip.segments();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || (segments[0] & 0xfe00) == 0xfc00
        || (segments[0] & 0xffc0) == 0xfe80
        || (segments[0] & 0xffc0) == 0xfec0
        || (segments[0] == 0x2001 && segments[1] == 0x0db8))
}

impl AppView {
    /// Returns an already loaded icon for a normalized site host.
    pub(crate) fn site_icon_for(&self, site: Option<&str>) -> Option<Arc<Image>> {
        site.and_then(|host| self.site_icons.images.get(host).cloned())
    }

    /// Queues icon cache loads/fetches for every visible item in the session.
    pub(crate) fn queue_site_icons(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let mut hosts = Vec::new();
        for summary in session.list_summaries() {
            if let Some(site) = summary.site {
                hosts.push(site);
            }
        }
        for entry in session.trash() {
            if let Some(site) = entry.item.to_summary().site {
                hosts.push(site);
            }
        }
        let mut seen = HashSet::new();
        for host in hosts {
            if !seen.insert(host.clone()) {
                continue;
            }
            if self.site_icons.images.contains_key(&host)
                || self.site_icons.queued.contains(&host)
                || self.site_icons.failed.contains(&host)
            {
                continue;
            }
            self.site_icons.queued.insert(host.clone());
            self.site_icons.queue.push_back(host);
        }
        self.pump_site_icons(cx);
    }

    fn pump_site_icons(&mut self, cx: &mut Context<Self>) {
        const MAX_CONCURRENT_ICONS: usize = 3;
        while self.site_icons.active < MAX_CONCURRENT_ICONS {
            let Some(host) = self.site_icons.queue.pop_front() else {
                break;
            };
            self.site_icons.active += 1;
            let cache_dir = cache_dir_for_vault(&self.vault_path);
            let allow_fetch = self.preferences.fetch_site_icons;
            let generation = self.site_icons.generation;
            let task_host = host.clone();
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { load_or_fetch(&cache_dir, &task_host, allow_fetch) })
                    .await;
                this.update(cx, |app, cx| {
                    app.site_icons.active = app.site_icons.active.saturating_sub(1);
                    if app.site_icons.generation == generation {
                        app.site_icons.queued.remove(&host);
                        match result {
                            Some(image) => {
                                app.site_icons.images.insert(host, image);
                            }
                            None => {
                                app.site_icons.failed.insert(host);
                            }
                        }
                    }
                    app.pump_site_icons(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    /// Enables/disables direct icon fetching; turning it on retries missing
    /// hosts, turning it off cancels pending downloads without hiding loaded
    /// cached icons.
    pub(crate) fn set_fetch_site_icons_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.preferences.fetch_site_icons = enabled;
        self.persist_preferences(cx);
        self.site_icons.generation = self.site_icons.generation.wrapping_add(1);
        self.site_icons.queue.clear();
        self.site_icons.queued.clear();
        self.site_icons.failed.clear();
        if enabled {
            self.queue_site_icons(cx);
        }
        cx.notify();
    }

    /// Clears the icon cache and reloads/fetches icons for the current vault.
    pub(crate) fn refresh_site_icons(&mut self, cx: &mut Context<Self>) {
        let cache_dir = cache_dir_for_vault(&self.vault_path);
        clear_cache(&cache_dir);
        self.site_icons.generation = self.site_icons.generation.wrapping_add(1);
        self.site_icons.images.clear();
        self.site_icons.queue.clear();
        self.site_icons.queued.clear();
        self.site_icons.failed.clear();
        if self.preferences.fetch_site_icons {
            self.queue_site_icons(cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample_png(width: u32, height: u32) -> Vec<u8> {
        let image = DynamicImage::new_rgba8(width, height);
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                image.as_bytes(),
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        bytes
    }

    #[test]
    fn cache_key_hides_host_and_cache_roundtrips() {
        let dir = tempdir().unwrap();
        let cache_dir = dir.path().join("icons");
        let host = "nordvpn.com";
        let key = cache_key(host);
        assert_eq!(key.len(), 64);
        assert!(!key.contains(host));

        let png = sample_png(32, 32);
        write_cache(&cache_dir, host, &png).unwrap();
        assert!(cache_dir.join(format!("{key}.png")).exists());
        let loaded = load_or_fetch(&cache_dir, host, false).expect("cached icon loads");
        assert_eq!(loaded.format, ImageFormat::Png);

        clear_cache(&cache_dir);
        assert!(load_or_fetch(&cache_dir, host, false).is_none());
    }

    #[test]
    fn normalizes_icons_to_square_png_and_rejects_garbage() {
        let normalized = normalize_icon_bytes(&sample_png(128, 64)).unwrap();
        assert!(normalized.starts_with(PNG_MAGIC));
        let decoded = image::load_from_memory(&normalized).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (ICON_SIZE, ICON_SIZE));

        assert!(normalize_icon_bytes(b"<svg></svg>").is_none());
        assert!(normalize_icon_bytes(b"not an image").is_none());
    }

    #[test]
    fn rejects_non_public_destinations() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.10",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(
                !is_public_ip(ip.parse().unwrap()),
                "{ip} should be rejected"
            );
        }
        for ip in ["1.1.1.1", "8.8.8.8", "2606:4700:4700::1111"] {
            assert!(is_public_ip(ip.parse().unwrap()), "{ip} should be public");
        }
        assert!(!addresses_are_public(&[]));
        assert!(!addresses_are_public(&[
            "127.0.0.1:443".parse().unwrap(),
            "1.1.1.1:443".parse().unwrap(),
        ]));
        assert!(addresses_are_public(&["1.1.1.1:443".parse().unwrap()]));
        assert!(resolve_public_host("localhost").is_none());
        assert!(resolve_public_host("127.0.0.1").is_none());
    }

    #[test]
    fn parses_icon_links_and_rejects_unsafe_urls() {
        let base = Url::parse("https://gemini.google.com/").unwrap();
        let html = r#"
            <link rel="icon" href="https://www.gstatic.com/icon.png">
            <link rel="apple-touch-icon" href="/touch.png">
            <link rel="icon" href="http://insecure.test/icon.png">
            <link rel="icon" href="https://127.0.0.1/icon.png">
            <link rel="stylesheet" href="/style.css">
            <link rel="shortcut icon" href="/short.ico?a=1&amp;b=2">
        "#;
        let urls = parse_icon_links(html, &base);
        assert_eq!(
            urls,
            vec![
                "https://gemini.google.com/touch.png".to_string(),
                "https://www.gstatic.com/icon.png".to_string(),
                "https://gemini.google.com/short.ico?a=1&b=2".to_string(),
            ]
        );
    }
}
