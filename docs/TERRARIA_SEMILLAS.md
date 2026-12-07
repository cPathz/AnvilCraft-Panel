# Semillas especiales y secretas de Terraria 1.4.5.8

> Investigación del 2026-11-22, **sin implementar nada**. Versión: Terraria
> 1.4.5.8 (la que trae TShock 6.2.1). Complementa `TERRARIA_SERVIDOR.md`
> §9a y §10.5.
>
> Marcas: **[V]** verificado en fuente oficial (wiki oficial, `changelog.txt`
> o `serverconfig.txt` del zip oficial, código de TShock) · **[E]** deducido
> de las cadenas de texto del `TerrariaServer.exe` oficial (se leyó el
> archivo, **no se ejecutó**) · **[?]** no verificado: lo dicen terceros o
> falta probarlo con un server real.

## 1. Resumen

1. **Luis tiene razón con el 37, pero hay dos familias**: **9 semillas
   especiales** (Drunk, For the Worthy, Zenith…) y **37 semillas secretas**
   (las nuevas de 1.4.5: "planetoids", "too easy"…). En total, 46. [V]
2. **Todo se puede combinar con todo.** Las 9 especiales entre sí, las 37
   secretas entre sí y las secretas con las especiales. No hay un máximo. [V]
3. **No hay combinaciones prohibidas**, salvo una regla: **Zenith siempre
   arrastra a las otras 7 especiales** (todas menos Skyblock). Lo que sí hay
   son **"pisadas"**: algunas semillas anulan o cambian lo que hace otra
   (por ejemplo, Remix anula casi toda la generación de las demás). [V]
4. **En un server**, las especiales se prenden con `seed_xxx=1` en el
   `serverconfig.txt`. El ejemplo oficial trae 8; la 9.ª,
   `seed_skyblock=1`, **existe** según el código del server aunque el
   ejemplo no la traiga. [V] para las 8, [E] para Skyblock.
5. **Las secretas no tienen clave propia** en el `serverconfig.txt`. La vía
   probable es escribirlas en `seed=` separadas por `|` (el mismo formato
   que copia el juego). **Falta probarlo en un server real.** [?]
6. **TShock 6.2.1 no agrega nada** sobre semillas: solo pasa los datos al
   Terraria de adentro y muestra la semilla en `/worldinfo`. [V]

Agregado después: §8 (combinaciones con efecto extra, p. ej. Mechdusa con
For the Worthy + Remix) y §9 (permisos del modo Viaje: TShock solo deja
usar los poderes a `trustedadmin` o superiores si no se cambian los grupos).

## 2. Las 9 semillas especiales

Se ven siempre en el menú de semillas del juego (botón con el icono de
semilla al crear mundo). [V] wiki "Special world seeds" y "World Seed".

| # | Nombre | Texto para escribir en "semilla" | Clave del server | Qué hace (una línea) |
|---|---|---|---|---|
| 1 | Drunk ("borracho") | `5162020` | `seed_drunk` | Corrupción y Carmesí juntos, generación "loca" |
| 2 | Not the Bees | `not the bees` | `seed_notthebees` | Mundo lleno de selva, colmenas y miel |
| 3 | For the Worthy | `for the worthy` | `seed_fortheworthy` | Mucho más difícil: enemigos y jefes cambiados |
| 4 | Celebration Mk 10 | `celebrationmk10`, `5162011` o `5162021` | `seed_celebration` | Fiesta del 10.º aniversario: mundo pintado, regalos |
| 5 | The Constant | `the constant`, `constant`, `eye for an eye`, `eye 4 an eye` | `seed_theconstant` | Estilo *Don't Starve*: hambre y la oscuridad hace daño |
| 6 | Remix | `dont dig up` | `seed_remix` | Mundo al revés: el infierno arriba, la superficie abajo |
| 7 | No Traps | `no traps` | `seed_notraps` | Irónico: el mundo está **lleno** de trampas |
| 8 | Zenith | `get fixed boi` | `seed_zenith` | Todas las anteriores juntas, con extras. La más difícil |
| 9 | Skyblock (nueva en 1.4.5) | `skyblock` | `seed_skyblock` [E] | Empiezas en una islita flotante casi sin nada |

Detalles [V]:

- El texto se escribe con cualquier mayúscula o espacio; el juego pasa todo a
  minúsculas y quita lo que no sea letra o número (`Not the Bees!` →
  `notthebees`).
- Drunk y Celebration también se reconocen como **número**: `005162020` o
  `-5162020` valen igual. Por una casualidad matemática (CRC32), algunos
  textos raros también dan Drunk o Celebration (`now aunt brush` = Drunk).
