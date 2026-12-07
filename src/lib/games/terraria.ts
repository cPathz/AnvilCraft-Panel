// Terraria en la interfaz (etapa 4.3 de docs/MULTI_JUEGO.md). Las mismas
// reglas que el backend (`games/terraria/settings.rs`): aquí solo sirven
// para avisar antes de mandar; el backend vuelve a validar y es el que
// decide (si algo no pasa, no se crea ni se guarda nada).

import iconList from "$lib/data/icons.json";

/** Lo que devuelve `get_terraria_info`. */
export interface TerrariaInfo {
    terraria_version: string;
    tshock_version: string;
    /** Versión del server oficial por defecto (la más nueva). */
    official_version: string;
    /** Versiones del server oficial que se pueden elegir, la más nueva primero. */
    official_versions: string[];
    /** El XNA que pide el server oficial (lo instala el juego). */
    xna_installed: boolean;
    dotnet: { version: string; roll_forward: boolean };
    dotnet_installed: boolean;
    /** tModLoader (etapa 5.3): su versión, la de Terraria que trae y su .NET. */
    tmodloader_version: string;
    tmodloader_terraria_version: string;
    tmodloader_dotnet_version: string;
}

/** Un mod de la carpeta de una instancia de tModLoader (`list_tml_mods`). */
export interface TmlMod {
    name: string;
    enabled: boolean;
}

/** Mods desde Steam Workshop (etapa 5.4, commands/terraria.rs). */
export interface WorkshopStatus {
    steamcmd_installed: boolean;
    steamcmd_first_mb: number;
    risk_accepted: boolean;
    /** Nombre del mod → número de Workshop. */
    mods: Record<string, string>;
}

export interface WorkshopItem {
    id: string;
    title: string;
    file_size: number;
    time_updated: number;
    subscriptions: number;
}

export type ModSide = "Both" | "Client" | "Server" | "NoSync" | "Unknown";

export interface WorkshopInstallResult {
    installed: {
        info: { name: string; version: string; tml_version: string; side: ModSide; references: string[] };
        missing: string[];
        enabled: boolean;
    };
    required: WorkshopItem[];
}

export interface WorkshopUpdateResult {
    updated: string[];
    failed: string[];
    backup: string | null;
}

/** El nombre del tipo de server para mostrar (TShock, Oficial, tModLoader). */
export function terrariaTypeLabel(loader: string, t: (k: string) => string): string {
    if (loader === "TerrariaOfficial") return t("terraria.type_official");
    if (loader === "TModLoader") return "tModLoader";
    return loader;
}

/** Los ajustes de una instancia de Terraria, tal como van en `instance.json`. */
export interface TerrariaSettings {
    port: number;
    world_name: string;
    world_size: number;
    difficulty: number;
    max_players: number;
    password: string | null;
    motd: string;
    secure: boolean;
    // Ajustes avanzados del mundo (mismos nombres y reglas que en Rust).
    seed: string;
    world_evil: WorldEvil;
    special_seeds: string[];
    rollbacks_to_keep: number;
    journey_permissions: Record<string, number>;
    /** Permisos de Viaje en TShock por grupo (`guest`, `default`). Un grupo ausente no se toca. */
    tshock_journey: Record<string, string[]>;
}

export type WorldEvil = "random" | "corrupt" | "crimson";
export const WORLD_EVILS: readonly WorldEvil[] = ["random", "corrupt", "crimson"];

/** Semillas especiales (`seed_<clave>=1`), como `SPECIAL_SEEDS` en Rust. */
export const SPECIAL_SEEDS = [
    "celebration", "theconstant", "notthebees", "notraps",
    "fortheworthy", "remix", "drunk", "zenith", "skyblock",
] as const;

/** Las que el juego activa junto con Zenith (todas menos Skyblock), como en Rust. */
export const ZENITH_INCLUDES: readonly string[] = [
    "celebration", "theconstant", "notthebees", "notraps", "fortheworthy", "remix", "drunk",
];

/** Grupos de TShock que maneja el panel: invitados y registrados. */
export const TSHOCK_GROUPS = ["guest", "default"] as const;

