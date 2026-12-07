# Multi-juego — separar las instancias por juego (diseño)

> **Estado:** diseño **aprobado** por Luis (D1-D5, 2026-11-20). En curso: etapa 0 (mudanza).
> Objetivo 1 del fork (ver `AGENTS.md`). Primero se ordena el código para que
> "Minecraft" sea **un juego más**. Después se agrega Terraria sobre ese orden.
>
> Base: `main` @ `717bae5`.

## 1. El problema, en simple

Hoy el panel **da por hecho que todo es Minecraft**. No existe la idea de
"juego": cada instancia tiene un *loader* (Vanilla, Paper, Forge…) y el resto
del código supone Java, `server.jar`, `.minecraft/`, `server.properties`,
`eula.txt`, mods, plugins y los mensajes de consola de Minecraft.

Agregar Terraria "a mano" (con `if juego == Terraria` repartidos por el
código) dejaría un panel desordenado y frágil. La idea es la misma que ya
funciona con los loaders: **cada juego es una pieza que se enchufa** y el
resto del panel le pregunta qué puede hacer.

## 2. Dónde está hoy lo específico de Minecraft

| Lugar | Qué tiene de Minecraft | Tamaño |
|---|---|---|
| `models.rs` → `InstanceEngine` | los 16 loaders de MC como tipo de instancia | 16 variantes |
| `models.rs` → `InstanceSettings` | RAM, `jar_file`, `java_path` (todo Java); puerto 25565 por defecto | 6 campos |
| `runtime/launch.rs` | arma `java -Xmx… -jar server.jar nogui` y los `@args` de Forge | 79 líneas |
| `runtime/mod.rs` | "listo" = `Done (` / `Listening on /`; "apagando" = `Stopping server`; `kill_java_inside` mata procesos `java` | ~30 líneas |
| `loaders/` (todo) | descarga e instala cada loader de MC | ~2.500 líneas |
| `commands/instance.rs` | crea `.minecraft/`, EULA, `server.properties` (puerto, jugadores máx.), addons (mods/plugins), detectar versión de MC, exportar/importar | 1.868 líneas, **101 usos de `.minecraft` en el backend** |
| `commands/curseforge.rs`, `versions.rs`, `java.rs`, `dev.rs` | modpacks, versiones de Mojang, descarga de Java | ~1.800 líneas |
| `parser/` | entiende los logs de Minecraft (nivel, hora, jugador) | 389 líneas |
| `modules/agent_bridge/policy.rs` | lista de comandos seguros/peligrosos **de Minecraft** (`op`, `execute`, `lp`…) | 172 líneas (en la etapa 1.2 se partió: mecanismo en `games/commands.rs`, listas en `games/minecraft/commands.rs`) |
| Frontend (`src/lib/loaders/`, `CreateInstanceModal`, `InstanceDetail`, `InstanceSettings`, `ConsoleView`, `logParser.ts`) | catálogo de loaders, pestañas de addons/Java/propiedades | varios componentes de +1.000 líneas |

**Lo que ya es genérico (y se conserva):** el runtime de procesos
(`InstanceRuntime`: un proceso por instancia, start/stop/restart, eventos,
consola en hilos), el `store` de `instance.json`, el bridge (salvo su
política de comandos) y la seguridad de rutas (`security.rs`).

## 3. La idea: un nivel "juego" por encima de los loaders

```
Antes:                        Después:
  Instancia                     Instancia
    └─ loader (Paper…)            └─ motor (Paper…, Terraria, TShock…)
                                       └─ pertenece a un JUEGO
                                            ├─ Minecraft  → usa sus loaders
                                            └─ Terraria   → vanilla / TShock / tModLoader
```

Cada juego implementa un **contrato** (en Rust, un `trait GameStrategy`),
igual que hoy cada loader implementa `LoaderStrategy`:

