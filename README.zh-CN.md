<div align="center">
  <img src="assets/branding/agentvault-banner-zh-CN.png" alt="AgentVault — 你的保险库。为你，也为你的智能体。" width="880">
</div>

<div align="center">
  <a href="https://cdn.jsdelivr.net/gh/eSagraAI/AgentVault@main/assets/video/agentvault-launch.mp4">
    <img src="assets/video/agentvault-launch-poster.jpg" alt="AgentVault 发布影片（40 秒）" width="880">
  </a>
  <br>
  <a href="https://cdn.jsdelivr.net/gh/eSagraAI/AgentVault@main/assets/video/agentvault-launch.mp4"><strong>▶ 观看发布影片（40 秒）</strong></a>
</div>

# AgentVault

[Español](README.md) · [English](README.en.md) · **简体中文**

**本地优先、零知识、Agent-First 的密码与密钥保险库。**
基于 **Rust + GPUI** 的原生桌面应用，内置**本地 MCP 服务器**，让智能体可以查询保险库并请求使用密钥，但**永远看不到密钥内容**。

> **状态：`0.2.2` · 公测 Alpha。** MIT 许可证开源项目，正在积极开发中：请勿将其作为关键凭据的唯一备份。

---

## 为什么选择 AgentVault

它融合了经典密码管理器的优点，并加入了一层智能体能力，同时坚持一条核心不变量：**智能体永远不会获得密码、API Key、TOTP 验证码、笔记或私钥**。

| 灵感来源 | AgentVault 带来的能力 |
| --- | --- |
| **1Password** | 高级体验、沉稳的视觉层级、保险库健康度、完整的生成器、带倒计时的 TOTP 以及精心设计的解锁流程。 |
| **Bitwarden** | 本地优先与开源精神、数据可移植性、清晰的项目类型、导入/导出以及明确的权限模型。 |
| **Agent-First** | **本地 MCP 服务器**（stdio）：智能体可读取元数据、搜索、查询健康度，并通过 `use_secret` 请求应用在人工审批和 TTL 限制下复制或插入密钥。 |

设计原则：

1. **真正的零知识**：主密码永不离开设备；磁盘文件只保存 KDF 头 + 被包裹的 DEK + 认证密文。
2. **智能体看不到密钥**：`get_item` 始终将敏感字段脱敏为 `null`。`use_secret` 只代表用户复制/插入，并返回不含密钥值的确认。
3. **本地优先**：无遥测、无账户；核心完全离线，可选自托管零知识 relay 同步。二进制文件自包含。
4. **人工审批刹车**：使用密钥必须在应用中显式批准，获得临时权限，并写入本地审计记录。
5. **性能与视觉平静**：GPUI 使用 GPU 渲染；细微动画、支持减少动态效果、专注可读性。

---

## 当前状态（`0.2.2`）

| 模块 | 已包含 |
| --- | --- |
| **加密核心**（`av-core`） | `.avault` v2 格式：**随机 DEK 由 KEK 包裹**（Argon2id 64 MiB/3/4）、XChaCha20-Poly1305、绑定头部与包裹密钥的 AAD、原子写入、CRUD、更换主密码时无需重新加密整个保险库、脱敏 `SecretString` 与 zeroize。 |
| **工具**（`av-core`） | CSPRNG 密码生成器、内置 BIP-39 词表的助记短语生成器、RFC 6238 TOTP（SHA-1/256/512）、本地健康报告、JSON/CSV 导入导出、Bitwarden JSON/CSV 与 1Password CSV。 |
| **本地协议**（`av-ipc`） | 换行分隔 JSON 协议、握手、作用域（`vault_status`、`vault_search`、`secret_use`、`vault_write`）、本地传输（Windows 命名管道 / Unix socket），以及**绝不包含密钥**的 DTO。 |
| **本地 MCP**（`av-mcp`） | 基于 `rmcp 3.14` 的 stdio 服务器。工具：`vault_status`、`search_items`、`list_items`、`get_item`（始终脱敏）、`use_secret`（审批 + 直接输入或剪贴板，不返回密钥）、`vault_health`、`generate_password`、`generate_passphrase`。 |
| **远程 MCP**（`av-mcp`） | 在 `127.0.0.1:8788/mcp` 提供 Streamable HTTP，强制 Bearer token，供 Muse、Rockbot 等智能体通过 Tailscale 或 Cloudflare Tunnel 使用；**设置 → MCP 与远程智能体**支持本地/远程模式、自动创建 `tailscale serve --https=8443` 链接、复制 URL/token/命令以及完整的 ES/EN 提示词（MCP + sync）和全局智能体开关。 |
| **桌面端**（`av-app`） | 引导/解锁、带本地健康度的概览、搜索/筛选、仅用户可见的详情展示、收藏、带确认的编辑/删除、6 种项目类型、带倒计时的 TOTP、**生成器**（密码与助记短语）、**命令面板（Ctrl+K）**、**自动站点图标**（直接从站点获取 favicon、本地缓存，失败时回退为字母徽标）、浏览器与应用中的**智能自动填充**（**Autofill** 按钮、上下文选择器以及 Windows 上的 `Ctrl+Shift+L` 全局快捷键，使用 UI Automation 验证用户名/密码字段并直接输入、不经过剪贴板；macOS/Linux 请使用复制按钮）、**系统托盘**、**设置**（修改主密码）、带细粒度权限的**智能体审批**弹窗、带历史与临时授权的**智能体活动**页面，以及**自动跟随系统语言（西班牙语/英语）并可在侧边栏手动切换的界面**。 |
| **CLI**（`av-cli`） | `av` 二进制：`status`、`lock`、`generate`、`doctor`、`mcp-config`、`import`、`export`、`change-password`、`sync`、`sync-config`。不接受命令行密码参数。 |
| **零知识同步**（`av-sync`、`av-relay`） | 私有本地 relay（`agentvault-relay`）或通过 Cloudflare Tunnel 暴露；只传输加密后的 `.avault`，使用乐观 ETag、Bearer token，并在客户端按时间戳、回收站和 tombstone 合并。设置页支持自动同步和手动同步。 |
| **本地自动化**（`xtask`） | `cargo xtask ci`（fmt + clippy + tests）、`dev` 与 `release` 配置、可选 hooks。不使用 GitHub Actions。 |
| **文档** | README（ES/EN/ZH）、安全、MCP、贡献指南、变更日志、许可证以及 issue/PR 模板。 |

