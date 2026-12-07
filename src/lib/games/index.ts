// Los juegos que conoce el panel (etapa 3 de docs/MULTI_JUEGO.md).
//
// Espejo a mano de `src-tauri/src/games/mod.rs`: el juego **sale del motor**
// (decisión D1). `ENGINE_GAME` es un `Record` sobre todos los `LoaderName`:
// si se agrega un motor sin decir de qué juego es, `npm run check` falla,
// igual que el `match` exhaustivo de `for_engine` en Rust.

import type { LoaderName } from "$lib/loaders";

export type GameId = "minecraft" | "terraria";

/** Qué partes del panel tienen sentido para el juego. */
export interface GameCapabilities {
    /** Pestaña de plugins/mods (además, el motor tiene que soportarlos). */
    addons: boolean;
    /** Ajustes de Java: RAM, jar del servidor, versión de Java. */
    java: boolean;
}

export interface GameInfo {
    id: GameId;
    name: string;
    /** Se pueden crear instancias (Terraria llega en la etapa 4). */
    available: boolean;
    capabilities: GameCapabilities;
}

export const GAMES: readonly GameInfo[] = [
    {
        id: "minecraft",
        name: "Minecraft",
        available: true,
        capabilities: { addons: true, java: true },
    },
    {
        id: "terraria",
        name: "Terraria",
        available: true,
        // TShock tiene plugins, pero propios (ServerPlugins/): la pestaña de
        // addons es de Minecraft. Sin Java.
        capabilities: { addons: false, java: false },
    },
] as const;

const ENGINE_GAME: Record<LoaderName, GameId> = {
    Vanilla: "minecraft",
    Paper: "minecraft",
    Spigot: "minecraft",
    Purpur: "minecraft",
    Folia: "minecraft",
    NeoForge: "minecraft",
    Forge: "minecraft",
    Fabric: "minecraft",
    Quilt: "minecraft",
    Mohist: "minecraft",
    Arclight: "minecraft",
    Banner: "minecraft",
    Magma: "minecraft",
    Velocity: "minecraft",
    Waterfall: "minecraft",
    BungeeCord: "minecraft",
    TShock: "terraria",
    TerrariaOfficial: "terraria",
    TModLoader: "terraria",
};

/**
 * El juego de un motor. `undefined` si el motor no es conocido (un
 * `instance.json` más nuevo que el panel): quien lo use debe tratarlo como
 * "juego desconocido", nunca como Minecraft.
 */
export function gameOf(loader: string | undefined | null): GameInfo | undefined {
    const id = loader ? ENGINE_GAME[loader as LoaderName] : undefined;
    return GAMES.find((g) => g.id === id);
}

// ── Íconos (pixel art propio, no los logos oficiales: son marcas de
// Mojang/Microsoft y Re-Logic) ───────────────────────────────────────

const COLORS: Record<string, string> = {
    G: "#5fa83a", g: "#4a8a2a", D: "#8a5a35", d: "#6b4426",
    S: "#5b9bd5", L: "#3f9a3a", l: "#2e7a2c", T: "#7a4e2a",
};

// 16x16, una letra por píxel (ver COLORS).
const ICONS: Record<GameId, string[]> = {
    minecraft: [
        "GGGGGGGGGGGGGGGG", "GgGGGgGGGGgGGgGG", "GGgGGGGgGGGGGGgG", "GGGGGGGGGGGGGGGG",
        "DgDGGDGgDGGDGgDG", "DDDGDDDGDDDgDDDD", "DDdDDDDDDdDDDDdD", "DDDDDdDDDDDDDdDD",
        "dDDDDDDDdDDDDDDD", "DDDDDDDDDDDdDDDD", "DDdDDDdDDDDDDDdD", "DDDDDDDDDDDDDDDD",
        "DDDDdDDDDDdDDDDD", "DdDDDDDDDDDDDdDD", "DDDDDDdDDDDDDDDD", "DDDDDDDDDdDDDDDD",
    ],
    terraria: [
        "SSSSSSSSSSSSSSSS", "SSSSSLLLLLSSSSSS", "SSSSLLlLLLLSSSSS", "SSSLLLLLLlLLSSSS",
        "SSSLlLLLLLLLSSSS", "SSSSLLLLlLLSSSSS", "SSSSSLLTLLSSSSSS", "SSSSSSSTSSSSSSSS",
        "SSSSSSSTSSSSSSSS", "SSSSSSTTSSSSSSSS", "SSSSSSSTSSSSSSSS", "GGGGGGGTTGGGGGGG",
        "DGDDGDDDDDGDDGDD", "DDDDDDdDDDDDDDDD", "DdDDDDDDDDDdDDDD", "DDDDDDDDdDDDDDDD",
    ],
};

/** Los píxeles del ícono de un juego, para dibujarlo como `<rect>` en un SVG 16x16. */
export function gamePixels(id: GameId): { x: number; y: number; fill: string }[] {
    return ICONS[id].flatMap((row, y) =>
        [...row].map((c, x) => ({ x, y, fill: COLORS[c] })),
    );
}
