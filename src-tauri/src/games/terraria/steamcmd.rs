//! SteamCMD: la herramienta oficial de Valve con la que el panel baja mods de
//! Workshop **sin cuenta** (`+login anonymous`, probado en §7.4 de
//! `docs/TERRARIA_TIPOS.md`). Decisión D-T9: el panel la baja la primera vez.
//!
//! Defensas:
//! - El zip se baja verificado (tamaño y SHA-256 fijos: el de Valve no
//!   cambia desde 2013).
//! - SteamCMD se actualiza solo y reemplaza su `steamcmd.exe`: por eso,
//!   **antes de cada uso** se comprueba que el `.exe` tenga una firma
//!   Authenticode válida **de Valve**. Si no, no se ejecuta.
//! - Vive en `<AppData>/runtimes/steamcmd/` y baja a
//!   `<AppData>/workshop/`, nunca al Steam del usuario.
//! - Una sola descarga a la vez, sin ventana, con tiempo máximo.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::download::{self, Expected, Limits};

use super::workshop::TML_APP_ID;

pub const ZIP_URL: &str = "https://steamcdn-a.akamaihd.net/client/installer/steamcmd.zip";
pub const ZIP_SIZE: u64 = 774_825;
pub const ZIP_SHA256: &str = "7669b170dee42db8ee2273775ed7dfb2d173bdba1b849f70d2c7b379290bce13";
/// Lo que baja SteamCMD al actualizarse la primera vez (para avisar).
pub const FIRST_RUN_MB: u64 = 45;
/// Tiempo máximo de una descarga (la primera incluye la actualización).
const RUN_TIMEOUT: Duration = Duration::from_secs(15 * 60);
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static LOCK: once_cell::sync::Lazy<tokio::sync::Mutex<()>> = once_cell::sync::Lazy::new(|| tokio::sync::Mutex::new(()));

pub fn dir(app_data: &Path) -> PathBuf {
    app_data.join("runtimes").join("steamcmd")
}

pub fn exe(app_data: &Path) -> PathBuf {
    dir(app_data).join("steamcmd.exe")
}

/// Donde SteamCMD deja lo que baja (`+force_install_dir`).
pub fn work_dir(app_data: &Path) -> PathBuf {
    app_data.join("workshop")
}

/// La carpeta de un mod bajado: `<work>/steamapps/workshop/content/1281930/<id>`.
pub fn item_dir(app_data: &Path, id: u64) -> PathBuf {
    work_dir(app_data)
        .join("steamapps")
        .join("workshop")
        .join("content")
        .join(TML_APP_ID.to_string())
        .join(id.to_string())
}

pub fn is_installed(app_data: &Path) -> bool {
    exe(app_data).is_file()
}

/// Baja e instala SteamCMD si falta.
pub async fn ensure(app_data: &Path) -> Result<PathBuf, String> {
    let exe = exe(app_data);
    if exe.is_file() {
        return Ok(exe);
    }
    let e = Expected { url: ZIP_URL.into(), size: ZIP_SIZE, size_tolerance: 0, sha256: ZIP_SHA256.into() };
    let zip = app_data.join("downloads").join("steamcmd.zip");
    if !download::is_verified(&zip, &e) {
        let client = reqwest::Client::new();
        download::download_verified(&client, &e, &zip, &mut |_, _| {}).await?;
    }
    let limits = Limits { max_entries: 10, max_unpacked: 10 * 1024 * 1024 };
    download::install_dir_atomically(&zip, &app_data.join("runtimes"), &dir(app_data), limits, |d| {
        d.join("steamcmd.exe").is_file()
    })?;
    check_valve_signature(&exe).await?;
    Ok(exe)
}

/// Los firmantes de Valve conocidos, como (CN, O). El zip trae un `.exe`
/// firmado por `Valve`; al actualizarse, SteamCMD pone uno firmado por
/// `Valve Corp.` (DigiCert; prueba real de Luis, 2026-12-05).
const VALVE_SIGNERS: [(&str, &str); 2] = [("CN=Valve", "O=Valve"), ("CN=Valve Corp.", "O=Valve Corp.")];

