//! Local private zero-knowledge relay for AgentVault.
//!
//! The relay is deliberately dumb: it authenticates callers (optional bearer
//! token), enforces optimistic concurrency via ETags, and stores opaque
//! encrypted `.avault` envelopes. It never sees the master password, KEK or
//! decrypted payload. Run it on loopback directly or behind a Cloudflare
//! Tunnel with `AGENTVAULT_RELAY_TOKEN` configured.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

use av_sync::{MAX_BLOB_BYTES, VaultMeta};
use chrono::Utc;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Maximum HTTP header bytes accepted.
const MAX_HEADER_BYTES: usize = 64 * 1024;
/// Default number of historical encrypted versions retained per vault.
pub const DEFAULT_HISTORY_LIMIT: usize = 5;

/// Relay runtime configuration.
#[derive(Debug, Clone)]
pub struct RelayConfig {
    /// Socket address (`127.0.0.1:8787` by default).
    pub bind: String,
    /// Directory where encrypted blobs and metadata are stored.
    pub data_dir: PathBuf,
    /// Optional bearer token required for `/v1/*` requests.
    pub token: Option<String>,
    /// Number of revisions kept per vault.
    pub history_limit: usize,
}

impl RelayConfig {
    /// Creates a loopback-only configuration with a private data directory.
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            bind: "127.0.0.1:8787".to_string(),
            data_dir: data_dir.into(),
            token: None,
            history_limit: DEFAULT_HISTORY_LIMIT,
        }
    }
}

/// Errors produced by the relay at startup.
#[derive(Debug, thiserror::Error)]
pub enum RelayError {
    /// Socket bind or accept failure.
    #[error("relay network error: {0}")]
    Network(#[from] std::io::Error),
}

/// Binds the configured listener without starting the accept loop.
pub fn bind(config: &RelayConfig) -> Result<TcpListener, RelayError> {
    let listener = TcpListener::bind(&config.bind)?;
    Ok(listener)
}

/// Runs the relay until the listener fails.
pub fn run(config: RelayConfig) -> Result<(), RelayError> {
    let listener = bind(&config)?;
    serve(listener, config)
}

/// Accepts connections forever, handling each in a worker thread.
pub fn serve(listener: TcpListener, config: RelayConfig) -> Result<(), RelayError> {
    let config = Arc::new(config);
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let config = Arc::clone(&config);
                thread::spawn(move || {
                    let _ = handle_connection(stream, &config);
                });
            }
            Err(err) => return Err(RelayError::Network(err)),
        }
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, config: &RelayConfig) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(20)))?;
    stream.set_write_timeout(Some(Duration::from_secs(20)))?;

    let Some(request) = read_request(&mut stream)? else {
        return Ok(());
    };
    let response = route(request, config);
    write_response(&mut stream, response)
}

