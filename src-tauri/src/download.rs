//! Descargas **verificadas** y extracción **segura** de zips (y `.tar.gz`), genéricas
//! (sin Tauri, se prueban sin la app). Los módulos también pueden usarlas
//! (`modules/mod.rs`, regla 2). Las usan las descargas de Java
//! (`commands/java.rs`).
//!
//! Reglas (las mismas de `games/terraria/install.rs`):
//! - Se descarga a un temporal y solo se renombra si tamaño y SHA-256
//!   coinciden; si no, se borra y **no se usa**.
//! - Se corta si el servidor manda más bytes de los anunciados.
//! - Al extraer se revisan **todas** las entradas antes de escribir nada:
//!   nada fuera de la carpeta destino, nada de enlaces, límite de entradas y
//!   de tamaño (zip bomb). Se extrae en una carpeta temporal y se renombra al
//!   final: nunca queda una instalación a medias.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use sha2::{Digest, Sha256};

/// Lo que se espera de una descarga: de dónde, cuánto pesa y su SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub url: String,
    pub size: u64,
    /// Cuánto puede diferir el tamaño real de `size` (0 = exacto). Azul
    /// publica el tamaño redondeado a la centena; Adoptium, exacto. El
    /// SHA-256 siempre es exacto: es lo que decide.
    pub size_tolerance: u64,
    /// SHA-256 en hex minúsculas (64 caracteres). Usar [`parse_sha256`].
    pub sha256: String,
}

/// Límites al extraer un zip.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_entries: usize,
    pub max_unpacked: u64,
}

/// Valida un SHA-256 en hex (64 caracteres) y lo deja en minúsculas.
pub fn parse_sha256(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(s.to_ascii_lowercase())
    } else {
        Err("Invalid SHA-256 checksum".into())
    }
}

/// SHA-256 de un archivo, en hex minúsculas.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

impl Expected {
    /// Lo máximo que se acepta bajar.
    pub fn max_size(&self) -> u64 {
        self.size.saturating_add(self.size_tolerance)
    }
}

/// El archivo es el esperado: SHA-256 exacto y tamaño dentro de la tolerancia.
pub fn is_verified(path: &Path, e: &Expected) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len().abs_diff(e.size) <= e.size_tolerance)
        && sha256_file(path).is_ok_and(|h| h.eq_ignore_ascii_case(&e.sha256))
}

/// Nombre único para temporales: dos descargas a la vez no se pisan.
pub fn unique_suffix() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{nanos}", std::process::id())
}

/// Descarga `e` a `dest` verificando tamaño y SHA-256. Escribe en un
/// temporal y solo lo renombra a `dest` si todo coincide; si no, lo borra.
/// `progress(bajado, total)`.
pub async fn download_verified(
    client: &reqwest::Client,
    e: &Expected,
    dest: &Path,
    progress: &mut (dyn FnMut(u64, u64) + Send),
) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    }
    let part = dest.with_extension(format!("part-{}", unique_suffix()));
    let result = async {
        let resp = client
            .get(&e.url)
            .send()
            .await
            .map_err(|err| format!("Download failed: {err}"))?;
        if !resp.status().is_success() {
            return Err(format!("Download failed: HTTP {}", resp.status()));
        }
        if resp.content_length().is_some_and(|n| n > e.max_size()) {
            return Err("Download is larger than expected".into());
        }
        let mut file = fs::File::create(&part).map_err(|err| err.to_string())?;
        let mut stream = resp.bytes_stream();
        let mut got: u64 = 0;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|err| format!("Download failed: {err}"))?;
            got += chunk.len() as u64;
            if got > e.max_size() {
                return Err("Download is larger than expected".into());
            }
            file.write_all(&chunk).map_err(|err| err.to_string())?;
            progress(got, e.size);
        }
        file.flush().map_err(|err| err.to_string())?;
        drop(file);
        if !is_verified(&part, e) {
            return Err("Download failed verification (size or SHA-256 does not match): not used".into());
        }
        fs::rename(&part, dest).map_err(|err| err.to_string())
    }
    .await;
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

