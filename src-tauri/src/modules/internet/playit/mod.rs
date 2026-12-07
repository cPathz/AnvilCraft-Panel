//! Proveedor **playit.gg** (`docs/TUNELES.md` §7-§9).
//!
//! - El agente es `playitd.exe` v2.0.2 (el oficial, firmado), bajado con
//!   **URL, tamaño y SHA-256 fijos** y **reverificado antes de cada
//!   arranque**. Corre como proceso auxiliar del runtime: sin ventana y, si el
//!   panel se cae, Windows lo mata (`runtime::helpers`).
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
const AGENT_URL: &str =
    "https://github.com/playit-cloud/playit-agent/releases/download/v2.0.2/playitd-windows-x86_64-signed.exe";
/// Releídos en la API de GitHub el 2026-11-22 y medidos en la copia bajada
/// el 2026-11-24 (TUNELES §6.3, §7.4b).
const AGENT_SIZE: u64 = 7_848_544;
const AGENT_SHA256: &str = "6e62da9f56a3bcf72e0c62c29e94609c847cc9b110c460f68b20035525985238";

/// Cada cuánto se pregunta a playit si ya se aprobó el vínculo.
pub const CLAIM_POLL: Duration = Duration::from_secs(2);
/// Cuánto se espera, como mucho, a que el usuario apruebe en el navegador.
pub const CLAIM_TIMEOUT: Duration = Duration::from_secs(10 * 60);

pub fn agent_expected() -> Expected {
    Expected {
        url: AGENT_URL.to_string(),
        size: AGENT_SIZE,
        size_tolerance: 0,
        sha256: AGENT_SHA256.to_string(),
    }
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
        self.dir.join(format!("playitd-{AGENT_VERSION}.exe"))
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
    let e = agent_expected();
    if !download::is_verified(&exe, &e) {
        let _ = fs::remove_file(&exe);
        download::download_verified(http, &e, &exe, progress).await?;
    }
    Ok(exe)
}

/// El canal local de este agente: uno por panel, así dos paneles abiertos
/// no hablan con el agente del otro.
pub fn pipe_name() -> String {
    format!(r"\\.\pipe\anvilfork-playit-{}", std::process::id())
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
    if !download::is_verified(&paths.agent_exe(), &agent_expected()) {
        return Err("The playit agent is missing or does not match its SHA-256: not started".into());
    }
    if let Some(pid) = helpers.pid(HELPER_NAME) {
        return Ok(pid);
    }
    helpers.start(HELPER_NAME, &agent_spec(paths, &pipe_name()))
}

pub fn stop_agent(helpers: &HelperProcesses) {
    helpers.stop(HELPER_NAME);
}

#[cfg(test)]
mod tests;
