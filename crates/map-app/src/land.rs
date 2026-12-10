//! What a chunk stands on and carries: the heights of its ground and the trees
//! whose feet are on it, as the generator says them. They come with a chunk's
//! picture and go together to the screen, so a chunk with heights and no trees
//! (or the other way) cannot arrive.

use std::sync::Arc;

use atrium_tiles::{Heights, Piece, Pieces, StandingTree};

#[derive(Debug, Clone)]
pub struct Land {
    pub heights: Arc<Heights>,
    pub trees: Arc<[StandingTree]>,
}

impl Land {
    /// The land of a piece, or `None` if the pieces say nothing of its ground.
    pub fn of(pieces: &Pieces, piece: Piece) -> Option<Land> {
        Some(Land {
            heights: Arc::new(pieces.heights(piece)?.clone()),
            trees: pieces.trees(piece).into(),
        })
    }
}
