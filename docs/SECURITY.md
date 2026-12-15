# Seguridad de AgentVault

> **Aviso**: AgentVault `0.1.0` es una base técnica privada, **sin auditoría externa**. No la uses como única copia de credenciales críticas. Este documento define el modelo de amenazas y los invariantes que el código debe cumplir; se actualiza con cada cambio de formato, cripto o permisos.

## 1. Modelo de amenazas

### En alcance (debemos proteger)

| Amenaza | Mitigación |
| --- | --- |
| Robo del archivo `vault.avault` | Cifrado autenticado del payload completo con clave derivada de la master password (Argon2id). |
| Fuerza bruta offline | Argon2id memory-hard (64 MiB, 3 pasadas, 4 hilos por defecto), sal única de 16 bytes; parámetros guardados y validados en cabecera. |
| Manipulación del archivo | AEAD XChaCha20-Poly1305 con AAD que liga formato, versión, `vault_id` y parámetros KDF/sal; escritura atómica; sin distinguir contraseña incorrecta de manipulación. |
| Fuga por logs, `Debug` o errores | `SecretString` redacta `Debug`; errores no incluyen secretos; el servidor MCP no imprime nada por stdout salvo JSON-RPC. |
| Fuga en memoria al bloquear | Clave en `Zeroizing<[u8; 32]>`; `SecretString` zeroiza en `Drop`; al bloquear se descarta la sesión y se limpia el formulario. |
| Exfiltración vía agentes | Política por defecto solo metadatos; MCP sin master password; revelar secretos requiere aprobación humana explícita con TTL (Fase 3); auditoría de accesos (Fase 3). |
| Fuga por portapapeles | Copia explícita; los secretos se borran a los 20 s si el portapapeles sigue conteniendo el valor; aviso visible. |
| Exposición de metadatos secretos | `ItemSummary` y búsqueda usan solo campos no secretos; contraseñas/claves/notas/cuerpo de tarjeta no se indexan ni listan. |

### Fuera de alcance (limitaciones conocidas)

- **Sistema operativo comprometido**: malware, keylogger, debugger, suspensión a disco, GPU/teclado malicioso, root/admin. No hay protección posible frente a un atacante con control del kernel o del usuario mientras la bóveda está desbloqueada.
- **Coerción física**: no hay negación plausible ni borrado remoto.
- **Fuga por hardware**: canal lateral, memoria congelada (cold boot) o ataques de canal lateral sobre Argon2/AEAD.
- **Master password débil**: la política de UI exige una fuerza mínima, pero la seguridad real depende de la entropía elegida por el usuario.
- **Pérdida de la master password**: no hay recuperación en `0.1.0`. El cifrado es zero-knowledge; perder la contraseña implica perder la bóveda.
- **Sincronización/nube**: no existe en `0.1.0`; si se añade, tendrá su propio análisis.
- **Confianza en dependencias y toolchain**: mitigada con dependencias mínimas, versiones fijadas y `Cargo.lock` versionado, pero no auditada formalmente.

## 2. Especificación criptográfica (`0.1.0`)

### 2.1 Derivación de clave

- Algoritmo: **Argon2id** (`Algorithm::Argon2id`, `Version::V0x13`, crate `argon2 0.5`).
- Sal: 16 bytes aleatorios del CSPRNG del SO (`OsRng`), única por bóveda.
- Parámetros por defecto: `m_cost_kib = 65_536` (64 MiB), `t_cost = 3`, `p_cost = 4`, salida 32 bytes.
- Validación al abrir: `m_cost_kib ∈ [8, 1_048_576]`, `t_cost ∈ [1, 32]`, `p_cost ∈ [1, 16]`, `m_cost_kib ≥ 8 × p_cost`, algoritmo `"argon2id"`.

### 2.2 Cifrado autenticado

- Algoritmo: **XChaCha20-Poly1305** (`chacha20poly1305 0.10`), clave de 32 bytes, nonce aleatorio de 24 bytes por cada escritura.
- AAD: bytes UTF-8 de
  `"{format}|{version}|{vault_id}|{algorithm}|{salt_b64}|{m_cost_kib}|{t_cost}|{p_cost}"`.
- Cualquier cambio en formato, versión, id, algoritmo, sal o costes KDF provoca fallo de autenticación (o error de formato/versión antes de descifrar).
- Un fallo de descifrado se traduce siempre en `VaultError::InvalidPassword` ("contraseña incorrecta o bóveda alterada") para no dar oráculos.

### 2.3 Formato en disco `.avault` (versión 1)

```json
{
  "format": "agentvault",
  "version": 1,
  "vault_id": "uuid-v4",
  "kdf": {
    "algorithm": "argon2id",
    "salt": "base64(16 bytes)",
    "m_cost_kib": 65536,
    "t_cost": 3,
    "p_cost": 4
  },
  "nonce": "base64(24 bytes)",
  "ciphertext": "base64(XChaCha20Poly1305(JSON(Vault)))"
}
```

- El `Vault` descifrado incluye `schema_version = 1`, `id` (debe coincidir con `vault_id`), nombre, items y timestamps.
- `schema_version` distinto de 1 → `UnsupportedVersion`.
- El archivo no contiene títulos, usuarios, URLs, notas ni secretos en claro (test explícito en `av-core`).

### 2.4 Escritura y bloqueo

