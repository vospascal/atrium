//! What the shader of living water knows of a chunk's water at each metre: how deep it
//! is, which way it flows and how much of it is the sea. It is the generator's `Water` (a
//! sample every metre, on the grid of the heights) made ready for the GPU: the gaps in it
//! filled, the sea and the lakes that run into it blended over a stretch, and every number put
//! in the half-size floats a filtered texture holds.
//!
//! It is made without a GPU and tested without one; uploading it is the renderer's.

use atrium_tiles::{Heights, Piece, Pieces, SeaCurrent, Water, WaterKind, TIDE_RANGE_METRES};

use crate::geometry::MetreRect;

/// How far from a sample that has a water, in metres, a sample that has none takes its flow and
/// its sea from it. A ditch is a metre wide and a sample is a metre, so a ditch can slip
/// between the samples that are on it, and the drawing's water shows where they are not. Three
/// metres is more than a ditch and a stream can fall between and less than a bank is wide.
pub const FILL_METRES: usize = 3;

/// How far past its last wet sample the water of a chunk may be, in metres, for the
/// chunk to be drawn as moving: the bounds of the wet samples grown by this much.
const WET_MARGIN_METRES: f64 = 2.0;

/// Over how many metres a river turns into the sea. The generator's kind changes at a line, a
/// sample to the next; a river that reaches the sea is one body of water that changes
/// gradually (`docs/sketches/river-mouth-tiles.png`: no line where one becomes the other).
/// Each wet sample of the sea or of a lake is given the share of the sea among the sea and lake
/// samples within this many metres of it, weighted by nearness, so the sea goes into the river
/// over about twice this: from `MOUTH_BLEND_METRES` into the river to as far into the sea.
/// A third of the river's width at the mouth here (about 100 m): a stretch the eye reads as a
/// mouth and not as a line. My choice.
pub const MOUTH_BLEND_METRES: usize = 32;

/// How many metres of the neighbouring chunks' water a field holds round its own chunk. The
/// shader measures the bed over a few metres round a point (its slope, its smoothed depth): with
/// only the chunk's own samples it had to cut those short at the chunk's sides, and every side
/// showed as a line in the slope and in the surf made from it. With the margin a measurement
/// reads the same metres from both chunks, so there is nothing at a side to see. It is the
/// farthest the shader reaches for the bed (`DATA_MARGIN` in `water.wgsl`).
pub const MARGIN_METRES: usize = 16;

/// How far past the rim of the map the water that reaches it is carried on, in metres: one more
/// than the margin, since a place the shader reads lies between two samples.
const CARRIED_METRES: usize = MARGIN_METRES + 1;

/// How much of a metre of a sample the field holds, in the four channels of a texel: depth in
/// metres, flow east and flow north in metres a second, and `wetness`.
pub const CHANNELS: usize = 4;

/// The fourth channel of a texel: 0 where there is no water, and where there is, 1 and how much of
/// it is the sea, from 0 to 1 (a lake is 1, the sea 2, the mouth between). A bank blends 0 into
/// 1 or more over a metre, which is how the shader finds where the water stops: where this
/// crosses a half.
pub fn wetness(sea_share: f32) -> f32 {
    1.0 + sea_share.clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    depth: f32,
    flow: [f32; 2],
    /// Whether there is water here, and how much of it the sea.
    wet: bool,
    sea_share: f32,
    /// How much of the tide's fall reaches it.
    tide: f32,
    /// How far below high water its water falls at most, in metres.
    fall_at_most: f32,
    /// How shallow the bed was that its water went over, in two windows of time back up the current.
    upstream: [f32; 2],
    /// What the sea's current is made of here (`sea_current.rs`): nothing in every other water.
    current: SeaCurrent,
    /// Whether the sample is past the rim of the map, where there is neither land nor water.
    off_the_map: bool,
}

const DRY_SAMPLE: Sample = Sample {
    depth: 0.0,
    flow: [0.0; 2],
    wet: false,
    sea_share: 0.0,
    tide: 0.0,
    fall_at_most: TIDE_RANGE_METRES as f32,
    upstream: [NOTHING_UPSTREAM; 2],
    current: NO_CURRENT,
    off_the_map: false,
};

/// The parts of no current at all.
const NO_CURRENT: SeaCurrent = SeaCurrent {
    square: [[0.0; 2]; 3],
    angled: [[[0.0; 2]; 2]; atrium_tiles::ANGLED_TIDES],
};

/// What a sample says of the bed upstream where its water did not come over a beach: a depth no wave
/// breaks in, so the drawing finds no foam carried there.
pub const NOTHING_UPSTREAM: f32 = 99.0;

/// What a sample of the generator's water is, for the blending of the sea and the rivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Body {
    Dry,
    Sea,
    /// A lake, which is a river where it flows: the water the sea runs into.
    Lake,
    /// Anything else with water: a pond, a canal, a ditch, a stream, a creek, and the still water over a
    /// slufter's floor, which is the sea's but has none of its waves. They are not blended.
    Small,
}

impl Body {
    fn of(kind: Option<WaterKind>) -> Body {
        match kind {
            None => Body::Dry,
            Some(WaterKind::Sea) => Body::Sea,
            Some(WaterKind::Lake) => Body::Lake,
            Some(_) => Body::Small,
        }
    }
}

/// The water of a chunk, a texel for each sample of its heights and of `MARGIN_METRES` round them.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterField {
    /// Row by row from the north side, `WaterField::ACROSS` a row, `CHANNELS` half floats each.
    texels: Vec<[u16; CHANNELS]>,
    /// How much of the tide's fall reaches each texel, how far its water falls at most, and how shallow
    /// the bed was upstream in the two windows of `atrium_tiles::UPSTREAM_AGES`: four half floats each, in
    /// the same order, a texture of its own, the four channels of `texels` being full.
    tides: Vec<[u16; 4]>,
    /// What the sea's current is made of beyond the square current at the middle tide, which is the flow of
    /// `texels` (`sea_current.rs`): its square current at the first and at the last tide of
    /// `CurrentTides::square` less that one, east and north each, and then for each tide of
    /// `CurrentTides::angled` its angled parts, east and north of the first and then of the second:
    /// `CURRENT_TEXTURES` textures of four half floats. `None` where no texel has any, most chunks, which are drawn with a texel of nothing.
    currents: Option<CurrentTexels>,
    /// How near a steep shore each texel is (`steep_shore::near_map`; the shader looks for a steep shore only where one
    /// is near) and how fresh its water is (`fresh_shares`), a byte each, a texture of their own. `None` where no
    /// texel has either, which is drawn with a texel of nothing (far, and salt).
    shore: Option<Vec<[u8; 2]>>,
    wet: Option<MetreRect>,
    spray: Vec<crate::steep_shore::SpraySite>,
}

