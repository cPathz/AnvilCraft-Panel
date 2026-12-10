//! Detecta la versión de Minecraft de un `.jar` o de una carpeta de
//! servidor. Sale de `commands/instance.rs` (etapa 0.3 de
//! `docs/MULTI_JUEGO.md`); el comportamiento es el mismo.

use std::fs;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

pub fn minecraft_version(path: &Path) -> Result<String, String> {
    let filename = path
        .file_name()
        .map_or("", |f| f.to_str().unwrap_or(""))
        .to_lowercase();

    if path.is_file() {
        // Try to read JAR
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;

        // 1. Try version.json
        let version_id = {
            if let Ok(mut version_file) = archive.by_name("version.json") {
                let mut content = String::new();
                let _ = version_file.read_to_string(&mut content);
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    json["id"]
                        .as_str()
                        .map(|s| s.to_string())
                        .or_else(|| json["name"].as_str().map(|s| s.to_string()))
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(v) = version_id {
            if filename.contains("-installer") {
                return Ok(format!("Forge/NeoForge Installer ({})", v));
            }
            return Ok(v);
        }

        // 2. Try patch.json (Fabric/Quilt)
        let patch_version = {
            if let Ok(mut patch_file) = archive.by_name("patch.json") {
                let mut content = String::new();
                let _ = patch_file.read_to_string(&mut content);
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    json["version"].as_str().map(|v| v.to_string())
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(v) = patch_version {
            return Ok(v);
        }

        // 3. Special case for Forge installer filename if internal search fails
        if filename.contains("forge-") || filename.contains("neoforge-") {
            if let Some(v) = filename.split('-').nth(1) {
                if v.chars().all(|c| c.is_ascii_digit() || c == '.') {
                    return Ok(v.to_string());
                }
            }
        }
    } else if path.is_dir() {
        let instance_json = path.join("instance.json");
        if instance_json.exists() {
            if let Ok(content) = fs::read_to_string(instance_json) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(version) = json["version"].as_str() {
                        return Ok(version.to_string());
                    }
                }
            }
        }

        let version_json = path.join("version.json");
        if version_json.exists() {
            if let Ok(content) = fs::read_to_string(version_json) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(id) = json["id"].as_str() {
                        return Ok(id.to_string());
                    }
                }
            }
        }
    }

    Err("Could not detect version automatically".to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    pub(crate) fn carpeta(nombre: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("anvilcraft-mc-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Arma un `.jar` (zip) con los archivos dados.
    pub(crate) fn jar(path: &Path, archivos: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (nombre, contenido) in archivos {
            z.start_file(*nombre, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(contenido.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn version_json_del_jar() {
        let dir = carpeta("detect-jar");
        let p = dir.join("server.jar");
        jar(&p, &[("version.json", r#"{"id":"26.3","name":"26.3"}"#)]);
        assert_eq!(minecraft_version(&p).unwrap(), "26.3");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn instalador_de_forge() {
        let dir = carpeta("detect-forge");
        let p = dir.join("forge-1.20.1-47.2.0-installer.jar");
        jar(&p, &[("version.json", r#"{"id":"1.20.1-forge-47.2.0"}"#)]);
        assert_eq!(minecraft_version(&p).unwrap(), "Forge/NeoForge Installer (1.20.1-forge-47.2.0)");
        // Sin version.json interno: sale del nombre del archivo.
        let q = dir.join("forge-1.19.2-x.jar");
        jar(&q, &[("otro.txt", "x")]);
        assert_eq!(minecraft_version(&q).unwrap(), "1.19.2");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn patch_json_de_fabric() {
        let dir = carpeta("detect-fabric");
        let p = dir.join("fabric.jar");
        jar(&p, &[("patch.json", r#"{"version":"1.21.1"}"#)]);
        assert_eq!(minecraft_version(&p).unwrap(), "1.21.1");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn carpeta_con_instance_json_o_version_json() {
        let dir = carpeta("detect-dir");
        fs::write(dir.join("version.json"), r#"{"id":"1.20.4"}"#).unwrap();
        assert_eq!(minecraft_version(&dir).unwrap(), "1.20.4");
        fs::write(dir.join("instance.json"), r#"{"version":"26.2"}"#).unwrap();
        assert_eq!(minecraft_version(&dir).unwrap(), "26.2", "instance.json gana");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sin_pistas_da_error() {
        let dir = carpeta("detect-nada");
        let p = dir.join("cosa.jar");
        jar(&p, &[("readme.txt", "x")]);
        assert!(minecraft_version(&p).is_err());
        assert!(minecraft_version(&dir.join("no-existe.jar")).is_err());
        assert!(minecraft_version(&dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
