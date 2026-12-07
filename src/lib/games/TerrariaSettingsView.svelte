<script lang="ts">
    // Pestaña "Ajustes" de una instancia de Terraria (etapa 4.3). Lo guardado
    // va a `instance.json`; el backend regenera `serverconfig.txt` en cada
    // arranque (games/terraria/mod.rs). Con el server corriendo no se edita.
    import { invoke } from "@tauri-apps/api/core";
    import { listen } from "@tauri-apps/api/event";
    import { save } from "@tauri-apps/plugin-dialog";
    import { onMount, untrack } from "svelte";
    import { _ } from "svelte-i18n";
    import { get } from "svelte/store";
    import { appState, type Instance } from "$lib/runes/store.svelte";
    import { toast } from "$lib/runes/toast.svelte";
    import DotnetBadge from "./DotnetBadge.svelte";
    import TerrariaWorldAdvanced from "./TerrariaWorldAdvanced.svelte";
    import TerrariaTshockJourney from "./TerrariaTshockJourney.svelte";
    import TerrariaVersionPanel from "./TerrariaVersionPanel.svelte";
    import AgentBridgeInstanceAccess from "$lib/modules/agent-bridge/AgentBridgeInstanceAccess.svelte";
    import { DEFAULT_SETTINGS, settingsProblems, type TerrariaInfo, type TerrariaSettings } from "./terraria";

    interface Props {
        instance: Instance;
        isServerRunning: boolean;
        isDirty?: boolean;
    }

    let { instance, isServerRunning, isDirty = $bindable(false) }: Props = $props();

    function fromInstance(): TerrariaSettings {
        return { ...DEFAULT_SETTINGS, ...((instance.settings as unknown as Partial<TerrariaSettings>) ?? {}) };
    }

    let original = $state<TerrariaSettings>(fromInstance());
    let s = $state<TerrariaSettings>(fromInstance());
    let password = $state(fromInstance().password ?? "");
    let showPassword = $state(false);
    let saving = $state(false);
    let info = $state<TerrariaInfo | null>(null);
    /** Server oficial de Re-Logic (sin TShock: sin .NET ni permisos por grupo). */
    let official = $derived(instance.loader === "TerrariaOfficial");
    let tml = $derived(instance.loader === "TModLoader");

    // Si se elige otra instancia con la pestaña abierta, recargar sus ajustes.
    let loadedId = untrack(() => instance.id);
    $effect(() => {
        if (instance.id !== loadedId) {
            loadedId = instance.id;
            original = fromInstance();
            s = fromInstance();
            password = original.password ?? "";
            showPassword = false;
        }
    });

    onMount(() => {
        invoke<TerrariaInfo>("get_terraria_info").then((i) => (info = i)).catch(console.error);
    });

    let problems = $derived(settingsProblems({ ...s, password }));
    let dirty = $derived(
        s.max_players !== original.max_players ||
            s.port !== original.port ||
            s.motd !== original.motd ||
            s.secure !== original.secure ||
            s.rollbacks_to_keep !== original.rollbacks_to_keep ||
            JSON.stringify(s.journey_permissions) !== JSON.stringify(original.journey_permissions) ||
            password !== (original.password ?? ""),
    );
    $effect(() => {
        isDirty = dirty;
    });

    function discard() {
        s = { ...original };
        password = original.password ?? "";
    }

    // Exportar: siempre completa (con instance.json; sin él, importar la
    // tomaría como Minecraft). El backend nunca incluye el código de setup.
    let isExporting = $state(false);
    let exportProgress = $state(0);

    async function exportInstance() {
        const t = get(_);
        const dest = await save({
            defaultPath: `${instance.name.replace(/[^a-zA-Z0-9_\- ]/g, "")}.zip`,
            filters: [{ name: "ZIP", extensions: ["zip"] }],
        });
        if (!dest) return;
        isExporting = true;
        exportProgress = 0;
        const unlisten = await listen<any>("export-progress", (e) => (exportProgress = e.payload.progress));
        try {
            await invoke("export_instance", { id: instance.id, destination: dest, includeMetadata: true });
            toast.success(t("instance_settings.toast_export_success"));
        } catch (e) {
            toast.error(t("instance_settings.toast_export_error") + e);
        } finally {
            unlisten();
            isExporting = false;
        }
    }

    async function saveSettings() {
        if (problems.length > 0 || isServerRunning) return;
        saving = true;
        const settings = { ...s, password: password || null };
        try {
            await invoke("save_instance_settings", { instanceId: instance.id, settings });
            original = { ...settings };
            if (appState.selectedInstance?.id === instance.id) {
                appState.selectedInstance.settings = { ...settings } as any;
            }
            toast.success(get(_)("instance_settings.toast_save_success"));
        } catch (e) {
            toast.error(get(_)("instance_settings.toast_save_error") + e);
        } finally {
            saving = false;
        }
    }
