# Túneles: jugar desde internet sin abrir puertos (investigación)

> **Estado:** investigación (2026-11-22). **Nada instalado ni configurado.**
> Es el diseño en papel de los túneles (ver `AGENTS.md`).
>
> Cómo se marca cada dato:
> **[OF]** = confirmado en la página oficial del servicio (o en su GitHub),
> leída el 2026-11-22;
> **[3ro]** = wiki, foro o comentario de terceros;
> **[NV]** = no verificado (la página no lo dice, o es una deducción nuestra);
> **[LOC]** = medido en la PC o en la documentación de este workspace.

## 1. El problema, en simple

Un server de juego en una PC de casa escucha en un puerto (Terraria **7777 TCP**,
Minecraft Java **25565 TCP**). Para que alguien de afuera entre, su conexión
tiene que **llegar** a la PC. En muchas casas no llega porque:

- Hay **doble NAT** (el módem del proveedor y el router de la casa hacen NAT
  los dos). Abrir un puerto exige tocar **dos** routers, y el del proveedor
  suele tenerlo bloqueado.
- **No hay forma automática** de abrirlo: UPnP, NAT-PMP o PCP no responden o
  dan error. Por eso el panel arranca Terraria con `-noupnp`.
- La IP pública es **dinámica** (cambia al reiniciar el módem) y no hay DDNS.
- **IPv6:** la PC solo tiene direcciones IPv6 **locales** (ULA `fd..`), ninguna
  global [LOC, `Get-NetIPAddress`, 2026-11-22]. O sea: **no hay IPv6
  público** que usar.

**La idea de un túnel:** la PC hace una conexión **de salida** (eso sí lo deja
pasar cualquier router) hacia un servidor que sí tiene IP pública. Los
jugadores se conectan a ese servidor, y él les pasa el tráfico por el túnel
hasta la PC. Nadie abre puertos en la casa.

```
 Jugador ──► servidor con IP pública ══ túnel (salida desde la casa) ══► PC de Luis (7777 / 25565)
```

Requisito de Luis: **el jugador no instala nada**. Solo abre su juego y pone
una dirección (`algo.dominio:puerto`) o entra como amigo de Steam.

## 2. Tabla comparativa

| Opción | ¿El jugador instala algo? | Costo | Límites | Seguridad / quién ve el tráfico | Qué corre el host | ¿Lo automatiza el panel? |
|---|---|---|---|---|---|---|
| **playit.gg** | **No** [OF: "Friends install nothing"] | Gratis; Premium "desde USD 3/mes" [OF] | Terraria y Minecraft Java aparecen **sin** la estrella de Premium → gratis [OF, deducción de la página]. TCP "a medida" sí es Premium [OF]. Límites de ancho de banda: **no publicados** [NV] | El tráfico pasa por los servers de playit (EE. UU., Developed Methods LLC) [OF]. La IP de la casa queda oculta. Cifrado del túnel: **no lo dicen** [NV] | `playit` agente, código abierto (BSD-2) [OF]. v2.0.2 (2026-11-10), `.exe` y `.msi` para Windows **con SHA-256 en GitHub** [OF] | **Sí**: descarga verificada como .NET/TShock. El alta de la cuenta y el túnel se hacen en la web de playit [NV: detalles del CLI] |
| **ngrok (TCP)** | No | Gratis **con tarjeta** (no la cobran); fijo desde USD 10/mes (Hobbyist) [OF] | Gratis: **1 GB/mes** de datos, 5.000 conexiones/mes, host y puerto **al azar** que cambian [OF] | Pasa por ngrok. IP de la casa oculta | `ngrok` agente (cerrado) | Posible, pero el gratis no sirve (1 GB y dirección que cambia) |
| **Pinggy** | No [NV] | Gratis; Pro de pago (precio no leído) [OF/NV] | Gratis: túnel TCP que **se corta a los 60 min** y dirección al azar [OF] | Pasa por Pinggy; dicen que pueden leer el tráfico para su depurador web [OF] | Solo `ssh` (ya viene en Windows) [OF] | Sí, pero el gratis no sirve para jugar |
| **LocalXpose** | No [NV] | TCP solo en PRO: USD 8/mes [OF] | Gratis: solo HTTP/HTTPS [OF] | Pasa por LocalXpose | su cliente | Posible, de pago |
| **Cloudflare Tunnel** | **Sí**: `cloudflared` en cada PC que se conecta [OF] | Gratis | Para TCP crudo cada jugador corre `cloudflared access tcp` [OF] | Cloudflare | `cloudflared` | **No cumple** el requisito |
| **Cloudflare Spectrum** | No | Plan Pro + **add-on de pago** (precio no publicado en docs) [OF/NV] | Minecraft Java: sí (1 app en Pro/Business). **TCP genérico (Terraria): solo Enterprise** [OF]. Con Tunnel como origen: solo vía red virtual, documentado para Enterprise [OF/NV] | Cloudflare | `cloudflared` + dominio en Cloudflare | **No** para Terraria; caro para Minecraft |
| **Tailscale Funnel** | No | Gratis | Solo puertos **443, 8443, 10000**; dirección `*.ts.net`; "solo funciona con conexiones TLS" [OF]. Los juegos no hablan TLS → **no sirve** [NV, deducción] | Tailscale | Tailscale | **No** |
| **Tailscale / ZeroTier / Hamachi / Radmin (VPN)** | **Sí** (todos instalan la VPN) | Gratis | — | Privado, cifrado | la VPN | **No cumple** el requisito |
| **Relay propio en un VPS** (frp) | **No** | El VPS (desde ~USD 5/mes) [NV] | Lo que dé el VPS; TCP y UDP [OF] | **Solo Luis** ve el tráfico. frp cifra el túnel con TLS por defecto desde v0.50 [OF] | `frpc.exe` en la PC; `frps` en el VPS | **Sí** del lado PC: frp v0.72.0 (2026-11-04), zip de Windows + `frp_sha256_checksums.txt` [OF]. El lado VPS lo instala Luis una vez |
| **Relay propio con rathole** | No | igual que frp | TCP y UDP; cifrado Noise o TLS [OF] | Solo Luis | `rathole.exe` | Posible, pero el último release es **v0.5.0 de 2023-10-01** y **sin hashes** publicados [OF] → descartado frente a frp |
| **WireGuard + reenvío en el VPS** | No | igual que frp | Todo (TCP/UDP), muy eficiente | Solo Luis; cifrado | WireGuard en la PC (instalador, driver) | Difícil: en el VPS exige reglas de firewall/NAT (iptables, convivencia con Docker y UFW) [NV] |
| **Steam (`-steam -lobby friends`)** | No (solo Steam y el juego) | Gratis | **Solo Terraria vanilla**, solo amigos de Steam. **TShock no lo soporta** [3ro: mantenedores de TShock] | Valve | Steam abierto en la PC | Ver §3.3: **no confiable** hoy |
| **IPv6 directo** | No | Gratis | Hoy **no hay IPv6 global** en la casa [LOC]. Además muchos jugadores no tienen IPv6 [NV] | Expone la PC directamente | nada | No |
| **UPnP / abrir puerto** | No | Gratis | Doble NAT y UPnP roto [LOC] | Expone la PC y la IP de la casa | nada | No |

## 3. Detalle de cada opción

### 3.1 playit.gg (la más fácil)

- **Qué es:** un servicio hecho para servers de juegos caseros. Página:
  *"Free tier · No port forwarding"*, *"No credit card required"* [OF].
- **Jugadores:** *"Only the host runs playit. Everyone else pastes your
  address into their game"* [OF]. Ejemplo de dirección que muestran:
  `survival-smp.joinmc.link` [OF].
- **Juegos:** su lista trae Minecraft Java y Terraria **sin** la estrella de
  "Requires Premium"; en cambio TCP "a medida", TCP+UDP, SSH y HTTPS sí la
  llevan [OF]. Nuestra lectura: **Terraria y Minecraft entran en el plan
  gratis** usando sus plantillas de juego [NV: la página no lo dice con
  palabras; confirmarlo en la prueba].
- **Premium** (desde USD 3/mes [OF]): elegir región por túnel (el gratis es
  "Global Anycast"), 3 dominios `.playit.plus`, dominio propio, más puertos
  (de 4 a 16) [OF: `/support/playit-premium`]. IP dedicada: no se menciona [NV].
- **Reglas de uso:** permitido *"Hosting multiplayer game servers"* (nombran
  Minecraft y Terraria) [OF: `/support/prohibited-uses`]. Pueden desactivar
  un túnel por tráfico anormal. Términos del 2026-02-20, ley de Nevada [OF].
- **Latencia:** 19 centros de datos en 5 continentes; cada jugador entra por
  el más cercano [OF]. Qué tan cerca queda de Monterrey: [NV].
- **Agente:** `playit-cloud/playit-agent`, licencia BSD-2 [OF]. Release
  v2.0.2 del 2026-11-10 con 48 archivos, entre ellos
  `playit-windows-x86_64-signed.exe` y `.msi` (versión firmada), cada uno con
  su **SHA-256 en la API de GitHub** [OF]. También `winget install
  DevelopedMethods.playit`, que instala un **servicio de Windows** [OF].
  Para el panel conviene el `.exe` suelto (no instala servicio).
- **Seguridad:** la IP de la casa queda oculta (bien). Pero **todo el
  tráfico pasa por playit**, y el juego no va cifrado de por sí (Terraria y
  Minecraft mandan su protocolo en claro; Minecraft cifra la sesión cuando
  `online-mode=true` [NV]). La dirección queda **abierta a todo internet**:
  hace falta contraseña del server (Terraria) o lista blanca (Minecraft).
- **Contras:** dependemos de un tercero; los límites del plan gratis no están
  publicados [NV]; la cuenta de playit sería **de Luis** (el panel nunca debe
  traer una cuenta propia).

### 3.2 Relay propio con frp (el más controlado)

- **Qué es:** frp (`fatedier/frp`, Apache-2.0, 111k estrellas) [OF]. Dos
  piezas: `frps` (servidor, en una máquina con IP pública) y `frpc`
  (cliente, en la PC). Soporta TCP y UDP [OF].
- **Seguridad:** autenticación con token compartido; el túnel va con **TLS
  por defecto desde v0.50.0** [OF]. Ojo: `frpc` **no verifica** el
  certificado del servidor salvo que se configure `transport.tls.trustedCaFile`
  o `transport.tls.useSystemCa = true` [OF]; y en `frps` conviene
  `transport.tls.force = true` [OF]. Nadie más ve el tráfico.
- **Descarga para el panel:** v0.72.0 (2026-11-04), `frp_0.72.0_windows_amd64.zip`
  (14,5 MB) y un `frp_sha256_checksums.txt` publicado [OF: API de GitHub].
  Encaja igual que TShock en `install.rs`: URL fija + SHA-256 fijado en el
  código + extracción segura.
- **Aviso:** el autor prepara una v2 **incompatible** con la v1 [OF]. Fijar
  versión y no actualizar sin revisar.

#### ¿Dónde corre `frps`? Dos caminos

| | **A. Un server que ya tienes en producción** | **B. Un VPS nuevo y aparte** |
|---|---|---|
| Costo | ya pagado | ~USD 4–6/mes [NV] |
| Riesgo | **Es producción**: instalar un servicio y abrir puertos es **modificarlo**, con todo lo que eso implica | Si algo sale mal, no se cae nada importante |
| Puertos | probablemente haya que **abrir otros** (p. ej. 7777 y el puerto de control de frp) [NV] | libres |
| Latencia | **depende de dónde esté el datacenter**. Si está en otro continente, el jugador hace jugador → datacenter → casa (ida y vuelta dos veces): **muy alto para jugar** [NV] | se elige un VPS cerca de los jugadores |
| Ventaja extra | — | el server de producción no se toca nunca |

**Recomendación para el relay propio: camino B** (VPS aparte y cercano). Nota
al margen: si ya tienes un server con un panel de juegos, para algo permanente
a veces es más simple correr el server **ahí** que en la casa con un túnel.

### 3.3 Steam (`-steam -lobby friends`, solo Terraria)

- Las opciones existen en el server dedicado: `-steam` ("Enables Steam
  support") y `-lobby friends|private` [3ro: wiki de Terraria, basada en el
  código de 1.4.4.9].
- La guía de la wiki dice que el "Host & Play" por Steam usa *"Steam's servers
  to broadcast your world"*, pero **no dice** que evite abrir puertos [3ro].
