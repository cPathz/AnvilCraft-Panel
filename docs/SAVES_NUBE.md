# Saves en la nube: que cualquiera del grupo pueda hostear

> **Estado:** análisis (2026-11-24). Nada programado. Pedido de Luis: "ligar
> los saves a Yandex, Google Drive o un servidor de archivos, para que si
> jugamos 5 amigos cualquiera pueda hostear, y si uno no está, otro siga
> desde donde nos quedamos".
>
> Marcas: **[V]** verificado (en la PC o en documentación oficial) ·
> **[NV]** no verificado, hay que probarlo · **[DED]** deducción.

## 1. La idea en simple

El mundo vive en **una carpeta en la nube**. Quien quiere hostear pulsa
**"Tomar el mundo"**: el panel baja la última versión, **pone un candado**
("lo tiene Luis desde las 20:15") y arranca el server. Al terminar,
**"Soltar"**: el panel apaga el server, sube el mundo y quita el candado. Si
otro amigo quiere hostear mientras el candado está puesto, el panel le dice
quién lo tiene y no lo deja (salvo que el candado haya vencido).

Lo que no puede pasar nunca: **dos personas jugando el mismo mundo a la vez**
y después pisándose al subir. Todo el diseño gira alrededor de eso (§4).

## 2. Qué es "el save" de cada juego

### Terraria (TShock)

Medido en la instancia InstZen [V]:

| Archivo | Qué es | ¿Se sube? |
|---|---|---|
| `server/worlds/<mundo>.wld` | **el mundo** (3 MB uno chico) | ✅ sí |
| `<mundo>.wld.bak`, `.bak2` | respaldos que deja el juego | opcional (no hace falta: la nube guarda versiones, §4) |
| `tshock/tshock.sqlite` | cuentas registradas, grupos y **permisos**, baneos, y — si están activados los personajes del lado del server (`sscconfig.json`) — **el inventario de cada jugador** | ✅ sí (sin esto, en otra PC los registrados y los permisos de Viaje se pierden) |
| `tshock/backups/` | respaldos de TShock (15 MB en InstZen) | ❌ no |
| `tshock/config.json` | configuración, **incluye la contraseña del server** | ❌ no (secreto; el panel lo regenera en cada arranque) |
| `tshock/setup-code.txt` | código para hacerse admin | ❌ **nunca** (secreto) |
| `whitelist.txt`, `motd.txt`, `rules.txt` | lista blanca y textos | ✅ sí |
| `TShock.Server.exe`, `bin/`, logs | programa y registros | ❌ no (cada PC instala lo suyo) |

**Importante [V, del juego]:** en Terraria normal **los personajes viven en
la PC de cada jugador**, no en el server. Cambiar de host no les quita nada.
Solo con personajes del lado del server (SSC de TShock) el inventario va en
`tshock.sqlite`, y entonces ese archivo es imprescindible.

### Minecraft

| Archivo | Qué es | ¿Se sube? |
|---|---|---|
| `world/` (y `world_nether/`, `world_the_end/` en Paper/Spigot) | el mundo, **incluye inventarios** (`playerdata/`) | ✅ sí |
| `whitelist.json`, `ops.json`, `banned-players.json`, `banned-ips.json` | quién entra, admins, baneos | ✅ sí |
| `server.properties` | configuración (puede llevar la clave de RCON) | ⚠️ solo lo no secreto, o que cada host use la suya |
| `plugins/` (configs y datos) | economía, permisos, protecciones | ✅ sus datos; ❌ los `.jar` (cada PC los instala igual) |
| el `.jar` del server, librerías, logs | programa | ❌ no |

**Condición:** todos los hosts deben tener **la misma versión** del juego,
del loader y de los mods/plugins. Si no, el mundo se puede dañar. El panel
guardaría un **manifiesto** (juego, versión, loader, lista de mods con su
hash) y no dejaría tomar el mundo con algo distinto [DED].

## 3. ¿Dónde guardarlo? Proveedores

