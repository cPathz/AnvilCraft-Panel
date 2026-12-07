//! Política de comandos para la IA: el **mecanismo**, común a todos los
//! juegos (`docs/AGENT_MCP.md` §6). Las **listas** son de cada juego
//! (`GameStrategy::command_policy`); un juego que no tiene la suya usa
//! `CommandPolicy::CLOSED`: todo necesita aprobación.
//!
//! La IA **no** decide qué es seguro: lo decide la lista, en el panel.
//! - **Seguro**: se ejecuta directo (lectura o inofensivo).
//! - **Prohibido**: nunca por IA, ni con aprobación (decisión D1). El dueño
//!   los ejecuta desde la consola del panel.
//! - **Todo lo demás** (incluidos comandos de plugins desconocidos):
//!   requiere aprobación humana en el panel. Es una lista **blanca**: lo que
//!   no conocemos no corre solo.
//!
//! Solo aplica a lo que llega por el bridge. La consola humana del panel no
//! pasa por aquí.

/// Más largo que esto no es un comando razonable para la IA.
pub const MAX_COMMAND_LEN: usize = 256;

/// Las listas de un juego. Se comparan con la raíz ya normalizada (en
/// minúsculas, sin `/` delante y sin prefijo `algo:`).
#[derive(Debug, PartialEq)]
pub struct CommandPolicy {
    /// Raíces que se ejecutan directo.
    pub safe_roots: &'static [&'static str],
    /// Raíz + subcomando que se ejecutan directo (la raíz sola no es segura).
    pub safe_subcommands: &'static [(&'static str, &'static str)],
    /// Raíces que la IA nunca puede ejecutar.
    pub forbidden_roots: &'static [&'static str],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Se ejecuta directo.
    Allow,
    /// Necesita que el dueño lo apruebe en el panel.
    NeedsApproval { root: String },
    /// Nunca por IA.
    Forbidden { root: String },
    /// No es un comando válido (vacío, varias líneas, caracteres de control, muy largo).
    Invalid { reason: &'static str },
}

impl CommandPolicy {
    /// Sin listas: nada se ejecuta solo. Es lo que tiene un juego que todavía
    /// no definió su política (cerrado por defecto).
    pub const CLOSED: CommandPolicy = CommandPolicy {
        safe_roots: &[],
        safe_subcommands: &[],
        forbidden_roots: &[],
    };

    /// Clasifica un comando que pide la IA. Normaliza antes de decidir para
    /// que `/OP x`, `  op x`, `minecraft:op x` o `Op\tx` caigan igual que
    /// `op x`.
    pub fn classify(&self, command: &str) -> Decision {
        if command.len() > MAX_COMMAND_LEN {
            return Decision::Invalid { reason: "Command is too long" };
        }
        if command.chars().any(|c| c == '\n' || c == '\r') {
            return Decision::Invalid { reason: "Command must be a single line" };
        }
        if command.chars().any(|c| c.is_control() && c != '\t') {
            return Decision::Invalid { reason: "Command contains control characters" };
        }

        // `/op` y también `.op`: TShock acepta `.` como prefijo de comando
        // "silencioso". Quitarlo también en Minecraft solo es más estricto.
        let trimmed = command.trim().trim_start_matches(['/', '.']).trim_start();
        let mut words = trimmed.split_whitespace();
        let Some(first) = words.next() else {
            return Decision::Invalid { reason: "Empty command" };
        };
        // `minecraft:op`, `bukkit:reload`, `essentials:sudo` → la parte después de `:`.
        let root = first.rsplit(':').next().unwrap_or(first).to_lowercase();
        let sub = words.next().map(str::to_lowercase);

        if self.forbidden_roots.contains(&root.as_str()) {
            return Decision::Forbidden { root };
        }
        if self.safe_roots.contains(&root.as_str()) {
            return Decision::Allow;
        }
        if let Some(sub) = sub.as_deref() {
            if self.safe_subcommands.iter().any(|(r, s)| *r == root && *s == sub) {
                return Decision::Allow;
            }
        }
        Decision::NeedsApproval { root }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una política de juguete para probar el mecanismo sin depender de un juego.
    const PRUEBA: CommandPolicy = CommandPolicy {
        safe_roots: &["list"],
        safe_subcommands: &[("whitelist", "list")],
        forbidden_roots: &["op"],
    };

    #[test]
    fn normaliza_antes_de_decidir() {
        for c in ["op x", "/op x", "//op x", ".op x", "./op x", "   op x", "OP x", "Op\tx", "juego:op x", "JUEGO:OP x"] {
            assert!(matches!(PRUEBA.classify(c), Decision::Forbidden { .. }), "{c:?}");
        }
        for c in ["list", "/LIST", "whitelist list", "Whitelist LIST"] {
            assert_eq!(PRUEBA.classify(c), Decision::Allow, "{c:?}");
        }
        assert!(matches!(PRUEBA.classify("whitelist add x"), Decision::NeedsApproval { .. }));
    }

    #[test]
    fn cerrada_no_ejecuta_nada_solo() {
        // Un juego sin política propia: ni lo que sería seguro en otro juego.
        for c in ["list", "help", "say hola", "save", "exit", "op x", "stop"] {
            assert!(
                matches!(CommandPolicy::CLOSED.classify(c), Decision::NeedsApproval { .. }),
                "{c:?} fue {:?}",
                CommandPolicy::CLOSED.classify(c)
            );
        }
    }

    #[test]
    fn invalidos() {
        for p in [&PRUEBA, &CommandPolicy::CLOSED] {
            assert!(matches!(p.classify(""), Decision::Invalid { .. }));
            assert!(matches!(p.classify("   "), Decision::Invalid { .. }));
            assert!(matches!(p.classify("/"), Decision::Invalid { .. }));
            assert!(matches!(p.classify("list\nop x"), Decision::Invalid { .. }));
            assert!(matches!(p.classify("list\rop x"), Decision::Invalid { .. }));
            assert!(matches!(p.classify("say \u{1b}[31mhola"), Decision::Invalid { .. }));
            assert!(matches!(p.classify(&"a".repeat(MAX_COMMAND_LEN + 1)), Decision::Invalid { .. }));
        }
    }
}