/// ¿La salida de `Get-AuthenticodeSignature` (`Estado|Sujeto`) dice "firma
/// válida de Valve"? El CN tiene que ir primero y ser exacto, y el O tiene
/// que ser el de ese mismo firmante.
pub fn is_valve_signature(output: &str) -> bool {
    let line = output.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let Some((status, subject)) = line.split_once('|') else {
        return false;
    };
    let parts: Vec<&str> = subject.split(',').map(str::trim).collect();
    status == "Valid" && VALVE_SIGNERS.iter().any(|(cn, o)| parts.first() == Some(cn) && parts.contains(o))
}

/// Comprueba con Windows (Authenticode) que `exe` esté firmado por Valve.
/// La ruta va por variable de entorno, no dentro del comando. Falla
/// cerrado: si la respuesta no dice "Valve", no se usa.
pub async fn check_valve_signature(exe: &Path) -> Result<(), String> {
    let out = signature_output(exe).await?;
    if is_valve_signature(&out) {
        Ok(())
    } else {
        Err(format!("SteamCMD is not signed by Valve ({}): it will not be used", signature_status(&out)))
    }
}

/// El PowerShell de Windows (5.1) por ruta fija, no por el PATH.
fn windows_powershell() -> PathBuf {
    let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    windir.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")
}

