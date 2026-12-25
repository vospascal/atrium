//! What a chunk stands on and carries: the heights of its ground, the trees
//! whose feet are on it, the water in it and the small plants that grow on it, as the generator says them. They come with a chunk's
//! picture and go together to the screen, so a chunk with heights and no trees
//! (or the other way) cannot arrive.

use std::sync::Arc;

use atrium_tiles::{
    Grounds, Growth, Heights, Landmark, Piece, Pieces, Plant, Prop, PropKind, StandingTree,
    TileKind, WaterKind,
};

use crate::animals::{self, Habitat};
use crate::carr;
use crate::dunes;
use crate::ground::{BulbGround, Ground};
use crate::plants::{self, PlantField};
use crate::rock;
use crate::water_field::WaterField;
use crate::wet_ground::{self, Drains};

#[derive(Debug, Clone)]
pub struct Land {
    pub heights: Arc<Ground>,
    pub trees: Arc<[StandingTree]>,
    /// What stands on it drawn from a model of its own (`landmarks`).
    pub landmarks: Arc<[Landmark]>,
    /// The fences, gates, stiles and bridges on it (`props`).
    pub props: Arc<[Prop]>,
    /// What the shader of the living water reads of its water, if it has any.
    pub water: Option<Arc<WaterField>>,
    /// Where what grows on it (`plants.rs`), if anything does.
    pub plants: Option<Arc<PlantField>>,
    /// How fast the ground takes the rain (`wet_ground`).
    pub drains: Drains,
    /// Where an animal may graze or swim on it (`animals`), if anywhere.
    pub habitat: Option<Arc<Habitat>>,
}

/// How far in a drift of marram sand must be for the marram to hold it, so the wind does not ripple it: by
/// eye, about where the drift's tussocks stand close.
const MARRAM_HOLDS: f32 = 0.5;
/// How much of the ground under the grass that creeps over sand, and under a drift of marram, is painted as
/// grown over.
const CREEP_GROUND: f32 = 0.8;
const MARRAM_GROUND: f32 = 0.7;

/// How much of a slufter's floor must be sand for it to be bare (`atrium_tiles::SaltMarshFloor::sand`): half, where
/// the drawing's sand plain is as much sand as meadow.
const SLUFTER_SAND_FROM: f32 = 0.5;

/// A sample of sand is under a face of chalk where chalk within this many samples stands this many metres over it, and
/// under a face of slate where slate lies within `SLATE_FACE_REACH` samples and the ground within `FACE_OVER_SAND_REACH`
/// rises `SLATE_FACE_RISE` metres over it: a slate face rises over samples that are sand too, and a triangle of them
/// that stayed sand stood in its foot as a sliver.
const FACE_OVER_SAND_REACH: usize = 2;
const CHALK_FACE_RISE: f32 = 1.0;
const SLATE_FACE_REACH: usize = 14;
const SLATE_FACE_RISE: f32 = 0.3;

/// How much of a sample must be a strand for no plant to grow on it (`atrium_tiles::Grounds::strand`): half, where the
/// shader's strand covers as much as the wood's floor.
const STRAND_BARE: f32 = 0.5;

/// How far round a gate's middle the ground is trodden by hooves and wheels, in metres. By eye.
const GATEWAY: f64 = 4.0;

/// How far from a heath its mark reaches, in samples (metres): every triangle with a corner on the heath has it.
const HEATH_REACH: isize = 1;

