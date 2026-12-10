//! Archivos de configuración propios de Minecraft dentro de `.minecraft/`:
//! `server.properties` y `eula.txt`. Sale de `commands/instance.rs` y de
//! `loaders/common.rs` (etapa 0.3 de `docs/MULTI_JUEGO.md`); el
//! comportamiento es el mismo.

use chrono::Local;
use std::fs;
use std::path::{Path, PathBuf};

/// `.minecraft/server.properties` de una instancia.
pub fn server_properties_path(instance_path: &Path) -> PathBuf {
    instance_path.join(".minecraft").join("server.properties")
}

/// Valor de `clave=` en un `server.properties`, sin espacios alrededor.
/// `None` si el archivo no existe o la clave no está.
pub fn read_property(path: &Path, key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let prefix = format!("{key}=");
    content
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .map(|v| v.trim().to_string())
}

/// Escribe el puerto en `server-port` y `query.port`. Si el archivo no
/// existe, lo crea solo con esas dos líneas; si existe, cambia esas claves
/// (o las agrega al final) y conserva todo lo demás.
pub fn sync_server_properties(path: &Path, port: u16) -> Result<(), String> {
    if !path.exists() {
        fs::write(path, format!("server-port={}\nquery.port={}\n", port, port))
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();
    let mut found_port = false;
    let mut found_query = false;

    for line in lines.iter_mut() {
        if line.trim().starts_with("server-port=") {
            *line = format!("server-port={}", port);
            found_port = true;
        } else if line.trim().starts_with("query.port=") {
            *line = format!("query.port={}", port);
            found_query = true;
        }
    }

    if !found_port {
        lines.push(format!("server-port={}", port));
    }
    if !found_query {
        lines.push(format!("query.port={}", port));
    }

    fs::write(path, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    Ok(())
}

/// Write `eula.txt` (or skip if `accept` is false). Shared by every loader.
pub fn write_eula_txt(path: PathBuf, accept: bool) -> Result<(), String> {
    if !accept {
        return Ok(());
    }
    let timestamp = Local::now().format("%a %b %d %H:%M:%S %Z %Y").to_string();
    let content = format!(
        "#By changing the setting below to TRUE you are indicating your agreement to our EULA (https://aka.ms/MinecraftEULA).\n#{}\neula=true",
        timestamp
    );

    if let Some(parent) = path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }

    fs::write(path, content).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carpeta(nombre: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("anvilcraft-props-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sin_archivo_crea_solo_los_puertos() {
        let dir = carpeta("nuevo");
        let p = dir.join("server.properties");
        sync_server_properties(&p, 25570).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "server-port=25570\nquery.port=25570\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cambia_los_puertos_y_conserva_lo_demas() {
        let dir = carpeta("cambia");
        let p = dir.join("server.properties");
        fs::write(&p, "#comentario\nmotd=Hola\nserver-port=25565\nwhite-list=true\nquery.port=25565\n").unwrap();
        sync_server_properties(&p, 25600).unwrap();
        assert_eq!(
            fs::read_to_string(&p).unwrap(),
            "#comentario\nmotd=Hola\nserver-port=25600\nwhite-list=true\nquery.port=25600\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn agrega_al_final_las_claves_que_faltan() {
        let dir = carpeta("agrega");
        let p = dir.join("server.properties");
        fs::write(&p, "motd=Hola\n").unwrap();
        sync_server_properties(&p, 25601).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "motd=Hola\nserver-port=25601\nquery.port=25601\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lee_propiedades() {
        let dir = carpeta("lee");
        let p = dir.join("server.properties");
        fs::write(&p, "max-players=12 \nserver-port=25570\nmotd=a=b\n").unwrap();
        assert_eq!(read_property(&p, "max-players").as_deref(), Some("12"));
        assert_eq!(read_property(&p, "server-port").as_deref(), Some("25570"));
        assert_eq!(read_property(&p, "motd").as_deref(), Some("a=b"));
        assert_eq!(read_property(&p, "players"), None, "no confunde prefijos");
        assert_eq!(read_property(&dir.join("no-existe"), "server-port"), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn eula_solo_se_escribe_si_se_acepta() {
        let dir = carpeta("eula");
        let p = dir.join("sub").join("eula.txt");
        write_eula_txt(p.clone(), false).unwrap();
        assert!(!p.exists());
        write_eula_txt(p.clone(), true).unwrap();
        let txt = fs::read_to_string(&p).unwrap();
        assert!(txt.ends_with("eula=true"), "{txt}");
        assert!(txt.contains("https://aka.ms/MinecraftEULA"));
        let _ = fs::remove_dir_all(&dir);
    }
}
