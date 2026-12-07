//! Mods y plugins de una instancia de Minecraft (`.minecraft/mods` o
//! `.minecraft/plugins`): dónde están, qué es cada `.jar` y el caché del
//! escaneo. Sale de `commands/instance.rs` (etapa 0.3 de
//! `docs/MULTI_JUEGO.md`); el comportamiento es el mismo. Los commands de
//! Tauri siguen en `commands/instance.rs` y llaman a estas funciones.

use chrono::Utc;
use rayon::prelude::*;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::models::{Addon, AddonCache};

/// Sufijos con los que un addon queda desactivado.
pub const DISABLED_SUFFIXES: &[&str] = &[".disabled", ".bkp", ".bak", ".old", ".off"];

fn mods_dir(instance_path: &Path) -> PathBuf {
    instance_path.join(".minecraft").join("mods")
}

fn plugins_dir(instance_path: &Path) -> PathBuf {
    instance_path.join(".minecraft").join("plugins")
}

/// `"mods"`, `"plugins"` o `"none"`, según qué carpeta exista.
pub fn addons_kind(instance_path: &Path) -> &'static str {
    let mods = mods_dir(instance_path);
    let plugins = plugins_dir(instance_path);
    if mods.exists() && mods.is_dir() {
        "mods"
    } else if plugins.exists() && plugins.is_dir() {
        "plugins"
    } else {
        "none"
    }
}

/// La carpeta de addons: `mods/` si existe, si no `plugins/` (aunque no exista).
pub fn addons_dir(instance_path: &Path) -> PathBuf {
    let mods = mods_dir(instance_path);
    if mods.exists() {
        mods
    } else {
        plugins_dir(instance_path)
    }
}

/// Como `addons_dir`, pero si no hay ninguna de las dos crea `plugins/`.
pub fn addons_dir_or_create(instance_path: &Path) -> Result<PathBuf, String> {
    let dir = addons_dir(instance_path);
    if !dir.exists() {
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(dir)
}

/// Archivo del caché del escaneo de addons.
pub fn cache_path(instance_path: &Path) -> PathBuf {
    instance_path.join("addons_cache.json")
}

/// Nombre nuevo al activar o desactivar un addon.
pub fn toggled_name(file_name: &str, enabled: bool) -> String {
    let mut new_name = file_name.to_string();
    if enabled {
        // Remove any "off" suffix and ensure it ends with .jar
        for suffix in DISABLED_SUFFIXES {
            if new_name.ends_with(suffix) {
                new_name = new_name.replace(suffix, "");
            }
        }
        if !new_name.ends_with(".jar") {
            new_name.push_str(".jar");
        }
    } else if !new_name.ends_with(".disabled") {
        new_name.push_str(".disabled");
    }
    new_name
}

/// `version:` de un `plugin.yml` / `paper-plugin.yml` / `bungee.yml`.
/// YAML lee `version: 2.21` como **número**, no como texto; en ese caso se
/// toma el valor tal cual está escrito en la línea (así `2.10` no se vuelve
/// `2.1`).
fn yaml_version(yaml: &serde_yaml::Value, raw: &str) -> Option<String> {
    let value = yaml.get("version")?;
    if let Some(s) = value.as_str() {
        return Some(s.to_string());
    }
    if !(value.is_number() || value.is_bool()) {
        return None;
    }
    raw.lines()
        .find_map(|line| line.strip_prefix("version:"))
        .map(|v| v.split('#').next().unwrap_or("").trim().trim_matches(|c| c == '\'' || c == '"').to_string())
        .filter(|v| !v.is_empty())
}

/// Orden fijo de la lista: por nombre (sin distinguir mayúsculas) y, si
/// empatan, por archivo. Antes salían en el orden de la carpeta y el que se
/// activaba o desactivaba saltaba al final.
fn sort_addons(addons: &mut [Addon]) {
    addons.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.file_name.cmp(&b.file_name))
    });
}

