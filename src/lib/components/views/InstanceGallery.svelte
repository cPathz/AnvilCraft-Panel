<script lang="ts">
    import { appState, type Instance } from "$lib/runes/store.svelte";
    import { invoke } from "@tauri-apps/api/core";
    import { instanceIcon, useDefaultIconOnError } from "$lib/utils/instanceIcon";
    import { _ } from "svelte-i18n";
    import { GAMES, gameOf, type GameId } from "$lib/games";
    import GameIcon from "$lib/games/GameIcon.svelte";
    import { terrariaTypeLabel } from "$lib/games/terraria";

    // Filtro por juego (etapa 3 de docs/MULTI_JUEGO.md). Se recuerda en este
    // equipo; si el juego elegido ya no tiene instancias, se muestran todas.
    type Filter = GameId | "all";
    const FILTER_KEY = "anvilcraft.gallery.game";
    const FILTER_KEY_OLD = "anvilfork.gallery.game"; // nombre de antes (AnvilFork)

    function loadFilter(): Filter {
        try {
            const v = window.localStorage.getItem(FILTER_KEY) ?? window.localStorage.getItem(FILTER_KEY_OLD);
            if (v === "all" || GAMES.some((g) => g.id === v)) return v as Filter;
        } catch {
            // Sin almacenamiento (modo privado, etc.): todas.
        }
        return "all";
    }

    let filter = $state<Filter>(loadFilter());

    function setFilter(f: Filter) {
        filter = f;
        try {
            window.localStorage.setItem(FILTER_KEY, f);
            window.localStorage.removeItem(FILTER_KEY_OLD);
        } catch {
            // No se recuerda, pero el filtro funciona igual.
        }
    }

    let counts = $derived.by(() => {
        const c: Partial<Record<GameId, number>> = {};
        for (const i of appState.instances) {
            const g = gameOf(i.loader)?.id;
            if (g) c[g] = (c[g] ?? 0) + 1;
        }
        return c;
    });
    let gamesPresent = $derived(GAMES.filter((g) => (counts[g.id] ?? 0) > 0));
    let activeFilter = $derived<Filter>(
        filter !== "all" && (counts[filter] ?? 0) === 0 ? "all" : filter,
    );
    let instances = $derived(
        activeFilter === "all"
            ? appState.instances
            : appState.instances.filter((i) => gameOf(i.loader)?.id === activeFilter),
    );

    function selectInstance(instance: Instance) {
        appState.selectedInstance = instance;
    }

    async function openFolder() {
        try {
            // Updated to handle optional slug (opens root if empty/none)
            await invoke("open_instances_folder", { slug: null });
        } catch (e) {
            console.error(e);
        }
    }

    async function refreshInstances() {
        if (appState.refreshing) return;
        appState.refreshing = true;
        try {
            // Minimum delay to make the interaction feel real
            const [instancesData] = await Promise.all([
                invoke("read_instances"),
                new Promise((resolve) => setTimeout(resolve, 800)),
            ]);
            appState.instances = instancesData as Instance[];
        } catch (e) {
            console.error(e);
        } finally {
            appState.refreshing = false;
        }
    }
</script>

<svelte:window onfocus={refreshInstances} />

