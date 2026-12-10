//! Versiones de Terraria y los mundos (etapa 5.2 de `docs/TERRARIA_TIPOS.md`).
//!
//! - Cada mundo (`.wld`) guarda al principio el número de la versión que lo
//!   escribió (326 = 1.4.5.8, 329 = 1.4.6.1). Un server **no abre** un mundo
//!   más nuevo: se queda esperando en un menú (§7.2). El panel lo revisa
//!   antes de arrancar y explica qué pasa.
//! - Cambiar de versión: solo **subir**, y siempre con una copia de los
//!   mundos antes (`backups/terraria-<versión>-<fecha>/`). Para volver se
//!   restaura una copia, que trae su versión.
//! - Nada de Tauri aquí: se prueba sin la app.

use std::fs;
use std::io::Read;
use std::path::Path;

use chrono::{DateTime, Utc};

use super::install::{official_release, OFFICIAL_RELEASES};

/// Carpeta de las copias, en la raíz de la instancia: fuera de `server/`,
/// así reinstalar el programa no la toca.
pub const BACKUPS_DIR: &str = "backups";
const BACKUP_PREFIX: &str = "terraria-";

/// La versión de Terraria que escribió este mundo (el entero del principio
/// del `.wld`), o `None` si el archivo no existe o no parece un mundo.
pub fn world_release(wld: &Path) -> Option<u32> {
    let mut head = [0u8; 11];
    fs::File::open(wld).ok()?.read_exact(&mut head).ok()?;
    // Después del número viene la firma de los archivos de Re-Logic.
    if &head[4..11] != b"relogic" {
        return None;
    }
    Some(u32::from_le_bytes([head[0], head[1], head[2], head[3]]))
}

/// Nombre legible de un número de mundo (para los mensajes).
pub fn release_name(world_release: u32) -> String {
    OFFICIAL_RELEASES
        .iter()
        .find(|r| r.world_release == world_release)
        .map(|r| r.version.to_string())
        .unwrap_or_else(|| format!("a newer version (world format {world_release})"))
}

/// ¿Puede un server de esa versión abrir este mundo? Un mundo que no existe
/// todavía (se va a crear) o que no se reconoce se deja pasar: el server ya
/// sabe qué hacer con eso. Uno **más nuevo** no: el server se colgaría.
pub fn check_world(wld: &Path, server_release: u32) -> Result<(), String> {
    match world_release(wld) {
        Some(r) if r > server_release => Err(format!(
            "The world \"{}\" was saved by Terraria {} and this server is Terraria {}: it cannot open it. Change the server to that version, or restore a backup of the world.",
            wld.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default(),
            release_name(r),
            release_name(server_release),
        )),
        _ => Ok(()),
    }
}

/// ¿Se puede pasar de `from` a `to`? Las dos tienen que estar en la lista y
/// `to` tiene que ser **más nueva**: un mundo guardado por una versión nueva
/// no abre en una vieja (§4, §7.2). Para volver: restaurar una copia.
pub fn check_upgrade(from: &str, to: &str) -> Result<(), String> {
    let to_r = official_release(to).ok_or_else(|| format!("Unsupported Terraria server version: {to:?}"))?;
    let Some(from_r) = official_release(from) else {
        // Una instancia con una versión que ya no está en la lista solo
        // puede ir a una de la lista que sea igual o más nueva que sus mundos;
        // eso lo revisa `check_world` al arrancar.
        return Ok(());
    };
    if to_r.world_release == from_r.world_release {
        return Err(format!("The server is already Terraria {to}"));
    }
    if to_r.world_release < from_r.world_release {
        return Err(format!(
            "Going back from Terraria {from} to {to} is blocked: worlds saved by {from} do not open in {to}. Restore a backup made before the upgrade instead."
        ));
    }
    Ok(())
}