/// Cada parte del nombre de la entrada es un nombre de archivo simple
/// (sin `..`, `:`, raíz, unidad...). Más estricto que `enclosed_name`.
fn entry_name_is_plain(name: &str) -> bool {
    // Una carpeta termina en "/".
    let name = name.strip_suffix('/').unwrap_or(name);
    !name.is_empty() && name.split(['/', '\\']).all(crate::security::is_plain_file_name)
}

/// Extrae `zip_path` dentro de `out`. Rechaza el zip entero (sin escribir
/// nada) si una entrada saldría de `out`, es un enlace, hay demasiadas o
/// descomprimido pasa el límite.
pub fn extract_safe(zip_path: &Path, out: &Path, limits: Limits) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip: {e}"))?;
    if archive.len() > limits.max_entries {
        return Err("Zip has too many entries".into());
    }
    // Primera pasada: revisar todo antes de escribir nada.
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.enclosed_name().is_none() || !entry_name_is_plain(entry.name()) {
            return Err(format!("Unsafe path in zip: {:?}", entry.name()));
        }
        if entry.is_symlink() {
            return Err(format!("Link in zip not allowed: {:?}", entry.name()));
        }
        total = total.saturating_add(entry.size());
        if total > limits.max_unpacked {
            return Err("Zip is too large once unpacked".into());
        }
    }
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    // Segunda pasada: escribir, contando lo escrito de verdad (el zip puede
    // mentir sobre los tamaños).
    let mut written: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(format!("Unsafe path in zip: {:?}", entry.name()));
        };
        let target = out.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut f = fs::File::create(&target).map_err(|e| e.to_string())?;
        let room = limits.max_unpacked - written;
        let n = std::io::copy(&mut (&mut entry).take(room + 1), &mut f).map_err(|e| e.to_string())?;
        if n > room {
            return Err("Zip is too large once unpacked".into());
        }
        written += n;
    }
    Ok(())
}

/// Extrae `path` (zip o `.tar.gz`, según la extensión) dentro de `out`, con
/// las defensas de [`extract_safe`] / [`extract_safe_targz`].
pub fn extract_archive(path: &Path, out: &Path, limits: Limits) -> Result<(), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        extract_safe_targz(path, out, limits)
    } else {
        extract_safe(path, out, limits)
    }
}

/// Nombre de una entrada de tar, sin el `./` inicial que ponen algunos
/// empaquetadores. `None` = la entrada es la raíz misma (`./`).
fn tar_entry_name<R: Read>(entry: &tar::Entry<R>) -> Result<Option<String>, String> {
    let raw = String::from_utf8(entry.path_bytes().into_owned())
        .map_err(|_| "Non UTF-8 name in archive".to_string())?;
    let mut name = raw.as_str();
    while let Some(rest) = name.strip_prefix("./") {
        name = rest;
    }
    if name.is_empty() || name == "." {
        return Ok(None);
    }
    if !entry_name_is_plain(name) {
        return Err(format!("Unsafe path in archive: {raw:?}"));
    }
    Ok(Some(name.trim_end_matches('/').to_string()))
}

/// Un enlace simbólico `entry -> target` solo se acepta si `target` es
/// relativo y, resuelto desde la carpeta de `entry`, queda **dentro** de la
/// carpeta de destino.
fn link_stays_inside(entry: &str, target: &str) -> bool {
    if target.is_empty() || target.starts_with('/') || target.contains('\\') || target.contains(':') {
        return false;
    }
    let mut depth: Vec<&str> = entry.split('/').collect();
    depth.pop(); // el propio enlace
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if depth.pop().is_none() {
                    return false;
                }
            }
            p if crate::security::is_plain_file_name(p) => depth.push(p),
            _ => return false,
        }
    }
    true
}

