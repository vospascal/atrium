//! The salt marsh: on the north bank of the mouth, between the river and its
//! own dike, which lies further back there than inland. The marsh is the first
//! stretch of the bank, from the foredune to where the wood belt ends; past that
//! the same bank is a wet foreland of pasture and damp meadow. The marsh grows
//! its own creeks when the map is made into a layout, and they run to the sea.

use crate::hex::Hex;
use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::noise::Dice;
use super::belts::Belts;

const SALT_MARSH: u64 = 0x4D415253;

/// How far the dike ramps back to its inland distance once the marsh is behind, in tile units.
const RAMP: f64 = 1.5;

#[derive(Clone, Debug)]
pub(super) struct Marsh {
    /// How much further back its dike lies than the dike inland, in tile units.
    extra_setback: f64,
    /// The marsh ends where the wood belt does.
    end_x: f64,
}

impl Marsh {
    pub(super) fn draw(belts: &Belts, seed: u64) -> Marsh {
        let mut dice = Dice::new(seed, SALT_MARSH);
        Marsh {
            extra_setback: dice.between(0.8, 1.2),
            end_x: belts.wood_end,
        }
    }

    /// How much further back than inland the north dike lies at `x`: all of it
    /// along the marsh, then none within `RAMP` further east.
    pub(super) fn setback_at(&self, x: f64) -> f64 {
        self.extra_setback * (1.0 - ((x - self.end_x) / RAMP).clamp(0.0, 1.0))
    }

    /// Whether a site east of the foredune and west of `end_x` is the marsh's.
    pub(super) fn covers(&self, x: f64) -> bool {
        x < self.end_x
    }

    pub(super) fn paint(canvas: &mut Canvas, hex: Hex) {
        canvas.claim(hex, TileKind::Marsh);
    }
}