- Steam, en general, sí pasa el tráfico por su propia red (Steam Datagram Relay)
  **cuando el juego usa esas APIs** [OF: Steamworks]. Que Terraria las use:
  **no verificado** [NV].
- Un mantenedor de TShock (2017) escribió que Steam solo sirve para
  **establecer** la sesión y que los jugadores siguen mandando paquetes a la
  IP del host [3ro: `Pryaxis/TShock#1504`]. Otro usuario dijo lo contrario [3ro].
- **TShock no soporta `-steam`**: necesita que Steam lo lance; para jugar por
  Steam los mantenedores mandan a un plugin de la comunidad
  (`Arthri/SteamEnablerPlugin`) [3ro: `TShock#2972` (2023) y `#3277` (2026,
  abierto)].
- Requiere además Steam abierto en la PC con una cuenta dueña de Terraria, y
  que todos sean amigos de Steam [NV]. No sirve para Minecraft ni para
  jugadores de GOG [NV].

**Conclusión:** no es la vía principal. Si se quiere, se prueba aparte con
Terraria **vanilla** (ver §5, prueba C).

### 3.4 Las que no cumplen el requisito (y por qué)

- **Cloudflare Tunnel:** para TCP que no es web, *"cloudflared will need to be
  installed on each user device"* [OF]. El jugador instala algo → no.
- **Cloudflare Spectrum:** Minecraft Java sí (Pro/Business, una app, add-on de
  pago); TCP genérico como Terraria solo en **Enterprise** [OF:
  `spectrum/protocols-per-plan`]. Bedrock no [OF]. Demasiado caro y no cubre
  Terraria.
- **Tailscale Funnel:** solo puertos 443/8443/10000, nombre `*.ts.net`, y
  *"Funnel only works over TLS-encrypted connections"* [OF]. Hay un modo
  `--tcp` "raw", pero la doc no aclara que acepte clientes sin TLS desde
  internet [NV]. Un cliente de Minecraft/Terraria no habla TLS → descartado.
  Está en beta y con límites de ancho de banda no publicados [OF].
- **ngrok gratis:** tarjeta obligatoria para TCP, 1 GB/mes y dirección al
  azar que cambia en cada arranque [OF]. Útil solo para una prueba de 10
  minutos. El de pago (USD 10/mes, 1 dirección fija) [OF] funciona, pero
  playit hace lo mismo gratis.
- **Pinggy gratis:** se corta a los 60 minutos [OF].
- **VPN (Tailscale, ZeroTier, Hamachi, Radmin):** todos los jugadores instalan
  la VPN → no.
- **IPv6, UPnP, abrir puertos:** ver §1. No hay IPv6 global, el doble NAT y el
  UPnP roto lo impiden.

## 4. Recomendación

1. **Primero: playit.gg (plan gratis).** Es la única opción que cumple todo
   hoy, sin pagar y sin tocar ningún servidor: el jugador no instala nada, la
   casa no abre puertos, cubre Terraria y Minecraft Java, el agente es código
   abierto y publica SHA-256 (el panel puede bajarlo **verificado**, igual que
   TShock). El riesgo (un tercero ve el tráfico; límites no publicados) es
   aceptable para jugar con amigos.
2. **Después, si se quiere control total: frp en un VPS propio y cercano.**
   Solo tú ves el tráfico, sin límites de terceros, TLS. Cuesta un VPS y una
   configuración inicial del lado servidor. Mejor **no** en un server de
   producción (y sabiendo antes dónde está su datacenter).
3. **Steam:** solo como curiosidad para Terraria vanilla. No con TShock.

**Cómo encajaría en el panel (más adelante, con su propio diseño):** un módulo
opcional "Túnel" (regla de módulos de `AGENTS.md`: feature de Cargo propia,
apagado por defecto, su config en `settings.json`, sus secretos en archivo
aparte). Baja el agente (playit o frpc) con **versión y SHA-256 fijados en el
código**, lo arranca y lo detiene junto con la instancia, y muestra la
dirección pública con un botón **Copiar** (ya propuesto en
`docs/STEAM_AMIGOS.md` §4). El agente es un proceso más: se maneja desde
`runtime/`, nunca guardando `Child` por fuera.

Reglas de seguridad para cuando haya túnel:
- La dirección pública queda abierta a **cualquiera**: Terraria con contraseña
  del server o lista blanca de TShock; Minecraft con `online-mode=true` y
  `white-list=true`.
- El token o la clave del agente (playit o frp) **nunca** se imprime ni va a
  `instance.json`; se guarda aparte, como el token del bridge.
- El túnel se apaga cuando el server se apaga (no dejar una dirección pública
  apuntando a un puerto de la PC sin vigilancia).

## 5. Pruebas

### 5.0 Prueba A hecha (2026-11-23, con Luis y un amigo)

| Paso | Resultado |
|---|---|
| Agente `playit-windows-x86_64-signed.exe` v2.0.2 desde GitHub | ✅ SHA-256 igual al publicado (`b56ab11d…6ba86e`) y firma de Windows válida (Developed Methods LLC). En `scratch/playit/` (ignorado por git) |
| Vincular (desde una terminal normal, fuera de Claude) | ✅ La web muestra IP, programa (`playit 2.0.2`), ciudad e ISP y pide "Continue" + nombre del agente. Modo portable: cerrar la ventana apaga el agente y los túneles |
| Túnel con la plantilla **Terraria** | ✅ **Gratis** ("Free Network", sin pedir Premium). Dirección `<palabras>.tun.ply.gg:<puerto>` + una IP pública con el mismo puerto |
| Sonda del protocolo por el túnel (desde la misma PC) | ✅ llega al server y responde 37 (pide contraseña), igual que en local |
| Amigo desde otra red con el juego | ✅ entró; con la contraseña mal, TShock lo sacó (`Invalid server password`); con la buena, entró al grupo `guest` |
| IP que ve TShock | ⚠️ **No la real**: cada jugador llega como una dirección `127.x.x.x` distinta (playit las inventa para distinguir clientes). Los baneos por IP y el registro de IPs no sirven con el túnel: banear por nombre o cuenta |

Notas:
- Por defecto el grupo `guest` de TShock tiene `tshock.world.modify`: **un
  invitado con la contraseña puede construir y romper**. Es lo normal en
  Terraria entre amigos; para servers más abiertos, TShock tiene
  `RequireLogin`, `SpawnProtection` y quitar `tshock.world.modify` a `guest`.
- Sin usar el código de `/setup` no hay ningún admin dentro del juego: todo
  se maneja desde la consola del panel.
- Pendiente: Minecraft Java con la plantilla de Minecraft (paso 6) y el modo
  `playitd.exe` por pipe (§6.6).

Permisos de Viaje con un jugador real por el túnel (InstZen, mundo de Viaje):

| Prueba | Resultado |
|---|---|
| Invitados con `tshock.journey.wind.strength`, sin tocar el permiso del juego | ✅ el amigo movió el viento y cambió (el valor de fábrica de Terraria deja a todos) |
| Invitados **sin** los permisos de tiempo (`time.freeze`, `time.setspeed`) | ✅ no lo dejó |
| Quitarle el viento a Invitados **en caliente** (`set_terraria_tshock_journey`) | ✅ dejó de poder, sin reconectarse |
| Invitados con el permiso de TShock **y** `journeypermission_wind_setstrength=1` (solo el anfitrión) | ✅ **no lo dejó**: por el túnel el jugador **no** cuenta como anfitrión, aunque llegue como `127.x.x.x` |
| Investigar sin `tshock.journey.research` | TShock le dice que no puede, pero en su pantalla el objeto queda investigado: la investigación se guarda en el personaje (su PC); el server solo puede no aceptarla [no verificado más] |

Conclusión: **las dos capas tienen que decir que sí** (TShock por grupo y
Terraria por poder), también por el túnel.


**Prueba A — playit.gg a mano (sin tocar el panel):**
1. Bajar `playit-windows-x86_64-signed.exe` de
   `https://github.com/playit-cloud/playit-agent/releases/tag/v2.0.2` y
   comprobar su SHA-256 contra el que muestra GitHub
   (`Get-FileHash -Algorithm SHA256 <archivo>`). Guardarlo en una carpeta
   propia y vacía.
2. Ejecutarlo **desde una terminal normal de Windows** (fuera de la app de
   Claude: ver aprendizaje MSIX en `AGENTS.md` raíz). Abre una URL para
   vincular el agente a la cuenta de playit de Luis; Luis crea la cuenta e
   inicia sesión él mismo.
3. En la web de playit, crear un túnel con la plantilla **Terraria** apuntando
   a `127.0.0.1:7777`. Confirmar que **no pide Premium** (esto valida la
   deducción de §3.1).
4. Arrancar la instancia TShock desde AnvilFork, con contraseña de server.
5. Desde **otra red** (datos del celular compartidos a una laptop, o un
   amigo), Terraria → Unirse por IP → la dirección de playit. Anotar: entra o
   no, ping que muestra el juego, y que en la consola aparezca
   `X has joined. IP: ...` (¿muestra la IP del jugador o la de playit?).
6. Repetir con Minecraft Java (plantilla Minecraft, `127.0.0.1:25565`).
7. Anotar los límites que muestre el panel de playit (tráfico, túneles).

**Prueba B — frp (solo si se decide el relay propio):** primero un documento
de diseño (VPS elegido, puertos, `frps.toml` con `auth.token`,
`transport.tls.force = true`, firewall solo con los puertos necesarios). Luego
`frpc.exe` v0.72.0 verificado con `frp_sha256_checksums.txt`.

**Prueba C — Steam (Terraria vanilla, opcional):** server vanilla con
`-steam -lobby friends`, Steam abierto con una cuenta propia, un amigo de
Steam desde otra red. Resultado que importa: ¿entra **sin** abrir puertos?
Eso confirma o descarta el relay de Steam para Terraria.

## 6. Pestaña playit.gg en la instancia: análisis

> **Estado:** análisis (2026-11-22). **Nada implementado ni instalado.**
> Pedido de Luis: una **pestaña** dentro de cada instancia para usar playit.gg
> (la opción recomendada en §4).
>
> Además de las marcas de arriba, aquí se usa **[COD]** = leído en el
> **código fuente** del agente oficial (`playit-cloud/playit-agent`, etiqueta
> `v2.0.2`, commit `89638d4`, 2026-11-09). El código es la fuente más precisa,
> pero **no es documentación**: puede cambiar entre versiones sin aviso.

### 6.1 Cómo funciona el agente por dentro

**Las piezas** [COD + OF: README]. El release trae varios programas:

| Programa | Qué hace | ¿Sirve al panel? |
|---|---|---|
| `playitd.exe` | el **agente de verdad** (el "daemon"): mantiene los túneles. Programa de consola, **sin ventana ni preguntas** | **Sí, este** |
| `playit.exe` | la línea de comandos / ventana de texto. Si no hay servicio instalado, corre el agente dentro de su ventana | solo como referencia |
| `playit-gui`, `playitd-tray` | ventana gráfica e ícono de la bandeja | no |
| `.msi` / `winget` | instalan un **servicio de Windows** que arranca con la PC | **no** (el panel no instala servicios) |

**Cómo se vincula la cuenta (el "claim")** [COD: `playit-cli/src/main.rs`]:

1. Se genera un **código de reclamo** al azar (`playit claim generate`).
2. El usuario abre `https://playit.gg/claim/<código>` en su navegador, inicia
   sesión en playit y **aprueba** el agente.
3. Mientras tanto, el programa pregunta cada pocos segundos a la API de
   playit (`/claim/setup` y luego `/claim/exchange`) si ya se aprobó. Estados
   posibles: esperando la visita, esperando la aprobación, aprobado,
   rechazado.
4. Al aprobarse, la API devuelve la **clave secreta del agente**
   (`playit claim exchange <código>` la imprime en pantalla).

O sea: el panel puede hacer el vínculo **solo**, sin que Luis copie claves:
genera el código, abre el navegador, espera la aprobación y guarda la clave.
Para eso puede (a) correr `playit.exe claim exchange` y leer su salida, o
(b) hablar directo con la API con la librería oficial `playit-api-client`
(BSD-2) [COD]. La (b) evita que la clave pase por la salida de otro programa.

**Dónde guarda el secreto** [COD: `playitd/src/paths.rs`, `daemon.rs`]:

- Es un archivo `playit.toml` con una línea `secret_key = "..."` (64
  caracteres hexadecimales, según los tests del código) [COD].
