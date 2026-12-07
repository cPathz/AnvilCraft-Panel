<!--
  Botón de la pestaña "Internet" en el detalle de una instancia. No aparece
  si el build no trae el módulo.
-->
<script lang="ts">
    import { onMount } from "svelte";
    import { fade } from "svelte/transition";
    import { _ } from "svelte-i18n";
    import { isModuleAvailable } from "../available";
    import { MODULE_ID } from "./api";

    let { active, onclick }: { active: boolean; onclick: () => void } = $props();
    let available = $state(false);

    onMount(async () => {
        available = await isModuleAvailable(MODULE_ID);
    });
</script>

{#if available}
    <button
        {onclick}
        class="pb-2 text-sm font-bold relative transition-colors select-none {active ? 'text-white' : 'text-zinc-500 hover:text-zinc-300'}"
    >
        {$_("modules.internet.tab")}
        {#if active}
            <div class="absolute bottom-0 left-0 w-full h-0.5 bg-blue-500 shadow-[0_0_10px_rgba(59,130,246,0.5)]" transition:fade></div>
        {/if}
    </button>
{/if}
