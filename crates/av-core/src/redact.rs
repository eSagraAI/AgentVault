//! Defense-in-depth secret redaction for text crossing trust boundaries.
//!
//! AgentVault already never returns stored secrets to agents: IPC DTOs are
//! redacted at construction and `use_secret` only inserts/copies. This module
//! adds a second layer so that if a secret (or a recognizable credential) ever
//! slips into metadata, an error message, an audit entry or CLI diagnostics,
//! every occurrence is replaced with [`REDACTED_SECRET`] before it is shown.
//!
//! The scrubber handles:
//! - common credential token formats (OpenAI, Stripe, GitHub, Slack, AWS,
//!   Google, JWT, Bearer/Basic headers);
//! - labelled values (`password=`, `"api_key": "..."`, `?token=...`);
//! - PEM private key blocks and credentials in URLs;
//! - percent-encoded, base64/base64url and hex representations of secrets;
//! - generic high-entropy tokens;
//! - explicit known secret values and their common encodings via [`Redactor`].

use std::collections::BTreeSet;

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
use zeroize::Zeroizing;

use crate::model::{Item, ItemData, Vault};

/// The exact marker replacing redacted secrets in outbound text.
pub const REDACTED_SECRET: &str = "[REDACTED:SECRET_TOKEN]";

/// Known values shorter than this are not registered automatically by
/// [`Redactor`], to avoid corrupting unrelated output with one-character
/// matches. Pattern-based redaction still handles recognizable tokens.
const MIN_KNOWN_SECRET_CHARS: usize = 4;

/// Labels whose following value is treated as a secret in text output.
const SENSITIVE_LABELS: &[&str] = &[
    "api_key",
    "api-key",
    "apikey",
    "x-api-key",
    "x_api_key",
    "access_key",
    "access-key",
    "secret_key",
    "secret-key",
    "secret_access_key",
    "secret-access-key",
    "client_secret",
    "client-secret",
    "private_key",
    "private-key",
    "passphrase",
    "password",
    "passwd",
    "pwd",
    "authorization",
    "authorisation",
    "proxy-authorization",
    "auth_token",
    "auth-token",
    "access_token",
    "access-token",
    "refresh_token",
    "refresh-token",
    "id_token",
    "id-token",
    "token",
    "secret",
    "cookie",
    "set-cookie",
    "credentials",
    "credential",
    "connection_string",
];

const TOKEN_PREFIXES: &[(&str, usize)] = &[
    ("sk_live_", 16),
    ("sk_test_", 16),
    ("rk_live_", 16),
    ("rk_test_", 16),
    ("pk_live_", 16),
    ("pk_test_", 16),
    ("sk-", 10),
    ("sk_", 10),
    ("rk_", 10),
    ("gsk_", 12),
    ("ghp_", 14),
    ("gho_", 14),
    ("ghu_", 14),
    ("ghs_", 14),
    ("ghr_", 14),
    ("github_pat_", 20),
    ("glpat-", 14),
    ("xoxb-", 14),
    ("xoxp-", 14),
    ("xoxa-", 14),
    ("xoxr-", 14),
    ("xoxs-", 14),
    ("hf_", 12),
    ("npm_", 12),
    ("pypi-", 12),
    ("dop_v1_", 16),
    ("shpat_", 14),
    ("shpca_", 14),
    ("SG.", 12),
    ("AKIA", 20),
    ("ASIA", 20),
    ("AIza", 35),
    ("ya29.", 12),
    ("eyJ", 30),
];

/// Redacts recognizable secrets from arbitrary text.
///
/// Already-redacted placeholders are left untouched, so the function is
/// idempotent and safe to call at multiple layers.
pub fn redact_text(input: &str) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut text = redact_plain(input);
    for _ in 0..2 {
        let spans = encoded_secret_spans(&text);
        if spans.is_empty() {
            break;
        }
        let next = redact_plain(&replace_spans(&text, &spans));
        if next == text {
            break;
        }
        text = next;
    }
    text
}

/// Redacts explicit known secret values, including common encodings, and then
/// applies pattern-based redaction.
#[derive(Default, Clone)]
pub struct Redactor {
    variants: Vec<Zeroizing<String>>,
}

