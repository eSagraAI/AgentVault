# Changelog

Todos los cambios notables de AgentVault se documentan aquí. Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y versionado semántico. Proyecto open source bajo licencia MIT.

## [Unreleased]

## [0.2.2] - 2026-12-17

### Fixed

- **Edición de texto y portapapeles en toda la app**: los campos personalizados (contraseña maestra, búsqueda, formularios de elementos, notas, cambio de contraseña y command palette) ahora comparten un editor con cursor real, selección visible, navegación con flechas/Inicio/Fin, `Supr`, `Retroceso` por palabra, y atajos nativos `Ctrl/Cmd+A`, `C`, `X` y `V`. Pegar en campos de una línea normaliza saltos de línea; en notas multilínea se conservan. Los caracteres Unicode se editan sin partir bytes.
- **Foco y escritura fiables**: la ventana recupera el foco del teclado al reactivarse y al pulsar dentro de la interfaz, los campos de cambio de contraseña enfocan correctamente al hacer clic, y escribir con la bóveda desbloqueada activa la búsqueda automáticamente (type-to-search). Se corrige la edición del campo URL y el pegado en el modal de edición.

## [0.2.1] - 2026-12-15

### Fixed

- **Seguridad del autocompletado**: en Windows se verifica con UI Automation que el foco esté en un campo de usuario editable (y, en navegadores, dentro del documento de la página, nunca en la barra de direcciones) antes de escribir el usuario; tras pulsar `Tab` se exige que el campo enfocado sea realmente un campo de contraseña antes de escribirla. Si la verificación falla no se escribe la contraseña y se muestra un aviso. En macOS/Linux el autocompletado directo falla cerrado y remite a los botones de copiar mientras no exista verificación nativa equivalente.

## [0.2.0] - 2026-12-15

### Added

- **Autocompletado inteligente en navegador y apps**: los logins se insertan directamente en el formulario enfocado sin usar el portapapeles. Atajo global `Ctrl+Shift+L` en Windows para autocompletar la ventana activa cuando la coincidencia es inequívoca (puntuación local por dominio, título y proceso); si hay varias coincidencias o ninguna confiable, se abre un selector en AgentVault. Botón **Autocompletar** en el detalle de cualquier login, acción en la command palette y ajuste **Autocompletado** (activado por defecto) en Ajustes. En macOS/Linux el botón y el selector funcionan con la última ventana externa enfocada; el matching usa solo metadatos y los secretos se leen únicamente en el momento de insertar.
- **Redacción defensiva de salida**: módulo `av-core::redact` que sustituye credenciales reconocibles por `[REDACTED:SECRET_TOKEN]` (tokens con prefijos, JWT, `Bearer`/`Basic`, bloques PEM, credenciales en URLs, valores etiquetados y variantes percent/base64/hex) y `Redactor` para valores secretos conocidos con sus codificaciones comunes; aplicado a DTOs IPC, respuestas/errores/auditoría/aprobaciones de la app, MCP y diagnósticos CLI, sin alterar `av generate`/`av export` ni secretos recién generados.
- **Vídeo de lanzamiento**: proyecto Remotion en `marketing-video/` que recrea la interfaz de AgentVault con React/SVG/CSS (sin grabaciones de pantalla) y genera `assets/video/agentvault-launch.mp4` (40 s, 1920×1080, 30 fps, H.264 + AAC, inglés, sin voz en off) con póster `assets/video/agentvault-launch-poster.jpg`, banda sonora electrónica cinematográfica original sincronizada con un drop en la aprobación y embebido en `README.md`, `README.en.md` y `README.zh-CN.md`.
- **Bandeja del sistema al cerrar**: con **Seguir en segundo plano al cerrar** activo, cerrar la ventana oculta AgentVault en la bandeja del sistema con menú localizado **Abrir AgentVault / Salir de AgentVault**; clic izquierdo o doble clic restaura la ventana. Si la bandeja no está disponible, se mantiene el comportamiento de minimizar con aviso.
- **Iconos automáticos de sitios**: los logins con URL muestran el icono de su sitio en la lista, el detalle, el resumen y la papelera. La app descarga el favicon directamente del propio dominio (sin servicios de terceros, sin cookies ni redirecciones, con `Referer` del sitio), descubre `<link rel="icon">` en la página, valida que el destino sea HTTPS público, limita tiempo y tamaño, normaliza la imagen a PNG 64×64 y la cachea en `icons/<sha256(host)>.png`; si no hay icono, usa un monograma determinista. Ajuste **Iconos de sitios** activado por defecto y botón **Refrescar** en Ajustes para limpiar la caché.

### Fixed

- **Edición de campos largos y scroll de modales**: los campos de una línea (URL, contraseña, título, etc.) muestran el final del texto y el cursor al editarlos cuando el valor excede el ancho, con indicador `…`, en lugar de ocultar lo que se escribe; los backdrops de modales bloquean la interacción y el scroll con la interfaz de fondo.

## [0.1.1] - 2026-12-15

### Added

