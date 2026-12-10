//! Todo lo específico de Terraria (etapa 4 de `docs/MULTI_JUEGO.md`). Tres
//! motores: **TShock** (decisión D4; prueba real en
//! `docs/TERRARIA_SERVIDOR.md` §10), el server **oficial** de Re-Logic
//! (etapa 5.1 de `docs/TERRARIA_TIPOS.md`, pruebas en su §7.1) y
//! **tModLoader** (etapa 5.3, pruebas en su §7.3). Lo que cambia entre ellos
//! está en `Variant`.
//!
//! - `settings`: mundo, jugadores, contraseña... (van a `serverconfig.txt`).
//! - `commands`: qué comandos puede mandar una IA por el bridge.
//! - `install`: descarga verificada de .NET, TShock y el server oficial, e instalación.
//! - `versions`: la versión de cada mundo, subir de versión y las copias (etapa 5.2).
//! - `mods`: los mods de tModLoader (carpeta y cuáles están activos, etapa 5.3).
//!
//! Carpeta de una instancia:
//! ```text
//! instances/<instancia>/server/          ← el zip de TShock
//!                      server/worlds/    ← mundos (.wld)
//!                      server/serverconfig.txt   ← lo regenera el panel
//!                      server/tshock/    ← config, base de datos y logs de TShock
//!                      server/tml/       ← mods y su configuración (tModLoader)
//!                      server/tModLoader-Logs/  ← logs de tModLoader
//!                      backups/terraria-<versión>-<fecha>/  ← copias de los mundos
//! ```

pub mod commands;
pub mod install;
pub mod mods;
pub mod settings;
pub mod steamcmd;
pub mod versions;
pub mod workshop;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use once_cell::sync::Lazy;
use regex::Regex;

use crate::games::commands::CommandPolicy;
use crate::games::log::ParsedLog;
use crate::games::{ConsoleProfile, GameStrategy, InternetProfile, StdinEncoding};
use crate::models::{Instance, InstanceEngine};
use settings::TerrariaSettings;

/// Versiones fijas: se cambian a mano, con su hash, y se prueban con la
/// misma batería (`docs/TERRARIA_SERVIDOR.md` §10.2).
pub const TSHOCK_VERSION: &str = "6.2.1";
/// La versión de Terraria que trae ese TShock: el jugador necesita la misma.
pub const TERRARIA_VERSION: &str = "1.4.5.8";
/// El número de mundo de esa versión (`versions::world_release`).
const TSHOCK_WORLD_RELEASE: u32 = 326;
/// El .NET que baja el panel para TShock.
pub const DOTNET_VERSION: &str = "10.0.15";
/// El .NET para el que está compilado TShock 6.2.1 (`net9.0`).
const TSHOCK_DOTNET_MAJOR: u32 = 9;

/// La versión del server **oficial** (y de Terraria: son la misma).
pub const OFFICIAL_VERSION: &str = "1.4.6.1";

/// tModLoader (etapa 5.3): versión fija (D-T1) y la de Terraria que trae.
pub const TML_VERSION: &str = "2026.10.3.1";
pub const TML_TERRARIA_VERSION: &str = "1.4.4.9";
/// Número de mundo de Terraria 1.4.4.9 (medido en un mundo creado por
/// este tModLoader, §7.3).
const TML_WORLD_RELEASE: u32 = 279;
/// El .NET que exige tModLoader: con .NET 10 no arranca (§7.3, D-T5).
pub const TML_DOTNET_VERSION: &str = "8.0.34";
/// Lo que arranca `dotnet`, dentro de `server/`.
pub const TML_DLL: &str = "tModLoader.dll";
/// Carpeta de mods y configuración de tModLoader, dentro de `server/`
/// (`-tmlsavedirectory`): así nada va a `Documentos` (§7.3).
pub const TML_SAVE_DIR: &str = "tml";

/// El ejecutable, dentro de `server/`.
const EXE: &str = "TShock.Server.exe";
/// El ejecutable del server oficial (.NET Framework 4, 32 bits).
pub const OFFICIAL_EXE: &str = "TerrariaServer.exe";

/// Qué server de Terraria corre una instancia. Sale del motor (D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    TShock,
    Official,
    TModLoader,
}

impl Variant {
    /// `None` si el motor no es de Terraria.
    pub fn of(engine: &InstanceEngine) -> Option<Self> {
        match engine {
            InstanceEngine::TShock => Some(Self::TShock),
            InstanceEngine::TerrariaOfficial => Some(Self::Official),
            InstanceEngine::TModLoader => Some(Self::TModLoader),
            _ => None,
        }
    }

    /// La versión de Terraria con la que entran los jugadores.
    pub fn terraria_version(self) -> &'static str {
        match self {
            Self::TShock => TERRARIA_VERSION,
            Self::Official => OFFICIAL_VERSION,
            Self::TModLoader => TML_TERRARIA_VERSION,
        }
    }
}

/// El número de mundo más nuevo que abre el server de esta instancia.
fn server_world_release(instance: &Instance) -> Result<u32, String> {
    match Variant::of(&instance.loader) {
        Some(Variant::TShock) => Ok(TSHOCK_WORLD_RELEASE),
        Some(Variant::TModLoader) => Ok(TML_WORLD_RELEASE),
        Some(Variant::Official) => install::official_release(&instance.version)
            .map(|r| r.world_release)
            .ok_or_else(|| format!("Unsupported Terraria server version: {:?}", instance.version)),
        None => Err("Not a Terraria instance".into()),
    }
}

/// El server oficial usa el XNA Framework 4.0 de Windows, que **instala el
/// juego** (no viene en el zip). Para avisar en la interfaz: no se bloquea
/// el arranque porque no está probado qué pasa sin él (§7.1).
pub fn xna_installed() -> bool {
    let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    windir.join(r"Microsoft.NET\assembly\GAC_32\Microsoft.Xna.Framework").is_dir()
}

/// Sin ventana de consola en Windows.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Terraria;

/// La única instancia del juego (no tiene estado).
pub static TERRARIA: Terraria = Terraria;

/// Qué .NET usa el server y si corre en modo compatibilidad. Para el
/// indicador que pidió Luis ("usa .NET 10") en la interfaz.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct DotnetInfo {
    pub version: &'static str,
    /// TShock está hecho para un .NET más viejo y corre con
    /// `DOTNET_ROLL_FORWARD=Major`.
    pub roll_forward: bool,
}

pub fn dotnet_info() -> DotnetInfo {
    DotnetInfo {
        version: DOTNET_VERSION,
        roll_forward: dotnet_major(DOTNET_VERSION) > TSHOCK_DOTNET_MAJOR,
    }
}

fn dotnet_major(version: &str) -> u32 {
    version.split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0)
}

/// Carpeta del .NET portable: `<AppData>/runtimes/dotnet/<versión>`.
/// Sale de la ubicación de la instancia (`<AppData>/instances/<x>`), no de
/// un ajuste: ni un `instance.json` ni un ZIP importado pueden apuntar el
/// server a otro programa.
fn dotnet_dir(instance_path: &Path) -> Result<PathBuf, String> {
    Ok(install::dotnet_dir(app_data_of(instance_path)?))
}

/// `<AppData>` a partir de `<AppData>/instances/<x>`.
fn app_data_of(instance_path: &Path) -> Result<&Path, String> {
    let instances = instance_path.parent().filter(|p| p.file_name().is_some_and(|n| n == "instances"));
    instances
        .and_then(Path::parent)
        .ok_or_else(|| format!("Unexpected instance location: {}", instance_path.display()))
}