| Opción | Costo | ¿Cada amigo necesita cuenta? | Compartir entre amigos | Candado (§4) | Notas |
|---|---|---|---|---|---|
| **Google Drive** | 15 GB gratis por cuenta [conocido] | sí, Google | carpeta compartida con sus correos | difícil: Drive no tiene "crear solo si no existe" [NV] | ver §3.1: el permiso que necesita la app es el problema |
| **Yandex Disk** | **5 GB gratis** (2026) [V: prensa]; desde el 3-jun-2026 la app de escritorio gratis dejó de funcionar, pero la API es otra cosa [NV] | sí, Yandex | carpeta compartida entre usuarios de Yandex [NV por API] | igual que Drive [NV] | API REST con OAuth; subir = pedir URL y hacer `PUT` en 30 min; 1 GB por archivo sin suscripción [V: docs] |
| **Dropbox / OneDrive** | 2 GB / 5 GB gratis [conocido] | sí | carpeta compartida | igual | no investigado a fondo |
| **Servidor propio con WebDAV / Nextcloud** | lo que cueste el server | **no**: el dueño crea un usuario por amigo | una carpeta de grupo | **sí, de verdad**: WebDAV tiene `LOCK` y subidas condicionales (`If-Match` / 412) [V: RFC 4918] | el más correcto; necesita un server **accesible desde internet** (§3.2) |
| **Syncthing** (programa libre, sin nube) | gratis | no (cada PC con Syncthing) | las PCs se sincronizan entre ellas, con relés gratis que cruzan NAT [conocido] | **no tiene**: si dos escriben, deja archivos "conflict" | solo funciona si **alguna PC del grupo está prendida**; una PC siempre prendida (un server de la casa) lo arregla |
| **S3 compatible** (Backblaze B2, Cloudflare R2, MinIO) | casi gratis para MB | no (llaves de acceso) | un "bucket" del grupo | sí con escrituras condicionales en algunos [NV] | más técnico; repartir llaves a los amigos |

**rclone** (programa libre, licencia MIT [conocido]) habla con **todos** los
de la tabla (Drive, Yandex, Dropbox, OneDrive, WebDAV, S3…). El panel podría
correrlo como **proceso auxiliar** (`runtime/helpers.rs`, igual que playit) en
vez de programar cada proveedor. Trae su propio manejo de OAuth [conocido].

### 3.1 El problema de Google Drive

- El permiso recomendado, `drive.file`, **no es sensible** (no pide revisión
  de Google) [V: docs], pero **solo deja ver los archivos que ese usuario
  creó o eligió con la app**. Una carpeta que Luis comparte con un amigo
  **no aparece sola** en la app del amigo: tendría que elegirla con el
  selector de Google (Picker) [V: docs + DED]. **Probar con 2 cuentas.**
- `appDataFolder` (carpeta escondida de la app) **no se puede compartir**
  [V: docs]. No sirve para un grupo.
- El permiso amplio `drive` es **restringido**: exige verificación y
  auditoría de Google [V: docs]. Para un grupo privado se puede dejar la app
  en modo **"de prueba"** con hasta 100 usuarios de prueba, pero en ese modo
  [conocido, NV en 2026] la sesión **vence cada 7 días** y hay que volver a
  entrar.
- Conclusión: Drive **sirve**, pero con un paso extra por amigo (elegir la
  carpeta una vez) o con sesiones que vencen. Hay que probarlo.

### 3.2 Servidor propio

- **Un server de la casa** es solo de la LAN: tus amigos **no lo
  alcanzan** desde sus casas sin abrirlo a internet (túnel o puerto), y eso
  es exponerlo [DED]. Posible, pero con cuidado y su propio análisis.
- **Un server en internet** (VPS): mejor uno aparte, no uno de producción.
- Ventaja: candado de verdad, sin cuentas de terceros, sin límites raros, y
  encaja con la idea del **servicio premium propio** (`docs/TUNELES.md`
  §7.6): "túnel + saves de AnvilFork".

