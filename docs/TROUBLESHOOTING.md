# Troubleshooting — Problemas conocidos y soluciones

> **Log de problemas** que han surgido en el proyecto. Cuando algo se arregla, se documenta aquí para no repetir el error.

---

## 🧹 Limpiezas de dead code (histórico)

### [2026-08-02] `src/lib/i18n/` — carpeta muerta eliminada

**Síntoma:** Carpeta duplicada de traducciones `src/lib/i18n/es.json` que nadie usaba.

**Causa raíz:** Diseño viejo donde había dos directorios de locales (`lib/i18n/` y `lib/locales/`). Solo `lib/locales/` quedó activo en `i18n.ts:7-8`, pero la otra carpeta nunca se borró.

**Verificación:** `grep -r 'i18n/' src/` no encontró referencias (solo el import de `i18n.ts` que apunta a `./locales/`).

**Fix:** `Remove-Item src/lib/i18n -Recurse -Force`. Commit: `chore: reorganizar estructura`.

---

### [2026-08-02] `src-tauri/src/lib/data/` — data huérfana eliminada

**Síntoma:** 150+ JSONs de Minecraft (blocks, items, commands, registries por versión) en `src-tauri/src/lib/data/minecraft/` que el binario no incluía y el runtime no leía.

**Causa raíz:** Diseño inicial donde la data de Minecraft se iba a embeber en el binario Rust con `include_str!` / `include_bytes!` / `include_dir!`. El diseño cambió: `commands/dev.rs::import_minecraft_data` ahora escribe a `../src/lib/data/` (lado Svelte) y el frontend lo lee con `import` directo. La carpeta Rust quedó huérfana.

**Verificación:**
- `grep -r 'include_str!\|include_bytes!\|include_dir!\|embed_file' src-tauri/src/` → 0 matches
- Todas las referencias en `commands/dev.rs:137,418,455,474,490,522,556` apuntan a `../src/lib/data/...`
- `src/lib/data/` (Svelte side) sigue siendo el que se usa en runtime: `ConsoleView.svelte:8-9`, `IconPicker.svelte:2`, `CreateInstanceModal.svelte:16`

**Fix:** `Remove-Item src-tauri/src/lib/data -Recurse -Force`. Commit: `chore: remove dead minecraft data embeds`.

**Lección:** Antes de usar macros de embebido (`include_str!` etc.), confirmar que el diseño los necesita. Si el frontend Svelte puede leer JSONs con `import`, no hay razón para duplicar al lado Rust.

---

## 🔴 Críticos (bloquean funcionalidad)

### [2026-11-16] PaperMC API v2 fue sunset — 5 loaders no pueden instalar

**Síntoma:** al crear una instancia de Paper, Folia, Velocity o Waterfall (y Spigot, que cae a la misma API), el install falla con:

```
missing field 'project_id' at line 1 column 176
```

El número de columna no apunta a un bug de parseo: el body que llega es de 176 bytes.

**Causa raíz:** la API v2 de PaperMC (`api.papermc.io/v2`) fue **sunset el 2026-07-01**. Ahora responde HTTP 410 con un JSON de error:

```json
{"ok":false,"error":"sunset","message":"This API version has been sunset and is no longer available. To continue using the service, please upgrade to a supported API version."}
```

El código deserializa ese JSON de error con los structs de la respuesta normal de v2 (que espera `project_id`, `versions`, `builds`), así que serde revienta con `missing field 'project_id'`. El error real —"esa API ya no existe"— queda enterrado bajo un mensaje de parseo.

**Loaders afectados:** Paper, Folia, Velocity, Waterfall (los cuatro usan `api.papermc.io/v2`) + Spigot (no tiene API propia, cae a PaperMC y por lo tanto recibe el mismo error).
**NO afectados:** Purpur (`api.purpurmc.org/v2`, su propia API) y BungeeCord (`ci.md-5.net`).

**Fix:** migrar a la API v3, que vive en **otro host** y tiene **otra forma**:

