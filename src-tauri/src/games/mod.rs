//! Juegos soportados y el **contrato** que cumple cada uno (`GameStrategy`).
//!
//! Diseño: `docs/MULTI_JUEGO.md` (etapa 1). El runtime no sabe de qué juego
//! es una instancia: le pide al juego cómo armar el comando, cómo leer su
//! consola, cuándo está listo, cómo apagarlo y qué procesos son suyos.
//!
//! Reglas:
//! - El juego **sale del motor** (decisión D1): `for_engine` es un `match`
//!   exhaustivo. Un motor nuevo sin juego asignado **no compila**; nunca se
//!   cae por defecto a Minecraft.
//! - Nada fuera de `games/<juego>/` importa cosas de adentro de esa carpeta
//!   si el contrato ya lo ofrece (el runtime tiene un test que lo vigila).

pub mod commands;
pub mod log;
pub mod minecraft;
pub mod terraria;

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::models::{Instance, InstanceEngine};
use commands::CommandPolicy;
use log::ParsedLog;

/// Cómo hay que escribir en la entrada (stdin) del servidor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StdinEncoding {
    /// Texto UTF-8 terminado en `\n` (Minecraft / Java).
    Utf8,
    /// UTF-16 little-endian sin BOM, terminado en `\r\n`. Terraria en Windows
    /// cambia `Console.InputEncoding` a UTF-16: en UTF-8 los comandos no
    /// llegan nunca (`docs/TERRARIA_SERVIDOR.md` §10.1).
    Utf16Le,
}

impl StdinEncoding {
    /// Los bytes de **una** línea completa, con su fin de línea. Se escribe
    /// de una vez: en UTF-16 un byte suelto desalinea todo lo que sigue.
    pub fn encode_line(self, line: &str) -> Vec<u8> {
        match self {
            Self::Utf8 => format!("{line}\n").into_bytes(),
            Self::Utf16Le => format!("{line}\r\n")
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect(),
        }
    }
}

/// Lo que el runtime necesita saber de la consola de una instancia. Son
/// **datos**, no código: se calcula una vez al arrancar.
///
/// Las marcas se comparan en minúsculas con `contains`, igual que antes de
/// la etapa 1.
#[derive(Debug, Clone, PartialEq)]
pub struct ConsoleProfile {
    /// Una línea que contiene alguna de estas marcas = servidor listo.
    pub ready_markers: &'static [&'static str],
    /// Una línea que contiene alguna de estas marcas = se está apagando.
    pub stopping_markers: &'static [&'static str],
    /// Comando de apagado limpio (guarda y sale).
    pub stop_command: &'static str,
    pub stdin_encoding: StdinEncoding,
    /// Nombres (o partes del nombre, en minúsculas) de los procesos del
    /// juego. Al matar, se buscan **dentro de la carpeta** de la instancia.
    pub process_names: &'static [&'static str],
    /// El comando de apagado **solo** se manda cuando el server ya avisó que
    /// está listo; si piden detener antes, queda pendiente. TShock se
    /// cuelga si `exit` le llega mientras arranca
    /// (`docs/TERRARIA_SERVIDOR.md` §10.2).
    pub stop_when_ready: bool,
    /// Líneas con las que el server avisa que se cayó y que **se va a
    /// quedar esperando** (tModLoader abre una ventana de error y se congela
    /// hasta que alguien la cierre, `docs/TERRARIA_TIPOS.md` §7.3). Al verlas,
    /// el runtime lo mata y lo deja en `Error`. A diferencia de las otras
    /// marcas, se comparan con la línea **entera** (sin espacios a los
    /// lados): `inicio*fin` = empieza y termina así; sin `*`, empieza así.
    /// Por eso un jugador no puede provocarlo escribiendo en el chat (sus
    /// líneas empiezan con `<nombre>`).
    pub fatal_markers: &'static [&'static str],
}

impl ConsoleProfile {
    /// `lower`: la línea ya en minúsculas.
    pub fn is_fatal_line(&self, lower: &str) -> bool {
        let line = lower.trim();
        self.fatal_markers.iter().any(|m| match m.split_once('*') {
            Some((start, end)) => line.len() >= start.len() + end.len() && line.starts_with(start) && line.ends_with(end),
            None => line.starts_with(m),
        })
    }

    /// `lower`: la línea ya en minúsculas.
    pub fn is_ready_line(&self, lower: &str) -> bool {
        self.ready_markers.iter().any(|m| lower.contains(m))
    }

    pub fn is_stopping_line(&self, lower: &str) -> bool {
        self.stopping_markers.iter().any(|m| lower.contains(m))
    }

    /// `name`: el nombre del proceso, tal como lo da el sistema.
    pub fn owns_process(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.process_names.iter().any(|n| name.contains(n))
    }
}

/// El contrato que cumple cada juego.
pub trait GameStrategy: Send + Sync {
    /// Identificador estable (`"minecraft"`).
    fn id(&self) -> &'static str;

