# Seguridad de AgentVault

> **Estado**: AgentVault `0.1.1` es software abierto en desarrollo activo (MIT). No existe certificación ni auditoría externa; no lo uses como única copia de credenciales críticas. Este documento define el modelo de amenazas y los invariantes que el código debe cumplir; se actualiza con cada cambio de formato, cripto o permisos.

## 1. Modelo de amenazas

### En alcance (debemos proteger)

| Amenaza | Mitigación |
| --- | --- |
| Robo del archivo `vault.avault` | Cifrado autenticado del payload con DEK aleatoria; la DEK viaja en disco envuelta con KEK derivada de la contraseña maestra mediante Argon2id. |
| Fuerza bruta offline | Argon2id memory-hard (64 MiB, 3 pasadas, 4 hilos por defecto), sal única de 16 bytes por bóveda/recambio; parámetros guardados y validados en cabecera. |
| Manipulación del archivo | XChaCha20-Poly1305 con AAD que liga formato, versión, `vault_id`, parámetros KDF/sal y la clave envuelta; escritura atómica; sin distinguir contraseña incorrecta de manipulación. |
| Fuga por logs, `Debug` o errores | `SecretString` redacta `Debug`; errores no incluyen secretos; el servidor MCP no imprime nada por stdout salvo JSON-RPC; toda salida hacia agentes/CLI se pasa por un redactor defensivo que sustituye credenciales por `[REDACTED:SECRET_TOKEN]`. |
| Fuga en memoria al bloquear | DEK/KEK en `Zeroizing<[u8; 32]>`; `SecretString` zeroiza en `Drop`; al bloquear se descarta la sesión y se limpia el formulario. |
| Exfiltración vía agentes | **Los agentes nunca reciben secretos**: `item_detail` redacta siempre los campos secretos y no existe ningún `AppResponse` que transporte un valor secreto. `use_secret` solo pide a la app copiar/insertar un campo tras aprobación humana y TTL; devuelve una confirmación sin valor. |
| Fuga por portapapeles | Copia explícita (usuario o `use_secret` aprobado); los secretos se borran a los 20 s si el portapapeles sigue conteniendo el valor; aviso visible. |
| Exposición de metadatos sensibles | `ItemSummary` y búsqueda usan solo campos no secretos; contraseñas/claves/notas/cuerpo de tarjeta no se indexan ni listan. |
| Sync opcional | Solo se sube el envelope `.avault` cifrado y metadatos de versión/etag al relay configurado; el merge se hace en cliente con la DEK en memoria. El relay nunca recibe contraseña maestra, KEK ni plaintext. |

### Fuera de alcance (limitaciones conocidas)

- **Sistema operativo comprometido**: malware, keylogger, debugger, suspensión a disco, GPU/teclado malicioso, root/admin. No hay protección posible frente a un atacante con control del kernel o del usuario mientras la bóveda está desbloqueada.
- **Coerción física**: no hay negación plausible ni borrado remoto.
- **Fuga por hardware**: canal lateral, memoria congelada (cold boot) o ataques de canal lateral sobre Argon2/AEAD.
- **Contraseña maestra débil**: la UI exige una fuerza mínima, pero la seguridad real depende de la entropía elegida por el usuario.
- **Pérdida de la contraseña maestra**: no hay recuperación. El cifrado es zero-knowledge; perder la contraseña implica perder la bóveda.
- **Relay o túnel comprometido**: un atacante con acceso al relay solo obtiene ciphertext y metadatos (`vault_id`, versión, tamaño, fechas). Sin la contraseña maestra no puede descifrar; el token bearer del relay solo protege la disponibilidad/integridad del blob.
- **Metadatos del túnel/relay**: la URL del relay y el momento de sincronización son visibles para el operador del túnel; no se envía contenido en claro.
- **Dependencias y toolchain**: mitigadas con dependencias mínimas, versiones fijadas y `Cargo.lock` versionado; sin auditoría formal.

## 2. Especificación criptográfica (`0.1.0`)

### 2.1 Derivación de clave

