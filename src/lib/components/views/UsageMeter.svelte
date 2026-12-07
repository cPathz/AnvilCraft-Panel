<script lang="ts">
    // Medidor discreto: RAM y CPU del server mientras corre (solo lectura;
    // el backend suma el server y sus procesos hijos, runtime/usage.rs).
    import { invoke } from "@tauri-apps/api/core";
    import { _ } from "svelte-i18n";

    interface Props {
        instanceId: string;
        running: boolean;
    }

    let { instanceId, running }: Props = $props();

    interface Usage {
        ram_mb: number;
        cpu_percent: number;
    }

    let usage = $state<Usage | null>(null);
    /** La primera lectura de CPU siempre da 0: se muestra desde la segunda. */
    let samples = $state(0);

    $effect(() => {
        const id = instanceId;
        usage = null;
        samples = 0;
        if (!running) return;
        let alive = true;
        const read = async () => {
            try {
                const u = await invoke<Usage | null>("get_instance_usage", { id });
                if (!alive) return;
                usage = u;
                samples += 1;
            } catch {
                // Sin dato: el medidor simplemente no se muestra.
            }
        };
        read();
        const timer = setInterval(read, 3000);
        return () => {
            alive = false;
            clearInterval(timer);
        };
    });

    const ram = (mb: number) => (mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${mb} MB`);
</script>

{#if running && usage}
    <span class="text-xs font-mono text-zinc-500 whitespace-nowrap" title={$_("instance_detail.usage_tooltip")}>
        {ram(usage.ram_mb)} · CPU {samples > 1 ? `${Math.round(usage.cpu_percent)}%` : "…"}
    </span>
{/if}