| Pregunta que el panel le hace al juego | Minecraft (hoy) | Terraria (a verificar al implementarlo) |
|---|---|---|
| ¿Cómo te llamas? ¿Qué ícono? | Minecraft | Terraria |
| ¿Qué motores tienes? | los 16 loaders | TShock, Vanilla, tModLoader |
| ¿Puerto por defecto? | 25565 | 7777 |
| ¿Cómo te instalo? | lo hace cada loader | bajar el zip (TShock: GitHub, con SHA-256 verificable; vanilla: terraria.org, sin hash) |
| ¿Cómo te arranco? (armar el comando) | `java … -jar server.jar nogui` | `TShock.Server.exe` / `TerrariaServer.exe` con `-config` y `-noupnp`, sin dejar preguntas abiertas (tModLoader corre con `dotnet`) |
| ¿Cómo sé que estás listo? | `Done (` / `Listening on /` | `Server started` (**confirmar con un server real**) |
| ¿Cómo te apago bien? | `stop` (proxies: `end`) | `exit` (TShock: `off`) |
| ¿Qué motor necesitas y de dónde lo bajo? | **Java**, en la versión que pide Mojang para cada versión del juego: campo `javaVersion.majorVersion` del manifiesto oficial (26.2, 26.3 y las snapshots 26.4 → **Java 25**). Hoy el panel lo baja de Adoptium/Zulu **solo a mano** desde Ajustes; si no hay, usa el `java` del sistema. **Idea:** elegirlo y bajarlo solo al crear la instancia | **.NET 9** (TShock) / .NET 8 (tModLoader): ver `TERRARIA_SERVIDOR.md` |
| ¿Qué proceso mato si no responde? | `java` dentro de la carpeta. Ojo: el `java` del sistema de Oracle (`javapath\java.exe`) es un **intermediario** que lanza el Java real como proceso hijo; el PID que guarda el panel no es el server. Con un Java del panel (Temurin) no pasa | `TShock.Server.exe` / `TerrariaServer.exe` / `dotnet` dentro de la carpeta |
| ¿Qué trae de fábrica que conviene avisar? | Vanilla 26.3 crea `server.properties` con **`white-list=true`**: el dueño no entra hasta agregarse (`whitelist add`). Comprobado con `--initSettings` el 2026-11-21. **Idea:** al crear, preguntar "¿Whitelist? ¿Te agrego?" y llenar `whitelist.json` | contraseña del server y `-secure` (a definir) |
| ¿En qué subcarpeta van tus datos? | `.minecraft/` (se mantiene por compatibilidad) | `server/` |
| ¿Qué pestañas tiene en el panel? | Addons, Java, Propiedades, RAM | Mundo, Config (sin Java ni addons al inicio) |
| ¿Qué comandos puede mandar una IA? | lista actual de `policy.rs` | **lista propia** (ver §6) |

El **runtime** deja de saber de Java: en vez de llamar a `launch.rs` y a
`is_ready_line`, le pide todo eso al juego de la instancia. Sigue siendo la
única puerta a los procesos (regla del `AGENTS.md`), con las mismas
garantías B1-B6.

## 3b. La consola: qué se recicla y qué cambia por juego

Revisión del 2026-11-20 (`runtime/mod.rs`, `parser/`, `ConsoleView.svelte`,
`store.svelte.ts`). En estos juegos la consola funciona igual: el servidor es
un programa de texto que **escribe líneas** (stdout) y **lee comandos**
(stdin). Lo que cambia entre juegos son las **palabras**, no el mecanismo.

### Se recicla tal cual (ya es genérico)

| Pieza | Dónde | Por qué sirve para cualquier juego |
|---|---|---|
| Lanzar el proceso con stdin/stdout/stderr y sin ventana | `runtime::start` | solo depende del comando que arme el juego |
| Leer la consola en un hilo, tolerando bytes no UTF-8 | `for_each_line` | ningún juego garantiza UTF-8 en Windows |
| Eventos `Log` / `StateChanged` para la UI y el bridge (SSE) | `runtime/events.rs` | no saben de qué juego viene la línea |
| Estados Instalando → Iniciando → Corriendo → Deteniendo → Detenido | `InstanceState` | todos los servers pasan por ahí |
| Mandar un comando (una línea a stdin) | `send_command` | el mecanismo es igual; **la codificación no**: Minecraft UTF-8, Terraria en Windows **UTF-16LE** (`TERRARIA_SERVIDOR.md` §10.1). Va al contrato en la etapa 1 |
| Apagar: comando de apagado → esperar → matar si no responde | `stop` / `restart` / `kill` | cambia solo **qué** comando y **qué** proceso |
| PID, tiempo encendido, RAM/CPU | `process_info` | sale del sistema operativo |
| Vista de consola: scroll, historial, filtros por nivel, colores ANSI | `ConsoleView.svelte` | es texto |
| Parser con "fallback": si no entiende la línea, la muestra igual | `parser/` | una línea de Terraria se ve, aunque sin nivel ni hora |

### Cambia por juego (hoy está escrito "a fuego" para Minecraft)

| Qué | Hoy (Minecraft) | Dónde está |
|---|---|---|
| Línea de "listo" | `Done (` / `For help, type "help"` / proxies `Listening on /` | `runtime::is_ready_line` |
| Línea de "apagando" | `Stopping server` | `runtime::is_stopping_line` |
| Comando de apagado | `stop` / `end` | `LoaderStrategy::stop_command` |
| Proceso a matar si se cuelga | cualquier `java` dentro de la carpeta | `kill_java_inside` |
| Jugador entró / salió | `X joined the game`, `logged in with entity id`, `left the game`, `lost connection` (también en español) | **frontend**, `store.svelte.ts` |
| Lista de jugadores | manda `list` y lee `There are N … players online: …` | frontend, `ConsoleView` + `store` |
| Máximo de jugadores | `max-players` de `server.properties` | `get_instance_max_players` |
| Formato de línea (hora, nivel, plugin) | patrones de Log4j/Bukkit | `parser/` |
| Líneas destacadas en color | `Starting net.minecraft…`, `Done`, `Stopping` | `ConsoleView` |
| Autocompletado de comandos | árbol de comandos de Minecraft (brigadier) | `ConsoleView` + datos |
| Avatar del jugador | `mc-heads.net` | `ConsoleView` |

### Propuesta: un "perfil de consola" por juego

