<!--
  Pestaña "Internet" de una instancia: Compartir por internet, dirección,
  Invitar y estado (docs/TUNELES.md §8.4, sub-etapa 2.3). La cuenta se
  configura una vez en Ajustes → Internet.
-->
<script lang="ts">
    import { untrack } from "svelte";
    import { _ } from "svelte-i18n";
    import { toast } from "$lib/runes/toast.svelte";
    import { internet, type InstanceShare } from "./api";

    let { instanceId, isServerRunning }: { instanceId: string; isServerRunning: boolean } = $props();

    let share = $state<InstanceShare | null>(null);
    let loadError = $state<string | null>(null);
    let loading = $state(false);
    let busy = $state(false);

    async function load() {
        loading = true;
        loadError = null;
        try {
            share = await internet.instance(instanceId);
        } catch (e) {
            loadError = String(e);
        } finally {
            loading = false;
        }
    }

    // Al abrir la pestaña y cuando el server prende o se apaga (el agente
    // sigue al server). Una vez por cambio, nunca en bucle.
    $effect(() => {
        void isServerRunning;
        void instanceId;
        untrack(load);
    });

    async function toggle() {
        if (!share || busy) return;
        busy = true;
        try {
            share = await internet.setShared(instanceId, !share.shared);
            toast.success($_(share.shared ? "modules.internet.shared_on" : "modules.internet.shared_off"));
        } catch (e) {
            toast.error($_("modules.internet.error") + e);
            await load();
        } finally {
            busy = false;
        }
    }

    // Pasar a Pública pide un segundo clic (como Desvincular).
    let confirmPublic = $state(false);

    async function setMode(makePublic: boolean) {
        if (!share || busy || share.public === makePublic) return;
        if (makePublic && !confirmPublic) {
            confirmPublic = true;
            setTimeout(() => (confirmPublic = false), 5000);
            return;
        }
        confirmPublic = false;
        busy = true;
        try {
            share = await internet.setPublic(instanceId, makePublic);
            toast.success($_(makePublic ? "modules.internet.mode_public_on" : "modules.internet.mode_private_on"));
        } catch (e) {
            toast.error($_("modules.internet.error") + e);
            await load();
        } finally {
            busy = false;
        }
    }

    function splitAddress(a: string): { host: string; port: string } {
        const i = a.lastIndexOf(":");
        return i > 0 ? { host: a.slice(0, i), port: a.slice(i + 1) } : { host: a, port: "" };
    }

    function inviteText(s: InstanceShare): string {
        if (!s.address) return "";
        const { host, port } = splitAddress(s.address);
        return s.tunnel_type === "terraria"
            ? $_("modules.internet.invite_terraria", { values: { host, port } })
            : $_("modules.internet.invite_minecraft", { values: { address: s.srv ?? s.address } });
    }

    async function copy(text: string, okKey: string) {
        try {
            await navigator.clipboard.writeText(text);
            toast.success($_(okKey));
        } catch (e) {
            toast.error($_("modules.internet.error") + e);
        }
    }

    let online = $derived(!!share?.shared && !!share.server_running && !!share.agent_running && share.tunnel_active !== false);
</script>