| | v2 (muerta) | v3 (viva) |
|---|---|---|
| Host | `api.papermc.io` | `fill.papermc.io` |
| Versiones | `GET /v2/projects/{p}/versions/{mc}` → array de objetos | `GET /v3/projects/{p}` → `versions` es un **mapa** `{mc_version: [build_ids]}` |
| Builds | `GET /v2/projects/{p}/versions/{mc}/builds` → `{builds: [...]}` | `GET /v3/projects/{p}/versions/{mc}/builds` → **array directo** de builds |
| Download | `GET /v2/.../downloads/{build}` | el build trae `downloads["server:default"].url` directo |

Puntos donde tocar: `src-tauri/src/games/minecraft/loaders/bukkit.rs:112` (`resolve_papermc_build`) y `src-tauri/src/games/minecraft/loaders/proxies.rs:92` (misma función para Velocity/Waterfall). Los structs de respuesta de v2 hay que reescribirlos: en v3 el build trae `downloads` embebido con la URL final, así que ya no hace falta el endpoint de download aparte.

**Verificación rápida:**
```powershell
Invoke-WebRequest "https://api.papermc.io/v2/projects/paper" -UseBasicParsing   # 410 sunset
Invoke-WebRequest "https://fill.papermc.io/v3/projects/paper" -UseBasicParsing   # OK
```

**Lección:** un error de deserialización puede estar mintiendo sobre la causa. Cuando serde reporte un `missing field`, **mirá el body crudo primero**: acá el "campo faltante" era la señal de que la respuesta nunca fue la que el código esperaba. Y revisá los endpoints de terceros antes de asumir que el formato no cambió — el host también cambió (`api.papermc.io` → `fill.papermc.io`).

**Estado:** ✅ **arreglado en AnvilFork el 2026-11-21.** Paper, Folia, Velocity y Waterfall usan la API v3 a través de `src-tauri/src/games/minecraft/loaders/papermc.rs`, y el jar se verifica con el SHA-256 que publica la API (`common::verify_sha256`). Probado en el panel: Paper 26.3 build 257, hash igual al publicado y `Done (14.302s)!`. Spigot sigue necesitando URL personalizada (no tiene API pública). **AnvilCraft todavía tiene el bug**; el arreglo se puede llevar a mano (D5 de `MULTI_JUEGO.md`).

---

### [2026-11-12] Build roto tras mover la carpeta — "failed to read plugin permissions"

**Síntoma:**
````
error: failed to run custom build command for `anvil-craft v0.1.16`
Caused by:
  process didn't exit successfully: `...\target\debug\build\anvil-craft-<hash>\build-script-build` (exit code: 1)
  --- stdout
  cargo:rerun-if-changed=<repo>\src-tauri\tauri.conf.json
  cargo:PERMISSION_FILES_PATH=<repo>\src-tauri\target\debug\build\anvil-craft-<hash>\out\app-manifest\__app__-permission-files
  failed to read plugin permissions: failed to read file
  '\\?\<repo>\src-tauri\target\debug\build\tauri-<hash>\out\permissions\app\autogenerated\commands\app_hide.toml':
  El sistema no puede encontrar la ruta especificada. (os error 3)
````

El path del error apunta a una ubicación **que ya no existe** (la carpeta vieja del
proyecto, anterior a la reorganización del workspace). El source, el
`tauri.conf.json` y los `.toml` de permisos están todos en su lugar — el
problema es el cache de build, no el código.

**Causa raíz:** los `.rlib` de `tauri-build` (y de `tauri-codegen`,
`tauri-macros`, `tauri-plugin-*`, `tauri-runtime*`) compilan `env!("OUT_DIR")` —
la ruta **absoluta** del proyecto — en el momento en que se compilan. Al mover
la carpeta del proyecto (reorganización del workspace, oct 2026) el `target/`
se movió con ella, y cargo siguió creyendo que los artifacts estaban "frescos"
(el fingerprint depende del package, no del path). Al re-ejecutar los build
scripts viejos emitieron paths de la ubicación anterior, y `tauri_build::build()`
buscó los permission files autogenerados donde ya no había nada.

**Diagnóstico rápido:** los archivos `target\debug\build\<pkg>-<hash>\output`
guardan el metadata de cada build script, incluidos `cargo:rerun-if-changed=<ruta>`
y `cargo:PERMISSION_FILES_PATH=<ruta>`. Si ahí aparece la ruta vieja, es esto.