- Algoritmo: **Argon2id** (`Algorithm::Argon2id`, `Version::V0x13`, crate `argon2 0.5`).
- Sal: 16 bytes aleatorios del CSPRNG del SO (`OsRng`), única por bóveda y rotada al cambiar la contraseña maestra.
- Parámetros por defecto: `m_cost_kib = 65_536` (64 MiB), `t_cost = 3`, `p_cost = 4`, salida 32 bytes.
- Validación al abrir: `m_cost_kib ∈ [8, 1_048_576]`, `t_cost ∈ [1, 32]`, `p_cost ∈ [1, 16]`, `m_cost_kib ≥ 8 × p_cost`, algoritmo `"argon2id"`.

### 2.2 Jerarquía de claves

- **DEK** (Data Encryption Key): 32 bytes aleatorios del CSPRNG del SO; cifra el payload completo del `Vault`.
- **KEK** (Key Encryption Key): 32 bytes derivados con Argon2id de la contraseña maestra + sal + parámetros KDF.
- **Wrapped DEK**: `XChaCha20-Poly1305(DEK, KEK, nonce_aleatorio_24B, AAD_wrap)`.
  `AAD_wrap = "{format}|{version}|{vault_id}|{algorithm}|{salt_b64}|{m_cost_kib}|{t_cost}|{p_cost}|wrap-key"`.
- **Payload**: `XChaCha20-Poly1305(JSON(Vault), DEK, nonce_aleatorio_24B, AAD_payload)`.
  `AAD_payload = AAD_kdf + "|keys:" + wrapped_nonce_b64 + ":" + wrapped_ciphertext_b64`.
- Cambiar la contraseña maestra verifica la contraseña actual, rota sal, deriva nueva KEK y vuelve a envolver la misma DEK **sin re-cifrar el payload**. El payload se re-cifra al guardar por la rotación normal de nonce.
- Cualquier cambio en formato, versión, id, algoritmo, sal, costes KDF o clave envuelta provoca fallo de autenticación (o error de formato/versión antes de descifrar).
- Un fallo de descifrado se traduce siempre en `VaultError::InvalidPassword` para no dar oráculos.

### 2.3 Formato en disco `.avault` (versión 2)

```json
{
  "format": "agentvault",
  "version": 2,
  "vault_id": "uuid-v4",
  "kdf": {
    "algorithm": "argon2id",
    "salt": "base64(16 bytes)",
    "m_cost_kib": 65536,
    "t_cost": 3,
    "p_cost": 4
  },
  "wrapped_key": {
    "nonce": "base64(24 bytes)",
    "ciphertext": "base64(XChaCha20Poly1305(DEK, KEK))"
  },
  "nonce": "base64(24 bytes)",
  "ciphertext": "base64(XChaCha20Poly1305(JSON(Vault), DEK))"
}
```

- El `Vault` descifrado incluye `schema_version = 1`, `id` (debe coincidir con `vault_id`), nombre, items y timestamps.
- **Compatibilidad**: los archivos v1 (clave derivada directamente de la contraseña) siguen abriéndose. Al cambiar la contraseña maestra de una bóveda v1 se actualiza a v2: la clave actual actúa como DEK y se envuelve con la nueva KEK.
- `schema_version` distinto de 1 → `UnsupportedVersion`.
- El archivo no contiene títulos, usuarios, URLs, notas ni secretos en claro (tests explícitos en `av-core`).

### 2.4 Escritura y bloqueo

- `write_atomic`: crear directorio si falta; escribir en `.nombre.<uuid>.tmp` con `create_new`; en Unix `mode(0o600)`; `sync_all`; `rename` sobre el destino; limpiar temporal si falla; fsync del directorio en Unix.
- `VaultSession::save` solo escribe si `dirty`; actualiza `updated_at`; rota nonce; reutiliza la DEK envuelta o escribe v1 si la sesión sigue en v1.
- El bloqueo descarta `VaultSession` (zeroiza DEK y `SecretString`), limpia grants y deniega solicitudes pendientes.

