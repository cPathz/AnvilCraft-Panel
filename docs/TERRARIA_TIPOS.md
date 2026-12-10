# Terraria: tres tipos de server y elegir la versión

> **En pausa desde 2026-12-06:** lo pendiente está en
> `docs/TERRARIA_PENDIENTES.md`.

> **Estado (2026-12-05):** diseño **aprobado** por Luis (2026-11-28, D-T1 a
> D-T4, §9). **5.1 y 5.2 hechas** (ver "Estado de la 5.1/5.2" en §8); falta
> entrar por playit a un Oficial. **5.3 (tModLoader) hecha** (ver "Estado
> de la 5.3" en §8): Luis entró con su cliente y con mods. **5.4 (mods
> desde Steam Workshop) hecha** (ver "Estado de la 5.4" en §8): Luis bajó
> Magic Storage y su librería desde el panel y entró. Posibles añadidos sin aprobar en §10.
> Base: `TERRARIA_SERVIDOR.md` (qué es cada variante) y `MULTI_JUEGO.md` (D1, D4).
> Marcas: **[V]** verificado hoy en la fuente citada; **[M]** deducción, **sin
> confirmar**: se prueba con un server real antes de codear.

## 1. El problema

Terraria se actualiza **solo** por Steam (no hay forma práctica de frenarlo,
y Steam solo ofrece versiones viejas como "beta"). En noviembre de 2026
salió la 1.4.6.1 y TShock 6.2.1 sigue en la 1.4.5.8: hoy **nadie con Terraria al día
puede entrar a un server TShock** del panel. Puede pasar varias semanas al año.

La idea (como en Minecraft, donde eliges la versión): que el dueño elija
**qué tipo de server** y **qué versión de Terraria**, y que el panel diga
claro con qué versión tienen que entrar sus amigos.

## 2. Los tres tipos

| | **Oficial** (Re-Logic) | **TShock** | **tModLoader** |
|---|---|---|---|
| Qué es | el server del juego, tal cual | Oficial + administración (cuentas, permisos, regiones) | Terraria **con mods** |
| Sale para la versión nueva | **el mismo día** [V: 1.4.6.1 ya está] | días a semanas después | meses después (hoy sigue en 1.4.4 [V]) |
| Con qué entran los amigos | Terraria normal, **misma versión** | Terraria normal, **misma versión** | **tModLoader** (app gratis aparte en Steam) |
| Versión hoy | 1.4.6.1 [V] | 6.2.1 → Terraria 1.4.5.8 [V] | 2026.10.3.1 (estable, mensual) → Terraria 1.4.4.9 [V 2026-12-02] |
| Descarga | `terraria.org/api/download/pc-dedicated-server/terraria-server-<ver>.zip` | GitHub `Pryaxis/TShock`, releases | GitHub `tModLoader/tModLoader`, releases (`tModLoader.zip`, ~61 MB) |
| **Hash publicado** | **No** [V] | SHA-256 por archivo [V] | SHA-256 por archivo [V] |
| Qué necesita | .NET Framework 4 + **XNA** en Windows [V en 1.4.5; **confirmar** en 1.4.6] | .NET (el panel ya baja el 10 portable) | .NET 8 (sin soporte); su script baja uno **sin verificar** [V] |
| Ejecutable | `TerrariaServer.exe` | `TShock.Server.exe` (ya funciona) | `dotnet tModLoader.dll -server` |
| Contraseña | `password=` en `serverconfig.txt` | `config.json` (ya funciona) | igual que Oficial [M] |

**Lo que esto resuelve:** cuando Steam actualice, el dueño puede pasar su
mundo a un server **Oficial** de la versión nueva y seguir jugando mientras
TShock se pone al día. Con eso se destrabaría hoy mismo la prueba real de
Terraria (Luis tiene 1.4.6).

## 3. Elegir la versión

| Tipo | De dónde sale la lista | Cómo se verifica |
|---|---|---|
| Oficial | La API de Re-Logic **solo lista la última** (`get/dedicated-servers-names` → `1461`) [V]. Pero las viejas **siguen bajando** por URL: 1461, 1458, 1457 y 1449 respondieron 200 [V]. → **lista fija en el código** | Re-Logic no publica hash. Propuesta: **medimos nosotros** el SHA-256 al agregar cada versión y lo fijamos en el código. No prueba que el primer zip sea bueno, pero sí detecta si después cambia (mismo criterio que con `TSHOCK` hoy) |
| TShock | Releases de GitHub; el asset dice para qué Terraria es (`…-for-Terraria-1.4.5.8-…`) [V] | `digest` SHA-256 de la API de GitHub [V] |
| tModLoader | Releases de GitHub: **estable** (mensual) y **preview** [V] | `digest` SHA-256 de la API de GitHub [V] |

**Lista fija vs. lista en vivo** (decisión D-T1 en §9):
- **Fija en el código** (como hoy): cada versión nueva pide una actualización
  del panel, pero cada una pasó por nuestras manos y se probó.
- **En vivo** (TShock y tModLoader): el panel lee GitHub y usa el hash que
  da GitHub. Sale versión nueva sin actualizar el panel, pero se ofrece algo
  que nunca probamos. El Oficial siempre sería fijo (no hay hash).

En la pantalla, cada opción muestra **la versión de Terraria** bien grande:
"Tus amigos necesitan Terraria **1.4.6.1**".

