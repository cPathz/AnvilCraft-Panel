//! Los ajustes de una instancia que son **solo de Terraria** (etapa 4 de
//! `docs/MULTI_JUEGO.md`). Lo común (el puerto) queda en
//! `models::InstanceSettings`. Van a `serverconfig.txt`, que el panel
//! regenera en cada arranque (`docs/TERRARIA_SERVIDOR.md` §9c).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::models::{GameSettings, InstanceSettings};
use crate::security::is_plain_file_name;

/// Puerto por defecto de Terraria.
pub const DEFAULT_PORT: u16 = 7777;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TerrariaSettings {
    /// Nombre del mundo; también el archivo: `server/worlds/<nombre>.wld`.
    pub world_name: String,
    /// Tamaño si hay que crear el mundo: 1 chico, 2 mediano, 3 grande.
    pub world_size: u8,
    /// 0 Normal (clásico), 1 Experto, 2 Maestro, 3 Viaje.
    pub difficulty: u8,
    /// 1 a 255.
    pub max_players: u16,
    /// Contraseña para entrar al server. **Secreto:** no va en la línea de
    /// comandos (otros programas de la PC la verían), no se imprime en logs y
    /// el bridge la tapa (`redact_for_agent`).
    #[serde(default)]
    pub password: Option<String>,
    /// Mensaje de bienvenida.
    #[serde(default)]
    pub motd: String,
    /// Protección anti-trampas de Terraria (`secure`).
    #[serde(default = "si")]
    pub secure: bool,

    // ── Ajustes avanzados del mundo (pedido de Luis: "no dejar nada fuera").
    // Las claves y valores salen del `serverconfig.txt` de ejemplo del server
    // oficial 1.4.5.8 y, el "mal", del código de TShock (`-worldevil`).
    // Todos tienen valor por defecto: una instancia de antes se lee igual.
    /// Semilla de texto (vacía = al azar). Solo al crear el mundo.
    #[serde(default)]
    pub seed: String,
    /// Corrupción / Carmesí / al azar. Solo al crear el mundo.
    #[serde(default)]
    pub world_evil: WorldEvil,
    /// Semillas especiales activadas (claves de `SPECIAL_SEEDS`). Le ganan a
    /// la semilla de texto. Solo al crear el mundo.
    #[serde(default)]
    pub special_seeds: Vec<String>,
    /// Cuántas copias rotativas del mundo guarda (`worldrollbackstokeep`).
    #[serde(default = "dos")]
    pub rollbacks_to_keep: u8,
    /// Permisos del modo Viaje (claves de `JOURNEY_POWERS`): 0 nadie, 1 solo
    /// el anfitrión, 2 todos. Los que no están quedan como los de fábrica.
    /// Solo se escriben si la dificultad es Viaje (3).
    #[serde(default)]
    pub journey_permissions: BTreeMap<String, u8>,
    /// Permisos de los poderes de Viaje **en TShock**, por grupo
    /// (`TSHOCK_GROUPS` → sufijos de `TSHOCK_JOURNEY_PERMS`). Es una capa
    /// aparte de `journey_permissions`: TShock pide además su propio permiso
    /// (`tshock.journey.*`), que de fábrica solo tienen los admins. Un grupo
    /// que no está en el mapa no se toca. Se aplica por consola al arrancar
    /// y en vivo (`tshock_journey_commands`).
    #[serde(default)]
    pub tshock_journey: BTreeMap<String, Vec<String>>,
}

fn si() -> bool {
    true
}

fn dos() -> u8 {
    2
}

/// El "mal" del mundo nuevo. Va por el argumento `-worldevil` de TShock, que
/// acepta solo `random`, `corrupt` y `crimson`; cualquier otro valor
/// **impide arrancar** (por eso es un enum y no texto libre).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum WorldEvil {
    #[default]
    Random,
    Corrupt,
    Crimson,
}

impl WorldEvil {
    pub fn arg(self) -> &'static str {
        match self {
            Self::Random => "random",
            Self::Corrupt => "corrupt",
            Self::Crimson => "crimson",
        }
    }
}

/// Semillas especiales (`seed_<clave>=1`). `skyblock` probada con el server
/// real (9.ª bandera de la cabecera del `.wld`).
pub const SPECIAL_SEEDS: [&str; 9] = [
    "celebration", "theconstant", "notthebees", "notraps", "fortheworthy", "remix", "drunk", "zenith",
    "skyblock",
];

/// Las que el juego activa junto con Zenith ("Get fixed boi"): todas menos
/// Skyblock.
pub const ZENITH_INCLUDES: [&str; 7] =
    ["celebration", "theconstant", "notthebees", "notraps", "fortheworthy", "remix", "drunk"];