impl Redactor {
    /// Creates an empty redactor (pattern-based redaction still runs).
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a known secret value and its common encoded forms.
    pub fn register_secret(&mut self, secret: &str) {
        if secret.chars().count() < MIN_KNOWN_SECRET_CHARS {
            return;
        }
        for variant in secret_variants(secret) {
            if variant.is_empty()
                || variant == REDACTED_SECRET
                || self
                    .variants
                    .iter()
                    .any(|existing| existing.as_str() == variant)
            {
                continue;
            }
            self.variants.push(Zeroizing::new(variant));
        }
        self.variants
            .sort_by_key(|value| std::cmp::Reverse(value.len()));
    }

    /// Registers every secret stored on one item.
    pub fn register_item(&mut self, item: &Item) {
        if let Some(notes) = &item.notes {
            self.register_secret(notes.expose());
        }
        match &item.data {
            ItemData::Login(login) => {
                self.register_secret(login.password.expose());
                if let Some(totp) = &login.totp_secret {
                    self.register_secret(totp.expose());
                }
            }
            ItemData::ApiKey(api_key) => self.register_secret(api_key.key.expose()),
            ItemData::SecureNote(note) => self.register_secret(note.body.expose()),
            ItemData::CreditCard(card) => {
                self.register_secret(card.number.expose());
                self.register_secret(card.cvv.expose());
            }
            ItemData::Identity(_) => {}
            ItemData::SshKey(key) => {
                self.register_secret(key.private_key.expose());
                if let Some(passphrase) = &key.passphrase {
                    self.register_secret(passphrase.expose());
                }
            }
        }
    }

    /// Builds a redactor from every secret in a decrypted vault.
    pub fn from_vault(vault: &Vault) -> Self {
        let mut redactor = Self::new();
        for item in &vault.items {
            redactor.register_item(item);
        }
        redactor
    }

    /// Replaces registered raw/encoded secret values and recognizable tokens.
    pub fn redact(&self, input: &str) -> String {
        if input.is_empty() {
            return String::new();
        }
        let mut output = String::with_capacity(input.len());
        // Never let a registered value rewrite the canonical placeholder itself.
        for (index, segment) in input.split(REDACTED_SECRET).enumerate() {
            if index > 0 {
                output.push_str(REDACTED_SECRET);
            }
            let mut current = segment.to_string();
            for variant in &self.variants {
                if current.contains(variant.as_str()) {
                    current = current.replace(variant.as_str(), REDACTED_SECRET);
                }
            }
            output.push_str(&current);
        }
        redact_text(&output)
    }
}

fn redact_plain(input: &str) -> String {
    let protected = placeholder_ranges(input);
    let mut spans = Vec::new();
    collect_pem_spans(input, &protected, &mut spans);
    collect_url_userinfo_spans(input, &protected, &mut spans);
    collect_contextual_spans(input, &protected, &mut spans);
    collect_scheme_token_spans(input, &protected, &mut spans);
    collect_prefixed_token_spans(input, &protected, &mut spans);
    collect_high_entropy_spans(input, &protected, &mut spans);
    replace_spans(input, &spans)
}

fn placeholder_ranges(input: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut offset = 0;
    while let Some(found) = input[offset..].find(REDACTED_SECRET) {
        let start = offset + found;
        let end = start + REDACTED_SECRET.len();
        ranges.push((start, end));
        offset = end;
    }
    ranges
}

fn overlaps_any(ranges: &[(usize, usize)], start: usize, end: usize) -> bool {
    ranges.iter().any(|&(from, to)| start < to && end > from)
}

fn push_span(
    input: &str,
    protected: &[(usize, usize)],
    spans: &mut Vec<(usize, usize)>,
    start: usize,
    end: usize,
) {
    if start >= end || end > input.len() {
        return;
    }
    if !input.is_char_boundary(start) || !input.is_char_boundary(end) {
        return;
    }
    if overlaps_any(protected, start, end) {
        return;
    }
    spans.push((start, end));
}

fn merge_spans(mut spans: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    spans.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in spans {
        if let Some((_, last_end)) = merged.last_mut()
            && start < *last_end
        {
            if end > *last_end {
                *last_end = end;
            }
            continue;
        }
        merged.push((start, end));
    }
    merged
}

fn replace_spans(input: &str, spans: &[(usize, usize)]) -> String {
    if spans.is_empty() {
        return input.to_string();
    }
    let merged = merge_spans(spans.to_vec());
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;
    for (start, end) in merged {
        if start < cursor || end <= start || end > input.len() {
            continue;
        }
        output.push_str(&input[cursor..start]);
        output.push_str(REDACTED_SECRET);
        cursor = end;
    }
    output.push_str(&input[cursor..]);
    output
}