**Fix (quirúrgico, conserva las deps compiladas):**
```powershell
cd src-tauri
cargo clean --package anvil-craft
cargo clean --package tauri-build --package tauri-codegen --package tauri-macros
cargo clean --package tauri-plugin-dialog --package tauri-plugin-opener
cargo clean --package tauri-plugin-process --package tauri-plugin-updater --package tauri-plugin-fs
cargo clean --package tauri-runtime --package tauri-runtime-wry
```
Rebuild verificado: **2m 46s**. `cargo clean` completo también funciona, pero borra
los ~14 GB de `target/` y fuerza un rebuild de 5-10 min.

**Trampa:** `cargo clean -p anvil-craft` **solo NO alcanza**. El build script del
crate principal sí se recompila bien (su `CARGO_MANIFEST_DIR` es fresco), pero el
path viejo sigue viniendo del `.rlib` de `tauri-build`, que es una
build-dependency distinta. Hay que limpiar los `tauri-*` también.

**Lección:** `env!()` de paths absolutos queda congelado dentro de los artifacts
de Rust. Cualquier build-dependency que compile paths del proyecto es un time
bomb cuando movés la carpeta. Cuando muevas o renombres un proyecto Rust, hacé
`cargo clean` de las build-dependencies que toquen paths del proyecto **antes**
de compilar, no cuando falle.

### [2026-06-18] Window title mostraba "v.0.1.12" hardcodeado

**Síntoma:** La ventana mostraba "AnvilCraft Panel v.0.1.12" sin importar la versión real.

**Causa raíz:** En `src/routes/+layout.svelte:41` había `setTitle("AnvilCraft Panel v.0.1.12 (beta)")` que se ejecutaba en `onMount` inmediato, antes de la lógica async que traía la versión real. Si el async fallaba silenciosamente, el título quedaba fijo en v.0.1.12.

**Fix:** Eliminada la línea hardcodeada. El título se construye ahora async con `getVersion()` real + `get_distribution_channel()`.

**Lección:** Nunca hardcodear versiones. Siempre leerlas de la fuente de verdad (Tauri `getVersion()` o `env!("CARGO_PKG_VERSION")` en Rust).

---

## 🟡 Warnings recurrentes (no bloquean pero molestan)

### `npm audit` reporta 25 vulnerabilidades — no corras `npm audit fix --force`

**Estado real al 2026-11-16:**

```powershell
npm audit              # 25 vulnerabilidades (6 low, 8 moderate, 11 high)
npm audit --omit=dev   # 8 vulnerabilidades (1 low, 3 moderate, 4 high)  ← lo que sí se shippea
```

**Qué es real y qué es ruido.** La mayoría de los paquetes marcados viven en el **toolchain de build** (`vite`, `esbuild`, `browserslist`, `postcss`, `source-map-js`, `baseline-browser-mapping`, `follow-redirects`, `nanoid`, `@fastify/busboy`, `tmp`, `external-editor`, `inquirer`, `deepmerge`). Esos **nunca llegan al bundle** que se empaqueta en el `.msix`/instalador de Tauri: son herramientas que corren en tu máquina mientras compila. Marcarlos como "vulnerabilidad de la app" es ruido.

En el árbol de **producción** (`dependencies` de `package.json`) lo que sí viaja son 8: `sanitize-html` (dep directa), `svelte-i18n` (dep directa) y sus transitivas (`devalue`, `nanoid`, `postcss`, `source-map-js`, `esbuild` anidado).

**Trampa: `--force` es contraproducente.** npm propone fixes con breaking changes que **empeoran** el proyecto:

| Fix propuesto | Qué hace | Por qué NO hacerlo |
|---|---|---|
| `Will install svelte-i18n@3.1.0` | **downgrade** de `svelte-i18n@4.0.1` a 3.1.0 | Rompe el i18n actual. El aviso cubre `>=3.2.0`, así que npm sugiere bajar de versión en vez de parchear el `esbuild` anidado |
| `Will install @parvineyvazov/json-translator@2.1.0` | major upgrade transitivo | Es la cadena de i18n; un major sin revisar rompe la carga de locales |

