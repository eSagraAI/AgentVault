<div align="center">
  <img src="assets/branding/agentvault-banner-en.png" alt="AgentVault — Your vault. For you and your agents." width="880">
</div>

<div align="center">
  <a href="https://cdn.jsdelivr.net/gh/eSagraAI/AgentVault@main/assets/video/agentvault-launch.mp4">
    <img src="assets/video/agentvault-launch-poster.jpg" alt="AgentVault launch film (40s)" width="880">
  </a>
  <br>
  <a href="https://cdn.jsdelivr.net/gh/eSagraAI/AgentVault@main/assets/video/agentvault-launch.mp4"><strong>▶ Watch the launch film (40s)</strong></a>
</div>

# AgentVault

[Español](README.md) · **English** · [简体中文](README.zh-CN.md)

**Local-first, zero-knowledge, Agent-First password and secrets vault.**
Native desktop app in **Rust + GPUI**, with a **local MCP server** so your agents can query the vault and ask to use secrets **without ever seeing them**.

> **Status: `0.2.2` · open alpha.** Open-source project under the MIT license. It is under active development: do not use it yet as the only copy of critical credentials.

---

## Why AgentVault

It takes the best of classic password managers and adds an agent layer with one strong invariant: **agents never receive passwords, API keys, TOTP codes, notes or private keys**.

| Inspiration | What AgentVault brings |
| --- | --- |
| **1Password** | Premium experience, calm visual hierarchy, vault health, complete generator, TOTP with countdown and a carefully crafted unlock flow. |
| **Bitwarden** | Local-first and open spirit, data portability, clear item types, import/export and an explicit permission model. |
| **Agent-First** | Local **MCP server** (stdio) where agents read metadata, search, query health and request `use_secret` so the app copies or inserts a secret after human approval and a TTL. |

Design principles:

1. **Real zero-knowledge**: the master password never leaves the device; the file on disk only stores KDF header + wrapped DEK + authenticated ciphertext.
2. **Agents never see secrets**: `get_item` always returns secret fields redacted. `use_secret` only copies/inserts on the user's behalf and returns a value-free confirmation.
3. **Local-first**: no cloud, no telemetry, no accounts. The binary is self-contained.
4. **Human-in-the-loop approval**: using a secret requires visible approval in the app, a temporary permission and a local audit record.
5. **Performance and visual calm**: GPUI renders on the GPU; subtle animations, reduced motion and focus on readability.

---

## Current state (`0.2.2`)

| Area | Included |
| --- | --- |
| **Encrypted core** (`av-core`) | `.avault` v2 format with a **random DEK wrapped by a KEK** (Argon2id 64 MiB/3/4), XChaCha20-Poly1305, AAD bound to the header and wrapped key, atomic writes, CRUD, master password change without re-encrypting the vault, redacted `SecretString` and zeroize. |
| **Tools** (`av-core`) | CSPRNG password generator, passphrase generator with embedded BIP-39 wordlist, RFC 6238 TOTP (SHA-1/256/512), local health report, JSON/CSV import/export, Bitwarden JSON/CSV and 1Password CSV. |
| **Local protocol** (`av-ipc`) | Newline-delimited JSON contract, handshake, scopes (`vault_status`, `vault_search`, `secret_use`, `vault_write`), local transport (named pipe on Windows / Unix socket) and DTOs that **never include secrets**. |
| **Local MCP** (`av-mcp`) | stdio server on `rmcp 3.14`. Tools: `vault_status`, `search_items`, `list_items`, `get_item` (always redacted), `use_secret` (approval + direct insertion or clipboard, no value), `vault_health`, `generate_password`, `generate_passphrase`. |
| **Remote MCP** (`av-mcp`) | Streamable HTTP on `127.0.0.1:8788/mcp` with a mandatory bearer token for agents such as Muse or Rockbot through Tailscale or Cloudflare Tunnel; **Settings → MCP & remote agents** with Local/Remote mode, automatic `tailscale serve --https=8443` link, copy URL/token/command and a full localized ES/EN prompt (MCP + sync), plus global agent control. |
| **Desktop** (`av-app`) | Onboarding/unlock, Overview with local health, search/filters, detail with user-only reveal, favorite, edit/delete with confirmation, creation of the 6 item types, TOTP with countdown, **generator** (passwords and passphrases), **command palette (Ctrl+K)**, **automatic site icons** (direct favicon fetch with local cache and monogram fallback), **smart autofill** in browsers and apps (**Autofill** button, contextual picker and `Ctrl+Shift+L` global shortcut on Windows with UI Automation username/password field verification and direct insertion without clipboard; on macOS/Linux use the copy buttons), **system tray**, **Settings** with master password change, **agent approval** modal with scoped permissions, **Agent Activity** screen with history and grants, and a **Spanish/English UI** automatically detected from the OS language (with a manual selector in the sidebar). |
| **CLI** (`av-cli`) | `av` binary: `status`, `lock`, `generate`, `doctor`, `mcp-config`, `import`, `export`, `change-password`, `sync`, `sync-config`. No passwords on the command line. |
| **Zero-knowledge sync** (`av-sync`, `av-relay`) | Private local relay (`agentvault-relay`) or behind Cloudflare Tunnel; only the encrypted `.avault` travels, with optimistic ETags, bearer token and client-side merge by timestamp, trash and tombstones. Auto-sync and button in Settings. |
| **Local automation** (`xtask`) | `cargo xtask ci` (fmt + clippy + tests), `dev` and `release` profiles, optional hooks. No GitHub Actions. |
| **Documentation** | README (ES/EN/ZH), security, MCP, contributing, changelog, license and issue/PR templates. |