</script>

<div class="h-full overflow-y-auto px-8 py-6">
    <div class="max-w-2xl space-y-6">
        {#if isServerRunning}
            <div class="rounded-lg border border-yellow-500/30 bg-yellow-500/10 px-4 py-3 text-sm text-yellow-200">
                <p class="font-bold">{$_("instance_settings.running_title")}</p>
                <p class="text-yellow-200/80">{$_("instance_settings.running_desc")}</p>
            </div>
        {/if}

        <!-- Servidor -->
        <div class="rounded-xl border border-white/10 bg-white/5 p-4 space-y-2">
            <div class="flex items-center justify-between gap-2">
                {#if official}
                    <span class="text-sm font-bold text-white">{$_("terraria.type_official")} · Terraria {instance.version}</span>
                {:else if tml}
                    <span class="text-sm font-bold text-white">tModLoader {instance.build ?? info?.tmodloader_version ?? ""} · Terraria {instance.version}</span>
                    {#if info}
                        <span class="inline-flex px-2 py-0.5 rounded-md text-[11px] font-bold border bg-white/5 text-zinc-400 border-white/10">.NET {info.tmodloader_dotnet_version}</span>
                    {/if}
                {:else}
                    <span class="text-sm font-bold text-white">TShock {instance.build ?? info?.tshock_version ?? ""} · Terraria {instance.version}</span>
                    <DotnetBadge {info} />
                {/if}
            </div>
            <p class="text-xs text-zinc-400">
                {tml ? $_("terraria.tml_version_note") : $_("terraria.version_note", { values: { version: instance.version } })}
            </p>
            {#if official && info && !info.xna_installed}
                <p class="text-[11px] text-amber-400">{$_("terraria.xna_missing")}</p>
            {/if}
        </div>

        <!-- Versión del oficial y copias de los mundos (etapa 5.2) -->
        <TerrariaVersionPanel {instance} {info} {isServerRunning} {official} />

        <!-- Mundo (solo lectura) -->
        <div class="space-y-2">
            <span class="text-xs font-bold text-white tracking-wider">{$_("terraria.world")}</span>
            <div class="grid grid-cols-3 gap-3 text-sm">
                <div class="rounded-lg bg-black/20 border border-zinc-800 px-3 py-2">
                    <span class="block text-[11px] text-zinc-500">{$_("terraria.world_name")}</span>
                    <span class="text-zinc-200 font-bold truncate block">{original.world_name}</span>
                </div>
                <div class="rounded-lg bg-black/20 border border-zinc-800 px-3 py-2">
                    <span class="block text-[11px] text-zinc-500">{$_("terraria.world_size")}</span>
                    <span class="text-zinc-200">{$_(`terraria.size_${original.world_size}`)}</span>
                </div>
                <div class="rounded-lg bg-black/20 border border-zinc-800 px-3 py-2">
                    <span class="block text-[11px] text-zinc-500">{$_("terraria.difficulty")}</span>
                    <span class="text-zinc-200">{$_(`terraria.difficulty_${original.difficulty}`)}</span>
                </div>
            </div>
            <p class="text-[11px] text-zinc-500">{$_("terraria.world_fixed_note")}</p>
        </div>

        <!-- Editables -->
        <div class="grid grid-cols-2 gap-4">
            <div class="space-y-1.5">
                <label class="text-xs text-zinc-400" for="ts-players">{$_("terraria.max_players")}</label>
                <input id="ts-players" type="number" min="1" max="255" bind:value={s.max_players} disabled={isServerRunning}
                    class="w-full bg-black/20 border rounded-lg px-3 py-2 text-zinc-300 text-sm focus:outline-none disabled:opacity-50 {problems.includes('max_players') ? 'border-red-500/60' : 'border-zinc-700 focus:border-green-500/50'}" />
            </div>
            <div class="space-y-1.5">
                <label class="text-xs text-zinc-400" for="ts-port">{$_("terraria.port")}</label>
                <input id="ts-port" type="number" min="1024" max="65535" bind:value={s.port} disabled={isServerRunning}
                    class="w-full bg-black/20 border rounded-lg px-3 py-2 text-zinc-300 text-sm focus:outline-none disabled:opacity-50 {problems.includes('port') ? 'border-red-500/60' : 'border-zinc-700 focus:border-green-500/50'}" />
            </div>
        </div>
        <div class="space-y-1.5">
            <label class="text-xs text-zinc-400" for="ts-pass">{$_("terraria.password")}</label>
            <div class="flex gap-2">
                <input id="ts-pass" type={showPassword ? "text" : "password"} bind:value={password} maxlength="128"
                    autocomplete="new-password" disabled={isServerRunning} placeholder={$_("terraria.password_placeholder")}
                    class="flex-1 bg-black/20 border rounded-lg px-3 py-2 text-zinc-300 text-sm placeholder-zinc-600 focus:outline-none disabled:opacity-50 {problems.includes('password') ? 'border-red-500/60' : 'border-zinc-700 focus:border-green-500/50'}" />
                <button type="button" onclick={() => (showPassword = !showPassword)}
                    class="px-3 rounded-lg text-xs font-bold text-zinc-400 hover:text-white bg-white/5 hover:bg-white/10 transition-colors">
                    {showPassword ? $_("terraria.hide") : $_("terraria.show")}
                </button>
            </div>
            <p class="text-[11px] text-zinc-500">{$_("terraria.password_note")}</p>
        </div>
        <div class="space-y-1.5">
            <label class="text-xs text-zinc-400" for="ts-motd">{$_("terraria.motd")}</label>
            <input id="ts-motd" type="text" bind:value={s.motd} maxlength="128" disabled={isServerRunning}
                class="w-full bg-black/20 border rounded-lg px-3 py-2 text-zinc-300 text-sm focus:outline-none disabled:opacity-50 {problems.includes('motd') ? 'border-red-500/60' : 'border-zinc-700 focus:border-green-500/50'}" />
        </div>
        <label class="flex items-start gap-2 text-sm text-zinc-300">
            <input type="checkbox" bind:checked={s.secure} disabled={isServerRunning} class="mt-0.5" />
            <span>{$_("terraria.secure")}<span class="block text-[11px] text-zinc-500">{$_("terraria.secure_note")}</span></span>
        </label>

        <!-- Ajustes avanzados del mundo: lo de creación solo se muestra -->
        <TerrariaWorldAdvanced bind:s worldCreated={true} disabled={isServerRunning} {problems} {official} {tml} />

        <!-- Permisos de Viaje en TShock: se guardan aparte y valen en vivo. -->
        {#if original.difficulty === 3 && instance.loader === "TShock"}
            <TerrariaTshockJourney instanceId={instance.id} value={original.tshock_journey}
                onSaved={(next) => {
                    original = { ...original, tshock_journey: next };
                    s.tshock_journey = next;
                    if (appState.selectedInstance?.id === instance.id) {
                        (appState.selectedInstance.settings as any).tshock_journey = next;
                    }
                }} />
        {/if}

        {#if dirty}
            <div class="flex items-center justify-end gap-2 pt-2">
                <button type="button" onclick={discard} class="px-4 py-2 rounded-lg text-sm font-bold text-zinc-400 hover:text-white hover:bg-white/5">
                    {$_("instance_settings.btn_discard")}
                </button>
                <button type="button" onclick={saveSettings} disabled={saving || problems.length > 0 || isServerRunning}
                    class="px-6 py-2 rounded-lg text-sm font-bold bg-green-600 hover:bg-green-500 text-white disabled:opacity-40">
                    {$_("instance_settings.btn_save")}
                </button>
            </div>
        {/if}

        <!-- Control por IA (módulo opcional; se oculta solo si el build no lo trae). -->
        <AgentBridgeInstanceAccess instanceId={instance.id} />

        <!-- Exportar -->
        <div class="pt-6 border-t border-white/5 flex items-start justify-between gap-4">
            <div class="min-w-0">
                <h4 class="text-base font-bold text-white">{$_("instance_settings.export_title")}</h4>
                <p class="text-sm text-zinc-500 mt-0.5">{$_("terraria.export_desc")}</p>
                {#if isExporting}
                    <div class="mt-3 h-1.5 bg-zinc-800 rounded-full overflow-hidden w-64">
                        <div class="h-full bg-indigo-500 transition-all" style="width: {exportProgress}%"></div>
                    </div>
                {/if}
            </div>
            <button type="button" onclick={exportInstance} disabled={isExporting}
                class="px-4 py-2 rounded-lg text-sm font-bold bg-indigo-500/15 text-indigo-300 hover:bg-indigo-500/25 disabled:opacity-40 shrink-0">
                {isExporting ? $_("instance_settings.export_exporting") : $_("instance_settings.export_btn")}
            </button>
        </div>
    </div>
</div>
