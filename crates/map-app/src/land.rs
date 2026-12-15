//! What a chunk stands on and carries: the heights of its ground, the trees
//! whose feet are on it, the water in it and the small plants that grow on it, as the generator says them. They come with a chunk's
//! picture and go together to the screen, so a chunk with heights and no trees
//! (or the other way) cannot arrive.

use std::sync::Arc;

use atrium_tiles::{Landmark, Piece, Pieces, StandingTree, TileKind};

use crate::ground::Ground;
use crate::plants::{self, PlantField};
use crate::water_field::WaterField;

#[derive(Debug, Clone)]
pub struct Land {
    pub heights: Arc<Ground>,
    pub trees: Arc<[StandingTree]>,
    /// What stands on it drawn from a model of its own (`landmarks`).
    pub landmarks: Arc<[Landmark]>,
    /// What the shader of the living water reads of its water, if it has any.
    pub water: Option<Arc<WaterField>>,
    /// Where what grows on it (`plants.rs`), if anything does.
    pub plants: Option<Arc<PlantField>>,
}

/// How far in a drift of marram sand must be for the marram to hold it, so the wind does not ripple it: by
/// eye, about where the drift's tussocks stand close.
const MARRAM_HOLDS: f32 = 0.5;

impl Land {
    /// The land of a piece, or `None` if the pieces say nothing of its ground.
    pub fn of(pieces: &Pieces, piece: Piece) -> Option<Land> {
        // what the kind of ground grows, reed round the generator's clumps of reeds along the water,
        // and nothing where the generator has water or the walking path
        let (grounds, water) = (pieces.grounds(piece), pieces.water(piece));
        let reed = plants::round_the_reeds(pieces.reeds(piece), piece.corner());
        // how far in the generator's drifts of heather and of marram each sample is
        let drifts_of = |ground: TileKind| {
            let drifts: Vec<_> = pieces
                .drifts(piece)
                .iter()
                .filter(|drift| drift.ground() == ground)
                .copied()
                .collect();
            plants::in_the_drifts(&drifts, piece.corner())
        };
        let (heather, marram) = (drifts_of(TileKind::Heath), drifts_of(TileKind::Sand));
        let path = plants::on_the_path(pieces.paths(piece), piece.corner());
        // the lighthouse's dune is grown over with grass
        let dune_grass = crate::landmarks::grass_round_the_lighthouse(pieces, piece);
        // sand with no water on it, no path over it and no marram on it is bare: the wind ripples it (where
        // marram grows, it holds the sand)
        let heights = Ground::of(pieces.heights(piece)?)
            .with_grass(|column, row| dune_grass.share[row * PlantField::ACROSS + column])
            .with_footing(|column, row| dune_grass.footing[row * PlantField::ACROSS + column])
            .with_bare_sand(|column, row| {
                grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Sand)
                    && water.is_none_or(|water| water.kind(column, row).is_none())
                    && !path[row * PlantField::ACROSS + column]
                    && !reed[row * PlantField::ACROSS + column]
                    && !dune_grass.tufts[row * PlantField::ACROSS + column]
                    && marram[row * PlantField::ACROSS + column] < MARRAM_HOLDS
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
            if dune_grass.tufts[row * PlantField::ACROSS + column] {
                return plants::growth(TileKind::Meadow);
            }
            let kind = grounds?.at(column, row)?;
            let growth = plants::growth(kind)?;
            if kind == TileKind::Heath || kind == TileKind::Sand {
                // in a heath's and a sand's row the share of flowers is how far in a drift it is; sand
                // grows nothing outside one
                let in_a_drift = if kind == TileKind::Heath {
                    heather[row * PlantField::ACROSS + column]
                } else {
                    marram[row * PlantField::ACROSS + column]
                };
                if kind == TileKind::Sand && in_a_drift <= 0.0 {
                    return None;
                }
                return Some(plants::Growth {
                    flowers: f64::from(in_a_drift),
                    ..growth
                });
            }
            Some(growth)
        });
        Some(Land {
            heights: Arc::new(heights),
            trees: pieces.trees(piece).into(),
            landmarks: pieces.landmarks(piece).into(),
            water: WaterField::of(pieces, piece).map(Arc::new),
            plants: plants.map(Arc::new),
        })
    }
}
