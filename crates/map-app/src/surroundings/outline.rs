//! The map's outline as it is seen from its middle: what kind of tile and how high the ground is at the rim in each
//! direction, and the rectangle round it from which on the land past it is a grid.

use atrium_tiles::TileKind;

use super::Surface;
use crate::rim::Side;

/// How many directions the rim is looked at in, all round.
const DIRECTIONS: usize = 1440;

/// How far the rectangle stands off the outermost corner of the tiles, in metres.
const MARGIN: f64 = 12.0;

/// How far inside the rim its ground is measured, in metres: on the tile, not on its very edge.
const INSIDE: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
struct AtRim {
    kind: TileKind,
    height: f64,
    /// How far the rim is from the middle.
    away: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// The middle of the map, east and north.
    pub middle: (f64, f64),
    /// Half the rectangle's width and height.
    half: (f64, f64),
    rim: Vec<AtRim>,
}

/// Over how many directions to each side the rim's heights are evened, one degree: the grid's sectors are two apart, and
/// a step of the rim's hexagons between two of them left the coast's strip metres over the grid.
const EVENED: usize = DIRECTIONS / 360;

/// The rim with each height the mean of those about it; the near edge follows the surface itself (`ground.rs`).
fn evened(rim: Vec<AtRim>) -> Vec<AtRim> {
    let about = 2 * EVENED + 1;
    (0..rim.len())
        .map(|at| AtRim {
            height: (0..about)
                .map(|step| rim[(at + rim.len() + step - EVENED) % rim.len()].height)
                .sum::<f64>()
                / about as f64,
            ..rim[at]
        })
        .collect()
}

impl Outline {
    pub fn of(sides: &[Side], surface: Surface) -> Option<Outline> {
        let corners = sides.iter().flat_map(|side| [side.from, side.to]);
        let (mut west, mut south, mut east, mut north) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (x, y) in corners {
            (west, south) = (west.min(x), south.min(y));
            (east, north) = (east.max(x), north.max(y));
        }
        if sides.is_empty() {
            return None;
        }
        let middle = ((west + east) / 2.0, (south + north) / 2.0);
        let half = ((east - west) / 2.0 + MARGIN, (north - south) / 2.0 + MARGIN);
        let mut last = AtRim {
            kind: sides[0].kind,
            height: 0.0,
            away: 0.0,
        };
        let rim = (0..DIRECTIONS)
            .map(|at| {
                let angle = at as f64 / DIRECTIONS as f64 * std::f64::consts::TAU;
                if let Some((away, side)) = furthest(sides, middle, angle) {
                    let (sine, cosine) = angle.sin_cos();
                    let at = (away - INSIDE).max(0.0);
                    last = AtRim {
                        kind: side.kind,
                        height: surface(middle.0 + at * cosine, middle.1 + at * sine)
                            .unwrap_or(0.0),
                        away,
                    };
                }
                last
            })
            .collect();
        Some(Outline {
            middle,
            half,
            rim: evened(rim),
        })
    }

    /// The direction of a point from the middle, counter-clockwise from east, 0 up to a whole turn.
    pub fn angle_of(&self, point: (f64, f64)) -> f64 {
        (point.1 - self.middle.1)
            .atan2(point.0 - self.middle.0)
            .rem_euclid(std::f64::consts::TAU)
    }

    /// How far the rectangle is from the middle in a direction.
    pub fn reach(&self, angle: f64) -> f64 {
        let (sine, cosine) = angle.sin_cos();
        (self.half.0 / cosine.abs().max(1e-12)).min(self.half.1 / sine.abs().max(1e-12))
    }

    /// How far a point is from the rectangle, along the way out from the middle; less than 0 inside it.
    pub fn out(&self, point: (f64, f64)) -> f64 {
        let away = (point.0 - self.middle.0).hypot(point.1 - self.middle.1);
        away - self.reach(self.angle_of(point))
    }

    /// The point `out` metres past the rectangle in a direction.
    pub fn point(&self, angle: f64, out: f64) -> (f64, f64) {
        let away = self.reach(angle) + out;
        let (sine, cosine) = angle.sin_cos();
        (self.middle.0 + away * cosine, self.middle.1 + away * sine)
    }

