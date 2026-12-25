//! The wind in the grass, the crops and the heath round the listener: one bed, all round. The trees and the reeds
//! are beds of their own (`wood`, `reeds`).

use std::collections::{HashMap, HashSet};

use atrium_tiles::{Place, TileKind};

use crate::api::{Air, Bed, BedKind, Listener};
use crate::reeds::reed_level;

/// The tiles whose centre is this near are what the listener hears the wind in.
pub(crate) const RADIUS_METRES: f64 = 100.0;

/// Under this wind at 10 m nothing rustles (Beaufort 2, 1.6 m/s and up, is where leaves do).
pub(crate) const CALM_METRES_PER_SECOND: f64 = 1.0;

/// Boersma, "Characterization of the natural ambient sound environment: measurements in open
/// agricultural grassland", J. Acoust. Soc. Am. 101 (1997): L_A95 = 22.7 + 22.6 log10(v), v at
/// 2 m, the level at 1.5 m (read in secondary quotations, not the paper). The same quotations put
/// L_Aeq 6 to 13 dB above L_A95; 9 is taken.
const GRASS_AT_ONE_METRE_PER_SECOND: f64 = 22.7 + 9.0;
const GRASS_PER_DECADE: f64 = 22.6;

/// What a kind of tile gives: its plants' height and roughness length (for the logarithmic wind
/// profile) and its level against the grass law.
struct Cover {
    height: f64,
    roughness: f64,
    /// Above the law, in dB. By ear.
    offset: f64,
}

/// `None`: water, bare sand and the like, silent, and trees.
fn cover(kind: TileKind) -> Option<Cover> {
    let grass = |height, roughness, offset| Cover {
        height,
        roughness,
        offset,
    };
    match kind {
        // A marsh is a salt marsh's meadow here: the reeds are left out before this is asked.
        TileKind::Pasture
        | TileKind::Meadow
        | TileKind::Hay
        | TileKind::Damp
        | TileKind::Dike
        | TileKind::Marsh => Some(grass(2.0, 0.03, 0.0)),
        // Turf, heather and moss: shorter or stiffer than pasture grass.
        TileKind::Chalk | TileKind::Slate | TileKind::Heath | TileKind::Bog => {
            Some(grass(2.0, 0.03, -3.0))
        }
        TileKind::Crop | TileKind::Bulbs => Some(grass(1.0, 0.05, 4.0)),
        TileKind::Wood
        | TileKind::Carr
        | TileKind::Willows
        | TileKind::Orchard
        | TileKind::Sand
        | TileKind::Sea
        | TileKind::Lake
        | TileKind::Pond
        | TileKind::Stream
        | TileKind::Ditch
        | TileKind::Canal => None,
    }
}

/// The grass law at a wind of `wind_speed` at 10 m, in dB(A), for plants `height` metres tall over ground of
/// `roughness`: the logarithmic profile gives the speed at that height.
pub(crate) fn grass_level(height: f64, roughness: f64, wind_speed: f64) -> f64 {
    let at_plants = wind_speed * (height / roughness).ln() / (10.0 / roughness).ln();
    GRASS_AT_ONE_METRE_PER_SECOND + GRASS_PER_DECADE * at_plants.log10()
}

/// The wind the listener hears in the tiles round about, if there is any: each cover's intensity
/// weighted by the share of the tiles near that it is. `reeds` are the tiles of the reed beds,
/// which are left out when one of them is a bed of its own.
pub(crate) fn heard(
    tiles: &HashMap<Place, TileKind>,
    reeds: &HashSet<Place>,
    reeds_apart: bool,
    listener: Listener,
    air: Air,
) -> Option<Bed> {
    if air.wind_speed.is_nan() || air.wind_speed < CALM_METRES_PER_SECOND {
        return None;
    }
    let here = Place::at(listener.east, listener.north);
    // Rows are 25.5 m apart and columns 29.4 m: this many reach past the radius.
    let reach = (RADIUS_METRES / 25.0).ceil() as i32 + 1;
    let (mut near, mut intensity) = (0u32, 0.0);
    for row in here.row() - reach..=here.row() + reach {
        for column in here.column() - reach..=here.column() + reach {
            let place = Place::new(row, column);
            let Some(kind) = tiles.get(&place) else {
                continue;
            };
            let (east, north) = place.centre();
            if (east - listener.east).hypot(north - listener.north) > RADIUS_METRES {
                continue;
            }
            near += 1;
            let level = if reeds.contains(&place) {
                (!reeds_apart).then(|| reed_level(air.wind_speed))
            } else {
                cover(*kind).map(|cover| {
                    grass_level(cover.height, cover.roughness, air.wind_speed) + cover.offset
                })
            };
            intensity += level.map_or(0.0, |level| 10f64.powf(level / 10.0));
        }
    }
    (intensity > 0.0).then(|| Bed {
        kind: BedKind::Wind,
        bearing_degrees: air.wind_from_degrees.rem_euclid(360.0),
        width_degrees: 360.0,
        distance_metres: 0.0,
        level_db_spl: 10.0 * (intensity / f64::from(near)).log10(),
    })
}