<div class="w-full h-full px-8 pb-8 pt-5 overflow-y-auto">
    <div class="max-w-6xl mx-auto space-y-6">
        <!-- Header -->
        <div
            class="flex items-end justify-between pb-6 border-b border-white/5"
            data-tauri-drag-region
        >
            <div>
                <h2
                    class="text-3xl font-bold text-white tracking-tight leading-none"
                >
                    {$_("gallery.title")}
                </h2>
                <p class="text-zinc-500 text-sm mt-1 font-medium">
                    {$_("gallery.subtitle")}
                </p>
            </div>
            <div class="flex items-center gap-2">
                <button
                    class="p-2 text-zinc-400 hover:text-white hover:bg-white/5 rounded-lg transition-all active:scale-95"
                    onclick={refreshInstances}
                    title={$_("gallery.refresh")}
                >
                    <svg
                        width="18"
                        height="18"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        class={appState.refreshing ? "animate-spin-once" : ""}
                        ><path
                            d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"
                        /><path d="M3 3v5h5" /><path
                            d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16"
                        /><path d="M16 16h5v5" /></svg
                    >
                </button>
                <button
                    class="h-9 px-3 text-sm font-bold text-zinc-400 hover:text-blue-400 hover:bg-blue-400/10 rounded-lg transition-all flex items-center gap-2"
                    onclick={openFolder}
                >
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><path
                            d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 2H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2z"
                        ></path></svg
                    >
                    {$_("gallery.folder")}
                </button>
                <!-- Mismo asistente que el botón de Inicio -->
                <button
                    class="h-9 px-3 text-sm font-bold text-white bg-blue-600 hover:bg-blue-500 rounded-lg transition-all active:scale-95 flex items-center gap-2 shadow-lg shadow-blue-900/30"
                    onclick={() => (appState.creatingInstance = true)}
                >
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2.5"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><line x1="12" y1="5" x2="12" y2="19"></line><line x1="5" y1="12" x2="19" y2="12"></line></svg
                    >
                    {$_("gallery.create")}
                </button>
            </div>
        </div>

        <!-- Filtro por juego -->
        {#if appState.instances.length > 0}
            <div class="flex flex-wrap items-center gap-2" role="radiogroup" aria-label={$_("gallery.filter_label")}>
                <button
                    type="button"
                    role="radio"
                    aria-checked={activeFilter === "all"}
                    onclick={() => setFilter("all")}
                    class="h-8 px-3 rounded-lg text-sm font-bold border transition-colors flex items-center gap-2 {activeFilter === 'all'
                        ? 'border-blue-500/60 bg-blue-500/15 text-white'
                        : 'border-white/10 bg-white/5 text-zinc-400 hover:text-white hover:bg-white/10'}"
                >
                    {$_("gallery.filter_all")}
                    <span class="text-xs font-mono text-zinc-400">{appState.instances.length}</span>
                </button>
                {#each gamesPresent as game}
                    <button
                        type="button"
                        role="radio"
                        aria-checked={activeFilter === game.id}
                        onclick={() => setFilter(game.id)}
                        class="h-8 px-3 rounded-lg text-sm font-bold border transition-colors flex items-center gap-2 {activeFilter === game.id
                            ? 'border-blue-500/60 bg-blue-500/15 text-white'
                            : 'border-white/10 bg-white/5 text-zinc-400 hover:text-white hover:bg-white/10'}"
                    >
                        <GameIcon game={game.id} size={16} />
                        {game.name}
                        <span class="text-xs font-mono text-zinc-400">{counts[game.id]}</span>
                    </button>
                {/each}
            </div>
        {/if}

        <!-- Widget Grid View -->
        <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            {#each instances as instance}
                <!-- Widget Card (Glassmorphism) -->
                <button
                    class="group relative bg-white/5 hover:bg-white/10 backdrop-blur-md border border-white/10 hover:border-white/20 rounded-xl p-3 transition-all flex items-start text-left overflow-hidden shadow-lg hover:shadow-black/30 hover:-translate-y-0.5"
                    onclick={() => selectInstance(instance)}
                >
                    <!-- Neon Left Border (The 'Green Stripe') -->
                    <div
                        class="absolute left-0 top-0 bottom-0 w-1.5"
                        class:bg-green-500={instance.state === "Running"}
                        class:bg-red-500={instance.state === "Stopped" ||
                            instance.state === "Error"}
                        class:bg-yellow-500={instance.state === "Starting" || instance.state === "Stopping"}
                    ></div>

                    <!-- Inner Layout: Icon Left | Details Right -->
                    <div class="flex w-full gap-4 pl-3">
                        <!-- Big Icon (Square-ish) -->
                        <div
                            class="w-16 h-16 rounded-xl bg-gradient-to-b from-[#192232] to-[#0f1520] flex-shrink-0 flex items-center justify-center shadow-inner overflow-hidden"
                        >
                            <img
                                src={instanceIcon(instance.icon)}
                                onerror={useDefaultIconOnError}
                                alt={instance.name}
                                class="w-full h-full object-cover"
                            />
                        </div>

                        <!-- Right Content Column -->
                        <div
                            class="flex-grow flex flex-col gap-1.5 min-w-0 justify-center"
                        >
                            <!-- Name -->
                            <h3
                                class="font-bold text-white text-[15px] leading-none truncate group-hover:text-blue-300 transition-colors drop-shadow-md"
                            >
                                {instance.name}
                            </h3>

                            <!-- Details (Motor/Version) -->
                            <div
                                class="flex items-center gap-2 text-xs font-mono text-zinc-400 overflow-hidden"
                            >
                                {#if gameOf(instance.loader)}
                                    <GameIcon game={gameOf(instance.loader)!.id} size={14} title={gameOf(instance.loader)!.name} />
                                {/if}
                                <span
                                    class="bg-white/10 border border-white/5 px-1.5 rounded text-zinc-200 shrink-0"
                                    >{terrariaTypeLabel(instance.loader, $_)}{#if gameOf(instance.loader)?.id === "terraria" && instance.build}&nbsp;{instance.build}{/if}</span
                                >
                                <span class="text-zinc-400 flex items-center gap-1 whitespace-nowrap truncate">
                                    {#if gameOf(instance.loader)?.id === "terraria"}
                                        <!-- En Terraria `version` es la del juego y `build` la de TShock (va en la etiqueta). -->
                                        <span>Terraria {instance.version}</span>
                                    {:else}
                                    <span>{instance.version}</span>
                                    {/if}
                                    {#if instance.build && instance.build !== instance.version && gameOf(instance.loader)?.id !== "terraria"}
                                        <span>- {instance.build.replace('-experimental', '').replace('-snapshot', '')}</span>
                                    {/if}
                                    {#if instance.version.includes('-pre') || instance.version.includes('-rc') || /^\d{2}w\d{2}[a-z]/i.test(instance.version) || instance.version.toLowerCase().includes('pre-release') || (instance.build?.includes('-snapshot') ?? false)}
                                        <span title="Snapshot / Pre-release" class="text-purple-400 text-[13px] drop-shadow-md -translate-y-[2.5px] inline-block">📸</span>
                                    {:else if instance.build?.includes('-experimental')}
                                        <span title="Experimental" class="text-yellow-500 text-[13px] drop-shadow-md -translate-y-[2.5px] inline-block">🧪</span>
                                    {/if}
                                </span>
                            </div>

                            <!-- Status & Arrow -->
                            <div class="flex items-center justify-between">
                                <span
                                    class="px-1.5 py-0 rounded border text-xs font-bold tracking-wider uppercase transition-colors"
                                    class:border-green-500={instance.state ===
                                        "Running"}
                                    class:text-green-500={instance.state ===
                                        "Running"}
                                    class:bg-green-500-10={instance.state ===
                                        "Running"}
                                    class:border-yellow-500={instance.state === "Starting" || instance.state === "Stopping"}
                                    class:text-yellow-500={instance.state === "Starting" || instance.state === "Stopping"}
                                    class:bg-yellow-500-10={instance.state === "Starting" || instance.state === "Stopping"}
                                    class:border-red-500={instance.state ===
                                        "Stopped"}
                                    class:text-red-500={instance.state ===
                                        "Stopped"}
                                    class:bg-red-500-10={instance.state ===
                                        "Stopped"}
                                >
                                    {$_(`status.${instance.state.toLowerCase()}`)}
                                </span>

                                <span
                                    class="text-zinc-600 group-hover:text-zinc-300 transition-colors text-sm transform group-hover:translate-x-1"
                                >
                                    &rarr;
                                </span>
                            </div>
                        </div>
                    </div>
                </button>
            {/each}

            <!-- Add New Widget -->
        </div>
    </div>
</div>

<style>
    @keyframes spin-once {
        from { transform: rotate(0deg); }
        to { transform: rotate(360deg); }
    }
    .animate-spin-once {
        animation: spin-once 0.8s cubic-bezier(0.4, 0, 0.2, 1);
    }
</style>
