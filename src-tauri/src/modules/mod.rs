//! Módulos opcionales (integraciones). Reglas para que la app no se desordene:
//!
//! 1. **Una carpeta por módulo** (`modules/<id>/`), con su `mod.rs` que explica
//!    qué hace.
//! 2. **Solo usan la API pública del núcleo:** `crate::runtime` (procesos,
//!    eventos y **procesos auxiliares** como agentes de túnel:
//!    `runtime::helpers`), `crate::settings` (su configuración) y
//!    `crate::download` (descargas **verificadas** con SHA-256 y extracción
//!    segura; sin Tauri). Nada de `commands`,
//!    `loaders` ni `models` directo. El test `los_modulos_solo_usan_la_api_publica`
//!    lo hace cumplir: si un módulo se mete en el núcleo, `cargo test` falla.
//! 3. **Se compilan con su feature de Cargo** y **se activan desde Ajustes**,
//!    apagados por defecto.
//! 4. **No tocan archivos del núcleo**, salvo estas dos líneas por módulo:
//!    el `pub mod` de abajo y sus commands en `lib.rs`.

#[cfg(feature = "agent-bridge")]
pub mod agent_bridge;
#[cfg(feature = "internet-playit")]
pub mod internet;

/// Registra los módulos compilados y arranca los que estén activados.
pub fn init(app: &tauri::AppHandle) {
    #[cfg(feature = "agent-bridge")]
    agent_bridge::init(app);
    #[cfg(feature = "internet-playit")]
    internet::init(app);
    let _ = app;
}

/// Los módulos incluidos en este build. La UI solo muestra los ajustes de estos.
#[tauri::command]
pub fn available_modules() -> Vec<&'static str> {
    #[allow(unused_mut)]
    let mut modules = Vec::new();
    #[cfg(feature = "agent-bridge")]
    modules.push(agent_bridge::ID);
    #[cfg(feature = "internet-playit")]
    if internet::playit::is_supported() {
        modules.push(internet::ID);
    }
    modules
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    /// Lo único del núcleo que un módulo puede importar.
    const PERMITIDO: &[&str] = &["runtime", "settings", "modules", "download"];

    fn archivos_rs(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                archivos_rs(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }

    #[test]
    fn los_modulos_solo_usan_la_api_publica() {
        let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("modules");
        let mut archivos = Vec::new();
        archivos_rs(&raiz, &mut archivos);
        assert!(!archivos.is_empty());

        let aguja = concat!("crate", "::"); // armado así para no detectarse a sí mismo
        let mut violaciones = Vec::new();
        for archivo in &archivos {
            let texto = fs::read_to_string(archivo).unwrap();
            for (n, linea) in texto.lines().enumerate() {
                if linea.trim_start().starts_with("//") {
                    continue;
                }
                for (pos, _) in linea.match_indices(aguja) {
                    let resto = &linea[pos + aguja.len()..];
                    let destino: String = resto
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    if !PERMITIDO.contains(&destino.as_str()) {
                        violaciones.push(format!("{}:{} usa {aguja}{destino}", archivo.display(), n + 1));
                    }
                }
            }
        }
        assert!(
            violaciones.is_empty(),
            "Un módulo usa partes internas del núcleo (solo se permite {PERMITIDO:?}):\n{}",
            violaciones.join("\n")
        );
    }
}
