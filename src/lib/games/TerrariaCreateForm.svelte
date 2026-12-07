<script lang="ts">
    // "Crear instancia · Terraria" (diseño aprobado por Luis,
    // docs/TERRARIA_SERVIDOR.md §8). Tres tipos de server: TShock, el oficial
    // de Re-Logic (etapa 5.1) y tModLoader (etapa 5.3, docs/TERRARIA_TIPOS.md).
    // El backend baja todo
    // verificado y avisa el avance por `install-progress`
    // (games/terraria/install.rs).
    import { invoke } from "@tauri-apps/api/core";
    import { listen } from "@tauri-apps/api/event";
    import { onMount } from "svelte";
    import { _ } from "svelte-i18n";
    import { get } from "svelte/store";
    import { toast } from "$lib/runes/toast.svelte";
    import DotnetBadge from "./DotnetBadge.svelte";
    import TerrariaWorldAdvanced from "./TerrariaWorldAdvanced.svelte";
    import IconPicker from "$lib/components/modals/IconPicker.svelte";
    import {
        DEFAULT_SETTINGS,
        DIFFICULTIES,
        WORLD_SIZES,
        settingsProblems,
        randomTerrariaIcon,
        type TerrariaInfo,
        type TerrariaSettings,
    } from "./terraria";

    interface Props {
        installing?: boolean;
        oncancel: () => void;
        ondone: (id: string) => void;
    }

    let { installing = $bindable(false), oncancel, ondone }: Props = $props();

    // Ícono: uno de Terraria al azar; se puede cambiar como en Minecraft.
    let icon = $state(randomTerrariaIcon());
    let showIconPicker = $state(false);

    let info = $state<TerrariaInfo | null>(null);
    /** El tipo de server (el motor de la instancia). */
    let engine = $state<"TShock" | "TerrariaOfficial" | "TModLoader">("TShock");
    let official = $derived(engine === "TerrariaOfficial");
    let tml = $derived(engine === "TModLoader");
    // El oficial se crea siempre con la versión más nueva: Steam actualiza
    // el juego solo y no deja volver a versiones recientes (etapa 5.2).
    let version = $derived(
        official ? info?.official_version : tml ? info?.tmodloader_terraria_version : info?.terraria_version,
    );
    let name = $state("");
    let s = $state<TerrariaSettings>({ ...DEFAULT_SETTINGS });
    let password = $state("");
    let showPassword = $state(false);
    let progress = $state(0);
    let stepText = $state("");

    onMount(() => {
        invoke<TerrariaInfo>("get_terraria_info")
            .then((i) => (info = i))
            .catch(console.error);
    });

    let problems = $derived(settingsProblems({ ...s, password }));
    let canCreate = $derived(name.trim().length > 0 && problems.length === 0 && !installing);

    const mb = (b: number) => (b / 1024 / 1024).toFixed(1);

    async function create() {
        if (!canCreate) return;
        installing = true;
        progress = 0;
        stepText = get(_)("terraria.step_preparing");

        let createdId: string | null = null;
        let finished = false;
        let unlisten: (() => void) | null = null;
        try {
            unlisten = await listen<any>("install-progress", (event) => {
                const p = event.payload;
                if (finished || (createdId && p.id !== createdId)) return;
                const step: string = p.step ?? "";
                if (step === "Done") {
                    finished = true;
                    unlisten?.();
                    progress = 100;
                    stepText = get(_)("terraria.step_done");
                    setTimeout(() => ondone(p.id), 500);
                } else if (step.startsWith("Error")) {
                    finished = true;
                    unlisten?.();
                    installing = false;
                    toast.error(get(_)("terraria.install_error") + step.replace(/^Error:\s*/, ""));
                } else {
                    progress = p.progress ?? progress;
                    // "Downloading .NET 10.0.15..." → qué y cuánto.
                    const what = step.replace(/^(Downloading|Verifying|Extracting)\s+/, "").replace(/\.\.\.$/, "");
                    if (step.startsWith("Downloading") && p.total_size) {
                        stepText = get(_)("terraria.step_downloading", {
                            values: { what, done: mb(p.downloaded), total: mb(p.total_size) },
                        });
                    } else if (step.startsWith("Verifying")) {
                        stepText = get(_)("terraria.step_verifying", { values: { what } });
                    } else if (step.startsWith("Extracting")) {
                        stepText = get(_)("terraria.step_extracting", { values: { what } });
                    }
                }
            });

            createdId = await invoke<string>("create_terraria_instance", {
                name: name.trim(),
                icon,
                // tModLoader: sin semillas especiales ni "mal" (no se muestran, §8 de TERRARIA_TIPOS).
                settings: { ...s, password: password || null, ...(tml ? { special_seeds: [], world_evil: "random" } : {}) },
                engine,
            });
        } catch (e) {
            unlisten?.();
            installing = false;
            toast.error(get(_)("terraria.create_error") + e);
        }
    }
