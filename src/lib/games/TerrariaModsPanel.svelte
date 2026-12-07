<script lang="ts">
    // Mods de tModLoader (pestaña propia). Etapa 5.3 (D-T6): el dueño pone
    // los .tmod en la carpeta y aquí elige cuáles están activos
    // (`enabled.json`, games/terraria/mods.rs). Etapa 5.4 (D-T7 a D-T10):
    // pegar el enlace de Workshop y el panel lo baja con SteamCMD
    // (games/terraria/workshop.rs y steamcmd.rs).
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import { _ } from "svelte-i18n";
    import { get } from "svelte/store";
    import { toast } from "$lib/runes/toast.svelte";
    import type { TmlMod, WorkshopInstallResult, WorkshopItem, WorkshopStatus, WorkshopUpdateResult } from "./terraria";

    interface Props {
        instanceId: string;
        isServerRunning: boolean;
    }

    let { instanceId, isServerRunning }: Props = $props();

    let mods = $state<TmlMod[] | null>(null);
    let status = $state<WorkshopStatus | null>(null);
    let saving = $state(false);

    // Workshop
    let link = $state("");
    let item = $state<WorkshopItem | null>(null);
    let riskChecked = $state(false);
    let busy = $state<"" | "check" | "install" | "update">("");
    let result = $state<WorkshopInstallResult | null>(null);
    let update = $state<WorkshopUpdateResult | null>(null);

    const t = (key: string, values?: Record<string, string | number>) => get(_)(key, values ? { values } : undefined);

    /** Los errores con código se traducen; los demás se muestran tal cual. */
    function errorText(e: unknown): string {
        const s = String(e);
        if (s.includes("WORKSHOP_BAD_LINK")) return t("terraria.ws_bad_link");
        if (s.includes("WORKSHOP_RISK_NOT_ACCEPTED")) return t("terraria.ws_risk_needed");
        const taken = s.match(/WORKSHOP_NAME_TAKEN:([A-Za-z0-9_]{1,64})/);
        if (taken) return t("terraria.ws_name_taken", { name: taken[1] });
        return s;
    }

    async function load() {
        try {
            mods = await invoke<TmlMod[]>("list_tml_mods", { instanceId });
            status = await invoke<WorkshopStatus>("tml_workshop_status", { instanceId });
        } catch (e) {
            mods ??= [];
            toast.error(String(e));
        }
    }

    onMount(load);

    async function toggle(name: string, on: boolean) {
        if (!mods) return;
        const enabled = mods.filter((m) => (m.name === name ? on : m.enabled)).map((m) => m.name);
        saving = true;
        try {
            await invoke("set_tml_mods", { instanceId, enabled });
            await load();
        } catch (e) {
            toast.error(t("terraria.mods_save_error") + e);
            await load();
        } finally {
            saving = false;
        }
    }

    async function openFolder() {
        try {
            await invoke("open_tml_mods_folder", { instanceId });
        } catch (e) {
            toast.error(String(e));
        }
    }

    async function check() {
        busy = "check";
        item = null;
        result = null;
        try {
            item = await invoke<WorkshopItem>("tml_workshop_details", { input: link });
        } catch (e) {
            toast.error(errorText(e));
        } finally {
            busy = "";
        }
    }

    async function install(input: string) {
        busy = "install";
        try {
            result = await invoke<WorkshopInstallResult>("tml_workshop_install", {
                instanceId,
                input,
                acceptRisk: riskChecked,
            });
            item = null;
            link = "";
        } catch (e) {
            toast.error(errorText(e));
        } finally {
            busy = "";
            await load();
        }
    }

    async function checkUpdates() {
        busy = "update";
        update = null;
        try {
            update = await invoke<WorkshopUpdateResult>("tml_workshop_update", { instanceId });
        } catch (e) {
            toast.error(errorText(e));
        } finally {
            busy = "";
            await load();
        }
    }

    let canInstall = $derived(!!item && busy === "" && (!!status?.risk_accepted || riskChecked));
    let workshopCount = $derived(Object.keys(status?.mods ?? {}).length);
    const mb = (bytes: number) => (bytes / 1024 / 1024).toFixed(1);
    const date = (secs: number) => new Date(secs * 1000).toLocaleDateString();