/// Una copia de los mundos.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Backup {
    /// Nombre de la carpeta (`terraria-1.4.5.8-20261129-112233[-auto]`).
    pub name: String,
    /// La versión del server cuando se hizo la copia.
    pub version: String,
    /// Mundos que trae (`.wld`).
    pub worlds: usize,
    /// La hizo el panel solo, al detener el server (`docs/COPIAS_MUNDOS.md`).
    pub auto: bool,
}

/// Marca de las copias automáticas (al final del nombre).
const AUTO_SUFFIX: &str = "-auto";
/// Copias automáticas que se guardan por instancia (D-C3).
pub const AUTO_KEEP: usize = 10;

/// Copia `server/worlds/` (solo archivos, sin seguir enlaces) a
/// `backups/terraria-<versión>-<fecha>[-<n>]/`. Devuelve el nombre. Si no hay
/// mundos, igual crea la copia (vacía): así queda constancia de la versión.
pub fn backup_worlds(instance_path: &Path, version: &str, now: DateTime<Utc>) -> Result<String, String> {
    make_backup(instance_path, version, now, false)
}

/// Copia automática al detener el server (D-C2): solo si hay mundos y
/// cambiaron desde la última automática; después deja las `keep` más
/// nuevas. Las copias de versión o de mods no se cuentan ni se borran.
/// Devuelve el nombre de la copia, o `None` si no hizo falta.
pub fn auto_backup_worlds(instance_path: &Path, version: &str, now: DateTime<Utc>, keep: usize) -> Result<Option<String>, String> {
    let worlds = instance_path.join("server").join("worlds");
    let current = fingerprint(&worlds).map_err(|e| format!("Cannot read the worlds: {e}"))?;
    if !current.iter().any(|(n, _)| n.to_ascii_lowercase().ends_with(".wld")) {
        return Ok(None);
    }
    let autos: Vec<Backup> = list_backups(instance_path).into_iter().filter(|b| b.auto).collect();
    if let Some(last) = autos.first() {
        let last_dir = instance_path.join(BACKUPS_DIR).join(&last.name);
        if fingerprint(&last_dir).is_ok_and(|f| f == current) {
            return Ok(None);
        }
    }
    let name = make_backup(instance_path, version, now, true)?;
    // `autos` venía de la más nueva a la más vieja, sin la recién hecha.
    for old in autos.iter().skip(keep.saturating_sub(1)) {
        let _ = fs::remove_dir_all(instance_path.join(BACKUPS_DIR).join(&old.name));
    }
    Ok(Some(name))
}

/// Nombre y SHA-256 de cada archivo de una carpeta (sin subcarpetas ni
/// enlaces), ordenado: dos carpetas con lo mismo dan lo mismo.
fn fingerprint(dir: &Path) -> std::io::Result<Vec<(String, String)>> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut out = Vec::new();
    for e in entries {
        let e = e?;
        if fs::symlink_metadata(e.path())?.is_file() {
            let hash = crate::download::sha256_file(&e.path()).map_err(std::io::Error::other)?;
            out.push((e.file_name().to_string_lossy().into_owned(), hash));
        }
    }
    out.sort();
    Ok(out)
}

fn make_backup(instance_path: &Path, version: &str, now: DateTime<Utc>, auto: bool) -> Result<String, String> {
    // Solo números y puntos: el nombre de la carpeta sale de aquí.
    if version.is_empty() || !version.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
        return Err(format!("Invalid Terraria version for a backup: {version:?}"));
    }
    let backups = instance_path.join(BACKUPS_DIR);
    let base = format!("{BACKUP_PREFIX}{version}-{}", now.format("%Y%m%d-%H%M%S"));
    let suffix = if auto { AUTO_SUFFIX } else { "" };
    let mut name = format!("{base}{suffix}");
    let mut n = 1;
    while backups.join(&name).exists() {
        name = format!("{base}-{n}{suffix}");
        n += 1;
    }
    let dest = backups.join(&name);
    fs::create_dir_all(&dest).map_err(|e| format!("Cannot create backup folder: {e}"))?;
    let worlds = instance_path.join("server").join("worlds");
    if let Err(e) = copy_files(&worlds, &dest) {
        // Una copia a medias no sirve: se borra para no confundir.
        let _ = fs::remove_dir_all(&dest);
        return Err(format!("Cannot back up the worlds: {e}"));
    }
    Ok(name)
}

