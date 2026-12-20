//! Where a dry valley cuts the down (`layout/valleys.rs`): the down stands over a valley as if it were raised, and
//! here it is cut down to the valley's floor along the valley's middle lines, with a rounded floor and each side
//! rising from it at the valley's own slope until it meets the down, into which it rounds at its shoulder.
//!
//! Reads: the valleys (their floors' middle lines, floors, sides and the way inland) and how high the downs stand
//! at most; it is noted over each valley's reach (`prints.rs`).

use crate::kinds::TileKind;
use crate::layout::valleys::Valley;
use crate::point::{smooth_min, Point};

/// Over how many metres of height a valley's side rounds into the down at its shoulder: by eye, as the brow of a
/// scarp (`downs::SCARP_BROW`).
const SHOULDER: f64 = 4.0;

/// The valleys cut into the downs of a map, and how far from its floor each may cut the down.
#[derive(Debug)]
pub(super) struct Cuts {
    valleys: Vec<Valley>,
    /// For each valley, the box beyond which its sides stand over the highest down, and so cut nothing.
    boxes: Vec<(Point, Point)>,
}

impl Cuts {
    /// The cuts of `valleys` into downs that stand at most `highest` metres over their level, or `None` when there
    /// are none.
    pub(super) fn new(valleys: Vec<Valley>, highest: f64) -> Option<Cuts> {
        if valleys.is_empty() {
            return None;
        }
        let boxes = valleys
            .iter()
            .map(|valley| {
                let lowest = valley
                    .floor
                    .iter()
                    .flat_map(|stretch| stretch.floors)
                    .fold(f64::INFINITY, f64::min);
                let gentlest = valley.sides[0].min(valley.sides[1]);
                let reach = 2.0 * valley.half_floor + (highest - lowest + SHOULDER) / gentlest;
                let (mut low, mut high) = (
                    Point::new(f64::INFINITY, f64::INFINITY),
                    Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
                );
                for stretch in &valley.floor {
                    for end in [stretch.from, stretch.to] {
                        low = Point::new(low.x.min(end.x), low.y.min(end.y));
                        high = Point::new(high.x.max(end.x), high.y.max(end.y));
                    }
                }
                (
                    low - Point::new(reach, reach),
                    high + Point::new(reach, reach),
                )
            })
            .collect();
        Some(Cuts { valleys, boxes })
    }

    /// The down at `point` of the ground `ground`, standing `down` metres over its level, with every valley of that
    /// ground cut into it.
    pub(super) fn cut(&self, point: Point, ground: TileKind, down: f64) -> f64 {
        let mut cut = down;
        for (valley, (low, high)) in self.valleys.iter().zip(&self.boxes) {
            let inside =
                point.x >= low.x && point.x <= high.x && point.y >= low.y && point.y <= high.y;
            if valley.kind != ground || !inside {
                continue;
            }
            cut = smooth_min(cut, side(valley, point), SHOULDER);
        }
        cut
    }

    /// Each valley, as the box it may cut the down in and what it is made of.
    pub(super) fn each(&self, mut visit: impl FnMut(Point, Point, &Valley)) {
        for (valley, (low, high)) in self.valleys.iter().zip(&self.boxes) {
            visit(*low, *high, valley);
        }
    }
}

/// How high the ground of `valley` stands at `point` over its kind's level: the least, over the stretches of its
/// middle lines, of the floor at the nearest place of the stretch, rounded over the floor's width, and the side
/// `point` is on rising from it at that side's slope. The least of each stretch's own, and not the one of the
/// nearest stretch: where the middle line bends, the nearest stretch changes from one side of the bend to the other
/// with a floor that is not the same, and the ground stepped there by a metre and a half.
fn side(valley: &Valley, point: Point) -> f64 {
    let mut least = f64::INFINITY;
    for stretch in &valley.floor {
        let along = stretch.to - stretch.from;
        let length_squared = along.x * along.x + along.y * along.y;
        let fraction = if length_squared == 0.0 {
            0.0
        } else {
            let relative = point - stretch.from;
            ((relative.x * along.x + relative.y * along.y) / length_squared).clamp(0.0, 1.0)
        };
        let off = point - (stretch.from + along * fraction);
        let distance = off.length();
        let floor = stretch.floors[0] + (stretch.floors[1] - stretch.floors[0]) * fraction;
        // the left side's slope wholly to the left of the way inland, the right side's to the right, and turning
        // from one to the other ahead and behind, so no side steps
        let leftness = if distance > 0.0 {
            (1.0 + (valley.inland.x * off.y - valley.inland.y * off.x) / distance) / 2.0
        } else {
            0.5
        };
        let slope = valley.sides[1] + (valley.sides[0] - valley.sides[1]) * leftness;
        least = least.min(floor + slope * rounded(distance - valley.half_floor, valley.half_floor));
    }
    least
}

/// `past`, rounded over `round` either side of 0: 0 up to `-round`, `past` from `round` on, and a parabola between,
/// so the floor turns into the side with no corner.
fn rounded(past: f64, round: f64) -> f64 {
    if past <= -round {
        0.0
    } else if past >= round {
        past
    } else {
        (past + round).powi(2) / (4.0 * round)
    }
}

#[cfg(test)]
mod tests {
    use super::rounded;

    #[test]
    fn the_rounding_meets_both_its_ends_with_their_height_and_their_slope() {
        let round = 3.0;
        assert_eq!(rounded(-round, round), 0.0);
        assert!((rounded(round, round) - round).abs() < 1e-12);
        let slope = |at: f64| (rounded(at + 1e-6, round) - rounded(at - 1e-6, round)) / 2e-6;
        assert!(slope(-round).abs() < 1e-5);
        assert!((slope(round) - 1.0).abs() < 1e-5);
    }
}
