# Changelog

Todos los cambios notables de AgentVault se documentan aquí. Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y versionado semántico. Proyecto open source bajo licencia MIT.

## [0.1.1] - 2026-12-15

### Fixed

- **Windows GUI subsystem**: `agentvault.exe` ahora se compila como aplicación GUI (`windows_subsystem = "windows"`) en lugar de consola; ya no se abre una ventana CMD detrás de la app ni cerrar esa consola termina con el proceso.

## [0.1.0] - 2026-12-15

### Added

- **Workspace Rust** (`av-core`, `av-ipc`, `av-mcp`, `av-app`, `av-cli`, `xtask`) con edition 2024 y perfiles `dev` / `release`.
- **Bóveda v2 (`av-core`)**: DEK aleatoria envuelta por KEK con AAD ligada a cabecera y clave envuelta; compatibilidad v1 y migración a v2; cambio de contraseña maestra sin re-cifrar el payload; Argon2id 64 MiB y XChaCha20-Poly1305; escritura atómica; `SecretString` redactado con zeroize.
- **Modelo y herramientas (`av-core`)**: login, API key, nota segura, tarjeta, identidad y clave SSH; búsqueda por metadatos no secretos; salud local (débiles/reutilizadas/antiguas/sin TOTP); generador CSPRNG; passphrases 3–12 palabras con wordlist BIP-39 embebida; TOTP RFC 6238 (SHA-1/256/512); import/export JSON, CSV, Bitwarden JSON/CSV y 1Password CSV.
- **Protocolo local (`av-ipc`)**: framing JSON por línea, handshake de versión, scopes (`vault_status`, `vault_search`, `secret_use`, `vault_write`), transporte por named pipe / Unix socket y DTOs que nunca incluyen secretos.
- **MCP local (`av-mcp`)**: servidor stdio sobre `rmcp 3.14` con `vault_status`, `search_items`, `list_items`, `get_item` (siempre redactado), `use_secret`, `vault_health`, `generate_password` y `generate_passphrase`; test de integración real por stdio.
- **Seguridad Agent-First sin revelado**: los agentes nunca reciben secretos. `use_secret` usa **inserción directa** por defecto (`action=type`, Windows `SendInput` Unicode) en la última ventana externa enfocada, con verificación de foco y sin tocar el portapapeles; `action=clipboard` queda como alternativa explícita con borrado a los 20 s.
- **Aprobación con permisos acotados**: modal con agente, elemento, campo, acción, motivo, ventana destino y TTL; `Enter` permite una vez y `Ctrl+Enter` concede un grant de 60 s acotado a agente + elemento + campo + acción + ventana destino. Revocación al bloquear o desde Actividad de agentes; auditoría local en `vault.audit.jsonl` sin valores.
- **UI GPUI (`av-app`)**: onboarding/desbloqueo, Resumen con salud local, búsqueda/filtros, lista/detalle responsive con revelado solo para el usuario, favoritos, edición/borrado con confirmación, alta de los 6 tipos, TOTP con cuenta atrás, generador integrado (contraseñas y frases), command palette (`Ctrl+K`), cambio de contraseña maestra con rekey en segundo plano, Actividad de agentes con historial/grants/toggle y auto-lock a 5 min.
- **Internacionalización**: interfaz en **español e inglés** con detección automática del idioma del PC (`sys-locale`), override `AGENTVAULT_LANG=es|en` y selector de idioma en caliente en barra lateral / rail.
- **README multilingüe**: `README.md` (ES), `README.en.md` (EN) y `README.zh-CN.md` (ZH).
- **CLI `av` (`av-cli`)**: `status`, `lock`, `generate`, `doctor`, `mcp-config`, `import`, `export` y `change-password`; contraseña sin eco o por stdin, nunca argv.
- **Identidad visual**: mark, wordmark, banner, fondo aurora, iconografía SVG, ICO y tipografía Geist + Geist Mono embebida (SIL OFL 1.1); titlebar integrada en Windows.
- **Empaquetado**: instalador NSIS por usuario sin admin (`AgentVault-Setup-0.1.0.exe`), portable ZIP de Windows (`agentvault.exe`, `agentvault-mcp.exe`, `av.exe`), tarball Linux x64 (`AgentVault-0.1.0-linux-x64.tar.gz`) y `SHA256SUMS.txt`; manifiestos winget preparados.
- **CI 100 % local**: `cargo xtask ci` (fmt + clippy + tests), scripts `scripts/ci.{sh,ps1}`, hooks opcionales `.githooks/` y perfiles `dev`/`release`. Sin GitHub Actions.
- **Documentación**: `CONTRIBUTING.md`, `docs/SECURITY.md`, `docs/MCP.md`, `THIRD_PARTY_NOTICES.md`, `PLAN.md`, plantillas de issue/PR y documentación interna en rama separada.

### Changed

- `get_item` ya no acepta `reveal`; `ItemDetail` redacta siempre campos secretos y notas.
- `AgentScope` usa `secret_use` en lugar de scopes de revelado/TOTP.
- La UI muestra el estado real del puente MCP, las herramientas activas y los permisos temporales vigentes.
- El plan elimina auditorías externas, firmas de código y notarización obligatoria.

### Fixed

- Fondo aurora full-bleed con `ObjectFit::Cover`, sin bandas de tinta ni cortes al redimensionar.
- Topbar equilibrada con búsqueda elástica y acciones alineadas a la derecha.
- Botón "Actualizar contraseña" sin recorte y modales responsive con scroll.
- Eliminadas líneas decorativas y textos redundantes; copy revisada según la guía anti-slop.

### Roadmap

- Import 1PUX, asistente de mapeo CSV en UI, papelera con TTL, auto-bloqueo configurable, preferencias de tema/movimiento, accesibilidad nativa, tests de UI, keychain del SO, inserción directa en macOS/Linux y sync opcional zero-knowledge con relay local privado o Cloudflare Tunnel.