**Fix seguro:** `npm audit fix` (sin `--force`) resuelve lo que se puede sin breaking changes — sube parches dentro del rango semver ya declarado. Para lo que queda:
- `sanitize-html`: subir el range a `^2.18.2` (hay `2.18.1` y `2.18.2` publicadas; es dep directa, se controla fácil)
- `svelte-i18n`: el problema real es el `esbuild` anidado; un `overrides` en `package.json` lo sube sin tocar svelte-i18n
- `deepmerge`: **no hay fix disponible** (aviso `GHSA-gcqx-w48m-w2h4`); queda como excepción a documentar

**Lección:** separá "vulnerable en mi máquina" de "vulnerable en la app que entrego". `npm audit --omit=dev` es el número que importa para un desktop app, y `--force` en un tree con breaking changes propuestos siempre es un paso atrás disfrazado de fix.

**Pendiente:** `docs/SECURITY_AUDIT.md` cubre las Rounds 1-3 (5 vulnerabilidades en agosto). Esta entrada es el estado actualizado — conviene refrescar el audit cuando se planee el próximo release.

---

### Versiones desincronizadas entre archivos

**Síntoma:** El binario dice "v.0.1.13" pero `package.json` dice 0.1.14, o el badge de README dice v.1.2.

**Causa raíz:** La versión se define en 6 lugares (package.json, Cargo.toml, tauri.conf.json, AppxManifest.xml, README badge, SECURITY_AUDIT). Al bumpear, se actualiza uno y se olvidan los otros.

**Fix (2026-08-02):** Resuelto. Ahora `package.json` es la **única fuente de verdad** y un script sincroniza el resto.

```bash
# Ver status
npm run version

# Bumpear
npm run version -- patch    # o minor/major/"0.1.15"

# Sincronizar sin cambiar
npm run version:sync

# Verificar en CI
npm run version:check
```

Sincroniza 5 archivos automáticamente:
- `src-tauri/Cargo.toml`
- `src-tauri/tauri.conf.json`
- `src-tauri/msix/AppxManifest.xml` (formato 4-segmentos, agrega `.0`)
- `README.md` (badge)
- `docs/SECURITY_AUDIT.md`

Doc completa: `docs/VERSIONING.md`.

---

### `dead_code` warnings en `curseforge.rs`

**Síntoma:** Al compilar, aparecen warnings sobre campos no usados:
```
warning: fields `name` and `version` are never read
  --> src/commands/curseforge.rs:40
```

**Causa raíz:** Los structs `CfManifest`, `MrIndex` y `MrFile` tienen campos definidos pero el código no los lee. Probablemente planeados para uso futuro que no se completó.

**Fix:** Tres opciones:
1. `#[allow(dead_code)]` en los structs
2. Borrar los campos no usados
3. Implementar el uso de esos campos

Recomendación: opción 2 (limpiar), pero requiere entender por qué estaban planeados.

---

### a11y warnings en Svelte (`ConsoleView`, `AddonInstallModal`)

**Síntoma:**
```
<div> with a mouseenter or mouseleave handler must have an ARIA role
```

**Causa raíz:** Componentes interactivos sin atributos ARIA para lectores de pantalla.

**Fix:** Agregar `role="..."` y `tabindex="0"` a los `<div>` con handlers de mouse.

---

## 🐛 Bugs de runtime

### [2026-08-02] `session.lock` stuck — Minecraft server no arranca después de cerrar AnvilCraft

**Síntoma:**
```
[ERROR]: Failed to start the minecraft server
java.io.IOException: El proceso no tiene acceso al archivo porque otro proceso tiene bloqueada una parte del archivo
    at net.minecraft.util.DirectoryLock.create(DirectoryLock.java:35)
    at net.minecraft.world.level.storage.LevelStorageSource$LevelStorageAccess.createLock(...)
```

El server no arranca, aunque la app esté cerrada. El log del server muestra el error justo después de `Starting net.minecraft.server.Main`.

**Causa raíz:** Minecraft usa un archivo `session.lock` en `<instancia>/.minecraft/` para evitar que dos servers abran el mismo mundo simultáneamente. Cuando el child process de `java.exe` queda zombie (AnvilCraft crashea, o la app se cierra abruptamente), Windows no suelta el file lock inmediatamente. El nuevo server no puede crear su `session.lock` → IOException.