## 4. El candado: que nunca hosteen dos a la vez

En la carpeta del grupo habría:

```
<carpeta del grupo>/<mundo>/
  candado.json          ← quién lo tiene ahora
  actual.json           ← cuál es la última versión
  versiones/v41.zip     ← cada subida es un archivo NUEVO (nunca se pisa)
  versiones/v42.zip
  manifiesto.json       ← juego, versión, loader, mods (§2)
```

**`candado.json`:** quién (nombre del amigo y de su PC), desde cuándo,
**último latido**, versión que bajó y, de paso, **la dirección de su túnel**
("Luis hostea en `wap-enzymes.tun.ply.gg:5022`"). Así la nube también le
dice a los demás **a dónde conectarse** [DED, encaja con `TUNELES.md` §8].

**Tomar el mundo:**
1. Leer `candado.json`. Si lo tiene otro y su latido es reciente → "Lo tiene
   Juan desde las 20:15. Pídele que lo suelte". No sigue.
2. Escribir el candado propio **solo si nadie lo cambió entre medio**
   (subida condicional: WebDAV `If-Match`/`If-None-Match`; en Drive/Yandex
   se compara la versión del archivo antes y después [NV]).
3. Volver a leerlo: si el que quedó no es el propio, otro ganó → soltar y
   avisar.
4. Bajar la versión de `actual.json`, comprobar su **SHA-256** y el
   manifiesto, y recién ahí arrancar el server.

**Mientras se juega:** latido cada 1-2 minutos. Opcional: subir una copia
cada X minutos (con el server **guardando antes**: `save` en Terraria,
`save-all` en Minecraft) para no perder mucho si la PC se apaga de golpe.

**Soltar:** apagar el server (que guarde), comprimir, subir como
`versiones/v43.zip`, verificar el hash **ya subido**, actualizar
`actual.json` y **al final** borrar el candado. Si se corta internet a la
mitad, `actual.json` sigue apuntando a la v42: nada se rompe, y el panel
reintenta al volver la conexión [DED].

**Si alguien se cae sin soltar:** el candado **vence** si no hay latido en,
por ejemplo, 15 minutos. Otro puede "**forzar la toma**", con un aviso claro
de que se perderá lo que el otro no alcanzó a subir. Las versiones viejas
quedan (se guardan las últimas N), así que siempre se puede volver atrás.

**Conflicto que no se puede evitar del todo:** si Juan jugó **sin
internet** y Luis forzó la toma, hay dos mundos distintos. El panel no los
mezcla (no se puede mezclar un mundo): guarda los dos y el grupo elige
[DED].

## 5. Seguridad

| Tema | Regla |
|---|---|
| Sesiones de Google/Yandex (tokens) | archivo propio del módulo, **nunca** en `instance.json`, logs ni chat; permisos mínimos (`drive.file`, `disk.app_folder` si alcanza) |
| Cuenta compartida | **no** repartir la contraseña de una cuenta entre amigos: cada uno entra con la suya, o el dueño del server propio crea un usuario por amigo |
| Lo que ve el proveedor | el mundo y la base de TShock (nombres de cuenta, permisos). Opcional: **cifrar** el zip con una frase del grupo antes de subir; el proveedor solo ve datos ilegibles. Si se olvida la frase, se pierde el mundo |
| Lo que nunca se sube | contraseña del server, `setup-code.txt`, clave de RCON, claves de playit |
| La contraseña del server | todos los hosts la necesitan: o cada uno la escribe, o va **cifrada** con la frase del grupo [DED] |
| Lo que se baja | se trata como **no confiable** (lo pudo cambiar cualquiera del grupo): zip con extracción segura (`download::extract_safe`), nombres revisados (`security::is_plain_file_name`), ajustes limpiados como en importar (`security::sanitize_imported_terraria`) |
| Borrados | el panel nunca borra versiones viejas de golpe; guarda las últimas N |

