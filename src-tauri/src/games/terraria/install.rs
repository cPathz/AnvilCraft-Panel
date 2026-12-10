//! Descarga **verificada** e instalación de lo que necesita un server de
//! Terraria: el .NET portable y TShock (parte 4.2 de `docs/MULTI_JUEGO.md`).
//!
//! Reglas:
//! - Versiones, URLs, tamaños y hashes **fijos en el código**. Se cambian a
//!   mano, releyendo el hash en la fuente oficial (GitHub / índice de
//!   Microsoft), y se prueban con `scripts/probar-bridge-terraria.py`.
//! - Un archivo que no coincide con su hash se borra y **no se usa**.
//! - Se extrae con defensas: nada fuera de la carpeta destino, límite de
//!   entradas y de tamaño (zip bomb).
//! - Nada de Tauri aquí: se prueba sin la app.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use sha2::{Digest, Sha256, Sha512};

use super::{DOTNET_VERSION, TML_DOTNET_VERSION, TML_VERSION, TSHOCK_VERSION};

/// Cómo se verifica un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hash {
    Sha256(&'static str),
    Sha512(&'static str),
}

/// Una descarga con todo lo necesario para verificarla.
#[derive(Debug, Clone, Copy)]
pub struct Download {
    pub url: &'static str,
    /// Nombre con el que se guarda en `<AppData>/downloads/`.
    pub file_name: &'static str,
    pub size: u64,
    pub hash: Hash,
}

/// TShock 6.2.1 para Terraria 1.4.5.8. Hash leído de la API de GitHub
/// (`digest` del asset), 2026-11-22.
pub const TSHOCK: Download = Download {
    url: "https://github.com/Pryaxis/TShock/releases/download/v6.2.1/TShock-6.2.1-for-Terraria-1.4.5.8-win-x64-Release.zip",
    file_name: "TShock-6.2.1-for-Terraria-1.4.5.8-win-x64-Release.zip",
    size: 35_183_375,
    hash: Hash::Sha256("5f57eda7f0bda8305b1fdc23b0ca5ffbce8b2cfaa63c3935fd94708c5a9ece40"),
};

/// Una versión del server **oficial** de Terraria (Re-Logic).
#[derive(Debug, Clone, Copy)]
pub struct OfficialRelease {
    /// La versión de Terraria (la misma con la que entran los jugadores).
    pub version: &'static str,
    /// El número que esa versión escribe al principio de cada mundo
    /// (`.wld`). Un server no abre mundos con un número mayor (§7.2).
    pub world_release: u32,
    pub download: Download,
    /// Carpeta del zip con el server de Windows (el zip trae también Linux
    /// y Mac, que no se extraen).
    windows_dir: &'static str,
}

/// Versiones del server oficial que ofrece el panel, **la más nueva
/// primero** (decisión D-T1: lista fija). Re-Logic **no publica hash**:
/// cada SHA-256 lo medimos nosotros, igual en dos descargas
/// (`docs/TERRARIA_TIPOS.md` §7.1 y §7.2). No prueba que el zip sea el
/// bueno, pero sí que no cambió desde entonces (decisión D-T4).
pub const OFFICIAL_RELEASES: &[OfficialRelease] = &[
    OfficialRelease {
        version: "1.4.6.1",
        world_release: 329,
        download: Download {
            url: "https://terraria.org/api/download/pc-dedicated-server/terraria-server-1461.zip",
            file_name: "terraria-server-1461.zip",
            size: 57_392_309,
            hash: Hash::Sha256("0fb586dfbf2bcee448612c90768648d89532eed6ab345aadbbb0829f9d447476"),
        },
        windows_dir: "1461/Windows",
    },
    OfficialRelease {
        version: "1.4.5.8",
        world_release: 326,
        download: Download {
            url: "https://terraria.org/api/download/pc-dedicated-server/terraria-server-1458.zip",
            file_name: "terraria-server-1458.zip",
            size: 46_415_317,
            hash: Hash::Sha256("f513a4ac9789d34af766291ae217c9cd7d9472e13782a0e2b17512f70d7a8334"),
        },
        windows_dir: "1458/Windows",
    },
];

/// La versión pedida, si está en la lista. Lo que no está no se instala:
/// ni un `instance.json` importado ni la interfaz pueden pedir otra.
pub fn official_release(version: &str) -> Option<&'static OfficialRelease> {
    OFFICIAL_RELEASES.iter().find(|r| r.version == version)
}

/// Del server oficial no se extrae el `.bat` que lo reinicia en bucle: el
/// panel lo arranca y lo apaga.
const OFFICIAL_SKIP: &[&str] = &["start-server.bat"];