    /// Arma el comando que lanza el servidor. Todo nombre de archivo que
    /// venga de la instancia debe validarse (`security::is_plain_file_name`):
    /// el comando no puede ejecutar nada fuera de `instance_path`.
    fn build_command(&self, instance: &Instance, instance_path: &Path) -> Result<Command, String>;

    /// Cómo es la consola de esta instancia (puede depender del motor:
    /// los proxies de Minecraft avisan "listo" con otro texto).
    fn console(&self, instance: &Instance) -> ConsoleProfile;

    /// Interpreta una línea de consola. Si el juego no la entiende, debe
    /// devolverla igual (`ParsedLog::plain`), nunca descartarla.
    fn parse_line(&self, raw: &str) -> ParsedLog;

    /// Qué comandos puede mandar una IA por el bridge (`commands.rs`).
    /// **Cerrado por defecto:** un juego que no da su lista no ejecuta nada
    /// solo; todo queda esperando la aprobación del dueño.
    fn command_policy(&self, _instance: &Instance) -> &'static CommandPolicy {
        &CommandPolicy::CLOSED
    }

    /// Una línea de consola tal como puede verla una **IA** (bridge): con
    /// los secretos tapados (código de setup, contraseña del server...). La
    /// consola del panel la ve completa: es del dueño.
    fn redact_for_agent(&self, _instance: &Instance, line: &str) -> String {
        line.to_string()
    }

    /// El archivo de log más reciente del server, si el juego escribe uno.
    fn latest_log(&self, _instance_path: &Path) -> Option<PathBuf> {
        None
    }

    /// `(jugadores, máximo)` según el log de esta ejecución del server, si el
    /// juego sabe contarlos. Minecraft lee la última respuesta a `list`;
    /// Terraria cuenta entradas y salidas (TShock no guarda la respuesta a
    /// `playing` en su log).
    fn player_count(&self, _instance: &Instance, _log: &str) -> Option<(u32, u32)> {
        None
    }

    /// Comandos que el panel manda por la consola apenas el server está
    /// listo (Terraria: permisos de Viaje de TShock por grupo). Los arma el
    /// panel con listas fijas; no pasan por la política del bridge.
    fn on_ready_commands(&self, _instance: &Instance) -> Vec<String> {
        Vec::new()
    }

    /// El server terminó solo, sin error fatal (lo detuvieron bien o se
    /// cerró). Corre antes de marcarlo "Detenido", en el hilo de la consola.
    /// Devuelve un aviso para la consola, si hay algo que contar (Terraria:
    /// la copia automática de los mundos, `docs/COPIAS_MUNDOS.md`). No debe
    /// fallar: un problema se cuenta en el aviso. `someone_joined`: si en
    /// esta ejecución entró algún jugador (`is_player_join`).
    fn after_clean_stop(&self, _instance: &Instance, _instance_path: &Path, _someone_joined: bool) -> Option<String> {
        None
    }

    /// ¿Esta línea de la consola (stdout) dice que entró un jugador? La usa el
    /// runtime para saber si en la ejecución se jugó (Terraria: la copia
    /// automática solo se hace si entró alguien).
    fn is_player_join(&self, _line: &str) -> bool {
        false
    }

    /// Lo que la pestaña Internet necesita para compartir la instancia
    /// (`docs/TUNELES.md` §8.4): plantilla del túnel, puerto y si el server
    /// pide algo para entrar. `None` = este juego o motor no se comparte
    /// (cerrado por defecto).
    fn internet_profile(&self, _instance: &Instance, _instance_path: &Path) -> Option<InternetProfile> {
        None
    }
}

/// Cómo se comparte una instancia por internet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InternetProfile {
    /// Plantilla del túnel en playit (`terraria`, `minecraft-java`).
    pub tunnel_type: &'static str,
    /// Puerto local del server.
    pub port: u16,
    /// El server pide algo para entrar: contraseña (Terraria) o lista
    /// blanca con `online-mode` (Minecraft). Sin esto no se comparte.
    pub protected: bool,
    /// Qué protege a este juego: `password` o `whitelist` (para la pantalla).
    pub lock: &'static str,
    /// Se puede abrir **al público** (sin candado) si el dueño lo elige. En
    /// Minecraft exige `online-mode`: sin eso cualquiera entra con el nombre
    /// de otro (por ejemplo, el del dueño, que es operador).
    pub public_ok: bool,
}

/// Los juegos que conoce el panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameId {
    Minecraft,
    Terraria,
}

/// El juego de un motor. Exhaustivo a propósito: un motor nuevo sin juego
/// asignado **no compila**; nunca se cae por defecto a Minecraft (D1).
pub fn game_id(engine: &InstanceEngine) -> GameId {
    use InstanceEngine::*;
    match engine {
        Vanilla | Paper | Fabric | Forge | NeoForge | Quilt | Spigot | Purpur | Folia
        | Velocity | Waterfall | BungeeCord | Mohist | Arclight | Banner | Magma => GameId::Minecraft,
        TShock | TerrariaOfficial | TModLoader => GameId::Terraria,
    }
}

