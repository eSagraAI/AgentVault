# Changelog

Todos los cambios notables de AgentVault se documentan aquí. Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y versionado semántico mientras el proyecto sea privado.

## [Unreleased]

### Planned

- Puente IPC app ↔ MCP con scopes, aprobaciones TTL y auditoría (Fase 3).
- Edición/borrado y todos los tipos de elemento en la UI (Fase 2).
- DEK envuelta, cambio de master password, TOTP, import/export (Fase 1/4).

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
- **Documentación**: `README.md`, `PLAN.md`, `AGENTS.md`, `CONTRIBUTING.md`, `docs/ARCHITECTURE.md`, `docs/SECURITY.md`, `docs/DESIGN.md`, `docs/BRAND.md`, `docs/MCP.md`, `THIRD_PARTY_NOTICES.md`, ADRs 0001–0003, plantillas de issue y PR.

### Fixed

- Fondo aurora full-bleed con `ObjectFit::Cover`: sin bandas de tinta ni cortes al redimensionar la ventana.
- Topbar equilibrada: búsqueda elástica (hasta 720 px) y clúster de acciones alineado a la derecha.
- Eliminadas líneas decorativas y etiquetas redundantes en la tarjeta de agentes y el onboarding; copy revisada según la guía anti-slop.
- Lockup de entrada con mark proporcionado y wordmark bicolor sin halo desbordado.
