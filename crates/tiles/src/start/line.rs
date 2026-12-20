//! Lines of the plane: a chain of tiles along one (what a valley, a creek and a stream are laid
//! as), a line that winds from bend to bend, and the two smooth shapes the rules bend and set
//! back their lines with.

use crate::hex::Hex;

use super::frame::{Frame, Site};
use super::noise::Dice;

/// How far apart the line is asked along x, in tiles, before a stretch is halved (`reach`).
const STEP: f64 = 0.25;
/// The shortest stretch that is halved again: under it the line is as good as upright there.
const FINEST: f64 = 1e-3;

/// The tiles of the map under the line `y_at(x)` from `from` to `to` (east of it), in order, each
/// once. Two tiles that follow each other share an edge, however steeply the line bends: a
/// stretch that would pass over a tile is halved until it does not (`reach`).
pub(super) fn along(frame: &Frame, from: f64, to: f64, y_at: impl Fn(f64) -> f64) -> Vec<Hex> {
    let mut tiles: Vec<Hex> = Vec::new();
    let steps = ((to - from) / STEP).ceil().max(0.0) as usize;
    let mut before = from;
    for step in 0..=steps {
        let x = from + STEP * step as f64;
        reach(frame, &y_at, before, x, &mut tiles);
        before = x;
    }
    tiles.retain(|hex| frame.contains(*hex));
    tiles
}

/// Adds the tile under the line at `x` to the chain, and before it whatever tiles the line
/// passes over since `before`.
fn reach(frame: &Frame, y_at: &impl Fn(f64) -> f64, before: f64, x: f64, tiles: &mut Vec<Hex>) {
    let hex = frame.hex_at(Site::new(x, y_at(x)));
    let last = tiles.last().copied();
    if last == Some(hex) {
        return;
    }
    if last.is_some_and(|last| last.distance(hex) > 1) && x - before > FINEST {
        let middle = 0.5 * (before + x);
        reach(frame, y_at, before, middle, tiles);
        reach(frame, y_at, middle, x, tiles);
    } else if !tiles.contains(&hex) {
        tiles.push(hex);
    }
}

/// 0 at 0, 1 at 1, level at both: how a line eases from one knot to the next.
pub(super) fn ease(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// A smooth hump: 1 at 0, 0 from 1 on either side, level at both.
pub(super) fn bump(offset: f64) -> f64 {
    let inside = 1.0 - offset * offset;
    if inside <= 0.0 {
        0.0
    } else {
        inside * inside
    }
}

/// A line that winds: how far it lies to one side of its course, by how far along it. Its bends
/// are knots on one side and the other in turn, each as far out as the seed says, and it is eased
/// from knot to knot; it uses only arithmetic, so every machine bends it alike.
#[derive(Clone, Debug)]
pub(super) struct Winding {
    /// `(x, offset)` of each knot, in order.
    knots: Vec<(f64, f64)>,
}

impl Winding {
    /// A line from `from`, where it is on its course, to past `to`, with a bend every `apart`
    /// tiles (the least and the most) that lies up to `room(x)` to one side.
    pub(super) fn draw(
        dice: &mut Dice,
        from: f64,
        to: f64,
        apart: (f64, f64),
        room: impl Fn(f64) -> f64,
    ) -> Winding {
        let mut knots = vec![(from, 0.0)];
        let mut side = if dice.flip() { 1.0 } else { -1.0 };
        let mut x = from + 2.0;
        while x < to + apart.1 {
            knots.push((x, side * room(x) * dice.between(0.4, 1.0)));
            side = -side;
            x += dice.between(apart.0, apart.1);
        }
        Winding { knots }
    }

    /// How far to one side of its course the line lies at `x`.
    pub(super) fn offset(&self, x: f64) -> f64 {
        let after = self
            .knots
            .iter()
            .position(|(at, _)| *at > x)
            .unwrap_or(self.knots.len() - 1)
            .max(1);
        let ((from, low), (to, high)) = (self.knots[after - 1], self.knots[after]);
        low + (high - low) * ease((x - from) / (to - from).max(1e-9))
    }
}