/// Grupos de TShock cuyos permisos de Viaje maneja el panel: invitados (sin
/// cuenta) y registrados. Los de admin no se tocan.
pub const TSHOCK_GROUPS: [&str; 2] = ["guest", "default"];

/// Permisos de Viaje de TShock (`tshock.journey.<sufijo>`), sacados de la
/// base de un TShock 6.2.1 recién instalado (grupo `trustedadmin`).
pub const TSHOCK_JOURNEY_PERMS: [&str; 13] = [
    "time.freeze", "time.set", "time.setspeed", "godmode", "wind.strength", "wind.freeze",
    "rain.strength", "rain.freeze", "placementrange", "setdifficulty", "biomespreadfreeze",
    "setspawnrate", "research",
];

/// Poderes del modo Viaje (`journeypermission_<clave>=0|1|2`).
pub const JOURNEY_POWERS: [&str; 15] = [
    "time_setfrozen", "time_setdawn", "time_setnoon", "time_setdusk", "time_setmidnight",
    "godmode", "wind_setstrength", "rain_setstrength", "time_setspeed", "rain_setfrozen",
    "wind_setfrozen", "increaseplacementrange", "setdifficulty", "biomespread_setfrozen",
    "setspawnrate",
];

/// Máximo de copias rotativas del mundo.
pub const MAX_ROLLBACKS: u8 = 20;

impl Default for TerrariaSettings {
    fn default() -> Self {
        Self {
            world_name: String::from("Mundo"),
            world_size: 1,
            difficulty: 0,
            max_players: 8,
            password: None,
            motd: String::new(),
            secure: true,
            seed: String::new(),
            world_evil: WorldEvil::Random,
            special_seeds: Vec::new(),
            rollbacks_to_keep: 2,
            journey_permissions: BTreeMap::new(),
            tshock_journey: BTreeMap::new(),
        }
    }
}

/// Largo máximo de los textos que van al `serverconfig.txt`.
const MAX_TEXT: usize = 128;

impl TerrariaSettings {
    /// Revisa todo lo que termina en `serverconfig.txt` o en una ruta.
    /// **Fail-closed:** si algo no es válido, el server no arranca.
    ///
    /// Lo más importante: ningún texto puede tener un salto de línea. El
    /// archivo es `clave=valor` por línea, así que una contraseña con
    /// `"x\nworld=C:\\otro.wld"` agregaría claves (inyección).
    pub fn validate(&self) -> Result<(), String> {
        if !is_valid_world_name(&self.world_name) {
            return Err(format!("Invalid world name: {:?}", self.world_name));
        }
        if !(1..=3).contains(&self.world_size) {
            return Err(format!("Invalid world size: {}", self.world_size));
        }
        if self.difficulty > 3 {
            return Err(format!("Invalid difficulty: {}", self.difficulty));
        }
        if !(1..=255).contains(&self.max_players) {
            return Err(format!("Invalid max players: {}", self.max_players));
        }
        if self.seed.chars().count() > 64 || self.seed.chars().any(char::is_control) {
            return Err("seed is too long or contains line breaks".into());
        }
        for (i, s) in self.special_seeds.iter().enumerate() {
            if !SPECIAL_SEEDS.contains(&s.as_str()) || self.special_seeds[..i].contains(s) {
                return Err(format!("Invalid special seed: {s:?}"));
            }
        }
        if self.rollbacks_to_keep > MAX_ROLLBACKS {
            return Err(format!("Invalid rollbacks to keep: {}", self.rollbacks_to_keep));
        }
        for (k, v) in &self.journey_permissions {
            if !JOURNEY_POWERS.contains(&k.as_str()) || *v > 2 {
                return Err(format!("Invalid journey permission: {k:?}={v}"));
            }
        }
        for (grupo, perms) in &self.tshock_journey {
            if !TSHOCK_GROUPS.contains(&grupo.as_str()) {
                return Err(format!("Invalid TShock group: {grupo:?}"));
            }
            for (i, p) in perms.iter().enumerate() {
                if !TSHOCK_JOURNEY_PERMS.contains(&p.as_str()) || perms[..i].contains(p) {
                    return Err(format!("Invalid TShock journey permission: {p:?}"));
                }
            }
        }
        for (campo, valor) in [("password", self.password.as_deref().unwrap_or("")), ("motd", &self.motd)] {
            if valor.len() > MAX_TEXT {
                return Err(format!("{campo} is too long"));
            }
            if valor.chars().any(|c| c.is_control()) {
                return Err(format!("{campo} contains line breaks or control characters"));
            }
        }
        Ok(())
    }