**Hay dos causas concurrentes:**
1. El child process de `java.exe` no se mata/espera correctamente cuando AnvilCraft termina (o crashea). El `session.lock` queda tomado por el Java zombie.
2. Windows puede tardar en liberar file locks de procesos zombie, incluso después de matarlos.

**Fix inmediato (workaround):**
```powershell
# 1. Ver qué java está corriendo
Get-Process java -ErrorAction SilentlyContinue

# 2. Matar todos los java zombies
Get-Process java -ErrorAction SilentlyContinue | Stop-Process -Force

# 3. Borrar el session.lock de la instancia
Remove-Item "$env:APPDATA\AnvilCraftPanel\instances\<nombre>\.minecraft\session.lock" -Force -ErrorAction SilentlyContinue
```

**Fix de raíz (pendiente en `src-tauri/src/commands/server.rs`):**
1. Usar `command.kill_on_drop(true)` en el `tokio::process::Command` o `std::process::Command` que spawnea `java -jar`. Esto garantiza que si el handle de Tauri se cae, el child también.
2. Después de `Stop`, llamar `child.wait()` para confirmar que el proceso murió antes de retornar.
3. Implementar startup orphan detection: cuando AnvilCraft arranca, checkear si hay `java.exe` con `parent_pid == <anvilcraft>` o `session.lock` huérfanos, y limpiarlos/avisar.

**Warnings de Java 22+ observados (no bloqueantes, pero sí ruido):**
```
[WARN]: java.lang.System::load has been called by com.sun.jna.Native ...
[WARN]: Use --enable-native-access=ALL-UNNAMED to avoid a warning
[WARN]: sun.misc.Unsafe::objectFieldOffset has been called by org.joml.MemUtil
```

Son restricciones de acceso nativo de Java 22+. No son la causa del error, pero en una versión futura de Java van a bloquear a `jna` y `joml`. Eventualmente Mojang actualizará esas libs.

**Lección:** Cuando un spawn de proceso es a largo plazo, la limpieza de Tauri/Rust debe ser **explícita y bloqueante** (wait con timeout), no implícita. `kill_on_drop` es el seguro mínimo, no la solución completa.

---

### [2026-08-04] Race condition — Start se habilita antes de que el install termine

**Síntoma:**
```
Missing required library: net/minecraftforge/forge/1.21.11-61.1.14/forge-1.21.11-61.1.14-server.jar
Exception in thread "main" java.lang.IllegalStateException: Missing required libraries! Check log
        at net.minecraftforge.bootstrap.shim.Main.main(Main.java:70)
```

Aparece cuando el usuario hace click en Start en una instancia recién creada, antes de que el loader termine de escribir el server jar. Típico de Forge 1.21.11, que tarda ~50s en instalar (descarga installer, libraries, binary patcher). El `forge-...-server.jar` es el ÚLTIMO archivo que escribe el installer. Si el usuario clickea Start antes, el shim arranca con libraries incompletas.

**Causa raíz:** `create_instance` escribía `state: "Stopped"` en el JSON inicial, y la UI habilitaba el botón Start desde el momento cero. No había gating entre "install corriendo" y "install terminado".

**Fix en 2 capas (commits `ee6a282` + `36bab8e` + `22844c5`):**

1. Nuevo state `InstanceState::Installing` en el enum (`models.rs`). `create_instance` ahora escribe `Installing` en el JSON inicial. El background install task flipea a `Stopped` cuando termina (éxito o error), vía el helper `loaders::common::finalize_install(app, id, target_dir)`.
2. `start_instance` rechaza con error claro si el state persistido es `Installing` (defense-in-depth en backend).
3. Frontend: el botón Start en `InstanceDetail.svelte` se deshabilita con `disabled={state === "Installing"}` y muestra "Installing..." con spinner. El `toggleServer` handler también hace early-return.
4. Cada loader (los 12 con install real) llama a `finalize_install` **antes** de emitir el evento `install-progress` con `step: "Done"`, así el state flip y el "100% del modal" ocurren en el mismo instante — sin gap visible.

**Verificación manual:**
1. Crear una nueva instancia Forge desde la UI.
2. Verificar que el botón Start se deshabilita con spinner durante el install (~50s).
3. Al terminar, el botón vuelve a "Start Server" instantáneamente (sin gap visible entre el modal al 100% y el botón habilitado).

