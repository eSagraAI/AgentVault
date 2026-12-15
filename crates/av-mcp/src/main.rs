use std::process::ExitCode;

use av_mcp::{
    AgentVaultServer,
    http::{DEFAULT_HTTP_BIND, HttpServerConfig, spawn_http_server},
};
use rmcp::{ServiceExt, transport::stdio};

const HELP: &str = "\
agentvault-mcp - Model Context Protocol server for AgentVault

USAGE:
    agentvault-mcp [--stdio]
    agentvault-mcp --http [--bind ADDR] [--allowed-host HOST]...

MODES:
    --stdio             Speak MCP over stdin/stdout (default; local agents)
    --http              Serve Streamable HTTP at /mcp for remote agents
                        (Tailscale, Cloudflare Tunnel, Muse, Rockbot, ...)

OPTIONS:
    --bind ADDR         HTTP listen address (default 127.0.0.1:8788)
    --allowed-host HOST Repeatable Host allowlist entry for a tunnel/Tailscale
                        hostname; omit to accept any Host (bearer token is
                        always required and browser Origins are rejected)
    -V, --version       Print version and exit
    -h, --help          Print this help and exit

ENVIRONMENT:
    AGENTVAULT_PATH          Override the encrypted vault path reported by vault_status
    AGENTVAULT_AGENT_NAME    Fallback display name in approvals/audit
    AGENTVAULT_MCP_TOKEN     Required bearer token for --http (never logged)

Remote mode only forwards tool calls to AgentVault Desktop over the local IPC
endpoint; it never opens the vault and agents never receive secret values.
The stdio server never writes logs to stdout; diagnostics go to stderr.
";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(code) => code,
        Err(err) => {
            eprintln!("agentvault-mcp: {}", av_core::redact_text(&err.to_string()));
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut http_mode = false;
    let mut stdio_mode = false;
    let mut bind = DEFAULT_HTTP_BIND.to_string();
    let mut allowed_hosts = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(ExitCode::SUCCESS);
            }
            "-V" | "--version" => {
                println!("av-mcp {}", env!("CARGO_PKG_VERSION"));
                return Ok(ExitCode::SUCCESS);
            }
            "--stdio" => stdio_mode = true,
            "--http" => http_mode = true,
            "--bind" => {
                index += 1;
                bind = args.get(index).ok_or("--bind requires an address")?.clone();
            }
            "--allowed-host" => {
                index += 1;
                allowed_hosts.push(
                    args.get(index)
                        .ok_or("--allowed-host requires a hostname")?
                        .clone(),
                );
            }
            other => return Err(format!("unknown argument '{other}' (try --help)").into()),
        }
        index += 1;
    }
    if http_mode && stdio_mode {
        return Err("--stdio and --http cannot be combined".into());
    }

    if http_mode {
        let token = std::env::var("AGENTVAULT_MCP_TOKEN")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .ok_or("AGENTVAULT_MCP_TOKEN must be set for --http")?;
        let mut handle = spawn_http_server(HttpServerConfig {
            bind,
            token,
            allowed_hosts,
        })?;
        eprintln!(
            "agentvault-mcp HTTP escuchando en http://{}{} (auth: Bearer token)",
            handle.bind,
            av_mcp::http::DEFAULT_HTTP_PATH
        );
        tokio::signal::ctrl_c().await?;
        handle.shutdown();
        return Ok(ExitCode::SUCCESS);
    }

    let service = AgentVaultServer::new().serve(stdio()).await?;
    service.waiting().await?;
    Ok(ExitCode::SUCCESS)
}
