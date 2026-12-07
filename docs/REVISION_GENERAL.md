# Revisión general de AnvilCraft-Panel — 2026-11-17

> Revisión de solo lectura del código y la documentación, para tener una
> visión general: qué conservar, qué está mal y qué mejorar, con foco en
> **mantener el orden** a medida que se agreguen módulos. Base: commit
> `be20ea3` (rama `feat/agent-bridge`).
>
> Este documento es una **foto**: al resolver un punto, marcarlo ✅ con la
> fecha en vez de borrarlo.

## Resumen

1. **Buena base.** La arquitectura de *loaders* (patrón Strategy + registro)
   está bien hecha, los permisos de Tauri son mínimos y la documentación es
   abundante y honesta con los bugs.
2. **El núcleo de procesos no tenía dueño.** Arrancar, detener y consultar
   servidores estaba repartido en 3-4 archivos, guardando el estado en disco.
   → **Resuelto en la etapa 1** con `src-tauri/src/runtime/` (ver abajo).
3. **Archivos gigantes.** `commands/instance.rs` (~1.900 líneas) y 3
   componentes de la UI de más de 1.000 líneas mezclan muchas cosas.
4. **Casi sin tests y sin CI de calidad.** 9 tests de Rust (parser), 0 de
   frontend; el release se publica sin `check` ni `cargo test`.
5. **5 loaders rotos** (Paper, Folia, Velocity, Waterfall, Spigot) porque
   PaperMC dio de baja su API v2; el README los sigue mostrando.

## Lo que está bien (conservarlo)

- **Loaders**: trait `LoaderStrategy` (`loaders/mod.rs`) + `LoaderRegistry`
  (`loaders/registry.rs`). El código pregunta capacidades al registro
  (`is_proxy`, `stop_command`) en vez de hardcodear nombres. **Es el modelo a
  copiar para los módulos.**
- **Permisos de Tauri mínimos** (`capabilities/default.json`: sin `fs` ni
  `shell`), CSP razonable, updater firmado.
- La app **no deja cerrar** la ventana con servidores corriendo.
- Importar ZIP usa `enclosed_name()` (evita escribir fuera de la carpeta).
- `read_instances` corrige estados viejos (`Running` sin proceso → `Stopped`).
- **i18n completo** (347 claves `en` = `es`), versión única con
  `scripts/version.mjs`, `docs/TROUBLESHOOTING.md` excelente.

## Problemas

