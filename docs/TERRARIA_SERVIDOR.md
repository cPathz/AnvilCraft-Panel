# Servidor dedicado de Terraria — qué es, qué necesita y cómo se maneja

> **Estado:** investigación (2026-11-20), solo lectura de páginas web: no se
> descargó ni ejecutó nada. Base para la etapa 4 de `docs/MULTI_JUEGO.md`.
> Marcas: **[V]** verificado en la página citada; **[P]** lo dice una página
> no oficial o vieja; **[M]** de memoria o deducción, **sin confirmar**.
> Todo lo [P]/[M] se confirma con un server real antes de escribir código.

## 1. Las tres variantes

> Cómo ofrecer las tres en el panel, eligiendo la versión: `TERRARIA_TIPOS.md` (2026-11-28).

| | Vanilla (Re-Logic, oficial) | TShock | tModLoader |
|---|---|---|---|
| Qué es | el servidor del juego, tal cual | vanilla + administración (cuentas, permisos, regiones, baneos, API REST) | Terraria **con mods** |
| Versión actual | **1.4.5.8** [V] | **6.2.1**, para Terraria 1.4.5.8 [V] | **2026.09.3.1**, sobre Terraria **1.4.4** (la versión para 1.4.5 todavía no es estable) [V] |
| Descarga | `https://terraria.org/api/download/pc-dedicated-server/terraria-server-1458.zip`; lista de versiones en `https://terraria.org/api/get/dedicated-servers-names` [V] | GitHub `Pryaxis/TShock`, releases, asset `TShock-6.2.1-for-Terraria-1.4.5.8-win-x64-Release.zip` (~34 MB) [V] | GitHub `tModLoader/tModLoader`, releases, asset `tModLoader.zip` (~58 MB) [V] |
| **Hash para verificar la descarga** | **No publica** [V] | **Sí**: SHA-256 por archivo en GitHub, más "release attestation" [V] | **Sí**: SHA-256 por archivo en GitHub [V] |
| Licencia | EULA de Re-Logic; descarga gratis y pública [M] | GPL-3.0 [V] | código abierto (licencia exacta sin verificar) [M] |
| Requisitos en Windows | .NET Framework 4.0 **y XNA Framework**, que "se instalan con el cliente de Terraria" [V]. En una PC sin el juego habría que instalarlos aparte [M] | **.NET 9 Runtime** [V] | **.NET 8**; su script baja un `dotnet` portable a la carpeta [V] |
| ¿Hace falta comprar el juego? | para el **server** no (zip sin login); el **jugador** sí [M] | igual [M] | el jugador necesita Terraria comprado [V] |
| Ejecutable | `TerrariaServer.exe` [V] | `TShock.Server.exe` (ya no `TerrariaServer.exe`) [V] | `start-tModLoaderServer.bat` → `dotnet tModLoader.dll -server …` [V] |

**Compatibilidad entre versiones (importante):** el jugador tiene que tener la
**misma versión** que el server. Un cliente vanilla 1.4.5.8 **no entra** a un
server de tModLoader (1.4.4), y jugadores vanilla y tModLoader no juegan
juntos [V]. El panel tiene que mostrar la versión del server bien visible.

## 2. Cómo se arranca sin que se quede preguntando

El servidor vanilla, sin configuración, **pregunta por la consola** (stdin):
qué mundo usar, cuántos jugadores, qué puerto, si abrir el puerto solo y la
contraseña [V/P]. Un panel no puede contestar eso a ciegas, así que **todo se
le pasa al arrancar**:

```
TerrariaServer.exe -config serverconfig.txt
```

con un `serverconfig.txt` (formato `clave=valor`, `#` para comentarios) [V]:

| Clave | Para qué | Ejemplo |
|---|---|---|
| `world` | ruta **absoluta** del mundo (`.wld`) | `...\instances\mi-server\server\worlds\Mundo.wld` |
| `autocreate` | si el mundo no existe, crearlo: 1 chico, 2 mediano, 3 grande | `2` |
| `worldname` | nombre del mundo nuevo | `Mundo` |
| `difficulty` | 0 Normal, 1 Experto, 2 Maestro, 3 Viaje | `0` |
| `worldpath` | carpeta de mundos (para **no** usar `Documentos\My Games`) | `...\server\worlds` |
| `maxplayers` | 1 a 255 | `8` |
| `port` | puerto | `7777` |
| `password` | contraseña del server (vacío = sin) | |
| `motd` | mensaje de bienvenida | |
| `banlist` | archivo de baneos | `banlist.txt` |
| `secure` | protección anti-trampas | `1` |
| `upnp` | que el server intente abrir el puerto en el router | `0` |
| `language` | idioma de la consola | `en-US` |
| `seed`, `npcstream`, `priority`, `journeypermission_*` | avanzados | |

Lo mismo existe como argumentos (`-world`, `-autocreate`, `-worldname`,
`-port`, `-maxplayers`, `-password`, `-noupnp`, `-secure`, `-banlist`,
`-steam`, `-lobby friends|private`, `-ip`…) [V]. **Recomendación:** config +
`-noupnp` siempre (el panel no debe tocar el router por su cuenta), y probar
con un server real que **ninguna** pregunta aparezca.

**Extras por variante:**

| Variante | Argumentos útiles para el panel |
|---|---|
| TShock | `-configpath <dir>` (config, logs y base de datos dentro de la instancia), `-worldselectpath`, `-difficulty`, `-logpath`, `-autoshutdown`. Lo que va por línea de comandos **gana** sobre el config [V] |
| tModLoader | **siempre** `-nosteam` (o `-steam -lobby …`): si no, su script **pregunta por stdin** si usar Steam [V]. `-tmlsavedirectory <dir>` para guardar todo dentro de la instancia, `-modpath`, `-modpack` [V] |

## 3. La consola

