//! Los ajustes de una instancia que son **solo de Minecraft** (etapa 2 de
//! `docs/MULTI_JUEGO.md`). Lo común (el puerto) queda en
//! `models::InstanceSettings`.
//!
//! En `instance.json` van al mismo nivel que el puerto, con los nombres de
//! siempre (`min_ram`, `max_ram`, `args`, `jar_file`, `java_path`): un
//! archivo viejo se lee igual y uno nuevo lo entiende AnvilCraft.

use serde::{Deserialize, Serialize};

use crate::models::{GameSettings, InstanceSettings};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct MinecraftSettings {
    /// RAM mínima de Java, en MB (`-Xms`).
    pub min_ram: u64,
    /// RAM máxima de Java, en MB (`-Xmx`).
    pub max_ram: u64,
    /// Argumentos extra **de la JVM**. Al importar un ZIP se filtran con
    /// `security::is_safe_jvm_arg`: son de Java, por eso no son comunes.
    pub args: String,
    /// El jar del servidor; solo un nombre, dentro de la instancia.
    pub jar_file: String,
    /// Java elegido para esta instancia (`None` = el `java` del sistema).
    pub java_path: Option<String>,
}

impl Default for MinecraftSettings {
    fn default() -> Self {
        Self {
            min_ram: 1024,
            max_ram: 4096,
            args: String::new(),
            jar_file: String::from("server.jar"),
            java_path: None,
        }
    }
}

/// Los ajustes de Minecraft de una instancia, o `None` si es de otro juego
/// (los ajustes se leen según el motor, D1: no puede pasar con una
/// instancia de Minecraft).
pub fn of(settings: &InstanceSettings) -> Option<&MinecraftSettings> {
    match &settings.game {
        GameSettings::Minecraft(mc) => Some(mc),
        GameSettings::Terraria(_) => None,
    }
}

pub fn of_mut(settings: &mut InstanceSettings) -> Option<&mut MinecraftSettings> {
    match &mut settings.game {
        GameSettings::Minecraft(mc) => Some(mc),
        GameSettings::Terraria(_) => None,
    }
}
