# AgentVault MCP — integración de agentes

## 1. Qué es

`agentvault-mcp` es el servidor **Model Context Protocol** de AgentVault. Habla stdio para agentes locales y, opcionalmente, **Streamable HTTP** (`/mcp`) para agentes remotos como Muse o Rockbot a través de Tailscale o Cloudflare Tunnel. Está construido sobre `rmcp 3.14` y soporta tanto el protocolo actual (`2026-07-28`, descubrimiento por petición) como clientes legacy con handshake `initialize` (`2025-11-25` y anteriores).

Principios de seguridad:

1. **El MCP no posee la contraseña maestra ni abre el `.avault`**. La única sesión desbloqueada vive en la app de escritorio.
2. **Los agentes nunca reciben secretos almacenados**: ni contraseñas, ni API keys, ni códigos TOTP, ni notas, ni datos de tarjeta, ni claves SSH. `get_item` devuelve siempre los campos secretos redactados.
3. **Usar un secreto es una acción de la app, no una lectura del agente**: `use_secret` pide a AgentVault Desktop que copie (o en el futuro inserte) un campo concreto tras aprobación humana explícita. La respuesta al agente solo contiene una confirmación.
4. **Todo se audita localmente** sin incluir valores secretos.

## 2. Estado actual (`0.1.1`)

Herramientas activas y verificadas:

| Tool | Tipo | Descripción | Entrada | Salida |
| --- | --- | --- | --- | --- |
| `vault_status` | local | Estado del archivo y de la sesión de escritorio. | `{}` | `vault_exists`, `vault_path`, `unlocked`, `bridge_available`, `item_count`, `message` |
| `generate_password` | offline | Contraseña aleatoria con CSPRNG del SO. | Opciones (`length`, clases, ambiguos, `require_each`) | `password`, `length`, `entropy_bits`, `character_classes` |
| `generate_passphrase` | offline | Frase de paso con wordlist BIP-39 embebida. | `word_count`, `separator`, `capitalize`, `include_number` | `passphrase`, `word_count`, `entropy_bits` |
| `search_items` | puente | Busca por metadatos no secretos. | `query?`, `limit?` | `items[]` (`ItemSummary`), `count` |
| `list_items` | puente | Lista metadatos (máx. 50). | `limit?` | `items[]`, `count` |
| `get_item` | puente | Devuelve un elemento **siempre redactado**. | `id` | Metadatos + campos con `secret: true` y `value: null`; `notes: null` |
| `use_secret` | puente + aprobación | Pide insertar directamente un campo en la última ventana externa enfocada (`action: "type"`, por defecto) o copiarlo al portapapeles (`action: "clipboard"`). El agente **no recibe el valor**. | `id`, `field`, `reason?`, `action?` | `id`, `field`, `action`, `clipboard_clear_seconds`, `message` |
| `vault_health` | puente | Agregados de salud local. | `{}` | `total_logins`, `weak`, `reused`, `old`, `missing_totp`, `score` |

Campos admitidos por `use_secret`: `password`, `totp`, `key`, `body`, `number`, `cvv`, `private_key`, `passphrase`, `notes`. El seed TOTP (`totp_secret`) nunca es usable por agentes; solo se puede pedir el código actual con `field: "totp"`.

No se anuncian herramientas no implementadas. No existe ninguna herramienta que devuelva el valor de un secreto.

## 3. Configuración en un cliente MCP

Compila los binarios con `cargo xtask build` (o `cargo xtask release`) y localiza `target/{debug,release}/agentvault-mcp.exe` (Windows) o `agentvault-mcp` (macOS/Linux).

```json
{
  "mcpServers": {
    "agentvault": {
      "command": "C:/ruta/al/repo/AgentVault/target/debug/agentvault-mcp.exe",
      "args": ["--stdio"],
      "env": {
        "AGENTVAULT_PATH": "C:/Users/tu_usuario/AppData/Roaming/AgentVault/vault.avault",
        "AGENTVAULT_AGENT_NAME": "Mi agente"
      }
    }
  }
}
```

- `AGENTVAULT_PATH` apunta a la bóveda para `vault_status` cuando la app no está conectada.
- `AGENTVAULT_AGENT_NAME` aparece en el modal de aprobación y en el historial local (máx. 80 caracteres). Cuando el cliente envía `clientInfo` en el handshake MCP, se usa ese nombre (por ejemplo `Muse v1.0`) y se añade `(MCP HTTP remoto)` en modo HTTP.

Rutas por defecto (`av-core::paths`):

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

## 3.1 MCP remoto para Muse, Rockbot y otros agentes

