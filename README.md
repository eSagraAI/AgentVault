<div align="center">
  <img src="assets/branding/agentvault-banner.png" alt="AgentVault — Tu bóveda. Para ti y para tus agentes." width="880">
</div>

# AgentVault

**Bóveda de contraseñas y secretos local-first, zero-knowledge y Agent-First.**
Aplicación de escritorio nativa en **Rust + GPUI**, con un **servidor MCP local** para que tus agentes consulten la bóveda y pidan usar secretos **sin verlos nunca**.

> **Estado: `0.1.0` · alpha abierta.** Proyecto open source bajo licencia MIT. Está en desarrollo activo: no lo uses todavía como única copia de credenciales críticas.

---

## Por qué AgentVault

Toma lo mejor de los gestores clásicos y añade una capa de agentes con un invariante fuerte: **los agentes nunca reciben contraseñas, API keys, códigos TOTP, notas ni claves privadas**.

| Inspiración | Qué incorpora AgentVault |
| --- | --- |
| **1Password** | Experiencia premium, jerarquía visual calmada, salud de la bóveda, generador completo, TOTP con cuenta atrás y flujo de desbloqueo cuidado. |
| **Bitwarden** | Espíritu local-first y abierto, portabilidad de datos, tipos de elemento claros, import/export y modelo de permisos explícito. |
| **Agent-First** | Servidor **MCP local** (stdio) donde los agentes leen metadatos, buscan, consultan salud y piden `use_secret` para que la app copie o inserte un secreto tras aprobación humana y TTL. |

Principios de diseño:

1. **Zero-knowledge real**: la contraseña maestra nunca sale del dispositivo; el archivo en disco solo guarda header KDF + DEK envuelta + ciphertext autenticado.
2. **Los agentes no ven secretos**: `get_item` devuelve siempre los campos secretos redactados. `use_secret` solo copia/inserta en nombre del usuario y devuelve una confirmación sin valor.
3. **Local-first**: sin nube, sin telemetría, sin cuentas. El binario es autocontenido.
4. **Aprobación con freno de mano**: usar un secreto exige aprobación visible en la app, permiso temporal y registro local de auditoría.
5. **Rendimiento y calma visual**: GPUI renderiza en GPU; animaciones sutiles, movimiento reducido y foco en legibilidad.

---

## Estado actual (`0.1.0`)

| Área | Incluido |
| --- | --- |
| **Núcleo cifrado** (`av-core`) | Formato `.avault` v2 con **DEK aleatoria envuelta por KEK** (Argon2id 64 MiB/3/4), XChaCha20-Poly1305, AAD vinculada a cabecera y clave envuelta, escritura atómica, CRUD, cambio de contraseña maestra sin re-cifrar la bóveda, `SecretString` redactado y zeroize. |
| **Herramientas** (`av-core`) | Generador de contraseñas CSPRNG, generador de passphrases con wordlist BIP-39 embebida, TOTP RFC 6238 (SHA-1/256/512), informe de salud local, import/export JSON/CSV, Bitwarden JSON/CSV y 1Password CSV. |
| **Protocolo local** (`av-ipc`) | Contrato newline-delimited JSON, handshake, scopes (`vault_status`, `vault_search`, `secret_use`, `vault_write`), transporte local (named pipe en Windows / Unix socket) y DTOs que **nunca incluyen secretos**. |
| **MCP local** (`av-mcp`) | Servidor stdio sobre `rmcp 3.14`. Herramientas: `vault_status`, `search_items`, `list_items`, `get_item` (siempre redactado), `use_secret` (aprobación + portapapeles, sin valor), `vault_health`, `generate_password`, `generate_passphrase`. |
| **Desktop** (`av-app`) | Onboarding/desbloqueo, Resumen con salud local, búsqueda/filtros, detalle con revelado solo para el usuario, favorito, edición/borrado con confirmación, alta de los 6 tipos, TOTP con cuenta atrás, **generador** (contraseñas y frases), **command palette (Ctrl+K)**, **Ajustes** con cambio de contraseña maestra, modal de **aprobación de agentes** y pantalla **Actividad de agentes** con historial, grants y toggle de acceso. |
| **CLI** (`av-cli`) | Binario `av`: `status`, `lock`, `generate`, `doctor`, `mcp-config`, `import`, `export`, `change-password`. Sin contraseñas por argumento. |
| **Automatización local** (`xtask`) | `cargo xtask ci` (fmt + clippy + tests), perfiles `dev` y `release`, hooks opcionales. Sin GitHub Actions. |
| **Documentación** | README, seguridad, MCP, contribución, changelog, licencia y plantillas de issue/PR. |

