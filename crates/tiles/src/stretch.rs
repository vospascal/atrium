//! A stretch of a path: one straight piece of the line of the generated path or of a drawn way, with the
//! kind of path it is. What a piece of ground carries of the paths that come near it (`Pieces::paths`).

use crate::way::WayKind;

/// One straight piece of a path, from one point of its line to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// Where it starts, east and north in metres.
    pub from: (f64, f64),
    /// Where it ends, east and north in metres.
    pub to: (f64, f64),
    /// What sort of path it is: how wide it is drawn and whether it is a track's two ruts.
    pub kind: WayKind,
}

impl Stretch {
    /// How wide the path is drawn, in metres, without its edge.
    pub fn width(&self) -> f64 {
        self.kind.width()
    }

    /// `hash` with this stretch mixed in, for a piece's fingerprint: a path that moves or changes
    /// its width changes the pieces it reaches.
    pub(crate) fn mixed_into(&self, hash: u64) -> u64 {
        [self.from.0, self.from.1, self.to.0, self.to.1, self.width()]
            .into_iter()
            .map(f64::to_bits)
            .fold(hash, |hash, bits| {
                (hash ^ bits).wrapping_mul(0x0000_0100_0000_01b3)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stretch_that_moves_or_changes_its_kind_is_another_print() {
        let stretch = Stretch {
            from: (0.0, 0.0),
            to: (10.0, 2.0),
            kind: WayKind::Footpath,
        };
        assert_eq!(stretch.mixed_into(7), stretch.mixed_into(7));
        for other in [
            Stretch {
                to: (10.0, 2.5),
                ..stretch
            },
            Stretch {
                from: (0.5, 0.0),
                ..stretch
            },
            Stretch {
                kind: WayKind::Track,
                ..stretch
            },
        ] {
            assert_ne!(stretch.mixed_into(7), other.mixed_into(7));
        }
    }
}
