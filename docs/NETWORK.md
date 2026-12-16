# Networks de Minecraft (diseño)

> **Estado:** diseño. Todavía no hay código en el repo.
> Se armó un **dummy** de la interfaz (pantalla de ejemplo con datos en
> memoria) para decidir cómo se ve y se usa. Ese dummy **no está en el repo**:
> vive solo en la copia de trabajo de Luis (`src/lib/components/views/NetworkView.svelte`
> y un botón "Network" en la barra lateral). Este documento recoge lo decidido
> con él, para no perderlo.

## 1. Qué es una network

Varios servidores de Minecraft unidos detrás de un **proxy** (Velocity). El
jugador entra por una sola dirección y pasa de un servidor a otro sin
desconectarse.

```
Jugador ──► Proxy (Velocity, única IP pública)
              ├── Lobby ★   (primer destino)
              ├── Survival
              ├── Creativo
              └── Minijuegos
```

- El proxy se conecta **directo** a cada servidor (topología de estrella). Los
  servidores no hablan entre sí; todo pasa por el proxy.
- El lobby **no** es un paso intermedio: es el **primer destino** y el de
  respaldo (lista `try` de `velocity.toml`). Si el lobby se cae, quien está en
  Survival sigue jugando.
- Atajos (`[forced-hosts]`): entrar con `survival.mired.net` lleva directo a
  Survival, sin pasar por el lobby.

## 2. Decisiones tomadas

| # | Decisión |
|---|---|
| D1 | Una network es un **grupo**: un proxy + varias instancias. Cada servidor sigue siendo una instancia normal (consola, archivos, copias). |
| D2 | El **proxy es una instancia más** de tipo Velocity (el panel ya soporta Velocity como tipo de servidor: `games/minecraft/loaders/proxies.rs`). Así reutiliza `runtime/` sin código nuevo de procesos. |
| D3 | Los servidores de una network **no aparecen sueltos**: solo dentro de su network (un bloque por network en Mis Instancias, una "carpeta" desplegable en la barra lateral). Verlos sueltos confunde a dónde pertenecen y deja romper la network. |
| D4 | Un servidor de network **solo se cambia a través de la network** (puerto, IP, `online-mode`, secreto aparecen bloqueados con el motivo). Para soltarlo: "Sacar de la network", que le devuelve su configuración original. |
| D5 | **Versiones distintas permitidas**: el panel **avisa**, no bloquea. Un servidor con otra versión que el lobby necesita ViaVersion/ViaBackwards; uno con mods de cliente se marca "Requiere mods". |
| D6 | Solo **Minecraft 1.13+** (modern forwarding). Legacy (BungeeCord) no se ofrece. |
| D7 | En el diagrama el proxy va arriba y los servidores abajo, al mismo nivel (es la verdad técnica). El lobby se distingue con ★ y el orden de entrada con ①②. |

## 3. Reglas que el panel hace cumplir

1. Un solo proxy por network: es la única dirección que se comparte.
2. Siempre hay un lobby de entrada (el primero de la lista `try`); se puede cambiar. El lobby no se puede quitar sin elegir otro.
3. Cada servidor pertenece a una sola network.
4. Solo servidores compatibles con el proxy: Paper/Purpur (nativo), Fabric (FabricProxy-Lite), Forge/NeoForge (Proxy-Compatible-Forge). Vanilla, Terraria y versiones anteriores a 1.13 aparecen en gris con el motivo.
5. Los servidores de atrás **no se exponen**: escuchan en `127.0.0.1`, `online-mode=false` y el secreto del proxy.
6. El proxy siempre con `online-mode = true` y `player-info-forwarding-mode = "modern"`.
7. Puertos internos asignados por el panel, por bloques (300x1, 300x2…), sin choques entre networks.
8. Orden: **encender** primero los servidores y al final el proxy; **apagar** primero el proxy (corta las entradas nuevas) y luego los servidores.
9. Detener el lobby o el proxy pide confirmación ("los jugadores nuevos irán a…", "nadie podrá entrar").

## 4. Seguridad

- Con `online-mode=false`, un servidor de atrás expuesto deja entrar a
  cualquiera con cualquier nombre (incluido el admin). Por eso las reglas 5 y
  6 **no son opcionales**.
- **El secreto** (`forwarding.secret`) vive en un solo archivo, en la carpeta
  del proxy. Paper lo exige escrito en `config/paper-global.yml`, así que el
  panel lo copia a cada servidor y lo **rota en todos a la vez**.
  FabricProxy-Lite admite `FABRIC_PROXY_SECRET_FILE` (evita la copia). El
  secreto **nunca se muestra** en la interfaz ("Configurado (oculto)") ni va en
  `network.json`.
- El error más común es *"Unable to verify player details"* (secreto que no
  coincide): el panel debería detectarlo en la consola y explicarlo.
- Descargas: Velocity por la API v3 de PaperMC (`fill.papermc.io`) con SHA-256,
  igual que Paper (`loaders/papermc.rs`). Los mods puente, con hash fijo.

## 5. Cómo se guardaría en disco (propuesta)

