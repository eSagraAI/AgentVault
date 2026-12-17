<div align="center">
  <img src="assets/branding/agentvault-banner-es.png" alt="AgentVault — Tu bóveda. Para ti y para tus agentes." width="880">
</div>

<div align="center">
  <a href="https://cdn.jsdelivr.net/gh/eSagraAI/AgentVault@main/assets/video/agentvault-launch.mp4">
    <img src="assets/video/agentvault-launch-poster.jpg" alt="Vídeo de lanzamiento de AgentVault (40 s)" width="880">
  </a>
  <br>
  <a href="https://cdn.jsdelivr.net/gh/eSagraAI/AgentVault@main/assets/video/agentvault-launch.mp4"><strong>▶ Ver el vídeo de lanzamiento (40 s)</strong></a>
</div>

# AgentVault

**Español** · [English](README.en.md) · [简体中文](README.zh-CN.md)

**Bóveda de contraseñas y secretos local-first, zero-knowledge y Agent-First.**
Aplicación de escritorio nativa en **Rust + GPUI**, con un **servidor MCP local** para que tus agentes consulten la bóveda y pidan usar secretos **sin verlos nunca**.

> **Estado: `0.2.2` · alpha abierta.** Proyecto open source bajo licencia MIT. Está en desarrollo activo: no lo uses todavía como única copia de credenciales críticas.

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

## Estado actual (`0.2.2`)

| Área | Incluido |
| --- | --- |
| **Núcleo cifrado** (`av-core`) | Formato `.avault` v2 con **DEK aleatoria envuelta por KEK** (Argon2id 64 MiB/3/4), XChaCha20-Poly1305, AAD vinculada a cabecera y clave envuelta, escritura atómica, CRUD, cambio de contraseña maestra sin re-cifrar la bóveda, `SecretString` redactado y zeroize. |
| **Herramientas** (`av-core`) | Generador de contraseñas CSPRNG, generador de passphrases con wordlist BIP-39 embebida, TOTP RFC 6238 (SHA-1/256/512), informe de salud local, import/export JSON/CSV, Bitwarden JSON/CSV y 1Password CSV. |
| **Protocolo local** (`av-ipc`) | Contrato newline-delimited JSON, handshake, scopes (`vault_status`, `vault_search`, `secret_use`, `vault_write`), transporte local (named pipe en Windows / Unix socket) y DTOs que **nunca incluyen secretos**. |
| **MCP local** (`av-mcp`) | Servidor stdio sobre `rmcp 3.14`. Herramientas: `vault_status`, `search_items`, `list_items`, `get_item` (siempre redactado), `use_secret` (aprobación + inserción directa o portapapeles, sin valor), `vault_health`, `generate_password`, `generate_passphrase`. |
| **MCP remoto** (`av-mcp`) | Streamable HTTP en `127.0.0.1:8788/mcp` con token Bearer obligatorio para agentes como Muse o Rockbot vía Tailscale o Cloudflare Tunnel; **Ajustes → MCP y agentes remotos** con modo Local/Remoto, creación automática de enlace `tailscale serve --https=8443`, copia de URL/token/comando y un prompt completo ES/EN (MCP + sync) y control global de agentes. |
| **Desktop** (`av-app`) | Onboarding/desbloqueo, Resumen con salud local, búsqueda/filtros, detalle con revelado solo para el usuario, favorito, edición/borrado con confirmación, alta de los 6 tipos, TOTP con cuenta atrás, **generador** (contraseñas y frases), **command palette (Ctrl+K)**, **iconos automáticos de sitios** (favicon directo con caché local y monogramas de respaldo), **autocompletado inteligente** en navegador y apps (botón **Autocompletar**, selector contextual y atajo global `Ctrl+Shift+L` en Windows con verificación de campo usuario/contraseña por UI Automation e inserción directa sin portapapeles; en macOS/Linux usa los botones de copiar), **bandeja del sistema**, **Ajustes** con cambio de contraseña maestra, modal de **aprobación de agentes** con permisos acotados, pantalla **Actividad de agentes** con historial y grants, e **interfaz en español e inglés** detectada automáticamente por el idioma del sistema (con selector manual en la barra lateral). |
| **CLI** (`av-cli`) | Binario `av`: `status`, `lock`, `generate`, `doctor`, `mcp-config`, `import`, `export`, `change-password`, `sync`, `sync-config`. Sin contraseñas por argumento. |
| **Sync zero-knowledge** (`av-sync`, `av-relay`) | Relay local privado (`agentvault-relay`) o detrás de Cloudflare Tunnel; solo viaja el `.avault` cifrado con ETag optimista, token bearer y merge en cliente por timestamp, papelera y tombstones. Auto-sync y botón en Ajustes. |
| **Automatización local** (`xtask`) | `cargo xtask ci` (fmt + clippy + tests), perfiles `dev` y `release`, hooks opcionales. Sin GitHub Actions. |
| **Documentación** | README, seguridad, MCP, contribución, changelog, licencia y plantillas de issue/PR. |

