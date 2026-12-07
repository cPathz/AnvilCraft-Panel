<script module>
    import devIcon from "$lib/assets/dev_icon.png";
</script>

<script lang="ts">
    import { appState, type Instance } from "$lib/runes/store.svelte";
    import { instanceIcon, useDefaultIconOnError } from "$lib/utils/instanceIcon";
    import { locale, _ } from "svelte-i18n";

    let instances = $derived(appState.instances);
    let selectedId = $derived(appState.selectedInstance?.id);

    function toggleLanguage() {
        $locale = $locale === 'es' ? 'en' : 'es';
    }

    let hoveredLabel = $state<string | null>(null);
    let tooltipTop = $state(0);

    function handleMouseEnter(e: MouseEvent, label: string) {
        const target = e.currentTarget as HTMLElement;
        const rect = target.getBoundingClientRect();
        hoveredLabel = label;
        // Calculate center of the item relative to the viewport,
        // but since we render tooltip fixed/absolute, let's use clientY or rect.top
        // We will position the tooltip fixed to avoid any containment issues.
        tooltipTop = rect.top + rect.height / 2;
    }

    function handleMouseLeave() {
        hoveredLabel = null;
    }
</script>

<nav class="rail">
    <!-- 8 & 7: Contenedor Superior (Fijo) -->
    <div class="fixed-container top">
        <!-- 8: Inicio -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
            class="icon-wrapper"
            aria-label="Inicio"
            class:selected={appState.view === "home" &&
                appState.selectedInstance === null}
            onclick={() => {
                appState.view = "home";
                appState.selectedInstance = null;
            }}
            onmouseenter={(e) => handleMouseEnter(e, $_("nav.home"))}
            onmouseleave={handleMouseLeave}
        >
            <!-- 5: Barrita indicador (Also for Home) -->
            <div class="pill"></div>

            <div class="icon home-icon">
                <svg
                    width="24"
                    height="24"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    ><path d="M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"
                    ></path><polyline points="9 22 9 12 15 12 15 22"
                    ></polyline></svg
                >
            </div>
            <!-- REMOVED CSS TOOLTIP -->
        </div>
        <!-- 7: Aplicaciones -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
            class="icon-wrapper"
            aria-label="Aplicaciones"
            class:selected={appState.view === "instances" &&
                appState.selectedInstance === null}
            onclick={() => {
                appState.view = "instances";
                appState.selectedInstance = null;
            }}
            onmouseenter={(e) => handleMouseEnter(e, $_("nav.apps"))}
            onmouseleave={handleMouseLeave}
        >
            <div class="pill"></div>
            <div class="icon apps-icon">
                <svg
                    width="24"
                    height="24"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    ><rect x="3" y="3" width="7" height="7"></rect><rect
                        x="14"
                        y="3"
                        width="7"
                        height="7"
                    ></rect><rect x="14" y="14" width="7" height="7"
                    ></rect><rect x="3" y="14" width="7" height="7"></rect></svg
                >
            </div>
            <!-- REMOVED CSS TOOLTIP -->
        </div>
    </div>

    <!-- 6: Separador Superior (Fijo) -->
    <div class="separator"></div>

    <!-- 4: Área de Instancias (Flexible y Desplazable) -->
    <div class="scroller instance-area">
        {#each instances as instance (instance.id)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
                class="icon-wrapper instance-item"
                class:selected={selectedId === instance.id}
                class:running={instance.state === "Running"}
                onclick={() => (appState.selectedInstance = instance)}
                onmouseenter={(e) => handleMouseEnter(e, instance.name)}
                onmouseleave={handleMouseLeave}
            >
                <!-- 5: Barrita indicador -->
                <div class="pill"></div>

                <img
                    src={instanceIcon(instance.icon)}
                    onerror={useDefaultIconOnError}
                    alt={instance.name}
                    class="icon instance-icon"
                />
            </div>
        {/each}
    </div>

    <!-- 3: Separador Inferior (Fijo) -->
    <div class="separator"></div>

    <!-- 2 & 1: Contenedor Inferior (Fijo) -->
    <div class="fixed-container bottom">
        <!-- Language Toggle and Dev Mode (Only visible in Development) -->
        {#if import.meta.env.DEV}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
                class="icon-wrapper lang-toggle"
                aria-label="Toggle Language"
                class:es-active={$locale === "es"}
                onclick={toggleLanguage}
                onmouseenter={(e) => handleMouseEnter(e, `Idioma: ${$locale?.toUpperCase()}`)}
                onmouseleave={handleMouseLeave}
            >
                <div class="pill"></div>
                <div class="icon lang-icon">
                    <svg
                        width="24"
                        height="24"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    >
                        <circle cx="12" cy="12" r="10"></circle>
                        <line x1="2" y1="12" x2="22" y2="12"></line>
                        <path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"></path>
                    </svg>
                </div>
            </div>

            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
                class="icon-wrapper dev-mode"
                aria-label="Dev Mode"
                class:selected={appState.view === "dev"}
                onclick={() => {
                    appState.view = "dev";
                    appState.selectedInstance = null;
                }}
                onmouseenter={(e) => handleMouseEnter(e, "Dev Mode")}
                onmouseleave={handleMouseLeave}
            >
                <div class="pill"></div>
                <div class="icon">
                    <img src={devIcon} alt="Dev" class="dev-icon-img" />
                </div>
            </div>
        {/if}

        <!-- 2: Botón de Agregar (+) -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
            class="icon-wrapper add-new"
            aria-label="Agregar"
            onclick={() => (appState.creatingInstance = true)}
            onmouseenter={(e) => handleMouseEnter(e, $_("nav.add_new"))}
            onmouseleave={handleMouseLeave}
        >
            <div class="icon add-icon">
                <svg
                    width="24"
                    height="24"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    ><line x1="12" y1="5" x2="12" y2="19"></line><line
                        x1="5"
                        y1="12"
                        x2="19"
                        y2="12"
                    ></line></svg
                >
            </div>
        </div>
        <!-- 1: Engrane de Ajustes -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
            class="icon-wrapper settings"
            class:selected={appState.view === "settings"}
            aria-label="Configuración"
            onclick={() => {
                appState.view = "settings";
                appState.selectedInstance = null;
            }}
            onmouseenter={(e) => handleMouseEnter(e, $_("nav.settings"))}
            onmouseleave={handleMouseLeave}
            style="margin-bottom: 5px;"
        >
            <div class="icon settings-icon">
                <svg
                    width="24"
                    height="24"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    ><circle cx="12" cy="12" r="3"></circle><path
                        d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"
                    ></path></svg
                >
            </div>
        </div>
    </div>

    <!-- Global Floating Tooltip -->
    {#if hoveredLabel}
        <div class="floating-tooltip" style="top: {tooltipTop}px">
            {hoveredLabel}
        </div>
    {/if}
</nav>

<style>
    .rail {
        width: 80px;
        /* User Darkened Gradient: #192232 to #0f1520 */
        background: linear-gradient(180deg, #192232 0%, #0f1520 100%);
        border-right: 1px solid rgba(255, 255, 255, 0.05);
        display: flex;
        flex-direction: column;
        align-items: center;
        height: 100vh;
        flex-shrink: 0;
        padding: 12px 0;
        box-sizing: border-box;
    }

    .fixed-container {
        display: flex;
        flex-direction: column;
        align-items: center;
        width: 100%;
        gap: 8px;
        flex-shrink: 0;
    }

    .instance-area {
        width: 100%;
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        flex-grow: 1;
        overflow-y: auto;
        scrollbar-width: none;
        padding: 8px 0;
    }

    .instance-area::-webkit-scrollbar {
        display: none;
    }

    .separator {
        width: 32px;
        height: 1px;
        background-color: rgba(255, 255, 255, 0.08);
        margin: 8px 0;
        flex-shrink: 0;
    }

    /* Icon Styles */
    .icon-wrapper {
        position: relative;
        cursor: pointer;
        width: 80px;
        height: 48px;
        display: flex;
        align-items: center;
        justify-content: center;
        margin-bottom: 1px;
        transition: background-color 0.2s;
    }

    .icon-wrapper:hover {
        background-color: rgba(59, 130, 246, 0.05); /* Ion Blue Hover Tint */
    }

    .icon {
        width: 44px;
        height: 44px;
        border-radius: 10px;
        background-color: transparent;
        transition: all 0.2s ease;
        display: flex;
        align-items: center;
        justify-content: center;
        color: #71717a; /* Zinc-500 (Dimmed) */
    }

    /* Hover State */
    .icon-wrapper:hover .icon {
        color: #d4d4d8; /* Zinc-300 */
        transform: scale(1.05);
        text-shadow: 0 0 10px rgba(59, 130, 246, 0.3);
    }

    /* Active/Selected State - Ion Glow Blue */
    .icon-wrapper.selected .icon {
        background-color: rgba(59, 130, 246, 0.15);
        color: #60a5fa; /* Blue-400 */
        box-shadow: 0 0 20px rgba(59, 130, 246, 0.15);
        border: 1px solid rgba(59, 130, 246, 0.1);
    }

    /* Running State Glow - Golden/Orange Gradient */
    .icon-wrapper.running .icon {
        box-shadow:
            0 0 15px rgba(245, 158, 11, 0.5),
            inset 0 0 10px rgba(245, 158, 11, 0.2);
        border: 1px solid rgba(245, 158, 11, 0.4);
        animation: pulse-gold 2s infinite;
    }

    @keyframes pulse-gold {
        0% {
            box-shadow:
                0 0 15px rgba(245, 158, 11, 0.5),
                inset 0 0 10px rgba(245, 158, 11, 0.2);
        }
        50% {
            box-shadow:
                0 0 25px rgba(245, 158, 11, 0.7),
                inset 0 0 15px rgba(245, 158, 11, 0.3);
        }
        100% {
            box-shadow:
                0 0 15px rgba(245, 158, 11, 0.5),
                inset 0 0 10px rgba(245, 158, 11, 0.2);
        }
    }

    .dev-icon-img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        border-radius: 10px; /* Same as .icon */
    }

    .add-new .icon {
        color: #4ade80; /* Green-400 */
        background-color: rgba(34, 197, 94, 0.1);
        border: 1px solid rgba(34, 197, 94, 0.2);
    }

    .add-new:hover .icon {
        background-color: rgba(34, 197, 94, 0.2);
        color: #86efac; /* Green-300 */
        box-shadow: 0 0 15px rgba(34, 197, 94, 0.4);
        transform: scale(1.05);
    }

    /* Language Toggle Debug Icon */
    .lang-toggle .icon {
        color: #60a5fa; /* Default/English state - Blue-400 */
        background-color: rgba(59, 130, 246, 0.1);
        border: 1px solid rgba(59, 130, 246, 0.2);
    }
    
    .lang-toggle:hover .icon {
        box-shadow: 0 0 15px rgba(59, 130, 246, 0.4);
        transform: scale(1.05);
    }

    /* Active Spanish State */
    .lang-toggle.es-active .icon {
        color: #fbbf24; /* Amber-400 */
        background-color: rgba(245, 158, 11, 0.1);
        border: 1px solid rgba(245, 158, 11, 0.2);
    }
    
    .lang-toggle.es-active:hover .icon {
        box-shadow: 0 0 15px rgba(245, 158, 11, 0.4);
        transform: scale(1.05);
    }

    /* Pill Indicator (Barrita) */
    .pill {
        position: absolute;
        left: 0;
        top: 50%;
        transform: translateY(-50%);
        width: 3px;
        height: 0px;
        background-color: #3b82f6; /* Ion Blue */
        border-top-right-radius: 4px;
        border-bottom-right-radius: 4px;
        opacity: 0;
        transition: all 0.2s ease;
        box-shadow: 0 0 10px rgba(59, 130, 246, 0.5);
    }

    .icon-wrapper.selected .pill {
        height: 24px;
        opacity: 1;
    }

    /* Floating Tooltip */
    .floating-tooltip {
        position: fixed; /* Fixed relative to viewport to avoid scroll clipping */
        left: 80px;
        background: #09090b; /* Zinc-950 */
        color: #e4e4e7;
        padding: 6px 12px;
        border-radius: 4px;
        font-size: 14px;
        font-weight: 600;
        white-space: nowrap;
        pointer-events: none;
        z-index: 9999;
        border: 1px solid rgba(255, 255, 255, 0.05);
        box-shadow: 0 4px 12px rgba(0, 0, 0, 0.5);
        transform: translateY(-50%); /* Center vertically on the coordinate */
        animation: tooltip-fade 0.1s ease-out;
    }

    @keyframes tooltip-fade {
        from {
            opacity: 0;
            transform: translateY(-50%) scale(0.95);
        }
        to {
            opacity: 1;
            transform: translateY(-50%) scale(1);
        }
    }

    .floating-tooltip::before {
        content: "";
        position: absolute;
        left: -4px;
        top: 50%;
        transform: translateY(-50%);
        border-top: 4px solid transparent;
        border-bottom: 4px solid transparent;
        border-right: 4px solid #09090b;
    }
</style>
