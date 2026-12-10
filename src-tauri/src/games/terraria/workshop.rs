//! Mods de tModLoader desde Steam Workshop (etapa 5.4, `docs/TERRARIA_TIPOS.md`
//! "Diseño de la 5.4", D-T7 a D-T10). Aquí va lo que **no** ejecuta nada:
//! leer el enlace que pega el usuario, pedir a Steam los datos del mod, leer
//! la cabecera de un `.tmod` (sin ejecutar su código), elegir la carpeta de
//! versión y copiar el mod a `server/tml/Mods/`. La descarga la hace
//! SteamCMD (`steamcmd.rs`).
//!
//! Todo lo que llega de afuera (enlace, respuesta de Steam, página, `.tmod`)
//! es dato no confiable: se valida y se acota antes de usarlo.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::security;

use super::mods;

/// El número de tModLoader en Steam: un mod de Workshop tiene que ser de aquí.
pub const TML_APP_ID: u64 = 1281930;
/// Un mod más grande que esto no se baja (Magic Storage pesa ~5 MB).
pub const MAX_ITEM_SIZE: u64 = 1024 * 1024 * 1024;
/// Archivo del panel con lo instalado desde Workshop, en `server/tml/`
/// (junto a la carpeta de mods; `enabled.json` es de tModLoader).
const RECORD_FILE: &str = "anvilcraft-workshop.json";
/// Nombre de antes (cuando el proyecto se llamaba AnvilFork). Se lee si no
/// existe el nuevo y se borra al guardar.
const LEGACY_RECORD_FILE: &str = "anvilfork-workshop.json";

// ── el enlace ───────────────────────────────────────────────────────

/// El número de un mod a partir de lo que pega el usuario: el número solo o
/// un enlace `https://steamcommunity.com/sharedfiles/filedetails/?id=<n>`
/// (o `/workshop/filedetails/`). Cualquier otra página se rechaza.
pub fn parse_item_id(input: &str) -> Option<u64> {
    let s = input.trim();
    if !s.is_empty() && s.len() <= 20 && s.chars().all(|c| c.is_ascii_digit()) {
        return s.parse().ok().filter(|n| *n > 0);
    }
    let rest = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://"))?;
    let rest = rest.strip_prefix("steamcommunity.com/")?;
    let query = rest
        .strip_prefix("sharedfiles/filedetails/")
        .or_else(|| rest.strip_prefix("workshop/filedetails/"))?;
    let query = query.strip_prefix('?')?;
    let query = query.split('#').next().unwrap_or("");
    query.split('&').find_map(|kv| {
        let v = kv.strip_prefix("id=")?;
        (!v.is_empty() && v.len() <= 20 && v.chars().all(|c| c.is_ascii_digit()))
            .then(|| v.parse().ok())
            .flatten()
            .filter(|n| *n > 0)
    })
}

// ── los datos de Steam ──────────────────────────────────────────────

/// Lo que Steam dice de un mod (sin clave de API, §7.4).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ItemDetails {
    /// El número, como texto (en JavaScript un u64 no cabe entero).
    pub id: String,
    pub title: String,
    pub file_size: u64,
    /// Última actualización (segundos desde 1970).
    pub time_updated: i64,
    pub subscriptions: u64,
}

fn as_u64(v: &serde_json::Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// Lee la respuesta de `GetPublishedFileDetails`. Rechaza lo que no es un
/// mod de tModLoader, lo que Steam bloqueó y lo que pesa demasiado.
pub fn parse_details(json: &serde_json::Value, id: u64) -> Result<ItemDetails, String> {
    let d = json
        .pointer("/response/publishedfiledetails/0")
        .ok_or("Steam did not answer about this mod")?;
    if as_u64(&d["publishedfileid"]) != Some(id) || d["result"].as_u64() != Some(1) {
        return Err("This Workshop item does not exist or is private".into());
    }
    if as_u64(&d["consumer_app_id"]) != Some(TML_APP_ID) {
        return Err("This Workshop item is not a tModLoader mod".into());
    }
    if d["banned"].as_u64().unwrap_or(0) != 0 || d["banned"].as_bool() == Some(true) {
        return Err("Steam has banned this mod: it will not be downloaded".into());
    }
    let file_size = as_u64(&d["file_size"]).unwrap_or(0);
    if file_size > MAX_ITEM_SIZE {
        return Err("This mod is too large".into());
    }
    let title: String = d["title"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect();
    Ok(ItemDetails {
        id: id.to_string(),
        title: if title.trim().is_empty() { id.to_string() } else { title },
        file_size,
        time_updated: d["time_updated"].as_i64().unwrap_or(0),
        subscriptions: as_u64(&d["subscriptions"]).unwrap_or(0),
    })
}

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

/// Pide a Steam los datos de un mod.
pub async fn fetch_details(id: u64) -> Result<ItemDetails, String> {
    let resp = http()?
        .post("https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/")
        .form(&[("itemcount", "1".to_string()), ("publishedfileids[0]", id.to_string())])
        .send()
        .await
        .map_err(|e| format!("Cannot reach Steam: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Steam answered HTTP {}", resp.status()));
    }
    let body = read_limited(resp, 1024 * 1024).await?;
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|_| "Steam sent an answer we do not understand")?;
    parse_details(&json, id)
}

