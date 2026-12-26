//! Where the sea goes on past the map. A stretch of the rim that is the sea's lies between two places where the coast
//! leaves the map; past each the coast goes on the way it went between them, so a coast that runs north and south
//! runs on north and south. (Carried out from the map's middle, as the first of these strips were, it turned away from
//! its own line by up to 45 degrees at the map's edge, and a walker on a beach saw land reach out into the sea.)

use super::country::Country;
use super::noise::{eased, waves};
use super::outline::Outline;

/// A stretch of sea at the rim shorter than this share of the map's length is an inlet, and no coast goes on from it.
const INLET: f64 = 0.15;

/// Over how many metres from the map the coast takes up its own bends.
const STRAIGHT_FOR: f64 = 500.0;

/// How far inland all land is of a map with no coast, in metres, and how far out at sea it is with nothing else.
const FAR_INLAND: f64 = 1.0e6;

/// One coast: a line through the two places where it leaves the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shore {
    /// Where it leaves the map one way, and the way it goes there; the other end is `length` metres back.
    from: (f64, f64),
    along: (f64, f64),
    /// The way inland, square to it.
    inland: (f64, f64),
    length: f64,
}

/// A place by a coast.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ByShore {
    /// How far inland of the shore, in metres; less than 0 on the sea.
    pub inland: f64,
    /// How far along it, and which coast's which end, as a point for its noise.
    pub along: (f64, f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shores {
    seed: u64,
    country: Country,
    pub coasts: Vec<Shore>,
    /// All round the map is the sea.
    all_sea: bool,
}

impl Shores {
    pub fn of(outline: &Outline, country: Country, seed: u64) -> Shores {
        let stretches = outline.sea_stretches();
        let coasts = stretches
            .iter()
            .flatten()
            .filter_map(|[one, other, middle]| {
                let across = (other.0 - one.0, other.1 - one.1);
                let length = across.0.hypot(across.1);
                if length < INLET * outline.length() {
                    return None;
                }
                let along = (across.0 / length, across.1 / length);
                let left = (-along.1, along.0);
                let to_sea = left.0 * (middle.0 - other.0) + left.1 * (middle.1 - other.1);
                let sign = if to_sea > 0.0 { -1.0 } else { 1.0 };
                Some(Shore {
                    from: *other,
                    along,
                    inland: (left.0 * sign, left.1 * sign),
                    length,
                })
            })
            .collect();
        Shores {
            seed,
            country,
            coasts,
            all_sea: stretches.is_none(),
        }
    }

    /// Where a point is by the coast nearest to it; far inland where there is none.
    pub fn by(&self, point: (f64, f64)) -> ByShore {
        if self.all_sea {
            return ByShore {
                inland: -FAR_INLAND,
                along: (0.0, 0.0),
            };
        }
        let mut nearest = ByShore {
            inland: FAR_INLAND,
            along: (0.0, 0.0),
        };
        for (at, coast) in self.coasts.iter().enumerate() {
            let (east, north) = (point.0 - coast.from.0, point.1 - coast.from.1);
            let along = east * coast.along.0 + north * coast.along.1;
            let inland = east * coast.inland.0 + north * coast.inland.1;
            let (past, end) = if along >= 0.0 {
                (along, 0)
            } else {
                ((-coast.length - along).max(0.0), 1)
            };
            let inland = inland - self.bend(at, end, past);
            if inland < nearest.inland {
                nearest = ByShore {
                    inland,
                    along: line_of(at, end, past),
                };
            }
        }
        nearest
    }

    /// How far inland of its line a coast lies `past` metres past the map.
    fn bend(&self, coast: usize, end: usize, past: f64) -> f64 {
        let bends = self.country.bends();
        let line = line_of(coast, end, past);
        let swing = waves(self.seed, line, bends.length, 21)
            + 0.35 * waves(self.seed, line, bends.length / 3.1, 22);
        bends.reach * swing * eased(0.0, STRAIGHT_FOR, past)
    }

    /// The point `past` metres past the map along an end (0 or 1) of a coast, `inland` metres in from the shore.
    pub fn point(&self, coast: usize, end: usize, past: f64, inland: f64) -> (f64, f64) {
        let shore = &self.coasts[coast];
        let along = if end == 0 { past } else { -shore.length - past };
        let inland = inland + self.bend(coast, end, past);
        (
            shore.from.0 + shore.along.0 * along + shore.inland.0 * inland,
            shore.from.1 + shore.along.1 * along + shore.inland.1 * inland,
        )
    }
}

/// A coast's end as a line of its own for the noise.
fn line_of(coast: usize, end: usize, past: f64) -> (f64, f64) {
    (past, (coast * 2 + end) as f64 * 40_000.0)
}