Los agentes locales pueden seguir usando `--stdio`. Para agentes que corren en otra máquina o en un servicio remoto, expón el **MCP Streamable HTTP** en loopback y publícalo con Tailscale Serve o Cloudflare Tunnel. El listener no abre la bóveda: reenvía las llamadas por el puente IPC local a AgentVault Desktop, donde sigues aprobando `use_secret`.

### Desde la app (recomendado)

1. Abre AgentVault Desktop y desbloquea la bóveda.
2. Ve a **Ajustes → MCP y agentes remotos**.
3. Elige **Remoto**. La app:
   - arranca el servidor HTTP en `http://127.0.0.1:8788/mcp` (solo loopback);
   - genera un token Bearer de 256 bits y lo guarda en `mcp.json` junto a la bóveda con permisos `0600` en Unix;
   - si **Publicar con Tailscale** está activo y el CLI `tailscale` tiene sesión iniciada, ejecuta `tailscale serve --bg --yes --https=8443 http://127.0.0.1:8788` y muestra el enlace `https://<equipo>.<tailnet>.ts.net:8443/mcp`.
4. Usa **Copiar URL**, **Copiar token** o **Copiar prompt** para dárselo al agente remoto. **Copiar prompt** genera un prompt completo en el idioma activo de la app (español o inglés) con la configuración MCP local y remota, el token, las reglas de seguridad, las herramientas disponibles y los pasos de sync zero-knowledge; se borra del portapapeles a los 20 s. También puedes copiar el comando de Cloudflare Tunnel.
5. El toggle **Permitir operaciones de agentes** controla todas las operaciones de agentes; **Actividad de agentes** muestra aprobaciones y grants.

El enlace Tailscale se elimina al volver a **Local** o desactivar el toggle de Tailscale. Si `tailscale` no está instalado o `serve` requiere permisos, la app muestra el error y deja el listener local activo para que lo publiques con Cloudflare Tunnel o manualmente.

### Configuración del agente remoto

Copia el JSON que genera Ajustes (incluye el token) o constrúyelo a mano:

```json
{
  "mcpServers": {
    "agentvault": {
      "type": "http",
      "url": "https://workstation.tail1234.ts.net:8443/mcp",
      "headers": {
        "Authorization": "Bearer REEMPLAZA_POR_EL_TOKEN_DE_64_HEX"
      }
    }
  }
}
```

Algunos clientes usan `"transport": "http"` o `"type": "streamable-http"` en lugar de `"type": "http"`; el transporte subyacente es el estándar MCP Streamable HTTP en `/mcp`. El token es obligatorio; sin `Authorization: Bearer <token>` la respuesta es `401`.

### Cloudflare Tunnel

```bash
cloudflared tunnel --url http://127.0.0.1:8788
```

La URL pública resultante expone `/mcp`; añade el mismo Bearer token y, si es un túnel permanente, protege el hostname con **Cloudflare Access** o una política privada. El listener rechaza cabeceras `Origin` de navegador y valida el token en tiempo constante.

### Binario independiente

También puedes ejecutar el puente fuera de la app (por ejemplo en otro proceso o contenedor del mismo host):

```bash
export AGENTVAULT_MCP_TOKEN="$(openssl rand -hex 32)"
target/debug/agentvault-mcp --http --bind 127.0.0.1:8788
```

- `--allowed-host HOST` (repetible) añade entradas de allowlist de `Host` si no quieres desactivar la comprobación; por defecto se acepta cualquier `Host` porque el token es obligatorio y se rechazan `Origin` de navegador.
- AgentVault Desktop debe estar abierto y desbloqueado para que las herramientas de bóveda respondan.
- En modo remoto, los agentes siguen sin poder leer secretos: `get_item` redacta siempre y `use_secret` exige aprobación humana en la máquina de la app.

## 4. Modelo de permisos y flujo de aprobación

Scopes en `av-ipc`:

| Scope | Qué permite | Por defecto |
| --- | --- | --- |
| `vault_status` | Ver si la bóveda está disponible/desbloqueada. | Permitido |
| `vault_search` | Buscar/listar metadatos no secretos y salud agregada. | Permitido |
| `secret_use` | Pedir que la app copie/inserte un secreto sin devolverlo al agente. | **Requiere aprobación** |
| `vault_write` | Crear/editar/eliminar elementos. | **Requiere aprobación** (reservado) |

Flujo de `use_secret` (`action=type` por defecto; `action=clipboard` como alternativa explícita):