**Corrección (2026-11-29, captura de Luis):** Steam **no** deja bajar a
una versión reciente. En Propiedades → Betas de Terraria solo aparecen
1.3.0.8, 1.2.4.1, 1.1.2 y 1.0.6.1. Quien juega en Steam tiene siempre la más
nueva. Por eso, si el dueño elige una versión vieja, el panel **avisa** que
los jugadores de Steam no podrán entrar (sirve si todos la tienen, p. ej.
GOG sin actualizar, o para empezar ahí y subir después). Lo mismo vale para
TShock mientras no salga para la versión nueva.

## 4. Cambiar de versión o de tipo en una instancia que ya existe

| Cambio | Riesgo | Propuesta |
|---|---|---|
| Subir de versión (mismo tipo) | El mundo se convierte al formato nuevo y **ya no abre** en la versión vieja [M] | Permitido, con **copia del mundo** antes (`worlds/backup-<ver>-<fecha>`) |
| Bajar de versión | Un mundo guardado por una versión nueva **no abre** en una vieja [M] | Bloqueado, salvo restaurar la copia que se hizo al subir |
| Oficial ↔ TShock (misma versión) | Mismo formato de mundo; se pierden cuentas, permisos y regiones de TShock al pasar a Oficial | Permitido con aviso; la carpeta `tshock/` se conserva por si vuelve |
| Cualquiera → tModLoader | tModLoader guarda lo de los mods en un `.twld` al lado del mundo; además usa **otra versión** (1.4.4) | **No** en la primera etapa: crear instancia nueva e importar el `.wld` |

Nunca se actualiza solo. Si hay versión nueva, el panel lo **avisa** y el
dueño decide.

## 5. Archivos

- El programa de cada tipo/versión se baja una vez a `downloads/` (verificado)
  y se extrae en `instances/<id>/server/`, como hoy. `clean_program_files`
  conserva `worlds/`, `tshock/`, `ServerPlugins/`; para tModLoader se agregan
  `Mods/` y la config de mods.
- La instancia guarda `tipo` (el motor, D1) y `versión` en `instance.json`.
  Las de hoy quedan como `TShock · 6.2.1` sin migración.

## 6. Seguridad (lo mismo que ya rige, extendido)

- Toda descarga con tamaño y hash; si no coincide, se borra y no se usa.
- Extracción con `extract_safe` (sin salir de la carpeta, límite de entradas y tamaño).
- **No** se ejecuta ningún instalador ni script de terceros: ni el
  `TShock.Installer.exe` (ya se salta) ni el script de tModLoader que baja
  .NET sin verificar. El panel le pone su .NET verificado.
- Lista de comandos para la IA **por tipo**: el Oficial tiene menos comandos
  que TShock; tModLoader se cierra hasta revisar sus comandos.
- La contraseña nunca por línea de comandos (la ven otros procesos).
- Internet (playit): el candado de contraseña aplica igual a los tres tipos.

## 7. Qué hay que probar antes de escribir código

1. **Oficial 1.4.6.1 en esta PC:** ¿arranca sin XNA instalado aparte? (Luis
   tiene el juego, así que en su PC sí estará; hay que probarlo también en
   una carpeta "limpia" para saber qué le pasa a alguien sin el juego.)
2. Oficial: ¿la consola recibe comandos por tubería (UTF-16 como TShock o
   no)? ¿Qué línea dice "listo"? ¿`exit` apaga limpio?
3. Oficial: ¿respeta `password`, `port` y `maxplayers` del `serverconfig.txt`?
   (Lección de TShock: un ajuste sin verificar puede no aplicarse.)
4. Un mundo 1.4.5.8 abierto en 1.4.6.1: ¿se convierte?, ¿vuelve a abrir en 1.4.5.8?
5. tModLoader: ¿corre con nuestro .NET 10 + `DOTNET_ROLL_FORWARD=Major`?
6. El hash que midamos del zip Oficial, ¿da igual en dos descargas separadas?

### 7.1 Resultados con el Oficial 1.4.6.1 (2026-11-28)

Carpeta aislada (`scratch/terraria-oficial/`, ignorada por git), solo
`127.0.0.1` (`-ip 127.0.0.1 -noupnp`), contraseña de prueba al azar que no se
imprimió.

| # | Prueba | Resultado |
|---|---|---|
| 6 | Hash del zip en dos descargas | ✅ iguales: `terraria-server-1461.zip`, 57.392.309 bytes, SHA-256 `0fb586dfbf2bcee448612c90768648d89532eed6ab345aadbbb0829f9d447476`. 87 entradas, ninguna con ruta peligrosa; para Windows solo sirve `1461/Windows/` (9 archivos, `TerrariaServer.exe` **sin firma**) |
| 1 | ¿Pide XNA? | `TerrariaServer.exe` es .NET Framework 4.0 y referencia `Microsoft.Xna.Framework*`. En la PC de Luis **ya está** (lo instaló el juego). En una PC sin el juego: **pendiente** (no se puede probar aquí sin desinstalar) |
| 2 | Consola | Igual que TShock: comandos en **UTF-16LE** (en UTF-8 los ignora). "Listo" = `Server started` (~32 s creando un mundo chico; ~4 s con el mundo hecho). `exit` guarda y termina con código 0 |
| 2 | `exit` durante el arranque o la generación del mundo | ✅ 5/5 terminan solos (de 1 a 26 s, código 0): termina de generar y después sale. **No** se cuelga como TShock |
| 3 | `port` y `maxplayers` | ✅ escucha en `127.0.0.1:7792` (lo que dice el config) y responde "Player limit: 5"; con 5 conexiones abiertas rechaza la sexta con "server is full" |
| 3 | `password` | Sin confirmar: la 1.4.6 cambió el saludo de red (responde un paquete tipo 163 a cualquier versión) y no vale la pena imitarlo. **Se confirma con el juego de Luis** en la etapa 5.1 |
| — | Comandos de consola | `help` lista 22: `playing`, `exit`, `exit-nosave`, `save`, `kick`, `ban`, `password` (**muestra la contraseña**: va tapado y prohibido para la IA), `version`, `time`, `port`, `maxplayers`, `say`, `motd`, `dawn`/`noon`/`dusk`/`midnight`, `settle`, `seed`, `clear` |

