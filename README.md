<div align="center">
  <img src="assets/branding/agentvault-banner.png" alt="AgentVault — Tu bóveda. Para ti y para tus agentes." width="880">
</div>

# AgentVault

**Bóveda de contraseñas y secretos local-first, zero-knowledge y Agent-First.**
Aplicación de escritorio nativa en **Rust + GPUI**, con un **servidor MCP local** para que tus agentes consulten y usen la bóveda únicamente bajo permisos explícitos.

> **Estado: `0.1.0` · fundación técnica.** Alpha privada, sin auditoría externa de seguridad. No uses todavía la única copia de credenciales críticas.

---

## Por qué AgentVault

Toma lo mejor de los gestores clásicos y añade una capa que ninguno tiene de serie:

| Inspiración | Qué incorpora AgentVault |
| --- | --- |
| **1Password** | Experiencia premium, jerarquía visual calmada, salud de la bóveda, generador y flujo de desbloqueo cuidado. |
| **Bitwarden** | Espíritu local-first y abierto, portabilidad de datos, tipos de elemento claros y modelo de permisos explícito. |
| **Agent-First** | Servidor **MCP local** (stdio) con política de mínimos privilegios, aprobaciones temporales y auditoría de accesos. |

Principios de diseño:

1. **Zero-knowledge real**: la contraseña maestra nunca sale del dispositivo; el archivo en disco solo guarda header KDF + ciphertext autenticado.
2. **Local-first**: sin nube, sin telemetría, sin cuentas. El binario es autocontenido.
3. **Agent-First con freno de mano**: por defecto los agentes solo pueden consultar metadatos; revelar un secreto exige aprobación explícita y caducidad.
4. **Rendimiento y calma visual**: GPUI renderiza en GPU; animaciones sutiles, movimiento reducido respetado y foco en legibilidad.

---

## Estado actual (fundación `0.1.0`)

| Área | Incluido en esta base |
| --- | --- |
| **Núcleo cifrado** (`av-core`) | Formato `.avault` versionado, Argon2id (64 MiB, 3 pasadas, 4 hilos), XChaCha20-Poly1305, AAD de cabecera, escritura atómica, CRUD, búsqueda de metadatos, generador CSPRNG, `SecretString` con `Debug` redactado y zeroize. |
| **Protocolo local** (`av-ipc`) | Contrato newline-delimited JSON, scopes de agente, política por defecto (solo metadatos), límites de frame y endpoint por usuario. |
| **MCP local** (`av-mcp`) | Servidor stdio sobre `rmcp 3.14` (protocolo MCP actual + clientes legacy). Herramientas activas: `vault_status` y `generate_password`. |
| **Desktop** (`av-app`) | UI GPUI con onboarding, desbloqueo, panel **Resumen** (salud local + acceso de agentes + config MCP copiable), búsqueda, filtros, detalle con revelado/copiado seguro, alta de accesos, **command palette (Ctrl+K)**, layout responsive (rail compacto, tarjetas 2×2, detalle apilado), tipografía **Geist** embebida y titlebar integrada con icono propio en Windows. |
| **Automatización local** (`xtask`) | `cargo xtask ci` (fmt + clippy + tests), hooks de Git opcionales, perfiles `dev` rápido y `release` oficial. Sin GitHub Actions. |
| **Documentación** | `PLAN.md`, `AGENTS.md`, arquitectura, seguridad, diseño, MCP, ADRs, plantillas de issue/PR y guía de contribución. |

Lo que **aún no** está implementado (ver [`PLAN.md`](PLAN.md)): puente IPC entre app y MCP para buscar/revelar secretos, edición/borrado completo en UI, TOTP, import/export, auditoría de salud, CLI `av`, keychain/biometría y empaquetado firmado.

---

## Inicio rápido

### Requisitos

- Rust estable **1.90+** (`rustup show`).
- **Windows**: Visual Studio Build Tools con *Desktop development with C++* y Windows SDK (GPUI usa Win32 + Direct3D 11 + DirectWrite).
- **macOS / Linux**: dependencias nativas de GPUI para tu sistema.

### Dos formas de construir

```sh
cargo xtask dev       # desarrollo: compila y abre la app (perfil dev rápido)
cargo xtask build     # compila av-app en perfil dev
cargo xtask release   # build oficial: optimizado, LTO thin, stripped
```

| Perfil | Uso | Configuración |
| --- | --- | --- |
| `dev` | Iterar y probar rápido | `debug = 1`, incremental, código de app sin optimizar; dependencias (GPUI, cripto, MCP) a `opt-level = 2` para que la UI vaya fluida mientras la app recompila en segundos. |
| `release` | Aplicación oficial | `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`. |

```sh
cargo xtask mcp       # ejecuta el servidor MCP por stdio
cargo xtask ci        # CI local: fmt-check + clippy -D warnings + tests
cargo xtask help      # lista todos los comandos
```

### Atajos de teclado

