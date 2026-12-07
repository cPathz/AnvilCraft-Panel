use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

use crate::games::minecraft::settings::MinecraftSettings;
use crate::games::terraria::settings::{self as terraria_settings, TerrariaSettings};
use crate::games::{self, GameId};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InstanceInstallProgress {
    pub id: String,
    pub step: String,
    pub progress: u64,
    pub total_size: Option<u64>,
    pub downloaded: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum InstanceEngine {
    Vanilla,
    Paper,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
    Spigot,
    Purpur,
    Folia,
    Velocity,
    Waterfall,
    BungeeCord,
    Mohist,
    Arclight,
    Banner,
    Magma,
    /// Terraria con TShock (etapa 4 de `docs/MULTI_JUEGO.md`).
    TShock,
    /// Terraria con el server **oficial** de Re-Logic (etapa 5.1 de
    /// `docs/TERRARIA_TIPOS.md`).
    TerrariaOfficial,
    /// Terraria **con mods** (tModLoader, etapa 5.3 de `docs/TERRARIA_TIPOS.md`).
    TModLoader,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum InstanceState {
    /// Initial state while the loader's `install()` is still running
    /// (downloading the server jar, running the Forge installer, etc.).
    /// UI must gate the Start button while in this state — without it, a
    /// user can fire Start before the installer finishes writing files,
    /// producing "Missing required library" errors at server boot.
    /// See TROUBLESHOOTING.md (race condition, 2026-08-04) for context.
    Installing,
    Stopped,
    Starting,
    Running,
    Stopping,
    Error,
}

/// Ajustes de una instancia: lo **común** a todos los juegos arriba, lo de
/// cada juego en `game` (etapa 2 de `docs/MULTI_JUEGO.md`).
///
/// En `instance.json` todo va al mismo nivel (`flatten`), con los nombres de
/// siempre: `{"port": 25565, "min_ram": 1024, ...}`. Un archivo de antes de
/// la etapa 2 se lee igual, y la interfaz recibe y manda el mismo objeto.
///
/// **Se lee según el motor** (`from_value`), nunca "probando cuál encaja":
/// un `instance.json` de Paper no puede colarse con ajustes de Terraria, ni
/// al revés (D1). Por eso no implementa `Deserialize`.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct InstanceSettings {
    pub port: u16,
    #[serde(flatten)]
    pub game: GameSettings,
}

impl Default for InstanceSettings {
    fn default() -> Self {
        Self::minecraft(MinecraftSettings::default())
    }
}

impl InstanceSettings {
    /// Una instancia de Minecraft con el puerto por defecto (25565).
    pub fn minecraft(mc: MinecraftSettings) -> Self {
        Self {
            port: 25565,
            game: GameSettings::Minecraft(mc),
        }
    }

    /// Una instancia de Terraria con el puerto por defecto (7777).
    pub fn terraria(t: TerrariaSettings) -> Self {
        Self {
            port: terraria_settings::DEFAULT_PORT,
            game: GameSettings::Terraria(t),
        }
    }

    /// Los ajustes de fábrica del juego de ese motor.
    pub fn default_for(engine: &InstanceEngine) -> Self {
        match games::game_id(engine) {
            GameId::Minecraft => Self::minecraft(MinecraftSettings::default()),
            GameId::Terraria => Self::terraria(TerrariaSettings::default()),
        }
    }

    /// Lee los ajustes (el objeto plano de `instance.json` o de la interfaz)
    /// **con el tipo del juego de ese motor**. El error dice qué campo falla.
    pub fn from_value(engine: &InstanceEngine, value: serde_json::Value) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Comun {
            port: u16,
        }
        let Comun { port } = Comun::deserialize(&value).map_err(|e| e.to_string())?;
        let game = match games::game_id(engine) {
            GameId::Minecraft => {
                GameSettings::Minecraft(MinecraftSettings::deserialize(&value).map_err(|e| e.to_string())?)
            }
            GameId::Terraria => {
                GameSettings::Terraria(TerrariaSettings::deserialize(&value).map_err(|e| e.to_string())?)
            }
        };
        Ok(Self { port, game })
    }
}

/// Los ajustes propios de cada juego. Se escriben sin etiqueta (solo sus
/// campos, al lado del puerto); se leen con `InstanceSettings::from_value`.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum GameSettings {
    Minecraft(MinecraftSettings),
    Terraria(TerrariaSettings),
}

/// `Instance` tal como está en disco: los ajustes todavía sin leer, porque
/// para leerlos hace falta saber el motor.
#[derive(Deserialize)]
struct InstanceOnDisk {
    id: String,
    name: String,
    icon: String,
    loader: InstanceEngine,
    version: String,
    path: String,
    date_created: DateTime<Utc>,
    last_played: Option<DateTime<Utc>>,
    state: InstanceState,
    #[serde(default)]
    settings: Option<serde_json::Value>,
    #[serde(default)]
    build: Option<String>,
}

