# Local CI entrypoint (Windows PowerShell). No GitHub Actions required.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$cargo = $env:CARGO
if (-not $cargo) {
    $cmd = Get-Command cargo -ErrorAction SilentlyContinue
    if ($cmd) {
        $cargo = $cmd.Source
    } elseif (Test-Path (Join-Path $HOME ".cargo\bin\cargo.exe")) {
        $cargo = Join-Path $HOME ".cargo\bin\cargo.exe"
    } else {
        throw "cargo not found. Install Rust (https://rustup.rs) or add ~/.cargo/bin to PATH."
    }
}

& $cargo xtask ci @args
exit $LASTEXITCODE
