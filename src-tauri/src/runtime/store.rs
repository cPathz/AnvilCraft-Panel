//! Lectura y escritura de `instances/<carpeta>/instance.json`.
//!
//! Es la implementación del runtime para "buscar una instancia por id".
//! (Todavía hay copias de este bucle en `commands/instance.rs`; ver
//! `docs/AGENT_BRIDGE.md` → pendientes.)

use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{Instance, InstanceState};

/// Todas las instancias con un `instance.json` válido, con su carpeta.
pub fn list(instances_dir: &Path) -> Vec<(Instance, PathBuf)> {
    let Ok(entries) = fs::read_dir(instances_dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let content = fs::read_to_string(entry.path().join("instance.json")).ok()?;
            let inst = serde_json::from_str::<Instance>(&content).ok()?;
            Some((inst, entry.path()))
        })
        .collect()
}

/// La instancia con ese id y su carpeta, si existe.
pub fn find(instances_dir: &Path, id: &str) -> Option<(Instance, PathBuf)> {
    list(instances_dir).into_iter().find(|(inst, _)| inst.id == id)
}

/// Guarda el nuevo estado en el `instance.json` de la instancia.
pub fn set_state(instances_dir: &Path, id: &str, new_state: InstanceState) -> Result<(), String> {
    let Some((mut instance, folder)) = find(instances_dir, id) else {
        return Ok(()); // sin instancia no hay nada que actualizar
    };
    instance.state = new_state;
    let json = serde_json::to_string_pretty(&instance).map_err(|e| e.to_string())?;
    fs::write(folder.join("instance.json"), json).map_err(|e| e.to_string())
}
