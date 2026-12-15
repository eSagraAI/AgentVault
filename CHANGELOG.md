# Changelog

Todos los cambios notables de AgentVault se documentan aquí. Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y versionado semántico. Proyecto open source bajo licencia MIT.

## [Unreleased]

### Added

- **Open source**: licencia MIT (`LICENSE`), metadatos de licencia en todos los crates y documentación/PLAN orientados a contribuciones comunitarias y CI local, sin firmas ni auditorías externas.
- **Bóveda v2 (`av-core`)**: DEK aleatoria envuelta por KEK con AAD ligada a cabecera y clave envuelta; compatibilidad v1 y migración a v2; cambio de contraseña maestra sin re-cifrar el payload.
- **TOTP RFC 6238** (`av-core::totp`): SHA-1/SHA-256/SHA-512, 6–8 dígitos, decodificación base32 tolerante y vectores de prueba RFC.
- **Passphrases** (`av-core::generator`): 3–12 palabras únicas de la wordlist BIP-39 inglesa embebida (2048 palabras, MIT), separador configurable, capitalización y número opcional.
- **Salud local** (`av-core::health`): informe agregado de débiles/reutilizadas/antiguas/sin TOTP y score; reutilizado por UI y MCP.
- **Import/export** (`av-core::transfer`): export JSON/CSV, import Bitwarden JSON/CSV, 1Password CSV, CSV genérico y export propio.
- **Puente IPC local** (`av-ipc::transport`): named pipe/Unix socket con `interprocess`, framing JSON por línea, handshake de versión y servidor no bloqueante en la app.
- **MCP ampliado** (`av-mcp`): `search_items`, `list_items`, `get_item` (siempre redactado), `use_secret` (aprobación + portapapeles, sin valor), `vault_health`, `generate_password`, `generate_passphrase`.
- **Seguridad Agent-First sin revelado**: los agentes nunca reciben secretos; `use_secret` pide a la app copiar un campo tras aprobación humana con TTL y devuelve solo confirmación.
- **UI GPUI**: editor genérico para los 6 tipos con edición/borrado y confirmación, favoritos, etiquetas/notas, TOTP con cuenta atrás, generador integrado, ajustes con cambio de contraseña maestra (rekey en segundo plano), modal de aprobación de agentes, pantalla Actividad de agentes con auditoría/grants/toggle, auto-lock a 5 min y modal responsive con scroll.
- **CLI `av`** (`av-cli`): `status`, `lock`, `generate`, `doctor`, `mcp-config`, `import`, `export` y `change-password`; contraseña sin eco o por stdin, nunca argv.
- **Auditoría local**: `vault.audit.jsonl` junto a la bóveda (timestamp, cliente, tool, item, resultado; sin secretos).
- **Documentación**: ADR-0004 (uso ciego de secretos), README/PLAN/ARCHITECTURE/SECURITY/DESIGN/MCP actualizados.

### Changed

- `get_item` ya no acepta `reveal`; `ItemDetail` redacta siempre campos secretos y notas.
- `AgentScope` sustituye los scopes de revelado/TOTP por `secret_use`.
- La UI muestra el estado real del puente MCP y las herramientas activas.
- El plan elimina auditorías externas, firmas de código y notarización obligatoria.

### Fixed

- Botón "Actualizar contraseña" de Ajustes ya no recorta el texto (tarjeta 520 px y botón 222 px).
- Fondo aurora full-bleed con `ObjectFit::Cover` y topbar elástica equilibrada.

### Planned

- Tests automatizados de aprobación MCP ↔ app y no fuga; import/export desde UI; papelera con TTL; preferencias de tema/movimiento; 1PUX; empaquetado open source.

## [0.1.0] - 2026-12-15

### Added

- **Workspace Rust** (`av-core`, `av-ipc`, `av-mcp`, `av-app`, `xtask`) con edition 2024 y perfiles `dev` / `release`.
- **`av-core`**: modelo de bóveda y elementos (login, API key, nota segura, tarjeta, identidad, SSH), `SecretString` redactado y con zeroize, Argon2id + XChaCha20-Poly1305, formato `.avault` v1 con AAD de cabecera, escritura atómica, sesión CRUD, búsqueda de metadatos no secretos, stats y generador CSPRNG con tests.
- **`av-ipc`**: contrato newline-delimited JSON, scopes y política por defecto (metadatos), límites de frame, endpoint local y tests de codec.
- **`av-mcp`**: servidor MCP stdio (`agentvault-mcp`) con `rmcp 3.14`; herramientas `vault_status` y `generate_password`; test de integración real de handshake por stdio.
- **`av-app`**: aplicación GPUI (`agentvault`) con onboarding/desbloqueo reales sobre `av-core`, KDF en hilo de fondo, panel Resumen (salud local, recientes y acceso de agentes con configuración MCP copiable), búsqueda y filtros, lista/detalle, revelado de secretos, copiado con autolimpieza a 20 s, alta de accesos, command palette (`Ctrl+K`), layout responsive con detección de redimensionado y modal animado.
- **Identidad visual**: mark renovado (aurora más vivida), wordmark, banner, fondo aurora, iconografía SVG y **tipografía Geist + Geist Mono** embebida (SIL OFL 1.1); PNG/ICO en el binario y titlebar integrada en Windows.
- **Responsive**: rail lateral en ventanas compactas, tarjetas 2×2, topbar con controles compactos, detalle apilado con botón volver, modal compacto y scroll en vistas largas.
- **Automatización local**: `xtask` (`dev`, `build`, `release`, `mcp`, `fmt`, `clippy`, `test`, `precommit`, `ci`), scripts `scripts/ci.{sh,ps1}`, hooks `.githooks/pre-commit` y `pre-push`.
- **Documentación inicial**: `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `docs/SECURITY.md`, `docs/MCP.md`, `THIRD_PARTY_NOTICES.md`, plantillas de issue y PR, y documentación interna de desarrollo.

### Fixed

- Fondo aurora full-bleed con `ObjectFit::Cover`: sin bandas de tinta ni cortes al redimensionar la ventana.
- Topbar equilibrada: búsqueda elástica (hasta 720 px) y clúster de acciones alineado a la derecha.
- Eliminadas líneas decorativas y etiquetas redundantes en la tarjeta de agentes y el onboarding; copy revisada según la guía anti-slop.
- Lockup de entrada con mark proporcionado y wordmark bicolor sin halo desbordado.
