#!/usr/bin/env sh
# Local CI entrypoint. Mirrors what `cargo xtask ci` runs; no GitHub Actions.
set -eu
cd "$(dirname "$0")/.."

if [ -z "${CARGO:-}" ]; then
    if command -v cargo >/dev/null 2>&1; then
        CARGO=cargo
    elif [ -x "$HOME/.cargo/bin/cargo.exe" ]; then
        CARGO="$HOME/.cargo/bin/cargo.exe"
    elif [ -x "$HOME/.cargo/bin/cargo" ]; then
        CARGO="$HOME/.cargo/bin/cargo"
    else
        echo "cargo not found. Install Rust (https://rustup.rs) or add ~/.cargo/bin to PATH." >&2
        exit 1
    fi
fi

exec "$CARGO" xtask ci "$@"