Cada juego entrega un **perfil** (datos, no código suelto): las líneas de
listo/apagando, el comando de apagado, los patrones de entrar/salir, el
comando de lista y cómo leerlo, los nombres de proceso propios y las líneas a
destacar. El runtime y la consola usan el perfil de la instancia y **no
saben** de qué juego es.

Dos mejoras que salen de aquí:

1. **Los jugadores se detectan en el backend, no en la pantalla.** Hoy el
   frontend busca `joined the game` con regex. Si se mueve al runtime, con un
   evento `PlayerJoined/PlayerLeft`, la pantalla, el bridge y una IA ven
   **lo mismo**, y los patrones se prueban con tests de Rust y líneas reales
   de cada juego guardadas como ejemplo (fixtures).
2. **Líneas sin salto de línea.** `for_each_line` solo entrega una línea
   cuando llega `\n`. Un server que muestra una **pregunta** (`Choose World:`,
   sin `\n`) o un **progreso que se reescribe con `\r`** (generar mundo: 10%,
   11%…) quedaría mudo o se vería de golpe al final. Terraria **pregunta**
   así si le falta configuración; lo del progreso con `\r` está sin confirmar
   (ver `docs/TERRARIA_SERVIDOR.md` §3). Solución: entregar también lo que
   quedó pendiente tras una pausa corta o al recibir `\r`, con su test (igual
   que se probó B5: **cuándo** llegan las líneas, no solo cuántas).

**Seguridad:** las líneas de la consola son **datos** que pueden venir de un
jugador (chat). Los patrones van anclados al inicio de la línea y nunca se
ejecuta nada por lo que diga un log (ver `docs/AGENT_MCP.md` §7). Un jugador
que escribe en el chat `Pepe joined the game` no debe aparecer en la lista:
test obligatorio por juego.

## 4. Cómo queda ordenado el código

```
src-tauri/src/
├── runtime/            ← genérico: procesos, eventos, store (sin nada de Java)
├── games/              ← NUEVO: un juego por carpeta
│   ├── mod.rs          ← trait GameStrategy + registro de juegos
│   ├── minecraft/      ← TODO lo de Minecraft se muda acá
│   │   ├── launch.rs       (de runtime/launch.rs)
│   │   ├── loaders/        (de src/loaders/)
│   │   ├── parser/         (de src/parser/)
│   │   ├── properties.rs   (server.properties, EULA; sale de commands/instance.rs)
│   │   ├── addons.rs       (mods/plugins; sale de commands/instance.rs)
│   │   ├── curseforge.rs, java.rs, versions.rs
│   │   └── commands.rs     (comandos de MC para el bridge; el mecanismo está en games/commands.rs)
│   └── terraria/       ← después, cuando el orden esté hecho
├── commands/           ← capa delgada para la UI: pregunta al juego, no decide
└── modules/agent_bridge/  ← le pide la política de comandos al juego
```

En el frontend, lo mismo: `src/lib/games/minecraft/` (catálogo de loaders,
pestañas de addons/Java/propiedades) y `src/lib/games/terraria/`. Las vistas
comunes (galería, consola, detalle) muestran las pestañas según lo que el
juego dice que soporta (`capabilities`), no según el nombre del loader.

**Regla nueva, igual a la de los módulos:** nada fuera de `games/minecraft/`
importa cosas de adentro de `games/minecraft/`. Si alguien lo necesita, se
agrega al contrato `GameStrategy`. Así Terraria no puede depender de Minecraft
sin que se note.

## 5. Datos en disco (`instance.json`)

| Opción | Qué cambia | Recomendación |
|---|---|---|
| **A. El juego sale del motor** | `instance.json` **no cambia**. `Paper` → Minecraft, `TShock` → Terraria. Se agregan motores nuevos al mismo `InstanceEngine` | ✅ **Recomendada**: cero migración, las instancias y los ZIP exportados siguen funcionando, y el juego no puede quedar en contradicción con el motor |
| B. Campo `game` nuevo | se agrega `"game": "minecraft"` | Duplica información: un `instance.json` editado a mano o un ZIP importado podría decir `game: terraria` con `loader: Paper` |

Los **ajustes** sí se separan: lo común (puerto, argumentos extra) queda
arriba y lo propio de cada juego va aparte. Para Minecraft se conservan
los nombres actuales (`min_ram`, `max_ram`, `jar_file`, `java_path`), así
que un `instance.json` viejo se sigue leyendo igual.

**Cómo quedó (etapa 2, 2026-11-22):** común = solo `port`. Los argumentos
extra (`args`) pasaron a Minecraft: son argumentos **de la JVM** y al
importar se filtran con `is_safe_jvm_arg`; Terraria necesitará reglas
propias. En Rust: `InstanceSettings { port, #[serde(flatten)] game:
GameSettings }` y `GameSettings::Minecraft(MinecraftSettings)`
(`games/minecraft/settings.rs`). En disco todo sigue plano, con las mismas
claves (solo cambia el orden). `GameSettings` se lee a mano, no con
`untagged`: con un segundo juego se debe leer **según el motor** (D1), nunca
"probando cuál encaja".

