# AGENTS.md — AnvilCraft Panel

> **IA que estés leyendo esto:** este archivo explica cómo está armado el
> proyecto y qué reglas hay que respetar al cambiar código. Léelo antes de
> tocar algo. La documentación técnica vive en `docs/`.

## Qué es

App de escritorio (Tauri 2 + SvelteKit + Rust) para crear, gestionar y
monitorear servidores de juegos en la PC: **Minecraft** (Vanilla, Paper,
Purpur, Fabric, Forge, NeoForge, …) y **Terraria** (TShock, server oficial y
tModLoader). Reemplaza los `.bat` sueltos.

- Licencia GPL-3.0-only (antes MIT, hasta 2026-12-07). Idiomas de la interfaz: español e inglés (`src/lib/locales/`).
- Versión actual: ver `package.json` (se sube con `npm run version`, ver
  `docs/VERSIONING.md`).
- Historia: la 0.2.0 se desarrolló como un fork experimental (nombre en clave
  "AnvilFork") y volvió como AnvilCraft Panel. En `docs/` y en el `CHANGELOG.md`
  todavía aparecen "el fork" y sus etapas: es el registro de ese trabajo.

## Estado de las áreas

| Área | Estado | Documento |
|---|---|---|
| Multi-juego (núcleo genérico + Minecraft + Terraria) | Hecho | `docs/MULTI_JUEGO.md` |
| Terraria | En pausa: se espera feedback | `docs/TERRARIA_PENDIENTES.md` |
| NeoForge | Probado en uso real; mejoras M1–M7 propuestas | `docs/NEOFORGE_PRUEBA.md` |
| Internet (túneles con playit) | Módulo opcional | `docs/TUNELES.md` §8 |
| Bridge para IA | Módulo opcional | `docs/AGENT_BRIDGE.md`, `docs/AGENT_MCP.md` |
| Copias de mundos | Hecho (Terraria) | `docs/COPIAS_MUNDOS.md` |
| Networks de Minecraft (proxy Velocity + servidores) | Diseño; dummy de la interfaz solo local | `docs/NETWORK.md` |
| Visión general y problemas conocidos | — | `docs/REVISION_GENERAL.md` |

Cada área nueva empieza con un documento de diseño en `docs/` antes de codear.

## Estructura

```
.
├── src/                  # frontend SvelteKit (UI)
│   └── lib/modules/      # UI de los módulos opcionales (una carpeta por módulo)
├── src-tauri/            # app Tauri
│   ├── src/commands/     # commands de Tauri
│   ├── src/runtime/      # ÚNICA puerta a los procesos de los servidores (ver reglas)
│   ├── src/settings.rs   # ajustes de la app (settings.json); cada módulo su sección
│   ├── src/modules/      # MÓDULOS OPCIONALES (ver reglas)
│   │   ├── agent_bridge/ # API HTTP local para que una IA controle instancias
│   │   └── internet/     # pestaña Internet: túneles por proveedor (playit)
│   ├── src/games/minecraft/  # launch, parser de logs y loaders/ (Vanilla, Forge, Paper, ...)
│   └── src/games/terraria/   # instalación, versiones, Workshop, copias
├── docs/                 # documentación técnica
└── scripts/
```

## Stack

- **Tauri 2** — shell nativo en Rust
- **SvelteKit 2** — frontend (SPA, sin SSR)
- **Rust** — backend de la app
- **axum** — API HTTP local del bridge (solo con la feature `agent-bridge`)

## Datos de la app

Las instancias **no viven en este repo**: viven en `%APPDATA%\AnvilCraftPanel\`
(identificador `AnvilCraftPanel`).

| Qué | Dónde |
|---|---|
| Instancias | `instances\<id>\` (`instance.json` + el server) |
| Ajustes | `settings.json` (cada módulo en su sección) |
| Java portables | `runtimes\java\<versión>` — verificados con el SHA-256 de Adoptium/Azul, extracción con defensas (`src-tauri/src/download.rs`) |
| .NET portable (Terraria) | `runtimes\dotnet\<versión>`; tModLoader usa su propio .NET 8 |
| Descargas en caché (TShock, server oficial de Terraria) | `downloads\` — versiones y hashes fijos en `src-tauri/src/games/terraria/install.rs` |
| SteamCMD y mods de Workshop | `runtimes\steamcmd\` (firma de Valve comprobada **antes de cada uso**) y `workshop\` |
| Copias de mundos de Terraria | `instances\<id>\backups\` (fuera de `server\`: reinstalar no las toca) |

- **`instance.json` es compatible con la 0.1.x**: se lee y se guarda con las
  mismas claves (test `instance_json_viejo_se_lee_sin_perder_nada`). No romper eso.
- **Borrar una instancia** la manda a la Papelera de Windows, no la borra para siempre.
- **Al agregar una versión a `OFFICIAL_RELEASES` no se quitan las anteriores**
  (restaurar una copia necesita que su versión siga en la lista).

> ⚠️ **Si el panel se arranca desde una app empaquetada** (por ejemplo, la
> terminal de una app de escritorio MSIX), Windows puede **redirigir**
> `%APPDATA%` a la carpeta virtual de ese paquete. El panel funciona, pero el
> Explorador no ve esos datos. Para pruebas reales, arrancar
> `npm run tauri dev` desde una terminal normal de Windows.

## El Agent Bridge

Módulo opcional (`src-tauri/src/modules/agent_bridge/`) que expone el runtime
de instancias por HTTP en `127.0.0.1:8765`, para que un agente externo pueda
arrancar, detener y reiniciar instancias, mandar comandos, leer logs y seguir
la consola por SSE.

- **Solo existe** si se compila con `--features agent-bridge` (`npm run dev:bridge`).
  Los builds normales y los releases **no lo traen**.
- **Apagado por defecto**: se enciende en Ajustes → Control por IA, y cada
  instancia se permite una por una. Las demás son invisibles.
- **Seguridad**: token obligatorio (archivo en AppData, nunca se imprime),
  `Host` validado, pedidos de navegador rechazados. Detalle y riesgos que
  quedan: `docs/AGENT_BRIDGE.md` §2b. **Cualquier cambio al módulo debe
  mantener todos los controles de §2b y pasar C19-C25.**
- Documento único: `docs/AGENT_BRIDGE.md` (contrato, matriz de pruebas, bugs,
  bitácora). Pruebas: `scripts/probar-bridge.sh`. Al probar algo, actualizar la
  matriz (§3) y la bitácora (§6).

## Comandos

```bash
# App completa en desarrollo (desde la raíz del repo)
npm run tauri dev          # sin módulos opcionales
npm run dev:bridge         # con el módulo Agent Bridge
npm run dev:modulos        # con Agent Bridge + Internet (playit)

