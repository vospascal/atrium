//! The wind in the reeds: each reed marsh a stand of its own. A salt marsh is salt meadow and has no reed; it is
//! in the wind's own bed, as grass.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind};

use crate::api::{Air, BedKind, Listener};
use crate::choice::Candidate;
use crate::grid;
use crate::near::RADIUS_METRES;
use crate::stand::{self, Stand, Tile, Voice};
use crate::wind::{grass_level, CALM_METRES_PER_SECOND};

/// How much louder than pasture grass reed is, in dB. By ear: no measurement of a reed bed was found.
const REED_OVER_GRASS_DECIBELS: f64 = 3.0;
/// The roughness length of a reed bed, in metres, for the wind at 2 m.
const ROUGHNESS_METRES: f64 = 0.1;
/// Where a reed bed sounds, in metres: at the plumes and the upper leaves.
const HEIGHT_METRES: f64 = 1.5;

/// The level in a wide field of reed, in dB(A).
pub(crate) fn reed_level(wind_speed: f64) -> f64 {
    grass_level(2.0, ROUGHNESS_METRES, wind_speed) + REED_OVER_GRASS_DECIBELS
}

/// The grass law is what one hears standing in the grass: all that is within the radius of the wind's bed, at 1 m
/// from the ear's height. That is 10 log10 of half the logarithm of 1 + (radius / 1 m)^2 over a square metre's own.
fn field_over_square_metre() -> f64 {
    10.0 * (0.5 * (1.0 + RADIUS_METRES * RADIUS_METRES).ln()).log10()
}

/// Every reed marsh of the map: the marshes that no sea tile lies against.
pub(crate) fn find(tiles: &HashMap<Place, TileKind>) -> Vec<Stand> {
    let salt = |place: &Place| {
        grid::across(*place)
            .iter()
            .any(|(_, neighbour)| tiles.get(neighbour).is_some_and(|kind| kind.is_sea()))
    };
    grid::groups(tiles, |kind| kind == TileKind::Marsh)
        .into_iter()
        .filter(|places| !places.iter().any(salt))
        .map(|places| Stand {
            name: places[0],
            tiles: places
                .into_iter()
                .map(|place| Tile {
                    centre: place.centre(),
                    offset: 0.0,
                })
                .collect(),
        })
        .collect()
}

/// Each reed bed of `reeds` as the listener would hear it, if the wind moves it.
pub(crate) fn heard(
    reeds: &[Stand],
    listener: Listener,
    air: Air,
) -> impl Iterator<Item = Candidate> + '_ {
    let blows = air.wind_speed >= CALM_METRES_PER_SECOND;
    let voice = Voice {
        kind: BedKind::Reeds,
        power_decibels: reed_level(air.wind_speed) - field_over_square_metre(),
        height: HEIGHT_METRES,
        shade: |_, _| 0.0,
    };
    reeds
        .iter()
        .filter(move |_| blows)
        .filter_map(move |bed| stand::heard(bed, &voice, listener, air))
}
