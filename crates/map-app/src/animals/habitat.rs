//! Where on a piece of ground an animal may be: which samples of the metre grid are pasture it can graze, which
//! are water it can swim on, and which of each hang together. Pure: from what the generator says of the piece.
//!
//! The ground of the animals seldom seen is a flag of its own each (`WADE` to `HAUL`), which may lie over one
//! another and over pasture.
//!
//! An animal stays on its samples by keeping a disk round each place it goes to clear (`clear`), so a land
//! animal never gets onto water, a path, a dike or another ground, nor through a fence, and a water bird never
//! onto land. The side
//! of a piece is kept clear of too: a herd belongs to one piece, so a painted piece changes only its own.

use atrium_tiles::{Heights, Piece, Pieces, PropKind, TileKind, WaterKind, TIDE_RANGE_METRES};

use super::brackish;
use crate::plants;

/// Samples along a side, both sides counted.
pub const ACROSS: usize = Heights::ACROSS;

/// A sample an animal can graze.
pub const GRAZE: u16 = 1;
/// A sample a water bird can swim on: fresh water, and none the sea's comes into or that is near it (`brackish.rs`).
pub const SWIM: u16 = 2;
/// Fresh water a heron can stand in, and the bank by it.
pub const WADE: u16 = 4;
/// Wet meadow and polder grass: a stork's.
pub const MEADOW: u16 = 8;
/// Grazed grass, arable land and the grass of the dunes: a hare's. Not the tall grass of a meadow, which hides it.
pub const OPEN: u16 = 16;
/// Land along a wood, a fence, a dike or the dunes: a fox's.
pub const EDGE: u16 = 32;
/// Open ground near a wood: a roe deer's.
pub const COVER: u16 = 64;
/// A sandbank the tide uncovers, or a beach by the sea: a seal's.
pub const HAUL: u16 = 128;
/// The grounds something lives on; the flags after them say only where an animal may go.
const LIVED_ON: u16 = GRAZE | SWIM | WADE | MEADOW | OPEN | EDGE | COVER | HAUL;
/// Any dry ground an animal in flight runs over, paths and dikes too: no fence, trunk, reed, building or cliff.
pub const LAND: u16 = 256;
/// The floor of a wood or a carr, between the trunks.
pub const WOOD: u16 = 512;
/// Tall growth a hare goes to ground in: a meadow, hay, heath and the grass of the dunes.
pub const ROUGH: u16 = 1024;
/// The sea, at any depth, clear of a groyne's stones: a seal's way out.
pub const SEA: u16 = 2048;
/// A tree's trunk: what an animal stands in the lee of.
pub const TRUNK: u16 = 4096;
/// The reeds, the shallows and the bank by fresh water, away from the sea's (`brackish.rs`): what a goose pushes through
/// on its way to the water, and does not graze.
pub const SHORE: u16 = 8192;
/// Where a duck or a swan walks ashore: the shallows of fresh water, the bank beside it and short grass, nowhere
/// steep, tall or on a path, nor near the sea's water (`brackish.rs`).
pub const WATERSIDE: u16 = 16384;

/// How deep a heron stands, in metres: its model's hip is at 37 cm, and it keeps its feathers dry.
pub(super) const WADE_DEPTH: f32 = 0.3;
/// How deep the water may be over the ground of an animal that keeps its feet dry, in metres: a bank's wet rim.
pub(super) const DRY_DEPTH: f32 = 0.05;
/// How far off the water its bank goes, and a heron's, in metres (by eye).
const BANK: u8 = 2;
const WADERS_BANK: u8 = 3;
/// How far from an edge a fox keeps, how far from a wood a roe deer, and how far up a beach a seal, in metres (by
/// eye).
const ALONG_EDGE: u8 = 14;
const FROM_COVER: u8 = 25;
const UP_THE_BEACH: u8 = 30;
/// How deep at high water a sandbank a seal hauls out on is at most, and how high a beach stands, in metres.
const BANK_DEPTH: f32 = 1.0;
const BEACH_HEIGHT: f32 = 1.0;
/// From how high the sand is the grass of the dunes, in metres.
const DUNES_FROM: f32 = 1.5;
/// How much the ground may rise in a metre where an animal runs (by eye: a dike's side, no cliff).
const STEEPEST: f32 = 0.7;

/// How deep the water is at most that a duck or a swan walks ashore through, in metres (by eye).
const SHALLOWS: f32 = 0.3;

