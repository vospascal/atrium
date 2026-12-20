//! The brow of a cliff along the coast: how many rings of raised tiles stand behind it. A raised
//! tile of a kind that stands as downs is a ring's rise higher for each ring of raised tiles
//! between it and the inland edge of its raised area (`layout/height/downs.rs`), so how deep the
//! band is along the coast is how high the cliff stands there. It keeps one depth for a long
//! stretch, then climbs or falls slowly to another, as the brow of a real cliff does (Pascal
//! 2026-12-19, of a brow that went up and down in equal humps: "it can stay at one height for
//! longer time or slope up or slowly down").

use super::noise::Dice;

/// How long the band keeps one depth, and over how long it changes to the next, in tiles: 120 to
/// 320 m level and 90 to 180 m of slope.
const LEVEL_FOR: (f64, f64) = (4.0, 11.0);
const SLOPE_FOR: (f64, f64) = (3.0, 6.0);

#[derive(Clone, Debug)]
pub(super) struct Brow {
    /// The depth of the raised band along the coast: `(y, rings)`, in order.
    knots: Vec<(f64, f64)>,
}

impl Brow {
    /// A brow along a coast `length` tiles long, of `fewest` to `most` rings.
    pub(super) fn draw(dice: &mut Dice, length: f64, fewest: f64, most: f64) -> Brow {
        let middle = 0.5 * (fewest + most);
        let mut knots = Vec::new();
        let mut y = -2.0;
        let mut rings = dice.between(middle, most);
        while y < length + 2.0 {
            knots.push((y, rings));
            y += dice.between(LEVEL_FOR.0, LEVEL_FOR.1);
            knots.push((y, rings));
            y += dice.between(SLOPE_FOR.0, SLOPE_FOR.1);
            let change = dice.between(1.0, 3.0);
            // down from the upper half of the range and up from the lower, so it stays in it
            rings = if rings > middle {
                (rings - change).max(fewest)
            } else {
                (rings + change).min(most)
            };
        }
        Brow { knots }
    }

    /// How many rings of raised tiles stand behind the cliff at `y`.
    pub(super) fn rings(&self, y: f64) -> f64 {
        let after = self
            .knots
            .iter()
            .position(|(at, _)| *at > y)
            .unwrap_or(self.knots.len() - 1)
            .max(1);
        let ((from, low), (to, high)) = (self.knots[after - 1], self.knots[after]);
        let share = ((y - from) / (to - from).max(1e-9)).clamp(0.0, 1.0);
        low + (high - low) * share
    }
}