Included in `0.2.2`: 1PUX import, CSV mapping wizard in the UI, trash with TTL, configurable auto-lock, theme/motion preferences, full text editing with cursor, selection and copy/paste, native accessibility, UI tests, OS keychain, direct insertion on Windows/macOS/Linux X11, zero-knowledge sync through a **private local relay** or **Cloudflare Tunnel**, optional remote MCP over Tailscale/Cloudflare, automatic site icons, defense-in-depth output redaction, system tray and **smart autofill** in browsers and apps.

---

## Installation (release `0.2.2`)

- **Windows (per-user installer, no admin)**: `AgentVault-Setup-0.2.2.exe`. Installs `agentvault.exe`, `agentvault-mcp.exe`, `agentvault-relay.exe` and `av.exe` into `%LOCALAPPDATA%\Programs\AgentVault`, with shortcuts and an uninstaller. Built with NSIS.
- **Windows portable**: `AgentVault-0.2.2-windows-x64.zip` to run the `.exe` files directly without installing.
- **Linux x64**: `AgentVault-0.2.2-linux-x64.tar.gz` with `agentvault`, `agentvault-mcp`, `agentvault-relay` and `av` (built on Debian bookworm, glibc). For the GUI install GPUI's native dependencies (Wayland/X11, `libxkbcommon`, `fontconfig`, `freetype`, `libvulkan1`); you can also build from source with `cargo xtask release`.
- **Integrity**: every published artifact is accompanied by `SHA256SUMS.txt`.
- The project does not use code signing or external audits: SmartScreen may warn when opening the `.exe`; the code is open and verifiable.

## Quick start

### Requirements

- Stable Rust **1.90+** (`rustup show`).
- **Windows**: Visual Studio Build Tools with *Desktop development with C++* and Windows SDK.
- **macOS / Linux**: GPUI native dependencies for your system.

### Build and run

```sh
cargo xtask dev       # development: build and open the app (fast dev profile)
cargo xtask build     # build av-app + agentvault-mcp + av with the dev profile
cargo xtask release   # official build: optimized, thin LTO, stripped
```

| Profile | Use | Configuration |
| --- | --- | --- |
| `dev` | Fast iteration and testing | `debug = 1`, incremental, app code unoptimized; dependencies (GPUI, crypto, MCP) at `opt-level = 2`. |
| `release` | Daily use / distribution | `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`. |

```sh
cargo xtask mcp       # run the MCP server over stdio
cargo xtask ci        # local CI: fmt-check + clippy -D warnings + tests
cargo xtask help      # list all commands
```

### UI language

The app detects the system language at startup (`es` / `en`; any other language falls back to English). You can force it with `AGENTVAULT_LANG=es` or `AGENTVAULT_LANG=en`, or switch it live using the language button in the sidebar / compact rail.

Resulting binaries in `target/debug/` (or `target/release/`):

