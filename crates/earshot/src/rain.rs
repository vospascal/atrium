//! The rain on what lies round the listener: one bed, all round.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind};

use crate::api::{Air, Bed, BedKind, Listener};
use crate::near::tiles_near;

/// The A-weighted level of the sound rain makes, at 1 mm an hour and what each tenfold of the rate
/// adds. Sato, Kurisu, Morimoto and Maeda, "Effects of rainfall rate on physical characteristics of
/// outdoor noise", Applied Acoustics 172 (2021) 107616, figure 9, the regressions at night.
struct Law {
    at_one_millimetre: f64,
    per_decade: f64,
}

/// Their site 1, among many trees: rain on leaves.
const LEAVES: Law = Law {
    at_one_millimetre: 45.4,
    per_decade: 8.37,
};
/// Their site 3, a vacant lot of gravel, 1.5 m above it. The nearest there is to grass, a field, sand
/// and water, none of which was measured.
const OPEN_GROUND: Law = Law {
    at_one_millimetre: 32.6,
    per_decade: 12.8,
};

impl Law {
    fn on(kind: TileKind) -> &'static Law {
        match kind {
            TileKind::Wood | TileKind::Carr | TileKind::Willows | TileKind::Orchard => &LEAVES,
            _ => &OPEN_GROUND,
        }
    }

    /// In dB(A), for a rate over 0. Measured from 1.3 to 41 mm an hour; the line goes on beyond.
    fn level(&self, millimetres_an_hour: f64) -> f64 {
        self.at_one_millimetre + self.per_decade * millimetres_an_hour.log10()
    }
}

/// The rain the listener hears, if any falls: each ground's intensity weighted by the share of the
/// tiles near that it is.
pub(crate) fn heard(tiles: &HashMap<Place, TileKind>, listener: Listener, air: Air) -> Option<Bed> {
    if air.rain.is_nan() || air.rain <= 0.0 {
        return None;
    }
    let (mut near, mut intensity) = (0u32, 0.0);
    for (_, kind) in tiles_near(tiles, listener) {
        near += 1;
        intensity += 10f64.powf(Law::on(kind).level(air.rain) / 10.0);
    }
    (near > 0).then(|| Bed {
        kind: BedKind::Rain,
        bearing_degrees: air.wind_from_degrees.rem_euclid(360.0),
        width_degrees: 360.0,
        distance_metres: 0.0,
        level_db_spl: 10.0 * (intensity / f64::from(near)).log10(),
    })
}