</script>

<div class="p-6 space-y-5 overflow-y-auto">
    {#if installing}
        <div class="space-y-3 py-6">
            <div class="flex items-center justify-between text-sm">
                <span class="text-zinc-300 font-medium truncate">{stepText}</span>
                <span class="text-zinc-400 font-mono text-xs">{progress}%</span>
            </div>
            <div class="h-2 bg-zinc-800 rounded-full overflow-hidden">
                <div class="h-full bg-green-500 transition-all duration-300" style="width: {progress}%"></div>
            </div>
            <p class="text-xs text-zinc-500">{$_("terraria.install_note")}</p>
        </div>
    {:else}
        <!-- Ícono + nombre (como en Minecraft) -->
        <div class="flex gap-4">
            <button
                type="button"
                class="w-24 h-24 flex-shrink-0 rounded-2xl bg-zinc-800 border-2 border-dashed border-zinc-700 flex items-center justify-center relative overflow-hidden group cursor-pointer hover:border-zinc-500 transition-colors"
                onclick={() => (showIconPicker = true)}
                aria-label={$_("icon_picker.aria_label_select")}
            >
                <img src={icon} alt="" class="w-14 h-14 object-contain drop-shadow-md" />
                <div class="absolute inset-0 bg-black/60 hidden group-hover:flex items-center justify-center backdrop-blur-[1px] pointer-events-none">
                    <span class="text-xs text-white font-medium">{$_("create_instance.edit_icon")}</span>
                </div>
            </button>
            <div class="flex-1 space-y-1.5 pt-1">
                <label class="text-xs font-bold text-white tracking-wider" for="t-name">{$_("create_instance.label_name")}</label>
                <input
                    id="t-name"
                    type="text"
                    bind:value={name}
                    maxlength="30"
                    autocomplete="off"
                    placeholder={$_("create_instance.placeholder_name")}
                    class="w-full bg-black/20 border border-zinc-700 rounded-lg px-3 py-2.5 text-zinc-300 placeholder-zinc-600 focus:outline-none focus:border-green-500/50 focus:ring-1 focus:ring-green-500/50 transition-all font-bold text-base tracking-wide"
                />
            </div>
        </div>

        <!-- Tipo de server y versión (docs/TERRARIA_TIPOS.md) -->
        <div class="space-y-1.5">
            <span class="text-xs font-bold text-white tracking-wider">{$_("terraria.type")}</span>
            <div class="grid grid-cols-3 gap-2">
                {#each [{ id: "TShock", label: `TShock ${info?.tshock_version ?? ""}`, desc: "terraria.type_tshock_desc", ver: info?.terraria_version }, { id: "TerrariaOfficial", label: $_("terraria.type_official"), desc: "terraria.type_official_desc", ver: info?.official_version }, { id: "TModLoader", label: `tModLoader ${info?.tmodloader_version ?? ""}`, desc: "terraria.type_tml_desc", ver: info?.tmodloader_terraria_version }] as opt (opt.id)}
                    <button type="button" onclick={() => (engine = opt.id as typeof engine)} aria-pressed={engine === opt.id}
                        class="text-left rounded-lg border px-3 py-2 transition-colors {engine === opt.id ? 'border-green-500/60 bg-green-500/10' : 'border-zinc-800 bg-black/20 hover:bg-white/5'}">
                        <span class="block text-sm font-bold text-white">{opt.label}</span>
                        <span class="block text-[11px] text-zinc-400">Terraria {opt.ver ?? "…"}</span>
                        <span class="block text-[11px] text-zinc-500 mt-0.5">{$_(opt.desc)}</span>
                    </button>
                {/each}
            </div>
        </div>
        <div class="rounded-lg border border-zinc-800 bg-black/20 px-3 py-2.5 space-y-1.5">
            <div class="flex items-center justify-between gap-2">
                <p class="text-xs text-zinc-300">
                    {tml
                        ? $_("terraria.tml_version_note")
                        : $_("terraria.version_note", { values: { version: version ?? "…" } })}
                </p>
                {#if tml && info}
                    <span class="inline-flex px-2 py-0.5 rounded-md text-[11px] font-bold border bg-white/5 text-zinc-400 border-white/10">.NET {info.tmodloader_dotnet_version}</span>
                {:else if !official}
                    <DotnetBadge {info} />
                {/if}
            </div>
            {#if tml && info}
                <p class="text-[11px] text-amber-400/90">{$_("terraria.tml_dotnet_eol", { values: { version: info.tmodloader_dotnet_version } })}</p>
                <p class="text-[11px] text-zinc-500">{$_("terraria.tml_notes", { values: { version: info.tmodloader_terraria_version } })}</p>
            {:else if official}
                <p class="text-[11px] text-amber-400/90">{$_("terraria.official_no_hash")}</p>
                {#if info && !info.xna_installed}
                    <p class="text-[11px] text-amber-400">{$_("terraria.xna_missing")}</p>
                {/if}
            {:else if info && !info.dotnet_installed}
                <p class="text-xs text-zinc-500">{$_("terraria.dotnet_will_download", { values: { version: info.dotnet.version } })}</p>
            {/if}
        </div>

        <!-- Mundo -->
        <div class="space-y-3">
            <span class="text-xs font-bold text-white tracking-wider">{$_("terraria.world")}</span>
            <div class="space-y-1.5">
                <label class="text-xs text-zinc-400" for="t-world">{$_("terraria.world_name")}</label>
                <input
                    id="t-world"
                    type="text"
                    bind:value={s.world_name}
                    maxlength="64"
                    autocomplete="off"
                    class="w-full bg-black/20 border rounded-lg px-3 py-2 text-zinc-300 focus:outline-none transition-all text-sm {problems.includes('world_name')
                        ? 'border-red-500/60'
                        : 'border-zinc-700 focus:border-green-500/50'}"
                />
                {#if problems.includes("world_name")}
                    <p class="text-[11px] text-red-400">{$_("terraria.world_name_invalid")}</p>
                {/if}
            </div>
            <div class="grid grid-cols-2 gap-3">
                <div class="space-y-1.5">
                    <label class="text-xs text-zinc-400" for="t-size">{$_("terraria.world_size")}</label>
                    <select id="t-size" bind:value={s.world_size} class="w-full bg-black/20 border border-zinc-700 rounded-lg px-2 py-2 text-zinc-300 text-sm focus:outline-none focus:border-green-500/50">
                        {#each WORLD_SIZES as v}
                            <option value={v}>{$_(`terraria.size_${v}`)}</option>
                        {/each}
                    </select>
                </div>
                <div class="space-y-1.5">
                    <label class="text-xs text-zinc-400" for="t-diff">{$_("terraria.difficulty")}</label>
                    <select id="t-diff" bind:value={s.difficulty} class="w-full bg-black/20 border border-zinc-700 rounded-lg px-2 py-2 text-zinc-300 text-sm focus:outline-none focus:border-green-500/50">
                        {#each DIFFICULTIES as v}
                            <option value={v}>{$_(`terraria.difficulty_${v}`)}</option>
                        {/each}
                    </select>
                </div>
            </div>
        </div>

        <!-- Jugadores, puerto, contraseña -->
        <div class="grid grid-cols-2 gap-3">
            <div class="space-y-1.5">
                <label class="text-xs text-zinc-400" for="t-players">{$_("terraria.max_players")}</label>
                <input id="t-players" type="number" min="1" max="255" bind:value={s.max_players}
                    class="w-full bg-black/20 border rounded-lg px-3 py-2 text-zinc-300 text-sm focus:outline-none {problems.includes('max_players') ? 'border-red-500/60' : 'border-zinc-700 focus:border-green-500/50'}" />
            </div>
            <div class="space-y-1.5">
                <label class="text-xs text-zinc-400" for="t-port">{$_("terraria.port")}</label>
                <input id="t-port" type="number" min="1024" max="65535" bind:value={s.port}
                    class="w-full bg-black/20 border rounded-lg px-3 py-2 text-zinc-300 text-sm focus:outline-none {problems.includes('port') ? 'border-red-500/60' : 'border-zinc-700 focus:border-green-500/50'}" />
            </div>
        </div>
        <div class="space-y-1.5">
            <label class="text-xs text-zinc-400" for="t-pass">{$_("terraria.password")}</label>
            <div class="flex gap-2">
                <input
                    id="t-pass"
                    type={showPassword ? "text" : "password"}
                    bind:value={password}
                    maxlength="128"
                    autocomplete="new-password"
                    placeholder={$_("terraria.password_placeholder")}
                    class="flex-1 bg-black/20 border rounded-lg px-3 py-2 text-zinc-300 text-sm placeholder-zinc-600 focus:outline-none {problems.includes('password') ? 'border-red-500/60' : 'border-zinc-700 focus:border-green-500/50'}"
                />
                <button type="button" onclick={() => (showPassword = !showPassword)}
                    class="px-3 rounded-lg text-xs font-bold text-zinc-400 hover:text-white bg-white/5 hover:bg-white/10 transition-colors">
                    {showPassword ? $_("terraria.hide") : $_("terraria.show")}
                </button>
            </div>
            <p class="text-[11px] text-zinc-500">{$_("terraria.password_note")}</p>
        </div>

        <!-- Ajustes avanzados del mundo -->
        <TerrariaWorldAdvanced bind:s {problems} {official} {tml} />

        <!-- Más opciones del server (siempre a la vista, como pidió Luis) -->
        <div class="space-y-3">
            <span class="text-xs font-bold text-white tracking-wider">{$_("terraria.advanced")}</span>
                <div class="space-y-3">
                    <div class="space-y-1.5">
                        <label class="text-xs text-zinc-400" for="t-motd">{$_("terraria.motd")}</label>
                        <input id="t-motd" type="text" bind:value={s.motd} maxlength="128"
                            class="w-full bg-black/20 border border-zinc-700 rounded-lg px-3 py-2 text-zinc-300 text-sm focus:outline-none focus:border-green-500/50" />
                    </div>
                    <label class="flex items-start gap-2 text-sm text-zinc-300">
                        <input type="checkbox" bind:checked={s.secure} class="mt-0.5" />
                        <span>{$_("terraria.secure")}<span class="block text-[11px] text-zinc-500">{$_("terraria.secure_note")}</span></span>
                    </label>
                </div>
        </div>
    {/if}
</div>

<div class="flex items-center justify-end gap-2 px-6 py-4 border-t border-zinc-800/50">
    <button type="button" onclick={oncancel} disabled={installing}
        class="px-4 py-2 rounded-lg text-sm font-bold text-zinc-400 hover:text-white hover:bg-zinc-800/50 transition-colors disabled:opacity-40">
        {$_("create_instance.btn_cancel")}
    </button>
    <button type="button" onclick={create} disabled={!canCreate}
        class="px-6 py-2 rounded-lg text-sm font-bold bg-green-600 hover:bg-green-500 text-white shadow-lg shadow-green-900/20 transition-all active:scale-95 disabled:opacity-40 disabled:hover:bg-green-600 disabled:active:scale-100">
        {$_("terraria.btn_create")}
    </button>
</div>

{#if showIconPicker}
    <IconPicker
        game="terraria"
        onselect={(i: string) => {
            icon = i;
            showIconPicker = false;
        }}
        onclose={() => (showIconPicker = false)}
    />
{/if}