/// Extrae un `.tar.gz` dentro de `out`, con las mismas reglas que
/// [`extract_safe`]: se revisa **todo** antes de escribir (nada fuera de
/// `out`, límite de entradas y de tamaño contando lo escrito de verdad).
///
/// Diferencias con el zip, porque los Java de Linux/macOS las necesitan:
/// - Enlaces simbólicos: solo si apuntan **dentro** de `out` (los JRE los
///   traen en `legal/`). En Windows no se crean.
/// - Permisos: se conserva el bit de ejecución (`bin/java`), nunca
///   setuid/setgid/sticky.
/// - Enlaces duros, dispositivos y demás tipos especiales: se rechaza todo.
pub fn extract_safe_targz(path: &Path, out: &Path, limits: Limits) -> Result<(), String> {
    use tar::EntryType;
    let open = || -> Result<tar::Archive<flate2::read::GzDecoder<fs::File>>, String> {
        let f = fs::File::open(path).map_err(|e| e.to_string())?;
        Ok(tar::Archive::new(flate2::read::GzDecoder::new(f)))
    };
    let bad = |e: std::io::Error| format!("Invalid tar.gz: {e}");

    // Primera pasada: revisar todo antes de escribir nada.
    let mut archive = open()?;
    let (mut count, mut total) = (0usize, 0u64);
    for entry in archive.entries().map_err(bad)? {
        let entry = entry.map_err(bad)?;
        let kind = entry.header().entry_type();
        if matches!(kind, EntryType::XGlobalHeader | EntryType::XHeader) {
            continue;
        }
        count += 1;
        if count > limits.max_entries {
            return Err("Archive has too many entries".into());
        }
        let Some(name) = tar_entry_name(&entry)? else { continue };
        match kind {
            EntryType::Regular | EntryType::Continuous | EntryType::Directory => {}
            EntryType::Symlink => {
                let target = entry
                    .link_name_bytes()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default();
                if !link_stays_inside(&name, &target) {
                    return Err(format!("Link in archive points outside: {name:?}"));
                }
            }
            other => return Err(format!("Entry type not allowed in archive: {other:?} ({name:?})")),
        }
        total = total.saturating_add(entry.header().size().map_err(bad)?);
        if total > limits.max_unpacked {
            return Err("Archive is too large once unpacked".into());
        }
    }

    // Segunda pasada: escribir.
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut archive = open()?;
    let mut written: u64 = 0;
    for entry in archive.entries().map_err(bad)? {
        let mut entry = entry.map_err(bad)?;
        let kind = entry.header().entry_type();
        if matches!(kind, EntryType::XGlobalHeader | EntryType::XHeader) {
            continue;
        }
        let Some(name) = tar_entry_name(&entry)? else { continue };
        let target = out.join(&name);
        match kind {
            EntryType::Directory => {
                fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            }
            EntryType::Symlink => {
                let link = entry
                    .link_name_bytes()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default();
                // Se vuelve a comprobar: el archivo pudo cambiar entre pasadas.
                if !link_stays_inside(&name, &link) {
                    return Err(format!("Link in archive points outside: {name:?}"));
                }
                #[cfg(unix)]
                {
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let _ = fs::remove_file(&target);
                    std::os::unix::fs::symlink(&link, &target).map_err(|e| e.to_string())?;
                }
            }
            EntryType::Regular | EntryType::Continuous => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut f = fs::File::create(&target).map_err(|e| e.to_string())?;
                let room = limits.max_unpacked - written;
                let n = std::io::copy(&mut (&mut entry).take(room + 1), &mut f).map_err(|e| e.to_string())?;
                if n > room {
                    return Err("Archive is too large once unpacked".into());
                }
                written += n;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mode = entry.header().mode().unwrap_or(0o644) & 0o777;
                    fs::set_permissions(&target, fs::Permissions::from_mode(mode)).map_err(|e| e.to_string())?;
                }
            }
            other => return Err(format!("Entry type not allowed in archive: {other:?} ({name:?})")),
        }
    }
    Ok(())
}

