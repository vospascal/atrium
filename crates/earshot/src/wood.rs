//! The wind in the trees: each wood, carr, orchard or lane of willows a stand of its own.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind};

use crate::api::{Air, BedKind, Listener};
use crate::choice::Candidate;
use crate::grid;
use crate::stand::{self, Stand, Tile, Voice};
use crate::wind::CALM_METRES_PER_SECOND;

/// The level of a square metre of wood at 5 m/s, in dB: the mean of what three microphones at two edges of spruce
/// and pine give (Bolin's licentiate thesis, KTH 2006, table 2: 59.5 dB(A) at the edge and 56.8 at 10 m from a wood
/// 155 m wide, 55.2 at 29 m from one 120 m wide and 30 m deep, at 5.1 and 5.2 m/s) when each wood is summed as
/// `stand` does. The three are within 2.5 dB of it.
const POWER_AT_FIVE_METRES_PER_SECOND: f64 = 60.4;
/// Vegetation noise grows with 20 χ log10(v), χ from 1.5 to 2.7 by species (Fégeant 1999, as
/// Bolin quotes it); measured sites fit 23 to 35 log10(v).
pub(crate) const PER_DECADE: f64 = 30.0;

/// The height the leaves sound from, in metres. By choice.
const CROWN_HEIGHT_METRES: f64 = 10.0;

/// Dense foliage takes 0.06 dB a metre at 1 kHz, over 200 m at most (ISO 9613-2, annex A, table A.1; from
/// knowledge of the standard, not reread).
const LEAVES_DECIBELS_PER_METRE: f64 = 0.06;
const LEAVES_MOST_METRES: f64 = 200.0;
/// How far apart a path through the leaves is looked at.
const STEP_METRES: f64 = 15.0;

/// How much louder than a wood the trees of a tile are, in dB, or `None` where none stand. The willows and the
/// orchard, whose trees stand apart, are by ear.
pub(crate) fn trees(kind: TileKind) -> Option<f64> {
    match kind {
        TileKind::Wood | TileKind::Carr => Some(0.0),
        TileKind::Willows => Some(-4.0),
        TileKind::Orchard => Some(-6.0),
        _ => None,
    }
}

/// Every wood of the map.
pub(crate) fn find(tiles: &HashMap<Place, TileKind>) -> Vec<Stand> {
    grid::groups(tiles, |kind| trees(kind).is_some())
        .into_iter()
        .map(|places| Stand {
            name: places[0],
            tiles: places
                .into_iter()
                .map(|place| Tile {
                    centre: place.centre(),
                    offset: tiles
                        .get(&place)
                        .and_then(|kind| trees(*kind))
                        .unwrap_or(0.0),
                })
                .collect(),
        })
        .collect()
}

/// What the leaves of its own wood take from a tile's sound on its way to the listener, in dB.
fn leaves_decibels(
    tiles: &HashMap<Place, TileKind>,
    centre: (f64, f64),
    listener: Listener,
) -> f64 {
    let toward = (listener.east - centre.0, listener.north - centre.1);
    let distance = toward.0.hypot(toward.1);
    let most = distance.min(LEAVES_MOST_METRES);
    let mut through = 0.0;
    while through < most {
        let share = through / distance;
        let place = Place::at(centre.0 + toward.0 * share, centre.1 + toward.1 * share);
        if tiles.get(&place).is_none_or(|kind| trees(*kind).is_none()) {
            break;
        }
        through += STEP_METRES;
    }
    LEAVES_DECIBELS_PER_METRE * through.min(most)
}

/// Each wood of `woods` as the listener would hear it, if the wind moves the leaves.
pub(crate) fn heard<'a>(
    woods: &'a [Stand],
    tiles: &'a HashMap<Place, TileKind>,
    listener: Listener,
    air: Air,
) -> impl Iterator<Item = Candidate> + 'a {
    let blows = air.wind_speed >= CALM_METRES_PER_SECOND;
    let voice = Voice {
        kind: BedKind::Wood,
        power_decibels: POWER_AT_FIVE_METRES_PER_SECOND
            + PER_DECADE * (air.wind_speed / 5.0).log10(),
        height: CROWN_HEIGHT_METRES,
        shade: move |centre, listener| leaves_decibels(tiles, centre, listener),
    };
    woods
        .iter()
        .filter(move |_| blows)
        .filter_map(move |wood| stand::heard(wood, &voice, listener, air))
}