/// Lee el nombre, versión, autor y plataforma de un `.jar` de addon.
pub fn extract_addon_metadata(path: &PathBuf) -> Option<Addon> {
    let file = fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let file_name = path.file_name()?.to_string_lossy().to_string();
    let metadata = fs::metadata(path).ok()?;
    let size = metadata.len();
    let last_modified = metadata.modified().ok()?
        .duration_since(std::time::UNIX_EPOCH).ok()?
        .as_secs() as i64;
    let enabled = !file_name.ends_with(".disabled") || file_name.ends_with(".bkp") || file_name.ends_with(".bak") || file_name.ends_with(".old") || file_name.ends_with(".off");

    let mut name = file_name.clone();
    let mut version = "Unknown".to_string();
    let mut author: Option<String> = None;
    let mut description: Option<String> = None;

    // 1. Check for fabric.mod.json (Fabric)
    if let Ok(mut fabric_file) = archive.by_name("fabric.mod.json") {
        let mut content = String::new();
        if fabric_file.read_to_string(&mut content).is_ok() {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(n) = json.get("name").and_then(|v| v.as_str()) { name = n.to_string(); }
                if let Some(v) = json.get("version").and_then(|v| v.as_str()) { version = v.to_string(); }
                author = json.get("authors").and_then(|v| v.as_array()).and_then(|a| a.get(0)).and_then(|v| {
                    if v.is_string() { v.as_str() } else { v.get("name").and_then(|n| n.as_str()) }
                }).map(|s| s.to_string());
                description = json.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());
                let platform = "Fabric".to_string();
                return Some(Addon { file_name, name, version, author, description, enabled, size, last_modified, platform });
            }
        }
    }

    // 2. Check for quilt.mod.json (Quilt)
    if let Ok(mut quilt_file) = archive.by_name("quilt.mod.json") {
        let mut content = String::new();
        if quilt_file.read_to_string(&mut content).is_ok() {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                let quat = json.get("quilt_loader").or(json.get("metadata"));
                if let Some(m) = quat {
                    if let Some(n) = m.get("name").and_then(|v| v.as_str()) { name = n.to_string(); }
                    if let Some(v) = m.get("version").and_then(|v| v.as_str()) { version = v.to_string(); }
                    author = m.get("contributors").and_then(|v| v.as_object()).and_then(|o| o.keys().next()).map(|s| s.to_string());
                    description = m.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());
                }
                let platform = "Quilt".to_string();
                return Some(Addon { file_name, name, version, author, description, enabled, size, last_modified, platform });
            }
        }
    }

    // 3. NeoForge (`neoforge.mods.toml`) y Forge 1.13+ (`mods.toml`)
    if let Some(m) = read_mods_toml(&mut archive) {
        return Some(Addon {
            file_name, name: m.name, version: m.version, author: m.author,
            description: m.description, enabled, size, last_modified, platform: m.platform,
        });
    }

    // 4. Check for mcmod.info (Legacy Forge)
    if let Ok(mut mcmod_file) = archive.by_name("mcmod.info") {
        let mut content = String::new();
        if mcmod_file.read_to_string(&mut content).is_ok() {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                let mod_obj = if json.is_array() { json.get(0) } else { json.get("modList").and_then(|l| l.get(0)).or(Some(&json)) };
                if let Some(m) = mod_obj {
                    if let Some(n) = m.get("name").and_then(|v| v.as_str()) { name = n.to_string(); }
                    if let Some(v) = m.get("version").and_then(|v| v.as_str()) { version = v.to_string(); }
                    author = m.get("authorList").and_then(|v| v.as_array()).and_then(|a| a.get(0)).and_then(|v| v.as_str()).map(|s| s.to_string());
                    description = m.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());
                }
                let platform = "Forge (Legacy)".to_string();
                return Some(Addon { file_name, name, version, author, description, enabled, size, last_modified, platform });
            }
        }
    }

    // 5. Check for paper-plugin.yml (Modern Paper)
    if let Ok(mut paper_file) = archive.by_name("paper-plugin.yml") {
        let mut content = String::new();
        if paper_file.read_to_string(&mut content).is_ok() {
            if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(&content) {
                if let Some(n) = yaml.get("name").and_then(|v| v.as_str()) { name = n.to_string(); }
                if let Some(v) = yaml_version(&yaml, &content) { version = v; }
                author = yaml.get("author").and_then(|v| v.as_str()).map(|s| s.to_string());
                description = yaml.get("description").and_then(|v| v.as_str()).map(|s: &str| s.to_string());
                let platform = "Paper".to_string();
                return Some(Addon { file_name, name, version, author, description, enabled, size, last_modified, platform });
            }
        }
    }

    // 6. Check for plugin.yml (Spigot/Bukkit)
    if let Ok(mut plugin_file) = archive.by_name("plugin.yml") {
        let mut content = String::new();
        if plugin_file.read_to_string(&mut content).is_ok() {
            if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(&content) {
                if let Some(n) = yaml.get("name").and_then(|v| v.as_str()) { name = n.to_string(); }
                if let Some(v) = yaml_version(&yaml, &content) { version = v; }
                author = yaml.get("author").and_then(|v| v.as_str()).map(|s| s.to_string());
                description = yaml.get("description").and_then(|v| v.as_str()).map(|s: &str| s.to_string());
                let platform = "Spigot".to_string();
                return Some(Addon { file_name, name, version, author, description, enabled, size, last_modified, platform });
            }
        }
    }

    // 7. Check for bungee.yml (BungeeCord)
    if let Ok(mut bungee_file) = archive.by_name("bungee.yml") {
        let mut content = String::new();
        if bungee_file.read_to_string(&mut content).is_ok() {
            if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(&content) {
                if let Some(n) = yaml.get("name").and_then(|v| v.as_str()) { name = n.to_string(); }
                if let Some(v) = yaml_version(&yaml, &content) { version = v; }
                author = yaml.get("author").and_then(|v| v.as_str()).map(|s| s.to_string());
                let platform = "Bungee".to_string();
                return Some(Addon { file_name, name, version, author, description, enabled, size, last_modified, platform });
            }
        }
    }

    // 8. Jar-in-jar: un `.jar` que solo trae otro mod adentro
    //    (p. ej. `mezz_config-...-standalone.jar`, la librería que pide JEI).
    if let Some(m) = read_jarjar(&mut archive) {
        return Some(Addon {
            file_name, name: m.name, version: m.version, author: m.author,
            description: m.description, enabled, size, last_modified, platform: m.platform,
        });
    }

    // 9. Check for velocity-plugin.json (Velocity)
    if let Ok(mut velocity_file) = archive.by_name("velocity-plugin.json") {
        let mut content = String::new();
        if velocity_file.read_to_string(&mut content).is_ok() {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(n) = json.get("name").and_then(|v| v.as_str()) { name = n.to_string(); }
                if let Some(v) = json.get("version").and_then(|v| v.as_str()) { version = v.to_string(); }
                author = json.get("authors").and_then(|v| v.as_array()).and_then(|a| a.get(0)).and_then(|v| v.as_str()).map(|s| s.to_string());
                description = json.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());
                let platform = "Velocity".to_string();
                return Some(Addon { file_name, name, version, author, description, enabled, size, last_modified, platform });
            }
        }
    }

    None
}