fn find_ascii_ci(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from >= haystack.len() || needle.len() > haystack.len() - from {
        return None;
    }
    let limit = haystack.len() - needle.len();
    for start in from..=limit {
        if haystack[start..start + needle.len()]
            .iter()
            .zip(needle)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
        {
            return Some(start);
        }
    }
    None
}

fn find_ascii(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from >= haystack.len() || needle.len() > haystack.len() - from {
        return None;
    }
    let limit = haystack.len() - needle.len();
    for start in from..=limit {
        if &haystack[start..start + needle.len()] == needle {
            return Some(start);
        }
    }
    None
}

fn is_token_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'~' | b'+' | b'/' | b'=' | b'-')
}

fn is_word_boundary_before(bytes: &[u8], index: usize) -> bool {
    index == 0 || !bytes[index - 1].is_ascii_alphanumeric()
}

// ---------------------------------------------------------------------------
// PEM blocks
// ---------------------------------------------------------------------------

fn collect_pem_spans(input: &str, protected: &[(usize, usize)], spans: &mut Vec<(usize, usize)>) {
    let bytes = input.as_bytes();
    let mut offset = 0;
    while let Some(found) = find_ascii_ci(bytes, b"-----BEGIN ", offset) {
        let line_end = bytes[found..]
            .iter()
            .position(|&byte| byte == b'\n' || byte == b'\r')
            .map(|position| found + position)
            .unwrap_or(bytes.len());
        let header = &bytes[found..line_end];
        let is_private_key = find_ascii_ci(header, b"PRIVATE KEY", 0).is_some();
        if !is_private_key {
            offset = found + 1;
            continue;
        }
        let end = if let Some(end_marker) = find_ascii_ci(bytes, b"-----END ", line_end) {
            bytes[end_marker..]
                .iter()
                .position(|&byte| byte == b'\n' || byte == b'\r')
                .map(|position| end_marker + position)
                .unwrap_or(bytes.len())
        } else {
            bytes.len()
        };
        push_span(input, protected, spans, found, end);
        offset = end.max(found + 1);
    }
}

// ---------------------------------------------------------------------------
// URL userinfo (scheme://user:pass@host)
// ---------------------------------------------------------------------------

fn collect_url_userinfo_spans(
    input: &str,
    protected: &[(usize, usize)],
    spans: &mut Vec<(usize, usize)>,
) {
    let bytes = input.as_bytes();
    let mut offset = 0;
    while let Some(rel) = find_ascii(bytes, b"://", offset) {
        let authority_start = rel + 3;
        let mut authority_end = authority_start;
        while authority_end < bytes.len()
            && !matches!(
                bytes[authority_end],
                b'/' | b'?'
                    | b'#'
                    | b' '
                    | b'\t'
                    | b'\n'
                    | b'\r'
                    | b'"'
                    | b'\''
                    | b'<'
                    | b'>'
                    | b')'
                    | b']'
                    | b'}'
            )
        {
            authority_end += 1;
        }
        if let Some(at) = bytes[authority_start..authority_end]
            .iter()
            .rposition(|&byte| byte == b'@')
            && at > 0
        {
            push_span(
                input,
                protected,
                spans,
                authority_start,
                authority_start + at,
            );
        }
        offset = authority_end.max(rel + 1);
    }
}

// ---------------------------------------------------------------------------
// Contextual values: key=value, "key": "value", ?token=...
// ---------------------------------------------------------------------------

