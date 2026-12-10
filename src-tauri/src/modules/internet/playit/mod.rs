//! Proveedor **playit.gg** (`docs/TUNELES.md` §7-§9).
//!
//! - El agente es `playitd` v2.0.2 (el oficial): en Windows
//!   `playitd-windows-x86_64-signed.exe`, en Linux x86_64 `playit-linux-amd64`
//!   (es `playitd` compilado estático, TUNELES §11). Se baja con **URL,
//!   tamaño y SHA-256 fijos** y se **reverifica antes de cada arranque**.
//!   Corre como proceso auxiliar del runtime: sin ventana y, si el panel se
//!   cae, el sistema lo mata (`runtime::helpers`). En otros sistemas no hay
//!   agente y el módulo no se ofrece.
//! - **Vincular** la cuenta lo hace el panel solo, sin `playit.exe`: genera
//!   un código, el usuario lo aprueba en `playit.gg/claim/<código>` y el
//!   panel cambia el código por la clave (`/claim/setup` + `/claim/exchange`,
//!   agente `self-managed`, §8.7).
//! - **La clave** vive solo en `playit.toml` (un secreto, un archivo). Nunca
//!   se imprime, nunca va en la línea de comandos (el agente la lee de ese
//!   archivo con `--secret-path`) y nunca sale en un error.

pub mod api;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::download::{self, Expected};
use crate::runtime::{HelperProcesses, HelperSpec};

use api::{Api, ApiError, ClaimSetup};

/// Nombre del proceso auxiliar en el runtime.
pub const HELPER_NAME: &str = "internet.playit";

pub const AGENT_VERSION: &str = "2.0.2";

/// Un archivo del agente publicado por playit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentFile {
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// Windows x86_64. Releídos en la API de GitHub el 2026-11-22 y medidos en la
/// copia bajada el 2026-11-24 (TUNELES §6.3, §7.4b).
const AGENT_WINDOWS_X64: AgentFile = AgentFile {
    url: "https://github.com/playit-cloud/playit-agent/releases/download/v2.0.2/playitd-windows-x86_64-signed.exe",
    size: 7_848_544,
    sha256: "6e62da9f56a3bcf72e0c62c29e94609c847cc9b110c460f68b20035525985238",
};

/// Linux x86_64 (`playitd` estático, musl). `digest` de la API de GitHub y
/// medidos en la copia bajada el 2026-12-07 (TUNELES §11).
const AGENT_LINUX_X64: AgentFile = AgentFile {
    url: "https://github.com/playit-cloud/playit-agent/releases/download/v2.0.2/playit-linux-amd64",
    size: 8_927_824,
    sha256: "9d27a8dbb4d2d8a7107fcabfa33028c789a30a64c97a36447fe4afb94e08dde9",
};

/// El agente para un sistema y arquitectura (`std::env::consts`), si hay.
pub fn agent_for(os: &str, arch: &str) -> Option<AgentFile> {
    match (os, arch) {
        ("windows", "x86_64") => Some(AGENT_WINDOWS_X64),
        ("linux", "x86_64") => Some(AGENT_LINUX_X64),
        _ => None,
    }
}

/// El agente para este sistema, si playit publica uno que sepamos usar.
pub fn agent_file() -> Option<AgentFile> {
    agent_for(std::env::consts::OS, std::env::consts::ARCH)
}

/// Si el túnel de playit se puede usar en este sistema.
pub fn is_supported() -> bool {
    agent_file().is_some()
}

const NO_AGENT: &str = "playit has no agent for this system (only Windows and Linux x86_64)";

/// Cada cuánto se pregunta a playit si ya se aprobó el vínculo.
pub const CLAIM_POLL: Duration = Duration::from_secs(2);
/// Cuánto se espera, como mucho, a que el usuario apruebe en el navegador.
pub const CLAIM_TIMEOUT: Duration = Duration::from_secs(10 * 60);

pub fn agent_expected() -> Result<Expected, String> {
    let a = agent_file().ok_or(NO_AGENT)?;
    Ok(Expected { url: a.url.to_string(), size: a.size, size_tolerance: 0, sha256: a.sha256.to_string() })
}

/// Dónde guarda sus cosas este proveedor: `<AppData>/modules/internet/playit/`.
#[derive(Debug, Clone)]
pub struct PlayitPaths {
    pub dir: PathBuf,
}

