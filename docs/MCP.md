# AgentVault MCP — integración de agentes

## 1. Qué es

`agentvault-mcp` es el servidor **Model Context Protocol** local de AgentVault. Habla stdio (sin red, sin puertos): el cliente de agentes lanza el proceso y se comunican por JSON-RPC 2.0 en stdin/stdout. Está construido sobre `rmcp 3.14` y soporta tanto el protocolo actual (`2026-07-28`, descubrimiento por petición) como clientes legacy con handshake `initialize` (`2025-11-25` y anteriores).

Principio de seguridad: **el servidor MCP no posee la contraseña maestra ni abre el `.avault`**. La única sesión desbloqueada vive en la app de escritorio. En la Fase 3, `agentvault-mcp` actuará como puente hacia la app por IPC local (`av-ipc`) y todo acceso sensible requerirá aprobación humana.

## 2. Estado actual (`0.1.0`)

Herramientas **activas y verificadas**:

| Tool | Tipo | Descripción | Entrada | Salida |
| --- | --- | --- | --- | --- |
| `vault_status` | lectura local | Comprueba si existe un archivo de bóveda en la ruta resuelta y si hay sesión desbloqueada disponible. No revela secretos ni metadatos de elementos. | `{}` | `vault_exists`, `vault_path`, `unlocked` (hoy `false`), `bridge_available` (hoy `false`), `item_count` (`null`), `message` |
| `generate_password` | offline | Genera una contraseña aleatoria con el CSPRNG del SO. No lee ni modifica la bóveda. | Opcionales: `length` (8–256, def. 24), `uppercase`, `lowercase`, `digits`, `symbols`, `exclude_ambiguous`, `require_each` (todos def. `true`) | `password`, `length`, `entropy_bits`, `character_classes` |

- `AGENTVAULT_PATH` permite apuntar a una bóveda concreta para `vault_status`.
- `vault_status` es honesto sobre el estado: hasta que exista el puente, informa `bridge_available=false`.
- No se anuncian herramientas no implementadas; los clientes no verán stubs.

## 3. Configuración en un cliente MCP

Compila el binario con `cargo xtask build` (o `cargo xtask release`) y localiza `target/{debug,release}/agentvault-mcp.exe` (Windows) o `agentvault-mcp` (macOS/Linux).

Ejemplo de configuración genérica (Claude Desktop, Cursor, Codex, etc.):

```json
{
  "mcpServers": {
    "agentvault": {
      "command": "C:/ruta/al/repo/AgentVault/target/debug/agentvault-mcp.exe",
      "args": ["--stdio"],
      "env": {
        "AGENTVAULT_PATH": "C:/Users/tu_usuario/AppData/Roaming/AgentVault/vault.avault"
      }
    }
  }
}
```

Rutas por defecto de la bóveda (`av-core::paths`):

- Windows: `%APPDATA%\AgentVault\vault.avault`
- macOS: `~/Library/Application Support/AgentVault/vault.avault`
- Linux/BSD: `$XDG_DATA_HOME/agentvault/vault.avault` o `~/.local/share/agentvault/vault.avault`

Prueba manual por stdio (legacy handshake):

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"0.1.0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"generate_password","arguments":{"length":24}}}' \
  | target/debug/agentvault-mcp --stdio
```

Solo se escribe JSON-RPC en `stdout`; los diagnósticos van a `stderr`.

## 4. Modelo de permisos (Fase 3)

Scopes en `av-ipc`:

| Scope | Qué permite | Por defecto |
| --- | --- | --- |
| `vault_status` | Ver si la bóveda está disponible/desbloqueada. | Permitido |
| `vault_search` | Buscar por metadatos no secretos (título, usuario, URL, tags, proveedor). | Permitido |
| `vault_reveal` | Revelar contraseñas, claves, notas secretas, número de tarjeta, etc. | **Requiere aprobación** |
| `totp_read` | Leer códigos TOTP vigentes. | **Requiere aprobación** |
| `vault_write` | Crear/editar/eliminar elementos. | **Requiere aprobación** |
| `clipboard_write` | Copiar secretos al portapapeles. | **Requiere aprobación** |

Flujo de aprobación (a implementar en Fase 3):

1. El agente llama a una herramienta sensible (p. ej. `reveal_secret`).
2. `av-mcp` envía `AppRequest` a la app por IPC local; si no hay grant activo, la app muestra un modal con: cliente/agente, herramienta, elemento y campo, y TTL propuesto (60 s por defecto).
3. El usuario aprueba o deniega. Al aprobar se crea un grant temporal ligado a scope + elemento; la respuesta viaja solo a ese cliente.
4. La operación se registra en la auditoría local (timestamp, cliente, tool, item id, resultado; nunca valores secretos).
5. Al caducar el TTL, revocarse o bloquearse la bóveda, el grant deja de ser válido y las peticiones fallan cerrado.

Reglas adicionales:

- `get_item` devuelve metadatos y campos redactados por defecto; el secreto solo aparece con grant activo.
- Sin aprobación, la respuesta de error no distingue si el elemento existe.
- No hay endpoint de red (ni TCP ni HTTP); solo pipe/socket local del usuario.
- La master password nunca se pide, envía ni almacena en el servidor MCP.

## 5. Hoja de ruta de herramientas

| Tool | Estado | Scope | Notas |
| --- | --- | --- | --- |
| `vault_status` | ✅ Live | `vault_status` | `unlocked`/`bridge_available` reflejan la sesión real cuando exista el puente. |
| `generate_password` | ✅ Live | — (offline) | No toca la bóveda. |
| `search_items` | ⏳ Fase 3 | `vault_search` | Devuelve `ItemSummary` (sin secretos), con límite de resultados. |
| `get_item` | ⏳ Fase 3 | `vault_search` + `vault_reveal` para secretos | Redactado por defecto; metadatos del item. |
| `reveal_secret` | ⏳ Fase 3 | `vault_reveal` | Aprobación explícita + TTL; un campo por llamada. |
| `totp_code` | ⏳ Fase 3 | `totp_read` | Código actual y segundos restantes; aprobación. |
| `vault_health` | ⏳ Fase 3 | `vault_search` | Resumen agregado de salud (débiles, reutilizadas, antiguas), sin secretos. |
| `list_items` | ⏳ Fase 3 | `vault_search` | Alternativa paginada a `search_items`. |

## 6. Detalles de implementación

- Crate `av-mcp`: `AgentVaultServer` con `ToolRouter<Self>` y macros `#[tool_router]` / `#[tool_handler]` de `rmcp`.
- Features de `rmcp`: `default-features = false`, `features = ["base64", "macros", "server", "transport-io"]` (sin `chrono`, evitando RUSTSEC-2026-0543 y sin transporte HTTP).
- Identidad: `agentvault-mcp`, título "AgentVault MCP", versión `CARGO_PKG_VERSION`.
- `main.rs` acepta `--stdio` (por defecto), `--version`, `--help`; argumentos desconocidos fallan con código 1 y mensaje por stderr.
- Tools actuales devuelven `Json<Output>` tipado (con output schema) o `ErrorData::invalid_params` para opciones inválidas (p. ej. longitud 3).
- Tests: unitarios en `src/lib.rs` y test de integración real por stdio en `tests/stdio.rs` (`cargo test -p av-mcp`).