- Si nadie dice otra cosa, `playitd` **primero busca `playit.toml` en la
  carpeta actual** y después usa `%LOCALAPPDATA%\playit_gg\playit.toml`
  (modo portable) o `C:\ProgramData\playit_gg\playit.toml` (servicio) [COD].
  → El panel **siempre** debe pasar `--secret-path` con su propio archivo, y
  arrancarlo en una carpeta controlada, para no tomar un secreto ajeno.
- `playitd` acepta también `--secret <clave>` en la línea de comandos [COD].
  **El panel no debe usarlo:** la línea de comandos de un proceso la puede
  ver cualquier programa de la PC (misma regla que el aprendizaje de TShock).

**Modo sin ventana** [COD: `playitd/src/bin/playitd.rs`]:

```
playitd.exe --secret-path <archivo> --socket-path \\.\pipe\<nombre-propio> --log-path <archivo-de-log>
```

Corre en primer plano, sin preguntar nada, y termina con Ctrl+C o cuando se
le pide `Stop` por su canal de control (abajo). Reintenta solo si se cae la
red [OF: README].

**Cómo se crea el túnel TCP (7777 / 25565)**:

- **El agente no crea túneles.** En el código, el agente nunca llama a la
  función de crear túneles; solo recibe los que ya existen en la cuenta [COD].
- La forma documentada es **la web**: `https://playit.gg/account/tunnels` →
  nuevo túnel → Nombre, **Tipo** (Terraria o Minecraft Java), Endpoint
  público "Global Anycast", **Asignar al agente**, Origen: IP local
  `127.0.0.1` y puerto local (7777 o 25565) [OF: guía de Terraria en Windows].
- La librería oficial trae una función `/tunnels/create` con tipos
  `terraria` y `minecraft-java`, y el agente se identifica con un encabezado
  `Agent-Key` [COD]. Pero **no hay documentación pública** de esa API ni de
  que acepte la clave del agente para crear túneles [NV]. **No basarse en
  eso**: el primer diseño deja la creación del túnel en la web, a mano.
  **Actualización (§7.2):** otra app (Block Party) sí crea túneles así con
  la clave de un agente self-managed [COD-3ro]; sigue sin documentación
  oficial.

**Cómo se obtiene la dirección pública** [COD: `playit-ipc`]:

- `playitd` abre un **canal local** (un "named pipe" de Windows) donde
  responde preguntas en JSON, una por línea. Pedidos: `get_status`,
  `get_state`, `subscribe` (avisos en vivo), `stop`, `set_secret`,
  `reset_secret`, `get_secret_path`, `get_account_login_url`.
- `get_state` devuelve, cuando está andando, la lista de túneles con
  `display_address` (la dirección pública), `destination` (a dónde apunta en
  la PC, p. ej. `127.0.0.1:7777`), `is_disabled` y `disabled_reason`; además
  avisos de playit (`notices`) y el estado de la cuenta.
- `subscribe` manda también estadísticas: bytes de entrada/salida y
  conexiones TCP/UDP activas.
- Estados posibles del agente: esperando secreto, **secreto inválido**,
  **desactivado por pasarse del límite** (`DisabledOverLimit`), arrancando,
  andando, deteniéndose, error.
- Si el canal tiene un nombre propio (no el del servicio), Windows solo deja
  entrar al **mismo usuario** y a SYSTEM [COD: `playitd/src/windows/mod.rs`].
  Bien: otro usuario de la PC no puede leerlo.
- El panel **encuentra el túnel de cada instancia** comparando `destination`
  con el puerto de la instancia.

**Ojo con la dirección:** en el ejemplo oficial de Terraria la dirección es
`jensen-rodney.tun.ply.gg` y el **puerto público lo asigna playit** (6948),
no es el 7777 [OF: guía de Terraria]. El jugador tiene que escribir **los dos**
datos. Para Minecraft, si playit da un dominio con registro SRV, el jugador
no necesitaría el puerto [NV].

### 6.2 La pestaña "Túnel" (propuesta)

**Una idea clave:** el agente es **uno por PC**, no uno por instancia. Una
sola clave sirve a todos los túneles de esa cuenta (el plan gratis permite 4
puertos [OF]). La pestaña de cada instancia muestra **su** túnel; el agente
lo maneja el módulo, en un solo lugar.

Qué mostraría:

| Parte | Contenido |
|---|---|
| **Cuenta** | "Sin vincular" → botón **Vincular con playit.gg** (abre el navegador y espera la aprobación). "Vinculada" → botón **Desvincular** |
| **Túnel de esta instancia** | si no existe: "Crea un túnel en playit.gg: tipo Terraria, origen `127.0.0.1:7777`" + botón **Abrir playit.gg**. Si existe: la **dirección pública** (host y puerto) con botón **Copiar** |
| **Estado** | apagado / conectando / **en línea** / desactivado por límite / error, con el mensaje de playit si hay (`disabled_reason`, `notices`) |
| **Encender con el server** | interruptor (apagado por defecto): el túnel se prende cuando arranca la instancia y se apaga cuando se detiene |
| **Tráfico** | conexiones activas y datos de la sesión (de `subscribe`) |
| **Aviso fijo** | "Cualquiera con esta dirección puede intentar entrar: usa contraseña / lista blanca" |

**Prender y apagar:** como el agente mantiene **todos** los túneles de la
cuenta a la vez, apagar "solo el de esta instancia" no se puede desde la PC
[COD/NV]. Regla simple: el agente corre **mientras haya al menos una
instancia corriendo con el túnel encendido**, y se apaga (pedido `stop`;
matar solo como último recurso) cuando no queda ninguna. Si un túnel apunta a
una instancia apagada, el jugador recibe "no se pudo conectar"; no expone
nada nuevo.

**Pasos que Luis haría a mano (una sola vez):**

1. Crear su cuenta en playit.gg (correo y contraseña los pone él).
2. En el panel, **Vincular** → aprobar el agente en el navegador.
3. En la web, crear el túnel (tipo Terraria o Minecraft Java, asignado al
   agente, origen `127.0.0.1` + puerto de la instancia).
4. Poner contraseña al server (Terraria) o lista blanca (Minecraft).
5. Pasar la dirección a sus amigos (botón Copiar).

### 6.3 Seguridad

| Tema | Regla |
|---|---|
| **El secreto** | archivo propio del módulo, p. ej. `%APPDATA%\AnvilFork\modules\playit\playit.toml`, con permisos solo para el usuario. **Nunca** en `instance.json` ni en `settings.json`, **nunca** impreso en logs, consola ni chat, **nunca** en la línea de comandos (`--secret`) |
| **El bridge (IA)** | el bridge **no** expone nada del túnel al principio. Ni el secreto, ni el código de reclamo, ni `set_secret`/`reset_secret`. Si algún día se expone algo, solo la dirección pública y el estado |
| **Canal local** | nombre de pipe propio del panel (`\\.\pipe\anvilcraft-playit-...`): con nombre propio, solo el mismo usuario entra [COD] |
| **Qué se expone** | el puerto del juego queda abierto a **todo internet** a través de playit. La IP de la casa no se ve. El tráfico del juego pasa por playit sin cifrado propio del juego |
| **IP de los jugadores** | sin "Proxy Protocol", el server ve las conexiones como si vinieran **de la propia PC** (el agente se conecta a `127.0.0.1`) [NV, deducción]. Consecuencia: **los baneos por IP de TShock/Minecraft dejan de servir** y la consola mostraría la IP local. Terraria y Minecraft vanilla no entienden Proxy Protocol [NV]. Banear por cuenta/nombre, no por IP. Confirmarlo en la prueba (§5, prueba A, paso 5) |
| **Desvincular** | borrar el archivo del secreto **y** quitar el agente en la web de playit (si solo se borra el archivo, la clave sigue valiendo en playit) [NV: no hay pedido documentado para revocar desde el agente] |
| **Descarga verificada** | un solo `.exe`, sin zip: `playitd-windows-x86_64-signed.exe` de la v2.0.2, **7.848.544 bytes**, SHA-256 `6e62da9f56a3bcf72e0c62c29e94609c847cc9b110c460f68b20035525985238` [OF: API de GitHub, 2026-11-22]. Igual que en `src-tauri/src/games/terraria/install.rs`: URL fija de GitHub, tamaño y hash fijados en el código, **releídos a mano** en GitHub al programarlo (no copiarlos de este documento). Quién firma el `.exe` ("signed"): [NV], revisarlo con las propiedades del archivo |
| **Actualizaciones** | el panel **no** actualiza solo el agente: cambiar de versión es cambiar URL + hash en el código, revisado |

### 6.4 Límites del plan gratis y qué pasa si falla

| Tema | Dato |
|---|---|
| Juegos | Terraria y Minecraft Java aparecen sin marca de Premium [OF, deducción de §3.1] |
| Puertos | **4** en el gratis, 16 en Premium [OF: `/support/playit-premium`] |
| Región | el gratis es "Global Anycast"; elegir región es Premium [OF] |
| Ancho de banda | **no publicado** [NV]. El código tiene un estado "desactivado por pasarse del límite", así que **hay** algún límite [COD] |
| Conexiones quietas | una conexión que pasa 90 segundos sin datos se cierra "as with other tunnels" [OF: README]. Los juegos mandan señales de vida seguido, así que no debería afectar [NV] |
| Dirección fija | si se mantiene al reiniciar el agente: **no confirmado** [NV]. Si se borra y se rehace el túnel, cambia. Por eso la pestaña siempre **lee** la dirección del agente, no la guarda como dato fijo |

**Si playit se cae o desactiva el túnel:** los jugadores de afuera no
entran; el server **sigue corriendo** y en la casa (LAN) se puede jugar igual.
El agente reintenta solo [OF: README]. La pestaña muestra el estado y el
mensaje de playit. El panel **no** debe apagar el server por eso.

### 6.5 Cómo encaja con las reglas de módulos (`AGENTS.md`)

| Regla | Cómo se cumpliría |
|---|---|
| Una carpeta por módulo | `src-tauri/src/modules/playit/` (con `mod.rs` que explica qué hace) + `src/lib/modules/playit/` |
| Feature de Cargo propia | p. ej. `tunnel-playit`; los builds sin ella no traen nada de playit |
| Interruptor en Ajustes, **apagado por defecto** | "Ajustes → Túnel playit.gg". Apagado = no se descarga, no corre, la pestaña no aparece |
| Config en `settings.json` | sección `modules.playit`: `{ "enabled": false, "instances": { "<id>": { "auto_start": false } } }`. Nada en `instance.json` |
| Secretos aparte | el `playit.toml` del módulo (§6.3) |
| Del núcleo solo tocan… | el `pub mod`, sus commands en `lib.rs` y **una línea** en `InstanceDetail.svelte` para la pestaña (hoy las pestañas son `console`, `settings`, `addons`, `errors`) |

**Dos choques con las reglas, a decidir antes de codear:**

1. **"Solo usan `crate::runtime` y `crate::settings`"** (el test
   `los_modulos_solo_usan_la_api_publica` falla si no). El módulo necesita
   **descargar verificado** (`download.rs`) y **saber cuándo arranca o para
   una instancia** (eventos del runtime: eso sí está permitido). Para la
   descarga: o se expone una función pública de descarga verificada (con su
   test), o el módulo usa su propia copia mínima. Recomiendo lo primero.
2. **"Nadie guarda `Child` fuera de `runtime/`"**: esa regla es para los
   procesos **de los servidores**. `playitd` no es un servidor, pero es un
   proceso. Opciones: (a) que el runtime ofrezca "procesos auxiliares"
   genéricos (arrancar/parar/matar con su test), o (b) que el módulo maneje
   su propio proceso, documentado como excepción. Recomiendo **(a)**: así se
   respeta la lección del lock (B6) y cualquier futuro túnel (frp) lo reusa.

### 6.6 Prueba antes de codear (ampliación de la prueba A, §5)

1. Hacer la prueba A (§5) con el `playit.exe` portable, **desde una terminal
   normal de Windows** (fuera de la app de Claude: aprendizaje MSIX).
2. En vez de la ventana, probar el modo del panel: `playitd.exe
   --secret-path <archivo de prueba> --socket-path \\.\pipe\prueba-playit`
   y pedirle el estado por el pipe para ver la respuesta real. Según el
   código, el agente saluda primero (`hello` con su `ipc_version`) y cada
   pedido es una línea JSON con `ipc_version`, `request_id` y `request`
   (p. ej. `{"type":"get_state"}`) [COD]; confirmarlo contra el programa.
3. Confirmar: dirección y puerto públicos que da para Terraria y para
   Minecraft; si cambian al reiniciar el agente; qué IP ve TShock al entrar
   un jugador; si el plan gratis pide algo más (cuenta verificada, etc.).
