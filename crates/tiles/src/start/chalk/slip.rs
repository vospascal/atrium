//! The slipped stretch: chalk lowered at the sea, which the height reads as ground that has
//! slipped into ledges (`layout/height/ledges.rs`), as at Folkestone Warren. A strip two tiles
//! wide, one where it begins.

use super::stretches::Stretches;

/// How wide the slipped ground is, in tiles, and over how many tiles from its start it is half
/// that.
const WIDTH: f64 = 2.0;
const NARROW_FOR: f64 = 1.5;

#[derive(Clone, Copy, Debug)]
pub(super) struct Slip {
    start: f64,
}

impl Slip {
    pub(super) fn draw(stretches: &Stretches) -> Slip {
        Slip {
            start: stretches.slip_start,
        }
    }

    /// How far behind the shore the slipped ground reaches at `y`, in tiles: 0 where none has.
    pub(super) fn width(&self, y: f64) -> f64 {
        if y < self.start {
            0.0
        } else if y < self.start + NARROW_FOR {
            0.5 * WIDTH
        } else {
            WIDTH
        }
    }
}