| Momento | Qué escribe | Confianza |
|---|---|---|
| Listo para jugadores | `Listening on port 7777`, `Type 'help' for a list of commands.`, `: Server started` | [P] (transcripción no oficial de v1.4.1.2). Detectar la **subcadena** `Server started`; confirmar con un server real |
| Generando/cargando mundo | líneas tipo `Loading world data: 45%`, `Settling liquids: N%`, `Saving world data: N%` | [M]: no se sabe si reescribe la línea con `\r` o escribe una línea por cambio |
| Jugador entra / sale | `<nombre> has joined.` / `<nombre> has left.` (mensajes del juego) | [V] el texto existe; **[M]** que salga igual en la consola del server |
| Apagado | `exit` guarda y termina | [V] el comando; el texto [M]: lo seguro es esperar a que el proceso termine |
| Colores | usa colores de .NET, que **no** generan códigos ANSI con la salida redirigida | [M] |
| Codificación | sin verificar | leer como bytes y decodificar con reemplazo, como ya hace `for_each_line` |

**Detalle importante para el panel:** las preguntas (`Choose World:`) se
escriben **sin salto de línea**. Hoy el lector de consola del panel espera
`\n` para entregar una línea, así que una pregunta quedaría invisible y el
server parecería colgado. Ver `docs/MULTI_JUEGO.md` §3b (líneas sin salto).

## 4. Comandos de consola (para la lista del bridge)

En la consola del server se escriben **sin** `/` [V].

### Vanilla [V]

| Comando | Qué hace | Riesgo |
|---|---|---|
| `help`, `playing`, `version`, `time`, `port`, `maxplayers`, `motd` (solo), `death`, `pvpdeath`, `alldeath`, `allpvpdeath` | consultar | lectura |
| `password` **sin argumento** | **muestra la contraseña del server** | ⚠️ filtra un secreto: no debe ir en "lectura" para una IA |
| `say <msg>` | mensaje a todos | bajo |
| `save`, `clear`, `dawn`, `noon`, `dusk`, `midnight`, `settle` | guardar / hora / líquidos | bajo |
| `motd <msg>` | cambia la bienvenida | moderado |
| `kick <jugador>` | expulsa | moderado |
| `ban <jugador>` | banea (se deshace editando `banlist.txt`) | **peligroso** |
| `password <pw>` | cambia la contraseña | **peligroso** |
| `exit` | guarda y apaga | **peligroso** |
| `exit-nosave` | apaga **sin guardar** (se pierde progreso) | **peligroso** |

### TShock (además de lo anterior) [V, del código fuente]

| Riesgo | Comandos |
|---|---|
| **Peligrosos** | `off`/`exit`/`stop`, `off-nosave`/`exit-nosave`/`stop-nosave`, `ban`, `user` (crea/borra cuentas y contraseñas), `group`, `tempgroup` (permisos), `sudo`/`su` (ejecuta como otro), `serverpassword`, `password`, `setup`, `reload`, `rest` (API REST), `whitelist`, `hardmode`, `evil`, `worldmode`, `butcher`, `spawnboss`/`spawnmob`, `kill`, `uploadssc`/`overridessc` |
| Moderados | `kick`, `mute`, `region`, `itemban`/`projban`/`tileban`, `give`/`item`, `godmode`, `tp`…, `time`, `wind`, `worldevent`, `grow`, `settle`, `save` |
| Lectura | `help`, `playing`/`online`/`who`, `version`, `serverinfo`, `worldinfo`, `userinfo`, `motd`, `rules`, `death`… |

**Primer arranque de TShock** [V]: imprime un **código de setup** en la
consola. El dueño entra al juego, escribe `/setup <código>`, crea su usuario
con `/user add <nombre> <clave> owner` y vuelve a escribir `/setup` para
desactivarlo. Ese código es un **secreto**: quien lo tenga se vuelve dueño
del server. El panel debe mostrarlo **solo** al usuario del panel, y el
bridge **no** debe entregarlo a una IA (ver §7).

## 5. Red: cómo se conecta un jugador

| Tema | Dato |
|---|---|
| Puerto | **7777 TCP** por defecto [V] (la wiki sugiere abrir también UDP en la nube; el juego usa TCP [M]) |
| Cómo entra el jugador | Multijugador → **Unirse por IP** → IP y puerto [M] |
| En la misma casa (LAN) | IP local de la PC del server + permitir el 7777 en el firewall de Windows [V] |
| Desde internet | abrir el puerto en el router (con **doble NAT** no alcanza con uno, ver `docs/TUNELES.md`), una VPN que todos instalen (Hamachi/Radmin) [V], o el **túnel** (objetivo 2 del fork) |
| UPnP | el server puede intentar abrir el puerto solo; "no siempre funciona" [V]. El panel lo desactiva (`-noupnp`) |
| Por Steam | `-steam -lobby friends` deja entrar a los **amigos de la cuenta de Steam** abierta en la PC del server [V]. Que esto evite abrir puertos (relay de Steam) **no está confirmado** [M]. Ver `docs/STEAM_AMIGOS.md` |

## 6. Archivos y recursos

| Qué | Dónde (dentro de la instancia, según el diseño) |
|---|---|
| Programa del server | `server/` (contenido del zip) |
| Mundos | `server/worlds/` vía `worldpath` / `world` absoluto. Si no se configura, van a `Documentos\My Games\Terraria\Worlds` [V], **fuera** de la instancia: exportar/importar no los incluiría |
| Respaldo del mundo | `.wld.bak` junto al mundo [P] |
| Baneos | `banlist.txt` [V] |
| TShock | `tshock/config.json`, `sscconfig.json`, `tshock.sqlite` (cuentas; si se pierde, hay que rehacer el setup), plugins en `ServerPlugins/` [V] |
| tModLoader | mods en `Mods/` con `enabled.json`; mundos `.wld` + `.twld`; logs en `tModLoader-Logs/` [V] |

| Recurso | Dato |
|---|---|
| RAM vanilla | ~**500 MB libres** para un mundo chico; sube con el tamaño y los jugadores [V] |
| tModLoader | depende de los mods: varios GB con packs grandes [M] |
| CPU | mayormente un solo hilo: importa la velocidad por núcleo [M] |
| Sin jugadores | el server vanilla **hiberna** (el tiempo del mundo no avanza) [V] |
| Guardado | autoguardado periódico; al apagar solo guarda con `exit` (no con `exit-nosave` ni matando el proceso) [V] → el panel **siempre** apaga con `exit` y solo mata el proceso como último recurso |