Pendiente para próximas versiones: import 1PUX, asistente de mapeo CSV en UI, papelera con TTL, auto-bloqueo configurable, preferencias de tema/movimiento, accesibilidad nativa, tests de UI, keychain del SO, empaquetado de escritorio y sync opcional.

---

## Inicio rápido

### Requisitos

- Rust estable **1.90+** (`rustup show`).
- **Windows**: Visual Studio Build Tools con *Desktop development with C++* y Windows SDK.
- **macOS / Linux**: dependencias nativas de GPUI para tu sistema.

### Construir y ejecutar

```sh
cargo xtask dev       # desarrollo: compila y abre la app (perfil dev rápido)
cargo xtask build     # compila av-app + agentvault-mcp + av en perfil dev
cargo xtask release   # build oficial: optimizado, LTO thin, stripped
```

| Perfil | Uso | Configuración |
| --- | --- | --- |
| `dev` | Iterar y probar rápido | `debug = 1`, incremental, código de app sin optimizar; dependencias (GPUI, cripto, MCP) a `opt-level = 2`. |
| `release` | Uso diario / distribución | `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`. |

```sh
cargo xtask mcp       # ejecuta el servidor MCP por stdio
cargo xtask ci        # CI local: fmt-check + clippy -D warnings + tests
cargo xtask help      # lista todos los comandos
```

Binarios resultantes en `target/debug/` (o `target/release/`):

- `agentvault` / `agentvault.exe` — aplicación de escritorio.
- `agentvault-mcp` / `agentvault-mcp.exe` — servidor MCP stdio.
- `av` / `av.exe` — CLI local.

### Atajos de teclado

| Atajo | Acción |
| --- | --- |
| `Ctrl+K` | Abrir/cerrar command palette |
| `Ctrl+L` | Bloquear la bóveda |
| `/` | Enfocar la búsqueda |
| `Ctrl+Enter` | Guardar en el editor de elementos |
| `Esc` | Cerrar overlay, cancelar búsqueda o denegar solicitud de agente |
| `Enter` | Permitir solicitud de agente (cuando el modal de aprobación está activo) |

### CLI `av`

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

La contraseña maestra nunca se acepta por argumento: se pide en consola sin eco o se lee de stdin con `--password-stdin`.

### MCP local

El binario `agentvault-mcp` habla MCP por stdio y se conecta a AgentVault Desktop por el endpoint local del usuario (named pipe en Windows, Unix socket en macOS/Linux). **No hay puertos TCP/HTTP.**

```json
{
  "mcpServers": {
    "agentvault": {
      "command": "C:/ruta/a/AgentVault/target/debug/agentvault-mcp.exe",
      "args": ["--stdio"],
      "env": {
        "AGENTVAULT_PATH": "C:/Users/tu_usuario/AppData/Roaming/AgentVault/vault.avault",
        "AGENTVAULT_AGENT_NAME": "Mi agente"
      }
    }
  }
}
```

Garantías del puente:

- `search_items` / `list_items` / `get_item` / `vault_health` solo devuelven metadatos y agregados; **los campos secretos de `get_item` siempre valen `null`**.
- `use_secret` solicita copiar (o en el futuro insertar) un campo concreto al portapapeles del usuario. La app muestra un modal con agente, elemento, campo y motivo; si apruebas, copia el valor, lo borra a los 20 s y responde al agente solo con `{ id, field, action, clipboard_clear_seconds }`.
- `totp` se usa pidiendo `use_secret` con `field: "totp"`; el código actual se copia sin viajar al agente.
- Los grants temporales (60 s) se revocan al bloquear la bóveda o desde **Actividad de agentes**.
- Todo queda registrado en `vault.audit.jsonl` (timestamp, cliente, tool, item id, resultado; nunca valores secretos).

El contrato completo está en [`docs/MCP.md`](docs/MCP.md).

---

## Flujo de ramas y CI local

- `main`: estable, solo recibe integraciones mediante **PR desde `dev`**.
- `dev`: integración y desarrollo diario.
- Ramas temporales (`feat/…`, `fix/…`, `docs/…`, `chore/…`) se borran tras integrar.
- **CI 100 % local**: `cargo xtask ci`, scripts en `scripts/` y hooks opcionales en `.githooks/`. **No hay workflows de GitHub Actions** ni consumo de minutos en GitHub.

Detalle operativo en [`CONTRIBUTING.md`](CONTRIBUTING.md).

---

## Mapa del repositorio

```text
AgentVault/
├── README.md
├── CONTRIBUTING.md
├── CHANGELOG.md
├── LICENSE                    # MIT
├── THIRD_PARTY_NOTICES.md
├── Cargo.toml                 # workspace Rust + perfiles dev/release
├── crates/
│   ├── av-core/               # dominio, cripto, formato v2, TOTP, generadores, import/export
│   ├── av-ipc/                # contrato y transporte IPC local
│   ├── av-mcp/                # servidor MCP stdio (agentvault-mcp)
│   ├── av-app/                # aplicación GPUI (agentvault)
│   └── av-cli/                # CLI local (av)
├── xtask/                     # automatización local: dev, release, ci, hooks
├── assets/
│   ├── branding/              # logo SVG/PNG/ICO, wordmark, banner, fondo aurora
│   ├── fonts/geist/           # Geist + Geist Mono (SIL OFL 1.1)
│   └── icons/                 # iconografía SVG tintable
├── docs/
│   ├── SECURITY.md
│   └── MCP.md
├── scripts/                   # entrypoints locales (sh + PowerShell)
├── .githooks/                 # pre-commit y pre-push locales (opt-in)
└── .github/                   # plantillas de issues y PR (sin workflows)
```

---

## Documentación

- [`docs/SECURITY.md`](docs/SECURITY.md) — modelo de amenazas y especificación criptográfica.
- [`docs/MCP.md`](docs/MCP.md) — integración de agentes, herramientas y permisos.
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — flujo de ramas, CI local y guía de contribución.
- [`CHANGELOG.md`](CHANGELOG.md) — historial de cambios.
- [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) — fuentes, wordlist BIP-39 y licencias.
- [`LICENSE`](LICENSE) — licencia MIT.

---

## Seguridad y licencia

Consulta [`docs/SECURITY.md`](docs/SECURITY.md). Resumen: cifrado autenticado, KDF memory-hard, DEK envuelta por KEK, secretos zeroizados, escrituras atómicas, nunca en logs y agentes que **no pueden recibir secretos**: solo pedir `use_secret` con aprobación humana y TTL. La arquitectura, el plan de desarrollo y las decisiones internas se mantienen fuera del repositorio público para no exponer documentación operativa; el código y las guías de seguridad/MCP/contribución son públicos.

**Licencia MIT** (`LICENSE`). Proyecto gratuito y open source: las contribuciones, issues y mejoras son bienvenidas. No hay firmas de código ni auditorías externas planificadas; la seguridad se documenta y se valida en local con tests y revisión comunitaria.
