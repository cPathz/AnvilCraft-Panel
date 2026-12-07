<script lang="ts">
    // Ícono pixel art de un juego (ver `gamePixels` en ./index.ts).
    import { gamePixels, type GameId } from "./index";

    interface Props {
        game: GameId;
        size?: number;
        title?: string;
    }

    let { game, size = 16, title }: Props = $props();
    let pixels = $derived(gamePixels(game));
</script>

<svg
    viewBox="0 0 16 16"
    width={size}
    height={size}
    shape-rendering="crispEdges"
    role={title ? "img" : undefined}
    aria-hidden={title ? undefined : "true"}
    aria-label={title}
    class="shrink-0"
>
    {#if title}<title>{title}</title>{/if}
    {#each pixels as p}
        <rect x={p.x} y={p.y} width="1" height="1" fill={p.fill} />
    {/each}
</svg>
