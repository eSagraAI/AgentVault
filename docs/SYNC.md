# Sync zero-knowledge

AgentVault puede sincronizar una bóveda entre dispositivos mediante un **relay local privado** o ese mismo relay expuesto con **Cloudflare Tunnel**. El relay es deliberadamente tonto: solo recibe y devuelve el archivo `.avault` ya cifrado y metadatos mínimos de concurrencia.

## Qué viaja y qué no

| Viaja al relay | Nunca viaja al relay |
| --- | --- |
| Archivo `.avault` cifrado (XChaCha20-Poly1305) | Contraseña maestra |
| `vault_id` (UUID) | KEK derivada con Argon2id |
| Versión, ETag SHA-256, tamaño y fecha UTC | DEK sin envolver |
| Token bearer (si el relay lo exige) | Títulos, usuarios, URLs, notas, TOTP o secretos en claro |

El merge ocurre siempre en el cliente, en memoria, con la DEK de la sesión desbloqueada. El relay no parsea el interior del envelope ni dispone de claves para hacerlo.

## Componentes

- `av-sync`: protocolo HTTP, DTO `VaultMeta`, configuración `sync.json` y cliente bloqueante con `ureq`.
- `av-core::sync`: orquestación `sync_vault`, merge de bóvedas por elemento (timestamp más reciente gana, con papelera y tombstones de borrado permanente).
- `av-relay` / `agentvault-relay`: servidor HTTP local sin dependencias async, con autenticación bearer opcional, `If-Match`/ETag obligatorio y retención de las últimas revisiones cifradas.
- `av-app`: sección **Ajustes → Sincronización** con activación, sync automático cada minuto mientras la bóveda está desbloqueada, botón **Sincronizar ahora** y estado visible.
- `av`: comandos `av sync` y `av sync-config`.

## Inicio rápido local

1. Compila los binarios:

   ```bash
   cargo xtask build
   ```

2. Arranca el relay en loopback con token:

   ```bash
   export AGENTVAULT_RELAY_TOKEN="$(openssl rand -hex 32)"
   target/debug/agentvault-relay --bind 127.0.0.1:8787 --data-dir ./relay-data
   ```

   En PowerShell:

   ```powershell
   $env:AGENTVAULT_RELAY_TOKEN = "tu-token-largo-y-aleatorio"
   .\target\debug\agentvault-relay.exe --bind 127.0.0.1:8787 --data-dir .\relay-data
   ```

3. Configura el cliente (misma máquina o cualquier dispositivo que alcance el relay):

   ```bash
   av sync-config --relay http://127.0.0.1:8787 --auto-sync
   printf '%s' "$AGENTVAULT_RELAY_TOKEN" | av sync-config --token-stdin
   ```

   `sync.json` se guarda junto a la bóveda con permisos `0600` en Unix. `AGENTVAULT_SYNC_TOKEN` tiene prioridad sobre el token guardado. Nunca se pide el token por argumento de línea de comandos.

4. Sincroniza:

   ```bash
   av sync
   ```

   O desde la app: **Ajustes → Sincronización → Activar** y **Sincronizar ahora**.

## Cloudflare Tunnel

El relay sigue escuchando solo en `127.0.0.1:8787`; el túnel publica ese puerto local con TLS:

```bash
cloudflared tunnel login
cloudflared tunnel create agentvault-sync
cloudflared tunnel route dns agentvault-sync sync.example.com
cloudflared tunnel run agentvault-sync
```

O para una prueba rápida con URL efímera:

```bash
cloudflared tunnel --url http://127.0.0.1:8787
```

Configura `https://sync.example.com` en `sync.json`:

```bash
av sync-config --relay https://sync.example.com
```

Recomendaciones obligatorias al exponerlo fuera de loopback:

- Define `AGENTVAULT_RELAY_TOKEN` con al menos 32 bytes aleatorios; el relay lo compara en tiempo constante y responde `401` sin él.
- Añade además **Cloudflare Access** (service token) o una política de acceso privada; el token bearer del relay es la última barrera, no la única si el túnel es público.
- No ejecutes el relay como administrador. Su directorio de datos solo contiene ciphertext, pero debe ser privado (`0700` en Unix).

## API del relay

Todas las rutas `/v1/*` exigen `Authorization: Bearer <token>` cuando hay token configurado.

| Método | Ruta | Comportamiento |
| --- | --- | --- |
| `GET` | `/health` | Estado del relay (sin autenticación). |
| `GET` | `/v1/vaults/{uuid}` | Metadatos de la última revisión (`VaultMeta`) o `404`. |
| `GET` | `/v1/vaults/{uuid}/blob` | Bytes cifrados de la última revisión; `?version=N` para una revisión histórica. Cabeceras `X-AV-Version`, `X-AV-Etag`, `ETag`. |
| `PUT` | `/v1/vaults/{uuid}` | Sube un envelope cifrado. En creación usa `If-Match: *`; en actualización exige el ETag actual. Devuelve `200`/`201` con `VaultMeta` o `409` con los metadatos remotos actuales. |

Límites: 32 MiB por envelope, cabeceras 64 KiB, 5 revisiones cifradas por bóveda por defecto (`--history N`).

## Conflictos y merge

1. El cliente comprueba el ETag remoto frente al SHA-256 de su archivo local cifrado. Si coinciden, no hace nada.
2. Si difieren, descarga el último envelope cifrado y lo descifra en memoria con la DEK de la sesión.
3. Fusiona por `id` de elemento usando el timestamp más reciente entre elemento activo, papelera y tombstone de borrado permanente. Los empates usan un desempate determinista sobre el contenido serializado.
4. Guarda el resultado localmente y lo sube con `If-Match` usando el ETag descargado. Si otro dispositivo subió mientras tanto (`409`), reintenta el ciclo hasta 5 veces.
5. La UI mantiene la sesión bloqueada mientras tanto; si la bóveda se bloquea durante un sync en curso, la sesión devuelta se descarta y nunca se restaura.

El nombre de la bóveda y el saneado de papelera expirada siguen siendo locales. El borrado permanente se propaga mediante tombstones (`Vault.tombstones`) para evitar que otro dispositivo resucite el elemento. La purga de tombstones antiguos queda como mejora futura.

## Configuración (`sync.json`)

```json
{
  "schema_version": 1,
  "enabled": true,
  "relay_url": "https://sync.example.com",
  "token": "opcional; mejor usar AGENTVAULT_SYNC_TOKEN o permisos 0600",
  "auto_sync": true
}
```

`av sync-config` modifica el archivo sin exponer el token en la salida:

```bash
av sync-config --relay http://127.0.0.1:8787 --enable --auto-sync
printf '%s' "$TOKEN" | av sync-config --token-stdin
av sync-config --disable
av sync-config --clear-token
av sync-config --json
```

## Verificación local

```bash
cargo test -p av-sync -p av-relay
cargo test -p av-core merge_prefers_newer_edit_and_propagates_tombstones
```

`av-relay` incluye una prueba end-to-end con dos bóvedas clonadas: creación de revisión remota, edición offline en ambos dispositivos, convergencia de elementos, borrado a papelera y propagación de purga mediante tombstone.

## Límites conocidos

- No hay adjuntos cifrados todavía; el protocolo puede añadir blobs separados con el mismo esquema de ETag.
- La resolución de conflictos es last-writer-wins por elemento (según reloj UTC local del dispositivo), no un CRDT de campos.
- El relay no implementa compresión ni cifrado adicional extremo a extremo: el envelope ya está cifrado y autenticado por el cliente.
- El token en `sync.json` es un secreto de acceso al relay, no la contraseña maestra; para máxima comodidad usa `AGENTVAULT_SYNC_TOKEN` o el llavero del sistema en el futuro.