**Carpetas:** se mantiene `instances/<instancia>/` plana (no
`instances/minecraft/<instancia>`). Así no cambian ni el bridge, ni
exportar/importar, ni las rutas que ya validan `security.rs`. La galería
agrupa o filtra por juego en pantalla.

## 6. Seguridad (no se negocia)

| Riesgo | Control |
|---|---|
| Un `instance.json` o ZIP importado declara un motor que no existe | Se rechaza (ya pasa hoy: serde no acepta variantes desconocidas). **Nunca** se cae por defecto a Minecraft |
| Un juego nuevo arma un comando con rutas que salen de la carpeta | El contrato recibe la carpeta de la instancia. Todo nombre de archivo pasa por `is_plain_file_name` (igual que el `jar_file` hoy). Test por juego con `..`, rutas absolutas y `C:` |
| El bridge deja mandar comandos a un juego sin lista revisada | **Cierre por defecto:** un juego sin política de comandos propia **no acepta comandos por el bridge** (solo start/stop/logs) hasta que se escriba y pruebe su lista. La política de Minecraft **no** se aplica a Terraria (`op` no existe allá; `exit`, `kick`, `ban`, `password` sí) |
| Matar un proceso equivocado | Cada juego dice qué nombres de proceso son suyos. Se sigue comparando por componentes de ruta (`survival` ≠ `survival-2`) |
| Descargas de servidores | Solo de las fuentes oficiales de cada juego, por HTTPS. Los ZIP se extraen con las mismas defensas de `security.rs` (zip-slip, tamaños) |

Las pruebas C19-C25 del bridge (`docs/AGENT_BRIDGE.md` §2b) tienen que seguir
pasando después de cada etapa.

## 7. Orden de trabajo propuesto (cada etapa = commit probado)

| Etapa | Qué se hace | Cómo se prueba | Cambia algo para el usuario |
|---|---|---|---|
| **0. Mudanza** | mover lo de Minecraft a `games/minecraft/` **sin cambiar comportamiento** | tests de Rust igual que hoy (41/42), `npm run check` igual (1 error/11 avisos), crear y arrancar un server MC real, bridge 25/25 | No |
| **1. Contrato** | `GameStrategy` + registro; el runtime pregunta al juego cómo arrancar, cuándo está listo, cómo apagar y qué matar | tests nuevos del contrato + arrancar/parar/reiniciar MC real + bridge | No |
| **2. Ajustes separados** | `InstanceSettings` común + ajustes por juego, compatible con `instance.json` viejos | test: leer un `instance.json` actual sin perder nada; ZIP exportado antes de la etapa se importa bien | No |
| **3. UI por juego** | galería con filtro de juego; crear instancia pide primero el juego; pestañas según `capabilities` | prueba manual con Luis (como M1-M6) | Sí: aparece "Juego: Minecraft" |
| **4. Terraria** | motor Vanilla primero (TShock/tModLoader después), con su política de comandos | verificar los datos marcados "a verificar" en §3; server real en el puerto 7777; casos de ataque (rutas, comandos) | Sí |

### Avance de la etapa 0 (por partes, D3)

| Parte | Qué | Estado |
|---|---|---|
| 0.1 | `runtime/launch.rs` → `games/minecraft/launch.rs`; `parser/` → `games/minecraft/parser/` | ✅ 2026-11-20. Tests 45/46 (los 41 de antes + 4 nuevos de `launch`; falla solo el `test_parse_timestamp_plugin_pattern` de siempre). Build sin bridge OK. Prueba de mutación: si se desactiva el control del nombre del jar, el test de ataque falla. Prueba real 2026-11-21: Vanilla 26.3 arranca, llega a "listo", acepta jugadores y comandos, y Detener la apaga limpia (sin `java` vivos). Ojo para la etapa 1: con el `java` de Oracle el PID del panel es un intermediario y el server real es su hijo |
| 0.2 | `loaders/` → `games/minecraft/loaders/` | ✅ 2026-11-21. Solo cambian rutas (`crate::loaders` → `crate::games::minecraft::loaders`); historial conservado con `git mv`. Tests y prueba en el panel: ver CHANGELOG |
| 0.3 | lo de Minecraft en `commands/instance.rs` (EULA, `server.properties`, addons, detectar versión) | ✅ 2026-11-21. Nuevos `games/minecraft/properties.rs` (server.properties + EULA, que salió de `loaders/common.rs`), `addons.rs` y `detect.rs`; `commands/instance.rs` 518 líneas menos y solo llama. Tests 71/72 (14 nuevos). Probado por Luis: plugins listar/activar/desactivar/borrar. Quedan en `instance.rs`: crear/importar/exportar instancias (siguen usando `.minecraft`), se ven en la etapa 1 |

**Adelanto de la etapa 3 (2026-11-21, pedido de Luis):** el paso "¿Qué
juego?" ya existe en "Crear instancia" (`GamePicker.svelte`). Solo es
pantalla: Terraria aparece "En desarrollo" y no crea nada hasta la etapa 4.
Los íconos son provisionales (pixel art propio).