/// How many textures of what the sea's current is made of beyond the flow a chunk's water has: one of the
/// other tides, and one of angled waves for each tide they are solved at.
pub const CURRENT_TEXTURES: usize = 1 + atrium_tiles::ANGLED_TIDES;

/// The texels of the textures of what the sea's current is made of beyond the flow (`WaterField::currents`).
type CurrentTexels = [Vec<[u16; 4]>; CURRENT_TEXTURES];

/// What a water is at one metre of the ground: which kind, how deep and how fast it runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridWater {
    pub kind: WaterKind,
    pub depth: f32,
    /// Metres a second, east and north.
    pub flow: [f32; 2],
    /// How much of the tide's fall reaches it, from 0 to 1 (`atrium_tiles::Water::tide`).
    pub tide: f32,
    /// How far below high water it falls at most, in metres, however low the tide: less than the
    /// tide's range in a groove that keeps a stream's water (`atrium_tiles::Water::fall_at_most`).
    pub fall_at_most: f32,
    /// How shallow the bed was, in metres below high water, that the water went over in each window
    /// of `atrium_tiles::UPSTREAM_AGES` back up the current (`atrium_tiles::Water::upstream`);
    /// `NOTHING_UPSTREAM` where it did not come over a beach.
    pub upstream: [f32; 2],
    /// What the sea's current is made of here, for the tide and the sea of the moment
    /// (`atrium_tiles::Water::sea_current`, `sea_current.rs`); its square current at the middle tide is `flow`.
    pub current: SeaCurrent,
}

/// Where the water of a field comes from: a sample for each whole metre of the world, indexed by
/// metres east of the origin (`column`) and south of it (`row`), the grid the generator's pieces
/// are on. This is the one seam between a source of water and the shader: the generator's pieces
/// (`GeneratorWater`) and a scene written down by hand for the shader bench (`bench/faked.rs`) both
/// come through it, so the field the shader reads is made by the same code (the fill, the blend of
/// the sea into the rivers, the half floats) whichever it came from.
pub trait WaterGrid {
    /// Whether `piece` has any water: a piece that has none has no field.
    fn has_water(&self, piece: Piece) -> bool;
    /// The water at a metre, or `None` where there is none.
    fn at(&self, column: i32, row: i32) -> Option<GridWater>;
    /// Whether a metre is of the map at all, land or water: past the map's rim there is neither,
    /// and a water that reaches the rim runs on past it.
    fn is_map(&self, column: i32, row: i32) -> bool;
}

/// The water of the generator's pieces.
struct GeneratorWater<'a> {
    pieces: &'a Pieces,
    /// The piece looked at last: samples come in runs from one piece.
    last: std::cell::Cell<Option<(Piece, Owned<'a>)>>,
}

/// What a piece has of the generator's: its water and its heights.
type Owned<'a> = (Option<&'a Water>, Option<&'a Heights>);

impl<'a> GeneratorWater<'a> {
    /// The piece a metre is in, its water and its heights, and the metre's place in it.
    fn owner(
        &self,
        column: i32,
        row: i32,
    ) -> (Option<&'a Water>, Option<&'a Heights>, usize, usize) {
        let side = Piece::SIDE as i32;
        let owner = Piece::new(column.div_euclid(side), row.div_euclid(side));
        let (water, heights) = match self.last.get() {
            Some((cached, owned)) if cached == owner => owned,
            _ => {
                let found = (self.pieces.water(owner), self.pieces.heights(owner));
                self.last.set(Some((owner, found)));
                found
            }
        };
        (
            water,
            heights,
            column.rem_euclid(side) as usize,
            row.rem_euclid(side) as usize,
        )
    }
}

impl WaterGrid for GeneratorWater<'_> {
    fn has_water(&self, piece: Piece) -> bool {
        self.pieces.water(piece).is_some()
    }

    fn at(&self, column: i32, row: i32) -> Option<GridWater> {
        let (water, _, own_column, own_row) = self.owner(column, row);
        let water = water?;
        let kind = water.kind(own_column, own_row)?;
        let (east, north) = water.flow(own_column, own_row);
        Some(GridWater {
            kind,
            depth: water.depth(own_column, own_row),
            flow: [east, north],
            tide: water.tide(own_column, own_row),
            fall_at_most: water.fall_at_most(own_column, own_row),
            upstream: water
                .upstream(own_column, own_row)
                .map(|depth| depth.unwrap_or(NOTHING_UPSTREAM)),
            current: water.sea_current(own_column, own_row),
        })
    }

    fn is_map(&self, column: i32, row: i32) -> bool {
        let (water, heights, own_column, own_row) = self.owner(column, row);
        match water {
            // a sample just outside the map has a height (the mean of those it touches) and is
            // outside all the same: the water says which
            Some(water) => !water.is_outside(own_column, own_row),
            None => heights.is_some_and(|heights| heights.at(own_column, own_row).is_some()),
        }
    }
}

impl WaterField {
    /// How many texels a side of the field is: the chunk's samples and the margin on both sides.
    pub const ACROSS: usize = Heights::ACROSS + 2 * MARGIN_METRES;

    /// The field of the water over `piece`, or `None` if it has none, from the generator's pieces.
    pub fn of(pieces: &Pieces, piece: Piece) -> Option<WaterField> {
        WaterField::from_grid(
            &GeneratorWater {
                pieces,
                last: std::cell::Cell::new(None),
            },
            piece,
        )
    }

