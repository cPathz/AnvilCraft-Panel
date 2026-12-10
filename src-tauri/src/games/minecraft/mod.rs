//! Todo lo específico de Minecraft (Java, `server.jar`, `.minecraft/`,
//! formato de logs). Se va mudando aquí por partes (decisión D3 de
//! `docs/MULTI_JUEGO.md`).
//!
//! - `launch`: arma el comando `java ...` de una instancia.
//! - `parser`: entiende las líneas de log de Minecraft (hora, nivel, plugin).
//! - `loaders`: descarga e instala cada loader (Vanilla, Paper, Forge...).
//! - `properties`: `server.properties` y `eula.txt`.
//! - `addons`: mods y plugins (carpeta, metadatos, caché del escaneo).
//! - `detect`: detectar la versión de Minecraft de un `.jar` o carpeta.
//! - `commands`: qué comandos puede mandar una IA por el bridge.
//! - `settings`: los ajustes de la instancia que son solo de Minecraft (RAM, jar, Java).

pub mod addons;
pub mod commands;
pub mod detect;
pub mod launch;
pub mod loaders;
pub mod parser;
pub mod properties;
pub mod settings;

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::games::commands::CommandPolicy;
use crate::games::log::ParsedLog;
use crate::games::{ConsoleProfile, GameStrategy, InternetProfile, StdinEncoding};
use crate::models::Instance;
use loaders::registry::LoaderRegistry;
use once_cell::sync::Lazy;
use regex::Regex;

pub struct Minecraft;

/// La única instancia del juego (no tiene estado).
pub static MINECRAFT: Minecraft = Minecraft;

/// "Listo" en servidores normales: `Done (19.3s)! For help, type "help"`.
const READY: &[&str] = &["done (", "for help, type \"help\""];
/// "Listo" en proxies (Velocity, Waterfall, BungeeCord).
const READY_PROXY: &[&str] = &["listening on /"];
const STOPPING: &[&str] = &["stopping server", "stopping the server"];
/// Ojo: con el `java` de Oracle (`javapath\java.exe`) el PID del panel es un
/// intermediario y el server real es su hijo; por eso al matar se buscan
/// todos los `java` de la carpeta, no solo el PID.
const PROCESSES: &[&str] = &["java"];

impl GameStrategy for Minecraft {
    fn id(&self) -> &'static str {
        "minecraft"
    }

    fn build_command(&self, instance: &Instance, instance_path: &Path) -> Result<Command, String> {
        launch::build_command(instance, instance_path)
    }

    fn console(&self, instance: &Instance) -> ConsoleProfile {
        let loader = LoaderRegistry::global().by_engine(instance.loader.clone());
        console_profile(
            loader.as_ref().is_some_and(|l| l.capabilities().is_proxy),
            loader.map(|l| l.stop_command()).unwrap_or("stop"),
        )
    }

    fn parse_line(&self, raw: &str) -> ParsedLog {
        parser::parse_line(raw)
    }

    fn command_policy(&self, _instance: &Instance) -> &'static CommandPolicy {
        &commands::COMMAND_POLICY
    }

    fn latest_log(&self, instance_path: &Path) -> Option<PathBuf> {
        Some(instance_path.join(".minecraft").join("logs").join("latest.log"))
    }

    fn player_count(&self, _instance: &Instance, log: &str) -> Option<(u32, u32)> {
        // La última respuesta a `list` gana.
        log.lines().rev().find_map(player_count)
    }

    fn internet_profile(&self, instance: &Instance, instance_path: &Path) -> Option<InternetProfile> {
        use crate::models::InstanceEngine::{BungeeCord, Velocity, Waterfall};
        let is_proxy = matches!(instance.loader, Velocity | Waterfall | BungeeCord);
        internet_profile(is_proxy, instance.settings.port, &properties::server_properties_path(instance_path))
    }
}

/// Minecraft Java se protege con la **lista blanca** y `online-mode`
/// (cuentas verificadas por Mojang: sin eso, cualquiera entra con el nombre
/// de otro). Los proxies no se comparten todavía: su configuración es otra.
/// Separado para probarlo sin el registro de loaders (ver `console_profile`).
fn internet_profile(is_proxy: bool, port: u16, server_properties: &Path) -> Option<InternetProfile> {
    if is_proxy {
        return None;
    }
    let prop = |k| properties::read_property(server_properties, k);
    let whitelist = prop("white-list").is_some_and(|v| v == "true");
    // `online-mode` vale `true` si no está escrito (así lo crea el server).
    let online = prop("online-mode").is_none_or(|v| v != "false");
    Some(InternetProfile {
        tunnel_type: "minecraft-java",
        port,
        protected: whitelist && online,
        lock: "whitelist",
        public_ok: online,
    })
}

/// "There are X of [a max of] Y players online" (respuesta a `list`, solo inglés).
fn player_count(line: &str) -> Option<(u32, u32)> {
    static RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"There are (\d+) of (?:a max of )?(\d+) players online").expect("regex válida")
    });
    let caps = RE.captures(line)?;
    Some((caps[1].parse().ok()?, caps[2].parse().ok()?))
}

