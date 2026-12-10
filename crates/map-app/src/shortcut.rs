//! The keyboard shortcuts, read from the key as the window reports it.

use crate::wind::WindStep;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Undo,
    Redo,
    Save,
}

/// What Cmd and a character mean. With Shift held the window reports the
/// capital letter.
pub fn shortcut(character: &str, command: bool, shift: bool) -> Option<Shortcut> {
    if !command {
        return None;
    }
    match (character.to_lowercase().as_str(), shift) {
        ("z", false) => Some(Shortcut::Undo),
        ("z", true) => Some(Shortcut::Redo),
        ("s", false) => Some(Shortcut::Save),
        _ => None,
    }
}

/// What a key does to the wind: + and - step its speed along the Beaufort scale, and , and . turn
/// it by 22.5 degrees (anticlockwise and clockwise). Shift is not asked, so that the keys are
/// the same on a keyboard where + is a shifted =. None with Cmd held.
pub fn wind_key(character: &str, command: bool) -> Option<WindStep> {
    if command {
        return None;
    }
    match character {
        "+" | "=" => Some(WindStep::Stronger),
        "-" | "_" => Some(WindStep::Weaker),
        "." | ">" => Some(WindStep::Clockwise),
        "," | "<" => Some(WindStep::Anticlockwise),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plus_and_minus_step_the_wind_and_comma_and_full_stop_turn_it_with_or_without_shift() {
        assert_eq!(wind_key("+", false), Some(WindStep::Stronger));
        assert_eq!(wind_key("=", false), Some(WindStep::Stronger));
        assert_eq!(wind_key("-", false), Some(WindStep::Weaker));
        assert_eq!(wind_key(".", false), Some(WindStep::Clockwise));
        assert_eq!(wind_key(">", false), Some(WindStep::Clockwise));
        assert_eq!(wind_key(",", false), Some(WindStep::Anticlockwise));
        assert_eq!(wind_key("<", false), Some(WindStep::Anticlockwise));
        // not with Cmd, and not the letters the window already has
        assert_eq!(wind_key("+", true), None);
        for letter in ["t", "w", "z", "s", "a"] {
            assert_eq!(wind_key(letter, false), None);
        }
    }

    #[test]
    fn command_z_undoes_and_shift_command_z_redoes_and_command_s_saves() {
        assert_eq!(shortcut("z", true, false), Some(Shortcut::Undo));
        assert_eq!(shortcut("Z", true, true), Some(Shortcut::Redo));
        assert_eq!(shortcut("z", true, true), Some(Shortcut::Redo));
        assert_eq!(shortcut("s", true, false), Some(Shortcut::Save));
    }

    #[test]
    fn a_letter_without_command_is_not_a_shortcut() {
        assert_eq!(shortcut("z", false, false), None);
        assert_eq!(shortcut("s", false, true), None);
        assert_eq!(shortcut("x", true, false), None);
    }
}