/// Corre `Get-AuthenticodeSignature` y devuelve `Estado|Sujeto`.
///
/// Sin `PSModulePath`: si el panel se abrió desde PowerShell 7, hereda su
/// lista de módulos y el PowerShell de Windows intenta cargar el módulo de
/// firmas de la 7, que no le sirve ("CouldNotAutoloadMatchingModule";
/// prueba real de Luis, 2026-12-05). Sin la variable, usa la suya.
async fn signature_output(exe: &Path) -> Result<String, String> {
    let mut cmd = tokio::process::Command::new(windows_powershell());
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "$s = Get-AuthenticodeSignature -LiteralPath $env:ANVILCRAFT_SIGNED_FILE; \"$($s.Status)|$($s.SignerCertificate.Subject)\"",
    ])
    .env_remove("PSModulePath")
    .env("ANVILCRAFT_SIGNED_FILE", exe)
    .stdin(std::process::Stdio::null())
    .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = tokio::time::timeout(Duration::from_secs(60), cmd.output())
        .await
        .map_err(|_| "Could not check the SteamCMD signature (timeout)")?
        .map_err(|e| format!("Could not check the SteamCMD signature: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// El estado que dio Windows, corto y solo letras, para el aviso.
fn signature_status(output: &str) -> String {
    let line = output.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let status: String = line.split('|').next().unwrap_or("").chars().filter(char::is_ascii_alphanumeric).take(30).collect();
    if status.is_empty() { "no answer".into() } else { status }
}

/// ¿La salida de SteamCMD dice que bajó el mod `id`?
pub fn downloaded_ok(output: &str, id: u64) -> bool {
    let ok = format!("Success. Downloaded item {id} ");
    output.lines().any(|l| l.trim_start().starts_with(&ok))
}

/// Baja (o actualiza) el mod `id` con SteamCMD, sin cuenta. Devuelve su
/// carpeta. Comprueba la firma de Valve antes de ejecutar.
pub async fn download_item(app_data: &Path, id: u64) -> Result<PathBuf, String> {
    let _guard = LOCK.lock().await;
    let exe = ensure(app_data).await?;
    check_valve_signature(&exe).await?;
    let work = work_dir(app_data);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let mut cmd = tokio::process::Command::new(&exe);
    cmd.arg("+force_install_dir")
        .arg(&work)
        .args(["+login", "anonymous", "+workshop_download_item", &TML_APP_ID.to_string(), &id.to_string(), "+quit"])
        .current_dir(dir(app_data))
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = tokio::time::timeout(RUN_TIMEOUT, cmd.output())
        .await
        .map_err(|_| "SteamCMD took too long: download cancelled")?
        .map_err(|e| format!("Could not run SteamCMD: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !downloaded_ok(&text, id) {
        return Err(format!("SteamCMD could not download the mod: {}", last_error(&text)));
    }
    let item = item_dir(app_data, id);
    if !item.is_dir() {
        return Err("SteamCMD said it downloaded the mod, but the folder is missing".into());
    }
    Ok(item)
}

/// La última línea con `ERROR` (o la última no vacía), corta, para el aviso.
fn last_error(output: &str) -> String {
    let lines: Vec<&str> = output.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let line = lines.iter().rev().find(|l| l.contains("ERROR")).or(lines.last()).copied().unwrap_or("no output");
    line.chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_la_firma_de_valve() {
        assert!(is_valve_signature(
            "Valid|CN=Valve, OU=Digital ID Class 3 - Microsoft Software Validation v2, O=Valve, S=Washington, C=US\r\n"
        ));
        assert!(is_valve_signature("Valid|CN=Valve Corp., O=Valve Corp., L=Bellevue, S=Washington, C=US\r\n"));
        for malo in [
            "",
            "Valid|",
            "NotSigned|",
            "HashMismatch|CN=Valve, O=Valve, C=US",
            "Valid|CN=Microsoft Windows, O=Microsoft Corporation, C=US",
            "Valid|CN=Valve Imposter, O=Valve, C=US",
            "Valid|CN=Valve, O=Evil Valve, C=US",
            "Valid|O=Valve, CN=Valve",
            "Valid CN=Valve, O=Valve",
            "Valid|CN=Valve Corp., O=Valve, C=US",
            "Valid|CN=Valve, O=Valve Corp., C=US",
            "Valid|CN=Valve Corp. Fake, O=Valve Corp., C=US",
            "Valid|CN=Valve Corp, O=Valve Corp, C=US",
            "NotSigned|CN=Valve Corp., O=Valve Corp., C=US",
        ] {
            assert!(!is_valve_signature(malo), "{malo:?}");
        }
    }

    #[test]
    fn el_estado_va_en_el_aviso() {
        assert_eq!(signature_status("NotSigned|\r\n"), "NotSigned");
        assert_eq!(signature_status("UnknownError|CN=Valve"), "UnknownError");
        assert_eq!(signature_status(""), "no answer");
        assert_eq!(signature_status("<b>x</b>|"), "bxb");
    }

    #[test]
    fn reconoce_la_descarga() {
        let ok = "Logging in user 'anonymous' to Steam Public...OK\nSuccess. Downloaded item 2563309347 to \"P:\\x\\steamapps\\workshop\\content\\1281930\\2563309347\" (5643106 bytes)\n";
        assert!(downloaded_ok(ok, 2563309347));
        assert!(!downloaded_ok(ok, 256330934), "otro número (prefijo)");
        let mal = "ERROR! Download item 1 failed (Failure).\n";
        assert!(!downloaded_ok(mal, 1));
        assert_eq!(last_error(mal), "ERROR! Download item 1 failed (Failure).");
    }

    /// Windows de verdad: un archivo sin firma y uno firmado por Microsoft
    /// **no** pasan.
    #[cfg(windows)]
    #[tokio::test]
    async fn la_firma_se_mira_de_verdad() {
        let d = std::env::temp_dir().join(format!("anvilcraft-steamcmd-firma-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let falso = d.join("steamcmd.exe");
        std::fs::write(&falso, b"MZ no soy steamcmd").unwrap();
        assert!(check_valve_signature(&falso).await.is_err(), "sin firma");
        let ms = windows_powershell();
        // La llamada funciona de verdad (aunque se herede el PSModulePath de
        // PowerShell 7): Windows contesta "Valid" para un .exe de Microsoft...
        assert!(signature_output(&ms).await.unwrap().starts_with("Valid|CN=Microsoft"));
        // ...y aun así no pasa, porque no es de Valve.
        assert!(check_valve_signature(&ms).await.is_err(), "firma válida pero de Microsoft");
        let _ = std::fs::remove_dir_all(d);
    }
}