/// El `serverconfig.txt` que el panel escribe en cada arranque. Con esto
/// el server **no pregunta nada** por la consola (§2).
pub fn serverconfig(t: &TerrariaSettings, port: u16, worlds: &Path) -> String {
    let world = worlds.join(format!("{}.wld", t.world_name));
    let mut lines = vec![
        "# Lo escribe AnvilCraft en cada arranque: los cambios a mano se pierden.".to_string(),
        format!("world={}", world.display()),
        format!("autocreate={}", t.world_size),
        format!("worldname={}", t.world_name),
        format!("difficulty={}", t.difficulty),
        format!("worldpath={}", worlds.display()),
        format!("maxplayers={}", t.max_players),
        format!("port={port}"),
        format!("secure={}", u8::from(t.secure)),
        // El panel no abre puertos en el router por su cuenta.
        "upnp=0".to_string(),
    ];
    // La contraseña NO va aquí: TShock la ignora (solo usa la de su
    // `config.json`, ver `write_tshock_password`). Probado con un cliente
    // real y por protocolo, §10.4.
    if !t.motd.is_empty() {
        lines.push(format!("motd={}", t.motd));
    }
    // Ajustes avanzados del mundo (los de creación solo valen si el mundo no existe).
    if !t.seed.is_empty() {
        lines.push(format!("seed={}", t.seed));
    }
    // Con Zenith van también las otras siete, como en el juego.
    for s in t.effective_special_seeds() {
        lines.push(format!("seed_{s}=1"));
    }
    lines.push(format!("worldrollbackstokeep={}", t.rollbacks_to_keep));
    if t.difficulty == 3 {
        for (k, v) in &t.journey_permissions {
            lines.push(format!("journeypermission_{k}={v}"));
        }
    }
    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

/// Revisa que el puerto TCP esté libre abriéndolo y soltándolo al momento
/// (TShock escucha en todas las interfaces). Si otro programa lo tiene, o
/// Windows no deja usarlo, el server no arranca y se dice por qué.
pub fn check_port_free(port: u16) -> Result<(), String> {
    match std::net::TcpListener::bind(("0.0.0.0", port)) {
        Ok(listener) => {
            drop(listener);
            Ok(())
        }
        Err(e) => Err(format!(
            "Port {port} is already in use or blocked by another program ({e}). Choose another port in Settings or close that program."
        )),
    }
}

/// Pila que reserva cada hilo de TShock: 64 MiB (se reserva, pero solo se
/// usa si hace falta). Ver `ensure_stack_reserve`.
pub const STACK_RESERVE: u64 = 64 * 1024 * 1024;

/// Sube la pila por hilo que pide `TShock.Server.exe` en su encabezado PE
/// (`SizeOfStackReserve`) a `STACK_RESERVE` si tiene menos.
///
/// Por qué: al generar ciertos mundos (Zenith, "Growing spider caves")
/// Terraria recursa miles de niveles en `WorldGen.nextCount` y a veces
/// revienta la pila de 1,5 MiB ("Stack overflow"): el server muere y el mundo
/// no se crea (§10.7). En Windows los hilos de .NET toman ese tamaño del
/// encabezado del `.exe` (medido: con 64 MiB, los 20 hilos de TShock reservan
/// 64 MiB); la variable `DOTNET_DefaultStackSize` **no** sirve aquí (medido).
///
/// Solo toca ese número de 8 bytes, y solo si el archivo es un ejecutable de
/// 64 bits válido (`PE32+`); si no, no arranca (fail-closed). El `.exe` no
/// viene firmado, así que no se rompe ninguna firma.
pub fn ensure_stack_reserve(exe: &Path) -> Result<(), String> {
    let mal = || format!("Unexpected TShock executable: {}", exe.display());
    let mut data = fs::read(exe).map_err(|e| e.to_string())?;
    let u32_at = |d: &[u8], i: usize| d.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let pe = u32_at(&data, 0x3C).ok_or_else(mal)? as usize;
    if data.get(0..2) != Some(&b"MZ"[..]) || data.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err(mal());
    }
    let opt = pe + 24;
    if data.get(opt..opt + 2) != Some(&[0x0B, 0x02][..]) {
        return Err(mal()); // no es PE32+ (64 bits)
    }
    let off = opt + 72; // SizeOfStackReserve en PE32+
    let actual = data.get(off..off + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).ok_or_else(mal)?;
    if actual >= STACK_RESERVE {
        return Ok(());
    }
    data[off..off + 8].copy_from_slice(&STACK_RESERVE.to_le_bytes());
    fs::write(exe, data).map_err(|e| e.to_string())
}

/// "Listo": solo `Server started`. Ojo: `Type 'help'` sale **antes** y si
/// se toma como listo, un `exit` temprano cuelga a TShock (§10.2).
const READY: &[&str] = &["server started"];
const STOPPING: &[&str] = &["server shutting down"];
/// Sin procesos hijo: el PID que lanza el panel es el server (§10).
const PROCESSES: &[&str] = &["tshock.server"];
const OFFICIAL_PROCESSES: &[&str] = &["terrariaserver"];
/// tModLoader corre dentro de `dotnet.exe`. Para matar huérfanos, el runtime
/// además exige que su carpeta de trabajo esté **dentro de la instancia**
/// (`server/`): otros `dotnet` de la PC no se tocan.
const TML_PROCESSES: &[&str] = &["dotnet"];
/// Si tModLoader falla, escribe esto y abre una ventana de error que lo
/// congela (§7.3). La primera es el título de esa ventana (cualquier
/// versión); la segunda, el error al arrancar.
const TML_FATAL: &[&str] = &["tmodloader v*fatal error", "an unexpected error occurred during tml startup"];

/// Pone la contraseña del server en el `config.json` de TShock
/// (`Settings.ServerPassword`), que es la **única** que TShock usa
/// (`HandleConnecting` en `GetDataHandlers.cs`). Conserva todo lo demás del
/// archivo. Si no existe (primer arranque), crea uno mínimo y TShock
/// completa el resto. Si existe pero no se entiende, error: fail-closed.
pub fn write_tshock_password(config_json: &Path, password: Option<&str>) -> Result<(), String> {
    use serde_json::{json, Value};
    let valor = password.unwrap_or("");
    let mut doc = if config_json.exists() {
        let texto = fs::read_to_string(config_json).map_err(|e| e.to_string())?;
        serde_json::from_str::<Value>(&texto)
            .map_err(|_| "TShock config.json is not valid JSON: fix or delete it (server not started)".to_string())?
    } else {
        json!({ "Settings": {} })
    };
    let settings = doc
        .get_mut("Settings")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "TShock config.json has no \"Settings\" section (server not started)".to_string())?;
    if settings.get("ServerPassword").and_then(Value::as_str) == Some(valor) && config_json.exists() {
        return Ok(()); // ya está: no reescribir
    }
    settings.insert("ServerPassword".into(), Value::String(valor.to_string()));
    if let Some(dir) = config_json.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let texto = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(config_json, texto).map_err(|e| e.to_string())
}

/// Entradas y salidas en el log de TShock:
/// `Broadcast: cPathz (Mexico) has joined.` / `Broadcast: cPathz has left.`
/// (el paréntesis es el país de GeoIP; `N/A` en la LAN). Solo las líneas
/// `INFO: Broadcast:` las escribe el server: el chat de un jugador va como
/// `INFO: <nombre> texto` y no puede imitarlas (un test lo prueba).
static JOINED: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"INFO: Broadcast: (.+?)(?: \([^()]*\))? has joined\.\s*$").expect("regex válida"));
static LEFT: Lazy<Regex> = Lazy::new(|| Regex::new(r"INFO: Broadcast: (.+) has left\.\s*$").expect("regex válida"));

/// Jugadores conectados según el log de **esta** ejecución (TShock abre un
/// log nuevo en cada arranque).
fn count_players(log: &str) -> u32 {
    let mut online = std::collections::BTreeSet::new();
    for l in log.lines() {
        if let Some(c) = JOINED.captures(l) {
            online.insert(c[1].to_string());
        } else if let Some(c) = LEFT.captures(l) {
            online.remove(&c[1]);
        }
    }
    online.len() as u32
}

/// Entrada de un jugador en la **consola** (stdout) de los tres tipos:
/// `cPathz has joined.` (oficial, tModLoader), `cPathz (N/A) has joined.` y
/// `cPathz has joined. IP: …` (TShock). Puede venir tras el prompt `: `. El
/// chat sale como `<nombre> texto`, así que una línea que empieza con `<`
/// no cuenta (lo peor que logra imitarla es una copia de más).
static JOIN_CONSOLE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[\s:]*[^<\s:].*? has joined\.(?: IP: \S+)?\s*$").expect("regex válida"));

fn is_join_line(line: &str) -> bool {
    JOIN_CONSOLE.is_match(line)
}

/// IPs de los jugadores en la consola de TShock: `... has joined. IP: 1.2.3.4`
/// y las líneas que **empiezan** con `IP:puerto` (`... is connecting...`,
/// `... was booted: Kicked: Invalid server password.`). Patrones concretos
/// (no "cualquier cosa con puntos"): `Terraria Server v1.4.5.8` no es una IP.
static IP_JOINED: Lazy<Regex> = Lazy::new(|| Regex::new(r"(IP: )\S+").expect("regex válida"));
static IP_CONNECTING: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^(\s*:?\s*)(?:(?:\d{1,3}\.){3}\d{1,3}|\[[0-9A-Fa-f:]+\]):\d+\b").expect("regex válida"));

