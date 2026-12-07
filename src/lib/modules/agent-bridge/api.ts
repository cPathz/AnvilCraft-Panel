// Commands del módulo Agent Bridge (src-tauri/src/modules/agent_bridge/mod.rs).
import { invoke } from "@tauri-apps/api/core";

export const MODULE_ID = "agent_bridge";

/** Nivel de acceso de la IA a una instancia (docs/AGENT_MCP.md §5). */
export type Access = "read" | "operator";

export type InstancePermission = {
    access: Access;
    /** La IA puede leer el chat de jugadores (apagado por defecto). */
    read_chat: boolean;
    /** Modo estricto: todo comando de la IA necesita aprobación (apagado por defecto). */
    strict: boolean;
};

export type BridgeStatus = {
    enabled: boolean;
    running: boolean;
    port: number;
    /** id de instancia → permiso. Las que no aparecen son invisibles para la IA. */
    instances: Record<string, InstancePermission>;
};

export const bridge = {
    status: () => invoke<BridgeStatus>("agent_bridge_status"),
    setEnabled: (enabled: boolean) => invoke<BridgeStatus>("agent_bridge_set_enabled", { enabled }),
    /** `null` = sin acceso (la instancia queda invisible para la IA). */
    setAccess: (id: string, access: Access | null) =>
        invoke<BridgeStatus>("agent_bridge_set_access", { id, access }),
    /** Solo para copiarlo al portapapeles; nunca se muestra en pantalla. */
    token: () => invoke<string>("agent_bridge_token"),
    regenerateToken: () => invoke<void>("agent_bridge_regenerate_token"),
};
