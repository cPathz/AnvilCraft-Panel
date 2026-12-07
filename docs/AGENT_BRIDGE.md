# Agent Bridge — API local para que una IA controle instancias

> **Documento único del bridge.** Aquí está el contrato, el estado de cada caso
> de prueba, los bugs abiertos y la bitácora de pruebas. Si algo de otro
> documento lo contradice, **manda este**.
>
> - **Rama:** `feat/agent-bridge` (solo local). **No** está en `main`, **no** se
>   pushea, **no** entra en releases. Este archivo vive en esa rama a propósito:
>   si el bridge no se mergea, este doc tampoco.
> - **Código:** es un **módulo opcional** en `src-tauri/src/modules/agent_bridge/`
>   (`mod.rs` configuración y ciclo de vida, `http.rs` API y guardia, `token.rs`)
>   + su UI en `src/lib/modules/agent-bridge/`. Solo usa la API pública del
>   núcleo: `runtime/` (procesos) y `settings.rs` (su configuración). Un test lo
>   hace cumplir (`modules::tests::los_modulos_solo_usan_la_api_publica`).
> - **Primer consumidor:** un proyecto aparte (`corp-ia`) que lo usa para que
>   una IA arranque, pare y lea la consola de un server.

## Estado actual (resumen)

**Última prueba: 2026-11-17, corrida 5 (etapa 2) → 25/25 PASS** automáticas,
incluidas las peligrosas y las de seguridad, **+ 6/6 pruebas manuales** de la
interfaz (M1-M6, hechas con Luis). Todo verde.

| | Qué |
|---|---|
| ✅ | Módulo opcional: **no se compila** en los builds normales; se activa en **Ajustes → Control por IA** (apagado por defecto) |
| ✅ | **Permiso por instancia**: el agente solo ve y controla las instancias permitidas una por una (las demás le son invisibles) |
| ✅ | Token obligatorio, header `Host` validado, pedidos de navegador rechazados, un comando por pedido |
| ✅ | Listar, estado, arrancar, comandos, detener, reiniciar, logs, log en vivo; B1-B3, B5, B6 resueltos |
| 🟡 | **B4** `start` dice `ok` aunque `java` muera al segundo (documentado: hacer poll a `/status`) |
| ✅ | Pruebas manuales de la UI (M1-M6): interruptores, regenerar token, permisos y build normal |

---

## 1. Cómo levantarlo para probar