- `agentvault` / `agentvault.exe` — desktop application.
- `agentvault-mcp` / `agentvault-mcp.exe` — stdio MCP server.
- `av` / `av.exe` — local CLI.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Open/close command palette |
| `Ctrl+L` | Lock the vault |
| `/` | Focus search |
| `Ctrl+Enter` | Save in the item editor |
| `Ctrl+Shift+L` | Autofill the focused form after verifying username and password fields (Windows) |
| `Esc` | Close overlay, clear search or deny agent request |
| `Enter` | Allow agent request once (when approval modal is active) |
| `Ctrl+Enter` | Allow agent request for 1 minute (scoped grant) |

### `av` CLI

```sh
av status [--json]
av lock [--json]
av generate --length 24
av generate --passphrase --words 6
av doctor
av mcp-config [--vault PATH]
av import bitwarden-json export.json [--vault PATH] [--password-stdin]
av import 1password-csv 1password.csv [--vault PATH] [--password-stdin]
av export json backup.json --vault PATH [--force] [--password-stdin]
av change-password --vault PATH
```

The master password is never accepted as an argument: it is prompted without echo or read from stdin with `--password-stdin`.

### Local and remote MCP

The `agentvault-mcp` binary speaks MCP over stdio and connects to AgentVault Desktop through the user's local endpoint (named pipe on Windows, Unix socket on macOS/Linux). In **Local** mode there are no TCP/HTTP ports. For remote agents (Muse, Rockbot, etc.) enable **Settings → MCP & remote agents → Remote**: the app starts Streamable HTTP on `127.0.0.1:8788/mcp` with a bearer token, can automatically create the Tailscale link (`tailscale serve --https=8443`) and generates a complete prompt in the active language for the agent (setup, security and sync). You can also publish the port with `cloudflared tunnel --url http://127.0.0.1:8788` or run `agentvault-mcp --http` with `AGENTVAULT_MCP_TOKEN` (see [`docs/MCP.md`](docs/MCP.md)).

```json
{
  "mcpServers": {
    "agentvault": {
      "type": "http",
      "url": "https://your-host.tailnet.ts.net:8443/mcp",
      "headers": { "Authorization": "Bearer <TOKEN>" }
    }
  }
}
```

```json
{
  "mcpServers": {
    "agentvault": {
      "command": "C:/path/to/AgentVault/target/debug/agentvault-mcp.exe",
      "args": ["--stdio"],
      "env": {
        "AGENTVAULT_PATH": "C:/Users/your_user/AppData/Roaming/AgentVault/vault.avault",
        "AGENTVAULT_AGENT_NAME": "My agent"
      }
    }
  }
}
```

Bridge guarantees:

- `search_items` / `list_items` / `get_item` / `vault_health` only return metadata and aggregates; **secret fields in `get_item` are always `null`**.
- `use_secret` asks the app to **insert directly** a field (`action: "type"` by default) into the last focused external window, without using the clipboard. The app shows an approval modal with agent, item, field, reason and target window; if approved, it focuses the window, types the value with Unicode events and answers the agent only with `{ id, field, action, clipboard_clear_seconds }`.
- `action: "clipboard"` remains available as an explicit fallback: copies the value and clears it after 20 s. Direct insertion is implemented on Windows (`SendInput`), macOS (`osascript` + Accessibility + `enigo`) and Linux X11 (`_NET_ACTIVE_WINDOW` + `enigo`); on Wayland without XWayland it returns a clear error and the user can explicitly approve the clipboard.
- `totp` is used by requesting `use_secret` with `field: "totp"`; the current code is inserted/copied without reaching the agent.
- Temporary grants last 60 s and are scoped to **agent + item + field + action + target window**. They are revoked when the vault locks or from **Agent Activity**. In the modal, `Enter` allows once and `Ctrl+Enter` grants the 1-minute permission; buttons exist for both options.
- Everything is logged to `vault.audit.jsonl` (timestamp, client, tool, item id, result; never secret values).

The full contract is in [`docs/MCP.md`](docs/MCP.md).

---

## Branch flow and local CI