/// La línea donde TShock muestra el código de setup:
/// `To setup the server, join the game and type /setup <código>`.
static SETUP_CODE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)(/setup\s+)\S+").expect("regex válida"));

impl GameStrategy for Terraria {
    fn id(&self) -> &'static str {
        "terraria"
    }

    fn build_command(&self, instance: &Instance, instance_path: &Path) -> Result<Command, String> {
        let t = settings::of(&instance.settings).ok_or_else(|| "Not a Terraria instance".to_string())?;
        t.validate()?;
        // Un mundo más nuevo que el server lo deja colgado en el menú de
        // elegir mundo (§7.2 de TERRARIA_TIPOS): mejor explicarlo antes.
        let world = instance_path.join("server").join("worlds").join(format!("{}.wld", t.world_name));
        versions::check_world(&world, server_world_release(instance)?)?;
        match Variant::of(&instance.loader) {
            Some(Variant::TShock) => {}
            Some(Variant::Official) => return official_command(t, instance.settings.port, instance_path),
            Some(Variant::TModLoader) => return tml_command(t, instance.settings.port, instance_path),
            None => return Err("Not a Terraria instance".into()),
        }

        let server = instance_path.join("server");
        let exe = server.join(EXE);
        if !exe.is_file() {
            return Err(format!("TShock is not installed in this instance (missing server/{EXE})"));
        }
        let dotnet = dotnet_dir(instance_path)?;
        if !dotnet.join("host").join("fxr").is_dir() {
            return Err(format!(".NET {DOTNET_VERSION} is not installed (expected in {})", dotnet.display()));
        }
        // Pila grande para que generar un mundo Zenith no reviente (§10.7).
        ensure_stack_reserve(&exe)?;

        // Con el puerto ocupado TShock se cierra solo, sin error y con
        // código 0 (probado, §10.6): mejor avisar antes de arrancar.
        check_port_free(instance.settings.port)?;

        let worlds = server.join("worlds");
        fs::create_dir_all(&worlds).map_err(|e| e.to_string())?;
        let config = server.join("serverconfig.txt");
        fs::write(&config, serverconfig(t, instance.settings.port, &worlds)).map_err(|e| e.to_string())?;
        // Si la contraseña no se puede aplicar, el server NO arranca: correr
        // sin contraseña cuando el dueño puso una sería peor que no correr.
        write_tshock_password(&server.join("tshock").join("config.json"), t.password())?;

        let mut cmd = Command::new(&exe);
        cmd.current_dir(&server)
            .arg("-config")
            .arg(&config)
            .arg("-noupnp")
            // Puerto y jugadores también por argumento: el `config.json` de
            // TShock (`ServerPort`, `MaxSlots`) le gana al `serverconfig.txt`,
            // pero la línea de comandos le gana a los dos (probado, §10.3).
            // No son secretos; la contraseña NO va por aquí.
            .arg("-port")
            .arg(instance.settings.port.to_string())
            .arg("-maxplayers")
            .arg(t.max_players.to_string())
            // El "mal" del mundo nuevo solo existe como argumento de TShock.
            .arg("-worldevil")
            .arg(t.world_evil.arg())
            // .NET portable, solo para este proceso: nada se instala en Windows.
            .env("DOTNET_ROOT", &dotnet)
            .env("DOTNET_ROOT_X64", &dotnet)
            .env("DOTNET_MULTILEVEL_LOOKUP", "0");
        if dotnet_info().roll_forward {
            cmd.env("DOTNET_ROLL_FORWARD", "Major");
        } else {
            cmd.env_remove("DOTNET_ROLL_FORWARD");
        }
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        Ok(cmd)
    }

    fn console(&self, instance: &Instance) -> ConsoleProfile {
        ConsoleProfile {
            // Los dos dicen `Server started` al quedar listos.
            ready_markers: READY,
            stopping_markers: STOPPING,
            // Guarda el mundo y sale. `exit-nosave` nunca.
            stop_command: "exit",
            // Terraria en Windows lee la consola en UTF-16 (§10.1; el
            // oficial igual, §7.1 de TERRARIA_TIPOS).
            stdin_encoding: StdinEncoding::Utf16Le,
            process_names: match Variant::of(&instance.loader) {
                Some(Variant::Official) => OFFICIAL_PROCESSES,
                Some(Variant::TModLoader) => TML_PROCESSES,
                _ => PROCESSES,
            },
            // TShock se cuelga con un `exit` temprano; el oficial no (§7.1),
            // pero esperar a "listo" tampoco le hace daño.
            stop_when_ready: true,
            fatal_markers: match Variant::of(&instance.loader) {
                Some(Variant::TModLoader) => TML_FATAL,
                _ => &[],
            },
        }
    }

    fn parse_line(&self, raw: &str) -> ParsedLog {
        ParsedLog::plain(raw)
    }

    fn command_policy(&self, instance: &Instance) -> &'static CommandPolicy {
        match Variant::of(&instance.loader) {
            // Sus comandos (y los que agregan los mods) no están revisados:
            // todo espera la aprobación del dueño (§6 de TERRARIA_TIPOS).
            Some(Variant::TModLoader) => &CommandPolicy::CLOSED,
            _ => &commands::COMMAND_POLICY,
        }
    }

    fn redact_for_agent(&self, instance: &Instance, line: &str) -> String {
        redact(settings::of(&instance.settings).and_then(TerrariaSettings::password), line)
    }

    fn latest_log(&self, instance_path: &Path) -> Option<PathBuf> {
        // tModLoader escribe uno por ejecución con nombre fijo.
        let tml = instance_path.join("server").join("tModLoader-Logs").join("server.log");
        if tml.is_file() {
            return Some(tml);
        }
        // TShock escribe log (el oficial, solo consola). Una instancia
        // oficial no tiene `tshock/logs`, salvo que venga de una TShock.
        let dir = instance_path.join("server").join("tshock").join("logs");
        fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "log"))
            .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
            .map(|e| e.path())
    }

    fn player_count(&self, instance: &Instance, log: &str) -> Option<(u32, u32)> {
        if Variant::of(&instance.loader) != Some(Variant::TShock) {
            return None; // el formato de `log` es de TShock
        }
        let max = settings::of(&instance.settings).map(|t| u32::from(t.max_players))?;
        Some((count_players(log), max))
    }

    fn is_player_join(&self, line: &str) -> bool {
        is_join_line(line)
    }

    fn on_ready_commands(&self, instance: &Instance) -> Vec<String> {
        // Los permisos de Viaje por grupo son de TShock: el oficial no tiene grupos.
        if Variant::of(&instance.loader) != Some(Variant::TShock) {
            return Vec::new();
        }
        settings::of(&instance.settings).map(|t| t.tshock_journey_commands()).unwrap_or_default()
    }

    /// Copia automática de los mundos al detener (`docs/COPIAS_MUNDOS.md`).
    /// La versión del nombre: la de la instancia en el Oficial (puede
    /// cambiar), la fija de TShock y tModLoader.
    /// Sin jugadores no hay copia: al cerrar, Terraria guarda el mundo igual
    /// (la hora avanza y rota sus `.bak`), así que los archivos cambian
    /// aunque nadie haya jugado, y arrancar y detener varias veces llenaba
    /// las 10 copias con copias casi iguales (prueba con Luis, 2026-12-06).
    fn after_clean_stop(&self, instance: &Instance, instance_path: &Path, someone_joined: bool) -> Option<String> {
        let variant = Variant::of(&instance.loader)?;
        if !someone_joined {
            return Some("[AnvilCraft] Nobody joined: no automatic backup of the worlds.".to_string());
        }
        let version = match variant {
            Variant::Official => instance.version.as_str(),
            _ => variant.terraria_version(),
        };
        match versions::auto_backup_worlds(instance_path, version, chrono::Utc::now(), versions::AUTO_KEEP) {
            Ok(Some(name)) => Some(format!("[AnvilCraft] Worlds backed up: {name}")),
            Ok(None) => None,
            Err(e) => Some(format!("[AnvilCraft] The automatic backup of the worlds failed: {e}")),
        }
    }

    /// Terraria se protege con la contraseña del server (la que TShock usa
    /// de verdad, §4.4 de MULTI_JUEGO).
    fn internet_profile(&self, instance: &Instance, _instance_path: &Path) -> Option<InternetProfile> {
        let t = settings::of(&instance.settings)?;
        Some(InternetProfile {
            tunnel_type: "terraria",
            port: instance.settings.port,
            protected: t.password().is_some(),
            lock: "password",
            public_ok: true,
        })
    }
}

