//! The mark a tile can carry: raised or lowered. In the text form it follows
//! the code with no space (`he+`, `pa-`). The mark says only that the ground
//! of the tile stands above or below its flat; how much is the kind's `rise`
//! and the layout's business (`layout/height/hills.rs`).

use crate::kinds::{rules, TileKind};

/// The mark a tile can carry: its ground stands above or below its flat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lift {
    /// Written `+` after the code in the text form.
    Raised,
    /// Written `-` after the code in the text form.
    Lowered,
}

impl Lift {
    /// The character that writes the mark in the text form.
    pub(crate) fn mark(self) -> char {
        match self {
            Lift::Raised => '+',
            Lift::Lowered => '-',
        }
    }

    pub(crate) fn from_mark(mark: char) -> Option<Lift> {
        match mark {
            '+' => Some(Lift::Raised),
            '-' => Some(Lift::Lowered),
            _ => None,
        }
    }

    /// Why a tile of `kind` cannot carry a mark, or `None` when it can: water
    /// stands at one level, so open water, a pond and a water line cannot.
    /// Land and the raised and planted lines can.
    pub(crate) fn refused_on(kind: TileKind) -> Option<&'static str> {
        rules(kind).role.water()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::{LineFamily, LineRules, Role};

    #[test]
    fn a_mark_is_one_character_and_is_read_back() {
        for lift in [Lift::Raised, Lift::Lowered] {
            assert_eq!(Lift::from_mark(lift.mark()), Some(lift));
        }
        assert_eq!(Lift::from_mark('x'), None);
    }

    #[test]
    fn only_water_refuses_a_mark_and_it_is_decided_from_the_role() {
        for kind in TileKind::ALL {
            let water = matches!(
                rules(kind).role,
                Role::OpenWater(_)
                    | Role::Pool(_)
                    | Role::Line(LineRules {
                        family: LineFamily::Water(_),
                        ..
                    })
            );
            assert_eq!(Lift::refused_on(kind).is_some(), water, "{kind:?}");
        }
        assert_eq!(Lift::refused_on(TileKind::Lake), Some("open water"));
        assert_eq!(Lift::refused_on(TileKind::Dike), None);
        assert_eq!(Lift::refused_on(TileKind::Willows), None);
    }
}