    /// The field of the water over `piece` from any source of water, or `None` if it has none. The
    /// neighbouring metres' water is read as far as the field's margin and, past it, as far as the
    /// blending of the sea reaches, so that two chunks agree on every metre both hold.
    pub fn from_grid(grid: &dyn WaterGrid, piece: Piece) -> Option<WaterField> {
        if !grid.has_water(piece) {
            return None;
        }
        let across = Heights::ACROSS;
        // how far past the chunk the water is read, so that every sample the field holds is made
        // from all it is made from: the margin, then as far as a sample of the margin is carried
        // from past the rim (and one more for the slope there), a bank's fill, and the sea's blend
        let reach = MARGIN_METRES + CARRIED_METRES + 1 + FILL_METRES + MOUTH_BLEND_METRES;
        let side = across + 2 * reach;
        let side_metres = Piece::SIDE as i32;
        // the water of the samples of the piece and of the margin round it
        let mut waters = Vec::with_capacity(side * side);
        let mut off_the_map = Vec::with_capacity(side * side);
        for row in 0..side {
            for column in 0..side {
                let (column, row) = (
                    piece.column() * side_metres + column as i32 - reach as i32,
                    piece.row() * side_metres + row as i32 - reach as i32,
                );
                let water = grid.at(column, row);
                off_the_map.push(water.is_none() && !grid.is_map(column, row));
                waters.push(water);
            }
        }
        let bodies: Vec<Body> = waters
            .iter()
            .map(|water| Body::of(water.map(|water| water.kind)))
            .collect();
        let shares = sea_shares(&bodies, side, MOUTH_BLEND_METRES);
        // the samples of the piece and of the margin round it, and the gaps filled on all of
        // them, so that a gap on a side is filled from both sides' samples and two chunks that
        // share it fill it the same
        let padded: Vec<Sample> = waters
            .iter()
            .zip(&shares)
            .zip(&off_the_map)
            .map(|((water, share), off_the_map)| match water {
                Some(water) => Sample {
                    depth: water.depth,
                    flow: water.flow,
                    wet: true,
                    sea_share: *share,
                    tide: water.tide,
                    fall_at_most: water.fall_at_most,
                    upstream: water.upstream,
                    current: water.current,
                    off_the_map: false,
                },
                None => Sample {
                    off_the_map: *off_the_map,
                    ..DRY_SAMPLE
                },
            })
            .collect();
        let mut samples = Vec::with_capacity(across * across);
        for row in 0..across {
            for column in 0..across {
                samples.push(padded[(row + reach) * side + column + reach]);
            }
        }
        let wet = wet_bounds(piece, &samples, across);
        let mut filled_padded = filled(&padded, side, FILL_METRES);
        carried_past_the_rim(&mut filled_padded, side, CARRIED_METRES);
        let mut texels = Vec::with_capacity(Self::ACROSS * Self::ACROSS);
        let mut tides = Vec::with_capacity(Self::ACROSS * Self::ACROSS);
        let mut currents: CurrentTexels =
            [(); CURRENT_TEXTURES].map(|_| Vec::with_capacity(Self::ACROSS * Self::ACROSS));
        let first = reach - MARGIN_METRES;
        for row in 0..Self::ACROSS {
            for column in 0..Self::ACROSS {
                let sample = filled_padded[(row + first) * side + column + first];
                let SeaCurrent { square, angled } = sample.current;
                currents[0].push([
                    half_bits(square[0][0] - square[1][0]),
                    half_bits(square[0][1] - square[1][1]),
                    half_bits(square[2][0] - square[1][0]),
                    half_bits(square[2][1] - square[1][1]),
                ]);
                for (tide, ways) in angled.iter().enumerate() {
                    currents[1 + tide].push([
                        half_bits(ways[0][0]),
                        half_bits(ways[0][1]),
                        half_bits(ways[1][0]),
                        half_bits(ways[1][1]),
                    ]);
                }
                tides.push([
                    half_bits(sample.tide),
                    half_bits(sample.fall_at_most),
                    half_bits(sample.upstream[0]),
                    half_bits(sample.upstream[1]),
                ]);
                texels.push([
                    half_bits(sample.depth),
                    half_bits(sample.flow[0]),
                    half_bits(sample.flow[1]),
                    half_bits(if sample.wet {
                        wetness(sample.sea_share)
                    } else {
                        0.0
                    }),
                ]);
            }
        }
        let field_samples =
            |row: usize, column: usize| filled_padded[(row + first) * side + column + first];
        let mut depths = Vec::with_capacity(Self::ACROSS * Self::ACROSS);
        let mut sea = Vec::with_capacity(Self::ACROSS * Self::ACROSS);
        let mut outside = Vec::with_capacity(Self::ACROSS * Self::ACROSS);
        for index in 0..Self::ACROSS * Self::ACROSS {
            let sample = field_samples(index / Self::ACROSS, index % Self::ACROSS);
            depths.push(f32_of_half(half_bits(sample.depth)));
            sea.push(sample.wet && sample.sea_share > 0.0);
            outside.push(sample.off_the_map);
        }
        let shore = crate::steep_shore::near_map(&depths, &sea, &outside, Self::ACROSS);
        let spray = shore.as_deref().map_or(Vec::new(), |near| {
            let (east, north) = piece.corner();
            let margin = MARGIN_METRES as f64;
            crate::steep_shore::spray_sites(
                near,
                &depths,
                &sea,
                &outside,
                Self::ACROSS,
                MARGIN_METRES..MARGIN_METRES + Heights::ACROSS - 1,
                (east - margin, north + margin),
            )
        });
        let all_fresh = fresh_shares(&waters, side);
        let shore: Vec<[u8; 2]> = (0..Self::ACROSS * Self::ACROSS)
            .map(|index| {
                let (row, column) = (index / Self::ACROSS + first, index % Self::ACROSS + first);
                [
                    shore.as_ref().map_or(0, |near| near[index]),
                    (all_fresh[row * side + column] * 255.0).round() as u8,
                ]
            })
            .collect();
        let shore = shore.iter().any(|texel| *texel != [0, 0]).then_some(shore);
        let any = |texels: &[[u16; 4]]| texels.iter().flatten().any(|bits| bits & 0x7fff != 0);
        let currents = currents
            .iter()
            .any(|texels| any(texels))
            .then_some(currents);
        Some(WaterField {
            texels,
            tides,
            currents,
            shore,
            spray,
            wet,
        })
    }

    /// Where along its steep shores a storm throws spray up.
    pub fn spray_sites(&self) -> &[crate::steep_shore::SpraySite] {
        &self.spray
    }

