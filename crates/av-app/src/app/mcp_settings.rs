//! Settings section, lifecycle and secure copy helpers for MCP access.

use av_mcp::http::{DEFAULT_HTTP_PATH, HttpServerConfig, spawn_http_server};
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::{
    AppView,
    settings::{action_button, choice_pill, pref_row, pref_section, toggle_switch},
};
use crate::{
    i18n::{Locale, locale, t},
    mcp_remote::{DEFAULT_TAILSCALE_HTTPS_PORT, McpMode, save_mcp_config},
    tailscale,
};

impl AppView {
    fn persist_mcp_config(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = save_mcp_config(&self.mcp_config_path, &self.mcp_config) {
            self.mcp_status = Some(err);
        }
        cx.notify();
    }

    pub(crate) fn set_mcp_mode(&mut self, mode: McpMode, cx: &mut Context<Self>) {
        if self.mcp_config.mode == mode {
            return;
        }
        if mode == McpMode::Local {
            self.mcp_config.mode = McpMode::Local;
            self.persist_mcp_config(cx);
            self.stop_remote_mcp(cx);
        } else {
            self.mcp_config.mode = McpMode::Remote;
            if let Err(err) = self.mcp_config.ensure_token() {
                self.mcp_status = Some(err);
                self.mcp_config.mode = McpMode::Local;
                cx.notify();
                return;
            }
            self.persist_mcp_config(cx);
            self.start_remote_mcp(cx);
        }
        cx.notify();
    }

    pub(crate) fn start_remote_mcp(&mut self, cx: &mut Context<Self>) {
        self.mcp_server = None;
        self.mcp_tailscale_url = None;
        self.mcp_tailscale_active = false;
        let token = match self.mcp_config.ensure_token() {
            Ok(token) => token,
            Err(err) => {
                self.mcp_status = Some(err);
                self.mcp_remote_url = None;
                cx.notify();
                return;
            }
        };
        if let Err(err) = save_mcp_config(&self.mcp_config_path, &self.mcp_config) {
            self.mcp_status = Some(err);
            self.mcp_remote_url = None;
            cx.notify();
            return;
        }
        let bind = format!("127.0.0.1:{}", self.mcp_config.port);
        match spawn_http_server(HttpServerConfig {
            bind,
            token,
            allowed_hosts: self.mcp_config.allowed_hosts.clone(),
        }) {
            Ok(handle) => {
                let url = format!("http://{}{}", handle.bind, DEFAULT_HTTP_PATH);
                self.mcp_status = Some(format!(
                    "{}: {url}",
                    t("Servidor MCP remoto activo", "Remote MCP server running")
                ));
                self.mcp_remote_url = Some(url);
                self.mcp_server = Some(handle);
                if self.mcp_config.tailscale_serve {
                    self.apply_tailscale(cx);
                }
            }
            Err(err) => {
                self.mcp_status = Some(format!(
                    "{}: {err}",
                    t(
                        "No se pudo iniciar el MCP remoto",
                        "Could not start remote MCP"
                    )
                ));
                self.mcp_remote_url = None;
            }
        }
        cx.notify();
    }

    fn stop_remote_mcp(&mut self, cx: &mut Context<Self>) {
        self.mcp_server = None;
        self.mcp_remote_url = None;
        self.mcp_tailscale_url = None;
        self.mcp_tailscale_busy = false;
        self.mcp_show_token = false;
        if self.mcp_tailscale_active {
            self.mcp_tailscale_active = false;
            let https_port = DEFAULT_TAILSCALE_HTTPS_PORT;
            std::thread::spawn(move || tailscale::disable_serve(https_port));
        }
        self.mcp_status = None;
        cx.notify();
    }

    pub(crate) fn set_mcp_tailscale_pref(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.mcp_config.tailscale_serve = enabled;
        self.persist_mcp_config(cx);
        if self.mcp_config.mode != McpMode::Remote || self.mcp_server.is_none() {
            cx.notify();
            return;
        }
        if enabled {
            self.apply_tailscale(cx);
        } else {
            self.mcp_tailscale_url = None;
            if self.mcp_tailscale_active {
                self.mcp_tailscale_active = false;
                let https_port = DEFAULT_TAILSCALE_HTTPS_PORT;
                std::thread::spawn(move || tailscale::disable_serve(https_port));
            }
            self.mcp_status = Some(
                t(
                    "MCP remoto activo sin enlace Tailscale.",
                    "Remote MCP active without a Tailscale link.",
                )
                .to_string(),
            );
        }
        cx.notify();
    }