## 6. Cómo encaja en AnvilFork

- **Módulo opcional** (reglas de `AGENTS.md`): `modules/saves_nube/`, feature
  de Cargo propia, apagado por defecto, configuración en `settings.json`,
  secretos en archivo aparte. Usa `crate::runtime` (incluye **procesos
  auxiliares** para rclone), `crate::settings` y `crate::download`.
- **Le falta al núcleo** (se agregaría con tests, como se hizo con
  `helpers`): saber cuándo un server **terminó de guardar y se apagó**
  (ya hay eventos del runtime) y pedir un `save` antes de una copia
  intermedia (ya existe `send_command`).
- **Reusa** lo de exportar/importar instancias (`commands/instance.rs`): ya
  sabe qué archivos son secretos (`security::is_secret_file`) y cómo
  limpiar lo importado.
- **Pantalla** (borrador): en la instancia, una tarjeta **"Mundo del
  grupo"**: quién lo tiene, desde cuándo, a dónde conectarse, botones
  **Tomar / Soltar**, últimas versiones. En Ajustes: proveedor, cuenta,
  grupo, frase de cifrado.
- **Con la pestaña Internet** (`TUNELES.md` §8): al tomar el mundo se
  enciende el túnel del que hostea; su dirección va al candado para que el
  resto la vea.

## 7. Recomendación y orden

1. **Decidir el proveedor** (Luis, §8). Mi recomendación para empezar:
   **Google Drive o Yandex con rclone** si nadie quiere mantener un server;
   **WebDAV propio** si se quiere el candado más sólido y la base del
   premium.
2. **Pruebas antes de programar** (nada de esto se hizo):
   - A. Dos cuentas de Google: carpeta compartida + `drive.file` + Picker.
     ¿La app del segundo la ve y escribe? ¿Cuánto dura la sesión en modo de
     prueba?
   - B. Lo mismo con Yandex Disk (carpeta compartida entre dos cuentas).
   - C. rclone verificado (SHA-256 de su release) corriendo como proceso
     auxiliar: copiar, mover, leer versión y hash del archivo remoto.
   - D. El candado: dos PCs (o dos carpetas) intentando tomar a la vez;
     debe ganar **uno solo**.
   - E. Ciclo completo con Terraria: tomar → jugar → soltar en una PC → tomar
     en otra → el mundo, los registrados y los permisos siguen igual.
3. Programar el módulo con Terraria primero (save chico y simple), después
   Minecraft.

## 8. Decisiones para Luis

- ¿Qué proveedor? (Google, Yandex, server propio, o elegir en Ajustes.)
- ¿Cifrar los mundos con una frase del grupo?
- ¿Copias intermedias mientras se juega? ¿Cada cuánto?
- ¿Cuántas versiones viejas guardar?
- ¿Cuánto tiempo sin latido para que el candado venza?

## Fuentes (leídas el 2026-11-24)

- Yandex Disk API, acceso y permisos: https://yandex.com/dev/disk-api/doc/en/concepts/quickstart
- Yandex Disk API, subir archivos: https://yandex.com/dev/disk-api/doc/en/reference/upload
- Yandex Disk 2026, plan gratis y app de escritorio: https://checkroi.ru/blog/kak-effektivno-polzovatsya-yandeks-diskom-i-chem-on-tak-xorosh · https://3dnews.ru/1142064 · https://hi-tech.mail.ru/news/147463-prilozhenie-yandeks-disk-stanet-platnym-na-pk-s-3-iyunya/
- Google Drive API, permisos (`drive.file`, restringidos): https://developers.google.com/workspace/drive/api/guides/api-specific-auth
- Google Drive `appDataFolder` (no se comparte): https://developers.google.com/workspace/drive/api/guides/appdata
- WebDAV (`LOCK`, condicionales): https://datatracker.ietf.org/doc/html/rfc4918
- Nextcloud `files_lock`: https://github.com/nextcloud/files_lock