/// El perfil, a partir de lo que dice el loader. Separado de `console` para
/// probarlo sin el registro: el registro arrastra a los tests todo el código
/// de los loaders y de Tauri, y el ejecutable de tests deja de arrancar en
/// Windows (`STATUS_ENTRYPOINT_NOT_FOUND`, falta el manifest de comctl32 v6).
fn console_profile(is_proxy: bool, stop_command: &'static str) -> ConsoleProfile {
    ConsoleProfile {
        ready_markers: if is_proxy { READY_PROXY } else { READY },
        stopping_markers: STOPPING,
        stop_command,
        stdin_encoding: StdinEncoding::Utf8,
        process_names: PROCESSES,
        stop_when_ready: false,
        fatal_markers: &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loaders::proxies::{BungeeCordLoader, VelocityLoader};
    use loaders::vanilla::VanillaLoader;
    use loaders::LoaderStrategy;

    /// El perfil que arma `console` para ese loader (sin pasar por el registro).
    /// Genérico (no `&dyn`): un objeto `dyn` arrastra todos los métodos del
    /// loader al ejecutable de tests (ver `console_profile`).
    fn perfil<L: LoaderStrategy>(loader: &L) -> ConsoleProfile {
        console_profile(loader.capabilities().is_proxy, loader.stop_command())
    }

    #[test]
    fn para_compartir_por_internet_pide_lista_blanca_y_online_mode() {
        let d = std::env::temp_dir().join(format!("anvilcraft-mc-internet-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("server.properties");
        let protegido = |texto: Option<&str>| {
            match texto {
                Some(t) => std::fs::write(&p, t).unwrap(),
                None => {
                    let _ = std::fs::remove_file(&p);
                }
            }
            internet_profile(false, 25570, &p).unwrap().protected
        };
        assert!(!protegido(None), "sin server.properties no hay lista blanca");
        assert!(!protegido(Some("white-list=false\nonline-mode=true\n")));
        assert!(protegido(Some("white-list=true\nonline-mode=true\n")));
        assert!(protegido(Some("white-list=true\n")), "online-mode es true si no está escrito");
        assert!(!protegido(Some("white-list=true\nonline-mode=false\n")), "sin online-mode cualquiera usa el nombre de otro");
        let publico = |t: &str| {
            std::fs::write(&p, t).unwrap();
            internet_profile(false, 25570, &p).unwrap().public_ok
        };
        assert!(publico("white-list=false\n"), "público sin lista blanca, con online-mode");
        assert!(!publico("white-list=false\nonline-mode=false\n"), "nunca público sin online-mode");
        let perfil = internet_profile(false, 25570, &p).unwrap();
        assert_eq!((perfil.tunnel_type, perfil.port, perfil.lock), ("minecraft-java", 25570, "whitelist"));
        assert_eq!(internet_profile(true, 25577, &p), None, "los proxies no se comparten todavía");
        let _ = std::fs::remove_dir_all(d);
    }

    // Mismos casos que tenía el runtime antes de la etapa 1.
    #[test]
    fn detecta_servidor_listo() {
        let normal = perfil(&VanillaLoader);
        let proxy = perfil(&VelocityLoader);
        assert!(normal.is_ready_line("[21:34:28 info]: done (19.344s)! for help, type \"help\""));
        assert!(proxy.is_ready_line("[info] listening on /0.0.0.0:25577"));
        assert!(!proxy.is_ready_line("[info] done (1s)!"));
        assert!(!normal.is_ready_line("[info] preparing level \"world\""));
    }

    #[test]
    fn detecta_apagado() {
        let p = perfil(&VanillaLoader);
        assert!(p.is_stopping_line("[21:34:32 info]: stopping the server"));
        assert!(p.is_stopping_line("[info] stopping server"));
        assert!(!p.is_stopping_line("[info] saving chunks"));
    }

    #[test]
    fn comando_de_apagado_y_consola() {
        assert_eq!(perfil(&VanillaLoader).stop_command, "stop");
        assert_eq!(perfil(&VelocityLoader).stop_command, "end");
        assert_eq!(perfil(&BungeeCordLoader).stop_command, "end");
        assert_eq!(console_profile(false, "stop"), perfil(&VanillaLoader));
        let p = perfil(&VanillaLoader);
        assert_eq!(p.stdin_encoding, StdinEncoding::Utf8);
        assert!(p.owns_process("javaw.exe") && p.owns_process("java"));
        assert!(!p.owns_process("TShock.Server.exe"));
    }

    #[test]
    fn cuenta_jugadores_en_ambos_formatos() {
        assert_eq!(player_count("There are 0 of a max of 20 players online:"), Some((0, 20)));
        assert_eq!(player_count("There are 3 of 10 players online"), Some((3, 10)));
        assert_eq!(player_count("Done (1s)!"), None);
    }

    #[test]
    fn entrega_su_politica_de_comandos() {
        // Llamada directa (sin `dyn`): si Minecraft no diera su lista, caería
        // en la cerrada y la IA no podría ni hacer `list`.
        let p = MINECRAFT.command_policy(&Instance::for_tests(crate::models::InstanceEngine::Paper));
        assert!(std::ptr::eq(p, &commands::COMMAND_POLICY));
        assert_ne!(p, &CommandPolicy::CLOSED);
    }
}