1. El agente llama a `use_secret { id, field, reason?, action? }`.
2. `av-mcp` conecta al endpoint local, envía `Hello` y `UseSecret`.
3. La app comprueba bóveda desbloqueada, campo usable y, para `type`, la ventana externa enfocada (Windows `GetForegroundWindow`, macOS `active-win-pos-rs`, Linux X11 `_NET_ACTIVE_WINDOW`) y muestra su título en el modal. Sin ventana destino válida se devuelve `no_target_window`.
4. Sin grant activo para `(cliente, elemento, campo, acción, ventana)`, la app encola una solicitud y muestra un modal con agente, elemento, campo, acción, motivo, ventana destino y TTL (60 s).
5. Si el usuario **deniega** o caduca, la respuesta es un error y el agente no obtiene nada.
6. Si el usuario **permite**:
   - `type`: la app enfoca la ventana destino, verifica que quedó en primer plano e inyecta el valor con `SendInput` (eventos Unicode; `\n` como Enter). El portapapeles no se toca. Responde `SecretUsed { id, field, action: "type", clipboard_clear_seconds: 0 }`.
   - `clipboard`: copia el valor al portapapeles, programa su borrado a los 20 s y responde `SecretUsed { id, field, action: "clipboard", clipboard_clear_seconds: 20 }`.
   El valor nunca se serializa en la respuesta IPC.
7. En el modal, `Enter` / "Solo una vez" no crea grant; `Ctrl+Enter` / "Permitir 1 min" crea un grant temporal acotado a ese cliente + elemento + campo + acción + ventana destino. Al bloquear, caducar o revocar en **Actividad de agentes**, el grant deja de ser válido.
8. Cada paso queda en el historial local (`pending`, `allowed`, `denied`, `expired`, `locked`, `error`) sin valores secretos.

Reglas adicionales:

- `get_item` nunca acepta un flag de revelado: no existe ruta IPC que devuelva secretos en `ItemDetail`.
- En `action=type` no se usa el portapapeles en absoluto; en `action=clipboard` se limpia a los 20 s si sigue conteniendo el valor.
- La inserción directa está implementada en Windows (`SendInput`), macOS (`osascript` + permiso de Accesibilidad + `enigo`) y Linux X11 (`_NET_ACTIVE_WINDOW` + `enigo`). En Linux Wayland sin XWayland se devuelve un error claro y el usuario puede aprobar explícitamente `action=clipboard`.
- En modo **Local** no hay endpoint de red (ni TCP ni HTTP): solo pipe/socket local del usuario. En modo **Remoto** el HTTP MCP escucha exclusivamente en loopback (`127.0.0.1:8788/mcp`) con Bearer obligatorio y se publica mediante Tailscale Serve o Cloudflare Tunnel; el tráfico de herramientas sigue pasando por el puente IPC local.
- La master password nunca se pide, envía ni almacena en el servidor MCP.
- La UI de escritorio sí permite al usuario ver sus propios secretos; esa ruta no pasa por IPC.

## 5. Transporte y detalles de implementación

- **Endpoint**: `\\.\pipe\agentvault-ipc-v1` en Windows; `agentvault-ipc-v1.sock` en el runtime/temp del usuario en Unix (`av-ipc::endpoint_name`).
- **Framing**: JSON por línea, máximo 1 MiB (`IPC_MAX_FRAME_BYTES`); `encode_message` rechaza saltos de línea embebidos.
- **Handshake**: primera trama `Hello { protocol_version, client_name, client_pid }`; versión incompatible → `protocol_mismatch` y cierre.
- **Transporte**: `interprocess` 2.4 (`LocalSocketListener`/`Stream`, namespaced pipe en Windows, Unix domain socket en el resto). El listener de la app es no bloqueante y atiende conexiones en hilos dedicados; la app procesa eventos en su hilo de UI mediante canal.
- **Crate `av-ipc`**: contrato (`AppRequest`, `AppResponse`, DTOs, scopes) + transporte síncrono cliente/servidor + helpers de redacción (`item_detail`) y resolución de secretos (`usable_secret_value`).
- **Crate `av-mcp`**: `AgentVaultServer` con `ToolRouter<Self>` y macros `#[tool_router]` / `#[tool_handler]` de `rmcp`. Las llamadas al puente se ejecutan en `spawn_blocking` para no bloquear el runtime async.
- **Identidad MCP**: `agentvault-mcp`, título "AgentVault MCP", versión `CARGO_PKG_VERSION`.
- **HTTP remoto**: `av-mcp::http` usa `StreamableHttpService` de `rmcp` montado con Axum; autenticación Bearer constante, validación de `Origin`, `GET /health` y apagado cooperativo. La app embebe el listener y lo arranca/para desde Ajustes (`mcp.json` + token + Tailscale Serve opcional).
- **Tests**: unitarios de contrato/redacción/transporte en `av-ipc`, unitarios y e2e stdio en `av-mcp` (`tests/stdio.rs`), test HTTP con `401` sin token e `initialize` + `tools/list` en `av-mcp::http`, test de UI que arranca y para el listener remoto desde la app, y verificación manual del flujo de aprobación con la app real.
