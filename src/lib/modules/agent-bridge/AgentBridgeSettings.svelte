<!--
  Ajustes → Integraciones: interruptor global del Agent Bridge.
  Se oculta solo si el build no incluye el módulo.
-->
<script lang="ts">
    import { onMount } from "svelte";
    import { _ } from "svelte-i18n";
    import { toast } from "$lib/runes/toast.svelte";
    import { isModuleAvailable } from "../available";
    import { bridge, MODULE_ID, type BridgeStatus } from "./api";

    let available = $state(false);
    let status = $state<BridgeStatus | null>(null);
    let busy = $state(false);
    let confirmRegenerate = $state(false);

    onMount(async () => {
        available = await isModuleAvailable(MODULE_ID);
        if (available) status = await bridge.status();
    });

    async function toggle() {
        if (!status || busy) return;
        busy = true;
        try {
            status = await bridge.setEnabled(!status.enabled);
        } catch (e) {
            toast.error($_("modules.agent_bridge.error") + e);
            status = await bridge.status();
        } finally {
            busy = false;
        }
    }

    async function copyToken() {
        try {
            await navigator.clipboard.writeText(await bridge.token());
            toast.success($_("modules.agent_bridge.token_copied"));
        } catch (e) {
            toast.error($_("modules.agent_bridge.error") + e);
        }
    }

    async function regenerate() {
        if (!confirmRegenerate) {
            confirmRegenerate = true;
            setTimeout(() => (confirmRegenerate = false), 4000);
            return;
        }
        confirmRegenerate = false;
        try {
            await bridge.regenerateToken();
            toast.success($_("modules.agent_bridge.token_regenerated"));
        } catch (e) {
            toast.error($_("modules.agent_bridge.error") + e);
        }
    }
</script>

{#if available && status}
    <div class="bg-black/20 border border-white/5 rounded-2xl overflow-hidden group hover:border-white/10 transition-all">
        <div class="px-6 py-5 flex items-center justify-between gap-8 bg-white/[0.01]">
            <div class="flex items-center gap-4 min-w-0">
                <div class="w-10 h-10 flex-none rounded-xl bg-emerald-500/10 flex items-center justify-center border border-emerald-500/20">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="#34d399" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
                        <rect x="4" y="8" width="16" height="12" rx="2" /><path d="M12 8V4" /><circle cx="12" cy="3" r="1" /><path d="M9 14h.01M15 14h.01" />
                    </svg>
                </div>
                <div class="min-w-0">
                    <h3 class="text-base font-bold text-white truncate">{$_("modules.agent_bridge.title")}</h3>
                    <p class="text-sm text-zinc-400">{$_("modules.agent_bridge.desc")}</p>
                </div>
            </div>
            <button
                role="switch"
                aria-checked={status.enabled}
                aria-label={$_("modules.agent_bridge.title")}
                disabled={busy}
                onclick={toggle}
                class="relative w-12 h-6 rounded-full flex-none transition-colors duration-200 outline-none disabled:opacity-50 {status.enabled ? 'bg-emerald-500' : 'bg-zinc-700'}"
            >
                <div class="absolute top-1 left-1 w-4 h-4 bg-white rounded-full shadow-md transition-transform duration-200 {status.enabled ? 'translate-x-6' : ''}"></div>
            </button>
        </div>

        {#if status.enabled}
            <div class="px-6 pb-5 pt-1 space-y-3 border-t border-white/5">
                <div class="flex flex-wrap items-center gap-x-6 gap-y-1 text-xs pt-3">
                    <span class="flex items-center gap-2 {status.running ? 'text-emerald-400' : 'text-amber-400'}">
                        <span class="w-2 h-2 rounded-full {status.running ? 'bg-emerald-400' : 'bg-amber-400'}"></span>
                        {status.running
                            ? $_("modules.agent_bridge.status_running", { values: { address: `127.0.0.1:${status.port}` } })
                            : $_("modules.agent_bridge.status_stopped")}
                    </span>
                    <span class="text-zinc-400">
                        {$_("modules.agent_bridge.instances_count", { values: { count: Object.keys(status.instances).length } })}
                    </span>
                </div>

                <div class="flex flex-wrap gap-2">
                    <button onclick={copyToken} class="bg-white/5 hover:bg-white/10 text-zinc-200 px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95">
                        {$_("modules.agent_bridge.copy_token")}
                    </button>
                    <button onclick={regenerate} class="px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95 {confirmRegenerate ? 'bg-red-600 hover:bg-red-500 text-white' : 'bg-white/5 hover:bg-white/10 text-zinc-200'}">
                        {confirmRegenerate ? $_("modules.agent_bridge.regenerate_confirm") : $_("modules.agent_bridge.regenerate_token")}
                    </button>
                </div>

                <p class="text-[11px] text-amber-400/80 leading-snug">{$_("modules.agent_bridge.warning")}</p>
            </div>
        {/if}
    </div>
{/if}
