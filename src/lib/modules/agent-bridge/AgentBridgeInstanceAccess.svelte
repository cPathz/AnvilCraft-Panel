<!--
  Ajustes de instancia: qué puede hacer la IA con ESTA instancia.
  Sin acceso (invisible) · Lectura (estado y logs) · Operador (además iniciar,
  detener y comandos según la política). docs/AGENT_MCP.md §5.
  El permiso vive en la configuración del módulo, no en instance.json.
  Se aplica al instante (no usa el botón Guardar de la instancia).
  Se oculta solo si el build no incluye el módulo.
-->
<script lang="ts">
    import { onMount } from "svelte";
    import { _ } from "svelte-i18n";
    import { toast } from "$lib/runes/toast.svelte";
    import { isModuleAvailable } from "../available";
    import { bridge, MODULE_ID, type Access, type BridgeStatus } from "./api";

    let { instanceId } = $props<{ instanceId: string }>();

    let available = $state(false);
    let status = $state<BridgeStatus | null>(null);
    let busy = $state(false);

    let current = $derived<Access | null>(status?.instances[instanceId]?.access ?? null);

    const options: { value: Access | null; key: string }[] = [
        { value: null, key: "none" },
        { value: "read", key: "read" },
        { value: "operator", key: "operator" },
    ];

    onMount(async () => {
        available = await isModuleAvailable(MODULE_ID);
        if (available) status = await bridge.status();
    });

    async function choose(value: Access | null) {
        if (!status || busy || value === current) return;
        busy = true;
        try {
            status = await bridge.setAccess(instanceId, value);
        } catch (e) {
            toast.error($_("modules.agent_bridge.error") + e);
        } finally {
            busy = false;
        }
    }
</script>

{#if available && status}
    <div class="mt-6 pt-6 border-t border-white/5">
        <div class="flex items-start gap-4">
            <div class="p-2.5 bg-emerald-500/10 rounded-xl flex-none">
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="#34d399" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <rect x="4" y="8" width="16" height="12" rx="2" /><path d="M12 8V4" /><circle cx="12" cy="3" r="1" /><path d="M9 14h.01M15 14h.01" />
                </svg>
            </div>
            <div class="min-w-0 flex-1">
                <h3 class="text-lg font-bold text-zinc-200">{$_("modules.agent_bridge.instance_title")}</h3>
                <p class="text-sm text-zinc-500">{$_("modules.agent_bridge.instance_desc")}</p>

                <div class="mt-3 grid grid-cols-3 gap-2" role="radiogroup" aria-label={$_("modules.agent_bridge.instance_title")}>
                    {#each options as opt}
                        <button
                            role="radio"
                            aria-checked={current === opt.value}
                            disabled={busy}
                            onclick={() => choose(opt.value)}
                            class="px-3 py-2 rounded-xl text-sm font-bold transition-all disabled:opacity-50 border {current === opt.value
                                ? opt.value === 'operator'
                                    ? 'bg-amber-500/20 border-amber-500/50 text-amber-300'
                                    : opt.value === 'read'
                                      ? 'bg-emerald-500/20 border-emerald-500/50 text-emerald-300'
                                      : 'bg-zinc-700/60 border-zinc-500/50 text-zinc-200'
                                : 'bg-white/5 border-white/5 text-zinc-400 hover:bg-white/10'}"
                        >
                            {$_(`modules.agent_bridge.access_${opt.key}`)}
                        </button>
                    {/each}
                </div>

                <p class="text-xs text-zinc-400 mt-2">{$_(`modules.agent_bridge.access_${current ?? "none"}_desc`)}</p>
                {#if current && !status.enabled}
                    <p class="text-xs text-amber-400/80 mt-1">{$_("modules.agent_bridge.instance_global_off")}</p>
                {/if}
            </div>
        </div>
    </div>
{/if}