struct Request {
    method: String,
    target: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    fn json(status: u16, value: serde_json::Value) -> Self {
        let body = serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec());
        Self {
            status,
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body,
        }
    }

    fn error(status: u16, code: &str, message: &str) -> Self {
        Self::json(status, json!({ "error": code, "message": message }))
    }

    fn binary(status: u16, bytes: Vec<u8>, meta: &VaultMeta) -> Self {
        Self {
            status,
            headers: vec![
                (
                    "Content-Type".to_string(),
                    "application/octet-stream".to_string(),
                ),
                ("X-AV-Version".to_string(), meta.version.to_string()),
                ("X-AV-Etag".to_string(), meta.etag.clone()),
                ("ETag".to_string(), format!("\"{}\"", meta.etag)),
            ],
            body: bytes,
        }
    }
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    let mut buffer = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(index) = find_header_end(&buffer) {
            break index;
        }
        if buffer.len() > MAX_HEADER_BYTES {
            return Ok(Some(Request {
                method: "INVALID".to_string(),
                target: String::new(),
                headers: HashMap::new(),
                body: Vec::new(),
            }));
        }
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            if buffer.is_empty() {
                return Ok(None);
            }
            return Ok(None);
        }
        buffer.extend_from_slice(&chunk[..read]);
    };

    let header_bytes = &buffer[..header_end];
    let header_text = String::from_utf8_lossy(header_bytes);
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or_default().to_string();
    if parts.next().is_none() || method.is_empty() || target.is_empty() {
        return Ok(Some(Request {
            method: "INVALID".to_string(),
            target: String::new(),
            headers: HashMap::new(),
            body: Vec::new(),
        }));
    }

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    if headers
        .get("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"))
    {
        return Ok(Some(Request {
            method: "INVALID".to_string(),
            target: String::new(),
            headers: HashMap::new(),
            body: Vec::new(),
        }));
    }
    let content_length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    if content_length > MAX_BLOB_BYTES {
        return Ok(Some(Request {
            method: method.to_ascii_uppercase(),
            target,
            headers,
            body: vec![0; content_length.min(MAX_BLOB_BYTES + 1)],
        }));
    }

    let body_start = header_end + 4;
    let mut body = buffer[body_start..].to_vec();
    if body.len() > content_length {
        body.truncate(content_length);
    }
    while body.len() < content_length {
        let remaining = content_length - body.len();
        let to_read = remaining.min(chunk.len());
        let read = stream.read(&mut chunk[..to_read])?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    Ok(Some(Request {
        method: method.to_ascii_uppercase(),
        target,
        headers,
        body,
    }))
}

fn find_header_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"\r\n\r\n")
}

fn write_response(stream: &mut TcpStream, response: Response) -> std::io::Result<()> {
    let reason = match response.status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        409 => "Conflict",
        412 => "Precondition Failed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "Error",
    };
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        response.status,
        reason,
        response.body.len()
    );
    for (name, value) in response.headers {
        head.push_str(&name);
        head.push_str(": ");
        head.push_str(&value);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(&response.body)?;
    stream.flush()
}

fn route(request: Request, config: &RelayConfig) -> Response {
    if request.method == "INVALID" {
        return Response::error(400, "bad_request", "malformed HTTP request");
    }
    let (path, query) = request
        .target
        .split_once('?')
        .map_or((request.target.as_str(), ""), |(path, query)| (path, query));

    if request.method == "GET" && path == "/health" {
        return Response::json(
            200,
            json!({
                "status": "ok",
                "service": "agentvault-relay",
                "version": env!("CARGO_PKG_VERSION"),
            }),
        );
    }

    if !path.starts_with("/v1/") {
        return Response::error(404, "not_found", "unknown endpoint");
    }
    if !authorized(&request.headers, config.token.as_deref()) {
        return Response::error(401, "unauthorized", "missing or invalid bearer token");
    }

    let segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    if segments.len() < 3 || segments[0] != "v1" || segments[1] != "vaults" {
        return Response::error(404, "not_found", "unknown endpoint");
    }
    let Ok(vault_id) = Uuid::parse_str(segments[2]) else {
        return Response::error(400, "bad_vault_id", "vault id must be a UUID");
    };

    match (request.method.as_str(), segments.get(3).copied()) {
        ("GET", None) => match load_meta(&config.data_dir, vault_id) {
            Ok(Some(meta)) => Response::json(200, json!(meta)),
            Ok(None) => Response::error(404, "not_found", "vault is not stored on this relay"),
            Err(err) => Response::error(500, "storage_error", &err),
        },
        ("GET", Some("blob")) => {
            let requested_version = query
                .split('&')
                .find_map(|pair| pair.strip_prefix("version="))
                .map(|value| value.parse::<u64>());
            let version = match requested_version {
                Some(Ok(version)) => Some(version),
                Some(Err(_)) => {
                    return Response::error(400, "bad_version", "version must be an integer");
                }
                None => None,
            };
            match load_blob(&config.data_dir, vault_id, version) {
                Ok(Some((meta, bytes))) => Response::binary(200, bytes, &meta),
                Ok(None) => Response::error(404, "not_found", "blob is not available"),
                Err(err) => Response::error(500, "storage_error", &err),
            }
        }
        ("PUT", None) => handle_put(request, config, vault_id),
        _ => Response::error(404, "not_found", "unknown endpoint"),
    }
}