`0.2.2` 已包含：1PUX 导入、界面中的 CSV 映射向导、带 TTL 的回收站、可配置自动锁定、主题/动效偏好、完整文本编辑（光标、选择与复制粘贴）、原生无障碍支持、UI 测试、OS 钥匙串、Windows/macOS/Linux X11 直接输入、通过**私有本地 relay** 或 **Cloudflare Tunnel** 实现的零知识同步、可选的 Tailscale/Cloudflare 远程 MCP、自动站点图标、防御性输出脱敏、系统托盘，以及浏览器与应用中的**智能自动填充**。

---

## 安装（`0.2.2` 发行版）

- **Windows（单用户安装程序，无需管理员）**：`AgentVault-Setup-0.2.2.exe`。将 `agentvault.exe`、`agentvault-mcp.exe`、`agentvault-relay.exe` 和 `av.exe` 安装到 `%LOCALAPPDATA%\Programs\AgentVault`，创建快捷方式和卸载程序。使用 NSIS 构建。
- **Windows 便携版**：`AgentVault-0.2.2-windows-x64.zip`，直接运行 `.exe`，无需安装。
- **Linux x64**：`AgentVault-0.2.2-linux-x64.tar.gz`，包含 `agentvault`、`agentvault-mcp`、`agentvault-relay` 和 `av`（基于 Debian bookworm、glibc 构建）。GUI 需安装 GPUI 原生依赖（Wayland/X11、`libxkbcommon`、`fontconfig`、`freetype`、`libvulkan1`）；也可使用 `cargo xtask release` 从源码构建。
- **完整性**：所有发布的产物都附带 `SHA256SUMS.txt`。
- 项目不做代码签名或外部审计：打开 `.exe` 时 SmartScreen 可能提示警告；代码开源可审查。

## 快速开始

### 环境要求

- 稳定版 Rust **1.90+**（`rustup show`）。
- **Windows**：安装带有 *Desktop development with C++* 和 Windows SDK 的 Visual Studio Build Tools。
- **macOS / Linux**：安装对应系统的 GPUI 原生依赖。

### 构建与运行

```sh
cargo xtask dev       # 开发：快速构建并打开应用（dev 配置）
cargo xtask build     # 使用 dev 配置构建 av-app + agentvault-mcp + av
cargo xtask release   # 正式构建：优化、thin LTO、strip
```

| 配置 | 用途 | 参数 |
| --- | --- | --- |
| `dev` | 快速迭代与测试 | `debug = 1`、增量编译、应用代码不优化；依赖（GPUI、加密、MCP）使用 `opt-level = 2`。 |
| `release` | 日常使用 / 分发 | `opt-level = 3`、`lto = "thin"`、`codegen-units = 1`、`strip = "symbols"`、`panic = "abort"`。 |

```sh
cargo xtask mcp       # 通过 stdio 运行 MCP 服务器
cargo xtask ci        # 本地 CI：fmt-check + clippy -D warnings + tests
cargo xtask help      # 查看所有命令
```

### 界面语言