### Avance de la etapa 1 (contrato)

| Parte | Qué | Estado |
|---|---|---|
| 1.1 | `GameStrategy` en `games/mod.rs` (armar comando, perfil de consola, leer líneas) + `for_engine` exhaustivo. `ParsedLog` pasa a `games/log.rs` (común; si un juego no entiende una línea, la devuelve igual con `ParsedLog::plain`). El runtime le pide todo al juego: listo/apagándose, comando de apagado, **codificación de stdin** (`StdinEncoding::Utf8` / `Utf16Le`, este último para Terraria, §10.1 de `TERRARIA_SERVIDOR.md`) y qué procesos matar dentro de la carpeta | ✅ 2026-11-22. Tests 79/80 (falla solo el de siempre). Test de frontera: falla si `runtime/` vuelve a nombrar a Minecraft en código. Mutaciones detectadas: bytes UTF-16 en big-endian y un `use games::minecraft` en el runtime. Bridge 27/0/1 con `--peligrosas` contra Vanilla 26.3 (arrancar, comando, reiniciar, detener, sin `java` huérfanos). Lo que **no** cubre: escribir UTF-16 a un proceso real (se prueba con Terraria en la etapa 4) |
| 1.2 | Política de comandos del bridge a través del contrato; un juego sin política = todo necesita aprobación (cerrado por defecto) | ✅ 2026-11-22. `games/commands.rs`: `CommandPolicy` (listas como datos) + `classify` (validar, normalizar `/OP`/`minecraft:op`, decidir), común a todos los juegos. Listas de Minecraft en `games/minecraft/commands.rs`, sin cambios. `GameStrategy::command_policy` devuelve `CommandPolicy::CLOSED` si el juego no da la suya: ni `list` corre solo. El bridge la pide por `runtime::command_policy` (la regla de los módulos no le deja importar `games`; el test de frontera lo detectó en el primer intento). `modules/agent_bridge/policy.rs` se borró. Tests 84/85; 3 mutaciones detectadas (Minecraft sin su lista, juego nuevo abierto por defecto, prohibidos sin revisar). Bridge 27/0/1 con `--peligrosas` |

**Tropiezo de tests en Windows (1.1):** si un test llega a
`LoaderRegistry::global()` o a un objeto `dyn GameStrategy`/`dyn
LoaderStrategy`, el ejecutable de tests importa `TaskDialogIndirect` de
comctl32 y no arranca (`STATUS_ENTRYPOINT_NOT_FOUND`, 0xc0000139): solo los
binarios de la app llevan el manifest de comctl32 v6. Por eso los tests usan
funciones genéricas o datos (`minecraft::console_profile`) y `for_engine` no
tiene test (su `match` exhaustivo ya se comprueba al compilar).

**Otro detalle (1.2):** un `const` de Rust no tiene dirección fija (cada uso
es una copia), así que `CommandPolicy::CLOSED` se compara por contenido
(`PartialEq`), no con `ptr::eq`.

### Avance de la etapa 2 (ajustes separados)

✅ 2026-11-22. Tests 88/89 (4 nuevos en `models.rs`: un `instance.json`
viejo se lee y se vuelve a guardar con las mismas claves y valores; campos
que faltan; un campo roto da error que dice cuál; el objeto plano que manda
la interfaz). Mutaciones detectadas: guardar con etiqueta
(`{"Minecraft":{...}}`), anidar los ajustes (sin `flatten`) y aceptar un
`jar_file` vacío. Bridge 27/0/1 con `--peligrosas` leyendo los
`instance.json` reales de antes. Probado por Luis en el panel: importar un
ZIP con formato viejo y ajustes peligrosos (`cmd.exe` como Java, jar con
`..`, `-javaagent`, ícono de internet, estado `Running`) los limpia y
conserva puerto, RAM y `server.properties`; guardar la RAM desde Ajustes
escribe los 6 campos y no toca la ruta de Java. La interfaz no cambió.

Los `match` sobre `GameSettings` (`minecraft::settings::of`, la limpieza
al importar) son exhaustivos: al agregar Terraria dejan de compilar y
obligan a decidir qué hacer en cada lugar.

### Avance de la etapa 3 (pantallas por juego)

✅ 2026-11-22. Nuevo `src/lib/games/`: lista de juegos (`GAMES`: nombre,
disponible, capacidades `addons`/`java`), `gameOf(loader)` y los íconos
pixel art (`GameIcon.svelte`). `ENGINE_GAME` es un `Record` sobre todos los
`LoaderName`: un motor sin juego hace fallar `npm run check` (mutación
probada: sin `Magma`, 2 errores en vez de 1), espejo del `match` de
`for_engine`. Un motor desconocido da `undefined` ("Juego desconocido"),
nunca Minecraft.

- **Galería:** filtro Todos / un botón por juego con instancias, con
  contadores; se recuerda en `localStorage` (con `try/catch`); si el juego
  elegido se queda sin instancias, se muestran todas. Ícono del juego en
  cada tarjeta.