    /// Las semillas especiales que de verdad se escriben: si está Zenith, el
    /// juego activa también las otras siete (no Skyblock). Sin repetidas y en
    /// el orden de `SPECIAL_SEEDS`.
    pub fn effective_special_seeds(&self) -> Vec<&'static str> {
        let zenith = self.special_seeds.iter().any(|s| s == "zenith");
        SPECIAL_SEEDS
            .iter()
            .copied()
            .filter(|k| self.special_seeds.iter().any(|s| s == k) || (zenith && ZENITH_INCLUDES.contains(k)))
            .collect()
    }

    /// Los comandos de consola de TShock que dejan cada grupo configurado
    /// con exactamente esos permisos de Viaje (`group addperm` para los
    /// marcados, `group delperm` para el resto). Solo en mundos de Viaje.
    /// Todo sale de listas fijas: ningún texto del usuario llega a la consola.
    pub fn tshock_journey_commands(&self) -> Vec<String> {
        if self.difficulty != 3 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for grupo in TSHOCK_GROUPS {
            let Some(marcados) = self.tshock_journey.get(grupo) else { continue };
            let (si, no): (Vec<&str>, Vec<&str>) =
                TSHOCK_JOURNEY_PERMS.iter().partition(|p| marcados.iter().any(|m| m == **p));
            for (verbo, lista) in [("addperm", si), ("delperm", no)] {
                if !lista.is_empty() {
                    let perms: Vec<String> = lista.iter().map(|p| format!("tshock.journey.{p}")).collect();
                    out.push(format!("group {verbo} {grupo} {}", perms.join(" ")));
                }
            }
        }
        out
    }

    /// La contraseña, si hay una de verdad (vacía = sin contraseña).
    pub fn password(&self) -> Option<&str> {
        self.password.as_deref().filter(|p| !p.is_empty())
    }
}

/// Nombres de dispositivo de Windows: `CON.wld` no es un archivo normal.
const RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Un nombre de mundo que sirve también como nombre de archivo: letras,
/// números, espacios, `-` y `_` (sin puntos ni barras: no puede salir de
/// `worlds/`), sin espacios al borde, hasta 64 caracteres y que no sea un
/// nombre reservado de Windows.
pub fn is_valid_world_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= 64
        && name.trim() == name
        && name.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
        && is_plain_file_name(name)
        && !RESERVED.contains(&name.to_lowercase().as_str())
}

