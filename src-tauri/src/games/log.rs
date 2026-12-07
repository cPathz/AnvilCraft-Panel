//! Una línea de consola ya interpretada. Es **común a todos los juegos**: la
//! pantalla y el bridge reciben siempre este formato. Cada juego decide cómo
//! llenarlo (`GameStrategy::parse_line`); el que no sabe interpretar sus
//! líneas usa `ParsedLog::plain`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(crate = "serde")]
pub struct ParsedLog {
    pub raw: String,
    pub timestamp: Option<String>,
    pub level: LogLevel,
    pub plugin: Option<String>,
    pub message: String,
    pub is_stacktrace_line: bool,
    pub has_ansi_codes: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "UPPERCASE")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Fatal,
    Debug,
    Unknown,
}

impl ParsedLog {
    /// La línea tal cual, sin hora, nivel ni plugin.
    pub fn plain(raw: &str) -> Self {
        Self {
            raw: raw.to_string(),
            timestamp: None,
            level: LogLevel::Unknown,
            plugin: None,
            message: raw.to_string(),
            is_stacktrace_line: false,
            has_ansi_codes: raw.contains("\x1b["),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linea_simple_se_conserva_tal_cual() {
        let l = ParsedLog::plain("  Server started");
        assert_eq!(l.raw, "  Server started");
        assert_eq!(l.message, "  Server started");
        assert_eq!(l.level, LogLevel::Unknown);
        assert!(!l.has_ansi_codes);
        assert!(ParsedLog::plain("\x1b[32mok").has_ansi_codes);
    }
}
