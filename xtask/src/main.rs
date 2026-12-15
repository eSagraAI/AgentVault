use std::{
    env,
    path::PathBuf,
    process::{Command, ExitCode},
};

const HELP: &str = "\
AgentVault local automation (no GitHub Actions required)

USAGE:
    cargo xtask <command> [extra args...]

COMMANDS:
    dev            Run AgentVault Desktop with the fast development profile
    build          Build AgentVault Desktop, MCP and CLI (dev profile)
    release        Build all release binaries (optimized, stripped)
    mcp            Run the local MCP stdio server
    fmt            Format the workspace
    fmt-check      Check formatting without modifying files
    clippy         Run clippy with warnings denied
    test           Run all workspace tests
    precommit      Format check + workspace type check (git pre-commit hook)
    ci             Full local CI: fmt-check + clippy + tests (pre-push hook)
    help           Show this help

The local CI is intentionally self-contained: no workflow files, no remote
runners, no GitHub Actions minutes.
";

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "help".to_string());
    let extra: Vec<String> = args.collect();

    let result = match command.as_str() {
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        "dev" => run_cargo(&["run", "-p", "av-app"], &extra),
        "build" => run_cargo(
            &[
                "build", "-p", "av-app", "-p", "av-mcp", "-p", "av-cli", "-p", "av-relay",
            ],
            &extra,
        ),
        "release" => run_cargo(
            &[
                "build",
                "-p",
                "av-app",
                "-p",
                "av-mcp",
                "-p",
                "av-cli",
                "-p",
                "av-relay",
                "--release",
            ],
            &extra,
        ),
        "mcp" => run_cargo(&["run", "-p", "av-mcp", "--bin", "agentvault-mcp"], &extra),
        "fmt" => run_cargo(&["fmt", "--all"], &extra),
        "fmt-check" => run_cargo(&["fmt", "--all", "--", "--check"], &extra),
        "clippy" => run_cargo(
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            &extra,
        ),
        "test" => run_cargo(&["test", "--workspace"], &extra),
        "precommit" | "pre-commit" => precommit(),
        "ci" => ci(),
        other => {
            eprintln!("xtask: unknown command '{other}' (try `cargo xtask help`)");
            return ExitCode::FAILURE;
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("xtask: {err}");
            ExitCode::FAILURE
        }
    }
}

fn precommit() -> Result<(), Box<dyn std::error::Error>> {
    run_cargo(&["fmt", "--all", "--", "--check"], &[])?;
    run_cargo(&["check", "--workspace", "--all-targets"], &[])
}

fn ci() -> Result<(), Box<dyn std::error::Error>> {
    run_cargo(&["fmt", "--all", "--", "--check"], &[])?;
    run_cargo(
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        &[],
    )?;
    run_cargo(&["test", "--workspace"], &[])
}

fn run_cargo(args: &[&str], extra: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let cargo = env::var_os("CARGO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("cargo"));
    let mut command = Command::new(&cargo);
    command.args(args).args(extra);

    let extra_display = if extra.is_empty() {
        String::new()
    } else {
        format!(" {}", extra.join(" "))
    };
    println!("+ cargo {}{extra_display}", args.join(" "));

    let status = command.status()?;
    if !status.success() {
        return Err(format!("cargo {} failed with {status}", args.join(" ")).into());
    }
    Ok(())
}
