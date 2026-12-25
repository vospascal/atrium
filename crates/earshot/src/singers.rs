//! The creatures that sing on the map and that nobody draws: where each has its place. A place belongs to the map and
//! not to the view, and a painted tile moves only the singers round it.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind};

use crate::api::{Caller, VoiceKind};
use crate::{grid, wood};

/// Who lives where: the kind, how far apart two of it are at the least and how high it sits, in metres. By choice,
/// all of it.
const HOMES: [(VoiceKind, f64, f64); 6] = [
    (VoiceKind::Blackbird, 80.0, 8.0),
    (VoiceKind::Robin, 70.0, 3.0),
    (VoiceKind::BlueTit, 80.0, 6.0),
    (VoiceKind::Dunnock, 100.0, 1.5),
    (VoiceKind::Frog, 120.0, 0.1),
    (VoiceKind::Cricket, 100.0, 0.1),
];

/// How far from the middle of its tile a singer sits at the most: inside it, so on the right ground.
const STRAYS_METRES: f64 = 9.0;

fn is_field(kind: TileKind) -> bool {
    use TileKind::*;
    matches!(
        kind,
        Pasture | Meadow | Hay | Damp | Crop | Bulbs | Dike | Heath | Chalk | Slate
    )
}

/// Whether a tile is a home for `singer`; `beside` says whether one of its neighbours is what it is asked.
fn suits(
    singer: VoiceKind,
    kind: TileKind,
    beside: impl Fn(&dyn Fn(TileKind) -> bool) -> bool,
) -> bool {
    let trees = wood::trees(kind).is_some();
    match singer {
        // drawn by the map: no place of its own
        VoiceKind::Gull => false,
        VoiceKind::Blackbird | VoiceKind::BlueTit => trees,
        VoiceKind::Robin => matches!(kind, TileKind::Wood | TileKind::Carr),
        // the hedge and the scrub at the edge of a wood
        VoiceKind::Dunnock => trees && beside(&is_field),
        VoiceKind::Frog => match kind {
            TileKind::Pond | TileKind::Ditch => true,
            TileKind::Marsh => !beside(&TileKind::is_sea),
            _ => false,
        },
        VoiceKind::Cricket => matches!(kind, TileKind::Heath | TileKind::Hay),
    }
}

/// A number of `kind`'s own for a place (splitmix64).
fn number(place: Place, kind: VoiceKind) -> u64 {
    let mut mixed = (place.row() as u32 as u64) << 32 | place.column() as u32 as u64;
    mixed ^= (kind as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    for _ in 0..2 {
        mixed = mixed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
    }
    mixed
}

/// The singers of the map: a tile that suits a kind has one when no tile within its distance that suits it too has a
/// lower number. So no two are nearer, and the smallest copse still has one.
pub(crate) fn find(tiles: &HashMap<Place, TileKind>) -> Vec<Caller> {
    let mut singers = Vec::new();
    for (kind, apart, height) in HOMES {
        let homes: HashMap<Place, u64> = tiles
            .iter()
            .filter(|(place, tile)| {
                suits(kind, **tile, |wanted| {
                    grid::across(**place)
                        .iter()
                        .any(|(_, next)| tiles.get(next).is_some_and(|tile| wanted(*tile)))
                })
            })
            .map(|(place, _)| (*place, number(*place, kind)))
            .collect();
        // the strays of two take from the distance between their tiles
        let reach = apart + 2.0 * STRAYS_METRES;
        // rows are 25.5 m apart and columns 29.4 m
        let steps = (reach / 25.0).ceil() as i32 + 1;
        for (place, own) in &homes {
            let (east, north) = place.centre();
            let lowest = (-steps..=steps).all(|row| {
                (-steps..=steps).all(|column| {
                    let other = Place::new(place.row() + row, place.column() + column);
                    let (there_east, there_north) = other.centre();
                    (there_east - east).hypot(there_north - north) >= reach
                        || homes.get(&other).is_none_or(|number| number >= own)
                })
            });
            if lowest {
                let way = (own >> 32) as f64 / f64::from(u32::MAX) * std::f64::consts::TAU;
                let strays = (own & 0xFFFF_FFFF) as f64 / f64::from(u32::MAX) * STRAYS_METRES;
                singers.push(Caller {
                    kind,
                    name: *own,
                    east: east + strays * way.cos(),
                    north: north + strays * way.sin(),
                    height,
                });
            }
        }
    }
    // a map read twice is the same list
    singers.sort_by_key(|singer| (singer.kind as u8, singer.name));
    singers
}