- **Detalle:** "Minecraft · Vanilla 26.3" con el ícono. La pestaña
  Plugins/Mods aparece solo si el juego tiene `addons` **y** el motor los
  soporta (`get_instance_addons_type`, igual que antes).
- **Crear instancia:** `GamePicker` usa la lista común (antes tenía su
  propia copia de juegos e íconos).
- Sin cambios en Rust. `npm run check` igual que antes (1 error / 11 avisos
  viejos); traducciones 409/409 (3 claves nuevas). Probado por Luis en el
  panel.
- **Para la etapa 4:** la pestaña Ajustes sigue siendo la de Minecraft
  (RAM, jar, Java). `capabilities.java` ya existe para ocultarla, pero
  Terraria necesita su propio formulario; se hace junto con Terraria.

### Avance de la etapa 4 (Terraria con TShock, por partes)

Plan aprobado por Luis el 2026-11-22: 4.1 backend → 4.2 descargas
verificadas → 4.3 pantallas → 4.4 prueba completa (con su Terraria). Antes
de empezar se probó TShock sobre .NET 10 (Luis eligió probarlo): funciona
igual que .NET 9 (`TERRARIA_SERVIDOR.md` §10.2).

| Parte | Qué | Estado |
|---|---|---|
| 4.1 | Motor `TShock` (D1: juego Terraria). `games/terraria/`: `build_command` (escribe `serverconfig.txt` en cada arranque, `-config -noupnp -port -maxplayers`, .NET 10 portable por `DOTNET_ROOT` + `DOTNET_ROLL_FORWARD=Major` solo en ese proceso; la contraseña nunca por línea de comandos), consola (listo = `Server started`, apagado `exit`, UTF-16LE, `stop_when_ready`), `TerrariaSettings` validados (sin saltos de línea → sin inyección de claves; nombre de mundo solo letras/números/espacio/`-`/`_`, sin nombres reservados de Windows), lista de comandos para la IA (cerrada: `password`, `setup`, `user`, `group`, `exit`…), secretos tapados para la IA (`redact_for_agent`: código de setup y contraseña). Ajustes leídos **según el motor** (`InstanceSettings::from_value`): una instancia de Paper no trae ajustes de Terraria ni al revés. Runtime: si piden Detener antes de "listo", el `exit` queda pendiente hasta `Server started`. El bridge pide log, jugadores y tapado al runtime (`runtime::latest_log`, `parse_player_count`, `redact_for_agent`). Al importar un ZIP de Terraria, los ajustes inválidos vuelven a los de fábrica (`sanitize_imported_terraria`, el reporte trae nombres de campo, nunca valores). `create_instance` con un motor desconocido ahora da error (antes caía en Vanilla) | ✅ 2026-11-22. Tests 113/114 (falla solo el de siempre); 10/10 mutaciones detectadas. Bridge con Minecraft (A1) 27/0/1. Prueba real en el panel con una instancia T1 armada a mano (TShock y .NET ya verificados): **16/16** con `scripts/probar-bridge-terraria.py` (Detener durante la generación del mundo, `save` por UTF-16, 11 prohibidos, código de setup y contraseña tapados en stream y `/logs`, restart, stop) |
| 4.2 | Descargas verificadas e instalación (`games/terraria/install.rs`, sin Tauri): .NET 10.0.15 (SHA-512) y TShock 6.2.1 (SHA-256) con **URL, tamaño y hash fijos en el código** (releídos en la fuente oficial el 2026-11-22). Se descarga a un temporal y solo se renombra si coinciden tamaño y hash; si el servidor manda de más, se corta; nada queda a medias. Extracción con defensas (todo se revisa **antes** de escribir: rutas que salen de la carpeta, cantidad de entradas, tamaño). El zip de TShock queda en caché (`<AppData>/downloads/`, se reverifica en cada uso); el de .NET se borra tras instalarlo en `runtimes/dotnet/<ver>` (se extrae a un temporal y se renombra). No se extrae `TShock.Installer.exe`. Commands `create_terraria_instance` (instala en segundo plano con `install-progress`) y `get_terraria_info` (versiones + indicador de .NET). **Importar un ZIP de Terraria reinstala el programa** desde la descarga verificada: conserva `worlds/`, `tshock/` y `ServerPlugins/` (los oficiales se sobrescriben) y borra el resto. **Exportar** Terraria siempre incluye `instance.json` y **nunca** `setup-code.txt` | ✅ 2026-11-22. Tests 121/122 + 1 ignorado; 8/8 mutaciones (la M5 se escapó al principio: el test fallaba antes de crear el temporal; se agregó un servidor HTTP local en el test con los casos correcto / hash malo / de más). Prueba real (`instalacion_real_arranca_y_apaga`, `--ignored`): instala desde los zips oficiales en caché, genera el mundo, arranca y `exit` lo apaga (95 s). La descarga por red real se prueba al crear la primera instancia desde la interfaz (4.3/4.4) |
| 4.3 | Pantallas (`src/lib/games/`): Terraria **disponible** en "¿Qué juego?"; formulario `TerrariaCreateForm` (nombre, TShock + versión de Terraria, mundo: nombre/tamaño/dificultad, jugadores, puerto, contraseña con Ver/Ocultar, avanzadas: bienvenida y anti-trampas; barra de progreso de la instalación verificada); pestaña Ajustes propia `TerrariaSettingsView` (mundo solo lectura, el resto editable con el server apagado); **indicador `DotnetBadge` ".NET 10.0.15 · modo compatibilidad"** con explicación al pasar el mouse (pedido de Luis); `terraria.ts` repite las validaciones del backend solo para avisar antes (el backend vuelve a validar). Encabezado y tarjeta: "Terraria 1.4.5.8 · TShock 6.2.1". Arreglo de paso: el modal de crear instancia se cerraba al elegir de una lista desplegable o soltar el mouse afuera (ahora solo se cierra si el clic empieza y termina en el fondo; vale también para Minecraft) | ✅ 2026-11-22. `npm run check` sin errores nuevos; traducciones 448/448 (39 claves nuevas y 2 cambiadas). Probado por Luis: creó "Prueba Terraria" desde la pantalla; el panel **bajó de internet** .NET 10.0.15 y TShock 6.2.1, los verificó e instaló en ~10 s (zip de TShock en caché con su SHA-256 correcto, sin el instalador, sin temporales); la pestaña Ajustes se ve bien con el indicador. Tropiezo: la otra sesión (Java) compartía la carpeta y cada cambio suyo en Rust reiniciaba el panel de desarrollo; se reabrió con `npm run dev:bridge -- --no-watch` |
| 4.4 | Prueba completa con Luis (con su Terraria) y lo que salió de ella. **Contraseña:** TShock ignoraba la de `serverconfig.txt` (cualquiera entraba aunque el panel mostrara una); ahora va a `tshock/config.json` → `ServerPassword` (la única que usa TShock), se conservan sus otros 144 ajustes, y si el archivo está roto el server **no arranca** (fail-closed); ya no se escribe en `serverconfig.txt` (un secreto, un archivo). **Jugadores:** TShock no guarda la respuesta a `playing` en su log, así que se cuentan entradas/salidas (`INFO: Broadcast: X (país) has joined.` / `has left.`) del log de esta ejecución; el chat no puede imitarlas. **IPs** de los jugadores tapadas para la IA (al entrar, al conectar y al rechazar una contraseña mala). Pestaña Ajustes de Terraria con **Control por IA** y **Exportar**. Vite ignora `.md`, `docs/`, `scratch/` y `scripts/` (recargaba la página del panel al editar un documento) | ✅ 2026-11-22. Tests 139/140; 5/5 mutaciones. Prueba con el juego de Luis: pide contraseña y entra; el bridge contó 1/8; código de setup e IPs tapados. Por protocolo (script que habla como el cliente): sin contraseña → la pide, mala → rechaza, buena → entra. Bridge A1 27/0/1, Terraria 16/16. Exportar: ZIP con `instance.json` y el mundo, **sin** `setup-code.txt`. Importar ese ZIP: TShock reinstalado desde la descarga verificada (32/32 archivos idénticos), mundo conservado. **Siguiente (pedido de Luis):** íconos de Terraria para diferenciar las instancias (él busca un pack; hoy Terraria sale con el cofre) |
| 4.5 | **Ajustes avanzados del mundo** (pedido de Luis: "no dejar nada fuera"): semilla, "mal" (Corrupción / Carmesí / al azar, por `-worldevil`), las 8 semillas especiales, respaldos rotativos (0-20) y los 15 permisos del modo Viaje (solo con dificultad Viaje). Claves exactas del `serverconfig.txt` de ejemplo del server oficial 1.4.5.8 y, el "mal", del código de TShock (solo acepta `random`/`corrupt`/`crimson`; otro valor impide arrancar, por eso es un enum). Componente `TerrariaWorldAdvanced` en el formulario y en Ajustes (ahí semilla, "mal" y especiales solo se muestran). Validados y limpiados al importar. Arreglo de paso: las listas desplegables nativas salían blanco sobre blanco en todo el panel (`color-scheme: dark` en `app.css`) | ✅ 2026-11-22. Tests 142/143; 5/5 mutaciones. Prueba real (mundo nuevo en carpeta aislada): el server dice `Creating world - Seed: AnvilForkSemilla42, ... Evil: 1, Difficulty: 3` y la cabecera del `.wld` tiene `notthebees` activado (en un mundo normal no). Los permisos de Viaje los acepta sin error; su efecto se ve dentro del juego. Luis revisó el formulario |
| 4.6 | **Skyblock** (9.ª semilla especial); **Zenith** escribe también las otras 7 (la pantalla las muestra marcadas y bloqueadas); avisos (Remix, Legendario, semillas secretas); **permisos de Viaje de TShock por grupo** (invitados/registrados) en Ajustes: en vivo con el server encendido (`set_terraria_tshock_journey`) y al arrancar (`GameStrategy::on_ready_commands`), solo listas fijas, validados y limpiados al importar; **puerto revisado** antes de arrancar (`check_port_free`); **pila de 64 MiB** en el encabezado de `TShock.Server.exe` (`ensure_stack_reserve`) porque generar mundos Zenith reventaba la pila (TERRARIA_SERVIDOR §10.6-10.7) | ✅ 2026-11-23. Tests 148/149 (falla solo el de Minecraft de siempre); 7/7 mutaciones. Real: InstZen (Viaje + Zenith) moría con `Stack overflow`; con el arreglo, sus 20 hilos reservan 64 MiB (medido) y arranca. Permisos aplicados por Luis en vivo → `tshock.sqlite` con exactamente lo elegido; al reiniciar, TShock confirma cada `group addperm/delperm`. TestPuerto con 7777 ocupado: no arranca y dice por qué |