应用启动时自动检测系统语言（`es` / `en`；其他语言回退为英语）。可通过 `AGENTVAULT_LANG=es` 或 `AGENTVAULT_LANG=en` 强制指定，也可使用侧边栏/紧凑栏中的语言按钮实时切换。

生成的二进制位于 `target/debug/`（或 `target/release/`）：

- `agentvault` / `agentvault.exe` — 桌面应用。
- `agentvault-mcp` / `agentvault-mcp.exe` — stdio MCP 服务器。
- `av` / `av.exe` — 本地 CLI。

### 键盘快捷键

| 快捷键 | 操作 |
| --- | --- |
| `Ctrl+K` | 打开/关闭命令面板 |
| `Ctrl+L` | 锁定保险库 |
| `/` | 聚焦搜索框 |
| `Ctrl+Enter` | 在项目编辑器中保存 |
| `Ctrl+Shift+L` | 验证用户名与密码字段后自动填充当前表单（Windows） |
| `Esc` | 关闭浮层、清除搜索或拒绝智能体请求 |
| `Enter` | 允许一次智能体请求（审批弹窗激活时） |
| `Ctrl+Enter` | 允许智能体请求 1 分钟（受限授权） |

### `av` CLI

```sh
av status [--json]
av lock [--json]
av generate --length 24
av generate --passphrase --words 6
av doctor
av mcp-config [--vault PATH]
av import bitwarden-json export.json [--vault PATH] [--password-stdin]
av import 1password-csv 1password.csv [--vault PATH] [--password-stdin]
av export json backup.json --vault PATH [--force] [--password-stdin]
av change-password --vault PATH
```

主密码绝不通过命令行参数传递：会以无回显方式提示输入，或使用 `--password-stdin` 从标准输入读取。

### 本地与远程 MCP

`agentvault-mcp` 通过 stdio 提供 MCP，并连接到当前用户的 AgentVault Desktop 本地端点（Windows 命名管道、macOS/Linux Unix socket）。**本地**模式不监听任何 TCP/HTTP 端口。若要让 Muse、Rockbot 等远程智能体使用，在**设置 → MCP 与远程智能体**选择**远程**：应用会在 `127.0.0.1:8788/mcp` 启动带 Bearer token 的 Streamable HTTP 服务，可自动执行 `tailscale serve --https=8443` 创建 Tailscale 链接，并按当前语言生成完整的智能体提示词（配置、安全和同步）。也可用 `cloudflared tunnel --url http://127.0.0.1:8788` 或设置 `AGENTVAULT_MCP_TOKEN` 后运行 `agentvault-mcp --http`（详见 [`docs/MCP.md`](docs/MCP.md)）。

```json
{
  "mcpServers": {
    "agentvault": {
      "type": "http",
      "url": "https://your-host.tailnet.ts.net:8443/mcp",
      "headers": { "Authorization": "Bearer <TOKEN>" }
    }
  }
}
```

```json
{
  "mcpServers": {
    "agentvault": {
      "command": "C:/path/to/AgentVault/target/debug/agentvault-mcp.exe",
      "args": ["--stdio"],
      "env": {
        "AGENTVAULT_PATH": "C:/Users/your_user/AppData/Roaming/AgentVault/vault.avault",
        "AGENTVAULT_AGENT_NAME": "My agent"
      }
    }
  }
}
```

桥接保证：

- `search_items` / `list_items` / `get_item` / `vault_health` 只返回元数据与统计；**`get_item` 的敏感字段始终为 `null`**。
- `use_secret` 请求应用将某个字段**直接输入**到最近聚焦的外部窗口（默认 `action: "type"`），不经过剪贴板。应用会显示审批弹窗，包含智能体、项目、字段、原因与目标窗口；批准后聚焦目标窗口，以 Unicode 事件输入内容，并只向智能体返回 `{ id, field, action, clipboard_clear_seconds }`。
- `action: "clipboard"` 作为显式回退方案保留：复制内容并在 20 秒后清除。直接输入已在 Windows（`SendInput`）、macOS（`osascript` + 辅助功能权限 + `enigo`）和 Linux X11（`_NET_ACTIVE_WINDOW` + `enigo`）实现；在没有 XWayland 的 Wayland 上会返回明确错误，用户可显式批准剪贴板操作。
- 请求 `use_secret` 时指定 `field: "totp"` 即可使用 TOTP；当前验证码同样不会发送给智能体。
- 临时授权有效期为 60 秒，范围限定为**智能体 + 项目 + 字段 + 动作 + 目标窗口**。锁定保险库或在**智能体活动**中撤销后立即失效。在弹窗中，`Enter` 允许一次，`Ctrl+Enter` 授予 1 分钟权限；两者也都有按钮。
- 所有操作记录在 `vault.audit.jsonl`（时间戳、客户端、工具、项目 ID、结果；绝不含密钥值）。

