//! `av` — local command-line companion for AgentVault.

use std::{
    io::BufRead,
    path::{Path, PathBuf},
    process::ExitCode,
};

use av_core::{
    ImportResult, PassphraseOptions, PasswordOptions, VaultSession, export_csv, export_vault_json,
    generate_passphrase, generate_password, import_1password_csv, import_1pux,
    import_bitwarden_csv, import_bitwarden_json, import_csv, import_vault_json, resolve_vault_path,
};
use av_ipc::{AppRequest, AppResponse, VaultStatusPayload, transport::IpcClient};

const HELP: &str = "\
av — AgentVault CLI

USO:
  av status [--json]
  av lock [--json]
  av generate [--length N] [--no-symbols] [--no-digits] [--json]
  av generate --passphrase [--words N] [--capitalize] [--number] [--json]
  av doctor
  av mcp-config [--vault PATH]
  av import <1pux|bitwarden-json|bitwarden-csv|1password-csv|agentvault-json|csv> <FILE> [--vault PATH] [--password-stdin]
  av export <json|csv> <FILE> [--vault PATH] [--force] [--password-stdin]
  av change-password [--vault PATH] [--password-stdin]
  av help | --help | -h
  av version | --version | -V

SEGURIDAD:
  La contraseña maestra nunca se acepta por argumento. Con --password-stdin se
  lee de la entrada estándar; sin esa opción se solicita en consola sin eco.
  Las herramientas de agente viven en agentvault-mcp (MCP por stdio).
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(1)
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let Some(command) = args.first().map(String::as_str) else {
        print!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    };
    let rest = &args[1..];
    match command {
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        "version" | "--version" | "-V" => {
            println!("av {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        "status" => cmd_status(rest),
        "lock" => cmd_lock(rest),
        "generate" => cmd_generate(rest),
        "doctor" => cmd_doctor(rest),
        "mcp-config" => cmd_mcp_config(rest),
        "import" => cmd_import(rest),
        "export" => cmd_export(rest),
        "change-password" => cmd_change_password(rest),
        other => Err(format!("comando desconocido '{other}'. Ejecuta `av help`.")),
    }
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| arg == flag)
}

fn vault_path(args: &[String]) -> PathBuf {
    flag_value(args, "--vault")
        .map(PathBuf::from)
        .unwrap_or_else(resolve_vault_path)
}

fn bridge(request: AppRequest) -> Result<AppResponse, String> {
    let response = IpcClient::call(&av_ipc::endpoint_name(), "av-cli", &request)
        .map_err(|err| format!("no se pudo contactar con AgentVault Desktop: {err}"))?;
    match response {
        AppResponse::Error(error) => Err(format!("{}: {}", error.code, error.message)),
        other => Ok(other),
    }
}

fn cmd_status(args: &[String]) -> Result<ExitCode, String> {
    let json = has_flag(args, "--json");
    let path = vault_path(args);
    if let Ok(AppResponse::Status(status)) = bridge(AppRequest::Status) {
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&status).map_err(|err| err.to_string())?
            );
        } else {
            print_status(&status);
        }
        return Ok(ExitCode::SUCCESS);
    }

    let fallback = VaultStatusPayload {
        vault_exists: path.is_file(),
        vault_path: path.to_string_lossy().into_owned(),
        unlocked: false,
        vault_name: None,
        item_count: None,
    };
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&fallback).map_err(|err| err.to_string())?
        );
    } else {
        print_status(&fallback);
        println!("Puente: no disponible (abre AgentVault Desktop para consultar el estado real).");
    }
    Ok(ExitCode::SUCCESS)
}

fn print_status(status: &VaultStatusPayload) {
    println!("Bóveda: {}", status.vault_path);
    println!(
        "Archivo: {}",
        if status.vault_exists {
            "presente"
        } else {
            "no encontrado"
        }
    );
    println!(
        "Sesión: {}",
        if status.unlocked {
            format!(
                "desbloqueada ({} elementos)",
                status.item_count.unwrap_or(0)
            )
        } else {
            "bloqueada o aplicación cerrada".to_string()
        }
    );
    if let Some(name) = &status.vault_name {
        println!("Nombre: {name}");
    }
}