- **Escribiendo el texto solo se activa UNA especial a la vez**: si escribes
  otra, la anterior se apaga. Para combinar hay que usar el menú (o las
  claves del server).
- Con dificultad **Maestro + For the Worthy o Zenith**, el juego muestra la
  dificultad como **"Legendario"**. No es una opción aparte: es esa mezcla.

## 3. Las 37 semillas secretas (nuevas en 1.4.5)

Fuente: wiki "Secret world seeds" [V] (35 llegaron en 1.4.5.0 y 2 más en
1.4.5.7: *electric boogaloo* y *calm before the storm*; el `changelog.txt`
oficial de 1.4.5.7 dice "Added two new secret seeds" [V]).

Cómo funcionan en el juego normal [V]:

- Al principio están **ocultas**. Se "descubren" escribiendo su texto en el
  campo de semilla. Después aparecen en un submenú "Secret Seeds" (desde
  1.4.5.4) donde se prenden y apagan.
- El juego guarda las descubiertas en su `config.json` (del jugador, no del
  mundo).
- Mismas reglas de texto que arriba: no importan mayúsculas, espacios ni
  signos.
- Re-Logic las guardó cifradas (hash) en el código: por eso se encontraron
  por prueba y error y la wiki es la mejor fuente de la lista.

### 3.1 Pintura del mundo

| Texto | Qué hace |
|---|---|
| `invisible plane` | Todo el mundo con capa "eco" (bloques invisibles) |
| `monochrome` | Todo pintado de gris |
| `negative infinity` | Todo con pintura negativa |
| `x-ray vision` | Todo con capa luminosa (brilla) |

### 3.2 Forma del terreno

| Texto | Qué hace |
|---|---|
| `jagged rocks` | Muchos más abismos y pozos |
| `mole people` | No hay superficie: se vive bajo tierra |
| `planetoids` | El mundo son planetas pequeños y redondos, sueltos |
| `such great heights` | La superficie queda mucho más alta (en el espacio) |
| `waterpark` | Mundo inundado |

### 3.3 Biomas

| Texto | Qué hace |
|---|---|
| `arachnophobia` | Sin cuevas de arañas |
| `does that sparkle` | Superficie de Bendición (Hallow) |
| `fish mox` | Empieza sin Corrupción ni Carmesí |
| `purify this` | Todo el mundo infectado (Corrupción o Carmesí) |
| `sandy britches` | Superficie de desierto |
| `toadstool` | Superficie de hongos |
| `winter is coming` | Todo nieve y hielo |

### 3.4 Estructuras

| Texto | Qué hace |
|---|---|
| `abandoned manors` | Cabañas subterráneas más grandes |
| `beam me up` | Teletransportadores por todo el mundo |
| `more traps please` | Irónico: **sin** trampas de verdad |
| `pumpkin season` | Empieza con calabazas (estilo Halloween) |
| `rainbow road` | Bloques arcoíris y más |
| `save the rainforest` | Más Árboles Vivientes, y más grandes |
| `the care bears movie` | Más islas flotantes |
| `truck stop` | Todo cubierto de bloques de… popó |
| `we don't even test for that` | La Portal Gun puede salir en cualquier cofre |

### 3.5 Efectos permanentes

| Texto | Qué hace |
|---|---|
| `bring a towel` | Lluvia sin fin |
| `hocus pocus` | Halloween todo el año |
| `jingle all the way` | Navidad todo el año |
| `electric boogaloo` | Más rayos (1.4.5.7) |
| `calm before the storm` | Sin rayos (1.4.5.7) |

### 3.6 Punto de aparición

| Texto | Qué hace |
|---|---|
| `how did i get here` | Apareces en un lugar al azar |
| `royale with cheese` | Cada equipo (color) tiene su punto de aparición |

### 3.7 Otros

| Texto | Qué hace |
|---|---|
| `double daring dangers` | Dos Mazmorras |
| `i am error` | Mundo "error" (mezcla rara) |
| `night of the living dead` | Cementerios por todos lados; empieza con Luna de Sangre |
| `too easy` | Empieza en **Modo Difícil** (Hardmode) |
| `what a horrible night to have a curse` | Eres vampiro: el sol te daña |

Total: 4 + 5 + 7 + 9 + 5 + 2 + 5 = **37** [V].

## 4. Cómo se combinan

### 4.1 La regla general [V]