## 7. Lo que esto significa para AnvilFork

| Tema | Decisión propuesta |
|---|---|
| **Por cuál variante empezar** (cambia la D4 de `MULTI_JUEGO.md`) | **TShock primero.** Publica SHA-256 (el panel puede **verificar** la descarga), es código abierto, usa .NET 9 (no depende de XNA ni del cliente del juego) y tiene administración real. Vanilla no publica hash: solo HTTPS al dominio oficial. tModLoader después (otra versión de Terraria y otro runtime) |
| Instalación | bajar el zip, **verificar el SHA-256** contra el valor publicado (fijado en el código y revisado a mano en cada actualización), extraer con las defensas de `security.rs`, comprobar que exista .NET 9 y, si falta, decirlo claro (no instalar runtimes por su cuenta sin preguntar) |
| Arranque | siempre con config + argumentos que eviten **todas** las preguntas; mundos, config, logs y base de datos **dentro** de la instancia |
| Listo / apagado | listo = `Server started` (confirmado, §10); apagado = `exit` (TShock: `off`), esperar a que el proceso termine, y matar solo como último recurso. En Windows los comandos van por stdin en **UTF-16LE** (§10.1) |
| Perfil de consola | ✅ confirmado con un cliente (§10.4): `X (país) has joined.`, `X has joined. IP: ...`, `X has left.`; en el log de TShock con `Broadcast:` |
| Bridge (IA) | lista de comandos **propia de Terraria**, cerrada por defecto. `password` sin argumento y el código de `setup` **nunca** llegan a una IA (son secretos) |
| Versiones | mostrar la versión de Terraria del server; avisar que el jugador necesita la misma |

### Pendiente de confirmar con un server real (antes de codear)

> **2026-11-21:** resultados de la prueba real en §10. Confirmados los
> puntos 1, 2, 3, 5, 6 y 7. Falta el 4. El 5 necesitó una investigación:
> por stdin, Terraria en Windows espera los comandos en **UTF-16LE** (§10.1).

1. Texto exacto de "listo" en vanilla y en TShock 6.2.1.
2. Si el progreso del mundo usa `\r` o líneas nuevas.
3. Que con config + `-noupnp` no aparezca **ninguna** pregunta.
4. Formato real de entrar/salir de un jugador en la consola. ✅ §10.4 (2026-11-22).
5. Si TShock acepta comandos sin `/` en la consola.
6. Codificación de la salida en Windows (.NET 9).
7. Re-leer el SHA-256 de cada zip directamente en GitHub (no copiarlo de este documento).

## 8. Formulario "Crear instancia · Terraria" (diseño aprobado 2026-11-21)

Luis vio una muestra y la aprobó; la variante para empezar es **TShock**
(confirma la D4). Se implementa en la etapa 3/4 de `MULTI_JUEGO.md`, no antes.

| Campo | Opciones | Va a… |
|---|---|---|
| Nombre | texto | `instance.json` |
| Variante | **TShock** (recomendado) · Vanilla · tModLoader, con una nota de qué implica cada una (versión de Terraria, con qué entran los amigos, si la descarga se verifica, qué runtime pide) | motor de la instancia (D1) |
| Mundo | **Crear nuevo**: nombre, tamaño (chico/mediano/grande → `autocreate` 1/2/3), dificultad (Normal/Experto/Maestro/Viaje → `difficulty` 0-3), semilla opcional. **Usar uno mío**: elegir un `.wld` que se **copia** a `server/worlds/` (nombre validado con `security.rs`) | `serverconfig.txt` |
| Jugadores máx. | 1-255, por defecto 8 | `maxplayers` |
| Puerto | por defecto 7777; avisar si está ocupado | `port` |
| Contraseña | opcional, campo oculto. **Secreto:** no se imprime en logs ni llega al bridge | `password` |
| Avanzadas (plegado) | MOTD; anti-trampas (`secure`, activado); "dejar entrar a mis amigos de Steam" (`-steam -lobby friends`) | config / argumentos |
| Requisito | línea de estado: ".NET 9 instalado / falta". Si falta, decirlo y enlazar la descarga oficial de Microsoft; **no** instalar runtimes sin preguntar | comprobación al abrir |

**Dato real de la PC de Luis (2026-11-21):** `dotnet` **no está instalado**.

### .NET "portable", como el Java del panel (decisión 2026-11-21)

La app la van a usar otras personas: **no** se les pide instalar .NET en el
sistema. El panel baja el runtime a su carpeta, igual que hoy baja Java:

| Tema | Dato |
|---|---|
| De dónde | Microsoft publica el runtime como **zip** sin instalador: `dotnet-runtime-<ver>-win-x64.zip` en `builds.dotnet.microsoft.com` [V] |
| Verificación | el índice oficial `release-metadata/<canal>/releases.json` trae el **SHA-512** de cada zip [V]. Mejor que lo de Java (Adoptium) |
| Dónde queda | `%APPDATA%/AnvilFork/runtimes/dotnet/<ver>/`, sin admin y sin tocar el sistema. **Implementado en la 4.2** (`games/terraria/install.rs`): versión, URL y SHA-512 fijos en el código |
| Cómo lo usa TShock | `TShock.Server.exe` busca el runtime en la variable `DOTNET_ROOT`; el panel se la pone **solo al proceso del server** [M: comportamiento documentado de .NET, **confirmar** con el server real] |
| tModLoader | ya trae su propio `dotnet` portable [V] |

**⚠️ Soporte de .NET (verificado 2026-11-21 en el índice oficial):**

| Canal | Última | Estado |
|---|---|---|
| .NET 8 (tModLoader) | 8.0.34 | **sin soporte desde 2026-11-10** |
| .NET 9 (TShock 6.2.1) | 9.0.23 | **sin soporte desde 2026-11-10** |
| .NET 10 | 10.0.15 | con soporte hasta 2028-11-14 |
| .NET 11 | 11.0.0 | con soporte hasta 2028-11-14 |

