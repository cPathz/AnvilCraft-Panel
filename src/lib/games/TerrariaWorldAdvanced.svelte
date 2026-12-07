<script lang="ts">
    // "Ajustes avanzados del mundo" de Terraria (pedido de Luis: que no quede
    // nada fuera). Se usa al crear (todo editable) y en la pestaña Ajustes
    // (`worldCreated`: semilla, "mal" y semillas especiales solo se muestran,
    // porque valen solo al crear el mundo). Claves y valores:
    // docs/TERRARIA_SERVIDOR.md §9a y games/terraria/settings.rs.
    import { _ } from "svelte-i18n";
    import {
        JOURNEY_DEFAULT,
        JOURNEY_POWERS,
        MAX_ROLLBACKS,
        SPECIAL_SEEDS,
        WORLD_EVILS,
        ZENITH_INCLUDES,
        type TerrariaSettings,
    } from "./terraria";

    interface Props {
        s: TerrariaSettings;
        /** El mundo ya existe: lo de creación queda de solo lectura. */
        worldCreated?: boolean;
        /** Todo bloqueado (server corriendo). */
        disabled?: boolean;
        problems?: string[];
        /** Server oficial: no tiene opción para elegir el "mal" (es de TShock). */
        official?: boolean;
        /** tModLoader (Terraria 1.4.4.9): sin confirmar que lea las semillas especiales del config. */
        tml?: boolean;
    }

    let { s = $bindable(), worldCreated = false, disabled = false, problems = [], official = false, tml = false }: Props = $props();

    let locked = $derived(disabled || worldCreated);

    // Zenith activa las otras siete en el juego (y el backend las escribe):
    // se muestran marcadas y bloqueadas, sin cambiar lo que eligió Luis.
    let zenith = $derived(s.special_seeds.includes("zenith"));
    let byZenith = (key: string) => zenith && ZENITH_INCLUDES.includes(key);
    let has = (key: string) => s.special_seeds.includes(key) || byZenith(key);
    let warnRemix = $derived(has("remix"));
    let warnLegendary = $derived(s.difficulty === 2 && (has("fortheworthy") || zenith));

    function toggleSeed(key: string, on: boolean) {
        const rest = s.special_seeds.filter((k) => k !== key);
        s.special_seeds = on ? [...rest, key] : rest;
    }

    function setJourney(key: string, value: number) {
        const next = { ...s.journey_permissions };
        if (value === JOURNEY_DEFAULT) delete next[key];
        else next[key] = value;
        s.journey_permissions = next;
    }

    const inputCls =
        "w-full bg-black/20 border border-zinc-700 rounded-lg px-3 py-2 text-zinc-300 text-sm focus:outline-none focus:border-green-500/50 disabled:opacity-50";
</script>