## 3. Secretos en memoria

- `SecretString`: `Debug` siempre `SecretString([REDACTED])`; `Drop` ejecuta `zeroize`; serde solo se usa dentro del payload cifrado; nunca se serializa a IPC.
- DEK: `zeroize::Zeroizing<[u8; 32]>` en `VaultSession`. La KEK se mantiene solo durante derivación/descifrado.
- Al bloquear: `session = None`, `password.zeroize()`, `confirm_password.zeroize()`, se descarta el modal (su `Drop` zeroiza campos secretos y notas).
- Limitación honesta: el zeroizado en Rust es best-effort frente a copias del asignador, swap del SO o crash dumps; no hay `mlock`/paginación bloqueada todavía.

## 4. Seguridad de agentes (MCP local)

### 4.1 Invariante vinculante

**Un agente nunca recibe el valor de un secreto almacenado** (contraseña, TOTP, API key, nota, tarjeta, SSH). No existe herramienta `reveal_*` ni ruta IPC que devuelva un secreto en un `AppResponse`. Las pruebas deben demostrar que las respuestas del puente no contienen valores secretos.

### 4.2 Implementación

- La app de escritorio es la **única** dueña de la sesión desbloqueada y abre un endpoint local por usuario (named pipe en Windows; Unix socket en macOS/Linux).
- `av-mcp` es un puente sin clave: traduce MCP ↔ `AppRequest` de `av-ipc` mediante `interprocess`; no hay TCP/HTTP.
- Handshake `Hello` con versión de protocolo, nombre de cliente y PID; versión incorrecta → cierre.
- Scopes: `vault_status`, `vault_search` (metadatos y agregados), `secret_use` (copia/inserción), `vault_write` (reservado). Política por defecto: solo `vault_status` + `vault_search`.
- `get_item` devuelve `ItemDetail` con todos los campos secretos en `value: null` y `notes: null`.
- `use_secret { id, field, reason?, action? }` (decisión de diseño: los agentes nunca reciben secretos):
  1. La app valida bóveda desbloqueada y campo usable (`totp` calcula el código actual; el seed `totp_secret` está prohibido).
  2. Para `action=type` (por defecto) captura la ventana externa enfocada y muestra su título en el modal. Si no hay ventana destino válida, falla con `no_target_window`.
  3. Sin grant activo, encola una solicitud y muestra modal con agente, elemento, campo, acción, motivo, ventana destino y TTL (60 s).
  4. El usuario permite (una vez) o deniega. Denegar o caducar falla cerrado.
  5. Al permitir:
     - `type`: AgentVault enfoca la ventana capturada, comprueba que es la ventana en primer plano e inyecta el valor con `SendInput` Unicode en Windows; no usa el portapapeles. El agente recibe `SecretUsed { id, field, action: "type", clipboard_clear_seconds: 0 }`.
     - `clipboard`: copia el valor con borrado a los 20 s y responde `SecretUsed { action: "clipboard", clipboard_clear_seconds: 20 }`.
     En ningún caso se serializa el valor en la respuesta IPC.
  6. Solo si el usuario elige "Permitir 1 min" / `Ctrl+Enter` se crea un grant temporal acotado a cliente + elemento + campo + acción + ventana destino; se revoca al bloquear, caducar, revocar desde **Actividad de agentes** o desactivar el acceso de agentes.
- Auditoría local en `vault.audit.jsonl`: timestamp, cliente, tool, item id, resultado (`pending`, `allowed`, `denied`, `expired`, `locked`, `error`); nunca valores secretos. El historial se muestra en la UI y se limita a 200 entradas en memoria.
- El toggle global de **Actividad de agentes** desactiva todas las operaciones salvo estado/bloqueo/generación offline.

### 4.3 Redacción defensiva de salida

Además del invariante de que los agentes nunca reciben secretos, todas las cadenas que cruzan una frontera de confianza pasan por `av_core::redact` como segunda barrera:

- **Marcador único**: cualquier valor detectado se sustituye por `[REDACTED:SECRET_TOKEN]`. La función es idempotente: un marcador existente no se vuelve a redactar.
- **Formatos reconocidos**: tokens con prefijos habituales (OpenAI/Stripe `sk-`, GitHub `ghp_`/`github_pat_`, Slack `xoxb-`, AWS `AKIA`/`ASIA`, Google `AIza`/`ya29.`, JWT `eyJ…`), cabeceras `Bearer`/`Basic`, bloques PEM de clave privada y credenciales embebidas en URLs (`scheme://user:pass@host`).
- **Valores etiquetados**: `password=`, `API_KEY=...`, `"api_key": "..."`, `?access_token=...`, `set-cookie`, `authorization`, etc. Se conserva la etiqueta y se sustituye solo el valor.
- **Codificaciones comunes**: percent-encoding, base64/base64url y hex se decodifican para comprobar si ocultan un secreto reconocible y, si es así, se redacta el token codificado completo. `Redactor` registra además valores secretos conocidos (de la bóveda desbloqueada) con sus variantes URL-encoded, JSON-escaped, base64/base64url y hex.
- **Dónde se aplica**:
  - `av-ipc::item_detail` redacta título, subtítulo, etiquetas y campos planos antes de construir el DTO.
  - `av-app` redacta todas las respuestas de agentes justo antes de enviarlas por IPC usando el `Redactor` de la bóveda desbloqueada (elemento/lista afectados; todos los secretos en errores), además de entradas de auditoría, nombre de cliente y motivo de aprobación.
  - `av-mcp` redacta metadatos de `search_items`/`list_items`/`get_item`, mensajes de `vault_status`, errores del puente y diagnósticos de stderr.
  - `av-cli` redacta errores, diagnósticos, estado, doctor, avisos de importación y salida de configuración/sync.
- **Excepciones deliberadas**: `av generate` y `av export` conservan su salida funcional (el usuario pidió explícitamente un secreto nuevo o una exportación en texto plano), y la respuesta de `generate_password`/`generate_passphrase` de MCP no se redacta porque su propósito es devolver un secreto recién generado. Los secretos almacenados nunca se devuelven por MCP.
- **Límites**: un secreto arbitrario sin patrón reconocible solo se redacta si está registrado en `Redactor` (p. ej. desde la bóveda) o aparece en un formato etiquetado/codificado reconocible; texto libre con contraseñas cortas o sin estructura no se puede distinguir de una palabra normal. La primera barrera sigue siendo no exponer secretos en el diseño.

### 4.4 MCP remoto opcional (Streamable HTTP)

- Por defecto el MCP solo usa stdio y el puente IPC local. El modo remoto se activa explícitamente en **Ajustes → MCP y agentes remotos** o con `agentvault-mcp --http`.
- El listener HTTP escucha exclusivamente en `127.0.0.1:8788/mcp`. Para agentes remotos (Muse, Rockbot, etc.) se publica con `tailscale serve --https=8443` (solo tailnet) o Cloudflare Tunnel (+ Cloudflare Access recomendado).
- Toda petición `/mcp` exige `Authorization: Bearer <token>` de 256 bits comparado en tiempo constante; sin token responde `401`. El token se guarda en `mcp.json` junto a la bóveda (`0600` en Unix) o se pasa por `AGENTVAULT_MCP_TOKEN`; nunca se registra en logs ni se usa como contraseña maestra.
- El servidor HTTP de `rmcp` rechaza cabeceras `Origin` de navegador (mitiga DNS rebinding/CSRF). La validación de `Host` se relaja porque Tailscale y Cloudflare reescriben el hostname; el token Bearer y la ausencia de CORS son la barrera efectiva.
- Las herramientas remotas siguen pasando por el puente IPC local y por la sesión desbloqueada de la app. `get_item` sigue redactado; `use_secret` exige aprobación humana en el equipo de la app. El modal y la auditoría usan el `clientInfo` del cliente MCP (p. ej. `Muse v1.0 (MCP HTTP remoto)`).
- Si la app se bloquea o se cierra, el listener deja de servir operaciones de bóveda (o se apaga con el proceso). El enlace Tailscale se retira al desactivar el modo remoto o el toggle de Tailscale.