/// The sample of the world at (`column`, `row`) counted from `piece`'s north-west corner, which may lie in another
/// piece, as that piece and its own column and row: a sample on the side between two is the east or the south one's.
fn sample_of_the_world(piece: Piece, column: isize, row: isize) -> (Piece, usize, usize) {
    let (west, north) = piece.corner();
    let east = west + column as f64 * Heights::STEP;
    let north = north - row as f64 * Heights::STEP;
    let near = Piece::at(east, north);
    let (near_west, near_north) = near.corner();
    (
        near,
        ((east - near_west) / Heights::STEP).round() as usize,
        ((near_north - north) / Heights::STEP).round() as usize,
    )
}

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
        let (west, north) = piece.corner();
        let gates: Vec<(f64, f64)> = pieces
            .props(piece)
            .iter()
            .filter(|prop| prop.kind() == PropKind::Gate)
            .map(Prop::middle)
            .collect();
        let path = plants::on_the_path(pieces.paths(piece), piece.corner());
        let carr = carr::share(|column, row| {
            let (near, column, row) = sample_of_the_world(piece, column, row);
            let kind = pieces.grounds(near)?.at(column, row)?;
            Some(kind == TileKind::Carr)
        });
        let off_the_path = plants::from_the_path(pieces.paths(piece), piece.corner());
        // on dry sand the marram gathers on the crests, and grass creeps in from the land beside it (`dunes.rs`)
        let (marram, creep) = sand_growth(pieces, piece, marram);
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
        // an orchard's samples, with how close the nearest apple tree's trunk is, the trees of the pieces round
        // this one counted too: looked for only where the piece has an orchard
        let in_an_orchard = |column: usize, row: usize| {
            grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Orchard)
                && dry(column, row)
                && !path[row * PlantField::ACROSS + column]
                && !on_a_dike(column, row)
        };
        let has_orchard = (0..Heights::ACROSS)
            .any(|row| (0..Heights::ACROSS).any(|column| in_an_orchard(column, row)));
        let trunks = has_orchard.then(|| {
            let trunks = (-1..=1).flat_map(|column_step| {
                (-1..=1).flat_map(move |row_step| {
                    pieces.trees(Piece::new(
                        piece.column() + column_step,
                        piece.row() + row_step,
                    ))
                })
            });
            plants::trunk_closeness(
                piece.corner(),
                trunks
                    .filter(|tree| tree.growth() == Growth::Apple)
                    .map(|tree| (tree.east(), tree.north())),
            )
        });
        let orchard = |column: usize, row: usize| {
            let trunks = trunks.as_ref()?;
            in_an_orchard(column, row).then(|| trunks[row * PlantField::ACROSS + column])
        };
        // the lighthouse's dune is grown over with grass
        let dune_grass = crate::landmarks::grass_round_the_lighthouse(pieces, piece);
        // sand with no water on it, no path over it and no marram or dune grass on it is bare: the wind ripples
        // it (where they grow, they hold the sand)
        // whether ground of a rock is in the piece or one round it, so the shore beside a cliff's foot is looked for
        // only there
        let bare_at =
            |column: usize, row: usize| grounds.and_then(|grounds| grounds.foot_rock(column, row));
        let rock_near = (-1..=1).any(|row_step| {
            (-1..=1).any(|column_step| {
                let near = Piece::new(piece.column() + column_step, piece.row() + row_step);
                pieces.grounds(near).is_some_and(|grounds| {
                    (0..Heights::ACROSS).any(|row| {
                        (0..Heights::ACROSS).any(|column| {
                            grounds
                                .at(column, row)
                                .is_some_and(|kind| rock::rock_of(kind).is_some())
                        })
                    })
                })
            })
        });
        // the sand under a face of rock is that rock to the mesh: a triangle of it is its first corner's ground, so
        // one from a sample of sand up the face was sand, and the face stood in teeth. The shader paints the face
        // only where the ground is steep, so the foot is where the face leaves the sand and not a line of samples
        let under_a_face = |column: usize, row: usize| -> Option<u8> {
            if grounds.and_then(|grounds| grounds.at(column, row)) != Some(TileKind::Sand) {
                return None;
            }
            let here = pieces.heights(piece)?.at(column, row)?;
            // the height and the number of the rock of every sample within `reach`
            let around = |reach: usize| {
                let reach = reach as isize;
                (-reach..=reach)
                    .flat_map(move |up| (-reach..=reach).map(move |across| (across, up)))
                    .filter_map(move |(across, up)| {
                        let (near, column, row) =
                            sample_of_the_world(piece, column as isize + across, row as isize + up);
                        let height = pieces.heights(near)?.at(column, row)?;
                        let number = pieces
                            .grounds(near)
                            .and_then(|grounds| rock::rock_of(grounds.at(column, row)?))
                            .map(|(number, _)| number);
                        Some((height, number))
                    })
            };
            let slate_number = rock::rock_of(TileKind::Slate).map(|(number, _)| number);
            let slate = || {
                around(FACE_OVER_SAND_REACH)
                    .any(|(height, _)| height > here + SLATE_FACE_RISE)
                    .then(|| {
                        around(SLATE_FACE_REACH).find_map(|(_, number)| {
                            number.filter(|&number| Some(number) == slate_number)
                        })
                    })
                    .flatten()
            };
            let chalk = || {
                around(FACE_OVER_SAND_REACH)
                    .find_map(|(height, number)| number.filter(|_| height > here + CHALK_FACE_RISE))
            };
            slate().or_else(chalk)
        };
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
                // a crop field's margin and its ditch's bank are a grassy verge
                let at = row * PlantField::ACROSS + column;
                let verge = grounds.and_then(|grounds| grounds.at(column, row))
                    == Some(TileKind::Crop)
                    && (field_edge[at] || on_the_bank[at])
                    && dry(column, row)
                    && !path[at];
                // and on sand, how much of it the plants grow over, which its painted ground goes by
                let on_sand = if grounds.and_then(|grounds| grounds.at(column, row))
                    == Some(TileKind::Sand)
                {
                    (marram[at] * MARRAM_GROUND)
                        .max(grey_dune[at])
                        .max(creep[at] * CREEP_GROUND)
                } else {
                    0.0
                };
                dune_grass.share[at]
                    .max(if verge { 1.0 } else { dike })
                    .max(on_sand)
            })
            .with_footing(|column, row| dune_grass.footing[row * PlantField::ACROSS + column])
            .with_trodden(|column, row| {
                let place = [west + column as f64, north - row as f64];
                dry(column, row)
                    && gates
                        .iter()
                        .any(|gate| (place[0] - gate.0).hypot(place[1] - gate.1) < GATEWAY)
            })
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
            // a strand under a wood's edge on a sheltered creek of the sea, and the creek's bed of mud
            .with_shore(
                |column, row| grounds.map_or(0.0, |grounds| grounds.strand(column, row)),
                |column, row| grounds.map_or(0.0, |grounds| grounds.sea_mud(column, row)),
            )
            // plain pasture, and a bulb field's bank, which is the same grass; a dike's grass is its own
            .with_pasture(|column, row| {
                let pasture = match grounds.and_then(|grounds| grounds.at(column, row)) {
                    Some(TileKind::Pasture) => true,
                    Some(TileKind::Bulbs) => bulbs(column, row) == Some(BulbGround::Bank),
                    _ => false,
                };
                pasture
                    && dry(column, row)
                    && !path[row * PlantField::ACROSS + column]
                    && !on_a_dike(column, row)
            })
            // a reed marsh, painted whole (`marsh_ground`), its pools and the water's edge too; the salt marsh
            // is the sea's
            .with_reed_marsh(|column, row| {
                if !is_reed_marsh(grounds, column, row)
                    || path[row * PlantField::ACROSS + column]
                    || on_a_dike(column, row)
                {
                    return 0.0;
                }
                marsh_inland(pieces, piece, column, row)
            })
            // a cut hay meadow, whose stubble and windrows the shader paints (`hay_ground`)
            .with_hay(|column, row| {
                grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Hay)
                    && dry(column, row)
                    && !path[row * PlantField::ACROSS + column]
                    && !on_a_dike(column, row)
            })
            // an alder carr's wet floor, and a few metres out into the grass or the wood beside it
            .with_carr(|column, row| {
                let shares = match carr.as_ref() {
                    Some(shares) if !on_a_dike(column, row) => shares,
                    _ => return 0.0,
                };
                // and under the water beside it, whose own edge is drawn over it: stopped at the water's samples it
                // ended at the shore in teeth a metre long
                if water.is_some_and(|water| water.kind(column, row).is_some()) {
                    return shares[row * PlantField::ACROSS + column];
                }
                match grounds.and_then(|grounds| grounds.at(column, row)) {
                    Some(
                        TileKind::Carr
                        | TileKind::Pasture
                        | TileKind::Meadow
                        | TileKind::Hay
                        | TileKind::Damp
                        | TileKind::Marsh
                        | TileKind::Wood,
                    ) => shares[row * PlantField::ACROSS + column],
                    _ => 0.0,
                }
            })
            // an orchard's floor, which knows how close its apple trees' trunks are
            .with_orchard(orchard)
            // damp grassland, its puddles too
            .with_damp(|column, row| {
                grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Damp)
                    && dry(column, row)
                    && !path[row * PlantField::ACROSS + column]
                    && !on_a_dike(column, row)
            })
            // a path through grass or over sand is trodden; one through a wood is the drawing's. Over sand it is
            // told by how far off the path a sample is, so its edge is a line and not the samples' metre steps
            .with_earth_path(|column, row| {
                if !dry(column, row) {
                    return 0.0;
                }
                let index = row * PlantField::ACROSS + column;
                match grounds.and_then(|grounds| grounds.at(column, row)) {
                    _ if path[index] && on_a_dike(column, row) => 1.0,
                    Some(
                        TileKind::Pasture
                        | TileKind::Meadow
                        | TileKind::Hay
                        | TileKind::Orchard
                        | TileKind::Carr
                        | TileKind::Heath,
                    ) if path[index] => 1.0,
                    // (a rock's stays the drawing's too, but its ground is painted round it)
                    Some(TileKind::Slate | TileKind::Chalk) if path[index] => 1.0,
                    Some(TileKind::Sand) => (0.5 - off_the_path[index] / 2.0).clamp(0.0, 1.0),
                    _ => 0.0,
                }
            })
            // a bulb field, where it is not water or a path
            .with_bulbs(bulbs)
            // a crop's fields, their margins with them: not a dike, a path, water or the mown bank of a ditch
            .with_crop(|column, row| {
                let grounds = grounds?;
                let way = grounds.crop_rows(column, row)?;
                (dry(column, row)
                    && !path[row * PlantField::ACROSS + column]
                    && !on_a_dike(column, row))
                .then(|| (way, grounds.harvested(column, row)))
            })
            .with_bare_sand(|column, row| {
                // a slufter's sand plain by its mouth, under its water too: the water's shader draws the bed the
                // tide uncovers there as the sea's sand and not as mud (`living_water`)
                let slufter_sand = grounds
                    .and_then(|grounds| grounds.salt_marsh(column, row))
                    .is_some_and(|floor| floor.sand() >= SLUFTER_SAND_FROM);
                (slufter_sand
                    || (grounds.and_then(|grounds| grounds.at(column, row))
                        == Some(TileKind::Sand)
                        && water.is_none_or(|water| water.kind(column, row).is_none())))
                    && !path[row * PlantField::ACROSS + column]
                    && !reed[row * PlantField::ACROSS + column]
                    && !dune_grass.tufts[row * PlantField::ACROSS + column]
                    && marram[row * PlantField::ACROSS + column] < MARRAM_HOLDS
                    && grey_dune[row * PlantField::ACROSS + column] < MARRAM_HOLDS
            })
            // all sand, grown on or bare: the shader tones it and paints the grass over it. Under water too,
            // which the water paints over, so the tone does not stop in the mesh's metre steps at a shore
            .with_sand(|column, row| {
                grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Sand)
            })
            // the bare rock of a cliff (`rock.rs`): which rock each sample's kind has, the slope of every sample, its
            // heights past the chunk's sides read from the pieces round it, and the cliff's foot: ground of a rock
            // that is low and near the sea (the shader paints the face over it where it is bare, so the foot runs on
            // under the face's toe and no ground between the two shows)
            .with_rock(
                |column, row| {
                    // rock lying bare at a cliff's foot (`Grounds::foot_rock`) counts for itself and for the
                    // sea's samples beside it, not for the sand beside a boulder
                    let in_the_sea =
                        grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Sea);
                    let here = (column as isize, row as isize);
                    let rock_at = |column: isize, row: isize| {
                        let itself = (column, row) == here;
                        let (near, column, row) = sample_of_the_world(piece, column, row);
                        let grounds = pieces.grounds(near)?;
                        grounds
                            .foot_rock(column, row)
                            .filter(|_| itself || in_the_sea)
                            .or_else(|| grounds.at(column, row))
                            .and_then(rock::rock_of)
                            .map(|(number, rock)| (number, rock, near, column, row))
                    };
                    if let Some((number, ..)) = rock_at(column as isize, row as isize) {
                        return number;
                    }
                    // the shore beside a cliff's foot is its foot too, under the sea's water: the drawing's ground
                    // between the foot's last sample and the shore showed between the two in teeth a metre long.
                    // And the shore beside a wall that stands in the water with no foot (slate's) is the wall's
                    // rock: a triangle of the mesh is one rock, its first corner's, so the triangles from a sample
                    // of the sea up the wall were the drawing's sea in teeth as high as the wall
                    if !rock_near {
                        return 0;
                    }
                    if let Some(number) = under_a_face(column, row) {
                        return number;
                    }
                    let low_here = {
                        let (near, column, row) =
                            sample_of_the_world(piece, column as isize, row as isize);
                        pieces
                            .heights(near)
                            .and_then(|heights| heights.at(column, row))
                            .is_some_and(|height| height < rock::FOOT_UNDER)
                    };
                    let reach = rock::FOOT_SHORE_REACH as isize;
                    (-reach..=reach)
                        .flat_map(|up| (-reach..=reach).map(move |across| (across, up)))
                        .find_map(|(across, up)| {
                            let (number, rock, near, near_column, near_row) =
                                rock_at(column as isize + across, row as isize + up)?;
                            let low = if rock.foot {
                                pieces
                                    .heights(near)?
                                    .at(near_column, near_row)
                                    .is_some_and(|height| height < rock::FOOT_UNDER)
                            } else {
                                low_here
                            };
                            low.then_some(number)
                        })
                        .unwrap_or(0)
                },
                |column, row| {
                    let (near, column, row) = sample_of_the_world(piece, column, row);
                    pieces.heights(near)?.at(column, row)
                },
                |number, column, row, height| {
                    let reach = rock::FOOT_SEA_REACH as isize;
                    rock::ROCKS[usize::from(number) - 1].foot
                        && height < rock::FOOT_UNDER
                        && (-reach..=reach).any(|up| {
                            (-reach..=reach).any(|across| {
                                let (near, column, row) = sample_of_the_world(
                                    piece,
                                    column as isize + across,
                                    row as isize + up,
                                );
                                pieces.water(near).is_some_and(|water| {
                                    water.kind(column, row) == Some(WaterKind::Sea)
                                })
                            })
                        })
                },
            )
            // and the slate on sand has no tongues of sand in it
            .with_closed_face(
                rock::rock_of(TileKind::Slate).map_or(0, |(number, _)| number),
                |column, row| {
                    grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Sand)
                },
            )
            .with_bare_rock(|column, row| bare_at(column, row).is_some())
            // and slate goes down into the sea whole
            .with_rock_to_the_sea(
                |column, row| {
                    rock_near
                        && grounds.and_then(|grounds| grounds.at(column, row))
                            == Some(TileKind::Sea)
                },
                |column, row, slope| {
                    let lies_bare = bare_at(column, row);
                    let wall = grounds
                        .and_then(|grounds| grounds.at(column, row))
                        .filter(|kind| kind.bare_from().is_some_and(|bare| slope >= bare));
                    lies_bare
                        .or(wall)
                        .and_then(rock::rock_of)
                        .filter(|(_, rock)| !rock.foot)
                        .map(|(number, _)| number)
                },
            )
            // a salt marsh's meadow, whose clumps and mud the shader paints under the tufts; a slufter's sand by its
            // mouth is bare and a path trodden
            .with_salt_marsh(|column, row| {
                grounds
                    .and_then(|grounds| grounds.salt_marsh(column, row))
                    .is_some_and(|floor| floor.sand() < SLUFTER_SAND_FROM)
                    && dry(column, row)
                    && !path[row * PlantField::ACROSS + column]
            });
        // a dike's ground and grass are told by their smoothed slope, and its look fades into the grass beside it
        // (`dike.rs`)
        let dike = crate::dike::near(
            |column, row| {
                let (near, column, row) = sample_of_the_world(piece, column, row);
                pieces
                    .grounds(near)
                    .is_some_and(|grounds| grounds.on_a_dike(column, row))
            },
            |column, row| {
                let (near, column, row) = sample_of_the_world(piece, column, row);
                pieces.heights(near)?.at(column, row)
            },
            |column, row| {
                dry(column, row)
                    && matches!(
                        grounds.and_then(|grounds| grounds.at(column, row)),
                        Some(
                            TileKind::Pasture
                                | TileKind::Meadow
                                | TileKind::Hay
                                | TileKind::Dike
                                | TileKind::Crop
                        )
                    )
            },
        );
        let heights = heights.with_dike(|column, row| {
            let mut sample = (*dike.as_ref()?.get(row * PlantField::ACROSS + column)?)?;
            // over a crop field only as far as its margin of grass, and no further under the crop
            if grounds.and_then(|grounds| grounds.at(column, row)) == Some(TileKind::Crop)
                && !on_a_dike(column, row)
            {
                let shorter = crate::dike::FEATHER / plants::MARGIN_WIDTH as f64;
                sample.share = (1.0 - (1.0 - sample.share) * shorter as f32).max(0.0);
            }
            dry(column, row).then_some(sample)
        });
        // a flower meadow's ground, painted whole (`meadow_ground` in `water.wgsl`): its own ground, dry, not a dike's
        let heights = heights.with_meadow(|column, row| {
            let (near, column, row) = sample_of_the_world(piece, column, row);
            pieces.grounds(near).is_some_and(|grounds| {
                grounds.at(column, row) == Some(TileKind::Meadow) && !grounds.on_a_dike(column, row)
            })
        });
        // a heath's ground, and the ground round it its mark reaches, painted by the shader where the drawing's colour
        // says heath
        let heath_at = |column: isize, row: isize| {
            let (near, column, row) = sample_of_the_world(piece, column, row);
            pieces.grounds(near).is_some_and(|grounds| {
                grounds.at(column, row) == Some(TileKind::Heath) && !grounds.on_a_dike(column, row)
            })
        };
        // only in a piece with a heath in it or one round it
        let heath_near = (-1..=1).any(|row_step| {
            (-1..=1).any(|column_step| {
                let near = Piece::new(piece.column() + column_step, piece.row() + row_step);
                pieces.grounds(near).is_some_and(|grounds| {
                    (0..Heights::ACROSS).any(|row| {
                        (0..Heights::ACROSS)
                            .any(|column| grounds.at(column, row) == Some(TileKind::Heath))
                    })
                })
            })
        });
        let heights = heights.with_heath(|column, row| {
            let (column, row) = (column as isize, row as isize);
            heath_near
                && (-HEATH_REACH..=HEATH_REACH).any(|up| {
                    (-HEATH_REACH..=HEATH_REACH).any(|across| heath_at(column + across, row + up))
                })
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
            // and a strand is stones and weed the tide leaves
            if grounds.is_some_and(|grounds| grounds.strand(column, row) >= STRAND_BARE) {
                return None;
            }
            // a salt marsh's floor is salt meadow, and a slufter's is bare sand by its mouth
            if let Some(floor) = grounds.and_then(|grounds| grounds.salt_marsh(column, row)) {
                return (floor.sand() < SLUFTER_SAND_FROM)
                    .then(|| plants::salt_meadow(f64::from(floor.sea_lavender())));
            }
            if reed[row * PlantField::ACROSS + column] {
                return plants::growth(TileKind::Marsh);
            }
            if dune_grass.tufts[row * PlantField::ACROSS + column] {
                return Some(plants::plain_grass());
            }
            let kind = grounds?.at(column, row)?;
            // where chalk or slate is steeper than turf holds it is bare: the shader paints a kind with a rock so
            // (`rock.rs`), by the same slope it is given, and the drawing draws the others so (`Tone::Bare`); and the
            // foot of a cliff with a rock is shingle
            if kind
                .bare_from()
                .is_some_and(|bare| heights.slope(column, row) > bare)
                || heights.cliff_foot(column, row)
                || bare_at(column, row).is_some()
            {
                return None;
            }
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
            if kind == TileKind::Carr {
                // in a carr's row the share of flowers is how much of the sample is carr, which says how high
                // the water stands (`carr_level`)
                let share = carr.as_ref()?[row * PlantField::ACROSS + column];
                return Some(plants::Growth {
                    flowers: f64::from(share),
                    ..growth
                });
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
                    ..plants::plain_grass()
                });
            }
            if kind == TileKind::Crop && field_edge[row * PlantField::ACROSS + column] {
                return Some(plants::crop_margin(plants::MARGIN_FLOWERS));
            }
            if kind == TileKind::Orchard {
                // in an orchard's row the share of flowers is how close a trunk is
                return Some(plants::Growth {
                    flowers: orchard(column, row).map_or(0.0, f64::from),
                    ..growth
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
                    let grass = grey_dune[row * PlantField::ACROSS + column]
                        .max(creep[row * PlantField::ACROSS + column]);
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
                    rows_way: grounds.crop_rows(column, row).unwrap_or(0),
                    ..growth
                });
            }
            // in a reed marsh the reeds leave its pools open, as the ground under them does (`marsh_wet`)
            Some(plants::Growth {
                thinned_over_pools: is_reed_marsh(grounds, column, row),
                ..growth
            })
        });
        Some(Land {
            heights: Arc::new(heights),
            trees: pieces.trees(piece).into(),
            landmarks: pieces.landmarks(piece).into(),
            props: pieces.props(piece).into(),
            water: WaterField::of(pieces, piece).map(Arc::new),
            plants: plants.map(Arc::new),
            drains: wet_ground::drains_of(grounds),
            habitat: animals::habitat_of(pieces, piece),
        })
    }
}