fn handle_put(request: Request, config: &RelayConfig, vault_id: Uuid) -> Response {
    if request.body.len() > MAX_BLOB_BYTES {
        return Response::error(413, "too_large", "encrypted blob exceeds maximum size");
    }
    if request.body.is_empty() {
        return Response::error(400, "empty_body", "encrypted blob cannot be empty");
    }

    let current = match load_meta(&config.data_dir, vault_id) {
        Ok(meta) => meta,
        Err(err) => return Response::error(500, "storage_error", &err),
    };
    let if_match = request.headers.get("if-match").map(String::as_str);
    let if_none_match = request.headers.get("if-none-match").map(String::as_str);

    if let Some(current_meta) = &current {
        if if_none_match == Some("*") {
            return Response::json(409, json!(current_meta));
        }
        match if_match {
            Some(expected)
                if expected == current_meta.etag
                    || expected == format!("\"{}\"", current_meta.etag) => {}
            Some(_) => return Response::json(409, json!(current_meta)),
            None => {
                return Response::error(
                    412,
                    "precondition_required",
                    "If-Match with the current ETag is required",
                );
            }
        }
    } else if let Some(expected) = if_match
        && expected != "*"
        && !expected.is_empty()
        && expected != "none"
    {
        return Response::error(
            409,
            "not_found",
            "cannot match an ETag because this vault does not exist yet",
        );
    }

    let etag = sha256_hex(&request.body);
    let version = current.as_ref().map_or(1, |meta| meta.version + 1);
    let meta = VaultMeta {
        vault_id,
        version,
        etag,
        size: request.body.len() as u64,
        updated_at: Utc::now(),
    };
    if let Err(err) = store_revision(config, &meta, &request.body) {
        return Response::error(500, "storage_error", &err);
    }
    let status = if current.is_some() { 200 } else { 201 };
    Response::json(status, json!(meta))
}

fn authorized(headers: &HashMap<String, String>, expected: Option<&str>) -> bool {
    let Some(expected) = expected.filter(|token| !token.is_empty()) else {
        return true;
    };
    let Some(value) = headers.get("authorization") else {
        return false;
    };
    let Some(got) = value.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq(got.as_bytes(), expected.as_bytes())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn vault_dir(data_dir: &Path, vault_id: Uuid) -> PathBuf {
    data_dir.join(vault_id.to_string())
}

fn meta_path(data_dir: &Path, vault_id: Uuid) -> PathBuf {
    vault_dir(data_dir, vault_id).join("meta.json")
}

fn blob_path(data_dir: &Path, vault_id: Uuid, version: u64) -> PathBuf {
    vault_dir(data_dir, vault_id).join(format!("v{version:020}.blob"))
}

fn load_meta(data_dir: &Path, vault_id: Uuid) -> Result<Option<VaultMeta>, String> {
    let path = meta_path(data_dir, vault_id);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("read meta: {err}")),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|err| format!("parse meta: {err}"))
}

fn load_blob(
    data_dir: &Path,
    vault_id: Uuid,
    requested_version: Option<u64>,
) -> Result<Option<(VaultMeta, Vec<u8>)>, String> {
    let Some(meta) = load_meta(data_dir, vault_id)? else {
        return Ok(None);
    };
    let version = requested_version.unwrap_or(meta.version);
    let path = blob_path(data_dir, vault_id, version);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("read blob: {err}")),
    };
    let mut response_meta = meta;
    if version != response_meta.version {
        response_meta.version = version;
        response_meta.etag = sha256_hex(&bytes);
        response_meta.size = bytes.len() as u64;
    }
    Ok(Some((response_meta, bytes)))
}

