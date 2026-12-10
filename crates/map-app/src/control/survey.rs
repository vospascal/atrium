//! The generator's layout of a map as the tools ask about it, with what a question costs kept: the land of a
//! piece (its heights, its water field) and the terrain made of it are made the first time a point in that piece
//! is asked about and kept until the map changes (a changed map is a new survey). A probe of a piece costs
//! about a tenth of a second the first time and nothing after.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use atrium_tiles::{Piece, Pieces};

use crate::land::Land;
use crate::terrain::Terrain;

pub struct Survey {
    pieces: Arc<Pieces>,
    lands: Mutex<BTreeMap<Piece, Option<Land>>>,
    /// The terrain of the pieces whose land has been asked for, and which they are.
    terrain: Mutex<(Terrain, BTreeSet<Piece>)>,
}

impl Survey {
    pub fn new(pieces: Arc<Pieces>) -> Survey {
        Survey {
            pieces,
            lands: Mutex::new(BTreeMap::new()),
            terrain: Mutex::new((Terrain::new(), BTreeSet::new())),
        }
    }

    pub fn pieces(&self) -> &Pieces {
        &self.pieces
    }

    /// The land of `piece`, made once; none if the pieces say nothing of its ground.
    pub fn land(&self, piece: Piece) -> Option<Land> {
        let mut lands = self
            .lands
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        lands
            .entry(piece)
            .or_insert_with(|| Land::of(&self.pieces, piece))
            .clone()
    }

    /// The height of the surface at a point, as the terrain says it (the triangles of the ground's mesh),
    /// from the piece the point is in and the one across a side it lies on.
    pub fn ground_height(&self, east: f64, north: f64) -> Option<f64> {
        let lands: Vec<(Piece, Land)> =
            [Piece::at(east, north), Piece::at(east - 1e-7, north + 1e-7)]
                .into_iter()
                .filter_map(|piece| self.land(piece).map(|land| (piece, land)))
                .collect();
        let mut terrain = self
            .terrain
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (terrain, held) = &mut *terrain;
        for (piece, land) in &lands {
            if held.insert(*piece) {
                terrain.insert(*piece, land);
            }
        }
        terrain.height(east, north)
    }
}