/// Whether the sample is a reed marsh's ground, and not a salt marsh's.
fn is_reed_marsh(grounds: Option<&Grounds>, column: usize, row: usize) -> bool {
    grounds.is_some_and(|grounds| {
        grounds.at(column, row) == Some(TileKind::Marsh)
            && grounds.salt_marsh(column, row).is_none()
    })
}

/// Where the ground round a marsh sample is looked at for how far into the marsh it is: metres east and north.
const MARSH_LOOK: [(isize, isize); 16] = [
    (2, 0),
    (-2, 0),
    (0, 2),
    (0, -2),
    (2, 2),
    (2, -2),
    (-2, 2),
    (-2, -2),
    (5, 0),
    (-5, 0),
    (0, 5),
    (0, -5),
    (4, 4),
    (4, -4),
    (-4, 4),
    (-4, -4),
];

/// How far into a reed marsh a marsh sample of `piece` is: the share of the ground round it (`MARSH_LOOK`) that is
/// marsh or water, asked of the world so two pieces answer the same along their side. About a half on the marsh's
/// edge to other land, 1 from 6 m in; at least 1 in 255, so the sample is still the marsh's.
fn marsh_inland(pieces: &Pieces, piece: Piece, column: usize, row: usize) -> f32 {
    let inside = MARSH_LOOK
        .iter()
        .filter(|(east, north)| {
            let (near, column, row) =
                sample_of_the_world(piece, column as isize + east, row as isize - north);
            is_reed_marsh(pieces.grounds(near), column, row)
                || pieces
                    .water(near)
                    .is_some_and(|water| water.kind(column, row).is_some())
        })
        .count();
    (inside as f32 / MARSH_LOOK.len() as f32).max(1.0 / 255.0)
}