4. Con eso, escribir el diseño final del módulo y pedir OK a Luis.

## 7. playit integrado en AnvilFork

> **Estado:** investigación a fondo (2026-11-22). **Nada implementado.**
> Pedido de Luis: AnvilFork será una app que **cualquiera** puede descargar, y
> el usuario **no** debe instalar ni ver un programa aparte de playit: todo
> integrado en el panel.
>
> Marcas: las de siempre, más **[COD]** = código del agente oficial
> (`playit-agent` v2.0.2) y **[COD-3ro]** = código de **otra** app que ya
> integró playit (Block Party, ver §7.2). Que un código de terceros haga algo
> **no prueba** que playit lo permita ni que siga funcionando.

### 7.1 ¿Se puede meter el agente **dentro** del panel, como librería?

**Respuesta corta: sí, técnicamente se puede** [COD], con trabajo y con un
riesgo de mantenimiento.

**Qué hay en el repo oficial** [COD: `Cargo.toml` de cada paquete]:

| Crate | Qué es | Licencia | ¿En crates.io? |
|---|---|---|---|
| `playit-agent-core` | **el motor del túnel**: se conecta a playit y pasa el tráfico TCP/UDP a `127.0.0.1:<puerto>` | BSD-2 | sí, pero **viejo**: 0.20.1 (2025-12-05). El repo va por 2.0.2 [OF: API de crates.io] |
| `playit-api-client` | cliente de la API de playit (claim, túneles, estado) | BSD-2 | 0.1.2 (2025-07-18), el repo va por 0.2.0 |
| `playit-agent-proto` | mensajes del protocolo | BSD-2 | 1.3.0 (igual que el repo) |
| `playit-common` | utilidades internas | — | **no** (`publish = false`) |
| `playitd`, `playit-ipc`, `playit-cli` | el daemon, su canal local y la línea de comandos | — | **no** |

- La versión actual de `playit-agent-core` depende de `playit-common`, que
  **no se publica**. → Para usar la versión al día habría que traerla **por
  git, fijada a un commit** (p. ej. `89638d4` de la v2.0.2), no desde
  crates.io [COD].
- **Cómo se usa** [COD: `agent_core/src/playit_agent.rs`]: se crea
  `PlayitAgent::new(ajustes, búsqueda_de_orígenes)` con la URL de la API y la
  **clave secreta**, y se corre `agent.run()` como una tarea de tokio. Trae un
  "token de cancelación" para apagarlo y estadísticas (bytes, conexiones).
- **Lo que no viene hecho:** el daemon oficial (`playitd/src/daemon.rs`,
  ~2.000 líneas) agrega: pedir cada tanto la lista de túneles de la cuenta
  (`/v1/agents/rundata`) para saber a qué puerto local va cada uno y cuál es
  su dirección, reintentos con espera si se cae la red, detectar clave
  inválida, y registrar la versión. **Eso lo tendría que escribir el panel**
  (una versión chica, solo lo necesario) [COD].
- **Compatibilidad** [LOC: `src-tauri/Cargo.toml` y `Cargo.lock`]: tokio 1.48
  (el panel ya usa 1.48 ✅), rustls 0.23 con `ring` (ya está en el lock ✅),
  hyper 1 (ya está ✅). Suma **otra versión de reqwest** (0.12; el panel tiene
  0.11 y 0.13) y piezas para certificados HTTPS que el panel no necesita
  (`instant-acme`, `x509-parser`): el crate **no tiene "features"** para
  quitarlas [COD]. Más tiempo de compilación.
- **Tamaño:** el `playitd.exe` completo pesa 7,8 MB [OF]. Dentro del panel,
  muchas librerías se comparten: estimado **+3 a 5 MB** al `.exe` [NV].
- **Identidad del agente:** cada agente se presenta a playit con una
  versión y un "variant_id" (un UUID fijo del agente oficial) [COD:
  `agent_control/version.rs`]. Una app que lo incruste **no debería hacerse
  pasar** por el agente oficial: lo correcto sería pedirle a playit un
  identificador propio [NV: no hay documentación de esto].
- **Riesgo de mantenimiento:** la API interna del crate puede cambiar entre
  versiones sin aviso, y playit puede rechazar agentes viejos (existe el error
  `AgentVersionTooOld`) [COD]. Cada actualización de playit = revisar,
  recompilar y publicar una versión nueva de AnvilFork.

**La alternativa: `playitd.exe` invisible.** El panel baja el `.exe` oficial
(verificado con SHA-256, §6.3) o lo trae **dentro del instalador** (Tauri lo
permite como "sidecar") y lo arranca **sin ventana** (bandera de Windows
`CREATE_NO_WINDOW`) y **sin servicio**. El usuario no ve ninguna ventana;
solo aparecería en el Administrador de tareas.

| | **Incrustado (librería)** | **`playitd.exe` invisible** |
|---|---|---|
| ¿El usuario ve otro programa? | no, ni en el Administrador de tareas | no hay ventana; sí aparece como proceso aparte |
| Descarga aparte | no | sí (o dentro del instalador) |
| Encaje con las reglas de módulos (§6.5) | **resuelve los dos choques**: no hay `Child` ni descarga; es una tarea de tokio del módulo | necesita los dos cambios de §6.5 |
| Trabajo para el panel | **alto**: reescribir la parte chica del daemon (estado, reintentos) | **bajo**: hablar con el pipe local (§6.1) |
| Actualizar playit | recompilar AnvilFork | cambiar URL + hash |
| Si falla | puede afectar al proceso del panel (un pánico, un bloqueo) | se cae solo el agente; el panel lo reinicia |
| Antivirus | sin cambios | un `.exe` bajado que abre túneles **podría** levantar alertas [NV] |
| Ejemplo real | ninguno encontrado | PocketMC (Windows) y Block Party lo hacen así, con el agente oficial y su SHA-256 [3ro] |

**Recomendación:** empezar con **`playitd.exe` invisible** (menos código,
menos riesgo, lo mismo que hacen otras apps) y dejar el incrustado como
mejora si la experiencia lo pide. Para el usuario la diferencia es casi nula:
en los dos casos no ve ninguna ventana.

### 7.2 La opción "Third Party App" y los programas de socios

- **El asistente de cuenta** de playit (donde aparece "Third Party App /
  hosting provider or third party program like SquidServers") se arma con
  JavaScript y **no se pudo leer** con las herramientas de esta investigación
  [NV]. Qué hace exactamente esa opción: **no verificado**.
- **En la API hay dos tipos de agente** al vincular: `self-managed` (el
  normal) y `assignable` [COD: `ClaimAgentType`]. Hay errores como
  "un agente self-managed solo puede afectarse a sí mismo" y "no puede
  reasignar túneles" [COD] → la API **sí contempla** que un agente maneje sus
  propios túneles.
- **Crear túneles desde la app, sin que el usuario entre a la web:** la app
  Block Party (código abierto, 2026-10) lo hace: vincula con el flujo normal de
  claim (`agent_type: self-managed`) y luego, con la clave del agente
  (`Authorization: Agent-Key ...`), llama a `/tunnels/create` (tipo
  `minecraft-java`, origen `127.0.0.1:<puerto>`), `/tunnels/enable` (prender
  o apagar **un** túnel) y `/tunnels/delete` [COD-3ro:
  `internal/playit/api.go`]. Su README dice "Nothing to copy" [3ro]. Además
  maneja los errores `RequiresPlayitPremium` (sin lugar en el plan gratis:
  "4 TCP y 4 UDP", según ellos) y `RequiresVerifiedAccount` (hay que
  **verificar el correo** en playit) [COD-3ro].
  → Si esto funciona, **resuelve** el "apagar solo el túnel de esta instancia"
  de §6.2. **No verificado por nosotros**; y la API **no tiene documentación
  pública** (`https://api.playit.gg/` da 404) [OF].
- **Señales en contra:** en el foro oficial, un usuario dijo (2026-08) que la
  clave del agente es "solo lectura" y no crea túneles; un **moderador** de
  playit respondió que una clave a nivel de cuenta "no está disponible para
  ese propósito" [3ro: foro, hilo 5704]. Puede referirse a otra cosa (clave
  de cuenta, no de agente self-managed), pero muestra que playit **no ofrece**
  esto como producto.
- **Programa de socios:** solo hay **un** mensaje en el foro (2026-10-14) de
  alguien que dice que su app fue "aprobada como socio de Playit" y tiene una
  "Partner API key" con permiso "Create Agents"; pide documentación y **nadie
  le respondió** [3ro: foro, hilo 5855]. En las páginas oficiales **no hay**
  programa de socios ni API pública documentada [OF: `/partners`, `/developers`,
  `/api` muestran la portada]. SquidServers no aparece en playit.gg; en su
  propia web se contradice (dice que se integra con playit y también que no
  está afiliado) [3ro].
- **Conclusión:** la vía que **sí está probada por otros** es: claim normal
  (el usuario aprueba en el navegador) + agente oficial. Crear túneles por API
  con la clave del agente es **posible según código de terceros**, pero no
  documentado. Lo serio es **escribirle a playit** antes de publicar (§7.3).

### 7.3 Términos de uso: ¿se puede integrar en una app pública gratis?

Fuente: `https://playit.gg/terms` (actualizados el 2026-02-20) [OF].

| Cláusula | Qué dice (resumen) | Qué significa para AnvilFork |
|---|---|---|
| **3.4 Sin reventa ni redistribución** | no se puede revender, sublicenciar ni **distribuir** el Servicio, ni ofrecerlo dentro de un servicio "hosted, managed, **bundled**, white-labeled, or multi-tenant", ni dejar túneles "para uso de otros", **sin consentimiento previo por escrito** de Developed Methods LLC | AnvilFork **no revende**: cada usuario usa **su propia cuenta** de playit. Pero "bundled" (incluido dentro de otro producto) se puede leer como que **sí aplica** [NV: interpretación] |
| 3.3 | prohibido controlar o automatizar **muchos dispositivos** a distancia, o distribuir software no autorizado a equipos ajenos | AnvilFork no hace eso: cada usuario corre su panel en su PC |
| 3.1 | no saltarse límites, "including on any API calls" | respetar límites; nada de crear túneles en bucle |
| 2 | edad mínima **13 años** | cada usuario acepta esto al crear su cuenta en playit |
| 6 | pueden cambiar los términos sin aviso | revisar antes de cada versión |
| Licencia del código | el agente es **BSD-2** [OF: `LICENSE.txt`]: se puede redistribuir, incrustado o no, **conservando el aviso de copyright** de Developed Methods LLC | poner el aviso en "Acerca de / Licencias" del panel |

**Lo que no dicen los términos:** nada sobre apps que integran el agente en
nombre del usuario, ni registro de integradores [OF, por ausencia].