    /// The texels as bytes for a texture of `WaterField::ACROSS` squared.
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.texels)
    }

    /// The tide's share of each texel, how far its water falls at most and how shallow the bed was
    /// upstream, as bytes for a texture of four channels of the same size.
    pub fn tide_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.tides)
    }

    /// What the sea's current is made of beyond its flow, as bytes for `CURRENT_TEXTURES` textures of four
    /// channels of the same size (`WaterField::currents`), or `None` where no texel has any.
    pub fn current_bytes(&self) -> Option<[&[u8]; CURRENT_TEXTURES]> {
        self.currents.as_ref().map(|currents| {
            currents
                .each_ref()
                .map(|texels| bytemuck::cast_slice(texels))
        })
    }

    /// How near a steep shore each texel is and how fresh its water, a byte each, for a texture of two channels of
    /// the same size, or `None` where no texel has either.
    pub fn shore_bytes(&self) -> Option<&[u8]> {
        self.shore
            .as_ref()
            .map(|texels| bytemuck::cast_slice(texels))
    }

    /// The ground that has water in it that moves, or `None` if no sample has: the water
    /// there is is a pool of the drawing's that the generator gives no depth or kind.
    pub fn wet_bounds(&self) -> Option<MetreRect> {
        self.wet
    }

    /// The texel at `column` and `row` of the chunk's own samples as numbers: depth, flow east,
    /// flow north and wetness.
    pub fn at(&self, column: usize, row: usize) -> [f32; CHANNELS] {
        self.texels[(row + MARGIN_METRES) * Self::ACROSS + column + MARGIN_METRES].map(f32_of_half)
    }

    /// How deep the water over the chunk's sample at `column` and `row` is when the sea stands
    /// `tide_fall` metres below high water, as the water's shader takes the tide from it (its share of
    /// the fall, and no more than its water falls at most), or `None` where the sample is dry then.
    pub fn depth_at_tide(&self, column: usize, row: usize, tide_fall: f32) -> Option<f32> {
        let index = (row + MARGIN_METRES) * Self::ACROSS + column + MARGIN_METRES;
        let [depth, _, _, wetness] = self.texels[index].map(f32_of_half);
        let [share, fall_at_most, _, _] = self.tides[index].map(f32_of_half);
        let depth = depth - (tide_fall * share).min(fall_at_most);
        (wetness > 0.5 && depth > 0.0).then_some(depth)
    }

    /// The same for any texel the field holds: `column` and `row` from the chunk's north west
    /// corner, from `-MARGIN_METRES` on.
    #[cfg(test)]
    fn held(&self, column: isize, row: isize) -> [f32; CHANNELS] {
        let margin = MARGIN_METRES as isize;
        self.texels[((row + margin) * Self::ACROSS as isize + column + margin) as usize]
            .map(f32_of_half)
    }
}

/// How far round a sample its water's freshness is the mean of, in samples (metres): the colour of fresh water goes over
/// into salt or tidal water across twice this. Shorter, the mouth of a canal in an estuary's lake showed as a line. No
/// longer than what `from_grid` reads past the margin, or two chunks would not agree at their side.
const FRESH_REACH: usize = 8;
const _: () = assert!(FRESH_REACH <= CARRIED_METRES + 1 + FILL_METRES + MOUTH_BLEND_METRES);

/// How fresh one water is, 0 to 1: a creek's and a slufter's are the sea's, and a lake, a stream or a canal is as fresh as
/// the tide does not reach it.
fn freshness(water: &GridWater) -> f32 {
    match water.kind {
        WaterKind::Sea | WaterKind::Creek | WaterKind::Slufter => 0.0,
        WaterKind::Lake
        | WaterKind::Pond
        | WaterKind::Stream
        | WaterKind::Ditch
        | WaterKind::Canal => (1.0 - water.tide).clamp(0.0, 1.0),
    }
}