/// The dry sand of a piece: how far in a drift of marram each of its samples is taken to be (`dunes::marram_share`
/// of the generator's `drifts`) and how much of it grass creeps over from the land beside it, asked of the world
/// past the piece's sides, so two pieces answer the same along them. Nothing for other ground.
fn sand_growth(pieces: &Pieces, piece: Piece, mut marram: Vec<f32>) -> (Vec<f32>, Vec<f32>) {
    let mut creep = vec![0.0_f32; marram.len()];
    let Some(grounds) = pieces.grounds(piece) else {
        return (marram, creep);
    };
    let kind_at = |column: isize, row: isize| {
        let (near, column, row) = sample_of_the_world(piece, column, row);
        pieces.grounds(near)?.at(column, row)
    };
    let height_at = |column: isize, row: isize| {
        let (near, column, row) = sample_of_the_world(piece, column, row);
        pieces.heights(near)?.at(column, row)
    };
    for row in 0..Heights::ACROSS {
        for column in 0..Heights::ACROSS {
            if grounds.at(column, row) != Some(TileKind::Sand) {
                continue;
            }
            let index = row * PlantField::ACROSS + column;
            let (column, row) = (column as isize, row as isize);
            if let Some(height) = height_at(column, row) {
                let round: f32 = dunes::ring(dunes::CREST_REACH)
                    .iter()
                    .map(|(east, south)| height_at(column + east, row + south).unwrap_or(height))
                    .sum::<f32>()
                    / 8.0;
                marram[index] =
                    dunes::marram_share(marram[index], dunes::crest(height, round), height);
            }
            creep[index] = dunes::CREEP
                .iter()
                .find(|(reach, _)| {
                    dunes::ring(*reach).iter().any(|(east, south)| {
                        kind_at(column + east, row + south).is_some_and(dunes::creeps)
                    })
                })
                .map_or(0.0, |(_, share)| *share);
        }
    }
    (marram, creep)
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
