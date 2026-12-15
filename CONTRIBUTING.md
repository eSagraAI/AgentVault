# CONTRIBUTING.md — Guía de desarrollo y flujo de trabajo

Proyecto open source bajo **licencia MIT**. Las contribuciones, issues y mejoras son bienvenidos; no se requieren firmas de código ni auditorías externas. Toda la validación es local.

## 1. Modelo de ramas

```text
main  ──●──────────────────●──────────────●──   (estable, solo PRs desde dev)
         \                /              /
dev   ────●──●──●──●──●──●──●──●──●──●──●──   (integración y desarrollo)
             \    /
feat/x        ●──●  (rama temporal, se borra tras integrar)
```

- **`main`**: estable y desplegable. Solo se actualiza mediante **PR desde `dev`** (o hotfix acordado).
- **`dev`**: integración continua local. Aquí se integra el desarrollo diario. Se hace push a `dev` y se abre **PR `dev → main`**.
- **Ramas temporales**: `feat/<slug>`, `fix/<slug>`, `docs/<slug>`, `chore/<slug>`, creadas desde `dev` y con PR hacia `dev`. Se eliminan al integrarse.
- **Worktrees**: si usas `git worktree add`, usa rutas bajo `.worktrees/` o fuera del repo, y elimínalos al terminar.

### Cadencia de integración y releases

- **Integra pronto**: las PRs pequeñas se fusionan en `dev` en cuanto pasan la CI local y la prueba manual aplicable. No dejes PRs abiertas esperando a una release; solo se mantienen abiertas si falta una decisión, una prueba o revisión.
- **Releases por lotes**: `dev` acumula features y fixes terminados; cuando hay un lote coherente se abre una única **PR `dev → main`** y se publica una versión. No se publica una release por cada PR.
- **Changelog entre tags**: cada PR añade su entrada en `CHANGELOG.md` bajo `## [Unreleased]`. Al preparar una release se renombra a `## [X.Y.Z] - AAAA-MM-DD`. Para revisar el rango entre dos tags:
  ```sh
  git log --first-parent --oneline vX.Y.Z..vX.Y.(Z+1)
  git diff --stat vX.Y.Z..vX.Y.(Z+1)
  ```

### Integración de una PR (checklist)

1. `git fetch --prune`
2. Revisar y aprobar la PR (en local se valida con `cargo xtask ci`).
3. Fusionar según estrategia acordada (merge commit o fast-forward consistente; no dejes la rama desactualizada).
4. **Limpiar ramas temporales** (local y remota):
   ```sh
   git switch dev
   git pull --ff-only
   git branch -d feat/mi-rama
   git push origin --delete feat/mi-rama   # si se había publicado
   ```
5. **Limpiar worktrees**:
   ```sh
   git worktree list
   git worktree remove .worktrees/mi-rama
   git worktree prune
   ```
6. **Sincronizar `main` y `dev`** tras integrar `dev → main`:
   ```sh
   git switch main
   git pull --ff-only
   git switch dev
   git merge main --no-edit      # mantiene dev al día con main
   git push origin dev
   ```
7. Verificar que el árbol queda limpio (`git status --short` vacío) y anotar estado/validación en la documentación o PR.

> En este repositorio no hay workflows de GitHub Actions. Toda la validación es local; no añadas CI remota.

## 2. Entorno y builds

Requisitos: Rust estable 1.90+, MSVC Build Tools + Windows SDK en Windows (GPUI usa Win32/Direct3D 11/DirectWrite).

```sh
cargo xtask dev        # ejecuta AgentVault en perfil dev (iteración rápida)
cargo xtask build      # compila av-app, agentvault-mcp, agentvault-relay y av (dev)
cargo xtask release    # build release: optimizado, LTO thin, stripped
cargo xtask mcp        # servidor MCP stdio
```

- **Perfil `dev`**: pensado para desarrollar y probar rápido. La app compila con `debug = 1`, incremental y sin optimizar; las dependencias pesadas (GPUI, cripto, MCP) se compilan a `opt-level = 2` una sola vez para que la UI se sienta fluida mientras tus cambios se recompilan rápido.
- **Perfil `release`**: build oficial optimizado, LTO thin, un solo codegen unit, símbolos eliminados y `panic = "abort"`.

## 3. CI local y hooks

```sh
cargo xtask fmt        # formatear
cargo xtask fmt-check  # comprobar formato
cargo xtask clippy     # clippy con -D warnings
cargo xtask test       # todos los tests del workspace
cargo xtask precommit  # fmt-check + cargo check --workspace --all-targets
cargo xtask ci         # fmt-check + clippy -D warnings + tests
./scripts/ci.sh        # equivalente (sh)
./scripts/ci.ps1       # equivalente (PowerShell)
```

Hooks locales (opt-in):

```sh
./scripts/install-hooks.sh       # sh/macOS/Linux/Git Bash
./scripts/install-hooks.ps1      # Windows PowerShell
```

- `pre-commit`: `cargo xtask precommit`
- `pre-push`: `cargo xtask ci`

## 4. Convenciones de commits y PRs

- **Conventional Commits**: `feat(core): …`, `fix(app): …`, `docs: …`, `chore(ci): …`, `refactor(mcp): …`.
- Un commit = un cambio coherente y validado localmente.
- Toda PR debe rellenar `.github/PULL_REQUEST_TEMPLATE.md`: qué cambia, por qué, cómo se validó, impacto de seguridad y checklist de limpieza de ramas.
- Cada PR de usuario añade su entrada en `CHANGELOG.md` bajo `## [Unreleased]` (categorías `Añadido`, `Cambiado`, `Corregido`, `Seguridad`).
- Issues con plantillas en `.github/ISSUE_TEMPLATE/` (`bug_report.yml`, `feature_request.yml`, `agent_task.yml`).
- No incluyas capturas con secretos reales, rutas personales sensibles ni datos de bóvedas reales.

