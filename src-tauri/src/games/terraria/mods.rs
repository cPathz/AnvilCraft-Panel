//! Mods de tModLoader, sin gestor (etapa 5.3, decisión D-T6): el dueño pone
//! los `.tmod` a mano en `server/tml/Mods/` y el panel muestra la lista con
//! casillas. Lo que está activo va en `enabled.json` (una lista JSON con el
//! nombre de cada mod: el del archivo sin `.tmod`), que tModLoader lee al
//! arrancar. Bajar mods de Steam Workshop es la etapa 5.4.

use std::fs;
use std::path::{Path, PathBuf};

use crate::security;

/// Un mod que está en la carpeta.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TmlMod {
    /// El nombre del archivo sin `.tmod` (así lo nombra `enabled.json`).
    pub name: String,
    pub enabled: bool,
}

/// `server/tml/Mods`.
pub fn mods_dir(instance_path: &Path) -> PathBuf {
    instance_path.join("server").join(super::TML_SAVE_DIR).join("Mods")
}

fn enabled_json(instance_path: &Path) -> PathBuf {
    mods_dir(instance_path).join("enabled.json")
}

/// Los mods de la carpeta, por nombre. Un `enabled.json` que no se entiende
/// se trata como "ninguno activo" (al guardar se reescribe bien).
pub fn list(instance_path: &Path) -> Vec<TmlMod> {
    let enabled: Vec<String> = fs::read_to_string(enabled_json(instance_path))
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    let mut mods: Vec<TmlMod> = fs::read_dir(mods_dir(instance_path))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let file = e.file_name().into_string().ok()?;
            let name = mod_name(&file)?;
            Some(TmlMod { enabled: enabled.iter().any(|n| n == name), name: name.to_string() })
        })
        .collect();
    mods.sort_by_key(|m| m.name.to_lowercase());
    mods
}

/// El nombre de un archivo `.tmod`, si lo es y es un nombre simple.
fn mod_name(file: &str) -> Option<&str> {
    let name = file.strip_suffix(".tmod")?;
    (!name.is_empty() && security::is_plain_file_name(file)).then_some(name)
}

/// Guarda qué mods quedan activos. Solo acepta mods que **están** en la
/// carpeta: un nombre inventado no entra en `enabled.json`. Rige desde el
/// próximo arranque del server.
pub fn set_enabled(instance_path: &Path, names: &[String]) -> Result<(), String> {
    let present = list(instance_path);
    let mut out: Vec<&str> = Vec::new();
    for n in names {
        if !present.iter().any(|m| &m.name == n) {
            return Err(format!("Mod not found in the mods folder: {n:?}"));
        }
        if !out.contains(&n.as_str()) {
            out.push(n);
        }
    }
    let dir = mods_dir(instance_path);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    fs::write(enabled_json(instance_path), json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instancia(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("anvilcraft-tml-mods-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(mods_dir(&d)).unwrap();
        d
    }

    #[test]
    fn lista_los_tmod_y_marca_los_activos() {
        let d = instancia("lista");
        for f in ["CalamityMod.tmod", "bosschecklist.tmod", "notas.txt", ".tmod", "Otro.tmod.bak"] {
            fs::write(mods_dir(&d).join(f), "x").unwrap();
        }
        fs::create_dir_all(mods_dir(&d).join("Carpeta.tmod")).unwrap();
        fs::write(enabled_json(&d), "\u{feff}[\"CalamityMod\", \"NoEsta\"]").unwrap();
        assert_eq!(
            list(&d),
            vec![
                TmlMod { name: "bosschecklist".into(), enabled: false },
                TmlMod { name: "CalamityMod".into(), enabled: true },
            ]
        );
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn sin_carpeta_o_con_json_roto_no_falla() {
        let d = std::env::temp_dir().join(format!("anvilcraft-tml-mods-vacia-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        assert!(list(&d).is_empty());
        let d = instancia("roto");
        fs::write(mods_dir(&d).join("A.tmod"), "x").unwrap();
        fs::write(enabled_json(&d), "{no es json").unwrap();
        assert_eq!(list(&d), vec![TmlMod { name: "A".into(), enabled: false }]);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn guardar_solo_acepta_mods_que_estan() {
        let d = instancia("guardar");
        for f in ["A.tmod", "B.tmod"] {
            fs::write(mods_dir(&d).join(f), "x").unwrap();
        }
        set_enabled(&d, &["B".into(), "A".into(), "B".into()]).unwrap();
        let guardado: Vec<String> = serde_json::from_str(&fs::read_to_string(enabled_json(&d)).unwrap()).unwrap();
        assert_eq!(guardado, ["B", "A"], "sin repetidos, en el orden pedido");
        assert!(list(&d).iter().all(|m| m.enabled));

        for malo in ["C", "", "../A", "A.tmod", "a"] {
            assert!(set_enabled(&d, &[malo.into()]).is_err(), "{malo:?}");
        }
        // Un error no toca lo guardado.
        assert_eq!(list(&d).iter().filter(|m| m.enabled).count(), 2);
        set_enabled(&d, &[]).unwrap();
        assert!(list(&d).iter().all(|m| !m.enabled));
        let _ = fs::remove_dir_all(d);
    }
}