Incluido en `0.2.2`: import 1PUX, asistente de mapeo CSV en UI, papelera con TTL, auto-bloqueo configurable, preferencias de tema/movimiento, edición de texto completa con cursor, selección y copiar/pegar, accesibilidad nativa, tests de UI, keychain del SO, inserción directa en Windows/macOS/Linux X11, sync zero-knowledge mediante **relay local privado** o **Cloudflare Tunnel**, MCP remoto opcional con Tailscale/Cloudflare, iconos automáticos de sitios, redacción defensiva de salida, bandeja del sistema y **autocompletado inteligente** en navegador y apps.

---

## Instalación (release `0.2.2`)

- **Windows (instalador por usuario, sin admin)**: `AgentVault-Setup-0.2.2.exe`. Instala `agentvault.exe`, `agentvault-mcp.exe`, `agentvault-relay.exe` y `av.exe` en `%LOCALAPPDATA%\Programs\AgentVault`, con accesos directos y desinstalador. Generado con NSIS.
- **Windows portable**: `AgentVault-0.2.2-windows-x64.zip` para ejecutar los `.exe` directamente sin instalar.
- **Linux x64**: `AgentVault-0.2.2-linux-x64.tar.gz` con `agentvault`, `agentvault-mcp`, `agentvault-relay` y `av` (compilado en Debian bookworm, glibc). Para la GUI instala las dependencias nativas de GPUI (Wayland/X11, `libxkbcommon`, `fontconfig`, `freetype`, `libvulkan1`); también puedes compilar desde código con `cargo xtask release`.
- **Integridad**: todos los artefactos publicados van acompañados de `SHA256SUMS.txt`.
- El proyecto no usa firmas de código ni auditorías externas: SmartScreen puede mostrar un aviso al abrir el `.exe`; el código es abierto y verificable.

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

### Idioma de la interfaz

La app detecta el idioma del sistema al arrancar (`es` / `en`; para cualquier otro idioma usa inglés). Puedes forzarlo con la variable de entorno `AGENTVAULT_LANG=es` o `AGENTVAULT_LANG=en`, o cambiarlo en caliente con el botón de idioma de la barra lateral / rail compacto.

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
| `Ctrl+Shift+L` | Autocompletar el formulario enfocado verificando usuario y contraseña (Windows) |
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

### MCP local y remoto

El binario `agentvault-mcp` habla MCP por stdio y se conecta a AgentVault Desktop por el endpoint local del usuario (named pipe en Windows, Unix socket en macOS/Linux). En modo **Local** no hay puertos TCP/HTTP. Para agentes remotos (Muse, Rockbot, etc.) activa **Ajustes → MCP y agentes remotos → Remoto**: la app levanta Streamable HTTP en `127.0.0.1:8788/mcp` con token Bearer, puede crear el enlace Tailscale automáticamente (`tailscale serve --https=8443`) y genera un prompt completo en el idioma activo para el agente (configuración, seguridad y sync). También puedes publicar el puerto con `cloudflared tunnel --url http://127.0.0.1:8788` o lanzar `agentvault-mcp --http` con `AGENTVAULT_MCP_TOKEN` (ver [`docs/MCP.md`](docs/MCP.md)).

