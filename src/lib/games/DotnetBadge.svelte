<script lang="ts">
    // Indicador de qué .NET usa Terraria (pedido de Luis, 2026-11-22): TShock
    // está hecho para .NET 9 y corre sobre .NET 10 en "modo compatibilidad"
    // (DOTNET_ROLL_FORWARD). Ver docs/TERRARIA_SERVIDOR.md §10.2.
    import { _ } from "svelte-i18n";
    import type { TerrariaInfo } from "./terraria";

    interface Props {
        info: TerrariaInfo | null;
    }

    let { info }: Props = $props();
</script>

{#if info}
    <span
        class="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-md text-[11px] font-bold border {info.dotnet
            .roll_forward
            ? 'bg-violet-500/10 text-violet-300 border-violet-500/30'
            : 'bg-white/5 text-zinc-400 border-white/10'}"
        title={info.dotnet.roll_forward
            ? $_("terraria.dotnet_tooltip_compat", { values: { version: info.dotnet.version } })
            : $_("terraria.dotnet_tooltip", { values: { version: info.dotnet.version } })}
    >
        <span>.NET {info.dotnet.version}</span>
        {#if info.dotnet.roll_forward}
            <span class="text-violet-400/80">· {$_("terraria.dotnet_compat")}</span>
        {/if}
    </span>
{/if}