### 7.2 Resultados con el Oficial 1.4.5.8 y el cambio de versión (2026-11-29)

Misma carpeta aislada (`scratch/terraria-1458/`), solo `127.0.0.1`, sin contraseña.

| # | Prueba | Resultado |
|---|---|---|
| 6 | Hash del zip en dos descargas | ✅ iguales: `terraria-server-1458.zip`, 46.415.317 bytes, SHA-256 `f513a4ac9789d34af766291ae217c9cd7d9472e13782a0e2b17512f70d7a8334`. 77 entradas, ninguna peligrosa; `1458/Windows/` trae 5 archivos (sin las DLL de red de la 1.4.6) |
| 2 | Consola y apagado | ✅ igual que la 1.4.6.1: `Server started` (~32 s creando un mundo chico), `exit` guarda y sale con código 0 |
| 4 | Mundo 1.4.5.8 abierto en 1.4.6.1 | ✅ abre (~4 s) y al guardar queda en el formato nuevo |
| 4 | Ese mundo, de vuelta en 1.4.5.8 | ❌ **no abre**: lo lista como `(LaterVersion)` y se queda en el **menú de elegir mundo**, esperando. En el panel se vería "Iniciando..." para siempre |
| 4 | Copia sin tocar, en 1.4.5.8 | ✅ abre: la copia antes de subir sirve para volver |
| — | Versión dentro del `.wld` | Los primeros 4 bytes (entero, little-endian) son la versión del juego que lo guardó, seguidos de la firma `relogic`: **326** = 1.4.5.8, **329** = 1.4.6.1. El panel puede leerla y **negarse a arrancar** un mundo más nuevo que su server (también sirve para TShock, que es 1.4.5.8) |

### 7.3 Resultados con tModLoader (2026-12-02)

Carpeta aislada (`scratch/tmodloader/`, ignorada por git), solo `127.0.0.1`
(`-ip 127.0.0.1 -noupnp`), `-nosteam`, sin contraseña, sin mods.