TShock 6.2.1 compila para `net9.0` [V, `TShockAPI.csproj`]; sus notas dicen
que el paso a .NET 10 es "lo siguiente" [V], pero todavía no salió. Un
runtime sin soporte ya no recibe parches de seguridad, y un server abierto a
internet es justo donde importa. Qué hacer:
1. Usar la última 9.0.x (9.0.23) mientras tanto, y avisarlo en el panel.
2. Probar si TShock corre sobre .NET 10 con `DOTNET_ROLL_FORWARD=Major`
   [M: puede funcionar o no; **probar** antes de ofrecerlo].
3. Pasar a .NET 10 en cuanto TShock publique esa versión.

**Decisión (2026-11-22, Luis):** probar primero .NET 10. **Resultado:
funciona igual que .NET 9** (§10.2). El panel usa **.NET 10.0.15** con
`DOTNET_ROLL_FORWARD=Major` (solo en el proceso del server) y vuelve a
.NET 9 si una versión de TShock dejara de correr así.

### Cómo lo hace Pterodactyl (eggs oficiales, leídos 2026-11-21)

Repo `pterodactyl/game-eggs`, carpeta `terraria/` [V]:

| Egg | Runtime (imagen Docker) | Instalación |
|---|---|---|
| `tshock` (exportado 2024-12-29) | `yolks:dotnet_6`, **más viejo** que el .NET 9 que pide TShock 6.2.1: no se actualizó | baja el zip de la API de GitHub de Pryaxis |
| `tshock-legacy` | `yolks:mono_latest` (TShock viejo con Mono) | igual |
| `tModloader` | `yolks:dotnet_8` / `dotnet_6` | releases de GitHub de tModLoader |
| `Terraria Vanilla` | `yolks:debian` (binario Linux) | `terraria.org/api/download/...` |

- **Misma idea que la nuestra:** el runtime viaja con el server (en una
  imagen de contenedor), no se instala en el sistema. Lo nuestro es el
  equivalente en Windows sin Docker: una carpeta `runtimes/`.
- **Ninguno verifica el hash** de lo que descarga.
- El egg de TShock quedó atrás en la versión de .NET: mantener la versión
  del runtime al día es un trabajo continuo, no algo de una sola vez.
- Los hosts de paga suelen usar Pterodactyl o paneles parecidos con
  contenedores [M: sus detalles no son públicos].

### Un Pterodactyl real con el egg "Terraria Vanilla" (leído 2026-11-21)

| Dato | Valor |
|---|---|
| Imagen | `ghcr.io/ptero-eggs/yolks:debian`: usa el **binario de Linux** (`TerrariaServer.bin.x86_64`), que no pide XNA ni .NET instalados |
| Arranque | `./TerrariaServer.bin.x86_64 -config serverconfig.txt` |
| "Listo" que usa | **`Type 'help' for a list of commands`** |
| Apagado | `exit` |
| Instalación | toma la versión más nueva de `terraria.org/api/get/dedicated-servers-names` y baja el zip de `terraria.org/api/download/pc-dedicated-server/`. **No verifica** la descarga |
| Variables | `TERRARIA_VERSION` (latest), `WORLD_NAME`, `MAX_PLAYERS` (8), `WORLD_SIZE` (1-3), `WORLD_DIFFICULTY` (0-3), `SERVER_MOTD`, `WORLD_SEED`, `PASSWORD`, `NPCSTREAM` |
| Cómo llegan al server | el panel reescribe `serverconfig.txt` (claves `worldpath`, `worldname`, `world`, `difficulty`, `autocreate`, `port`, `maxplayers`, `motd`, `seed`, `password`, `npcstream`) |

**Qué nos confirma:**
- El formulario de §8 pide casi lo mismo que este egg, así que va bien
  encaminado. Agregar `npcstream` a las opciones avanzadas.
- El método "todo por `-config serverconfig.txt`" funciona en la práctica
  para que el server no pregunte nada (en Linux; falta confirmarlo en
  Windows).
- Para el punto 1 de la lista de pendientes: un panel real usa `Type 'help'
  for a list of commands` como "listo". Se toma como el **candidato
  principal**, junto con `Server started`, y se confirma con TShock en
  Windows.

## 9. Qué se puede cambiar (el "server.properties" de Terraria)

Fuentes, 2026-11-21: el `serverconfig.txt` de ejemplo que viene **dentro del
zip oficial** 1.4.5.8 (bajado a una carpeta aislada, sin ejecutar nada) [V] y
`TShockAPI/Configuration/TShockConfig.cs` de TShock [V].

### 9a. Vanilla y TShock: `serverconfig.txt` (35 claves + 15 de Viaje)

| Grupo | Claves | Para el panel |
|---|---|---|
| Mundo | `world`, `autocreate` (1-3), `worldname`, `difficulty` (0 clásico, 1 experto, 2 maestro, 3 viaje), `seed`, `worldpath`, `worldrollbackstokeep` (respaldos rotativos, ej. 2) | formulario de creación (§8); `worldpath` siempre dentro de la instancia |
| Semillas especiales | `seed_celebration`, `seed_theconstant`, `seed_notthebees`, `seed_notraps`, `seed_fortheworthy`, `seed_remix`, `seed_drunk`, `seed_zenith` (0/1; pisan la semilla de texto) | casillas en "avanzadas" al crear |
| Red y acceso | `port`, `maxplayers` (1-255), `password`, `motd`, `banlist`, `secure` (anti-trampas), `upnp`, `language` (12 idiomas, `es-ES` entre ellos) | pestaña "Propiedades"; `upnp=0` siempre |
| Rendimiento | `npcstream` (0-60), `priority` (0 tiempo real … 5 baja), `slowliquids` | "avanzadas" |
| Modo Viaje | 15 `journeypermission_*` (0 nadie, 1 solo el host, 2 todos) | solo si `difficulty=3` |

⚠️ El ejemplo oficial trae **`priority=1` (Alta) activado** (la única línea
sin `#`). El panel **no** copia ese archivo: escribe el suyo con `priority=3`
(Normal) o sin esa clave, para no robarle CPU al resto de la PC.