- **Especiales**: cualquier cantidad a la vez, desde el menú de semillas.
- **Secretas**: cualquier cantidad a la vez, y junto con cualquier especial.
- **No hay máximo.** Todas las secretas + todas las especiales menos
  Skyblock es lo que la comunidad llama **"True Zenith"**, el mundo más
  difícil posible. También se puede con Skyblock (la wiki tiene el mapa).
- **Única regla dura**: **Zenith no puede ir sola**. Al activarla se prenden
  las otras 7 especiales (todas menos Skyblock). Por eso, en el número de la
  semilla, un mundo Zenith vale siempre 255 (o 511 con Skyblock).

### 4.2 "Incompatibles" en realidad = se pisan

La wiki no lista ninguna combinación bloqueada. Lo que existe son
**interacciones**: una semilla anula, reduce o cambia a otra. Las más
importantes para avisarle al usuario [V, wiki "Special seed combinations" y
"Secret seed combinations", sacadas del código de 1.4.5.8]:

| Mezcla | Qué pasa |
|---|---|
| Remix + casi cualquiera | **Remix anula la mayoría** de los cambios de generación de las demás |
| The Constant + Not the Bees | Se suprimen casi todos los cambios de Not the Bees |
| Celebration + For the Worthy | Se quita la Bendición de la generación; al acabar la fiesta inicial mueren casi todos los NPC |
| Celebration + Drunk | Mundo de "Shimmer" (océano de brillo) en el lado de aparición |
| For the Worthy + Remix | Aparece Mechdusa en lugar de los 3 jefes mecánicos |
| Skyblock + Zenith | Las dos islas iniciales salen en el Inframundo |
| Skyblock + For the Worthy (sin Celebration) | Se quita la isla de Shimmer y el Solidificador: más difícil |
| `electric boogaloo` + `calm before the storm` | No se anulan: los rayos vuelven a lo normal pero son **verdes y curan** |
| `fish mox` + `purify this` | Superficie limpia, pero subterráneo infectado |
| `no traps` (especial) + `more traps please` (secreta) | Solo quedan unas pocas trampas concretas |
| `mole people` + `the care bears movie` / `sandy britches` / `does that sparkle` / `toadstool` | Cada mezcla da un resultado distinto (más islas, desierto ↔ nieve, mitad del mundo Bendición, selva ↔ hongos) |
| Vampiro + `double daring dangers` | Se puede aparecer en la superficie (con sol = peligro). La wiki sugiere sumar `night of the living dead` |
| Pinturas (`invisible plane`, `monochrome`, `negative infinity`, `x-ray vision`) | **Cambian según cuántas secretas haya activas**: con 4 o más, solo pintan algunas cosas (trampas, tesoros…) en vez de todo el mundo |

### 4.3 Con otras opciones del mundo

- **Dificultad**: no hay bloqueo [V, wiki]. Maestro + For the Worthy/Zenith =
  "Legendario". En modo **Viaje** solo entran personajes de Viaje (regla
  normal del juego, no de las semillas).
- **"Mal" (Corrupción/Carmesí)**: se elige igual; Drunk pone los dos.
  `fish mox` empieza sin ninguno y `purify this` infecta todo.
- **Tamaño**: no hay bloqueo. La wiki avisa de rarezas en mundos chicos
  (Not the Bees + Drunk puede quedar sin colmenas; Celebration + Remix
  complica pelear contra el Devorador / el Cerebro).
- **Solo al crear el mundo**: todas las semillas se aplican al generarlo. No
  se pueden agregar a un mundo que ya existe (si el `.wld` existe, el server
  lo carga e ignora las opciones de generación) [V para la generación; lo
  del server lo confirma §10.3/§10.5 de `TERRARIA_SERVIDOR.md`].
- **Logros**: no se encontró ningún bloqueo. Al revés: hay un logro, "A Rare
  Realm", por entrar a un mundo con semilla especial [V].

## 5. Cómo queda guardado: el código de semilla completo

Desde 1.4.5 la semilla que se copia en el juego trae todo junto [V, wiki
"World Seed"]:

```
[tamaño].[dificultad].[mal].[especiales].[secretas|...|identificador]
```

- **tamaño**: 1 chico, 2 mediano, 3 grande.
- **dificultad**: 1 clásico, 2 experto, 3 maestro, 4 viaje (¡ojo! **no** es
  el mismo número que `difficulty=` del server, que va de 0 a 3).
- **mal**: 1 Corrupción, 2 Carmesí.
- **especiales**: suma de números: Drunk 1, Not the Bees 2, For the Worthy 4,
  Celebration 8, The Constant 16, Remix 32, No Traps 64, Zenith 128,
  Skyblock 256. Ejemplo: Celebration + Remix = 40.
