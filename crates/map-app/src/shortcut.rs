//! The keyboard shortcuts, read from the key as the window reports it.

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

#[cfg(test)]
mod tests {
    use super::*;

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