fn cmd_lock(args: &[String]) -> Result<ExitCode, String> {
    let response = bridge(AppRequest::Lock)?;
    if has_flag(args, "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&response).map_err(|err| err.to_string())?
        );
    } else {
        println!("Bóveda bloqueada y permisos temporales de agentes revocados.");
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_generate(args: &[String]) -> Result<ExitCode, String> {
    let json = has_flag(args, "--json");
    if has_flag(args, "--passphrase") {
        let words = flag_value(args, "--words")
            .map(|value| {
                value
                    .parse::<usize>()
                    .map_err(|_| "valor inválido para --words".to_string())
            })
            .transpose()?
            .unwrap_or(6);
        let options = PassphraseOptions {
            word_count: words,
            separator: "-".to_string(),
            capitalize: has_flag(args, "--capitalize"),
            include_number: has_flag(args, "--number"),
        };
        let generated = generate_passphrase(&options).map_err(|err| err.to_string())?;
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "passphrase": generated.passphrase,
                    "word_count": generated.word_count,
                    "entropy_bits": generated.entropy_bits,
                }))
                .map_err(|err| err.to_string())?
            );
        } else {
            println!("{}", generated.passphrase);
            eprintln!("Entropía estimada: {:.1} bits", generated.entropy_bits);
        }
        return Ok(ExitCode::SUCCESS);
    }

    let defaults = PasswordOptions::default();
    let length = flag_value(args, "--length")
        .map(|value| {
            value
                .parse::<usize>()
                .map_err(|_| "valor inválido para --length".to_string())
        })
        .transpose()?
        .unwrap_or(defaults.length);
    let options = PasswordOptions {
        length,
        uppercase: defaults.uppercase && !has_flag(args, "--no-upper"),
        lowercase: defaults.lowercase && !has_flag(args, "--no-lower"),
        digits: defaults.digits && !has_flag(args, "--no-digits"),
        symbols: defaults.symbols && !has_flag(args, "--no-symbols"),
        exclude_ambiguous: !has_flag(args, "--allow-ambiguous"),
        require_each: true,
    };
    let generated = generate_password(&options).map_err(|err| err.to_string())?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "password": generated.password,
                "length": generated.password.chars().count(),
                "entropy_bits": generated.entropy_bits,
            }))
            .map_err(|err| err.to_string())?
        );
    } else {
        println!("{}", generated.password);
        eprintln!("Entropía estimada: {:.1} bits", generated.entropy_bits);
    }
    Ok(ExitCode::SUCCESS)
}