Lo mismo se puede pasar por argumentos (lista en la cabecera del ejemplo):
`-config`, `-port`, `-players`, `-pass`, `-world`, `-autocreate`, `-banlist`,
`-worldname`, `-secure`, `-noupnp`, `-steam`, `-lobby friends|private`, `-ip`,
`-forcepriority`, `-disableannouncementbox`, `-announcementboxrange`, `-seed`.

Contenido de `Windows/` en el zip: `TerrariaServer.exe`, `ReLogic.Native.dll`,
`serverconfig.txt`, `start-server.bat`, `changelog.txt`. SHA-256 del zip que
se bajó (`terraria-server-1458.zip`, 46.415.317 bytes): `f513a4ac…8334`.
Re-Logic no lo publica; sirve para notar si cambia el archivo de la misma
versión.

### 9b. Solo TShock: `tshock/config.json` (~145 opciones en 7 grupos)

| Grupo | Lo que conviene mostrar en el panel | Por defecto |
|---|---|---|
| Server | `MaxSlots`, `ServerPassword`, `ServerName`/`UseServerName`, `ReservedSlots` | 8, vacío, —, 20 |
| Respaldos y guardado | `AutoSave`, `BackupInterval` (min), `BackupKeepFor` (min), `SaveWorldOnCrash`, `SaveWorldOnLastPlayerExit` | sí, 10, 240, sí, sí |
| Mundo y reglas | `PvPMode`, `SpawnProtection`/`SpawnProtectionRadius`, `DisableBuild`, `DisableHardmode`, `HardcoreOnly`/`MediumcoreOnly`, `ForceTime`, `ForceXmas`/`ForceHalloween`, `MaxHP`/`MaxMP`, `RespawnSeconds` | normal, no/10, no, no, no, normal, no, 500/200, 0 |
| Acceso | `EnableWhitelist`, `RequireLogin`, `DisableLoginBeforeJoin`, `MinimumPasswordLength`, `MaximumLoginAttempts` | no, no, no, 4, 3 |
| Anti-abuso | umbrales de tiles/proyectiles/daño (`TileKillThreshold`, `ProjectileThreshold`, `MaxDamage`…) y si expulsan | 200…, no expulsan |
| Chat | `CommandSpecifier` (`/`), `EnableGeoIP`, `DisplayIPToAdmins`, formato y colores | `/`, **sí**, **sí** |
| Base de datos | SQLite (`tshock.sqlite`) por defecto; MySQL/Postgres opcionales | SQLite |
| API REST | `RestApiEnabled`, `RestApiPort` (7878), `ApplicationRestTokens` | **apagada**, 7878 |

**Seguridad y privacidad:**
- **Secretos** (nunca en logs, en la UI sin ocultar ni por el bridge):
  `ServerPassword`, `MySqlPassword`, `PostgresPassword`,
  `ApplicationRestTokens`, además de `password` del `serverconfig.txt` y el
  código de `setup` (§4).
- La **API REST** abre otro puerto (7878) con control total del server: el
  panel la deja **apagada** y avisa si alguien la enciende.
- `EnableGeoIP` y `DisplayIPToAdmins` vienen encendidos: anuncian el país y
  muestran la IP de cada jugador a los admins. Es un tema de privacidad de
  los jugadores; el panel puede proponer apagarlos.

### 9c. Cómo encaja en el panel

Igual que la pestaña "Propiedades" de Minecraft: una pestaña por juego con
las opciones más usadas con nombre en español y control adecuado (número,
casilla, lista), y un editor del archivo completo para el resto. El panel
**es dueño** del `serverconfig.txt` (lo regenera desde los ajustes de la
instancia, como hace el egg de Pterodactyl); el `config.json` de TShock se
edita en el lugar, sin borrar las claves que el panel no conoce.

## 10. Prueba real de TShock en Windows (2026-11-21)

Se hizo en una carpeta de prueba aislada (scratchpad), sin instalar nada:

- TShock 6.2.1 win-x64: **SHA-256 verificado** contra el `digest` de la API
  de GitHub.
- .NET 9.0.23 portable: **SHA-512 verificado** contra `releases.json`.
- Zips extraídos con control de zip-slip.
- Server escuchando solo en `127.0.0.1:7777`.
- Código de setup tapado en los logs.

Cuatro corridas: mundo nuevo, mundo ya creado, prueba mínima de
comandos (con y sin sandbox) y prueba de `save`.

| # | Dato pendiente (§7) | Resultado |
|---|---|---|
| 1 | Texto de "listo" | ✅ En orden: `Listening on port 7777`, `Type 'help' for a list of commands.` y, **al final**, `Server started` (después de las líneas de setup). Para el panel: **`Server started`** |
| 2 | ¿Progreso con `\r`? | ✅ **No.** 0 `\r` sueltos; cada porcentaje es una línea con CRLF (`Creating underworld 12%`). El lector actual sirve |
| 3 | ¿Aparece alguna pregunta? | ✅ **Ninguna** con `-world <ruta> -autocreate 1 -worldname -difficulty -ip -port -maxplayers` |
| 4 | Formato de entrar/salir | ⏳ Sin probar (hace falta un cliente) |
| 5 | Comandos sin `/` | ✅ **Sí, pero por stdin hay que mandarlos en UTF-16LE** (ver §10.1). En UTF-8/ASCII no llegaban: ni `version`, `playing`, `help` ni `save` (no cambió la fecha del `.wld`), y `off`/`exit` no apagaban el server. Con UTF-16LE: `save` → `Server executed: /save.` y guarda el mundo; `exit` apaga limpio (código 0) |
| 6 | Codificación | ✅ Todo ASCII, UTF-8 válido, fin de línea CRLF |
| 7 | SHA-256 del zip | ✅ `5f57eda7…ece40`, leído de la API de GitHub (`digest`) |

**Otros datos:**
- **.NET portable funciona:** `DOTNET_ROOT` apuntando a la carpeta del zip
  de .NET. No hizo falta instalar nada.
- **Tiempos:** primer arranque con un mundo chico nuevo, ~55 s (la mayor
  parte es generar el mundo). Con el mundo ya creado, ~4-5 s.
- **No descarga nada al arrancar:** `bin/` tenía 10 archivos antes y
  después.