<div class="h-full overflow-y-auto px-8 py-6">
    <div class="max-w-3xl space-y-4 text-sm">
        {#if loadError}
            <p class="text-red-400 break-words">{loadError}</p>
        {:else if !share}
            <p class="text-zinc-500">{$_("modules.internet.loading")}</p>
        {:else if !share.module_enabled || !share.linked}
            <div class="bg-black/20 border border-white/5 rounded-2xl p-6 space-y-2">
                <h3 class="text-base font-bold text-white">{$_("modules.internet.tab_title")}</h3>
                <p class="text-zinc-400">{$_("modules.internet.setup_first")}</p>
            </div>
        {:else if !share.shareable}
            <div class="bg-black/20 border border-white/5 rounded-2xl p-6">
                <p class="text-zinc-400">{$_("modules.internet.not_shareable")}</p>
            </div>
        {:else}
            <!-- Interruptor -->
            <div class="bg-black/20 border border-white/5 rounded-2xl overflow-hidden">
                <div class="px-6 py-5 flex items-center justify-between gap-8">
                    <div class="min-w-0">
                        <h3 class="text-base font-bold text-white">{$_("modules.internet.share_title")}</h3>
                        <p class="text-zinc-400">{$_("modules.internet.share_desc", { values: { port: share.port } })}</p>
                    </div>
                    <button
                        role="switch"
                        aria-checked={share.shared}
                        aria-label={$_("modules.internet.share_title")}
                        disabled={busy || (!share.shared && !share.allowed)}
                        onclick={toggle}
                        class="relative w-12 h-6 rounded-full flex-none transition-colors duration-200 outline-none disabled:opacity-40 {share.shared ? 'bg-sky-500' : 'bg-zinc-700'}"
                    >
                        <div class="absolute top-1 left-1 w-4 h-4 bg-white rounded-full shadow-md transition-transform duration-200 {share.shared ? 'translate-x-6' : ''}"></div>
                    </button>
                </div>
                {#if busy && !share.shared}
                    <p class="px-6 pb-4 text-xs text-sky-300">{$_("modules.internet.creating")}</p>
                {/if}
                <!-- Privado / Público -->
                <div class="px-6 pb-5 space-y-2">
                    <div class="flex flex-wrap items-center gap-2">
                        <span class="text-xs text-zinc-400 font-bold uppercase tracking-wider mr-1">{$_("modules.internet.mode")}</span>
                        <button
                            onclick={() => setMode(false)}
                            disabled={busy}
                            aria-pressed={!share.public}
                            class="px-3 py-1.5 rounded-lg font-bold text-xs transition-all active:scale-95 disabled:opacity-50 {!share.public ? 'bg-emerald-600 text-white' : 'bg-white/5 hover:bg-white/10 text-zinc-300'}"
                        >
                            🔒 {$_("modules.internet.mode_private")}
                        </button>
                        <button
                            onclick={() => setMode(true)}
                            disabled={busy}
                            aria-pressed={share.public}
                            class="px-3 py-1.5 rounded-lg font-bold text-xs transition-all active:scale-95 disabled:opacity-50 {share.public ? 'bg-amber-600 text-white' : confirmPublic ? 'bg-red-600 hover:bg-red-500 text-white' : 'bg-white/5 hover:bg-white/10 text-zinc-300'}"
                        >
                            🌐 {confirmPublic ? $_("modules.internet.mode_public_confirm") : $_("modules.internet.mode_public")}
                        </button>
                    </div>
                    <p class="text-xs text-zinc-400 leading-snug">
                        {share.public ? $_("modules.internet.mode_public_desc") : $_("modules.internet.mode_private_desc")}
                    </p>
                    {#if confirmPublic}
                        <p class="text-xs text-red-300 leading-snug">{$_("modules.internet.mode_public_warning")}</p>
                    {/if}
                    {#if !share.allowed}
                        <p class="text-xs text-amber-400">
                            {#if share.public}
                                {$_("modules.internet.needs_online_mode")}
                            {:else}
                                {$_(share.lock === "password" ? "modules.internet.needs_password" : "modules.internet.needs_whitelist")}
                                {$_("modules.internet.or_make_public")}
                            {/if}
                        </p>
                    {/if}
                    {#if share.public && share.allowed}
                        <p class="text-xs text-amber-400/90 leading-snug">{$_("modules.internet.public_active_warning")}</p>
                    {/if}
                </div>
            </div>

            {#if share.shared}
                <!-- Dirección e Invitar -->
                <div class="bg-black/20 border border-white/5 rounded-2xl p-6 space-y-4">
                    <div class="flex items-center gap-2 text-xs font-bold {online ? 'text-emerald-400' : share.agent_error ? 'text-red-400' : 'text-amber-400'}">
                        <span class="w-2 h-2 rounded-full {online ? 'bg-emerald-400' : share.agent_error ? 'bg-red-400' : 'bg-amber-400'}"></span>
                        {#if online}
                            {$_("modules.internet.state_online")}
                        {:else if !share.allowed}
                            {$_("modules.internet.state_paused")}
                        {:else if share.agent_error}
                            {$_("modules.internet.state_agent_error")}
                        {:else if !share.server_running}
                            {$_("modules.internet.state_server_off")}
                        {:else}
                            {$_("modules.internet.state_connecting")}
                        {/if}
                    </div>
                    {#if share.agent_error && share.allowed}
                        <p class="text-xs text-red-400/90 break-words">{share.agent_error}</p>
                    {/if}

                    {#if share.address}
                        {@const a = splitAddress(share.address)}
                        <div class="space-y-1">
                            <p class="text-xs text-zinc-500 uppercase tracking-wider font-bold">{$_("modules.internet.address")}</p>
                            {#if share.tunnel_type === "terraria"}
                                <p class="font-mono text-lg text-white select-all">{a.host}</p>
                                <p class="text-zinc-300">{$_("modules.internet.port")}: <span class="font-mono text-white select-all">{a.port}</span></p>
                            {:else}
                                <p class="font-mono text-lg text-white select-all">{share.srv ?? share.address}</p>
                            {/if}
                        </div>
                        <div class="flex flex-wrap gap-2">
                            <button onclick={() => copy(inviteText(share!), "modules.internet.invite_copied")} class="bg-sky-600 hover:bg-sky-500 text-white px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95">
                                {$_("modules.internet.invite")}
                            </button>
                            <button onclick={() => copy(share!.address!, "modules.internet.address_copied")} class="bg-white/5 hover:bg-white/10 text-zinc-200 px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95">
                                {$_("modules.internet.copy_address")}
                            </button>
                            <button onclick={load} disabled={loading} class="bg-white/5 hover:bg-white/10 text-zinc-200 px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95 disabled:opacity-50">
                                {$_("modules.internet.refresh")}
                            </button>
                        </div>
                        <p class="text-[11px] text-zinc-500">{$_("modules.internet.invite_note")}</p>
                    {:else if share.tunnel_error === "tunnel_missing"}
                        <p class="text-xs text-amber-400">{$_("modules.internet.tunnel_missing")}</p>
                    {:else if share.tunnel_error}
                        <p class="text-xs text-red-400/90 break-words">{$_("modules.internet.account_error")} {share.tunnel_error}</p>
                    {:else}
                        <p class="text-xs text-zinc-400">{$_("modules.internet.tunnel_pending")}</p>
                        <button onclick={load} disabled={loading} class="bg-white/5 hover:bg-white/10 text-zinc-200 px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95 disabled:opacity-50">
                            {$_("modules.internet.refresh")}
                        </button>
                    {/if}

                    {#if share.tunnel_disabled_reason}
                        <p class="text-xs text-amber-400">{$_("modules.internet.tunnel_disabled", { values: { reason: share.tunnel_disabled_reason } })}</p>
                    {/if}
                    {#if share.port_mismatch}
                        <p class="text-xs text-amber-400">{$_("modules.internet.port_mismatch")}</p>
                    {/if}
                </div>
            {/if}

            <ul class="text-[11px] text-amber-400/80 leading-snug list-disc pl-4 space-y-0.5">
                <li>{$_("modules.internet.warn_address")}</li>
                <li>{$_("modules.internet.warn_ban")}</li>
                <li>{$_("modules.internet.warn_external")}</li>
            </ul>
        {/if}

        <div class="flex gap-2 items-start rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2 text-xs text-zinc-300 leading-snug"><svg class="flex-none mt-0.5" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10" /><path d="M12 16v-4" /><path d="M12 8h.01" /></svg><span>{$_("modules.internet.disclaimer")}</span></div>
    </div>
</div>
