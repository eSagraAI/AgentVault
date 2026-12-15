//! `agentvault-relay` — local private zero-knowledge sync relay.

use std::{path::PathBuf, process::ExitCode};

use av_relay::{DEFAULT_HISTORY_LIMIT, RelayConfig, run};

const HELP: &str = "\
agentvault-relay — relay local privado zero-knowledge para AgentVault

USO:
  agentvault-relay [--bind ADDR] [--data-dir DIR] [--history N]

OPCIONES:
  --bind ADDR       Dirección de escucha (por defecto 127.0.0.1:8787)
  --data-dir DIR    Directorio de blobs cifrados
  --history N       Revisiones cifradas conservadas por bóveda (por defecto 5)
  --help, -h        Muestra esta ayuda
  --version, -V     Muestra la versión

AUTENTICACIÓN:
  Define AGENTVAULT_RELAY_TOKEN para exigir un bearer token en /v1/*.
  Es obligatorio cuando expones el relay mediante Cloudflare Tunnel.

SEGURIDAD:
  El relay solo almacena el archivo .avault ya cifrado y metadatos de
  versión/etag. Nunca recibe la contraseña maestra ni las claves.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run_cli(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(1)
        }
    }
}

fn run_cli(args: &[String]) -> Result<(), String> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print!("{HELP}");
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("agentvault-relay {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let mut bind = "127.0.0.1:8787".to_string();
    let mut data_dir = default_relay_data_dir();
    let mut history = DEFAULT_HISTORY_LIMIT;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--bind" => {
                index += 1;
                bind = args
                    .get(index)
                    .ok_or_else(|| "--bind requires a value".to_string())?
                    .clone();
            }
            "--data-dir" => {
                index += 1;
                data_dir = PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "--data-dir requires a value".to_string())?,
                );
            }
            "--history" => {
                index += 1;
                history = args
                    .get(index)
                    .ok_or_else(|| "--history requires a value".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--history must be a positive integer".to_string())?;
                if history == 0 {
                    return Err("--history must be at least 1".to_string());
                }
            }
            other => return Err(format!("unknown option '{other}'. Use --help.")),
        }
        index += 1;
    }

    let token = std::env::var("AGENTVAULT_RELAY_TOKEN")
        .ok()
        .filter(|value| !value.trim().is_empty());
    if token.is_none() {
        eprintln!(
            "aviso: AGENTVAULT_RELAY_TOKEN no está definido; usa solo loopback o configura un token antes de exponer el relay."
        );
    }

    let config = RelayConfig {
        bind: bind.clone(),
        data_dir: data_dir.clone(),
        token,
        history_limit: history,
    };
    println!("agentvault-relay escuchando en http://{bind}");
    println!("datos: {}", data_dir.display());
    println!("revisiones por bóveda: {history}");
    run(config).map_err(|err| err.to_string())
}

fn default_relay_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("AGENTVAULT_RELAY_DATA")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("AgentVault").join("relay");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("AgentVault")
                .join("relay");
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("agentvault").join("relay");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("agentvault")
                .join("relay");
        }
    }
    PathBuf::from(".agentvault-relay")
}