impl PlayitPaths {
    pub fn new(app_data: &Path) -> Self {
        Self { dir: app_data.join("modules").join("internet").join("playit") }
    }
    pub fn agent_exe(&self) -> PathBuf {
        self.dir.join(format!("playitd-{AGENT_VERSION}{}", std::env::consts::EXE_SUFFIX))
    }
    pub fn secret(&self) -> PathBuf {
        self.dir.join("playit.toml")
    }
    pub fn log(&self) -> PathBuf {
        self.dir.join("playitd.log")
    }
}

// ────────────────────────────────────────────────────────────────────
// La clave del agente
// ────────────────────────────────────────────────────────────────────

/// Una clave aceptable: solo letras y números ASCII, de 32 a 256. Las de
/// playit son 64 hexadecimales; se admite algo más por si cambian, pero
/// **nada** que pueda romper el archivo TOML (comillas, saltos de línea…).
pub fn is_valid_secret(key: &str) -> bool {
    (32..=256).contains(&key.len()) && key.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Guarda la clave (escribe un temporal y lo renombra). Rechaza una clave
/// rara sin escribir nada.
pub fn write_secret(path: &Path, key: &str) -> Result<(), String> {
    if !is_valid_secret(key) {
        return Err("playit returned a key with an unexpected format: not saved".into());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension(format!("tmp-{}", download::unique_suffix()));
    fs::write(&tmp, format!("secret_key = \"{key}\"\n")).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

/// La clave guardada, si hay y es válida.
pub fn read_secret(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let table: toml::Table = toml::from_str(&text).ok()?;
    let key = table.get("secret_key")?.as_str()?;
    is_valid_secret(key).then(|| key.to_string())
}

/// Desvincular en esta PC: borra la clave. (El agente sigue en la cuenta de
/// playit hasta que el usuario lo borre en la web; la pantalla lo recuerda.)
pub fn remove_secret(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

// ────────────────────────────────────────────────────────────────────
// Vincular la cuenta
// ────────────────────────────────────────────────────────────────────

/// Código de vínculo: 5 bytes al azar en hex, como `playit claim generate`.
pub fn new_claim_code() -> String {
    uuid::Uuid::new_v4().as_bytes()[..5].iter().map(|b| format!("{b:02x}")).collect()
}

/// La página donde el usuario aprueba el vínculo.
pub fn claim_url(code: &str) -> Result<String, String> {
    if code.len() == 10 && code.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(format!("https://playit.gg/claim/{code}"))
    } else {
        Err("Invalid claim code".into())
    }
}

/// Texto con el que el panel se presenta en la página del vínculo.
pub fn claim_version_text() -> String {
    format!("AnvilCraft {}", env!("CARGO_PKG_VERSION"))
}

/// Espera a que el usuario apruebe el código en el navegador, cambia el
/// código por la clave y la guarda en `secret`. Llama a `on_status` cada vez
/// que cambia el estado (para la pantalla). Errores de red: se reintenta
/// hasta `timeout`.
pub async fn link_account(
    api: &Api,
    code: &str,
    secret: &Path,
    poll: Duration,
    timeout: Duration,
    on_status: &mut (dyn FnMut(&ClaimSetup) + Send),
) -> Result<(), String> {
    claim_url(code)?;
    let deadline = Instant::now() + timeout;
    let version = claim_version_text();
    let mut last: Option<ClaimSetup> = None;
    loop {
        match api.claim_setup(code, &version).await {
            Ok(ClaimSetup::Accepted) => {
                on_status(&ClaimSetup::Accepted);
                break;
            }
            Ok(ClaimSetup::Rejected) => {
                on_status(&ClaimSetup::Rejected);
                return Err("The link was rejected in the browser".into());
            }
            Ok(s) => {
                if last.as_ref() != Some(&s) {
                    on_status(&s);
                    last = Some(s);
                }
            }
            // Código inválido o vencido: no tiene sentido seguir.
            Err(ApiError::Fail(m)) => return Err(format!("playit: {m}")),
            Err(ApiError::Api { kind, message }) if kind != "internal" => {
                return Err(format!("playit ({kind}): {message}"))
            }
            Err(_) => {} // red o 429: reintentar
        }
        if Instant::now() >= deadline {
            return Err("Timed out waiting for the approval in the browser".into());
        }
        tokio::time::sleep(poll).await;
    }
    loop {
        match api.claim_exchange(code).await {
            Ok(key) => return write_secret(secret, &key),
            // Aprobado pero playit todavía no lo tiene listo.
            Err(ApiError::Fail(m)) if m == "NotAccepted" || m == "NotSetup" => {}
            Err(ApiError::Fail(m)) => return Err(format!("playit: {m}")),
            Err(ApiError::Api { kind, message }) if kind != "internal" => {
                return Err(format!("playit ({kind}): {message}"))
            }
            Err(_) => {}
        }
        if Instant::now() >= deadline {
            return Err("Timed out waiting for playit to finish the link".into());
        }
        tokio::time::sleep(poll).await;
    }
}

// ────────────────────────────────────────────────────────────────────
// El agente
// ────────────────────────────────────────────────────────────────────

/// Deja `playitd` verificado en su lugar: si ya está y coincide, no baja
/// nada; si no, lo baja de la URL fija y solo lo usa si tamaño y SHA-256
/// coinciden.
pub async fn ensure_agent(
    http: &reqwest::Client,
    paths: &PlayitPaths,
    progress: &mut (dyn FnMut(u64, u64) + Send),
) -> Result<PathBuf, String> {
    let exe = paths.agent_exe();
    let e = agent_expected()?;
    if !download::is_verified(&exe, &e) {
        let _ = fs::remove_file(&exe);
        download::download_verified(http, &e, &exe, progress).await?;
    }
    make_executable(&exe)?;
    Ok(exe)
}

/// En Linux/macOS un archivo bajado no se puede ejecutar hasta darle permiso.
/// 0755: lo ejecuta cualquiera, lo cambia solo el dueño.
fn make_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(path).map_err(|e| e.to_string())?.permissions().mode();
        if mode & 0o7777 != 0o755 {
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
    }
    let _ = path;
    Ok(())
}

/// El canal local de este agente: uno por panel, así dos paneles abiertos
/// no hablan con el agente del otro. Windows: un named pipe.
pub fn pipe_name() -> String {
    format!(r"\\.\pipe\anvilcraft-playit-{}", std::process::id())
}

/// Largo máximo de la ruta de un socket Unix (`sun_path` son 108 bytes con
/// el 0 final; se deja margen).
pub const MAX_SOCKET_PATH: usize = 100;

/// Linux: un socket en un **archivo**, nunca uno abstracto (`@nombre`):
/// playitd solo controla quién se conecta si el socket es un archivo
/// (TUNELES §11.2). Primero `$XDG_RUNTIME_DIR` (`/run/user/<uid>`, carpeta
/// privada del usuario), si no la carpeta del módulo, si no la temporal.
pub fn unix_socket_path(runtime_dir: Option<&str>, module_dir: &Path, temp_dir: &Path, pid: u32) -> String {
    let name = format!("anvilcraft-playit-{pid}.sock");
    let mut options: Vec<PathBuf> = Vec::new();
    if let Some(r) = runtime_dir.filter(|r| r.starts_with('/')) {
        options.push(Path::new(r).join(&name));
    }
    options.push(module_dir.join(&name));
    options.push(temp_dir.join(&name));
    options
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .find(|p| p.len() <= MAX_SOCKET_PATH && !p.starts_with('@'))
        .unwrap_or_else(|| format!("/tmp/{name}"))
}

/// El canal local para este sistema.
pub fn socket_path(paths: &PlayitPaths) -> String {
    if cfg!(windows) {
        return pipe_name();
    }
    let runtime = std::env::var("XDG_RUNTIME_DIR").ok().filter(|r| Path::new(r).is_dir());
    unix_socket_path(runtime.as_deref(), &paths.dir, &std::env::temp_dir(), std::process::id())
}

/// Cómo se arranca `playitd`. La clave va por **archivo** (`--secret-path`),
/// nunca en los argumentos.
pub fn agent_spec(paths: &PlayitPaths, pipe: &str) -> HelperSpec {
    HelperSpec::new(paths.agent_exe(), &paths.dir)
        .arg("--secret-path")
        .arg(paths.secret())
        .arg("--socket-path")
        .arg(pipe)
        .arg("--log-path")
        .arg(paths.log())
}

/// Arranca el agente. No arranca si no hay clave o si el `.exe` no es el
/// verificado (se revisa **cada vez**: si alguien lo cambió, no corre).
pub fn start_agent(helpers: &HelperProcesses, paths: &PlayitPaths) -> Result<u32, String> {
    if read_secret(&paths.secret()).is_none() {
        return Err("playit is not linked on this PC".into());
    }
    if !download::is_verified(&paths.agent_exe(), &agent_expected()?) {
        return Err("The playit agent is missing or does not match its SHA-256: not started".into());
    }
    if let Some(pid) = helpers.pid(HELPER_NAME) {
        return Ok(pid);
    }
    make_executable(&paths.agent_exe())?;
    helpers.start(HELPER_NAME, &agent_spec(paths, &socket_path(paths)))
}

pub fn stop_agent(helpers: &HelperProcesses) {
    helpers.stop(HELPER_NAME);
}

#[cfg(test)]
mod tests;