/// El comando del server **oficial**: `TerrariaServer.exe -config … -noupnp`.
/// Sin .NET portable (usa el .NET Framework de Windows) y sin tocar el
/// ejecutable. Todo va en el `serverconfig.txt`, incluida la contraseña (el
/// oficial sí la lee de ahí); nada secreto por línea de comandos.
fn official_command(t: &TerrariaSettings, port: u16, instance_path: &Path) -> Result<Command, String> {
    let server = instance_path.join("server");
    let exe = server.join(OFFICIAL_EXE);
    if !exe.is_file() {
        return Err(format!("The Terraria server is not installed in this instance (missing server/{OFFICIAL_EXE})"));
    }
    check_port_free(port)?;
    let worlds = server.join("worlds");
    fs::create_dir_all(&worlds).map_err(|e| e.to_string())?;
    let config = server.join("serverconfig.txt");
    fs::write(&config, official_serverconfig(t, port, &worlds)).map_err(|e| e.to_string())?;

    let mut cmd = Command::new(&exe);
    cmd.current_dir(&server).arg("-config").arg(&config).arg("-noupnp");
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    Ok(cmd)
}

/// El comando de **tModLoader** (§7.3): `dotnet tModLoader.dll -server` con
/// el .NET 8 portable del panel (nunca el script de tModLoader, que baja uno
/// sin verificar). La contraseña va en el `serverconfig.txt`, como en el
/// oficial; mods y configuración en `server/tml` (nada en `Documentos`).
fn tml_command(t: &TerrariaSettings, port: u16, instance_path: &Path) -> Result<Command, String> {
    let server = instance_path.join("server");
    if !server.join(TML_DLL).is_file() {
        return Err(format!("tModLoader is not installed in this instance (missing server/{TML_DLL})"));
    }
    let dotnet = install::dotnet_dir_of(app_data_of(instance_path)?, TML_DOTNET_VERSION);
    let exe = dotnet.join("dotnet.exe");
    if !dotnet.join("host").join("fxr").is_dir() || !exe.is_file() {
        return Err(format!(".NET {TML_DOTNET_VERSION} is not installed (expected in {})", dotnet.display()));
    }
    check_port_free(port)?;
    let worlds = server.join("worlds");
    fs::create_dir_all(&worlds).map_err(|e| e.to_string())?;
    let save = server.join(TML_SAVE_DIR);
    fs::create_dir_all(&save).map_err(|e| e.to_string())?;
    let config = server.join("serverconfig.txt");
    fs::write(&config, official_serverconfig(t, port, &worlds)).map_err(|e| e.to_string())?;

    // Sus bibliotecas nativas (SDL2...) se buscan en el PATH, como hace su
    // script de arranque.
    let native = server.join("Libraries").join("Native").join("Windows");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(std::iter::once(native).chain(std::env::split_paths(&path))).map_err(|e| e.to_string())?;

    let mut cmd = Command::new(&exe);
    cmd.current_dir(&server)
        .arg(TML_DLL)
        .arg("-server")
        .arg("-nosteam")
        .arg("-config")
        .arg(&config)
        .arg("-tmlsavedirectory")
        .arg(&save)
        .arg("-savedirectory")
        .arg(&save)
        .arg("-noupnp")
        .env("DOTNET_ROOT", &dotnet)
        .env("DOTNET_ROOT_X64", &dotnet)
        .env("DOTNET_MULTILEVEL_LOOKUP", "0")
        // Su .NET 8 con el último parche (pide 8.0.0; el panel trae 8.0.34),
        // nunca uno más nuevo: con .NET 10 no arranca. `Disable` exige
        // 8.0.0 exacto y no arranca (prueba real de Luis, 2026-12-03).
        .env("DOTNET_ROLL_FORWARD", "LatestPatch")
        .env("PATH", path);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    Ok(cmd)
}

/// `serverconfig` más la contraseña: en el oficial es el único lugar donde
/// va. `validate` ya rechazó saltos de línea, así que no se pueden colar
/// otras claves.
fn official_serverconfig(t: &TerrariaSettings, port: u16, worlds: &Path) -> String {
    let mut out = serverconfig(t, port, worlds);
    if let Some(pw) = t.password() {
        out.push_str(&format!("password={pw}\r\n"));
    }
    out
}