/// Las copias de la instancia, la más nueva primero.
pub fn list_backups(instance_path: &Path) -> Vec<Backup> {
    let Ok(entries) = fs::read_dir(instance_path.join(BACKUPS_DIR)) else {
        return Vec::new();
    };
    let mut out: Vec<Backup> = entries
        .flatten()
        .filter(|e| fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let version = backup_version(&name)?;
            let worlds = fs::read_dir(e.path())
                .map(|d| d.flatten().filter(|f| f.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("wld"))).count())
                .unwrap_or(0);
            let auto = name.ends_with(AUTO_SUFFIX);
            Some(Backup { name, version, worlds, auto })
        })
        .collect();
    // El nombre lleva la fecha: orden de texto = orden de fecha dentro de
    // una versión; se ordena por fecha primero.
    out.sort_by(|a, b| backup_stamp(&b.name).cmp(&backup_stamp(&a.name)));
    out
}

/// La versión que dice el nombre de una copia, si el nombre es de los que
/// hace el panel (`terraria-<versión>-<AAAAMMDD>-<HHMMSS>[-n][-auto]`).
pub fn backup_version(name: &str) -> Option<String> {
    let name = name.strip_suffix(AUTO_SUFFIX).unwrap_or(name);
    let rest = name.strip_prefix(BACKUP_PREFIX)?;
    let (version, stamp) = rest.split_once('-')?;
    let ok_version = !version.is_empty() && version.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    let mut parts = stamp.split('-');
    let ok_stamp = parts.next().is_some_and(|d| d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()))
        && parts.next().is_some_and(|t| t.len() == 6 && t.chars().all(|c| c.is_ascii_digit()))
        && parts.next().is_none_or(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        && parts.next().is_none();
    (ok_version && ok_stamp).then(|| version.to_string())
}

fn backup_stamp(name: &str) -> &str {
    let name = name.strip_suffix(AUTO_SUFFIX).unwrap_or(name);
    name.strip_prefix(BACKUP_PREFIX).and_then(|r| r.split_once('-')).map(|(_, s)| s).unwrap_or("")
}

/// Restaura la copia `name`: primero copia los mundos actuales (nada se
/// pierde), después deja en `server/worlds/` **solo** lo de la copia.
/// Devuelve la versión de la copia (la instancia tiene que pasar a esa) y
/// el nombre de la copia de seguridad de lo que había. `usable`: ¿esta
/// instancia puede usar una copia de esa versión? (el Oficial, cualquiera de
/// su lista; TShock y tModLoader, solo la suya).
pub fn restore_backup(
    instance_path: &Path,
    name: &str,
    current_version: &str,
    now: DateTime<Utc>,
    usable: impl Fn(&str) -> bool,
) -> Result<(String, String), String> {
    // El nombre viene de la interfaz: tiene que ser una copia de las que hace
    // el panel, sin rutas.
    let version = backup_version(name).ok_or("Invalid backup name")?;
    if !usable(&version) {
        return Err(format!("The backup is for Terraria {version}, which this server cannot use"));
    }
    let src = instance_path.join(BACKUPS_DIR).join(name);
    if !fs::symlink_metadata(&src).is_ok_and(|m| m.is_dir()) {
        return Err("Backup not found".into());
    }
    let safety = backup_worlds(instance_path, current_version, now)?;
    let worlds = instance_path.join("server").join("worlds");
    if worlds.exists() {
        fs::remove_dir_all(&worlds).map_err(|e| format!("Cannot clear the worlds folder: {e}"))?;
    }
    fs::create_dir_all(&worlds).map_err(|e| e.to_string())?;
    copy_files(&src, &worlds).map_err(|e| format!("Cannot restore the backup (the previous worlds are in {safety}): {e}"))?;
    Ok((version, safety))
}

