# Copias automáticas de los mundos

> **Estado (2026-12-06):** aprobado por Luis (D-C1 a D-C4, 2026-12-05) e
> implementado; ver §5. Pedido de Luis: "copias
> automáticas" (salió de "¿qué nos puede estar faltando?"). Ese mismo día
> se borró terramod1 desde el panel: el borrado es definitivo y las copias
> que había (dentro de la instancia) se fueron con ella.

## 1. Qué hay hoy

- `games/terraria/versions.rs` copia `server/worlds/` a
  `<instancia>/backups/terraria-<versión>-<fecha>/` **solo** al subir de
  versión (5.2) y al actualizar mods (5.4). Se pueden restaurar desde
  Ajustes → Versión.
- Los tres tipos de Terraria (Oficial, TShock, tModLoader) guardan sus
  mundos en `server/worlds/` (tModLoader suma un `.twld` por mundo).
- Borrar una instancia en el panel hace `remove_dir_all`: **no** pasa por
  la Papelera, y se lleva sus copias.
- Minecraft: no hay copias de ningún tipo.

## 2. Propuesta

**Cuándo:** cada vez que el server **se detiene bien** (queda en
"Detenido", no en "Error"). Terraria guarda el mundo al salir, así que la
copia es del mundo completo y quieto. Copiar con el server prendido puede
agarrar un `.wld` a medio escribir (el autosave): no se hace.

**Cuántas:** se guardan las **10 automáticas más nuevas**; la 11.ª borra
la más vieja. Las copias de "subir de versión" y "actualizar mods" **no**
cuentan ni se borran solas. Un mundo grande de Terraria pesa ~10-30 MB:
10 copias son ~100-300 MB por instancia.

**Dónde:** en la misma carpeta de copias (`backups/`), con un nombre que
las distingue (`auto-`), así se ven y se restauran igual que las otras.

**Solo si se jugó:** la copia se hace solo si en esa ejecución **entró al
menos un jugador** (línea `X has joined.` en la consola; el chat
`<nombre> …` no cuenta). Sin jugadores, la consola avisa "Nobody joined".
Además, si los archivos son idénticos a la última automática (mismo
SHA-256), no se copia otra vez.

**Si falla:** se avisa en la consola y la instancia queda "Detenido" igual:
una copia que falla no debe impedir apagar.

**Borrar una instancia:** pasa a la **Papelera de Windows** en vez de
borrarse para siempre (el texto de confirmación lo dice). Así, un borrado
por error se puede deshacer con todo y copias.

## 3. Decisiones para Luis

| # | Pregunta | Opciones | Recomendación |
|---|---|---|---|
| D-C1 | ¿Para qué juegos? | Terraria · Terraria + Minecraft | **Terraria primero.** Minecraft es otro formato (carpetas de varios cientos de MB, mundos del Nether y End) y pide su propio diseño |
| D-C2 | ¿Cuándo? | al detener · cada X horas con el server prendido · las dos | **Al detener**: siempre consistente y sin tocar el server prendido. Un server que corre días sin parar no tendría copias: si eso pasa, se agrega "cada X horas" después |
| D-C3 | ¿Cuántas? | 5 · 10 · 20 | **10** |
| D-C4 | ¿Borrar instancia a la Papelera? | sí · no (como hoy) | **Sí** |

## 4. Pruebas que lo cierran

- Tests: detener → hay copia; la 11.ª borra la más vieja automática y no
  toca las de versión; sin cambios no copia; detener con "Error" no copia;
  una copia que falla no cambia el estado.
- Real con Luis: jugar, detener, ver la copia en Ajustes → Versión,
  restaurarla; borrar una instancia de prueba y recuperarla de la Papelera.

## 5. Estado

- **2026-12-05:** implementado. Copia al detener bien (`after_clean_stop`
  del juego, antes de marcar "Detenido"), 10 automáticas (sufijo `-auto`),
  Ajustes → Copias de los mundos en los **tres** tipos (TShock y tModLoader
  solo restauran copias de su propia versión), borrar instancia →
  Papelera (`SHFileOperationW`).
- **2026-12-06, prueba real con T1 (TShock):** arrancar y detener dos veces
  sin entrar hizo **dos** copias distintas. Al cerrar, Terraria guarda el
  mundo igual (la hora avanza y rota sus `.bak`), así que la huella
  SHA-256 nunca coincide: arrancar y detener varias veces llenaba las 10
  copias con copias casi iguales. Cambio: copia **solo si entró alguien**
  (`GameStrategy::is_player_join`, el runtime lo anota al leer la
  consola).
- **2026-12-06, prueba repetida con Luis:** T2 (Oficial): tras jugar, una
  copia automática; restaurarla funcionó y dejó antes su copia de
  seguridad. Borrar T1 la mandó a la Papelera (recuperable). ✅

## 6. Minecraft (idea para algún día, no aprobada)

**2026-12-06:** Luis preguntó por qué Minecraft no tiene copias. No es un
fallo: D-C1 dejó "Terraria primero". Se analizó y Luis decidió **no
implementarlo por ahora** (puede ser muy pesado). Si algún día se hace,
pide su propio diseño (`docs/COPIAS_MINECRAFT.md`) con esto:

| Tema | Terraria | Minecraft |
|---|---|---|
| Qué copiar | `server/worlds/` (un `.wld` por mundo) | carpeta de `level-name` (`server.properties`, hoy `world`); en versiones viejas de Paper/Purpur, también `world_nether` y `world_the_end`. En 26.x todo va en `world/dimensions/` |
| Tamaño | 3-30 MB | cientos de MB a varios GB en un mundo jugado |
| Jugadores | `X has joined.` | `X joined the game` (el chat sale `<nombre> …`) |
| Restaurar | por versión de Terraria | una copia de versión más nueva no abre en una más vieja |

Lo que cambiaría respecto de Terraria: **comprimir en ZIP** (no carpetas
de GB), **menos copias o tope por tamaño** (p. ej. 5 o 5 GB), copiar
**solo si entró alguien**, ignorar `session.lock`, y la compresión puede
tardar (la instancia quedaría en "Deteniendo" ese rato, o hacerlo aparte).
El resto reutiliza `after_clean_stop` e `is_player_join`.