```
%APPDATA%\AnvilCraftPanel\
├─ networks\<net-id>\
│  ├─ network.json        ← miembros, roles, lista try, forced hosts (SIN secreto)
│  └─ restore\<inst>.json ← config original de cada servidor (para "Sacar")
└─ instances\
   ├─ <net-id>-proxy\     ← el proxy (instancia tipo Velocity)
   │  └─ server\ velocity.toml, forwarding.secret, plugins\, logs\
   └─ <inst>\             ← cada servidor, instancia normal
      └─ server\ server.properties
                 config\paper-global.yml | config\FabricProxy-Lite.toml | (config de Proxy-Compatible-Forge)
```

- **`instance.json` no cambia** (sigue compatible con la 0.1.x). La pertenencia
  vive en un solo archivo: `network.json`. Una sola fuente de verdad.
- `restore\` guarda lo que el panel cambió (puerto, IP, `online-mode`, archivo
  del secreto, mod puente) para devolverlo al sacar el servidor.
- Ejemplo de `network.json`:

```json
{
  "version": 1,
  "id": "mi-red",
  "name": "Mi Red",
  "address": "play.mired.net",
  "proxy": "mi-red-proxy",
  "members": [
    { "instance": "lobby", "role": "lobby", "port": 30001 },
    { "instance": "survival", "role": "server", "port": 30002 }
  ],
  "try": ["lobby", "survival"],
  "forced_hosts": { "survival.mired.net": "survival" }
}
```

## 6. Interfaz (lo que muestra el dummy)

| Parte | Qué hace |
|---|---|
| Botón **Network** en la barra lateral | Debajo de Instancias. Abre la lista de networks. |
| **Lista** | Una tarjeta por network: proxy, dirección, "2 de 4 servidores encendidos", franja de color (verde todo encendido, amarillo a medias, rojo proxy apagado) y ⚠ con la cantidad de avisos. |
| **Diagrama** | Proxy arriba, servidores abajo. Vistas: **Estado** (colores, ViaVersion, "Requiere mods", orden de entrada), **Red** (🌐 `0.0.0.0:puerto` del proxy, 🔒 `127.0.0.1:puerto` de cada servidor), **Jugadores** (cuántos hay; las líneas con gente se animan). Al pasar el mouse: ▶ ■ ↻. Doble clic: abre el servidor. |
| **Panel lateral** | Al hacer clic en un servidor o en el proxy: Resumen, Consola, Plugins/Mods y Propiedades. |
| **Plugins/Mods** | Activar/desactivar y quitar. Los que pone la network (puentes, ViaVersion) con 🔒. Los mods que también necesita el cliente, marcados. |
| **Propiedades** | 🔒 controladas por la network (puerto, IP, `online-mode`, secreto) y ✏️ libres (MOTD, dificultad, modo de juego, PvP, lista blanca, distancia de vista, RAM). En el proxy: lista `try` ordenable y atajos por dirección. "Hacer lobby" y zona de cuidado. |
| **Pantalla del servidor** | Consola grande. Fila **"Ir a"** para saltar a otro servidor de la misma network. **Pantalla dividida** (Ctrl + clic o ⊞, hasta 4 consolas). Volver rápido: Esc, flecha, migas o botón atrás del mouse. |
| **Consola de la network** | Todas las consolas mezcladas por hora, con etiqueta de color por servidor, filtros, búsqueda (seguir a un jugador) y selector "Enviar a" para comandos. |
| **Ventanas** | Crear network, Agregar servidor (instancia existente o nueva, mostrando qué va a cambiar), Quitar servidor (sacar o Papelera), Eliminar network (soltar servidores o todo a la Papelera), Archivos (árbol de carpetas y `network.json`). |

## 7. Pendiente

- [ ] Que Luis revise el dummy completo (último bloque: plugins, configuración, crear/agregar/quitar, carpetas).
- [ ] Decidir las **fases** de implementación (propuesta: 1. modelo y `network.json` + crear/agregar/quitar; 2. configuración automática y secreto; 3. diagrama y control; 4. consola unificada y pantalla dividida).
- [ ] Verificar el nombre exacto del archivo de configuración de Proxy-Compatible-Forge y su soporte real con NeoForge.
- [ ] Cómo se ven las networks en **Mis Instancias** (bloques) y en la **barra lateral** (carpeta desplegable): decidido, sin dummy todavía.
- [ ] Ideas para la consola unificada: resaltar errores, clic en un jugador para filtrar, traducir errores conocidos, pausar el desplazamiento al subir.
- [ ] Detalle del dummy: con 5 o más servidores el diagrama se desplaza hacia los lados.

## 8. Fuentes

- Velocity, configuración: https://docs.papermc.io/velocity/configuration
- Velocity, player information forwarding: https://docs.papermc.io/velocity/player-information-forwarding
- Velocity, seguridad de los servidores: https://docs.papermc.io/velocity/security
- Velocity, FAQ (forced hosts): https://docs.papermc.io/velocity/faq
- PaperMC Downloads Service: https://docs.papermc.io/misc/downloads-service/
- FabricProxy-Lite: https://modrinth.com/mod/fabricproxy-lite
- Proxy-Compatible-Forge: https://modrinth.com/mod/proxy-compatible-forge
- EULA de Minecraft: https://www.minecraft.net/es-mx/eula
