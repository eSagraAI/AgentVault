use std::process::ExitCode;

use av_mcp::AgentVaultServer;
use rmcp::{ServiceExt, transport::stdio};

const HELP: &str = "\
agentvault-mcp - local Model Context Protocol server for AgentVault

USAGE:
    agentvault-mcp [--stdio]

OPTIONS:
    --stdio       Speak MCP over stdin/stdout (default)
    -V, --version Print version and exit
    -h, --help    Print this help and exit

ENVIRONMENT:
    AGENTVAULT_PATH   Override the encrypted vault path reported by vault_status

The stdio server never writes logs to stdout; diagnostics go to stderr.
";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(code) => code,
        Err(err) => {
            eprintln!("agentvault-mcp: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            print!("{HELP}");
            return Ok(ExitCode::SUCCESS);
        }
        Some("-V" | "--version") => {
            println!("av-mcp {}", env!("CARGO_PKG_VERSION"));
            return Ok(ExitCode::SUCCESS);
        }
        Some("--stdio") if args.len() == 1 => {}
        Some(other) => {
            return Err(format!("unknown argument '{other}' (try --help)").into());
        }
        None => {}
    }

    let service = AgentVaultServer::new().serve(stdio()).await?;
    service.waiting().await?;
    Ok(ExitCode::SUCCESS)
}