### Etapa 5 (tipos de server de Terraria)

Diseño, pruebas y estado en **`docs/TERRARIA_TIPOS.md`**. Resumen
(2026-11-29): motor nuevo `TerrariaOfficial` (server de Re-Logic, D1: el
juego sale del motor) con lista fija de versiones (`OFFICIAL_RELEASES`);
subir de versión con copia de los mundos y restaurar copias
(`games/terraria/versions.rs`); el panel no arranca un mundo más nuevo que
su server. Pendiente: 5.3 tModLoader.

**Lo que era de Minecraft en el bridge ya no lo es** (4.1): `/logs` y la
cuenta de jugadores salen del juego (`GameStrategy::latest_log` y
`parse_player_count`). Terraria todavía no cuenta jugadores (formato a
confirmar en 4.4): el bridge devuelve 0/0.

Las etapas 0-2 son **solo orden**: si algo cambia para el usuario, está mal.
Cada una se documenta en `CHANGELOG.md` y deja el panel funcionando.

## 8. Decisiones (Luis aceptó las 5 recomendaciones el 2026-11-20)

| # | Pregunta | Decisión |
|---|---|---|
| D1 | ¿El juego sale del motor (A) o es un campo aparte (B)? (§5) | A |
| D2 | ¿Carpetas planas `instances/<instancia>/` con filtro en pantalla, o una carpeta por juego? | Planas |
| D3 | ¿La mudanza (etapa 0) se hace completa de una vez, o archivo por archivo con un commit cada uno? | Por partes (primero `launch.rs` + `parser/`, luego `loaders/`, luego `commands/instance.rs`), así si algo se rompe se sabe dónde |
| D4 | Terraria: ¿por cuál variante empezamos? | **TShock** (cambiada el 2026-11-20, ver `docs/TERRARIA_SERVIDOR.md` §7): publica SHA-256 verificable, usa .NET 9 sin XNA y trae administración. Vanilla no publica hash. tModLoader va después (usa otra versión de Terraria) |
| D5 | ¿Se intenta mantener el fork fácil de actualizar desde AnvilCraft (`git merge upstream`)? | Aceptar que después de la mudanza los merges desde AnvilCraft van a tener conflictos. Traer mejoras puntuales a mano |