/// The mean freshness of the water within `FRESH_REACH` samples of each sample each way, dry ground not counted; 0 where
/// there is no water. Summed along the rows and then the columns, so the reach costs nothing.
fn fresh_shares(waters: &[Option<GridWater>], side: usize) -> Vec<f32> {
    let windowed = |from: &[[f32; 2]], step: usize, line: usize| -> Vec<[f32; 2]> {
        let mut to = vec![[0.0f32; 2]; from.len()];
        for start in (0..side).map(|index| index * line) {
            let at = |index: usize| from[start + index * step];
            let mut sum = [0.0f32; 2];
            for index in 0..FRESH_REACH.min(side) {
                sum = [sum[0] + at(index)[0], sum[1] + at(index)[1]];
            }
            for index in 0..side {
                if index + FRESH_REACH < side {
                    let new = at(index + FRESH_REACH);
                    sum = [sum[0] + new[0], sum[1] + new[1]];
                }
                if index > FRESH_REACH {
                    let old = at(index - FRESH_REACH - 1);
                    sum = [sum[0] - old[0], sum[1] - old[1]];
                }
                to[start + index * step] = sum;
            }
        }
        to
    };
    let own: Vec<[f32; 2]> = waters
        .iter()
        .map(|water| {
            water
                .as_ref()
                .map_or([0.0; 2], |water| [freshness(water), 1.0])
        })
        .collect();
    windowed(&windowed(&own, 1, side), side, 1)
        .into_iter()
        .map(|[fresh, wet]| {
            if wet > 0.5 {
                (fresh / wet).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .collect()
}

/// For each sample of a square of `side` by `side` bodies, the share of the sea among the sea
/// and the lakes within `reach` samples of it, from 0 to 1, weighted by how near each is (a
/// tent: 1 at the sample, 0 a sample past `reach`) in each of the two directions; 0 for a sample
/// that is neither a sea nor a lake (its share is not asked for). Done in the two directions one after the other,
/// which is the same sum as the square's and is cheap, and over the sea and the lakes only, so
/// that the bank does not dilute it: a river that meets the sea half way across its mouth is half
/// sea there, and the beach beside it is not a river.
fn sea_shares(bodies: &[Body], side: usize, reach: usize) -> Vec<f32> {
    let weight = |distance: usize| 1.0 - distance as f32 / (reach as f32 + 1.0);
    // along each row: the weight of the sea samples and of all the open ones
    let mut sea_along = vec![0.0f32; side * side];
    let mut open_along = vec![0.0f32; side * side];
    for row in 0..side {
        for column in 0..side {
            let (mut sea, mut open) = (0.0, 0.0);
            let first = column.saturating_sub(reach);
            let last = (column + reach).min(side - 1);
            for other in first..=last {
                let distance = other.abs_diff(column);
                match bodies[row * side + other] {
                    Body::Sea => {
                        sea += weight(distance);
                        open += weight(distance);
                    }
                    Body::Lake => open += weight(distance),
                    Body::Dry | Body::Small => {}
                }
            }
            sea_along[row * side + column] = sea;
            open_along[row * side + column] = open;
        }
    }
    let mut shares = vec![0.0f32; side * side];
    for row in 0..side {
        for column in 0..side {
            if !matches!(bodies[row * side + column], Body::Sea | Body::Lake) {
                continue;
            }
            let (mut sea, mut open) = (0.0, 0.0);
            let first = row.saturating_sub(reach);
            let last = (row + reach).min(side - 1);
            for other in first..=last {
                let distance = other.abs_diff(row);
                sea += weight(distance) * sea_along[other * side + column];
                open += weight(distance) * open_along[other * side + column];
            }
            // the sample is itself sea or lake, so there is some weight
            shares[row * side + column] = if open > 0.0 {
                (sea / open).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
    }
    shares
}

/// The ground that the samples with water cover, grown by `WET_MARGIN_METRES`.
fn wet_bounds(piece: Piece, samples: &[Sample], across: usize) -> Option<MetreRect> {
    let (corner_east, corner_north) = piece.corner();
    let mut bounds: Option<(usize, usize, usize, usize)> = None;
    for (index, sample) in samples.iter().enumerate() {
        if !sample.wet {
            continue;
        }
        let (column, row) = (index % across, index / across);
        bounds = Some(match bounds {
            None => (column, row, column, row),
            Some((first_column, first_row, last_column, last_row)) => (
                first_column.min(column),
                first_row.min(row),
                last_column.max(column),
                last_row.max(row),
            ),
        });
    }
    bounds.map(
        |(first_column, first_row, last_column, last_row)| MetreRect {
            west: corner_east + first_column as f64 - WET_MARGIN_METRES,
            east: corner_east + last_column as f64 + WET_MARGIN_METRES,
            north: corner_north - first_row as f64 + WET_MARGIN_METRES,
            south: corner_north - last_row as f64 - WET_MARGIN_METRES,
        },
    )
}

/// The samples with a dry sample of the map within `radius` of a wet one taking its flow and its
/// share of the sea, the nearest one's. The depth is not taken: a bank has none, and the shore is
/// where the depth goes to nothing. A sample past the rim of the map is no bank and is left alone
/// (`carried_past_the_rim` is for those).
fn filled(samples: &[Sample], across: usize, radius: usize) -> Vec<Sample> {
    let radius = radius as isize;
    let mut result = samples.to_vec();
    for (index, sample) in samples.iter().enumerate() {
        if sample.wet || sample.off_the_map {
            continue;
        }
        let (column, row) = ((index % across) as isize, (index / across) as isize);
        let mut nearest: Option<(isize, usize)> = None;
        for other_row in (row - radius).max(0)..=(row + radius).min(across as isize - 1) {
            for other_column in
                (column - radius).max(0)..=(column + radius).min(across as isize - 1)
            {
                let other = other_row as usize * across + other_column as usize;
                if !samples[other].wet {
                    continue;
                }
                let squared = (other_column - column).pow(2) + (other_row - row).pow(2);
                if squared > radius * radius {
                    continue;
                }
                if nearest.is_none_or(|(best, _)| squared < best) {
                    nearest = Some((squared, other));
                }
            }
        }
        if let Some((_, other)) = nearest {
            result[index] = Sample {
                depth: 0.0,
                flow: samples[other].flow,
                wet: true,
                sea_share: samples[other].sea_share,
                tide: samples[other].tide,
                fall_at_most: samples[other].fall_at_most,
                upstream: samples[other].upstream,
                current: samples[other].current,
                off_the_map: false,
            };
        }
    }
    result
}

/// The samples with the water that reaches the rim of the map carried on past it, `reach` samples
/// far. The water runs on past the map, and the shader measures the bed over the metres round a
/// point (`MARGIN_METRES`): with nothing past the rim, the map's own edge would be a shore to it,
/// with surf along it. A sample past the rim takes the flow and the share of the sea of the
/// nearest sample of water of the map, and its depth carried on at the slope the bed has there, so
/// that a bed that slopes towards the rim goes on sloping and what the shader measures beside the
/// rim is what it measures a little further in. The nearest sample is found a ring at a time, from
/// the samples already carried, which is near enough for a few metres.
fn carried_past_the_rim(samples: &mut [Sample], across: usize, reach: usize) {
    let of_the_map = |sample: &Sample| sample.wet && !sample.off_the_map;
    // how the depth changes per sample to the east and to the south at a sample of the map's water,
    // from the map's water beside it: across it where both sides have some, else from one side
    let slope = |samples: &[Sample], index: usize| -> [f32; 2] {
        let (column, row) = (index % across, index / across);
        let along = |before: Option<usize>, after: Option<usize>| -> f32 {
            let depth = |at: Option<usize>| {
                at.map(|at| samples[at])
                    .filter(of_the_map)
                    .map(|sample| sample.depth)
            };
            match (depth(before), depth(after)) {
                (Some(before), Some(after)) => (after - before) / 2.0,
                (Some(before), None) => samples[index].depth - before,
                (None, Some(after)) => after - samples[index].depth,
                (None, None) => 0.0,
            }
        };
        [
            along(
                (column > 0).then(|| index - 1),
                (column + 1 < across).then(|| index + 1),
            ),
            along(
                (row > 0).then(|| index - across),
                (row + 1 < across).then(|| index + across),
            ),
        ]
    };
    // for a sample carried past the rim, the sample of the map it was carried from
    let mut source: Vec<Option<usize>> = vec![None; samples.len()];
    for _ in 0..reach {
        let mut carried = Vec::new();
        for (index, sample) in samples.iter().enumerate() {
            if sample.wet || !sample.off_the_map {
                continue;
            }
            let (column, row) = (index % across, index / across);
            let mut nearest: Option<(usize, usize)> = None;
            for other_row in row.saturating_sub(1)..=(row + 1).min(across - 1) {
                for other_column in column.saturating_sub(1)..=(column + 1).min(across - 1) {
                    let other = other_row * across + other_column;
                    if !samples[other].wet {
                        continue;
                    }
                    let from = source[other].unwrap_or(other);
                    let squared = (from % across).abs_diff(column).pow(2)
                        + (from / across).abs_diff(row).pow(2);
                    if nearest.is_none_or(|(best, _)| squared < best) {
                        nearest = Some((squared, from));
                    }
                }
            }
            if let Some((_, from)) = nearest {
                carried.push((index, from));
            }
        }
        if carried.is_empty() {
            return;
        }
        for (index, from) in carried {
            let [east, south] = slope(samples, from);
            let across_by = (index % across) as f32 - (from % across) as f32;
            let down_by = (index / across) as f32 - (from / across) as f32;
            samples[index] = Sample {
                depth: (samples[from].depth + east * across_by + south * down_by).max(0.0),
                flow: samples[from].flow,
                wet: true,
                sea_share: samples[from].sea_share,
                tide: samples[from].tide,
                fall_at_most: samples[from].fall_at_most,
                upstream: samples[from].upstream,
                current: samples[from].current,
                off_the_map: true,
            };
            source[index] = Some(from);
        }
    }
}

/// The 16-bit float with the nearest value to `value`, rounding halves to even, which is the
/// format a filtered texture of four channels holds. Values below the smallest normal one
/// (0.00006) are 0, and those above the largest (65504) are that: the field holds depths and
/// speeds of metres.
pub(crate) fn half_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x007f_ffff;
    if exponent <= 0 {
        return sign;
    }
    if exponent >= 31 {
        return sign | 0x7bff;
    }
    // the 13 bits that do not fit, rounded to the nearest even
    let kept = (mantissa >> 13) as u16;
    let rest = mantissa & 0x1fff;
    let rounded = kept + u16::from(rest > 0x1000 || (rest == 0x1000 && kept & 1 == 1));
    // a carry out of the mantissa is carried into the exponent by the addition
    sign | (((exponent as u16) << 10) + rounded)
}

fn f32_of_half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * mantissa / 1024.0 * 2f32.powi(-14),
        31 => sign * f32::INFINITY,
        _ => sign * (1.0 + mantissa / 1024.0) * 2f32.powi(exponent - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::large_pieces;
    use crate::waves;

    #[test]
    fn half_floats_are_the_nearest_value_with_halves_to_even() {
        assert_eq!(half_bits(0.0), 0);
        assert_eq!(half_bits(1.0), 0x3c00);
        assert_eq!(half_bits(2.5), 0x4100);
        assert_eq!(half_bits(-2.0), 0xc000);
        assert_eq!(half_bits(0.4), 0x3666);
        assert_eq!(half_bits(65504.0), 0x7bff);
        assert_eq!(half_bits(1.0e6), 0x7bff);
        assert_eq!(half_bits(1.0e-9), 0);
        // 1 + 2^-11 is half way between 1 and the next half float, and goes to the even one; one
        // more step above it goes up
        assert_eq!(half_bits(1.0 + 2f32.powi(-11)), 0x3c00);
        assert_eq!(half_bits(1.0 + 3.0 * 2f32.powi(-11)), 0x3c02);
        // a carry out of the mantissa goes into the exponent
        assert_eq!(half_bits(1.9999), 0x4000);
        for value in [0.003f32, 0.02, 0.3, 1.0, 1.5, 1.7, 2.5, 13.25] {
            let back = f32_of_half(half_bits(value));
            assert!((back / value - 1.0).abs() < 1.0 / 1024.0, "{value} {back}");
        }
    }

    fn wet_sample(sea_share: f32, flow: f32) -> Sample {
        Sample {
            depth: 1.0,
            flow: [flow, 0.0],
            wet: true,
            sea_share,
            tide: sea_share,
            fall_at_most: TIDE_RANGE_METRES as f32,
            upstream: [NOTHING_UPSTREAM; 2],
            current: NO_CURRENT,
            off_the_map: false,
        }
    }

    #[test]
    fn fresh_water_goes_over_into_tidal_water_smoothly_and_a_salt_creek_is_never_fresh() {
        let of = |kind: WaterKind, tide: f32| GridWater {
            kind,
            depth: 1.0,
            flow: [0.0; 2],
            tide,
            fall_at_most: 0.0,
            upstream: [NOTHING_UPSTREAM; 2],
            current: NO_CURRENT,
        };
        // a canal without a tide that meets a lake with one, half way across
        let side = 60;
        let waters: Vec<_> = (0..side * side)
            .map(|index| {
                Some(if index % side < side / 2 {
                    of(WaterKind::Canal, 0.0)
                } else {
                    of(WaterKind::Lake, 1.0)
                })
            })
            .collect();
        let fresh = fresh_shares(&waters, side);
        let row = &fresh[30 * side..31 * side];
        assert!(row[10] > 0.999 && row[50] < 0.001, "{row:?}");
        for pair in row.windows(2) {
            assert!((pair[0] - pair[1]).abs() < 0.07, "a line: {row:?}");
        }
        for kind in [WaterKind::Sea, WaterKind::Creek, WaterKind::Slufter] {
            assert_eq!(freshness(&of(kind, 0.0)), 0.0);
        }
        // and the dry ground beside a pond does not thin it
        let mut pond = vec![None; side * side];
        pond[30 * side + 30] = Some(of(WaterKind::Pond, 0.0));
        assert_eq!(fresh_shares(&pond, side)[30 * side + 30], 1.0);
    }

    #[test]
    fn a_dry_sample_takes_the_nearest_wet_ones_flow_and_sea_within_three_metres() {
        // a row of 9: a ditch at 1 and a lake at 8, the rest dry
        let across = 9;
        let mut samples = vec![DRY_SAMPLE; across * across];
        samples[4 * across + 1] = wet_sample(0.0, 0.01);
        samples[4 * across + 8] = wet_sample(0.75, 0.0);
        let done = filled(&samples, across, 3);
        // two metres from the ditch: the ditch's, with no depth
        assert!(done[4 * across + 3].wet);
        assert_eq!(done[4 * across + 3].flow, [0.01, 0.0]);
        assert_eq!(done[4 * across + 3].depth, 0.0);
        // beyond three metres from either, nothing: (4, 0) is 3 across and 4 down from the ditch
        assert!(!done[4].wet);
        // and exactly three metres is still within
        assert!(done[4 * across + 4].wet);
        // half way between a ditch and a lake it is the nearer: 6 is two from 8 and five from 1
        assert_eq!(done[4 * across + 6].sea_share, 0.75);
        // a diagonal sample counts by its distance: (3, 3) from (1, 4) is a square root of 5
        assert_eq!(done[3 * across + 3].sea_share, 0.0);
        assert!(done[3 * across + 3].wet);
        // and (4, 1) is 3 columns and 3 rows from it, which is farther than 3 metres
        assert!(!done[across + 4].wet);
        // samples that were wet are as they were
        assert_eq!(done[4 * across + 1], samples[4 * across + 1]);
    }

    /// A strip of bodies, `side` wide and as many tall, each column the same: for the blending.
    fn strip(bodies: &[Body], side: usize) -> Vec<Body> {
        (0..side * side).map(|index| bodies[index % side]).collect()
    }

    #[test]
    fn a_river_turns_into_the_sea_over_a_stretch_and_not_at_a_line() {
        let reach = 8;
        let side = 60;
        // the sea in the first 30 metres, a lake after
        let columns: Vec<Body> = (0..side)
            .map(|column| if column < 30 { Body::Sea } else { Body::Lake })
            .collect();
        let shares = sea_shares(&strip(&columns, side), side, reach);
        let row = side / 2;
        let at = |column: usize| shares[row * side + column];
        // far in the sea it is all sea, far up the river none
        assert!((at(5) - 1.0).abs() < 1e-6 && at(55).abs() < 1e-6);
        // at the border about half, and monotone through the stretch
        assert!((at(29) - 0.5).abs() < 0.1 && (at(30) - 0.5).abs() < 0.1);
        for column in 1..side {
            assert!(at(column) <= at(column - 1) + 1e-6, "column {column}");
        }
        // gradual: no step of more than a fifth between neighbours, and it is between 0.05 and 0.95 over some 12 metres
        let spread = (0..side)
            .filter(|column| at(*column) > 0.05 && at(*column) < 0.95)
            .count();
        assert!(spread >= 10 && spread <= 2 * reach, "{spread}");
        for column in 1..side {
            assert!((at(column) - at(column - 1)).abs() < 0.2);
        }
    }

    #[test]
    fn the_banks_and_the_small_waters_do_not_dilute_the_sea_and_have_none() {
        let reach = 6;
        let side = 40;
        // sea, a beach (dry) of 3, a ditch of 2, sea again
        let mut columns = vec![Body::Sea; side];
        columns[18..21].fill(Body::Dry);
        columns[21..23].fill(Body::Small);
        let shares = sea_shares(&strip(&columns, side), side, reach);
        let row = side / 2;
        // sea beside a beach is still all sea: the dry sample counts for nothing
        assert!((shares[row * side + 17] - 1.0).abs() < 1e-6);
        // the ditch's own share is not asked for
        assert_eq!(shares[row * side + 21], 0.0);
        // a lake far from any sea is none
        let lakes = sea_shares(&vec![Body::Lake; side * side], side, reach);
        assert!(lakes.iter().all(|share| *share == 0.0));
        let seas = sea_shares(&vec![Body::Sea; side * side], side, reach);
        assert!(seas.iter().all(|share| (*share - 1.0).abs() < 1e-6));
    }

    #[test]
    fn the_field_of_a_piece_keeps_the_generators_depth_flow_and_kind_and_fills_the_gaps() {
        let pieces = large_pieces();
        let (piece, water) = pieces
            .fingerprints()
            .filter_map(|(piece, _)| pieces.water(piece).map(|water| (piece, water)))
            .find(|(_, water)| {
                (0..Heights::ACROSS).any(|row| {
                    (0..Heights::ACROSS)
                        .any(|column| water.kind(column, row) == Some(WaterKind::Stream))
                })
            })
            .expect("a piece with a stream");
        let field = WaterField::of(pieces, piece).unwrap();
        let mut checked = 0;
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                if let Some(kind) = water.kind(column, row) {
                    let [depth, east, north, code] = field.at(column, row);
                    assert!((depth - water.depth(column, row)).abs() < 0.003);
                    let (flow_east, flow_north) = water.flow(column, row);
                    assert!((east - flow_east).abs() < 0.001 && (north - flow_north).abs() < 0.001);
                    let sea = f32::from(kind == WaterKind::Sea);
                    // a stream is no sea and is not blended; a sea or a lake may be, a little
                    if !matches!(kind, WaterKind::Sea | WaterKind::Lake) {
                        assert_eq!(code, 1.0, "{kind:?}");
                    } else {
                        assert!((1.0..=2.0).contains(&code), "{code} {sea}");
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 20);
        let bounds = field.wet_bounds().expect("it is wet");
        assert!(bounds.width() > 5.0 && bounds.width() <= Piece::SIDE + 2.0 * WET_MARGIN_METRES);
    }

    #[test]
    fn a_piece_with_pools_and_no_wet_sample_has_a_field_that_says_nothing() {
        // a piece whose water is a margin or a pool the samples miss, and no water near it. (It was a piece
        // of the start map until that map changed and had none whose neighbours were all dry too: a field
        // holds a margin of its neighbours' water.)
        struct MissedBySamples;
        impl WaterGrid for MissedBySamples {
            fn has_water(&self, _: Piece) -> bool {
                true
            }
            fn at(&self, _: i32, _: i32) -> Option<GridWater> {
                None
            }
            fn is_map(&self, _: i32, _: i32) -> bool {
                true
            }
        }
        let field = WaterField::from_grid(&MissedBySamples, Piece::new(2, 3)).unwrap();
        assert_eq!(field.wet_bounds(), None);
        assert!(field.bytes().iter().all(|byte| *byte == 0));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_piece_with_no_water_has_no_field() {
        let pieces = large_pieces();
        let none = pieces
            .fingerprints()
            .map(|(piece, _)| piece)
            .find(|piece| pieces.water(*piece).is_none());
        if let Some(piece) = none {
            assert!(WaterField::of(pieces, piece).is_none());
        }
    }

    #[test]
    fn the_bounds_of_the_wet_samples_are_grown_a_little_and_in_metres_of_the_world() {
        let across = 5;
        let mut samples = vec![DRY_SAMPLE; across * across];
        samples[2 * across + 3] = wet_sample(0.0, 0.0);
        let bounds = wet_bounds(Piece::new(2, 1), &samples, across).unwrap();
        // the piece's corner is 256 east and 128 south of the origin; column 3 and row 2 are 3 m and 2 m in
        assert_eq!(bounds.west, 256.0 + 3.0 - WET_MARGIN_METRES);
        assert_eq!(bounds.east, 256.0 + 3.0 + WET_MARGIN_METRES);
        assert_eq!(bounds.north, -128.0 - 2.0 + WET_MARGIN_METRES);
        assert_eq!(bounds.south, -128.0 - 2.0 - WET_MARGIN_METRES);
        assert_eq!(wet_bounds(Piece::new(0, 0), &vec![DRY_SAMPLE; 25], 5), None);
    }

    /// Two pieces that share a side say the same about the samples on it, in every channel:
    /// the sea's blending reads past the side, so that the mouth has no seam where a chunk ends; and each
    /// holds a margin of the other, which the shader measures the bed in, so that is the same too.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn two_chunks_that_share_a_side_agree_on_every_metre_both_hold() {
        let pieces = large_pieces();
        let side = Piece::SIDE as isize;
        let margin = MARGIN_METRES as isize;
        let mut compared = 0;
        let mut blended = 0;
        for (piece, _) in pieces.fingerprints() {
            let Some(field) = WaterField::of(pieces, piece) else {
                continue;
            };
            let east = Piece::new(piece.column() + 1, piece.row());
            let south = Piece::new(piece.column(), piece.row() + 1);
            // the strip both hold: the margin of each in the other, and the side itself
            if let Some(other) = WaterField::of(pieces, east) {
                for row in -margin..=side + margin {
                    for column in side - margin..=side + margin {
                        assert_eq!(
                            field.held(column, row),
                            other.held(column - side, row),
                            "{piece:?} east, column {column} row {row}"
                        );
                        compared += 1;
                        let code = field.held(column, row)[3];
                        blended += usize::from(code > 1.05 && code < 1.95);
                    }
                }
            }
            if let Some(other) = WaterField::of(pieces, south) {
                for row in side - margin..=side + margin {
                    for column in -margin..=side + margin {
                        assert_eq!(
                            field.held(column, row),
                            other.held(column, row - side),
                            "{piece:?} south, column {column} row {row}"
                        );
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 30_000, "{compared}");
        println!(
            "{compared} samples that two chunks both hold compared, {blended} of them in the mouth's blend"
        );
    }

    /// The water that reaches the rim of the map runs on past it: the map's own edge is no shore.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn past_the_rim_of_the_map_the_sea_goes_on_as_deep_and_sloping_as_it_was() {
        let pieces = large_pieces();
        // the west rim of the start map is at about 14 m west of the origin at 450 m south of it
        let piece = Piece::new(0, 3);
        let field = WaterField::of(pieces, piece).expect("the sea");
        let row = 450 - 3 * Piece::SIDE as isize;
        let at = |east: isize| field.held(east, row);
        let inside = at(-10);
        assert!(inside[0] > 2.0 && inside[3] == 2.0, "{inside:?}");
        // every metre from there to the end of the margin is the sea, and no step in the depth is more
        // than the bed's slope there (1 in 100) and a half
        for east in -(MARGIN_METRES as isize)..-10 {
            let [depth, _, _, wetness] = at(east);
            assert_eq!(wetness, 2.0, "{east}");
            let step = depth - at(east + 1)[0];
            assert!((-0.005..0.015).contains(&step), "{east}: {step}");
        }
        // and the same chunk west of it holds the same sea, though none of it is the map's
        let west = WaterField::of(pieces, Piece::new(-1, 3)).expect("the rim's chunk");
        assert_eq!(west.held(Piece::SIDE as isize - 16, row), at(-16));
    }

    /// A lake that a river runs through has flow, and the field holds it: its gaps are filled
    /// with it and it fits the half floats.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_flow_of_a_river_through_a_lake_is_in_the_field_in_range_and_filled_into_the_gaps() {
        let pieces = large_pieces();
        let (mut lake_with_flow, mut fastest, mut fastest_lake) = (0usize, 0.0f32, 0.0f32);
        let mut worst_error = 0.0f32;
        let mut filled_with_flow = 0usize;
        for (piece, _) in pieces.fingerprints() {
            let (Some(water), Some(field)) = (pieces.water(piece), WaterField::of(pieces, piece))
            else {
                continue;
            };
            for row in 0..Heights::ACROSS {
                for column in 0..Heights::ACROSS {
                    let (east, north) = water.flow(column, row);
                    let speed = east.hypot(north);
                    let [_, held_east, held_north, code] = field.at(column, row);
                    if water.kind(column, row).is_some() {
                        worst_error = worst_error
                            .max((held_east - east).abs())
                            .max((held_north - north).abs());
                    }
                    fastest = fastest.max(speed);
                    match water.kind(column, row) {
                        Some(WaterKind::Lake) if speed > 0.0 => {
                            lake_with_flow += 1;
                            fastest_lake = fastest_lake.max(speed);
                        }
                        None if code > 0.0 && held_east.hypot(held_north) > 0.0 => {
                            filled_with_flow += 1;
                        }
                        _ => {}
                    }
                }
            }
        }
        println!(
            "flow: {lake_with_flow} lake samples move, fastest {fastest_lake:.2} m/s there, {fastest:.2} m/s anywhere; \
             {filled_with_flow} filled gap samples carry a flow; the half floats are within {worst_error:.5} m/s"
        );
        assert!(lake_with_flow > 500, "{lake_with_flow}");
        // the shore corners of the ideal flow reach about 1.7 m/s: known, kept, and inside what the
        // field and the marks hold (a half float holds 65504)
        assert!(fastest < 4.0, "{fastest}");
        assert!(worst_error < 0.002, "{worst_error}");
        assert!(filled_with_flow > 0);
    }

    /// The numbers the swell's physics is made from are the generator's: its sea is 2.5 m
    /// deep at the most, and rises to the shore at 1 in 50 down to 1.5 m and 1 in 100 from there (`waves.rs`).
    #[test]
    fn the_seas_floor_and_slope_are_what_the_waves_are_made_from() {
        let pieces = large_pieces();
        let mut deepest = 0.0f32;
        let mut at_the_floor = 0;
        let mut face_slopes = Vec::new();
        let mut outer_slopes = Vec::new();
        for (piece, _) in pieces.fingerprints() {
            let Some(water) = pieces.water(piece) else {
                continue;
            };
            for row in 0..Heights::ACROSS {
                let mut previous: Option<f32> = None;
                for column in 0..Heights::ACROSS {
                    if water.kind(column, row) != Some(WaterKind::Sea) {
                        previous = None;
                        continue;
                    }
                    let depth = water.depth(column, row);
                    deepest = deepest.max(depth);
                    if (f64::from(depth) - waves::SEA_FLOOR_METRES).abs() < 1e-3 {
                        at_the_floor += 1;
                    }
                    // a step on the face (not the last metres, not the knee) or on the outer slope (not the floor)
                    if let Some(before) = previous {
                        let step = (before - depth).abs();
                        // the face landward of a beach's trough, which begins 0.28 m deep, and its bar
                        // beyond (`atrium_tiles`'s `height/beach.rs`)
                        if before > 0.05 && before < 0.27 && depth > 0.05 && depth < 0.27 {
                            face_slopes.push(step);
                        }
                        if before > 1.6 && before < 2.4 && depth > 1.6 && depth < 2.4 {
                            outer_slopes.push(step);
                        }
                    }
                    previous = Some(depth);
                }
            }
        }
        // the open sea lies on the floor; only the channels the water carves over the sea's sand are
        // deeper, the river's 3.66 m below high water on the start map where it comes out of the
        // mouth (`atrium_tiles`'s `height/drainage.rs`), which the waves take as the floor
        assert!(at_the_floor > 20, "{at_the_floor}");
        assert!(
            f64::from(deepest) >= waves::SEA_FLOOR_METRES - 1e-3 && deepest <= 3.7,
            "{deepest}"
        );
        assert!(face_slopes.len() > 200 && outer_slopes.len() > 100);
        // along a row the depth changes by the slope a metre, but a beach that runs diagonally
        // changes by less in a column: the largest steps are the straight beaches
        for (name, mut slopes, expected) in [
            ("the face", face_slopes, waves::BED_SLOPE),
            ("the outer slope", outer_slopes, waves::OUTER_BED_SLOPE),
        ] {
            slopes.sort_by(f32::total_cmp);
            let steepest = f64::from(slopes[slopes.len() * 9 / 10]);
            assert!(
                (steepest - expected).abs() < 0.003,
                "{name}: {steepest} against {expected}"
            );
        }
        assert_eq!(waves::BED_KNEE_METRES, 1.5);
    }

    #[test]
    fn wetness_is_one_for_a_river_and_two_for_the_sea_and_nothing_for_a_bank() {
        assert_eq!(wetness(0.0), 1.0);
        assert_eq!(wetness(1.0), 2.0);
        assert_eq!(wetness(0.5), 1.5);
        assert_eq!(wetness(7.0), 2.0);
        assert_eq!(wetness(-1.0), 1.0);
    }
}