/// How much water a bird swims in at least, in metres.
pub(super) const SWIM_DEPTH: f32 = 0.1;
/// How far off a path's bare earth and a tree's trunk and a landmark's middle an animal keeps, in metres (by
/// eye: a length of it).
const OFF_PATH: f32 = 1.0;
const OFF_TRUNK: f64 = 1.0;
const OFF_LANDMARK: f64 = 3.0;
/// How far to either side of a fence, a gate or a stile no sample is grazed: over half the diagonal of a sample's
/// square, so that no run of samples leaks through the line, at whatever slant it lies.
const OFF_FENCE: f64 = 0.75;
/// How far from a field's samples water counts as beside it, in samples.
const BESIDE: isize = 6;
/// Half the diagonal of a sample's square: a disk is clear if every sample within its radius and this is, so
/// that the sample nearest any point of it is among them.
const SAMPLE_REACH: f32 = 0.71;

/// What the generator says of one sample.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sample {
    /// Pasture free for an animal: no water, path, dike, pool, reed, trunk or landmark.
    pub graze: bool,
    /// Whether a water bird can swim here (`SWIM`).
    pub swim: bool,
    /// How deep the fresh water is here, in metres.
    pub depth: f32,
    /// The flags of the animals seldom seen (`WADE` to `HAUL`).
    pub wild: u16,
    /// How far the tide has to have fallen from high water before this is dry, in metres.
    pub covered: f32,
}

/// One connected ground or water of a piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its samples that are this piece's own (not the east and south sides, which are the next piece's).
    pub samples: u32,
    /// The least hash over its samples of where they are in the world: a name it keeps through a change that
    /// does not take that sample.
    pub key: u64,
    /// The samples on it, as `row * ACROSS + column`.
    pub cells: Vec<u32>,
    /// For a field: the waters within `BESIDE` of it (labels of `Habitat::waters`).
    pub beside: Vec<u16>,
}

/// The samples of one kind that hang together, side by side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parts {
    /// Which part each sample is on: its index in `parts` plus 1, 0 for none.
    pub labels: Vec<u16>,
    pub parts: Vec<Part>,
}

