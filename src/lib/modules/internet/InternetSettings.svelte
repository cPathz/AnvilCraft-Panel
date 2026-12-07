<!--
  Ajustes → Internet: interruptor del módulo, vincular / desvincular la
  cuenta de playit y lo que playit dice de la cuenta (docs/TUNELES.md §8.7).
  Se oculta si el build no incluye el módulo.
-->
<script lang="ts">
    import { onDestroy, onMount } from "svelte";
    import { _ } from "svelte-i18n";
    import { openUrl } from "@tauri-apps/plugin-opener";
    import { toast } from "$lib/runes/toast.svelte";
    import { isModuleAvailable } from "../available";
    import { internet, MODULE_ID, type AccountView, type InternetStatus } from "./api";

    const PLAYIT_AGENTS = "https://playit.gg/account/agents";

    let available = $state(false);
    let status = $state<InternetStatus | null>(null);
    let account = $state<AccountView | null>(null);
    let accountError = $state<string | null>(null);
    let loadingAccount = $state(false);
    let busy = $state(false);
    let confirmUnlink = $state(false);
    // Tras desvincular: recordar borrar el agente en playit.gg (la API no permite borrarlo).
    let justUnlinked = $state(false);
    let poll: ReturnType<typeof setInterval> | null = null;

    onMount(async () => {
        available = await isModuleAvailable(MODULE_ID);
        if (!available) return;
        status = await internet.status();
        if (status.linking) startPolling();
        if (status.enabled && status.linked) loadAccount();
    });

    onDestroy(stopPolling);

    function startPolling() {
        if (poll) return;
        poll = setInterval(async () => {
            const wasLinking = !!status?.linking;
            status = await internet.status();
            if (!status.linking || status.linking.state === "failed") stopPolling();
            if (wasLinking && !status.linking && status.linked) {
                toast.success($_("modules.internet.linked_ok"));
                loadAccount();
            }
        }, 2000);
    }

    function stopPolling() {
        if (poll) clearInterval(poll);
        poll = null;
    }

    async function run(action: () => Promise<InternetStatus>) {
        if (busy) return;
        busy = true;
        try {
            status = await action();
        } catch (e) {
            toast.error($_("modules.internet.error") + e);
            status = await internet.status();
        } finally {
            busy = false;
        }
    }

    async function toggle() {
        if (!status) return;
        await run(() => internet.setEnabled(!status!.enabled));
        if (status?.enabled && status.linked) loadAccount();
    }

    async function link() {
        justUnlinked = false;
        await run(internet.linkStart);
        if (status?.linking) {
            startPolling();
            openUrl(status.linking.url);
        }
    }

    async function cancel() {
        stopPolling();
        await run(internet.linkCancel);
    }

    async function unlink() {
        if (!confirmUnlink) {
            confirmUnlink = true;
            setTimeout(() => (confirmUnlink = false), 4000);
            return;
        }
        confirmUnlink = false;
        await run(internet.unlink);
        if (status && !status.linked) justUnlinked = true;
        account = null;
        accountError = null;
        toast.success($_("modules.internet.unlinked"));
    }

    async function loadAccount() {
        loadingAccount = true;
        accountError = null;
        try {
            account = await internet.account();
        } catch (e) {
            account = null;
            accountError = String(e);
        } finally {
            loadingAccount = false;
        }
    }

    function accountStatusText(s: string) {
        const key = `modules.internet.account_${s.replaceAll("-", "_")}`;
        const t = $_(key);
        return t === key ? s : t;
    }

    function linkStateText(s: string) {
        return $_(`modules.internet.link_${s}`);
    }
</script>