- **Sin procesos hijo:** el PID que lanza el panel es el server (a
  diferencia del `java` de Oracle).
- **Lo que crea TShock** en su carpeta: `tshock/config.json`, `motd.txt`,
  `rules.txt`, `sscconfig.json`, `tshock.sqlite`, `whitelist.txt`,
  `tshock.pid`, `logs/` y **`setup-code.txt`**. Este último es un archivo
  con el **secreto** de setup: el panel no debe mostrarlo, exportarlo ni
  pasarlo al bridge.
- **Al matarlo:** el siguiente arranque avisa `TShock was improperly shut
  down`.
- **`TShock.Installer.exe`** (viene en el zip) solo baja **.NET 9.0.0**,
  sin verificar la descarga (en su código dice "todo hash check") y desde
  `dotnetcli.azureedge.net`. Nuestro método (9.0.23 con SHA-512) es mejor;
  el panel **no** usa el instalador.

### 10.1 Por qué no llegaban los comandos (resuelto el mismo día)

**Causa:** al arrancar, Terraria (`Terraria.Program.InitializeConsoleOutput`,
en `OTAPI.dll`) cambia `Console.InputEncoding` a **UTF-16**, para aceptar
texto Unicode desde una consola de verdad. En una consola real eso no
importa (Windows entrega caracteres, no bytes). Pero si stdin es una
**tubería** o un archivo, .NET lee los bytes como UTF-16: `save\r\n` en
ASCII se vuelve 3 caracteres basura, **sin salto de línea**, y
`Console.ReadLine()` espera para siempre. No da error ni aviso.

Cómo se llegó, con pruebas reales (carpeta aislada, solo `127.0.0.1`):

| Prueba | Resultado |
|---|---|
| Server oficial de Windows 1.4.5.8 por tubería | ⛔ No arranca: necesita **Microsoft XNA Framework 4.0** instalado (otro motivo para TShock primero: vanilla en Windows no es portable) |
| TShock en **pseudoterminal (ConPTY)** | ✅ `save` guarda, `exit` apaga (código 0) |
| TShock con stdin = **archivo** con los comandos | ❌ no lee nada: descarta un problema de tiempos de la tubería |
| Revisar el IL de `OTAPI.dll` (solo lectura) | la lectura es un `Console.ReadLine()` normal; el único que toca la entrada es `set_InputEncoding` |
| TShock por **tubería mandando UTF-16LE** | ✅ `save` → `Server executed: /save.` y guarda; `exit` apaga limpio, código 0 |

**Para el panel:**
- La forma de **escribir** a la consola depende del juego: Minecraft en
  UTF-8, Terraria (TShock y, casi seguro, vanilla y tModLoader, que
  comparten el código de Terraria; **sin probar**) en **UTF-16LE**, sin BOM.
  Hoy el runtime hace `writeln!(stdin, "{line}")` (UTF-8): en la etapa 1
  esto pasa a ser un dato del `GameStrategy`.
- Codificar **la línea completa** de una vez: un byte suelto desalinea
  todo lo que venga después.
- No hace falta ConPTY ni API REST. La tubería actual sirve.
- Apagado: mandar `exit` (TShock guarda el mundo y sale); matar solo como
  último recurso, porque matar **no guarda** (queda el autoguardado y los
  respaldos de TShock, `BackupInterval`).
- La **salida** sí llegó como UTF-8/ASCII. Falta probar texto no ASCII
  (acentos, nombres de jugador) en la salida y en los comandos.
- En Linux (Pterodactyl) los eggs mandan texto normal y funciona: el cambio
  de codificación de entrada parece afectar solo a Windows (**sin probar**).

### 10.2 TShock 6.2.1 sobre .NET 10 (2026-11-22)

Misma carpeta aislada, solo `127.0.0.1`, código de setup tapado.
`dotnet-runtime-10.0.15-win-x64.zip` (36.980.907 bytes) de
`builds.dotnet.microsoft.com`, **SHA-512 verificado** contra
`release-metadata/10.0/releases.json`, extraído con control de zip-slip.

| Prueba | Resultado |
|---|---|
| Control: solo .NET 10, **sin** roll-forward | ⛔ No arranca (código 150: pide `Microsoft.NETCore.App 9.0.0` y solo encuentra 10.0.15). Prueba que en las demás corridas no hay un .NET 9 escondido |
| Con `DOTNET_ROLL_FORWARD=Major` | ✅ Arranca, `save` guarda, `exit` apaga (código 0) |
| Mundo nuevo (chico) generado en .NET 10 | ✅ ~70 s (en .NET 9, ~60 s), 0 errores en el log de TShock |
| 6 rondas arrancar → `exit`, por runtime | ✅ .NET 9: 6/6 · .NET 10: 6/6 (apaga en ~1 s) |
| 6 rondas arrancar → `save` → `exit`, por runtime | ✅ .NET 9: 6/6 · .NET 10: 6/6 |
| 5 rondas mandando `exit` **durante el arranque** (después de `Type 'help'`, antes de `Server started`) | ⚠️ **Se cuelga en los dos:** .NET 9 en 4/5, .NET 10 en 3/5 |

**El cuelgue no es de .NET 10, es de TShock:** si `exit` llega mientras
todavía arranca, guarda el mundo (`World saved`), anuncia `Server shutting
down!` y el proceso **no termina nunca** (más de 90 s). Las primeras
pruebas parecían culpar a .NET 10 porque el script daba por "listo" al
server con `Type 'help'`, que sale **antes** de `Server started`.

**Para el panel:**
- "Listo" es **solo** `Server started` (nunca `Type 'help'`).
- Si piden Detener mientras arranca: esperar a `Server started` y recién
  ahí mandar `exit`. Y siempre un plazo: si el proceso no termina, matarlo
  como último recurso (el mundo ya se guardó: el log dice `World saved`
  antes de colgarse).

### 10.3 El `serverconfig.txt` del panel con TShock (2026-11-22)

Con el formato que escribe `games/terraria/mod.rs` (`-config <archivo>
-noupnp`, .NET 10, solo `127.0.0.1`):