    pub(crate) fn retry_tailscale(&mut self, cx: &mut Context<Self>) {
        self.apply_tailscale(cx);
    }

    fn apply_tailscale(&mut self, cx: &mut Context<Self>) {
        if self.mcp_config.mode != McpMode::Remote
            || self.mcp_server.is_none()
            || self.mcp_tailscale_busy
        {
            return;
        }
        self.mcp_tailscale_busy = true;
        self.mcp_tailscale_url = None;
        cx.notify();
        let port = self.mcp_config.port;
        let https_port = DEFAULT_TAILSCALE_HTTPS_PORT;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { tailscale::enable_serve(port, https_port) })
                .await;
            this.update(cx, |app, cx| {
                app.mcp_tailscale_busy = false;
                if app.mcp_config.mode != McpMode::Remote || app.mcp_server.is_none() {
                    if result.is_ok() {
                        std::thread::spawn(move || tailscale::disable_serve(https_port));
                    }
                    cx.notify();
                    return;
                }
                match result {
                    Ok(url) => {
                        app.mcp_tailscale_active = true;
                        app.mcp_tailscale_url = Some(url.clone());
                        app.mcp_status = Some(format!(
                            "{}: {url}",
                            t("Enlace Tailscale activo", "Tailscale link active")
                        ));
                    }
                    Err(err) => {
                        app.mcp_tailscale_active = false;
                        app.mcp_status = Some(format!("{}: {err}", t("Tailscale", "Tailscale")));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn toggle_mcp_token_visible(&mut self, cx: &mut Context<Self>) {
        self.mcp_show_token = !self.mcp_show_token;
        cx.notify();
    }

    pub(crate) fn copy_mcp_token(&mut self, cx: &mut Context<Self>) {
        let Some(token) = self.mcp_config.token.clone() else {
            self.show_toast(t("Aún no hay token MCP.", "There is no MCP token yet."), cx);
            return;
        };
        self.copy_value(token, true, cx);
    }

    pub(crate) fn copy_mcp_url(&mut self, remote: bool, cx: &mut Context<Self>) {
        let url = if remote {
            self.mcp_tailscale_url.clone()
        } else {
            self.mcp_remote_url.clone()
        };
        match url {
            Some(url) => self.copy_value(url, false, cx),
            None => self.show_toast(
                t(
                    "El servidor MCP remoto no está activo.",
                    "Remote MCP server is not running.",
                ),
                cx,
            ),
        }
    }

    pub(crate) fn copy_mcp_tunnel_command(&mut self, cx: &mut Context<Self>) {
        let command = format!(
            "cloudflared tunnel --url http://127.0.0.1:{}",
            self.mcp_config.port
        );
        self.copy_value(command, false, cx);
    }

    pub(crate) fn copy_remote_mcp_config(&mut self, cx: &mut Context<Self>) {
        self.copy_mcp_config(cx);
    }

    pub(crate) fn mcp_setup_prompt(&self) -> String {
        let binary_name = if cfg!(target_os = "windows") {
            "agentvault-mcp.exe"
        } else {
            "agentvault-mcp"
        };
        let mcp_bin = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join(binary_name)))
            .unwrap_or_else(|| std::path::PathBuf::from(binary_name));
        let local_config = serde_json::json!({
            "mcpServers": {
                "agentvault": {
                    "command": mcp_bin.to_string_lossy().to_string(),
                    "args": ["--stdio"],
                    "env": {
                        "AGENTVAULT_PATH": self.vault_path.to_string_lossy().to_string(),
                        "AGENTVAULT_AGENT_NAME": "Nombre del agente (opcional)",
                    }
                }
            }
        });
        let local_json = serde_json::to_string_pretty(&local_config).unwrap_or_default();
        let port = self.mcp_config.port;
        let local_url = self
            .mcp_remote_url
            .clone()
            .unwrap_or_else(|| format!("http://127.0.0.1:{port}{DEFAULT_HTTP_PATH}"));
        let remote_url = self
            .mcp_tailscale_url
            .clone()
            .or_else(|| self.mcp_remote_url.clone())
            .unwrap_or_else(|| {
                format!(
                    "https://<equipo>.<tailnet>.ts.net:{DEFAULT_TAILSCALE_HTTPS_PORT}{DEFAULT_HTTP_PATH}"
                )
            });
        let token = self
            .mcp_config
            .token
            .clone()
            .unwrap_or_else(|| "PENDIENTE_DE_GENERAR_EN_AJUSTES".to_string());
        let remote_config = serde_json::json!({
            "mcpServers": {
                "agentvault": {
                    "type": "http",
                    "url": remote_url,
                    "headers": {
                        "Authorization": format!("Bearer {token}")
                    }
                }
            }
        });
        let remote_json = serde_json::to_string_pretty(&remote_config).unwrap_or_default();
        let remote_active = self.mcp_config.mode == McpMode::Remote && self.mcp_server.is_some();
        let sync_url = self.sync_config.relay_url.trim_end_matches('/');

        let mut out = String::new();
        match locale() {
            Locale::Es => {
                out.push_str("# Prompt de configuración de AgentVault (MCP + sync)\n\n");
                out.push_str("Eres un agente técnico que va a ayudar a configurar AgentVault y a conectar agentes como Muse o Rockbot. Sigue estas instrucciones y explica al usuario lo que vayas a hacer antes de hacerlo.\n\n");
                out.push_str("## 1. Qué es AgentVault\n\n");
                out.push_str("- Gestor de contraseñas y secretos **local-first y zero-knowledge** escrito en Rust + GPUI.\n");
                out.push_str("- El archivo `.avault` solo guarda cabecera KDF (Argon2id), una DEK envuelta y ciphertext XChaCha20-Poly1305. La contraseña maestra y las claves nunca salen de la app.\n");
                out.push_str("- La app de escritorio es la única dueña de la sesión desbloqueada. El servidor MCP no abre la bóveda: reenvía las llamadas por IPC local (named pipe en Windows, Unix socket en macOS/Linux).\n");
                out.push_str("- **Los agentes nunca reciben secretos**: `get_item` devuelve siempre los campos secretos como `null`; `use_secret` pide a la app insertar directamente o copiar al portapapeles tras aprobación humana y devuelve solo una confirmación sin valor.\n");
                out.push_str("- La bóveda debe estar abierta y desbloqueada en AgentVault Desktop. Si se bloquea o se cierra la app, las herramientas de bóveda fallan cerradas. Todas las operaciones quedan en `vault.audit.jsonl`; los grants temporales duran 60 s y están acotados a agente + elemento + campo + acción + ventana destino.\n");
                out.push_str("- Herramientas MCP: `vault_status`, `search_items`, `list_items`, `get_item` (redactado), `use_secret` (requiere aprobación), `vault_health`, `generate_password` y `generate_passphrase` (estas dos funcionan offline).\n\n");
                out.push_str("## 2. MCP local (stdio)\n\n");
                out.push_str("Para agentes que corren en este mismo equipo, copia esta configuración en el cliente MCP:\n\n```json\n");
                out.push_str(&local_json);
                out.push_str("\n```\n\nEl cliente debe lanzar `agentvault-mcp --stdio`. `AGENTVAULT_PATH` es opcional para `vault_status`; `AGENTVAULT_AGENT_NAME` aparece en las aprobaciones.\n\n");
                out.push_str(
                    "## 3. MCP remoto para Muse, Rockbot y otros agentes (Streamable HTTP)\n\n",
                );
                out.push_str("1. En AgentVault Desktop abre **Ajustes → MCP y agentes remotos** y elige **Remoto**. La app arranca un listener Streamable HTTP solo en loopback (`");
                out.push_str(&local_url);
                out.push_str("`) con token Bearer obligatorio y, si Tailscale está disponible, publica automáticamente un enlace con `tailscale serve --https=8443`.\n");
                out.push_str("2. El token de 256 bits se guarda en `mcp.json` junto a la bóveda (permisos `0600` en Unix). No lo pegues en logs, repositorios ni capturas; si se filtra, vuelve a Local y regenera el token.\n");
                out.push_str("3. Configuración remota actual (incluye el token; trata este bloque como secreto):\n\n```json\n");
                out.push_str(&remote_json);
                out.push_str("\n```\n\n");
                out.push_str(&format!(
                    "- Estado actual del listener remoto: {}.\n",
                    if remote_active {
                        "activo"
                    } else {
                        "inactivo (actívalo en Ajustes → MCP y agentes remotos → Remoto)"
                    }
                ));
                out.push_str(&format!("- URL local: `{local_url}`.\n"));
                if let Some(url) = &self.mcp_tailscale_url {
                    out.push_str(&format!("- Enlace Tailscale actual: `{url}`.\n"));
                } else {
                    out.push_str("- Enlace Tailscale: actívalo con el toggle **Publicar con Tailscale** en Ajustes; se crea automáticamente si `tailscale` tiene sesión iniciada.\n");
                }
                out.push_str(&format!(
                    "- Alternativa Cloudflare Tunnel: `cloudflared tunnel --url http://127.0.0.1:{port}` y usa la URL resultante con `/mcp`, el mismo header `Authorization: Bearer <token>` y preferiblemente Cloudflare Access. El comando está en Ajustes → MCP y agentes remotos.\n"
                ));
                out.push_str("\nEn el cliente remoto usa transporte **Streamable HTTP** con la URL y la cabecera `Authorization`. Algunos clientes escriben `\"type\": \"http\"`, otros `\"transport\": \"http\"` o `\"type\": \"streamable-http\"`; el endpoint subyacente siempre es `/mcp`. Sin token la respuesta es `401`.\n\n");
                out.push_str("## 4. Reglas para el agente\n\n");
                out.push_str("- No intentes leer ni exfiltrar contraseñas, TOTP, API keys, notas, tarjetas o claves SSH: no existe herramienta que las devuelva.\n");
                out.push_str("- Para usar un secreto llama a `use_secret` con `id`, `field` y un `reason` breve; la acción por defecto `type` inserta el valor en la última ventana externa enfocada tras aprobación humana. La app muestra quién pide qué y el usuario decide.\n");
                out.push_str("- No automatices aprobaciones, no pidas grants permanentes y no repitas la misma llamada en bucle si el usuario deniega o caduca.\n");
                out.push_str("- Si `vault_status` indica bloqueada o puente no disponible, pide al usuario que abra/desbloquee AgentVault Desktop antes de continuar.\n\n");
                out.push_str("## 5. Sync zero-knowledge (opcional)\n\n");
                out.push_str("AgentVault puede sincronizar la bóveda entre dispositivos mediante un **relay local privado** o ese relay expuesto con **Cloudflare Tunnel**. El relay solo recibe el `.avault` cifrado y metadatos de versión/etag; nunca la contraseña maestra, KEK ni secretos en claro. Los cambios offline se fusionan en el cliente por elemento (timestamp más reciente gana, con papelera y tombstones) y se suben con `If-Match` optimista.\n\n");
                out.push_str("- En la app: **Ajustes → Sincronización** permite activar, programar cada minuto y usar **Sincronizar ahora**.\n");
                out.push_str("- Configuración CLI:\n\n```bash\n# Terminal 1: relay local privado con token\nAGENTVAULT_RELAY_TOKEN=\"$(openssl rand -hex 32)\" agentvault-relay --bind 127.0.0.1:8787\n\n# Terminal 2: cliente\nav sync-config --relay http://127.0.0.1:8787 --auto-sync\nprintf '%s' \"$AGENTVAULT_RELAY_TOKEN\" | av sync-config --token-stdin\nav sync\n```\n\n");
                out.push_str(&format!(
                    "- Relay configurado actualmente en `sync.json`: `{sync_url}` (estado: {}).\n",
                    if self.sync_config.enabled {
                        "activado"
                    } else {
                        "desactivado"
                    }
                ));
                out.push_str("- Para exponer el relay por Cloudflare Tunnel: `cloudflared tunnel --url http://127.0.0.1:8787`, usa la URL HTTPS en `sync-config` y protege el túnel con `AGENTVAULT_RELAY_TOKEN` largo y Cloudflare Access.\n");
                out.push_str(
                    "- Guía completa: `docs/SYNC.md` (API, merge, límites y seguridad).\n",
                );
            }
            Locale::En => {
                out.push_str("# AgentVault setup prompt (MCP + sync)\n\n");
                out.push_str("You are a technical agent helping configure AgentVault and connect agents such as Muse or Rockbot. Follow these instructions and explain what you are going to do before doing it.\n\n");
                out.push_str("## 1. What AgentVault is\n\n");
                out.push_str("- **Local-first, zero-knowledge** password and secret manager written in Rust + GPUI.\n");
                out.push_str("- The `.avault` file stores only a KDF header (Argon2id), a wrapped DEK and XChaCha20-Poly1305 ciphertext. The master password and keys never leave the app.\n");
                out.push_str("- AgentVault Desktop is the only owner of the unlocked session. The MCP server never opens the vault: it forwards calls over local IPC (named pipe on Windows, Unix socket on macOS/Linux).\n");
                out.push_str("- **Agents never receive secrets**: `get_item` always returns secret fields as `null`; `use_secret` asks the app to insert directly or copy to the clipboard after human approval and returns only a confirmation without the value.\n");
                out.push_str("- The vault must be open and unlocked in AgentVault Desktop. If it locks or the app closes, vault tools fail closed. Every operation is recorded in `vault.audit.jsonl`; temporary grants last 60 s and are scoped to agent + item + field + action + target window.\n");
                out.push_str("- MCP tools: `vault_status`, `search_items`, `list_items`, `get_item` (redacted), `use_secret` (approval required), `vault_health`, `generate_password` and `generate_passphrase` (the last two work offline).\n\n");
                out.push_str("## 2. Local MCP (stdio)\n\n");
                out.push_str("For agents running on this machine, paste this configuration into the MCP client:\n\n```json\n");
                out.push_str(&local_json);
                out.push_str("\n```\n\nThe client launches `agentvault-mcp --stdio`. `AGENTVAULT_PATH` is optional for `vault_status`; `AGENTVAULT_AGENT_NAME` appears in approvals.\n\n");
                out.push_str(
                    "## 3. Remote MCP for Muse, Rockbot and other agents (Streamable HTTP)\n\n",
                );
                out.push_str("1. In AgentVault Desktop open **Settings → MCP & remote agents** and choose **Remote**. The app starts a loopback-only Streamable HTTP listener (`");
                out.push_str(&local_url);
                out.push_str("`) with a mandatory bearer token and, when Tailscale is available, automatically publishes it with `tailscale serve --https=8443`.\n");
                out.push_str("2. The 256-bit token is stored in `mcp.json` next to the vault (`0600` on Unix). Do not paste it into logs, repositories or screenshots; if leaked, switch back to Local and regenerate it.\n");
                out.push_str("3. Current remote configuration (includes the token; treat this block as a secret):\n\n```json\n");
                out.push_str(&remote_json);
                out.push_str("\n```\n\n");
                out.push_str(&format!(
                    "- Current remote listener status: {}.\n",
                    if remote_active {
                        "running"
                    } else {
                        "stopped (enable it in Settings → MCP & remote agents → Remote)"
                    }
                ));
                out.push_str(&format!("- Local URL: `{local_url}`.\n"));
                if let Some(url) = &self.mcp_tailscale_url {
                    out.push_str(&format!("- Current Tailscale link: `{url}`.\n"));
                } else {
                    out.push_str("- Tailscale link: enable **Publish with Tailscale** in Settings; it is created automatically when `tailscale` is logged in.\n");
                }
                out.push_str(&format!(
                    "- Cloudflare Tunnel alternative: `cloudflared tunnel --url http://127.0.0.1:{port}` and use the resulting URL with `/mcp`, the same `Authorization: Bearer <token>` header and preferably Cloudflare Access. The command is available in Settings → MCP & remote agents.\n"
                ));
                out.push_str("\nIn the remote client use the **Streamable HTTP** transport with the URL and `Authorization` header. Some clients write `\"type\": \"http\"`, others `\"transport\": \"http\"` or `\"type\": \"streamable-http\"`; the underlying endpoint is always `/mcp`. Without a token the response is `401`.\n\n");
                out.push_str("## 4. Agent rules\n\n");
                out.push_str("- Never try to read or exfiltrate passwords, TOTP codes, API keys, notes, cards or SSH keys: no tool returns them.\n");
                out.push_str("- To use a secret call `use_secret` with `id`, `field` and a short `reason`; the default `type` action inserts the value into the last focused external window after human approval. The app shows who is asking for what and the user decides.\n");
                out.push_str("- Do not automate approvals, do not request permanent grants, and do not retry in a loop when the user denies or a grant expires.\n");
                out.push_str("- If `vault_status` reports locked or bridge unavailable, ask the user to open/unlock AgentVault Desktop before continuing.\n\n");
                out.push_str("## 5. Zero-knowledge sync (optional)\n\n");
                out.push_str("AgentVault can sync the vault between devices through a **private local relay** or that relay exposed with **Cloudflare Tunnel**. The relay only receives the encrypted `.avault` and version/etag metadata; never the master password, KEK or plaintext secrets. Offline changes are merged client-side per item (newest timestamp wins, including trash and tombstones) and uploaded with optimistic `If-Match`.\n\n");
                out.push_str("- In the app: **Settings → Sync** enables sync, schedules it every minute and provides **Sync now**.\n");
                out.push_str("- CLI configuration:\n\n```bash\n# Terminal 1: private local relay with token\nAGENTVAULT_RELAY_TOKEN=\"$(openssl rand -hex 32)\" agentvault-relay --bind 127.0.0.1:8787\n\n# Terminal 2: client\nav sync-config --relay http://127.0.0.1:8787 --auto-sync\nprintf '%s' \"$AGENTVAULT_RELAY_TOKEN\" | av sync-config --token-stdin\nav sync\n```\n\n");
                out.push_str(&format!(
                    "- Relay currently configured in `sync.json`: `{sync_url}` (status: {}).\n",
                    if self.sync_config.enabled {
                        "enabled"
                    } else {
                        "disabled"
                    }
                ));
                out.push_str("- To expose the relay through Cloudflare Tunnel: `cloudflared tunnel --url http://127.0.0.1:8787`, use the HTTPS URL in `sync-config` and protect the tunnel with a long `AGENTVAULT_RELAY_TOKEN` and Cloudflare Access.\n");
                out.push_str("- Full guide: `docs/SYNC.md` (API, merge, limits and security).\n");
            }
        }
        out
    }

    pub(crate) fn render_mcp_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let remote = self.mcp_config.mode == McpMode::Remote;
        let mut rows = vec![
            pref_row(
                t("Modo de acceso MCP", "MCP access mode").to_string(),
                Some(
                    if remote {
                        t(
                            "Servidor Streamable HTTP en loopback con token Bearer; listo para Tailscale o un túnel.",
                            "Streamable HTTP server on loopback with a bearer token; ready for Tailscale or a tunnel.",
                        )
                    } else {
                        t(
                            "Solo agentes locales por stdio y puente IPC de loopback.",
                            "Local agents only through stdio and the loopback IPC bridge.",
                        )
                    }
                    .to_string(),
                ),
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(choice_pill(
                        "mcp-mode-local",
                        t("Local", "Local"),
                        !remote,
                        cx.listener(|this, _, _, cx| this.set_mcp_mode(McpMode::Local, cx)),
                    ))
                    .child(choice_pill(
                        "mcp-mode-remote",
                        t("Remoto", "Remote"),
                        remote,
                        cx.listener(|this, _, _, cx| this.set_mcp_mode(McpMode::Remote, cx)),
                    ))
                    .into_any_element(),
            ),
            pref_row(
                t("Permitir operaciones de agentes", "Allow agent operations").to_string(),
                Some(
                    t(
                        "Los agentes solo ven metadatos y pueden pedir use_secret; nunca reciben secretos.",
                        "Agents only see metadata and may request use_secret; they never receive secrets.",
                    )
                    .to_string(),
                ),
                toggle_switch(
                    "pref-agent-access",
                    t("Permitir operaciones de agentes", "Allow agent operations"),
                    self.agent_access_enabled,
                    cx.listener(|this, _, _, cx| this.toggle_agent_access(cx)),
                ),
            ),
        ];

        if remote {
            let port = self.mcp_config.port;
            let status = self
                .mcp_status
                .clone()
                .unwrap_or_else(|| t("Sin iniciar", "Not started").to_string());
            let local_url = self
                .mcp_remote_url
                .clone()
                .unwrap_or_else(|| format!("http://127.0.0.1:{port}{DEFAULT_HTTP_PATH}"));
            rows.push(pref_row(
                t("URL MCP local", "Local MCP URL").to_string(),
                Some(format!("{local_url} · {status}")),
                action_button(
                    "mcp-copy-url",
                    t("Copiar URL", "Copy URL"),
                    cx.listener(|this, _, _, cx| this.copy_mcp_url(false, cx)),
                ),
            ));

            let tailscale_description = if self.mcp_tailscale_busy {
                t(
                    "Creando enlace con tailscale serve…",
                    "Creating link with tailscale serve…",
                )
                .to_string()
            } else if let Some(url) = &self.mcp_tailscale_url {
                url.clone()
            } else if self.mcp_config.tailscale_serve {
                t(
                    "Se crea automáticamente con tailscale serve al activar Remoto.",
                    "Created automatically with tailscale serve when Remote is enabled.",
                )
                .to_string()
            } else {
                t(
                    "Desactivado; usa Cloudflare Tunnel o tailscale serve manualmente.",
                    "Disabled; use Cloudflare Tunnel or run tailscale serve manually.",
                )
                .to_string()
            };
            rows.push(pref_row(
                t("Publicar con Tailscale", "Publish with Tailscale").to_string(),
                Some(
                    t(
                        "Crea automáticamente tailscale serve --https=8443 apuntando al listener local.",
                        "Automatically creates tailscale serve --https=8443 pointing at the local listener.",
                    )
                    .to_string(),
                ),
                toggle_switch(
                    "pref-mcp-tailscale",
                    t("Publicar con Tailscale", "Publish with Tailscale"),
                    self.mcp_config.tailscale_serve,
                    cx.listener(|this, _, _, cx| {
                        this.set_mcp_tailscale_pref(!this.mcp_config.tailscale_serve, cx)
                    }),
                ),
            ));
            let tailscale_control = if self.mcp_tailscale_url.is_some() {
                action_button(
                    "mcp-copy-tailscale-url",
                    t("Copiar enlace", "Copy link"),
                    cx.listener(|this, _, _, cx| this.copy_mcp_url(true, cx)),
                )
            } else {
                action_button(
                    "mcp-tailscale-retry",
                    t("Crear enlace", "Create link"),
                    cx.listener(|this, _, _, cx| this.retry_tailscale(cx)),
                )
            };
            rows.push(pref_row(
                t("Enlace Tailscale", "Tailscale link").to_string(),
                Some(tailscale_description),
                tailscale_control,
            ));

            let token_description = if self.mcp_show_token {
                self.mcp_config.token.clone().unwrap_or_default()
            } else if self.mcp_config.token.is_some() {
                "••••••••••••••••••••••••••••••••".to_string()
            } else {
                t(
                    "Se generará al activar Remoto.",
                    "Generated when Remote is enabled.",
                )
                .to_string()
            };
            let token_control = div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(action_button(
                    "mcp-toggle-token",
                    if self.mcp_show_token {
                        t("Ocultar", "Hide")
                    } else {
                        t("Mostrar", "Show")
                    },
                    cx.listener(|this, _, _, cx| this.toggle_mcp_token_visible(cx)),
                ))
                .child(action_button(
                    "mcp-copy-token",
                    t("Copiar token", "Copy token"),
                    cx.listener(|this, _, _, cx| this.copy_mcp_token(cx)),
                ))
                .into_any_element();
            rows.push(pref_row(
                t("Token Bearer", "Bearer token").to_string(),
                Some(token_description),
                token_control,
            ));

            rows.push(pref_row(
                t("Prompt para agentes", "Agent prompt").to_string(),
                Some(
                    t(
                        "Prompt completo con configuración MCP local/remota, seguridad, herramientas y sync; incluye el token y se borra del portapapeles en 20 s.",
                        "Full prompt with local/remote MCP config, security, tools and sync; includes the token and is cleared from the clipboard after 20 s.",
                    )
                    .to_string(),
                ),
                action_button(
                    "mcp-copy-config",
                    t("Copiar prompt", "Copy prompt"),
                    cx.listener(|this, _, _, cx| this.copy_remote_mcp_config(cx)),
                ),
            ));

            rows.push(pref_row(
                t("Cloudflare Tunnel", "Cloudflare Tunnel").to_string(),
                Some(format!("cloudflared tunnel --url http://127.0.0.1:{port}")),
                action_button(
                    "mcp-copy-tunnel",
                    t("Copiar comando", "Copy command"),
                    cx.listener(|this, _, _, cx| this.copy_mcp_tunnel_command(cx)),
                ),
            ));
        }

        pref_section(t("MCP Y AGENTES REMOTOS", "MCP & REMOTE AGENTS"), rows)
    }
}