    /// The directions of the rectangle's four corners.
    pub fn corners(&self) -> [f64; 4] {
        let first = self.half.1.atan2(self.half.0);
        let half_turn = std::f64::consts::PI;
        [
            first,
            half_turn - first,
            half_turn + first,
            2.0 * half_turn - first,
        ]
    }

    /// The kind of the tile at the rim in a direction.
    pub fn kind(&self, angle: f64) -> TileKind {
        let at = (angle / std::f64::consts::TAU * DIRECTIONS as f64).round() as i64;
        self.rim[at.rem_euclid(DIRECTIONS as i64) as usize].kind
    }

    /// The stretches of the rim that are the sea's, each as the two points of the rim it lies between and the point in
    /// its middle, counter-clockwise; `None` where all of the rim is the sea.
    pub fn sea_stretches(&self) -> Option<Vec<[(f64, f64); 3]>> {
        let sea = |at: usize| self.rim[at % DIRECTIONS].kind.is_sea();
        let first = (0..DIRECTIONS).find(|at| !sea(*at))?;
        let mut stretches = Vec::new();
        let mut from = None;
        for at in first..=first + DIRECTIONS {
            match (from, sea(at)) {
                (None, true) => from = Some(at),
                (Some(began), false) => {
                    stretches.push([began, at - 1, (began + at - 1) / 2].map(|at| self.at_rim(at)));
                    from = None;
                }
                _ => {}
            }
        }
        Some(stretches)
    }

    fn at_rim(&self, at: usize) -> (f64, f64) {
        let angle = at as f64 / DIRECTIONS as f64 * std::f64::consts::TAU;
        let away = self.rim[at % DIRECTIONS].away;
        (
            self.middle.0 + away * angle.cos(),
            self.middle.1 + away * angle.sin(),
        )
    }

    /// The longer side of the rectangle.
    pub fn length(&self) -> f64 {
        2.0 * self.half.0.max(self.half.1)
    }

    /// How high the ground is at the rim in a direction.
    pub fn height(&self, angle: f64) -> f64 {
        let at = (angle / std::f64::consts::TAU * DIRECTIONS as f64).rem_euclid(DIRECTIONS as f64);
        let (before, share) = (at.floor() as usize % DIRECTIONS, at.fract());
        let after = (before + 1) % DIRECTIONS;
        self.rim[before].height * (1.0 - share) + self.rim[after].height * share
    }

    /// The share of the rim's land within `within` radians of a direction whose kind `is`.
    pub fn share(&self, angle: f64, within: f64, is: impl Fn(TileKind) -> bool) -> f64 {
        const LOOKS: i32 = 12;
        let (mut land, mut found) = (0.0, 0.0);
        for look in -LOOKS..=LOOKS {
            let kind = self.kind(angle + within * f64::from(look) / f64::from(LOOKS));
            if !kind.is_sea() {
                land += 1.0;
                found += if is(kind) { 1.0 } else { 0.0 };
            }
        }
        if land > 0.0 {
            found / land
        } else {
            0.0
        }
    }
}

/// The side furthest out along the way from `middle` in a direction, and how far that is: a hole's sides are nearer.
fn furthest(sides: &[Side], middle: (f64, f64), angle: f64) -> Option<(f64, &Side)> {
    let (sine, cosine) = angle.sin_cos();
    let mut found: Option<(f64, &Side)> = None;
    for side in sides {
        // both ends across the way and along it
        let place = |point: (f64, f64)| {
            let (x, y) = (point.0 - middle.0, point.1 - middle.1);
            (y * cosine - x * sine, x * cosine + y * sine)
        };
        let ((across_from, along_from), (across_to, along_to)) = (place(side.from), place(side.to));
        if (across_from > 0.0) == (across_to > 0.0) {
            continue;
        }
        let share = across_from / (across_from - across_to);
        let along = along_from + (along_to - along_from) * share;
        if along > 0.0 && found.is_none_or(|(away, _)| along > away) {
            found = Some((along, side));
        }
    }
    found
}
