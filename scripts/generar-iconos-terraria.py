"""Genera los íconos pixel-art de Terraria para AnvilCraft.

Dibujos propios (no copian sprites del juego: de la wiki solo se toma el
tema): formas simples en una cuadrícula de 24x24 con 3 tonos y contorno
oscuro, ampliadas sin suavizado. Sin dependencias: escribe PNG con zlib.

Reglas (las comprueba el script; si un ícono no cumple, no se guarda nada):
  1. Siempre al centro: se mide el dibujo y se centra solo.
  2. Mismo tamaño visual: el lado más largo del dibujo (sin contorno) mide
     entre MIN_SIZE y MAX_SIZE pixeles de la cuadrícula.
  3. Margen: nada toca el borde (al menos 1 pixel libre).
  4. Mismo estilo: contorno de 1 pixel y 3 tonos, luz arriba a la izquierda.
  5. Fondo transparente, sin texto.
  6. Se entiende en chico: la hoja de muestra trae todos a 48 px.
  7. Dibujo propio.
  8. Variantes = solo color: mismo dibujo, otra paleta,
     `terraria_<tema>_<color>.png` (la primera variante va sin sufijo).

Uso (desde la raíz del repo):
    python -I scripts/generar-iconos-terraria.py static/Transparent-Images
    python -I scripts/generar-iconos-terraria.py <carpeta> --muestra <carpeta-hojas>

Después, agregar los nombres nuevos a `src/lib/data/icons.json` y **reiniciar el
panel** (`npm run dev:*`): Vite no vigila `src/lib/data/` (vite.config.ts) y
sigue sirviendo la lista vieja aunque el archivo cambie.
"""

import math
import struct
import sys
import zlib
from pathlib import Path

N = 24        # cuadrícula
SCALE = 6     # 24 * 6 = 144 px
MIN_SIZE, MAX_SIZE = 16, 20
OUTLINE = (27, 20, 36, 255)


def hexc(h):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), 255)