**Estado (2026-11-22):** Luis **mandó el correo** a `support@playit.gg` (único correo oficial publicado; sin contacto de negocios ni socios). Borrador en `scratch/correo-playit.md`. Pregunta: permiso para integrar el agente oficial en una app gratis (cada usuario con su cuenta), qué es "Third Party App", si se pueden crear túneles por API con la clave del agente, y si hay identificador de app o límites. **Esperando respuesta.** Alternativa: su Discord (https://discord.gg/AXAbujx).

**Recomendación:** antes de publicar AnvilFork con playit integrado,
**pedir permiso por escrito** a playit (soporte o el contacto de su web),
explicando: app gratis, cada usuario con su cuenta y su aprobación,
agente oficial sin modificar, sin reventa. Preguntar también: si pueden dar
un identificador de app (variant_id), si aceptan crear túneles por API con la
clave del agente, y qué es la opción "Third Party App". Mientras no
respondan: funciona para Luis y sus amigos; **publicarlo** es otra decisión.

### 7.4 Cómo lo viviría el usuario final

**La primera vez** (una sola vez por PC):

1. En la instancia, botón **"Compartir por internet"**.
2. El panel abre el navegador en `playit.gg/claim/<código>` [COD].
3. El usuario **crea su cuenta** de playit o inicia sesión, y si se lo piden,
   **verifica su correo** [COD-3ro: `RequiresVerifiedAccount`].
4. Aprueba "AnvilFork" en esa página.
5. Vuelve al panel: ya dice **"Vinculado"**. El panel guardó la clave en su
   archivo (§6.3) sin mostrarla.
6. El panel crea el túnel (tipo Terraria o Minecraft Java, `127.0.0.1` +
   puerto de la instancia) **por API** si playit lo acepta; si no, muestra
   "Crea el túnel en playit.gg" con un botón que abre la página correcta.
7. Aparece la **dirección** (host y puerto) con botón **Copiar**.

**Las veces siguientes:** el interruptor "Compartir por internet" de la
instancia; nada más. El túnel se prende y apaga con el server.

**Lo que no se puede evitar:**

- Que el usuario **tenga cuenta en playit.gg** y la apruebe **en el
  navegador** (es la forma de vincular; ni el panel ni playit lo saltan).
- Aceptar los términos de playit (los acepta el usuario, no el panel).
- La **dirección la elige playit** (host y puerto al azar en el plan gratis).
- Los **límites del plan gratis** (4 puertos; ancho de banda no publicado) y
  los avisos de playit, que el panel debe mostrar tal cual.
- Que el tráfico pase por playit (§3.1) y que el server vea a los jugadores
  con IP local (§6.3).
- Que si playit cambia su API, haya que actualizar AnvilFork.

### 7.4b Prueba técnica hecha (2026-11-24)

`playitd-windows-x86_64-signed.exe` v2.0.2: SHA-256 `6e62da9f…985238` igual
al de GitHub y firma válida (Developed Methods LLC). En `scratch/playit/`.

| Prueba | Resultado |
|---|---|
| `playitd` sin ventana (`--secret-path`, `--socket-path \\.\pipe\<propio>`, `--log-path`) | ✅ corre y se conecta |
| Canal local | ✅ saluda primero con `{"message_kind":"hello","data":{"protocol":{"ipc_version":3,...}}}`. Cada pedido: una línea JSON `{"ipc_version":3,"request_id":N,"request":{"type":"get_state"}}`; la respuesta llega como `{"message_kind":"response","data":{"request_id":N,"response":{...}}}`. Con otra versión responde `unsupported_protocol` |
| `get_status` / `get_state` | ✅ fase, versión, y por túnel `display_address`, `destination` (`127.0.0.1:<puerto>`), `is_disabled`, `disabled_reason`; además `account_status` y `agent_id` |
| `stop` | ✅ `accepted`, termina con código 0 |
| Crear túnel por API con la clave del agente vinculado **desde la ventana** (tipo `assignable`) | ❌ HTTP 401 `NotAllowedWithReadOnly`: esa clave es de solo lectura |
| Vincular como **`self-managed`** (`playit claim generate` → `claim url` → Luis aprueba en `playit.gg/claim/<código>` → `claim exchange`) | ✅ la clave se guardó directo a un archivo, sin mostrarla. Ojo: `claim exchange` escribe también texto de pantalla; hay que sacar la clave (64 hex) |
| `POST https://api.playit.gg/tunnels/create` con `Authorization: Agent-Key <clave self-managed>` (tipo `terraria`, `port_type: tcp`, origen `{"type":"agent","data":{"agent_id":...,"local_ip":"127.0.0.1","local_port":7778}}`) | ✅ HTTP 200 con el id del túnel; **gratis**, sin Premium |
| `/tunnels/list` con la misma clave | ✅ `active: true`, dirección asignada `<palabras>.tun.ply.gg` + puerto |
| El agente lo ve | ✅ en su log (`tunnel_count=1`), aunque el conteo **parpadea** 1↔0 cada pocos segundos con avisos `SessionNotSetup`; en `get_state` a veces sale vacío. Para el panel: confiar en `/tunnels/list` y reintentar `get_state` [a revisar] |
| `/tunnels/delete` | ✅ HTTP 200; la lista queda en 0 |

**Agente de desarrollo (decidido por Luis, 2026-11-24):** se **conserva**
el agente `AnvilFork-prueba` (`self-managed`, id `6df430dd-…`) para programar
la pestaña. Su clave está **solo** en
`scratch/playit/prueba-sm/playit.toml` (ignorado por git): nunca se imprime,
se copia ni se sube. Si se pierde o se filtra: borrar el agente en la web de
playit (Agents) y vincular otro. El agente de la ventana (`from-key-78f6`) y
su túnel Terraria (`wap-enzymes…:5022`) siguen en la cuenta, sin tocar.

**Conclusión:** el panel **puede crear el túnel solo**, siempre que el
vínculo sea `self-managed` (como Block Party). El flujo de §7.4 queda sin
pasos en la web salvo aprobar el agente. Sigue sin documentación oficial: la
respuesta de playit al correo sigue pendiente.

### 7.5 Qué haría falta para decidir

1. **Prueba técnica** (como §6.6, desde una terminal normal de Windows):
   vincular un agente self-managed y probar `/tunnels/create` con su clave
   para un túnel Terraria. Si funciona, el paso 6 de §7.4 queda sin web.
2. **Correo a playit** (§7.3) pidiendo permiso para la versión pública.
3. Con eso, Luis elige: invisible con `playitd.exe` (recomendado para
   empezar) o incrustado.

### 7.6 Qué cambió con la prueba real y cómo hacerlo "orgánico" (2026-11-23)

**Lo confirmado con Luis y un amigo (§5.0):** el plan gratis basta para
Terraria; la página de vínculo muestra IP, programa, ciudad e ISP del que
pide, y después pide un **nombre del agente**; el túnel se crea en la web con
la plantilla del juego; el server ve a cada jugador como una `127.x.x.x`
distinta (no la IP real); y por el túnel nadie cuenta como "anfitrión".

**Dónde está la fricción hoy** (lo que hizo Luis a mano):

| Paso manual | Cómo lo quitaría el panel |
|---|---|
| Bajar el agente, comprobar la huella, abrir una terminal | El panel lo baja verificado (URL + SHA-256 fijos) y lo corre **sin ventana** (`playitd.exe`, §7.1) |
| Copiar el link de vínculo | El panel abre el navegador solo en `playit.gg/claim/<código>` y espera la aprobación |
| Ponerle nombre al agente (`from-key-78f6`) | No se puede saltar (lo pide la web), pero el panel puede **sugerir** el texto: "AnvilFork de <nombre de la PC>" |
| Crear el túnel en la web: juego, nombre, agente, puerto | **Por API** con la clave del agente (`/tunnels/create`, tipo `terraria` / `minecraft-java`, origen `127.0.0.1:<puerto>`), como hace Block Party [COD-3ro]. **Falta probarlo** (§7.5) y la respuesta de playit |
| Copiar la dirección y pasarla | Botón **"Invitar"**: copia un texto listo para WhatsApp/Discord: "Terraria 1.4.5.8 · Unirse por IP: `<host>` · Puerto: `<puerto>`" (la contraseña **no** se incluye) |
| Dejar abierta la ventana | El agente se prende con el server y se apaga cuando no queda ninguno compartiendo |
| Acordarse de la contraseña | **"Compartir" no se puede encender sin contraseña** (Terraria) o lista blanca (Minecraft) |

**Flujo propuesto para un usuario cualquiera:**

1. Instancia → pestaña **Internet** → **Compartir por internet**.
2. Si no hay contraseña: "Ponle contraseña primero" con el campo ahí mismo.
3. Si no hay cuenta vinculada: "Vamos a conectar tu cuenta gratis de
   playit.gg" → se abre el navegador → el usuario inicia sesión o crea la
   cuenta, aprueba y escribe el nombre sugerido → el panel lo detecta solo.
4. El panel crea el túnel (o, si playit no lo permite, abre la página de
   crear túnel y detecta el túnel nuevo cuando aparece, comparando el puerto).
5. Tarjeta con la dirección, botón **Invitar** y el estado: en línea,
   jugadores conectados por el túnel y avisos de playit.
6. Las veces siguientes: solo el interruptor.

**Aviso de no afiliación (pedido de Luis, 2026-11-24):** Ajustes →
Internet y la pestaña de cada instancia dicen que AnvilFork no está
afiliado, asociado, patrocinado ni respaldado por playit.gg ni por
Developed Methods LLC (`modules.internet.disclaimer`).

**Textos que el panel debe mostrar siempre** (por lo aprendido):
"Cualquiera con la dirección puede intentar entrar"; "Con el túnel, los
baneos por IP no sirven: banea por nombre"; "playit.gg es un servicio
externo gratis; sus límites y avisos aparecen aquí".

**Antes de programarlo:** la prueba técnica de §7.5 (agente sin ventana +
canal local + crear el túnel por API) y la respuesta de playit al correo.

**Intención de Luis (2026-11-23):** la integración con playit **no
sustituye ni revende** playit: cada usuario usa su cuenta gratis y playit
aparece con su nombre. Más adelante, **sin prioridad**, Luis pensó en un
túnel **propio** como opción premium. Si se hace, tiene que ser
**infraestructura propia** (relay con frp, §3.2), separada de playit (nunca
cobrar por algo que pasa por playit: §7.3, cláusula 3.4).

## 8. PENDIENTE: pestaña "Internet" con proveedores intercambiables (2026-11-23)

Pedido de Luis: una pestaña en cada instancia para conectarla a internet
**por playit o por otra empresa o medio**. Análisis (nada programado).

### 8.1 La idea: una pestaña, varios "proveedores"

La pestaña no se casa con playit. Muestra **lo mismo** sea cual sea el medio
(dirección, estado, Invitar, avisos) y por dentro usa un **proveedor**:

| Proveedor | Para quién | Cuenta | Costo | Estado |
|---|---|---|---|---|
| **playit.gg** | cualquiera; lo recomendado | la del usuario en playit | gratis (Premium opcional, se paga a playit) | **probado a mano** (§5.0); falta la prueba técnica (§7.5) y la respuesta de playit |
| **Relay propio (frp)** | Luis y, si algún día existe, el túnel premium de AnvilFork | ninguna de terceros (token propio) | el VPS | diseñado en §3.2; **sin prioridad** (§7.6) |
| **Manual / abrir puerto** | quien sí puede abrir puertos en su router | ninguna | gratis | sin diseñar: solo instrucciones + IP pública + aviso de que expone la casa. En la casa de Luis **no sirve** (doble NAT) |
| ngrok, Pinggy, LocalXpose | — | — | el gratis no sirve para jugar (1 GB/mes, corte a los 60 min, solo HTTP) | **descartados** (§2) |
| Cloudflare, Tailscale, ZeroTier, Radmin | — | — | los jugadores tendrían que instalar algo | **no cumplen** el requisito |
| Steam (`-steam -lobby friends`) | solo Terraria vanilla con amigos de Steam | Steam | gratis | **no** con TShock (§3.3) |

### 8.2 El contrato común (como `GameStrategy`, pero para internet)

Cada proveedor cumpliría lo mismo, así la pestaña no cambia:

| Qué | Para qué |
|---|---|
| `id`, nombre y si necesita cuenta | elegir y mostrar ("playit.gg (gratis, con tu cuenta)") |
| vincular / desvincular | playit: claim en el navegador; frp: token propio; manual: nada |
| asegurar el túnel de una instancia (juego + puerto) | crear o encontrar el túnel; Terraria = TCP 7777, Minecraft Java = TCP 25565, Bedrock = **UDP** 19132 (revisar si el gratis de playit lo cubre) |
| prender / apagar | con el server, si el usuario lo pidió |
| estado | apagado, conectando, **en línea**, límite superado, error + avisos del proveedor tal cual |
| dirección | host y puerto para el botón **Invitar** |

### 8.3 Cómo encaja en el código (reglas de módulos de `AGENTS.md`)

- **Un solo módulo** `modules/internet/` con un submódulo por proveedor y
  una **feature de Cargo por proveedor** (`internet-playit`, `internet-frp`):
  un build sin la feature no trae nada de ese proveedor. Interruptor en
  Ajustes, apagado por defecto.
- Config en `settings.json` (`modules.internet`: proveedor elegido y, por
  instancia, "encender con el server"). Nada en `instance.json`.
- Secretos: **un archivo por proveedor** (`modules/internet/playit.toml`,
  `modules/internet/frp.token`), nunca impresos, nunca en la línea de
  comandos.
- **Dos piezas del núcleo que hacen falta antes** (los choques de §6.5, que
  valen para cualquier proveedor):
  1. **Procesos auxiliares en `runtime/`** (arrancar, parar, matar, con
     test): `playitd.exe` o `frpc.exe` no son servers, pero son procesos.
  2. **Descarga verificada pública** (URL + SHA-256 fijos), la misma que ya
     usan Java, .NET y TShock.
- El **bridge (IA)** no ve nada al principio. Si algún día, solo dirección y
  estado; nunca claves ni códigos de vínculo.

### 8.4 La pestaña

1. **Proveedor** (si hay más de uno habilitado) con una línea de qué es y
   quién ve el tráfico.
2. **Candado de seguridad:** no se puede compartir sin contraseña
   (Terraria) o lista blanca + `online-mode` (Minecraft).
3. **Cuenta:** vincular / vinculada / desvincular (con el recordatorio de
   quitar el agente también en la web del proveedor).
4. **Esta instancia:** interruptor "Compartir por internet", dirección,
   **Invitar** (texto listo para WhatsApp/Discord, sin contraseña) y estado.
5. **Avisos fijos:** "Cualquiera con la dirección puede intentar entrar";
   "Con túnel, los baneos por IP no sirven: banea por nombre" (§5.0).

### 8.5 Orden propuesto

| Paso | Qué | Depende de |
|---|---|---|
| 0 | Procesos auxiliares en `runtime/` + descarga verificada pública, con tests | ✅ 2026-11-23 (ver abajo) |
| 1 | Prueba técnica de playit sin ventana + crear el túnel por API (§7.5) | permiso de Luis para bajar `playitd` |
| 2 | Pestaña Internet con **playit** | 0, 1 y, para publicar la app, la respuesta de playit |
| 3 | Proveedor **manual** (solo instrucciones) | 2 (reusa la pestaña) |
| 4 | Proveedor **frp** propio / premium | decisión de Luis, VPS, documento de diseño |

**Paso 0 hecho (2026-11-23):** `runtime/helpers.rs` (`HelperProcesses`,
`HelperSpec`; el runtime los expone con `InstanceRuntime::helpers()`):
programas auxiliares solo por **ruta absoluta**, sin ventana, sin stdin,
salida a un log, un nombre por auxiliar (`modulo.algo`), `stop` que mata sin
esperar con el lock tomado. En Windows cada uno entra a un **job con
`KILL_ON_JOB_CLOSE`**: si el panel se cae, Windows lo mata (si no se puede
crear el job, no arranca). La descarga verificada (`download.rs`) ya existía:
ahora los módulos la pueden usar (`modules/mod.rs`, regla 2). Tests: 7 (con
`ping` real), incluido **matar de golpe** a un proceso que hace de panel: el
auxiliar muere; sin el job, ese test falla. Mutaciones 6/7 detectadas; la
que no (quitar `stop_all` del `Drop`) la cubre el job, a propósito.

### 8.6 Decisiones para Luis (antes de codear)

- ¿Un proveedor **por PC** (más simple) o elegible **por instancia**?
- "Encender con el server": ¿apagado por defecto (recomendado) o prendido?
- ¿Incluir el modo **manual** aunque en su casa no sirva?

**Decidido (Luis, 2026-11-23):** el proveedor y la cuenta se configuran **en
general** (Ajustes de AnvilFork, una vez por PC) y en cada instancia solo se
**activa o desactiva** "Compartir por internet". Consecuencias:

- Un solo agente y una sola cuenta para todas las instancias; cada instancia
  que se comparte usa **su propio túnel** (su puerto). El plan gratis de
  playit permite unos 4 túneles TCP (según Block Party, §7.2): con más
  instancias compartidas a la vez, playit pedirá Premium y la pestaña debe
  decirlo tal cual.
- La pestaña de la instancia no pregunta proveedor: si no hay ninguno
  configurado, muestra "Configura internet en Ajustes" con el botón.
- Si un día existe el premium propio, se elige en Ajustes igual.

**Decidido (Luis, 2026-11-23):** "Compartir por internet" empieza
**apagado** en cada instancia; solo se enciende si el usuario lo activa.

**Decidido (Luis, 2026-11-23):** se **incluye el modo manual** (abrir
puerto en el router) como proveedor: instrucciones paso a paso, la IP
pública y el puerto de la instancia, y el aviso de que expone la IP de la
casa. No abre puertos solo (nada de UPnP automático) y no promete que
funcione con doble NAT. Va después de playit (paso 3 de §8.5).

**Todas las decisiones de §8.6 están tomadas.** Lo siguiente es el paso 0
de §8.5 cuando Luis lo pida.

### 8.7 Paso 2 en sub-etapas (Luis: "Pestaña Internet", 2026-11-24)

| Sub-etapa | Qué | Cómo se prueba |
|---|---|---|
| **2.1** | **Motor, sin pantallas.** Módulo `modules/internet/` (feature `internet-playit`): bajar `playitd` verificado; **vincular la cuenta sin `playit.exe`** (el panel habla con `/claim/setup` y `/claim/exchange` como hace `playit claim exchange`, tipo `self-managed`, y guarda la clave en su archivo sin mostrarla); arrancar y parar el agente como auxiliar; cliente de la API (`/agents/rundata`, `/tunnels/list`, `create`, `enable`, `delete`) | tests con un servidor HTTP falso (respuestas y errores de playit, clave rara rechazada) + prueba real con el agente de desarrollo (§7.4b): crear, listar y borrar un túnel |
| **2.2** | **Ajustes → Internet**: interruptor del módulo, vincular / vinculada / desvincular, "usas N de 4 túneles" | Luis vincula desde la pantalla |
| **2.3** | **Pestaña Internet de la instancia**: Compartir (con el candado de contraseña), dirección, Invitar, estado y avisos; el túnel se prende y apaga con el server | Luis y un amigo entran por el túnel creado por el panel |

Datos del código oficial (v2.0.2, `playit-cli/src/main.rs` y
`api_client/src/api.rs`), para no depender de `playit.exe`:

- Código de vínculo: 5 bytes al azar en hex (10 caracteres); la página es
  `https://playit.gg/claim/<código>`.
- `/claim/setup` con `{code, agent_type: "self-managed", version}` responde
  `WaitingForUserVisit` → `WaitingForUser` → `UserAccepted` o
  `UserRejected` (errores: `InvalidCode`, `CodeExpired`,
  `VersionTextTooLong`). `playit` pregunta cada 200 ms; el panel, cada 2 s.
- `/claim/exchange` con `{code}` devuelve `{secret_key}`.
- Toda respuesta viene en un sobre `{"status": "success" | "fail" | "error",
  "data": …}`; `error` trae `{type: validation | path-not-found | auth |
  internal, message}`.
- `/agents/rundata` (con `Agent-Key`) da `agent_id`, `agent_type` y
  `account_status`: el panel no necesita el canal local para saber a qué
  agente crear el túnel.

**2.1 hecha (2026-11-24).** `src-tauri/src/modules/internet/`
(`mod.rs`: configuración `modules.internet`; `playit/mod.rs`: agente,
clave y vínculo; `playit/api.rs`: cliente de la API). Feature
`internet-playit`, sin pantallas ni commands todavía.

- **Clave:** solo en `<AppData>/modules/internet/playit/playit.toml`. Se
  acepta solo si son letras y números ASCII (32-256), así no puede romper el
  TOML. Se tapa en todo error, aunque playit la repita. Va al agente por
  `--secret-path`, nunca en los argumentos.
- **Agente:** `playitd-2.0.2.exe` en la misma carpeta, reverificado
  (tamaño + SHA-256) **antes de cada arranque**; si no coincide, no corre.
  El canal local es `\\.\pipe\anvilcraft-playit-<PID del panel>`.
- **Túneles:** siempre hacia `127.0.0.1` y el puerto de la instancia, TCP,
  plantilla `terraria` o `minecraft-java`.
- **Tests:** 9 con un servidor falso, como playit (vincular paso a paso,
  rechazo, código vencido, plazo, claves raras, clave tapada en errores,
  forma del pedido de crear, 429, agente sin clave o con `.exe` cambiado) y
  la prueba real `prueba_real_playit` (`--ignored`), que usa la clave de
  desarrollo **donde está** (no la copia). Suite completa 164/165 (falla
  solo el test del parser de Minecraft de siempre). **Mutaciones 7/7
  detectadas:** agente `assignable`, clave sin tapar, guardar una clave
  rara, no reverificar el `.exe`, túnel a `0.0.0.0`, ignorar el rechazo,
  sin plazo.
- **Prueba real (2026-11-24):** ✅ bajó `playitd` de GitHub y lo verificó,
  `/agents/rundata` → `self-managed`, agente corriendo, túnel creado
  (`wap-vogue.tun.ply.gg:7716` → `127.0.0.1:7791`, activo), apagado y
  borrado; ningún `playitd` vivo después. Dato nuevo: `account_status`
  vino como **`ready`** (no está en la lista de §9.2; se muestra tal cual).
- **Fuera de 2.1** (van en 2.3): el canal local del agente (fase, tráfico,
  avisos) y prender/apagar el túnel con el server.

**2.2 hecha (2026-11-24).** Ajustes → Internet
(`src/lib/modules/internet/InternetSettings.svelte`, 38 textos es/en) y los
commands `internet_status`, `internet_set_enabled`, `internet_link_start`,
`internet_link_cancel`, `internet_unlink` e `internet_account`.

- **Vincular:** el panel genera el código y abre el navegador. Espera en
  segundo plano (hasta 10 min) y la pantalla pregunta el estado cada 2 s
  (esperando la visita → esperando la aprobación → terminando). Con
  "Cancelar" o un vínculo nuevo, el anterior se aborta, y un vínculo viejo
  nunca pisa el estado del nuevo (cada uno tiene su número).
- **Apagar el módulo** corta el vínculo en curso y para el agente, pero
  **no** borra la clave. **Desvincular** sí la borra y apaga "Compartir" en
  todas las instancias. La pantalla recuerda que el agente sigue en la web.
- **Cuenta:** `internet_account` (`/agents/rundata` + `/tunnels/list`) se
  pide al abrir y con "Actualizar", nunca en bucle. Avisa si el agente no
  es `self-managed`.
- Script nuevo `npm run dev:modulos` (Bridge + Internet).
- **Pruebas:** suite 167/168 (falla solo el test del parser de siempre); 3
  tests nuevos de la lógica del vínculo; **mutaciones 3/3** (vínculo viejo
  pisa al nuevo, terminar otro vínculo, rechazo tomado como espera).
  Traducciones 565/565. `svelte-check` sin errores nuevos.
- **Prueba real con Luis (2026-11-24):** vinculó desde la pantalla. La clave
  quedó en `playit.toml` (80 bytes, sin mostrarla) y en `settings.json`
  quedó `{"enabled":true,"provider":"playit","shared":[]}`. La pantalla
  muestra "Cuenta: lista", "Túneles TCP: usas 1 de 4" (el 1 es su túnel de
  la ventana: el conteo es **de toda la cuenta**) y ningún túnel de
  AnvilFork (la lista con clave `self-managed` trae **solo los de ese
  agente**). Desvincular no se probó con la cuenta real, para no tener que
  vincular de nuevo; lo cubre el test de la clave.

**2.3 hecha (2026-11-26).** Pestaña **Internet** de cada instancia
(`InternetInstanceTab.svelte`) y `modules/internet/share.rs`, con los
commands `internet_instance`, `internet_set_shared` e `internet_set_public`.

- **Compartir:** crea un túnel de playit hacia `127.0.0.1:<puerto>` (uno
  por instancia, se reusa si sigue apuntando bien: la dirección no cambia).
  Dejar de compartir lo **borra**. El agente corre solo mientras haya una
  instancia compartida **encendida**.
- **Modo Privado / Público** (pedido de Luis): **privado** (por defecto)
  exige candado (contraseña en Terraria; lista blanca + `online-mode` en
  Minecraft). **Público** lo comparte sin candado, tras un segundo clic con
  aviso. Minecraft **nunca** se comparte sin `online-mode`: sin eso
  cualquiera entra con el nombre del dueño (operador).
- **El candado se revisa siempre**, no solo al encender: en cada cambio de
  estado del server y cada 15 s. Si una compartida encendida deja de cumplir
  su modo, el agente se **pausa** (el túnel no se borra). Ante la duda (no
  se pudo leer el perfil), no se comparte.
- **Primer túnel de un agente nuevo:** playit responde `AgentVersionTooOld`
  hasta que `playitd` se conecta una vez; el panel prende el agente y
  reintenta (hasta 60 s).
- **Invitar** copia un texto listo para mandar (dirección o SRV en
  Minecraft; host y puerto en Terraria). Aviso de no afiliación con
  playit.gg en la pestaña y en Ajustes; al desvincular, aviso con botón para
  borrar el agente en playit.gg (la API no tiene forma de borrarlo).
- **Pruebas:** suite 176/177 (falla solo el test del parser de siempre);
  mutaciones de 2.3: 7/7 + 4/4 del modo público (público sin `online-mode`,
  privado sin candado, revisión de las encendidas, perfil de Minecraft).
- **Prueba real (2026-11-26, Purpur 26.3, `prueba-play`):** Luis compartió
  y un amigo (BlazeRaslin) entró por la dirección de playit. Con la lista
  blanca, el server lo rechazó (*not whitelisted*); en modo público, con
  `whitelist off`, entró y jugó ~3 min. La pausa automática (privado sin
  lista blanca) está cubierta por tests; falta verla en el panel.
- **Terraria** queda sin prueba real: Terraria 1.4.6 (24-nov) no conecta
  con TShock 6.2.1 (1.4.5.8). Ver el diseño pendiente de tipos de servidor.

## 9. Inventario de lo que da playit (datos, acciones, estados) — 2026-11-24

Pedido de Luis: revisar **todo** lo que se puede obtener y hacer, para no
dejar nada fuera; **la selección final** (qué va en la app y qué se deja a la
web de playit) se decide en la etapa final. Fuentes: código oficial v2.0.2
(`packages/api_client/src/api.rs`, `packages/playit-ipc/src/model.rs` y
`ipc.rs`) [COD] y pruebas en vivo, de solo lectura, con el agente de
desarrollo (§7.4b) [VIVO].

### 9.1 Tres fuentes

| Fuente | Cómo se le pregunta | Frecuencia | Qué sabe |
|---|---|---|---|
| **Agente** (`playitd`, en la PC) | canal local (pipe), JSON por línea | **en vivo**: con `subscribe` manda ~13 eventos/s [VIVO] (estadísticas cada 0,1 s [COD]) | su estado, los túneles que maneja, tráfico y conexiones, avisos, log |
| **API de playit** (`api.playit.gg`) | HTTPS con `Agent-Key` | cuando se pida (respetar límites, §7.3 cláusula 3.1) | túneles de este agente con todo su detalle, límites de puertos de la cuenta, región |
| **El server del juego** | lo que el panel ya lee | en vivo | jugadores, nombres, entradas y salidas |

### 9.2 Datos del agente (canal local) [COD + VIVO]

Mensajes: el agente saluda (`hello`), responde pedidos (`response`) y, tras
`subscribe`, manda eventos
`{"message_kind":"event","data":{"event":{"type":…,"data":…}}}` de cuatro
tipos: `status`, `lifecycle`, `stats`, `log`.

| Dato | Campo | Ejemplo real | Para qué |
|---|---|---|---|
| Fase del servicio | `status.phase`: `waiting_for_secret`, `has_invalid_secret`, `disabled_over_limit`, `starting`, `running`, `stopping`, `error` | `running` | semáforo |
| Ciclo de vida | `lifecycle.state` (+ error con código y mensaje) | `starting` → `running` | semáforo con motivo |
| Último error | `status.last_error` (código, mensaje, `retryable`) | `null` | explicar fallas y si conviene reintentar |
| Tiempo encendido, versión, PID | `uptime_secs`, `version`, `pid` | `2.0.2` | detalles técnicos |
| **Tráfico de la sesión** | `stats.bytes_in`, `stats.bytes_out` | — | medidor o gráfica en vivo |
| **Conexiones activas** | `stats.active_tcp`, `stats.active_udp` | — | "N conexiones por internet" |
| Túneles del agente | `tunnels[]`: `id`, `display_address`, `destination`, `is_disabled`, `disabled_reason` | `wap-enzymes.tun.ply.gg:5022` → `127.0.0.1:7777` | dirección y a qué instancia va |
| Túneles en preparación | `pending_tunnels[]`: `id`, `status_msg` | `[]` | "preparando tu túnel…" |
| Certificado (solo túneles HTTPS) | `tunnels[].certificate` | — | no aplica a juegos |
| **Avisos de playit** | `notices[]`: `priority`, `message`, `resolve_link` | `[]` | mostrarlos tal cual, con su link |
| Estado de la cuenta | `account_status`: `unknown`, `guest`, `email_not_verified`, `verified` | `verified` | pedir verificar el correo |
| Id del agente | `agent_id` | `6df430dd-…` | vincular con la API |
| Log del agente | evento `log`: nivel, origen, mensaje, hora | `warn … SessionNotSetup` | ventana de diagnóstico |

Pedidos del canal: `subscribe`, `get_status`, `get_state`, `stop`,
`set_secret`, `reset_secret`, `get_secret_path`, `get_account_login_url`.
El último **solo sirve con cuentas de invitado** (con una verificada responde
`AccountIsNotGuest`) [VIVO]: no sirve para un botón "abrir mi cuenta".

### 9.3 Datos de la API [COD + VIVO]

`/tunnels/list` (con la clave de un agente `self-managed` devuelve **sus**
túneles y los límites **de la cuenta**):

| Dato | Campo | Ejemplo real | Para qué |
|---|---|---|---|
| **Puertos usados / permitidos** | `tcp_alloc` y `udp_alloc`: `allowed`, `claimed`, `desired` | TCP **4** permitidos, 1 usado; UDP 4, 0 [VIVO] | "Usas 1 de 4 túneles gratis" |
| Nombre, tipo, fecha | `name`, `tunnel_type`, `created_at` | `terraria` | tarjeta |
| Activo / por qué no | `active`, `disabled_reason`: `requires-premium`, `over-port-limit`, `ip-used-in-gre`, `public-port-not-available` | `true` | avisos claros |
| **Vencimiento** | `expire_notice`: fecha de apagado, fecha de borrado, motivo | — | "se apaga el día X" |
| Dirección | `alloc.data.assigned_domain` + `port_start` | `wap-raider.tun.ply.gg` | botón Invitar |
| **SRV (Minecraft)** | `alloc.data.assigned_srv` | — | entrar sin escribir puerto |
| IP fija | `static_ip4`, `static_ip6`, `ip_hostname` | `147.185.221.214` | alternativa a la dirección |
| Tipo de IP y de asignación | `ip_type` (`both`/`ip4`/`ip6`), `assignment` (`shared-ip`, `dedicated-ip`, `dedicated-port`) | `shared-ip` | detalles (lo dedicado es Premium) |
| Región del túnel | `region` (`global`, `north-america`, `south-america`…) | `global` | detalles |
| Límite de velocidad | `ratelimit`: bytes/s, paquetes/s | sin límite | detalles |
| Destino en la PC | `origin` (agente, IP local, puerto) | `127.0.0.1:7777` | comprobar que apunta a la instancia |
| Proxy Protocol, firewall, verificación de nombre | `proxy_protocol`, `firewall_id`, `hostname_verify_level` | — | ver 9.4 |
| Agente pasado de límite | `agent_over_limit` | `false` | aviso |

Otros: `/query/region` → región y punto de playit más cercanos
(`dallas-texas`, `USDallas` para la casa de Luis) [VIVO];
`/agents/routing/get` → IPs de los servidores de playit a los que se conecta
el agente [VIVO]; `/v1/schemas/get` (esquemas, no útil).

### 9.4 Acciones posibles por API [COD]

| Acción | Ruta | Nota |
|---|---|---|
| Crear túnel | `/tunnels/create` | ✅ probado (§7.4b) |
| Borrar túnel | `/tunnels/delete` | ✅ probado |
| **Prender / apagar un túnel** | `/tunnels/enable` | resuelve "apagar solo el de esta instancia" (§6.2) sin tocar los demás |
| Cambiar destino (IP/puerto local) | `/tunnels/update` | si el usuario cambia el puerto de la instancia |
| Renombrar túnel / agente | `/tunnels/rename`, `/agents/rename` | nombres legibles ("Terraria – Mi mundo") |
| Límite de velocidad | `/tunnels/ratelimit` | el usuario podría poner un tope |
| Proxy Protocol v1/v2 | `/tunnels/proxy/set` | daría la **IP real** de los jugadores, pero Terraria/TShock y Minecraft vanilla **no lo entienden** (se romperían las conexiones). Solo con un proxy que lo soporte (p. ej. Velocity) [NV] |
| Firewall | `/tunnels/firewall/assign` | los firewalls se crean en la web [NV] |
| Dominio propio, IP/puerto dedicado, región | `/shop/…`, `alloc` | **Premium**: dejar a la web |
| Login, cobros, reembolsos | `/login/*`, `/charge/*` | **nunca** desde el panel |

### 9.5 Estados y errores que el panel tendría que traducir

- **Fase del agente:** esperando clave, clave inválida, desactivado por
  límite, arrancando, en línea, deteniéndose, error.
- **Cuenta:** invitado, correo sin verificar, verificada.
- **Túnel apagado por:** requiere Premium, límite de puertos, puerto público
  no disponible.
- **Al crear:** `RequiresVerifiedAccount`, `RequiresPlayitPremium`,
  `AgentVersionTooOld`, `InvalidPortCount`, `InvalidOrigin`… (todos en
  `TunnelCreateError`).
- **Canal local:** `invalid_secret`, `agent_disabled_over_limit`,
  `unsupported_protocol`, `access_denied`… (`ServiceErrorCode`).
- **Auth:** `NotAllowedWithReadOnly` (clave de un agente `assignable`, §7.4b).

### 9.6 Lo que no se puede obtener

| Falta | Por qué |
|---|---|
| IP real / país de cada jugador | llegan como `127.x.x.x` (§5.0); Proxy Protocol no sirve con estos servers |
| Ping de cada jugador | ni playit ni el server lo publican |
| **Historial** de ancho de banda (la gráfica de la web) | no está en la API del agente; se puede armar una propia con `stats` mientras el panel esté abierto |
| Cuota mensual restante | playit no publica límite de transferencia |
| Abrir la cuenta de playit ya con sesión | `get_account_login_url` solo para invitados |

### 9.7 Ordenado por lugar (BORRADOR para la etapa final, nada decidido)

| Lugar | Candidatos |
|---|---|
| **Pestaña Internet de la instancia** (lo esencial) | interruptor Compartir; semáforo (fase + motivo); **dirección + Invitar** (SRV en Minecraft); conexiones activas; tráfico de la sesión; avisos de playit con su link |
| **Detalles** (plegable en la misma pestaña) | IP fija v4/v6, región, tiempo encendido, versión del agente, límite de velocidad, fecha de creación, vencimiento |
| **Ajustes → Internet** (una vez por PC) | proveedor, cuenta vinculada (verificada o no), **"usas N de 4 túneles"**, lista de túneles de AnvilFork con prender/apagar/borrar, desvincular, log del agente para diagnóstico |
| **Web de playit** (botón "Abrir playit.gg") | gráfica histórica, Premium, dominios propios, IP/puerto dedicados, región, firewall, borrar el agente, cobros |

Cadencia sugerida: `subscribe` una sola vez y mostrar a 1 vez/s (no 13);
`/tunnels/list` al abrir la pestaña, al crear o cambiar un túnel y cada
pocos minutos, no en bucle.

## 10. Vínculo oficial con API key de socio: el intermediario (2026-12-07)

> **Estado:** diseño, **nada programado**. La solicitud de socio a playit se
> envió el 2026-12-06 (`playit.gg/account/partner-application`) y está en
> revisión. Esto se construye **solo si** la aprueban y después de confirmar
> con playit que el esquema les parece bien.

### 10.1 Qué cambia con la aprobación

| | Hoy ("claim") | Con API key de socio |
|---|---|---|
| Cómo vincula el usuario | aprueba el agente en `playit.gg/claim/<código>` | saca un **código de configuración** en playit.gg (asistente → "Third Party App") y lo pega en el panel |
| Quién crea el agente | el agente oficial, al ser aprobado | `POST /v1/partner/create_agent` con `Api-Key`, `variant_id` y `account_setup_code`; devuelve `agent_secret_key` |
| Cómo aparece en su cuenta | agente genérico | agente con nombre propio (`variant_id` de AnvilCraft) |
| Límites del plan | 4 puertos gratis, 16 con Premium | **los mismos**: la aprobación no da más túneles |

Siguen valiendo todas las reglas de playit: una cuenta por usuario (la crea
el usuario), nada de abrir el navegador sin un botón, aviso de no afiliación,
acceso a su cuenta de playit, nada de reventa sin acuerdo escrito, nada de
saltarse límites o bans.

### 10.2 El problema: la API key no puede ir en la app

La `Api-Key` de socio es un **secreto de AnvilCraft**, no del usuario. No
hay forma segura de esconderla en el `.exe`, y el código es público:

- **Cifrada:** la clave para descifrarla tiene que ir en el mismo `.exe`.
- **Ofuscada o partida en trozos:** la app la arma completa para usarla; se
  saca con un depurador o leyendo la memoria.
- **En tránsito:** la app la manda por internet; se intercepta con un proxy
  en la propia PC del usuario.

Ofuscar solo retrasa. Regla: **un secreto que el cliente puede usar, el
cliente lo puede revelar.** La key tiene que quedarse en un server.

### 10.3 El diseño: un intermediario mínimo

Es el mismo patrón que la **activación en línea de programas de pago**: la
app nunca tiene el secreto; manda al server algo que prueba quién es el
usuario, y el server, que sí tiene el secreto, hace la operación.

```
App AnvilCraft ──(código de configuración)──► Intermediario ──(código + Api-Key + variant_id)──► api.playit.gg
               ◄────(agent_secret_key)──────               ◄────────(agent_secret_key)────────────
```

| Pieza | Qué hace | Por qué es seguro |
|---|---|---|
| `Api-Key` de socio | vive **solo** en el server (archivo `600` o variable de entorno del servicio) | nunca viaja a la app, ni al repo, ni a los logs |
| Un solo endpoint, `POST /playit/link` | recibe `{ "setup_code": "..." }`, llama a `create_agent`, devuelve la clave del agente | no lista, no borra, no tiene panel ni otras rutas |
| Código de configuración | lo genera el usuario **con su sesión** de playit; de un solo uso y probablemente con caducidad [NV] | aunque un extraño use el intermediario, solo puede crear agentes en **una cuenta suya**: no toca cuentas ajenas |
| `agent_secret_key` | vuelve a la app por HTTPS y se guarda como hoy (§6.3) | es la clave del agente **del usuario**, no la de AnvilCraft |

**Protecciones del endpoint:**

- Solo HTTPS (detrás del proxy inverso del server).
- Validar el formato del código antes de llamar a playit; cuerpo máximo de
  unos cientos de bytes.
- Límite de pedidos por IP (por ejemplo, 5 por minuto y 30 por día).
- **No registrar** códigos, claves ni respuestas de playit; en el log, solo
  fecha, resultado (ok/error) y código de error.
- Respuestas de error genéricas hacia la app; el detalle queda en el server.
- Tiempo máximo corto para la llamada a playit (10 s).

### 10.4 En qué se parece y en qué no a una activación de licencias

| | Activación de software de pago | Intermediario de playit |
|---|---|---|
| Secreto en el server | clave para firmar licencias | `Api-Key` de socio |
| Lo que manda la app | número de serie + datos de la PC | código de configuración de playit |
| Quién prueba la identidad | el número de serie comprado | la **sesión de playit** del usuario, que generó el código |
| Lo que devuelve | licencia firmada | `agent_secret_key` de su agente |
| Si alguien copia la respuesta | podría usar la licencia en otra PC | solo obtiene acceso a **su propio** agente |

Aquí es más simple que una activación: no hace falta firmar nada ni atar
nada a la PC, porque el código ya demuestra que la cuenta es del usuario.

### 10.5 Riesgos que quedan

| Riesgo | Efecto | Mitigación |
|---|---|---|
| Otra app usa el endpoint y crea agentes con el nombre de AnvilCraft | no obtiene la key ni acceso a cuentas ajenas; ensucia las estadísticas | límite por IP; si se abusa, rotar la key con playit y cambiar la ruta |
| El server se cae | **solo** falla vincular cuentas nuevas; los túneles que ya funcionan siguen, porque la clave del agente vive en la PC del usuario | mensaje claro en el panel; el flujo "claim" de hoy como respaldo |
| Se filtra la `Api-Key` del server | alguien podría crear agentes con el nombre de AnvilCraft | rotarla con playit; el archivo con permisos `600` y fuera de cualquier repo |
| Los códigos de los usuarios pasan por un server de terceros (el nuestro) | privacidad | no se guardan; decirlo en el aviso del panel y en la política del proyecto |

### 10.6 Antes de construirlo

1. Aprobación de playit y su `Api-Key` / `variant_id`.
2. Preguntar a playit: si la key se puede usar desde un intermediario así,
   si tiene permisos limitados ("Create Agents" solamente) y si el código de
   configuración caduca.
3. El server donde vaya es **producción**: análisis de instalación, reversión
   y verificación, y permiso del dueño antes de instalar nada.
4. En el panel: pantalla "Pegar código", con el flujo "claim" actual como
   alternativa si el intermediario no responde.

## 11. playit en Linux (investigado el 2026-12-07)

**Estado: implementado el 2026-12-07** (§11.2, puntos 1-4, más el cierre
con el panel por `PR_SET_PDEATHSIG` en `runtime/helpers.rs`). Falta la
prueba real de §11.3.

**Conclusión: se puede, y es un cambio chico.** Hoy el panel solo baja
`playitd-windows-x86_64-signed.exe`, así que en Linux el túnel no arranca
("Exec format error"). Pero playit sí publica `playitd` para Linux, con los
mismos argumentos que ya usa el panel.

### 11.1 Qué se comprobó (código de `playit-agent` v2.0.2, solo lectura)

| Pregunta | Respuesta | Dónde |
|---|---|---|
| ¿Hay `playitd` para Linux? | Sí: el archivo del Release `playit-linux-amd64` **es** `playitd` (el workflow copia `release/playitd` con ese nombre). `playit-cli-linux-amd64` es otra cosa (la consola). | `.github/workflows/build-release.yml` (líneas 72 y 143) |
| ¿Mismos argumentos? | Sí: `--secret-path`, `--socket-path`, `-l/--log-path` son comunes a todos los sistemas. El servicio oficial de Linux lo arranca así. | `packages/playitd/src/bin/playitd.rs`, `linux/playit.service` |
| ¿Necesita root? | No. Sin root solo hace `chmod` del socket (sin `chown` al grupo `playit`). | `packages/playitd/src/linux.rs` (`socket_permission_target`) |
| ¿Quién puede hablarle al socket? | Root, el mismo usuario que lo arrancó y el grupo `playit`. | `linux.rs` (`peer_may_connect`) |
| ¿Dependencias? | Ninguna: se compila con musl (estático). No le afectan las bibliotecas del AppImage. | workflow: `x86_64-unknown-linux-musl` |
| ¿Formato del archivo de la clave? | El mismo (`secret_key = "..."`): es el mismo código. | `playitd` |

Datos del archivo (API de GitHub, `digest` calculado por GitHub al subirlo):
`playit-linux-amd64`, 8 927 824 bytes, SHA-256
`9d27a8dbb4d2d8a7107fcabfa33028c789a30a64c97a36447fe4afb94e08dde9`.
Medido en una copia bajada el 2026-12-07: coinciden tamaño y SHA-256, y es
un ELF (ejecutable de Linux).

### 11.2 Lo que cambia en el panel

1. **Archivo por sistema**: URL, tamaño y SHA-256 del agente según el
   sistema (Windows: el actual; Linux x86_64: el de arriba). En otros
   sistemas (macOS, ARM) el túnel se oculta con un aviso.
2. **Permiso de ejecución**: después de bajarlo y verificarlo, `chmod 755`.
3. **Nombre**: `playitd-2.0.2` sin `.exe` en Linux.
4. **Canal local**: en Windows es un *named pipe*; en Linux, un socket en un
   archivo. **No usar un socket "abstracto" (`@nombre`)**: playitd no le
   pone control de acceso y cualquier usuario de la PC podría hablarle al
   agente (incluido cambiar la clave). Usar
   `$XDG_RUNTIME_DIR/anvilcraft-playit-<pid>.sock` (`/run/user/<uid>`, carpeta
   privada del usuario) y, si no existe, la carpeta del módulo. Ojo: la ruta
   de un socket admite como mucho 108 bytes; si se pasa, usar la otra.
5. Lo demás (vincular cuenta, API de túneles, reglas) ya es igual en los dos
   sistemas: va por la API web de playit, no por el agente.

### 11.3 Cómo se prueba

En la laptop con Linux: vincular la cuenta, crear el túnel, comprobar que el
agente corre como el usuario (no root), que el socket queda en
`/run/user/<uid>/` y que un amigo entra al server por la dirección de playit.

## Fuentes (leídas el 2026-11-22)

Oficiales:
- playit.gg: https://playit.gg/ , https://playit.gg/pricing ,
  https://playit.gg/support/playit-premium ,
  https://playit.gg/support/prohibited-uses , https://playit.gg/terms
- playit agente: https://github.com/playit-cloud/playit-agent y
  https://api.github.com/repos/playit-cloud/playit-agent/releases/latest
- playit, para §6: código de la etiqueta `v2.0.2` (commit `89638d4`):
  `packages/playit-cli/src/main.rs` y `portable.rs`,
  `packages/playitd/src/bin/playitd.rs`, `paths.rs`, `daemon.rs`,
  `windows/mod.rs`, `packages/playit-ipc/src/ipc.rs` y `model.rs`,
  `packages/api_client/src/api.rs`; y la ayuda
  https://playit.gg/support/terraria-dedicated-server-windows ,
  https://playit.gg/support/how-to-setup-a-mc-server
- playit, para §7: `Cargo.toml` del repo y de cada paquete,
  `packages/agent_core/src/playit_agent.rs`, `agent_control/version.rs`,
  `playitd/src/daemon.rs`, `api_client/src/api.rs` (v2.0.2);
  https://crates.io/api/v1/crates/playit-agent-core (y `playit-api-client`,
  `playit-agent-proto`); `LICENSE.txt` del agente;
  https://playit.gg/terms (2026-02-20) ; https://playit.gg/privacy-policy ;
  https://github.com/orgs/playit-cloud/repositories ;
  https://github.com/playit-cloud/support-docs
