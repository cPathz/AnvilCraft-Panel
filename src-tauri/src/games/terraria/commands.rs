//! Las listas de comandos de Terraria (TShock) para la IA (el mecanismo
//! está en `games/commands.rs`). Fuente: `docs/TERRARIA_SERVIDOR.md` §4.
//!
//! Criterio: "seguro" = solo consultar o algo inofensivo **con cualquier
//! argumento** (la raíz segura acepta lo que venga detrás). Por eso `time` o
//! `motd` no son seguros: sin argumento consultan, con argumento cambian.

use crate::games::commands::CommandPolicy;

pub static COMMAND_POLICY: CommandPolicy = CommandPolicy {
    safe_roots: &[
        "help", "playing", "online", "who", "version", "serverinfo", "worldinfo", "rules",
        "say", "save",
    ],
    safe_subcommands: &[],
    forbidden_roots: &[
        // secretos: `password` sin argumento MUESTRA la contraseña; `setup`
        // da control total del server
        "password", "serverpassword", "setup",
        // cuentas y permisos
        "user", "group", "tempgroup", "sudo", "su",
        // apagar: para eso están las herramientas con límites
        "exit", "exit-nosave", "off", "off-nosave", "stop", "stop-nosave",
        // recargar, API REST, guardado de personajes del server
        "reload", "rest", "uploadssc", "overridessc",
        // baneos y lista blanca
        "ban", "whitelist",
        // cambios que no se deshacen en el mundo
        "hardmode", "evil", "worldmode", "butcher", "spawnboss", "spawnmob", "kill",
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::commands::Decision;

    fn classify(c: &str) -> Decision {
        COMMAND_POLICY.classify(c)
    }

    #[test]
    fn seguros_se_ejecutan() {
        for c in ["help", "playing", "who", "version", "say hola a todos", "save", "/save", "serverinfo"] {
            assert_eq!(classify(c), Decision::Allow, "{c}");
        }
    }

    #[test]
    fn prohibidos_aunque_vengan_disfrazados() {
        for c in [
            "password",
            "PASSWORD",
            "/password",
            ".password",
            "password nueva",
            "serverpassword x",
            "setup",
            "/setup 123456",
            "user add Hacker clave owner",
            ".user add Hacker clave owner",
            "tshock:user add x y owner",
            "group addperm default *",
            "sudo Luis say hola",
            "exit",
            "exit-nosave",
            "off",
            "stop",
            "reload",
            "rest",
            "ban add Steve",
            "whitelist add Hacker",
            "hardmode",
            "butcher",
            "spawnboss all",
            "kill Luis",
        ] {
            assert!(
                matches!(classify(c), Decision::Forbidden { .. }),
                "{c:?} debería estar prohibido, fue {:?}",
                classify(c)
            );
        }
    }

    #[test]
    fn lo_demas_pide_aprobacion() {
        for c in ["kick Steve", "mute Steve", "time noon", "motd Bienvenidos", "give Steve 1", "tp Luis Ana", "settle", "algo-raro"] {
            assert!(matches!(classify(c), Decision::NeedsApproval { .. }), "{c:?} fue {:?}", classify(c));
        }
    }

    #[test]
    fn no_hereda_la_lista_de_minecraft() {
        // `list` y `tps` son seguros en Minecraft, no en Terraria.
        for c in ["list", "tps", "op Luis"] {
            assert!(!matches!(classify(c), Decision::Allow), "{c}");
        }
    }

    #[test]
    fn sirve_para_los_comandos_del_server_oficial() {
        // Los 22 de `help` del oficial 1.4.6.1 (TERRARIA_TIPOS §7.1).
        for c in ["help", "playing", "version", "save", "say hola"] {
            assert_eq!(classify(c), Decision::Allow, "{c}");
        }
        // `password` sin argumento muestra la contraseña.
        for c in ["password", "password nueva", "exit", "exit-nosave", "ban Ana"] {
            assert!(matches!(classify(c), Decision::Forbidden { .. }), "{c}");
        }
        for c in ["kick Ana", "time", "port", "maxplayers", "motd hola", "dawn", "noon", "dusk", "midnight", "settle", "seed", "clear"] {
            assert!(matches!(classify(c), Decision::NeedsApproval { .. }), "{c:?} fue {:?}", classify(c));
        }
    }
}