| Prueba | Resultado |
|---|---|
| Preguntas por la consola | ✅ ninguna |
| Mundo (`world`, `worldname`, `worldpath`, `autocreate`, `difficulty`) | ✅ lo creó con ese nombre y en esa carpeta |
| **`port=7790` en el archivo** | ❌ **lo ignoró**: escuchó en 7777. El `tshock/config.json` (`ServerPort`, y `MaxSlots` para los jugadores) le gana al `serverconfig.txt` |
| `-port 7790 -maxplayers 5` por **línea de comandos** | ✅ escucha en 7790 y acepta conexiones: la línea de comandos le gana a los dos archivos |
| La contraseña en la consola | ✅ no aparece |
| `exit` | ✅ código 0 |

**Para el panel:** puerto y jugadores van **también por argumento** (no son
secretos); la contraseña queda **solo en el archivo**. Falta confirmar con
un cliente (4.4) si esa contraseña vale o si le gana `ServerPassword` del
`config.json` de TShock (vacío por defecto).

**Prueba en el panel (instancia T1, 2026-11-22):** 16/16 con
`scripts/probar-bridge-terraria.py`. Detener durante la generación del
mundo deja el `exit` pendiente: TShock terminó de arrancar, lo recibió y se
apagó solo en 58 s, sin colgarse.

### 10.4 Prueba con el juego de Luis y la contraseña (2026-11-22)

Luis entró desde la misma PC (`127.0.0.1:7777`) con Terraria 1.4.5.8.

**Consola (lo que ve el panel; para la IA, con secretos e IPs tapados):**

| Momento | Línea |
|---|---|
| Conectando | `127.0.0.1:5003 is connecting...` |
| Entra | `cPathz (N/A) has joined.` y `cPathz has joined. IP: 127.0.0.1` (el paréntesis es el país de GeoIP; `N/A` en la LAN) |
| Chat | `<cPathz> texto` |
| Sale | `cPathz has left.` (y guarda el mundo) |
| `playing` | `Online Players (1/8)` + nombres, o `There are currently no players online.` |
| Contraseña mala | `127.0.0.1:6343 was booted: Kicked: Invalid server password.` |
| `/setup <código>` desde el juego | `cPathz executed: /setup <código>` (el panel lo tapa para la IA) |

En el **log** de TShock (`tshock/logs/*.log`, uno por arranque) las entradas y
salidas van como `Utils: INFO: Broadcast: ...`, pero la **respuesta** a
`playing` **no** se guarda: el panel cuenta jugadores por entradas/salidas.

**La contraseña no se aplicaba.** Con `password=` en `serverconfig.txt` Luis
entró sin que se la pidieran. En el código de TShock 6.2.1
(`GetDataHandlers.cs`, `HandleConnecting` y `HandlePassword`) la única que
cuenta es `Settings.ServerPassword` de `tshock/config.json`; la de Terraria
se pierde al arrancar (`TShock.cs`, `OnConfigRead` la vacía). Además se pide
**después** del primer intercambio (al pedir el mundo, paquete 6), y TShock
exige el UUID del cliente (paquete 68) antes.

Probado con un script que habla como el cliente (paquetes 1 → 68 → 6 → 38),
en una carpeta aislada y después en la instancia real:

| Dónde va la contraseña | Resultado |
|---|---|
| Solo `serverconfig.txt` | ❌ deja pasar sin contraseña |
| `tshock/config.json` existente | ✅ la pide |
| `config.json` mínimo nuevo (primer arranque) | ✅ la pide; TShock completa el resto del archivo (145 ajustes) |
| Vacía | no la pide (correcto) |
| En la instancia, con el panel arreglado | sin contraseña → la pide · mala → rechaza (2) · buena → entra (7) |

Ojo (así funciona TShock): con "login before join" y "login por UUID"
encendidos (por defecto), un jugador que ya tiene **cuenta** de TShock entra
con la contraseña de su cuenta (o su UUID) y **no** con la del server.

### 10.5 Ajustes avanzados del mundo (2026-11-22)

Claves del `serverconfig.txt` de ejemplo del zip oficial 1.4.5.8:
`seed`, `seed_celebration`, `seed_theconstant`, `seed_notthebees`,
`seed_notraps`, `seed_fortheworthy`, `seed_remix`, `seed_drunk`,
`seed_zenith` (0/1, le ganan a la semilla de texto), `worldrollbackstokeep`
y 15 `journeypermission_*` (`time_setfrozen`, `time_setdawn`,
`time_setnoon`, `time_setdusk`, `time_setmidnight`, `godmode`,
`wind_setstrength`, `rain_setstrength`, `time_setspeed`, `rain_setfrozen`,
`wind_setfrozen`, `increaseplacementrange`, `setdifficulty`,
`biomespread_setfrozen`, `setspawnrate`; 0 nadie, 1 anfitrión, 2 todos).

El **"mal"** (Corrupción / Carmesí) no está en ese archivo: TShock lo toma
del argumento `-worldevil` (`TShock.cs`, `HandleCommandLine`), que acepta solo
`random`, `corrupt` o `crimson`; cualquier otro valor lanza una excepción y
el server no arranca.

Prueba real (carpeta aislada, `127.0.0.1:7792`, mundo nuevo):

| Ajuste | Evidencia | Resultado |
|---|---|---|
| `seed=AnvilForkSemilla42` | consola: `Creating world - Seed: AnvilForkSemilla42, Width: 4200, Height: 1200, Evil: 1, Difficulty: 3`; la semilla queda en el `.wld` | ✅ |
| `-worldevil crimson` | consola: `Evil: 1` | ✅ |
| `difficulty=3` (Viaje) | cabecera del `.wld`: modo 3 | ✅ |
| `seed_notthebees=1` | cabecera del `.wld`: bandera `notthebees` activada (un mundo normal la tiene apagada) | ✅ |
| `worldrollbackstokeep=4`, `journeypermission_godmode=0` | el server arranca sin quejarse | 🟡 el efecto de los permisos se ve dentro del juego |