impl Parts {
    pub fn label(&self, column: usize, row: usize) -> u16 {
        self.labels[row * ACROSS + column]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Habitat {
    /// The north-west corner, metres east and north.
    corner: (f64, f64),
    flags: Vec<u16>,
    /// The depth of the fresh water at each sample in centimetres, at most 255.
    depths: Vec<u8>,
    /// `Sample::covered` in centimetres; empty where no sample is under the sea.
    covered: Vec<u8>,
    pub fields: Parts,
    pub waters: Parts,
    /// How far each sample is from an edge (a wood, a fence, a dike, the dunes), in decimetres, at most 255; empty
    /// where nothing is said of edges.
    edges: Vec<u8>,
    /// How high what stands on each square of `TOPS` metres reaches over the ground, in metres, rounded up; empty where
    /// nothing is said of it.
    tops: Vec<u8>,
}

/// The side of a square of `Habitat::tops`, in metres, and how many there are along a side.
const TOPS: usize = 2;
/// How much wider than its crown a tree is for one that flies by, in metres.
const SWAYS: f64 = 0.5;
const TOPS_ACROSS: usize = (ACROSS - 1) / TOPS;
/// How high the reeds, a fence and a bridge's rail are for one that flies over them, in metres (by eye, rounded up),
/// and how far round a landmark's middle it reaches: a low one, and one of over ten metres.
const REEDS_HIGH: u8 = 3;
const FENCE_HIGH: u8 = 2;
const LANDMARK_ROUND: [f64; 2] = [1.5, 8.0];

impl Habitat {
    /// From what `sample` says of each sample, `column` metres east and `row` metres south of `corner`.
    pub fn new(corner: (f64, f64), sample: impl Fn(usize, usize) -> Sample) -> Habitat {
        let mut flags = vec![0; ACROSS * ACROSS];
        let mut depths = vec![0; ACROSS * ACROSS];
        let mut covered = Vec::new();
        for row in 0..ACROSS {
            for column in 0..ACROSS {
                let index = row * ACROSS + column;
                let told = sample(column, row);
                flags[index] = told.wild;
                if told.graze {
                    flags[index] |= GRAZE;
                }
                if told.covered > 0.0 {
                    covered.resize(ACROSS * ACROSS, 0);
                    covered[index] = (told.covered * 100.0).ceil().min(255.0) as u8;
                }
                if told.swim {
                    flags[index] |= SWIM;
                }
                depths[index] = (told.depth * 100.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        let waters = connected(corner, &flags, SWIM);
        let mut fields = connected(corner, &flags, GRAZE);
        for part in &mut fields.parts {
            let mut beside = Vec::new();
            for &cell in &part.cells {
                let (column, row) = (cell as usize % ACROSS, cell as usize / ACROSS);
                // a look in the eight directions, a few steps each, is enough to find water beside a field
                for (across, down) in [
                    (1, 0),
                    (-1, 0),
                    (0, 1),
                    (0, -1),
                    (1, 1),
                    (1, -1),
                    (-1, 1),
                    (-1, -1),
                ] {
                    for step in 1..=BESIDE {
                        let column = column as isize + across * step;
                        let row = row as isize + down * step;
                        if !(0..ACROSS as isize).contains(&column)
                            || !(0..ACROSS as isize).contains(&row)
                        {
                            break;
                        }
                        let label = waters.label(column as usize, row as usize);
                        if label != 0 && !beside.contains(&label) {
                            beside.push(label);
                        }
                    }
                }
            }
            beside.sort_unstable();
            part.beside = beside;
        }
        Habitat {
            corner,
            flags,
            depths,
            covered,
            fields,
            waters,
            edges: Vec::new(),
            tops: Vec::new(),
        }
    }

    /// The habitat of a piece, or `None` where the generator says nothing of its ground or there is no sample of any animal's.
    pub fn of(pieces: &Pieces, piece: Piece) -> Option<Habitat> {
        let grounds = pieces.grounds(piece)?;
        let water = pieces.water(piece);
        let corner = piece.corner();
        let off_path = plants::from_the_path(pieces.paths(piece), corner);
        let reed = plants::round_the_reeds(pieces.reeds(piece), corner);
        let mut taken = vec![false; ACROSS * ACROSS];
        let mut trunks = vec![false; ACROSS * ACROSS];
        let mut tops = vec![0u8; TOPS_ACROSS * TOPS_ACROSS];
        let mut reaches = |east: f64, north: f64, radius: f64, height: f64| {
            let span = |at: f64| {
                let square = |at: f64| (at / TOPS as f64).floor().max(0.0) as usize;
                square(at - radius)..(square(at + radius) + 1).min(TOPS_ACROSS)
            };
            if east + radius < corner.0 || north - radius > corner.1 {
                return;
            }
            for row in span(corner.1 - north) {
                for column in span(east - corner.0) {
                    let top = &mut tops[row * TOPS_ACROSS + column];
                    *top = (*top).max(height.ceil() as u8);
                }
            }
        };
        let mut keep_off = |east: f64, north: f64, radius: f64, trunk: bool| {
            let column = east - corner.0;
            let row = corner.1 - north;
            let span = |at: f64| {
                let low = (at - radius).floor().max(0.0) as usize;
                let high = ((at + radius).ceil().max(0.0) as usize).min(ACROSS - 1);
                low..=high
            };
            for y in span(row) {
                for x in span(column) {
                    if (x as f64 - column).hypot(y as f64 - row) <= radius {
                        taken[y * ACROSS + x] = true;
                        trunks[y * ACROSS + x] |= trunk;
                    }
                }
            }
        };
        // the trees and landmarks of the pieces round this one too: a crown's trunk may stand just over a side
        for column_step in -1..=1 {
            for row_step in -1..=1 {
                let near = Piece::new(piece.column() + column_step, piece.row() + row_step);
                for tree in pieces.trees(near) {
                    keep_off(tree.east(), tree.north(), OFF_TRUNK, true);
                    reaches(
                        tree.east(),
                        tree.north(),
                        tree.radius() + SWAYS,
                        tree.height(),
                    );
                }
                for landmark in pieces.landmarks(near) {
                    keep_off(landmark.east(), landmark.north(), OFF_LANDMARK, false);
                    let height = crate::landmarks::height(landmark.kind());
                    let round = LANDMARK_ROUND[usize::from(height > 10.0)];
                    reaches(landmark.east(), landmark.north(), round, height);
                }
            }
        }
        // fences, gates and stiles bound a field, and no bird swims through a bridge's deck
        let mut fenced = vec![false; ACROSS * ACROSS];
        let mut bridged = vec![false; ACROSS * ACROSS];
        for column_step in -1..=1 {
            for row_step in -1..=1 {
                let near = Piece::new(piece.column() + column_step, piece.row() + row_step);
                for prop in pieces.props(near) {
                    let (marked, reach) = match prop.kind() {
                        PropKind::Post
                        | PropKind::RailBay
                        | PropKind::WireBay
                        | PropKind::Gate
                        | PropKind::Stile => (&mut fenced, OFF_FENCE),
                        PropKind::Bridge | PropKind::PlankBridge => {
                            (&mut bridged, prop.width() / 2.0 + OFF_FENCE)
                        }
                    };
                    mark_line(marked, corner, prop.from(), prop.to(), reach);
                }
            }
        }
        let heights = pieces.heights(piece);
        let mut wild = vec![0u16; ACROSS * ACROSS];
        let mut covered = vec![0.0f32; ACROSS * ACROSS];
        // what the wild animals keep near: fresh water, woods and other edges, the sea
        let mut fresh = vec![false; ACROSS * ACROSS];
        let mut wood = vec![false; ACROSS * ACROSS];
        let mut edge = vec![false; ACROSS * ACROSS];
        let mut sea = vec![false; ACROSS * ACROSS];
        for (index, ((fresh, wood), (edge, sea))) in fresh
            .iter_mut()
            .zip(&mut wood)
            .zip(edge.iter_mut().zip(&mut sea))
            .enumerate()
        {
            let (column, row) = (index % ACROSS, index / ACROSS);
            let kind = grounds.at(column, row);
            let water_here = water.and_then(|water| water.kind(column, row));
            *fresh = matches!(
                water_here,
                Some(
                    WaterKind::Lake
                        | WaterKind::Pond
                        | WaterKind::Stream
                        | WaterKind::Ditch
                        | WaterKind::Canal
                )
            );
            *sea = water_here == Some(WaterKind::Sea);
            *wood = matches!(kind, Some(TileKind::Wood | TileKind::Carr));
            *edge = *wood
                || fenced[index]
                || grounds.on_a_dike(column, row)
                || (kind == Some(TileKind::Sand)
                    && heights
                        .and_then(|heights| heights.at(column, row))
                        .is_some_and(|height| height >= DUNES_FROM));
        }
        let bank = within(&fresh, BANK);
        // where the tide does not come, a heron's: what stands in the tide's water would be in the air or under it as it goes
        let still: Vec<bool> = (fresh.iter().enumerate())
            .map(|(index, fresh)| {
                *fresh
                    && water.is_some_and(|water| water.tide(index % ACROSS, index / ACROSS) == 0.0)
            })
            .collect();
        let still_bank = within(&still, WADERS_BANK);
        let deepest =
            deepest_round(|column, row| water.map_or(0.0, |water| water.depth(column, row)));
        let near_the_sea = brackish::near_the_sea(pieces, piece);
        let by_wood = within(&wood, FROM_COVER);
        let by_edge = within(&edge, ALONG_EDGE);
        let by_sea = within(&sea, UP_THE_BEACH);
        for row in 0..ACROSS {
            for column in 0..ACROSS {
                let index = row * ACROSS + column;
                let kind = grounds.at(column, row);
                let water_here = water.and_then(|water| water.kind(column, row));
                let height = heights
                    .and_then(|heights| heights.at(column, row))
                    .unwrap_or(0.0);
                let flags = &mut wild[index];
                if trunks[index] {
                    *flags |= TRUNK;
                }
                if taken[index] || fenced[index] {
                    continue;
                }
                if (reed[index] || bank[index]) && !bridged[index] && !near_the_sea[index] {
                    *flags |= SHORE;
                }
                if reed[index] {
                    continue;
                }
                let mut low_bank = false;
                if water_here.is_none() && !grounds.in_a_pool(column, row) {
                    *flags |= run_over(kind, height);
                    let steep = [(column.wrapping_sub(1), row), (column, row.wrapping_sub(1))]
                        .into_iter()
                        .chain([(column + 1, row), (column, row + 1)])
                        .filter(|&(column, row)| column < ACROSS && row < ACROSS)
                        .filter_map(|(column, row)| heights?.at(column, row))
                        .any(|beside| (beside - height).abs() > STEEPEST);
                    low_bank = *flags & LAND != 0 && !steep;
                    if steep || deepest[index] > DRY_DEPTH {
                        *flags &= !(LAND | WOOD | ROUGH);
                    }
                }
                if let Some(water) = water.filter(|_| sea[index]) {
                    if grounds.groyne_stones(column, row) == 0.0 {
                        *flags |= SEA;
                        // the depth over what the tide takes away of it: how far it has to fall to dry it
                        let share = water.tide(column, row).max(0.4);
                        covered[index] = water.depth(column, row) / share;
                    }
                }
                if off_path[index] < OFF_PATH {
                    continue;
                }
                if let Some(water) = water.filter(|_| water_here.is_some()) {
                    let depth = water.depth(column, row);
                    if fresh[index] && depth <= SHALLOWS && !bridged[index] && !near_the_sea[index]
                    {
                        *flags |= WATERSIDE;
                    }
                    if still[index] && deepest[index] <= WADE_DEPTH && !bridged[index] {
                        *flags |= WADE;
                    }
                    let share = water.tide(column, row);
                    let falls =
                        (share * TIDE_RANGE_METRES as f32).min(water.fall_at_most(column, row));
                    if sea[index]
                        && share > 0.0
                        && depth <= BANK_DEPTH.min(falls - 0.1)
                        && grounds.groyne_stones(column, row) == 0.0
                    {
                        *flags |= HAUL;
                        covered[index] = depth / share;
                    }
                    continue;
                }
                if grounds.in_a_pool(column, row) {
                    continue;
                }
                let dike = grounds.on_a_dike(column, row);
                if still_bank[index] && deepest[index] <= WADE_DEPTH {
                    *flags |= WADE;
                }
                let short = matches!(kind, Some(TileKind::Pasture | TileKind::Damp))
                    || bank[index] && run_over(kind, height) & (WOOD | ROUGH) == 0;
                if short && low_bank && !dike && !near_the_sea[index] {
                    *flags |= WATERSIDE;
                }
                if !dike
                    && matches!(
                        kind,
                        Some(TileKind::Pasture | TileKind::Meadow | TileKind::Hay | TileKind::Damp)
                    )
                {
                    *flags |= MEADOW;
                }
                if !dike
                    && (matches!(kind, Some(TileKind::Pasture | TileKind::Crop))
                        || kind == Some(TileKind::Sand) && height >= DUNES_FROM)
                {
                    *flags |= OPEN;
                }
                let walked = matches!(
                    kind,
                    Some(
                        TileKind::Pasture
                            | TileKind::Meadow
                            | TileKind::Hay
                            | TileKind::Crop
                            | TileKind::Damp
                            | TileKind::Heath
                    )
                );
                if by_edge[index]
                    && (walked || kind == Some(TileKind::Sand) && height >= DUNES_FROM)
                {
                    *flags |= EDGE;
                }
                if by_wood[index] && walked && !dike {
                    *flags |= COVER;
                }
                if kind == Some(TileKind::Sand) && height < BEACH_HEIGHT && by_sea[index] {
                    *flags |= HAUL;
                }
            }
        }
        let mut habitat = Habitat::new(corner, |column, row| {
            let index = row * ACROSS + column;
            let water_here = water.and_then(|water| water.kind(column, row));
            let depth = water
                .filter(|_| fresh[index])
                .map_or(0.0, |water| water.depth(column, row));
            let graze = grounds.at(column, row) == Some(TileKind::Pasture)
                && water_here.is_none()
                && !grounds.on_a_dike(column, row)
                && !grounds.in_a_pool(column, row)
                && !reed[index]
                && !taken[index]
                && !fenced[index]
                && off_path[index] >= OFF_PATH;
            Sample {
                graze,
                swim: depth >= SWIM_DEPTH && !bridged[index] && !near_the_sea[index],
                depth,
                wild: wild[index],
                covered: covered[index],
            }
        });
        habitat.edges = from_marked(&edge);
        for row in 0..ACROSS - 1 {
            for column in 0..ACROSS - 1 {
                let index = row * ACROSS + column;
                let high = if reed[index] {
                    REEDS_HIGH
                } else if fenced[index] || bridged[index] {
                    FENCE_HIGH
                } else {
                    continue;
                };
                let top = &mut tops[row / TOPS * TOPS_ACROSS + column / TOPS];
                *top = (*top).max(high);
            }
        }
        habitat.tops = tops;
        habitat
            .flags
            .iter()
            .any(|&flags| flags & LIVED_ON != 0)
            .then_some(habitat)
    }

    pub fn corner(&self) -> (f64, f64) {
        self.corner
    }

    /// The sample nearest a point, if the point is on the piece.
    fn nearest(&self, east: f64, north: f64) -> Option<usize> {
        let column = (east - self.corner.0).round();
        let row = (self.corner.1 - north).round();
        let within = 0.0..ACROSS as f64;
        (within.contains(&column) && within.contains(&row))
            .then(|| row as usize * ACROSS + column as usize)
    }

    /// The piece's own samples (not the east and south sides) of `mask`, as `row * ACROSS + column`.
    pub fn cells_of(&self, mask: u16) -> Vec<u32> {
        (0..ACROSS * ACROSS)
            .filter(|index| {
                self.flags[*index] & mask != 0
                    && index % ACROSS < ACROSS - 1
                    && index / ACROSS < ACROSS - 1
            })
            .map(|index| index as u32)
            .collect()
    }

    /// How far the tide has to have fallen before the sample nearest a point is dry, in metres.
    pub fn covered(&self, east: f64, north: f64) -> f32 {
        self.nearest(east, north)
            .and_then(|index| self.covered.get(index))
            .map_or(0.0, |&covered| f32::from(covered) / 100.0)
    }

    /// How high over the ground what stands on the square a point is in reaches, in metres: nothing where it is open.
    pub fn top(&self, east: f64, north: f64) -> f64 {
        let square = |at: f64| ((at.max(0.0) as usize) / TOPS).min(TOPS_ACROSS - 1);
        let (column, row) = (square(east - self.corner.0), square(self.corner.1 - north));
        self.tops
            .get(row * TOPS_ACROSS + column)
            .map_or(0.0, |&top| f64::from(top))
    }

    /// How far a point is from an edge, in metres, mixed between the samples round it; far where nothing says.
    pub fn off_edge(&self, east: f64, north: f64) -> f32 {
        if self.edges.is_empty() {
            return f32::from(u8::MAX) / 10.0;
        }
        self.mixed(&self.edges, east, north, 10.0)
    }

    /// Whether the sample nearest the point is of `mask`.
    pub fn at(&self, east: f64, north: f64, mask: u16) -> bool {
        self.nearest(east, north)
            .is_some_and(|index| self.flags[index] & mask != 0)
    }

    /// The depth of the fresh water at a point, mixed between the samples round it, 0 on land.
    pub fn depth(&self, east: f64, north: f64) -> f32 {
        self.mixed(&self.depths, east, north, 100.0)
    }

    /// `values` at a point, mixed between the samples round it, each that many `parts` of a metre.
    fn mixed(&self, values: &[u8], east: f64, north: f64, parts: f32) -> f32 {
        let last = (ACROSS - 1) as f64;
        let column = (east - self.corner.0).clamp(0.0, last);
        let row = (self.corner.1 - north).clamp(0.0, last);
        let (left, top) = (column.floor() as usize, row.floor() as usize);
        let (right, bottom) = ((left + 1).min(ACROSS - 1), (top + 1).min(ACROSS - 1));
        let (across, down) = ((column - left as f64) as f32, (row - top as f64) as f32);
        let at = |column: usize, row: usize| f32::from(values[row * ACROSS + column]) / parts;
        let north_side = at(left, top) + (at(right, top) - at(left, top)) * across;
        let south_side = at(left, bottom) + (at(right, bottom) - at(left, bottom)) * across;
        north_side + (south_side - north_side) * down
    }

    /// Whether every sample within `radius` of the point is of `mask`, and the whole disk on the piece.
    pub fn clear(&self, east: f64, north: f64, radius: f32, mask: u16) -> bool {
        let column = (east - self.corner.0) as f32;
        let row = (self.corner.1 - north) as f32;
        let last = (ACROSS - 1) as f32;
        if column < radius || row < radius || column > last - radius || row > last - radius {
            return false;
        }
        let reach = radius + SAMPLE_REACH;
        for y in (row - reach).max(0.0).ceil() as usize..=((row + reach).min(last).floor() as usize)
        {
            for x in (column - reach).max(0.0).ceil() as usize
                ..=((column + reach).min(last).floor() as usize)
            {
                if (x as f32 - column).hypot(y as f32 - row) <= reach
                    && self.flags[y * ACROSS + x] & mask == 0
                {
                    return false;
                }
            }
        }
        true
    }

    /// Whether a disk of `radius` can go straight from one point to the other with every sample under it of
    /// `mask`.
    pub fn corridor(&self, from: (f64, f64), to: (f64, f64), radius: f32, mask: u16) -> bool {
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        let steps = (length / 0.5).ceil().max(1.0) as usize;
        (0..=steps).all(|step| {
            let share = step as f64 / steps as f64;
            self.clear(
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
                radius,
                mask,
            )
        })
    }
}

/// Whether an animal in flight runs over dry ground of a kind, and what cover it is.
fn run_over(kind: Option<TileKind>, height: f32) -> u16 {
    match kind {
        Some(TileKind::Wood | TileKind::Carr) => LAND | WOOD,
        Some(TileKind::Meadow | TileKind::Hay | TileKind::Heath) => LAND | ROUGH,
        Some(TileKind::Sand) if height >= DUNES_FROM => LAND | ROUGH,
        Some(
            TileKind::Pasture
            | TileKind::Damp
            | TileKind::Crop
            | TileKind::Bulbs
            | TileKind::Orchard
            | TileKind::Sand
            | TileKind::Dike
            | TileKind::Willows,
        ) => LAND,
        _ => 0,
    }
}

/// How far each sample is from one that is marked, in decimetres, at most 255: two sweeps that take the nearest
/// of the neighbours before, so within a few parts in a hundred of the straight distance.
fn from_marked(marked: &[bool]) -> Vec<u8> {
    const SIDE: u16 = 10;
    const SLANT: u16 = 14;
    let mut far: Vec<u16> = marked
        .iter()
        .map(|&marked| if marked { 0 } else { u16::from(u8::MAX) })
        .collect();
    for sign in [1isize, -1] {
        for step in 0..ACROSS * ACROSS {
            let index = if sign > 0 {
                step
            } else {
                ACROSS * ACROSS - 1 - step
            };
            let (column, row) = ((index % ACROSS) as isize, (index / ACROSS) as isize);
            for (across, down, cost) in [
                (-1, 0, SIDE),
                (0, -1, SIDE),
                (-1, -1, SLANT),
                (1, -1, SLANT),
            ] {
                let (column, row) = (column + across * sign, row + down * sign);
                if (0..ACROSS as isize).contains(&column) && (0..ACROSS as isize).contains(&row) {
                    let near = far[row as usize * ACROSS + column as usize] + cost;
                    far[index] = far[index].min(near);
                }
            }
        }
    }
    far.into_iter()
        .map(|far| far.min(u16::from(u8::MAX)) as u8)
        .collect()
}

/// The samples at most `steps` samples side by side from one that is marked.
fn within(marked: &[bool], steps: u8) -> Vec<bool> {
    let mut reached = marked.to_vec();
    let mut edge: Vec<usize> = (0..marked.len()).filter(|&index| marked[index]).collect();
    for _ in 0..steps {
        let mut next = Vec::new();
        for &at in &edge {
            let (column, row) = (at % ACROSS, at / ACROSS);
            let neighbours = [
                (column > 0).then(|| at - 1),
                (column + 1 < ACROSS).then(|| at + 1),
                (row > 0).then(|| at - ACROSS),
                (row + 1 < ACROSS).then(|| at + ACROSS),
            ];
            for near in neighbours.into_iter().flatten() {
                if !reached[near] {
                    reached[near] = true;
                    next.push(near);
                }
            }
        }
        edge = next;
    }
    reached
}

/// How deep the water is at the deepest over the ground nearest each sample, in metres, from how deep it is over each:
/// mixed between them it is so at the ground's middle, at a corner or halfway along a side of it.
fn deepest_round(over: impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let over: Vec<f32> = (0..ACROSS * ACROSS)
        .map(|index| over(index % ACROSS, index / ACROSS))
        .collect();
    let mut deepest = over.clone();
    let mut mean = |samples: &[usize]| {
        let depth = samples.iter().map(|&at| over[at]).sum::<f32>() / samples.len() as f32;
        for &at in samples {
            deepest[at] = deepest[at].max(depth);
        }
    };
    for row in 0..ACROSS {
        for column in 0..ACROSS {
            let at = row * ACROSS + column;
            let (east, south) = (column + 1 < ACROSS, row + 1 < ACROSS);
            if east {
                mean(&[at, at + 1]);
            }
            if south {
                mean(&[at, at + ACROSS]);
            }
            if east && south {
                mean(&[at, at + 1, at + ACROSS, at + ACROSS + 1]);
            }
        }
    }
    deepest
}

/// Marks the samples within `reach` of the straight way from `from` to `to`.
fn mark_line(
    marked: &mut [bool],
    corner: (f64, f64),
    from: (f64, f64),
    to: (f64, f64),
    reach: f64,
) {
    // in samples: east of the corner and south of it
    let at = |point: (f64, f64)| (point.0 - corner.0, corner.1 - point.1);
    let (from, to) = (at(from), at(to));
    let span = |one: f64, other: f64| {
        let low = (one.min(other) - reach).max(0.0).ceil() as usize;
        let high = (one.max(other) + reach).min((ACROSS - 1) as f64).floor();
        (high >= 0.0).then_some(low..=high as usize)
    };
    let (Some(columns), Some(rows)) = (span(from.0, to.0), span(from.1, to.1)) else {
        return;
    };
    let along = (to.0 - from.0, to.1 - from.1);
    let length = along.0 * along.0 + along.1 * along.1;
    for row in rows {
        for column in columns.clone() {
            let point = (column as f64 - from.0, row as f64 - from.1);
            let share = if length > 0.0 {
                ((point.0 * along.0 + point.1 * along.1) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if (point.0 - along.0 * share).hypot(point.1 - along.1 * share) <= reach {
                marked[row * ACROSS + column] = true;
            }
        }
    }
}

/// The hash of a place in the world, as parts are named by.
pub fn place_hash(east: i64, north: i64) -> u64 {
    mix(mix(east as u64 ^ 0x5851_f42d_4c95_7f2d) ^ north as u64)
}

/// The finaliser of splitmix64.
pub fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// The samples of `mask` that hang together side by side.
fn connected(corner: (f64, f64), flags: &[u16], mask: u16) -> Parts {
    let mut labels = vec![0u16; ACROSS * ACROSS];
    let mut parts: Vec<Part> = Vec::new();
    let mut stack = Vec::new();
    for start in 0..ACROSS * ACROSS {
        if flags[start] & mask == 0 || labels[start] != 0 {
            continue;
        }
        let Ok(label) = u16::try_from(parts.len() + 1) else {
            break;
        };
        let mut part = Part {
            samples: 0,
            key: u64::MAX,
            cells: Vec::new(),
            beside: Vec::new(),
        };
        labels[start] = label;
        stack.push(start);
        while let Some(at) = stack.pop() {
            let (column, row) = (at % ACROSS, at / ACROSS);
            part.cells.push(at as u32);
            if column + 1 < ACROSS && row + 1 < ACROSS {
                part.samples += 1;
            }
            part.key = part.key.min(place_hash(
                (corner.0 + column as f64).round() as i64,
                (corner.1 - row as f64).round() as i64,
            ));
            let neighbours = [
                (column > 0).then(|| at - 1),
                (column + 1 < ACROSS).then(|| at + 1),
                (row > 0).then(|| at - ACROSS),
                (row + 1 < ACROSS).then(|| at + ACROSS),
            ];
            for next in neighbours.into_iter().flatten() {
                if flags[next] & mask != 0 && labels[next] == 0 {
                    labels[next] = label;
                    stack.push(next);
                }
            }
        }
        part.cells.sort_unstable();
        parts.push(part);
    }
    Parts { labels, parts }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pasture west of x = 40, water from 40 to 50, pasture past it, a path across row 100.
    fn scene() -> Habitat {
        Habitat::new((0.0, 0.0), |column, row| Sample {
            graze: !(40..=50).contains(&column) && !(99..=101).contains(&row),
            swim: (40..=50).contains(&column),
            depth: if (40..=50).contains(&column) {
                1.0
            } else {
                0.0
            },
            ..Sample::default()
        })
    }

    #[test]
    fn a_disk_is_clear_only_where_every_sample_under_it_is() {
        let habitat = scene();
        assert!(habitat.clear(20.0, -20.0, 2.0, GRAZE));
        assert!(!habitat.clear(38.0, -20.0, 2.0, GRAZE), "over the water");
        assert!(!habitat.clear(20.0, -98.0, 2.0, GRAZE), "over the path");
        assert!(!habitat.clear(1.0, -20.0, 2.0, GRAZE), "over the side");
        assert!(habitat.clear(45.0, -20.0, 2.0, SWIM));
        assert!(!habitat.clear(41.0, -20.0, 2.0, SWIM));
        assert!(!habitat.corridor((20.0, -20.0), (80.0, -20.0), 0.5, GRAZE));
        assert!(habitat.corridor((20.0, -20.0), (80.0, -20.0), 0.5, GRAZE | SWIM));
    }

    #[test]
    fn what_water_or_a_path_parts_is_two_fields_and_each_says_what_water_is_beside_it() {
        let habitat = scene();
        // the water parts west from east, the path the top from the bottom
        assert_eq!(habitat.fields.parts.len(), 4);
        assert_eq!(habitat.waters.parts.len(), 1);
        assert_eq!(habitat.fields.parts[0].beside, vec![1]);
        let area: u32 = habitat.fields.parts.iter().map(|part| part.samples).sum();
        assert_eq!(area, (128 - 11) * (128 - 3));
    }

    #[test]
    fn a_fence_at_any_slant_parts_a_pasture_in_two() {
        // from one side of the piece to the other, level, upright and across at several slants
        let fences = [
            ((0.0, -64.0), (128.0, -64.0)),
            ((64.0, 0.0), (64.0, -128.0)),
            ((0.0, 0.0), (128.0, -128.0)),
            ((0.0, -10.3), (128.0, -71.9)),
            ((31.7, 0.0), (44.2, -128.0)),
        ];
        for (from, to) in fences {
            let mut fenced = vec![false; ACROSS * ACROSS];
            mark_line(&mut fenced, (0.0, 0.0), from, to, OFF_FENCE);
            let habitat = Habitat::new((0.0, 0.0), |column, row| Sample {
                graze: !fenced[row * ACROSS + column],
                ..Sample::default()
            });
            // a part of a few samples cut off in a corner is no field
            let fields = habitat.fields.parts.iter().filter(|part| part.samples > 50);
            assert_eq!(fields.count(), 2, "{from:?} to {to:?}");
        }
    }
}
