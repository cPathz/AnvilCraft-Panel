# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Added
- **Página web de AnvilCraft activa:** https://anvilcraft.corpmore.com/
  (enlazada en el README).
- **Diseño de networks de Minecraft** (proxy Velocity + varios servidores):
  `docs/NETWORK.md`. Solo diseño; el dummy de la interfaz no está en el repo.

### Pendiente
- **Título de la ventana:** al arrancar, la consola muestra
  `Refined title failed: window.set_title not allowed` porque falta el
  permiso `core:window:allow-set-title` en `src-tauri/capabilities/default.json`
  (viene desde la 0.2.0). Sin efecto visible en la versión normal: el título
  sale de la configuración. Solo la versión de Microsoft Store pierde su título
  propio. Arreglo: agregar ese permiso (una línea).
- **Networks:** que Luis revise el dummy y decidir las fases (ver
  `docs/NETWORK.md` §7).

## 0.2.3 — 2026-12-09

- Linux: la ventana ya no sale en blanco con GPUs Intel viejas (Wayland).
- Linux: el medidor de RAM ya no marca de más.
- Linux: si la página falla, la app se cierra en vez de quedar colgada.

### Fixed (Linux)
- **Medidor de RAM inflado** (la T440p mostraba 72.7 GB con 15.5 GB de RAM):
  en Linux `sysinfo` lista cada hilo de Java como un proceso hijo con la
  memoria de todo el proceso, y el medidor los sumaba (RAM x cantidad de
  hilos). Ahora no se piden los hilos y, si aparecen, no se cuentan
  (`runtime/usage.rs`, test `no_suma_los_hilos_como_procesos`). También
  inflaba la CPU. Pendiente de confirmar en la laptop.
- **Ventana en blanco con GPU Intel vieja (Haswell) en Wayland**, que la
  0.2.2 no cubría. Dos causas:
  1. El arreglo de la 0.2.2 (`LD_PRELOAD` de la `libwayland` del sistema) se
     quitaba enseguida, así que el proceso que dibuja la página
     (`WebKitWebProcess`) no la heredaba. Ahora se deja puesta y solo se les
     quita a los programas que lanza la app (Java, playit, `xdg-open`).
  2. La composición por GPU de WebKit deja la ventana en blanco sin ningún
     error en esas GPUs. Ahora la app pone
     `WEBKIT_DISABLE_COMPOSITING_MODE=1` al arrancar en Linux (si el usuario
     no la puso ya). Para volver a usar la GPU: `ANVILCRAFT_GPU_COMPOSITING=1`.
- **Proceso colgado si muere la página** (`EGL_BAD_PARAMETER. Aborting...`):
  sin servidores corriendo, la app ahora se cierra por completo; con
  servidores, recarga la página (hasta 3 veces en 2 min) y si sigue muriendo
  los detiene en orden y se cierra (`webview_guard.rs`).
  **Probado** en la T440p (Intel HD 4600 Haswell, CachyOS, KDE Wayland) con
  el AppImage, sin variables de entorno: se ve bien en dos arranques
  seguidos, imprime el aviso de `WEBKIT_DISABLE_COMPOSITING_MODE=1` y al
  cerrarla no queda ningún proceso. Sin probar todavía: el `.deb` y
  `ANVILCRAFT_GPU_COMPOSITING=1`.

### Changed
- **Nombres internos de "AnvilFork" a "AnvilCraft"** (el proyecto sigue la
  línea principal AnvilCraft Panel): carpetas temporales de los tests, canal
  local de playit en Windows (`anvilcraft-playit-<PID>`) y variables
  `ANVILCRAFT_SIGNED_FILE` / `ANVILCRAFT_ZIPS`. Nada visible para el usuario.
- **Registro de mods de Workshop:** ahora `anvilcraft-workshop.json`. El
  viejo `anvilfork-workshop.json` se sigue leyendo si no hay uno nuevo y se
  borra al guardar (también al importar un ZIP que lo traiga: el aviso de
  riesgo se vuelve a pedir igual). Tests nuevos para los tres casos.
- **Preferencias de la interfaz** (orden de addons, filtro de la galería):
  claves `anvilcraft.*`; se lee la `anvilfork.*` si no hay nueva y se borra
  al guardar.

## 0.2.2 — 2026-12-07

Arreglos de Linux: AppImage en Wayland, aviso para el .deb, entorno limpio
para los programas que abre el AppImage, Forge con Java portátil y playit
para Linux (módulo opcional).

### Fixed (Linux, pendiente de probar en la laptop con CachyOS)
- **AppImage en blanco en Wayland** (`EGL_BAD_PARAMETER` con Mesa nuevo):
  al arrancar como AppImage en Wayland, la app se relanza una vez con
  `LD_PRELOAD` de la `libwayland-client` del sistema (el mismo arreglo que
  funcionó a mano). Se hace en tiempo de ejecución (`wayland_fix.rs`), sin
  tocar el AppImage, para que la firma del actualizador siga valiendo. No
  actúa fuera de AppImage, en X11 ni con `GDK_BACKEND=x11`, y los procesos
  hijos (Java, TShock, playit) no heredan el `LD_PRELOAD`.
- **Actualizar con el `.deb` fallaba con "Permiso denegado"**: ahora la app
  detecta que está instalada como paquete del sistema (canal `linux-system`)
  y, cuando hay versión nueva, lo explica y ofrece "Abrir descargas" en vez
  de intentar reemplazarse.
- **El arreglo de Wayland no se habría activado nunca**: el AppRun del
  AppImage pone siempre `GDK_BACKEND=x11`, y la primera versión del arreglo
  se saltaba en ese caso. Ahora solo mira si la sesión es Wayland.
- **Los programas que abre el AppImage heredaban sus bibliotecas**: Java,
  playit y el explorador de archivos (`xdg-open`, botón "Carpeta") recibían
  `LD_LIBRARY_PATH`, `PATH`, `GTK_PATH`… apuntando dentro del AppImage
  (Ubuntu 22.04). Ahora se les quitan esas rutas (`host_env.rs`).
- **Importar un instalador de Forge usaba `java` del sistema**: en Linux sin
  Java instalado fallaba aunque hubiera Java portátil. Ahora usa el Java de
  la app primero, como el resto de instaladores.


### Added
- **Túnel playit en Linux x86_64** (módulo opcional `internet-playit`, que
  todavía no entra en los builds publicados): se baja `playit-linux-amd64`
  (es `playitd` estático; tamaño y SHA-256 medidos el 2026-12-07), se le da
  permiso de ejecución, y el canal local es un socket en archivo dentro de
  `/run/user/<uid>` (nunca uno abstracto, que playitd no protege). En
  sistemas sin agente (macOS, ARM) el módulo no se ofrece. TUNELES §11.
- **Linux: los procesos auxiliares mueren con el panel** (`PR_SET_PDEATHSIG`
  desde un hilo propio), como el "job" de Windows: un túnel no queda abierto
  si el panel se cierra de golpe.

### Pendiente en Linux (sin arreglar)
- **Túnel playit**: falta probarlo en la laptop (necesita un build con
  `--features internet-playit`).
- **Terraria** (oficial, TShock, tModLoader): solo se instala la versión de
  Windows. Hay que ocultarlo en Linux o soportar los paquetes de Linux.
- **Borrar instancia** en Linux es definitivo (no va a la papelera).

## 0.2.1 — 2026-12-07

Primera versión que se instala sola desde la app (actualizador de la 0.2.0).

**Probado en uso real el 2026-12-07** (laptop con CachyOS/Arch, Wayland):
- Actualizador: la 0.2.0 en **AppImage** encontró la 0.2.1, la bajó, validó
  la firma y se reemplazó sola. Con el **.deb** falla con "Permiso denegado
  (os error 13)" en `/usr/bin`: la app no puede reemplazar un programa
  instalado en el sistema (pendiente: avisar en vez de intentar).
- Java portátil: "Descargar Java" (Adoptium, `.tar.gz`) funcionó y el server
  de Minecraft arrancó con ese Java.
- Pendiente: el AppImage abre en blanco (`EGL_BAD_PARAMETER`) en Wayland con
  Mesa nuevo, porque trae su propia `libwayland-client` (de Ubuntu 22.04). En
  esa laptop se resolvió con `LD_PRELOAD` de las librerías del sistema; hay
  que arreglarlo en el build.

