//! Optional Streamable HTTP MCP transport for remote agents.
//!
//! Remote agents (for example Muse or Rockbot running on another machine or
//! through Tailscale/Cloudflare Tunnel) talk MCP Streamable HTTP to this
//! listener. Every `/mcp` request must carry `Authorization: Bearer <token>`;
//! the listener itself holds no vault keys and forwards tool calls to the
//! AgentVault Desktop IPC bridge, where the user approves `use_secret`.

use std::{
    net::TcpListener as StdTcpListener,
    sync::Arc,
    thread::{self, JoinHandle},
    time::Duration,
};

use axum::{
    Json, Router,
    body::Body,
    extract::{Request, State},
    http::{
        HeaderValue, StatusCode,
        header::{AUTHORIZATION, CONTENT_TYPE, WWW_AUTHENTICATE},
    },
    middleware::{self, Next},
    response::Response,
    routing::{any_service, get},
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use tokio::sync::oneshot;

use crate::{AgentVaultServer, SERVER_NAME, SERVER_VERSION};

/// Default loopback address for the remote HTTP listener.
pub const DEFAULT_HTTP_BIND: &str = "127.0.0.1:8788";
/// Default MCP Streamable HTTP path.
pub const DEFAULT_HTTP_PATH: &str = "/mcp";

/// Configuration for the embedded Streamable HTTP MCP listener.
#[derive(Debug, Clone)]
pub struct HttpServerConfig {
    /// Socket address to bind (for example `127.0.0.1:8788`).
    pub bind: String,
    /// Mandatory bearer token for `/mcp`.
    pub token: String,
    /// Optional Host allowlist. Empty disables host matching so Tailscale or
    /// Cloudflare Tunnel hostnames work; the mandatory bearer token and Origin
    /// rejection still protect the endpoint.
    pub allowed_hosts: Vec<String>,
}

impl HttpServerConfig {
    /// Creates a loopback HTTP config with the given token.
    pub fn loopback(token: impl Into<String>) -> Self {
        Self {
            bind: DEFAULT_HTTP_BIND.to_string(),
            token: token.into(),
            allowed_hosts: Vec::new(),
        }
    }
}

/// Running HTTP MCP listener handle. Dropping it requests shutdown.
pub struct HttpServerHandle {
    /// Actual bound address (`127.0.0.1:8788` or an ephemeral port in tests).
    pub bind: String,
    /// Actual bound port.
    pub port: u16,
    shutdown: Option<oneshot::Sender<()>>,
    join: Option<JoinHandle<()>>,
    pub(crate) _private: (),
}

impl HttpServerHandle {
    /// Requests graceful shutdown without blocking the caller.
    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for HttpServerHandle {
    fn drop(&mut self) {
        self.shutdown();
        // Detach the runtime thread; axum stops accepting once the shutdown
        // signal fires, and the process can exit without waiting for idle SSE.
        let _ = self.join.take();
    }
}

impl std::fmt::Debug for HttpServerHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpServerHandle")
            .field("bind", &self.bind)
            .field("port", &self.port)
            .finish()
    }
}

#[derive(Clone)]
struct BearerAuth {
    token: Arc<String>,
}

async fn require_bearer(State(auth): State<BearerAuth>, request: Request, next: Next) -> Response {
    let authorized = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|got| constant_time_eq(got.as_bytes(), auth.token.as_bytes()));
    if authorized {
        return next.run(request).await;
    }
    let mut response = Response::new(Body::from(
        r#"{"error":"unauthorized","message":"missing or invalid bearer token"}"#,
    ));
    *response.status_mut() = StatusCode::UNAUTHORIZED;
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response.headers_mut().insert(
        WWW_AUTHENTICATE,
        HeaderValue::from_static("Bearer realm=\"agentvault-mcp\""),
    );
    response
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

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": SERVER_NAME,
        "version": SERVER_VERSION,
        "transport": "streamable-http",
    }))
}

/// Builds the authenticated MCP HTTP router.
pub fn http_router(token: impl Into<String>, allowed_hosts: Vec<String>) -> Router {
    let token = token.into();
    let session_manager = Arc::new(LocalSessionManager::default());
    let mut config = StreamableHttpServerConfig::default();
    config.sse_keep_alive = Some(Duration::from_secs(15));
    config.sse_retry = Some(Duration::from_secs(3));
    // Reject browser Origin headers (DNS rebinding / CSRF); non-browser agents
    // do not send Origin. Host validation is relaxed so Tailscale/Cloudflare
    // hostnames work; mandatory bearer auth is the gate.
    config = config.enforce_origin_validation();
    if allowed_hosts.is_empty() {
        config = config.disable_allowed_hosts();
    } else {
        let mut hosts = allowed_hosts;
        for loopback in ["localhost", "127.0.0.1", "::1", "[::1]"] {
            if !hosts.iter().any(|host| host == loopback) {
                hosts.push(loopback.to_string());
            }
        }
        config = config.with_allowed_hosts(hosts);
    }
    let service =
        StreamableHttpService::new(|| Ok(AgentVaultServer::remote()), session_manager, config);
    let auth = BearerAuth {
        token: Arc::new(token),
    };
    let protected = Router::new()
        .route("/mcp", any_service(service))
        .layer(middleware::from_fn_with_state(auth, require_bearer));
    Router::new().route("/health", get(health)).merge(protected)
}