| # | Prueba | Resultado |
|---|---|---|
| — | Zip | ✅ `tModLoader.zip` **v2026.10.3.1** (estable, 2026-12-01), 61.168.136 bytes, SHA-256 `dea9c28d015997e2f6f4222f29112cf62d456d3be183b088421ef00bf30fd7d4` = el `digest` de GitHub. 1328 entradas, ninguna peligrosa. Pide `net8.0` (`tModLoader.runtimeconfig.json`) |
| 5 | ¿Corre con nuestro .NET 10 + `DOTNET_ROLL_FORWARD=Major`? | ❌ **No.** Se cae a los 13 s: `PlatformNotSupportedException: CoreCLR version 10.0.15 is not supported` (MonoMod, con el que tModLoader engancha el juego). Además **abre una ventana de error** de Windows aunque sea server |
| 5 | Con **.NET 8.0.34** portable | ✅ `dotnet-runtime-8.0.34-win-x64.zip`, 33.343.771 bytes, SHA-512 = el de `release-metadata/8.0/releases.json` de Microsoft. Arranca bien. **Ojo:** .NET 8 está fuera de soporte desde el 2026-11-10 (sin parches); es lo que exige tModLoader (su script oficial lo baja igual, con `DOTNET_ROLL_FORWARD=Disable`) |
| — | Arranque | `dotnet tModLoader.dll -server -nosteam -config <cfg> -tmlsavedirectory <dir> -savedirectory <dir>`, más `Libraries\Native\Windows` al frente del `PATH` (como su script). Es **Terraria 1.4.4.9** por dentro. "Listo" = `Server started` (~31 s creando un mundo chico, con `autocreate`) |
| — | Dónde escribe | Con esos dos argumentos, **nada** en `Documentos\My Games\Terraria` (comprobado antes y después): mods y ajustes van a `<dir>` (`Mods\enabled.json`, `favorites.json`); su log a `tModLoader-Logs\` junto al `.dll` |
| 2 | Consola | `exit` en **UTF-16LE** guarda y sale con código 0 en ~1 s. Muchas líneas de progreso al generar (el envío en paquetes de B8 lo aguanta). Avisos inofensivos: `Controlador no válido` (excepción que tModLoader atrapa) |
| 3 | `port` | ✅ escucha en `127.0.0.1:7795`, lo del config |
| — | RAM | ~820 MB ya listo (pico ~920 MB) con mundo chico y sin mods: el doble que el Oficial |
| — | Ventana de error | La abre el **propio server** (`MessageBox` dentro de `dotnet.exe`, comprobado por el dueño de la ventana) y lo deja **congelado** hasta que alguien la cierre (40 s vivo esperando; al cerrarla, sale). No hay argumento para quitarla (revisados los ~70 de `tModLoader.dll`). **Antes** de abrirla escribe el error en la consola: `tModLoader v… Fatal Error` / `An unexpected error occurred during tML startup` |
| 3 | `maxplayers` | ✅ con `maxplayers=2`, la tercera conexión recibe `CLI.ServerIsFull` |
| 3 | `password` | Sin confirmar: el saludo de red de tModLoader pide un texto de versión interno que no conseguimos imitar (rechaza `Terraria279` y `tModLoader v2026.10.3.1`). **Se confirma con el cliente de verdad**, como en el Oficial. La contraseña **no** aparece en la consola. → ✅ **Confirmado** por Luis con su cliente el 2026-12-03 (ver "Estado de la 5.3") |

Diseño que sale de esto: §8, "Diseño de la 5.3".

### 7.4 Bajar mods sin la app de Steam: SteamCMD (2026-12-04)

Pregunta de Luis: ¿hay un sitio oficial fuera de Steam? **No**: los mods de
tModLoader 1.4 se publican solo en Steam Workshop. Las páginas tipo
"Workshop Downloader" son de terceros y un mod **es código** (`.dll` que
corre en el server): descartadas. Probamos SteamCMD (herramienta oficial de
Valve), en `scratch/steamcmd/` (ignorada por git), sin tocar el Steam de Luis.

| Prueba | Resultado |
|---|---|
| Descarga | `steamcmd.zip` de `steamcdn-a.akamaihd.net`, 774.825 bytes, SHA-256 `7669b170dee42db8ee2273775ed7dfb2d173bdba1b849f70d2c7b379290bce13`. Trae solo `steamcmd.exe`, **firmado por Valve** (Authenticode válido) |
| Primer arranque | Se actualiza solo: baja 43.472 KB de Valve y ocupa ~160 MB |
| `+login anonymous +workshop_download_item 1281930 2563309347` (Magic Storage) | ✅ **Funciona sin cuenta**. Deja `steamapps/workshop/content/1281930/2563309347/<versión de tML>/MagicStorage.tmod` bajo `+force_install_dir` |
| ¿Mismo archivo que el de la app de Steam? | ✅ Las 4 carpetas de versión (2022.9, 2025.5, 2025.6, 2025.7) dan el **mismo SHA-256** |
| Dependencias | ❌ No las baja: SerousCommonLib (lo pide Magic Storage) hay que pedirlo aparte |

Para la 5.4 (sin diseñar): SteamCMD sirve como motor de descargas. Queda por
resolver: elegir la carpeta de versión correcta (la más alta que no pase la
versión de tModLoader del server), leer las dependencias (`modReferences`
en el `Info` del `.tmod`) y avisar si el mod es solo de cliente (`side`).
SteamCMD no publica un hash fijo (se actualiza solo): se confía en su firma
de Valve y en que Steam entrega los archivos por su propio canal.

## 8. Etapas propuestas

| Etapa | Qué | Prueba que la cierra |
|---|---|---|
| **5.1** ✅ | Tipo **Oficial**, con lista fija de versiones (empezando por 1.4.6.1 y 1.4.5.8) | Luis entra con su Terraria 1.4.6 a un server Oficial del panel, local ✅ y por playit (pendiente) |
| **5.2** ✅ | ~~Elegir versión al crear~~ (descartado: Steam no deja bajar, §3) + subir de versión con copia del mundo (Oficial; TShock tiene una sola versión) | Subir 1.4.5.8 → 1.4.6.1 con copia; bajar bloqueado; restaurar la copia ✅ |
| **5.3** ✅ | **tModLoader** (sin gestor de mods: los mods se ponen a mano en la carpeta) | Un amigo con tModLoader entra; un mod sencillo carga ✅ |
| **5.4** ✅ | Mods de tModLoader desde Steam Workshop (enlace → SteamCMD) | Bajar un mod con dependencia, activarlo, entrar y buscar actualizaciones ✅ |

Cada etapa con tests, mutaciones y prueba real, como las anteriores.

### Estado de la 5.1 (2026-11-29)

- **Hecho:** tipo Oficial 1.4.6.1 (motor `TerrariaOfficial`). Se elige al
  crear (TShock / Oficial); baja el zip de terraria.org verificado con el
  hash medido (§7.1), extrae solo `1461/Windows/` (sin `start-server.bat`),
  la contraseña va en `serverconfig.txt` y nunca en la línea de comandos. Lo
  que es solo de TShock (.NET, "mal" del mundo, modo Journey) no aparece.
  Por ahora 1.4.5.8 no está en la lista: entra con la 5.2.
- **Tests:** 189 PASS con módulos (1 FAIL ya conocido de Minecraft); 7/7
  mutaciones detectadas.
- **Prueba real (OK):** Luis creó y arrancó servers Oficiales desde el panel:
  descarga, instalación, mundo generado, `Server started`, puerto 7777 y
  apagado con el mundo guardado. La primera vez la consola se congeló en
  30.8 %: era un bug del panel (B8 en `AGENT_BRIDGE.md`), ya arreglado.
- **Contraseña (OK, 2026-11-29):** Luis entró con su Terraria 1.4.6.1 al
  server Oficial: el juego pidió la contraseña y entró con ella. Esto cierra
  la fila 3 de §7.1.
- **Falta:** entrar por playit.

### Estado de la 5.2 (2026-11-29)

- **Cambio al plan (Luis):** **no** se elige versión al crear. Steam
  actualiza el juego solo y no deja volver a versiones recientes (§3), así
  que un server nuevo sale siempre con la más nueva. Lo que sí queda:
  - **Subir de versión** (Ajustes → "Versión y copias de los mundos"): copia
    `server/worlds/` a `backups/terraria-<versión>-<fecha>/` y reinstala el
    programa de la versión nueva. Bajar está bloqueado.
  - **Restaurar una copia:** primero copia lo que hay (nada se pierde),
    deja solo los mundos de la copia y vuelve el server a la versión de la
    copia.
  - **Revisión del mundo al arrancar** (Oficial y TShock): si el `.wld` es
    de una versión más nueva que el server, no arranca y explica por qué (en
    vez de quedarse en el menú de mundos).
  - La lista fija tiene 1.4.6.1 y 1.4.5.8 (§7.2); código en
    `games/terraria/versions.rs` e `install.rs` (`OFFICIAL_RELEASES`).
- **Tests:** 198 PASS con módulos (1 FAIL ya conocido); mutaciones 9/9.
- **Prueba real (OK):** instancia "Prueba 5.2" en 1.4.5.8 (preparada a mano
  con el server verificado y un mundo de esa versión). Luis subió a 1.4.6.1,
  arrancó, restauró la copia y volvió a arrancar. Archivos revisados: copia
  previa en 326, copia de seguridad del restaurar en 329, mundo actual en
  326 y el programa de vuelta a 1.4.5.8.
- **TShock** no cambia de versión todavía (tiene una sola en el panel).

### Seguimiento: TShock para Terraria 1.4.6 (revisado 2026-11-29)

- **TShock:** la última sigue siendo **6.2.1** (Terraria 1.4.5.8, del
  2026-09-27). Sin commits desde esa fecha y sin ramas ni issues de 1.4.6.
- **OTAPI** (la librería sobre la que está hecho TShock, que va primero):
  **ya salió para 1.4.6.1** (paquete NuGet 3.3.15, 2026-11-25). Es la
  pieza que TShock necesita; la versión de TShock suele llegar después.
- Mientras tanto, para jugar con Steam (1.4.6.1): server **Oficial**.
- **Revisado de nuevo 2026-12-02:** sigue en 6.2.1, nada para 1.4.6.

### Diseño de la 5.3: tModLoader (2026-12-02, **aprobado**)

Sale de las pruebas de §7.3. Lo que **no** cambia: lista fija (D-T1), nada
de scripts de terceros (§6), contraseña nunca por línea de comandos.

**1. Motor nuevo `TModLoader`** (D1: el tipo sale del motor), tercera
opción al crear. `Variant::TModLoader`. Versión fija **v2026.10.3.1**
(estable) con su tamaño y SHA-256 (§7.3); las preview no se ofrecen. Por
dentro es Terraria **1.4.4.9**: la revisión del mundo al arrancar (5.2)
usa su número de mundo, así que un mundo de 1.4.5/1.4.6 **no** se puede
abrir (se explica antes de arrancar). Subir de versión: más adelante, con
la misma mecánica de copias de la 5.2.

**2. Segundo .NET portable: .NET 8.0.34** en `runtimes\dotnet\8.0.34`,
verificado con el SHA-512 de Microsoft (§7.3), al lado del 10 de TShock.
`install::dotnet_dir` pasa a recibir la versión. `DOTNET_ROLL_FORWARD=LatestPatch`:
con .NET 10 no corre, y `Disable` (lo que se diseñó primero) pide **justo**
la 8.0.0 y rechaza la 8.0.34 (se vio en la prueba real, ver "Estado de la 5.3").

**3. Instalación:** se extrae `tModLoader.zip` en `server\` **sin**
`LaunchUtils\` (trae `busybox64.exe` y `QuickEditDisable.exe`),
`DedicatedServerUtils\` ni los `.bat`/`.sh`: el panel nunca los ejecuta.
Al reinstalar se conservan `worlds\` y `tml\` (mods y su configuración).

**4. Arranque** (probado a mano en §7.3):

```text
<AppData>\runtimes\dotnet\8.0.34\dotnet.exe tModLoader.dll -server -nosteam
    -config serverconfig.txt -tmlsavedirectory server\tml -savedirectory server\tml -noupnp