## 5. Reglas de seguridad para contribuir

- Lee `docs/SECURITY.md` antes de tocar cripto, almacenamiento, IPC o MCP.
- Nunca commitees archivos `*.avault`, `.env`, claves, tokens ni fixtures con secretos reales.
- Usa `SecretString`/`Zeroizing` para secretos y evita `Debug`/logs con contenido sensible.
- Los tests usan `tempfile` y secretos sintéticos.
- Cualquier cambio de formato o permisos debe actualizar `docs/SECURITY.md`/`docs/MCP.md` y documentar en el PR cualquier decisión de arquitectura relevante.
- **Invariante Agent-First**: ningún agente puede recibir secretos almacenados. `get_item` redacta siempre y `use_secret` solo pide a la app copiar/insertar un campo; nunca añadas una tool o respuesta IPC que devuelva un valor secreto.
- La auditoría local no guarda valores secretos; el portapapeles se limpia a los 20 s si sigue conteniendo el secreto.

## 6. Estilo de código y UI

- `rustfmt.toml` y `clippy.toml` definen el estilo; `cargo xtask fmt` antes de commitear.
- UI: sigue los componentes/tokens existentes de `crates/av-app/src/theme.rs` y `app/components.rs`, manteniendo el tono visual "Aurora Calm" y el copy sobrio.
- No dejes botones sin acción ni estados "próximamente" sin texto honesto.
- Verifica visualmente la app cuando toques UI (ejecuta `cargo xtask dev` y observa la ventana).

## 7. Flujo de releases

Las releases se preparan por lotes desde `dev` y se publican desde `main`:

1. Partir de `dev` limpio y actualizado; ejecutar `cargo xtask ci` y completar las pruebas manuales pendientes (UI, MCP stdio/remoto, CLI, sync).
2. Subir la versión en `Cargo.toml` (`[workspace.package] version`) y en `packaging/winget/*.yaml` (el `InstallerSha256` se actualiza tras compilar el instalador).
3. Cerrar `CHANGELOG.md`: renombrar `## [Unreleased]` a `## [X.Y.Z] - AAAA-MM-DD`, revisar las entradas y dejar un nuevo `[Unreleased]` vacío si aplica.
4. Actualizar referencias de versión en READMEs/notas de release si cambian los nombres de artefactos.
5. Abrir la **PR `dev → main`** con la plantilla, fusionar y sincronizar `main`/`dev`.
6. Construir y verificar los artefactos desde `main`:
   - **Windows**: `powershell -ExecutionPolicy Bypass -File scripts/build-release.ps1` (instalador NSIS por usuario, ZIP portable y `dist/SHA256SUMS.txt`).
   - **Linux x64**: compilar en Docker `rust:1.90-bookworm` con `cargo build --release -p av-app -p av-mcp -p av-cli -p av-relay` y empaquetar `AgentVault-X.Y.Z-linux-x64.tar.gz` con `agentvault`, `agentvault-mcp`, `agentvault-relay`, `av`, READMEs, CHANGELOG, LICENSE, THIRD_PARTY_NOTICES y `docs/{SECURITY,MCP,SYNC}.md` (ejecutables con `chmod +x`).
   - `dist/SHA256SUMS.txt` debe contener solo los artefactos de la versión actual.
7. Actualizar el `InstallerSha256` y la URL del instalador en `packaging/winget/eSagraAI.AgentVault.installer.yaml`; si se cambia metadata tras el merge de release, hacerlo en una rama desde `dev`, PR a `dev` y PR `dev → main`.
8. Crear el tag anotado `vX.Y.Z` en `main` y publicar la release de GitHub con los nombres exactos que espera el updater:
   ```sh
   git switch main && git pull --ff-only
   git tag -a vX.Y.Z -m "AgentVault X.Y.Z" HEAD && git push origin vX.Y.Z
   gh release create vX.Y.Z --verify-tag --title "AgentVault vX.Y.Z" --notes-file <notas.md> \
     dist/AgentVault-Setup-X.Y.Z.exe \
     dist/AgentVault-X.Y.Z-windows-x64.zip \
     dist/AgentVault-X.Y.Z-linux-x64.tar.gz \
     dist/SHA256SUMS.txt
   ```
9. Verificar que la release es `Latest` (no draft/prerelease), que los assets están completos y que la API la devuelve:
   ```sh
   gh release view vX.Y.Z --json tagName,isDraft,isPrerelease,assets
   curl -H 'User-Agent: AgentVault-Desktop' https://api.github.com/repos/eSagraAI/AgentVault/releases/latest
   ```
10. Limpiar ramas temporales y worktrees, y dejar `main` y `dev` sincronizados y limpios.

> El actualizador automático está incluido desde `0.1.1`; las instalaciones anteriores necesitan una instalación manual única antes de poder autoactualizarse. La app solo considera releases `Latest` con `AgentVault-Setup-<version>.exe` y `SHA256SUMS.txt`.

### Checklist antes de abrir una PR

- [ ] `cargo xtask ci` en verde.
- [ ] Funcionalidad verificada manualmente cuando aplique (UI, MCP stdio/remoto, CLI, sync).
- [ ] `CHANGELOG.md` actualizado bajo `[Unreleased]` y documentación de área actualizada si aplica.
- [ ] Sin secretos, binarios prescindibles ni archivos temporales.
- [ ] Plantilla de PR completada.
- [ ] Tras el merge: ramas temporales y worktrees eliminados; `main` y `dev` sincronizados y limpios.