# Verificaciones
npm run check              # svelte-check
npm run translate:validate # locales completos
cd src-tauri && cargo test --lib --features agent-bridge
cd src-tauri && cargo test --lib --features "agent-bridge internet-playit"
```

## Reglas

- **Los procesos de los servidores solo se tocan a través de `src-tauri/src/runtime/`**
  (`InstanceRuntime`): arrancar, detener, reiniciar, mandar comandos, matar,
  consultar PID/uptime y suscribirse a eventos (`InstanceEvent`). Ni la UI
  (`commands/server.rs`, capa delgada) ni los módulos guardan `Child`, escriben
  estados en `instance.json` ni leen la consola por su cuenta. Si falta algo,
  se agrega al runtime con su test. RAM y CPU: `runtime.usage(id)`. La consola
  llega a la UI **en paquetes** (`server-logs`): nunca un evento por línea.
  **Nunca esperar ni hacer E/S lenta con el lock de procesos tomado** (ver B6
  en `docs/AGENT_BRIDGE.md`).
- **Módulos opcionales** (`src-tauri/src/modules/<id>/` + `src/lib/modules/<id>/`):
  1. Una carpeta por módulo, con un `mod.rs` que explica qué hace.
  2. **Solo usan la API pública del núcleo**: `crate::runtime` (incluye
     `runtime::helpers`), `crate::settings` y `crate::download`. El test
     `modules::tests::los_modulos_solo_usan_la_api_publica` falla si no.
  3. Feature de Cargo propia + interruptor en Ajustes, **apagado por defecto**.
  4. Su configuración va en su sección de `settings.json`, **nunca** en
     `instance.json`. Sus secretos, en un archivo aparte.
  5. Del núcleo solo tocan: el `pub mod` en `modules/mod.rs`, sus commands en
     `lib.rs` y una línea por pantalla en la UI.
- **Nombres y rutas que vienen de afuera** (frontend, ZIP, `plugin.yml`,
  `instance.json`) **nunca** se unen a una carpeta con `join` directo: usar
  `security::join_plain` (o `is_plain_file_name`). Lo que trae un ZIP importado
  pasa por `security::sanitize_imported_settings`. Tests en `security.rs`.
- **Todo lo que se descarga y se ejecuta se verifica** (SHA-256 fijo o firma),
  y se extrae con las defensas de `download.rs`.
- Después de tocar `runtime/` o `modules/`: `cargo test --lib --features agent-bridge`
  y `bash scripts/probar-bridge.sh "<instancia>" --peligrosas` con
  `npm run dev:bridge` abierto.
- **Fin de línea:** los archivos del repo usan CRLF. No editar con `sed -i` de
  Git Bash (lo cambia a LF sin avisar); usar Python en binario o el editor.
- **Nunca se commitean** `src-tauri/target/`, `node_modules/`, `.env` ni las
  llaves de firma de Tauri (`.tauri/signer.key`). Ya están en `.gitignore`.
- **Si moviste el proyecto de carpeta**, los `.rlib` de `tauri-build` guardan
  la ruta vieja y el build falla con `failed to read plugin permissions`. Fix:
  `cd src-tauri && cargo clean --package anvil-craft && cargo clean --package tauri-build --package tauri-codegen --package tauri-macros && cargo clean --package tauri-plugin-dialog --package tauri-plugin-opener --package tauri-plugin-process --package tauri-plugin-updater --package tauri-plugin-fs && cargo clean --package tauri-runtime --package tauri-runtime-wry`
  (o `cargo clean` completo).
- **Vite no vigila `src/lib/data/`** (ni `docs/`, `scripts/`, `*.md`): si
  cambias `icons.json` u otro dato de ahí, **reinicia** `npm run dev:*`.
  Íconos de Terraria: `scripts/generar-iconos-terraria.py` (dibujos propios;
  reglas en su encabezado).
