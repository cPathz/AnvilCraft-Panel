// Commands del módulo Internet (src-tauri/src/modules/internet/mod.rs).
import { invoke } from "@tauri-apps/api/core";

export const MODULE_ID = "internet";

export type LinkState = "waiting_visit" | "waiting_approval" | "finishing" | "failed";

export type LinkingView = {
    /** Página de playit donde se aprueba el vínculo. */
    url: string;
    state: LinkState;
    error: string | null;
};

export type InternetStatus = {
    enabled: boolean;
    provider: string | null;
    /** Hay una cuenta de playit vinculada en esta PC. */
    linked: boolean;
    linking: LinkingView | null;
    agent_running: boolean;
};

export type TunnelView = {
    id: string;
    name: string | null;
    tunnel_type: string | null;
    active: boolean;
    disabled_reason: string | null;
    /** `host:puerto` público, si playit ya lo asignó. */
    address: string | null;
    local_port: number | null;
};

export type AccountView = {
    agent_type: string;
    account_status: string;
    tcp_allowed: number;
    tcp_used: number;
    udp_allowed: number;
    udp_used: number;
    tunnels: TunnelView[];
};

export type InstanceShare = {
    module_enabled: boolean;
    linked: boolean;
    shared: boolean;
    /** El juego/motor se puede compartir. */
    shareable: boolean;
    tunnel_type: string | null;
    port: number | null;
    /** Tiene contraseña (Terraria) o lista blanca + online-mode (Minecraft). */
    protected: boolean;
    lock: "password" | "whitelist" | null;
    /** El dueño la marcó pública: se comparte sin candado. */
    public: boolean;
    /** El juego permite abrirla al público (Minecraft: online-mode). */
    public_ok: boolean;
    /** Cumple lo que pide su modo (privada/pública): se puede compartir. */
    allowed: boolean;
    server_running: boolean;
    agent_running: boolean;
    agent_error: string | null;
    address: string | null;
    srv: string | null;
    tunnel_active: boolean | null;
    tunnel_disabled_reason: string | null;
    port_mismatch: boolean;
    tunnel_error: string | null;
};

export const internet = {
    status: () => invoke<InternetStatus>("internet_status"),
    setEnabled: (enabled: boolean) => invoke<InternetStatus>("internet_set_enabled", { enabled }),
    linkStart: () => invoke<InternetStatus>("internet_link_start"),
    linkCancel: () => invoke<InternetStatus>("internet_link_cancel"),
    unlink: () => invoke<InternetStatus>("internet_unlink"),
    account: () => invoke<AccountView>("internet_account"),
    instance: (instanceId: string) => invoke<InstanceShare>("internet_instance", { instanceId }),
    setShared: (instanceId: string, shared: boolean) =>
        invoke<InstanceShare>("internet_set_shared", { instanceId, shared }),
    setPublic: (instanceId: string, isPublic: boolean) =>
        invoke<InstanceShare>("internet_set_public", { instanceId, public: isPublic }),
};
