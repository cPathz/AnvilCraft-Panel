<script lang="ts">
    // Primer paso de "Crear instancia": elegir el juego (etapa 3 de
    // docs/MULTI_JUEGO.md). Juegos, íconos y disponibilidad: `$lib/games`.
    import { _ } from "svelte-i18n";
    import { GAMES, type GameId } from "$lib/games";
    import GameIcon from "$lib/games/GameIcon.svelte";

    interface Props {
        selected?: GameId;
        oncontinue: () => void;
        oncancel: () => void;
    }

    let { selected = $bindable<GameId>("minecraft"), oncontinue, oncancel }: Props = $props();

    // Un juego no disponible (Terraria, hasta la etapa 4) se puede elegir
    // para verlo, pero "Continuar" solo explica que falta.
    const available = (id: GameId) => GAMES.find((g) => g.id === id)?.available ?? false;

    let showUnavailable = $state(false);

    function choose(id: GameId) {
        selected = id;
        showUnavailable = false;
    }

    function next() {
        if (available(selected)) {
            oncontinue();
        } else {
            showUnavailable = true;
        }
    }
</script>

<div class="p-6 space-y-4">
    <div class="space-y-1">
        <span class="text-xs font-bold text-white tracking-wider">{$_("create_instance.game_title")}</span>
        <p class="text-sm text-zinc-400">{$_("create_instance.game_subtitle")}</p>
    </div>

    <div class="flex gap-3" role="radiogroup" aria-label={$_("create_instance.game_title")}>
        {#each GAMES as game}
            <button
                type="button"
                role="radio"
                aria-checked={selected === game.id}
                onclick={() => choose(game.id)}
                ondblclick={() => { choose(game.id); next(); }}
                class="flex-1 flex flex-col items-center gap-2.5 rounded-xl border-2 px-3 pt-5 pb-4 transition-colors {selected === game.id
                    ? 'border-green-500 bg-green-500/10'
                    : 'border-zinc-700 bg-zinc-800/25 hover:border-zinc-500 hover:bg-zinc-800/50'}"
            >
                <GameIcon game={game.id} size={72} />
                <span class="text-[15px] font-bold text-white">{game.name}</span>
                {#if game.available}
                    <span class="text-[11px] text-zinc-400">{$_(`create_instance.game_${game.id}_sub`)}</span>
                {:else}
                    <span class="text-[11px] text-amber-400 bg-amber-900/40 border border-amber-800 rounded-md px-2 py-px">
                        {$_("create_instance.game_in_development")}
                    </span>
                {/if}
            </button>
        {/each}
    </div>

    <p class="text-xs min-h-[18px] {showUnavailable ? 'text-amber-400' : 'text-zinc-400'}">
        {showUnavailable
            ? $_("create_instance.game_terraria_unavailable")
            : $_(`create_instance.game_${selected}_hint`)}
    </p>
</div>

<div class="flex items-center justify-end gap-2 px-6 py-4 border-t border-zinc-800/50">
    <button
        type="button"
        onclick={oncancel}
        class="px-4 py-2 rounded-lg text-sm font-bold text-zinc-400 hover:text-white hover:bg-zinc-800/50 transition-colors"
    >
        {$_("create_instance.btn_cancel")}
    </button>
    <button
        type="button"
        onclick={next}
        class="px-6 py-2 rounded-lg text-sm font-bold bg-green-600 hover:bg-green-500 text-white shadow-lg shadow-green-900/20 transition-all active:scale-95"
    >
        {$_("create_instance.btn_continue")}
    </button>
</div>