- `write_atomic`: crear directorio si falta; escribir en `.nombre.<uuid>.tmp` con `create_new`; en Unix `mode(0o600)`; `sync_all`; `rename` sobre el destino; limpiar temporal si falla; fsync del directorio en Unix.
- `VaultSession::save` solo escribe si `dirty`; actualiza `updated_at`; rota nonce.
- No existe todavía DEK envuelta: cambiar la contraseña maestra requiere re-cifrar todo (Fase 1). Hasta entonces no hay cambio de contraseña en UI.

## 3. Secretos en memoria

- `SecretString`:
  - `Debug` siempre `SecretString([REDACTED])`.
  - `Drop` ejecuta `zeroize` sobre el buffer `String`.
  - serde solo se usa dentro del payload cifrado; nunca se serializa a logs ni a IPC.
- Clave derivada: `zeroize::Zeroizing<[u8; 32]>` en `VaultSession`.
- Al bloquear: `session = None`, `password.zeroize()`, `confirm_password.zeroize()`, se descarta el modal (su `Drop` zeroiza la contraseña nueva).
- Limitación honesta: el zeroizado en Rust es best-effort frente a copias del asignador, swap del SO o crash dumps; no hay `mlock`/paginación bloqueada todavía (Fase 6).

## 4. Seguridad de agentes (MCP local)

### 4.1 Estado actual (`0.1.0`)

- `av-mcp` **no abre la bóveda** ni recibe la master password.
- `vault_status` solo comprueba si existe el archivo en la ruta resuelta (`AGENTVAULT_PATH` o ruta por defecto) y reporta `unlocked = false`, `bridge_available = false`.
- `generate_password` usa el CSPRNG del SO localmente; no toca la bóveda.
- No existen aún herramientas que lean o revelen secretos; por tanto no hay exfiltración por MCP en esta base.

### 4.2 Diseño objetivo (Fase 3, vinculante)

- La app de escritorio es la **única** dueña de la sesión desbloqueada y abre un endpoint local por usuario (named pipe en Windows; Unix socket con permisos de usuario).
- `av-mcp` es un puente sin clave: traduce MCP ↔ `AppRequest` de `av-ipc`.
- Política por defecto: `vault_status` + `vault_search` (metadatos no secretos). `vault_reveal`, `totp_read`, `vault_write`, `clipboard_write` están denegados hasta aprobación explícita.
- Aprobación en UI: muestra agente/cliente, herramienta, elemento y campo; concede un grant temporal (TTL por defecto 60 s, configurable) o deniega. Sin aprobación → error, sin filtrar si el elemento existe.
- Los grants se invalidan al bloquear la bóveda, caducar o revocarlos manualmente.
- Auditoría local: timestamp, cliente/agente, tool, id de elemento, scopes solicitados, resultado (permitido/denegado/expirado); **nunca** valores secretos.
- `get_item` por defecto devuelve campos redactados/metadatos; el secreto solo viaja con grant de `vault_reveal` activo y se recomienda mostrarlo una sola vez.
- El canal IPC no acepta conexiones de red; no hay TCP/HTTP.

## 5. Portapapeles

- `copy_value` copia el valor real aunque esté enmascarado (acción explícita del usuario).
- Secretos: toast "Secreto copiado · se borrará en 20 s"; a los 20 s se lee el portapapeles y solo se limpia si sigue conteniendo exactamente el valor copiado (evita borrar algo que el usuario copió después).
- Limitación: si otra app leyó el portapapeles antes de la limpieza, no hay protección posible.
- No se copia nada automáticamente sin acción del usuario.

## 6. Generador de contraseñas

- CSPRNG: `rand::rngs::OsRng` con muestreo por rechazo para índices uniformes (sin sesgo módulo).
- Longitud 8–256; al menos una clase activa; si `require_each`, garantiza una de cada clase y baraja con Fisher–Yates.
- Conjuntos: minúsculas, mayúsculas, dígitos, símbolos `!@#$%^&*()-_=+[]{};:,.?`.
- `exclude_ambiguous` elimina `0 O o 1 l I |`.
- Entropía estimada: `length * log2(|alfabeto|)`; es una estimación, no una prueba de fortaleza real.

## 7. Privacidad y red

- Sin telemetría, sin analytics, sin comprobaciones de red, sin actualizaciones automáticas en `0.1.0`.
- `av-core`, `av-ipc` y `av-mcp` no realizan peticiones de red (features de `rmcp` limitadas a `server`, `transport-io`, `macros`, `base64`).
- `av-app` no usa HTTP.

## 8. Divulgación de vulnerabilidades

Proyecto privado en fase alpha. Si detectas una vulnerabilidad, no abras un issue público con detalles explotables: repórtala en privado al mantenedor del repositorio con pasos de reproducción y alcance. No incluyas secretos reales en el reporte.

## 9. Lista de verificación para PRs sensibles

- [ ] ¿Algún secreto puede aparecer en `Debug`, `Display`, logs, errores o stdout MCP?
- [ ] ¿Se usa `SecretString`/`Zeroizing` para todo dato sensible nuevo?
- [ ] ¿Cambia el formato `.avault`, KDF, AEAD o AAD? → actualizar este documento, tests de manipulación y ADR.
- [ ] ¿Nueva herramienta MCP? → scope mínimo, sin secretos en descripción/logs, aprobación si revela, test de denegación.
- [ ] ¿Se preserva la escritura atómica y los permisos?
- [ ] ¿Tests sin secretos reales ni red?