class Canvas:
    def __init__(self):
        self.px = {}      # dibujo (lleva contorno)
        self.extra = {}   # detalles sin contorno (destellos, estrellitas)

    def set(self, x, y, c):
        if 0 <= x < N and 0 <= y < N:
            self.px[(x, y)] = c

    def spark(self, x, y, c):
        self.extra[(x, y)] = c

    def fill(self, inside, color):
        """`inside(x, y)` → bool (centro del pixel); `color(x, y)` → RGBA."""
        for y in range(N):
            for x in range(N):
                if inside(x + 0.5, y + 0.5):
                    self.set(x, y, color(x, y))

    def cut(self, inside):
        for y in range(N):
            for x in range(N):
                if inside(x + 0.5, y + 0.5):
                    self.px.pop((x, y), None)

    def finish(self, name):
        """Aplica las reglas 1-3 y el contorno. Error si no cumple."""
        if not self.px:
            raise ValueError(f"{name}: vacío")
        xs = [p[0] for p in self.px]
        ys = [p[1] for p in self.px]
        size = max(max(xs) - min(xs) + 1, max(ys) - min(ys) + 1)
        if not MIN_SIZE <= size <= MAX_SIZE:
            raise ValueError(f"{name}: mide {size} (regla 2: {MIN_SIZE}-{MAX_SIZE})")
        allp = list(self.px) + list(self.extra)
        ax = [p[0] for p in allp]
        ay = [p[1] for p in allp]
        dx = (N - 1 - max(ax) - min(ax)) // 2
        dy = (N - 1 - max(ay) - min(ay)) // 2
        self.px = {(x + dx, y + dy): c for (x, y), c in self.px.items()}
        self.extra = {(x + dx, y + dy): c for (x, y), c in self.extra.items()}
        out = {}
        for (x, y) in self.px:
            for ox, oy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                p = (x + ox, y + oy)
                if p not in self.px:
                    out[p] = OUTLINE
        self.px.update(out)
        for p, c in self.extra.items():
            self.px.setdefault(p, c)
        for (x, y) in self.px:
            if not (1 <= x <= N - 2 and 1 <= y <= N - 2):
                raise ValueError(f"{name}: toca el borde en {(x, y)} (regla 3)")
        return self

    def png(self, scale=SCALE):
        size = N * scale
        rows = []
        for y in range(size):
            row = bytearray([0])
            for x in range(size):
                row += bytes(self.px.get((x // scale, y // scale), (0, 0, 0, 0)))
            rows.append(bytes(row))
        return encode_png(size, size, b"".join(rows))


def encode_png(w, h, raw):
    def chunk(tag, data):
        c = tag + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


# --- figuras ---------------------------------------------------------------

def seg_dist(px, py, x0, y0, x1, y1):
    dx, dy = x1 - x0, y1 - y0
    t = max(0.0, min(1.0, ((px - x0) * dx + (py - y0) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - (x0 + t * dx), py - (y0 + t * dy)), t


def line(x0, y0, x1, y1, w):
    return lambda x, y: seg_dist(x, y, x0, y0, x1, y1)[0] <= w / 2


def blade(x0, y0, x1, y1, w, tip=0.2):
    """Línea gruesa que termina en punta (el último `tip` del largo)."""
    def inside(x, y):
        d, t = seg_dist(x, y, x0, y0, x1, y1)
        k = 1 - max(0.0, t - (1 - tip)) / tip * 0.9
        return d <= w / 2 * k
    return inside


def disc(cx, cy, r):
    return lambda x, y: (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def ellipse(cx, cy, rx, ry):
    return lambda x, y: ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1


def rect(x0, y0, x1, y1):
    return lambda x, y: x0 <= x <= x1 and y0 <= y <= y1


def polygon(pts):
    def inside(x, y):
        c = False
        j = len(pts) - 1
        for i in range(len(pts)):
            xi, yi = pts[i]
            xj, yj = pts[j]
            if (yi > y) != (yj > y) and x < (xj - xi) * (y - yi) / (yj - yi) + xi:
                c = not c
            j = i
        return c
    return inside


def mirror(pts, axis=12):
    return [(2 * axis - x, y) for x, y in pts]


def union(*fs):
    return lambda x, y: any(f(x, y) for f in fs)


def minus(a, b):
    return lambda x, y: a(x, y) and not b(x, y)


def tones(pal, a=0.38, b=0.70):
    """Tono según la diagonal: luz arriba a la izquierda. `pal` = 3 colores."""
    L, M, D = (hexc(c) for c in pal)

    def color(x, y):
        t = (x + y) / (2 * (N - 1))
        return L if t < a else M if t < b else D
    return color


def vert(pal, y1, y2):
    """Tono por altura: luz arriba de `y1`, sombra abajo de `y2`."""
    L, M, D = (hexc(c) for c in pal)
    return lambda x, y: L if y + 0.5 < y1 else M if y + 0.5 < y2 else D


def horiz(pal, x1, x2):
    L, M, D = (hexc(c) for c in pal)
    return lambda x, y: L if x + 0.5 < x1 else M if x + 0.5 < x2 else D


def solid(h):
    c = hexc(h)
    return lambda x, y: c


# --- paletas ---------------------------------------------------------------

WOOD = ("#c98a4b", "#a0632e", "#6e3f1c")
DARKWOOD = ("#a56a3a", "#7a4524", "#55301a")
IRON = ("#e4e8ee", "#a7afbc", "#6a7282")
COPPER = ("#f6b088", "#cf6f3c", "#8a3f1e")
GOLD = ("#fff09a", "#f0c030", "#b07a10")
SILVER = ("#ffffff", "#c9d1dc", "#8792a3")
STONE = ("#b8bcc6", "#80858f", "#565a64")
GREEN = ("#8fe06a", "#45ad3c", "#257a2c")
RED = ("#ff8a8a", "#e0303e", "#9a1428")
BLUE = ("#8ac8ff", "#3a7ce0", "#1c3fa8")
PURPLE = ("#e2b8ff", "#a058e8", "#5e2aa0")
GLASS = "#c8ecff"
WHITE = "#ffffff"
DARK = "#1b1424"


# --- íconos ----------------------------------------------------------------
# Cada función recibe su paleta (`p`, la de la variante) y devuelve el
# dibujo sin contorno; `finish` lo centra, lo revisa y le pone el contorno.

def pico(p):
    c = Canvas()
    cx, cy = 4.5, 19.5
    def head(x, y):
        r = math.hypot(x - cx, y - cy)
        ang = math.degrees(math.atan2(-(y - cy), x - cx))
        return 12.4 <= r <= 16.4 and abs(ang - 45) <= 42
    L, M, D = (hexc(k) for k in p)
    def head_color(x, y):
        r = math.hypot(x + 0.5 - cx, y + 0.5 - cy)
        return L if r > 15.2 else M if r > 13.6 else D
    c.fill(head, head_color)
    c.fill(line(4, 20, 14.5, 9.5, 2.4), tones(WOOD, 0.45, 0.62))
    return c


def espada(p):
    hi, light, dark = (hexc(k) for k in p)
    c = Canvas()
    def blade_color(x, y):
        px, py = x + 0.5, y + 0.5
        if seg_dist(px, py, 7, 17, 20, 4)[0] < 0.7:
            return hi
        return light if px + py < 24 else dark
    c.fill(blade(7, 17, 20, 4, 3.8, 0.15), blade_color)
    c.fill(line(4, 14, 10, 20, 2.2), tones(GOLD, 0.5, 0.62))
    c.fill(line(3, 21, 6.5, 17.5, 2.0), tones(DARKWOOD))
    c.fill(disc(2.6, 21.4, 1.4), solid(GOLD[1]))
    return c


def arbol(p):
    c = Canvas()
    c.fill(rect(10, 13, 13.9, 21.9), tones(("#a8703e", "#80502a", "#5c381c"), 0.45, 0.62))
    c.fill(rect(8.5, 20.5, 15.4, 21.9), solid("#5c381c"))
    hojas = union(disc(12, 8, 6.2), disc(6.8, 11.5, 4.2), disc(17.2, 11.5, 4.2))
    def hojas_color(x, y):
        yy = y + 0.5
        if yy < 7 or disc(10.5, 6.5, 2.6)(x + .5, y + .5):
            return hexc("#7fdc5a")
        return hexc("#3fa83a") if yy < 12 else hexc("#257a2c")
    c.fill(hojas, hojas_color)
    return c


def slime(p):
    c = Canvas()
    c.fill(lambda x, y: ellipse(12, 17, 9.5, 9)(x, y) and y <= 20.5, vert(p, 12, 17.5))
    for q in ((7, 11), (8, 11), (7, 12)):
        c.set(*q, hexc("#f4fbff"))
    for x in (9, 14):
        c.set(x, 14, hexc("#10203a"))
        c.set(x, 15, hexc("#10203a"))
    return c


def corazon(p):
    c = Canvas()
    def heart(x, y):
        u = (x - 12) / 8.6
        v = -(y - 12.5) / 8.6
        return (u * u + v * v - 1) ** 3 - u * u * v ** 3 <= 0
    c.fill(heart, tones(("#ff7a8a", "#e8344c", "#a3182e"), 0.36, 0.62))
    for q in ((6, 7), (7, 7), (6, 8), (6, 9)):
        c.set(*q, hexc("#ffd0d6"))
    return c


def estrella(p):
    c = Canvas()
    pts = []
    for i in range(10):
        r = 10.5 if i % 2 == 0 else 4.6
        a = math.radians(-90 + i * 36)
        pts.append((12 + r * math.cos(a), 12.6 + r * math.sin(a)))
    c.fill(polygon(pts), tones(("#fff6a0", "#ffd23a", "#e08a1a"), 0.42, 0.6))
    c.set(11, 9, hexc(WHITE))
    c.set(11, 10, hexc(WHITE))
    return c


def luna(p):
    c = Canvas()
    c.fill(minus(disc(11, 12, 9), disc(15.5, 9, 7.6)), tones(("#fffbe0", "#f2dc84", "#c9a640"), 0.32, 0.55))
    for q in ((20, 4), (21, 11), (18, 19)):
        c.spark(*q, hexc("#fff6a0"))
    return c


def antorcha(p):
    c = Canvas()
    c.fill(rect(10.5, 11, 13.4, 20.9), tones(("#b07a44", "#86542a", "#5c381c"), 0.45, 0.62))
    llama = union(disc(12, 8.2, 3.6), polygon([(8.9, 8), (15.1, 8), (12.6, 2.4), (11.6, 3.2)]))
    def llama_color(x, y):
        if disc(12, 8.6, 1.9)(x + .5, y + .5):
            return hexc("#fff6b0")
        return hexc("#ffc53a") if disc(12, 8, 3)(x + .5, y + .5) else hexc("#ff7a1a")
    c.fill(llama, llama_color)
    return c


def hongo(p):
    c = Canvas()
    c.fill(rect(9.5, 12, 14.4, 20.9), tones(("#f4e6c8", "#dcc49a", "#b29a70"), 0.5, 0.65))
    c.fill(lambda x, y: ellipse(12, 12.5, 10, 8.5)(x, y) and y <= 13.5, tones(p, 0.36, 0.55))
    dot = hexc(p[0]) if p[0] != WHITE else hexc("#ffe0e0")
    for q in ((7, 9), (8, 9), (13, 6), (14, 6), (13, 7), (17, 10), (10, 12)):
        c.set(*q, tuple(min(255, v + 60) for v in dot[:3]) + (255,))
    return c


def pocion(p):
    c = Canvas()
    liq_l, liq_d = hexc(p[0]), hexc(p[1])
    c.fill(disc(12, 15.5, 6.6), lambda x, y: hexc(GLASS) if y + .5 < 13 else liq_l if (x + y) < 28 else liq_d)
    c.fill(rect(10, 5.5, 13.9, 9.9), solid(GLASS))
    c.fill(rect(9, 3, 14.9, 5.9), tones(WOOD, 0.3, 0.5))
    for q in ((9, 14), (9, 15), (10, 13)):
        c.set(*q, hexc(WHITE))
    return c


# --- herramientas y armas ---

def hacha(p):
    c = Canvas()
    c.fill(polygon([(13.5, 5.5), (19, 3), (22, 9.5), (17.5, 14), (15, 10.5)]), tones(p, 0.42, 0.58))
    c.fill(line(4, 21, 16.5, 7, 2.4), tones(WOOD, 0.45, 0.62))
    return c


def martillo(p):
    c = Canvas()
    c.fill(line(5, 21, 13.5, 10.5, 2.4), tones(WOOD, 0.45, 0.62))
    c.fill(line(9.5, 5.5, 19.5, 13.5, 5.2), tones(p, 0.42, 0.6))
    return c


def arco(p):
    c = Canvas()
    cx, cy = 4, 12
    def bow(x, y):
        r = math.hypot(x - cx, y - cy)
        ang = math.degrees(math.atan2(y - cy, x - cx))
        return 10.2 <= r <= 12.2 and abs(ang) <= 60
    c.fill(bow, tones(WOOD, 0.45, 0.6))
    c.fill(line(9.6, 2.6, 9.6, 21.4, 0.9), solid("#e8e2d0"))
    c.fill(line(3, 12, 18, 12, 1.1), solid(WOOD[1]))
    c.fill(polygon([(17, 9.6), (21.6, 12), (17, 14.4)]), tones(IRON))
    c.fill(polygon([(2, 9.6), (5.5, 12), (2, 14.4)]), solid(RED[1]))
    return c


def varita(p):
    c = Canvas()
    c.fill(line(4.5, 20.5, 14, 11, 1.9), tones(DARKWOOD))
    c.fill(disc(15.8, 8.8, 3.6), tones(p, 0.33, 0.45))
    c.set(14, 7, hexc(WHITE))
    for q in ((20, 3), (21, 9), (11, 4)):
        c.spark(*q, hexc("#fff6a0"))
    return c


def bumeran(p):
    c = Canvas()
    c.fill(union(line(4, 7, 12, 19, 3.4), line(12, 19, 20, 7, 3.4)), tones(WOOD, 0.4, 0.6))
    c.fill(union(line(4, 7, 5.5, 9.25, 3.4), line(20, 7, 18.5, 9.25, 3.4)), solid(RED[1]))
    return c


def yoyo(p):
    c = Canvas()
    c.fill(line(12, 14, 19, 2.5, 0.9), solid("#e8e2d0"))
    c.fill(disc(10, 14.5, 7), tones(p, 0.4, 0.6))
    c.fill(minus(disc(10, 14.5, 4.6), disc(10, 14.5, 3.4)), solid(p[2]))
    c.fill(disc(10, 14.5, 1.6), solid(WHITE))
    return c


def escudo(p):
    c = Canvas()
    c.fill(polygon([(4, 3.5), (20, 3.5), (20, 12), (12, 21), (4, 12)]), tones(IRON, 0.38, 0.6))
    c.fill(union(rect(11, 5.5, 13, 17), rect(7, 8.5, 17, 10.5)), tones(GOLD, 0.45, 0.6))
    return c


def bomba(p):
    c = Canvas()
    c.fill(disc(11, 14, 7.5), tones(("#7a808e", "#454a56", "#262931"), 0.42, 0.62))
    c.fill(rect(9, 5.5, 13, 7.9), solid("#565a64"))
    c.fill(line(11, 5.5, 15, 2.5, 1.2), solid("#e8d8b0"))
    for q in ((7, 11), (8, 10), (7, 12)):
        c.set(*q, hexc("#b8bec8"))
    for q, col in (((16, 1), "#ffe27a"), ((17, 2), "#ff9a2a"), ((16, 3), "#ff9a2a"), ((18, 0), "#ffe27a")):
        c.spark(*q, hexc(col))
    return c


def cana(p):
    c = Canvas()
    c.fill(line(3, 21, 16, 3, 1.5), tones(WOOD, 0.4, 0.6))
    c.fill(line(16, 3, 19.5, 15, 0.7), solid("#e0e4ea"))
    c.fill(disc(6.5, 16, 1.8), tones(IRON))
    c.fill(disc(19.5, 16.5, 2.2), lambda x, y: hexc(RED[1]) if y + .5 < 16.5 else hexc(WHITE))
    return c


def lanza(p):
    c = Canvas()
    c.fill(line(3, 21, 15, 9, 1.7), tones(WOOD, 0.45, 0.62))
    c.fill(blade(13, 11, 21, 3, 4.2, 0.6), tones(IRON, 0.42, 0.55))
    c.fill(line(12, 10, 14, 12, 2.2), solid(RED[1]))
    return c


# --- materiales ---

def gema(p):
    c = Canvas()
    c.fill(polygon([(7.5, 4), (16.5, 4), (21, 9.5), (12, 21), (3, 9.5)]), lambda x, y: hexc(p[0]) if y + .5 < 9.5 else hexc(p[1]) if x + .5 < 12 else hexc(p[2]))
    for q in ((7, 6), (8, 5), (8, 6)):
        c.set(*q, hexc(WHITE))
    return c


def lingote(p):
    c = Canvas()
    c.fill(polygon([(6, 7), (18, 7), (21, 12), (3, 12)]), solid(p[0]))
    c.fill(rect(3, 12, 21, 17.9), lambda x, y: hexc(p[1]) if y < 16 else hexc(p[2]))
    c.fill(line(7, 8.5, 12, 8.5, 0.9), solid(WHITE))
    return c


def moneda(p):
    c = Canvas()
    c.fill(disc(12, 12, 8.6), tones(p, 0.4, 0.6))
    c.fill(minus(disc(12, 12, 6.2), disc(12, 12, 5.1)), solid(p[2]))
    c.fill(union(rect(11, 8.5, 13, 15.5), rect(9.5, 11, 14.5, 13)), solid(p[0]))
    return c


def mineral(p):
    c = Canvas()
    c.fill(union(disc(8.5, 14, 6.2), disc(15.5, 13.5, 6.2), disc(12, 9, 5.5)), tones(STONE, 0.4, 0.6))
    for (x, y) in ((8, 11), (9, 11), (9, 12), (14, 9), (15, 9), (15, 10), (13, 15), (14, 15), (16, 14), (7, 16), (8, 16)):
        c.set(x, y, hexc(GOLD[1]) if (x + y) % 3 else hexc(GOLD[0]))
    return c


def pasto(p):
    c = Canvas()
    dirt = ("#b07a4a", "#8a5a32", "#5e3a1e")
    c.fill(rect(3, 3, 20.9, 20.9), tones(dirt, 0.45, 0.65))
    c.fill(lambda x, y: rect(3, 3, 20.9, 6.9)(x, y) or (rect(3, 7, 20.9, 9.9)(x, y) and int(x) % 4 in (0, 1) and y < 8 + int(x) % 3),
           lambda x, y: hexc(GREEN[0]) if y < 5 else hexc(GREEN[1]))
    for q in ((6, 13), (7, 13), (14, 16), (16, 11), (10, 18), (11, 18)):
        c.set(*q, hexc(dirt[2]))
    return c


def cristal(p):
    c = Canvas()
    main = polygon([(12, 2), (15, 6), (15, 17), (12, 21), (9, 17), (9, 6)])
    left = polygon([(6, 9), (8.5, 11.5), (8.5, 18), (6, 20.5), (3.5, 18), (3.5, 11.5)])
    right = polygon([(18, 7), (20.5, 9.5), (20.5, 17), (18, 19.5), (15.5, 17), (15.5, 9.5)])
    col = lambda cx: (lambda x, y: hexc(p[0]) if x + .5 < cx - 0.6 else hexc(p[1]) if x + .5 < cx + 0.9 else hexc(p[2]))
    c.fill(left, col(6))
    c.fill(right, col(18))
    c.fill(main, col(12))
    c.set(11, 5, hexc(WHITE))
    c.set(11, 6, hexc(WHITE))
    return c


# --- objetos ---

def llave(p):
    c = Canvas()
    c.fill(minus(disc(7, 7.5, 4.6), disc(7, 7.5, 2)), tones(GOLD, 0.3, 0.45))
    c.fill(line(10, 10.5, 20, 20.5, 2.2), tones(GOLD, 0.6, 0.75))
    c.fill(union(line(15.5, 16, 13, 18.5, 1.8), line(18.5, 19, 16, 21.5, 1.8)), tones(GOLD, 0.6, 0.8))
    return c


def cofre(p):
    body, strap = p
    c = Canvas()
    c.fill(lambda x, y: ellipse(12, 9.5, 9.5, 5)(x, y) and y <= 9.5, vert(body, 6.5, 9))
    c.fill(rect(2.5, 9.5, 21.5, 19.5), vert(body, 12, 17))
    c.fill(union(rect(5, 5.5, 6.9, 19.5), rect(17, 5.5, 18.9, 19.5), rect(2.5, 9.5, 21.5, 10.5)), vert(strap, 9, 15))
    c.fill(rect(10.5, 9.5, 13.5, 13.5), tones(GOLD, 0.45, 0.6))
    c.set(12, 11, hexc(DARK))
    c.set(12, 12, hexc(DARK))
    return c


def yunque(p):
    c = Canvas()
    c.fill(polygon([(2, 6.5), (21.5, 6.5), (21.5, 10), (16.5, 11), (15.5, 14.5), (18.5, 17), (18.5, 19.5),
                    (5.5, 19.5), (5.5, 17), (8.5, 14.5), (7.5, 11), (5, 10)]),
           lambda x, y: hexc("#b0b8c6") if y + .5 < 8.5 else hexc("#6a7282") if y + .5 < 17 else hexc("#3e4450"))
    return c


def farol(p):
    c = Canvas()
    frame = ("#8a92a2", "#5a6170", "#363b46")
    c.fill(minus(disc(12, 4, 3.2), disc(12, 4, 1.8)), solid(frame[1]))
    c.fill(lambda x, y: minus(disc(12, 4, 3.2), disc(12, 4, 1.8))(x, y) and y > 4.5, lambda x, y: (0, 0, 0, 0))
    c.px = {k: v for k, v in c.px.items() if v[3]}
    c.fill(rect(7.5, 5.5, 16.5, 8), vert(frame, 7, 8))
    c.fill(rect(8, 8, 16, 18), lambda x, y: hexc("#fff6b0") if disc(12, 13, 2.6)(x + .5, y + .5) else hexc("#ffc53a"))
    c.fill(union(rect(8, 8, 9, 18), rect(15, 8, 16, 18), rect(11.5, 8, 12.5, 9.5)), solid(frame[1]))
    c.fill(rect(7.5, 18, 16.5, 21), vert(frame, 19, 20))
    return c


def reloj(p):
    c = Canvas()
    glass = union(polygon([(7, 5.5), (17, 5.5), (12.6, 12), (11.4, 12)]), polygon([(11.4, 12), (12.6, 12), (17, 18.5), (7, 18.5)]))
    sand = lambda x, y: glass(x, y) and (y > 14.5 or 9 < y < 11.5)
    c.fill(glass, solid("#d8f2ff"))
    c.fill(sand, solid("#f0c860"))
    c.fill(union(rect(4.5, 2.5, 19.5, 5.5), rect(4.5, 18.5, 19.5, 21.5)), tones(WOOD, 0.35, 0.6))
    c.fill(union(rect(5.5, 5.5, 6.5, 18.5), rect(17.5, 5.5, 18.5, 18.5)), solid(WOOD[2]))
    return c


def libro(p):
    c = Canvas()
    c.fill(rect(5, 3, 19, 20.9), tones(PURPLE, 0.35, 0.6))
    c.fill(rect(5, 3, 6.9, 20.9), solid(PURPLE[2]))
    c.fill(rect(7, 19, 19, 20.9), solid("#f4ead0"))
    c.fill(polygon([(13, 7.5), (15.5, 11), (13, 14.5), (10.5, 11)]), tones(GOLD, 0.45, 0.55))
    return c


def corona(p):
    c = Canvas()
    c.fill(polygon([(3.5, 18.5), (3.5, 7), (8, 12), (12, 4), (16, 12), (20.5, 7), (20.5, 18.5)]), lambda x, y: hexc(GOLD[0]) if y + .5 < 11 else hexc(GOLD[1]) if y + .5 < 15 else hexc(GOLD[2]))
    for q, col in (((11, 15), RED[1]), ((12, 15), RED[1]), ((6, 15), BLUE[1]), ((17, 15), BLUE[1])):
        c.set(*q, hexc(col))
    return c


def casco(p):
    c = Canvas()
    c.fill(lambda x, y: ellipse(12, 13, 8.5, 9.5)(x, y) and y <= 16.5, tones(IRON, 0.35, 0.55))
    c.fill(rect(3, 15.5, 20.9, 18), vert(IRON, 16, 17.5))
    c.fill(rect(6, 11, 17.9, 12.9), solid("#2a2e38"))
    c.fill(rect(11, 13, 12.9, 15.5), solid("#2a2e38"))
    c.fill(polygon([(11, 3.5), (14, 2), (13, 5.5)]), solid(RED[1]))
    return c


def bota(p):
    c = Canvas()
    leather = ("#c8915a", "#94612f", "#5e3a1e")
    c.fill(polygon([(6, 3), (15, 3), (15, 13), (21, 14.5), (21, 21), (6, 21)]), tones(leather, 0.4, 0.62))
    c.fill(rect(5.5, 3, 15.5, 5.9), solid(leather[0]))
    c.fill(rect(6, 19, 21, 21), solid("#3a2614"))
    return c


def alas(p):
    c = Canvas()
    wing = [(11, 9), (4, 3), (1.5, 8), (2.5, 13), (5.5, 17), (11, 13.5)]
    def wing_col(cx):
        return lambda x, y: hexc(p[0]) if y + .5 < 8 else hexc(p[1]) if y + .5 < 13 else hexc(p[2])
    c.fill(polygon(wing), wing_col(6))
    c.fill(polygon(mirror(wing)), wing_col(18))
    for (x0, y0, x1, y1) in ((4, 8, 9, 11), (4, 12, 9, 13), (20, 8, 15, 11), (20, 12, 15, 13)):
        c.fill(line(x0 + .5, y0 + .5, x1 + .5, y1 + .5, 0.8), solid(p[2]))
    return c


def lapida(p):
    c = Canvas()
    c.fill(union(rect(6, 8, 18, 19.5), lambda x, y: disc(12, 8.5, 6)(x, y) and y <= 8.5), tones(STONE, 0.4, 0.62))
    c.fill(union(rect(11, 6.5, 13, 15), rect(8.5, 8.5, 15.5, 10.5)), solid("#3e424c"))
    c.fill(rect(3.5, 19.5, 20.5, 21.5), tones(("#9a6a3e", "#7a5030", "#5e3a1e")))
    return c


# --- criaturas ---

def ojo(p):
    c = Canvas()
    c.fill(union(line(7, 10, 2.5, 6, 1.6), line(7, 14, 2.5, 18, 1.6), line(6, 12, 2, 12, 1.6)), solid("#b8283a"))
    c.fill(disc(13.5, 12, 7.5), tones(("#ffffff", "#ead6d6", "#b89c9c"), 0.42, 0.62))
    c.fill(disc(15.5, 12, 3.4), tones(BLUE, 0.4, 0.6))
    c.fill(disc(16.2, 12, 1.5), solid(DARK))
    for q in ((9, 8), (10, 9), (9, 15), (10, 16), (11, 6)):
        c.set(*q, hexc("#d8404e"))
    return c


def murcielago(p):
    c = Canvas()
    body = ("#8a6aa8", "#5a3e7a", "#38244e")
    wing = [(10, 9), (2, 6.5), (2.5, 11), (5, 11), (6, 14.5), (8.5, 13), (10, 15)]
    c.fill(union(polygon(wing), polygon(mirror(wing))), vert(body, 9, 13))
    c.fill(ellipse(12, 12, 3.2, 4.4), tones(body, 0.4, 0.6))
    c.fill(union(polygon([(9.5, 9), (10.5, 5.5), (11.8, 8.5)]), polygon([(14.5, 9), (13.5, 5.5), (12.2, 8.5)])), solid(body[1]))
    c.set(11, 11, hexc("#ff4a4a"))
    c.set(13, 11, hexc("#ff4a4a"))
    return c


def calavera(p):
    c = Canvas()
    bone = ("#fffbea", "#e0d6b8", "#a89a78")
    c.fill(union(disc(12, 10, 7.5), rect(8, 13, 16, 19.5)), tones(bone, 0.42, 0.62))
    c.fill(union(disc(9, 11, 2), disc(15, 11, 2), polygon([(12, 13), (13.2, 15.5), (10.8, 15.5)])), solid("#3a2e30"))
    for x in (9, 11, 13, 15):
        c.set(x, 18, hexc("#3a2e30"))
    return c


def abeja(p):
    c = Canvas()
    c.fill(union(ellipse(10, 6, 3.4, 2.6), ellipse(15, 6.5, 3, 2.4)), solid("#e4f6ff"))
    c.fill(polygon([(18.5, 12.5), (22.5, 14), (18.5, 15.5)]), solid("#3a2e30"))
    c.fill(ellipse(12.5, 14, 6.8, 4.8), lambda x, y: hexc("#2a2228") if 10 <= x <= 11 or 14 <= x <= 15 else hexc("#ffd23a") if y + .5 < 14 else hexc("#e09a1a"))
    c.fill(disc(5.5, 13, 3.2), solid("#2a2228"))
    c.set(5, 12, hexc(WHITE))
    return c


def gusano(p):
    c = Canvas()
    skin = ("#f0b0a0", "#d07a6a", "#9a4e44")
    pts = [(18.5, 16.5), (16.2, 13.5), (13.5, 11.8), (10.5, 11.5), (7.6, 12.8), (5.5, 15.5)]
    ring = ("#e09484", "#b8645a", "#84403a")  # segmentos alternados
    for i, (x, y) in enumerate(pts):
        c.fill(disc(x, y, 3.1 if i else 2.7), tones(skin if i % 2 else ring, 0.42, 0.62))
    c.fill(disc(5.5, 15.5, 3.4), tones(skin, 0.4, 0.6))
    # pliegues entre segmentos: solo se pintan sobre el cuerpo
    for (x0, y0), (x1, y1) in zip(pts[:-2], pts[1:-1]):
        mx, my, dx, dy = (x0 + x1) / 2, (y0 + y1) / 2, x1 - x0, y1 - y0
        k = 3.4 / math.hypot(dx, dy)
        fold = line(mx - dy * k, my + dx * k, mx + dy * k, my - dx * k, 0.9)
        for q in list(c.px):
            if fold(q[0] + .5, q[1] + .5):
                c.px[q] = hexc("#7a3a34")
    c.set(5, 14, hexc(DARK))
    return c


def fantasma(p):
    c = Canvas()
    ghost = ("#ffffff", "#d8d4f0", "#a49ccc")
    c.fill(union(disc(12, 10, 7.5), rect(4.5, 10, 19.5, 19)), tones(ghost, 0.4, 0.62))
    c.cut(lambda x, y: y > 17 and int(x) % 5 in (2, 3))
    c.fill(union(ellipse(9.5, 10.5, 1.3, 2), ellipse(14.5, 10.5, 1.3, 2)), solid("#2a2440"))
    c.fill(ellipse(12, 14.5, 1.4, 1), solid("#2a2440"))
    return c


def conejo(p):
    c = Canvas()
    fur = ("#ffffff", "#e2e2ea", "#a8a8b8")
    c.fill(union(ellipse(8, 4.5, 1.4, 4), ellipse(11.2, 4.5, 1.4, 4)), tones(fur))
    c.fill(union(ellipse(13.5, 16, 6.5, 5), disc(9.5, 11, 4)), tones(fur, 0.4, 0.62))
    c.fill(disc(19.5, 16, 1.9), solid(WHITE))
    c.set(8, 10, hexc(DARK))
    c.set(6, 12, hexc("#ff9ab0"))
    return c


def pez(p):
    c = Canvas()
    fish = ("#9af0e0", "#2ab8b0", "#16707a")
    c.fill(polygon([(16, 12), (21.5, 6.5), (21.5, 17.5)]), vert(fish, 10, 14))
    c.fill(polygon([(8, 7.5), (12, 5), (13, 8)]), solid(fish[2]))
    c.fill(ellipse(10.5, 12, 7.5, 4.8), vert(fish, 10, 14))
    c.set(6, 11, hexc(DARK))
    c.fill(line(12.5, 9.5, 12.5, 14.5, 0.8), solid(fish[2]))
    return c


# --- naturaleza ---

def sol(p):
    c = Canvas()
    for i in range(8):
        a = math.radians(i * 45)
        c.fill(line(12 + 7.4 * math.cos(a), 12 + 7.4 * math.sin(a), 12 + 9.6 * math.cos(a), 12 + 9.6 * math.sin(a), 1.8), solid("#ff9a2a"))
    c.fill(disc(12, 12, 5.8), tones(("#fff6a0", "#ffd23a", "#f0a020"), 0.42, 0.58))
    return c


def nube(p):
    c = Canvas()
    for (x0, y0) in ((7, 15.5), (11.5, 16), (16, 15.5), (9, 19), (14, 19)):
        c.fill(line(x0, y0, x0 - 1, y0 + 2, 1.1), solid("#4a9aff"))
    c.fill(union(disc(7.5, 10, 3.8), disc(12, 7.5, 5), disc(16.5, 10, 3.8), rect(4, 10, 20, 13.5)), vert(("#ffffff", "#dce4ee", "#a8b4c4"), 9, 12.5))
    return c


def flor(p):
    c = Canvas()
    c.fill(line(12, 13, 12, 21.5, 1.6), solid(GREEN[1]))
    c.fill(ellipse(15.2, 17.5, 2.4, 1.3), solid(GREEN[0]))
    for i in range(5):
        a = math.radians(-90 + i * 72)
        c.fill(disc(12 + 3.6 * math.cos(a), 8.5 + 3.6 * math.sin(a), 2.9), tones(p, 0.3, 0.45))
    c.fill(disc(12, 8.5, 2), solid("#ffd23a"))
    return c


def cactus(p):
    c = Canvas()
    col = horiz(GREEN, 11, 13.5)
    c.fill(union(rect(10, 4, 14, 20.5), disc(12, 4.5, 2)), col)
    c.fill(union(rect(5, 9, 8, 13.5), disc(6.5, 9, 1.5), rect(6, 12, 10, 14.5)), horiz(GREEN, 6, 7.5))
    c.fill(union(rect(16, 6.5, 19, 11.5), disc(17.5, 6.5, 1.5), rect(14, 10, 18, 12.5)), horiz(GREEN, 17, 18.5))
    for q in ((11, 7), (13, 11), (11, 15), (13, 18), (6, 10), (18, 8)):
        c.set(*q, hexc("#e8ffd0"))
    return c


def manzana(p):
    c = Canvas()
    c.fill(line(12, 8, 13.5, 3.5, 1.3), solid(DARKWOOD[1]))
    c.fill(ellipse(16, 4.5, 2.6, 1.4), solid(GREEN[1]))
    c.fill(minus(union(disc(9.5, 13.5, 6.4), disc(14.5, 13.5, 6.4)), disc(12, 6.6, 1.6)), tones(RED, 0.38, 0.6))
    c.set(7, 11, hexc("#ffd0d0"))
    c.set(7, 12, hexc("#ffd0d0"))
    return c


# --- registro: nombre → (función, [(sufijo, paleta), ...]) ---------------

ICONOS = {
    "pico": (pico, [("", IRON), ("cobre", COPPER), ("oro", GOLD)]),
    "espada": (espada, [("", ("#f4fbff", "#9ad8ff", "#4a86cc")), ("roja", ("#fff0ec", "#ff8a7a", "#c8342e")), ("verde", ("#f0ffe8", "#8ee870", "#3a9a3a"))]),
    "arbol": (arbol, [("", None)]),
    "slime": (slime, [("", ("#7cc8ff", "#3f97e8", "#2a63b8")), ("verde", ("#b8f08a", "#5cc84a", "#2f8a32")), ("rosa", ("#ffb8dc", "#f070b0", "#b83a7c"))]),
    "corazon": (corazon, [("", None)]),
    "estrella": (estrella, [("", None)]),
    "luna": (luna, [("", None)]),
    "antorcha": (antorcha, [("", None)]),
    "hongo": (hongo, [("", ("#6fe0ff", "#2aa6e0", "#1a6aa8")), ("rojo", ("#ff8a7a", "#e0402e", "#a01e1e")), ("morado", ("#d6a0ff", "#9a52e0", "#5e2aa0"))]),
    "pocion": (pocion, [("", ("#e8346e", "#a3184c")), ("azul", ("#3a7cff", "#1c3fa8")), ("verde", ("#4fd86a", "#1f8a3a"))]),
    "hacha": (hacha, [("", IRON), ("cobre", COPPER), ("oro", GOLD)]),
    "martillo": (martillo, [("", IRON), ("cobre", COPPER), ("oro", GOLD)]),
    "arco": (arco, [("", None)]),
    "varita": (varita, [("", PURPLE), ("azul", BLUE), ("roja", RED)]),
    "bumeran": (bumeran, [("", None)]),
    "yoyo": (yoyo, [("", RED), ("azul", BLUE), ("verde", GREEN)]),
    "escudo": (escudo, [("", None)]),
    "bomba": (bomba, [("", None)]),
    "cana": (cana, [("", None)]),
    "lanza": (lanza, [("", None)]),
    "gema": (gema, [("", ("#ff9aaa", "#e0284a", "#9a1030")), ("zafiro", ("#9ad0ff", "#2a78e0", "#1a3e9a")), ("esmeralda", ("#9af0b8", "#22b060", "#106a38"))]),
    "lingote": (lingote, [("", COPPER), ("hierro", IRON), ("oro", GOLD)]),
    "moneda": (moneda, [("", GOLD), ("plata", SILVER), ("cobre", COPPER)]),
    "mineral": (mineral, [("", None)]),
    "pasto": (pasto, [("", None)]),
    "cristal": (cristal, [("", PURPLE), ("celeste", ("#d8f8ff", "#6ad0f0", "#2a8ab8")), ("rosa", ("#ffd8ec", "#f07ab8", "#b03a7c"))]),
    "llave": (llave, [("", None)]),
    "cofre": (cofre, [("", (WOOD, IRON)), ("oro", (GOLD, ("#c8a040", "#9a7420", "#6a4e10"))), ("hielo", (("#e8f8ff", "#a8dcf4", "#6aa8d0"), ("#ffffff", "#d0e4f0", "#8aa4bc")))]),
    "yunque": (yunque, [("", None)]),
    "farol": (farol, [("", None)]),
    "reloj": (reloj, [("", None)]),
    "libro": (libro, [("", None)]),
    "corona": (corona, [("", None)]),
    "casco": (casco, [("", None)]),
    "bota": (bota, [("", None)]),
    "alas": (alas, [("", ("#ffffff", "#d8e0ee", "#9aa6c0")), ("demonio", ("#c8a0e0", "#7a4a9a", "#3e2052")), ("fuego", ("#fff09a", "#ffa830", "#d0502a"))]),
    "lapida": (lapida, [("", None)]),
    "ojo": (ojo, [("", None)]),
    "murcielago": (murcielago, [("", None)]),
    "calavera": (calavera, [("", None)]),
    "abeja": (abeja, [("", None)]),
    "gusano": (gusano, [("", None)]),
    "fantasma": (fantasma, [("", None)]),
    "conejo": (conejo, [("", None)]),
    "pez": (pez, [("", None)]),
    "sol": (sol, [("", None)]),
    "nube": (nube, [("", None)]),
    "flor": (flor, [("", RED), ("azul", BLUE), ("morada", PURPLE)]),
    "cactus": (cactus, [("", None)]),
    "manzana": (manzana, [("", None)]),
}


def build_all():
    """Todos los íconos (nombre de archivo → Canvas). Error si alguno no cumple."""
    out, errors = {}, []
    for tema, (fn, variants) in ICONOS.items():
        for suffix, pal in variants:
            name = f"terraria_{tema}" + (f"_{suffix}" if suffix else "")
            try:
                out[name] = fn(pal).finish(name)
            except ValueError as e:
                errors.append(str(e))
    if errors:
        raise SystemExit("No cumplen las reglas:\n  " + "\n  ".join(errors))
    return out


def sheet(canvases, names, cols, scale, dest):
    cell, pad = N * scale, max(4, scale * 2)
    rows_n = (len(names) + cols - 1) // cols
    W, H = cols * (cell + pad) + pad, rows_n * (cell + pad) + pad
    bg = (24, 30, 44, 255)
    rows = []
    for y in range(H):
        row = bytearray([0])
        for x in range(W):
            cx, cy = (x - pad) // (cell + pad), (y - pad) // (cell + pad)
            ix, iy = (x - pad) % (cell + pad), (y - pad) % (cell + pad)
            color = bg
            i = cy * cols + cx
            if x >= pad and y >= pad and ix < cell and iy < cell and i < len(names):
                color = canvases[names[i]].px.get((ix // scale, iy // scale), bg)
            row += bytes(color)
        rows.append(bytes(row))
    dest.write_bytes(encode_png(W, H, b"".join(rows)))


def main():
    out = Path(sys.argv[1])
    canvases = build_all()
    out.mkdir(parents=True, exist_ok=True)
    for name, c in canvases.items():
        (out / f"{name}.png").write_bytes(c.png())
    print(f"{len(canvases)} íconos en {out}")
    if "--muestra" in sys.argv:
        d = Path(sys.argv[sys.argv.index("--muestra") + 1])
        d.mkdir(parents=True, exist_ok=True)
        base = [f"terraria_{t}" for t in ICONOS]
        sheet(canvases, base, 10, 4, d / "hoja-dibujos.png")         # los 50 dibujos, grandes
        sheet(canvases, list(canvases), 15, 2, d / "hoja-todos.png")  # todos a 48 px (regla 6)
        print(f"hojas en {d}")


if __name__ == "__main__":
    main()