/// .NET 10.0.15 (runtime, zip sin instalador). Hash del índice oficial
/// `release-metadata/10.0/releases.json`, 2026-11-22.
pub const DOTNET: Download = Download {
    url: "https://builds.dotnet.microsoft.com/dotnet/Runtime/10.0.15/dotnet-runtime-10.0.15-win-x64.zip",
    file_name: "dotnet-runtime-10.0.15-win-x64.zip",
    size: 36_980_907,
    hash: Hash::Sha512(
        "06f0bedd59ae4ac722ada805a6d6bbf605bcdc790c71f59b7003878072902b5cde5dec8c40c0baa81192660d4748e9d79afdbdcb0c0ea9d6b821d0a044c4c6dd",
    ),
};

/// .NET 8.0.34 (runtime, zip sin instalador), el que exige tModLoader: con
/// .NET 10 no arranca (`docs/TERRARIA_TIPOS.md` §7.3). Fuera de soporte de
/// Microsoft desde 2026-11-10 (decisión D-T5). Hash del índice oficial
/// `release-metadata/8.0/releases.json`, 2026-12-02.
pub const DOTNET8: Download = Download {
    url: "https://builds.dotnet.microsoft.com/dotnet/Runtime/8.0.34/dotnet-runtime-8.0.34-win-x64.zip",
    file_name: "dotnet-runtime-8.0.34-win-x64.zip",
    size: 33_343_771,
    hash: Hash::Sha512(
        "d86d165a29dcdb71df23dd150a3fc5db6386fa55da5cb18c0c22889a0dab5071a3a2d852572e6cebfecf12b489870ac76243ae35665a746ed5b1011e7c68979d",
    ),
};

/// tModLoader v2026.10.3.1 (estable, Terraria 1.4.4.9). Hash leído de la
/// API de GitHub (`digest` del asset) y medido igual, 2026-12-02 (§7.3).
pub const TMODLOADER: Download = Download {
    url: "https://github.com/tModLoader/tModLoader/releases/download/v2026.10.3.1/tModLoader.zip",
    file_name: "tModLoader-v2026.10.3.1.zip",
    size: 61_168_136,
    hash: Hash::Sha256("dea9c28d015997e2f6f4222f29112cf62d456d3be183b088421ef00bf30fd7d4"),
};

/// Lo que **no** se extrae del zip de tModLoader: sus scripts de arranque
/// (bajan un .NET sin verificar), `busybox64.exe`, `QuickEditDisable.exe` y
/// lo de Docker. El panel arranca `tModLoader.dll` con su propio .NET.
const TML_SKIP: &[&str] = &["LaunchUtils/", "DedicatedServerUtils/", "*.bat", "*.sh"];

/// Archivos del zip de TShock que el panel **no** extrae: el instalador baja
/// .NET 9.0.0 sin verificarlo (`TERRARIA_SERVIDOR.md` §10).
const TSHOCK_SKIP: &[&str] = &["TShock.Installer.exe"];

/// Al reinstalar TShock en una instancia (importada o reparada), se
/// conservan los datos del dueño; todo lo demás de `server/` se borra y se
/// reemplaza por el zip verificado. `ServerPlugins/` se conserva (son
/// plugins, como los de Minecraft) pero los archivos oficiales que trae el
/// zip (p. ej. `TShockAPI.dll`) se sobrescriben con los verificados.
const KEEP_ON_REINSTALL: &[&str] = &["worlds", "tshock", "ServerPlugins", "tml", "tModLoader-Logs"];

/// Límites al extraer (el zip de TShock tiene 33 entradas y ~102 MB; el de
/// .NET, 193 y ~80 MB).
const MAX_ENTRIES: usize = 5_000;
const MAX_UNPACKED: u64 = 600 * 1024 * 1024;

/// Avance de una instalación, para la barra de progreso.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub step: &'static str,
    pub downloaded: u64,
    pub total: u64,
}

// ── verificación ────────────────────────────────────────────────────

/// Hash de un archivo, en hex minúsculas, con el mismo algoritmo de `hash`.
fn file_hash(path: &Path, hash: Hash) -> Result<String, String> {
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1 << 16];
    macro_rules! digerir {
        ($h:expr) => {{
            let mut h = $h;
            loop {
                let n = f.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
            }
            hex(&h.finalize())
        }};
    }
    Ok(match hash {
        Hash::Sha256(_) => digerir!(Sha256::new()),
        Hash::Sha512(_) => digerir!(Sha512::new()),
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn expected(hash: Hash) -> &'static str {
    match hash {
        Hash::Sha256(h) | Hash::Sha512(h) => h,
    }
}

/// El archivo es exactamente el esperado (tamaño y hash).
pub fn is_verified(path: &Path, d: &Download) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len() == d.size)
        && file_hash(path, d.hash).is_ok_and(|h| h.eq_ignore_ascii_case(expected(d.hash)))
}

// ── descarga ────────────────────────────────────────────────────────

