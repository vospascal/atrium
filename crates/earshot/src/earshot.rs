//! The facade: the map's shore and tiles, read once, and each kind of bed asked in turn.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind, TileMap};

use crate::api::{Air, Bed, Listener, Sea};
use crate::shore::{self, Segment};
use crate::{rain, surf, wind};

/// A bed quieter than this at the listener is not worth playing: a quiet countryside is 25 to
/// 35 dB(A).
const LEAST_LEVEL_DECIBELS: f64 = 20.0;

/// What can be heard on one map. Make it again when the map changes: finding the shore is the
/// slow part, and `heard` is asked ten times a second.
#[derive(Debug, Clone)]
pub struct Earshot {
    shore: Vec<Segment>,
    tiles: HashMap<Place, TileKind>,
}

impl Earshot {
    /// Reads the map.
    pub fn new(map: &TileMap) -> Earshot {
        let places: Vec<(Place, TileKind)> = map.places().collect();
        Earshot {
            shore: shore::find(&places),
            tiles: places.into_iter().collect(),
        }
    }

    /// What is heard at the listener, the loudest first; nothing under 20 dB(A).
    pub fn heard(&self, listener: Listener, air: Air, sea: Sea) -> Vec<Bed> {
        let mut beds: Vec<Bed> = [
            surf::heard(&self.shore, listener, air, sea),
            wind::heard(&self.tiles, listener, air),
            rain::heard(&self.tiles, listener, air),
        ]
        .into_iter()
        .flatten()
        .filter(|bed| bed.level_db_spl >= LEAST_LEVEL_DECIBELS)
        .collect();
        beds.sort_by(|first, second| second.level_db_spl.total_cmp(&first.level_db_spl));
        beds
    }
}