/// Datos de un mod leídos de su `mods.toml`.
struct ModToml {
    name: String,
    version: String,
    author: Option<String>,
    description: Option<String>,
    platform: String,
}

/// Lee `META-INF/neoforge.mods.toml` (NeoForge) o `META-INF/mods.toml`
/// (Forge 1.13+). Si la versión es un comodín de Gradle
/// (`${file.jarVersion}`), usa la `Implementation-Version` del manifiesto.
fn read_mods_toml<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>) -> Option<ModToml> {
    for (entry, platform) in [("META-INF/neoforge.mods.toml", "NeoForge"), ("META-INF/mods.toml", "Forge")] {
        let mut content = String::new();
        match archive.by_name(entry) {
            Ok(mut f) => {
                if f.read_to_string(&mut content).is_err() {
                    continue;
                }
            }
            Err(_) => continue,
        }
        let Ok(toml_val) = toml::from_str::<toml::Value>(&content) else { continue };
        let Some(m) = toml_val.get("mods").and_then(|v| v.as_array()).and_then(|a| a.first()) else { continue };
        let text = |k: &str| m.get(k).and_then(|v| v.as_str()).map(|s| s.trim().to_string());
        let name = text("displayName").or_else(|| text("modId"))?;
        let mut version = text("version").unwrap_or_else(|| "Unknown".into());
        if version.starts_with("${") {
            version = manifest_version(archive).unwrap_or_else(|| "Unknown".into());
        }
        return Some(ModToml {
            name,
            version,
            author: text("authors"),
            description: text("description"),
            platform: platform.into(),
        });
    }
    None
}