/// Extrae `zip_path` (zip o `.tar.gz`) en una carpeta temporal dentro de `work_dir`, comprueba
/// con `ok` que trae lo esperado y solo entonces reemplaza `final_dir`. Si
/// algo falla, `final_dir` queda como estaba y el temporal se borra.
pub fn install_dir_atomically(
    zip_path: &Path,
    work_dir: &Path,
    final_dir: &Path,
    limits: Limits,
    ok: impl Fn(&Path) -> bool,
) -> Result<(), String> {
    fs::create_dir_all(work_dir).map_err(|e| e.to_string())?;
    let tmp: PathBuf = work_dir.join(format!("extract-{}", unique_suffix()));
    let result = extract_archive(zip_path, &tmp, limits).and_then(|()| {
        if !ok(&tmp) {
            return Err("Zip does not have the expected layout".into());
        }
        if let Some(parent) = final_dir.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if final_dir.exists() {
            fs::remove_dir_all(final_dir).map_err(|e| format!("Cannot replace {}: {e}", final_dir.display()))?;
        }
        fs::rename(&tmp, final_dir).map_err(|e| e.to_string())
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    pub(crate) fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("anvilcraft-download-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Zip de prueba con (nombre, contenido). Escribe nombres crudos, incluso
    /// peligrosos, para probar las defensas.
    pub(crate) fn zip_con(path: &Path, entradas: &[(&str, &[u8])]) {
        let mut w = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (n, c) in entradas {
            if n.ends_with('/') {
                w.add_directory(*n, SimpleFileOptions::default()).unwrap();
            } else {
                w.start_file(*n, SimpleFileOptions::default()).unwrap();
                w.write_all(c).unwrap();
            }
        }
        w.finish().unwrap();
    }

    /// Una entrada de un `.tar.gz` de prueba. El nombre se escribe crudo en
    /// el encabezado (incluso `../x`), para probar las defensas.
    pub(crate) enum TarItem<'a> {
        File(&'a str, &'a [u8], u32),
        Dir(&'a str),
        Symlink(&'a str, &'a str),
        HardLink(&'a str, &'a str),
    }

    pub(crate) fn targz_con(path: &Path, items: &[TarItem]) {
        fn crudo(h: &mut tar::Header, campo: fn(&mut tar::GnuHeader) -> &mut [u8], valor: &str) {
            let dst = campo(h.as_gnu_mut().unwrap());
            dst.fill(0);
            dst[..valor.len()].copy_from_slice(valor.as_bytes());
        }
        let gz = flate2::write::GzEncoder::new(fs::File::create(path).unwrap(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        for it in items {
            let mut h = tar::Header::new_gnu();
            let (name, data): (&str, &[u8]) = match it {
                TarItem::File(n, c, mode) => {
                    h.set_entry_type(tar::EntryType::Regular);
                    h.set_mode(*mode);
                    (n, c)
                }
                TarItem::Dir(n) => {
                    h.set_entry_type(tar::EntryType::Directory);
                    h.set_mode(0o755);
                    (n, b"")
                }
                TarItem::Symlink(n, to) | TarItem::HardLink(n, to) => {
                    let kind = if matches!(it, TarItem::Symlink(..)) { tar::EntryType::Symlink } else { tar::EntryType::Link };
                    h.set_entry_type(kind);
                    h.set_mode(0o777);
                    crudo(&mut h, |g| &mut g.linkname, to);
                    (n, b"")
                }
            };
            crudo(&mut h, |g| &mut g.name, name);
            h.set_size(data.len() as u64);
            h.set_cksum();
            b.append(&h, data).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();
    }

    /// Servidor HTTP mínimo en 127.0.0.1 que responde `cuerpo` a cada
    /// pedido, anunciando `largo` como Content-Length (None = sin largo).
    pub(crate) fn servidor(cuerpo: Vec<u8>, largo: Option<usize>) -> String {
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
                let cab = match largo {
                    Some(n) => format!("Content-Length: {n}\r\n"),
                    None => String::new(),
                };
                let _ = write!(c, "HTTP/1.1 200 OK\r\n{cab}Connection: close\r\n\r\n");
                let _ = c.write_all(&cuerpo);
            }
        });
        url
    }

    pub(crate) fn sha(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    pub(crate) fn sin_restos(dir: &Path) -> bool {
        !dir.read_dir().unwrap().flatten().any(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.contains("part-") || n.starts_with("extract-")
        })
    }

    const LIM: Limits = Limits { max_entries: 100, max_unpacked: 1_000 };

    // SHA-256 de "hola".
    const HOLA_256: &str = "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79";

    #[test]
    fn parse_sha256_valida_formato() {
        assert_eq!(parse_sha256(&HOLA_256.to_uppercase()).unwrap(), HOLA_256);
        assert_eq!(parse_sha256(&format!(" {HOLA_256}\n")).unwrap(), HOLA_256);
        for malo in ["", "abc", &HOLA_256[..63], &format!("{HOLA_256}0"), &HOLA_256.replace('b', "g")] {
            assert!(parse_sha256(malo).is_err(), "{malo:?}");
        }
    }

    #[test]
    fn verifica_tamano_y_hash() {
        let d = tmp("verifica");
        let f = d.join("x.zip");
        fs::write(&f, b"hola").unwrap();
        let bueno = Expected { url: String::new(), size: 4, sha256: HOLA_256.into(), size_tolerance: 0 };
        assert!(is_verified(&f, &bueno));
        assert!(is_verified(&f, &Expected { sha256: HOLA_256.to_uppercase(), ..bueno.clone() }));
        assert!(!is_verified(&f, &Expected { size: 5, ..bueno.clone() }));
        assert!(!is_verified(&f, &Expected { sha256: sha(b"chau"), ..bueno.clone() }));
        assert!(!is_verified(&d.join("no-existe.zip"), &bueno));
        // Con tolerancia: el tamaño puede diferir hasta ahí; el hash no.
        assert!(is_verified(&f, &Expected { size: 6, size_tolerance: 2, ..bueno.clone() }));
        assert!(is_verified(&f, &Expected { size: 2, size_tolerance: 2, ..bueno.clone() }));
        assert!(!is_verified(&f, &Expected { size: 7, size_tolerance: 2, ..bueno.clone() }));
        assert!(!is_verified(&f, &Expected { size: 1, size_tolerance: 2, ..bueno.clone() }));
        assert!(!is_verified(&f, &Expected { size: 4, size_tolerance: 2, sha256: sha(b"chau"), ..bueno.clone() }));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn descarga_local_verifica_y_no_deja_restos() {
        let d = tmp("descarga");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let client = reqwest::Client::new();
        let mut nada = |_: u64, _: u64| {};
        let url = servidor(b"hola".to_vec(), Some(4));
        let bueno = Expected { url: url.clone(), size: 4, sha256: HOLA_256.into(), size_tolerance: 0 };

        // 1. Correcto: queda el archivo, sin temporales, y avisó el avance.
        let dest = d.join("ok.zip");
        let mut avances = Vec::new();
        let mut anotar = |a: u64, t: u64| avances.push((a, t));
        rt.block_on(download_verified(&client, &bueno, &dest, &mut anotar)).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"hola");
        assert_eq!(avances.last(), Some(&(4, 4)));
        assert!(sin_restos(&d));

        // 2. Hash que no coincide: error, no queda ni el destino ni el temporal.
        let malo = Expected { sha256: sha(b"chau"), ..bueno.clone() };
        let dest = d.join("malo.zip");
        let e = rt.block_on(download_verified(&client, &malo, &dest, &mut nada)).unwrap_err();
        assert!(e.contains("failed verification"), "{e}");
        assert!(!dest.exists());
        assert!(sin_restos(&d));

        // 3. Tamaño anunciado mayor que el esperado: corta antes de bajar.
        let corto = Expected { size: 2, ..bueno.clone() };
        let dest = d.join("grande.zip");
        let e = rt.block_on(download_verified(&client, &corto, &dest, &mut nada)).unwrap_err();
        assert!(e.contains("larger than expected"), "{e}");
        assert!(!dest.exists());
        assert!(sin_restos(&d));

        // 4. Sin Content-Length y manda de más: corta mientras baja.
        let sin_largo = Expected { url: servidor(b"hola".to_vec(), None), size: 2, sha256: HOLA_256.into(), size_tolerance: 0 };
        let e = rt.block_on(download_verified(&client, &sin_largo, &dest, &mut nada)).unwrap_err();
        assert!(e.contains("larger than expected"), "{e}");
        assert!(!dest.exists());
        assert!(sin_restos(&d));

        // 4b. Anuncia de más aunque mande poco: se rechaza por el anuncio,
        // antes de bajar nada.
        let anuncia = Expected { url: servidor(b"hola".to_vec(), Some(100)), size: 4, sha256: HOLA_256.into(), size_tolerance: 0 };
        let e = rt.block_on(download_verified(&client, &anuncia, &dest, &mut nada)).unwrap_err();
        assert!(e.contains("larger than expected"), "{e}");
        assert!(!dest.exists());
        assert!(sin_restos(&d));

        // 4c. Con tolerancia: tamaño publicado redondeado (como Azul) pasa;
        // más allá de la tolerancia se corta.
        for (size, tol) in [(5, 1), (3, 1)] {
            let redondeado = Expected { size, size_tolerance: tol, ..bueno.clone() };
            let dest_r = d.join("redondeado.zip");
            let _ = fs::remove_file(&dest_r);
            rt.block_on(download_verified(&client, &redondeado, &dest_r, &mut nada)).unwrap();
            assert_eq!(fs::read(&dest_r).unwrap(), b"hola");
        }
        let sin_largo_tol = Expected { url: servidor(b"hola".to_vec(), None), size: 2, size_tolerance: 1, sha256: HOLA_256.into() };
        let e = rt.block_on(download_verified(&client, &sin_largo_tol, &dest, &mut nada)).unwrap_err();
        assert!(e.contains("larger than expected"), "{e}");
        assert!(sin_restos(&d));

        // 5. Manda de menos (tamaño distinto, mismo prefijo): no verifica.
        let menos = Expected { url: servidor(b"ho".to_vec(), None), size: 4, sha256: HOLA_256.into(), size_tolerance: 0 };
        let e = rt.block_on(download_verified(&client, &menos, &dest, &mut nada)).unwrap_err();
        assert!(e.contains("failed verification"), "{e}");
        assert!(!dest.exists());
        assert!(sin_restos(&d));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn nombres_de_entrada() {
        for bueno in ["a.txt", "jdk/bin/java.exe", "jdk/", "jdk/bin/"] {
            assert!(entry_name_is_plain(bueno), "{bueno:?}");
        }
        for malo in ["", "/", "../x", "a/../x", "a//b", "C:/x", "a/b:c", "/abs", "\\abs", "a\\..\\x", "./x"] {
            assert!(!entry_name_is_plain(malo), "{malo:?}");
        }
    }

    #[test]
    fn zip_slip_se_rechaza_sin_escribir_nada() {
        let d = tmp("slip");
        for malo in ["../fuera.txt", "..\\fuera.txt", "/abs.txt", "C:/Windows/x.txt", "a/../../fuera.txt", "a/b:ads"] {
            let z = d.join("malo.zip");
            zip_con(&z, &[("bueno.txt", b"ok"), (malo, b"mal")]);
            let out = d.join("out");
            let _ = fs::remove_dir_all(&out);
            assert!(extract_safe(&z, &out, LIM).is_err(), "{malo:?}");
            // Nada escrito: ni el archivo bueno (se revisa todo antes).
            assert!(!out.join("bueno.txt").exists(), "{malo:?}");
            assert!(!d.join("fuera.txt").exists(), "{malo:?}");
        }
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn enlaces_se_rechazan() {
        let d = tmp("enlace");
        let z = d.join("enlace.zip");
        let mut w = zip::ZipWriter::new(fs::File::create(&z).unwrap());
        w.start_file("bueno.txt", SimpleFileOptions::default()).unwrap();
        w.write_all(b"ok").unwrap();
        w.add_symlink("bin", "C:/Windows/System32", SimpleFileOptions::default()).unwrap();
        w.finish().unwrap();
        let out = d.join("out");
        let e = extract_safe(&z, &out, LIM).unwrap_err();
        assert!(e.contains("Link"), "{e}");
        assert!(!out.exists());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn limites_de_entradas_y_tamano() {
        let d = tmp("limites");
        let z = d.join("z.zip");
        zip_con(&z, &[("a", &[0u8; 600]), ("b", &[0u8; 600])]);
        let out = d.join("out");
        let e = extract_safe(&z, &out, LIM).unwrap_err();
        assert!(e.contains("too large"), "{e}");
        assert!(!out.exists());
        let e = extract_safe(&z, &out, Limits { max_entries: 1, max_unpacked: 10_000 }).unwrap_err();
        assert!(e.contains("too many"), "{e}");
        assert!(!out.exists());
        // Justo en el límite: pasa.
        extract_safe(&z, &out, Limits { max_entries: 2, max_unpacked: 1_200 }).unwrap();
        assert_eq!(fs::read(out.join("b")).unwrap().len(), 600);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn instala_de_forma_atomica() {
        let d = tmp("atomico");
        let work = d.join("work");
        let final_dir = d.join("java").join("21");
        let tiene_java = |p: &Path| p.join("jdk").join("bin").join("java.exe").is_file();

        // Instalación vieja que debe sobrevivir a un zip malo.
        fs::create_dir_all(final_dir.join("jdk/bin")).unwrap();
        fs::write(final_dir.join("jdk/bin/java.exe"), b"viejo").unwrap();

        // Zip sin java.exe: error, la vieja intacta, sin temporales.
        let z = d.join("sin.zip");
        zip_con(&z, &[("jdk/bin/otro.exe", b"x")]);
        assert!(install_dir_atomically(&z, &work, &final_dir, LIM, tiene_java).is_err());
        assert_eq!(fs::read(final_dir.join("jdk/bin/java.exe")).unwrap(), b"viejo");
        assert!(sin_restos(&work));

        // Zip peligroso: igual.
        let z = d.join("malo.zip");
        zip_con(&z, &[("jdk/bin/java.exe", b"x"), ("../fuera", b"x")]);
        assert!(install_dir_atomically(&z, &work, &final_dir, LIM, tiene_java).is_err());
        assert_eq!(fs::read(final_dir.join("jdk/bin/java.exe")).unwrap(), b"viejo");
        assert!(sin_restos(&work));

        // Zip bueno: reemplaza todo (lo viejo que no viene, desaparece).
        fs::write(final_dir.join("sobra.txt"), b"x").unwrap();
        let z = d.join("bueno.zip");
        zip_con(&z, &[("jdk/", b""), ("jdk/bin/java.exe", b"nuevo")]);
        install_dir_atomically(&z, &work, &final_dir, LIM, tiene_java).unwrap();
        assert_eq!(fs::read(final_dir.join("jdk/bin/java.exe")).unwrap(), b"nuevo");
        assert!(!final_dir.join("sobra.txt").exists());
        assert!(sin_restos(&work));
        let _ = fs::remove_dir_all(d);
    }

    // ── .tar.gz (Java de Linux y macOS) ─────────────────────────────

    const TLIM: Limits = Limits { max_entries: 100, max_unpacked: 1024 * 1024 };

    #[test]
    fn targz_extrae_archivos_carpetas_y_enlaces_internos() {
        use TarItem::*;
        let d = tmp("targz-ok");
        let a = d.join("jre.tar.gz");
        targz_con(&a, &[
            Dir("./"),
            Dir("./jdk-21-jre/"),
            File("./jdk-21-jre/bin/java", b"ELF", 0o4755), // setuid: se debe quitar
            File("jdk-21-jre/legal/java.base/LICENSE", b"GPL", 0o644),
            Symlink("jdk-21-jre/legal/java.xml/LICENSE", "../java.base/LICENSE"),
        ]);
        let out = d.join("out");
        extract_archive(&a, &out, TLIM).unwrap();
        assert_eq!(fs::read(out.join("jdk-21-jre/bin/java")).unwrap(), b"ELF");
        assert_eq!(fs::read(out.join("jdk-21-jre/legal/java.base/LICENSE")).unwrap(), b"GPL");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(out.join("jdk-21-jre/bin/java")).unwrap().permissions().mode() & 0o7777;
            assert_eq!(mode, 0o755, "bit de ejecución sí, setuid no");
            assert_eq!(fs::read(out.join("jdk-21-jre/legal/java.xml/LICENSE")).unwrap(), b"GPL");
        }
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn targz_rechaza_rutas_enlaces_y_tipos_peligrosos_sin_escribir_nada() {
        use TarItem::*;
        let d = tmp("targz-malo");
        let casos: Vec<(&str, Vec<TarItem>)> = vec![
            ("Unsafe path", vec![File("jdk/ok", b"x", 0o644), File("../fuera.txt", b"x", 0o644)]),
            ("Unsafe path", vec![File("/etc/passwd", b"x", 0o644)]),
            ("Unsafe path", vec![File("jdk/../../fuera", b"x", 0o644)]),
            ("Unsafe path", vec![File("C:/Windows/x", b"x", 0o644)]),
            ("points outside", vec![Symlink("jdk/l", "../../fuera")]),
            ("points outside", vec![Symlink("jdk/l", "/etc/passwd")]),
            ("points outside", vec![Symlink("l", "..")]),
            ("not allowed", vec![HardLink("jdk/h", "jdk/ok")]),
        ];
        for (i, (esperado, items)) in casos.into_iter().enumerate() {
            let a = d.join(format!("m{i}.tar.gz"));
            targz_con(&a, &items);
            let out = d.join(format!("out{i}"));
            let e = extract_safe_targz(&a, &out, TLIM).unwrap_err();
            assert!(e.contains(esperado), "caso {i}: {e}");
            assert!(!out.exists(), "caso {i}: no debe escribir nada");
        }
        assert!(!d.join("fuera.txt").exists());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn targz_respeta_los_limites() {
        use TarItem::*;
        let d = tmp("targz-limites");
        let a = d.join("muchos.tar.gz");
        let nombres: Vec<String> = (0..5).map(|i| format!("jdk/f{i}")).collect();
        let items: Vec<TarItem> = nombres.iter().map(|n| File(n, b"x", 0o644)).collect();
        targz_con(&a, &items);
        let pocas = Limits { max_entries: 3, max_unpacked: 1024 };
        assert!(extract_safe_targz(&a, &d.join("o1"), pocas).unwrap_err().contains("too many"));

        let grande = vec![0u8; 2048];
        let b = d.join("grande.tar.gz");
        targz_con(&b, &[File("jdk/big", &grande, 0o644)]);
        let chico = Limits { max_entries: 10, max_unpacked: 1024 };
        assert!(extract_safe_targz(&b, &d.join("o2"), chico).unwrap_err().contains("too large"));
        assert!(!d.join("o2").exists());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn link_stays_inside_casos() {
        assert!(link_stays_inside("a/b/l", "../c"));
        assert!(link_stays_inside("a/l", "./x/y"));
        assert!(!link_stays_inside("a/l", "../../x"));
        assert!(!link_stays_inside("l", "../x"));
        assert!(!link_stays_inside("a/l", "/abs"));
        assert!(!link_stays_inside("a/l", "C:x"));
        assert!(!link_stays_inside("a/l", "..\\x"));
        assert!(!link_stays_inside("a/l", ""));
    }

    #[test]
    fn install_dir_atomically_acepta_targz() {
        use TarItem::*;
        let d = tmp("targz-install");
        let a = d.join("jre.tar.gz");
        targz_con(&a, &[File("jdk-21-jre/bin/java", b"nuevo", 0o755)]);
        let (work, final_dir) = (d.join("work"), d.join("java").join("21"));
        install_dir_atomically(&a, &work, &final_dir, TLIM, |p| p.join("jdk-21-jre/bin/java").is_file()).unwrap();
        assert_eq!(fs::read(final_dir.join("jdk-21-jre/bin/java")).unwrap(), b"nuevo");
        assert!(sin_restos(&work));
        let _ = fs::remove_dir_all(d);
    }
}