fn store_revision(config: &RelayConfig, meta: &VaultMeta, bytes: &[u8]) -> Result<(), String> {
    let dir = vault_dir(&config.data_dir, meta.vault_id);
    fs::create_dir_all(&dir).map_err(|err| format!("create vault dir: {err}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    write_atomic(
        &blob_path(&config.data_dir, meta.vault_id, meta.version),
        bytes,
    )?;
    let meta_bytes =
        serde_json::to_vec_pretty(meta).map_err(|err| format!("serialize meta: {err}"))?;
    write_atomic(&meta_path(&config.data_dir, meta.vault_id), &meta_bytes)?;
    prune_history(&dir, config.history_limit.max(1));
    Ok(())
}

fn prune_history(dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut blobs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with('v') && name.ends_with(".blob"))
        })
        .collect();
    blobs.sort();
    if blobs.len() > keep {
        for path in blobs.iter().take(blobs.len() - keep) {
            let _ = fs::remove_file(path);
        }
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("create dir: {err}"))?;
    }
    let tmp = path.with_extension(format!("tmp-{}", Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| -> Result<(), String> {
        let mut file = options
            .open(&tmp)
            .map_err(|err| format!("open temp: {err}"))?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|err| format!("write temp: {err}"))?;
        fs::rename(&tmp, path).map_err(|err| format!("rename: {err}"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use av_sync::{SyncClient, SyncConfig, SyncError};

    fn start_relay(token: Option<&str>) -> (String, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let mut config = RelayConfig::new(dir.path());
        config.bind = "127.0.0.1:0".to_string();
        config.token = token.map(str::to_string);
        let listener = bind(&config).unwrap();
        let addr = listener.local_addr().unwrap();
        let config_for_thread = config.clone();
        thread::spawn(move || serve(listener, config_for_thread));
        (format!("http://{addr}"), dir)
    }

    fn client(base_url: &str, token: Option<&str>) -> SyncClient {
        let config = SyncConfig {
            enabled: true,
            relay_url: base_url.to_string(),
            token: token.map(str::to_string),
            auto_sync: false,
            ..SyncConfig::default()
        };
        SyncClient::new(&config).unwrap()
    }

    #[test]
    fn relay_auth_and_etag_conflict() {
        let (url, _dir) = start_relay(Some("relay-secret"));
        let vault_id = Uuid::new_v4();

        let unauthenticated = client(&url, None);
        assert!(matches!(
            unauthenticated.fetch_meta(vault_id),
            Err(SyncError::Auth)
        ));

        let client = client(&url, Some("relay-secret"));
        assert!(client.fetch_meta(vault_id).unwrap().is_none());

        let first = client.put(vault_id, b"ciphertext-v1", None).unwrap();
        assert_eq!(first.version, 1);
        let meta = client.fetch_meta(vault_id).unwrap().unwrap();
        assert_eq!(meta.etag, first.etag);

        let downloaded = client.download_latest(vault_id).unwrap();
        assert_eq!(downloaded.bytes, b"ciphertext-v1");
        assert_eq!(downloaded.meta.version, 1);

        match client.put(vault_id, b"stale-write", Some("deadbeef")) {
            Err(SyncError::Conflict(current)) => assert_eq!(current.version, 1),
            other => panic!("expected conflict, got {other:?}"),
        }

        let second = client
            .put(vault_id, b"ciphertext-v2", Some(&first.etag))
            .unwrap();
        assert_eq!(second.version, 2);
        assert_ne!(second.etag, first.etag);
        assert_eq!(
            client.download_latest(vault_id).unwrap().bytes,
            b"ciphertext-v2"
        );
    }

    #[test]
    fn relay_stores_cloned_vaults_and_merges_offline_edits() {
        use av_core::{
            ItemData, ItemDraft, SecretString, SecureNoteData, VaultSession, sync_vault,
        };

        let (url, _dir) = start_relay(Some("relay-secret"));
        let dir = tempfile::tempdir().unwrap();
        let vault_a_path = dir.path().join("device-a.avault");
        let vault_b_path = dir.path().join("device-b.avault");
        let master = "CorrectHorse!2026";

        let mut session_a = VaultSession::create(&vault_a_path, "Personal", master).unwrap();
        let base_item = session_a
            .add_item(ItemDraft::new(
                "Base",
                ItemData::SecureNote(SecureNoteData {
                    body: SecretString::from("base-note"),
                }),
            ))
            .unwrap();
        session_a.save().unwrap();
        fs::copy(&vault_a_path, &vault_b_path).unwrap();
        let mut session_b = VaultSession::open(&vault_b_path, master).unwrap();

        let sync_config = SyncConfig {
            enabled: true,
            relay_url: url.clone(),
            token: Some("relay-secret".to_string()),
            auto_sync: false,
            ..SyncConfig::default()
        };

        // Device A creates the remote revision.
        let report_a = sync_vault(&mut session_a, &sync_config).unwrap();
        assert!(report_a.pushed);
        assert_eq!(report_a.remote_version, 1);

        // Device B starts from the same encrypted base, so the first run is a
        // no-op; after adding an offline item it pushes a new revision.
        let report_b = sync_vault(&mut session_b, &sync_config).unwrap();
        assert!(!report_b.pushed);
        assert!(!report_b.pulled);
        assert_eq!(report_b.remote_version, 1);
        session_b
            .add_item(ItemDraft::new(
                "From B",
                ItemData::SecureNote(SecureNoteData {
                    body: SecretString::from("b-note"),
                }),
            ))
            .unwrap();
        session_b.save().unwrap();
        let report_b2 = sync_vault(&mut session_b, &sync_config).unwrap();
        assert!(report_b2.pushed);
        assert_eq!(report_b2.remote_version, 2);

        // Device A adds another item and converges with B's item.
        session_a
            .add_item(ItemDraft::new(
                "From A",
                ItemData::SecureNote(SecureNoteData {
                    body: SecretString::from("a-note"),
                }),
            ))
            .unwrap();
        session_a.save().unwrap();
        let report_a2 = sync_vault(&mut session_a, &sync_config).unwrap();
        assert!(report_a2.pushed);
        assert!(report_a2.pulled);
        assert_eq!(report_a2.remote_version, 3);

        let report_b3 = sync_vault(&mut session_b, &sync_config).unwrap();
        assert!(report_b3.pulled);

        let titles_a: Vec<&str> = session_a
            .vault()
            .items
            .iter()
            .map(|item| item.title.as_str())
            .collect();
        let titles_b: Vec<&str> = session_b
            .vault()
            .items
            .iter()
            .map(|item| item.title.as_str())
            .collect();
        assert!(titles_a.contains(&"From A"));
        assert!(titles_a.contains(&"From B"));
        assert!(titles_b.contains(&"From A"));
        assert!(titles_b.contains(&"From B"));
        assert!(titles_b.contains(&"Base"));

        // Deleting on one device propagates without leaking plaintext.
        session_a.delete_item(base_item).unwrap();
        session_a.save().unwrap();
        sync_vault(&mut session_a, &sync_config).unwrap();
        sync_vault(&mut session_b, &sync_config).unwrap();
        assert!(session_b.item(base_item).is_none());
        assert!(session_b.trashed_item(base_item).is_some());

        // Purge propagates through a tombstone.
        session_a.purge_item(base_item).unwrap();
        session_a.save().unwrap();
        sync_vault(&mut session_a, &sync_config).unwrap();
        sync_vault(&mut session_b, &sync_config).unwrap();
        assert!(session_b.trashed_item(base_item).is_none());
    }
}