- `main`: stable, only receives integrations through **PRs from `dev`**.
- `dev`: integration and daily development.
- Temporary branches (`feat/…`, `fix/…`, `docs/…`, `chore/…`) are deleted after integration.
- **100% local CI**: `cargo xtask ci`, scripts in `scripts/` and optional hooks in `.githooks/`. **There are no GitHub Actions workflows** and no GitHub minutes consumption.

Operational details in [`CONTRIBUTING.md`](CONTRIBUTING.md).

---

## Repository map

```text
AgentVault/
├── README.md                  # Spanish
├── README.en.md               # English
├── README.zh-CN.md            # Simplified Chinese
├── CONTRIBUTING.md
├── CHANGELOG.md
├── LICENSE                    # MIT
├── THIRD_PARTY_NOTICES.md
├── Cargo.toml                 # Rust workspace + dev/release profiles
├── crates/
│   ├── av-core/               # domain, crypto, v2 format, TOTP, generators, import/export
│   ├── av-ipc/                # local IPC contract and transport
│   ├── av-mcp/                # stdio MCP server (agentvault-mcp)
│   ├── av-app/                # GPUI desktop application (agentvault)
│   ├── av-cli/                # local CLI (av)
│   ├── av-sync/               # encrypted sync protocol and client
│   └── av-relay/              # private local relay (agentvault-relay)
├── xtask/                     # local automation: dev, release, ci, hooks
├── assets/
│   ├── branding/              # SVG/PNG/ICO logo, wordmark, banner, aurora background
│   ├── fonts/geist/           # Geist + Geist Mono (SIL OFL 1.1)
│   └── icons/                 # tintable SVG icon set
├── docs/
│   ├── SECURITY.md
│   ├── MCP.md
│   └── SYNC.md
├── packaging/                 # per-user NSIS installer and winget manifests
├── scripts/                   # local entrypoints (sh + PowerShell)
├── .githooks/                 # optional local pre-commit and pre-push hooks
└── .github/                   # issue and PR templates (no workflows)
```

---

## Documentation

- [`docs/SECURITY.md`](docs/SECURITY.md) — threat model and cryptographic specification (including zero-knowledge sync).
- [`docs/MCP.md`](docs/MCP.md) — agent integration, tools and permissions.
- [`docs/SYNC.md`](docs/SYNC.md) — private local relay, Cloudflare Tunnel, API, conflicts and limits.
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — branch flow, local CI and contribution guide.
- [`README.md`](README.md) / [`README.zh-CN.md`](README.zh-CN.md) — Spanish and Simplified Chinese README editions.
- [`CHANGELOG.md`](CHANGELOG.md) — change history.
- [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) — fonts, BIP-39 wordlist and licenses.
- [`LICENSE`](LICENSE) — MIT license.

---

## Security and license

See [`docs/SECURITY.md`](docs/SECURITY.md). Summary: authenticated encryption, memory-hard KDF, DEK wrapped by a KEK, zeroized secrets, atomic writes, never logged, and agents that **cannot receive secrets**: they can only request `use_secret` with human approval and a TTL. Architecture, development plan and internal decisions are kept outside the public repository to avoid exposing operational documentation; code and the security/MCP/contributing guides are public.

**MIT License** (`LICENSE`). Free and open-source project: contributions, issues and improvements are welcome. No code signing or external audits are planned; security is documented and validated locally with tests and community review.

### Zero-knowledge sync

Sync is optional: AgentVault syncs only the encrypted `.avault` file against a **private local relay** or a **Cloudflare Tunnel** pointing to that relay. The relay never receives the master password or keys; it only stores ciphertext and version/etag metadata. Offline changes are merged client-side per item (newest timestamp wins, including trash and tombstones) and uploaded with optimistic `If-Match`.

```bash
# Terminal 1: private local relay with token
AGENTVAULT_RELAY_TOKEN="$(openssl rand -hex 32)" target/debug/agentvault-relay --bind 127.0.0.1:8787

# Terminal 2: configure the client and sync
av sync-config --relay http://127.0.0.1:8787 --auto-sync
printf '%s' "$AGENTVAULT_RELAY_TOKEN" | av sync-config --token-stdin
av sync
```

When exposing it beyond loopback through Cloudflare Tunnel, always set a bearer token and preferably Cloudflare Access. Full guide: [`docs/SYNC.md`](docs/SYNC.md). In the app: **Settings → Sync** enables it, schedules it every minute and runs it manually.