/// Binds and starts the HTTP MCP listener on a dedicated runtime thread.
pub fn spawn_http_server(config: HttpServerConfig) -> Result<HttpServerHandle, String> {
    if config.token.trim().is_empty() {
        return Err("remote MCP requires a non-empty bearer token".to_string());
    }
    let std_listener = StdTcpListener::bind(&config.bind)
        .map_err(|err| format!("no se pudo abrir {}: {err}", config.bind))?;
    std_listener
        .set_nonblocking(true)
        .map_err(|err| format!("no se pudo configurar el listener MCP: {err}"))?;
    let local_addr = std_listener
        .local_addr()
        .map_err(|err| format!("no se pudo leer la dirección MCP: {err}"))?;
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let token = config.token;
    let allowed_hosts = config.allowed_hosts;
    let join = thread::Builder::new()
        .name("agentvault-mcp-http".to_string())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(err) => {
                    eprintln!(
                        "agentvault-mcp: no se pudo crear el runtime HTTP: {}",
                        av_core::redact_text(&err.to_string())
                    );
                    return;
                }
            };
            runtime.block_on(async move {
                let listener = match tokio::net::TcpListener::from_std(std_listener) {
                    Ok(listener) => listener,
                    Err(err) => {
                        eprintln!(
                            "agentvault-mcp: listener HTTP inválido: {}",
                            av_core::redact_text(&err.to_string())
                        );
                        return;
                    }
                };
                let router = http_router(token, allowed_hosts);
                let shutdown = async move {
                    let _ = shutdown_rx.await;
                };
                if let Err(err) = axum::serve(listener, router)
                    .with_graceful_shutdown(shutdown)
                    .await
                {
                    eprintln!(
                        "agentvault-mcp: servidor HTTP detenido con error: {}",
                        av_core::redact_text(&err.to_string())
                    );
                }
            });
        })
        .map_err(|err| format!("no se pudo iniciar el hilo HTTP MCP: {err}"))?;
    Ok(HttpServerHandle {
        bind: local_addr.to_string(),
        port: local_addr.port(),
        shutdown: Some(shutdown_tx),
        join: Some(join),
        _private: (),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::result_large_err)]
    fn post(
        url: &str,
        token: Option<&str>,
        session: Option<&str>,
        body: &str,
    ) -> Result<ureq::Response, ureq::Error> {
        let mut request = ureq::post(url)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json, text/event-stream");
        if let Some(token) = token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        if let Some(session) = session {
            request = request.set("Mcp-Session-Id", session);
        }
        request.send_string(body)
    }

    #[test]
    fn http_transport_requires_bearer_and_serves_mcp_tools() {
        let token = "remote-mcp-secret";
        let handle = spawn_http_server(HttpServerConfig {
            bind: "127.0.0.1:0".to_string(),
            token: token.to_string(),
            allowed_hosts: Vec::new(),
        })
        .unwrap();
        let base = format!("http://{}", handle.bind);

        let health = ureq::get(&format!("{base}/health")).call().unwrap();
        assert_eq!(health.status(), 200);
        assert!(health.into_string().unwrap().contains("agentvault-mcp"));

        let init_body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "Muse", "version": "1.0" }
            }
        })
        .to_string();

        match post(&format!("{base}/mcp"), None, None, &init_body) {
            Err(ureq::Error::Status(401, _)) => {}
            other => panic!("expected 401 without token, got {other:?}"),
        }

        let response = post(&format!("{base}/mcp"), Some(token), None, &init_body).unwrap();
        assert_eq!(response.status(), 200);
        let session = response.header("mcp-session-id").map(str::to_string);
        assert!(session.is_some(), "initialize must return a session id");
        let body = response.into_string().unwrap();
        assert!(body.contains("agentvault-mcp"), "unexpected body: {body}");

        let initialized = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        })
        .to_string();
        let response = post(
            &format!("{base}/mcp"),
            Some(token),
            session.as_deref(),
            &initialized,
        )
        .unwrap();
        assert!(response.status() == 202 || response.status() == 200);

        let list_body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        })
        .to_string();
        let response = post(
            &format!("{base}/mcp"),
            Some(token),
            session.as_deref(),
            &list_body,
        )
        .unwrap();
        assert_eq!(response.status(), 200);
        let body = response.into_string().unwrap();
        assert!(body.contains("use_secret"), "tools/list body: {body}");
        assert!(body.contains("search_items"), "tools/list body: {body}");

        let wrong = post(&format!("{base}/mcp"), Some("wrong"), None, &init_body);
        assert!(matches!(wrong, Err(ureq::Error::Status(401, _))));
    }
}
