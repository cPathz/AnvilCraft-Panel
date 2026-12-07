<script lang="ts">
    // "Permisos de Viaje en TShock" (pestaña Ajustes). TShock pide un permiso
    // propio (`tshock.journey.*`) para cada poder del modo Viaje; de fábrica
    // solo lo tienen los admins. Aquí se elige por grupo (invitados y
    // registrados). Se puede cambiar con el server encendido: el backend lo
    // guarda y, si corre, lo manda por la consola (TShock lo aplica al
    // momento). Apagado, se aplica al próximo arranque.
    import { invoke } from "@tauri-apps/api/core";
    import { _ } from "svelte-i18n";
    import { untrack } from "svelte";
    import { get } from "svelte/store";
    import { toast } from "$lib/runes/toast.svelte";
    import { TSHOCK_GROUPS, TSHOCK_JOURNEY_PERMS } from "./terraria";

    interface Props {
        instanceId: string;
        /** Lo guardado; se actualiza al aplicar. */
        value: Record<string, string[]>;
        onSaved: (next: Record<string, string[]>) => void;
    }

    let { instanceId, value, onSaved }: Props = $props();

    const clone = (v: Record<string, string[]>) =>
        Object.fromEntries(Object.entries(v ?? {}).map(([g, p]) => [g, [...p]]));

    let draft = $state<Record<string, string[]>>(untrack(() => clone(value)));
    let busy = $state(false);

    // Si cambian los guardados (otra instancia), recargar.
    let lastValue = untrack(() => JSON.stringify(value ?? {}));
    $effect(() => {
        const v = JSON.stringify(value ?? {});
        if (v !== lastValue) {
            lastValue = v;
            draft = clone(value);
        }
    });

    // Comparar sin importar el orden de los permisos.
    const norm = (v: Record<string, string[]>) =>
        JSON.stringify(Object.keys(v).sort().map((g) => [g, [...v[g]].sort()]));
    let dirty = $derived(norm(draft) !== norm(value ?? {}));

    function setManaged(group: string, on: boolean) {
        const next = clone(draft);
        if (on) next[group] = [];
        else delete next[group];
        draft = next;
    }

    function togglePerm(group: string, perm: string, on: boolean) {
        const rest = (draft[group] ?? []).filter((p) => p !== perm);
        draft = { ...draft, [group]: on ? [...rest, perm] : rest };
    }

    async function apply() {
        busy = true;
        const t = get(_);
        const groups = clone(draft);
        try {
            const live = await invoke<boolean>("set_terraria_tshock_journey", { instanceId, groups });
            lastValue = JSON.stringify(groups);
            onSaved(groups);
            toast.success(live ? t("terraria.tshock_applied_live") : t("terraria.tshock_saved_next"));
        } catch (e) {
            toast.error(t("terraria.tshock_error") + e);
        } finally {
            busy = false;
        }
    }
</script>

<div class="rounded-xl border border-white/10 bg-white/[0.02] px-4 py-3 space-y-3">
    <div>
        <span class="text-sm font-bold text-white">{$_("terraria.tshock_title")}</span>
        <p class="text-[11px] text-zinc-500 mt-0.5">{$_("terraria.tshock_note")}</p>
    </div>

    {#each TSHOCK_GROUPS as group}
        {@const managed = group in draft}
        <div class="rounded-lg border border-zinc-800 bg-black/20 px-3 py-2 space-y-2">
            <div class="flex items-center justify-between gap-3">
                <span class="text-sm font-bold text-zinc-200">{$_(`terraria.tshock_group_${group}`)}</span>
                <label class="flex items-center gap-2 text-xs text-zinc-400">
                    <input type="checkbox" checked={managed} disabled={busy}
                        onchange={(e) => setManaged(group, e.currentTarget.checked)} />
                    {$_("terraria.tshock_manage")}
                </label>
            </div>
            {#if managed}
                <div class="grid grid-cols-2 gap-1">
                    {#each TSHOCK_JOURNEY_PERMS as perm}
                        <label class="flex items-center gap-2 text-xs text-zinc-300 rounded px-1.5 py-1 hover:bg-white/5">
                            <input type="checkbox" disabled={busy}
                                checked={draft[group]?.includes(perm)}
                                onchange={(e) => togglePerm(group, perm, e.currentTarget.checked)} />
                            {$_(`terraria.tperm_${perm.replaceAll(".", "_")}`)}
                        </label>
                    {/each}
                </div>
            {/if}
        </div>
    {/each}

    {#if dirty}
        <div class="flex justify-end gap-2">
            <button type="button" onclick={() => (draft = clone(value))} disabled={busy}
                class="px-3 py-1.5 rounded-lg text-xs font-bold text-zinc-400 hover:text-white hover:bg-white/5">
                {$_("instance_settings.btn_discard")}
            </button>
            <button type="button" onclick={apply} disabled={busy}
                class="px-4 py-1.5 rounded-lg text-xs font-bold bg-green-600 hover:bg-green-500 text-white disabled:opacity-40">
                {$_("terraria.tshock_apply")}
            </button>
        </div>
    {/if}
</div>