| Atajo | Acción |
| --- | --- |
| `Ctrl+K` | Abrir/cerrar command palette (comandos y búsqueda de accesos) |
| `Ctrl+L` | Bloquear la bóveda |
| `/` | Enfocar la búsqueda |
| `Ctrl+Enter` | Guardar en el modal de nuevo acceso |
| `Esc` | Cerrar modal/palette, limpiar búsqueda o descartar error |

> Si `cargo` no está en tu `PATH` (instalación de rustup sin reiniciar la terminal), añade `~/.cargo/bin` o invoca la ruta completa (`~/.cargo/bin/cargo xtask ci`). Los scripts de `scripts/` y los hooks de `.githooks/` ya buscan `~/.cargo/bin` como alternativa.

### MCP local

El binario `agentvault-mcp` habla MCP por stdio (sin puertos ni red). Configúralo en tu cliente MCP:

```json
{
  "mcpServers": {
    "agentvault": {
      "command": "C:/ruta/a/AgentVault/target/debug/agentvault-mcp.exe",
      "args": ["--stdio"],
      "env": {
        "AGENTVAULT_PATH": "C:/Users/tu_usuario/AppData/Roaming/AgentVault/vault.avault"
      }
    }
  }
}
```

Herramientas activas en esta base: `vault_status` y `generate_password`. El contrato de permisos y el roadmap de herramientas están en [`docs/MCP.md`](docs/MCP.md).

---

## Flujo de ramas y CI local

- `main`: estable, solo recibe integraciones mediante **PR desde `dev`**.
- `dev`: integración y desarrollo diario. Se trabaja aquí, se hace push a `dev` y se abre PR `dev → main`.
- Ramas temporales (`feat/…`, `fix/…`, `docs/…`, `chore/…`) viven lo mínimo; tras integrar una PR se **eliminan ramas temporales y worktrees** y se sincronizan `main` y `dev`.
- **CI 100 % local**: `cargo xtask ci`, scripts en `scripts/` y hooks opcionales en `.githooks/` (`scripts/install-hooks.ps1` o `.sh`). **No hay workflows de GitHub Actions** ni consumo de minutos en GitHub.

Detalle operativo, comandos de limpieza post-merge y convenciones en [`CONTRIBUTING.md`](CONTRIBUTING.md).

---

## Mapa del repositorio

```text
AgentVault/
├── AGENTS.md                  # contrato operativo para agentes que desarrollan el repo
├── PLAN.md                    # plan maestro, fases, backlog, riesgos y criterios de done
├── README.md
├── CONTRIBUTING.md
├── CHANGELOG.md
├── Cargo.toml                 # workspace Rust + perfiles dev/release
├── crates/
│   ├── av-core/               # dominio, cripto, formato .avault, sesión, generador
│   ├── av-ipc/                # contrato IPC local (app ↔ MCP/CLI)
│   ├── av-mcp/                # servidor MCP stdio (agentvault-mcp)
│   └── av-app/                # aplicación GPUI (agentvault)
├── xtask/                     # automatización local: dev, release, ci, hooks
├── assets/
│   ├── branding/              # logo SVG/PNG/ICO, wordmark, banner, fondo aurora
│   ├── fonts/geist/           # Geist + Geist Mono (SIL OFL 1.1) y licencia
│   └── icons/                 # iconografía SVG tintable
├── docs/
│   ├── ARCHITECTURE.md
│   ├── DESIGN.md
│   ├── SECURITY.md
│   ├── MCP.md
│   ├── BRAND.md
│   └── decisions/             # ADRs fechados
├── scripts/                   # entrypoints locales (sh + PowerShell)
├── .githooks/                 # pre-commit y pre-push locales (opt-in)
└── .github/                   # plantillas de issues y PR (sin workflows)
```

---

## Documentación

- [`PLAN.md`](PLAN.md) — visión, fases, backlog, métricas y riesgos.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — arquitectura, crateras, IPC y flujos.
- [`docs/SECURITY.md`](docs/SECURITY.md) — modelo de amenazas y especificación criptográfica.
- [`docs/MCP.md`](docs/MCP.md) — integración de agentes, herramientas y permisos.
- [`docs/DESIGN.md`](docs/DESIGN.md) — sistema de diseño, tokens, pantallas y movimiento.
- [`docs/BRAND.md`](docs/BRAND.md) — identidad, logo y uso de marca.
- [`docs/decisions/`](docs/decisions/) — decisiones de arquitectura (ADRs).
- [`AGENTS.md`](AGENTS.md) — reglas para agentes que trabajen en el repositorio.
- [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) — fuentes Geist y licencias de recursos incluidos.

---

## Seguridad

Consulta [`docs/SECURITY.md`](docs/SECURITY.md). Resumen: cifrado autenticado, KDF memory-hard, secretos zeroizados y redactados, escrituras atómicas, secretos nunca en logs y puente MCP con permisos explícitos. **Proyecto privado; licencia pendiente de decisión.**