/// `Implementation-Version` de `META-INF/MANIFEST.MF`, si la hay.
fn manifest_version<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>) -> Option<String> {
    let mut content = String::new();
    archive.by_name("META-INF/MANIFEST.MF").ok()?.read_to_string(&mut content).ok()?;
    content
        .lines()
        .find_map(|l| l.strip_prefix("Implementation-Version:"))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Tope para leer un `.jar` interno en memoria (jar-in-jar).
const MAX_INNER_JAR: u64 = 64 * 1024 * 1024;

/// Si el `.jar` es un contenedor jar-in-jar (`META-INF/jarjar/metadata.json`),
/// lee los datos del primer mod que trae adentro. Solo un nivel, solo rutas
/// bajo `META-INF/jarjar/` y como mucho `MAX_INNER_JAR` bytes: no se extrae
/// nada a disco ni se ejecuta nada.
fn read_jarjar<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>) -> Option<ModToml> {
    let mut content = String::new();
    archive.by_name("META-INF/jarjar/metadata.json").ok()?.read_to_string(&mut content).ok()?;
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;
    for item in json.get("jars")?.as_array()? {
        let Some(path) = item.get("path").and_then(|v| v.as_str()) else { continue };
        if !path.starts_with("META-INF/jarjar/") || path.contains("..") || !path.ends_with(".jar") {
            continue;
        }
        let Ok(inner) = archive.by_name(path) else { continue };
        if inner.size() > MAX_INNER_JAR {
            continue;
        }
        let mut bytes = Vec::new();
        if inner.take(MAX_INNER_JAR + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_INNER_JAR {
            continue;
        }
        let Ok(mut inner_zip) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else { continue };
        if let Some(m) = read_mods_toml(&mut inner_zip) {
            return Some(m);
        }
    }
    None
}

/// Lista los addons de `target_dir`, usando el caché de `cache_path` para no
/// volver a abrir los `.jar` que no cambiaron (mismo nombre, tamaño y fecha).
pub fn scan_addons(
    target_dir: &Path,
    cache_path: &Path,
    force_scan: bool,
) -> Result<Vec<Addon>, String> {
    if !target_dir.exists() {
        return Ok(vec![]);
    }

    // 1. Load Cache
    let mut cache = if !force_scan && cache_path.exists() {
        let cache_content = fs::read_to_string(cache_path).map_err(|e| e.to_string())?;
        serde_json::from_str::<AddonCache>(&cache_content).unwrap_or(AddonCache { last_scan: 0, addons: vec![] })
    } else {
        AddonCache { last_scan: 0, addons: vec![] }
    };

    // 2. Scan Directory
    let mut files_to_scan = Vec::new();
    let mut current_addons = Vec::new();
    let mut cache_modified = false;

    for entry in fs::read_dir(target_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_file() {
            let file_name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            if file_name.ends_with(".jar") || file_name.ends_with(".disabled") || file_name.ends_with(".bkp") || file_name.ends_with(".bak") || file_name.ends_with(".old") || file_name.ends_with(".off") {
                let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
                let size = metadata.len();
                let last_modified = metadata.modified().map_err(|e| e.to_string())?
                    .duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?
                    .as_secs() as i64;

                // Check Cache
                if let Some(cached) = cache.addons.iter().find(|a| a.file_name == file_name && a.size == size && a.last_modified == last_modified) {
                    current_addons.push(cached.clone());
                } else {
                    files_to_scan.push(path.clone());
                    cache_modified = true;
                }
            }
        }
    }

    // 3. Parallel Scan for new/changed files
    if !files_to_scan.is_empty() {
        let new_addons: Vec<Addon> = files_to_scan.par_iter()
            .filter_map(extract_addon_metadata)
            .collect();
        current_addons.extend(new_addons);
        cache_modified = true;
    }

    sort_addons(&mut current_addons);

    // 4. Check for deletions
    if current_addons.len() != cache.addons.len() {
        cache_modified = true;
    }

    // 5. Update Cache File
    if cache_modified || force_scan {
        cache.addons = current_addons.clone();
        cache.last_scan = Utc::now().timestamp();
        let new_cache_json = serde_json::to_string_pretty(&cache).map_err(|e| e.to_string())?;
        fs::write(cache_path, new_cache_json).map_err(|e| e.to_string())?;
    }

    Ok(current_addons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::minecraft::detect::tests::{carpeta, jar};

    #[test]
    fn tipo_y_carpeta_de_addons() {
        let dir = carpeta("addons-tipo");
        assert_eq!(addons_kind(&dir), "none");
        assert_eq!(addons_dir(&dir), dir.join(".minecraft").join("plugins"));

        let creada = addons_dir_or_create(&dir).unwrap();
        assert_eq!(creada, dir.join(".minecraft").join("plugins"));
        assert!(creada.is_dir());
        assert_eq!(addons_kind(&dir), "plugins");

        fs::create_dir_all(dir.join(".minecraft").join("mods")).unwrap();
        assert_eq!(addons_kind(&dir), "mods", "mods gana sobre plugins");
        assert_eq!(addons_dir(&dir), dir.join(".minecraft").join("mods"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nombres_al_activar_y_desactivar() {
        assert_eq!(toggled_name("a.jar", false), "a.jar.disabled");
        assert_eq!(toggled_name("a.jar.disabled", false), "a.jar.disabled");
        assert_eq!(toggled_name("a.jar.disabled", true), "a.jar");
        assert_eq!(toggled_name("a.jar.bak", true), "a.jar");
        assert_eq!(toggled_name("a.off", true), "a.jar");
        assert_eq!(toggled_name("a.jar", true), "a.jar");
    }

    #[test]
    fn lee_mods_de_neoforge_y_jar_en_jar() {
        let dir = carpeta("addons-neoforge");
        // JEI para NeoForge: solo trae `neoforge.mods.toml`
        let jei = dir.join("jei.jar");
        jar(&jei, &[("META-INF/neoforge.mods.toml",
            "modLoader=\"javafml\"\n[[mods]]\nmodId=\"jei\"\nversion=\"31.24.0.132\"\ndisplayName=\"Just Enough Items\"\nauthors=\"mezz\"\n")]);
        let a = extract_addon_metadata(&jei).unwrap();
        assert_eq!((a.name.as_str(), a.version.as_str(), a.platform.as_str()), ("Just Enough Items", "31.24.0.132", "NeoForge"));
        assert_eq!(a.author.as_deref(), Some("mezz"));

        // Versión con comodín de Gradle: se toma del manifiesto
        let gradle = dir.join("gradle.jar");
        jar(&gradle, &[
            ("META-INF/neoforge.mods.toml", "[[mods]]\nmodId=\"x\"\nversion=\"${file.jarVersion}\"\n"),
            ("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\r\nImplementation-Version: 1.2.3\r\n"),
        ]);
        let g = extract_addon_metadata(&gradle).unwrap();
        assert_eq!((g.name.as_str(), g.version.as_str()), ("x", "1.2.3"));

        // `-standalone.jar`: el mod real viene adentro (jar-in-jar)
        let inner = dir.join("inner.jar");
        jar(&inner, &[("META-INF/neoforge.mods.toml",
            "[[mods]]\nmodId=\"mezz_config\"\nversion=\"0.7.1\"\ndisplayName=\"MezzConfig\"\n")]);
        let inner_bytes = fs::read(&inner).unwrap();
        let outer = dir.join("mezz_config-standalone.jar");
        {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(fs::File::create(&outer).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("META-INF/jarjar/metadata.json", o).unwrap();
            z.write_all(br#"{"jars":[{"path":"META-INF/jarjar/mezz_config-0.7.1.jar"}]}"#).unwrap();
            z.start_file("META-INF/jarjar/mezz_config-0.7.1.jar", o).unwrap();
            z.write_all(&inner_bytes).unwrap();
            z.finish().unwrap();
        }
        let m = extract_addon_metadata(&outer).unwrap();
        assert_eq!((m.name.as_str(), m.version.as_str(), m.platform.as_str()), ("MezzConfig", "0.7.1", "NeoForge"));

        // Un metadata.json que apunta fuera de `META-INF/jarjar/` no se sigue
        let malo = dir.join("malo.jar");
        jar(&malo, &[
            ("META-INF/jarjar/metadata.json", r#"{"jars":[{"path":"../otro.jar"}]}"#),
        ]);
        assert!(extract_addon_metadata(&malo).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lee_metadatos_de_plugin_y_de_mod() {
        let dir = carpeta("addons-meta");
        let p = dir.join("Essentials.jar");
        jar(&p, &[("plugin.yml", "name: Essentials\nversion: '2.21'\nauthor: ess\n")]);
        let a = extract_addon_metadata(&p).unwrap();
        assert_eq!((a.name.as_str(), a.version.as_str(), a.platform.as_str()), ("Essentials", "2.21", "Spigot"));
        assert_eq!(a.author.as_deref(), Some("ess"));
        assert!(a.enabled);

        let m = dir.join("sodium.jar.disabled");
        jar(&m, &[("fabric.mod.json", r#"{"name":"Sodium","version":"0.6","authors":[{"name":"jelly"}]}"#)]);
        let b = extract_addon_metadata(&m).unwrap();
        assert_eq!((b.name.as_str(), b.platform.as_str()), ("Sodium", "Fabric"));
        assert_eq!(b.author.as_deref(), Some("jelly"));
        assert!(!b.enabled);

        let x = dir.join("raro.jar");
        jar(&x, &[("readme.txt", "x")]);
        assert!(extract_addon_metadata(&x).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn version_numerica_sin_comillas_se_lee_tal_cual() {
        let dir = carpeta("addons-version");
        for (yml, esperado) in [
            ("name: A\nversion: 2.21\n", "2.21"),
            ("name: A\nversion: 2.10 # comentario\n", "2.10"),
            ("name: A\nversion: 7\n", "7"),
            ("name: A\nversion: \"1.0-SNAPSHOT\"\n", "1.0-SNAPSHOT"),
        ] {
            let p = dir.join("A.jar");
            jar(&p, &[("plugin.yml", yml)]);
            assert_eq!(extract_addon_metadata(&p).unwrap().version, esperado, "{yml:?}");
        }
        let p = dir.join("B.jar");
        jar(&p, &[("paper-plugin.yml", "name: B\nversion: 3.5\n")]);
        assert_eq!(extract_addon_metadata(&p).unwrap().version, "3.5");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_lista_sale_ordenada_por_nombre_aunque_se_desactive_uno() {
        let dir = carpeta("addons-orden");
        let plugins = dir.join("plugins");
        fs::create_dir_all(&plugins).unwrap();
        for n in ["zeta", "Alfa", "medio"] {
            jar(&plugins.join(format!("{n}.jar")), &[("plugin.yml", &format!("name: {n}\nversion: '1'\n"))]);
        }
        let cache = dir.join("addons_cache.json");
        let nombres = |v: Vec<Addon>| v.into_iter().map(|a| a.name).collect::<Vec<_>>();
        assert_eq!(nombres(scan_addons(&plugins, &cache, false).unwrap()), ["Alfa", "medio", "zeta"]);

        // Desactivar "Alfa" lo reescanea (archivo nuevo): antes saltaba al final.
        fs::rename(plugins.join("Alfa.jar"), plugins.join("Alfa.jar.disabled")).unwrap();
        assert_eq!(nombres(scan_addons(&plugins, &cache, false).unwrap()), ["Alfa", "medio", "zeta"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn escaneo_usa_y_actualiza_el_cache() {
        let dir = carpeta("addons-scan");
        let plugins = dir.join("plugins");
        fs::create_dir_all(&plugins).unwrap();
        jar(&plugins.join("A.jar"), &[("plugin.yml", "name: A\nversion: 1\n")]);
        fs::write(plugins.join("notas.txt"), "no es addon").unwrap();
        let cache = dir.join("addons_cache.json");

        let lista = scan_addons(&plugins, &cache, false).unwrap();
        assert_eq!(lista.len(), 1);
        assert!(cache.exists());

        // Con el caché, un archivo sin cambios no se vuelve a abrir: si el
        // caché dice otro nombre, se respeta.
        let txt = fs::read_to_string(&cache).unwrap().replace("\"name\": \"A\"", "\"name\": \"DelCache\"");
        fs::write(&cache, txt).unwrap();
        assert_eq!(scan_addons(&plugins, &cache, false).unwrap()[0].name, "DelCache");
        assert_eq!(scan_addons(&plugins, &cache, true).unwrap()[0].name, "A", "force_scan ignora el caché");

        assert!(scan_addons(&dir.join("no-existe"), &cache, false).unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
