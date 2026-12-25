//! The wind in what grows round the listener: one bed, all round.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind};

use crate::api::{Air, Bed, BedKind, Listener};

/// The tiles whose centre is this near are what the listener hears the wind in.
const RADIUS_METRES: f64 = 100.0;

/// Under this wind at 10 m nothing rustles (Beaufort 2, 1.6 m/s and up, is where leaves do).
const CALM_METRES_PER_SECOND: f64 = 1.0;

/// Boersma, "Characterization of the natural ambient sound environment: measurements in open
/// agricultural grassland", J. Acoust. Soc. Am. 101 (1997): L_A95 = 22.7 + 22.6 log10(v), v at
/// 2 m, the level at 1.5 m (read in secondary quotations, not the paper). The same quotations put
/// L_Aeq 6 to 13 dB above L_A95; 9 is taken.
const GRASS_AT_ONE_METRE_PER_SECOND: f64 = 22.7 + 9.0;
const GRASS_PER_DECADE: f64 = 22.6;

/// A wood at 5 m/s: between the 47 and 59 dB(A) measured at the edges of aspens and mixed woods
/// at about 5 to 6 m/s (Bolin's licentiate thesis, KTH 2006, table 2).
const WOOD_AT_FIVE_METRES_PER_SECOND: f64 = 52.0;
/// Vegetation noise grows with 20 χ log10(v), χ from 1.5 to 2.7 by species (Fégeant 1999, as
/// Bolin quotes it); measured sites fit 23 to 35 log10(v).
const WOOD_PER_DECADE: f64 = 30.0;

/// What a kind of tile gives: its plants' height and roughness length (for the logarithmic wind
/// profile) and its level against the grass or wood law.
struct Cover {
    height: f64,
    roughness: f64,
    /// Above the law, in dB. By ear.
    offset: f64,
    trees: bool,
}

/// `None`: water, bare sand and the like, silent.
fn cover(kind: TileKind) -> Option<Cover> {
    let grass = |height, roughness, offset| Cover {
        height,
        roughness,
        offset,
        trees: false,
    };
    let trees = |offset| Cover {
        height: 10.0,
        roughness: 0.5,
        offset,
        trees: true,
    };
    match kind {
        TileKind::Wood | TileKind::Carr => Some(trees(0.0)),
        TileKind::Willows => Some(trees(-4.0)),
        TileKind::Orchard => Some(trees(-6.0)),
        TileKind::Pasture | TileKind::Meadow | TileKind::Hay | TileKind::Damp | TileKind::Dike => {
            Some(grass(2.0, 0.03, 0.0))
        }
        // Turf, heather and moss: shorter or stiffer than pasture grass.
        TileKind::Chalk | TileKind::Slate | TileKind::Heath | TileKind::Bog => {
            Some(grass(2.0, 0.03, -3.0))
        }
        TileKind::Crop | TileKind::Bulbs => Some(grass(1.0, 0.05, 4.0)),
        // Salt marsh: reed and rush.
        TileKind::Marsh => Some(grass(2.0, 0.1, 3.0)),
        TileKind::Sand
        | TileKind::Sea
        | TileKind::Lake
        | TileKind::Pond
        | TileKind::Stream
        | TileKind::Ditch
        | TileKind::Canal => None,
    }
}

/// The level of one cover alone, in dB(A).
fn level(cover: &Cover, wind_speed: f64) -> f64 {
    // The logarithmic profile: the speed at the plants' height over that roughness.
    let at_plants =
        wind_speed * (cover.height / cover.roughness).ln() / (10.0 / cover.roughness).ln();
    let law = if cover.trees {
        WOOD_AT_FIVE_METRES_PER_SECOND + WOOD_PER_DECADE * (at_plants / 5.0).log10()
    } else {
        GRASS_AT_ONE_METRE_PER_SECOND + GRASS_PER_DECADE * at_plants.log10()
    };
    law + cover.offset
}

/// The wind the listener hears in the tiles round about, if there is any: each cover's intensity
/// weighted by the share of the tiles near that it is.
pub(crate) fn heard(tiles: &HashMap<Place, TileKind>, listener: Listener, air: Air) -> Option<Bed> {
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
            if let Some(cover) = cover(*kind) {
                intensity += 10f64.powf(level(&cover, air.wind_speed) / 10.0);
            }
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
