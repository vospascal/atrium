//! What a chunk stands on and carries: the heights of its ground, the trees
//! whose feet are on it, the water in it and the small plants that grow on it, as the generator says them. They come with a chunk's
//! picture and go together to the screen, so a chunk with heights and no trees
//! (or the other way) cannot arrive.

use std::sync::Arc;

use atrium_tiles::{Piece, Pieces, StandingTree, TileKind};

use crate::ground::Ground;
use crate::plants::{self, PlantField};
use crate::water_field::WaterField;

#[derive(Debug, Clone)]
pub struct Land {
    pub heights: Arc<Ground>,
    pub trees: Arc<[StandingTree]>,
    /// Where the beach posts stand whose foot is on it, metres east and north (`posts.rs`).
    pub posts: Arc<[(f64, f64)]>,
    /// What the shader of the living water reads of its water, if it has any.
    pub water: Option<Arc<WaterField>>,
    /// Where what grows on it (`plants.rs`), if anything does.
    pub plants: Option<Arc<PlantField>>,
}

impl Land {
    /// The land of a piece, or `None` if the pieces say nothing of its ground.
    pub fn of(pieces: &Pieces, piece: Piece) -> Option<Land> {
        // what the kind of ground grows, reed round the generator's clumps of reeds along the water,
        // and nothing where the generator has water or the walking path
        let (grounds, water) = (pieces.grounds(piece), pieces.water(piece));
        let reed = plants::round_the_reeds(pieces.reeds(piece), piece.corner());
        let path = plants::on_the_path(pieces.paths(piece), piece.corner());
        // sand with no water on it and no path over it is bare: the wind ripples it
        let heights = Ground::of(pieces.heights(piece)?).with_bare_sand(|column, row| {
            grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Sand)
                && water.is_none_or(|water| water.kind(column, row).is_none())
                && !path[row * PlantField::ACROSS + column]
                && !reed[row * PlantField::ACROSS + column]
        });
        let plants = PlantField::of(&heights, |column, row| {
            if water.is_some_and(|water| water.kind(column, row).is_some()) {
                return None;
            }
            // a path is trodden bare: its earth shows, as the drawing draws it
            if path[row * PlantField::ACROSS + column] {
                return None;
            }
            if reed[row * PlantField::ACROSS + column] {
                return plants::growth(TileKind::Marsh);
            }
            grounds?.at(column, row).and_then(plants::growth)
        });
        Some(Land {
            heights: Arc::new(heights),
            trees: pieces.trees(piece).into(),
            posts: pieces.posts(piece).into(),
            water: WaterField::of(pieces, piece).map(Arc::new),
            plants: plants.map(Arc::new),
        })
    }
}