async fn read_limited(resp: reqwest::Response, max: usize) -> Result<Vec<u8>, String> {
    use futures_util::StreamExt;
    let mut out = Vec::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        if out.len() + chunk.len() > max {
            return Err("Steam sent more than expected".into());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Los mods que la **página** de Workshop marca como necesarios (bloque
/// `RequiredItems`). La API sin clave no los da (§7.4). Leer HTML es
/// frágil: esto solo sirve para **ofrecer** bajarlos; lo seguro es
/// `modReferences` del `.tmod`. Sin repetidos y sin el propio mod.
pub fn parse_required_items(html: &str, self_id: u64) -> Vec<u64> {
    let Some(start) = html.find("id=\"RequiredItems\"") else {
        return Vec::new();
    };
    // El bloque es corto; se corta en el siguiente comentario o a los 20 KB.
    let block = &html[start..];
    let end = block.find("<!--").unwrap_or(block.len()).min(20_000);
    let block = block.get(..end).unwrap_or(block);
    let mut out = Vec::new();
    let mut rest = block;
    while let Some(i) = rest.find("filedetails/?id=") {
        rest = &rest[i + "filedetails/?id=".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).take(20).collect();
        if let Ok(n) = digits.parse::<u64>() {
            if n > 0 && n != self_id && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out.truncate(20);
    out
}

/// Los mods necesarios según la página. Si la página no se puede leer, lista
/// vacía (se avisa por `modReferences`).
pub async fn fetch_required_items(id: u64) -> Vec<u64> {
    let Ok(client) = http() else { return Vec::new() };
    let url = format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}");
    let Ok(resp) = client.get(url).send().await else { return Vec::new() };
    if !resp.status().is_success() {
        return Vec::new();
    }
    match read_limited(resp, 4 * 1024 * 1024).await {
        Ok(body) => parse_required_items(&String::from_utf8_lossy(&body), id),
        Err(_) => Vec::new(),
    }
}

// ── el .tmod ────────────────────────────────────────────────────────

/// En qué lado corre un mod (`side` del `Info`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Side {
    Both,
    Client,
    Server,
    NoSync,
    /// No se pudo leer el `Info` entero.
    Unknown,
}

/// Lo que dice la cabecera de un `.tmod`. Se lee sin ejecutar nada.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TmodInfo {
    /// Nombre interno (el del archivo sin `.tmod`).
    pub name: String,
    pub version: String,
    /// La versión de tModLoader con que se compiló.
    pub tml_version: String,
    pub side: Side,
    /// Mods que necesita (`modReferences`, sin la versión `@x`).
    pub references: Vec<String>,
}

const MAX_STR: usize = 64 * 1024;
const MAX_FILES: usize = 100_000;
const MAX_INFO: usize = 1024 * 1024;

fn read_7bit(r: &mut impl Read) -> Result<usize, String> {
    let mut n: usize = 0;
    for shift in (0..35).step_by(7) {
        let mut b = [0u8; 1];
        r.read_exact(&mut b).map_err(|_| "Truncated .tmod")?;
        n |= ((b[0] & 0x7f) as usize) << shift;
        if b[0] < 0x80 {
            return Ok(n);
        }
    }
    Err("Bad .tmod".into())
}

/// Un texto de .NET `BinaryWriter` (largo en 7 bits + UTF-8).
fn read_str(r: &mut impl Read) -> Result<String, String> {
    let n = read_7bit(r)?;
    if n > MAX_STR {
        return Err("Bad .tmod".into());
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf).map_err(|_| "Truncated .tmod")?;
    String::from_utf8(buf).map_err(|_| "Bad .tmod".into())
}

fn read_i32(r: &mut impl Read) -> Result<i32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|_| "Truncated .tmod")?;
    Ok(i32::from_le_bytes(b))
}

