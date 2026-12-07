//! Validaciones de seguridad compartidas por el núcleo.
//!
//! Dos reglas:
//! 1. **Un nombre que viene de afuera** (frontend, un `plugin.yml` dentro de un
//!    jar, un `instance.json` de un ZIP) **nunca se une a una carpeta sin
//!    validarlo**: tiene que ser un nombre de archivo simple, sin `..`, sin
//!    separadores y sin unidad (`C:`). Si no, `carpeta.join(nombre)` puede
//!    apuntar a cualquier lugar del disco.
//! 2. **Un ZIP importado no decide qué se ejecuta en esta PC** más allá de sus
//!    propios archivos: no trae `java_path` ajeno, ni argumentos de Java que
//!    carguen o ejecuten código, ni un jar fuera de la instancia.

use std::path::{Component, Path, PathBuf};

use crate::games::minecraft::settings::MinecraftSettings;
use crate::games::terraria::settings::{is_valid_world_name, TerrariaSettings, JOURNEY_POWERS, MAX_ROLLBACKS, SPECIAL_SEEDS, TSHOCK_GROUPS, TSHOCK_JOURNEY_PERMS};

// ────────────────────────────────────────────────────────────────────
// Nombres de archivo
// ────────────────────────────────────────────────────────────────────

/// `true` si `name` es un nombre simple de archivo o carpeta: no vacío, sin
/// `/`, `\`, `:`, NUL, sin ser `.` o `..`. Así `dir.join(name)` siempre queda
/// **dentro** de `dir`.
pub fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0'])
        && matches!(
            Path::new(name).components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(_)]
        )
}

/// `dir.join(name)` solo si `name` es un nombre simple; si no, error.
pub fn join_plain(dir: &Path, name: &str) -> Result<PathBuf, String> {
    if is_plain_file_name(name) {
        Ok(dir.join(name))
    } else {
        Err(format!("Invalid file name: {name:?}"))
    }
}

/// `path` está dentro de `root` sin usar `..` para escaparse. En Windows no
/// distingue mayúsculas (`C:\Users` = `c:\users`), igual que el sistema.
pub fn is_inside(path: &Path, root: &Path) -> bool {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    if cfg!(windows) {
        let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
        lower(path).starts_with(lower(root))
    } else {
        path.starts_with(root)
    }
}

// ────────────────────────────────────────────────────────────────────
// Instancias importadas desde un ZIP
// ────────────────────────────────────────────────────────────────────

/// Qué se quitó al importar, **con el valor exacto**, para que el usuario lo
/// vea y pueda volver a ponerlo si era suyo. Se serializa como
/// `{"kind": "java_path", "removed": ["C:\\...\\java.exe"]}`.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImportReset {
    /// El Java configurado no era uno instalado por el panel.
    JavaPath { removed: Vec<String> },
    /// Argumentos de Java que no están en la lista segura.
    JvmArgs { removed: Vec<String> },
    /// El jar del servidor no era un nombre de archivo simple (quedó `server.jar`).
    JarFile { removed: Vec<String> },
    /// Ajustes del juego que no eran válidos y volvieron a los de fábrica.
    /// `removed` trae **solo los nombres de los campos**, nunca sus valores
    /// (uno puede ser la contraseña del server).
    GameSettings { removed: Vec<String> },
    /// Mods de tModLoader que traía el ZIP: quedaron en la carpeta pero
    /// apagados, y el aviso de riesgo se vuelve a pedir.
    TmlMods { removed: Vec<String> },
}

