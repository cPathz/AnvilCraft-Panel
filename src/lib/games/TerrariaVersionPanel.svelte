<script lang="ts">
    // Versión del server oficial y copias de los mundos (etapa 5.2 de
    // docs/TERRARIA_TIPOS.md). Solo se sube de versión, con una copia de los
    // mundos antes; para volver se restaura una copia. El backend vuelve a
    // revisar todo (games/terraria/versions.rs) y es el que decide.
    // Las copias (y las automáticas al detener, docs/COPIAS_MUNDOS.md) se
    // ven en los tres tipos; cambiar de versión, solo en el Oficial.
    import { invoke } from "@tauri-apps/api/core";
    import { _ } from "svelte-i18n";
    import { get } from "svelte/store";
    import type { Instance } from "$lib/runes/store.svelte";
    import { toast } from "$lib/runes/toast.svelte";
    import type { TerrariaInfo } from "./terraria";

    interface Props {
        instance: Instance;
        info: TerrariaInfo | null;
        isServerRunning: boolean;
        /** Server oficial: se puede cambiar de versión. */
        official: boolean;
    }

    let { instance, info, isServerRunning, official }: Props = $props();

    interface Backup {
        name: string;
        version: string;
        worlds: number;
        auto: boolean;
    }

    let backups = $state<Backup[]>([]);
    let busy = $state(false);
    /** Lo que espera confirmación: subir a una versión o restaurar una copia. */
    let confirming = $state<{ kind: "upgrade" | "restore"; value: string } | null>(null);

    let blocked = $derived(isServerRunning || instance.state !== "Stopped" || busy);
    /** Versiones más nuevas que la actual (la lista viene de la más nueva a la más vieja). */
    let newer = $derived.by(() => {
        const list = info?.official_versions ?? [];
        const i = list.indexOf(instance.version);
        return i === -1 ? [] : list.slice(0, i);
    });

    async function loadBackups() {
        try {
            backups = await invoke<Backup[]>("list_terraria_backups", { instanceId: instance.id });
        } catch (e) {
            console.error(e);
        }
    }

    // Recargar al cambiar de instancia o de estado (después de instalar).
    $effect(() => {
        void instance.id;
        void instance.state;
        loadBackups();
    });

    function stamp(name: string): string {
        // terraria-1.4.5.8-20261129-112205[-n][-auto] → 29/11/2026 11:22
        const m = name.match(/-(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})\d{2}(?:-\d+)?(?:-auto)?$/);
        return m ? `${m[3]}/${m[2]}/${m[1]} ${m[4]}:${m[5]} UTC` : name;
    }

    async function run() {
        if (!confirming || blocked) return;
        const { kind, value } = confirming;
        confirming = null;
        busy = true;
        const t = get(_);
        try {
            if (kind === "upgrade") {
                await invoke<string>("change_terraria_version", { instanceId: instance.id, version: value });
                toast.success(t("terraria.upgrade_started", { values: { version: value } }));
            } else {
                await invoke<string>("restore_terraria_backup", { instanceId: instance.id, backup: value });
                toast.success(t("terraria.restore_done"));
            }
        } catch (e) {
            toast.error(t("terraria.version_error") + e);
        } finally {
            busy = false;
            loadBackups();
        }
    }
</script>

<div class="rounded-xl border border-white/10 bg-white/5 p-4 space-y-3">
    <span class="text-xs font-bold text-white tracking-wider">{official ? $_("terraria.versions_title") : $_("terraria.backups_title")}</span>

    {#if !official}
        <!-- TShock y tModLoader: una sola versión, solo copias. -->
    {:else if newer.length > 0}
        <div class="space-y-2">
            {#each newer as v}
                <div class="flex items-center justify-between gap-3">
                    <p class="text-sm text-zinc-300">{$_("terraria.upgrade_available", { values: { version: v } })}</p>
                    <button type="button" disabled={blocked} onclick={() => (confirming = { kind: "upgrade", value: v })}
                        class="px-3 py-1.5 rounded-lg text-xs font-bold bg-green-600/80 hover:bg-green-500 text-white disabled:opacity-40 shrink-0">
                        {$_("terraria.upgrade_btn", { values: { version: v } })}
                    </button>
                </div>
            {/each}
            <p class="text-[11px] text-zinc-500">{$_("terraria.upgrade_note")}</p>
        </div>
    {:else}
        <p class="text-xs text-zinc-400">{$_("terraria.version_is_latest")}</p>
    {/if}

    {#if confirming}
        <div class="rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2.5 space-y-2">
            <p class="text-xs text-amber-200">
                {confirming.kind === "upgrade"
                    ? $_("terraria.upgrade_confirm", { values: { from: instance.version, to: confirming.value } })
                    : $_("terraria.restore_confirm")}
            </p>
            <div class="flex justify-end gap-2">
                <button type="button" onclick={() => (confirming = null)}
                    class="px-3 py-1.5 rounded-lg text-xs font-bold text-zinc-300 hover:bg-white/10">{$_("create_instance.btn_cancel")}</button>
                <button type="button" onclick={run} disabled={blocked}
                    class="px-3 py-1.5 rounded-lg text-xs font-bold bg-amber-600 hover:bg-amber-500 text-white disabled:opacity-40">{$_("terraria.confirm_btn")}</button>
            </div>
        </div>
    {/if}

    {#if isServerRunning || instance.state !== "Stopped"}
        <p class="text-[11px] text-zinc-500">{$_("terraria.versions_stop_first")}</p>
    {/if}

    <div class="space-y-1.5 pt-1">
        {#if official}
            <span class="text-xs text-zinc-400">{$_("terraria.backups_title")}</span>
        {/if}
        <p class="text-[11px] text-zinc-500">{$_("terraria.backups_auto_note", { values: { n: 10 } })}</p>
        {#if backups.length === 0}
            <p class="text-[11px] text-zinc-500">{$_("terraria.backups_empty")}</p>
        {:else}
            {#each backups as b (b.name)}
                <div class="flex items-center justify-between gap-3 rounded-lg bg-black/20 border border-zinc-800 px-3 py-2">
                    <div class="min-w-0">
                        <span class="block text-sm text-zinc-200">
                            Terraria {b.version}
                            {#if b.auto}<span class="ml-1 text-[10px] px-1.5 py-0.5 rounded bg-sky-500/15 text-sky-300">{$_("terraria.backup_auto_tag")}</span>{/if}
                        </span>
                        <span class="block text-[11px] text-zinc-500">{stamp(b.name)} · {$_("terraria.backup_worlds", { values: { n: b.worlds } })}</span>
                    </div>
                    <button type="button" disabled={blocked || b.worlds === 0} onclick={() => (confirming = { kind: "restore", value: b.name })}
                        class="px-3 py-1.5 rounded-lg text-xs font-bold text-zinc-300 bg-white/5 hover:bg-white/10 disabled:opacity-40 shrink-0">
                        {$_("terraria.restore_btn")}
                    </button>
                </div>
            {/each}
            <p class="text-[11px] text-zinc-500">{$_("terraria.restore_note")}</p>
        {/if}
    </div>
</div>