| Sev. | Área | Hallazgo | Dónde | Sugerencia | Estado |
|---|---|---|---|---|---|
| Alta | Procesos | `start` no revisaba si ya corría (B1); `stop`/`cmd` decían ok sin proceso (B3) | `commands/server.rs` (be20ea3) | Servicio único de procesos | ✅ etapa 1 |
| Alta | Procesos | `kill` mataba todo `java` cuya ruta *contuviera* la de la instancia: `survival` mataba `survival-2` | `commands/server.rs:333-356` (be20ea3) | Comparar por componentes de ruta | ✅ etapa 1 |
| Alta | Async | Lectores de consola bloqueantes dentro de tareas async (B5); también `thread::sleep` en async en el instalador de Forge y en `delete` | `server.rs` (be20ea3); `instance.rs:213,387,1030-1040` | Hilos dedicados / `spawn_blocking` | ✅ consola (etapa 1); ⏳ Forge/delete |
| Alta | Loaders | Paper, Folia, Velocity, Waterfall, Spigot no instalan (API v2 de PaperMC dada de baja) | `docs/TROUBLESHOOTING.md:40-60` | Migrar a la API v3 | ⏳ |
| Alta | Duplicación | El bucle "buscar `instance.json` por id" está ~7 veces | `server.rs`, `bridge.rs`, `curseforge.rs`, `instance.rs:56` | Un solo repositorio de instancias | 🟡 `runtime::store` creado; faltan `instance.rs` y `curseforge.rs` |
| Media | Estado | El estado en vivo (`Running`...) se escribe en `instance.json` desde varios hilos (leer-modificar-escribir): puede perder escrituras | `store::set_state`; `store.svelte.ts:383-389` | Estado de ejecución solo en memoria; el JSON guarda configuración | ⏳ etapa futura |
| Media | Arquitectura | Dependencias cruzadas `loaders → commands` y `commands → loaders`; `versions.rs` no usa el registro | `loaders/mods.rs:232,494,561`; `commands/versions.rs:75-100` | Mover helpers al núcleo; `versions.rs` delega en `LoaderRegistry` | 🟡 `update_instance_state` ya movido a `runtime::store` |
| Media | Duplicación | El instalador de Forge está dos veces; 10 `reqwest::Client` sueltos | `instance.rs:1018` vs `loaders/mods.rs:239,568` | Un instalador y un cliente HTTP compartido | ⏳ |
| Media | Tamaño | `commands/instance.rs` ~1.900 líneas; `CreateInstanceModal` 1.304, `InstanceSettings` 1.258, `ConsoleView` 1.042 | — | Partir `instance.rs` en `instance/{crud,addons,import_export,detect}.rs` al tocarlo | ⏳ |
| Media | Lógica en UI | La detección de versión/loader desde los logs vive en el store del frontend y escribe a disco: sin UI abierta (bridge) no ocurre | `store.svelte.ts:~250-390` | Moverla al runtime como evento | ⏳ |
| Media | Seguridad | Un ZIP importado conserva `java_path` y `args`: un ZIP compartido puede ejecutar un `.exe` arbitrario al dar "Start" | `instance.rs:1792-1797` | Resetear `java_path`/`args` al importar o pedir confirmación | ✅ 2026-11-18: `security::sanitize_imported_settings` (+ `jar_file` y `state`); probado con un ZIP malicioso real |
| Media | Seguridad | Borrar/activar addons usa nombres que vienen del jar o del frontend sin sanear `..` | `instance.rs:1437,1491-1535` | Rechazar separadores y `..`; verificar que la ruta quede dentro de `mods/`/`plugins/` | ✅ 2026-11-18: `security::join_plain` en install/toggle/delete; probado con un plugin malicioso y un canario |
| Media | Seguridad | El bridge escucha sin auth y sin validar `Host` (DNS rebinding, sin verificar) | `bridge.rs`, `lib.rs` | Etapa 2: feature + interruptor, token y validación de `Host` | ✅ etapa 2 (+ permiso por instancia; ver `AGENT_BRIDGE.md` §2b) |
| Media | Funcional | CurseForge lee `CURSEFORGE_API_KEY` en runtime; en el instalable no existe (sin verificar) | `curseforge.rs:36-41`; `release.yml` | `option_env!` en build o campo en Ajustes | ⏳ |
| Media | Robustez | Con `panic = "abort"` en release, cualquier `unwrap` cierra la app (arranque, Forge, addons) | `Cargo.toml`; `lib.rs`; `instance.rs:1030,1332` | `?` / `match` | ⏳ |
| Media | Errores | ~115 `let _ =` tragan errores de E/S sin registro | `instance.rs`, `loaders/mods.rs`... | Un log (`tracing`) al menos para E/S | ⏳ |
| Media | Calidad | 0 tests de frontend, CI publica sin verificar, notas de release a mano en el workflow | `.github/workflows/release.yml` | Job de CI: `npm ci`, `npm run check`, `cargo test`, `version:check` | ⏳ |
| Media | Tests | `parser::tests::test_parse_timestamp_plugin_pattern` **falla** (ya fallaba antes de la etapa 1) | `parser/mod.rs:339` | Arreglar el parser o el test | ⏳ |
| Baja | Watcher | El watcher de addons solo se crea si `instances/` existía al abrir la app | `lib.rs` | Crear la carpeta antes de vigilarla | ⏳ |
| Baja | Rendimiento | Una regex se compila en cada línea de log | `parser/mod.rs:200` | `Lazy` | ⏳ |
| Baja | Bug UI | El historial de comandos nunca se recorta (`slice` descartado) | `ConsoleView.svelte:295` | `r.commandHistory = r.commandHistory.slice(-50)` | ⏳ |
| Baja | Código muerto | `InstanceView.svelte`, `lib/data/commands.json`, commands sin uso, `src-tauri/src/lib/` vacía | — | Borrar | 🟡 `force_kill_instance` ya no existe |
| Baja | Dev en release | `import_minecraft_data` escribe en `../src/lib/data` y está registrado en release | `dev.rs:137` | `#[cfg(debug_assertions)]` | ⏳ |
| Baja | Consistencia | Errores mitad español/mitad inglés sin i18n; 32 `any` en TS; `Cargo.toml` con `description = "A Tauri App"`; `reqwest` 0.11 | — | Códigos de error traducidos en el frontend | ⏳ |
| Baja | Duplicación | Parser de logs en Rust y en TS; catálogo de loaders en `registry.rs` y `catalog.ts` | — | Exponer capacidades del registro por un command | ⏳ |