/** Permisos `tshock.journey.<sufijo>`, como `TSHOCK_JOURNEY_PERMS` en Rust. */
export const TSHOCK_JOURNEY_PERMS = [
    "time.freeze", "time.set", "time.setspeed", "godmode", "wind.strength", "wind.freeze",
    "rain.strength", "rain.freeze", "placementrange", "setdifficulty", "biomespreadfreeze",
    "setspawnrate", "research",
] as const;

/** Poderes del modo Viaje, como `JOURNEY_POWERS` en Rust. 0 nadie, 1 anfitrión, 2 todos. */
export const JOURNEY_POWERS = [
    "time_setfrozen", "time_setdawn", "time_setnoon", "time_setdusk", "time_setmidnight",
    "godmode", "wind_setstrength", "rain_setstrength", "time_setspeed", "rain_setfrozen",
    "wind_setfrozen", "increaseplacementrange", "setdifficulty", "biomespread_setfrozen",
    "setspawnrate",
] as const;
export const JOURNEY_DEFAULT = 2;
export const MAX_ROLLBACKS = 20;

export const DEFAULT_SETTINGS: TerrariaSettings = {
    port: 7777,
    world_name: "Mundo",
    world_size: 1,
    difficulty: 0,
    max_players: 8,
    password: null,
    motd: "",
    secure: true,
    seed: "",
    world_evil: "random",
    special_seeds: [],
    rollbacks_to_keep: 2,
    journey_permissions: {},
    tshock_journey: {},
};

/** Tamaños de mundo (`autocreate`) y dificultades: valor → clave de traducción. */
export const WORLD_SIZES = [1, 2, 3] as const;
export const DIFFICULTIES = [0, 1, 2, 3] as const;

const RESERVED = new Set([
    "con", "prn", "aux", "nul",
    ...Array.from({ length: 9 }, (_, i) => `com${i + 1}`),
    ...Array.from({ length: 9 }, (_, i) => `lpt${i + 1}`),
]);

/** Igual que `is_valid_world_name` en Rust. */
export function isValidWorldName(name: string): boolean {
    return (
        name.length > 0 &&
        [...name].length <= 64 &&
        name.trim() === name &&
        /^[\p{L}\p{N} _-]+$/u.test(name) &&
        !RESERVED.has(name.toLowerCase())
    );
}

/** Sin saltos de línea ni caracteres de control, y no muy largo. */
export function isSafeText(s: string | null | undefined): boolean {
    // eslint-disable-next-line no-control-regex
    return !s || (s.length <= 128 && !/[\u0000-\u001f\u007f-\u009f]/.test(s));
}

export function isValidPort(p: number): boolean {
    return Number.isInteger(p) && p >= 1024 && p <= 65535;
}

export function isValidMaxPlayers(n: number): boolean {
    return Number.isInteger(n) && n >= 1 && n <= 255;
}

export function settingsProblems(s: TerrariaSettings): string[] {
    const p: string[] = [];
    if (!isValidWorldName(s.world_name)) p.push("world_name");
    if (!isValidMaxPlayers(s.max_players)) p.push("max_players");
    if (!isValidPort(s.port)) p.push("port");
    if (!isSafeText(s.password)) p.push("password");
    if (!isSafeText(s.motd)) p.push("motd");
    if (!isSafeText(s.seed) || [...(s.seed ?? "")].length > 64) p.push("seed");
    if (!Number.isInteger(s.rollbacks_to_keep) || s.rollbacks_to_keep < 0 || s.rollbacks_to_keep > MAX_ROLLBACKS) p.push("rollbacks_to_keep");
    return p;
}

/**
 * Íconos pixel-art propios de Terraria (`scripts/generar-iconos-terraria.py`),
 * en `static/Transparent-Images/terraria_*.png` como los de Minecraft (el
 * backend solo acepta esa carpeta, `security::is_valid_icon`). La lista sale
 * de `icons.json`: al generar íconos nuevos no hay que tocar este archivo.
 */
export const TERRARIA_ICONS = iconList.filter((name) => name.startsWith("terraria_"));

/** Un ícono de Terraria al azar, para una instancia nueva. */
export function randomTerrariaIcon(): string {
    return `/Transparent-Images/${TERRARIA_ICONS[Math.floor(Math.random() * TERRARIA_ICONS.length)]}`;
}
