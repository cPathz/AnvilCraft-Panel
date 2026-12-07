# Terraria: pendientes (en pausa)

> **Estado (2026-12-06):** Terraria queda **en pausa**. Lo hecho funciona y
> está probado (TShock, Oficial, tModLoader, mods de Workshop, copias
> automáticas, íconos). Luis no juega Terraria seguido: lo que sigue
> depende de que **jugadores reales** lo usen y den su opinión. Mientras
> tanto el trabajo pasa a Minecraft.
>
> Al retomar: leer esta lista primero. Detalle de cada tema en
> `docs/TERRARIA_TIPOS.md`, `docs/TERRARIA_SERVIDOR.md` y
> `docs/COPIAS_MUNDOS.md`.

## 1. Pedir feedback a jugadores

Lo que conviene preguntarles a quienes jueguen en un server del panel:

| Tema | Pregunta | Por qué |
|---|---|---|
| Conexión | ¿Se te desconectó? ¿Cuándo (a cuántos segundos/minutos de entrar)? | Un amigo de Luis perdió la conexión **dos veces a los 78 s** de entrar por playit (2026-12-05) y después quedó estable. Sin causa en el log del server (solo "Connection lost") |
| Mods (tModLoader) | ¿Bajaron solos los mods al entrar? ¿Algún mod falló o no se pudo configurar? | Solo se probó con 3 mods (Magic Storage, SerousCommonLib, ProximityTextChat) |
| Tipos de server | ¿Cuál usaron (TShock, Oficial, tModLoader) y qué les faltó? | Elegir dónde invertir |
| Copias | ¿Hizo falta restaurar un mundo? ¿Se entendió el botón? | Las copias automáticas son nuevas (2026-12-06) |
| Íconos | ¿Se reconocen? ¿Falta algún tema? | 82 íconos propios; se agregan más con el script |
| Versiones | ¿Les pidió el juego una versión que el panel no tenía? | La lista de versiones es fija (D-T1) |

## 2. Pendientes técnicos (sin hacer)

| # | Qué | Dónde está el detalle | Notas |
|---|---|---|---|
| T-1 | Probar **en real** la ventana de error de tModLoader (el panel debe matar el proceso y dejarlo en "Error") | `TERRARIA_TIPOS.md` §8, "Estado de la 5.3" (punto 5) | Probado solo con tests |
| T-2 | Investigar las desconexiones a los 78 s | `TERRARIA_TIPOS.md`, "Estado de la 5.4" | Necesita repetirlo con un jugador (§1) |
| T-3 | Entrar por **playit** a un server **Oficial** | `TERRARIA_TIPOS.md`, "Estado de la 5.1" ("Falta") | TShock y tModLoader ya se probaron por playit |
| T-4 | Botón para **quitar un mod** de Workshop | — | Hoy se instalan, activan, desactivan y actualizan; borrar no |
| T-5 | Matar procesos sueltos de tModLoader (`dotnet.exe` en `runtimes\`) si el panel se cerró de golpe | `TERRARIA_TIPOS.md` §8, punto 6 | Pendiente confirmar cómo identificarlo sin leer la línea de comandos |
| T-6 | Al salir una versión nueva de Terraria/TShock/tModLoader: agregarla (sin quitar las viejas) | `AGENTS.md` (instancias), `TERRARIA_TIPOS.md` §10.1 | Re-Logic no publica hash: medirlo |

## 3. Ideas sin aprobar

- Más versiones del server oficial y aviso de versión nueva:
  `TERRARIA_TIPOS.md` §10.
- Copias de los mundos de Minecraft: `COPIAS_MUNDOS.md` §6 (Luis decidió no
  hacerlo por ahora: puede ser pesado).

## 4. Detalle menor

- Hay una copia vieja de las instancias `of1`, `prueba-52` y `t1` (del
  2026-11-29) en la carpeta virtual de la app de Claude
  (`%LOCALAPPDATA%\Packages\Claude_*\LocalCache\Roaming\AnvilFork\`): la creó un
  panel arrancado desde Claude. El panel actual usa la carpeta real. No
  molesta, pero al revisar instancias desde Claude Code pueden verse datos
  de esa copia (pasó el 2026-12-06 con `t1`).
