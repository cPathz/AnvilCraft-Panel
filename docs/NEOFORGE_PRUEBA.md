# Prueba con NeoForge: aprendizajes y mejoras propuestas

> **Fecha:** 2026-12-06. **Instancia:** `as` ("Neoforge Test1"), NeoForge
> 26.3.0.119 sobre Minecraft 26.3. Prueba real: Luis jugando dentro.
> **Estado de las mejoras (§7):** propuestas, **sin aprobar**. Ninguna se
> programa sin el OK de Luis.

## 1. Qué se probó

| Mod | Versión | Lado | Para qué |
|---|---|---|---|
| Just Enough Items (JEI) | 31.24.0.132 | cliente + server | Ver recetas |
| MezzConfig | 0.7.1 (`-standalone.jar`) | cliente + server | Librería **obligatoria** de JEI |
| Easy NPC: Core | 7.21.0 | cliente + server | NPC con diálogos, comercio y combate |
| Easy NPC: Config UI | 7.21.0 | cliente + server | Ventana de edición (exige Core) |
| WorldEdit | 7.4.6 | server (cliente opcional) | Editar terreno con el hacha de madera |
| LuckPerms | 5.5.87 (NeoForge) | solo server | Permisos por grupos |

Resultado: el server arrancó con los 6 (más `WorldEditCUI Protocol`, que trae
WorldEdit) y Luis entró y usó los NPC, JEI y WorldEdit sin errores.

## 2. Consola

- NeoForge (y Forge moderno) usa el `log4j2.xml` de FancyModLoader:
  `[HH:MM:SS] [hilo/NIVEL] [logger/marcador]: mensaje`. Purpur usa
  `[HH:MM:SS NIVEL]: ...` y Vanilla `[HH:MM:SS] [hilo/NIVEL]: ...`.
- El lector (`games/minecraft/parser`) no conocía ese formato: las líneas
  quedaban con nivel desconocido y la pestaña **Errores** no contaba los
  WARN/ERROR. **Arreglado** (`try_pattern_forge`, commit `cc84fc0`). El
  origen sale como "plugin": `None` para Minecraft/Mojang; si no, el último
  nombre del logger (`ModFileParser`, `luckperms`...).
- El archivo `logs/latest.log` usa otro formato (`[06dic2026 13:26:43.630]
  [hilo/NIVEL] [clase/]`); es el que se leyó para revisar las pruebas.
- **Avisos que salen siempre y no son problema** (vistos en esta prueba):

| Aviso | Mod | Por qué no importa |
|---|---|---|
| `Reference map 'easy_npc.refmap.json' ... could not be read` | Easy NPC | El propio mensaje dice que se puede ignorar |
| `[Debug Manager] ... from ALL to INFO` | Easy NPC | El mod baja su propio nivel de log |
| `Found status: AHEAD` | WorldEdit | Compilación más nueva que la publicada |
| `Can't keep up! ... ~2000ms` una vez al entrar | Minecraft | El server salía de la pausa por estar vacío 60 s |
| `handleDisconnection() called twice` | Minecraft | Sigue a un rechazo de conexión (cliente sin los mods) |
| `Player ... standing on air - force-sending blocks below` | Minecraft | Informativo; aparece al editar bajo los pies con WorldEdit o volar |

## 3. Mods

1. **Metadatos de NeoForge:** `META-INF/neoforge.mods.toml`, no
   `META-INF/mods.toml` (Forge). El panel solo buscaba el de Forge y rechazaba
   los mods como "No es un complemento válido". **Arreglado** (`6604d77`).
2. **Jar-in-jar:** `mezz_config-...-standalone.jar` solo trae
   `META-INF/jarjar/metadata.json` y el mod real adentro. El panel ahora lee
   el `.jar` interno en memoria (un nivel, solo `META-INF/jarjar/`, máx.
   64 MB). **Arreglado** (`6604d77`).
3. **Dependencias:** el `neoforge.mods.toml` declara las obligatorias
   (`[[dependencies.<modId>]]` con `type="required"`). JEI exige
   `mezz_config`; Config UI exige Easy NPC Core. Si falta una, NeoForge no
   arranca. El panel hoy **no lo avisa** (mejora M1).
4. **Lado:** cliente, server o ambos. Si el cliente no tiene los mods de ambos
   lados, el server lo rechaza: `Incompatible client! Please use NeoForge...`
   (pasó 2 veces). El `.toml` lo insinúa (`side=`, `displayTest`) y Modrinth
   lo dice (`client_side`/`server_side`). Mejora M2.
5. **"Bundle" no es "todo en uno":** el bundle de Easy NPC en Modrinth **no
   trae** Core ni Config UI; solo los declara como dependencias para que un
   launcher los baje. Instalado a mano hay que bajar Core + Config UI.
6. **Loader:** plugins de Paper/Spigot (MythicMobs) y mods solo Fabric
   (Axiom) no sirven en NeoForge. Siempre filtrar por versión **y** loader.