完整协议见 [`docs/MCP.md`](docs/MCP.md)。

---

## 分支流程与本地 CI

- `main`：稳定分支，只通过来自 `dev` 的 **PR** 合入。
- `dev`：日常开发与集成分支。
- 临时分支（`feat/…`、`fix/…`、`docs/…`、`chore/…`）合并后删除。
- **100% 本地 CI**：`cargo xtask ci`、`scripts/` 下的脚本和 `.githooks/` 中的可选钩子。**不使用任何 GitHub Actions 工作流**，不消耗 GitHub 分钟数。

详细流程见 [`CONTRIBUTING.md`](CONTRIBUTING.md)。

---

## 仓库结构

```text
AgentVault/
├── README.md                  # 西班牙语
├── README.en.md               # 英语
├── README.zh-CN.md            # 简体中文
├── CONTRIBUTING.md
├── CHANGELOG.md
├── LICENSE                    # MIT
├── THIRD_PARTY_NOTICES.md
├── Cargo.toml                 # Rust workspace + dev/release 配置
├── crates/
│   ├── av-core/               # 领域、加密、v2 格式、TOTP、生成器、导入导出
│   ├── av-ipc/                # 本地 IPC 协议与传输
│   ├── av-mcp/                # stdio MCP 服务器（agentvault-mcp）
│   ├── av-app/                # GPUI 桌面应用（agentvault）
│   ├── av-cli/                # 本地 CLI（av）
│   ├── av-sync/               # 加密同步协议与客户端
│   └── av-relay/              # 私有本地 relay（agentvault-relay）
├── xtask/                     # 本地自动化：dev、release、ci、hooks
├── assets/
│   ├── branding/              # SVG/PNG/ICO logo、wordmark、banner、极光背景
│   ├── fonts/geist/           # Geist + Geist Mono（SIL OFL 1.1）
│   └── icons/                 # 可着色的 SVG 图标集
├── docs/
│   ├── SECURITY.md
│   ├── MCP.md
│   └── SYNC.md
├── packaging/                 # 单用户 NSIS 安装程序与 winget 清单
├── scripts/                   # 本地入口脚本（sh + PowerShell）
├── .githooks/                 # 可选的本地 pre-commit / pre-push 钩子
└── .github/                   # issue 与 PR 模板（无工作流）
```

---

## 文档

- [`docs/SECURITY.md`](docs/SECURITY.md) — 威胁模型与加密规范（含零知识同步）。
- [`docs/MCP.md`](docs/MCP.md) — 智能体集成、工具与权限。
- [`docs/SYNC.md`](docs/SYNC.md) — 私有本地 relay、Cloudflare Tunnel、API、冲突与限制。
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — 分支流程、本地 CI 与贡献指南。
- [`README.md`](README.md) / [`README.en.md`](README.en.md) — 西班牙语与英语 README。
- [`CHANGELOG.md`](CHANGELOG.md) — 变更历史。
- [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) — 字体、BIP-39 词表与许可证。
- [`LICENSE`](LICENSE) — MIT 许可证。

---

## 安全与许可证

参见 [`docs/SECURITY.md`](docs/SECURITY.md)。摘要：认证加密、内存困难 KDF、KEK 包裹 DEK、密钥 zeroize、原子写入、绝不写入日志；智能体**无法获得密钥**，只能请求 `use_secret`，并需人工批准与 TTL。架构、开发计划与内部决策保留在公共仓库之外，避免暴露运维文档；代码及安全/MCP/贡献指南是公开的。

**MIT 许可证**（`LICENSE`）。免费开源项目：欢迎贡献、issue 与改进。没有代码签名或外部审计计划；安全性通过文档、本地测试与社区审查来验证。

### 零知识同步

同步是可选的：AgentVault 只把加密后的 `.avault` 文件同步到**私有本地 relay** 或指向该 relay 的 **Cloudflare Tunnel**。relay 永远不会收到主密码或密钥，只保存密文和版本/etag 元数据。离线修改由客户端按项目合并（时间戳最新者胜出，包含回收站与 tombstone），并通过 `If-Match` 乐观并发上传。

```bash
# 终端 1：带 token 的私有本地 relay
AGENTVAULT_RELAY_TOKEN="$(openssl rand -hex 32)" target/debug/agentvault-relay --bind 127.0.0.1:8787

# 终端 2：配置客户端并同步
av sync-config --relay http://127.0.0.1:8787 --auto-sync
printf '%s' "$AGENTVAULT_RELAY_TOKEN" | av sync-config --token-stdin
av sync
```

通过 Cloudflare Tunnel 暴露到回环之外时，务必设置 Bearer token，并建议叠加 Cloudflare Access。完整指南：[`docs/SYNC.md`](docs/SYNC.md)。应用内**设置 → 同步**可启用、每分钟自动同步或手动同步。