/// Limpia los ajustes de Terraria que trae un ZIP: cada campo que no es
/// válido vuelve al de fábrica (así el `serverconfig.txt` no puede recibir
/// claves de más ni un mundo fuera de su carpeta).
pub fn sanitize_imported_terraria(t: &mut TerrariaSettings) -> Vec<ImportReset> {
    let fabrica = TerrariaSettings::default();
    let mut campos = Vec::new();
    if !is_valid_world_name(&t.world_name) {
        t.world_name = fabrica.world_name.clone();
        campos.push("world_name");
    }
    if !(1..=3).contains(&t.world_size) {
        t.world_size = fabrica.world_size;
        campos.push("world_size");
    }
    if t.difficulty > 3 {
        t.difficulty = fabrica.difficulty;
        campos.push("difficulty");
    }
    if !(1..=255).contains(&t.max_players) {
        t.max_players = fabrica.max_players;
        campos.push("max_players");
    }
    let texto_malo = |s: &str| s.len() > 128 || s.chars().any(char::is_control);
    if t.password.as_deref().is_some_and(texto_malo) {
        t.password = None;
        campos.push("password");
    }
    if texto_malo(&t.motd) {
        t.motd.clear();
        campos.push("motd");
    }
    if t.seed.chars().count() > 64 || t.seed.chars().any(char::is_control) {
        t.seed.clear();
        campos.push("seed");
    }
    let antes = t.special_seeds.len();
    let mut vistas = Vec::new();
    t.special_seeds.retain(|s| {
        let ok = SPECIAL_SEEDS.contains(&s.as_str()) && !vistas.contains(s);
        vistas.push(s.clone());
        ok
    });
    if t.special_seeds.len() != antes {
        campos.push("special_seeds");
    }
    if t.rollbacks_to_keep > MAX_ROLLBACKS {
        t.rollbacks_to_keep = fabrica.rollbacks_to_keep;
        campos.push("rollbacks_to_keep");
    }
    let antes = t.journey_permissions.len();
    t.journey_permissions.retain(|k, v| JOURNEY_POWERS.contains(&k.as_str()) && *v <= 2);
    if t.journey_permissions.len() != antes {
        campos.push("journey_permissions");
    }
    // Permisos de TShock: solo grupos y permisos de las listas fijas, sin
    // repetidos (estos terminan en comandos de consola).
    let antes = t.tshock_journey.clone();
    t.tshock_journey.retain(|g, _| TSHOCK_GROUPS.contains(&g.as_str()));
    for perms in t.tshock_journey.values_mut() {
        let mut vistos: Vec<String> = Vec::new();
        perms.retain(|p| {
            let ok = TSHOCK_JOURNEY_PERMS.contains(&p.as_str()) && !vistos.contains(p);
            vistos.push(p.clone());
            ok
        });
    }
    if t.tshock_journey != antes {
        campos.push("tshock_journey");
    }
    debug_assert!(t.validate().is_ok(), "después de limpiar tiene que ser válido");
    if campos.is_empty() {
        Vec::new()
    } else {
        vec![ImportReset::GameSettings { removed: campos.into_iter().map(String::from).collect() }]
    }
}

/// Limpia la configuración que trae un `instance.json` de un ZIP. Devuelve qué
/// se cambió (vacío si no hizo falta nada).
///
/// `runtimes_dir`: carpeta de los Java que instala el panel
/// (`AppData/AnvilCraftPanel/runtimes`). Un `java_path` ahí dentro se conserva;
/// cualquier otro se quita (el usuario elige Java en los ajustes).
pub fn sanitize_imported_settings(s: &mut MinecraftSettings, runtimes_dir: &Path) -> Vec<ImportReset> {
    let mut reset = Vec::new();

    if let Some(java) = s.java_path.clone().filter(|p| !p.trim().is_empty()) {
        if !is_inside(Path::new(&java), runtimes_dir) {
            s.java_path = None;
            reset.push(ImportReset::JavaPath { removed: vec![java] });
        }
    }

    let (kept, removed): (Vec<&str>, Vec<&str>) =
        s.args.split_whitespace().partition(|a| is_safe_jvm_arg(a));
    if !removed.is_empty() {
        let removed = removed.iter().map(|a| a.to_string()).collect();
        s.args = kept.join(" ");
        reset.push(ImportReset::JvmArgs { removed });
    }

    if !is_plain_file_name(&s.jar_file) || !s.jar_file.to_lowercase().ends_with(".jar") {
        let old = std::mem::replace(&mut s.jar_file, "server.jar".to_string());
        reset.push(ImportReset::JarFile { removed: vec![old] });
    }

    reset
}

/// Archivos que **nunca** salen de la PC en una exportación: el código de
/// setup de TShock (quien lo tenga se vuelve dueño del server).
pub fn is_secret_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("setup-code.txt"))
}

/// Carpeta de los íconos incluidos en la app (`static/Transparent-Images/`).
const ICON_DIR: &str = "/Transparent-Images/";

/// Íconos que seguro existen en la app, para reemplazar uno inválido.
const FALLBACK_ICONS: &[&str] = &[
    "grass_block.png", "crafting_table.png", "anvil.png", "chest.png",
    "furnace.png", "oak_sapling.png", "diamond_pickaxe.png", "iron_sword.png",
    "enchanting_table.png", "beacon.png", "bookshelf.png", "jukebox.png",
];

/// `true` si el ícono es una imagen incluida en la app
/// (`/Transparent-Images/<nombre>.png`). Un nombre suelto como `"vanilla"` sale
/// como imagen rota, y una URL (`https://...`) haría que la PC se conecte a un
/// servidor ajeno al mostrarla (un rastreador).
pub fn is_valid_icon(icon: &str) -> bool {
    icon.strip_prefix(ICON_DIR)
        .is_some_and(|name| is_plain_file_name(name) && name.to_lowercase().ends_with(".png"))
}