<div class="rounded-xl border border-white/10 bg-white/[0.02]">
    <!-- Siempre a la vista (Luis prefirió que no fuera un desplegable). -->
    <div class="px-4 pt-3">
        <span class="text-sm font-bold text-white">{$_("terraria.adv_title")}</span>
    </div>

    <div class="px-4 pb-4 pt-3 space-y-5">
            {#if worldCreated}
                <p class="text-[11px] text-zinc-500">{$_("terraria.adv_created_note")}</p>
            {/if}

            <!-- Semilla y "mal" -->
            <div class="grid grid-cols-2 gap-3">
                <div class="space-y-1.5">
                    <label class="text-xs text-zinc-400" for="adv-seed">{$_("terraria.adv_seed")}</label>
                    <input id="adv-seed" type="text" maxlength="64" bind:value={s.seed} disabled={locked}
                        placeholder={$_("terraria.adv_seed_placeholder")}
                        class="{inputCls} {problems.includes('seed') ? 'border-red-500/60' : ''}" />
                    <p class="text-[11px] text-zinc-500">{$_("terraria.adv_secret_note")}</p>
                </div>
                {#if !official && !tml}
                <div class="space-y-1.5">
                    <label class="text-xs text-zinc-400" for="adv-evil">{$_("terraria.adv_evil")}</label>
                    <select id="adv-evil" bind:value={s.world_evil} disabled={locked} class={inputCls}>
                        {#each WORLD_EVILS as e}
                            <option value={e}>{$_(`terraria.evil_${e}`)}</option>
                        {/each}
                    </select>
                </div>
                {/if}
            </div>

            <!-- Semillas especiales -->
            {#if !tml}
            <div class="space-y-2">
                <span class="text-xs text-zinc-400">{$_("terraria.adv_special")}</span>
                <p class="text-[11px] text-zinc-500 -mt-1">{$_("terraria.adv_special_note")}</p>
                <div class="grid grid-cols-2 gap-2">
                    {#each SPECIAL_SEEDS as key}
                        <label class="flex items-start gap-2 text-sm text-zinc-300 rounded-lg px-2 py-1.5 hover:bg-white/5 {locked || byZenith(key) ? 'opacity-60' : ''}">
                            <input type="checkbox" class="mt-0.5" disabled={locked || byZenith(key)}
                                checked={has(key)}
                                onchange={(e) => toggleSeed(key, e.currentTarget.checked)} />
                            <span>{$_(`terraria.seed_${key}`)}<span class="block text-[11px] text-zinc-500">{byZenith(key) ? $_("terraria.seed_included_by_zenith") : $_(`terraria.seed_${key}_desc`)}</span></span>
                        </label>
                    {/each}
                </div>
                {#if warnRemix}
                    <p class="text-[11px] text-yellow-300/90 rounded-md bg-yellow-500/10 border border-yellow-500/20 px-2 py-1.5">{$_("terraria.warn_remix")}</p>
                {/if}
                {#if warnLegendary}
                    <p class="text-[11px] text-orange-300/90 rounded-md bg-orange-500/10 border border-orange-500/20 px-2 py-1.5">{$_("terraria.warn_legendary")}</p>
                {/if}
            </div>
            {/if}

            <!-- Respaldos -->
            <div class="space-y-1.5 max-w-xs">
                <label class="text-xs text-zinc-400" for="adv-rollbacks">{$_("terraria.adv_rollbacks")}</label>
                <input id="adv-rollbacks" type="number" min="0" max={MAX_ROLLBACKS} bind:value={s.rollbacks_to_keep} {disabled}
                    class="{inputCls} {problems.includes('rollbacks_to_keep') ? 'border-red-500/60' : ''}" />
                <p class="text-[11px] text-zinc-500">{$_("terraria.adv_rollbacks_note")}</p>
            </div>

            <!-- Permisos del modo Viaje -->
            {#if s.difficulty === 3}
                <div class="space-y-2">
                    <span class="text-xs text-zinc-400">{$_("terraria.adv_journey")}</span>
                    <p class="text-[11px] text-zinc-500 -mt-1">{$_("terraria.adv_journey_note")}</p>
                    <div class="grid grid-cols-1 gap-1.5">
                        {#each JOURNEY_POWERS as key}
                            <div class="flex items-center justify-between gap-3 text-sm">
                                <span class="text-zinc-300">{$_(`terraria.power_${key}`)}</span>
                                <select {disabled} class="bg-black/20 border border-zinc-700 rounded-md px-2 py-1 text-zinc-300 text-xs disabled:opacity-50"
                                    value={s.journey_permissions[key] ?? JOURNEY_DEFAULT}
                                    onchange={(e) => setJourney(key, Number(e.currentTarget.value))}>
                                    <option value={0}>{$_("terraria.perm_0")}</option>
                                    <option value={1}>{$_("terraria.perm_1")}</option>
                                    <option value={2}>{$_("terraria.perm_2")}</option>
                                </select>
                            </div>
                        {/each}
                    </div>
                </div>
            {:else}
                <p class="text-[11px] text-zinc-500">{$_("terraria.adv_journey_only")}</p>
            {/if}
    </div>
</div>
