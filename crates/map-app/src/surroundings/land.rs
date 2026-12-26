//! The land past the map at any point: how high it stands and what grows there. It goes on from what the map's own
//! rim has in that direction, and further out is mixed from the kinds along the rim there, in fields and woods of the
//! size such land has, so that what stands past a side is what stands along it.

use atrium_tiles::TileKind;

use super::country::Country;
use super::noise::eased;
use super::outline::Outline;
use super::shore::{ByShore, Shores};

/// The ground's curve with the usual bending of light near it: 7/6 of the earth's radius, in metres (a horizon at 3.86
/// kilometres times the root of the eye's height in metres; Young, San Diego State University, "Distance to the
/// Horizon").
const CURVE_RADIUS: f64 = 6_371_000.0 * 7.0 / 6.0;

/// The kind of a side goes straight on for this far, in metres; from there the fields are mixed.
const GOES_STRAIGHT_ON: f64 = 90.0;

/// How far to the side the fields take their kinds from along the rim, in radians, and from how far out that is all.
const MIXED_WITHIN: f64 = 0.45;
const MIXED_FROM: f64 = 1200.0;

/// From how far out a wood stands that is not the rim's own going on, in metres: nearer, a flat wall of crowns stands
/// beside the map's own trees and is seen to be one.
const WOODS_FROM: f64 = 420.0;

/// How many directions the rim's high land is told in.
const HIGH_LOOKS: usize = 360;

#[derive(Debug, Clone, PartialEq)]
pub struct Land {
    pub seed: u64,
    pub country: Country,
    pub outline: Outline,
    pub shores: Shores,
    high: Vec<f64>,
}

/// A field, a wood or a stretch of wild land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub kind: TileKind,
    /// Its own number, 0 up to 1, for its tone.
    pub own: f64,
}

impl Land {
    pub fn new(outline: Outline, country: Country, seed: u64) -> Land {
        let high = (0..HIGH_LOOKS)
            .map(|at| {
                let angle = at as f64 / HIGH_LOOKS as f64 * std::f64::consts::TAU;
                outline.share(angle, 0.3, |kind| country.is_high(kind))
            })
            .collect();
        Land {
            seed,
            country,
            shores: Shores::of(&outline, country, seed),
            outline,
            high,
        }
    }

    fn high(&self, angle: f64) -> f64 {
        let at = (angle / std::f64::consts::TAU * HIGH_LOOKS as f64).rem_euclid(HIGH_LOOKS as f64);
        let before = at.floor() as usize % HIGH_LOOKS;
        let share = at.fract();
        self.high[before] * (1.0 - share) + self.high[(before + 1) % HIGH_LOOKS] * share
    }

    /// How far the ground at a point has curved away under the level of the map.
    pub fn curved_away(&self, point: (f64, f64)) -> f64 {
        let (east, north) = (
            point.0 - self.outline.middle.0,
            point.1 - self.outline.middle.1,
        );
        let away = east * east + north * north;
        let rim = self.outline.reach(self.outline.angle_of(point));
        (away - rim * rim).max(0.0) / (2.0 * CURVE_RADIUS)
    }

    /// How high the land stands over the sea at a point, 0 on the sea; the curve of the ground is not in it.
    pub fn height(&self, point: (f64, f64)) -> f64 {
        self.height_by(point, self.shores.by(point))
    }

    pub fn height_by(&self, point: (f64, f64), by: ByShore) -> f64 {
        if by.inland <= 0.0 {
            return 0.0;
        }
        let angle = self.outline.angle_of(point);
        let out = self.outline.out(point);
        let land = self
            .country
            .height(self.seed, point, by.inland, out, self.high(angle));
        let shaped = self
            .country
            .at_the_shore(self.seed, by.inland, by.along, land);
        let (rim, over) = (
            self.outline.height(angle),
            if self.country == Country::Low {
                90.0
            } else {
                260.0
            },
        );
        let rim = if self.country == Country::Low {
            rim
        } else {
            self.country
                .at_the_shore(self.seed, by.inland, by.along, rim)
        };
        rim + (shaped - rim) * eased(0.0, over, out)
    }