/// Los ajustes de Terraria de una instancia, o `None` si es de otro juego.
pub fn of(settings: &InstanceSettings) -> Option<&TerrariaSettings> {
    match &settings.game {
        GameSettings::Terraria(t) => Some(t),
        GameSettings::Minecraft(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> TerrariaSettings {
        TerrariaSettings {
            password: Some("clave segura".into()),
            motd: "¡Hola!".into(),
            ..Default::default()
        }
    }

    #[test]
    fn ajustes_normales_pasan() {
        assert!(TerrariaSettings::default().validate().is_ok());
        assert!(ok().validate().is_ok());
    }

    #[test]
    fn nada_de_saltos_de_linea_en_el_serverconfig() {
        for p in ["x\nworld=C:\\otro.wld", "x\rupnp=1", "x\u{0}y", "a\tb"] {
            let s = TerrariaSettings { password: Some(p.into()), ..ok() };
            assert!(s.validate().is_err(), "password {p:?}");
            let s = TerrariaSettings { motd: p.into(), ..ok() };
            assert!(s.validate().is_err(), "motd {p:?}");
        }
        let s = TerrariaSettings { motd: "a".repeat(MAX_TEXT + 1), ..ok() };
        assert!(s.validate().is_err());
    }

    #[test]
    fn el_mundo_no_sale_de_su_carpeta() {
        for w in [
            "", " ", ".", "..", "../x", r"..\x", "C:x", r"C:\x", "/x", "a/b", r"a\b", " Mundo",
            "Mundo\n", "Mu\nndo", "Mundo.wld", "CON", "nul", "Lpt1", &"a".repeat(65),
        ] {
            let s = TerrariaSettings { world_name: w.into(), ..ok() };
            assert!(s.validate().is_err(), "mundo {w:?}");
        }
        for w in ["Mundo", "Mi mundo 2", "Isla_de-Luis", "Año Ñandú", "Console"] {
            assert!(is_valid_world_name(w), "{w:?}");
        }
    }

    #[test]
    fn rangos() {
        for (size, dif, players) in [(0, 0, 8), (4, 0, 8), (1, 4, 8), (1, 0, 0), (1, 0, 256)] {
            let s = TerrariaSettings { world_size: size, difficulty: dif, max_players: players, ..ok() };
            assert!(s.validate().is_err(), "{size} {dif} {players}");
        }
        let s = TerrariaSettings { world_size: 3, difficulty: 3, max_players: 255, ..ok() };
        assert!(s.validate().is_ok());
    }

    #[test]
    fn ajustes_avanzados_validos_e_invalidos() {
        let bueno = TerrariaSettings {
            seed: "05162020".into(),
            world_evil: WorldEvil::Crimson,
            special_seeds: vec!["drunk".into(), "notthebees".into()],
            rollbacks_to_keep: 5,
            journey_permissions: [("godmode".to_string(), 0u8), ("setdifficulty".to_string(), 1)].into(),
            difficulty: 3,
            ..ok()
        };
        assert!(bueno.validate().is_ok());
        let malos = [
            TerrariaSettings { seed: "x\nworld=C:\\otro.wld".into(), ..bueno.clone() },
            TerrariaSettings { seed: "a".repeat(65), ..bueno.clone() },
            TerrariaSettings { special_seeds: vec!["inventada".into()], ..bueno.clone() },
            TerrariaSettings { special_seeds: vec!["drunk".into(), "drunk".into()], ..bueno.clone() },
            TerrariaSettings { rollbacks_to_keep: MAX_ROLLBACKS + 1, ..bueno.clone() },
            TerrariaSettings { journey_permissions: [("godmode".to_string(), 3u8)].into(), ..bueno.clone() },
            TerrariaSettings { journey_permissions: [("inventado".to_string(), 1u8)].into(), ..bueno.clone() },
        ];
        for m in malos {
            assert!(m.validate().is_err(), "{m:?}");
        }
    }

    #[test]
    fn instancia_de_antes_se_lee_con_los_de_fabrica() {
        let v = serde_json::json!({"world_name": "Isla", "world_size": 1, "difficulty": 0, "max_players": 8});
        let t: TerrariaSettings = serde_json::from_value(v).unwrap();
        assert_eq!((t.seed.as_str(), t.world_evil, t.rollbacks_to_keep), ("", WorldEvil::Random, 2));
        assert!(t.special_seeds.is_empty() && t.journey_permissions.is_empty());
        // El "mal" viaja como texto en minúsculas y no acepta otros valores.
        assert_eq!(serde_json::to_value(WorldEvil::Crimson).unwrap(), "crimson");
        assert!(serde_json::from_value::<WorldEvil>(serde_json::json!("hallow")).is_err());
    }

    #[test]
    fn contrasena_vacia_es_sin_contrasena() {
        assert_eq!(TerrariaSettings { password: Some(String::new()), ..ok() }.password(), None);
        assert_eq!(TerrariaSettings { password: None, ..ok() }.password(), None);
        assert_eq!(ok().password(), Some("clave segura"));
    }

    #[test]
    fn semillas_efectivas() {
        let t = |v: &[&str]| TerrariaSettings { special_seeds: v.iter().map(|s| s.to_string()).collect(), ..ok() };
        assert!(t(&[]).effective_special_seeds().is_empty());
        assert_eq!(t(&["drunk", "skyblock"]).effective_special_seeds(), vec!["drunk", "skyblock"]);
        let z = t(&["skyblock", "zenith", "drunk"]).effective_special_seeds();
        assert_eq!(z.len(), 9, "Zenith + las 7 + Skyblock, sin repetir");
        assert_eq!(t(&["zenith"]).effective_special_seeds().len(), 8);
        assert!(t(&["skyblock"]).validate().is_ok());
    }

    #[test]
    fn comandos_de_permisos_de_tshock() {
        let mut t = TerrariaSettings { difficulty: 3, ..ok() };
        // Sin grupos configurados no se toca TShock.
        assert!(t.tshock_journey_commands().is_empty());
        t.tshock_journey = [
            ("guest".to_string(), vec![]),
            ("default".to_string(), vec!["research".to_string(), "godmode".to_string()]),
        ]
        .into();
        assert!(t.validate().is_ok());
        let c = t.tshock_journey_commands();
        let todos: Vec<String> = TSHOCK_JOURNEY_PERMS.iter().map(|p| format!("tshock.journey.{p}")).collect();
        assert_eq!(c[0], format!("group delperm guest {}", todos.join(" ")));
        assert_eq!(c[1], "group addperm default tshock.journey.godmode tshock.journey.research");
        assert!(c[2].starts_with("group delperm default tshock.journey.time.freeze "));
        assert!(!c[2].contains("godmode") && !c[2].contains("research"));
        assert_eq!(c.len(), 3);
        // Solo en Viaje.
        assert!(TerrariaSettings { difficulty: 2, ..t.clone() }.tshock_journey_commands().is_empty());
        // Grupos y permisos fuera de lista, o repetidos, no pasan.
        for malo in [
            [("owner".to_string(), vec!["godmode".to_string()])].into(),
            [("guest".to_string(), vec!["godmode; exit".to_string()])].into(),
            [("guest".to_string(), vec!["godmode".to_string(), "godmode".to_string()])].into(),
        ] {
            assert!(TerrariaSettings { tshock_journey: malo, ..t.clone() }.validate().is_err());
        }
    }
}
