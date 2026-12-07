# Steam: amigos e invitaciones — qué se puede integrar (investigación)

> **Estado:** investigación por curiosidad (2026-11-20). **Nada implementado.**
> Fuente: documentación pública de Valve, leída sin registrarse ni pedir claves.
> Cómo se marca cada dato: **[OF]** = confirmado en una página oficial de Valve;
> **[3ro]** = wiki o librería de terceros; **[NV]** = no verificado (foros,
> memoria, o una página oficial que devolvió 403).

## 1. La respuesta corta

| Pregunta | Respuesta |
|---|---|
| ¿Hay API de Steam para **agregar amigos**? | **No.** La Web API solo **lee** (lista de amigos, perfiles, baneos) [OF]. Agregar amigos solo se hace desde el cliente de Steam o la web, con un clic del propio usuario |
| ¿Puede el panel **invitar** amigos a un server? | **No, de forma realista.** Eso es del SDK de Steam (`ISteamFriends`) y exige que la app sea un juego publicado en Steam con su propio AppID (USD 100 y alta en Steamworks) [OF]. Usar el AppID de Terraria no corresponde |
| ¿Sirve para Minecraft? | **No**: Minecraft no se vende en Steam [NV]. Ahí la identidad es la cuenta Microsoft |
| ¿Sirve para Terraria? | Terraria ya trae su propia vía: el server dedicado con `-steam -lobby friends` deja entrar a los **amigos de la cuenta de Steam que corre el server** [3ro] |

## 2. Qué se podría implementar

| Idea | Cómo | Qué necesita | Riesgo |
|---|---|---|---|
| Botón **"Ver perfil / Agregar en Steam"** | abrir `https://steamcommunity.com/profiles/<steamid64>` en el navegador; el usuario hace clic en "Agregar amigo" él mismo | nada | **Bajo.** `steam://friends/add/<id>` existe pero hay reportes de que ya no abre el diálogo [NV]; el link web es estable |
| Botón **"Copiar IP:puerto"** | copiar al portapapeles | nada | Bajo. `steam://connect/...` **no** sirve para Terraria ni Minecraft [NV] |
| Botón **"Abrir Terraria"** | `steam://run/105600` | Steam instalado | Bajo [NV]. Solo abre el juego, no lo conecta |
| **Estado de amigos** (en línea, a qué juega, a qué server) | Web API `GetFriendList` + `GetPlayerSummaries` (este trae `gameserverip`) [OF/3ro] | **la clave de API del propio usuario**, y su perfil y lista de amigos públicos | **Medio**: son datos de otras personas (ver §3) |
| **"Iniciar sesión con Steam"** | OpenID 2.0: navegador → página de Steam → regreso a `http://127.0.0.1:<puerto>/callback` [OF + 3ro] | nada, ni clave [NV] | Bajo. Solo identifica a **quien usa el panel** (el administrador) y devuelve solo su SteamID64 |
| **Lista blanca de jugadores por SteamID** (Terraria) | página de inicio de sesión servida por el panel o el server; cruzarla con TShock [NV] | que los jugadores lleguen a esa página → exponer un puerto | Medio: exposición de red, va de la mano con el túnel |

**Lo que no existe o no se debe hacer:** mandar solicitudes de amistad o
invitaciones por API, o automatizar el cliente o la web de Steam para eso.
No existe, y cae bajo spam y "manipular Steam" en las normas de conducta y en
los términos de la API [OF].

## 3. Reglas si algún día se implementa algo

| Tema | Regla |
|---|---|
| **Clave de API** | La clave es **personal e intransferible** [OF]: el panel **nunca** trae una clave propia. Cada usuario pega **la suya** y se guarda en el almacén de credenciales de Windows, nunca en texto plano ni en `settings.json`. No se imprime, igual que el token del bridge |
| **Datos de amigos** | Son datos de **terceros**: solo en memoria, nunca en disco. Se piden solo cuando el usuario abre esa pantalla [OF: "solo cuando el usuario lo solicita"]. Los términos exigen una política de privacidad que diga qué se guarda [OF] |
| **Límite de uso** | 100.000 llamadas al día por clave [OF]. `GetPlayerSummaries` acepta 100 IDs por llamada: consultar cada 60 s sobra. Muchos errores 403 bloquean la IP [OF] |
| **Contraseña de Steam** | **Nunca** se pide. Solo OpenID [OF] |
| **Imagen** | No presentar el panel como avalado por Valve [OF] |

## 4. Cómo encaja con AnvilFork

- Lo útil y barato: los botones **Copiar IP:puerto** y **Ver perfil**. Encajan
  en la consola cuando haya túnel (las instancias tendrán una dirección
  pública que compartir).
- Para Terraria, la "invitación por Steam" la da el propio server (`-steam
  -lobby friends`). El panel solo tendría que ofrecer esa opción al armar el
  comando de arranque: ver `docs/TERRARIA_SERVIDOR.md`.
- El **estado de amigos** y el **inicio de sesión con Steam** son proyectos
  aparte, con privacidad y red de por medio. No van antes del multi-juego ni
  del túnel.

## Fuentes

Oficiales de Valve:
- https://partner.steamgames.com/doc/webapi/ISteamUser
- https://partner.steamgames.com/doc/webapi_overview y `/auth`
- https://steamcommunity.com/dev y https://steamcommunity.com/dev/apiterms
- https://partner.steamgames.com/doc/api/ISteamFriends
- https://partner.steamgames.com/doc/sdk/api
- https://partner.steamgames.com/doc/features/auth
- https://partner.steamgames.com/doc/features/multiplayer/steamdatagramrelay
- https://partner.steamgames.com/doc/gettingstarted/appfee
- https://store.steampowered.com/online_conduct/
- No se pudieron leer (403): https://developer.valvesoftware.com/wiki/Steam_browser_protocol, https://developer.valvesoftware.com/wiki/Steam_Web_API

De terceros:
- https://wiki.teamfortress.com/wiki/WebAPI/GetPlayerSummaries
- https://terraria.wiki.gg/wiki/Server
- https://terraria.wiki.gg/wiki/Guide%3ASetting_up_Steam_Multiplayer
- https://www.npmjs.org/package/electron-steam-openid
- https://steamcommunity.com/discussions/forum/1/601893595903950855