```json
{
  "mcpServers": {
    "agentvault": {
      "type": "http",
      "url": "https://tu-equipo.tailnet.ts.net:8443/mcp",
      "headers": { "Authorization": "Bearer <TOKEN>" }
    }
  }
}
```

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
- `use_secret` pide a la app **insertar directamente** un campo (por defecto `action: "type"`) en la última ventana externa enfocada, sin pasar por el portapapeles. La app muestra un modal con agente, elemento, campo, motivo y ventana destino; si apruebas, enfoca la ventana, escribe el valor con eventos Unicode y responde al agente solo con `{ id, field, action, clipboard_clear_seconds }`.
- `action: "clipboard"` sigue disponible como alternativa explícita: copia el valor y lo borra a los 20 s. La inserción directa está implementada en Windows (`SendInput`), macOS (`osascript` + Accesibilidad + `enigo`) y Linux X11 (`_NET_ACTIVE_WINDOW` + `enigo`); en Wayland sin XWayland devuelve un error claro y el usuario puede aprobar explícitamente el portapapeles.
- `totp` se usa pidiendo `use_secret` con `field: "totp"`; el código actual se inserta/copia sin viajar al agente.
- Los grants temporales duran 60 s y están acotados a **agente + elemento + campo + acción + ventana destino**. Se revocan al bloquear la bóveda o desde **Actividad de agentes**. En el modal, `Enter` permite una sola vez y `Ctrl+Enter` concede el permiso de 1 min; también hay botones para ambas opciones.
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
├── README.md                  # español
├── README.en.md               # English
├── README.zh-CN.md            # 简体中文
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
│   ├── av-cli/                # CLI local (av)
│   ├── av-sync/               # protocolo y cliente de sync cifrado
│   └── av-relay/              # relay local privado (agentvault-relay)
├── xtask/                     # automatización local: dev, release, ci, hooks
├── assets/
│   ├── branding/              # logo SVG/PNG/ICO, wordmark, banner, fondo aurora
│   ├── fonts/geist/           # Geist + Geist Mono (SIL OFL 1.1)
│   └── icons/                 # iconografía SVG tintable
├── docs/
│   ├── SECURITY.md
│   ├── MCP.md
│   └── SYNC.md
├── packaging/                  # instalador NSIS por usuario y manifiestos winget
├── scripts/                   # entrypoints locales (sh + PowerShell)
├── .githooks/                 # pre-commit y pre-push locales (opt-in)
└── .github/                   # plantillas de issues y PR (sin workflows)
```

---

## Documentación

- [`docs/SECURITY.md`](docs/SECURITY.md) — modelo de amenazas y especificación criptográfica (incluye sync zero-knowledge).
- [`docs/MCP.md`](docs/MCP.md) — integración de agentes, herramientas y permisos.
- [`docs/SYNC.md`](docs/SYNC.md) — relay local privado, Cloudflare Tunnel, API, conflictos y límites.
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — flujo de ramas, CI local y guía de contribución.
- [`README.en.md`](README.en.md) / [`README.zh-CN.md`](README.zh-CN.md) — ediciones del README en inglés y chino simplificado.
- [`CHANGELOG.md`](CHANGELOG.md) — historial de cambios.
- [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) — fuentes, wordlist BIP-39 y licencias.
- [`LICENSE`](LICENSE) — licencia MIT.

---

## Seguridad y licencia

Consulta [`docs/SECURITY.md`](docs/SECURITY.md). Resumen: cifrado autenticado, KDF memory-hard, DEK envuelta por KEK, secretos zeroizados, escrituras atómicas, nunca en logs y agentes que **no pueden recibir secretos**: solo pedir `use_secret` con aprobación humana y TTL. La arquitectura, el plan de desarrollo y las decisiones internas se mantienen fuera del repositorio público para no exponer documentación operativa; el código y las guías de seguridad/MCP/contribución son públicos.

**Licencia MIT** (`LICENSE`). Proyecto gratuito y open source: las contribuciones, issues y mejoras son bienvenidas. No hay firmas de código ni auditorías externas planificadas; la seguridad se documenta y se valida en local con tests y revisión comunitaria.

### Sync zero-knowledge

El sync es opcional: AgentVault sincroniza únicamente el archivo `.avault` cifrado contra un **relay local privado** o un **Cloudflare Tunnel** que apunte a ese relay. El relay nunca recibe la contraseña maestra ni claves; solo almacena ciphertext y metadatos de versión/etag. Los cambios offline se fusionan en el cliente por elemento (timestamp más reciente gana, con papelera y tombstones) y se suben con `If-Match` optimista.

```bash
# Terminal 1: relay local privado con token
AGENTVAULT_RELAY_TOKEN="$(openssl rand -hex 32)" target/debug/agentvault-relay --bind 127.0.0.1:8787

# Terminal 2: configurar cliente y sincronizar
av sync-config --relay http://127.0.0.1:8787 --auto-sync
printf '%s' "$AGENTVAULT_RELAY_TOKEN" | av sync-config --token-stdin
av sync
```

Para exponerlo fuera de loopback con Cloudflare Tunnel, activa siempre token bearer y preferiblemente Cloudflare Access. Guía completa: [`docs/SYNC.md`](docs/SYNC.md). En la app: **Ajustes → Sincronización** permite activar, programar cada minuto y sincronizar a mano.
