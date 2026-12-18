//! What a chunk stands on and carries: the heights of its ground, the trees
//! whose feet are on it, the water in it and the small plants that grow on it, as the generator says them. They come with a chunk's
//! picture and go together to the screen, so a chunk with heights and no trees
//! (or the other way) cannot arrive.

use std::sync::Arc;

use atrium_tiles::{Grounds, Landmark, Piece, Pieces, Plant, StandingTree, TileKind};

use crate::ground::{BulbGround, Ground};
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

/// How much of a slufter's floor must be sand for it to be bare (`atrium_tiles::SlufterFloor::sand`): half, where
/// the drawing's sand plain is as much sand as meadow.
const SLUFTER_SAND_FROM: f32 = 0.5;

impl Land {
    /// The land of a piece, or `None` if the pieces say nothing of its ground.
    pub fn of(pieces: &Pieces, piece: Piece) -> Option<Land> {
        // what the kind of ground grows, reed round the generator's clumps of reeds along the water,
        // and nothing where the generator has water or the walking path
        let (grounds, water) = (pieces.grounds(piece), pieces.water(piece));
        let mut reed = plants::round_the_reeds(pieces.reeds(piece), piece.corner());
        // and in stands round a bog's pools
        if let Some(grounds) = grounds {
            let round_the_pools = plants::round_the_pools(
                |column, row| grounds.in_a_pool(column, row),
                |column, row| grounds.at(column, row) == Some(TileKind::Bog),
                piece.corner(),
            );
            for (reed, pool) in reed.iter_mut().zip(round_the_pools) {
                *reed |= pool;
            }
        }
        // how far in the generator's drifts of heather, of marram and of dune grass each sample is
        let drifts_of = |plant: Plant| {
            let drifts: Vec<_> = pieces
                .drifts(piece)
                .iter()
                .filter(|drift| drift.plant() == plant)
                .copied()
                .collect();
            plants::in_the_drifts(&drifts, piece.corner())
        };
        let (heather, marram, grey_dune) = (
            drifts_of(Plant::Heather),
            drifts_of(Plant::Marram),
            drifts_of(Plant::DuneGrass),
        );
        let path = plants::on_the_path(pieces.paths(piece), piece.corner());
        let moss_around = MossAround::of(pieces, piece);
        // a crop field has a margin of grass and wild flowers along its edge: by the ditch, the path or another
        // ground
        // ground, and wider along the water, past the reed of its bank
        let dry =
            |column: usize, row: usize| water.is_none_or(|water| water.kind(column, row).is_none());
        // a dike, crest and slopes, is grass whatever the field beside it is (`Grounds::on_a_dike`)
        let on_a_dike = |column: usize, row: usize| {
            grounds.is_some_and(|grounds| grounds.on_a_dike(column, row))
        };
        let by_the_edge = plants::near_the_edge(
            |column, row| {
                grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Crop)
                    && dry(column, row)
                    && !path[row * PlantField::ACROSS + column]
                    && !reed[row * PlantField::ACROSS + column]
                    && !on_a_dike(column, row)
            },
            plants::MARGIN_WIDTH,
        );
        let by_the_water = plants::near_the_edge(dry, plants::WATER_MARGIN_WIDTH);
        // the bank is plain grass, from the water and round its reed, so no flower of the margin stands in the reed
        let by_the_reed = plants::near_the_edge(
            |column, row| !reed[row * PlantField::ACROSS + column],
            plants::BANK_GRASS_WIDTH,
        );
        let on_the_bank: Vec<bool> = plants::near_the_edge(dry, plants::BANK_GRASS_WIDTH)
            .iter()
            .zip(&by_the_reed)
            .map(|(water, reed)| *water || *reed)
            .collect();
        let field_edge: Vec<bool> = by_the_edge
            .iter()
            .zip(&by_the_water)
            .map(|(edge, water)| *edge || *water)
            .collect();
        // a bulb field: its beds and the headland of bare soil round them as the tiles lay them, and grass on its
        // bank (bulbs' ground in no planted field, and round the bank's reed), where it is not water or a path
        let bulbs = |column: usize, row: usize| {
            let grounds = grounds?;
            if grounds.at(column, row) != Some(TileKind::Bulbs)
                || !dry(column, row)
                || path[row * PlantField::ACROSS + column]
            {
                return None;
            }
            Some(match grounds.beds(column, row) {
                Some(_)
                    if reed[row * PlantField::ACROSS + column]
                        || by_the_reed[row * PlantField::ACROSS + column] =>
                {
                    BulbGround::Bank
                }
                Some(beds) if beds.planted => BulbGround::Bed(beds.direction),
                Some(beds) => BulbGround::Headland(beds.direction),
                None => BulbGround::Bank,
            })
        };
        // a bog's tussocks and cotton grass keep off the pool's rim, which the shader frays in and out by about a
        // metre (`POOL_FRAY` in `water.wgsl`), so none stands in the water; only reed stands at its edge
        let by_a_pool = grounds.map(|grounds| {
            plants::near_the_edge(
                |column, row| !grounds.in_a_pool(column, row),
                plants::POOL_RIM_CLEAR,
            )
        });
        // the lighthouse's dune is grown over with grass
        let dune_grass = crate::landmarks::grass_round_the_lighthouse(pieces, piece);
        // sand with no water on it, no path over it and no marram or dune grass on it is bare: the wind ripples
        // it (where they grow, they hold the sand)
        let heights = Ground::of(pieces.heights(piece)?)
            // and a dike's grass greens the ground of a field that is not grass in the drawing
            .with_grass(|column, row| {
                let on_a_field = grounds
                    .and_then(|grounds| grounds.at(column, row))
                    .is_some_and(|kind| {
                        // grass, or a bulb field's bank, which has a pasture's ground already
                        !matches!(
                            kind,
                            TileKind::Pasture
                                | TileKind::Meadow
                                | TileKind::Hay
                                | TileKind::Damp
                                | TileKind::Bulbs
                        ) && plants::growth(kind).is_some()
                    });
                let dike = if on_a_dike(column, row) && on_a_field && dry(column, row) {
                    1.0
                } else {
                    0.0
                };
                dune_grass.share[row * PlantField::ACROSS + column].max(dike)
            })
            .with_footing(|column, row| dune_grass.footing[row * PlantField::ACROSS + column])
            // a tramline's wheel tracks are bare soil, in the wheat and across its margin where the way in from
            // the track crosses it, not on the ditch's bank
            .with_tramlines(|column, row| {
                grounds?.tramline(column, row).filter(|_| {
                    !on_the_bank[row * PlantField::ACROSS + column]
                        && !path[row * PlantField::ACROSS + column]
                        && !on_a_dike(column, row)
                        && water.is_none_or(|water| water.kind(column, row).is_none())
                })
            })
            // a raised bog is all sphagnum where it is not water, a pool or a path
            .with_moss(
                piece,
                |column, row| {
                    grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Bog)
                        && water.is_none_or(|water| water.kind(column, row).is_none())
                        && grounds.is_none_or(|grounds| !grounds.in_a_pool(column, row))
                        && !path[row * PlantField::ACROSS + column]
                },
                |column, row| moss_around.inland(column, row),
            )
            // a wood's floor, where it is not water or a path (Pascal 2026-12-16: "what you made is good for
            // forest floor")
            .with_forest_floor(|column, row| {
                // a wood only: a carr is wet alder wood on peat, whose floor is sedges and ferns (Pascal 2026-12-16:
                // "wood only")
                grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Wood)
                    && water.is_none_or(|water| water.kind(column, row).is_none())
                    && !path[row * PlantField::ACROSS + column]
            })
            // a groyne's stones, in the sea's bed
            .with_stones(|column, row| {
                grounds.map_or(0.0, |grounds| grounds.groyne_stones(column, row))
            })
            // a bulb field, where it is not water or a path
            .with_bulbs(bulbs)
            .with_bare_sand(|column, row| {
                // a slufter's sand plain by its mouth, where the tide has left it
                let slufter_sand = grounds
                    .and_then(|grounds| grounds.slufter(column, row))
                    .is_some_and(|floor| floor.sand() >= SLUFTER_SAND_FROM);
                (slufter_sand
                    || grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Sand))
                    && water.is_none_or(|water| water.kind(column, row).is_none())
                    && !path[row * PlantField::ACROSS + column]
                    && !reed[row * PlantField::ACROSS + column]
                    && !dune_grass.tufts[row * PlantField::ACROSS + column]
                    && marram[row * PlantField::ACROSS + column] < MARRAM_HOLDS
                    && grey_dune[row * PlantField::ACROSS + column] < MARRAM_HOLDS
            });
        let plants = PlantField::of(&heights, |column, row| {
            if water.is_some_and(|water| water.kind(column, row).is_some()) {
                return None;
            }
            // nor in a bog's pools, which the water's field does not hold
            if grounds.is_some_and(|grounds| grounds.in_a_pool(column, row)) {
                return None;
            }
            // a path is trodden bare: its earth shows, as the drawing draws it
            if path[row * PlantField::ACROSS + column] {
                return None;
            }
            // a slufter's floor is bare sand by its mouth, and salt meadow beyond
            if let Some(floor) = grounds.and_then(|grounds| grounds.slufter(column, row)) {
                return (floor.sand() < SLUFTER_SAND_FROM)
                    .then(|| plants::salt_meadow(f64::from(floor.sea_lavender())));
            }
            if reed[row * PlantField::ACROSS + column] {
                return plants::growth(TileKind::Marsh);
            }
            if dune_grass.tufts[row * PlantField::ACROSS + column] {
                return plants::growth(TileKind::Meadow);
            }
            let kind = grounds?.at(column, row)?;
            if kind == TileKind::Bog
                && by_a_pool
                    .as_ref()
                    .is_some_and(|near| near[row * PlantField::ACROSS + column])
            {
                return None;
            }
            let growth = plants::growth(kind)?;
            if on_a_dike(column, row) {
                return plants::growth(TileKind::Dike);
            }
            if kind == TileKind::Bulbs {
                return match bulbs(column, row)? {
                    // the bank is a pasture's short grass, as the ground is (`BANK_GROUND` in `water.wgsl`): the
                    // field beside it is grass most often, and a meadow's taller grass on the bank met it in a line
                    // (Pascal 2026-12-18: "there is a strange edge there")
                    BulbGround::Bank => plants::growth(TileKind::Pasture),
                    // the headland is bare soil
                    BulbGround::Headland(_) => None,
                    // a bed's tulips are told which way across their field's beds lie in their share of flowers
                    BulbGround::Bed(direction) => Some(plants::Growth {
                        flowers: f64::from(direction),
                        ..growth
                    }),
                };
            }
            if kind == TileKind::Crop && on_the_bank[row * PlantField::ACROSS + column] {
                // the ditch's bank is plain grass
                return Some(plants::Growth {
                    flowers: 0.0,
                    ..plants::growth(TileKind::Meadow)?
                });
            }
            if kind == TileKind::Crop && field_edge[row * PlantField::ACROSS + column] {
                return Some(plants::Growth {
                    flowers: plants::MARGIN_FLOWERS,
                    ..plants::growth(TileKind::Hay)?
                });
            }
            if kind == TileKind::Heath || kind == TileKind::Sand {
                // in a heath's and a sand's row the share of flowers is how far in a drift it is; sand
                // grows nothing outside one
                let in_a_drift = if kind == TileKind::Heath {
                    heather[row * PlantField::ACROSS + column]
                } else {
                    marram[row * PlantField::ACROSS + column]
                };
                if kind == TileKind::Sand && in_a_drift <= 0.0 {
                    // behind the foredune, short grey grass where its drifts are (`plants::GREY_DUNE`)
                    let grass = grey_dune[row * PlantField::ACROSS + column];
                    return (grass > 0.0).then_some(plants::Growth {
                        height: plants::GREY_DUNE_HEIGHT,
                        flowers: f64::from(grass),
                        ..growth
                    });
                }
                return Some(plants::Growth {
                    flowers: f64::from(in_a_drift),
                    ..growth
                });
            }
            if kind == TileKind::Crop {
                // in a crop's row the share of flowers is how far the wheel tracks of a tramline are
                // (`Grounds::tramline`): a field too small for them has none
                let grounds = grounds?;
                let tramline = grounds
                    .tramline(column, row)
                    .unwrap_or(Grounds::TRAMLINE_TOLD);
                // a harvested field is stubble (`plants::STUBBLE_HEIGHT`)
                let height = if grounds.harvested(column, row) {
                    plants::STUBBLE_HEIGHT
                } else {
                    growth.height
                };
                return Some(plants::Growth {
                    height,
                    flowers: tramline,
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

/// How far from a bog's edge, its pools and its paths: never more than this many metres is looked for.
const MOSS_FADE_REACH: i64 = 4;

/// Where a bog's moss is round a piece, asked of the world (the piece's grounds, water and pools, and the paths of it and
/// the eight pieces round it, made once when a moss sample first asks, so a piece with no bog pays nothing), so the
/// shared samples along two pieces' sides answer the same in both.
struct MossAround<'pieces> {
    pieces: &'pieces Pieces,
    piece: Piece,
    paths: std::cell::OnceCell<Vec<(Piece, Vec<bool>)>>,
}

impl<'pieces> MossAround<'pieces> {
    fn of(pieces: &'pieces Pieces, piece: Piece) -> MossAround<'pieces> {
        MossAround {
            pieces,
            piece,
            paths: std::cell::OnceCell::new(),
        }
    }

    fn paths(&self) -> &[(Piece, Vec<bool>)] {
        self.paths.get_or_init(|| {
            let mut paths = Vec::with_capacity(9);
            for column_step in -1..=1 {
                for row_step in -1..=1 {
                    let near = Piece::new(
                        self.piece.column() + column_step,
                        self.piece.row() + row_step,
                    );
                    paths.push((
                        near,
                        plants::on_the_path(self.pieces.paths(near), near.corner()),
                    ));
                }
            }
            paths
        })
    }

    /// Whether the sample nearest `east`, `north` is moss: bog, not water, a pool or a path.
    fn is_moss(&self, east: f64, north: f64) -> bool {
        let near = Piece::at(east, north);
        let (west, top) = near.corner();
        let last = (PlantField::ACROSS - 1) as f64;
        let column = ((east - west) / atrium_tiles::Heights::STEP)
            .round()
            .clamp(0.0, last) as usize;
        let row = ((top - north) / atrium_tiles::Heights::STEP)
            .round()
            .clamp(0.0, last) as usize;
        let grounds = self.pieces.grounds(near);
        grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Bog)
            && self
                .pieces
                .water(near)
                .is_none_or(|water| water.kind(column, row).is_none())
            && grounds.is_none_or(|grounds| !grounds.in_a_pool(column, row))
            && self
                .paths()
                .iter()
                .find(|(held, _)| *held == near)
                .is_none_or(|(_, path)| !path[row * PlantField::ACROSS + column])
    }

    /// How much of the moss's relief a moss sample of the piece carries, 0 next to ground that is no moss (the bog's
    /// edge, a pool, water or a path) to 1 from `MOSS_FADE_REACH` metres in, so the mat sinks to the ground round it
    /// and no sample stands as a step over the next (Pascal 2026-12-16: "blocky edge").
    fn inland(&self, column: usize, row: usize) -> f64 {
        let (west, north) = self.piece.corner();
        let east = west + column as f64 * atrium_tiles::Heights::STEP;
        let north = north - row as f64 * atrium_tiles::Heights::STEP;
        let mut nearest = (MOSS_FADE_REACH + 1) as f64;
        for up in -MOSS_FADE_REACH..=MOSS_FADE_REACH {
            for across in -MOSS_FADE_REACH..=MOSS_FADE_REACH {
                let distance = ((up * up + across * across) as f64).sqrt();
                if distance < nearest && !self.is_moss(east + across as f64, north + up as f64) {
                    nearest = distance;
                }
            }
        }
        let share = ((nearest - 1.0) / (MOSS_FADE_REACH as f64 - 1.0)).clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
    }
}