## 9. Historial

- 2026-12-06 — Íconos de Terraria (lo que faltaba de la etapa 4): 82 íconos pixel-art propios (50 dibujos, 16 en 3 colores) con reglas automáticas (`scripts/generar-iconos-terraria.py`); el selector muestra solo los del juego y se elige al crear la instancia.
- 2026-11-18 — Primer borrador (Claude Code), a partir de un mapa del código en `717bae5`.
- 2026-11-20 — §3b (qué se recicla de la consola), datos reales de Terraria en §3 y D4 cambiada a TShock. Documentos nuevos: `TERRARIA_SERVIDOR.md`, `STEAM_AMIGOS.md`.
- 2026-11-21 — Etapas 0.1 y 0.2 probadas con servers reales (Vanilla 26.3 con Java de Oracle y con Temurin 26; Purpur 26.3). Arreglo aparte: Paper/Folia/Velocity/Waterfall pasan a la API v3 de PaperMC con verificación SHA-256. En §3, tres filas nuevas que salieron de las pruebas: motor (Java por versión), el intermediario de Oracle y la whitelist de fábrica.
- 2026-11-22 — Etapa 4.4 (prueba con el juego de Luis) hecha: arreglos de contraseña, jugadores e IPs. **Etapa 4 completa** (falta: íconos de Terraria).
- 2026-11-22 — Etapas 4.2 (descargas verificadas) y 4.3 (pantallas de Terraria) hechas y probadas.
- 2026-11-22 — Etapa 4.1 hecha y probada (backend de TShock con .NET 10; ver "Avance de la etapa 4").
- 2026-11-22 — Etapa 3 hecha y probada: filtro por juego en la galería, juego en el detalle, pestaña de addons según el juego (`src/lib/games/`).
- 2026-11-22 — Etapa 2 hecha y probada: ajustes comunes (puerto) + ajustes de Minecraft, mismo `instance.json`.
- 2026-11-22 — Etapa 1.2 hecha y probada: política de comandos del bridge por juego, cerrada por defecto.
- 2026-11-22 — Etapa 1.1 hecha y probada (tabla "Avance de la etapa 1" en §7): contrato `GameStrategy`, perfil de consola con la codificación de stdin, y el tropiezo de comctl32 en los tests.