7. **Fuente confiable:** la API pública de Modrinth
   (`api.modrinth.com/v2/project/<slug>/version?loaders=["neoforge"]&game_versions=["26.3"]`)
   da versión exacta, nombre de archivo, fecha y dependencias. La web de
   CurseForge se resistió a las búsquedas. Mejora M4.
8. **Revisar antes de instalar:** JEI, MezzConfig y Easy NPC se revisaron por
   dentro (versión, loader, dependencias) antes de copiarlos. WorldEdit y
   LuckPerms no; salió bien, pero el hábito es lo que evita sorpresas.

## 4. Permisos

- Sin LuckPerms solo existe "op o no op". Con LuckPerms, NeoForge usa
  `luckperms:permission_handler` (se ve en el log) y Easy NPC y WorldEdit
  consultan permisos por nodo (`worldedit.*`, ...).
- Algunos presets de Easy NPC piden **creativo** además de op
  (`DEFAULT_PRESET_IMPORT`).
- `/lp editor` sube la configuración de permisos (nombres de grupos y
  jugadores, sin contraseñas) a la web de LuckPerms: avisar antes de usarlo.

## 5. Comandos

- Hay comandos **de cliente**: `/easy_npc preset_browser` está en Config UI
  (`configui/commands/PresetBrowserCommand`), no en el server. Si el cliente
  no tiene la misma versión, el server responde "Argumento incorrecto".
- Los presets llevan carpeta: `humanoid/translator`,
  `fairy/one_wish_companion`. Inventar el nombre falla
  (`Rejected preset minecraft:stone_or_dirt_supplier ... INVALID_RESOURCE`).
  **Tab** da los nombres exactos.
- Las wikis describen la **última** versión; puede no ser la instalada. Ante
  la duda, se miran las clases y textos del `.jar` instalado (así se confirmó
  que `preset_browser` existía en 7.21.0).
- Minecraft no escribe en el log los comandos de los jugadores: desde la
  consola no se puede saber si un `/data` funcionó.

## 6. Presets y formato de nombres

- Los presets son la forma más rápida de aprender un mod: importar, abrir con
  la varita (Shift + clic derecho), copiar la idea.
- Desde Minecraft 1.21.5 los nombres con formato en NBT son un compuesto SNBT
  (`CustomName:{translate:"...",color:"#FF0000"}`), ya no un texto JSON
  entre comillas. El preset "Translator" de Easy NPC 7.21.0 trae el formato
  viejo y el nombre sale como JSON. Es un fallo del mod; Luis lo resolvió
  renombrando con la varita.

## 7. Mejoras propuestas para el panel

Ordenadas por utilidad / esfuerzo. Ninguna aprobada todavía.

| # | Mejora | Qué resuelve | Esfuerzo | Riesgo |
|---|---|---|---|---|
| **M1** | **Avisar dependencias faltantes** al instalar y en la lista de mods: leer `[[dependencies.*]]` (`type="required"`, menos `minecraft`/`neoforge`) y comparar con los `modId` instalados. "JEI necesita `mezz_config` (no instalado)". | El server que no arranca por un mod faltante; se ve **antes** de reiniciar | Bajo: el `.toml` ya se lee | Bajo (solo lectura) |
| **M2** | **Mostrar el lado** de cada mod (cliente / server / ambos) | El "Incompatible client" y saber qué mandar a los jugadores | Bajo-medio: el `.toml` da pistas; exacto con Modrinth | Bajo |
| **M3** | **Lista para jugadores:** botón "mods que necesita el cliente" que copie los nombres (o un zip con esos `.jar`) | Que los amigos entren sin prueba y error | Medio (depende de M2) | Bajo |
| **M4** | **Buscador de Modrinth** dentro de Mods: filtra por la versión y loader de la instancia, muestra dependencias y baja con el hash SHA-512 que publica Modrinth | Bajar la versión correcta sin salir del panel | Alto | Medio: descarga externa; usar `crate::download` (hash, HTTPS, tamaño máx.) |
| **M5** | **Avisos conocidos:** lista de WARN inofensivos (tabla §2) que no suman en la pestaña Errores, o salen en gris | El contador "9 errores" que asusta | Bajo | Bajo, si la lista es explícita y corta |
| **M6** | **Mod ID y versión de Minecraft** en el detalle del mod (leídos del `.toml`); aviso si el mod pide otra versión de MC o de NeoForge | Instalar un mod de 26.2 en 26.3 | Bajo | Bajo |
| **M7** | Separar NEOFG 1 del Formato 3 cuando haga falta (mostrar el origen/mod de cada línea, colores por mod) | Hoy NEOFG 1 es una copia exacta del Formato 3 | Medio | Bajo |

**Sugerencia de orden:** M1 → M6 → M5 → M2 → M3. M4 es la más grande y
merece su propio documento de diseño (descargas externas = seguridad).
