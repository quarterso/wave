//! Keybindings: parse "Cmd+Shift+P", bind a chord to a command id, find conflicts.

use std::collections::BTreeMap;
use std::fmt;

/// Modifier keys. `Cmd` is the platform primary key (Command on macOS, Ctrl elsewhere).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Mods {
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// One key press with modifiers. The key is stored uppercased for letters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Chord {
    pub mods: Mods,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyError {
    Empty,
    UnknownModifier(String),
    NoKey(String),
}

impl Chord {
    /// Parse "Cmd+Shift+P", "ctrl+`", "F5". Modifier order and case do not matter.
    pub fn parse(s: &str) -> Result<Chord, KeyError> {
        let s = s.trim();
        if s.is_empty() {
            return Err(KeyError::Empty);
        }
        // A literal "+" key is written "Cmd++".
        let (head, key) = if let Some(h) = s.strip_suffix("++") {
            (h, "+".to_string())
        } else {
            match s.rsplit_once('+') {
                Some((h, k)) => (h, k.trim().to_string()),
                None => ("", s.to_string()),
            }
        };
        if key.is_empty() {
            return Err(KeyError::NoKey(s.to_string()));
        }
        let mut mods = Mods::default();
        for m in head.split('+').map(str::trim).filter(|m| !m.is_empty()) {
            match m.to_ascii_lowercase().as_str() {
                "cmd" | "command" | "meta" | "super" | "mod" => mods.cmd = true,
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "option" | "opt" => mods.alt = true,
                "shift" => mods.shift = true,
                _ => return Err(KeyError::UnknownModifier(m.to_string())),
            }
        }
        let key = if key.chars().count() == 1 {
            key.to_uppercase()
        } else {
            capitalize(&key)
        };
        Ok(Chord { mods, key })
    }
}

fn capitalize(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut c = lower.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.mods;
        for (on, name) in [
            (m.cmd, "Cmd"),
            (m.ctrl, "Ctrl"),
            (m.alt, "Alt"),
            (m.shift, "Shift"),
        ] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.key)
    }
}

/// A chord was already bound to another command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub chord: Chord,
    pub existing: String,
    pub wanted: String,
}

/// Chord to command id. One command may have several chords; one chord has one command.
#[derive(Debug, Clone, Default)]
pub struct Keymap {
    by_chord: BTreeMap<Chord, String>,
}

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind, refusing a chord that already points at a different command.
    pub fn bind(&mut self, chord: Chord, command: &str) -> Result<(), Conflict> {
        if let Some(existing) = self.by_chord.get(&chord) {
            if existing != command {
                return Err(Conflict {
                    chord,
                    existing: existing.clone(),
                    wanted: command.into(),
                });
            }
            return Ok(());
        }
        self.by_chord.insert(chord, command.to_string());
        Ok(())
    }

    /// Bind or move a chord, as a user setting does. Returns the command it took it from.
    pub fn rebind(&mut self, chord: Chord, command: &str) -> Option<String> {
        self.by_chord
            .insert(chord, command.to_string())
            .filter(|old| old != command)
    }

    pub fn unbind(&mut self, chord: &Chord) -> Option<String> {
        self.by_chord.remove(chord)
    }

    pub fn lookup(&self, chord: &Chord) -> Option<&str> {
        self.by_chord.get(chord).map(String::as_str)
    }

    /// Every chord for a command, sorted.
    pub fn chords_for(&self, command: &str) -> Vec<&Chord> {
        self.by_chord
            .iter()
            .filter(|(_, c)| *c == command)
            .map(|(k, _)| k)
            .collect()
    }
}

/// The default bindings every app ships with. Ids match `base_palette`.
pub fn base_keymap() -> Keymap {
    let mut k = Keymap::new();
    for (chord, id) in [
        ("Cmd+Shift+P", "app.palette"),
        ("Cmd+O", "app.open"),
        ("Cmd+,", "app.settings"),
        ("Cmd+W", "tab.close"),
        ("Ctrl+Tab", "tab.next"),
        ("Ctrl+Shift+Tab", "tab.prev"),
        ("Cmd+1", "view.tree"),
        ("Cmd+J", "view.panels"),
        ("Cmd+Alt+T", "view.theme"),
    ] {
        k.bind(Chord::parse(chord).expect("base chords parse"), id)
            .expect("base chords are unique");
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_is_order_and_case_blind() {
        let a = Chord::parse("Cmd+Shift+P").unwrap();
        let b = Chord::parse("shift+cmd+p").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.to_string(), "Cmd+Shift+P");
        assert_eq!(Chord::parse("f5").unwrap().to_string(), "F5");
        assert_eq!(Chord::parse("Cmd++").unwrap().key, "+");
        assert_eq!(
            Chord::parse("Hyper+X"),
            Err(KeyError::UnknownModifier("Hyper".into()))
        );
        assert_eq!(Chord::parse(" "), Err(KeyError::Empty));
    }

    #[test]
    fn conflicts_are_refused_and_rebind_moves() {
        let mut k = base_keymap();
        let c = Chord::parse("Cmd+O").unwrap();
        let err = k.bind(c.clone(), "voltage.open-bom").unwrap_err();
        assert_eq!(err.existing, "app.open");
        assert!(k.bind(c.clone(), "app.open").is_ok());
        assert_eq!(
            k.rebind(c.clone(), "voltage.open-bom").as_deref(),
            Some("app.open")
        );
        assert_eq!(k.lookup(&c), Some("voltage.open-bom"));
        assert!(k.chords_for("app.open").is_empty());
    }
}