/// La estrategia del juego de un motor.
pub fn for_engine(engine: &InstanceEngine) -> &'static dyn GameStrategy {
    match game_id(engine) {
        GameId::Minecraft => &minecraft::MINECRAFT,
        GameId::Terraria => &terraria::TERRARIA,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_termina_en_salto_de_linea() {
        assert_eq!(StdinEncoding::Utf8.encode_line("stop"), b"stop\n");
        assert_eq!(StdinEncoding::Utf8.encode_line("say ñ"), "say ñ\n".as_bytes());
    }

    #[test]
    fn utf16le_sin_bom_y_con_crlf() {
        // Los bytes exactos que hicieron funcionar a TShock (§10.1).
        assert_eq!(
            StdinEncoding::Utf16Le.encode_line("save"),
            b"s\0a\0v\0e\0\r\0\n\0"
        );
        // ñ = U+00F1; un carácter fuera del plano básico va en dos unidades.
        assert_eq!(StdinEncoding::Utf16Le.encode_line("ñ"), b"\xF1\0\r\0\n\0");
        assert_eq!(StdinEncoding::Utf16Le.encode_line("😀").len(), 4 + 4);
        // Siempre un número par de bytes: nada queda desalineado.
        assert_eq!(StdinEncoding::Utf16Le.encode_line("exit").len() % 2, 0);
    }

    #[test]
    fn perfil_compara_en_minusculas_y_por_partes() {
        let p = ConsoleProfile {
            ready_markers: &["server started"],
            stopping_markers: &["saving"],
            stop_command: "exit",
            stdin_encoding: StdinEncoding::Utf16Le,
            process_names: &["tshock.server"],
            stop_when_ready: true,
            fatal_markers: &[],
        };
        assert!(p.is_ready_line("[x] server started"));
        assert!(!p.is_ready_line("listening on port 7777"));
        assert!(p.is_stopping_line("saving world"));
        assert!(p.owns_process("TShock.Server.exe"));
        assert!(!p.owns_process("javaw.exe"));
        assert!(!p.is_fatal_line("fatal error"), "sin marcas, nada es fatal");
    }

    #[test]
    fn las_marcas_fatales_miran_la_linea_entera() {
        let p = ConsoleProfile {
            ready_markers: &[],
            stopping_markers: &[],
            stop_command: "exit",
            stdin_encoding: StdinEncoding::Utf16Le,
            process_names: &[],
            stop_when_ready: true,
            fatal_markers: &["tmodloader v*fatal error", "an unexpected error occurred"],
        };
        for si in [
            "tmodloader v2026.10.3.1 fatal error",
            "  tmodloader v2026.10.3.1 fatal error  ",
            "an unexpected error occurred during tml startup",
        ] {
            assert!(p.is_fatal_line(si), "{si:?}");
        }
        for no in [
            "<bob> tmodloader v1 fatal error",
            "<bob> an unexpected error occurred",
            "tmodloader v2026.10.3.1 fatal error y algo más",
            "adding content: tmodloader v2026.10.3.1",
            "fatal error",
            // inicio y fin que se pisan: "tmodloader v" + "v fatal" no alcanza
            "tmodloader v",
        ] {
            assert!(!p.is_fatal_line(no), "{no:?}");
        }
    }

    /// Un juego que todavía no definió su política de comandos.
    struct JuegoNuevo;
    impl GameStrategy for JuegoNuevo {
        fn id(&self) -> &'static str {
            "nuevo"
        }
        fn build_command(&self, _: &Instance, _: &Path) -> Result<Command, String> {
            Err("sin comando".into())
        }
        fn console(&self, _: &Instance) -> ConsoleProfile {
            unreachable!()
        }
        fn parse_line(&self, raw: &str) -> ParsedLog {
            ParsedLog::plain(raw)
        }
    }

    #[test]
    fn juego_sin_politica_queda_cerrado() {
        // Llamada directa, sin `dyn` (ver la nota de abajo).
        let inst = Instance::for_tests(InstanceEngine::Vanilla);
        assert_eq!(JuegoNuevo.command_policy(&inst), &CommandPolicy::CLOSED);
        assert!(matches!(
            JuegoNuevo.command_policy(&inst).classify("list"),
            commands::Decision::NeedsApproval { .. }
        ));
    }

    #[test]
    fn cada_motor_tiene_su_juego() {
        assert_eq!(game_id(&InstanceEngine::Vanilla), GameId::Minecraft);
        assert_eq!(game_id(&InstanceEngine::Velocity), GameId::Minecraft);
        assert_eq!(game_id(&InstanceEngine::TShock), GameId::Terraria);
        assert_eq!(game_id(&InstanceEngine::TerrariaOfficial), GameId::Terraria);
        assert_eq!(game_id(&InstanceEngine::TModLoader), GameId::Terraria);
    }

    // `for_engine` no tiene test a propósito: su `match` exhaustivo ya obliga
    // a asignar juego a cada motor al compilar, y llamarlo desde un test
    // arrastra todo el código de los loaders y de Tauri al ejecutable de
    // tests, que entonces no arranca en Windows (ver
    // `minecraft::console_profile`). Se prueba de verdad arrancando un server.
}