</script>

<div class="space-y-4">
    <!-- Aviso de riesgo (pedido de Luis, 2026-12-04): siempre a la vista. -->
    <div class="rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 space-y-1">
        <p class="text-xs font-bold text-amber-300">⚠️ {$_("terraria.mods_disclaimer_title")}</p>
        <p class="text-[11px] text-amber-200/80">{$_("terraria.mods_disclaimer")}</p>
    </div>

    <!-- Agregar desde Workshop (5.4) -->
    <div class="rounded-xl border border-white/10 bg-white/5 p-4 space-y-3">
        <span class="text-sm font-bold text-white">{$_("terraria.ws_title")}</span>
        <div class="flex gap-2">
            <input type="text" bind:value={link} placeholder={$_("terraria.ws_placeholder")} disabled={busy !== ""}
                onkeydown={(e) => e.key === "Enter" && link.trim() && check()}
                class="flex-1 bg-black/20 border border-zinc-700 rounded-lg px-3 py-2 text-zinc-300 text-sm focus:outline-none focus:border-green-500/50 disabled:opacity-50" />
            <button type="button" onclick={check} disabled={busy !== "" || !link.trim()}
                class="px-4 py-2 rounded-lg text-xs font-bold text-zinc-200 bg-white/10 hover:bg-white/15 disabled:opacity-50 transition-colors">
                {$_("terraria.ws_check")}
            </button>
        </div>

        {#if item}
            <div class="rounded-lg border border-white/10 bg-black/20 p-3 space-y-2">
                <p class="text-sm font-bold text-white">{item.title}</p>
                <p class="text-[11px] text-zinc-400">
                    {$_("terraria.ws_subs", { values: { n: item.subscriptions.toLocaleString() } })} ·
                    {$_("terraria.ws_updated", { values: { date: date(item.time_updated) } })} ·
                    {$_("terraria.ws_size", { values: { mb: mb(item.file_size) } })}
                </p>
                {#if status && !status.steamcmd_installed}
                    <p class="text-[11px] text-zinc-500">{$_("terraria.ws_first_steamcmd", { values: { mb: status.steamcmd_first_mb } })}</p>
                {/if}
                {#if status && !status.risk_accepted}
                    <label class="flex items-start gap-2 text-xs text-amber-200/90">
                        <input type="checkbox" class="mt-0.5" bind:checked={riskChecked} />
                        <span>{$_("terraria.ws_risk_accept")}</span>
                    </label>
                {/if}
                <button type="button" onclick={() => item && install(item.id)} disabled={!canInstall}
                    class="px-4 py-2 rounded-lg text-xs font-bold text-white bg-green-600/80 hover:bg-green-600 disabled:opacity-40 transition-colors">
                    {$_("terraria.ws_install")}
                </button>
            </div>
        {/if}

        {#if busy === "install"}
            <p class="text-xs text-zinc-400 animate-pulse">{$_("terraria.ws_installing")}</p>
        {/if}

        {#if result}
            {@const r = result.installed}
            <div class="rounded-lg border border-white/10 bg-black/20 p-3 space-y-1 text-xs">
                <p class="text-green-400 font-bold">{$_("terraria.ws_installed", { values: { name: r.info.name, version: r.info.version } })}</p>
                {#if r.enabled}<p class="text-zinc-300">{$_("terraria.ws_enabled")}</p>{/if}
                {#if r.info.side === "Client"}<p class="text-amber-300/90">{$_("terraria.ws_client_only")}</p>{/if}
                {#if r.info.side === "Unknown"}<p class="text-amber-300/90">{$_("terraria.ws_side_unknown")}</p>{/if}
                {#if r.missing.length}
                    <p class="text-amber-300/90">{$_("terraria.ws_missing", { values: { list: r.missing.join(", ") } })}</p>
                    <div class="flex flex-wrap gap-2 pt-1">
                        {#each result.required as req (req.id)}
                            <button type="button" onclick={() => install(req.id)} disabled={busy !== ""}
                                class="px-3 py-1.5 rounded-lg text-xs font-bold text-white bg-white/10 hover:bg-white/15 disabled:opacity-50">
                                {$_("terraria.ws_get_also", { values: { title: req.title } })}
                            </button>
                        {/each}
                    </div>
                {/if}
            </div>
        {/if}
    </div>

    <!-- Lo que hay en la carpeta (5.3) -->
    <div class="rounded-xl border border-white/10 bg-white/5 p-4 space-y-3">
        <div class="flex items-center justify-between gap-2">
            <span class="text-sm font-bold text-white">{$_("terraria.mods_title")}</span>
            <div class="flex gap-2">
                <button type="button" onclick={load}
                    class="px-3 py-1.5 rounded-lg text-xs font-bold text-zinc-400 hover:text-white bg-white/5 hover:bg-white/10 transition-colors">
                    {$_("terraria.mods_refresh")}
                </button>
                {#if workshopCount > 0}
                    <button type="button" onclick={checkUpdates} disabled={busy !== "" || isServerRunning}
                        title={isServerRunning ? $_("terraria.ws_update_stop") : ""}
                        class="px-3 py-1.5 rounded-lg text-xs font-bold text-zinc-300 hover:text-white bg-white/10 hover:bg-white/15 disabled:opacity-40 transition-colors">
                        {$_("terraria.ws_update")}
                    </button>
                {/if}
                <button type="button" onclick={openFolder}
                    class="px-3 py-1.5 rounded-lg text-xs font-bold text-zinc-300 hover:text-white bg-white/10 hover:bg-white/15 transition-colors">
                    {$_("terraria.mods_open_folder")}
                </button>
            </div>
        </div>
        <p class="text-[11px] text-zinc-500">{$_("terraria.mods_note")}</p>

        {#if busy === "update"}
            <p class="text-xs text-zinc-400 animate-pulse">{$_("terraria.ws_updating")}</p>
        {/if}
        {#if update}
            <div class="text-xs space-y-1">
                {#if update.updated.length}
                    <p class="text-green-400">{$_("terraria.ws_updated_list", { values: { list: update.updated.join(", "), backup: update.backup ?? "-" } })}</p>
                {:else if !update.failed.length}
                    <p class="text-zinc-400">{$_("terraria.ws_up_to_date")}</p>
                {/if}
                {#if update.failed.length}
                    <p class="text-red-400">{$_("terraria.ws_failed", { values: { list: update.failed.join(" · ") } })}</p>
                {/if}
            </div>
        {/if}

        {#if mods === null}
            <p class="text-xs text-zinc-500">…</p>
        {:else if mods.length === 0}
            <p class="text-xs text-zinc-400">{$_("terraria.mods_empty")}</p>
        {:else}
            <div class="space-y-1">
                {#each mods as m (m.name)}
                    <label class="flex items-center gap-2 text-sm text-zinc-300 rounded-lg px-2 py-1.5 hover:bg-white/5">
                        <input type="checkbox" checked={m.enabled} disabled={saving}
                            onchange={(e) => toggle(m.name, e.currentTarget.checked)} />
                        <span class="font-mono text-xs">{m.name}</span>
                        {#if status?.mods[m.name]}
                            <span class="text-[10px] px-1.5 py-0.5 rounded bg-sky-500/15 text-sky-300">{$_("terraria.ws_tag")}</span>
                        {/if}
                    </label>
                {/each}
            </div>
            {#if isServerRunning}
                <p class="text-[11px] text-amber-400/90">{$_("terraria.mods_next_start")}</p>
            {/if}
        {/if}
    </div>
</div>