fn collect_contextual_spans(
    input: &str,
    protected: &[(usize, usize)],
    spans: &mut Vec<(usize, usize)>,
) {
    let bytes = input.as_bytes();
    for label in SENSITIVE_LABELS {
        let needle = label.as_bytes();
        let mut search = 0;
        while let Some(rel) = find_ascii_ci(bytes, needle, search) {
            let start = rel;
            search = start + needle.len().max(1);
            if start > 0 && bytes[start - 1].is_ascii_alphanumeric() {
                continue;
            }
            let after = start + needle.len();
            if after < bytes.len()
                && (bytes[after].is_ascii_alphanumeric()
                    || bytes[after] == b'_'
                    || bytes[after] == b'-')
            {
                continue;
            }
            let mut cursor = after;
            if cursor < bytes.len() && matches!(bytes[cursor], b'"' | b'\'') {
                cursor += 1;
            }
            while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
                cursor += 1;
            }
            if cursor >= bytes.len() || !matches!(bytes[cursor], b':' | b'=') {
                continue;
            }
            cursor += 1;
            while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
                cursor += 1;
            }
            if cursor >= bytes.len() {
                continue;
            }

            let quote = bytes[cursor];
            let (mut value_start, mut value_end) = if matches!(quote, b'"' | b'\'') {
                let mut end = cursor + 1;
                let mut escaped = false;
                while end < bytes.len() {
                    let byte = bytes[end];
                    if escaped {
                        escaped = false;
                        end += 1;
                        continue;
                    }
                    if byte == b'\\' {
                        escaped = true;
                        end += 1;
                        continue;
                    }
                    if byte == quote || byte == b'\n' || byte == b'\r' {
                        break;
                    }
                    end += 1;
                }
                (cursor + 1, end)
            } else if matches!(
                label,
                &"authorization"
                    | &"authorisation"
                    | &"proxy-authorization"
                    | &"cookie"
                    | &"set-cookie"
            ) {
                let mut end = cursor;
                while end < bytes.len() && !matches!(bytes[end], b'\n' | b'\r' | b',' | b';' | b'}')
                {
                    end += 1;
                }
                (cursor, end)
            } else {
                let mut end = cursor;
                while end < bytes.len() && !is_unquoted_value_delimiter(bytes[end]) {
                    end += 1;
                }
                (cursor, end)
            };

            while value_start < value_end && matches!(bytes[value_start], b' ' | b'\t') {
                value_start += 1;
            }
            while value_end > value_start
                && matches!(bytes[value_end - 1], b' ' | b'\t' | b',' | b';')
            {
                value_end -= 1;
            }
            if value_end <= value_start {
                continue;
            }
            let value = &input[value_start..value_end];
            if value.starts_with("[REDACTED") || matches!(value, "null" | "true" | "false") {
                continue;
            }
            push_span(input, protected, spans, value_start, value_end);
        }
    }
}

fn is_unquoted_value_delimiter(byte: u8) -> bool {
    byte.is_ascii_whitespace()
        || matches!(
            byte,
            b',' | b';' | b'&' | b'}' | b']' | b')' | b'"' | b'\'' | b'<' | b'>'
        )
}

// ---------------------------------------------------------------------------
// Standalone Bearer / Basic credentials
// ---------------------------------------------------------------------------