## 5. Portapapeles

- La ruta por defecto de `use_secret` es **inserción directa** (`action=type`): enfoca la ventana capturada, verifica el foco e inyecta eventos Unicode sin tocar el portapapeles. Windows usa `SendInput`; macOS usa `osascript` para reactivar el PID y `enigo` con permiso de Accesibilidad; Linux X11 usa `_NET_ACTIVE_WINDOW` + `enigo` (en Wayland sin XWayland se indica usar `action=clipboard`).
- El portapapeles solo se usa si el usuario aprueba explícitamente `action=clipboard` o pulsa copiar en la UI.
- `copy_value` copia el valor real aunque esté enmascarado; secretos muestran toast "Secreto copiado · se borrará en 20 s"; a los 20 s se limpia el portapapeles solo si sigue conteniendo exactamente el valor copiado.
- Limitación: si otra app leyó el portapapeles antes de la limpieza, no hay protección posible.
- No se copia nada automáticamente sin acción del usuario o aprobación de agente.

### 5.1 Autocompletado inteligente

- El matching de candidatos es 100 % local y usa solo metadatos no secretos: título de la ventana externa, nombre del proceso y título/URLs/etiqueta de los logins. No consulta servicios externos ni envía el contenido enfocado a la red.
- El autocompletado solo se activa por una acción explícita del usuario: botón **Autocompletar**, entrada de la command palette o atajo global `Ctrl+Shift+L` en Windows. El ajuste **Autocompletado** (activado por defecto) permite desactivarlo por completo.
- Antes de insertar se exige una coincidencia local inequívoca; si hay varias coincidencias o ninguna supera el umbral, la app muestra un selector para que el usuario elija. Nunca se elige automáticamente entre credenciales ambiguas.
- La inserción verificada está disponible en Windows: antes de escribir el usuario se exige un campo editable y, en navegadores, que pertenezca al documento de la página (se rechaza la barra de direcciones/chrome del navegador); después de `Tab` se exige mediante UI Automation que el foco esté en un campo con `IsPassword`, y solo entonces se escribe la contraseña. Si falla cualquier verificación no se escribe la contraseña. En macOS/Linux X11 el autocompletado directo falla cerrado y remite a los botones de copiar hasta disponer de verificación nativa equivalente.
- El atajo global se registra con `RegisterHotKey` y solo actúa cuando una ventana externa tiene el foco; si AgentVault está bloqueada, muestra la pantalla de desbloqueo en lugar de insertar nada.

## 6. Generadores y TOTP

- CSPRNG: `rand::rngs::OsRng` con muestreo por rechazo para índices uniformes (sin sesgo módulo).
- Contraseñas: longitud 8–256; al menos una clase activa; `require_each` garantiza una de cada clase y baraja con Fisher–Yates; `exclude_ambiguous` elimina `0 O o 1 l I |`; entropía estimada `length * log2(|alfabeto|)`.
- Passphrases: 3–12 palabras únicas de la wordlist BIP-39 inglesa embebida (2048 palabras, 11 bits/palabra); separador configurable (≤8 caracteres); número opcional de dos dígitos; sin repetición de palabras.
- TOTP: RFC 6238 con HMAC-SHA1/256/512, 6–8 dígitos, periodo 1–300 s (por defecto 6/30/SHA1). Secretos base32 toleran mayúsculas/minúsculas, espacios, guiones y padding. Tests con vectores RFC 6238.

## 7. Import/export

- Exportar JSON/CSV produce **texto plano con secretos**: la UI/CLI avisa explícitamente y la CLI exige `--force` para sobrescribir.
- La bóveda `.avault` es en sí misma el backup cifrado; copiarla no expone secretos.
- Las importaciones usan datos sintéticos en tests; no se incluyen fixtures con secretos reales.
- Bitwarden JSON/CSV, 1Password CSV y CSV genérico validan cabeceras y omiten filas sin título.

