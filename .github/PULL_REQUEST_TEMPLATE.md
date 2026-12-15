# Resumen

<!-- Qué cambia y por qué. Enlaza issue(s): Closes #N -->

## Tipo de cambio

- [ ] `feat` — nueva funcionalidad
- [ ] `fix` — corrección de bug
- [ ] `docs` — documentación
- [ ] `chore` — mantenimiento / tooling
- [ ] `refactor` — sin cambio de comportamiento

## Rama y alcance

- Rama origen: `<!-- feat/..., fix/..., dev -->`
- Rama destino: `<!-- dev o main -->`
- ¿Es PR de integración `dev → main`? `[ ] sí  [ ] no`

## Cambios

<!-- Lista breve y verificable. Archivos clave, decisiones relevantes. -->

## Validación local (sin GitHub Actions)

- [ ] `cargo xtask ci` en verde (fmt-check + clippy `-D warnings` + tests)
- [ ] Prueba manual cuando aplica (indica comando/flujo y resultado)
- [ ] Casos límite probados: <!-- describe -->
- [ ] Si tocó UI: verificado ejecutando `cargo xtask dev` (adjunta captura sin secretos)

## Impacto de seguridad

- [ ] No maneja secretos nuevos ni cambia cripto/almacenamiento/IPC/MCP.
- [ ] Si los toca: `docs/SECURITY.md` actualizado, tests negativos añadidos y sin secretos en logs/errores/Debug.
- [ ] Si toca agentes/MCP/IPC: ningún agente recibe secretos (`get_item` redactado, `use_secret` sin valor).
- [ ] Sin credenciales, `.avault`, `.env` ni datos personales en el diff.

## Documentación

- [ ] `README.md` / `CHANGELOG.md` actualizados si cambia el uso o estado.
- [ ] Decisión de arquitectura relevante explicada en la PR.

## Checklist de integración y limpieza

- [ ] Revisión completada y conversación resuelta.
- [ ] Tras el merge: rama temporal eliminada (local y remota) y worktree removido (`git worktree remove` + `git worktree prune`).
- [ ] `main` y `dev` sincronizadas; `git status` limpio.
- [ ] Estado/validación anotados en la documentación o en este PR.