## Documentación desalineada

- **`AGENTS.md`**: dice `cd src && npm run dev` (el `package.json` está en la
  raíz); describe `src-tauri/src/lib/` como utilidades (está vacía); menciona
  `tower-http` (no es dependencia); la receta de `cargo clean` incluye
  `tauri-plugin-fs` (no es dependencia).
- **`README.md`**: Paper/Purpur como "planned" (están implementados y hoy rotos
  salvo Purpur); sección MSI (el CI genera solo NSIS); "procesos aislados"
  (son procesos hijo normales); no lista los 16 loaders ni su estado.
- **`docs/ARCHITECTURE.md`**: "41 commands" (hay 40 registrados); dice
  `loaders/<categoría>/<nombre>.rs` (es un archivo por categoría; `CONTRIBUTING.md:87`
  repite el error); el flujo "get_project_versions → LoaderRegistry" es falso;
  no menciona el bridge ni el runtime.
- **`docs/ROADMAP_STORE.md`**: todo sin marcar aunque varias cosas ya existen.
- **`CHANGELOG.md`**: `[Unreleased]` acumula desde agosto, mezcla idiomas y
  menciona una ruta local de `_meta` (el repo es público).
- **`dev_log.md`** (ignorado) y `CHANGELOG.md` son dos bitácoras paralelas.
- **`docs/SECURITY_AUDIT.md`**: líneas citadas desactualizadas; no cubre
  `java_path` al importar ni el borrado de addons.

## Archivos que sobran o están en mal lugar

- **Versionados aunque estén en `.gitignore`**: `src-tauri/check_final.txt`,
  `check_output.txt`, `check_output_2.txt`, `src-tauri/debug.log` → `git rm --cached`.
- **Raíz** (ignorados): `check_output.txt`, `tauri_stdout.txt`,
  `tauri_stderr.txt` → borrar; `extract_arguments.py`, `inspect_regs.py` →
  `scripts/dev/` o borrar.
- **`scratch/`**: scripts Python que parchaban Rust a mano y el spec viejo del
  bridge → archivar fuera del repo.
- **`scripts/`**: dos traductores (`translate.mjs` y `translator.py`) → dejar uno.
- `src/lib/data/arguments.json` (2,7 MB) se importa estático en
  `ConsoleView.svelte:9` y va entero al bundle → carga diferida.

## Hoja de ruta sugerida

1. ✅ **[Etapa 1]** Runtime de instancias: única puerta para procesos (B1, B2, B3, B5, kill por ruta).
2. ✅ **[Etapa 2]** Bridge a `modules/agent_bridge/`, apagable (feature + Ajustes), con token, validación de `Host` y permiso por instancia. Probado: 25/25 automáticas + 6/6 manuales.
3. ✅ **[Etapa 3]** Barrera automática: test que falla si un módulo usa algo del núcleo fuera de `runtime`/`settings`.
4. ⏳ Romper `loaders → commands` y terminar el repositorio de instancias (`instance.rs`, `curseforge.rs`).
5. ⏳ **[Independiente]** API v3 de PaperMC (5 loaders).
6. ✅ **[Independiente]** Seguridad rápida: import de ZIP y nombres de addons (2026-11-18, ver `docs/SECURITY_AUDIT.md`).
7. ⏳ **[Independiente]** CI de calidad + arreglar el test del parser.
8. ⏳ **[Independiente]** Limpieza de archivos y documentación (listas de arriba).

**Sin verificar**: fallo real de CurseForge en el instalable, explotabilidad del
bridge por DNS rebinding, pérdidas reales de escrituras en `instance.json`.