fn collect_scheme_token_spans(
    input: &str,
    protected: &[(usize, usize)],
    spans: &mut Vec<(usize, usize)>,
) {
    let bytes = input.as_bytes();
    for scheme in [b"bearer".as_slice(), b"basic".as_slice()] {
        let mut search = 0;
        while let Some(start) = find_ascii_ci(bytes, scheme, search) {
            search = start + scheme.len().max(1);
            if start > 0 && bytes[start - 1].is_ascii_alphanumeric() {
                continue;
            }
            let after = start + scheme.len();
            if after < bytes.len() && bytes[after].is_ascii_alphanumeric() {
                continue;
            }
            let mut cursor = after;
            while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
                cursor += 1;
            }
            let token_start = cursor;
            while cursor < bytes.len() && is_token_char(bytes[cursor]) {
                cursor += 1;
            }
            if cursor - token_start >= 6 {
                push_span(input, protected, spans, token_start, cursor);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Prefixed API tokens and JWTs
// ---------------------------------------------------------------------------

fn collect_prefixed_token_spans(
    input: &str,
    protected: &[(usize, usize)],
    spans: &mut Vec<(usize, usize)>,
) {
    let bytes = input.as_bytes();
    for &(prefix, min_len) in TOKEN_PREFIXES {
        let needle = prefix.as_bytes();
        let mut search = 0;
        while let Some(start) = find_ascii(bytes, needle, search) {
            search = start + needle.len().max(1);
            if !is_word_boundary_before(bytes, start) {
                continue;
            }
            let mut end = start + needle.len();
            while end < bytes.len() && is_token_char(bytes[end]) {
                end += 1;
            }
            let token = &input[start..end];
            if token.len() < min_len {
                continue;
            }
            if prefix == "eyJ" && token.bytes().filter(|&byte| byte == b'.').count() < 2 {
                continue;
            }
            if matches!(prefix, "AKIA" | "ASIA")
                && !token
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
            {
                continue;
            }
            push_span(input, protected, spans, start, end);
        }
    }
}

// ---------------------------------------------------------------------------
// Generic high-entropy tokens
// ---------------------------------------------------------------------------

fn collect_high_entropy_spans(
    input: &str,
    protected: &[(usize, usize)],
    spans: &mut Vec<(usize, usize)>,
) {
    let bytes = input.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !is_entropy_char(bytes[index]) {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && is_entropy_char(bytes[index]) {
            index += 1;
        }
        let end = index;
        if end - start >= 24 && looks_high_entropy(&bytes[start..end]) {
            push_span(input, protected, spans, start, end);
        }
    }
}

fn is_entropy_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'_' | b'-')
}

fn looks_like_uuid(token: &[u8]) -> bool {
    token.len() == 36
        && token.iter().enumerate().all(|(index, &byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn looks_high_entropy(token: &[u8]) -> bool {
    if looks_like_uuid(token) {
        return false;
    }
    let mut has_upper = false;
    let mut has_lower = false;
    let mut has_digit = false;
    let mut has_symbol = false;
    let mut counts = [0u32; 128];
    for &byte in token {
        if !byte.is_ascii() {
            return false;
        }
        counts[byte as usize] += 1;
        if byte.is_ascii_uppercase() {
            has_upper = true;
        } else if byte.is_ascii_lowercase() {
            has_lower = true;
        } else if byte.is_ascii_digit() {
            has_digit = true;
        } else {
            has_symbol = true;
        }
    }
    let classes = [has_upper, has_lower, has_digit, has_symbol]
        .into_iter()
        .filter(|present| *present)
        .count();
    if classes < 3 {
        return false;
    }
    let len = token.len() as f64;
    let mut entropy = 0.0;
    for count in counts.into_iter().filter(|&count| count > 0) {
        let probability = f64::from(count) / len;
        entropy -= probability * probability.log2();
    }
    entropy >= 3.2
}

// ---------------------------------------------------------------------------
// Encoded representations (percent, base64/base64url, hex)
// ---------------------------------------------------------------------------

fn encoded_secret_spans(input: &str) -> Vec<(usize, usize)> {
    let protected = placeholder_ranges(input);
    let bytes = input.as_bytes();
    let mut spans = Vec::new();

    // Percent-encoded tokens.
    let mut index = 0;
    while index < bytes.len() {
        if !is_percent_candidate_char(bytes[index]) {
            index += 1;
            continue;
        }
        let start = index;
        let mut has_percent = false;
        while index < bytes.len() && is_percent_candidate_char(bytes[index]) {
            if bytes[index] == b'%' {
                has_percent = true;
            }
            index += 1;
        }
        let end = index;
        if !has_percent || end - start < 4 {
            continue;
        }
        if let Some(decoded) = decode_percent(&bytes[start..end])
            && let Ok(text) = std::str::from_utf8(&decoded)
            && redact_plain(text) != text
        {
            push_span(input, &protected, &mut spans, start, end);
        }
    }

    // Base64 / base64url tokens.
    let mut index = 0;
    while index < bytes.len() {
        if !is_base64_candidate_char(bytes[index]) {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && is_base64_candidate_char(bytes[index]) {
            index += 1;
        }
        let end = index;
        if end - start >= 16
            && let Some(decoded) = decode_base64_token(&bytes[start..end])
            && let Ok(text) = std::str::from_utf8(&decoded)
            && is_mostly_printable(text)
            && redact_plain(text) != text
        {
            push_span(input, &protected, &mut spans, start, end);
        }
    }

    // Hex-encoded tokens.
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_hexdigit() {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && bytes[index].is_ascii_hexdigit() {
            index += 1;
        }
        let end = index;
        if end - start >= 16
            && (end - start).is_multiple_of(2)
            && let Some(decoded) = decode_hex(&bytes[start..end])
            && let Ok(text) = std::str::from_utf8(&decoded)
            && is_mostly_printable(text)
            && redact_plain(text) != text
        {
            push_span(input, &protected, &mut spans, start, end);
        }
    }

    merge_spans(spans)
}

fn is_percent_candidate_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'%' | b'.' | b'_' | b'~' | b'+' | b'-' | b'=')
}

fn is_base64_candidate_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=' | b'-' | b'_')
}

fn is_mostly_printable(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| !character.is_control() || matches!(character, '\n' | '\r' | '\t'))
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_hex(bytes: &[u8]) -> Option<Vec<u8>> {
    let (pairs, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    let mut output = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let high = hex_nibble(pair[0])?;
        let low = hex_nibble(pair[1])?;
        output.push((high << 4) | low);
    }
    Some(output)
}

fn decode_percent(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let high = hex_nibble(bytes[index + 1])?;
            let low = hex_nibble(bytes[index + 2])?;
            output.push((high << 4) | low);
            index += 3;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }
    Some(output)
}

fn decode_base64_token(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut normalized = Vec::with_capacity(bytes.len() + 3);
    let has_standard = bytes.iter().any(|&byte| matches!(byte, b'+' | b'/'));
    let has_url_safe = bytes.iter().any(|&byte| matches!(byte, b'-' | b'_'));
    if has_standard && has_url_safe {
        return None;
    }
    for &byte in bytes {
        normalized.push(match byte {
            b'-' => b'+',
            b'_' => b'/',
            other => other,
        });
    }
    while normalized.last() == Some(&b'=') {
        normalized.pop();
    }
    while normalized.len() % 4 != 0 {
        normalized.push(b'=');
    }
    STANDARD.decode(&normalized).ok()
}

// ---------------------------------------------------------------------------
// Known secret value redaction
// ---------------------------------------------------------------------------

fn percent_encode(bytes: &[u8], uppercase: bool) -> String {
    let mut output = String::with_capacity(bytes.len() * 3);
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            output.push(char::from(byte));
        } else if uppercase {
            output.push_str(&format!("%{byte:02X}"));
        } else {
            output.push_str(&format!("%{byte:02x}"));
        }
    }
    output
}