/// Descarga `d` a `dest` verificando tamaño y hash. Escribe en un archivo
/// temporal y solo lo renombra a `dest` si todo coincide; si no, lo borra.
/// Corta si el servidor manda más bytes de los esperados.
pub async fn download_verified(
    d: &Download,
    dest: &Path,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // Nombre único: dos instalaciones a la vez no se pisan.
    let part = dest.with_extension(format!("part-{}-{}", std::process::id(), nanos()));
    let result = async {
        let resp = reqwest::Client::new()
            .get(d.url)
            .send()
            .await
            .map_err(|e| format!("Download failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Download failed: HTTP {}", resp.status()));
        }
        let mut file = fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut stream = resp.bytes_stream();
        let mut got: u64 = 0;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| format!("Download failed: {e}"))?;
            got += chunk.len() as u64;
            if got > d.size {
                return Err(format!("{} is larger than expected", d.file_name));
            }
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            progress(Progress { step: "download", downloaded: got, total: d.size });
        }
        file.flush().map_err(|e| e.to_string())?;
        drop(file);
        progress(Progress { step: "verify", downloaded: got, total: d.size });
        if !is_verified(&part, d) {
            return Err(format!("{} failed verification (size or hash does not match): not used", d.file_name));
        }
        fs::rename(&part, dest).map_err(|e| e.to_string())
    }
    .await;
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// El zip verificado en `<AppData>/downloads/`: si ya está y verifica, se
/// reusa; si no está o no verifica, se descarga de nuevo.
pub async fn cached_verified(
    app_data: &Path,
    d: &Download,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<PathBuf, String> {
    let path = app_data.join("downloads").join(d.file_name);
    if path.exists() {
        if is_verified(&path, d) {
            return Ok(path);
        }
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    download_verified(d, &path, progress).await?;
    Ok(path)
}

// ── extracción ──────────────────────────────────────────────────────

/// Extrae `zip` dentro de `out`, sobrescribiendo. Rechaza el zip entero
/// (sin escribir nada) si una entrada saldría de `out`, si hay demasiadas o
/// si descomprimido pasa el límite. `skip`: lo que no se extrae (ver `skipped`).
pub fn extract_safe(zip_path: &Path, out: &Path, skip: &[&str]) -> Result<(), String> {
    extract_safe_from(zip_path, "", out, skip)
}

/// Como `extract_safe`, pero solo lo que está dentro de la carpeta `prefix`
/// del zip, sin esa carpeta (`1461/Windows/x.dll` → `out/x.dll`). Las
/// defensas revisan el zip **entero**: una entrada peligrosa fuera de
/// `prefix` también lo rechaza. `skip` se compara ya sin `prefix`.
pub fn extract_safe_from(zip_path: &Path, prefix: &str, out: &Path, skip: &[&str]) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip: {e}"))?;
    if archive.len() > MAX_ENTRIES {
        return Err("Zip has too many entries".into());
    }
    // Primera pasada: revisar todo antes de escribir nada.
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.enclosed_name().is_none() {
            return Err(format!("Unsafe path in zip: {:?}", entry.name()));
        }
        total = total.saturating_add(entry.size());
        if total > MAX_UNPACKED {
            return Err("Zip is too large once unpacked".into());
        }
    }
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(full) = entry.enclosed_name() else {
            return Err(format!("Unsafe path in zip: {:?}", entry.name()));
        };
        let Ok(rel) = full.strip_prefix(prefix) else {
            continue; // fuera de la carpeta pedida
        };
        let rel = rel.to_path_buf();
        if rel.as_os_str().is_empty() {
            continue; // la carpeta misma
        }
        if skipped(&rel, skip) {
            continue;
        }
        let target = out.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut f = fs::File::create(&target).map_err(|e| e.to_string())?;
        // `take`: aunque el zip mienta sobre el tamaño, no escribe de más.
        std::io::copy(&mut (&mut entry).take(MAX_UNPACKED), &mut f).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// ¿Se salta `rel` (ruta ya sin prefijo)? Cada regla de `skip` es:
/// `carpeta/` = esa carpeta de arriba con todo lo de adentro; `*.ext` =
/// cualquier archivo con esa extensión, en cualquier carpeta; si no, la
/// ruta exacta.
fn skipped(rel: &Path, skip: &[&str]) -> bool {
    skip.iter().any(|s| {
        if let Some(dir) = s.strip_suffix('/') {
            rel.starts_with(dir)
        } else if let Some(ext) = s.strip_prefix("*.") {
            rel.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
        } else {
            rel == Path::new(s)
        }
    })
}

// ── instalación ─────────────────────────────────────────────────────

/// Carpeta del .NET portable que usa TShock.
pub fn dotnet_dir(app_data: &Path) -> PathBuf {
    dotnet_dir_of(app_data, DOTNET_VERSION)
}

/// Carpeta de un .NET portable: `<AppData>/runtimes/dotnet/<versión>`.
pub fn dotnet_dir_of(app_data: &Path, version: &str) -> PathBuf {
    app_data.join("runtimes").join("dotnet").join(version)
}

/// Deja instalado el .NET de TShock (si ya está, no hace nada).
pub async fn ensure_dotnet(app_data: &Path, progress: &mut (dyn FnMut(Progress) + Send)) -> Result<PathBuf, String> {
    ensure_dotnet_of(app_data, &DOTNET, DOTNET_VERSION, progress).await
}

/// Deja instalado el .NET 8 de tModLoader (si ya está, no hace nada).
pub async fn ensure_dotnet8(app_data: &Path, progress: &mut (dyn FnMut(Progress) + Send)) -> Result<PathBuf, String> {
    ensure_dotnet_of(app_data, &DOTNET8, TML_DOTNET_VERSION, progress).await
}

/// Deja instalado ese .NET. Se extrae en una carpeta temporal y se renombra
/// al final: nunca queda uno a medias.
async fn ensure_dotnet_of(
    app_data: &Path,
    d: &Download,
    version: &str,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<PathBuf, String> {
    let dir = dotnet_dir_of(app_data, version);
    if dir.join("host").join("fxr").is_dir() {
        return Ok(dir);
    }
    let zip = cached_verified(app_data, d, progress).await?;
    progress(Progress { step: "extract-dotnet", downloaded: d.size, total: d.size });
    let tmp = dir.with_file_name(format!(".tmp-{version}-{}", nanos()));
    let _ = fs::remove_dir_all(&tmp);
    let result = extract_safe(&zip, &tmp, &[]).and_then(|()| {
        if !tmp.join("host").join("fxr").is_dir() {
            return Err(".NET zip does not have the expected layout".into());
        }
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        }
        fs::rename(&tmp, &dir).map_err(|e| e.to_string())
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result?;
    // El zip de .NET solo hace falta una vez.
    let _ = fs::remove_file(&zip);
    Ok(dir)
}

/// Instala (o reinstala) TShock en `instance_path/server` desde el zip
/// verificado. Conserva `KEEP_ON_REINSTALL` y borra todo lo demás antes de
/// extraer: un ZIP importado no puede dejar un ejecutable o una DLL propia.
pub async fn install_tshock(
    app_data: &Path,
    instance_path: &Path,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<(), String> {
    let zip = cached_verified(app_data, &TSHOCK, progress).await?;
    progress(Progress { step: "extract-tshock", downloaded: TSHOCK.size, total: TSHOCK.size });
    let server = instance_path.join("server");
    clean_program_files(&server)?;
    extract_safe(&zip, &server, TSHOCK_SKIP)?;
    if !server.join("TShock.Server.exe").is_file() {
        return Err(format!("TShock {TSHOCK_VERSION} zip does not have the expected layout"));
    }
    Ok(())
}

/// Instala (o reinstala) el server **oficial** de esa versión en
/// `instance_path/server`, con las mismas reglas que `install_tshock`: zip
/// verificado, se conservan mundos y datos, y lo demás se borra antes de
/// extraer. Una versión que no está en `OFFICIAL_RELEASES` no se instala.
pub async fn install_official(
    app_data: &Path,
    instance_path: &Path,
    version: &str,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<(), String> {
    let release = official_release(version).ok_or_else(|| format!("Unsupported Terraria server version: {version:?}"))?;
    let d = &release.download;
    let zip = cached_verified(app_data, d, progress).await?;
    progress(Progress { step: "extract-official", downloaded: d.size, total: d.size });
    let server = instance_path.join("server");
    clean_program_files(&server)?;
    extract_safe_from(&zip, release.windows_dir, &server, OFFICIAL_SKIP)?;
    if !server.join(super::OFFICIAL_EXE).is_file() {
        return Err(format!("Terraria server {version} zip does not have the expected layout"));
    }
    Ok(())
}

/// Instala (o reinstala) tModLoader en `instance_path/server`, con las mismas
/// reglas que `install_tshock`, sin sus scripts ni ejecutables extra
/// (`TML_SKIP`). Se conservan mundos, mods (`tml/`) y logs.
pub async fn install_tmodloader(
    app_data: &Path,
    instance_path: &Path,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<(), String> {
    let zip = cached_verified(app_data, &TMODLOADER, progress).await?;
    progress(Progress { step: "extract-tmodloader", downloaded: TMODLOADER.size, total: TMODLOADER.size });
    let server = instance_path.join("server");
    clean_program_files(&server)?;
    extract_safe(&zip, &server, TML_SKIP)?;
    if !server.join(super::TML_DLL).is_file() {
        return Err(format!("tModLoader {TML_VERSION} zip does not have the expected layout"));
    }
    Ok(())
}

/// Borra de `server/` todo lo que no sea dato del dueño.
fn clean_program_files(server: &Path) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(server) else {
        return Ok(()); // instancia nueva: no hay nada
    };
    for e in entries.flatten() {
        let name = e.file_name();
        if KEEP_ON_REINSTALL.iter().any(|k| name.eq_ignore_ascii_case(k)) {
            continue;
        }
        let path = e.path();
        // `symlink_metadata`: un enlace se borra como enlace, sin seguirlo.
        let es_dir = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
        if es_dir {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        }
        .map_err(|err| format!("Cannot clean {}: {err}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("anvilcraft-install-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Zip de prueba con (nombre, contenido). Escribe nombres crudos, incluso
    /// peligrosos, para probar las defensas.
    fn zip_con(path: &Path, entradas: &[(&str, &[u8])]) {
        let mut w = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (n, c) in entradas {
            w.start_file(*n, SimpleFileOptions::default()).unwrap();
            w.write_all(c).unwrap();
        }
        w.finish().unwrap();
    }

    // SHA-256 y SHA-512 de "hola".
    const HOLA_256: &str = "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79";
    const HOLA_512: &str = "e83e8535d6f689493e5819bd60aa3e5fdcba940e6d111ab6fb5c34f24f86496bf3726e2bf4ec59d6d2f5a2aeb1e4f103283e7d64e4f49c03b4c4725cb361e773";

    #[test]
    fn verifica_tamano_y_hash() {
        let d = tmp("verifica");
        let f = d.join("x.zip");
        fs::write(&f, b"hola").unwrap();
        let bueno = Download { url: "", file_name: "x.zip", size: 4, hash: Hash::Sha256(HOLA_256) };
        assert!(is_verified(&f, &bueno));
        assert!(is_verified(&f, &Download { hash: Hash::Sha512(HOLA_512), ..bueno }));
        assert!(is_verified(&f, &Download { hash: Hash::Sha256("B221D9DBB083A7F33428D7C2A3C3198AE925614D70210E28716CCAA7CD4DDB79"), ..bueno }));
        // Otro tamaño, otro hash o el algoritmo equivocado: no.
        assert!(!is_verified(&f, &Download { size: 5, ..bueno }));
        assert!(!is_verified(&f, &Download { hash: Hash::Sha256(&HOLA_512[..64]), ..bueno }));
        assert!(!is_verified(&f, &Download { hash: Hash::Sha512(HOLA_256), ..bueno }));
        assert!(!is_verified(&d.join("no-existe.zip"), &bueno));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn las_versiones_fijadas_tienen_hash_completo() {
        assert_eq!(expected(TSHOCK.hash).len(), 64);
        assert!(matches!(TSHOCK.hash, Hash::Sha256(_)));
        assert_eq!(expected(DOTNET.hash).len(), 128);
        assert!(matches!(DOTNET.hash, Hash::Sha512(_)));
        for d in [TSHOCK, DOTNET] {
            assert!(d.url.starts_with("https://"), "{}", d.url);
            assert!(expected(d.hash).chars().all(|c| c.is_ascii_hexdigit()));
            assert!(d.url.ends_with(d.file_name));
        }
        assert!(TSHOCK.url.contains(TSHOCK_VERSION) && DOTNET.url.contains(DOTNET_VERSION));
        // tModLoader y su .NET 8.
        assert_eq!(expected(TMODLOADER.hash).len(), 64);
        assert!(matches!(TMODLOADER.hash, Hash::Sha256(_)));
        assert_eq!(expected(DOTNET8.hash).len(), 128);
        assert!(matches!(DOTNET8.hash, Hash::Sha512(_)));
        for d in [TMODLOADER, DOTNET8] {
            assert!(expected(d.hash).chars().all(|c| c.is_ascii_hexdigit()));
        }
        assert!(TMODLOADER.url.starts_with("https://github.com/tModLoader/tModLoader/releases/download/"));
        assert!(TMODLOADER.url.contains(&format!("/v{TML_VERSION}/")) && TMODLOADER.file_name.contains(TML_VERSION));
        assert!(DOTNET8.url.starts_with("https://builds.dotnet.microsoft.com/") && DOTNET8.url.ends_with(DOTNET8.file_name));
        assert!(DOTNET8.url.contains(TML_DOTNET_VERSION));
        assert_ne!(DOTNET_VERSION, TML_DOTNET_VERSION, "cada .NET en su carpeta");
        assert!(TSHOCK.url.starts_with("https://github.com/Pryaxis/TShock/"));
        assert!(DOTNET.url.starts_with("https://builds.dotnet.microsoft.com/"));
        // Oficial: SHA-256 medido por nosotros, del sitio de Re-Logic, y la
        // carpeta de Windows que se extrae es la de esa versión.
        assert!(OFFICIAL_RELEASES.len() >= 2);
        for r in OFFICIAL_RELEASES {
            let d = r.download;
            assert_eq!(expected(d.hash).len(), 64, "{}", r.version);
            assert!(matches!(d.hash, Hash::Sha256(_)));
            assert!(d.url.starts_with("https://terraria.org/api/download/pc-dedicated-server/"));
            assert!(d.url.ends_with(d.file_name) && expected(d.hash).chars().all(|c| c.is_ascii_hexdigit()));
            let compacta = r.version.replace('.', "");
            assert!(d.file_name.contains(&compacta) && r.windows_dir == format!("{compacta}/Windows"), "{}", r.version);
            assert_eq!(official_release(r.version).map(|x| x.version), Some(r.version));
        }
        // La más nueva primero, sin repetidas: así se ordenan en la pantalla
        // y "subir" significa número de mundo mayor.
        for par in OFFICIAL_RELEASES.windows(2) {
            assert!(par[0].world_release > par[1].world_release, "{} antes que {}", par[0].version, par[1].version);
        }
        assert_eq!(OFFICIAL_RELEASES[0].version, super::super::OFFICIAL_VERSION, "la de por defecto es la más nueva");
        // Lo que no está en la lista no existe.
        for malo in ["1.4.6.0", "", "../1.4.6.1", "1.4.6.1 "] {
            assert!(official_release(malo).is_none(), "{malo:?}");
        }
    }

    #[test]
    fn zip_slip_se_rechaza_sin_escribir_nada() {
        let d = tmp("slip");
        for malo in ["../fuera.txt", "..\\fuera.txt", "/abs.txt", "C:/Windows/x.txt", "a/../../fuera.txt"] {
            let z = d.join("malo.zip");
            zip_con(&z, &[("bueno.txt", b"ok"), (malo, b"mal")]);
            let out = d.join("out");
            let _ = fs::remove_dir_all(&out);
            assert!(extract_safe(&z, &out, &[]).is_err(), "{malo:?}");
            // Nada escrito: ni el archivo bueno (se revisa todo antes).
            assert!(!out.join("bueno.txt").exists(), "{malo:?}");
            assert!(!d.join("fuera.txt").exists(), "{malo:?}");
        }
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn extrae_saltando_lo_pedido_y_sobrescribiendo() {
        let d = tmp("extrae");
        let z = d.join("t.zip");
        zip_con(&z, &[("TShock.Server.exe", b"exe"), ("TShock.Installer.exe", b"inst"), ("bin/a.dll", b"dll")]);
        let out = d.join("server");
        fs::create_dir_all(out.join("bin")).unwrap();
        fs::write(out.join("bin").join("a.dll"), b"vieja").unwrap();
        extract_safe(&z, &out, TSHOCK_SKIP).unwrap();
        assert_eq!(fs::read(out.join("TShock.Server.exe")).unwrap(), b"exe");
        assert_eq!(fs::read(out.join("bin").join("a.dll")).unwrap(), b"dll");
        assert!(!out.join("TShock.Installer.exe").exists());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn reinstalar_conserva_datos_y_borra_el_resto() {
        let d = tmp("reinstala");
        let server = d.join("server");
        for (ruta, contenido) in [
            ("worlds/Isla.wld", "mundo"),
            ("tshock/tshock.sqlite", "cuentas"),
            ("ServerPlugins/MiPlugin.dll", "plugin del dueño"),
            ("ServerPlugins/TShockAPI.dll", "ALTERADA"),
            ("TShock.Server.exe", "ALTERADO"),
            ("bin/malware.dll", "x"),
            ("otro.bat", "x"),
        ] {
            let p = server.join(ruta);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, contenido).unwrap();
        }
        clean_program_files(&server).unwrap();
        let z = d.join("t.zip");
        zip_con(&z, &[("TShock.Server.exe", b"oficial"), ("ServerPlugins/TShockAPI.dll", b"oficial"), ("bin/a.dll", b"oficial")]);
        extract_safe(&z, &server, TSHOCK_SKIP).unwrap();

        assert_eq!(fs::read_to_string(server.join("worlds/Isla.wld")).unwrap(), "mundo");
        assert_eq!(fs::read_to_string(server.join("tshock/tshock.sqlite")).unwrap(), "cuentas");
        assert_eq!(fs::read_to_string(server.join("ServerPlugins/MiPlugin.dll")).unwrap(), "plugin del dueño");
        assert_eq!(fs::read_to_string(server.join("ServerPlugins/TShockAPI.dll")).unwrap(), "oficial");
        assert_eq!(fs::read_to_string(server.join("TShock.Server.exe")).unwrap(), "oficial");
        assert!(!server.join("bin/malware.dll").exists());
        assert!(!server.join("otro.bat").exists());
        let _ = fs::remove_dir_all(d);
    }

    /// Un servidor HTTP mínimo en 127.0.0.1 que responde `cuerpo` a cada
    /// pedido. Devuelve la URL (fugada para que sea `&'static str`).
    fn servidor(cuerpo: &'static [u8]) -> &'static str {
        use std::io::BufRead;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x.zip", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let mut r = std::io::BufReader::new(c);
                let mut linea = String::new();
                while r.read_line(&mut linea).is_ok_and(|n| n > 2) {
                    linea.clear();
                }
                let mut c = r.into_inner();
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", cuerpo.len());
                let _ = c.write_all(cuerpo);
            }
        });
        Box::leak(url.into_boxed_str())
    }

    fn sin_restos(dir: &Path) -> bool {
        !dir.read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("part-"))
    }

    #[test]
    fn descarga_local_verifica_y_no_deja_restos() {
        let d = tmp("descarga");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let url = servidor(b"hola");
        let mut avances = Vec::new();
        let mut anotar = |p: Progress| avances.push(p.step);
        let bueno = Download { url, file_name: "x.zip", size: 4, hash: Hash::Sha256(HOLA_256) };

        // 1. Correcto: queda el archivo, sin temporales, y avisó "verify".
        let dest = d.join("ok.zip");
        rt.block_on(download_verified(&bueno, &dest, &mut anotar)).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"hola");
        assert!(avances.contains(&"verify"));
        assert!(sin_restos(&d));

        // 2. Hash que no coincide: error, no queda ni el destino ni el temporal.
        let mut nada = |_: Progress| {};
        let malo = Download { hash: Hash::Sha256(&HOLA_512[..64]), ..bueno };
        let dest = d.join("malo.zip");
        let e = rt.block_on(download_verified(&malo, &dest, &mut nada)).unwrap_err();
        assert!(e.contains("failed verification"), "{e}");
        assert!(!dest.exists());
        assert!(sin_restos(&d));

        // 3. El servidor manda más de lo esperado: corta, sin restos.
        let corto = Download { size: 2, ..bueno };
        let dest = d.join("grande.zip");
        let e = rt.block_on(download_verified(&corto, &dest, &mut nada)).unwrap_err();
        assert!(e.contains("larger than expected"), "{e}");
        assert!(!dest.exists());
        assert!(sin_restos(&d));
        let _ = fs::remove_dir_all(d);
    }

    /// Prueba real, sin red: instala .NET y TShock desde zips oficiales ya
    /// descargados (se verifican igual), arranca el server y lo apaga.
    ///
    /// `ANVILCRAFT_ZIPS=<carpeta con los dos zips, con su nombre oficial>`
    /// `cargo test --lib instalacion_real -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn instalacion_real_arranca_y_apaga() {
        use crate::games::terraria::{settings::TerrariaSettings, TERRARIA};
        use crate::games::GameStrategy;
        use crate::models::{Instance, InstanceEngine, InstanceSettings, InstanceState};

        let zips = PathBuf::from(std::env::var("ANVILCRAFT_ZIPS").expect("ANVILCRAFT_ZIPS"));
        let app_data = tmp("real");
        let downloads = app_data.join("downloads");
        fs::create_dir_all(&downloads).unwrap();
        for d in [DOTNET, TSHOCK] {
            fs::copy(zips.join(d.file_name), downloads.join(d.file_name)).unwrap();
        }
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut pasos = Vec::new();
        let mut anotar = |p: Progress| pasos.push(p.step);
        let dn = rt.block_on(ensure_dotnet(&app_data, &mut anotar)).unwrap();
        assert!(dn.join("host").join("fxr").is_dir());
        assert!(!downloads.join(DOTNET.file_name).exists(), "el zip de .NET se borra");
        let inst_path = app_data.join("instances").join("t");
        rt.block_on(install_tshock(&app_data, &inst_path, &mut anotar)).unwrap();
        assert!(!pasos.contains(&"download"), "no bajó nada: usó la caché verificada");
        assert!(downloads.join(TSHOCK.file_name).exists(), "el zip de TShock queda en caché");
        assert!(!inst_path.join("server").join("TShock.Installer.exe").exists());

        let inst = Instance {
            id: "t".into(),
            name: "t".into(),
            icon: String::new(),
            loader: InstanceEngine::TShock,
            version: "1.4.5.8".into(),
            path: "t".into(),
            date_created: chrono::Utc::now(),
            last_played: None,
            state: InstanceState::Stopped,
            settings: InstanceSettings::terraria(TerrariaSettings {
                world_name: "Real42".into(),
                password: Some("clave".into()),
                ..Default::default()
            }),
            build: None,
        };
        let mut cmd = TERRARIA.build_command(&inst, &inst_path).unwrap();
        cmd.arg("-ip").arg("127.0.0.1"); // en la prueba, nadie de afuera
        let mut child = cmd.spawn().unwrap();
        let out = child.stdout.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for l in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if l.to_lowercase().contains("server started") {
                    let _ = tx.send(());
                }
            }
        });
        let listo = rx.recv_timeout(std::time::Duration::from_secs(300)).is_ok();
        if listo {
            let consola = TERRARIA.console(&inst);
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(&consola.stdin_encoding.encode_line(consola.stop_command)).unwrap();
            stdin.flush().unwrap();
        }
        let mut codigo = None;
        for _ in 0..90 {
            if let Some(s) = child.try_wait().unwrap() {
                codigo = s.code();
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        if codigo.is_none() {
            let _ = child.kill();
        }
        assert!(listo, "llegó a 'Server started'");
        assert_eq!(codigo, Some(0), "exit lo apagó solo");
        assert!(inst_path.join("server").join("worlds").join("Real42.wld").is_file());
        let _ = fs::remove_dir_all(app_data);
    }

    #[test]
    fn instalar_con_zip_en_cache_no_descarga() {
        // Un zip "de TShock" falso en la caché NO verifica: se borra y se
        // intentaría bajar de nuevo (sin red en el test: tiene que fallar, y
        // el falso no se usa ni queda).
        let d = tmp("cache");
        let falso = d.join("downloads").join(TSHOCK.file_name);
        fs::create_dir_all(falso.parent().unwrap()).unwrap();
        zip_con(&falso, &[("TShock.Server.exe", b"falso")]);
        assert!(!is_verified(&falso, &TSHOCK));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut nada = |_: Progress| {};
        // Apuntar a una URL que no responde: no debe extraer el falso.
        let roto = Download { url: "http://127.0.0.1:9/no", ..TSHOCK };
        let r = rt.block_on(download_verified(&roto, &falso.with_extension("nuevo"), &mut nada));
        assert!(r.is_err());
        assert!(!d.join("downloads").read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("part-")));
        let r = rt.block_on(cached_verified(&d, &roto, &mut nada));
        assert!(r.is_err());
        assert!(!falso.exists(), "el zip que no verifica se borra");
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn extrae_solo_la_carpeta_pedida_sin_el_prefijo() {
        let d = tmp("prefijo");
        let z = d.join("oficial.zip");
        zip_con(&z, &[
            ("1461/Windows/TerrariaServer.exe", b"exe"),
            ("1461/Windows/start-server.bat", b"bat"),
            ("1461/Windows/sub/a.dll", b"dll"),
            ("1461/Linux/TerrariaServer.bin.x86_64", b"linux"),
            ("1461/WindowsX/otro.txt", b"no"),
        ]);
        let out = d.join("server");
        extract_safe_from(&z, "1461/Windows", &out, OFFICIAL_SKIP).unwrap();
        assert_eq!(fs::read(out.join("TerrariaServer.exe")).unwrap(), b"exe");
        assert_eq!(fs::read(out.join("sub").join("a.dll")).unwrap(), b"dll");
        assert!(!out.join("start-server.bat").exists(), "el .bat que reinicia en bucle no se extrae");
        assert!(!out.join("1461").exists() && !out.join("TerrariaServer.bin.x86_64").exists());
        assert!(!out.join("otro.txt").exists(), "WindowsX no es Windows");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn tmodloader_sin_sus_scripts_ni_ejecutables() {
        let d = tmp("tml");
        let z = d.join("tml.zip");
        zip_con(&z, &[
            ("tModLoader.dll", b"dll"),
            ("tModLoader.runtimeconfig.json", b"{}"),
            ("start-tModLoaderServer.bat", b"bat"),
            ("start-tModLoaderServer.sh", b"sh"),
            ("LaunchUtils/busybox64.exe", b"exe"),
            ("LaunchUtils/QuickEditDisable.exe", b"exe"),
            ("DedicatedServerUtils/Dockerfile", b"x"),
            ("Libraries/Native/Windows/SDL2.dll", b"sdl"),
            ("Libraries/x/Algo.SH", b"mayusculas"),
            ("Content/LaunchUtils/no-es-la-de-arriba.txt", b"ok"),
        ]);
        let out = d.join("server");
        extract_safe(&z, &out, TML_SKIP).unwrap();
        assert!(out.join("tModLoader.dll").is_file() && out.join("tModLoader.runtimeconfig.json").is_file());
        assert!(out.join("Libraries/Native/Windows/SDL2.dll").is_file());
        assert!(out.join("Content/LaunchUtils/no-es-la-de-arriba.txt").is_file(), "solo la carpeta de arriba");
        for no in ["start-tModLoaderServer.bat", "start-tModLoaderServer.sh", "LaunchUtils", "DedicatedServerUtils", "Libraries/x/Algo.SH"] {
            assert!(!out.join(no).exists(), "{no}");
        }
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn reinstalar_tmodloader_conserva_mods() {
        let d = tmp("tml-reinstala");
        let server = d.join("server");
        for ruta in ["tml/Mods/MiMod.tmod", "tml/Mods/enabled.json", "tModLoader-Logs/server.log", "worlds/Isla.wld", "tModLoader.dll"] {
            let p = server.join(ruta);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "x").unwrap();
        }
        clean_program_files(&server).unwrap();
        assert!(server.join("tml/Mods/MiMod.tmod").is_file() && server.join("tml/Mods/enabled.json").is_file());
        assert!(server.join("tModLoader-Logs/server.log").is_file() && server.join("worlds/Isla.wld").is_file());
        assert!(!server.join("tModLoader.dll").exists());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn una_entrada_peligrosa_fuera_del_prefijo_rechaza_todo() {
        let d = tmp("prefijo-slip");
        let z = d.join("malo.zip");
        zip_con(&z, &[("1461/Windows/TerrariaServer.exe", b"exe"), ("1461/Linux/../../../fuera.txt", b"mal")]);
        let out = d.join("server");
        assert!(extract_safe_from(&z, "1461/Windows", &out, &[]).is_err());
        assert!(!out.join("TerrariaServer.exe").exists(), "no escribe nada");
        let _ = fs::remove_dir_all(d);
    }
}
