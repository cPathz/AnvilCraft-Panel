//! Token del bridge: la contraseña que el agente manda en cada pedido
//! (`Authorization: Bearer <token>`).
//!
//! Vive en `AppData/AnvilCraftPanel/modules/agent_bridge/token`, un archivo
//! aparte de `settings.json` (un secreto, un archivo). Nunca se imprime en logs.

use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;

/// Menos de esto se considera un archivo dañado y se regenera.
const MIN_LEN: usize = 32;

pub fn path(app_data: &Path) -> PathBuf {
    app_data.join("modules").join("agent_bridge").join("token")
}

/// El token guardado, o uno nuevo si no hay (o está dañado).
pub fn load_or_create(app_data: &Path) -> Result<String, String> {
    match fs::read_to_string(path(app_data)) {
        Ok(t) if t.trim().len() >= MIN_LEN => Ok(t.trim().to_string()),
        _ => regenerate(app_data),
    }
}

/// Crea un token nuevo (256 bits aleatorios) y lo guarda. El anterior deja de servir.
pub fn regenerate(app_data: &Path) -> Result<String, String> {
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let file = path(app_data);
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&file, &token).map_err(|e| e.to_string())?;
    Ok(token)
}

/// Comparación en tiempo constante: no revela cuántos caracteres coinciden.
pub fn matches(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crea_reutiliza_y_regenera() {
        let dir = std::env::temp_dir().join(format!("anvil-token-{}", Uuid::new_v4()));
        let t1 = load_or_create(&dir).unwrap();
        assert_eq!(t1.len(), 64);
        assert_eq!(load_or_create(&dir).unwrap(), t1);
        let t2 = regenerate(&dir).unwrap();
        assert_ne!(t1, t2);
        assert_eq!(load_or_create(&dir).unwrap(), t2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compara_tokens() {
        assert!(matches("abc", "abc"));
        assert!(!matches("abd", "abc"));
        assert!(!matches("ab", "abc"));
        assert!(!matches("", "abc"));
    }
}