**Lección:** Cuando un install es async y el frontend depende del state del backend para habilitar acciones, el state tiene que ser preciso desde el primer momento. `Installing → Stopped` no es un detalle cosmético — es la única forma de evitar que el usuario dispare acciones sobre una instancia a medio instalar. Además, los eventos de "progress" del frontend (modal al 100%) deben emitirse en el mismo orden que el state real del backend, idealmente desde el mismo lugar.

### [2026-08-04] UI no refrescaba el state después del install

**Síntoma:** El backend flipeaba `instance.json` de `Installing` a `Stopped` cuando el install terminaba, pero la UI seguía mostrando el botón "Installing..." con spinner indefinidamente. Solo se actualizaba después de cerrar y reabrir la app, o navegar a otra vista.

**Causa raíz:** El spawn block de `create_instance` escribía el state en disco pero **nunca emitía el evento `instance-update`**. El listener de `+layout.svelte:95-109` (que llama `read_instances` y re-asigna `appState.selectedInstance`) ya existía, pero nadie lo disparaba al terminar el install.

**Fix (commit `36bab8e`, refinado en `22844c5`):** Cada loader llama a `finalize_install` (en `games/minecraft/loaders/common.rs:212`) antes del emit `"Done"`. Ese helper hace:
```rust
update_instance_state(instances_dir, id, InstanceState::Stopped);
app.emit("instance-update", ());
```

El `+layout.svelte` escucha `instance-update`, re-fetchea, re-asigna el `selectedInstance` con la versión fresca, y el `$derived` en `InstanceDetail` re-evalúa → el condicional `{#if state === "Installing"}` se vuelve falso → el botón cambia a "Start Server".

**Lección:** Cada vez que el backend cambia algo que el frontend muestra, tiene que emitir un evento. No basta con escribir a disco y esperar a que el frontend pregunte (polling). El estado del frontend es eventualmente-consistente solo si hay un evento que dispare el refresh.

**Bug latente relacionado (no fixeado todavía):** El listener de `instance-update` se registra dentro de un `init()` async en `+layout.svelte:95-109`. Si un `instance-update` se emite antes de que `listen()` se complete (raro, solo si el install termina en los primeros ~100ms de abrir la app), se pierde. Fix recomendado: mover la suscripción a un `onMount` síncrono.

---

## 🟢 Cosas que pasan y se resuelven rápido

### `cargo tauri dev` falla: "vite no se reconoce"

**Síntoma:** `error: failed to run beforeDevCommand: "vite" no se reconoce...`

**Causa:** No instalaste `node_modules/`.

**Fix:** `npm install` en la raíz del proyecto.

---

### Git: "dubious ownership" en repo clonado

**Síntoma:** `fatal: detected dubious ownership in repository at '...'`

**Causa:** El repo fue clonado por otro usuario (o en otra máquina). Git 2.36+ tiene seguridad contra esto.

**Fix:** `git config --global --add safe.directory <ruta-del-repo>`

---

### Git push rechazado: "Protected branch update failed"

**Síntoma:** `remote: error: GH006: Protected branch update failed for refs/heads/main`

**Causa:** Branch protection rule en GitHub bloqueó el push (probablemente intentabas force-push).

**Fix:** Si necesitas force-push legitimamente, ve a Settings → Branches → desmarca "Do not allow force pushes" temporalmente, push, y vuelve a marcar.

---

### Git: "Author identity unknown"

**Síntoma:** `fatal: unable to auto-detect email address`

**Causa:** Primera vez usando git, sin config de identidad.

**Fix:**
```bash
git config --global user.name "Tu Nombre"
git config --global user.email "tu@email.com"
```

---

## 🔍 Cómo agregar una entrada nueva

Cuando te topes con un problema y lo resuelvas, agrégalo aquí con este formato:

```markdown
### [YYYY-MM-DD] Título corto del problema

**Síntoma:** qué se observa (mensaje de error, comportamiento raro, etc.)
**Causa raíz:** por qué pasa
**Fix:** cómo se resolvió
**Lección:** qué aprendimos para no repetirlo
```

Esto convierte la historia del proyecto en conocimiento reutilizable.
