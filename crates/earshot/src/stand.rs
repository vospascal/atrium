//! A stand of plants that sounds over its whole area, as a wood or a reed bed does in the wind: what arrives of it.

use std::f64::consts::PI;

use atrium_tiles::Place;

use crate::air::path_loss_decibels;
use crate::api::{Air, Bed, BedKind, Listener};
use crate::bearings::{bearing, Bearings, WIDTH_SHARE};
use crate::choice::{Candidate, HOLD_DECIBELS};
use crate::earshot::LEAST_LEVEL_DECIBELS;
use crate::grid::{TILE_AREA_SQUARE_METRES, TILE_RADIUS_METRES};

/// Tiles further off than this are left out. By choice: a wood a kilometre away is under any wind that moves it.
const REACH_METRES: f64 = 1000.0;

/// From this width on it is all round: what is left is the grain of the tiles.
const ALL_ROUND_DEGREES: f64 = 345.0;

/// Tiles of plants that hang together.
#[derive(Debug, Clone)]
pub(crate) struct Stand {
    /// The first of its tiles, by which it is known.
    pub(crate) name: Place,
    pub(crate) tiles: Vec<Tile>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Tile {
    pub(crate) centre: (f64, f64),
    /// How much louder than the law its plants are, in dB.
    pub(crate) offset: f64,
}

/// How a stand sounds.
pub(crate) struct Voice<Shade> {
    pub(crate) kind: BedKind,
    /// The level, in dB, of the sound power of a square metre: a stretch of `area` at a distance `d` gives
    /// power times area / (2 pi d^2).
    pub(crate) power_decibels: f64,
    /// How high above the ground it sounds, in metres.
    pub(crate) height: f64,
    /// What the plants between a tile's centre and the listener take, in dB.
    pub(crate) shade: Shade,
}

/// The integral of 1 / d^2 over a disc of radius `disc` for a listener `across` metres from its middle and `up`
/// metres above or below it.
fn over_disc(disc: f64, across: f64, up: f64) -> f64 {
    let inner = disc * disc + up * up - across * across;
    PI * ((inner + (inner * inner + 4.0 * across * across * up * up).sqrt()) / (2.0 * up * up)).ln()
}

/// The stand's nearest tile and how far its nearest part is, or `None` for a stand with no tiles.
pub(crate) fn nearest(stand: &Stand, east: f64, north: f64) -> Option<((f64, f64), f64)> {
    stand
        .tiles
        .iter()
        .map(|tile| {
            let distance = (tile.centre.0 - east).hypot(tile.centre.1 - north);
            (tile.centre, (distance - TILE_RADIUS_METRES).max(0.0))
        })
        .min_by(|first, second| first.1.total_cmp(&second.1))
}

/// What `listener` hears of `stand`, if any of it is within reach.
pub(crate) fn heard(
    stand: &Stand,
    voice: &Voice<impl Fn((f64, f64), Listener) -> f64>,
    listener: Listener,
    air: Air,
) -> Option<Candidate> {
    let up = (voice.height - listener.height).abs().max(1.0);
    let mut bearings = Bearings::new();
    let mut total = 0.0;
    let mut nearest = f64::INFINITY;
    for tile in &stand.tiles {
        let toward = (
            tile.centre.0 - listener.east,
            tile.centre.1 - listener.north,
        );
        let distance = toward.0.hypot(toward.1);
        if distance > REACH_METRES {
            continue;
        }
        nearest = nearest.min((distance - TILE_RADIUS_METRES).max(0.0));
        let away = distance.max(1.0);
        let loss = path_loss_decibels(
            away,
            voice.height,
            listener.height,
            (-toward.0 / away, -toward.1 / away),
            air,
        ) + (voice.shade)(tile.centre, listener);
        // Far off the disc is a point and the closed form loses its digits.
        let spreading = if distance > 20.0 * TILE_RADIUS_METRES {
            TILE_AREA_SQUARE_METRES / (distance * distance)
        } else {
            over_disc(TILE_RADIUS_METRES, distance, up)
        };
        let intensity =
            spreading / (2.0 * PI) * 10f64.powf((voice.power_decibels + tile.offset - loss) / 10.0);
        total += intensity;
        // Where the tile is seen: from its two sides outside it, more and more of the round inside it.
        let turn = if distance > TILE_RADIUS_METRES {
            2.0 * (TILE_RADIUS_METRES / distance).asin().to_degrees()
        } else {
            360.0 - 180.0 * distance / TILE_RADIUS_METRES
        };
        bearings.sweep(bearing(toward.0, toward.1) - turn / 2.0, turn, intensity);
    }
    let level_db_spl = 10.0 * total.log10();
    // A map has dozens of woods, and most are too far off to need a width.
    if level_db_spl < LEAST_LEVEL_DECIBELS - HOLD_DECIBELS {
        return None;
    }
    let (bearing_degrees, held) = bearings.middle_and_width();
    // An even stretch of bearing holds the share in that share of itself.
    let width_degrees = held / WIDTH_SHARE;
    let all_round = width_degrees >= ALL_ROUND_DEGREES;
    Some(Candidate {
        name: stand.name,
        bed: Bed {
            kind: voice.kind,
            // All round has no bearing of its own: the wind's, as the wind's bed has.
            bearing_degrees: if all_round {
                air.wind_from_degrees.rem_euclid(360.0)
            } else {
                bearing_degrees
            },
            width_degrees: if all_round { 360.0 } else { width_degrees },
            distance_metres: nearest,
            level_db_spl,
        },
    })
}