- **secretas**: su texto, separadas por `|`, delante del identificador.

Ejemplo de la wiki: `3.1.2.73.night of the living dead|1399440699` = grande,
clásico, Carmesí, Drunk + Celebration + No Traps (1 + 8 + 64), secreta
"night of the living dead", identificador 1399440699.

El código "desbloquea todo" de la wiki usa ese formato:
`1.1.1.0.abandoned manors|arachnophobia|…|we don't even test for that|`
(las 37 secretas, sin especiales).

Límite: el campo de semilla del juego acepta **40 caracteres** como máximo
para el identificador (dato de la wiki sacado del código de 1.4.4.9; no
revisado para 1.4.5) [?]. El server tiene su propio aviso de "semilla
demasiado larga" (`CLI.SeedLengthTooLong`) [E].

## 6. En un server dedicado

### 6.1 Especiales: claves `seed_*` [V] + [E]

El `serverconfig.txt` oficial de 1.4.5.8 dice: *"Sets special seed options,
overrides the seed text if enabled. 0(disabled), 1(enabled)"* y trae 8
claves (todas comentadas). Es decir:

- `seed_drunk=1`, `seed_notthebees=1`, etc. **Se pueden poner varias a la
  vez**: así se combinan en el server. [V; el panel ya lo probó con
  `seed_notthebees`, §10.5]
- Si una está en 1, **le gana a la semilla de texto** en lo que respecta a
  especiales.
- **`seed_skyblock=1`**: no viene en el ejemplo, pero en el
  `TerrariaServer.exe` la lista de opciones sigue el patrón
  `Seed_<Nombre>` → `<clave>` → `<textos>`, y aparece
  `Seed_Skyblock | skyblock` junto a `Seed_Everything | zenith |
  getfixedboi`, `Seed_Drunk | drunk`, etc., con el prefijo `seed_` al lado.
  Todo indica que la clave se arma como `seed_` + nombre, así que
  `seed_skyblock` debería funcionar. [E] Guías de hosting (BisectHosting,
  GHosting) también la usan [?]. **Falta confirmarlo** creando un mundo y
  leyendo la cabecera del `.wld`.

### 6.2 Secretas: no tienen clave propia

En el lector del `serverconfig.txt` (cadenas `world=`, `port=`, `seed=`,
`difficulty=`, `autocreate=`…) **no hay ninguna clave para semillas
secretas** [E]. Las opciones que quedan:

1. **`seed=` con el formato de §5** (las secretas con `|`, por ejemplo
   `seed=planetoids|too easy|12345`, o el código completo
   `seed=1.1.1.0.planetoids|too easy|12345`). Es lo más probable porque es
   el mismo formato que el juego copia y el server tiene código para
   detectar secretas en el texto de la semilla (`CheckInputForSecretSeed`,
   `seedTextIncludingSecrets`) [E]. **No probado** [?].