/// Lee la cabecera de un `.tmod` y su archivo `Info` (descomprimido con
/// deflate si hace falta). Formato de tModLoader 1.4: `TMOD`, versión de
/// tML, hash (20), firma (256), largo (4), nombre, versión, cantidad de
/// archivos, la tabla (nombre, largo, largo comprimido) y los datos.
pub fn read_tmod_info(path: &Path) -> Result<TmodInfo, String> {
    let mut f = std::io::BufReader::new(fs::File::open(path).map_err(|e| e.to_string())?);
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).map_err(|_| "Not a .tmod file")?;
    if &magic != b"TMOD" {
        return Err("Not a .tmod file".into());
    }
    let tml_version = read_str(&mut f)?;
    f.seek(SeekFrom::Current(20 + 256 + 4)).map_err(|e| e.to_string())?;
    let name = read_str(&mut f)?;
    let version = read_str(&mut f)?;
    let count = read_i32(&mut f)?;
    if !(0..=MAX_FILES as i32).contains(&count) {
        return Err("Bad .tmod".into());
    }
    let mut table = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let file = read_str(&mut f)?;
        let len = read_i32(&mut f)?;
        let compressed = read_i32(&mut f)?;
        if len < 0 || compressed < 0 {
            return Err("Bad .tmod".into());
        }
        table.push((file, len as usize, compressed as usize));
    }
    let mut info = None;
    for (file, len, compressed) in table {
        if file == "Info" {
            if len > MAX_INFO || compressed > MAX_INFO {
                return Err("Bad .tmod".into());
            }
            let mut raw = vec![0u8; compressed];
            f.read_exact(&mut raw).map_err(|_| "Truncated .tmod")?;
            let data = if compressed != len {
                let mut out = Vec::new();
                flate2_inflate(&raw, len, &mut out)?;
                out
            } else {
                raw
            };
            info = Some(data);
            break;
        }
        f.seek(SeekFrom::Current(compressed as i64)).map_err(|e| e.to_string())?;
    }
    let info = info.ok_or("The .tmod has no Info")?;
    let (side, references) = parse_info(&info);
    if !is_mod_name(&name) || !security::is_plain_file_name(&name) {
        return Err("The .tmod has an invalid mod name".into());
    }
    Ok(TmodInfo { name, version, tml_version, side, references })
}

/// El nombre interno de un mod es un identificador de C# (tModLoader lo
/// exige): letra o `_` al principio, luego letras, números o `_`. Así un
/// `.tmod` no puede traer nombres de archivo raros (`CON`, puntos, espacios).
pub fn is_mod_name(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 64
        && chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !is_reserved_windows_name(name)
}

/// `CON`, `NUL`, `COM1`... son dispositivos en Windows, aunque lleven extensión.
fn is_reserved_windows_name(name: &str) -> bool {
    let up = name.to_ascii_uppercase();
    matches!(up.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((up.starts_with("COM") || up.starts_with("LPT")) && up.len() == 4 && up.as_bytes()[3].is_ascii_digit())
}

/// ¿Hay ya en la carpeta un mod con este nombre que **no** vino de este
/// número de Workshop (puesto a mano, o de otro enlace)? Entonces no se
/// reemplaza: si no, cualquier mod de Workshop con el mismo nombre interno
/// podría pisar a uno de confianza.
pub fn name_taken(instance_path: &Path, rec: &Record, name: &str, id: u64) -> bool {
    let exists = security::join_plain(&mods::mods_dir(instance_path), &format!("{name}.tmod")).is_ok_and(|p| p.exists());
    exists && rec.mods.get(name).map(String::as_str) != Some(id.to_string().as_str())
}

/// Deflate "crudo" (sin cabecera), como el `DeflateStream` de .NET, con
/// tope: nunca más de `len` bytes (lo que dice la tabla del `.tmod`).
fn flate2_inflate(raw: &[u8], len: usize, out: &mut Vec<u8>) -> Result<(), String> {
    let mut dec = flate2::read::DeflateDecoder::new(raw).take(len as u64 + 1);
    dec.read_to_end(out).map_err(|_| "Bad .tmod")?;
    if out.len() != len {
        return Err("Bad .tmod".into());
    }
    Ok(())
}

/// Lee el `Info` (BuildProperties de tModLoader): pares clave/valor hasta
/// una clave vacía. Listas (`modReferences`, ...) terminan en un texto
/// vacío; `side` es un byte; las claves con `!` y algunas más no llevan
/// valor. Si algo no se entiende, se para y el lado queda `Unknown`.
pub fn parse_info(info: &[u8]) -> (Side, Vec<String>) {
    const LISTS: &[&str] = &["dllReferences", "modReferences", "weakReferences", "sortAfter", "sortBefore"];
    const FLAGS: &[&str] = &["noCompile", "translationMod", "includeSource", "includePDB", "beta"];
    let mut r = info;
    let mut side = Side::Both;
    let mut refs = Vec::new();
    let result: Result<(), String> = (|| {
        loop {
            let key = read_str(&mut r)?;
            if key.is_empty() {
                return Ok(());
            }
            if LISTS.contains(&key.as_str()) {
                loop {
                    let item = read_str(&mut r)?;
                    if item.is_empty() {
                        break;
                    }
                    if key == "modReferences" {
                        let name = item.split('@').next().unwrap_or("").trim().to_string();
                        if !name.is_empty() && !refs.contains(&name) {
                            refs.push(name);
                        }
                    }
                }
            } else if key == "side" {
                let mut b = [0u8; 1];
                r.read_exact(&mut b).map_err(|_| "Truncated")?;
                side = match b[0] {
                    0 => Side::Both,
                    1 => Side::Client,
                    2 => Side::Server,
                    3 => Side::NoSync,
                    _ => return Err("Bad side".into()),
                };
            } else if key.starts_with('!') || FLAGS.contains(&key.as_str()) {
                // sin valor
            } else {
                read_str(&mut r)?;
            }
        }
    })();
    if result.is_err() {
        side = Side::Unknown;
    }
    (side, refs)
}

// ── la carpeta de versión ───────────────────────────────────────────

/// `2026.10.3.1` o `2025.7` → (año, mes). Solo versiones de tModLoader 1.4
/// (año 2020 en adelante, mes 1-12): una carpeta `1.4.4` no es una versión.
fn year_month(v: &str) -> Option<(u32, u32)> {
    let mut parts = v.split('.');
    let y: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    (y >= 2020 && (1..=12).contains(&m)).then_some((y, m))
}

/// El `.tmod` que sirve para la versión de tModLoader del server: Workshop
/// guarda una carpeta por versión (`2025.7/`, `2026.9/`, ...); se elige la
/// **más alta que no pase** la del server. Sin carpetas de versión, el
/// `.tmod` suelto de la raíz. Sin enlaces ni carpetas raras.
pub fn pick_tmod(item_dir: &Path, tml_version: &str) -> Result<PathBuf, String> {
    let server = year_month(tml_version).ok_or("Invalid tModLoader version")?;
    let mut best: Option<((u32, u32), PathBuf)> = None;
    for e in fs::read_dir(item_dir).map_err(|_| "The download has no files")?.flatten() {
        let is_dir = fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir());
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(ym) = (if is_dir { year_month(&name) } else { None }) else { continue };
        if ym <= server && best.as_ref().is_none_or(|(b, _)| ym > *b) {
            best = Some((ym, e.path()));
        }
    }
    let dir = match best {
        Some((_, d)) => d,
        None => item_dir.to_path_buf(),
    };
    let tmods: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_file()))
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("tmod")))
        .collect();
    match tmods.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(format!("This mod has no version for tModLoader {tml_version}")),
        _ => Err("The download has more than one .tmod".into()),
    }
}

