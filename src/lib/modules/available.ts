// Módulos opcionales incluidos en este build (ver src-tauri/src/modules/mod.rs).
// La UI de cada módulo se muestra solo si el backend lo trae compilado.
import { invoke } from "@tauri-apps/api/core";

let cache: Promise<string[]> | null = null;

export function availableModules(): Promise<string[]> {
    cache ??= invoke<string[]>("available_modules").catch(() => []);
    return cache;
}

export async function isModuleAvailable(id: string): Promise<boolean> {
    return (await availableModules()).includes(id);
}