Las banderas de semillas especiales están en la cabecera del mundo, en este
orden (Terraria 1.4.x, `WorldFile.SaveWorldHeader`): `drunkWorld`,
`getGoodWorld` (for the worthy), `tenthAnniversaryWorld` (celebración),
`dontStarveWorld` (the constant), `notTheBeesWorld`, `remixWorld`,
`noTrapsWorld`, `zenithWorld`.

### 10.6 Skyblock, semillas secretas, permisos de TShock y puerto (2026-11-22)

Pruebas con el server real (TShock 6.2.1, .NET 10 y 9), antes de implementar:

| Prueba | Resultado |
|---|---|
| `seed_skyblock=1` | ✅ funciona: es la 9.ª bandera de la cabecera (después de `zenithWorld`) |
| Varias `seed_*` a la vez | ✅ se combinan (todas las banderas quedan activadas) |
| Semilla secreta escrita en `seed=` (p. ej. "winter is coming") | ❌ **no se aplica**: contando bloques, el mundo tiene *menos* nieve que uno de control. Las 37 secretas solo funcionan creando el mundo en el juego |
| Código completo `1.1.1.0.planetoids\|12345` | ❌ lo lee, pero **la generación del mundo se cuelga** (en .NET 9 y 10) |
| FTW + Remix + "jingle all the way" en .NET 10 | un `Internal CLR error` una vez; repetido 2 veces y en .NET 9, sin fallas. No reproducible |
| `group addperm/delperm <grupo> <permisos...>` por consola con el server encendido | ✅ TShock lo guarda en `tshock.sqlite` **al momento**; varios permisos en un comando; grupo inexistente → "doesn't exist" |
| Permisos de Viaje de fábrica | solo `trustedadmin` (y `owner`, que hereda) tienen los 13 `tshock.journey.*`; `guest`, `default` y `vip`, ninguno |
| Puerto ocupado (7795 lo tenía el antivirus) | ❌ TShock **se cierra solo con código 0** y sin mensaje claro |

Qué hace el panel con esto:

- **Skyblock** es la 9.ª semilla especial. **Zenith** escribe también las
  otras 7 (no Skyblock), como el juego; la pantalla las muestra marcadas y
  bloqueadas.
- Avisos en el formulario: Remix anula casi todo lo demás; Maestro + For the
  Worthy o Zenith = Legendario; las semillas secretas no se pueden poner aquí.
- **Permisos de Viaje en TShock** por grupo (`guest` = invitados, `default` =
  registrados) en Ajustes: campo `tshock_journey` del `instance.json`. Al
  quedar listo el server, el runtime manda `group addperm`/`group delperm`
  (contrato `GameStrategy::on_ready_commands`); con el server encendido, el
  comando `set_terraria_tshock_journey` los aplica en vivo. Solo en mundos de
  Viaje; un grupo no marcado no se toca. Todo sale de listas fijas (ningún
  texto del usuario llega a la consola) y el bridge sigue sin poder usar
  `group`.
- Antes de arrancar se abre y se suelta el puerto TCP (`check_port_free`): si
  está ocupado o bloqueado, no arranca y dice por qué.

### 10.7 Mundos Zenith: "Stack overflow" al generar (2026-11-23)

Luis creó **InstZen** (Viaje + Zenith) y el primer arranque "se detenía".
Arrancándola por el bridge se vio la consola completa: la generación llegaba
a *Growing spider caves* y el proceso moría con `Stack overflow.` y
`Repeated 2308 times: WorldGen.nextCount` (una función recursiva de
Terraria que cuenta bloques conectados). El mundo no se creaba, el log de
TShock no decía nada y Windows no registraba la falla.

- Depende del azar: con la **misma semilla** (1708675915) fuera del panel
  generó bien. Fuera del panel, 5 de 5 mundos Zenith se generaron (~150-180
  s cada uno); en el panel fallaron 2 de 2.
- No se puede generar en paralelo con la misma carpeta de TShock: las copias
  2-4 murieron a los 2 s (comparten `tshock.sqlite` y los logs).
- Primer intento, **descartado**: `DOTNET_DefaultStackSize`. Midiendo la pila
  reservada de cada hilo del TShock encendido (leyendo el TEB de cada hilo,
  solo lectura) seguían en 1,5 MiB: en Windows esa variable no cambia nada.
- **Solución:** en Windows los hilos de .NET toman la pila del encabezado del
  `.exe` (`SizeOfStackReserve`, 1,5 MiB en `TShock.Server.exe`, que no viene
  firmado). Antes de cada arranque el panel la sube a **64 MiB**
  (`ensure_stack_reserve`): solo cambia esos 8 bytes, solo si el archivo es
  un PE32+ válido y tiene menos (si no, no arranca). Se reserva memoria
  virtual, pero solo se usa si hace falta.
- Verificado: con el encabezado en 64 MiB, los 20 hilos de TShock reservan
  64 MiB (antes 1,5). En el panel: InstZen arrancó y sus hilos tienen 64 MiB.
  Tests: `la_pila_de_tshock_sube_a_64_mib_y_nada_mas_cambia` y
  `arranca_con_config_y_dotnet_portable` (detecta si se quita la llamada).
- El fallo es al azar, así que no hay forma rápida de demostrar que ya no
  ocurre. La causa (recursión profunda contra una pila de 1,5 MiB) queda
  cubierta con 40 veces más margen.

## Fuentes

- https://terraria.wiki.gg/wiki/Server
- https://terraria.wiki.gg/wiki/Guide:Setting_up_a_Terraria_server
- https://terraria.wiki.gg/wiki/Status_messages
- https://terraria.org/api/get/dedicated-servers-names
- https://github.com/Pryaxis/TShock (releases, wiki, `TShockAPI/Commands.cs`, Command-Line-Parameters)
- https://tshock.readme.io/docs/getting-started (vieja, TShock 4)
- https://github.com/tModLoader/tModLoader (releases, issue #5070, wiki Command-Line, Starting-a-modded-server, `start-tModLoaderServer.sh` / `.bat`, DedicatedServerUtils)
- https://store.steampowered.com/app/1281930/tModLoader/
- https://www.psychz.net/client/kb/en/how-to-setup-a-dedicated-server-for-terraria.html (no oficial; transcripción de consola)