- ngrok: https://ngrok.com/pricing ,
  https://ngrok.com/docs/pricing-limits/free-plan-limits ,
  https://ngrok.com/docs/universal-gateway/cloud-endpoints/tcp ,
  https://ngrok.com/blog/tcp-endpoints-require-verification
- Pinggy: https://pinggy.io/ (sección de precios y FAQ; `/pricing` da 404)
- LocalXpose: https://localxpose.io/pricing , https://localxpose.io/docs
- Cloudflare: https://developers.cloudflare.com/spectrum/ ,
  https://developers.cloudflare.com/spectrum/protocols-per-plan/ ,
  https://developers.cloudflare.com/spectrum/reference/limitations/ ,
  https://developers.cloudflare.com/cloudflare-one/access-controls/applications/non-http/cloudflared-authentication/arbitrary-tcp/
- Tailscale: https://tailscale.com/kb/1223/funnel , https://tailscale.com/kb/1311/funnel
- frp: https://github.com/fatedier/frp y
  https://api.github.com/repos/fatedier/frp/releases/latest
- rathole: https://github.com/rathole-org/rathole y
  https://api.github.com/repos/rathole-org/rathole/releases/latest
- Steamworks: https://partner.steamgames.com/doc/features/multiplayer/networking ,
  https://partner.steamgames.com/doc/features/multiplayer/steamdatagramrelay