## 8. Privacidad y red

- Sin telemetría ni analytics.
- La app solo hace peticiones de red para: comprobar GitHub Releases (configurable, activo por defecto), sincronizar con el relay configurado y descargar iconos de sitios de los logins (configurable, activo por defecto). `av-core` no abre red salvo en `av_core::sync` cuando se invoca explícitamente; la extracción del host para iconos es pura y sin red.
- **Iconos de sitios**: la descarga va directamente al dominio del login o a los recursos de icono declarados por su propia página (`<link rel="icon">`), nunca a un servicio de favicons de terceros. Solo HTTPS, hosts y resoluciones DNS públicas (se rechazan loopback, IPs privadas, link-local, CGNAT, benchmarking y documentación), sin cookies, autenticación ni redirecciones, con timeout de 4 s y máximo 512 KB. Solo se aceptan imágenes raster que se decodifican, recortan a 64×64 y re-codifican como PNG (se rechaza SVG remoto). La caché vive junto a la bóveda como `icons/<sha256(host)>.png` (el nombre no revela el dominio) y se puede desactivar en **Ajustes → Iconos de sitios**.
- `av-mcp` y el puente IPC local no usan red; `rmcp` está limitado a `server`, `transport-io`, `macros`, `base64`.
- El canal interproceso de agentes es el endpoint local del usuario (named pipe / Unix socket).

## 9. Sync zero-knowledge

- El relay (`agentvault-relay`) recibe únicamente el envelope `.avault` cifrado, `vault_id`, versión, SHA-256/etag, tamaño y timestamp. No parsea el payload ni tiene claves.
- El cliente (`av-core::sync`) descarga el envelope remoto, lo descifra en memoria con la DEK de la sesión desbloqueada, fusiona por elemento (timestamp más reciente gana; papelera y tombstones incluidos), re-cifra con nonce nuevo y sube con `If-Match` optimista y reintentos acotados.
- Si la bóveda se bloquea durante un sync en curso, la sesión devuelta por el hilo de fondo se descarta y nunca se restaura.
- El token bearer del relay se guarda en `sync.json` con permisos `0600` en Unix o se inyecta con `AGENTVAULT_SYNC_TOKEN`; nunca se acepta como argumento de línea de comandos. No es la contraseña maestra.
- Al exponer el relay por Cloudflare Tunnel se recomienda token largo aleatorio y, además, Cloudflare Access o política privada. El túnel debe apuntar a `127.0.0.1`.
- Pruebas: `av-relay` cubre autenticación, conflicto de ETag y sincronización real entre dos bóvedas clonadas con edición offline, papelera y tombstone.

## 10. Divulgación de vulnerabilidades

Proyecto open source. Si detectas una vulnerabilidad, evita publicar detalles explotables en un issue público; usa el canal privado de seguridad del repositorio (Security Advisories) o contacta con el mantenedor con pasos de reproducción y alcance. No incluyas secretos reales en el reporte.

## 11. Lista de verificación para PRs sensibles

- [ ] ¿Algún secreto puede aparecer en `Debug`, `Display`, logs, errores, stdout MCP o respuestas IPC?
- [ ] ¿Se usa `SecretString`/`Zeroizing` para todo dato sensible nuevo?
- [ ] ¿Cambia el formato `.avault`, KDF, AEAD o AAD? → actualizar este documento, tests de manipulación y ADR.
- [ ] ¿Nueva herramienta MCP? → scope mínimo, sin secretos en descripción/logs; si usa secretos, solo vía aprobación y sin devolver el valor; test de denegación y de no fuga.
- [ ] ¿Se preserva la escritura atómica y los permisos?
- [ ] ¿Tests sin secretos reales ni red?
- [ ] ¿Nueva petición de red? → justificar origen directo, validar host público, aplicar timeouts/límites y no enviar secretos ni cookies.
- [ ] ¿Un cambio de sync deja claro que el relay solo ve ciphertext y metadatos? ¿Los tests no envían secretos en claro ni aceptan ETags obsoletos?