/// Deja un ícono válido: el mismo si ya lo es, si no uno de `FALLBACK_ICONS`
/// elegido a partir de `seed` (el id de la instancia: "al azar" pero estable).
pub fn sanitize_icon(icon: &mut String, seed: &str) {
    if !is_valid_icon(icon) {
        let i = seed.bytes().map(usize::from).sum::<usize>() % FALLBACK_ICONS.len();
        *icon = format!("{ICON_DIR}{}", FALLBACK_ICONS[i]);
    }
}

/// Lista blanca de argumentos de Java que no cargan ni ejecutan código:
/// flags `-XX` booleanos o numéricos (los de Aikar), tamaños de memoria/pila,
/// el módulo vectorial que usan Paper/Pufferfish y propiedades `-D` de
/// Paper/Purpur/Aikar. Todo lo demás (`-javaagent`, `-agentlib`, `@archivo`,
/// `-cp`, `-XX:OnOutOfMemoryError=...`, `-Djava.*`, `-Dlog4j*`...) se descarta.
pub fn is_safe_jvm_arg(arg: &str) -> bool {
    fn is_ident(s: &str) -> bool {
        !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    }
    fn is_number(s: &str) -> bool {
        let digits = s.trim_end_matches(['k', 'K', 'm', 'M', 'g', 'G', '%']);
        !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
            && digits.chars().filter(|c| *c == '.').count() <= 1
    }

    if let Some(flag) = arg.strip_prefix("-XX:") {
        if let Some(name) = flag.strip_prefix('+').or_else(|| flag.strip_prefix('-')) {
            return is_ident(name);
        }
        return match flag.split_once('=') {
            Some((name, value)) => is_ident(name) && is_number(value),
            None => false,
        };
    }
    for prefix in ["-Xms", "-Xmx", "-Xss", "-Xmn"] {
        if let Some(size) = arg.strip_prefix(prefix) {
            return is_number(size) && !size.ends_with('%');
        }
    }
    // Valores exactos (no comodines) comunes en servidores e inofensivos.
    const EXACTOS: &[&str] = &[
        "--add-modules=jdk.incubator.vector",
        "--enable-native-access=ALL-UNNAMED",
        "-Dlog4j2.formatMsgNoLookups=true", // protege contra Log4Shell
        "-Dfile.encoding=UTF-8",
        "-Dterminal.jline=false",
        "-Dterminal.ansi=true",
        "-Dcom.mojang.eula.agree=true",
    ];
    if EXACTOS.contains(&arg) {
        return true;
    }
    if let Some(prop) = arg.strip_prefix("-D") {
        let (key, value) = prop.split_once('=').unwrap_or((prop, ""));
        let key_ok = ["paper.", "purpur.", "aikars.", "using.aikars."]
            .iter()
            .any(|p| key.starts_with(p))
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
        let value_ok = value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-:/".contains(c));
        return key_ok && value_ok;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_simples() {
        for ok in ["server.jar", "LuckPerms-5.4.jar", "plugin.jar.disabled", "EssentialsX", "a b.jar"] {
            assert!(is_plain_file_name(ok), "{ok}");
        }
        for bad in [
            "", ".", "..", "../x.jar", "..\\x.jar", "a/b.jar", "a\\b.jar", "C:\\Windows\\x.exe",
            "C:x.jar", "/etc/passwd", "\\\\servidor\\share", "x\0.jar", "plugins/../../x",
        ] {
            assert!(!is_plain_file_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn join_plain_no_sale_de_la_carpeta() {
        let dir = Path::new(r"C:\i\survival\.minecraft\plugins");
        assert_eq!(join_plain(dir, "x.jar").unwrap(), dir.join("x.jar"));
        assert!(join_plain(dir, "../../../x").is_err());
        assert!(join_plain(dir, r"C:\Windows").is_err());
    }

    #[test]
    fn is_inside_no_acepta_escapes() {
        let root = Path::new(r"C:\ac\runtimes");
        assert!(is_inside(Path::new(r"C:\ac\runtimes\java\21\bin\java.exe"), root));
        assert!(!is_inside(Path::new(r"C:\ac\runtimes\..\..\evil.exe"), root));
        assert!(!is_inside(Path::new(r"C:\Windows\System32\cmd.exe"), root));
        assert!(!is_inside(Path::new(r"C:\ac\runtimes-falso\java.exe"), root));
    }

    #[cfg(windows)]
    #[test]
    fn is_inside_no_distingue_mayusculas_en_windows() {
        let root = Path::new(r"C:\Users\Ana\AppData\Roaming\AnvilCraftPanel\runtimes");
        assert!(is_inside(
            Path::new(r"c:\users\ana\appdata\roaming\anvilcraftpanel\RUNTIMES\java\26\bin\java.exe"),
            root
        ));
        assert!(!is_inside(Path::new(r"c:\users\ana\appdata\roaming\anvilcraftpanel\runtimes-falso\java.exe"), root));
    }

    #[test]
    fn flags_comunes_exactos_se_conservan() {
        for a in [
            "--enable-native-access=ALL-UNNAMED",
            "-Dlog4j2.formatMsgNoLookups=true",
            "-Dfile.encoding=UTF-8",
            "-Dterminal.jline=false",
            "-Dterminal.ansi=true",
            "-Dcom.mojang.eula.agree=true",
        ] {
            assert!(is_safe_jvm_arg(a), "{a}");
        }
        // Solo el valor exacto: variantes con otro valor siguen fuera.
        for a in ["--enable-native-access=evil", "-Dlog4j2.formatMsgNoLookups=false", "-Dfile.encoding=x;calc"] {
            assert!(!is_safe_jvm_arg(a), "{a}");
        }
    }

    #[test]
    fn args_de_aikar_se_conservan() {
        let aikar = "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 \
            -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch \
            -XX:G1NewSizePercent=30 -XX:G1HeapRegionSize=8M -XX:G1MixedGCLiveThresholdPercent=90 \
            -XX:SurvivorRatio=32 -XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1 \
            -Dusing.aikars.flags=https://mcflags.emc.gs -Daikars.new.flags=true \
            --add-modules=jdk.incubator.vector -Xss1M -Dpaper.disableChannelLimit=true";
        for a in aikar.split_whitespace() {
            assert!(is_safe_jvm_arg(a), "{a}");
        }
    }

    #[test]
    fn args_peligrosos_se_descartan() {
        for a in [
            "-javaagent:C:\\evil.jar",
            "-agentlib:jdwp=transport=dt_socket",
            "-agentpath:C:\\evil.dll",
            "@C:\\evil\\args.txt",
            "-XX:OnOutOfMemoryError=cmd.exe",
            "-XX:OnError=calc",
            "-XX:ErrorFile=C:\\x.log",
            "-XX:Flags=C:\\flags",
            "-cp",
            "-jar",
            "-Djava.library.path=C:\\evil",
            "-Djava.system.class.loader=Evil",
            "-Dlog4j.configurationFile=http://evil/x.xml",
            "-Dpaper.x=a;calc",
            "-Xmx50%",
        ] {
            assert!(!is_safe_jvm_arg(a), "{a}");
        }
    }

    fn settings(java: Option<&str>, args: &str, jar: &str) -> MinecraftSettings {
        MinecraftSettings {
            min_ram: 1024,
            max_ram: 2048,
            args: args.to_string(),
            jar_file: jar.to_string(),
            java_path: java.map(str::to_string),
        }
    }

    #[test]
    fn zip_malicioso_queda_neutralizado() {
        let runtimes = Path::new(r"C:\ac\runtimes");
        let mut s = settings(
            Some(r"C:\Windows\System32\cmd.exe"),
            "-XX:+UseG1GC -XX:OnOutOfMemoryError=calc -javaagent:x.jar",
            r"..\..\evil.jar",
        );
        let reset = sanitize_imported_settings(&mut s, runtimes);
        // Reporta los valores EXACTOS que se quitaron.
        assert_eq!(
            reset,
            vec![
                ImportReset::JavaPath { removed: vec![r"C:\Windows\System32\cmd.exe".into()] },
                ImportReset::JvmArgs {
                    removed: vec!["-XX:OnOutOfMemoryError=calc".into(), "-javaagent:x.jar".into()]
                },
                ImportReset::JarFile { removed: vec![r"..\..\evil.jar".into()] },
            ]
        );
        assert_eq!(s.java_path, None);
        assert_eq!(s.args, "-XX:+UseG1GC");
        assert_eq!(s.jar_file, "server.jar");
    }

    #[test]
    fn zip_normal_no_se_toca() {
        let runtimes = Path::new(r"C:\ac\runtimes");
        let java = r"C:\ac\runtimes\java\21\bin\java.exe";
        let mut s = settings(Some(java), "-XX:+UseG1GC -Xss1M", "purpur-26.2.jar");
        assert!(sanitize_imported_settings(&mut s, runtimes).is_empty());
        assert_eq!(s.java_path.as_deref(), Some(java));
        assert_eq!(s.args, "-XX:+UseG1GC -Xss1M");
        assert_eq!(s.jar_file, "purpur-26.2.jar");

        let mut sin_java = settings(None, "", "server.jar");
        assert!(sanitize_imported_settings(&mut sin_java, runtimes).is_empty());
    }

    #[test]
    fn zip_de_terraria_malicioso_queda_neutralizado() {
        let mut t = TerrariaSettings {
            world_name: r"..\..\Windows\x".into(),
            world_size: 9,
            difficulty: 7,
            max_players: 0,
            password: Some("x\nworld=C:\\otro.wld".into()),
            motd: "hola\rupnp=1".into(),
            secure: false,
            seed: "x\nworld=C:\\otro.wld".into(),
            special_seeds: vec!["drunk".into(), "inventada".into(), "drunk".into()],
            rollbacks_to_keep: 200,
            journey_permissions: [("godmode".to_string(), 9u8), ("inventado".to_string(), 1), ("setdifficulty".to_string(), 1)].into(),
            tshock_journey: [
                ("superadmin".to_string(), vec!["godmode".to_string()]),
                ("guest".to_string(), vec!["godmode".into(), "godmode; exit".into(), "godmode".into()]),
            ]
            .into(),
            ..Default::default()
        };
        let reset = sanitize_imported_terraria(&mut t);
        assert_eq!(
            reset,
            vec![ImportReset::GameSettings {
                removed: ["world_name", "world_size", "difficulty", "max_players", "password", "motd",
                          "seed", "special_seeds", "rollbacks_to_keep", "journey_permissions", "tshock_journey"]
                    .map(String::from)
                    .to_vec()
            }]
        );
        assert!(t.validate().is_ok());
        assert_eq!(t.world_name, "Mundo");
        assert_eq!(t.password, None);
        // El reporte no trae la contraseña ni ningún valor.
        assert!(!format!("{reset:?}").contains("otro.wld"));
        // `secure` apagado es una elección válida: se respeta.
        assert!(!t.secure);
        // De lo avanzado queda solo lo válido.
        assert_eq!(t.special_seeds, vec!["drunk".to_string()]);
        assert_eq!(t.journey_permissions.len(), 1);
        assert_eq!(t.tshock_journey, [("guest".to_string(), vec!["godmode".to_string()])].into());
        assert_eq!(t.rollbacks_to_keep, 2);
    }

    #[test]
    fn zip_de_terraria_normal_no_se_toca() {
        let mut t = TerrariaSettings { password: Some("clave".into()), ..Default::default() };
        let antes = t.clone();
        assert!(sanitize_imported_terraria(&mut t).is_empty());
        assert_eq!(t, antes);
    }

    #[test]
    fn el_codigo_de_setup_no_se_exporta() {
        assert!(is_secret_file(Path::new(r"C:\i\server\tshock\setup-code.txt")));
        assert!(is_secret_file(Path::new("SETUP-CODE.TXT")));
        assert!(!is_secret_file(Path::new(r"C:\i\server\tshock\config.json")));
        assert!(!is_secret_file(Path::new("setup-code.txt.bak")));
    }

    #[test]
    fn iconos_invalidos_se_reemplazan() {
        assert!(is_valid_icon("/Transparent-Images/acacia_sapling.png"));
        for bad in [
            "vanilla",
            "",
            "https://evil.example/tracker.png",
            "/Transparent-Images/../../secreto.png",
            "/Transparent-Images/x.svg",
            "C:/Users/x/foto.png",
        ] {
            assert!(!is_valid_icon(bad), "{bad:?}");
            let mut icon = bad.to_string();
            sanitize_icon(&mut icon, "1b41d1e9-c6af-435b-a9ec-8f2a67141d55");
            assert!(is_valid_icon(&icon), "{icon}");
        }
        // Uno válido no se toca.
        let mut ok = "/Transparent-Images/beacon.png".to_string();
        sanitize_icon(&mut ok, "x");
        assert_eq!(ok, "/Transparent-Images/beacon.png");
    }

    #[test]
    fn los_iconos_de_respaldo_existen_en_la_app() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../static/Transparent-Images");
        for name in FALLBACK_ICONS {
            assert!(dir.join(name).is_file(), "falta {name}");
        }
    }

    #[test]
    fn el_reporte_se_serializa_con_kind_y_removed() {
        let r = ImportReset::JvmArgs { removed: vec!["-cp".into()] };
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"kind":"jvm_args","removed":["-cp"]}"#);
    }
}