- **Ajustes de escritorio**: nueva pantalla de preferencias con tema (oscuro/claro/sistema), reducir movimiento, idioma (automático/es/en), auto-bloqueo configurable (1/5/15/30 min o nunca), retención de papelera (7/30/90/365 días), llavero del sistema, segundo plano al cerrar y actualizaciones.
- **Tema claro completo**: tokens de color dinámicos (`theme::*()`), paleta Aurora Calm clara, fondo degradado claro y chrome de ventana sincronizado con la preferencia o el sistema.
- **Reducir movimiento**: respeta la preferencia en todas las animaciones de entrada y pulsos decorativos.
- **Llavero del SO opcional**: guarda/lee la contraseña maestra con el llavero nativo (Windows Credential Manager, macOS Keychain, Linux Secret Service) cuando se activa; botón de desbloqueo en la pantalla de bloqueo.
- **Actualizaciones desde GitHub Releases**: comprobación al iniciar (configurable), aviso en la barra superior, botón de instalación con verificación SHA-256 en Windows, opción de instalación automática y Salir explícito.
- **Segundo plano al cerrar**: preferencia para minimizar AgentVault al cerrar la ventana manteniendo activo el puente MCP; `Salir de AgentVault` termina el proceso.
- **Papelera cifrada con TTL**: borrar mueve el elemento a la papelera dentro del payload cifrado; vista Papelera con restaurar, eliminar definitivamente, vaciar y purga automática al desbloquear/cada segundo según los días configurados (7/30/90/365). Confirmación para borrados permanentes y entrada en command palette.
- **Import 1PUX y asistente CSV**: parser de `.1pux` (ZIP + `export.data`) para logins, tarjetas, notas, identidades, SSH y API keys; asistente de importación en UI con vista previa, mapeo de columnas editable para CSV, soporte Bitwarden/1Password/AgentVault y exportación JSON/CSV desde Ajustes.
- **CLI 1PUX**: `av import 1pux archivo.1pux` añadido al comando de importación.
- **Sync zero-knowledge**: crates `av-sync` y `av-relay` (+ binario `agentvault-relay`) con relay HTTP local privado o tras Cloudflare Tunnel; subida/descarga del `.avault` cifrado, token bearer opcional, `If-Match`/ETag optimista, historial de revisiones, merge en cliente por timestamp más reciente con papelera y tombstones, reintentos ante conflicto y configuración `sync.json` con permisos `0600`.
- **Sync en app y CLI**: sección **Ajustes → Sincronización** con activar/desactivar, sync automático cada minuto, botón **Sincronizar ahora** y estado; `av sync` y `av sync-config --relay/--enable/--auto-sync/--token-stdin/--clear-token`.
- **Inserción directa macOS/Linux**: `SendInput` en Windows, `osascript` + Accesibilidad + `enigo` en macOS y `_NET_ACTIVE_WINDOW` + `enigo` en Linux X11, con verificación de foco y sin portapapeles.
- **Accesibilidad nativa**: roles y etiquetas ARIA en botones, campos de contraseña/búsqueda, navegación, switches, acciones de importación/papelera y controles de ventana.
- **Tests de UI GPUI**: prueba de humo real del flujo desbloqueo → ajustes → overlays → papelera/purga y persistencia de preferencias/sync, con `gpui test-support`.
- **MCP remoto (Streamable HTTP)**: segundo transporte en `av-mcp` (`/mcp`) para agentes remotos como Muse o Rockbot, con token Bearer de 256 bits obligatorio y comparación en tiempo constante, rechazo de `Origin` de navegador, `GET /health`, identidad `clientInfo` en aprobaciones/auditoría (`Muse v1.0 (MCP HTTP remoto)`) y CLI `agentvault-mcp --http [--bind] [--allowed-host]`.
- **Control de MCP en Ajustes**: sección **MCP y agentes remotos** con modo **Local/Remoto**, arranque/parada del listener en `127.0.0.1:8788/mcp` desde la app, token generado y guardado en `mcp.json` (`0600`), toggle global de operaciones de agentes, Tailscale Serve automático (`tailscale serve --bg --yes --https=8443 …`, con creación/borrado del enlace), comando de Cloudflare Tunnel, y botones para copiar URL, token, comando de túnel y un **prompt completo localizado (ES/EN)** con configuración MCP local/remota, seguridad, herramientas y sync zero-knowledge.
- **Gestión de agentes remotos**: el `clientInfo` del handshake MCP se propaga al puente IPC; el listener de la app se apaga cooperativamente al cambiar a Local o cerrar, y si la bóveda se bloquea las operaciones remotas fallan cerradas.

### Fixed

- **Windows GUI subsystem**: `agentvault.exe` ahora se compila como aplicación GUI (`windows_subsystem = "windows"`) en lugar de consola; ya no se abre una ventana CMD detrás de la app ni cerrar esa consola termina con el proceso.
- **Preferencias persistentes**: se guardan de forma atómica en `preferences.json` junto a la bóveda y se validan al cargar.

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

- Adjuntos cifrados en sync, resolución de conflictos por campo (CRDT), empaquetado macOS `.app`, AppImage Linux y fuzzing continuo local de `av-core`/IPC.
- Extensión de navegador y autofill; compartir secretos entre usuarios con diseño criptográfico específico.
- Limpieza periódica de tombstones antiguos y almacenamiento del token de sync en el llavero del SO.