fn mcp_binary_path() -> PathBuf {
    let name = if cfg!(windows) {
        "agentvault-mcp.exe"
    } else {
        "agentvault-mcp"
    };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

fn cmd_mcp_config(args: &[String]) -> Result<ExitCode, String> {
    let path = vault_path(args);
    let config = serde_json::json!({
        "mcpServers": {
            "agentvault": {
                "command": mcp_binary_path().to_string_lossy().to_string(),
                "args": ["--stdio"],
                "env": {
                    "AGENTVAULT_PATH": path.to_string_lossy().to_string()
                }
            }
        }
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&config).map_err(|err| err.to_string())?
    );
    Ok(ExitCode::SUCCESS)
}

fn cmd_doctor(args: &[String]) -> Result<ExitCode, String> {
    let path = vault_path(args);
    let mut issues = 0usize;
    println!("AgentVault doctor");
    println!("- Ruta de bóveda: {}", path.display());
    if path.is_file() {
        println!("  ok: archivo presente");
    } else {
        println!("  aviso: no existe todavía una bóveda en esa ruta");
    }
    let mcp = mcp_binary_path();
    if mcp.is_file() {
        println!("- MCP: {} (presente)", mcp.display());
    } else {
        println!(
            "- MCP: {} (no encontrado junto a av; compila con cargo xtask build)",
            mcp.display()
        );
        issues += 1;
    }
    match bridge(AppRequest::Status) {
        Ok(AppResponse::Status(status)) => {
            println!(
                "- Puente local: conectado · bóveda {}",
                if status.unlocked {
                    "desbloqueada"
                } else {
                    "bloqueada"
                }
            );
        }
        Ok(other) => {
            println!("- Puente local: respuesta inesperada ({other:?})");
            issues += 1;
        }
        Err(_) => {
            println!("- Puente local: AgentVault Desktop no está en ejecución o no responde");
        }
    }
    if let Some(parent) = path.parent() {
        if parent.exists() {
            println!("- Directorio de datos: {} (existe)", parent.display());
        } else {
            println!(
                "- Directorio de datos: {} (se creará al guardar)",
                parent.display()
            );
        }
    }
    Ok(if issues == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn read_password(prompt: &str, from_stdin: bool) -> Result<String, String> {
    if from_stdin {
        let mut line = String::new();
        std::io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|err| format!("no se pudo leer la contraseña de stdin: {err}"))?;
        Ok(line.trim_end_matches(['\r', '\n']).to_string())
    } else {
        rpassword::prompt_password(prompt)
            .map_err(|err| format!("no se pudo leer la contraseña: {err}"))
    }
}

fn cmd_import(args: &[String]) -> Result<ExitCode, String> {
    let positional: Vec<&String> = args
        .iter()
        .filter(|arg| !arg.starts_with("--"))
        .filter(|arg| {
            flag_value(args, "--vault").as_deref() != Some(arg.as_str())
                && flag_value(args, "--format").as_deref() != Some(arg.as_str())
        })
        .collect();
    if positional.len() < 2 {
        return Err("uso: av import <formato> <archivo> [--vault PATH]".to_string());
    }
    let format = positional[0].to_ascii_lowercase();
    let file = Path::new(positional[1]);
    let bytes =
        std::fs::read(file).map_err(|err| format!("no se pudo leer {}: {err}", file.display()))?;
    let result: ImportResult = if format == "1pux" {
        import_1pux(&bytes)
    } else {
        let text = String::from_utf8(bytes)
            .map_err(|_| format!("{} no es un archivo de texto UTF-8", file.display()))?;
        match format.as_str() {
            "bitwarden-json" => import_bitwarden_json(&text),
            "bitwarden-csv" => import_bitwarden_csv(&text),
            "1password-csv" | "onepassword-csv" => import_1password_csv(&text),
            "agentvault-json" => import_vault_json(&text),
            "csv" | "generic-csv" => import_csv(&text),
            other => return Err(format!("formato de importación desconocido: {other}")),
        }
    }
    .map_err(|err| err.to_string())?;

    let path = vault_path(args);
    let master = read_password("Contraseña maestra: ", has_flag(args, "--password-stdin"))?;
    let mut session = VaultSession::open(&path, &master).map_err(|err| err.to_string())?;
    let mut imported = 0usize;
    let mut failed = 0usize;
    for draft in result.drafts {
        match session.add_item(draft) {
            Ok(_) => imported += 1,
            Err(_) => failed += 1,
        }
    }
    session.save().map_err(|err| err.to_string())?;
    println!(
        "Importados {imported} elementos · fallidos {failed} · omitidos {} · avisos {}",
        result.skipped,
        result.warnings.len()
    );
    for warning in result.warnings {
        println!("- {warning}");
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_export(args: &[String]) -> Result<ExitCode, String> {
    let positional: Vec<&String> = args
        .iter()
        .filter(|arg| !arg.starts_with("--"))
        .filter(|arg| flag_value(args, "--vault").as_deref() != Some(arg.as_str()))
        .collect();
    if positional.len() < 2 {
        return Err("uso: av export <json|csv> <archivo> [--vault PATH] [--force]".to_string());
    }
    let format = positional[0].to_ascii_lowercase();
    let file = Path::new(positional[1]);
    if file.exists() && !has_flag(args, "--force") {
        return Err(format!(
            "{} ya existe; usa --force para sobrescribir",
            file.display()
        ));
    }
    let path = vault_path(args);
    let master = read_password("Contraseña maestra: ", has_flag(args, "--password-stdin"))?;
    let session = VaultSession::open(&path, &master).map_err(|err| err.to_string())?;
    let output = match format.as_str() {
        "json" => export_vault_json(session.vault()),
        "csv" => export_csv(session.vault()),
        other => return Err(format!("formato de exportación desconocido: {other}")),
    }
    .map_err(|err| err.to_string())?;
    std::fs::write(file, output)
        .map_err(|err| format!("no se pudo escribir {}: {err}", file.display()))?;
    eprintln!(
        "Aviso: {} contiene secretos en texto plano. Guárdalo en un lugar seguro y bórralo cuando termines.",
        file.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn cmd_change_password(args: &[String]) -> Result<ExitCode, String> {
    let path = vault_path(args);
    let from_stdin = has_flag(args, "--password-stdin");
    let current = read_password("Contraseña maestra actual: ", from_stdin)?;
    let new = read_password("Nueva contraseña maestra: ", from_stdin)?;
    let confirm = read_password("Repite la nueva contraseña: ", from_stdin)?;
    if new != confirm {
        return Err("las contraseñas nuevas no coinciden".to_string());
    }
    let mut session = VaultSession::open(&path, &current).map_err(|err| err.to_string())?;
    session
        .change_password(&current, &new)
        .map_err(|err| err.to_string())?;
    println!(
        "Contraseña maestra actualizada. La clave de datos se ha vuelto a envolver sin re-cifrar la bóveda."
    );
    Ok(ExitCode::SUCCESS)
}
