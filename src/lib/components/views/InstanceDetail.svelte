<script lang="ts">
    import { useDefaultIconOnError } from "$lib/utils/instanceIcon";
    import { appState, type Instance } from "$lib/runes/store.svelte";
    import { invoke } from "@tauri-apps/api/core";
    import { tick } from "svelte";
    import { fade } from "svelte/transition";
    import { _ } from "svelte-i18n";
    import { get } from "svelte/store";
    import { toast } from "$lib/runes/toast.svelte";
    import IconPicker from "$lib/components/modals/IconPicker.svelte";

    import ConsoleView from "$lib/components/console/ConsoleView.svelte";
    import InstanceSettings from "$lib/components/settings/InstanceSettings.svelte";
    import AddonsView from "$lib/components/views/AddonsView.svelte";
    import ErrorLogView from "$lib/components/console/ErrorLogView.svelte";
    import { gameOf } from "$lib/games";
    import GameIcon from "$lib/games/GameIcon.svelte";
    import UsageMeter from "$lib/components/views/UsageMeter.svelte";
    import TerrariaSettingsView from "$lib/games/TerrariaSettingsView.svelte";
    import { terrariaTypeLabel } from "$lib/games/terraria";
    import TerrariaModsPanel from "$lib/games/TerrariaModsPanel.svelte";
    import InternetTabButton from "$lib/modules/internet/InternetTabButton.svelte";
    import InternetInstanceTab from "$lib/modules/internet/InternetInstanceTab.svelte";

    let instance = $derived(appState.selectedInstance!);
    // El juego sale del motor (D1). Desconocido = no se asume Minecraft.
    let game = $derived(gameOf(instance.loader));
    // tModLoader: sus mods tienen pestaña propia (pedido de Luis, 2026-12-03).
    let isTml = $derived(instance.loader === "TModLoader");
    let addonsLoading = $state(false);
    let addonsView = $state<any>(null);

    // Ensure runtime exists
    $effect(() => {
        if (instance) appState.ensureRuntime(instance.id);
    });

    // Derived from runtime store for persistence
    let runtime = $derived(
        appState.getRuntime(instance.id) || { issues: [], activeTab: "console", addonsType: 'none' },
    );
    // Plugins/mods: el juego tiene que soportarlos y el motor también
    // (`get_instance_addons_type`).
    let showAddons = $derived((game?.capabilities.addons ?? false) && runtime.addonsType !== "none");

    // Detect Addons Type
    $effect(() => {
        if (instance && runtime.addonsType === 'none') {
            invoke("get_instance_addons_type", { id: instance.id })
                .then((type: any) => {
                    const r = appState.getRuntime(instance.id);
                    if (r) r.addonsType = type as any;
                })
                .catch(console.error);
        }
    });

    // Tab Management
    let activeTab = $derived(runtime.activeTab);
    function setActiveTab(tab: "console" | "settings" | "addons" | "tmlmods" | "errors" | "internet") {
        appState.ensureRuntime(instance.id);
        const r = appState.getRuntime(instance.id);
        if (r) r.activeTab = tab;
    }

    // State derived from Instance
    let isServerRunning = $derived(
        instance.state === "Running" || instance.state === "Starting",
    );

    // Settings Dirty State (Bound from InstanceSettings)
    let settingsIsDirty = $state(false);
    let showConfirmModal = $state(false);
    let pendingTab = $state<"console" | "settings" | "addons" | "tmlmods" | "errors" | "internet" | null>(null);

    // --- Tab Interception Logic ---
    function handleTabChange(tab: "console" | "settings" | "addons" | "tmlmods" | "errors" | "internet") {
        if (activeTab === "settings" && tab !== "settings" && settingsIsDirty) {
            pendingTab = tab;
            showConfirmModal = true;
        } else {
            setActiveTab(tab);
        }
    }

    function confirmDiscard() {
        // We can't force discard in child easily without reference?
        // Actually, if we switch tab, the component unmounts and state is lost?
        // Yes, if we switch tab, InstanceSettings unmounts and its local state (formSettings) is lost/reset next mount.
        // So "Confirm Discard" just means "Allow Switch".
        showConfirmModal = false;
        if (pendingTab) {
            setActiveTab(pendingTab);
            pendingTab = null;
        }
    }

    function cancelDiscard() {
        showConfirmModal = false;
        pendingTab = null;
    }

    // --- Instance Actions ---
    async function toggleServer() {
        if (instance.state === "Installing") {
            // UI gate should normally prevent this, but guard defensively
            // against rapid double-clicks where the state may have just changed.
            return;
        }
        if (instance.state === "Stopped" || instance.state === "Error") {
            try {
                await invoke("start_instance", { id: instance.id });
            } catch (e) {
                console.error(e);
                const msg = String(e);
                const missing = msg.match(/^Program not found: (.+)$/);
                if (missing) {
                    // Falta el programa del server: casi siempre Java.
                    const program = missing[1];
                    const key = /java/i.test(program) ? "instance_detail.toast_java_missing" : "instance_detail.toast_program_missing";
                    toast.error(get(_)(key, { values: { program } }));
                } else {
                    toast.error(get(_)("instance_detail.toast_start_error") + e);
                }
            }
        } else {
            try {
                await invoke("stop_instance", { id: instance.id });
            } catch (e) {
                console.error(e);
            }
        }
    }

    let showKillConfirm = $state(false);

    async function forceKill() {
        showKillConfirm = true;
    }

    async function confirmForceKill() {
        showKillConfirm = false;
        try {
            await invoke("kill_instance", { id: instance.id });
        } catch (e) {
            console.error(e);
            toast.error(get(_)("instance_detail.toast_kill_error") + e);
        }
    }

    let consoleView = $state<any>();

    let showDeleteModal = $state(false);
    async function deleteInstance() {
        if (!instance) return;
        try {
            await invoke("delete_instance", { id: instance.id });
            const instances = await invoke("read_instances");
            appState.instances = instances as Instance[];
            appState.selectedInstance = null;
            appState.view = "instances";
        } catch (e) {
            console.error("Failed to delete instance:", e);
            toast.error(get(_)("instance_detail.toast_delete_error") + e);
        } finally {
            showDeleteModal = false;
        }
    }

    function openFolder() {
        invoke("open_instances_folder", { slug: instance.path });
    }

    // --- Icon Picker Logic ---
    let showIconPicker = $state(false);
    async function handleIconSelected(newIcon: string) {
        showIconPicker = false;
        try {
            await invoke("update_instance_icon", {
                id: instance.id,
                icon: newIcon,
            });
            if (appState.selectedInstance)
                appState.selectedInstance.icon = newIcon;

            // Refetch to sync list
            const idx = appState.instances.findIndex(
                (i) => i.id === instance.id,
            );
            if (idx !== -1) appState.instances[idx].icon = newIcon;
        } catch (e) {
            console.error(e);
        }
    }

    // --- Renaming Logic ---
    let isEditingName = $state(false);
    let editedName = $state("");

    function startEditName() {
        editedName = instance.name;
        isEditingName = true;
    }

    function cancelEditName() {
        isEditingName = false;
    }

    async function saveName() {
        const trimmedName = editedName.trim();
        if (!trimmedName || trimmedName === instance.name) {
            isEditingName = false;
            return;
        }

        if (trimmedName.length > 30) {
            toast.error(get(_)("instance_detail.toast_name_too_long"));
            return;
        }

        try {
            await invoke("update_instance_name", {
                id: instance.id,
                name: trimmedName,
            });
            
            // Update local state
            if (appState.selectedInstance) {
                appState.selectedInstance.name = editedName;
            }

            // Sync globally
            const idx = appState.instances.findIndex(i => i.id === instance.id);
            if (idx !== -1) appState.instances[idx].name = editedName;

            isEditingName = false;
            toast.success(get(_)("instance_detail.toast_name_updated"));
        } catch (e) {
            console.error(e);
            toast.error(get(_)("instance_detail.toast_name_error") + e);
        }
    }