fn secret_variants(secret: &str) -> Vec<String> {
    let mut variants = BTreeSet::new();
    variants.insert(secret.to_string());

    let upper_percent = percent_encode(secret.as_bytes(), true);
    let lower_percent = percent_encode(secret.as_bytes(), false);
    variants.insert(upper_percent.clone());
    variants.insert(lower_percent.clone());
    if upper_percent.contains("%20") {
        variants.insert(upper_percent.replace("%20", "+"));
    }
    if lower_percent.contains("%20") {
        variants.insert(lower_percent.replace("%20", "+"));
    }

    if let Ok(json) = serde_json::to_string(secret)
        && json.len() >= 2
    {
        variants.insert(json[1..json.len() - 1].to_string());
    }

    variants.insert(STANDARD.encode(secret.as_bytes()));
    variants.insert(STANDARD_NO_PAD.encode(secret.as_bytes()));
    variants.insert(URL_SAFE.encode(secret.as_bytes()));
    variants.insert(URL_SAFE_NO_PAD.encode(secret.as_bytes()));

    let hex = secret
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    variants.insert(hex.clone());
    variants.insert(hex.to_uppercase());

    variants.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Item, ItemData, LoginData, SecretString, Vault};

    fn sample_item(secret: &str) -> Item {
        Item {
            id: uuid::Uuid::nil(),
            title: "Service".to_string(),
            favorite: false,
            tags: Vec::new(),
            notes: Some(SecretString::new("note")),
            data: ItemData::Login(LoginData::new(
                "user",
                SecretString::new(secret),
                vec!["https://example.com".to_string()],
            )),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn redacts_prefixed_tokens_and_jwts() {
        let token = concat!("sk-", "proj-abcdefghij1234567890");
        let github = concat!("ghp_", "abcdefghijklmnopqrstuvwxyz123456");
        let aws = concat!("AKIA", "IOSFODNN7EXAMPLE");
        let jwt = concat!(
            "eyJhbGciOiJIUzI1NiJ9",
            ".",
            "eyJzdWIiOiIxMjM0NTY3ODkwIn0",
            ".",
            "c2lnbmF0dXJlLXRva2Vu"
        );
        let input = format!("keys: {token} {github} {aws} {jwt}");
        let output = redact_text(&input);
        assert!(!output.contains(token));
        assert!(!output.contains(github));
        assert!(!output.contains(aws));
        assert!(!output.contains(jwt));
        assert_eq!(output.matches(REDACTED_SECRET).count(), 4);
    }

    #[test]
    fn redacts_labelled_values_and_preserves_structure() {
        let input = format!(
            "OPENAI_API_KEY={}\n\
             {{\"api_key\":\"plain-value-123\",\"token\":\"abc123xyz\",\"token_configured\":true}}\n\
             https://example.com/cb?{}\n\
             Authorization: Bearer abcdef1234567890",
            concat!("sk-", "live-1234567890abcdef"),
            concat!("access_token=", "s3cr3tvalue&state=ok")
        );
        let output = redact_text(&input);
        assert!(!output.contains(concat!("sk-", "live-1234567890abcdef")));
        assert!(!output.contains("plain-value-123"));
        assert!(!output.contains("abc123xyz"));
        assert!(!output.contains("s3cr3tvalue"));
        assert!(!output.contains("abcdef1234567890"));
        assert!(
            output.contains("OPENAI_API_KEY=[REDACTED:SECRET_TOKEN]"),
            "output was {output:?}"
        );
        assert!(output.contains("\"token_configured\":true"));
        assert!(output.contains("?access_token=[REDACTED:SECRET_TOKEN]&state=ok"));
        assert!(output.contains("Authorization: [REDACTED:SECRET_TOKEN]"));
    }

    #[test]
    fn redacts_pem_blocks_and_url_userinfo() {
        let pem = concat!(
            "-----BEGIN ",
            "OPENSSH PRIVATE KEY-----",
            "\nb3BlbnNzaC1rZXktdjEAAAAA\n-----END ",
            "OPENSSH PRIVATE KEY-----"
        );
        let input = format!("url=https://user:super-secret-pass@example.com/path\n{pem}");
        let output = redact_text(&input);
        assert!(!output.contains("super-secret-pass"));
        assert!(!output.contains("b3BlbnNzaC1rZXktdjEAAAAA"));
        assert!(output.contains("https://[REDACTED:SECRET_TOKEN]@example.com/path"));
        assert!(output.contains(REDACTED_SECRET));
    }

    #[test]
    fn redacts_percent_base64_and_hex_encoded_secrets() {
        let secret = concat!("sk-", "live-abcdef1234567890");
        let percent = secret
            .bytes()
            .map(|byte| format!("%{byte:02x}"))
            .collect::<String>();
        let base64 = STANDARD.encode(secret.as_bytes());
        let hex = secret
            .bytes()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let input = format!("p={percent} b={base64} h={hex}");
        let output = redact_text(&input);
        assert!(!output.contains(&percent));
        assert!(!output.contains(&base64));
        assert!(!output.contains(&hex));
        assert_eq!(output.matches(REDACTED_SECRET).count(), 3);
    }

    #[test]
    fn redacts_generic_high_entropy_tokens_but_not_uuid_or_text() {
        let token = "AbCdEfGhIjKlMnOpQrStUvWx12345678";
        let uuid = "550e8400-e29b-41d4-a716-446655440000";
        let input = format!("token {token} id {uuid} hello world");
        let output = redact_text(&input);
        assert!(!output.contains(token));
        assert!(output.contains(uuid));
        assert!(output.contains("hello world"));
    }

    #[test]
    fn redactor_masks_known_secret_and_common_encodings() {
        let secret = "my-super pass/123";
        let percent = percent_encode(secret.as_bytes(), true);
        let base64 = STANDARD.encode(secret.as_bytes());
        let hex = secret
            .bytes()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let mut redactor = Redactor::new();
        redactor.register_secret(secret);
        let input = format!("raw='{secret}' url={percent} b64={base64} hex={hex}");
        let output = redactor.redact(&input);
        assert!(!output.contains(secret));
        assert!(!output.contains(&percent));
        assert!(!output.contains(&base64));
        assert!(!output.contains(&hex));
    }

    #[test]
    fn redactor_from_vault_catches_arbitrary_password_in_metadata() {
        let item = sample_item("hunter2-uncommon");
        let vault = Vault {
            schema_version: crate::model::VAULT_SCHEMA_VERSION,
            id: uuid::Uuid::nil(),
            name: "Personal".to_string(),
            items: vec![item],
            trash: Vec::new(),
            tombstones: Vec::new(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        let redactor = Redactor::from_vault(&vault);
        let output = redactor.redact("leak: hunter2-uncommon");
        assert!(!output.contains("hunter2-uncommon"));
        assert!(output.contains(REDACTED_SECRET));
    }

    #[test]
    fn redaction_is_idempotent_and_leaves_normal_text_intact() {
        let input = format!("{REDACTED_SECRET} safe@example.com v1.2.3 /repo/path");
        let output = redact_text(&input);
        assert_eq!(output, input);
    }
}