### Fixed (Linux, probado en uso real el 2026-12-07)
- **Java portátil no se descargaba en Linux** ("Adoptium has no matching
  Java package"): solo se aceptaba `.zip`, y Adoptium/Azul publican Java para
  Linux y macOS como `.tar.gz`. Ahora se acepta `.tar.gz` y se extrae con las
  mismas defensas que el zip (`download::extract_safe_targz`): nada fuera de
  la carpeta, límites de entradas y tamaño, se conserva el bit de ejecución
  (sin setuid/setgid), enlaces simbólicos solo si apuntan dentro (los JRE los
  traen en `legal/`), enlaces duros y tipos especiales rechazados.
- **Sin Java, el error no lo decía**: "No such file or directory". Ahora el
  runtime devuelve `ProgramNotFound` y la UI muestra "No se encontró Java…
  instálalo o descarga un Java portátil".

## 0.2.0 — 2026-12-07

Nueva etapa de AnvilCraft Panel: multi-juego (Minecraft + Terraria), túneles,
copias de mundos, bridge para IA y muchas correcciones. Se desarrolló como un
fork experimental (nombre en clave "AnvilFork", desde 2026-11-18) y vuelve a
publicarse como AnvilCraft Panel en un repo nuevo, con historial limpio. Las
entradas de abajo son el registro de ese desarrollo.

- La app vuelve a llamarse **AnvilCraft Panel** y a usar
  `%APPDATA%/AnvilCraftPanel` (lee y guarda las instancias de la 0.1.x sin
  cambiar su formato), el bridge en 8765 y el dev server en 1420.
- **Actualizador activo** con una **clave de firma nueva** (la de la 0.1.x
  no tiene contraseña conocida). El build firma los instaladores con los
  secretos `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)` y sube `latest.json` al
  Release; la app lo busca en `releases/latest/download/latest.json` (solo
  cuenta el Release publicado más nuevo, no borradores ni pre-releases).
  Quien tenga la 0.1.x ve el aviso pero no puede instalarla desde la app
  (firma distinta): tiene que bajar la 0.2.0 a mano una vez. Comprobado el
  2026-12-07: la 0.2.0 instalada consulta `latest.json` y dice "ya tienes la
  última versión". Falta probar una actualización real (con la 0.2.1).
  `UPDATER_ENABLED` en `SettingsView.svelte` apaga el botón si hiciera falta.
- **Licencia: de MIT a GPL-3.0-only** (2026-12-07). Las versiones publicadas
  antes de esa fecha siguen bajo MIT. El nombre y el logo no los cubre la licencia.
- README reescrito (funciones reales, instalación Windows/Linux, capturas en
  `docs/img/`); la portada dice "Minecraft y Terraria".
- **Compilación automática** (`.github/workflows/release.yml`): Windows
  (instalador NSIS) y Linux (AppImage + .deb, en Ubuntu 22.04 para que corra
  también en distros más viejas). Manual o con tag `v*` (Release en borrador).
  Primera corrida OK el 2026-12-07 (16 min, sin caché). Es la primera vez que
  la app compila en Linux: el AppImage todavía no se probó en uso real.

### Security (descargas de Java verificadas, 2026-11-22)
- Las descargas de Java (Ajustes de la instancia → Java Portátil) ahora se
  **verifican**: Adoptium publica el SHA-256 y el tamaño de cada zip en su
  API `assets` (`package.checksum`/`size`); Azul, en el detalle de cada
  paquete (`/metadata/v1/zulu/packages/<uuid>`: `sha256_hash`/`size`). Se
  baja a un temporal y, si el SHA-256 no coincide, se borra y **no se usa**.
  Sin checksum publicado, no se baja. Solo se aceptan zips por HTTPS desde
  `github.com` (Adoptium) y `cdn.azul.com` (Azul), y como mucho 500 MB.
- La extracción ya no usa `archive.extract` directo: revisa **todas** las
  entradas antes de escribir (nada fuera de la carpeta, nada de `..`, `:` ni
  enlaces), con límite de entradas (20 000) y de tamaño (1 GB, contando lo
  escrito de verdad), en una carpeta temporal (`runtimes/.tmp-java/`, fuera
  de donde se buscan los `java.exe`) que solo reemplaza la instalación si
  trae `java.exe`. Un intento fallido deja el Java anterior intacto.
- Código nuevo genérico en `src-tauri/src/download.rs` (sin Tauri): lo usa
  Java; Terraria (`games/terraria/install.rs`) sigue con el suyo por ahora.
- Pruebas: 14 nuevas (servidor HTTP local: correcto, hash malo, manda de
  más, anuncia de más, manda de menos; zip slip, enlaces, límites,
  instalación atómica; respuestas de Adoptium/Azul con host, checksum,
  tamaño o paquete malos). Rust 135/136 (sigue fallando solo
  `test_parse_timestamp_plugin_pattern`, como antes). Mutaciones: 23/24
  detectadas; sobrevive solo quitar `enclosed_name`, que es una capa
  redundante (el chequeo de nombres simples es más estricto).
- Prueba real 1 (`cargo test --lib descarga_real_de_java -- --ignored`):
  Temurin 21 (JRE, 49 MB), Temurin 16 (JDK, 203 MB) y Zulu 13 (JRE, 43 MB)
  bajados, verificados e instalados; `java -version` corre; con el hash
  cambiado, los tres se rechazan y la instalación buena queda.
- Prueba real 2 (panel, botón DESCARGAR de Ajustes de `a1`): Java 21 y
  Zulu 13 bajados e instalados en ~15 s cada uno (barra: Descargando →
  Completado → En uso); `java -version` de los dos corre; sin restos en
  `runtimes/`. Hecha con una copia del panel compilada aparte y manejada
  por depuración remota de WebView2 (los clics son los del botón real).

### Aprendizajes (descargas de Java)
- **El tamaño que publica una API puede ser aproximado.** Azul redondea
  `size` a la centena (43 015 720 real → 43 015 700 en la API); el SHA-256
  sí es exacto. Comparar el tamaño exacto rechazaba todo Zulu. Ahora cada
  proveedor declara su tolerancia de tamaño (Adoptium 0, Azul 4096) y el
  hash decide. Solo lo mostró la prueba real: los tests locales usaban
  tamaños exactos.
- **Para manejar la ventana de una app Tauri sin control de escritorio:**
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<p>` y
  `Runtime.evaluate` por CDP (Node 24 trae `WebSocket`). Si ya hay otra
  copia abierta, poner también `WEBVIEW2_USER_DATA_FOLDER` aparte: si no,
  la nueva ventana se cuelga del navegador WebView2 de la otra y el puerto
  de depuración se ignora.

### Fixed (acentos, ñ y emojis en la consola de Minecraft, 2026-12-06)
- La consola del panel mostraba `?` en los emojis de Easy NPC (`🗣`) y
  **también rompía acentos y ñ** (chat de jugadores incluido). Causa: desde
  Java 19, la salida por tubería usa `stdout.encoding`, no `file.encoding`
  (que el panel ya ponía), y por defecto es cp1252. Medido con Java 26.0.2:
  sin el ajuste, "año é" sale `61 f1 6f 20 e9` (cp1252, el panel lo lee como
  UTF-8 y da `�`) y el emoji como `3f` (`?`); con
  `-Dstdout.encoding=UTF-8` sale UTF-8 correcto. `launch.rs` agrega
  `-Dstdout.encoding=UTF-8 -Dstderr.encoding=UTF-8` (Java 8-18 los ignora).
  Aplica al reiniciar cada server.

### Changed (la interfaz funciona igual sin internet, 2026-12-06)
- **Fuente de la consola dentro de la app:** JetBrains Mono venía de Google
  Fonts (`@import` en `src/app.css`). Ahora va en el paquete
  `@fontsource-variable/jetbrains-mono` 5.3.1 (OFL, npm, ~200 KB, versión
  fija), declarada como `'JetBrains Mono'` (el nombre que guardan los ajustes),
  solo latín y latín extendido. Además, la CSP de la app (`font-src` cae en
  `'self'`) ya bloqueaba las fuentes de Google en los builds: la consola nunca
  tuvo JetBrains Mono fuera de `tauri dev`. Poppins se quitó (no se usaba).
  Verificado: el dev server entrega el `.woff2` (200, `font/woff2`).
- **Caras de jugadores sin internet:** si `mc-heads.net` no responde, se
  muestra la inicial del nombre. Antes el respaldo era otra imagen de
  internet, que también fallaba. El nombre va con `encodeURIComponent`.
- Análisis "¿algo impide jugar en LAN sin internet?": arrancar y jugar no usa
  la red (tModLoader ya va con `-nosteam`). Lo que la necesita es preparar
  (crear instancias, bajar Java/.NET/servers, Workshop, playit). El bloqueo
  real es de Minecraft: con `online-mode=true` nadie entra sin internet; con
  `false` cambian los UUID (inventario, op, LuckPerms y lista blanca no
  reconocen al jugador). Idea anotada: interruptor "Modo LAN sin internet"
  con ese aviso.

### Docs (prueba real con NeoForge, 2026-12-06)
- `docs/NEOFORGE_PRUEBA.md`: lo aprendido con la instancia `as` (NeoForge
  26.3.0.119) instalando JEI + MezzConfig, Easy NPC (Core + Config UI),
  WorldEdit y LuckPerms: formato de consola, metadatos y dependencias de los
  mods, lado cliente/server, permisos, comandos de cliente, presets y el
  formato de nombres de 1.21.5+. Incluye la tabla de avisos inofensivos.
- **Mejoras propuestas (sin aprobar):** M1 avisar dependencias faltantes, M2
  mostrar el lado de cada mod, M3 lista de mods para jugadores, M4 buscador
  de Modrinth, M5 avisos conocidos fuera del contador de Errores, M6 versión
  de MC/NeoForge que pide cada mod, M7 NEOFG 1 propio. Orden sugerido:
  M1 → M6 → M5 → M2 → M3.

### Aprendizajes (NeoForge, 2026-12-06)
- **Un "bundle" puede no traer nada:** el de Easy NPC solo declara
  dependencias para que un launcher las baje. Instalando a mano, leer qué
  trae cada descarga.
- **La wiki describe la última versión del mod, no la instalada.** Ante la
  duda, se mira el `.jar` instalado (clases y textos), sin ejecutarlo.
- **"Argumento incorrecto" no siempre es un error del server:** algunos
  comandos son del cliente (`/easy_npc preset_browser`).

### Fixed (mods de NeoForge en "Añadir", 2026-12-06)
- Al instalar JEI en una instancia NeoForge, los dos `.jar` salían como "No
  es un complemento válido". Causas: (1) el lector de mods solo buscaba
  `META-INF/mods.toml` (Forge); NeoForge usa `META-INF/neoforge.mods.toml`;
  (2) `mezz_config-...-standalone.jar` (librería obligatoria de JEI) es un
  contenedor jar-in-jar: solo trae `META-INF/jarjar/metadata.json` y el mod
  real adentro. Ahora `games/minecraft/addons.rs` lee los dos `mods.toml`
  (plataforma "NeoForge" o "Forge"), toma la versión del manifiesto si viene
  como `${file.jarVersion}`, y abre el `.jar` interno en memoria (un nivel,
  solo rutas bajo `META-INF/jarjar/`, máx. 64 MB, nada a disco).
  Prueba `lee_mods_de_neoforge_y_jar_en_jar` (incluye un `metadata.json` con
  `../`, que se ignora). `cargo test --lib`: 236 en verde.

### Fixed (la consola entiende las líneas de NeoForge/Forge, 2026-12-06)
- El lector de logs de Minecraft no reconocía el formato de NeoForge
  (`[HH:MM:SS] [Hilo/NIVEL] [logger/marcador]: mensaje`): todas las líneas
  quedaban con nivel desconocido, sin hora separada, y la pestaña Errores no
  contaba los WARN/ERROR del server. Nuevo patrón `try_pattern_forge` en
  `src-tauri/src/games/minecraft/parser/mod.rs`, probado antes que los demás:
  saca hora, nivel y origen (`None` para `minecraft/`/`mojang/`; si no, la
  clase del mod o de FML, p. ej. `ModFileParser`). Acepta la línea envuelta
  en colores ANSI (`-Dterminal.ansi=true`).
- El patrón `[HH:MM:SS] [Plugin] mensaje` acepta ahora el `:` opcional; eso
  arregla la prueba `test_parse_timestamp_plugin_pattern`, que fallaba desde
  antes.
- Pruebas nuevas con líneas de Purpur, Vanilla y NeoForge (INFO, WARN, ERROR,
  de un mod, entrada de jugador y con ANSI). `cargo test --lib`: 235 en verde.

### Added (formato de consola NEOFG 1, 2026-12-06)
- Opción **NEOFG 1** en Formato Consola (experimental), debajo de
  Formato 3: por ahora una copia exacta del Formato 3, pensada para
  personalizarla para NeoForge (al hacerlo, separar su bloque en
  `ConsoleView.svelte`). Probado por Luis con su server NeoForge 26.3.

### Docs (Terraria en pausa, 2026-12-06)
- `docs/TERRARIA_PENDIENTES.md`: qué preguntar a los jugadores, 6 pendientes
  técnicos (T-1 a T-6) e ideas sin aprobar. Enlazado desde `AGENTS.md` y
  `TERRARIA_TIPOS.md`. Lo siguiente: Minecraft.

### Changed (82 íconos de Terraria con reglas automáticas, 2026-12-06)
- 50 dibujos propios (temas sacados de las categorías de la wiki oficial,
  terraria.wiki.gg; nunca se copia un sprite), 16 de ellos en 3 colores:
  **82 íconos**. El script aplica las reglas y no guarda nada si un ícono
  no cumple: centrado automático, lado más largo de 16 a 20 pixeles de
  la cuadrícula de 24, margen de 1 pixel, contorno y 3 tonos, variantes
  = solo paleta (`terraria_<tema>_<color>.png`; la primera sin sufijo,
  así las instancias que ya usan los 10 primeros no cambian). Hojas de
  muestra con `--muestra` (todos a 48 px para ver que se entienden).
- El selector de íconos muestra **solo** los del juego de la instancia
  (Terraria: los 82, todos juntos; Minecraft: los suyos). La lista de
  Terraria sale de `icons.json` (`terraria_*`).
- Costo medido para Luis: ~15 000 tokens los primeros 10, ~35 000 los
  82 (las variantes de color casi no suman).
- Fix: en el panel abierto el selector salía vacío ("No icons found").
  Vite no vigila `src/lib/data/` y servía el `icons.json` viejo; se
  arregla reiniciando `npm run dev:*` (anotado en `AGENTS.md`).
- Crear instancia de Terraria: el ícono se elige como en Minecraft
  (cuadro junto al nombre → selector con los 82 de Terraria). Minecraft
  ya no puede recibir un ícono `terraria_*` al azar. Probado por Luis.
- Probado y descartado: dibujar los íconos "pixel por pixel"
  (`image-rendering: pixelated`). Al achicar 144 → ~40 px algunas filas
  salen más gruesas; Luis prefirió el suavizado normal.

### Aprendizajes (copias e íconos, 2026-12-06)
- **"¿Cambió el archivo?" no sirve para saber si se jugó.** Terraria guarda
  el mundo al cerrar aunque nadie entre (avanza la hora, rota sus `.bak`),
  así que la huella SHA-256 nunca coincidía y cada detener hacía una copia.
  La señal correcta es la actividad (entró un jugador), no el archivo.
- **Un watcher que ignora una carpeta sirve la versión vieja sin avisar.**
  Vite no vigila `src/lib/data/`: tras cambiar `icons.json` el panel seguía
  con la lista anterior y el selector salía vacío. Comprobar lo que sirve el
  dev server (`curl http://localhost:1430/src/lib/data/icons.json?import`)
  antes de buscar el error en el código.
- **Las reglas de un dibujo, en el código:** el generador de íconos centra,
  mide y revisa el margen, y falla si algo no cumple (en la primera pasada
  atrapó 3 dibujos demasiado grandes).

### Added (íconos de Terraria, 2026-12-06)
- 10 íconos pixel-art **propios** para instancias de Terraria (pico,
  espada, árbol, slime, corazón, estrella, luna, antorcha, hongo,
  poción), generados por `scripts/generar-iconos-terraria.py` (sin
  dependencias; no copian sprites del juego) en
  `static/Transparent-Images/terraria_*.png`. Una instancia nueva de
  Terraria recibe uno al azar (antes, siempre el cofre) y el selector de
  íconos los muestra primero en las instancias de Terraria. Pedido de
  Luis (pendiente desde la 4.4), probado en el panel.

### Added (botón Nueva instancia en Mis Instancias, 2026-12-06)
- Botón **Nueva instancia** en la cabecera de Mis Instancias (junto a
  Carpeta); abre el mismo asistente que el de Inicio. Pedido de Luis,
  probado en el panel.

### Added (copias automáticas de los mundos, 2026-12-06)
- Terraria (los tres tipos) copia `server/worlds/` al **detenerse bien**,
  **solo si entró al menos un jugador** en esa ejecución, a
  `backups/terraria-<versión>-<fecha>-auto/`. Se guardan las 10
  automáticas más nuevas; las de versión y mods no se borran solas.
  Diseño y decisiones (D-C1 a D-C4, aprobadas por Luis):
  `docs/COPIAS_MUNDOS.md`. Hook nuevo `GameStrategy::after_clean_stop`
  (corre antes de marcar "Detenido") y `is_player_join` (el runtime lo anota
  al leer la consola; el chat `<nombre> …` no cuenta).
- Ajustes → **Copias de los mundos** en los tres tipos (antes solo el
  Oficial). TShock y tModLoader solo restauran copias de su propia versión.

### Changed (borrar una instancia, 2026-12-06)
- Borrar una instancia la manda a la **Papelera de Windows**
  (`SHFileOperationW` con `FOF_ALLOWUNDO`), con mundos y copias; el texto
  de confirmación lo dice.

### Fixed (copias de más en la prueba real, 2026-12-06)
- Primera prueba con T1: arrancar y detener dos veces sin entrar hizo dos
  copias. Terraria guarda el mundo al cerrar (la hora avanza, rota sus
  `.bak`), así que comparar el SHA-256 nunca evitaba la copia. Ahora sin
  jugadores no hay copia y la consola avisa "Nobody joined". Prueba
  repetida con T2 (Oficial): copia tras jugar, restaurarla funcionó (con
  su copia de seguridad previa); borrar T1 la mandó a la Papelera.

### Added (Terraria: mods desde Steam Workshop, etapa 5.4, 2026-12-05)

- En la pestaña **Mods** de tModLoader: pegar el **enlace** (o el número)
  de un mod de Workshop → **Ver** muestra nombre, suscripciones, fecha y
  tamaño (Steam, sin clave) → **Instalar**. Solo acepta enlaces de
  `steamcommunity.com` de mods de tModLoader (app 1281930), no bloqueados y
  de menos de 1 GB.
- Baja con **SteamCMD** sin cuenta (`+login anonymous`). El panel lo baja
  la primera vez (zip con tamaño y SHA-256 fijos) y **antes de cada uso**
  comprueba que `steamcmd.exe` esté firmado por Valve (Authenticode); si
  no, no lo ejecuta. Vive en `runtimes\steamcmd\`; lo bajado, en `workshop\`.
- Al instalar lee la cabecera del `.tmod` (sin ejecutarlo): elige la
  carpeta de versión que sirve para el server, avisa si el mod es **solo de
  cliente**, y si le falta otro mod lo dice y ofrece **"Bajar también"**
  (números sacados de la página del mod y revisados con la API). Se activa
  solo si sirve en el server y no le falta nada.
- **Aviso de riesgo:** siempre a la vista, más una casilla "Entiendo el
  riesgo" la primera vez por instancia (`server\tml\anvilfork-workshop.json`).
- **"Buscar actualizaciones"** (server apagado): vuelve a bajar los mods de
  Workshop, compara SHA-256 y, si alguno cambió, **copia los mundos** antes
  de reemplazar.
- Comandos nuevos: `tml_workshop_status`, `tml_workshop_details`,
  `tml_workshop_install`, `tml_workshop_update`. El bridge de IA no los tiene.
- Prueba real de Luis: Magic Storage + SerousCommonLib desde el panel,
  server y cliente los cargan, actualizaciones "al día".
  Detalle: `docs/TERRARIA_TIPOS.md` "Estado de la 5.4".

### Fixed (la interfaz se trababa mientras el server escupe consola, 2026-12-05)

- Al arrancar un server (sobre todo generando un mundo), cambiar de pestaña
  se trababa. Causa: cada línea se agregaba por separado a un estado
  "profundo" de Svelte (un proxy por línea, y con más de 2000 se copiaba la
  lista entera **por cada línea**), y la consola redibujaba sus 500 líneas
  con cada paquete (`{#each}` sin clave).
- Ahora la consola vive en `LogBuffer` (`$state.raw`, un reemplazo por
  paquete, `store.svelte.ts`), el paquete entra de una vez (`addLogs`) y
  cada línea tiene clave estable (`total`): solo se dibujan las nuevas.
  Probado por Luis: fluido.

### Security (repaso de la 5.4, 2026-12-05)

- **Un mod de Workshop ya no pisa a otro con el mismo nombre interno** que
  vino de otro lado (puesto a mano o de otro enlace): se avisa y no se
  reemplaza. Antes, un mod cualquiera llamado `MagicStorage` por dentro
  podía reemplazar al de confianza.
- **"Buscar actualizaciones"** vuelve a preguntar a Steam antes de bajar
  (si lo bloqueó, p. ej. por malware, no se actualiza) y rechaza el
  archivo si el autor cambió el enlace por **otro mod**.
- El estado del server se vuelve a mirar **después** de la descarga (que
  tarda minutos): si se prendió mientras tanto, no se reemplaza nada.
- El nombre interno del `.tmod` tiene que ser un identificador (letras,
  números, `_`; hasta 64) y no un dispositivo de Windows (`CON`, `COM1`...).
- **Importar una instancia de tModLoader** deja sus mods en la carpeta pero
  **apagados** (`enabled.json` vacío) y vuelve a pedir el aviso de riesgo;
  la ventana de importación dice qué mods traía. Antes, un ZIP ajeno traía
  mods ya activados y el riesgo "ya aceptado": corrían al iniciar sin
  aviso. Probado en real: exportar terramod1 → importar → los 3 mods
  apagados, `risk_accepted: false`, el original sin cambios.
- Riesgos que quedan (aceptados): SteamCMD carga sus propias DLL sin que el
  panel revise cada una (solo se revisa la firma de `steamcmd.exe`); y un
  mod es código del autor: si el autor lo cambia, la actualización trae lo
  nuevo. Por eso el aviso de riesgo y actualizar solo a mano.

### Fixed (la firma de SteamCMD fallaba en la prueba real, 2026-12-05)

- El panel abierto desde PowerShell 7 heredaba su `PSModulePath` y el
  PowerShell de Windows no podía cargar `Get-AuthenticodeSignature`.
  Ahora se llama por ruta fija y sin esa variable.
- SteamCMD, al actualizarse, trae un `.exe` firmado por `Valve Corp.` (no
  `Valve`). Se aceptan exactamente los dos firmantes de Valve.

### Aprendizajes (SteamCMD y firmas)

- **Un test de seguridad que solo prueba rechazos no prueba que la
  comprobación funcione**: si la comprobación se rompe, todo sale
  "rechazado" y los tests siguen en verde. Hace falta al menos un caso que
  **deba** pasar el paso intermedio (aquí: un `.exe` de Microsoft da
  `Valid`).
- **Un programa que se actualiza solo puede cambiar de firmante**: fijar el
  firmante con la versión del instalador no alcanza; medir el de la versión
  ya actualizada.

### Added (Terraria: tModLoader, etapa 5.3, 2026-12-03)

- Tercer tipo de server de Terraria: **tModLoader v2026.10.3.1** (Terraria
  1.4.4.9 por dentro), con su propio **.NET 8.0.34** portable
  (`runtimes\dotnet\8.0.34`). Los dos se bajan verificados (SHA-256 de
  GitHub y SHA-512 de Microsoft). Al crear se avisa que .NET 8 ya no recibe
  parches y que tus amigos necesitan tModLoader (gratis en Steam).
- La instalación omite `LaunchUtils\`, `DedicatedServerUtils\` y los
  `.bat`/`.sh`: el panel no ejecuta scripts de terceros. Reinstalar conserva
  `worlds\`, `tml\` (mods) y los logs. Nada se escribe en `Documentos`.
- **Mods sin gestor (D-T6):** pestaña propia **Mods**, con botón "Carpeta de mods"
  (`server\tml\Mods\`) y lista con casillas que escribe `enabled.json`.
  Solo acepta mods que están en la carpeta. Rige desde el próximo arranque.
- **Errores fatales:** `ConsoleProfile.fatal_markers`. Si tModLoader escribe
  su error fatal, el runtime mata el proceso (que si no quedaba congelado
  detrás de una ventana de Windows) y deja la instancia en "Error".
- Comandos para la IA cerrados en tModLoader hasta revisarlos.
- Prueba real de Luis: entró con su cliente, pidió contraseña, chat, RAM
  ~770 MB, Detener guarda el mundo, y con Magic Storage (+ SerousCommonLib)
  el server los carga y el cliente los sincroniza al entrar.
  Detalle: `docs/TERRARIA_TIPOS.md` §7.3 y "Estado de la 5.3".

### Fixed (tModLoader no arrancaba en la primera prueba real, 2026-12-03)

- Con `DOTNET_ROLL_FORWARD=Disable` .NET exigía la 8.0.0 exacta que pide
  tModLoader y rechazaba la 8.0.34. Ahora `LatestPatch` (parches de 8.0, nada más).

### Aprendizajes (tModLoader)

- **`DOTNET_ROLL_FORWARD=Disable` no significa "no saltar de versión
  mayor": significa "solo la versión exacta del `runtimeconfig`"**, parche
  incluido. Para "esta versión mayor y su último parche" es `LatestPatch`.
  Los tests leían el comando, no el arranque real: por eso no lo vieron.

### Added (medidor de RAM y CPU del server, 2026-11-29)

- Junto al estado de la instancia, mientras corre: `395 MB · CPU 3%`
  (cada 3 s; solo lectura). Suma el server y sus procesos hijos (el `java`
  de Oracle es un intermediario), CPU de toda la PC como el Administrador
  de tareas. Vive en `runtime/usage.rs` con su propio lock.
- Por qué no hay "control de RAM" en Terraria: el server usa lo que pide el
  mundo (medido: ~400 MB chico, ~780 MB grande; el oficial es de 32 bits
  con tope de ~4 GB). El rendimiento depende sobre todo de un núcleo del CPU.
- 4 tests nuevos; mutaciones 3/3 (una línea que ninguna mutación detectaba
  sobraba y se quitó). Luis lo vio en el panel.

### Added (Terraria: subir de versión con copia de los mundos, etapa 5.2, 2026-11-29)

- En Ajustes de un server Oficial: **subir de versión** (copia los mundos
  antes) y **restaurar una copia** (guarda primero lo que hay). Bajar de
  versión está bloqueado: un mundo abierto en la nueva no abre en la vieja.
- El panel no arranca un mundo más nuevo que su server (Oficial y TShock):
  antes el server se quedaba esperando en su menú de mundos.
- Versiones del Oficial: 1.4.6.1 y 1.4.5.8 (hashes medidos en dos
  descargas). Al crear sale siempre la más nueva: Steam no deja volver a
  versiones recientes. Regla: al agregar una versión no se quitan las
  anteriores (restaurar una copia necesita su versión).
- 9/9 mutaciones detectadas; prueba real de Luis (subir y restaurar) OK.
  Detalle: `docs/TERRARIA_TIPOS.md` §7.2 y estado de la 5.2.

### Added (Terraria: server Oficial 1.4.6.1, etapa 5.1, 2026-11-29)

- Al crear un server de Terraria se elige el tipo: **TShock** o **Oficial**
  (el de Re-Logic, 1.4.6.1, el mismo día que cada versión del juego). Zip
  verificado con el hash que medimos (Re-Logic no publica uno), aviso si
  falta el XNA Framework, contraseña solo en `serverconfig.txt`.
- Probado en el panel por Luis: instala, genera el mundo, queda listo en el
  7777 y se apaga guardando. Contraseña confirmada con el juego de Luis
  (la pide y entra con ella). Falta probar por playit.
  Detalle: `docs/TERRARIA_TIPOS.md` (estado de la 5.1).

### Fixed (B8: la consola se congelaba al generar un mundo, 2026-11-29)

- Al crear el primer server oficial de Terraria, la consola se quedó en 30.8 %
  y el estado en "Iniciando...", aunque el server ya estaba listo. Causa: un
  evento por línea (~30 000 en 27 s) llenaba la cola de mensajes de Windows
  (10 000 como máximo) y los eventos sobrantes se descartaban sin aviso.
- Ahora la consola llega a la pantalla en paquetes (cada 100 ms o 500 líneas,
  evento `server-logs`). 3 tests nuevos y 3/3 mutaciones detectadas. Detalle:
  B8 en `docs/AGENT_BRIDGE.md`.

### Docs (Terraria: tres tipos de server y elegir versión, 2026-11-28)
- `docs/TERRARIA_TIPOS.md`: propuesta para ofrecer server **Oficial**, **TShock**
  y **tModLoader**, eligiendo la versión de Terraria. Motivo: Steam actualizó a
  1.4.6.1 y TShock sigue en 1.4.5.8. Datos verificados hoy: Re-Logic solo lista
  la última versión pero las viejas siguen bajando por URL (sin hash publicado);
  TShock y tModLoader publican SHA-256 en GitHub. **Aprobado por Luis** el
  mismo día (D-T1 a D-T4 como se recomendaron). Sin código todavía.
- Pruebas previas con el server Oficial 1.4.6.1 (§7.1 de `TERRARIA_TIPOS.md`):
  hash medido (igual en dos descargas), consola en UTF-16LE como TShock, `exit`
  nunca se cuelga (ni durante la generación), puerto y jugadores respetados.
  Falta: la contraseña (con el juego de Luis) y una PC sin XNA.

### Added (pestaña Internet 2.3: compartir cada instancia, 2026-11-26)
- Pestaña **Internet** en cada instancia: **Compartir por internet** (túnel
  de playit hacia el server), dirección, **Invitar** (copia un texto listo)
  y estado. El agente prende y apaga solo con el server.
- **Modo Privado / Público:** privado (por defecto) exige contraseña
  (Terraria) o lista blanca + `online-mode` (Minecraft); público lo abre a
  cualquiera con la dirección, tras confirmar. Minecraft nunca sin
  `online-mode`.
- El candado se revisa en cada cambio de estado y cada 15 s: si se pierde,
  el túnel se pausa.
- Aviso de no afiliación con playit.gg (pestaña, Ajustes y README) y aviso
  al desvincular con botón para borrar el agente en playit.gg.
- Prueba real: un amigo entró por el túnel a Purpur 26.3. Detalle en
  `docs/TUNELES.md` §8.7.

### Fixed (2026-11-26)
- **Bridge (B7):** al reiniciar el bridge con un server corriendo, el puerto
  8766 quedaba tomado por los procesos hijos (socket heredable de tokio/mio
  en Windows) y los pedidos se colgaban. Ahora se abre con un socket no
  heredable. Test que reproduce el caso; probado en el panel real.
- **Jugador fantasma "System chat":** Purpur/Paper 26.x escribe
  `System chat: <jugador> joined the game`; el panel tomaba el prefijo como
  parte del nombre.

### Added (pestaña Internet 2.2: Ajustes → Internet, 2026-11-24)
- Ajustes → **Internet (túneles)**: interruptor (apagado por defecto),
  **vincular la cuenta de playit** desde el panel (abre el navegador, espera
  la aprobación y lo detecta solo), cancelar, desvincular (borra la clave de
  esta PC) y lo que playit dice de la cuenta: estado, "usas N de 4 túneles"
  y los túneles de AnvilFork. Avisos fijos: contraseña o lista blanca,
  banear por nombre, playit es externo.
- `npm run dev:modulos` abre el panel con Bridge + Internet.
- Probado por Luis: vinculó su cuenta desde la pantalla ("Cuenta: lista",
  "usas 1 de 4").

### Added (pestaña Internet 2.1: motor de playit, 2026-11-24)
- Módulo opcional `modules/internet/` (feature `internet-playit`, sin
  pantallas todavía, `docs/TUNELES.md` §8.7):
  - baja `playitd` 2.0.2 con URL, tamaño y SHA-256 fijos y lo reverifica
    antes de cada arranque;
  - **vincula la cuenta de playit sin `playit.exe`**: código al azar, el
    usuario aprueba en `playit.gg/claim/<código>`, el panel cambia el código
    por la clave (agente `self-managed`) y la guarda en `playit.toml`, que
    nunca se imprime ni va en la línea de comandos;
  - arranca y para el agente como proceso auxiliar del runtime;
  - cliente de la API: datos del agente, lista de túneles y puertos de la
    cuenta, crear (siempre hacia `127.0.0.1` y el puerto de la instancia),
    prender/apagar y borrar túneles.
- Tests: 9 con un servidor falso que responde como playit, más 1 prueba real
  (`--ignored`) con el agente de desarrollo. La prueba real pasó: bajó y
  verificó el agente, lo arrancó, creó un túnel con dirección, lo apagó y lo
  borró.

### Added (procesos auxiliares para túneles, 2026-11-23)
- `runtime/helpers.rs`: el runtime puede correr **programas auxiliares**
  (agentes de túnel como `playitd` o `frpc`): solo por ruta absoluta, sin
  ventana, con log, y dentro de un **job de Windows** que los mata si el
  panel se cierra o se cae. Base de la pestaña "Internet"
  (`docs/TUNELES.md` §8). Los módulos ya pueden usar `crate::download`.

### Added (Terraria: Skyblock, Zenith, permisos de TShock y puerto, 2026-11-23)
- **Skyblock** como 9.ª semilla especial (probada con el server real).
- **Zenith** activa también las otras 7 semillas especiales (no Skyblock),
  como en el juego: el backend las escribe y la pantalla las muestra marcadas
  y bloqueadas.
- Avisos en el formulario: Remix anula casi todo lo demás; Maestro + For the
  Worthy o Zenith = Legendario; las semillas secretas escritas como texto no
  se aplican desde el server (probado contando bloques del `.wld`).
- **Permisos de Viaje en TShock** por grupo (invitados / registrados) en la
  pestaña Ajustes: se aplican **en vivo** con el server encendido y, si está
  apagado, al próximo arranque (`GameStrategy::on_ready_commands`). Solo
  listas fijas llegan a la consola; se validan y se limpian al importar.
- **Puerto revisado antes de arrancar**: con el puerto ocupado TShock se
  cerraba solo y sin error; ahora el panel no arranca y dice por qué.

### Fixed (Terraria: mundos Zenith que no se creaban, 2026-11-23)
- Al generar un mundo Zenith, Terraria a veces revienta la pila
  ("Stack overflow" en *Growing spider caves*): el server se cerraba solo y
  el mundo no se creaba (InstZen de Luis, 2 de 2 en el panel). El panel sube
  la pila por hilo del encabezado de `TShock.Server.exe` de 1,5 a 64 MiB
  antes de arrancar (medido en los hilos del proceso). `DOTNET_DefaultStackSize`
  no sirve en Windows (también medido).

### Aprendizajes (Terraria: pila)
- **Medir, no suponer:** la variable de entorno parecía arreglarlo (InstZen
  arrancó a la primera), pero midiendo los hilos seguían igual: fue suerte.
- En Windows, el tamaño de pila de los hilos de .NET lo pone el encabezado PE
  del `.exe`; se mide leyendo el TEB de cada hilo (`StackBase` y
  `DeallocationStack`).

### Added (Terraria: ajustes avanzados del mundo)
- Apartado "Ajustes avanzados del mundo" al crear (y en Ajustes): semilla,
  "mal" (Corrupción/Carmesí/al azar), las 8 semillas especiales, respaldos
  del mundo y los 15 permisos del modo Viaje. Validados y limpiados al
  importar; las instancias de antes se leen con valores de fábrica.
- Probado con un mundo real: la semilla, el "mal", el modo Viaje y la
  semilla especial quedan aplicados (consola y cabecera del `.wld`).
  Tests 142/143; 5/5 mutaciones.

### Fixed
- Las listas desplegables nativas salían blanco sobre blanco en todo el
  panel (Windows las dibujaba claras con el texto claro del panel). Ahora
  son oscuras (`color-scheme: dark` en `app.css`).

### Fixed (multi-juego etapa 4.4: prueba con el juego de Luis) — seguridad
- **La contraseña de un server de Terraria no se aplicaba**: el panel la
  escribía en `serverconfig.txt` y TShock solo usa la de su
  `tshock/config.json`. Cualquiera entraba aunque el panel mostrara una.
  Ahora se escribe en `config.json` → `ServerPassword` antes de cada
  arranque (conservando el resto del archivo); si el archivo está roto, el
  server no arranca. Probado con el juego y por protocolo (la pide, rechaza
  una mala, acepta la buena).
- La IA ya no ve las **IPs** de los jugadores de Terraria.

### Added (multi-juego etapa 4.4)
- Cantidad de jugadores de Terraria en el bridge (por entradas y salidas del
  log de TShock; el chat no puede falsearlas).
- Pestaña Ajustes de Terraria: **Control por IA** y **Exportar** (siempre
  completa; nunca el código de setup).
- `vite.config.js`: ignora `.md`, `docs/`, `scratch/` y `scripts/` (editar
  un documento recargaba la página del panel en plena prueba).
- Probado de punta a punta: crear desde la pantalla (descarga verificada),
  arrancar, entrar con el juego, exportar y reimportar (TShock reinstalado
  verificado, 32/32 archivos idénticos, mundo conservado). Tests 139/140;
  5/5 mutaciones.

### Aprendizajes (Terraria)
- **Una contraseña configurada no es una contraseña aplicada.** La interfaz
  la mostraba y el server dejaba entrar a cualquiera. Se probó por
  protocolo (un script que habla como el cliente) en vez de confiar en el
  archivo de configuración: así se encontró y así se verificó el arreglo.
- Un probador que se detiene demasiado pronto da falsos "todo bien": TShock
  pide la contraseña recién al pedir el mundo, no al conectar.

### Added (multi-juego etapa 4.3: pantallas de Terraria)
- Terraria disponible al crear instancia: formulario propio (mundo,
  tamaño, dificultad, jugadores, puerto, contraseña, bienvenida,
  anti-trampas) con barra de progreso de la descarga verificada.
- Pestaña Ajustes de Terraria (el mundo se muestra; lo demás se edita con
  el server apagado).
- Indicador ".NET 10.0.15 · modo compatibilidad" (pedido de Luis) en el
  formulario y en Ajustes, con la explicación al pasar el mouse.
- Encabezado y tarjeta muestran "Terraria 1.4.5.8 · TShock 6.2.1".
- Traducciones es/en (39 claves nuevas y 2 cambiadas; 448/448).

### Fixed
- El modal de crear instancia se cerraba solo al elegir de una lista
  desplegable o al soltar el mouse afuera de la ventana (contaba como clic
  en el fondo). Ahora se cierra solo si el clic empieza y termina en el
  fondo (Terraria y Minecraft).

### Aprendizajes (desarrollo con dos sesiones en la misma carpeta)
- `tauri dev` recompila y **reabre la ventana** con cada cambio en Rust. Si
  otra sesión (u otra persona) edita Rust en la misma carpeta mientras
  alguien prueba, la prueba se corta. Para probar tranquilo:
  `npm run dev:bridge -- --no-watch`.

### Added (multi-juego etapa 4.2: descargas verificadas de Terraria)
- `games/terraria/install.rs`: baja .NET 10.0.15 (SHA-512) y TShock 6.2.1
  (SHA-256) con URL, tamaño y hash fijos en el código; un archivo que no
  coincide se borra y no se usa; extracción con defensas (todo se revisa
  antes de escribir). Caché verificada del zip de TShock en `downloads/`.
- Commands `create_terraria_instance` (instala en segundo plano con
  progreso) y `get_terraria_info` (versiones e indicador de .NET).
- Importar un ZIP de Terraria **reinstala el programa** desde la descarga
  verificada (conserva mundos, datos de TShock y plugins).
- Exportar: Terraria siempre con `instance.json`; el código de setup de
  TShock (`setup-code.txt`) nunca sale de la PC.
- Pruebas: Rust 121/122 (+1 prueba real ignorada que instala, arranca y
  apaga TShock); 8/8 mutaciones.

### Aprendizajes (tests de descargas)
- **Un test de "no deja restos" tiene que llegar a crear el resto.** El de
  la descarga usaba una URL que no responde: fallaba antes de crear el
  temporal, así que borrar la limpieza no rompía nada (lo mostró una
  mutación). Con un servidor HTTP local en el test se prueban los casos
  reales: correcto, hash malo y servidor que manda de más.

### Added (multi-juego etapa 4.1: backend de Terraria con TShock)
- Motor `TShock` y juego Terraria (`games/terraria/`): arranque con
  `serverconfig.txt` regenerado en cada inicio y .NET 10 portable (con
  `DOTNET_ROLL_FORWARD=Major` solo para ese proceso); consola en UTF-16LE,
  listo = `Server started`, apagado `exit`; ajustes validados (sin saltos de
  línea ni nombres de mundo peligrosos); lista de comandos propia para la
  IA; código de setup y contraseña tapados para la IA.
- Los ajustes de una instancia se leen **según su motor**
  (`InstanceSettings::from_value`); guardar ajustes desde la interfaz
  también.
- Runtime: "Detener" antes de que el server esté listo queda pendiente si
  el juego lo pide (TShock se cuelga con un `exit` temprano).
- Bridge: log, jugadores y tapado de secretos los da cada juego.
- Importar un ZIP de Terraria limpia sus ajustes inválidos.
- `scripts/probar-bridge-terraria.py`: batería del bridge para Terraria.
- Probado: TShock corre sobre .NET 10 igual que sobre .NET 9 (24/24
  apagados limpios en cada uno). Docs: `TERRARIA_SERVIDOR.md` §10.2 y §10.3.

### Fixed
- `create_instance` con un motor desconocido caía en Vanilla sin avisar
  (contra la D1). Ahora da error, antes de crear la carpeta.

### Aprendizajes (TShock)
- **Que un server arranque con tu config no prueba que la use.** TShock
  ignoró el `port` del `serverconfig.txt` porque su propio `config.json` le
  gana; solo se notó comprobando el puerto real. Verificar cada ajuste que
  importa (puerto, jugadores, contraseña), no solo "arrancó".
- `Type 'help'` sale antes de `Server started`: tomarlo como "listo" hace
  que un `exit` temprano cuelgue a TShock (en .NET 9 y 10 por igual).

### Added (multi-juego etapa 3: pantallas por juego)
- `src/lib/games/`: lista de juegos con sus capacidades, `gameOf(loader)`
  (mapa exhaustivo motor → juego: un motor nuevo sin juego no pasa
  `npm run check`) e ícono pixel art reutilizable (`GameIcon.svelte`).
- Galería: filtro por juego con contadores (se recuerda) e ícono del juego
  en cada tarjeta.
- Detalle: el encabezado muestra el juego ("Minecraft · Vanilla 26.3"); la
  pestaña Plugins/Mods depende también de que el juego los soporte.
- `GamePicker` usa la lista común. Traducciones es/en (3 claves; 409/409).
- Pruebas: `npm run check` sin errores nuevos; mutación (quitar un motor del
  mapa) detectada; probado por Luis en el panel.
- Nota: un apagado forzado de la PC a mitad de la etapa no dañó nada
  (revisados git, archivos, `instance.json`, tests y checks).

### Changed (multi-juego etapa 2: ajustes comunes y ajustes de cada juego)
- `InstanceSettings` queda con lo común (`port`) y `game: GameSettings`;
  lo de Minecraft (`min_ram`, `max_ram`, `args`, `jar_file`, `java_path`)
  pasa a `games/minecraft/settings.rs` (`MinecraftSettings`). `args` va en
  Minecraft porque son argumentos de la JVM.
- `instance.json` **no cambia**: mismas claves al mismo nivel (`flatten`),
  solo otro orden. La interfaz manda y recibe el mismo objeto.
- `launch.rs`, la limpieza al importar (`security::sanitize_imported_settings`
  ahora recibe `MinecraftSettings`), crear e importar instancias usan los
  ajustes de Minecraft con `match` exhaustivos.
- Pruebas: Rust 88/89 (falla solo el de siempre); 3 mutaciones detectadas;
  bridge 27/0/1 con `--peligrosas`; Luis importó un ZIP con formato viejo y
  ajustes peligrosos (quedaron limpios) y guardó la RAM desde Ajustes.

### Changed (multi-juego etapa 1.2: la política de comandos la da el juego)
- `modules/agent_bridge/policy.rs` se partió en `games/commands.rs`
  (`CommandPolicy` + `classify`: validar, normalizar y decidir, común a
  todos los juegos) y `games/minecraft/commands.rs` (las listas de
  Minecraft, sin cambios).
- `GameStrategy::command_policy`: por defecto `CommandPolicy::CLOSED`. Un
  juego que no da su lista no ejecuta **ningún** comando solo por el
  bridge (todo `approval_required`). Así Terraria no hereda la lista de
  Minecraft.
- El bridge la pide con `runtime::command_policy(&instancia)`: la regla de
  los módulos solo les deja usar `runtime` y `settings` (el test de
  frontera lo detectó al primer intento, que importaba `games`).
- Pruebas: Rust 84/85 (falla solo el de siempre); 6 tests nuevos y los 3
  de listas de Minecraft mudados; 3 mutaciones detectadas; bridge **27
  PASS / 0 FAIL / 1 SKIP** con `--peligrosas` contra Vanilla 26.3 real.

### Changed (multi-juego etapa 1.1: el runtime le pregunta al juego)
- Nuevo contrato `GameStrategy` (`games/mod.rs`): cada juego dice cómo se
  arma su comando, cómo se leen sus líneas y cómo es su consola
  (`ConsoleProfile`: marcas de listo y de apagado, comando de apagado,
  codificación de stdin y nombres de sus procesos). `for_engine` asigna el
  juego por motor con un `match` exhaustivo: un motor nuevo sin juego no
  compila, nunca cae a Minecraft (D1).
- `ParsedLog`/`LogLevel` pasan a `games/log.rs`; `ParsedLog::plain` para
  líneas que un juego no entiende (se muestran igual).
- `runtime/mod.rs` ya no importa nada de Minecraft: usa el perfil para
  "listo"/"apagándose", escribe en stdin con la codificación del juego
  (`StdinEncoding::Utf8` / `Utf16Le`, listo para Terraria) y al matar busca
  los procesos del juego dentro de la carpeta (antes `kill_java_inside`).
- Para Minecraft no cambia nada para el usuario.
- Pruebas: Rust 79/80 (falla solo `test_parse_timestamp_plugin_pattern`,
  como antes); test de frontera nuevo (el runtime no nombra a Minecraft);
  2 mutaciones detectadas; bridge **27 PASS / 0 FAIL / 1 SKIP** con
  `--peligrosas` contra Vanilla 26.3 real. Sin probar aún: UTF-16 hacia un
  proceso real (etapa 4, Terraria).

### Aprendizajes (tests de Rust con Tauri en Windows)
- Un test que toca un objeto `dyn` o un registro global puede arrastrar al
  ejecutable de tests código de la interfaz de Tauri que importa
  `TaskDialogIndirect` de comctl32. Sin el manifest de comctl32 v6 (que
  `tauri-build` solo pone en los binarios de la app) el test **ni arranca**:
  `STATUS_ENTRYPOINT_NOT_FOUND` (0xc0000139), sin ningún test ejecutado.
  Arreglo sin tocar el build: probar los datos o funciones genéricas, no el
  objeto `dyn`. Para diagnosticar: listar los imports del `.exe` de tests.

### Docs (Terraria: prueba real de TShock y comandos por consola)
- `docs/TERRARIA_SERVIDOR.md` §10: prueba real de TShock 6.2.1 en Windows
  con .NET 9.0.23 portable (descargas verificadas por SHA-256/SHA-512,
  solo `127.0.0.1`). Confirmados: listo = `Server started`, sin `\r`
  sueltos, sin preguntas, salida ASCII/CRLF, sin procesos hijo, sin
  descargas al arrancar. TShock crea `setup-code.txt` (secreto).
- §10.1: los comandos por stdin no llegaban. **Causa:** Terraria pone
  `Console.InputEncoding` en UTF-16; por una tubería, .NET lee nuestros
  bytes UTF-8 como UTF-16, no ve el salto de línea y espera para siempre.
  **Solución probada:** mandar la línea en UTF-16LE → `save` guarda el
  mundo y `exit` apaga limpio (código 0). No hace falta ConPTY ni API REST.
  También probado: en ConPTY funciona; con stdin desde un archivo, no; el
  server oficial de Windows necesita XNA 4.0 instalado (no es portable).

### Aprendizajes (consola de Terraria)
- **Un programa puede cambiar la codificación de su propia entrada.** Si
  un server .NET no responde a comandos por stdin y no da error, probar con
  la consola real (ConPTY) y, si ahí sí funciona, revisar
  `Console.InputEncoding`: la tubería manda bytes, la consola caracteres.
- Al lanzar un proceso en ConPTY desde un padre con stdout redirigido, hay
  que poner `STARTF_USESTDHANDLES` con handles nulos; si no, el hijo hereda
  el stdout del padre y la ConPTY queda vacía.

### Added (pestaña de plugins/mods: buscar, filtrar y ordenar)
- Barra sobre la lista (`AddonsView.svelte`): búsqueda por nombre, archivo
  o autor; filtro Todos/Activos/Desactivados con contadores; filtro por
  plataforma (solo si hay más de una); "N de M" y "Quitar filtros".
- Orden con clic en los títulos de columna (nombre, versión, autor, tamaño,
  estado) y flecha ▲▼. Versiones con orden numérico (1.10 después de 1.9);
  desempate por nombre. El orden elegido se recuerda (`localStorage`, con
  `try/catch`).
- Solo interfaz. Traducciones es/en (10 claves; 406/406). `npm run check`
  sin errores nuevos. Probado por Luis en el panel.

### Fixed (lista de plugins/mods)
- La lista sale **ordenada por nombre** (sin distinguir mayúsculas). Antes
  iba en el orden de la carpeta y el addon que se activaba o desactivaba
  saltaba al final (lo notó Luis).
- `version: 2.21` sin comillas en `plugin.yml`, `paper-plugin.yml` o
  `bungee.yml` salía "Unknown" (YAML lo lee como número). Ahora se toma
  tal cual está escrito (`2.10` sigue siendo `2.10`). Los addons ya
  guardados en el caché se corrigen al cambiar el archivo o al refrescar.
- Tests 73/74 (2 nuevos). Mutación: sin la línea que ordena, falla el test
  de orden. Probado por Luis en el panel.

### Changed (multi-juego, etapa 0.3: lo de Minecraft sale de commands/instance.rs)
- Nuevos `games/minecraft/properties.rs` (`server.properties`: ruta, leer
  una clave, sincronizar el puerto; y `write_eula_txt`, que estaba en
  `loaders/common.rs`), `addons.rs` (carpeta mods/plugins, metadatos de cada
  `.jar`, caché del escaneo, nombre al activar/desactivar) y `detect.rs`
  (versión de Minecraft de un `.jar` o carpeta). Código movido sin cambiar
  la lógica; `commands/instance.rs` queda 518 líneas más corto y solo llama.
- Tests: 71/72 (14 nuevos: properties 5, detect 5, addons 4; falla solo el
  de siempre). Mutación: si `addons_dir` deja de preferir `mods/`, falla
  `tipo_y_carpeta_de_addons`. Probado por Luis en el panel con dos plugins
  de prueba (listar, activar/desactivar, borrar).
- Encontrado gracias a los tests (se arregla aparte): una versión numérica
  sin comillas en `plugin.yml` (`version: 2.21`) sale "Unknown".
- Encontrado en la prueba: el panel arrancado **desde la app de Claude**
  guarda sus datos en el `AppData` virtual del paquete MSIX de Claude, y el
  botón "Carpeta" no lo puede abrir. No es un error del panel (ver
  `AGENTS.md` → Instancias).

### Added (multi-juego, adelanto de la etapa 3: elegir el juego)
- "Crear instancia" empieza con **¿Qué juego?**: tarjetas Minecraft y
  Terraria con íconos en pixel art propio (no los logos oficiales, que son
  marcas de Mojang/Microsoft y Re-Logic). Componente nuevo
  `src/lib/components/modals/GamePicker.svelte`; en
  `CreateInstanceModal.svelte` un paso `game` → `form` y una flecha para
  volver.
- Terraria se puede elegir pero **no crea nada**: "Continuar" avisa que está
  en desarrollo (etapa 4). Minecraft sigue con el formulario de siempre.
- Traducciones es/en (10 claves nuevas; `translate:validate` 396/396).
  `npm run check`: 1 error y 11 avisos, los mismos de antes. Probado por Luis
  en el panel (2026-11-21).

### Fixed (Paper, Folia, Velocity y Waterfall vuelven a instalar)
- La API v2 de PaperMC se apagó el 2026-07-01 (HTTP 410) y esos 4 loaders
  fallaban con `missing field project_id`. Nuevo cliente de la **API v3**
  (`games/minecraft/loaders/papermc.rs`), usado por `bukkit.rs`,
  `proxies.rs` y la lista de versiones (`commands/versions.rs`).
- Elige el build **STABLE** más nuevo (si la versión no tiene estables, el
  más nuevo de cualquier canal). La lista de versiones descarta las que no
  tienen builds.
- **Seguridad:** el jar se verifica con el SHA-256 publicado; si no coincide
  se borra y el install falla (`common::verify_sha256`, nueva dependencia
  `sha2`). Lo que llega de la API se valida: nombre de archivo simple y
  `.jar`, URL `https://` de un host `papermc.io`, versión sin `/` ni `..`.
  De paso: la versión de **Purpur** y el nombre sacado de una **URL
  personalizada** tampoco se validaban antes de unirlos a la carpeta.
- Pruebas: `cargo test` 57/58 (12 nuevos; falla solo el de siempre). Mutación:
  desactivar el control del hash o del host hace fallar 3 tests. En el panel:
  Paper 26.3 sin URL personalizada bajó el build 257, SHA-256 igual al
  publicado, `Done (14.302s)!`.

### Changed (multi-juego, etapa 0.2: loaders a games/minecraft)
- `loaders/` → `games/minecraft/loaders/` con `git mv`. Solo cambian las
  rutas `crate::loaders` → `crate::games::minecraft::loaders` (19 archivos,
  48 líneas); ninguna lógica. Docs con las rutas nuevas: `ARCHITECTURE.md`,
  `COMMANDS.md`, `CONTRIBUTING.md`, `TROUBLESHOOTING.md`, `AGENTS.md`.
- Prueba real (2026-11-21): instancia **Purpur 26.3** creada desde el panel
  con el código nuevo. Bajó el build 2660 (md5 igual al publicado por
  Purpur), arrancó (`Done (17.760s)!`) y se detuvo limpio. **Paper** no
  instala, pero por la API v2 de PaperMC apagada (ver
  `TROUBLESHOOTING.md`), no por la mudanza: ya fallaba antes.
- Ojo: el `sed -i` de Git Bash deja los archivos en LF. Se restauró CRLF
  regenerándolos desde el índice de git; para docs se usó `perl -pi`, que
  respeta los finales de línea.

### Changed (multi-juego, etapa 0.1: mudanza sin cambio de comportamiento)
- Luis aprobó las decisiones D1-D5 de `docs/MULTI_JUEGO.md` (2026-11-20).
- `runtime/launch.rs` → `games/minecraft/launch.rs` y `parser/` →
  `games/minecraft/parser/`, con `git mv` para conservar el historial.
  Nuevo módulo `games/`.
- Tests nuevos en `launch.rs` (no tenía ninguno): rechaza nombres de jar con
  `..`, rutas absolutas, `C:`, barras y `\` (**exige el error de nombre
  inválido**, no un "no existe" casual), arma `java -Xms -Xmx … -jar
  server.jar nogui`, y usa la raíz si el jar está ahí. Una prueba de mutación
  (desactivar el control) hace fallar el test de ataque.
- Resultado: `cargo test --lib --features agent-bridge` 45/46 (solo falla
  `test_parse_timestamp_plugin_pattern`, como antes); `cargo check` sin
  features OK. Frontend sin tocar.
- Prueba real (2026-11-21, Luis + Claude): instancia Vanilla 26.3 creada desde
  el panel. Arranca con `java -Xms1024M -Xmx4096M -Dfile.encoding=UTF-8 -jar
  server.jar nogui`, `Done (3.906s)!`, puerto 25565 abierto, Luis entró, se
  dio op y cambió el modo de juego. **Detener** guardó el mundo, no dejó
  ningún `java` vivo, liberó el puerto y la instancia quedó `Stopped`.
  Segunda prueba con Temurin 26 descargado por el panel (`runtimes/java/26`):
  arranca directo, sin intermediario (el PID del panel es el server real),
  `Done (0.922s)!`. El `ERROR … Perflib 009` del log es de los contadores de
  rendimiento de Windows, aparece también con Oracle y no afecta al server.

### Docs (diseño multi-juego, sin código)
- `docs/MULTI_JUEGO.md`: diseño para separar las instancias por juego, con un
  contrato `GameStrategy`, la carpeta `games/<juego>/`, etapas 0-4 y las
  decisiones D1-D5 pendientes de Luis. §3b: qué se recicla de la consola (casi
  todo el mecanismo) y qué cambia por juego (palabras clave, jugadores,
  apagado). Propone un "perfil de consola" por juego y detectar jugadores en
  el backend.
- `docs/TERRARIA_SERVIDOR.md`: variantes (vanilla, TShock, tModLoader),
  descargas, requisitos, arranque sin preguntas, consola, comandos con nivel
  de riesgo, red y archivos. Cada dato marcado como verificado / no oficial /
  sin confirmar. Recomienda empezar por **TShock**: publica SHA-256 y no
  depende de XNA.
- `docs/STEAM_AMIGOS.md`: la API de Steam **no** permite agregar amigos ni
  invitar a partidas (solo leer). Lo realista: botones "Copiar IP:puerto" y
  "Ver perfil", y `-steam -lobby friends` del propio server de Terraria.

### Aprendizajes
- **Vanilla 26.3 trae `white-list=true` de fábrica** (comprobado con
  `java -jar server.jar --initSettings`). No es el panel: el panel solo
  escribe el puerto en `server.properties`. El dueño queda afuera hasta
  `whitelist add <nombre>`.
- **Java para Minecraft 26.x = Java 25** (LTS). Sale del campo
  `javaVersion.majorVersion` de cada versión en el manifiesto de Mojang; con
  ese dato el panel podría elegir el Java solo. Java 26 también funciona.
- Una API de terceros puede **apagarse** sin que el código cambie: PaperMC v2
  respondía 410 y el panel lo mostraba como `missing field project_id`.
  Leer el cuerpo crudo antes de creerle a un error de parseo.
- En Windows con Java de Oracle, `java` suele ser el intermediario
  `Common Files\Oracle\Java\javapath\java.exe`, que lanza el Java real como
  **proceso hijo**. El PID que guarda el panel no es el que tiene el puerto.
  Detener funciona (el `stop` pasa por stdin), y Forzar lo cubre
  `kill_java_inside` (busca Java por la carpeta de la instancia). Cualquier
  juego nuevo que mate solo el PID propio dejaría el server real suelto.
- Al revisar procesos, mirar solo nombre, PID y padre: la línea de comandos
  del cliente de Minecraft incluye el token de sesión de la cuenta.
- El lector de consola (`for_each_line`) solo entrega una línea al llegar
  `\n`. Un server que pregunta algo sin salto de línea (Terraria: `Choose
  World:`) se vería colgado. Hay que tenerlo en cuenta para cualquier juego
  nuevo.

### Changed
- **Identidad propia** para no compartir nada con AnvilCraft: `identifier` y
  `productName` = `AnvilFork` (=> `%APPDATA%/AnvilFork`), binario `anvil-fork`,
  lib `anvil_fork_lib`, titulos de ventana, MSIX.
- **Actualizador desactivado** (`endpoints: []`, sin artefactos de actualizacion).
- **Puerto del Agent Bridge 8766** (AnvilCraft usa 8765); `scripts/probar-bridge.sh`
  apunta a `%APPDATA%/AnvilFork`.
- Version reiniciada a 0.1.0.

### Removed
- `.github/workflows/release.yml` (el fork no publica releases).
- Archivos basura versionados (`src-tauri/check_*.txt`, `src-tauri/debug.log`).

---

*Historial heredado de AnvilCraft Panel:*

## [Unreleased]

### Added
- **Azul Zulu section in Portable Java settings** (`src/lib/components/settings/InstanceSettings.svelte`): nueva sección UI entre Adoptium y "Java Args" que descarga Java 12, 13 y 14 desde `api.azul.com/metadata/v1/zulu/packages`. Cubre los huecos que Adoptium no distribuye (versiones no-LTS pre-17). **Crítico para modpacks que piden Java 14** (ej. SkyFactory One 1.0.7). Estructura en disco: `%APPDATA%/AnvilCraftPanel/runtimes/java/zulu-{12,13,14}/`.
- **Adoptium version expansion** (`src-tauri/src/commands/java.rs:20`): lista de versiones portables alineada con el catálogo oficial. De 6 versiones (`8, 11, 16, 17, 21, 25`) a 13 (`8, 11, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26`). Java 16 sigue pineado a `jdk-16.0.2+7` (special case preservado).
- **Forge version fetching** (`src-tauri/src/commands/versions.rs`): atajo para "forge" en `get_project_versions` que consulta `https://files.minecraftforge.net/maven/net/minecraftforge/forge/maven-metadata.xml` y parsea con regex. Antes el modal 404eaba contra PaperMC API (que no tiene proyecto "forge").

### Added
- **Módulos opcionales** (`src-tauri/src/modules/`, `src/lib/modules/`): estructura para integraciones que se compilan con su feature de Cargo y se activan desde Ajustes, apagadas por defecto. Solo pueden usar la API pública del núcleo (`runtime`, `settings`); un test lo hace cumplir.
- **Ajustes de la app** (`settings.rs`, `AppData/AnvilCraftPanel/settings.json`): cada módulo guarda su sección.

### Security
- **Importar un ZIP ya no impone qué se ejecuta en esta PC** (`security.rs`): se quita un `java_path` que no sea un Java instalado por el panel, se descartan argumentos de Java que cargan o ejecutan código (`-javaagent`, `@archivo`, `-XX:OnOutOfMemoryError=...`, `-Djava.*`...) conservando los de rendimiento (Aikar), el JAR debe ser un nombre simple y el estado vuelve a `Stopped`. La UI avisa qué se reseteó.
- **Arrancar rechaza un JAR fuera de la instancia** (`..`, ruta absoluta o unidad), como segunda barrera.
- **Advertencia obligatoria antes de importar** una instancia, con el detalle de qué se protege y qué no; si se quitó algo, una ventana muestra los valores exactos para poder restaurarlos.
- **El panel ya no pide íconos a internet**: el respaldo para instancias sin ícono usaba `ui-avatars.com` (enviaba el nombre de la instancia y sin conexión salía roto). Ahora es un ícono local fijo, y cualquier ícono que no cargue se reemplaza por él (`src/lib/utils/instanceIcon.ts`).
- **Ícono de instancias importadas**: solo imágenes de la app; un ícono inválido o una URL externa se reemplaza (arregla también el ícono roto al importar).
- **Addons: nombres validados antes de tocar archivos** (instalar, activar/desactivar, borrar). Un `plugin.yml` con `name: ../../..` ya no puede hacer borrar carpetas fuera de `plugins/`.

### Changed
- **Runtime de instancias** (`src-tauri/src/runtime/`): nueva única puerta para arrancar, detener, reiniciar y observar los procesos de los servidores. `commands/server.rs` queda como capa delgada para la UI; se eliminan `ChildProcessMap`, `LogBroadcaster` y `SpawnTimeMap`. Base para integraciones por módulos. Detalle y pruebas: `docs/AGENT_BRIDGE.md`.

### Fixed
- **Start doble dejaba un servidor huérfano** (también desde la UI): arrancar una instancia que ya corre ahora devuelve "Instance is already running" sin tocar el proceso. El fin de un proceso solo limpia su propia entrada.
- **Stop / comandos con el servidor apagado** devolvían éxito sin hacer nada: ahora devuelven "Instance is not running" y corrigen un estado viejo (`Running`/`Starting` tras un cierre brusco).
- **Force kill mataba servidores de carpetas parecidas** (`survival` mataba `survival-2`): ahora compara rutas por componentes.
- **Lectura de consola bloqueante en tareas async**: pasa a hilos dedicados y tolera líneas que no son UTF-8 válido.
- **Forge installer "program not found"** (`src-tauri/src/loaders/mods.rs:496` + `run_neoforge_installer:220`): el `Command::new("java")` requería `java` en el PATH de Windows. Cuando Java se instala desde el panel (Adoptium/Zulu), el ejecutable vive en `%APPDATA%/AnvilCraftPanel/runtimes/java/{ver}/bin/java.exe` y **no** se agrega al PATH. Ahora `find_any_java_executable()` busca en el directorio del panel antes de hacer fallback al PATH. Si no encuentra nada, error claro: *"Java not found. Install a Java runtime from Settings → Portable Java, or set the JAVA_HOME environment variable."* NeoForge se benefició del mismo fix preventivo.
- **Forge installer hangs at "Finalizing download... 100%"** (`src-tauri/src/loaders/mods.rs:471-668`): pipe buffer deadlock. `Stdio::piped()` + `.wait()` sin drain bloqueaba al installer a ~136MB cuando el buffer del OS se llenaba. Ahora se hace drain de stdout/stderr en tasks tokio paralelas (mismo patrón que `run_neoforge_installer`), con tee a `install.log` y progress events a la UI. Bonus: la UI ahora muestra "Forge: Patching 142/..." en vez de mentir con "Finalizing download... 100%".
- **Forge 1.21.x server start detection** (`src-tauri/src/loaders/mods.rs::find_forge_args_file`): el installer Forge 1.21.x pone `win_args.txt` en `<mc_dir>/` directamente, no en `<mc_dir>/libraries/`. El detector solo buscaba recursivamente en `libraries/`, así que caía al "Classic launch mode" (`java -jar server.jar`) y el server no arrancaba. Ahora prueba `mc_dir/win_args.txt` primero y hace fallback al recursive search (cubre NeoForge y Forge ≤ 1.20.x).
- **Forge version listing from the loader strategy** (`src-tauri/src/loaders/mods.rs::ForgeLoader::fetch_versions`): antes devolvía `not_implemented_yet("Forge")`. Ahora delega a `get_project_versions("forge")` (que ya consulta `maven-metadata.xml`) y mapea a `VersionMeta` con la URL del installer y la MC version requerida. La UI puede pedir el dropdown de versiones de Forge vía el contrato estándar del loader strategy.

### Notes
- **Migración desde RESPALDO**: estos features vienen de un respaldo local (`dev_log.md`) (entries 2026-07-01 y 2026-06-18) que no se habían pusheado a git. Ahora sincronizados.
- **Validado en instancia real** (`dasdasd`, %APPDATA%/AnvilCraftPanel/instances/dasdasd/): Forge 1.21.11-61.1.14 instala y arranca correctamente. `run.bat` abre puerto 25565, genera world nuevo, "Done (3.204s)". El bug del `win_args.txt` arriba fue el que bloqueaba el flujo end-to-end desde AnvilCraft. Catalog `tested: true` ahora.
- **Errores cosméticos en log de Forge** (no bloqueantes): `sun.misc.Unsafe`, `jna` (`Use --enable-native-access=...`), `io.netty kqueue/epoll Native` (macOS/Linux only, ignorados en Windows), `Failed to hack DnsContextFactory` (solo afecta conexión a servers externos por nombre), `Configuration file ... is not correct. Correcting` (Forge creando defaults en primer arranque). Todos son **ruido normal** de un server modded moderno en Windows con Java 26.

## [0.1.16] - 2026-08-02

### Changed
- MSIX build step ahora es opt-in via variable de repo `BUILD_MSIX`. El workflow ya no falla cuando MSIX no se quiere construir. Se setea en GitHub repo → Settings → Variables → Actions.

### Fixed
- `MSIX_CERT_PASSWORD` se pasa correctamente al step de PowerShell (antes faltaba en el bloque `env:` del workflow, requería re-tag para que funcionara).

## [0.1.15] - 2026-08-02

### Security
- **Moved hardcoded secrets to environment variables**:
  - `CURSEFORGE_API_KEY`: now loaded from `CURSEFORGE_API_KEY` env var (was hardcoded in `src-tauri/src/commands/curseforge.rs`).
  - `MSIX_CERT_PASSWORD`: now loaded from `MSIX_CERT_PASSWORD` env var (was hardcoded in `scripts/build-msix.ps1`).
- **Rotated exposed CurseForge API key** (was visible in git history before this commit).
- **Cleaned git history with `git-filter-repo`**: secret redactions applied to all 164 commits, then force-pushed.
- **Added `.env.example`** as a public template for required environment variables.
- **Updated `.gitignore`** to ignore `.env*` (allowing `.env.example` to be committed).
- **Enhanced `docs/SECURITY_AUDIT.md`** with full security analysis (XSS, command injection, path traversal, capabilities, secret remediation).

### Added
- **`.env.example`** template documenting `CURSEFORGE_API_KEY` and `MSIX_CERT_PASSWORD` variables.
- **Security section in `docs/SECURITY_AUDIT.md`** covering secret remediation, capabilities analysis, and threat model.

## [0.1.14] - 2026-08-02

### Changed
- **Version sync**: Sincronizada la versión a 0.1.14 en `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/msix/AppxManifest.xml` y badge de `README.md`. (Antes: 0.1.13 en Cargo, v0.1.2 en badge.)

### Removed
- **Dead code cleanup**: `src-tauri/src/lib/data/` (161 JSONs huérfanos de definiciones de Minecraft, ~11 MB). Verificado: 0 matches de `include_str!`/`include_bytes!`/`include_dir!`. La data real vive en `src/lib/data/` (lado Svelte).
- **Dead code cleanup**: `src/lib/i18n/` (carpeta muerta de traducciones, no se usaba — `i18n.ts` solo importa de `src/lib/locales/`).

### Added
- **i18n tooling**:
  - `scripts/translate.mjs` — genera traducciones base desde `en.json` con `@parvineyvazov/json-translator` (Google/Bing/Libre/DeepL/GPT, gratis, sin API key).
  - `scripts/validate-locales.mjs` — valida que todos los locales tengan la misma estructura de claves que `en.json` y reporta claves faltantes, sobrantes o vacías.
  - `npm run translate -- <código>` para generar un idioma.
  - `npm run translate:validate` para validar.
- **Documentación**:
  - `CONTRIBUTING.md` — guía de contribuidores (i18n, loaders, dev setup).
  - `docs/ARCHITECTURE.md` — mapa del proyecto, dónde cambiar cada cosa.
  - `docs/I18N.md` — guía completa de internacionalización.
  - `docs/TROUBLESHOOTING.md` — log de problemas conocidos y soluciones.
  - `.editorconfig` — formato consistente entre editores.
  - `.github/ISSUE_TEMPLATE/{bug_report,feature_request}.md`.
  - `.github/PULL_REQUEST_TEMPLATE.md`.

## [0.1.4] - 2026-04-20

### Added
- **Console Player Panel**: 
    - Real-time player tracking by parsing server logs (Join/Leave/List events).
    - **Reactive Sync**: Automatically detects and refreshes `max-players` limit from `server.properties` on server start and manual refresh.
    - **Full i18n Support**: All labels (Users, Slots, Roles) localized in English and Spanish.
    - Robust log parser supporting ANSI escape code stripping and multiple log formats.
    - High-resolution player avatars (64px) powered by MCHeads API.
    - UI Refinements: Increased typography sizes (+3px) for improved dashboard readability.
    - Compact and refined side panel design (`w-52`) with "Pixel Perfect" alignment.

## [0.1.3] - 2026-04-13

### Added
- **Java Environments**: Added support for **Java 25 (LTS)** in portable environments.
- **Port Management**: Bidirectional synchronization between the UI and `server.properties`.

### Changed
- **Instance Management**: 
    - In-place renaming of display names in the instance detail view.
    - Professional unification of app identifier (`AnvilCraftPanel`).
- **Java Support**: Fixed Java 16 downloads via archived JDK binaries.
- **Console**: Fixed overflow issues and scroll synchronization.

## [0.1.2] - 2026-04-12

### Added
- **Internationalization (i18n)**: 
    - Full support for English and Spanish using `svelte-i18n`.
    - Automatic language detection and manual toggle in settings.
- **Notification System**:
    - Replaced all native `alert()` calls with a custom, localized Toast notification system.
    - Improved UX with success/error/warning states.
- **Progress Tracking**:
    - Localized progress states for server installation and environment setup.

### Changed
- **UI/UX Refinement**:
    - Unified versioning and branding across the entire panel (`v0.1.2 Beta`).
    - Redesigned "About" section in settings for a more modern, compact look.
    - Simplified TopBar with integrated brand and version info.

## [Unreleased]

### Added
- **Feature Flags**: Centralized configuration in `src/lib/config/features.ts` to manage experimental features.
- **Console**: 
    - Implemented robust command autocomplete with `command_tree.json`.
    - Added argument parsers for `block`, `item`, `entity`.
    - Added custom scrollbar and "Pixel Perfect" styling to autocomplete menu.
- **Backend**:
    - Added `update_instance_icon` Tauri command.
    - Integrated Paper/Purpur/Velocity/Waterfall version fetching.

### Changed
- **Console UI**:
    - Increased font size to `text-base` (16px).
    - Refined selection color to Yellow (Minecraft style).
    - Improved navigation responsiveness (removed smooth scroll lag).
- **Core**:
    - Updated `InstanceDetail` to use global feature flags.
- **Refactorización de Backend (Rust)**:
  - Se dividió `lib.rs` en módulos (`commands/`, `models.rs`) para mejorar la mantenibilidad.
  - Comandos organizados en categorías: `instance`, `server`, `system`, `versions`.
- **Refactorización de Frontend**:
  - `InstanceDetail.svelte` descompuesto en `ConsoleView.svelte` y `InstanceSettings.svelte`.

### Fixed
- **Console**:
    - Fixed "Text Drift" by preserving exact whitespace in syntax highlighting.
    - Fixed "Unexpected token" syntax error in console logic.