</script>

<div
    class="h-full flex flex-col bg-[#0f172a] text-zinc-100 relative overflow-hidden"
>
    <!-- Ambient Background -->
    {#if instance.icon}
        <div class="absolute inset-0 z-0">
            <img
                src={instance.icon}
                onerror={useDefaultIconOnError}
                alt=""
                class="w-full h-full object-cover opacity-5 blur-md scale-150 transition-all duration-700"
            />
            <div
                class="absolute inset-0 bg-gradient-to-b from-[#0f172a]/90 to-[#0f172a]/95"
            ></div>
        </div>
    {/if}
    <!-- Header -->
    <div
        class="h-20 border-b border-[#1e293b] flex items-center justify-between px-6 shrink-0 bg-[#0f172a]/50 backdrop-blur-md z-30"
    >
        <div class="flex items-center gap-3">
            <!-- Icon -->
            <div class="relative group shrink-0">
                <button
                    onclick={() => (showIconPicker = true)}
                    class="w-[58px] h-[58px] rounded-2xl bg-[#1e293b] flex items-center justify-center overflow-hidden border border-white/10 shadow-lg transition-transform active:scale-95 group-hover:border-blue-500/50 select-none"
                >
                    {#if instance.icon}
                        <img
                            src={instance.icon}
                            onerror={useDefaultIconOnError}
                            alt="Icon"
                            class="w-full h-full object-cover"
                        />
                    {:else}
                        <span class="text-zinc-500 text-sm font-bold"
                            >{instance.name.substring(0, 2).toUpperCase()}</span
                        >
                    {/if}

                    <!-- Edit Overlay -->
                    <div
                        class="absolute inset-0 bg-black/60 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity"
                    >
                        <svg
                            width="16"
                            height="16"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="white"
                            stroke-width="2"
                            ><path
                                d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"
                            /><path
                                d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"
                            /></svg
                        >
                    </div>
                </button>
            </div>

            <!-- Info -->
            <div class="flex flex-col justify-center gap-1">
                {#if isEditingName}
                    <div class="flex items-center gap-2 mb-1" transition:fade>
                        <input
                            type="text"
                            bind:value={editedName}
                            onkeydown={(e) => {
                                if (e.key === "Enter") saveName();
                                if (e.key === "Escape") cancelEditName();
                            }}
                            maxlength="30"
                            autocomplete="off"
                            autofocus
                            class="bg-[#0f172a] border-2 border-blue-500/50 rounded-lg px-2 py-1 text-[20px] font-bold text-white focus:outline-none shadow-[0_0_15px_rgba(59,130,246,0.2)] w-64"
                        />
                        <button 
                            onclick={saveName}
                            class="p-1.5 bg-blue-500 hover:bg-blue-400 text-white rounded-lg transition-colors shadow-lg shadow-blue-500/20"
                        >
                            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"></polyline></svg>
                        </button>
                        <button 
                            onclick={cancelEditName}
                            class="p-1.5 bg-zinc-800 hover:bg-zinc-700 text-zinc-400 rounded-lg transition-colors"
                        >
                            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><line x1="18" y1="6" x2="6" y2="18"></line><line x1="6" y1="6" x2="18" y2="18"></line></svg>
                        </button>
                    </div>
                {:else}
                    <div class="flex items-center gap-2 group/name">
                        <h1
                            class="text-[22px] translate-y-[3px] font-bold text-white leading-none tracking-tight shadow-black drop-shadow-sm mb-1"
                        >
                            {instance.name}
                        </h1>
                        <button
                            onclick={startEditName}
                            class="p-1 rounded-md text-zinc-600 hover:text-blue-400 hover:bg-blue-400/10 opacity-0 group-hover/name:opacity-100 transition-all active:scale-90"
                            title={$_("instance_detail.tooltip_rename")}
                        >
                            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"></path><path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"></path></svg>
                        </button>
                    </div>
                {/if}
                <div class="flex items-center gap-3">
                    <span
                        class="-ml-0.5 translate-y-[4px] px-2 py-0.5 rounded-md text-[11px] font-bold capitalize tracking-wider bg-white/5 text-zinc-400 border border-white/5 backdrop-blur-sm flex items-center gap-1"
                    >
                        {#if game}
                            <GameIcon game={game.id} size={12} />
                        {/if}
                        {#if game?.id === "terraria"}
                            <!-- En Terraria `version` es la del juego y `build` la de TShock. -->
                            <span>Terraria {instance.version} · {terrariaTypeLabel(instance.loader, $_)} {instance.build ?? ""}</span>
                        {:else}
                            <span>{game?.name ?? $_("instance_detail.game_unknown")} · {instance.loader || "Vanilla"} {instance.version}</span>
                            {#if instance.build && instance.build !== instance.version}
                                <span>- {instance.build.replace('-experimental', '').replace('-snapshot', '')}</span>
                            {/if}
                        {/if}
                        {#if instance.version.includes('-pre') || instance.version.includes('-rc') || /^\d{2}w\d{2}[a-z]/i.test(instance.version) || instance.version.toLowerCase().includes('pre-release') || (instance.build?.includes('-snapshot') ?? false)}
                            <span title="Snapshot / Pre-release" class="text-purple-400 text-[13px] drop-shadow-md -translate-y-[2.5px] inline-block">📸</span>
                        {:else if instance.build?.includes('-experimental')}
                            <span title="Experimental" class="text-yellow-500 text-[13px] drop-shadow-md -translate-y-[2.5px] inline-block">🧪</span>
                        {/if}
                    </span>

                    <!-- Status -->
                    <span
                        class="flex items-center gap-1.5 text-xs font-medium backdrop-blur-sm px-2 py-0.5 rounded-full bg-black/20 border border-white/5 {instance.state ===
                        'Running'
                            ? 'text-green-400'
                            : instance.state === 'Starting' || instance.state === 'Stopping'
                              ? 'text-yellow-400'
                              : instance.state === 'Error'
                                ? 'text-red-400'
                                : 'text-zinc-500'}"
                    >
                        <span class="relative flex h-2 w-2">
                            {#if instance.state === "Running" || instance.state === "Starting" || instance.state === "Stopping"}
                                <span
                                    class="animate-ping absolute inline-flex h-full w-full rounded-full opacity-75 {instance.state ===
                                    'Running'
                                        ? 'bg-green-400'
                                        : 'bg-yellow-400'}"
                                ></span>
                            {/if}
                            <span
                                class="relative inline-flex rounded-full h-2 w-2 {instance.state ===
                                'Running'
                                    ? 'bg-green-500'
                                    : instance.state === 'Starting' || instance.state === 'Stopping'
                                      ? 'bg-yellow-500'
                                      : instance.state === 'Error'
                                        ? 'bg-red-500'
                                        : 'bg-zinc-600'}"
                            ></span>
                        </span>
                        {$_(`instance_detail.status_${instance.state.toLowerCase()}`)}
                    </span>

                    <!-- RAM y CPU mientras corre (medidor discreto) -->
                    <UsageMeter instanceId={instance.id} running={instance.state === "Running"} />

                    <!-- Separator -->
                    <span class="w-1 h-1 rounded-full bg-zinc-700"></span>

                    <!-- Open Folder Action -->
                    <button
                        onclick={openFolder}
                        class="text-xs text-zinc-500 hover:text-blue-400 transition-colors flex items-center gap-1.5 group/folder"
                        title={$_("instance_detail.tooltip_folder")}
                    >
                        <svg
                            class="w-3.5 h-3.5 group-hover/folder:stroke-blue-400 transition-colors"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        >
                            <path
                                d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"
                            />
                        </svg>
                        {$_("instance_detail.btn_folder")}
                    </button>

                    <!-- Console Controls (Only when tab is console) -->
                    {#if activeTab === "console" && consoleView}
                        <span class="w-1 h-1 rounded-full bg-zinc-700"></span>

                        <!-- Clear Console -->
                        <button
                            onclick={() => consoleView.clearLogs()}
                            class="p-1.5 rounded-lg text-zinc-500 hover:text-red-400 hover:bg-red-400/5 transition-all"
                            title={$_("instance_detail.btn_clear_console")}
                        >
                            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18" /><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" /><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" /></svg>
                        </button>

                        <!-- Vertical Separator -->
                        <div class="w-px h-4 bg-zinc-700/40 mx-1"></div>

                        <!-- Console Settings (Ajustes) -->
                        <button
                            onclick={() => (appState.applyConsoleSettings = !appState.applyConsoleSettings)}
                            class="p-1.5 rounded-lg transition-all {appState.applyConsoleSettings
                                ? 'bg-blue-500/15 text-blue-400 border-blue-500/30'
                                : 'text-zinc-500 hover:text-zinc-300 border-transparent hover:bg-white/5'} border"
                            title={$_("instance_detail.label_settings")}
                        >
                            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>
                        </button>

                        <!-- Text Wrap (Wrap) -->
                        <button
                            onclick={() => (appState.wrapConsoleText = !appState.wrapConsoleText)}
                            class="p-1.5 rounded-lg transition-all {appState.wrapConsoleText
                                ? 'bg-blue-500/15 text-blue-400 border-blue-500/30'
                                : 'text-zinc-500 hover:text-zinc-300 border-transparent hover:bg-white/5'} border"
                            title={$_("instance_detail.label_wrap")}
                        >
                            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 10 4 15 9 20"></polyline><path d="M20 4v7a4 4 0 0 1-4 4H4"></path></svg>
                        </button>

                        <!-- Compact Mode (Compacto) -->
                        <button
                            onclick={() => (appState.hideConsoleLevels = !appState.hideConsoleLevels)}
                            class="p-1.5 rounded-lg transition-all {appState.hideConsoleLevels
                                ? 'bg-blue-500/15 text-blue-400 border-blue-500/30'
                                : 'text-zinc-500 hover:text-zinc-300 border-transparent hover:bg-white/5'} border"
                            title={$_("instance_detail.label_compact")}
                        >
                            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24"></path><line x1="1" y1="1" x2="23" y2="23"></line></svg>
                        </button>

                        <!-- Time Toggle (Hora) -->
                        <button
                            onclick={() => (appState.showConsoleTimestamps = !appState.showConsoleTimestamps)}
                            class="p-1.5 rounded-lg transition-all {appState.showConsoleTimestamps
                                ? 'bg-blue-500/15 text-blue-400 border-blue-500/30'
                                : 'text-zinc-500 hover:text-zinc-300 border-transparent hover:bg-white/5'} border"
                            title={$_("instance_detail.label_time")}
                        >
                            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><polyline points="12 6 12 12 16 14"></polyline></svg>
                        </button>
                    {/if}
                </div>
            </div>
        </div>

        <div class="flex items-center gap-3">
            {#if instance.state === "Running" || instance.state === "Starting"}
                <button
                    onclick={forceKill}
                    class="p-2.5 rounded-xl bg-red-500/10 text-red-500 hover:bg-red-500/20 transition-all border border-red-500/20 active:scale-95"
                    title={$_("instance_detail.btn_force_stop")}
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
                    >
                        <circle cx="9" cy="12" r="1" />
                        <circle cx="15" cy="12" r="1" />
                        <path d="M8 20v2h8v-2" />
                        <path d="M12.5 17l-.5-1-.5 1h1z" />
                        <path
                            d="M16 20a2 2 0 0 0 1.56-3.25 8 8 0 1 0-11.12 0A2 2 0 0 0 8 20"
                        />
                    </svg>
                </button>
            {/if}

            <button
                onclick={toggleServer}
                disabled={instance.state === "Installing"}
                title={instance.state === "Installing"
                    ? $_("instance_detail.status_installing")
                    : instance.state === "Running" || instance.state === "Starting"
                        ? $_("instance_detail.btn_stop")
                        : $_("instance_detail.btn_start")}
                class="h-10 w-32 justify-center rounded-xl font-bold text-sm shadow-xl transition-all flex items-center gap-2 active:scale-95 select-none disabled:opacity-50 disabled:cursor-not-allowed disabled:active:scale-100 disabled:hover:from-green-500 disabled:hover:to-green-600 {instance.state ===
                    'Running' || instance.state === 'Starting'
                    ? 'bg-gradient-to-br from-red-500 to-red-600 hover:from-red-400 hover:to-red-500 text-white shadow-red-500/20'
                    : 'bg-gradient-to-br from-green-500 to-green-600 hover:from-green-400 hover:to-green-500 text-white shadow-green-500/20'}"
            >
                {#if instance.state === "Installing"}
                    <svg
                        class="animate-spin"
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2.5"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><path d="M21 12a9 9 0 1 1-6.219-8.56" /></svg
                    >
                    {$_("instance_detail.status_installing")}
                {:else if instance.state === "Running" || instance.state === "Starting"}
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="currentColor"
                        stroke="none"
                        ><rect x="6" y="4" width="4" height="16" rx="1" /><rect
                            x="14"
                            y="4"
                            width="4"
                            height="16"
                            rx="1"
                        /></svg
                    >
                    {$_("instance_detail.btn_stop")}
                {:else}
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="currentColor"
                        stroke="none"><path d="M5 3l14 9-14 9V3z" /></svg
                    >
                    {$_("instance_detail.btn_start")}
                {/if}
            </button>
        </div>
    </div>

    <!-- Navigation Tabs -->
    <div
        class="h-[46px] shrink-0 px-6 flex items-end justify-between border-b border-white/5 relative z-20"
    >
        <div class="flex gap-6">
            <button
                onclick={() => handleTabChange("console")}
                class="pb-2 text-sm font-bold relative transition-colors select-none {activeTab ===
                'console'
                    ? 'text-white'
                    : 'text-zinc-500 hover:text-zinc-300'}"
            >
                {$_("instance_detail.tab_console")}
                {#if activeTab === "console"}
                    <div
                        class="absolute bottom-0 left-0 w-full h-0.5 bg-blue-500 shadow-[0_0_10px_rgba(59,130,246,0.5)]"
                        transition:fade
                    ></div>
                {/if}
            </button>
            <button
                onclick={() => handleTabChange("settings")}
                class="pb-2 text-sm font-bold relative transition-colors select-none {activeTab ===
                'settings'
                    ? 'text-white'
                    : 'text-zinc-500 hover:text-zinc-300'}"
            >
                {$_("instance_detail.tab_settings")}
                {#if activeTab === "settings"}
                    <div
                        class="absolute bottom-0 left-0 w-full h-0.5 bg-blue-500 shadow-[0_0_10px_rgba(59,130,246,0.5)]"
                        transition:fade
                    ></div>
                {/if}
            </button>

            {#if showAddons}
                <button
                    onclick={() => handleTabChange("addons")}
                    class="pb-2 text-sm font-bold relative transition-colors select-none capitalize {activeTab ===
                    'addons'
                        ? 'text-white'
                        : 'text-zinc-500 hover:text-zinc-300'}"
                >
                    {runtime.addonsType}
                    {#if activeTab === "addons"}
                        <div
                            class="absolute bottom-0 left-0 w-full h-0.5 bg-blue-500 shadow-[0_0_10px_rgba(59,130,246,0.5)]"
                            transition:fade
                        ></div>
                    {/if}
                </button>
            {/if}

            {#if isTml}
                <button
                    onclick={() => handleTabChange("tmlmods")}
                    class="pb-2 text-sm font-bold relative transition-colors select-none {activeTab ===
                    'tmlmods'
                        ? 'text-white'
                        : 'text-zinc-500 hover:text-zinc-300'}"
                >
                    {$_("instance_detail.tab_mods")}
                    {#if activeTab === "tmlmods"}
                        <div
                            class="absolute bottom-0 left-0 w-full h-0.5 bg-blue-500 shadow-[0_0_10px_rgba(59,130,246,0.5)]"
                            transition:fade
                        ></div>
                    {/if}
                </button>
            {/if}

            <InternetTabButton active={activeTab === "internet"} onclick={() => handleTabChange("internet")} />

            <button
                onclick={() => handleTabChange("errors")}
                class="pb-2 text-sm font-bold relative transition-colors select-none flex items-center gap-2 {activeTab ===
                'errors'
                    ? 'text-white'
                    : 'text-zinc-500 hover:text-zinc-300'}"
            >
                {$_("instance_detail.tab_errors")}
                <!-- Badge -->
                <span class="flex h-4 min-w-[1rem] px-1 items-center justify-center rounded-full text-[10px] font-bold transition-all border {runtime.issues.length > 0 
                    ? 'bg-red-500 text-white border-red-400/50 shadow-lg shadow-red-500/20' 
                    : 'bg-zinc-800 text-zinc-500 border-white/5 shadow-inner'}">
                    {runtime.issues.length}
                </span>
                
                {#if activeTab === "errors"}
                    <div
                        class="absolute bottom-0 left-0 w-full h-0.5 bg-blue-500 shadow-[0_0_10px_rgba(59,130,246,0.5)]"
                        transition:fade
                    ></div>
                {/if}
            </button>
        </div>

        {#if !isServerRunning && activeTab === "settings"}
            <button
                onclick={() => (showDeleteModal = true)}
                class="mb-2 text-xs font-bold text-red-500/50 hover:text-red-500 hover:bg-red-500/10 px-3 py-1.5 rounded-lg transition-all flex items-center gap-2 select-none"
            >
                <svg
                    width="14"
                    height="14"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    ><path d="M3 6h18" /><path
                        d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"
                    /><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" /></svg
                >
                {$_("instance_detail.btn_delete")}
            </button>
        {/if}

        {#if activeTab === "addons" && showAddons}
            <div class="flex items-center gap-2 mb-2">
                <button 
                    onclick={() => addonsView?.refresh()}
                    class="p-2 text-zinc-400 hover:text-white hover:bg-white/5 rounded-lg transition-all active:scale-95"
                    disabled={addonsLoading}
                    title={$_('addons.btn_refresh')}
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
                        class={addonsLoading ? "animate-spin-once" : ""}
                        ><path
                            d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"
                        /><path d="M3 3v5h5" /><path
                            d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16"
                        /><path d="M16 16h5v5" /></svg
                    >
                </button>
                <button
                    class="h-9 px-3 text-sm font-bold text-zinc-400 hover:text-blue-400 hover:bg-blue-400/10 rounded-lg transition-all flex items-center gap-2"
                    onclick={() => addonsView?.openAddDialog()}
                >
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="5" x2="12" y2="19"></line><line x1="5" y1="12" x2="19" y2="12"></line></svg>
                    {$_(`instance_detail.btn_add_${runtime.addonsType === 'mods' ? 'mod' : 'plugin'}`)}
                </button>
            </div>
        {/if}
    </div>

    <!-- Main Content Area -->
    <div class="flex-1 min-h-0 flex flex-col relative overflow-hidden z-10">
        {#if activeTab === "console"}
            <div
                class="absolute inset-0 pl-5 pr-6 pb-2 pt-0 flex flex-col"
                transition:fade={{ duration: 150 }}
            >
                <ConsoleView instanceId={instance.id} bind:this={consoleView} />
            </div>
        {:else if activeTab === "settings"}
            <div
                class="absolute inset-0 flex flex-col"
                transition:fade={{ duration: 150 }}
            >
                {#if game?.id === "terraria"}
                    <TerrariaSettingsView
                        {instance}
                        {isServerRunning}
                        bind:isDirty={settingsIsDirty}
                    />
                {:else}
                    <InstanceSettings
                        {instance}
                        {isServerRunning}
                        bind:isDirty={settingsIsDirty}
                    />
                {/if}
            </div>
        {:else if activeTab === "addons" && showAddons}
            <div
                class="absolute inset-0 px-8 py-6 flex flex-col"
                transition:fade={{ duration: 150 }}
            >
                <AddonsView {instance} bind:loading={addonsLoading} bind:this={addonsView} />
            </div>
        {:else if activeTab === "tmlmods" && isTml}
            <div class="absolute inset-0 px-8 py-6 overflow-y-auto" transition:fade={{ duration: 150 }}>
                <div class="max-w-3xl">
                    <TerrariaModsPanel instanceId={instance.id} {isServerRunning} />
                </div>
            </div>
        {:else if activeTab === "internet"}
            <div class="absolute inset-0 flex flex-col" transition:fade={{ duration: 150 }}>
                <InternetInstanceTab instanceId={instance.id} {isServerRunning} />
            </div>
        {:else if activeTab === "errors"}
            <div
                class="absolute inset-0 flex flex-col"
                transition:fade={{ duration: 150 }}
            >
                <ErrorLogView />
            </div>
        {/if}
    </div>
</div>

<!-- Modals -->
{#if showDeleteModal}
    <div
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm"
        transition:fade
    >
        <div
            class="bg-[#1e293b] border border-white/10 rounded-2xl w-full max-w-md p-6 shadow-2xl relative overflow-hidden"
        >
            <h2 class="text-xl font-bold text-white mb-2">
                {$_("instance_detail.modal_delete_title")}
            </h2>
            <p class="text-zinc-400 text-sm mb-6">
                {$_("instance_detail.modal_delete_desc1")}<span class="text-white font-bold"
                    >{instance.name}</span
                >{$_("instance_detail.modal_delete_desc2")}
            </p>
            <div class="flex justify-end gap-3">
                <button
                    onclick={() => (showDeleteModal = false)}
                    class="px-4 py-2 rounded-xl text-sm font-bold text-zinc-400 hover:text-white hover:bg-white/5 transition-colors"
                    >{$_("instance_detail.btn_cancel")}</button
                >
                <button
                    onclick={deleteInstance}
                    class="px-4 py-2 rounded-xl text-sm font-bold bg-red-500 hover:bg-red-600 text-white shadow-lg shadow-red-500/20 transition-all"
                    >{$_("instance_detail.btn_delete_confirm")}</button
                >
            </div>
        </div>
    </div>
{/if}

{#if showConfirmModal}
    <div
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm"
        transition:fade
    >
        <div
            class="bg-[#1e293b] w-full max-w-md p-6 rounded-2xl border border-white/10 shadow-2xl"
        >
            <h3 class="text-xl font-bold text-white mb-2">
                {$_("instance_detail.modal_unsaved_title")}
            </h3>
            <p class="text-zinc-400 text-sm mb-6">
                {$_("instance_detail.modal_unsaved_desc")}
            </p>
            <div class="flex justify-end gap-3">
                <button
                    onclick={cancelDiscard}
                    class="px-4 py-2 rounded-lg text-zinc-400 hover:bg-white/10 transition-colors text-sm font-bold"
                    >{$_("instance_detail.btn_cancel")}</button
                >
                <button
                    onclick={confirmDiscard}
                    class="px-4 py-2 rounded-lg bg-red-500 hover:bg-red-600 text-white transition-colors text-sm font-bold shadow-lg shadow-red-500/20"
                    >{$_("instance_detail.btn_discard")}</button
                >
            </div>
        </div>
    </div>
{/if}

{#if showIconPicker}
    <IconPicker
        game={gameOf(instance.loader)?.id}
        onclose={() => (showIconPicker = false)}
        onselect={handleIconSelected}
    />
{/if}
{#if showKillConfirm}
    <div
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4"
    >
        <div
            class="bg-[#1e293b] rounded-2xl border border-red-500/20 shadow-2xl max-w-sm w-full overflow-hidden"
        >
            <div class="p-6">
                <div class="flex items-center gap-3 mb-4 text-red-400">
                    <svg
                        width="28"
                        height="28"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    >
                        <path
                            d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"
                        />
                        <line x1="12" y1="9" x2="12" y2="13" />
                        <line x1="12" y1="17" x2="12.01" y2="17" />
                    </svg>
                    <h2 class="text-xl font-bold">{$_("instance_detail.modal_kill_title")}</h2>
                </div>
                <p class="text-zinc-400 text-sm leading-relaxed mb-6">
                    {$_("instance_detail.modal_kill_desc1")}
                    <strong class="text-white">{$_("instance_detail.modal_kill_desc2")}</strong> {$_("instance_detail.modal_kill_desc3")}
                    <br /><br />
                    {$_("instance_detail.modal_kill_desc4")}
                </p>
                <div class="flex justify-end gap-3">
                    <button
                        onclick={() => (showKillConfirm = false)}
                        class="px-4 py-2 rounded-lg font-medium text-zinc-400 hover:text-white hover:bg-white/5 transition-colors"
                    >
                        {$_("instance_detail.btn_cancel")}
                    </button>
                    <button
                        onclick={confirmForceKill}
                        class="px-4 py-2 rounded-lg font-bold bg-red-500 hover:bg-red-600 text-white shadow-lg shadow-red-500/20 transition-all"
                    >
                        {$_("instance_detail.btn_kill_confirm")}
                    </button>
                </div>
            </div>
        </div>
    </div>
{/if}

<style>
    @keyframes spin-once {
        from { transform: rotate(0deg); }
        to { transform: rotate(360deg); }
    }
    .animate-spin-once {
        animation: spin-once 0.8s cubic-bezier(0.4, 0, 0.2, 1);
    }
</style>