DOTNET_ROOT=<ese .NET>  DOTNET_MULTILEVEL_LOOKUP=0  DOTNET_ROLL_FORWARD=LatestPatch
PATH=server\Libraries\Native\Windows;<PATH>
```

- `-tmlsavedirectory`/`-savedirectory`: así **nada** va a `Documentos`.
- Contraseña, puerto y jugadores en `serverconfig.txt`, como el Oficial.
- Consola: igual que los otros dos (`Server started`, `exit` en UTF-16LE).

**5. La ventana de error (lo nuevo en el runtime):** `ConsoleProfile`
gana `fatal_markers`. Si una línea los trae (`fatal error`, `an unexpected
error occurred during tml startup`), el runtime **mata** el server y lo
deja en "Error" con ese mensaje (en vez de quedar "Iniciando..." para
siempre detrás de una ventana que nadie ve). Va con su test en `runtime/`.
La ventana muere con el proceso.

**6. Matar procesos que quedaron solos** (p. ej. si el panel se cerró de
golpe): hoy se buscan por nombre **dentro de la carpeta de la instancia**,
pero aquí el proceso es `dotnet.exe`, que vive en `runtimes\`. Propuesta:
buscar `dotnet.exe` de **nuestro** .NET 8 cuyo directorio de trabajo sea el
`server\` de la instancia. **Pendiente** confirmar que se puede leer sin
mirar la línea de comandos (regla del workspace).

**7. Mods (sin gestor, D-T3):** botón "Carpeta de mods" que abre
`server\tml\Mods\`. Se ponen los `.tmod` a mano y se activan en
`enabled.json`, que el panel muestra como lista con casillas. El gestor
con Steam Workshop es la 5.4.

**8. Lo demás:**
- Log: `server\tModLoader-Logs\server.log` → `/logs` y la vista de logs
  funcionan (el Oficial no tiene). Contar jugadores: más adelante.
- Comandos para la IA: **cerrados** hasta revisar los de tModLoader (§6).
- Internet (playit): el mismo candado de contraseña.
- En la pantalla: "Tus amigos necesitan **tModLoader** (gratis en Steam)",
  Terraria 1.4.4.9, y que usa más RAM (~0,8 GB sin mods).

**Pasos:** 5.3a núcleo (motor, descargas, arranque, `fatal_markers`,
tests) → 5.3b pantalla (crear, carpeta y lista de mods) → **prueba real**:
Luis instala tModLoader en Steam y entra al server del panel, confirma la
contraseña, y un mod sencillo carga en los dos lados.

### Estado de la 5.3 (2026-12-03)

Hecho como en el diseño, con estos cambios:

- **Punto 2:** `DOTNET_ROLL_FORWARD=LatestPatch`, no `Disable`. El
  `runtimeconfig` de tModLoader pide la 8.0.0; con `Disable` .NET exige esa
  versión exacta y el primer arranque real falló con "You must install or
  update .NET" teniendo la 8.0.34 al lado. `LatestPatch` acepta parches de
  la 8.0 y nada más (la 10 sigue sin usarse). El test lo comprueba.
- **Punto 5:** `fatal_markers` compara la línea **entera** (`prefijo*sufijo`
  o solo prefijo), así un jugador no puede provocarlo por chat (sus líneas
  empiezan con `<nombre>`). El runtime mata el proceso y lo deja en
  "Error" con un aviso en la consola.
- **Punto 6:** no hizo falta nada nuevo: la búsqueda de procesos sueltos ya
  pide que el directorio de trabajo esté dentro de la instancia, así que
  buscar por nombre `dotnet` es seguro.
- **Mods en una pestaña propia** ("Mods", al lado de Ajustes), pedido de
  Luis en la prueba: no dentro de Ajustes.
- Ojo con los mods **solo de cliente** (`side = Client` en el `Info` del
  `.tmod`, p. ej. FancyHealthbar): el server no los usa. Y un mod puede
  necesitar otro (Magic Storage → SerousCommonLib): hay que poner los dos.
  Cuando la 5.4 baje mods, debe resolver dependencias y avisar del lado.
- Semillas especiales y "mal" del mundo: **ocultos** para tModLoader (no se
  confirmó que la 1.4.4.9 los lea del config).

**Prueba real (Luis, 2026-12-03, instancia `terramod1`):**

| Prueba | Resultado |
|---|---|
| Instalar (.NET 8 + tModLoader verificados) | ✅ |
| Arrancar | ✅ tras el cambio a `LatestPatch`: `Server started`, puerto 7777 |
| Entrar con el cliente tModLoader de Steam | ✅ `cPathz has joined` |
| Pide contraseña | ✅ |
| Chat en la consola del panel | ✅ |
| RAM con un jugador, sin mods | ✅ ~770 MB |
| Detener | ✅ `Saving before exit...`, proceso cerrado, puerto libre, mundo guardado (`.wld` + `.twld`) |
| Un mod carga en los dos lados | ✅ Magic Storage 0.7.0.11 + su librería SerousCommonLib 1.0.7 (copiados de su carpeta de Workshop, activados en la lista): el server los carga (`Adding Content: Magic Storage`) y el cliente los sincroniza al entrar (`Keep Alive During Mod Reload`) |
| La ventana de error dentro del panel | ⏳ sin probar en real (sí con tests) |


### Diseño de la 5.4: mods desde Steam Workshop (2026-12-04, **aprobado**)

Sale de §7.4 (SteamCMD baja mods sin cuenta, idénticos a los de Steam) y de
la prueba de la 5.3 (los mods se activan en la lista y el cliente los baja
del server al entrar). Lo que **no** cambia: la carpeta y la lista de la 5.3
siguen sirviendo para poner mods a mano.

**1. Agregar un mod:** se pega el **enlace** (o el número) del mod en
Workshop. El panel acepta solo `steamcommunity.com/sharedfiles/filedetails/?id=<número>`
o el número solo: nada de otras páginas. Buscador por nombre: más adelante
(la búsqueda de Steam pide una clave de API).

**2. Antes de bajar:** el panel pide a Steam el nombre, el autor, el
tamaño y la fecha (`GetPublishedFileDetails`, sin clave **[M]**) y
comprueba que el mod sea de tModLoader (app 1281930). Se muestran junto con
el aviso de riesgo (punto 6).

**3. Bajar:** con SteamCMD (`+login anonymous +workshop_download_item 1281930 <id>`).
SteamCMD se baja la primera vez (~45 MB con su actualización) y solo se usa
si `steamcmd.exe` trae la **firma de Valve** válida. Vive en
`%APPDATA%\AnvilCraftPanel\runtimes\steamcmd\`, y lo que baja en una carpeta
de trabajo aparte, nunca en el Steam del usuario.

**4. Instalar:** de las carpetas de versión que trae el mod se elige la
**más alta que no pase** la versión de tModLoader del server, y se copia
el `.tmod` a `server\tml\Mods\`. Del `Info` del `.tmod` (solo lectura,
sin ejecutar nada) se leen:
- `side`: si es **solo de cliente**, se avisa ("no hace nada en el
  server") y no se activa.
- `modReferences`: si falta un mod que necesita, se avisa: "Falta
  SerousCommonLib". Si Steam dice qué mod es **[M]**, botón para bajarlo;
  si no, hay que pegar su enlace.

**5. Actualizar:** botón "Buscar actualizaciones", solo con el server
**apagado**. Vuelve a bajar los mods de Workshop y dice cuáles cambiaron.
Antes de reemplazar, copia los mundos (como la 5.2): un mod nuevo puede
romper un mundo.

**6. Aviso de riesgo (pedido de Luis):** un mod es **código de otra
persona** que corre en la PC con los permisos del server.
- **Ya está** (2026-12-04) en la pestaña Mods de la 5.3, siempre a la
  vista: qué puede pasar (dañar archivos, virus, robar datos), qué hacer
  (solo Workshop, autores conocidos, muchas descargas, nunca páginas de
  terceros) y que AnvilFork no revisa los mods ni responde por ellos.
- En la 5.4, además: la **primera vez** que se instala un mod en una
  instancia, una casilla "Entiendo el riesgo" que hay que marcar para
  seguir. Se guarda por instancia.

**7. Lo demás:** el bridge de IA **no** puede instalar mods (comandos
cerrados, §6). Los mods instalados desde Workshop guardan su número en un
archivo del panel junto a la carpeta (no en `enabled.json`, que es de
tModLoader).

**Marcas [M] confirmadas (2026-12-04):**
- Detalles **sin clave**: ✅ `POST https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/`
  (`itemcount=1&publishedfileids[0]=<id>`) devuelve `title`, `consumer_app_id`
  (1281930 = tModLoader), `file_size`, `time_updated`, `subscriptions`,
  `banned`. **No** trae las dependencias.
- Dependencias: la API que las da (`IPublishedFileService/GetDetails`,
  `includechildren`) pide clave (**401** sin ella). La página pública del mod
  sí las lista (bloque `RequiredItems`: Magic Storage → 2908170107,
  SerousCommonLib), pero leer HTML es frágil. Entonces: la fuente segura es
  `modReferences` del `.tmod` ya bajado; la página solo sirve para **ofrecer**
  el botón "Bajar también" (y cada número que salga de ahí se revisa con la
  API: que sea de la app 1281930). Si la página no se entiende, se pide el
  enlace al usuario.
- Mostrar `subscriptions` y `time_updated` junto al aviso de riesgo ayuda a
  juzgar el mod ("muchas descargas"). Un mod con `banned` = 1 no se baja.

### Estado de la 5.4 (2026-12-05)

**Hecha y probada en real por Luis** (terramod1, server apagado y luego
encendido):

| Prueba | Resultado |
|---|---|
| Pegar el enlace de Magic Storage → Ver | ✅ Nombre, suscripciones (7,4 M), fecha y tamaño desde Steam |
| Casilla "Entiendo el riesgo" + Instalar (primera vez: baja SteamCMD) | ✅ Después de dos arreglos (abajo) |
| `MagicStorage.tmod` en `server\tml\Mods\`, **sin** activar | ✅ Le faltaba su librería |
| "Bajar también: … (SerousCommonLib)" | ✅ Se instaló y se activó solo (no le falta nada) |
| Activar Magic Storage, arrancar y entrar | ✅ El server carga los dos (`Adding Content`) y el cliente muestra "Configuración de Magic Storage en el Servidor" |
| "Buscar actualizaciones" con el server apagado | ✅ "Todos los mods de Workshop están al día" |

**Dos fallas de la firma de SteamCMD en la prueba real** (las dos fallaron
cerrado: no se ejecutó nada sin confirmar la firma):

1. **El PowerShell de Windows no podía revisar firmas.** El panel se abrió
   desde PowerShell 7 y heredó su `PSModulePath`; Windows PowerShell 5.1
   intentaba cargar el módulo `Microsoft.PowerShell.Security` de la 7 y
   fallaba (`CouldNotAutoloadMatchingModule`): salida vacía, "no firmado".
   Los tests no lo vieron porque solo probaban archivos que **deben**
   fallar. Arreglo: `powershell.exe` por ruta fija (`%WINDIR%\System32\...`)
   y **sin** `PSModulePath`. Test nuevo: un `.exe` de Microsoft da `Valid`
   (la llamada funciona) y aun así se rechaza (no es Valve); con la
   variable de la 7 heredada y sin el arreglo, el test falla.
2. **SteamCMD se actualiza y cambia de firmante.** El `.exe` del zip está
   firmado por `CN=Valve, O=Valve` (certificado viejo); el que deja la
   actualización, por `CN=Valve Corp., O=Valve Corp., L=Bellevue` (DigiCert,
   vence 2027-10-08). Se aceptan exactamente esos dos pares (CN primero y
   exacto, O del mismo firmante); "Valve Corp. Fake" o mezclas no pasan.

El aviso de error ahora dice qué contestó Windows (`Valid`, `NotSigned`,
`no answer`...) para poder diagnosticar sin trazas.

**Repaso de seguridad (2026-12-05, después de la prueba):** un mod de
Workshop no pisa a otro con el mismo nombre que vino de otro lado; "Buscar
actualizaciones" vuelve a consultar a Steam y rechaza si el enlace ahora trae
otro mod; el estado del server se mira otra vez después de bajar; y al
**importar** un ZIP de tModLoader los mods quedan apagados y el aviso de
riesgo se vuelve a pedir (probado en real). Ese mismo día Luis jugó con un
amigo por **playit** con los 3 mods (Magic Storage, SerousCommonLib y
ProximityTextChat): el cliente del amigo bajó los mods del server y el chat
por cercanía funcionó. El amigo perdió la conexión dos veces, ambas a los
78 s de entrar, y después quedó estable: sin causa encontrada en el log
del server (solo "Connection lost").

**Dónde queda todo:** SteamCMD en `%APPDATA%\AnvilCraftPanel\runtimes\steamcmd\`
(~160 MB después de actualizarse), lo que baja en `%APPDATA%\AnvilCraftPanel\workshop\`,
y la lista de mods de Workshop de cada instancia en
`server\tml\anvilcraft-workshop.json` (número de cada mod y si se aceptó el
riesgo; antes `anvilfork-workshop.json`, que se sigue leyendo y se renombra al guardar).

## 9. Decisiones para Luis

| # | Pregunta | Opciones | Recomendación |
|---|---|---|---|
| D-T1 | Lista de versiones de TShock/tModLoader | fija en el código · en vivo de GitHub | **Fija** (más segura; probamos cada una) |
| D-T2 | ¿Empezar por el Oficial (5.1)? | sí · otro orden | **Sí**: destraba la prueba con Terraria 1.4.6 ya |
| D-T3 | tModLoader, ¿entra en este plan? | sí, como 5.3 · más adelante | **Sí, como 5.3**, sin gestor de mods |
| D-T4 | Zip Oficial sin hash publicado | medirlo nosotros y fijarlo · no ofrecer Oficial | **Medirlo y fijarlo**, con un aviso en la pantalla de que Re-Logic no publica hash |

**Aprobado (2026-11-28, Luis):** las cuatro recomendaciones. Lista fija;
empezar por el Oficial; tModLoader como 5.3; el hash del Oficial lo medimos
y lo fijamos.

**Para la 5.3** (**aprobado** por Luis el 2026-12-02: D-T5 y D-T6 como se recomiendan):

| # | Pregunta | Opciones | Recomendación |
|---|---|---|---|
| D-T5 | tModLoader pide **.NET 8**, sin soporte de Microsoft desde 2026-11-10 | aceptarlo con aviso · no ofrecer tModLoader | **Aceptarlo** con aviso en la pantalla: es lo único con lo que corre (con .NET 10 no arranca, §7.3) y es lo que usan todos sus servers. Se cambia en cuanto tModLoader pase a uno nuevo |
| D-T6 | Mods en la 5.3 | carpeta + lista de activados · nada (solo el server) | **Carpeta + lista**: sin eso, tModLoader no tiene sentido; el gestor con Workshop queda para la 5.4 |

**Para la 5.4** (**aprobado** por Luis el 2026-12-04: D-T7 a D-T10 como se recomiendan):

| # | Decisión | Opciones | Recomendación |
|---|---|---|---|
| D-T7 | Cómo se agrega un mod | pegar enlace · buscador | **Pegar enlace**; buscador más adelante |
| D-T8 | Actualizar mods | con botón · solos al arrancar | **Con botón** y con copia de los mundos: un mod nuevo puede romper el mundo |
| D-T9 | SteamCMD | el panel lo baja la primera vez · el usuario lo instala | **El panel**, avisando el tamaño y solo con la firma de Valve |
| D-T10 | Aviso de riesgo | siempre a la vista + casilla la primera vez · solo a la vista | **Las dos**: el aviso ya está; la casilla, al instalar el primer mod |

## 10. Posibles añadidos (sin aprobar)

Analizados el 2026-11-29; **no** se hacen salvo que Luis lo pida.

### 10.1 Ofrecer más versiones del server oficial

- **Qué hay:** terraria.org deja bajar 27 versiones por la misma URL
  (`terraria-server-<ver>.zip`), consultadas con `HEAD`, sin descargar:
  1.4.1.2, 1.4.2.3, 1.4.3.1–1.4.3.6, 1.4.4.1–1.4.4.9, 1.4.5.0–1.4.5.8 y
  1.4.6.1 (42–57 MB). De la 1.3 y anteriores no hay nada en esa URL.
- **Por qué no ahora:** con Steam no sirven (el juego se actualiza solo y
  Betas no las ofrece, §3); las viejas pueden tener fallos ya corregidos y
  el server se puede abrir a internet con playit; Re-Logic no publica
  hashes, así que cada una pide dos descargas, medir el hash y la batería
  de pruebas; tModLoader y TShock traen su propio server.
- **Política que sí queda:** al salir una versión nueva se **agrega** a
  `OFFICIAL_RELEASES` y **no se quitan** las anteriores (restaurar una
  copia necesita que su versión siga en la lista).

### 10.2 Avisar cuando sale una versión nueva

La API de Re-Logic (`get/dedicated-servers-names`) dice cuál es la última.
El panel podría revisarla y avisar "salió Terraria X; esta versión del
panel todavía no la tiene". Solo aviso: nada se baja ni se instala solo.

## Fuentes (consultadas 2026-11-28)

- `https://terraria.org/api/get/dedicated-servers-names` (lista) y
  `https://terraria.org/api/download/pc-dedicated-server/terraria-server-<ver>.zip`
  (1461: 57.392.309 bytes; 1458: 46.415.317; 1457: 46.412.675; 1449: 44.628.067).
- `https://api.github.com/repos/Pryaxis/TShock/releases` (última: v6.2.1, 2026-09-27).
- `https://api.github.com/repos/tModLoader/tModLoader/releases` (estable
  v2026.09.3.1; preview v2026.10.2.3; `tModLoader.zip` 61.159.864 bytes con
  `digest` SHA-256). Existe una rama `1.4.5` sin versión estable.