/// Copia los archivos normales de `from` a `to` (sin subcarpetas ni enlaces:
/// en `worlds/` solo hay `.wld`, `.bak` y similares).
fn copy_files(from: &Path, to: &Path) -> std::io::Result<()> {
    let entries = match fs::read_dir(from) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for e in entries {
        let e = e?;
        if fs::symlink_metadata(e.path())?.is_file() {
            fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::path::PathBuf;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("anvilcraft-versiones-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Un `.wld` mínimo: número de versión + firma, como los de verdad.
    fn mundo(path: &Path, release: u32) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut b = release.to_le_bytes().to_vec();
        b.extend_from_slice(b"relogic\x02\x02\x00\x00\x00 resto del mundo");
        fs::write(path, b).unwrap();
    }

    fn oficial(v: &str) -> bool {
        official_release(v).is_some()
    }

    fn hora(s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 29, 11, 22, s).unwrap()
    }

    #[test]
    fn lee_la_version_del_mundo() {
        let d = tmp("leer");
        mundo(&d.join("a.wld"), 326);
        mundo(&d.join("b.wld"), 329);
        assert_eq!(world_release(&d.join("a.wld")), Some(326));
        assert_eq!(world_release(&d.join("b.wld")), Some(329));
        fs::write(d.join("raro.wld"), b"\x46\x01\x00\x00otracosa").unwrap();
        assert_eq!(world_release(&d.join("raro.wld")), None, "sin la firma no es un mundo");
        fs::write(d.join("corto.wld"), b"\x46\x01").unwrap();
        assert_eq!(world_release(&d.join("corto.wld")), None);
        assert_eq!(world_release(&d.join("no-existe.wld")), None);
        let _ = fs::remove_dir_all(d);
    }

    /// §7.2: un server no abre un mundo más nuevo (se colgaría en el menú).
    #[test]
    fn un_mundo_mas_nuevo_no_arranca() {
        let d = tmp("check");
        let w = d.join("Isla.wld");
        assert!(check_world(&w, 326).is_ok(), "sin mundo: se va a crear");
        mundo(&w, 326);
        assert!(check_world(&w, 326).is_ok());
        assert!(check_world(&w, 329).is_ok(), "subir: la versión nueva lo convierte");
        mundo(&w, 329);
        let e = check_world(&w, 326).unwrap_err();
        assert!(e.contains("1.4.6.1") && e.contains("1.4.5.8") && e.contains("Isla"), "{e}");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn solo_se_sube_de_version() {
        assert!(check_upgrade("1.4.5.8", "1.4.6.1").is_ok());
        assert!(check_upgrade("1.4.6.1", "1.4.5.8").unwrap_err().contains("blocked"));
        assert!(check_upgrade("1.4.6.1", "1.4.6.1").is_err());
        assert!(check_upgrade("1.4.5.8", "9.9.9").is_err(), "fuera de la lista");
        assert!(check_upgrade("1.4.5.8", "../x").is_err());
    }

    #[test]
    fn la_copia_guarda_los_mundos_y_su_version() {
        let d = tmp("copia");
        mundo(&d.join("server/worlds/Isla.wld"), 326);
        fs::write(d.join("server/worlds/Isla.wld.bak"), b"bak").unwrap();
        fs::create_dir_all(d.join("server/worlds/sub")).unwrap();
        let n = backup_worlds(&d, "1.4.5.8", hora(5)).unwrap();
        assert_eq!(n, "terraria-1.4.5.8-20261129-112205");
        let c = d.join(BACKUPS_DIR).join(&n);
        assert_eq!(world_release(&c.join("Isla.wld")), Some(326));
        assert_eq!(fs::read(c.join("Isla.wld.bak")).unwrap(), b"bak");
        assert!(!c.join("sub").exists(), "solo archivos");
        // Misma hora: no pisa la anterior.
        let n2 = backup_worlds(&d, "1.4.5.8", hora(5)).unwrap();
        assert_eq!(n2, format!("{n}-1"));
        // El original sigue ahí.
        assert_eq!(world_release(&d.join("server/worlds/Isla.wld")), Some(326));
        assert!(backup_worlds(&d, "../../x", hora(6)).is_err());
        let lista = list_backups(&d);
        assert_eq!(lista.len(), 2);
        assert!(lista.iter().all(|b| b.version == "1.4.5.8" && b.worlds == 1));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn la_lista_ignora_lo_que_no_hizo_el_panel() {
        let d = tmp("lista");
        for n in ["terraria-1.4.5.8-20261129-112205", "terraria-1.4.6.1-20261130-080000", "otra-cosa", "terraria-x-20261129-112205", "terraria-1.4.5.8-2026-11"] {
            fs::create_dir_all(d.join(BACKUPS_DIR).join(n)).unwrap();
        }
        fs::write(d.join(BACKUPS_DIR).join("terraria-1.4.5.8-20261129-112206"), b"archivo, no carpeta").unwrap();
        let lista: Vec<_> = list_backups(&d).into_iter().map(|b| b.name).collect();
        assert_eq!(lista, ["terraria-1.4.6.1-20261130-080000", "terraria-1.4.5.8-20261129-112205"], "la más nueva primero");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn restaurar_guarda_lo_actual_y_deja_solo_la_copia() {
        let d = tmp("restaurar");
        mundo(&d.join("server/worlds/Isla.wld"), 326);
        let copia = backup_worlds(&d, "1.4.5.8", hora(1)).unwrap();
        // Subió de versión: el mundo quedó en 329 y apareció otro.
        mundo(&d.join("server/worlds/Isla.wld"), 329);
        mundo(&d.join("server/worlds/Nuevo.wld"), 329);

        let (version, seguridad) = restore_backup(&d, &copia, "1.4.6.1", hora(2), oficial).unwrap();
        assert_eq!(version, "1.4.5.8");
        assert_eq!(world_release(&d.join("server/worlds/Isla.wld")), Some(326));
        assert!(!d.join("server/worlds/Nuevo.wld").exists(), "solo lo de la copia");
        // Lo que había no se perdió.
        let s = d.join(BACKUPS_DIR).join(&seguridad);
        assert!(seguridad.starts_with("terraria-1.4.6.1-"));
        assert_eq!(world_release(&s.join("Isla.wld")), Some(329));
        assert_eq!(world_release(&s.join("Nuevo.wld")), Some(329));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn restaurar_no_acepta_nombres_raros() {
        let d = tmp("restaurar-malo");
        mundo(&d.join("server/worlds/Isla.wld"), 329);
        fs::create_dir_all(d.join("fuera")).unwrap();
        for malo in ["../fuera", "..", "", "terraria-1.4.5.8-20261129-112205/../../fuera", "C:\\x", "terraria-9.9.9-20261129-112205"] {
            assert!(restore_backup(&d, malo, "1.4.6.1", hora(3), oficial).is_err(), "{malo:?}");
        }
        assert!(restore_backup(&d, "terraria-1.4.5.8-20261129-112205", "1.4.6.1", hora(3), oficial).is_err(), "no existe");
        // Nada cambió.
        assert_eq!(world_release(&d.join("server/worlds/Isla.wld")), Some(329));
        assert!(!d.join(BACKUPS_DIR).exists(), "sin copias de seguridad de más");
        let _ = fs::remove_dir_all(d);
    }

    /// Al detener: copia solo si hay mundos y cambiaron; guarda las `keep`
    /// automáticas más nuevas y no toca las de versión.
    #[test]
    fn copia_automatica_al_detener() {
        let d = tmp("auto");
        assert_eq!(auto_backup_worlds(&d, "1.4.4.9", hora(0), 3).unwrap(), None, "sin mundos");
        fs::create_dir_all(d.join("server/worlds")).unwrap();
        fs::write(d.join("server/worlds/solo.bak"), b"x").unwrap();
        assert_eq!(auto_backup_worlds(&d, "1.4.4.9", hora(0), 3).unwrap(), None, "sin .wld");

        mundo(&d.join("server/worlds/Isla.wld"), 279);
        fs::write(d.join("server/worlds/Isla.twld"), b"mods").unwrap();
        let manual = backup_worlds(&d, "1.4.4.9", hora(1)).unwrap();
        let a1 = auto_backup_worlds(&d, "1.4.4.9", hora(2), 3).unwrap().unwrap();
        assert_eq!(a1, "terraria-1.4.4.9-20261129-112202-auto");
        let c = d.join(BACKUPS_DIR).join(&a1);
        assert_eq!(fs::read(c.join("Isla.twld")).unwrap(), b"mods", "con el .twld de tModLoader");
        assert_eq!(auto_backup_worlds(&d, "1.4.4.9", hora(3), 3).unwrap(), None, "sin cambios no copia");

        // Cinco cambios más: quedan las 3 automáticas más nuevas y la manual.
        for s in 4..9 {
            fs::write(d.join("server/worlds/Isla.twld"), format!("cambio {s}")).unwrap();
            assert!(auto_backup_worlds(&d, "1.4.4.9", hora(s), 3).unwrap().is_some());
        }
        let lista = list_backups(&d);
        let autos: Vec<&str> = lista.iter().filter(|b| b.auto).map(|b| b.name.as_str()).collect();
        assert_eq!(autos, ["terraria-1.4.4.9-20261129-112208-auto", "terraria-1.4.4.9-20261129-112207-auto", "terraria-1.4.4.9-20261129-112206-auto"]);
        assert!(lista.iter().any(|b| b.name == manual && !b.auto), "la manual no se borra");
        assert!(lista.iter().all(|b| b.version == "1.4.4.9"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn nombres_de_copias_automaticas() {
        assert_eq!(backup_version("terraria-1.4.4.9-20261129-112202-auto").as_deref(), Some("1.4.4.9"));
        assert_eq!(backup_version("terraria-1.4.4.9-20261129-112202-1-auto").as_deref(), Some("1.4.4.9"));
        for malo in ["terraria-1.4.4.9-20261129-112202-auto-auto", "terraria-1.4.4.9-auto", "auto", "terraria-1.4.4.9-20261129-112202-autox"] {
            assert_eq!(backup_version(malo), None, "{malo:?}");
        }
    }

    /// TShock y tModLoader: solo copias de su propia versión.
    #[test]
    fn restaurar_solo_lo_que_sirve() {
        let d = tmp("restaurar-tml");
        mundo(&d.join("server/worlds/Isla.wld"), 279);
        let copia = auto_backup_worlds(&d, "1.4.4.9", hora(1), 10).unwrap().unwrap();
        mundo(&d.join("server/worlds/Isla.wld"), 280);
        let solo_la_suya = |v: &str| v == "1.4.4.9";
        assert!(restore_backup(&d, "terraria-1.4.6.1-20261129-112201", "1.4.4.9", hora(2), solo_la_suya).is_err());
        let (v, _) = restore_backup(&d, &copia, "1.4.4.9", hora(2), solo_la_suya).unwrap();
        assert_eq!(v, "1.4.4.9");
        assert_eq!(world_release(&d.join("server/worlds/Isla.wld")), Some(279));
        let _ = fs::remove_dir_all(d);
    }
}
