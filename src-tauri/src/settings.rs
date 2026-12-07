//! Ajustes de la app guardados en `AppData/AnvilCraftPanel/settings.json`.
//!
//! Por ahora solo guarda la configuración de los módulos opcionales: cada
//! módulo tiene **su propia sección** (`modules.<id>`) con el formato que él
//! decida. El núcleo no conoce esos formatos; solo los guarda.
//!
//! ```json
//! { "modules": { "agent_bridge": { "enabled": false, "port": 8765, "instances": {} } } }
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
struct SettingsFile {
    #[serde(default)]
    modules: BTreeMap<String, serde_json::Value>,
}

pub struct AppSettings {
    path: PathBuf,
    data: Mutex<SettingsFile>,
}

impl AppSettings {
    /// Carga `settings.json` de `app_data`. Si no existe o está dañado,
    /// arranca con valores por defecto (todo módulo apagado).
    pub fn load(app_data: &Path) -> Self {
        let path = app_data.join("settings.json");
        let data = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    /// La configuración del módulo `id`, o su valor por defecto si no hay o
    /// no se puede leer.
    pub fn module<T: DeserializeOwned + Default>(&self, id: &str) -> T {
        self.lock()
            .modules
            .get(id)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }

    /// Guarda la configuración del módulo `id` y escribe el archivo.
    pub fn set_module<T: Serialize>(&self, id: &str, value: &T) -> Result<(), String> {
        let value = serde_json::to_value(value).map_err(|e| e.to_string())?;
        let mut data = self.lock();
        data.modules.insert(id.to_string(), value);
        let json = serde_json::to_string_pretty(&*data).map_err(|e| e.to_string())?;
        drop(data);
        write_atomic(&self.path, &json)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SettingsFile> {
        self.data.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Escribe a un temporal y lo renombra: si la app se cierra a mitad de la
/// escritura, el archivo anterior queda intacto.
fn write_atomic(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, contents).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize, Deserialize, Default, PartialEq, Debug)]
    struct Demo {
        enabled: bool,
    }

    #[test]
    fn guarda_y_lee_por_modulo() {
        let dir = std::env::temp_dir().join(format!("anvil-settings-{}", uuid::Uuid::new_v4()));
        let s = AppSettings::load(&dir);
        assert_eq!(s.module::<Demo>("x"), Demo { enabled: false });
        s.set_module("x", &Demo { enabled: true }).unwrap();
        let s2 = AppSettings::load(&dir);
        assert_eq!(s2.module::<Demo>("x"), Demo { enabled: true });
        assert_eq!(s2.module::<Demo>("otro"), Demo::default());
        let _ = fs::remove_dir_all(&dir);
    }
}