    /// What grows on a lot whose heart lies in a direction and `out` metres past the map, with its own number.
    pub fn field(&self, angle: f64, out: f64, own: f64) -> Field {
        let aside = (own * 7.0).fract() * 2.0 - 1.0;
        let within = MIXED_WITHIN * eased(GOES_STRAIGHT_ON, MIXED_FROM, out);
        let kind = self.outline.kind(angle + aside * within);
        Field {
            kind: self.goes_on_as(kind, out, own),
            own,
        }
    }

    /// What the land past a side of this kind is: a line of water or a dike goes on through the land beside it, and a
    /// down or a cliff top is farmed further from the sea.
    fn goes_on_as(&self, kind: TileKind, out: f64, own: f64) -> TileKind {
        let farmed = eased(300.0, 1800.0, out) * 0.6;
        let straight_on = out < GOES_STRAIGHT_ON;
        match kind {
            TileKind::Ditch | TileKind::Canal | TileKind::Dike | TileKind::Pond => {
                TileKind::Pasture
            }
            TileKind::Stream | TileKind::Marsh => TileKind::Meadow,
            TileKind::Sea if straight_on => TileKind::Lake,
            TileKind::Sea => TileKind::Pasture,
            TileKind::Sand => TileKind::Heath,
            // a wood begins out where a wall of crowns is one, unless it is the map's own going on
            TileKind::Wood | TileKind::Carr if out < WOODS_FROM && !straight_on => {
                TileKind::Pasture
            }
            TileKind::Chalk if own < 0.05 && out > WOODS_FROM => TileKind::Wood,
            TileKind::Chalk | TileKind::Slate if own < 0.05 + farmed => {
                if (own * 13.0).fract() < 0.55 {
                    TileKind::Pasture
                } else {
                    TileKind::Crop
                }
            }
            other => other,
        }
    }
}

/// How high the trees of a kind stand, in metres, if it is a wood or grown with trees: the middle of what the map's
/// own stand at.
pub fn trees_height(kind: TileKind) -> Option<f64> {
    match kind {
        TileKind::Wood => Some(17.0),
        TileKind::Carr => Some(12.0),
        TileKind::Willows => Some(8.0),
        TileKind::Orchard => Some(5.0),
        _ => None,
    }
}

/// The colour of a kind's ground seen from some hundreds of metres, over which its grass and its flowers are one tone:
/// by eye from the map's own at 200 to 400 m from a walk. `own` is the field's own number.
pub fn tone(field: Field) -> [f64; 3] {
    let flowers = [[0.76, 0.46, 0.38], [0.80, 0.74, 0.48], [0.62, 0.53, 0.64]];
    let base = match field.kind {
        TileKind::Hay => [0.72, 0.69, 0.40],
        TileKind::Damp | TileKind::Marsh => [0.54, 0.58, 0.32],
        TileKind::Crop => [0.77, 0.70, 0.43],
        TileKind::Bulbs => flowers[(field.own * 2.999) as usize],
        TileKind::Orchard | TileKind::Willows => [0.56, 0.59, 0.31],
        TileKind::Wood | TileKind::Carr => [0.42, 0.45, 0.22],
        TileKind::Heath | TileKind::Bog => [0.57, 0.53, 0.35],
        TileKind::Lake => [0.50, 0.62, 0.64],
        TileKind::Chalk => [0.59, 0.57, 0.31],
        TileKind::Slate => [0.51, 0.49, 0.28],
        _ => [0.59, 0.62, 0.32],
    };
    let shift = 1.0 + 0.12 * ((field.own * 31.0).fract() - 0.5);
    base.map(|part| part * shift)
}