/// Tapa lo que una IA no tiene por qué ver: el código de setup, la
/// contraseña del server y las IPs de los jugadores.
fn redact(password: Option<&str>, line: &str) -> String {
    let mut out = SETUP_CODE.replace_all(line, "${1}[REDACTED]").into_owned();
    out = IP_JOINED.replace_all(&out, "${1}[IP]").into_owned();
    out = IP_CONNECTING.replace_all(&out, "${1}[IP]").into_owned();
    if let Some(pw) = password {
        out = out.replace(pw, "[REDACTED]");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{InstanceEngine, InstanceSettings, InstanceState};

    fn instancia(t: TerrariaSettings) -> Instance {
        Instance {
            id: "t".into(),
            name: "t".into(),
            icon: String::new(),
            loader: InstanceEngine::TShock,
            version: TERRARIA_VERSION.into(),
            path: "t".into(),
            date_created: chrono::Utc::now(),
            last_played: None,
            state: InstanceState::Stopped,
            settings: {
                // Un puerto libre de verdad: el arranque revisa que no esté
                // ocupado, y 7777 puede tenerlo un server encendido.
                let mut s = InstanceSettings::terraria(t);
                s.port = puerto_libre();
                s
            },
            build: None,
        }
    }

    /// Un "ejecutable" mínimo de 64 bits: solo los encabezados que se leen.
    fn pe_falso(pila: u64) -> Vec<u8> {
        let mut d = vec![0u8; 0x200];
        d[0..2].copy_from_slice(b"MZ");
        d[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        d[0x98..0x9A].copy_from_slice(&[0x0B, 0x02]);
        d[0x98 + 72..0x98 + 80].copy_from_slice(&pila.to_le_bytes());
        d
    }

    fn pila(exe: &Path) -> u64 {
        let d = fs::read(exe).unwrap();
        u64::from_le_bytes(d[0x98 + 72..0x98 + 80].try_into().unwrap())
    }

    #[test]
    fn entrada_de_jugador_en_la_consola() {
        // Los tres tipos (líneas reales de las pruebas con Luis)
        assert!(is_join_line("cPathz has joined."));
        assert!(is_join_line("cPathz (N/A) has joined."));
        assert!(is_join_line("Ana Maria (Mexico) has joined."));
        assert!(is_join_line("cPathz has joined. IP: 127.0.0.1"));
        assert!(is_join_line(": cPathz has joined."));
        // Chat y otras líneas no cuentan
        assert!(!is_join_line("<cPathz> Falso has joined."));
        assert!(!is_join_line(": <cPathz> Falso has joined."));
        assert!(!is_join_line("cPathz has left."));
        assert!(!is_join_line("Server started"));
        assert!(!is_join_line("has joined."));
    }

    #[test]
    fn sin_jugadores_no_hay_copia() {
        let dir = std::env::temp_dir().join(format!("anvilcraft-sin-jugadores-{}", std::process::id()));
        let worlds = dir.join("server").join("worlds");
        fs::create_dir_all(&worlds).unwrap();
        fs::write(worlds.join("Mundo.wld"), b"mundo").unwrap();
        let mut inst = Instance::for_tests(InstanceEngine::TerrariaOfficial);
        inst.version = "1.4.6.1".into();
        let aviso = Terraria.after_clean_stop(&inst, &dir, false).unwrap();
        assert!(aviso.contains("Nobody joined"), "{aviso}");
        assert!(!dir.join("backups").exists());
        let aviso = Terraria.after_clean_stop(&inst, &dir, true).unwrap();
        assert!(aviso.contains("Worlds backed up"), "{aviso}");
        assert_eq!(fs::read_dir(dir.join("backups")).unwrap().count(), 1);
        inst.loader = InstanceEngine::Purpur;
        assert_eq!(Terraria.after_clean_stop(&inst, &dir, true), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn la_pila_de_tshock_sube_a_64_mib_y_nada_mas_cambia() {
        let dir = std::env::temp_dir().join(format!("anvilcraft-pila-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(EXE);
        let antes = pe_falso(1536 * 1024);
        fs::write(&exe, &antes).unwrap();
        ensure_stack_reserve(&exe).unwrap();
        let despues = fs::read(&exe).unwrap();
        assert_eq!(pila(&exe), STACK_RESERVE);
        // Solo cambian los 8 bytes de la pila.
        let distintos: Vec<usize> = (0..antes.len()).filter(|&i| antes[i] != despues[i]).collect();
        assert!(distintos.iter().all(|&i| (0x98 + 72..0x98 + 80).contains(&i)), "{distintos:?}");
        // Una segunda vez no reescribe; una pila ya mayor no se achica.
        fs::write(&exe, pe_falso(STACK_RESERVE * 2)).unwrap();
        ensure_stack_reserve(&exe).unwrap();
        assert_eq!(pila(&exe), STACK_RESERVE * 2);
        // Lo que no es un ejecutable de 64 bits no se toca y no arranca.
        for malo in [Vec::new(), b"no soy un exe".to_vec(), {
            let mut d = pe_falso(1);
            d[0x98] = 0x0B;
            d[0x99] = 0x01; // PE32 (32 bits)
            d
        }] {
            fs::write(&exe, &malo).unwrap();
            assert!(ensure_stack_reserve(&exe).is_err());
            assert_eq!(fs::read(&exe).unwrap(), malo);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    fn puerto_libre() -> u16 {
        std::net::TcpListener::bind(("0.0.0.0", 0)).unwrap().local_addr().unwrap().port()
    }

    /// `<tmp>/AppData/instances/t` con TShock y .NET "instalados" (vacíos).
    fn appdata(nombre: &str, con_tshock: bool, con_dotnet: bool) -> PathBuf {
        let raiz = std::env::temp_dir().join(format!("anvilcraft-terraria-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        let inst = raiz.join("instances").join("t");
        fs::create_dir_all(inst.join("server")).unwrap();
        if con_tshock {
            fs::write(inst.join("server").join(EXE), pe_falso(1536 * 1024)).unwrap();
        }
        if con_dotnet {
            fs::create_dir_all(raiz.join("runtimes").join("dotnet").join(DOTNET_VERSION).join("host").join("fxr")).unwrap();
        }
        inst
    }

    fn env(cmd: &Command, k: &str) -> Option<String> {
        cmd.get_envs()
            .find(|(n, _)| *n == k)
            .and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn arranca_con_config_y_dotnet_portable() {
        let inst = appdata("ok", true, true);
        let cfg = instancia(TerrariaSettings::default());
        let cmd = TERRARIA.build_command(&cfg, &inst).unwrap();
        let args: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args[0], "-config");
        assert!(args.contains(&"-noupnp".to_string()));
        // Puerto y jugadores por argumento (el config.json de TShock gana al serverconfig).
        let i = args.iter().position(|a| a == "-port").expect("-port");
        assert_eq!(args[i + 1], cfg.settings.port.to_string());
        let i = args.iter().position(|a| a == "-maxplayers").expect("-maxplayers");
        assert_eq!(args[i + 1], "8");
        assert_eq!(cmd.get_current_dir(), Some(inst.join("server").as_path()));
        let dotnet = inst.parent().unwrap().parent().unwrap().join("runtimes").join("dotnet").join(DOTNET_VERSION);
        assert_eq!(env(&cmd, "DOTNET_ROOT"), Some(dotnet.to_string_lossy().into_owned()));
        assert_eq!(env(&cmd, "DOTNET_MULTILEVEL_LOOKUP").as_deref(), Some("0"));
        assert_eq!(env(&cmd, "DOTNET_ROLL_FORWARD").as_deref(), Some("Major"));
        // Pila grande: sin ella, generar un mundo Zenith a veces revienta (§10.7).
        assert_eq!(pila(&inst.join("server").join(EXE)), STACK_RESERVE);
        // La contraseña nunca va en la línea de comandos.
        assert!(!args.iter().any(|a| a.contains("password") || a == "-pass"));
        assert!(inst.join("server").join("serverconfig.txt").is_file());
        assert!(inst.join("server").join("worlds").is_dir());
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn sin_tshock_o_sin_dotnet_no_arranca() {
        let inst = appdata("sin-tshock", false, true);
        let e = TERRARIA.build_command(&instancia(TerrariaSettings::default()), &inst).unwrap_err();
        assert!(e.contains("TShock is not installed"), "{e}");
        let inst = appdata("sin-dotnet", true, false);
        let e = TERRARIA.build_command(&instancia(TerrariaSettings::default()), &inst).unwrap_err();
        assert!(e.contains(".NET"), "{e}");
    }

    #[test]
    fn ajustes_invalidos_no_arrancan_ni_escriben_config() {
        let inst = appdata("invalido", true, true);
        let mala = TerrariaSettings { password: Some("x\nworld=C:\\otro.wld".into()), ..Default::default() };
        assert!(TERRARIA.build_command(&instancia(mala), &inst).is_err());
        assert!(!inst.join("server").join("serverconfig.txt").exists());
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn instancia_fuera_de_instances_no_arranca() {
        // El .NET sale de `<AppData>/instances/<x>`: en otro lugar, error.
        let raiz = std::env::temp_dir().join(format!("anvilcraft-terraria-suelta-{}", std::process::id()));
        fs::create_dir_all(raiz.join("server")).unwrap();
        fs::write(raiz.join("server").join(EXE), b"").unwrap();
        assert!(TERRARIA.build_command(&instancia(TerrariaSettings::default()), &raiz).is_err());
        let _ = fs::remove_dir_all(raiz);
    }

    #[test]
    fn serverconfig_completo_y_sin_sorpresas() {
        let worlds = Path::new(r"C:\AppData\instances\t\server\worlds");
        let t = TerrariaSettings {
            world_name: "Isla".into(),
            world_size: 2,
            difficulty: 1,
            max_players: 12,
            password: None,
            motd: String::new(),
            secure: true,
            ..Default::default()
        };
        let c = serverconfig(&t, 7790, worlds);
        assert!(c.contains(r"world=C:\AppData\instances\t\server\worlds\Isla.wld"));
        for l in ["autocreate=2", "worldname=Isla", "difficulty=1", "maxplayers=12", "port=7790", "secure=1", "upnp=0"] {
            assert!(c.lines().any(|x| x == l), "falta {l}");
        }
        assert!(!c.contains("password"), "sin contraseña no hay línea password");
        assert!(!c.contains("priority"), "no se roba CPU (§9a)");

        let con = TerrariaSettings { password: Some("abc 123".into()), motd: "Hola".into(), secure: false, ..t };
        let c = serverconfig(&con, 7777, worlds);
        // La contraseña no va al serverconfig (TShock la ignora): va al config.json.
        assert!(!c.contains("password") && !c.contains("abc 123"));
        assert!(c.lines().any(|x| x == "motd=Hola"));
        assert!(c.lines().any(|x| x == "secure=0"));
    }

    #[test]
    fn ajustes_avanzados_al_serverconfig_y_al_comando() {
        use settings::WorldEvil;
        let worlds = Path::new(r"C:\AppData\instances\t\server\worlds");
        let t = TerrariaSettings {
            seed: "05162020".into(),
            special_seeds: vec!["drunk".into(), "skyblock".into()],
            rollbacks_to_keep: 4,
            journey_permissions: [("godmode".to_string(), 0u8), ("time_setspeed".to_string(), 1)].into(),
            difficulty: 3,
            world_evil: WorldEvil::Crimson,
            ..Default::default()
        };
        let c = serverconfig(&t, 7777, worlds);
        for l in ["seed=05162020", "seed_drunk=1", "seed_skyblock=1", "worldrollbackstokeep=4",
                  "journeypermission_godmode=0", "journeypermission_time_setspeed=1"] {
            assert!(c.lines().any(|x| x == l), "falta {l}");
        }
        assert!(!c.contains("seed_remix"), "solo las activadas");
        // Los permisos de Viaje solo se escriben en modo Viaje.
        let c = serverconfig(&TerrariaSettings { difficulty: 1, ..t.clone() }, 7777, worlds);
        assert!(!c.contains("journeypermission"));
        // Sin semilla no hay línea `seed=` (al azar).
        let c = serverconfig(&TerrariaSettings::default(), 7777, worlds);
        assert!(!c.lines().any(|x| x.starts_with("seed")));

        let inst = appdata("mal", true, true);
        let cmd = TERRARIA.build_command(&instancia(t), &inst).unwrap();
        let args: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let i = args.iter().position(|a| a == "-worldevil").expect("-worldevil");
        assert_eq!(args[i + 1], "crimson");
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn consola_de_tshock() {
        let p = TERRARIA.console(&instancia(TerrariaSettings::default()));
        assert!(p.is_ready_line("server started"));
        // `Type 'help'` sale antes de terminar de arrancar: no es "listo".
        assert!(!p.is_ready_line("type 'help' for a list of commands."));
        assert!(!p.is_ready_line("listening on port 7777"));
        assert!(p.is_stopping_line("server shutting down!"));
        assert_eq!(p.stop_command, "exit");
        assert_eq!(p.stdin_encoding, StdinEncoding::Utf16Le);
        assert!(p.stop_when_ready);
        assert!(p.owns_process("TShock.Server.exe"));
        assert!(!p.owns_process("java.exe"));
    }

    #[test]
    fn la_ia_no_ve_secretos() {
        let linea = "To setup the server, join the game and type /setup 4815162342";
        let r = redact(None, linea);
        assert_eq!(r, "To setup the server, join the game and type /setup [REDACTED]");
        assert!(!r.contains("4815162342"));
        // La línea siguiente de TShock no trae el código: queda igual.
        let sig = "This token will display until disabled by verification. (/setup)";
        assert_eq!(redact(None, sig), sig);
        // La contraseña, donde aparezca.
        assert_eq!(redact(Some("s3creta"), "Password: s3creta"), "Password: [REDACTED]");
        // Por la interfaz del contrato, con los ajustes de la instancia.
        let i = instancia(TerrariaSettings { password: Some("s3creta".into()), ..Default::default() });
        assert!(!TERRARIA.redact_for_agent(&i, "pw s3creta /setup 99").contains("s3creta"));
        assert!(!TERRARIA.redact_for_agent(&i, "pw s3creta /setup 99").contains("99"));
    }

    #[test]
    fn indicador_de_dotnet() {
        let d = dotnet_info();
        assert_eq!(d.version, DOTNET_VERSION);
        assert!(d.roll_forward, ".NET 10 con un TShock para .NET 9");
        assert_eq!(dotnet_major("9.0.23"), 9);
        assert_eq!(dotnet_major("basura"), 0);
    }

    #[test]
    fn log_mas_reciente() {
        let inst = appdata("logs", true, true);
        let logs = inst.join("server").join("tshock").join("logs");
        assert_eq!(TERRARIA.latest_log(&inst), None);
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("viejo.log"), "a").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        fs::write(logs.join("nuevo.log"), "b").unwrap();
        fs::write(logs.join("otro.txt"), "c").unwrap();
        assert_eq!(TERRARIA.latest_log(&inst), Some(logs.join("nuevo.log")));
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn la_contrasena_va_al_config_json_de_tshock() {
        let dir = std::env::temp_dir().join(format!("anvilcraft-tshock-pw-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cfg = dir.join("tshock").join("config.json");

        // Primer arranque: no existe; se crea mínimo con la contraseña.
        write_tshock_password(&cfg, Some("s3creta")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(v["Settings"]["ServerPassword"], "s3creta");

        // Existente: cambia solo la contraseña y conserva lo demás.
        fs::write(&cfg, r#"{"Settings":{"ServerPassword":"vieja","MaxSlots":8,"RestApiEnabled":false},"Otra":1}"#).unwrap();
        write_tshock_password(&cfg, Some("nueva")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(v["Settings"]["ServerPassword"], "nueva");
        assert_eq!(v["Settings"]["MaxSlots"], 8);
        assert_eq!(v["Settings"]["RestApiEnabled"], false);
        assert_eq!(v["Otra"], 1);

        // Sin contraseña: queda vacía (TShock no la pide).
        write_tshock_password(&cfg, None).unwrap();
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(v["Settings"]["ServerPassword"], "");

        // Un config.json roto o sin "Settings": error, no se toca ni arranca.
        for malo in ["{no es json", r#"{"Settings": 5}"#, "[]"] {
            fs::write(&cfg, malo).unwrap();
            assert!(write_tshock_password(&cfg, Some("x")).is_err(), "{malo}");
            assert_eq!(fs::read_to_string(&cfg).unwrap(), malo, "no lo pisa");
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn arrancar_escribe_la_contrasena_y_no_arranca_si_no_puede() {
        let inst = appdata("pw", true, true);
        let cfg = inst.join("server").join("tshock").join("config.json");
        let i = instancia(TerrariaSettings { password: Some("s3creta".into()), ..Default::default() });
        TERRARIA.build_command(&i, &inst).unwrap();
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(v["Settings"]["ServerPassword"], "s3creta");
        fs::write(&cfg, "{roto").unwrap();
        assert!(TERRARIA.build_command(&i, &inst).is_err());
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn cuenta_jugadores_por_entradas_y_salidas() {
        // Formato real del log de TShock (prueba 4.4 con Luis).
        let log = "\
2026-11-22 16:06:11 - Utils: INFO: Broadcast: cPathz (N/A) has joined.
2026-11-22 16:06:11 - Utils: INFO: cPathz has joined. IP: 127.0.0.1
2026-11-22 16:06:20 - Utils: INFO: Broadcast: Ana Maria (Mexico) has joined.
2026-11-22 16:06:25 - Utils: INFO: <cPathz> Broadcast: Falso has joined.
2026-11-22 16:07:19 - Utils: INFO: Broadcast: cPathz has left.
2026-11-22 16:07:35 - Utils: INFO: Broadcast: cPathz (N/A) has joined.
";
        // cPathz entró, salió y volvió; Ana Maria sigue; el chat no cuenta.
        assert_eq!(count_players(log), 2);
        assert_eq!(count_players(""), 0);
        let i = instancia(TerrariaSettings { max_players: 12, ..Default::default() });
        assert_eq!(TERRARIA.player_count(&i, log), Some((2, 12)));
    }

    #[test]
    fn la_ia_no_ve_ips_de_jugadores() {
        assert_eq!(redact(None, "cPathz has joined. IP: 189.203.10.7"), "cPathz has joined. IP: [IP]");
        assert_eq!(redact(None, ": 127.0.0.1:5003 is connecting..."), ": [IP] is connecting...");
        assert_eq!(redact(None, "189.203.10.7:61234 is connecting..."), "[IP] is connecting...");
        // Visto en la prueba 4.4: el rechazo por contraseña mala también trae la IP.
        assert_eq!(
            redact(None, "127.0.0.1:6343 was booted: Kicked: Invalid server password."),
            "[IP] was booted: Kicked: Invalid server password."
        );
        assert_eq!(redact(None, "[::1]:7000 is connecting..."), "[IP] is connecting...");
        // Una versión no es una IP.
        assert_eq!(redact(None, "Terraria Server v1.4.5.8"), "Terraria Server v1.4.5.8");
        assert_eq!(redact(None, "Online Players (1/8)"), "Online Players (1/8)");
    }

    #[test]
    fn con_el_puerto_ocupado_no_arranca_y_dice_por_que() {
        // Otro programa tiene el puerto (como el antivirus en la prueba real).
        let ocupado = std::net::TcpListener::bind(("0.0.0.0", 0)).unwrap();
        let port = ocupado.local_addr().unwrap().port();
        let inst = appdata("puerto", true, true);
        let mut i = instancia(TerrariaSettings::default());
        i.settings.port = port;
        let e = TERRARIA.build_command(&i, &inst).unwrap_err();
        assert!(e.contains(&format!("Port {port}")), "{e}");
        // Libre otra vez: arranca (y la revisión no se queda con el puerto).
        drop(ocupado);
        TERRARIA.build_command(&i, &inst).unwrap();
        std::net::TcpListener::bind(("0.0.0.0", port)).expect("el panel soltó el puerto");
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn zenith_escribe_las_otras_siete_y_skyblock_va_aparte() {
        let w = Path::new("w");
        let t = TerrariaSettings { special_seeds: vec!["zenith".into()], ..Default::default() };
        let cfg = serverconfig(&t, 7777, w);
        for s in settings::ZENITH_INCLUDES {
            assert!(cfg.contains(&format!("seed_{s}=1\r\n")), "falta {s}");
        }
        assert!(cfg.contains("seed_zenith=1"));
        assert!(!cfg.contains("seed_skyblock"));
        let t = TerrariaSettings { special_seeds: vec!["skyblock".into()], ..Default::default() };
        let cfg = serverconfig(&t, 7777, w);
        assert_eq!(cfg.matches("seed_").count(), 1);
        assert!(cfg.contains("seed_skyblock=1"));
    }

    #[test]
    fn permisos_de_tshock_al_quedar_listo() {
        let viaje = TerrariaSettings {
            difficulty: 3,
            tshock_journey: [("guest".to_string(), vec!["godmode".to_string()])].into(),
            ..Default::default()
        };
        let cmds = TERRARIA.on_ready_commands(&instancia(viaje.clone()));
        assert_eq!(cmds, viaje.tshock_journey_commands());
        assert_eq!(cmds.len(), 2);
        // Fuera de Viaje no se manda nada.
        let normal = TerrariaSettings { difficulty: 0, ..viaje };
        assert!(TERRARIA.on_ready_commands(&instancia(normal)).is_empty());
    }

    #[test]
    fn para_compartir_por_internet_pide_contrasena() {
        let w = Path::new("w");
        let sin = instancia(TerrariaSettings::default());
        let p = TERRARIA.internet_profile(&sin, w).unwrap();
        assert_eq!((p.tunnel_type, p.port, p.protected, p.lock), ("terraria", sin.settings.port, false, "password"));
        let vacia = instancia(TerrariaSettings { password: Some(String::new()), ..Default::default() });
        assert!(!TERRARIA.internet_profile(&vacia, w).unwrap().protected, "una contraseña vacía no protege");
        let con = instancia(TerrariaSettings { password: Some("clave".into()), ..Default::default() });
        assert!(TERRARIA.internet_profile(&con, w).unwrap().protected);
    }
    /// La misma instancia, pero con el server oficial.
    fn oficial(t: TerrariaSettings) -> Instance {
        Instance { loader: InstanceEngine::TerrariaOfficial, version: OFFICIAL_VERSION.into(), ..instancia(t) }
    }

    #[test]
    fn el_motor_decide_la_variante() {
        assert_eq!(Variant::of(&InstanceEngine::TShock), Some(Variant::TShock));
        assert_eq!(Variant::of(&InstanceEngine::TerrariaOfficial), Some(Variant::Official));
        assert_eq!(Variant::of(&InstanceEngine::Paper), None);
        assert_eq!(Variant::Official.terraria_version(), OFFICIAL_VERSION);
        assert_eq!(Variant::TShock.terraria_version(), TERRARIA_VERSION);
    }

    #[test]
    fn oficial_arranca_con_su_exe_sin_dotnet_y_con_la_contrasena_en_el_config() {
        // Sin TShock ni .NET: el oficial no los necesita.
        let inst = appdata("oficial", false, false);
        let exe = inst.join("server").join(OFFICIAL_EXE);
        fs::write(&exe, b"exe falso").unwrap();
        let cfg = oficial(TerrariaSettings { password: Some("s3creta".into()), ..Default::default() });
        let cmd = TERRARIA.build_command(&cfg, &inst).unwrap();
        assert_eq!(Path::new(cmd.get_program()), exe.as_path());
        let args: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let config = inst.join("server").join("serverconfig.txt");
        assert_eq!(args, ["-config".to_string(), config.to_string_lossy().into_owned(), "-noupnp".to_string()]);
        assert_eq!(cmd.get_current_dir(), Some(inst.join("server").as_path()));
        assert_eq!(env(&cmd, "DOTNET_ROOT"), None, "el oficial usa el .NET Framework de Windows");
        // El exe no se toca (TShock sí: pila grande).
        assert_eq!(fs::read(&exe).unwrap(), b"exe falso");
        // La contraseña va en el serverconfig (el oficial la lee de ahí), una vez.
        let texto = fs::read_to_string(&config).unwrap();
        assert_eq!(texto.matches("password=s3creta\r\n").count(), 1, "{texto}");
        assert!(texto.contains(&format!("port={}\r\n", cfg.settings.port)));
        assert!(!inst.join("server").join("tshock").exists(), "no crea cosas de TShock");
        // Sin contraseña, no hay línea `password=`.
        TERRARIA.build_command(&oficial(TerrariaSettings::default()), &inst).unwrap();
        assert!(!fs::read_to_string(&config).unwrap().contains("password="));
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn oficial_sin_instalar_no_arranca_ni_usa_el_exe_de_tshock() {
        // Una carpeta con TShock y .NET pero sin TerrariaServer.exe.
        let inst = appdata("oficial-sin-exe", true, true);
        let e = TERRARIA.build_command(&oficial(TerrariaSettings::default()), &inst).unwrap_err();
        assert!(e.contains(OFFICIAL_EXE), "{e}");
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn oficial_con_ajustes_invalidos_no_arranca() {
        let inst = appdata("oficial-invalido", false, false);
        fs::write(inst.join("server").join(OFFICIAL_EXE), b"x").unwrap();
        let malo = oficial(TerrariaSettings { password: Some("x\nworld=C:\\otro.wld".into()), ..Default::default() });
        assert!(TERRARIA.build_command(&malo, &inst).is_err());
        assert!(!inst.join("server").join("serverconfig.txt").exists(), "no escribe nada");
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    /// §7.2: un mundo guardado por una versión más nueva deja al server
    /// esperando en el menú de mundos. El panel no lo arranca y lo explica.
    #[test]
    fn un_mundo_mas_nuevo_que_el_server_no_arranca() {
        let inst = appdata("mundo-nuevo", true, true);
        fs::write(inst.join("server").join(OFFICIAL_EXE), b"x").unwrap();
        let t = TerrariaSettings::default();
        let wld = inst.join("server").join("worlds").join(format!("{}.wld", t.world_name));
        fs::create_dir_all(wld.parent().unwrap()).unwrap();
        let guardar = |release: u32| {
            let mut b = release.to_le_bytes().to_vec();
            b.extend_from_slice(b"relogic resto");
            fs::write(&wld, b).unwrap();
        };
        let vieja = Instance { version: "1.4.5.8".into(), ..oficial(t.clone()) };
        guardar(329); // guardado por 1.4.6.1
        let e = TERRARIA.build_command(&vieja, &inst).unwrap_err();
        assert!(e.contains("1.4.6.1") && e.contains("1.4.5.8"), "{e}");
        let e = TERRARIA.build_command(&instancia(t.clone()), &inst).unwrap_err();
        assert!(e.contains("1.4.6.1"), "TShock es 1.4.5.8: tampoco lo abre. {e}");
        assert!(TERRARIA.build_command(&oficial(t.clone()), &inst).is_ok(), "1.4.6.1 sí lo abre");
        guardar(326); // guardado por 1.4.5.8: lo abren todos
        assert!(TERRARIA.build_command(&vieja, &inst).is_ok());
        assert!(TERRARIA.build_command(&oficial(t.clone()), &inst).is_ok());
        // Una versión que no está en la lista no arranca.
        let rara = Instance { version: "1.4.0.0".into(), ..oficial(t) };
        assert!(TERRARIA.build_command(&rara, &inst).unwrap_err().contains("Unsupported"));
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn tshock_abre_los_mundos_de_su_version() {
        let r = install::official_release(TERRARIA_VERSION).expect("la versión de TShock está en la lista");
        assert_eq!(r.world_release, TSHOCK_WORLD_RELEASE);
    }

    #[test]
    fn consola_del_oficial() {
        let p = TERRARIA.console(&oficial(TerrariaSettings::default()));
        assert!(p.is_ready_line("server started"));
        assert!(!p.is_ready_line("type 'help' for a list of commands."));
        assert_eq!(p.stop_command, "exit");
        assert_eq!(p.stdin_encoding, StdinEncoding::Utf16Le);
        assert!(p.owns_process("TerrariaServer.exe"));
        assert!(!p.owns_process("TShock.Server.exe"));
        assert!(!TERRARIA.console(&instancia(TerrariaSettings::default())).owns_process("TerrariaServer.exe"));
    }

    #[test]
    fn el_oficial_no_usa_lo_de_tshock() {
        let viaje = TerrariaSettings {
            difficulty: 3,
            tshock_journey: [("guest".to_string(), vec!["godmode".to_string()])].into(),
            ..Default::default()
        };
        assert!(!TERRARIA.on_ready_commands(&instancia(viaje.clone())).is_empty());
        assert!(TERRARIA.on_ready_commands(&oficial(viaje)).is_empty(), "sin grupos de TShock");
        let log = "INFO: Broadcast: Ana has joined.";
        assert_eq!(TERRARIA.player_count(&oficial(TerrariaSettings::default()), log), None);
        // La contraseña se tapa igual para la IA, y protege igual por internet.
        let con = oficial(TerrariaSettings { password: Some("s3creta".into()), ..Default::default() });
        assert_eq!(TERRARIA.redact_for_agent(&con, "Password: s3creta"), "Password: [REDACTED]");
        assert!(TERRARIA.internet_profile(&con, Path::new("w")).unwrap().protected);
        assert_eq!(
            TERRARIA.redact_for_agent(&con, "127.0.0.1:5253 is connecting..."),
            "[IP] is connecting..."
        );
    }

    /// La misma instancia, con tModLoader.
    fn tml(t: TerrariaSettings) -> Instance {
        Instance { loader: InstanceEngine::TModLoader, version: TML_TERRARIA_VERSION.into(), ..instancia(t) }
    }

    /// `appdata` + `tModLoader.dll` y su .NET 8 "instalados" (vacíos).
    fn appdata_tml(nombre: &str) -> PathBuf {
        let inst = appdata(nombre, false, false);
        fs::write(inst.join("server").join(TML_DLL), b"dll falsa").unwrap();
        let dn = inst.parent().unwrap().parent().unwrap().join("runtimes").join("dotnet").join(TML_DOTNET_VERSION);
        fs::create_dir_all(dn.join("host").join("fxr")).unwrap();
        fs::write(dn.join("dotnet.exe"), b"x").unwrap();
        inst
    }

    #[test]
    fn tmodloader_arranca_con_su_dotnet_8_y_sin_documentos() {
        let inst = appdata_tml("tml");
        let server = inst.join("server");
        let cfg = tml(TerrariaSettings { password: Some("s3creta".into()), ..Default::default() });
        let cmd = TERRARIA.build_command(&cfg, &inst).unwrap();
        let dotnet = inst.parent().unwrap().parent().unwrap().join("runtimes").join("dotnet").join(TML_DOTNET_VERSION);
        assert_eq!(Path::new(cmd.get_program()), dotnet.join("dotnet.exe").as_path());
        assert_eq!(cmd.get_current_dir(), Some(server.as_path()));
        let args: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let save = server.join(TML_SAVE_DIR).to_string_lossy().into_owned();
        let config = server.join("serverconfig.txt").to_string_lossy().into_owned();
        assert_eq!(
            args,
            [TML_DLL, "-server", "-nosteam", "-config", &config, "-tmlsavedirectory", &save, "-savedirectory", &save, "-noupnp"]
        );
        assert!(!args.iter().any(|a| a.contains("s3creta")), "la contraseña nunca por línea de comandos");
        assert_eq!(env(&cmd, "DOTNET_ROOT").as_deref(), Some(dotnet.to_string_lossy().as_ref()));
        assert_eq!(
            env(&cmd, "DOTNET_ROLL_FORWARD").as_deref(),
            Some("LatestPatch"),
            "8.0.x sí (Disable exige 8.0.0 exacto); .NET 10 no"
        );
        let path = env(&cmd, "PATH").unwrap();
        let native = server.join("Libraries").join("Native").join("Windows");
        assert_eq!(std::env::split_paths(&path).next().as_deref(), Some(native.as_path()), "sus DLL nativas primero");
        let texto = fs::read_to_string(&config).unwrap();
        assert_eq!(texto.matches("password=s3creta\r\n").count(), 1, "{texto}");
        assert!(server.join(TML_SAVE_DIR).is_dir());
        assert!(!server.join("tshock").exists(), "no crea cosas de TShock");
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn tmodloader_sin_instalar_o_sin_dotnet_8_no_arranca() {
        // Con TShock y .NET 10, pero sin tModLoader.
        let inst = appdata("tml-sin-dll", true, true);
        let e = TERRARIA.build_command(&tml(TerrariaSettings::default()), &inst).unwrap_err();
        assert!(e.contains(TML_DLL), "{e}");
        // Con tModLoader pero solo el .NET 10 de TShock: no sirve.
        fs::write(inst.join("server").join(TML_DLL), b"x").unwrap();
        let e = TERRARIA.build_command(&tml(TerrariaSettings::default()), &inst).unwrap_err();
        assert!(e.contains(TML_DOTNET_VERSION), "{e}");
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn tmodloader_no_abre_mundos_de_terraria_nuevo() {
        let inst = appdata_tml("tml-mundo");
        let t = TerrariaSettings::default();
        let wld = inst.join("server").join("worlds").join(format!("{}.wld", t.world_name));
        fs::create_dir_all(wld.parent().unwrap()).unwrap();
        let mut b = 326u32.to_le_bytes().to_vec(); // 1.4.5.8
        b.extend_from_slice(b"relogic");
        fs::write(&wld, &b).unwrap();
        let e = TERRARIA.build_command(&tml(t.clone()), &inst).unwrap_err();
        assert!(e.contains("1.4.5.8"), "{e}");
        b[..4].copy_from_slice(&TML_WORLD_RELEASE.to_le_bytes());
        fs::write(&wld, &b).unwrap();
        assert!(TERRARIA.build_command(&tml(t), &inst).is_ok(), "un mundo de 1.4.4.9 sí");
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn consola_y_reglas_de_tmodloader() {
        assert_eq!(Variant::of(&InstanceEngine::TModLoader), Some(Variant::TModLoader));
        assert_eq!(Variant::TModLoader.terraria_version(), TML_TERRARIA_VERSION);
        let inst = tml(TerrariaSettings::default());
        let p = TERRARIA.console(&inst);
        assert!(p.is_ready_line("server started"));
        assert_eq!(p.stop_command, "exit");
        assert_eq!(p.stdin_encoding, StdinEncoding::Utf16Le, "probado: exit en UTF-16LE (§7.3)");
        assert!(p.owns_process("dotnet.exe"));
        // Las líneas exactas de la prueba con .NET 10 (§7.3).
        assert!(p.is_fatal_line(&"tModLoader v2026.10.3.1 Fatal Error".to_lowercase()));
        assert!(p.is_fatal_line(&"An unexpected error occurred during tML startup".to_lowercase()));
        assert!(!p.is_fatal_line(&"<Ana> tModLoader v1 Fatal Error".to_lowercase()), "el chat no lo dispara");
        assert!(!p.is_fatal_line("server started"));
        // Los otros dos no tienen marcas fatales ni son `dotnet`.
        for otro in [instancia(TerrariaSettings::default()), oficial(TerrariaSettings::default())] {
            let c = TERRARIA.console(&otro);
            assert!(c.fatal_markers.is_empty());
            assert!(!c.owns_process("dotnet.exe"));
        }
        // Comandos de la IA: cerrados hasta revisarlos (§6).
        assert_eq!(TERRARIA.command_policy(&inst), &CommandPolicy::CLOSED);
        assert_eq!(TERRARIA.command_policy(&oficial(TerrariaSettings::default())), &commands::COMMAND_POLICY);
        // Nada de lo de TShock; la contraseña protege igual por internet.
        let viaje = TerrariaSettings {
            difficulty: 3,
            tshock_journey: [("guest".to_string(), vec!["godmode".to_string()])].into(),
            ..Default::default()
        };
        assert!(TERRARIA.on_ready_commands(&tml(viaje)).is_empty());
        let con = tml(TerrariaSettings { password: Some("clave".into()), ..Default::default() });
        assert!(TERRARIA.internet_profile(&con, Path::new("w")).unwrap().protected);
    }

    #[test]
    fn el_log_de_tmodloader_gana() {
        let inst = appdata("tml-log", false, false);
        assert_eq!(TERRARIA.latest_log(&inst), None);
        let log = inst.join("server").join("tModLoader-Logs").join("server.log");
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        fs::write(&log, "x").unwrap();
        assert_eq!(TERRARIA.latest_log(&inst), Some(log));
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }
}
