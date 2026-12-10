//! What a chunk stands on and carries: the heights of its ground, the trees
//! whose feet are on it and the water in it, as the generator says them. They come with a chunk's
//! picture and go together to the screen, so a chunk with heights and no trees
//! (or the other way) cannot arrive.

use std::sync::Arc;

use atrium_tiles::{Piece, Pieces, StandingTree};

use crate::ground::Ground;

use crate::water_field::WaterField;

#[derive(Debug, Clone)]
pub struct Land {
    pub heights: Arc<Ground>,
    pub trees: Arc<[StandingTree]>,
    /// What the shader of the living water reads of its water, if it has any.
    pub water: Option<Arc<WaterField>>,
}

impl Land {
    /// The land of a piece, or `None` if the pieces say nothing of its ground.
    pub fn of(pieces: &Pieces, piece: Piece) -> Option<Land> {
        Some(Land {
            heights: Arc::new(Ground::of(pieces.heights(piece)?)),
            trees: pieces.trees(piece).into(),
            water: WaterField::of(pieces, piece).map(Arc::new),
        })
    }
}