2. **El menú interactivo de la consola** (cuando el server arranca sin
   mundo y sin `autocreate`): después de "Enter Seed" responde *"Secret
   activated!"* si el texto trae una secreta, y luego muestra una lista con
   `[x]`/`[ ]` para prender o apagar especiales por número (*"Enter Seed
   Number to enable/disable it"*) [E]. El `changelog.txt` de 1.4.5.5 dice:
   *"Dedicated Server world creation menu no longer prompts for special
   seeds after entering a copied seed code"* [V], o sea, el server entiende
   el código copiado completo. Pero el panel **no** usa ese menú (arranca
   siempre con `autocreate`, §2 de `TERRARIA_SERVIDOR.md`).
3. **Crear el mundo en el juego** y copiar el `.wld` a la instancia. Siempre
   funciona, pero se sale del panel.

Argumentos de línea de comandos: solo `-seed <semilla>` (igual que `seed=`).
No hay argumentos para especiales ni secretas [V, cabecera del ejemplo
oficial].

### 6.3 TShock 6.2.1 [V]

Se revisó `TShock.cs`, `Commands.cs` y `Configuration/TShockConfig.cs` del
tag `v6.2.1`:

- No lee ni escribe semillas. Lo único relacionado: `/worldinfo` muestra
  `Seed: …` y la opción `DisablePrimeBombs` (pensada para mundos For the
  Worthy).
- `-worldevil` ya estaba documentado en §10.5 (es lo único extra de TShock
  al crear mundo).

### 6.4 Cómo saber qué semillas tiene un mundo

- **Especiales**: banderas en la cabecera del `.wld` (§10.5 lista 8; desde
  1.4.5 debería haber una más para Skyblock, **no revisado** [?]).
- **Secretas**: viajan dentro del texto de la semilla (§5) [V wiki]. El panel
  podría leerlas de ahí.

## 7. Qué implicaría para el panel (sin implementar)

1. **Agregar Skyblock** como 9.ª casilla (`seed_skyblock=1`) — después de
   probarla una vez con un server real.
2. **Zenith**: al marcarla, marcar (y bloquear) las otras 7 especiales, igual
   que el juego. Skyblock queda libre.
3. **Secretas**: una lista con las 37 casillas, agrupadas como en §3 (la
   tabla de §3 sirve de base para los textos en español). Se escribirían en
   `seed=` con `|`. **Antes de codear hay que probarlo** (siguiente punto).
4. **Prueba pendiente** (en carpeta aislada, como §10.5): crear 3 mundos con
   TShock — (a) `seed_skyblock=1`; (b) `seed=planetoids|too easy|12345`;
   (c) `seed=1.1.1.0.planetoids|12345` — y mirar la consola ("Creating world
   - Seed: …"), la cabecera del `.wld` y, si se puede, el mapa en el juego.
5. **Avisos en el formulario**: "las semillas solo se aplican al crear el
   mundo"; "Remix anula casi todo lo demás"; "Maestro + For the Worthy o
   Zenith = Legendario"; y que el texto de semilla de una especial
   (`not the bees`) en el campo de texto prende **solo una**.
6. **Límite de largo**: si el texto con todas las secretas es muy largo, el
   server podría rechazarlo (`SeedLengthTooLong`). Medirlo en la prueba.
7. **Mostrar la semilla** de un mundo existente separando especiales
   (cabecera) y secretas (texto con `|`).

## 8. Combinaciones con efecto extra

Además de "pisarse" (§4.2), algunas mezclas hacen cosas que **ninguna de
las semillas hace sola**: NPC iniciales distintos, jefes nuevos, eventos o
reglas que no existen en otro lado. Todo esto viene de la wiki oficial
("Special seed combinations" y "Secret seed combinations"), que cita el
código de **1.4.5.8** método por método [V wiki]. Nadie lo probó en el
panel.

Ojo con las condiciones: muchas mezclas tienen el efecto **solo si otra
semilla NO está** (por ejemplo "sin Remix"). Por eso **Zenith no tiene todos
estos extras**: al traer las 7 especiales, varias condiciones se cancelan.

### 8.1 Solo semillas especiales

| Mezcla | Efecto extra |
|---|---|
| **For the Worthy + Remix** | Aparece **Mechdusa** (los 3 jefes mecánicos fusionados) en lugar de los mecánicos. Sin Celebration: las mejoras del Modo Difícil (cristales, clorofita, expansión de biomas) empiezan **desde el principio**; minar nieve puede dar agua; cabañas de cactus |
| **Celebration + Drunk** | Mundo de **Shimmer**: los líquidos del lado de aparición son Shimmer (sin Not the Bees ni Remix). Empiezan Guía, Steampunker, Princesa, un Slime "Slimefors" **invencible** y un Pintor "Jim", con fiesta. Se entra a la Mazmorra sin que salgan los Guardianes. Doble gel |
| **Celebration + Remix** | Superficie **toda Bendición**; un Diva Slime "Slimestar" en lugar del Conejo; vuelven a venderse polvos, el Clentaminator y las soluciones. Con Drunk además: Shimmer en toda la superficie verdadera |
| **Celebration + The Constant** | Fiesta con Princesa, Guía, Mecánica "Korrie", Conejo y Party Girl; aparición en el centro. Sin For the Worthy: un personaje **Hardcore que muere no se borra**, pierde 60 de vida máxima y revive |
| **Celebration + Not the Bees** | Mercader "Charles" y Médico Brujo "Victor" al inicio; Mazmorra pintada como colmena. Sin Drunk: granadas de abeja al sacudir árboles, muchos más Árboles Vivientes, cabañas de bambú o miel |
| **Celebration + For the Worthy** | Al terminar la fiesta inicial **mueren casi todos los NPC**; Skeletron Prime ya no rompe bloques; el Mercader Viajero trae 1 objeto en vez de 2 |
| **Celebration + No Traps** | Muchas más Rocas Arcoíris |
| **Drunk + For the Worthy** | (sin Remix) **Lluvia de rocas** |
| **Drunk + The Constant** | (sin Remix, Vampiro ni `purify this`) El primer NPC es la **Mecánica**, no el Guía |
| **The Constant + Drunk o For the Worthy** | (sin Celebration) **Cementerios** por toda la superficie, con epitafios de broma |
| **The Constant + For the Worthy** | (sin Celebration) Ojo de Cthulhu y mecánicos **siguen apareciendo** después de vencerlos. (Sin Remix) el Devorador/Cerebro sale con **1** orbe en vez de 3; **lluvia de meteoritos** en tormentas; el agua de lluvia **se queda** en la superficie |
| **The Constant + Remix** | Cada etapa de hambre dura 60 % más |
| **No Traps + For the Worthy** | (sin Celebration) Explosivos explotan en la mitad del tiempo; **Cuevas de Pinchos** (mini-bioma nuevo) |
| **No Traps + Remix** | 1 de cada 3 cofres de oro es un Cofre del Muerto (trampa) |
| **No Traps + Not the Bees** | (sin Remix) trampas del Templo en lugar de dardos |
| **Skyblock + Zenith** | Las dos islas iniciales en el **Inframundo** |
| **Skyblock + Remix** | Isla inicial en el Inframundo; nubes de carne o lesión |
| **Skyblock + Drunk** | Empieza con la Party Girl en vez del Guía |
| **Skyblock + For the Worthy** | (sin Celebration) sin isla de Shimmer ni Solidificador |

### 8.2 Con semillas secretas

| Mezcla | Efecto extra |
|---|---|
| `electric boogaloo` + `calm before the storm` | Rayos **verdes que curan** (80 de vida al jugador, mucho más a enemigos y NPC). Combina bien con `bring a towel` |
| `winter is coming` + `jingle all the way` | **Santa Claus** es el NPC inicial en vez del Guía (no con Skyblock) |
| Celebration + `purify this` | Empieza una **Dríada "Lilith"** brillante (nombre imposible normalmente) |
| Celebration + `i am error` | **5 Ancianos** en vez de los NPC de la fiesta |
| For the Worthy + `i am error` | Todo el pasto de la superficie infectado |
| Remix + `purify this` | La Dríada vuelve a vender polvos (en Remix normalmente no) |
| Vampiro + `purify this` | La Dríada vende antorchas; el Zoólogo deja de venderlas |
| `purify this` + `royale with cheese` | Devoradores y Alimentadores salen solo después de vencer al Devorador |
| `mole people` + `toadstool` / `sandy britches` / `does that sparkle` / `the care bears movie` | Selva ↔ hongos, nieve ↔ desierto, mitad del mundo Bendición, más islas |
| Skyblock + casi cualquier secreta de bioma (`waterpark`, `toadstool`, `winter is coming`, `does that sparkle`, `sandy britches`, `purify this`, `fish mox`) | Islas flotantes de ese bioma por todo el mundo (con `waterpark`: lagos flotantes, y con Drunk + Celebration algunos de Shimmer) |
| Skyblock + `such great heights` / `mole people` / `how did i get here` / Vampiro | La isla inicial se mueve (al espacio, bajo tierra, al azar, a las cavernas) |

### 8.3 ¿Se pueden lograr en un server?

- **Solo especiales** (§8.1): **sí**, poniendo varias `seed_xxx=1` a la vez
  en el `serverconfig.txt` [V el mecanismo: comentario oficial del ejemplo y
  §10.5 con una sola clave; **no probado con varias a la vez**]. Respetar
  las condiciones: para Mechdusa, `seed_fortheworthy=1` + `seed_remix=1` y
  **sin** `seed_zenith` ni las que anulan el efecto.
- **Con Skyblock**: depende de que `seed_skyblock=1` funcione (§6.1) [E].
- **Con secretas** (§8.2): depende de que `seed=` acepte el texto con `|`
  (§6.2) [?]. Si no funciona, la única vía segura es crear el mundo en el
  juego y copiar el `.wld`.
- Los efectos que ocurren **jugando** (rayos que curan, Mechdusa, NPC que
  mueren) los calcula el server según las banderas del mundo, así que
  deberían funcionar igual en multijugador [?, no probado].

## 9. Permisos del modo Viaje en multijugador

### 9.1 Los tres valores [V]

El `serverconfig.txt` oficial dice: *"Journey mode power permissions for
every individual power. 0: Locked for everyone, 1: Can only be changed by
host, 2: Can be changed by everyone"*. El ejemplo trae los 15 en `2`
(comentados). En el código del server los tres valores se llaman
`LockedForEveryone`, `CanBeChangedByHostAlone` y `CanBeChangedByEveryone`
[E], y la clave se arma como `journeypermission_` + nombre del poder [E].

| Valor | Significa |
|---|---|
| `0` | Nadie puede usar ese poder |
| `1` | Solo el "anfitrión" (host) |
| `2` | Cualquier jugador |

### 9.2 ¿Quién es el "host" en un server dedicado?

- En el juego normal, "host" es quien abrió la partida con **"Host & Play"**.
- En un server dedicado **no hay** ese jugador. El server marca a un
  jugador como host con un campo llamado `countsAsHostForGameplay`, y entre
  las cadenas del exe aparecen juntas `SetCountsAsHostForGameplay` e
  `IsLocalHost` [E]. Lo más probable es que **cuente como host quien se
  conecte desde la misma PC** (`127.0.0.1`), que es como funciona "Host &
  Play" por dentro. **No verificado** [?].
- Consecuencia práctica (a probar): con `1`, un amigo que entra por
  internet o por el túnel **no** podría usar el poder; Luis, jugando en la
  misma PC del panel y entrando por `127.0.0.1`, quizás sí.
- **No** es "el primer jugador" ni "el admin de TShock": el host de
  Terraria y los grupos de TShock son cosas separadas (ver 9.4) [V por el
  código de TShock: no toca ese campo].

### 9.3 ¿Los cambios afectan a todos o solo a quien los hace?

Hay dos tipos de poderes. En el código del server se ven las clases
`ASharedTogglePower`/`ASharedSliderPower` (compartidos) y
`APerPlayerTogglePower`/`APerPlayerSliderPower` (por jugador) [E]; la wiki
agrupa los personales en el "Personal Power Menu" [V].

| Poder (`journeypermission_…`) | Alcance |
|---|---|
| `time_setfrozen`, `time_setdawn`, `time_setnoon`, `time_setdusk`, `time_setmidnight`, `time_setspeed` | **Todo el mundo**: si uno congela o acelera el tiempo, es para todos |
| `wind_setstrength`, `wind_setfrozen`, `rain_setstrength`, `rain_setfrozen` | **Todo el mundo** (el clima es uno solo) |
| `setdifficulty` (dificultad de 0,5× a 3×) | **Todo el mundo** |
| `biomespread_setfrozen` (frenar Corrupción/Carmesí/Bendición) | **Todo el mundo** |
| `godmode` | **Solo quien lo activa** |
| `increaseplacementrange` | **Solo quien lo activa** |
| `setspawnrate` (aparición de enemigos 0× a 10×) | **Por jugador** (`SpawnRateSliderPerPlayerPower` [E]); la wiki lo pone en el menú personal [V] |

Con valor `2` **cualquiera** puede, por ejemplo, congelar el tiempo o subir
la dificultad para todos. Para un server con amigos conviene dejar en `1`
o `0` los compartidos y en `2` los personales (godmode, rango, spawn).

Otro dato [V wiki]: en multijugador, los jugadores del **mismo equipo**
comparten lo que investigan (duplicar objetos), solo si están conectados al
momento de investigar.

### 9.4 TShock 6.2.1 agrega su propia capa [V código]

TShock revisa **cada uso de un poder** antes que Terraria
(`Handlers/NetModules/CreativePowerHandler.cs`). Si el jugador no tiene el
permiso, rechaza el paquete y le avisa ("You do not have permission to
freeze the time of the server", etc.). Permisos (`Permissions.cs`):

| Permiso de TShock | Poderes |
|---|---|
| `tshock.journey.time.freeze` | congelar tiempo |
| `tshock.journey.time.set` | amanecer, mediodía, atardecer, medianoche |
| `tshock.journey.time.setspeed` | velocidad del tiempo |
| `tshock.journey.godmode` | godmode |
| `tshock.journey.wind.strength` / `tshock.journey.wind.freeze` | viento |
| `tshock.journey.rain.strength` / `tshock.journey.rain.freeze` | lluvia |
| `tshock.journey.placementrange` | rango de colocación |
| `tshock.journey.setdifficulty` | dificultad |
| `tshock.journey.biomespreadfreeze` | frenar biomas |
| `tshock.journey.setspawnrate` | aparición de enemigos |
| `tshock.journey.research` | investigar (sacrificar objetos para duplicar) |

**Quién los tiene por defecto** (`DB/GroupManager.cs`): solo el grupo
**`trustedadmin`** y los que heredan de él (`owner`; y `superadmin`, que
tiene todo). Los grupos `guest`, `default` (registrados) y `vip` **no**
tienen ninguno: ni siquiera pueden investigar objetos.

**Cómo se combinan las dos capas** (las dos tienen que decir que sí):

1. TShock: ¿el grupo del jugador tiene `tshock.journey.xxx`? Si no →
   rechazado. [V]
2. Terraria: ¿`journeypermission_xxx` lo permite (2, o 1 y es host)? Si no
   → rechazado. [E/?: es el orden lógico (TShock filtra el paquete y luego
   lo procesa Terraria), no probado]

   **Probado el 2026-11-23** con un jugador real por playit
   (`docs/TUNELES.md` §5.0): con el permiso de TShock y
   `journeypermission_wind_setstrength=1`, el invitado **no** pudo; sin la
   línea (valor de fábrica) sí pudo. Las dos capas cuentan, y el jugador que
   entra por el túnel no es "anfitrión".

Ejemplos:

- `journeypermission_godmode=2` pero el jugador es `default` en TShock →
  **no puede** (lo frena TShock).
- `journeypermission_godmode=0` y el jugador es `superadmin` → **no
  puede** (lo frena Terraria) [?].
- Para que todos los registrados usen godmode:
  `journeypermission_godmode=2` **y** darle `tshock.journey.godmode` al grupo
  `default` (`/group addperm default tshock.journey.godmode`).

Detalle del código: TShock **ignora a propósito el primer aviso** del
deslizador de aparición de enemigos al entrar, porque el cliente lo manda
solo al conectarse y daría un error falso ("until relogic fixes") [V].

### 9.5 Si el mundo no es de Viaje

- El menú de poderes solo existe en mundos de Viaje, y a un mundo de Viaje
  solo entran personajes de Viaje (y viceversa) [V wiki "Journey Mode" y
  regla general del juego].
- Las claves `journeypermission_*` en un mundo no-Viaje **no hacen nada**
  [?: no hay dónde usarlas; no probado].
- TShock rechaza "investigar" si el mundo no es de Viaje
  (`CreativeUnlocksHandler.cs`: "attempt to unlock sacrifice while not in
  journey mode") [V].

### 9.6 Qué implicaría para el panel (sin implementar)

1. Mostrar los 15 permisos solo si `difficulty=3`, con un texto que diga si
   el poder afecta **a todos** o **solo a quien lo usa** (tabla 9.3).
2. Explicar que "solo el host" en un server dedicado probablemente significa
   "quien juega en esta misma PC" (pendiente de probar).
3. Avisar que con **TShock** además hay que dar permisos `tshock.journey.*`
   al grupo: si no, aunque el panel ponga `2`, solo los `trustedadmin` o
   superiores podrán usar los poderes. Un botón "permitir poderes de Viaje a
   los registrados" podría hacer los `/group addperm default …` necesarios.
4. Prueba pendiente: mundo de Viaje con TShock, entrar desde `127.0.0.1` y
   desde otra IP, probar valores 0/1/2 y grupos `default`/`superadmin`.

## Fuentes

- Wiki oficial (terraria.wiki.gg), leídas el 2026-11-22:
  - https://terraria.wiki.gg/wiki/Secret_world_seeds
  - https://terraria.wiki.gg/wiki/Special_world_seeds
  - https://terraria.wiki.gg/wiki/World_Seed
  - https://terraria.wiki.gg/wiki/Special_seed_combinations
  - https://terraria.wiki.gg/wiki/Secret_seed_combinations
  - https://terraria.wiki.gg/wiki/Server (no habla de semillas de 1.4.5)
  - https://terraria.wiki.gg/wiki/Journey_Mode (poderes, menú personal, investigación compartida)
- Zip oficial `terraria-server-1458.zip` (el mismo de §9, SHA-256 empieza
  con `f513a4a`): `Windows/serverconfig.txt`, `Windows/changelog.txt`
  (secciones 1.4.5 a 1.4.5.8) y las cadenas de texto de
  `Windows/TerrariaServer.exe` (leído como archivo, **no ejecutado**).
- TShock, tag `v6.2.1`: `TShockAPI/TShock.cs`, `TShockAPI/Commands.cs`,
  `TShockAPI/Configuration/TShockConfig.cs`, `TShockAPI/Permissions.cs`,
  `TShockAPI/DB/GroupManager.cs`,
  `TShockAPI/Handlers/NetModules/CreativePowerHandler.cs` y
  `CreativeUnlocksHandler.cs` (github.com/Pryaxis/TShock).
- Terceros, solo como pista [?]:
  - https://help.bisecthosting.com/hc/en-us/articles/45967093504795-How-to-Combine-Special-Seeds-on-a-Terraria-Server (usa `seed_skyblock`)
  - https://ghosting.gg/blog/terraria-special-seeds-dedicated-server (combinar con varias `seed_*`)