1. **Cerrar el panel instalado** (`D:\Program Files\AnvilCraft Panel\`). Usa las
   mismas instancias; dos paneles a la vez pueden pelearse por la misma.
2. Verificar rama: `git branch --show-current` → `feat/agent-bridge`.
3. Arrancar **con el módulo**: `npm run dev:bridge` (= `tauri dev --features agent-bridge`).
   `npm run tauri dev` a secas compila **sin** el módulo: el puerto nunca se abre.
4. En el panel: **Ajustes → Control por IA → encender**, y en los ajustes de cada
   instancia que quieras probar: **Permitir control por IA**.
5. Listo cuando el log muestra `[agent_bridge] escuchando en http://127.0.0.1:8765`.
6. Correr la batería: ver **§5**.
7. Al terminar: apagar el interruptor o cerrar el panel de desarrollo.

**Configuración:** `AppData/AnvilCraftPanel/settings.json` → `modules.agent_bridge`
(`enabled`, `port`, `instances`). **Token:** `AppData/AnvilCraftPanel/modules/agent_bridge/token`
(secreto: no imprimirlo ni copiarlo a ningún documento).

> Si el build falla con `failed to read plugin permissions ... \ruta\vieja\...`,
> es el gotcha de la carpeta movida: ver `AGENTS.md` → "cargo clean".

---

## 2. Contrato de la API

Base: `http://127.0.0.1:8765` (solo localhost). **Todos** los pedidos llevan
`Authorization: Bearer <token>`.

| Método | Ruta | Instancia | Respuesta OK |
|---|---|---|---|
| `GET` | `/instances` | — (solo las **permitidas**, por nombre) | `[{id, name, loader, state, port, access}]` (`access`: `read` u `operator`) |
| `GET` | `/status` | sin `instance_id` | `{running_count, total_count}` (de las permitidas) |
| `GET` | `/status` | `?instance_id=<uuid>` | `{state, pid, uptime_sec, mem_mb, players_online, players_max}` |
| `POST` | `/start` | body `{"id":"<uuid>"}` | `{"ok":true}` |
| `POST` | `/stop` | body `{"id":"<uuid>"}` | `{"ok":true}` |
| `POST` | `/restart` | body `{"id":"<uuid>"}` | `{"ok":true}` (stop + espera el apagado real + start) |
| `POST` | `/cmd` | body `{"id":"<uuid>","command":"list"}` | `{"ok":true}` |
| `GET` | `/logs` | `?instance_id=<uuid>&lines=N` (def. 100) | `["línea", ...]` de `latest.log` |
| `GET` | `/logs/stream` | `?instance_id=<uuid>` | SSE: `data: {"line","level","timestamp","plugin"}` + keep-alive `:` cada 15 s |

**Reglas:**
- Sin token o con token incorrecto → **401**. Header `Host` que no sea
  `127.0.0.1:<puerto>` o `localhost:<puerto>` → **403**. Pedido con header
  `Origin` (viene de un navegador) → **403**.
- Instancia **no permitida** → **403** en cualquier endpoint. Un id que no existe
  también es "no permitido" → **403** (el agente no puede averiguar qué
  instancias hay fuera de su lista). **404** solo si estaba permitida y se borró.
- `/cmd`: **un comando por pedido**. Vacío o con saltos de línea → **400**.
- Los `POST` exigen `Content-Type: application/json` (sin él → **415**) y el
  `id` **en el body** (sin él → **422**). No aceptan `?instance_id=`.
- Los `GET` usan query string.
- Errores: `{"error":"...", "code":"..."}`. `code` (cuando aplica) es estable
  para que el agente sepa qué pasó: `not_allowed` (instancia sin permiso),
  `read_only` (la instancia está en Lectura), `forbidden_command` (comando
  prohibido para IA), `approval_required` (necesita aprobación del dueño),
  `invalid_command`.
- **Niveles por instancia** (`docs/AGENT_MCP.md` §5): **Lectura** = `/status`,
  `/logs`, `/logs/stream`; **Operador** = además `/start`, `/stop`,
  `/restart` y `/cmd`. En Lectura, los de Operador → 403 `read_only`.
- **Política de comandos** (`/cmd`; mecanismo en `games/commands.rs`, la lista
  la da **el juego de la instancia**, la de Minecraft en
  `games/minecraft/commands.rs`; un juego sin lista propia no ejecuta nada
  solo: todo `approval_required`): solo la
  lista **segura** (`list`, `tps`, `say`, `save-all`, `whitelist list`…) se
  ejecuta. Los **prohibidos** (`op`, `deop`, `execute`, `reload`, `stop`,
  permisos, `sudo`…, también disfrazados como `/OP` o `minecraft:op`) → 403
  `forbidden_command`, **siempre**. Todo lo demás → 403 `approval_required`
  (hasta que exista la aprobación en el panel, queda rechazado: cerrado por
  defecto).
- **Modo estricto** por instancia (`strict`, apagado por defecto): **todo**
  comando, incluidos los seguros, → 403 `approval_required`. Los prohibidos
  siguen siendo `forbidden_command`. Verificado en vivo (2026-11-18).
- **409 Conflict** = la acción no tiene sentido en el estado actual: `start`
  con el server ya corriendo, `stop`/`cmd` con el server apagado, `start`
  mientras instala.
- `/restart` espera hasta **90 s** a que el server termine de apagarse; si no,
  responde **504** y **no** arranca.
- `start`, `stop` y `restart` son **asíncronos**: `ok` significa "orden
  enviada", no "ya está corriendo/parado". El agente **debe** hacer poll a
  `/status` hasta `Running` o `Stopped`.
- `players_online/max` salen de la última línea `There are X of [a max of] Y
  players online` de `latest.log`: hace falta mandar `list` antes. Solo inglés.
- Estados posibles: `Installing`, `Stopped`, `Starting`, `Running`, `Stopping`, `Error`.
- Ejemplo (PowerShell): `curl.exe -H "Authorization: Bearer $env:ANVIL_TOKEN" http://127.0.0.1:8765/instances`
  — el token se carga en la variable sin mostrarlo, nunca escrito en el comando.

---

## 2b. Seguridad

**De qué protege:**

| Amenaza | Control | Prueba |
|---|---|---|
| El bridge abierto sin que lo sepas | No se compila en builds normales (feature `agent-bridge`); en dev, apagado por defecto | C26, M1 |
| Otra máquina de la red | Escucha solo en `127.0.0.1` | — (por diseño) |
| Un programa local sin el token | Token de 256 bits obligatorio, comparación en tiempo constante | C19, C20 |
| Una página web (DNS rebinding / pedidos desde el navegador) | Validación de `Host` + rechazo de `Origin` | C21, C22 |
| El agente viendo o tocando instancias que no autorizaste | Lista de permitidas del módulo; 403 en los 7 endpoints; invisibles en `/instances` y `/status` | C23, C24 |
| Un ZIP importado que trae el permiso | El permiso vive en la config del módulo, no en `instance.json` | por diseño |
| Token filtrado | "Regenerar token": el viejo deja de servir y **se cortan las conexiones abiertas** | M3 |
| Permiso quitado con un stream abierto | Quitar el permiso **corta las conexiones abiertas** | M4 |
| Comandos escondidos en un pedido | Un comando por pedido (sin saltos de línea) | C25 |
| Token vacío por un error interno | Fail-closed: sin token cargado no se atiende a nadie (503) | test de código |

**Riesgos que quedan (conocidos y aceptados):**
- **Programas de tu mismo usuario de Windows** pueden leer el archivo del token.
  Igual podrían hacer cualquier cosa como tú (borrar instancias, etc.), así que
  el token no puede protegerte de eso. Protege de páginas web y de otros
  usuarios de la PC.
- **Puerto ocupado por otro programa:** si el bridge está apagado y otro
  programa escucha en 8765, un agente que intente conectarse le mandaría el
  token. Mitigación: encender el bridge antes de usar el agente; si sospechas,
  regenerar el token. Con TLS o un puerto aleatorio se cerraría, pero no vale
  la pena para uso local por ahora.
- **Datos de las instancias permitidas:** el agente lee sus logs completos
  (nombres de jugadores, IPs si el server las registra). Es lo que se autoriza
  al permitir la instancia.
- **La propia UI** puede pedir el token (para el botón Copiar). Un XSS en el
  panel podría leerlo; lo limita el CSP de Tauri.

---

## 3. Matriz de pruebas

Un caso = un ID estable. El script de §5 usa los mismos IDs. Cuando se repite
una prueba, **se actualiza la fila** y se agrega la corrida a la bitácora (§6).

| ID | Caso | Esperado | Último resultado | Fecha |
|---|---|---|---|---|
| C01 | `GET /instances` | 200, lista con la instancia | ✅ | 2026-11-22 |
| C02 | `GET /status` global | 200, `{running_count,total_count}` | ✅ | 2026-11-22 |
| C03 | `GET /status?instance_id` válido | 200 con `state` | ✅ | 2026-11-22 |
| C04 | `GET /status` id inexistente | **403** (no revela si existe) | ✅ 403 | 2026-11-22 |
| C05 | `POST` sin `Content-Type` | 415 | ✅ | 2026-11-22 |
| C06 | `POST` sin `id` | 422 | ✅ | 2026-11-22 |
| C07 | `POST /start` id inexistente | **403** | ✅ 403 | 2026-11-22 |
| C08 | `POST /cmd` con server apagado | **409** | ✅ 409 | 2026-11-22 |
| C09 | `POST /stop` con server apagado | **409** | ✅ 409 | 2026-11-22 |
| C10 | `POST /start` → `Running` | Running en < 120 s | ✅ ~11 s | 2026-11-22 |
| C11 | SSE recibe líneas **mientras** el server arranca/corre | ≥ 1 evento `data:` en los primeros 40 s | ✅ 51 eventos en 40 s | 2026-11-22 |
| C12 | `cmd list` → `players_max` > 0 | `players_max` = valor real | ✅ 20 | 2026-11-22 |
| C13 | `GET /logs` contiene la respuesta de `list` | línea `There are ...` | ✅ | 2026-11-22 |
| C14 | ⚠️ `POST /start` con el server **ya corriendo** | **409**, mismo PID, 1 solo `java` | ✅ 409, mismo PID, 1 `java` | 2026-11-22 |
| C15 | ⚠️ `POST /restart` con server corriendo | vuelve a `Running`, PID nuevo, 1 solo `java` | ✅ Running con PID nuevo, 1 `java` | 2026-11-22 |
| C16 | `POST /stop` → `Stopped` | Stopped en < 60 s | ✅ ~2 s | 2026-11-22 |
| C17 | Tras `stop` no queda `java` | 0 procesos `java` | ✅ | 2026-11-22 |
| C18 | Keep-alive del SSE sin server | `:` a los ~15 s | ✅ | 2026-11-22 |
| C19 | Sin token | 401 | ✅ | 2026-11-22 |
| C20 | Token incorrecto | 401 | ✅ | 2026-11-22 |
| C21 | `Host` ajeno (DNS rebinding) | 403 | ✅ | 2026-11-22 |
| C22 | Header `Origin` (navegador) | 403 | ✅ | 2026-11-22 |
| C23 | Instancia real **no permitida** en los 7 endpoints | 403 en todos | ✅ | 2026-11-22 |
| C24 | `/instances` no muestra las no permitidas | ausente | ✅ | 2026-11-22 |
| C25 | `/cmd` con salto de línea | 400 | ✅ | 2026-11-22 |
| C26 | Build **sin** la feature, con `enabled: true` en settings | puerto 8765 cerrado | ✅ (verificado a mano) | 2026-11-17 |
| C27 | 10 comandos prohibidos, incl. disfrazados (`/OP`, `minecraft:op`, `execute run op`, `essentials:sudo`…) | 403 `forbidden_command` | ✅ | 2026-11-22 |
| C28 | Comandos fuera de la lista segura (`kick`, `whitelist add`, `gamemode`, plugin desconocido) | 403 `approval_required`, no se ejecutan | ✅ | 2026-11-22 |
| C29 | Instancia en **Lectura** | ve estado; `start`/`stop`/`restart`/`cmd` → 403 `read_only` | ✅ | 2026-11-18 |

**Pruebas manuales de la interfaz** (no las puede hacer el script; las hace Luis
con `npm run dev:bridge` y alguien mirando el puerto o un stream abierto):

| ID | Caso | Esperado | Resultado | Fecha |
|---|---|---|---|---|
| M1 | Apagar el interruptor global | Puerto 8765 se cierra; un stream abierto se corta | ✅ stream cortado al instante, puerto cerrado (conexión rechazada) | 2026-11-17 |
| M2 | Encender el interruptor global | Puerto se abre sin reiniciar el panel; estado "Escuchando en 127.0.0.1:8765" | ✅ reabierto sin reiniciar, mismo token, Corp IA sigue permitida | 2026-11-17 |
| M3 | "Regenerar token" con un stream abierto | El stream se corta; el token viejo da 401; "Copiar token" entrega el nuevo | ✅ stream cortado, viejo 401, nuevo 200, portapapeles = token nuevo (comparado por huella) | 2026-11-17 |
| M4 | Quitar "Permitir control por IA" a una instancia con stream abierto | El stream se corta; esa instancia da 403 | ✅ stream cortado al instante, 403, puerto y token intactos | 2026-11-17 |
| M5 | Build normal (`npm run tauri dev`) | No aparece "Control por IA" en Ajustes ni en la instancia | ✅ no aparece (Luis), puerto cerrado | 2026-11-17 |
| M6 | Reiniciar el panel con el interruptor encendido | Arranca escuchando solo; con apagado, no | ✅ encendido: escucha a los 8 s; apagado: puerto cerrado | 2026-11-17 |

⚠️ = **prueba peligrosa**: si B1/B2 volvieran, deja un server huérfano. El
script solo la corre con `--peligrosas`. Con la etapa 1 pasan; correrlas
siempre después de tocar `runtime/`.

---

## 4. Bugs

> B1, B2, B3 y B5 están **resueltos** (etapa 1, 2026-11-17). Se conserva la
> descripción porque explica las reglas del runtime. B6 apareció y se corrigió
> durante la etapa 1.

### B1 ✅ `start` sobre un server ya corriendo dejaba un huérfano

- **Síntoma:** responde `ok`, lanza un 2º `java` sobre el mismo mundo. Minecraft
  lo frena (`DirectoryLock`: *"otro proceso tiene bloqueada una parte del
  archivo"*), así que **el mundo no se corrompe**, pero el panel pierde el
  control del 1º: sigue corriendo (con jugadores) mientras el panel dice
  `Stopped` y no lo puede parar. Hubo que pararlo con `/stop` desde el juego.
- **Causa:** `commands/server.rs::start_instance` solo rechaza `Installing`; no
  mira si el id ya está en `ChildProcessMap`. El `insert` reemplaza el `Child`
  viejo. Además el lector de stdout, al salir, hace `map.remove(&id)` +
  `Stopped` **sin verificar que sea su propio proceso**, así que un lector viejo
  puede borrar la entrada de uno nuevo.
- **Alcance:** es el command de Tauri que **también usa la UI**, no solo el bridge.
- **Fix propuesto:**
  1. En `start_instance`, antes del `spawn`: si el id está en el map y
     `child.try_wait()` da `Ok(None)` → `Err("Instance is already running")`.
     Si ya terminó, quitarlo y seguir.
  2. En el lector de stdout: solo hacer `remove` + `Stopped` si el PID del map
     es el suyo (guardar `child.id()` al hacer spawn).
  3. En el bridge: mapear "already running" a **409 Conflict**.

### B5 ✅ El SSE no entregaba en vivo: todo llegaba al detener el server

- **Síntoma:** con el server corriendo, `/logs/stream` no manda **nada** (ni
  eventos ni el keep-alive de 15 s). Cuando el server se detiene, llegan de golpe
  todos los eventos acumulados. Sin server, el keep-alive sí funciona (C18).
- **Evidencia (2026-11-17):** corrida 3 (40 s con el server corriendo → archivo
  de 0 bytes); en las corridas 1-2 y en la 1ª del script, el archivo del SSE se
  escribió justo al momento del `stop`.
- **Causa probable:** `commands/server.rs::start_instance` lee stdout/stderr con
  E/S **bloqueante** (`std::io::BufReader::lines()`) dentro de
  `tauri::async_runtime::spawn` (una tarea async de tokio). Eso deja bloqueado
  un hilo de tokio mientras viva el server. Cada `broadcaster.send` despierta la
  tarea del SSE y la deja en la cola de **ese mismo hilo** (slot LIFO de tokio,
  que otros hilos no pueden robar), así que no corre hasta que el proceso
  termina y el lector suelta el hilo. La UI no lo sufre porque recibe los logs
  por `app.emit`, que es síncrono.
- **Fix propuesto:** mover los dos lectores a `tauri::async_runtime::spawn_blocking`
  (o `std::thread::spawn`), o pasar a `tokio::process` con lectura async. Validar
  con C11.
- **Lección:** la "✅ SSE" del 2026-08-12 y de la corrida 2 eran **falsos
  positivos**: se contaron los eventos *después* del `stop`. Un stream se prueba
  midiendo **cuándo** llega cada evento, no cuántos llegan.

### B2 ✅ `restart` caía en B1 si el apagado tardaba

- **Causa:** `bridge.rs::post_restart` = `stop` + `sleep(3)` + `start`, y
  `stop_instance` solo escribe `stop` en stdin, no espera. Si el apagado tarda
  > 3 s (mundo grande, plugins), el `start` encuentra el proceso viejo vivo.
- **Fix propuesto:** después del `stop`, esperar a que el id salga del
  `ChildProcessMap` (poll cada 500 ms, timeout 90 s). Si no sale → **504** y
  **no** hacer `start`. Con B1 corregido, aunque falle la espera no habrá huérfano.

### B3 ✅ `stop` y `cmd` con el server apagado respondían `ok`

- **Causa:** `stop_instance` y `send_command` devuelven `Ok(())` si el id no está
  en el map.
- **Fix propuesto:** `Err("Instance is not running")` → el bridge responde **409**.
  Revisar que la UI no dependa de ese `Ok` silencioso.

### B6 ✅ Bloqueo total del panel al arrancar Purpur (introducido y corregido en la etapa 1)

- **Síntoma:** a los pocos segundos de arrancar, la API dejó de aceptar
  conexiones y la UI dejó de responder a commands; el server seguía corriendo.
- **Causa (medida con trazas del lock):** (1) el lector nuevo usaba
  `lines().map_while(Result::ok)`, que **corta la lectura** en la primera línea
  que no es UTF-8 válido (Purpur imprime alguna en la codificación de Windows);
  (2) al "terminar", `on_process_exit` hacía `child.wait()` **con el lock de
  procesos tomado**, esperando a un server vivo. Nadie más podía tomar el lock.
- **Fix:** lectura por bytes con reemplazo (`for_each_line`, con test de bytes
  inválidos) y `on_process_exit` que **nunca espera con el lock tomado** (revisa
  con `try_wait`, suelta el lock y duerme). Regla escrita en `runtime::lock()`.

### B7 ✅ El puerto quedaba tomado por los servers: el bridge no volvía a abrir

- **Síntoma (2026-11-26):** con un server corriendo, al cambiar un permiso
  en Ajustes el bridge se reinicia (`reset_connections`). Volver a abrirlo
  fallaba ("Activado, pero no se pudo abrir el puerto"), y los pedidos a
  8766 se **colgaban** sin respuesta: el puerto seguía en `Listen` a nombre
  del panel, pero nadie lo atendía.
- **Causa (reproducida con test):** `tokio::net::TcpListener::bind` (mio
  1.1.1) crea el socket en Windows con `socket()` a secas, que es
  **heredable**. Todo proceso que el panel arranca después (Java, TShock,
  `playitd`) se lleva una copia del socket. Al apagar el bridge, el panel
  cierra la suya, pero el hijo mantiene el puerto abierto sin atenderlo.
- **Fix:** `bind_local` abre el puerto con `std::net::TcpListener` (que usa
  `WSA_FLAG_NO_HANDLE_INHERIT`) y lo pasa a tokio. Test
  `el_puerto_se_libera_aunque_haya_hijos`: abre, arranca un hijo, cierra y
  vuelve a abrir. **Mutación:** con el `bind` de tokio el test falla con
  `AddrInUse` (10048), igual que en el panel.
- **AnvilCraft tiene el mismo código** (no se toca desde el fork).

### B8 ✅ La consola se congelaba y el panel nunca decía "listo"

- **Síntoma (2026-11-29):** server oficial de Terraria nuevo. La consola se
  quedó en "30.8% - Adding mushroom patches" y el estado en "Iniciando...",
  pero el server sí había terminado: escuchaba en 7777, el mundo existía y
  `instance.json` decía `Running`.
- **Causa (medida):** al generar un mundo el server escribe ~30 000 líneas en
  ~27 s (medido fuera del panel: 30 148 líneas, 1,09 MB). El lector mandaba
  **un evento de Tauri por línea**. En Windows cada evento es un
  `PostMessage` al hilo de la ventana (`tao` `EventLoopProxy::send_event`), y
  la cola de un hilo admite como mucho 10 000 mensajes: cuando el webview se
  atrasó, `PostMessage` falló y el evento **se descartó sin aviso** (el error
  se ignora). Se perdieron las últimas líneas y el aviso de cambio de estado.
  El runtime sí detectó "listo"; lo que no llegó fue la pantalla.
- **Fix:** el lector manda las líneas por un canal a un hilo que las junta
  (`batch_lines`) y emite `server-logs` con un paquete como mucho cada
  100 ms (o cada 500 líneas). Una avalancha de 30 000 líneas pasa a ~60
  eventos, y una línea suelta sale igual a los 100 ms. El stream del bridge
  (`InstanceEvent::Log`) sigue línea por línea: es un canal de tokio, no
  pasa por la cola de Windows.
- **Tests:** `una_avalancha_de_lineas_llega_en_pocos_paquetes` (30 000
  líneas, en orden, 60 paquetes), `una_linea_suelta_llega_a_tiempo` (canal
  abierto, sale por la ventana) y `al_cerrar_se_manda_lo_pendiente`.
  **Mutaciones 3/3:** sin tope de tamaño, sin ventana de tiempo y sin mandar
  lo pendiente al cerrar, cada una tumba su test.
- **AnvilCraft tiene el mismo código** (no se toca desde el fork).

### B4 🟡 `start` dice `ok` aunque `java` muera al segundo

- Es asíncrono por diseño. **No se arregla, se documenta** (§2): el agente hace
  poll a `/status`. Opcional: esperar ~2 s y, si el proceso ya murió, devolver error.

---

## 5. Cómo correr las pruebas

```bash
# Desde la raíz del repo, con `npm run dev:bridge` abierto y configurado (§1)
bash scripts/probar-bridge.sh "Corp IA"                 # casos seguros
bash scripts/probar-bridge.sh "Corp IA" --peligrosas    # + C14/C15 (arrancan/reinician el server)
```

- Acepta el **nombre** o el **UUID** de la instancia.
- **Precondiciones** (el script las verifica y aborta si no se cumplen): token
  presente, bridge respondiendo, la instancia **permitida**, en `Stopped` y
  **ningún `java` corriendo**. Para C23/C24 hace falta otra instancia **no**
  permitida (si no hay, se saltan).
- El token se lee del archivo y va en cada pedido; **nunca** se imprime ni va al reporte.
- Imprime una línea `PASS`/`FAIL` por caso y guarda el reporte en
  `scratch/pruebas-bridge/<fecha-hora>.md` (no versionado). Con ese reporte se
  actualiza la matriz (§3) y se agrega la entrada a la bitácora (§6).
- El SSE se captura con `curl -m 40` en segundo plano y se **espera** a que
  termine solo: el `curl` de Windows no escribe nada hasta salir y matarlo con
  `kill` pierde todo. Ver corrida 3 en §6.

---

## 6. Bitácora de pruebas

> Solo se agrega al final. Cada entrada: fecha, quién, setup, qué se probó,
> resultado y qué se aprendió.

### 2026-08-12 — Primera prueba (Mavis, desde `corp-ia`)

- **Setup:** `cargo tauri dev`, instancia Corp IA (Purpur 26.2).
- **OK:** `/instances`, `/status` (global y por id), `/logs`, `POST /start`
  (Starting → Running en ~15 s), `/cmd` con `/list`, `/plugins`, `/save-all`,
  cabeceras del SSE.
- **Encontrado:** el spec decía `?instance_id=` en los POST y la implementación
  usa body JSON (415/422). Se corrigió la doc. `players_max` salía 0 → se
  ajustó la regex para el formato `of a max of`.
- **No probado:** `stop`, `restart`, eventos reales del SSE (el test duró 3 s).
- **Lección:** se dio por "exitoso" probando solo el camino feliz.

### 2026-10-27 — Commit local

- Commit `10918b2` en `feat/agent-bridge`. Sin pruebas nuevas.

### 2026-11-17 — Corrida 1: casos de error (Claude Code, con Luis)

- **Setup:** `npm run tauri dev` sobre `be20ea3`, panel instalado cerrado, Corp IA.
- **OK:** C01-C07, C10, C16 (aparente), errores de contrato.
- **FALLA:** C14 (B1): el 2º `start` dejó huérfano el 1º server — Luis estaba
  conectado y lo paró con `/stop` desde el juego. Como consecuencia, C15
  (`restart`) terminó en `Stopped` y el `stop` reportó `Stopped` con el server
  vivo. C08/C09 (B3).
- **Falso negativo:** SSE con 0 eventos y `players_max` 0. Causas: el curl del
  SSE se mató con `kill` y no vació el buffer; el 2º `java` reescribió
  `latest.log` y se perdió la línea de `list`.
- **Lección:** un caso que falla contamina a los que vienen después. Las
  pruebas peligrosas van **al final** y por separado.

### 2026-11-17 — Corrida 2: camino limpio (Claude Code)

- **Setup:** igual, un solo `start`, sin `restart`.
- **OK:** C10 (~15 s), C11 (145 eventos SSE), C12 (`players_max` 20), C13,
  C16 (Stopping → Stopped en ~2 s), C17 (0 `java`), C18 (keep-alive).
- **Conclusión (corregida en la corrida 3):** C11 fue un **falso positivo**: los
  145 eventos se contaron después del `stop`.

### 2026-11-17 — Corrida 3: primera con `scripts/probar-bridge.sh` (Claude Code)

- **Setup:** igual, solo casos seguros. 3 ejecuciones del script mientras se
  ajustaba la captura del SSE (el `curl` de Windows no vacía el buffer hasta
  terminar ni se deja matar limpio desde bash → ahora usa `-m 40` y se espera).
- **Resultado:** 13 PASS / 3 FAIL / 2 SKIP. FAIL: C08, C09 (B3) y **C11 (B5,
  nuevo)**. C10 ~14 s, C12 `players_max` 20, C16 Stopped en 2 s, C17 0 `java`.
- **Hallazgo:** B5. Con el server corriendo el SSE no manda nada en 40 s, ni
  keep-alive; sin server sí. Los eventos llegan juntos al `stop`.
- **Reportes:** `scratch/pruebas-bridge/2026-11-17_2140*.md` … `_214341.md`.

### 2026-11-17 — Etapa 1: runtime de instancias + corrida 4 (Claude Code)

- **Cambio:** `src-tauri/src/runtime/` (`InstanceRuntime`) pasa a ser la única
  puerta a los procesos. `commands/server.rs` queda como capa delgada para la
  UI; el bridge, `instance.rs` y `lib.rs` usan el runtime. Se eliminaron
  `ChildProcessMap`, `LogBroadcaster` y `SpawnTimeMap`. `kill` compara rutas por
  componentes (ya no mata `survival-2` al matar `survival`).
- **Primer intento:** el panel se **colgó por completo** a los segundos de
  arrancar (B6). Se encontró con trazas temporales del lock (el hilo que tomó el
  lock en `on_process_exit` nunca lo soltó) y se corrigió.
- **De paso:** `stop` sobre una instancia que quedó en `Starting` por un cierre
  brusco devuelve 409 y la deja en `Stopped` (verificado).
- **Resultado final:** **18/18 PASS** con `--peligrosas`. C10 ~12 s, C11 106
  eventos en vivo, C14 409 con el mismo PID, C15 PID nuevo con un solo `java`,
  C16 Stopped en 2 s, C17 0 `java`.
- **Tests de Rust:** 5 nuevos del runtime (detección de listo/apagado, bytes no
  UTF-8, kill por ruta, mensajes). Sigue fallando
  `parser::tests::test_parse_timestamp_plugin_pattern`, que **ya fallaba antes**.
- **Reporte:** `scratch/pruebas-bridge/2026-11-17_223155.md`.
- **Lección:** nunca esperar (ni hacer E/S lenta) con un lock tomado: un solo
  hilo trabado congela toda la app. Y `map_while(Result::ok)` corta en silencio
  al primer error.

### 2026-11-17 — Etapa 2: módulo opcional + seguridad + corrida 5 (Claude Code)

- **Cambio:** el bridge sale del núcleo a `src-tauri/src/modules/agent_bridge/`
  (+ UI en `src/lib/modules/agent-bridge/`). Nuevo `settings.rs` en el núcleo:
  cada módulo guarda su sección en `settings.json`. Feature de Cargo
  `agent-bridge` (`npm run dev:bridge`). Interruptor global en Ajustes y
  permiso por instancia, **ambos apagados por defecto**. Puerto fijo 8765, con
  el campo `port` ya preparado para hacerlo configurable.
- **Barrera (etapa 3):** test que falla si un módulo usa algo del núcleo fuera de
  `runtime`/`settings`. Verificado que muerde: con un import prohibido a
  propósito, falla y señala archivo y línea.
- **Revisión de seguridad propia** antes de probar, a pedido de Luis. Se
  cerraron: S1 streams que seguían tras regenerar el token, S2 streams que
  seguían tras quitar un permiso, S3 token vacío aceptado, S4 pedidos de
  navegador, S5 varios comandos en un pedido, S6 apagar sin esperar el cierre
  del puerto. Ver §2b.
- **Resultado:** **25/25 PASS** con `--peligrosas` (C01-C25). C26 verificado a mano:
  build sin la feature y `enabled: true` → puerto cerrado. El token no aparece
  en ningún reporte. Tests de Rust: 21 PASS + el del parser que ya fallaba.
- **Reporte:** `scratch/pruebas-bridge/2026-11-17_225952.md`.
- **Pendiente:** pruebas manuales M1-M6.

### 2026-11-17 — Pruebas manuales M1-M6 (Luis + Claude Code)

- **Método:** Luis hacía cada clic en el panel (`npm run dev:bridge`) y un
  "espía" abría un stream de log como la IA y medía cuándo se cortaba, qué
  código recibía cada token y si el puerto estaba abierto. El token nunca se
  imprimió: solo una huella (8 caracteres de su SHA-256) para comparar.
- **M4** quitar permiso → stream cortado al instante, 403. **M3** regenerar →
  stream cortado, token viejo 401, nuevo 200, "Copiar token" entregó el nuevo.
  **M1** apagar → stream cortado y puerto cerrado. **M2** encender → reabre sin
  reiniciar. **M6** reiniciar encendido → escucha solo (8 s); apagado → no.
  **M5** build normal → la UI del módulo no aparece y el puerto no se abre.
- **Resultado:** 6/6 ✅. Estado final: interruptor **apagado**, Corp IA
  permitida (sin efecto mientras esté apagado).

### 2026-11-18 — Paso 1 del diseño MCP: política de comandos y niveles (Claude Code)

- **Cambio:** `policy.rs` (lista segura / prohibida / el resto necesita
  aprobación, con normalización contra disfraces), niveles **Lectura** y
  **Operador** por instancia (`InstancePermission`, con `read_chat` preparado
  para el paso 2), errores con `code`, `/instances` devuelve `access`. En la UI,
  el interruptor por instancia pasa a selector Sin acceso / Lectura / Operador.
- **Migración:** la config vieja (`"id": "control"`) se lee como **Operador**;
  probado en vivo con la `settings.json` real de Luis. Una config con un nivel
  desconocido no se acepta y el módulo arranca con valores por defecto (todo
  apagado): cerrado por defecto.
- **Resultado:** **26 PASS / 0 FAIL / 2 SKIP** con `--peligrosas` (nuevos C27,
  C28, C29). C23/C24 (instancia sin permiso) se saltaron porque ambas
  instancias tenían permiso; verificados a mano con una instancia temporal sin
  permiso: 403 en los 7 endpoints e invisible en `/instances`.
- **Tests de Rust:** 39 PASS (5 de política, 3 de migración de config) + el del
  parser que ya fallaba.
- **Reporte:** `scratch/pruebas-bridge/2026-11-18_205347.md`.
- **Modo estricto (D5)** agregado después: `strict` en `InstancePermission`;
  probado con tests y en vivo (`list`/`say` → `approval_required`, `op` →
  `forbidden_command`). Su interruptor en la UI llega con el paso 3.

### 2026-11-22 — Multi-juego etapa 1.1: el runtime pregunta al juego (Claude Code)

- **Cambio (en AnvilFork):** el runtime ya no sabe de Minecraft. Arranque,
  "listo", "apagándose", comando de apagado, codificación de stdin y qué
  procesos matar salen del contrato `GameStrategy` (`docs/MULTI_JUEGO.md`
  §7). Para Minecraft no cambia nada.
- **Resultado:** **27 PASS / 0 FAIL / 1 SKIP** con `--peligrosas`, contra
  Vanilla 26.3 (instancia A1, Operador; otra instancia sin permiso para
  C23/C24). C29 se saltó: no hay instancia en Lectura. C14/C15 sin
  huérfanos (1 solo `java`); C17 sin `java` al final.
- **Reporte:** `scratch/pruebas-bridge/2026-11-22_111255.md`.

### 2026-11-22 — Multi-juego etapa 1.2: la política de comandos la da el juego (Claude Code)

- **Cambio:** `policy.rs` se partió: el mecanismo (validar, normalizar,
  decidir) pasó a `games/commands.rs`; las listas de Minecraft, sin
  cambios, a `games/minecraft/commands.rs`. `/cmd` busca la instancia y usa
  `runtime::command_policy(&instancia)`. Un juego sin lista = cerrado.
- **Resultado:** **27 PASS / 0 FAIL / 1 SKIP** con `--peligrosas`, contra
  Vanilla 26.3 (A1). C27/C28 confirman que llega la lista de Minecraft (si
  llegara la cerrada, `list` en C12/C13 y los prohibidos de C27 darían
  `approval_required`). C29 sin instancia en Lectura.
- **Reporte:** `scratch/pruebas-bridge/2026-11-22_112604.md`.

### 2026-11-22 — Multi-juego etapa 2: ajustes separados (Claude Code)

- **Cambio:** `InstanceSettings` = `port` común + ajustes de Minecraft
  aparte; mismo `instance.json`. El bridge solo usa `port` (sin cambios).
- **Resultado:** **27 PASS / 0 FAIL / 1 SKIP** con `--peligrosas` contra A1,
  leyendo los `instance.json` escritos por la versión anterior (arranca con
  su jar, RAM y Java).
- **Reporte:** `scratch/pruebas-bridge/2026-11-22_115213.md`.

### 2026-11-22 — Multi-juego etapa 4.4: jugadores e IPs en Terraria (Claude Code)

- **Cambio:** el contrato cuenta jugadores con el log entero de la ejecución
  (`GameStrategy::player_count`; `runtime::player_count`). Minecraft: la
  última respuesta a `list` (igual que antes). Terraria: entradas y salidas
  del log de TShock. `redact_for_agent` de Terraria tapa además las **IPs**
  de los jugadores (`IP: ...` y las líneas que empiezan con `IP:puerto`).
- **Resultado:** Minecraft (A1) **27 PASS / 0 FAIL / 1 SKIP** con
  `--peligrosas` (reporte `scratch/pruebas-bridge/2026-11-22_162603.md`).
  Terraria con el juego de Luis: `/status` dio 1/8 con él adentro y 0/8 al
  salir; stream y `/logs` sin IPs (el rechazo por contraseña mala llega como
  `[IP] was booted: ...`).

### 2026-11-22 — Multi-juego etapa 4.1: Terraria (TShock) por el bridge (Claude Code)

- **Cambio:** el bridge ya no sabe de Minecraft: el log, la cuenta de
  jugadores y el **tapado de secretos** los pide al runtime
  (`runtime::latest_log`, `parse_player_count`, `redact_for_agent`). Todo lo
  que lee una IA (`/logs` y el stream) pasa por `redact_for_agent`. El
  stream relee los ajustes de la instancia al cambiar de estado (si cambió
  la contraseña, tapa la nueva).
- **Minecraft (A1):** **27 PASS / 0 FAIL / 1 SKIP** con `--peligrosas`.
  Reporte `scratch/pruebas-bridge/2026-11-22_142559.md`.
- **Terraria (T1, TShock 6.2.1 + .NET 10.0.15):** **16/16** con el script
  nuevo `scripts/probar-bridge-terraria.py`: arranque, **Detener durante el
  arranque** (queda pendiente y se apaga solo al terminar), `save`, 11
  comandos prohibidos → `forbidden_command`, `list`/`tps` →
  `approval_required` (no hereda la lista de Minecraft), código de setup y
  contraseña tapados (`[REDACTED]`) en el stream y en `/logs`, restart con
  PID nuevo, stop sin procesos colgados.
- **Pendiente (4.4):** cantidad de jugadores en Terraria (hoy 0/0).

### 2026-11-26 — B7: puerto heredado por los servers (Claude Code, con Luis)

- **Encontrado en uso real:** Purpur corriendo + `playitd`; al habilitar una
  instancia para la IA, el bridge no volvió a abrir y 8766 colgaba pedidos.
- **Fix y test:** ver B7 (§4). Suite: 174 PASS, 1 FAIL ya conocido
  (`test_parse_timestamp_plugin_pattern`), 4 ignorados.
- **Caso real repetido (OK):** panel reiniciado con el fix, Purpur
  arrancado por el bridge (`/start`), Luis apagó y prendió el bridge 4 veces
  con el server corriendo: las 4 volvió a escuchar, `/status` y `/cmd`
  (`whitelist list`) respondieron 200 y el comando llegó al server.

### 2026-11-29 — B8: consola congelada al generar un mundo (Claude Code, con Luis)

- **Encontrado en uso real:** primer server oficial de Terraria (etapa 5.1).
- **Fix y tests:** ver B8 (§4). Suite con módulos: 189 PASS, 1 FAIL ya
  conocido (`test_parse_timestamp_plugin_pattern`), 4 ignorados.
- **Caso real (OK):** panel reiniciado con el fix; mundo nuevo del server
  oficial: la consola llegó al 100 % y a `Server started`, y el estado pasó
  solo a `Running`.

---

## 7. Decisiones de diseño (de la implementación original)

| ID | Decisión |
|---|---|
| D1 | `port` va en el nivel superior de `/instances` |
| D2 | El conteo de jugadores solo entiende logs en inglés |
| D3 | `SpawnTimeMap` nuevo en el estado de Tauri para calcular `uptime_sec` |
| D4 | ~~`restart` = `stop` + `sleep(3)` + `start`~~ → causa de B2. **Reemplazada (etapa 1):** espera el apagado real, 90 s máx., si no 504 |
| D5 | El bridge no valida de más: confía en el runtime. Desde la etapa 1 los guards viven en `runtime/` y aplican igual a UI y bridge |
| D6 | `/status` sin id = resumen global |
| Q1 | id inexistente en `/status` → 404 |
| Q3 | `/instances` incluye todas las instancias, también las que están `Installing` |
| — | Sin autenticación: es localhost y la auth es "trabajo del orquestador" |
| — | El bridge no toca la UI de Svelte |

---

## 8. Pendientes

- [x] ~~Corregir B5, B1, B2, B3~~ (etapa 1, 2026-11-17).
- [x] ~~Etapa 2: módulo opcional, interruptores, token, `Host`~~ (2026-11-17).
- [x] ~~Etapa 3: barrera de imports~~ (2026-11-17).
- [x] ~~Pruebas manuales M1-M6~~ (2026-11-17, 6/6).
- [ ] Puerto configurable en la UI (el campo `port` ya existe en la configuración).
- [x] ~~Nivel de acceso "solo lectura" por instancia~~ (2026-11-18: Lectura / Operador).
- [ ] Pasos 2-6 del diseño MCP (`docs/AGENT_MCP.md` §16).
- [ ] Etapa 4 (cuando llegue el 2º módulo): registro genérico de módulos.
- [ ] Probar `restart` con un server que tarde > 3 s en apagar (mundo grande).
- [ ] Server **oficial** de Terraria (etapa 5.1): no escribe archivo de log,
      así que `/logs` vuelve vacío y la cuenta de jugadores da 0/0. El stream
      (`/logs/stream`) sí funciona. Para arreglarlo, el runtime tendría que
      guardar la consola de la ejecución.
- [ ] Decidir merge a `main` (**solo Luis**).
- [ ] En `corp-ia` (otro repo, otra sesión): apuntar `docs/anvilcraft-bridge.md`
      a este archivo y corregir `AGENTS.md` L79 ("uncommitted" → ya está en `10918b2`).
- Más mejoras generales de la app: `docs/REVISION_GENERAL.md`.

## 9. Historial de documentos

- `scratch/agent-bridge.md` — spec original de Mavis (2026-08-12). **Obsoleto**:
  su tabla de endpoints y el código de ejemplo no coinciden con lo implementado.
  Se conserva como registro de la intención de diseño.
- `corp-ia/docs/anvilcraft-bridge.md` — notas de la 1ª prueba desde el lado del
  consumidor. Su contenido está incorporado aquí (§6, 2026-08-12).