{#if available && status}
    <div class="bg-black/20 border border-white/5 rounded-2xl overflow-hidden group hover:border-white/10 transition-all">
        <div class="px-6 py-5 flex items-center justify-between gap-8 bg-white/[0.01]">
            <div class="flex items-center gap-4 min-w-0">
                <div class="w-10 h-10 flex-none rounded-xl bg-sky-500/10 flex items-center justify-center border border-sky-500/20">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="#38bdf8" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
                        <circle cx="12" cy="12" r="10" /><path d="M2 12h20" /><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" />
                    </svg>
                </div>
                <div class="min-w-0">
                    <h3 class="text-base font-bold text-white truncate">{$_("modules.internet.title")}</h3>
                    <p class="text-sm text-zinc-400">{$_("modules.internet.desc")}</p>
                </div>
            </div>
            <button
                role="switch"
                aria-checked={status.enabled}
                aria-label={$_("modules.internet.title")}
                disabled={busy}
                onclick={toggle}
                class="relative w-12 h-6 rounded-full flex-none transition-colors duration-200 outline-none disabled:opacity-50 {status.enabled ? 'bg-sky-500' : 'bg-zinc-700'}"
            >
                <div class="absolute top-1 left-1 w-4 h-4 bg-white rounded-full shadow-md transition-transform duration-200 {status.enabled ? 'translate-x-6' : ''}"></div>
            </button>
        </div>

        {#if status.enabled}
            <div class="px-6 pb-5 pt-4 space-y-4 border-t border-white/5 text-sm">
                <p class="text-xs text-zinc-400">{$_("modules.internet.provider_playit")}</p>

                {#if status.linking}
                    <!-- Vinculando -->
                    <div class="rounded-xl border border-sky-500/20 bg-sky-500/5 p-4 space-y-3">
                        <p class="font-bold {status.linking.state === 'failed' ? 'text-red-400' : 'text-sky-300'}">
                            {linkStateText(status.linking.state)}
                        </p>
                        {#if status.linking.error}
                            <p class="text-xs text-red-400/90 break-words">{status.linking.error}</p>
                        {/if}
                        {#if status.linking.state !== "failed"}
                            <p class="text-xs text-zinc-400">{$_("modules.internet.link_help")}</p>
                        {/if}
                        <div class="flex flex-wrap gap-2">
                            {#if status.linking.state === "failed"}
                                <button onclick={link} disabled={busy} class="bg-sky-600 hover:bg-sky-500 text-white px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95 disabled:opacity-50">
                                    {$_("modules.internet.link_retry")}
                                </button>
                            {:else}
                                <button onclick={() => openUrl(status!.linking!.url)} class="bg-sky-600 hover:bg-sky-500 text-white px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95">
                                    {$_("modules.internet.link_reopen")}
                                </button>
                            {/if}
                            <button onclick={cancel} disabled={busy} class="bg-white/5 hover:bg-white/10 text-zinc-200 px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95 disabled:opacity-50">
                                {$_("modules.internet.link_cancel")}
                            </button>
                        </div>
                    </div>
                {:else if !status.linked}
                    <!-- Sin vincular -->
                    {#if justUnlinked}
                        <div class="rounded-xl border border-amber-500/30 bg-amber-500/10 p-4 space-y-2">
                            <p class="font-bold text-amber-300">{$_("modules.internet.after_unlink_title")}</p>
                            <p class="text-xs text-zinc-300 leading-snug">{$_("modules.internet.after_unlink_text")}</p>
                            <div class="flex flex-wrap gap-2">
                                <button onclick={() => openUrl(PLAYIT_AGENTS)} class="bg-amber-600 hover:bg-amber-500 text-white px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95">
                                    {$_("modules.internet.after_unlink_open")}
                                </button>
                                <button onclick={() => (justUnlinked = false)} class="bg-white/5 hover:bg-white/10 text-zinc-200 px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95">
                                    {$_("modules.internet.after_unlink_done")}
                                </button>
                            </div>
                        </div>
                    {/if}
                    <div class="space-y-2">
                        <p class="text-zinc-300">{$_("modules.internet.not_linked")}</p>
                        <p class="text-xs text-zinc-500">{$_("modules.internet.link_explain")}</p>
                        <button onclick={link} disabled={busy} class="bg-sky-600 hover:bg-sky-500 text-white px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95 disabled:opacity-50">
                            {$_("modules.internet.link_button")}
                        </button>
                    </div>
                {:else}
                    <!-- Vinculada -->
                    <div class="space-y-3">
                        <p class="flex items-center gap-2 text-emerald-400 font-bold">
                            <span class="w-2 h-2 rounded-full bg-emerald-400"></span>
                            {$_("modules.internet.linked")}
                        </p>

                        {#if loadingAccount}
                            <p class="text-xs text-zinc-500">{$_("modules.internet.loading")}</p>
                        {:else if accountError}
                            <p class="text-xs text-red-400/90 break-words">{$_("modules.internet.account_error")} {accountError}</p>
                        {:else if account}
                            <div class="flex flex-wrap gap-x-6 gap-y-1 text-xs">
                                <span class="text-zinc-300">{$_("modules.internet.account_state")}: <b>{accountStatusText(account.account_status)}</b></span>
                                <span class="text-zinc-300">
                                    {$_("modules.internet.ports_used", { values: { used: account.tcp_used, allowed: account.tcp_allowed } })}
                                </span>
                            </div>
                            {#if account.agent_type !== "self-managed"}
                                <p class="text-xs text-amber-400/90">{$_("modules.internet.agent_not_self_managed")}</p>
                            {/if}
                            {#if account.tunnels.length === 0}
                                <p class="text-xs text-zinc-500">{$_("modules.internet.no_tunnels")}</p>
                            {:else}
                                <ul class="space-y-1">
                                    {#each account.tunnels as t (t.id)}
                                        <li class="flex flex-wrap items-center gap-x-3 text-xs bg-white/[0.03] rounded-lg px-3 py-2">
                                            <span class="w-2 h-2 rounded-full {t.active ? 'bg-emerald-400' : 'bg-zinc-500'}"></span>
                                            <span class="font-bold text-zinc-200">{t.name ?? t.tunnel_type ?? "—"}</span>
                                            <span class="font-mono text-zinc-400">{t.address ?? $_("modules.internet.tunnel_pending")}</span>
                                            {#if t.local_port}<span class="text-zinc-500">→ {$_("modules.internet.local_port", { values: { port: t.local_port } })}</span>{/if}
                                            {#if t.disabled_reason}<span class="text-amber-400">{t.disabled_reason}</span>{/if}
                                        </li>
                                    {/each}
                                </ul>
                            {/if}
                        {/if}

                        <div class="flex flex-wrap gap-2">
                            <button onclick={loadAccount} disabled={loadingAccount} class="bg-white/5 hover:bg-white/10 text-zinc-200 px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95 disabled:opacity-50">
                                {$_("modules.internet.refresh")}
                            </button>
                            <button onclick={() => openUrl(PLAYIT_AGENTS)} class="bg-white/5 hover:bg-white/10 text-zinc-200 px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95">
                                {$_("modules.internet.open_playit")}
                            </button>
                            <button onclick={unlink} disabled={busy} class="px-4 py-2 rounded-xl font-bold text-xs transition-all active:scale-95 disabled:opacity-50 {confirmUnlink ? 'bg-red-600 hover:bg-red-500 text-white' : 'bg-white/5 hover:bg-white/10 text-zinc-200'}">
                                {confirmUnlink ? $_("modules.internet.unlink_confirm") : $_("modules.internet.unlink")}
                            </button>
                        </div>
                        <p class="text-[11px] text-zinc-500 leading-snug">{$_("modules.internet.unlink_note")}</p>
                    </div>
                {/if}

                <ul class="text-[11px] text-amber-400/80 leading-snug list-disc pl-4 space-y-0.5">
                    <li>{$_("modules.internet.warn_address")}</li>
                    <li>{$_("modules.internet.warn_ban")}</li>
                    <li>{$_("modules.internet.warn_external")}</li>
                </ul>
                <div class="flex gap-2 items-start rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2 text-xs text-zinc-300 leading-snug"><svg class="flex-none mt-0.5" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10" /><path d="M12 16v-4" /><path d="M12 8h.01" /></svg><span>{$_("modules.internet.disclaimer")}</span></div>
            </div>
        {/if}
    </div>
{/if}