// ── lo instalado ────────────────────────────────────────────────────

/// Lo que el panel recuerda de Workshop en una instancia.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    /// Marcó "Entiendo el riesgo" (D-T10): se pregunta una vez por instancia.
    #[serde(default)]
    pub risk_accepted: bool,
    /// Nombre del mod → número de Workshop.
    #[serde(default)]
    pub mods: BTreeMap<String, String>,
}

fn record_path(instance_path: &Path) -> PathBuf {
    instance_path.join("server").join(super::TML_SAVE_DIR).join(RECORD_FILE)
}

fn legacy_record_path(instance_path: &Path) -> PathBuf {
    instance_path.join("server").join(super::TML_SAVE_DIR).join(LEGACY_RECORD_FILE)
}

/// Un registro roto o ausente = vacío (no se pierde nada: los mods siguen en
/// la carpeta, solo no se sabe de dónde vinieron).
pub fn load_record(instance_path: &Path) -> Record {
    let text = match fs::read_to_string(record_path(instance_path)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => fs::read_to_string(legacy_record_path(instance_path)),
        r => r,
    };
    text.ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_record(instance_path: &Path, r: &Record) -> Result<(), String> {
    let path = record_path(instance_path);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())?;
    // El nombre viejo ya no se usa: que no quede una copia desactualizada.
    let old = legacy_record_path(instance_path);
    if old.exists() {
        fs::remove_file(old).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Una instancia de tModLoader que llega en un ZIP: sus mods son código de
/// quien armó el ZIP (no necesariamente de Workshop). Se dejan en la
/// carpeta pero **todos apagados** (`enabled.json` vacío, siempre se
/// escribe) y el aviso de riesgo se vuelve a pedir. Devuelve los nombres de
/// los mods que traía, para avisar.
pub fn quarantine_imported(instance_path: &Path) -> Result<Vec<String>, String> {
    let names: Vec<String> = mods::list(instance_path).into_iter().map(|m| m.name).collect();
    mods::set_enabled(instance_path, &[])?;
    let mut rec = load_record(instance_path);
    if rec.risk_accepted || record_path(instance_path).exists() || legacy_record_path(instance_path).exists() {
        rec.risk_accepted = false;
        save_record(instance_path, &rec)?;
    }
    Ok(names)
}

/// Lo que quedó después de instalar un mod.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Installed {
    pub info: TmodInfo,
    /// Mods que pide (`modReferences`) y no están en la carpeta.
    pub missing: Vec<String>,
    /// Se activó en `enabled.json` (no si es solo de cliente o le falta algo).
    pub enabled: bool,
}

/// Copia a la carpeta de mods el `.tmod` que sirve de lo que bajó SteamCMD
/// (`item_dir`), sin dejarlo a medias (temporal + renombrar). `replace`:
/// si ya existe ese mod, ¿se reemplaza? `enable`: activarlo si sirve (al
/// actualizar no: se respeta lo que eligió el dueño). Devuelve qué es y qué le falta.
pub fn install_from_download(instance_path: &Path, item_dir: &Path, tml_version: &str, replace: bool, enable: bool) -> Result<Installed, String> {
    let src = pick_tmod(item_dir, tml_version)?;
    let info = read_tmod_info(&src)?;
    let file_stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if file_stem != info.name {
        return Err("The .tmod file name does not match the mod inside".into());
    }
    let dir = mods::mods_dir(instance_path);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = security::join_plain(&dir, &format!("{}.tmod", info.name))?;
    if dest.exists() && !replace {
        return Err("Stop the server first: this mod is already installed and in use".into());
    }
    let part = dir.join(format!("{}.tmod.part-{}", info.name, crate::download::unique_suffix()));
    fs::copy(&src, &part).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&part, &dest) {
        let _ = fs::remove_file(&part);
        return Err(format!("Cannot place the mod: {e}"));
    }
    let present = mods::list(instance_path);
    let missing: Vec<String> = info
        .references
        .iter()
        .filter(|r| !present.iter().any(|m| &m.name == *r))
        .cloned()
        .collect();
    let mut enabled = false;
    if enable && info.side != Side::Client && missing.is_empty() {
        let mut on: Vec<String> = present.iter().filter(|m| m.enabled).map(|m| m.name.clone()).collect();
        if !on.contains(&info.name) {
            on.push(info.name.clone());
        }
        mods::set_enabled(instance_path, &on)?;
        enabled = true;
    }
    Ok(Installed { info, missing, enabled })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn el_enlace_solo_de_workshop() {
        for (s, n) in [
            ("2563309347", 2563309347),
            (" 2563309347 ", 2563309347),
            ("https://steamcommunity.com/sharedfiles/filedetails/?id=2563309347", 2563309347),
            ("https://steamcommunity.com/workshop/filedetails/?id=2908170107", 2908170107),
            ("https://steamcommunity.com/sharedfiles/filedetails/?searchtext=&id=42#x", 42),
        ] {
            assert_eq!(parse_item_id(s), Some(n), "{s:?}");
        }
        for malo in [
            "",
            "0",
            "abc",
            "https://evil.com/sharedfiles/filedetails/?id=1",
            "https://steamcommunity.com.evil.com/sharedfiles/filedetails/?id=1",
            "https://steamcommunity.com/profiles/?id=1",
            "https://steamcommunity.com/sharedfiles/filedetails/?id=",
            "https://steamcommunity.com/sharedfiles/filedetails/?id=12a",
            "steamcommunity.com/sharedfiles/filedetails/?id=1",
            "99999999999999999999999",
        ] {
            assert_eq!(parse_item_id(malo), None, "{malo:?}");
        }
    }

    fn detalles(cambio: impl Fn(&mut serde_json::Value)) -> serde_json::Value {
        let mut d = serde_json::json!({
            "publishedfileid": "2563309347", "result": 1, "consumer_app_id": 1281930,
            "file_size": "5643106", "title": "Magic Storage", "time_updated": 1758515542,
            "subscriptions": 7387318, "banned": 0
        });
        cambio(&mut d);
        serde_json::json!({ "response": { "publishedfiledetails": [d] } })
    }

    #[test]
    fn los_datos_de_steam_se_validan() {
        let ok = parse_details(&detalles(|_| {}), 2563309347).unwrap();
        assert_eq!(ok.title, "Magic Storage");
        assert_eq!((ok.file_size, ok.subscriptions), (5643106, 7387318));
        assert_eq!(ok.id, "2563309347");

        assert!(parse_details(&detalles(|_| {}), 1).is_err(), "otro número");
        assert!(parse_details(&detalles(|d| d["result"] = 9.into()), 2563309347).is_err(), "no existe");
        assert!(parse_details(&detalles(|d| d["consumer_app_id"] = 105600.into()), 2563309347).is_err(), "Terraria sin tML");
        assert!(parse_details(&detalles(|d| d["banned"] = 1.into()), 2563309347).is_err(), "bloqueado");
        assert!(parse_details(&detalles(|d| d["file_size"] = (MAX_ITEM_SIZE + 1).into()), 2563309347).is_err(), "enorme");
        assert!(parse_details(&serde_json::json!({}), 1).is_err());
        let raro = parse_details(&detalles(|d| d["title"] = "a\u{0}b\nc".into()), 2563309347).unwrap();
        assert_eq!(raro.title, "abc", "sin caracteres de control");
    }

    #[test]
    fn dependencias_de_la_pagina() {
        let html = r#"<a href="https://steamcommunity.com/sharedfiles/filedetails/?id=111">no</a>
            <div class="requiredItemsContainer" id="RequiredItems">
              <a href="https://steamcommunity.com/workshop/filedetails/?id=2908170107" target="_blank"><div class="requiredItem">Serous</div></a>
              <a href="https://steamcommunity.com/workshop/filedetails/?id=2908170107">dup</a>
              <a href="https://steamcommunity.com/workshop/filedetails/?id=2563309347">yo</a>
            </div></div>
            <!-- created by -->
            <a href="https://steamcommunity.com/sharedfiles/filedetails/?id=222">despues</a>"#;
        assert_eq!(parse_required_items(html, 2563309347), vec![2908170107]);
        assert!(parse_required_items("<html>sin bloque ?id=5</html>", 1).is_empty());
    }

    // ── .tmod de prueba ──

    fn w_str(out: &mut Vec<u8>, s: &str) {
        let mut n = s.len();
        loop {
            let b = (n & 0x7f) as u8;
            n >>= 7;
            if n == 0 {
                out.push(b);
                break;
            }
            out.push(b | 0x80);
        }
        out.extend_from_slice(s.as_bytes());
    }

    pub(crate) fn info_bytes(refs: &[&str], side: Option<u8>) -> Vec<u8> {
        let mut i = Vec::new();
        if !refs.is_empty() {
            w_str(&mut i, "modReferences");
            for r in refs {
                w_str(&mut i, r);
            }
            w_str(&mut i, "");
        }
        w_str(&mut i, "author");
        w_str(&mut i, "Alguien");
        w_str(&mut i, "version");
        w_str(&mut i, "1.0");
        w_str(&mut i, "!hideCode");
        if let Some(s) = side {
            w_str(&mut i, "side");
            i.push(s);
        }
        w_str(&mut i, "buildVersion");
        w_str(&mut i, "2026.9.3.1");
        w_str(&mut i, "");
        i
    }

    /// Un `.tmod` con un archivo antes de `Info` (para probar el salto).
    pub(crate) fn tmod_bytes(name: &str, tml: &str, info: &[u8]) -> Vec<u8> {
        let mut t = b"TMOD".to_vec();
        w_str(&mut t, tml);
        t.extend_from_slice(&[0u8; 20 + 256 + 4]);
        w_str(&mut t, name);
        w_str(&mut t, "1.0");
        t.extend_from_slice(&2i32.to_le_bytes());
        let dll = b"MZ codigo que no se ejecuta";
        w_str(&mut t, &format!("{name}.dll"));
        t.extend_from_slice(&(dll.len() as i32).to_le_bytes());
        t.extend_from_slice(&(dll.len() as i32).to_le_bytes());
        w_str(&mut t, "Info");
        t.extend_from_slice(&(info.len() as i32).to_le_bytes());
        t.extend_from_slice(&(info.len() as i32).to_le_bytes());
        t.extend_from_slice(dll);
        t.extend_from_slice(info);
        t
    }

    pub(crate) fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("anvilcraft-workshop-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lee_la_cabecera_del_tmod() {
        let d = tmp("tmod");
        let p = d.join("MagicStorage.tmod");
        fs::write(&p, tmod_bytes("MagicStorage", "2025.7.3.0", &info_bytes(&["SerousCommonLib@1.0.6.2"], None))).unwrap();
        let i = read_tmod_info(&p).unwrap();
        assert_eq!(i.name, "MagicStorage");
        assert_eq!(i.tml_version, "2025.7.3.0");
        assert_eq!(i.side, Side::Both, "sin `side` = los dos lados");
        assert_eq!(i.references, vec!["SerousCommonLib".to_string()]);

        fs::write(&p, tmod_bytes("FancyHealthbar", "2026.7.3.0", &info_bytes(&[], Some(1)))).unwrap();
        assert_eq!(read_tmod_info(&p).unwrap().side, Side::Client);

        // Un Info que no se entiende: lado desconocido, no un error.
        let mut roto = info_bytes(&[], Some(1));
        roto.truncate(roto.len() - 5);
        fs::write(&p, tmod_bytes("X", "2026.7.3.0", &roto)).unwrap();
        assert_eq!(read_tmod_info(&p).unwrap().side, Side::Unknown);

        for malo in [b"NADA".to_vec(), b"TM".to_vec(), tmod_bytes("../x", "2026.7", &info_bytes(&[], None))] {
            fs::write(&p, malo).unwrap();
            assert!(read_tmod_info(&p).is_err());
        }
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn elige_la_carpeta_de_version() {
        let d = tmp("versiones");
        for v in ["2022.9", "2025.7", "2026.9", "2026.11", "1.4.4"] {
            fs::create_dir_all(d.join(v)).unwrap();
            fs::write(d.join(v).join("M.tmod"), v).unwrap();
        }
        let elegido = |tml: &str| pick_tmod(&d, tml).map(|p| p.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned());
        assert_eq!(elegido("2026.10.3.1").unwrap(), "2026.9", "la más alta que no pasa");
        assert_eq!(elegido("2026.11.1.0").unwrap(), "2026.11");
        assert_eq!(elegido("2025.8.0.0").unwrap(), "2025.7");
        assert!(elegido("2020.1.0.0").is_err(), "ninguna sirve y no hay .tmod suelto");
        assert!(pick_tmod(&d, "basura").is_err());

        let suelto = tmp("suelto");
        fs::write(suelto.join("M.tmod"), "x").unwrap();
        assert!(pick_tmod(&suelto, "2026.10.3.1").unwrap().ends_with("M.tmod"));
        fs::write(suelto.join("N.tmod"), "x").unwrap();
        assert!(pick_tmod(&suelto, "2026.10.3.1").is_err(), "dos .tmod: no se adivina");
        let _ = fs::remove_dir_all(d);
        let _ = fs::remove_dir_all(suelto);
    }

    fn bajada(nombre: &str, mod_name: &str, info: &[u8]) -> PathBuf {
        let item = tmp(nombre).join("item");
        fs::create_dir_all(item.join("2026.9")).unwrap();
        fs::write(item.join("2026.9").join(format!("{mod_name}.tmod")), tmod_bytes(mod_name, "2026.9.3.1", info)).unwrap();
        item
    }

    #[test]
    fn instalar_activa_solo_si_sirve() {
        let inst = tmp("instalar");
        // Le falta su librería: se copia pero no se activa.
        let ms = bajada("ms", "MagicStorage", &info_bytes(&["SerousCommonLib"], None));
        let r = install_from_download(&inst, &ms, "2026.10.3.1", true, true).unwrap();
        assert_eq!(r.missing, vec!["SerousCommonLib".to_string()]);
        assert!(!r.enabled);
        assert!(mods::mods_dir(&inst).join("MagicStorage.tmod").exists());

        // La librería: se activa.
        let lib = bajada("lib", "SerousCommonLib", &info_bytes(&[], None));
        assert!(install_from_download(&inst, &lib, "2026.10.3.1", true, true).unwrap().enabled);
        // Ahora sí: MagicStorage otra vez, ya no le falta nada.
        let r = install_from_download(&inst, &ms, "2026.10.3.1", true, true).unwrap();
        assert!(r.missing.is_empty() && r.enabled);
        assert_eq!(mods::list(&inst).iter().filter(|m| m.enabled).count(), 2);

        // Solo de cliente: se copia, no se activa.
        let cli = bajada("cli", "Fancy", &info_bytes(&[], Some(1)));
        let r = install_from_download(&inst, &cli, "2026.10.3.1", true, true).unwrap();
        assert_eq!(r.info.side, Side::Client);
        assert!(!r.enabled);

        // Actualizar (enable = false) no cambia lo elegido: el de cliente sigue apagado.
        assert!(!install_from_download(&inst, &cli, "2026.10.3.1", true, false).unwrap().enabled);
        set_off_and_update(&inst, &lib);

        // Ya instalado y sin permiso de reemplazar (server prendido): no se toca.
        assert!(install_from_download(&inst, &cli, "2026.10.3.1", false, true).is_err());

        // El nombre de adentro no coincide con el archivo: no se instala.
        let trampa = tmp("trampa").join("item");
        fs::create_dir_all(&trampa).unwrap();
        fs::write(trampa.join("Inocente.tmod"), tmod_bytes("Otro", "2026.9.3.1", &info_bytes(&[], None))).unwrap();
        assert!(install_from_download(&inst, &trampa, "2026.10.3.1", true, true).is_err());
        assert!(!mods::mods_dir(&inst).join("Otro.tmod").exists() && !mods::mods_dir(&inst).join("Inocente.tmod").exists());

        // Nombres internos que no son de mod: no se instalan.
        for (archivo, interno) in [("CON", "CON"), ("com1", "com1"), ("a_b", "a.b"), ("x", "1x")] {
            let raro = tmp("raro").join(archivo);
            fs::create_dir_all(&raro).unwrap();
            fs::write(raro.join(format!("{archivo}.tmod")), tmod_bytes(interno, "2026.9.3.1", &info_bytes(&[], None))).unwrap();
            assert!(install_from_download(&inst, &raro, "2026.10.3.1", true, true).is_err(), "{interno:?}");
        }

        // Nada de temporales sueltos.
        assert!(fs::read_dir(mods::mods_dir(&inst)).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains(".part-")));
        for n in ["instalar", "ms", "lib", "cli", "trampa", "raro"] {
            let _ = fs::remove_dir_all(std::env::temp_dir().join(format!("anvilcraft-workshop-{n}-{}", std::process::id())));
        }
    }

    /// Apagar un mod y actualizarlo: sigue apagado.
    fn set_off_and_update(inst: &Path, item: &Path) {
        let on: Vec<String> = mods::list(inst).into_iter().filter(|m| m.enabled && m.name != "SerousCommonLib").map(|m| m.name).collect();
        mods::set_enabled(inst, &on).unwrap();
        install_from_download(inst, item, "2026.10.3.1", true, false).unwrap();
        assert!(mods::list(inst).iter().any(|m| m.name == "SerousCommonLib" && !m.enabled), "actualizar no lo prende");
    }

    #[test]
    fn nombres_de_mod() {
        for ok in ["MagicStorage", "SerousCommonLib", "_x", "a1", "Console", "COM10", "LPTX"] {
            assert!(is_mod_name(ok), "{ok:?}");
        }
        for malo in ["", "1abc", "a b", "a.b", "a-b", "ñ", "CON", "nul", "Com1", "LPT9", &"a".repeat(65)] {
            assert!(!is_mod_name(malo), "{malo:?}");
        }
    }

    /// Un mod de Workshop no pisa a otro con el mismo nombre que vino de
    /// otro lado (a mano o de otro número).
    #[test]
    fn no_pisa_un_mod_ajeno() {
        let inst = tmp("ajeno");
        let mut rec = Record::default();
        assert!(!name_taken(&inst, &rec, "MagicStorage", 1), "no hay nada");
        fs::create_dir_all(mods::mods_dir(&inst)).unwrap();
        fs::write(mods::mods_dir(&inst).join("MagicStorage.tmod"), b"x").unwrap();
        assert!(name_taken(&inst, &rec, "MagicStorage", 1), "puesto a mano");
        rec.mods.insert("MagicStorage".into(), "1".into());
        assert!(!name_taken(&inst, &rec, "MagicStorage", 1), "mismo número: es actualizar");
        assert!(name_taken(&inst, &rec, "MagicStorage", 2), "otro número");
        let _ = fs::remove_dir_all(inst);
    }

    /// Lo que llega en un ZIP: los mods se quedan, apagados, y el riesgo se
    /// vuelve a pedir.
    #[test]
    fn lo_importado_llega_apagado() {
        let inst = tmp("importado");
        // Sin carpeta de mods: nada que avisar, pero queda un enabled.json vacío.
        assert!(quarantine_imported(&inst).unwrap().is_empty());
        assert_eq!(fs::read_to_string(mods::mods_dir(&inst).join("enabled.json")).unwrap().trim(), "[]");

        for n in ["Bueno", "Malo"] {
            fs::write(mods::mods_dir(&inst).join(format!("{n}.tmod")), b"x").unwrap();
        }
        mods::set_enabled(&inst, &["Bueno".into(), "Malo".into()]).unwrap();
        let mut rec = Record { risk_accepted: true, ..Record::default() };
        rec.mods.insert("Bueno".into(), "1".into());
        save_record(&inst, &rec).unwrap();

        assert_eq!(quarantine_imported(&inst).unwrap(), vec!["Bueno".to_string(), "Malo".to_string()]);
        assert!(mods::list(&inst).iter().all(|m| !m.enabled), "todos apagados");
        assert!(mods::mods_dir(&inst).join("Malo.tmod").exists(), "no se borra nada");
        let rec = load_record(&inst);
        assert!(!rec.risk_accepted, "el aviso se vuelve a pedir");
        assert_eq!(rec.mods.get("Bueno").map(String::as_str), Some("1"), "se sigue sabiendo de dónde vino");
        let _ = fs::remove_dir_all(inst);
    }

    #[test]
    fn el_registro_roto_es_vacio() {
        let inst = tmp("registro");
        assert_eq!(load_record(&inst), Record::default());
        let mut r = Record { risk_accepted: true, ..Default::default() };
        r.mods.insert("MagicStorage".into(), "2563309347".into());
        save_record(&inst, &r).unwrap();
        assert_eq!(load_record(&inst), r);
        fs::write(record_path(&inst), "{roto").unwrap();
        assert_eq!(load_record(&inst), Record::default());
        let _ = fs::remove_dir_all(inst);
    }

    fn escribir_viejo(inst: &Path, json: &str) -> PathBuf {
        let viejo = legacy_record_path(inst);
        fs::create_dir_all(viejo.parent().unwrap()).unwrap();
        fs::write(&viejo, json).unwrap();
        viejo
    }

    #[test]
    fn lee_el_registro_con_el_nombre_viejo_y_lo_migra_al_guardar() {
        let inst = tmp("registro-viejo");
        let viejo = escribir_viejo(&inst, r#"{"risk_accepted":true,"mods":{"MagicStorage":"2563309347"}}"#);
        let r = load_record(&inst);
        assert!(r.risk_accepted);
        assert_eq!(r.mods.get("MagicStorage").map(String::as_str), Some("2563309347"));
        save_record(&inst, &r).unwrap();
        assert!(record_path(&inst).exists());
        assert!(!viejo.exists(), "no queda la copia vieja");
        assert_eq!(load_record(&inst), r);
        let _ = fs::remove_dir_all(inst);
    }

    #[test]
    fn el_registro_nuevo_le_gana_al_viejo() {
        let inst = tmp("registro-ambos");
        escribir_viejo(&inst, r#"{"risk_accepted":true}"#);
        save_record(&inst, &Record::default()).unwrap();
        escribir_viejo(&inst, r#"{"risk_accepted":true}"#);
        assert!(!load_record(&inst).risk_accepted);
        let _ = fs::remove_dir_all(inst);
    }

    #[test]
    fn un_zip_con_el_registro_viejo_vuelve_a_pedir_el_aviso() {
        let inst = tmp("registro-viejo-zip");
        let viejo = escribir_viejo(&inst, r#"{"risk_accepted":true,"mods":{"Bueno":"1"}}"#);
        quarantine_imported(&inst).unwrap();
        let rec = load_record(&inst);
        assert!(!rec.risk_accepted, "el aviso se vuelve a pedir");
        assert_eq!(rec.mods.get("Bueno").map(String::as_str), Some("1"));
        assert!(!viejo.exists());
        let _ = fs::remove_dir_all(inst);
    }
}