impl TryFrom<InstanceOnDisk> for Instance {
    type Error = String;

    fn try_from(d: InstanceOnDisk) -> Result<Self, String> {
        let settings = match d.settings {
            Some(v) => InstanceSettings::from_value(&d.loader, v).map_err(|e| format!("settings: {e}"))?,
            None => InstanceSettings::default_for(&d.loader),
        };
        Ok(Instance {
            id: d.id,
            name: d.name,
            icon: d.icon,
            loader: d.loader,
            version: d.version,
            path: d.path,
            date_created: d.date_created,
            last_played: d.last_played,
            state: d.state,
            settings,
            build: d.build,
        })
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(try_from = "InstanceOnDisk")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub loader: InstanceEngine,
    pub version: String,
    pub path: String, // Slug path relative to instances dir
    pub date_created: DateTime<Utc>,
    pub last_played: Option<DateTime<Utc>>,
    pub state: InstanceState,
    pub settings: InstanceSettings,
    pub build: Option<String>,
}

#[cfg(test)]
impl Instance {
    /// Una instancia mínima de ese motor, con los ajustes de fábrica (tests).
    pub fn for_tests(engine: InstanceEngine) -> Self {
        Self {
            id: "t".into(),
            name: "t".into(),
            icon: String::new(),
            settings: InstanceSettings::default_for(&engine),
            loader: engine,
            version: String::new(),
            path: "t".into(),
            date_created: Utc::now(),
            last_played: None,
            state: InstanceState::Stopped,
            build: None,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Addon {
    pub file_name: String,
    pub name: String,
    pub version: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub enabled: bool,
    pub size: u64,
    pub last_modified: i64, // Unix timestamp
    pub platform: String,   // "Spigot", "Paper", "Fabric", "Forge", "Quilt", "Bungee", "Velocity"
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AddonCache {
    pub last_scan: i64,
    pub addons: Vec<Addon>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AddonAnalysis {
    pub source_path: String,
    pub name: String,
    pub version: String,
    pub status: String, // "valid", "duplicate", "update", "invalid"
    pub existing_filename: Option<String>,
    pub old_version: Option<String>,
    pub size: u64,
    pub last_modified: i64,
    pub platform: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AddonInstallItem {
    pub source_path: String,
    pub action: String, // "install", "replace", "skip"
    pub existing_filename: Option<String>,
}

pub struct AddonWatcherState(pub Mutex<Option<notify::RecommendedWatcher>>);

#[cfg(test)]
mod tests {
    use super::*;

    /// Un `instance.json` como los que escribía el panel antes de la etapa 2
    /// (el orden de los campos de `settings` es el de entonces).
    const VIEJO: &str = r#"{
  "id": "eb629658-6ac7-489d-8796-af6aa1f8628a",
  "name": "A1",
  "icon": "/Transparent-Images/anvil.png",
  "loader": "Paper",
  "version": "26.3",
  "path": "a1",
  "date_created": "2026-11-20T18:00:00Z",
  "last_played": null,
  "state": "Stopped",
  "settings": {
    "min_ram": 2048,
    "max_ram": 6144,
    "port": 25570,
    "args": "-XX:+UseG1GC",
    "jar_file": "paper-26.3.jar",
    "java_path": "C:\\runtimes\\java\\25\\bin\\java.exe"
  },
  "build": "12"
}"#;

    fn mc(i: &Instance) -> &MinecraftSettings {
        crate::games::minecraft::settings::of(&i.settings).expect("instancia de Minecraft")
    }

    #[test]
    fn instance_json_viejo_se_lee_sin_perder_nada() {
        let i: Instance = serde_json::from_str(VIEJO).unwrap();
        assert_eq!(i.settings.port, 25570);
        let m = mc(&i);
        assert_eq!((m.min_ram, m.max_ram), (2048, 6144));
        assert_eq!(m.args, "-XX:+UseG1GC");
        assert_eq!(m.jar_file, "paper-26.3.jar");
        assert_eq!(m.java_path.as_deref(), Some(r"C:\runtimes\java\25\bin\java.exe"));

        // Guardado de nuevo: mismas claves y valores (solo cambia el orden),
        // así AnvilCraft y la interfaz lo siguen entendiendo.
        let antes: serde_json::Value = serde_json::from_str(VIEJO).unwrap();
        let despues = serde_json::to_value(&i).unwrap();
        assert_eq!(antes, despues);
    }

    #[test]
    fn ajustes_que_faltan() {
        let mut v: serde_json::Value = serde_json::from_str(VIEJO).unwrap();
        // Sin `java_path` (no era obligatorio): queda vacío.
        v["settings"].as_object_mut().unwrap().remove("java_path");
        let i: Instance = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(mc(&i).java_path, None);
        // Sin `settings` entero: los de fábrica, como antes.
        v.as_object_mut().unwrap().remove("settings");
        let i: Instance = serde_json::from_value(v).unwrap();
        assert_eq!(i.settings, InstanceSettings::default());
        assert_eq!(i.settings.port, 25565);
        assert_eq!(mc(&i).jar_file, "server.jar");
    }

    #[test]
    fn un_campo_roto_se_rechaza_y_dice_cual() {
        let mut v: serde_json::Value = serde_json::from_str(VIEJO).unwrap();
        v["settings"].as_object_mut().unwrap().remove("jar_file");
        let e = serde_json::from_value::<Instance>(v).unwrap_err().to_string();
        assert!(e.contains("jar_file"), "{e}");

        let mut v: serde_json::Value = serde_json::from_str(VIEJO).unwrap();
        v["settings"]["max_ram"] = serde_json::json!("mucha");
        assert!(serde_json::from_value::<Instance>(v).is_err());
    }

    #[test]
    fn la_interfaz_manda_el_mismo_objeto_plano() {
        // Lo que manda `save_instance_settings` desde InstanceSettings.svelte.
        let s = InstanceSettings::from_value(&InstanceEngine::Vanilla, serde_json::json!({
            "min_ram": 1024, "max_ram": 1024, "port": 25566,
            "args": "", "jar_file": "server.jar", "java_path": null
        }))
        .unwrap();
        assert_eq!(s.port, 25566);
        assert_eq!(crate::games::minecraft::settings::of(&s).unwrap().max_ram, 1024);
    }

    fn tshock(settings: serde_json::Value) -> serde_json::Value {
        let mut v: serde_json::Value = serde_json::from_str(VIEJO).unwrap();
        v["loader"] = serde_json::json!("TShock");
        v["settings"] = settings;
        v
    }

    #[test]
    fn instancia_de_terraria_ida_y_vuelta() {
        let v = tshock(serde_json::json!({
            "port": 7777, "world_name": "Isla", "world_size": 2, "difficulty": 1,
            "max_players": 12, "password": "secreta", "motd": "Hola", "secure": true
        }));
        let i: Instance = serde_json::from_value(v.clone()).unwrap();
        let t = terraria_settings::of(&i.settings).unwrap();
        assert_eq!((t.world_name.as_str(), t.world_size, t.difficulty, t.max_players), ("Isla", 2, 1, 12));
        assert_eq!(t.password(), Some("secreta"));
        assert!(crate::games::minecraft::settings::of(&i.settings).is_none());
        // Guardada de nuevo: no pierde nada de lo que tenía...
        let despues = serde_json::to_value(&i).unwrap();
        for (k, valor) in v["settings"].as_object().unwrap() {
            assert_eq!(&despues["settings"][k], valor, "{k}");
        }
        // ...y suma los ajustes avanzados con sus valores de fábrica.
        assert_eq!(despues["settings"]["world_evil"], "random");
        assert_eq!(despues["settings"]["rollbacks_to_keep"], 2);
        // Y se vuelve a leer igual.
        let otra: Instance = serde_json::from_value(despues).unwrap();
        assert_eq!(otra.settings, i.settings);
    }

    #[test]
    fn los_ajustes_se_leen_segun_el_motor() {
        // Una instancia TShock con ajustes de Minecraft no se cuela como
        // Minecraft: falla (le faltan los campos de Terraria).
        let v: serde_json::Value = serde_json::from_str(VIEJO).unwrap();
        let mal = tshock(v["settings"].clone());
        let e = serde_json::from_value::<Instance>(mal).unwrap_err().to_string();
        assert!(e.contains("world_name"), "{e}");

        // Y una de Paper con ajustes de Terraria tampoco.
        let mut v: serde_json::Value = serde_json::from_str(VIEJO).unwrap();
        v["settings"] = serde_json::json!({
            "port": 7777, "world_name": "Isla", "world_size": 2, "difficulty": 1, "max_players": 12
        });
        assert!(serde_json::from_value::<Instance>(v).is_err());
    }

    #[test]
    fn terraria_sin_settings_usa_los_de_fabrica() {
        let mut v = tshock(serde_json::Value::Null);
        v.as_object_mut().unwrap().remove("settings");
        let i: Instance = serde_json::from_value(v).unwrap();
        assert_eq!(i.settings, InstanceSettings::terraria(TerrariaSettings::default()));
        assert_eq!(i.settings.port, 7777);
    }
}