De terceros:
- https://terraria.wiki.gg/wiki/Server ,
  https://terraria.wiki.gg/wiki/Command-line_parameters ,
  https://terraria.wiki.gg/wiki/Guide:Setting_up_Steam_Multiplayer ,
  https://terraria.wiki.gg/wiki/Multiplayer
- https://github.com/Pryaxis/TShock/issues/1504 , /2972 , /3277 y
  https://github.com/Arthri/SteamEnablerPlugin
- Foro de playit: https://discuss.playit.gg/t/5704 ("Account level API key",
  respuesta de un moderador) y https://discuss.playit.gg/t/5855 ("Sharing of
  API documentation", sin respuesta)
- Block Party: https://github.com/Revise0592/block-party/pull/1 y su
  `internal/playit/api.go`, `playit.go`, `agent.go` (rama `main`)
- PocketMC: https://pocketmc.github.io/ y
  https://github.com/PocketMC/pocket-mc-windows
- SquidServers: https://squidservers.com/privacy-policy y
  https://support.squidservers.com/getting-started/what-is-squidservers/
- https://dev.to/instatunnel/ngrok-vs-playitgg-bypassing-cgnat-for-gaming-and-real-time-udp-traffic-in-2026-60b
  (comparativa, solo contexto)

Linux (§11, leídas el 2026-12-07):
- https://github.com/playit-cloud/playit-agent/tree/v2.0.2 (`packages/playitd`,
  `linux/playit.service`, `.github/workflows/build-release.yml`)
- https://github.com/playit-cloud/playit-agent/releases/tag/v2.0.2

Del repo:
- `docs/TERRARIA_SERVIDOR.md` §5 y `docs/STEAM_AMIGOS.md`
