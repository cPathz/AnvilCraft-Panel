//! Las listas de comandos de Minecraft para la IA (el mecanismo está en
//! `games/commands.rs`). Cubren vanilla, Bukkit/Paper y los plugins de
//! permisos más comunes; los proxies (Velocity, BungeeCord) usan las mismas.

use crate::games::commands::CommandPolicy;

pub static COMMAND_POLICY: CommandPolicy = CommandPolicy {
    safe_roots: &[
        "list", "tps", "mspt", "say", "tell", "msg", "w", "save-all", "help", "version", "ver",
        "plugins", "pl", "banlist",
    ],
    safe_subcommands: &[("whitelist", "list")],
    forbidden_roots: &[
        // permisos de operador
        "op", "deop",
        // ejecuta cualquier otro comando adentro (`execute run op ...`)
        "execute",
        // recarga plugins en caliente: rompe servidores
        "reload", "rl",
        // apagar/reiniciar: para eso están las herramientas con límites
        "stop", "end", "restart",
        // permisos (LuckPerms, PermissionsEx y similares)
        "lp", "lpb", "lpv", "luckperms", "perm", "perms", "permissions", "pex",
        // ejecutar como otro jugador / consola
        "sudo", "esudo",
        // cargar/descargar plugins
        "plugman",
        // consola remota
        "rcon",
        // la semilla del mundo es un dato sensible en servidores públicos
        "seed",
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::commands::Decision;

    fn classify(c: &str) -> Decision {
        COMMAND_POLICY.classify(c)
    }

    // Mismos casos que tenía `modules/agent_bridge/policy.rs` antes de la etapa 1.2.
    #[test]
    fn seguros_se_ejecutan() {
        for c in ["list", "/list", "tps", "say hola a todos", "save-all", "whitelist list", "pl", "msg Steve hola"] {
            assert_eq!(classify(c), Decision::Allow, "{c}");
        }
    }

    #[test]
    fn prohibidos_aunque_vengan_disfrazados() {
        for c in [
            "op Hacker123",
            "/op Hacker123",
            "//op Hacker123",
            "   op Hacker123",
            "OP Hacker123",
            "Op\tHacker123",
            "minecraft:op Hacker123",
            "MINECRAFT:OP Hacker123",
            "execute run op Hacker123",
            "execute as @a run op @s",
            "deop Luis",
            "reload confirm",
            "bukkit:reload",
            "rl",
            "stop",
            "minecraft:stop",
            "lp user Hacker permission set *",
            "luckperms:lp user x parent set admin",
            "sudo Luis op Hacker",
            "essentials:sudo Luis say hola",
            "esudo Luis op Hacker",
            "plugman load Evil",
            "seed",
        ] {
            assert!(
                matches!(classify(c), Decision::Forbidden { .. }),
                "{c:?} debería estar prohibido, fue {:?}",
                classify(c)
            );
        }
    }

    #[test]
    fn lo_desconocido_pide_aprobacion() {
        for c in [
            "kick Steve",
            "ban Steve",
            "whitelist add Hacker",
            "whitelist off",
            "gamemode creative Steve",
            "give Steve diamond 64",
            "time set day",
            "weather clear",
            "fill 0 0 0 10 10 10 air",
            "essentials:eban Steve",
            "algun-plugin-raro hacer-cosas",
            "ｏｐ Hacker", // letras de ancho completo: raíz desconocida, no se ejecuta sola
        ] {
            assert!(matches!(classify(c), Decision::NeedsApproval { .. }), "{c:?} fue {:?}", classify(c));
        }
    }
}
