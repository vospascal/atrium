//! The ground's shadow by the sun: where a cliff, a dune or a dike keeps the sun off what lies behind it.
//!
//! One rule, for any ground: a point is in the ground's shadow when the way from it towards the sun meets the ground.
//! Over a field of heights that rule is a height for each place of the map, the **shadow's top**: the highest that
//! any ground on the sun's side, lowered by the sun's slope over the distance to it, stands over the place
//! (`max over q of H(q) - d(q) tan(elevation)`). A point is in the shadow exactly when it is under its place's top,
//! whatever it is: ground, the water's surface, a crown, a post. So the pass over the frame needs one look at a
//! texture per pixel and no march towards the sun (`fs_ground_shadow` in `passes.wgsl`).
//!
//! The top is made without a GPU, by a sweep along whole lines that run away from the sun (the line sweep of Timonen
//! and Westerholm 2010, "Scalable Height Field Self-Shadowing", for the horizon of one direction): each line keeps
//! the top it has carried, lowered by the sun's slope each step and raised to the ground where the ground stands
//! higher, and a texel takes the top of the two lines either side of it. Each line reads the heights at whole
//! steps along the axis it is most along, where the mesh's surface across that axis is the straight line between two
//! samples, so it reads the mesh's own surface there. The lines are exact: a texel's top is never carried from a
//! neighbouring texel's, so a long shadow does not grow soft by being passed on (as a sweep that carries from texel
//! to texel would, by about the square root of its length in texels).
//!
//! With the top each texel keeps how far, level, the shadow has come from the ground that casts it (its edge is soft
//! over the sun's disc at that distance) and the height of the water's surface where there is water: the depth the
//! pass reads is of the water's bed (the water is painted on it), and what is seen in shadow is the surface.
//!
//! It is made again when the sun moves, and where the ground changed when a chunk changes: only the lines that
//! cross the chunk are swept again, and only the texels that came out different are sent to the GPU.
//!
//! In a window it is made off the frame's thread (`derived.rs`): the one made last is drawn until the new one is
//! ready, and the worker fills the buffer a whole field is copied to the texture from, so that the frame's thread
//! only records the copy. A new one is asked for when the sun or the tide has moved by a step that shows
//! (`SUN_SHOWS_DEGREES`, `TIDE_SHOWS_METRES`); one made for a sun far from this one (`SUN_STALE_DEGREES`: the
//! evening's, at dawn) is not drawn at all.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use atrium_tiles::{Heights, Piece};

use crate::derived::{Derived, Worker};
use crate::ground::Ground;
use crate::land::Land;
use crate::water_field::WaterField;

/// The most texels along a side of the field. Past it a texel is two samples, then four: a map of 32 by 32 chunks
/// still has one a metre, a texture of 4096 squared at 8 bytes a texel (128 MB) at most.
const MOST_ACROSS: usize = 4096;
/// The top where no ground is on the sun's side (outside the map, or the paper, which casts nothing): under
/// anything there is, so a point there is in no shadow.
const NOTHING: f32 = -1000.0;
/// How far under its own top a texel's ground may be and be lit, for each of the share of the shadow it takes: the
/// shader's lift (`GROUND_LIFT` in `passes.wgsl`), as much of it as the share, under which a point on the ground
/// there is out of the shadow anyway. The tops between the sweep's lines are interpolated, so on a curved slope they
/// stand a few centimetres over the ground; where the slope only just turns from the sun the lift is as little as
/// the share, so the shadow comes on where the slope turns and not metres on, where it would come on with a step.
const LIT_WITHIN: f64 = 0.1;
/// The least distance from what casts a shadow a texel in a shadow holds, in metres: the code 1 of its 8 bits (0 is
/// a lit texel).
pub const AWAY_LEAST: f64 = 0.25;
/// The codes of the distance to what casts a shadow a doubling of it: each code 4.4 % further than the one before,
/// from `AWAY_LEAST` to 15 km at 255. The distance sets the width of the shadow's edge, which a step of 4.4 % does
/// not change visibly.
pub const AWAY_STEPS_A_DOUBLING: f64 = 16.0;
/// The metres one unit of the water's surface stands for, in its signed 16 bits: from -327 m to 327 m.
pub const WATER_UNIT: f64 = 0.01;
/// The water's surface where there is no water: the least of its 16 bits.
pub const DRY: i16 = i16::MIN;
/// How far the sun moves, and the sea falls or rises, before a new field is asked of the worker; and how far the
/// sun may be from the one a field was made for before the field is not drawn.
const SUN_SHOWS_DEGREES: f64 = 0.25;
const TIDE_SHOWS_METRES: f32 = 0.05;
const SUN_STALE_DEGREES: f64 = 10.0;
/// A texel whose top stands less than this over its own ground is in no shadow: under it the pass would draw
/// nothing anywhere, so with none higher it is not drawn at all.
const SEEN_FROM: f32 = 0.05;

/// The field's place: its north west texel is the sample at `west`, `north`, and each texel `cell` metres on from
/// the last, `across` east and `down` south.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Grid {
    west: f64,
    north: f64,
    cell: f64,
    across: usize,
    down: usize,
    /// The chunk at its north west corner.
    first: Piece,
}

impl Grid {
    /// The grid over `pieces`: the box round them, a texel a sample, or two or four where that box is wider
    /// than `MOST_ACROSS`.
    fn of(pieces: impl Iterator<Item = Piece> + Clone) -> Option<Grid> {
        let first_column = pieces.clone().map(Piece::column).min()?;
        let last_column = pieces.clone().map(Piece::column).max()?;
        let first_row = pieces.clone().map(Piece::row).min()?;
        let last_row = pieces.map(Piece::row).max()?;
        let samples = |chunks: i32| chunks as usize * (Heights::ACROSS - 1) + 1;
        let (columns, rows) = (
            samples(last_column - first_column + 1),
            samples(last_row - first_row + 1),
        );
        let mut coarser = 1;
        while columns.max(rows).div_ceil(coarser) > MOST_ACROSS {
            coarser *= 2;
        }
        let first = Piece::new(first_column, first_row);
        let (west, north) = first.corner();
        Some(Grid {
            west,
            north,
            cell: Heights::STEP * coarser as f64,
            across: (columns - 1) / coarser + 1,
            down: (rows - 1) / coarser + 1,
            first,
        })
    }

    fn texels(&self) -> usize {
        self.across * self.down
    }

    /// How many samples one texel steps over.
    fn coarser(&self) -> usize {
        (self.cell / Heights::STEP).round() as usize
    }

    /// The texels a chunk's samples fall on, each with the chunk's own column and row of it: every sample when a
    /// texel is a sample, every other when it is two.
    fn texels_of(&self, piece: Piece) -> impl Iterator<Item = (usize, usize, usize, usize)> + '_ {
        let coarser = self.coarser();
        let last = Heights::ACROSS - 1;
        let column_from = (piece.column() - self.first.column()) as usize * last;
        let row_from = (piece.row() - self.first.row()) as usize * last;
        (0..Heights::ACROSS)
            .filter(move |row| (row_from + row).is_multiple_of(coarser))
            .flat_map(move |row| {
                (0..Heights::ACROSS)
                    .filter(move |column| (column_from + column).is_multiple_of(coarser))
                    .map(move |column| {
                        (
                            (column_from + column) / coarser,
                            (row_from + row) / coarser,
                            column,
                            row,
                        )
                    })
            })
            .filter(|(column, row, _, _)| *column < self.across && *row < self.down)
    }
}

/// How the sun's shadow is swept over a grid: along lines that run away from the sun, each stepping one texel at a
/// time along the axis it is most along and `slant` of a texel across it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sweep {
    /// Whether a step is a column (east or west), else a row.
    by_columns: bool,
    /// Whether a step goes up the axis's texels (east, or south), else down them.
    forwards: bool,
    /// How far across a line moves for a step along, in texels, from -1 to 1.
    slant: f64,
    /// How far a step is, level, in metres, and how far the sun's ray falls over it.
    metres: f64,
    fall: f64,
}

impl Sweep {
    /// The sweep for a sun `towards` (east, north, up), or `None` when it is straight overhead or under the
    /// horizon: nothing then casts a shadow on the ground beside it.
    fn of(grid: &Grid, towards: [f32; 3]) -> Option<Sweep> {
        let [east, north, up] = towards.map(f64::from);
        let level = east.hypot(north);
        if level < 1.0e-9 || up <= 0.0 {
            return None;
        }
        // away from the sun, in the grid's columns (east) and rows (south)
        let (columns, rows) = (-east, north);
        let by_columns = columns.abs() >= rows.abs();
        let (along, across) = if by_columns {
            (columns, rows)
        } else {
            (rows, columns)
        };
        let slant = across / along.abs();
        let metres = grid.cell * (1.0 + slant * slant).sqrt();
        Some(Sweep {
            by_columns,
            forwards: along > 0.0,
            slant,
            metres,
            fall: metres * up / level,
        })
    }

    /// How many steps a line takes, and how many texels lie across it.
    fn sizes(&self, grid: &Grid) -> (usize, usize) {
        if self.by_columns {
            (grid.across, grid.down)
        } else {
            (grid.down, grid.across)
        }
    }

    /// Every line there is: each texel lies between two of them.
    fn lines(&self, grid: &Grid) -> Range<i64> {
        let (steps, places) = self.sizes(grid);
        let reach = self.slant * (steps as f64 - 1.0);
        let first = (-reach).min(0.0).floor() as i64;
        let last = ((places as f64 - 1.0) - reach.min(0.0)).floor() as i64;
        first..last + 2
    }

    /// The lines that read a texel of the rectangle `columns` by `rows`, with one more either side, so that every
    /// texel with one of the lines that read it on either side of it is between two of these.
    fn lines_through(&self, grid: &Grid, columns: Range<usize>, rows: Range<usize>) -> Range<i64> {
        let (places, steps_of) = if self.by_columns {
            (rows, columns)
        } else {
            (columns, rows)
        };
        let (steps, _) = self.sizes(grid);
        let step = |texel: usize| {
            if self.forwards {
                texel
            } else {
                steps - 1 - texel
            }
        };
        let (first_step, last_step) = (step(steps_of.start), step(steps_of.end - 1));
        let shifts = [first_step, last_step].map(|step| self.slant * step as f64);
        let (least, most) = (shifts[0].min(shifts[1]), shifts[0].max(shifts[1]));
        // a line reads the two texels either side of where it is: one at `place` from `place - 1` to `place + 1`
        let first = (places.start as f64 - 1.0 - most).floor() as i64;
        let last = (places.end as f64 - least).ceil() as i64;
        let all = self.lines(grid);
        (first - 1).max(all.start)..(last + 2).min(all.end)
    }

    /// The column and row of the texel at `place` across the lines at `step` along them.
    fn texel(&self, grid: &Grid, step: usize, place: usize) -> (usize, usize) {
        let (steps, _) = self.sizes(grid);
        let along = if self.forwards {
            step
        } else {
            steps - 1 - step
        };
        if self.by_columns {
            (along, place)
        } else {
            (place, along)
        }
    }
}

/// Sweeps `lines` over `heights` (the grid's, row by row, NaN where there is no ground) and gives `write` each
/// texel that lies between two of them, by its column and row: its shadow's top, how far, level, the shadow has
/// come from the ground that casts it (0 where the texel's own ground is the top), and the share of the shadow it
/// takes (`share_of_the_shadow`).
fn swept(
    grid: &Grid,
    sweep: &Sweep,
    heights: &[f32],
    lines: Range<i64>,
    mut write: impl FnMut(usize, usize, f32, f32, f32),
) {
    let (steps, places) = sweep.sizes(grid);
    let count = (lines.end - lines.start).max(0) as usize;
    let mut tops = vec![f64::from(NOTHING); count];
    let mut aways = vec![0.0f64; count];
    // each line's top and distance as carried to this step, before its own ground there raises it
    let mut carried_tops = vec![f64::from(NOTHING); count];
    let mut carried_aways = vec![0.0f64; count];
    // how far each line's ground has turned from the sun at most since it was last lit, and the same with this
    // step's ground
    let mut turned = vec![0.0f64; count];
    let mut turned_here = vec![0.0f64; count];
    let mut before = vec![f64::from(NOTHING); count];
    let sine = sweep.fall / sweep.fall.hypot(sweep.metres);
    let cosine = sweep.metres / sweep.fall.hypot(sweep.metres);
    let ground = |step: usize, place: i64| -> f64 {
        if place < 0 || place >= places as i64 {
            return f64::from(NOTHING);
        }
        let (column, row) = sweep.texel(grid, step, place as usize);
        let height = heights[row * grid.across + column];
        if height.is_nan() {
            f64::from(NOTHING)
        } else {
            f64::from(height)
        }
    };
    for step in 0..steps {
        let shift = sweep.slant * step as f64;
        for (index, line) in lines.clone().enumerate() {
            let at = line as f64 + shift;
            let first = at.floor();
            let share = at - first;
            let place = first as i64;
            let here = if share > 0.0 {
                ground(step, place) * (1.0 - share) + ground(step, place + 1) * share
            } else {
                ground(step, place)
            };
            let carried = tops[index] - sweep.fall;
            carried_tops[index] = carried;
            carried_aways[index] = aways[index] + sweep.metres;
            // the sine of the angle the ground's profile along the sun's way turns past the sun's ray over this
            // step (negative while it faces the sun), where there is ground at both ends of it
            let ground_on_both = here > f64::from(NOTHING) && before[index] > f64::from(NOTHING);
            let turn = if ground_on_both {
                let rise_towards_the_sun = (before[index] - here) / sweep.metres;
                (cosine * rise_towards_the_sun - sine) / rise_towards_the_sun.hypot(1.0)
            } else {
                0.0
            };
            before[index] = here;
            turned_here[index] = turned[index].max(turn);
            if here >= carried {
                tops[index] = here;
                aways[index] = 0.0;
                turned[index] = 0.0;
            } else {
                tops[index] = carried;
                aways[index] += sweep.metres;
                turned[index] = turned_here[index];
            }
        }
        // the texels whose line on the near side is one of these and not the last
        let from = ((lines.start as f64 + shift).ceil() as i64).max(0);
        let to = ((lines.end as f64 - 1.0 + shift).ceil() as i64).min(places as i64);
        for place in from..to {
            let at = place as f64 - shift;
            let line = at.floor();
            let between = at - line;
            let index = (line as i64 - lines.start) as usize;
            if index + 1 >= count {
                continue;
            }
            let mix =
                |values: &[f64]| values[index] * (1.0 - between) + values[index + 1] * between;
            // the top carried to the texel from the sun's side, not the lines' own ground beside it: across a
            // hollow (the foot of a wall) the straight line between the ground of the two lines stands over the
            // texel's, by up to a quarter of the ground's bend over a texel, and would shade a texel in the sun
            let top = mix(&carried_tops);
            let away = mix(&carried_aways);
            // the texel's own ground stands in its shadow's top, and it is lit where it takes none of the shadow or
            // its top is within `LIT_WITHIN` of the share it takes: its distance is 0, and a texel in a shadow is at
            // least one code from what casts it
            let own = ground(step, place);
            let share_taken = share_of_the_shadow(mix(&turned_here), sine);
            let (top, away) = if share_taken <= 0.0 || top - own <= LIT_WITHIN * share_taken {
                (top.max(own), 0.0)
            } else {
                (top, away.max(AWAY_LEAST))
            };
            let (column, row) = sweep.texel(grid, step, place as usize);
            write(column, row, top as f32, away as f32, share_taken as f32);
        }
    }
}

/// How much of its shadow a texel takes, from 0 to 1, where its ground has turned from the sun by `turned` at most
/// since the ground was last lit (the sine of the angle its profile along the sun's way turns past the sun's ray)
/// and the sun stands at an elevation of sine `sine`.
///
/// The ground is drawn with no light of the sun of its own (a map's tints, not a shaded relief), so where a slope
/// turns from the sun nothing on the lit side has faded to meet its shadow: a shadow that came on whole at the turn
/// would be a hole with a hard edge in a lit slope, as the downs' small steps were in the evening. So a shadow comes
/// on as the light leaves a surface by Lambert's cosine, mirrored past the turn: none where the ground's profile lies
/// along the ray, all of it where it has turned as far from the sun as level ground faces it. A slope a degree past a
/// sun of 15 degrees takes a fifteenth of its shadow; a dune's lee, a dike's back or a cliff's face, turned tens of
/// degrees from the sun, takes all of it. What is cast on ground beyond takes the share of the most turned ground on
/// the way from what casts it, so a cliff's shadow on the beach is a whole shadow with the sun's penumbra for an
/// edge. A rock face has light of its own (`rock_lit` in `water.wgsl`, which mirrors this rule to leave on what the
/// pass takes off).
fn share_of_the_shadow(turned: f64, sine: f64) -> f64 {
    (turned / sine.max(1.0e-6)).clamp(0.0, 1.0)
}

/// The second word of a texel: how far its shadow has come (8 bits), the share of it the texel takes (8 bits) and
/// its water's surface (16 bits).
fn second_word(away: f32, share: f32, water: i16) -> u32 {
    let away = if away <= 0.0 {
        0
    } else {
        let doublings = (f64::from(away) / AWAY_LEAST).max(1.0).log2();
        (1.0 + doublings * AWAY_STEPS_A_DOUBLING)
            .round()
            .clamp(1.0, 255.0) as u32
    };
    let share = (f64::from(share) * 255.0).round().clamp(0.0, 255.0) as u32;
    away | (share << 8) | (u32::from(water as u16) << 16)
}

/// The distance from what casts a shadow that the low 8 bits of a texel's second word hold.
#[cfg(test)]
fn away_of(code: u32) -> f64 {
    if code == 0 {
        0.0
    } else {
        AWAY_LEAST * ((f64::from(code) - 1.0) / AWAY_STEPS_A_DOUBLING).exp2()
    }
}

/// The water's surface as its 16 bits.
fn water_bits(surface: Option<f32>) -> i16 {
    surface.map_or(DRY, |surface| {
        (f64::from(surface) / WATER_UNIT)
            .round()
            .clamp(f64::from(i16::MIN + 1), f64::from(i16::MAX)) as i16
    })
}

/// A rectangle of texels: their columns and rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texels {
    pub columns: Range<usize>,
    pub rows: Range<usize>,
}

impl Texels {
    fn none() -> Texels {
        Texels {
            columns: 0..0,
            rows: 0..0,
        }
    }

    /// Grown to hold the texel at `column` and `row`.
    fn grow(&mut self, column: usize, row: usize) {
        if self.columns.is_empty() {
            *self = Texels {
                columns: column..column + 1,
                rows: row..row + 1,
            };
        } else {
            self.columns = self.columns.start.min(column)..self.columns.end.max(column + 1);
            self.rows = self.rows.start.min(row)..self.rows.end.max(row + 1);
        }
    }
}

/// What a field changed from the one before it.
#[derive(Debug, Clone, PartialEq)]
enum Changed {
    /// Everything: a new sun, a new tide, or the map's box moved.
    All,
    /// Only these texels since the field of `revision`.
    Since { revision: u64, texels: Texels },
}

static REVISIONS: AtomicU64 = AtomicU64::new(1);

/// The ground's shadow over the map for one sun, as the pass over the frame reads it: a texel a sample of the
/// ground, two words each. The first is the shadow's top (an `f32`); the second the distance, level, from what casts
/// it in its low 8 bits (0 lit, else `AWAY_STEPS_A_DOUBLING` codes a doubling from `AWAY_LEAST`), the share of the
/// shadow the texel takes (`share_of_the_shadow`) in the next 8, and the water's surface in its high 16, signed
/// (`WATER_UNIT` each, `DRY` where there is none).
#[derive(Debug, Clone)]
pub struct GroundShadow {
    revision: u64,
    grid: Grid,
    texels: Vec<[u32; 2]>,
    changed: Changed,
    /// Whether any ground anywhere stands in the way of the sun: without, the pass draws nothing.
    any: bool,
    /// The whole field as the texture takes it, rows padded as a copy wants them, filled by the worker for the
    /// renderer to copy from once (`take_staged`).
    staged: Arc<Mutex<Option<wgpu::Buffer>>>,
}

/// The ground's shadow over a point: the shadow's top and how far it has come from what casts it, between the four
/// texels round the point; the share of it the point takes, between those of the four that are in a shadow; the
/// water's surface, the highest of theirs; and whether all four are lit, which lights the point at any height.
#[cfg(test)]
#[derive(Debug, Clone, Copy)]
struct Over {
    top: f64,
    away: f64,
    share: f64,
    water: Option<f64>,
    lit: bool,
}

/// Two fields are the same when they are the same revision of one: each change makes a new revision.
impl PartialEq for GroundShadow {
    fn eq(&self, other: &GroundShadow) -> bool {
        self.revision == other.revision
    }
}

impl GroundShadow {
    /// Which revision of the field this is.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Its texels a side, east and south.
    pub fn size(&self) -> (u32, u32) {
        (self.grid.across as u32, self.grid.down as u32)
    }

    /// Where it lies, for the shader: the west and north of its north west texel, and the metres a texel.
    pub fn place(&self) -> [f32; 3] {
        [
            self.grid.west as f32,
            self.grid.north as f32,
            self.grid.cell as f32,
        ]
    }

    /// Whether any ground stands in the sun's way anywhere: if not, there is no ground's shadow to draw.
    pub fn any(&self) -> bool {
        self.any
    }

    /// The buffer the worker filled with the whole field, if one did and it has not been taken.
    pub fn take_staged(&self) -> Option<wgpu::Buffer> {
        self.staged
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
    }

    /// Fills a buffer on `device` with the field as a copy to its texture takes it: rows of a whole number of
    /// `COPY_BYTES_PER_ROW_ALIGNMENT` bytes.
    fn stage(&self, device: &wgpu::Device) {
        let row = self.grid.across * 8;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground's shadow, staged"),
            size: (padded * self.grid.down) as u64,
            usage: wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        {
            let mut mapped = buffer
                .slice(..)
                .get_mapped_range_mut()
                .expect("a buffer made mapped is mapped");
            for (to, from) in self.bytes().chunks_exact(row).enumerate() {
                mapped
                    .slice(to * padded..to * padded + row)
                    .copy_from_slice(from);
            }
        }
        buffer.unmap();
        *self
            .staged
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(buffer);
    }

    /// The texels, row by row from the north, as bytes for a texture of two 32 bit words a texel.
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.texels)
    }

    /// The texels to send to a texture that holds the field of `revision` (of the same size), for it to hold this
    /// one, or `None` if it must be sent whole.
    pub fn changed_since(&self, revision: u64) -> Option<&Texels> {
        match &self.changed {
            Changed::Since {
                revision: before,
                texels,
            } if *before == revision => Some(texels),
            _ => None,
        }
    }

    /// The shadow over a point as the shader takes it (`ground_at` in `passes.wgsl`).
    #[cfg(test)]
    fn at(&self, east: f64, north: f64) -> Over {
        let across =
            ((east - self.grid.west) / self.grid.cell).clamp(0.0, (self.grid.across - 1) as f64);
        let down =
            ((self.grid.north - north) / self.grid.cell).clamp(0.0, (self.grid.down - 1) as f64);
        let column = (across.floor() as usize).min(self.grid.across.saturating_sub(2));
        let row = (down.floor() as usize).min(self.grid.down.saturating_sub(2));
        let (along, over) = (across - column as f64, down - row as f64);
        let texel = |column: usize, row: usize| self.texels[row * self.grid.across + column];
        let mut point = Over {
            top: 0.0,
            away: 0.0,
            share: 0.0,
            water: None,
            lit: true,
        };
        let mut shared = 0.0;
        for (column, row, weight) in [
            (column, row, (1.0 - along) * (1.0 - over)),
            (column + 1, row, along * (1.0 - over)),
            (column, row + 1, (1.0 - along) * over),
            (column + 1, row + 1, along * over),
        ] {
            let [first, second] = texel(column, row);
            point.top += weight * f64::from(f32::from_bits(first));
            point.away += weight * away_of(second & 0xff);
            if second & 0xff != 0 {
                point.lit = false;
                point.share += weight * f64::from((second >> 8) & 0xff) / 255.0;
                shared += weight;
            }
            let surface = (second >> 16) as u16 as i16;
            if surface != DRY {
                let surface = f64::from(surface) * WATER_UNIT;
                point.water = Some(point.water.map_or(surface, |water| water.max(surface)));
            }
        }
        if shared > 0.0 {
            point.share /= shared;
        }
        point
    }
}

/// What a chunk gives the field.
#[derive(Debug, Clone)]
struct Chunk {
    heights: Arc<Ground>,
    water: Option<Arc<WaterField>>,
}

impl Chunk {
    /// Whether the ground and the water are the same as another's.
    fn same_as(&self, other: &Chunk) -> bool {
        let same_heights = Arc::ptr_eq(&self.heights, &other.heights)
            || (0..Heights::ACROSS).all(|row| {
                (0..Heights::ACROSS)
                    .all(|column| self.heights.at(column, row) == other.heights.at(column, row))
            });
        let same_water = match (&self.water, &other.water) {
            (None, None) => true,
            (Some(one), Some(other)) => Arc::ptr_eq(one, other) || one == other,
            _ => false,
        };
        same_heights && same_water
    }
}

/// What a field is of.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Of {
    /// The revision of the chunks (`GroundShadows::content`).
    content: u64,
    grid: Grid,
    towards: [f32; 3],
    tide_fall: f32,
}

impl Of {
    /// Whether a field of these inputs differs from one of `now` by something that shows.
    fn shows(&self, now: &Of) -> bool {
        self.content != now.content
            || self.grid != now.grid
            || apart_degrees(self.towards, now.towards) >= SUN_SHOWS_DEGREES
            || (self.tide_fall - now.tide_fall).abs() >= TIDE_SHOWS_METRES
    }
}

/// How far apart two ways to the sun are.
fn apart_degrees(one: [f32; 3], other: [f32; 3]) -> f64 {
    let dot: f64 = one
        .iter()
        .zip(other)
        .map(|(one, other)| f64::from(*one) * f64::from(other))
        .sum();
    dot.clamp(-1.0, 1.0).acos().to_degrees()
}

/// The field made last, and what an edit of it sweeps again.
#[derive(Debug, Clone)]
struct Made {
    of: Of,
    field: Arc<GroundShadow>,
    /// The grid's heights, row by row, NaN where there are none.
    heights: Vec<f32>,
}

/// The ground's shadow of the chunks that are shown, kept up as they arrive and go, and made again when it is
/// asked for under another sun or tide, or after a chunk has changed: whole for a sun or a tide, the lines through
/// a changed chunk for an edit. Asked for while a frame is listed, which borrows the screen as it is.
#[derive(Debug, Default)]
pub struct GroundShadows {
    chunks: BTreeMap<Piece, Chunk>,
    /// The chunks of the page, which the field lies over (`page`): its place does not move as they arrive one by
    /// one, so an arrival is an edit and not a field made whole. Until a page is known, the chunks held.
    page: BTreeSet<Piece>,
    /// Counts the changes of the chunks, and for each chunk that ever changed the count it last changed at.
    content: u64,
    changed_at: BTreeMap<Piece, u64>,
    /// The field in use and the one being made.
    kept: RefCell<Derived<Of, Arc<Made>>>,
}

impl GroundShadows {
    /// A chunk arrived or changed.
    pub fn insert(&mut self, piece: Piece, land: &Land) {
        let chunk = Chunk {
            heights: Arc::clone(&land.heights),
            water: land.water.clone(),
        };
        if self
            .chunks
            .get(&piece)
            .is_none_or(|held| !held.same_as(&chunk))
        {
            self.chunks.insert(piece, chunk);
            self.changed(piece);
        }
    }

    /// The page is now of these chunks, which arrive after it.
    pub fn page(&mut self, pieces: BTreeSet<Piece>) {
        self.page = pieces;
    }

    /// A chunk is no longer on the page.
    pub fn remove(&mut self, piece: Piece) {
        if self.chunks.remove(&piece).is_some() {
            self.changed(piece);
        }
    }

    fn changed(&mut self, piece: Piece) {
        self.content += 1;
        self.changed_at.insert(piece, self.content);
    }

    /// The ground's shadow under a sun `towards` (east, north, up) with the sea `tide_fall` metres below high water,
    /// or `None` before any chunk has arrived or, with a `worker`, before one near enough to this sun is made.
    pub fn under(
        &self,
        towards: [f32; 3],
        tide_fall: f32,
        worker: Option<&Worker>,
    ) -> Option<Arc<GroundShadow>> {
        let grid = if self.page.is_empty() {
            Grid::of(self.chunks.keys().copied())
        } else {
            Grid::of(self.page.iter().copied())
        }?;
        let now = Of {
            content: self.content,
            grid,
            towards,
            tide_fall,
        };
        let mut kept = self.kept.borrow_mut();
        let (of, made) = kept.current(now, worker, Of::shows, |previous| {
            let chunks = self.chunks.clone();
            let changed: BTreeSet<Piece> = previous.map_or_else(BTreeSet::new, |made| {
                self.changed_at
                    .iter()
                    .filter(|(_, at)| **at > made.of.content)
                    .map(|(piece, _)| *piece)
                    .collect()
            });
            let previous = previous.cloned();
            let device = worker.and_then(Worker::device).cloned();
            move || Arc::new(made_of(&chunks, now, previous, &changed, device.as_ref()))
        })?;
        (worker.is_none() || apart_degrees(of.towards, towards) < SUN_STALE_DEGREES)
            .then(|| Arc::clone(&made.field))
    }
}

/// The field of `now`: the `previous` one edited where `changed` says, if only the chunks differ from it, and made
/// whole otherwise. With a `device` a whole field is staged for its texture.
fn made_of(
    chunks: &BTreeMap<Piece, Chunk>,
    now: Of,
    previous: Option<Arc<Made>>,
    changed: &BTreeSet<Piece>,
    device: Option<&wgpu::Device>,
) -> Made {
    match previous {
        Some(previous)
            if previous.of.grid == now.grid
                && previous.of.towards == now.towards
                && previous.of.tide_fall == now.tide_fall =>
        {
            let mut made = Arc::unwrap_or_clone(previous);
            made.of = now;
            edited(chunks, &mut made, changed);
            made
        }
        _ => {
            let made = whole(chunks, now);
            if let Some(device) = device {
                made.field.stage(device);
            }
            made
        }
    }
}

/// The field made whole, on several threads: each sweeps its own run of lines.
fn whole(chunks: &BTreeMap<Piece, Chunk>, now: Of) -> Made {
    let grid = now.grid;
    let mut heights = vec![f32::NAN; grid.texels()];
    for (piece, chunk) in chunks {
        for (column, row, own_column, own_row) in grid.texels_of(*piece) {
            if let Some(height) = chunk.heights.at(own_column, own_row) {
                heights[row * grid.across + column] = height;
            }
        }
    }
    let mut texels = vec![[NOTHING.to_bits(), second_word(0.0, 0.0, DRY)]; grid.texels()];
    let mut any = false;
    match Sweep::of(&grid, now.towards) {
        Some(sweep) => {
            let lines = sweep.lines(&grid);
            let threads = (crate::parallel::default_threads() / 2).max(1) as i64;
            let each = ((lines.end - lines.start) / threads + 1).max(1);
            let words: Vec<AtomicU64> = (0..grid.texels()).map(|_| AtomicU64::new(0)).collect();
            let (heights_read, words_written) = (&heights, &words);
            any = thread::scope(|scope| {
                let runs: Vec<_> = (lines.start..lines.end)
                    .step_by(each as usize)
                    .map(|first| {
                        // one line more than its own: a texel takes the lines either side of it
                        let run = first..(first + each + 1).min(lines.end);
                        scope.spawn(move || {
                            let mut any = false;
                            swept(
                                &grid,
                                &sweep,
                                heights_read,
                                run,
                                |column, row, top, away, share| {
                                    let index = row * grid.across + column;
                                    any |= top > heights_read[index] + SEEN_FROM;
                                    let second = second_word(away, share, DRY);
                                    words_written[index].store(
                                        u64::from(top.to_bits()) | (u64::from(second) << 32),
                                        Ordering::Relaxed,
                                    );
                                },
                            );
                            any
                        })
                    })
                    .collect();
                runs.into_iter()
                    .map(|run| run.join().expect("a sweep does not panic"))
                    .fold(false, |any, one| any | one)
            });
            for (texel, word) in texels.iter_mut().zip(words) {
                let word = word.into_inner();
                *texel = [word as u32, (word >> 32) as u32];
            }
        }
        None => {
            for (texel, height) in texels.iter_mut().zip(&heights) {
                if !height.is_nan() {
                    texel[0] = height.to_bits();
                }
            }
        }
    }
    for (piece, chunk) in chunks {
        water_into(
            &grid,
            *piece,
            Some(chunk),
            &heights,
            now.tide_fall,
            &mut texels,
        );
    }
    Made {
        of: now,
        field: Arc::new(GroundShadow {
            revision: REVISIONS.fetch_add(1, Ordering::Relaxed),
            grid,
            texels,
            changed: Changed::All,
            any,
            staged: Arc::default(),
        }),
        heights,
    }
}

/// `made` after `pieces` changed: their heights read again, the lines through them swept again, and their
/// water's surface written again; what came out different is what the field says changed.
fn edited(chunks: &BTreeMap<Piece, Chunk>, made: &mut Made, pieces: &BTreeSet<Piece>) {
    let grid = made.field.grid;
    let mut around = Texels::none();
    for piece in pieces {
        let chunk = chunks.get(piece);
        for (column, row, own_column, own_row) in grid.texels_of(*piece) {
            made.heights[row * grid.across + column] = chunk
                .and_then(|chunk| chunk.heights.at(own_column, own_row))
                .unwrap_or(f32::NAN);
            around.grow(column, row);
        }
    }
    let heights = &made.heights;
    let field = Arc::make_mut(&mut made.field);
    // what the worker staged was of the field before
    field.staged = Arc::default();
    let before = field.revision;
    let mut changed = Texels::none();
    let texels = &mut field.texels;
    let mut any = field.any;
    match Sweep::of(&grid, made.of.towards) {
        Some(sweep) => {
            let lines = sweep.lines_through(&grid, around.columns.clone(), around.rows.clone());
            swept(
                &grid,
                &sweep,
                heights,
                lines,
                |column, row, top, away, share| {
                    let index = row * grid.across + column;
                    any |= top > heights[index] + SEEN_FROM;
                    let water = texels[index][1] & 0xffff_0000;
                    let texel = [
                        top.to_bits(),
                        (second_word(away, share, DRY) & 0xffff) | water,
                    ];
                    if texels[index] != texel {
                        texels[index] = texel;
                        changed.grow(column, row);
                    }
                },
            );
        }
        None => {
            for piece in pieces {
                for (column, row, _, _) in grid.texels_of(*piece) {
                    let index = row * grid.across + column;
                    let height = heights[index];
                    let top = if height.is_nan() { NOTHING } else { height }.to_bits();
                    if texels[index][0] != top {
                        texels[index][0] = top;
                        changed.grow(column, row);
                    }
                }
            }
        }
    }
    for piece in pieces {
        let before_water: Vec<u32> = grid
            .texels_of(*piece)
            .map(|(column, row, _, _)| texels[row * grid.across + column][1])
            .collect();
        water_into(
            &grid,
            *piece,
            chunks.get(piece),
            heights,
            made.of.tide_fall,
            texels,
        );
        for ((column, row, _, _), before) in grid.texels_of(*piece).zip(before_water) {
            if texels[row * grid.across + column][1] != before {
                changed.grow(column, row);
            }
        }
    }
    field.any = any;
    field.revision = REVISIONS.fetch_add(1, Ordering::Relaxed);
    field.changed = Changed::Since {
        revision: before,
        texels: changed,
    };
}

/// Writes a chunk's water's surface at the tide into the texels it falls on: the ground and the water over it, or
/// `DRY` where it is dry or the chunk is gone.
fn water_into(
    grid: &Grid,
    piece: Piece,
    chunk: Option<&Chunk>,
    heights: &[f32],
    tide_fall: f32,
    texels: &mut [[u32; 2]],
) {
    for (column, row, own_column, own_row) in grid.texels_of(piece) {
        let index = row * grid.across + column;
        let surface = chunk
            .and_then(|chunk| chunk.water.as_ref())
            .and_then(|water| {
                let depth = water.depth_at_tide(own_column, own_row, tide_fall)?;
                let ground = heights[index];
                (!ground.is_nan()).then_some(ground + depth)
            });
        let word = &mut texels[index][1];
        *word = (*word & 0xffff) | (u32::from(water_bits(surface) as u16) << 16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sun::Light;
    use crate::terrain::Terrain;

    /// A chunk's land with the heights `height` gives at east and north in metres, and nothing else.
    fn land(piece: Piece, height: &impl Fn(f64, f64) -> f64) -> Land {
        let (west, north) = piece.corner();
        Land {
            heights: Arc::new(Ground::from_fn(|column, row| {
                height(west + column as f64, north - row as f64) as f32
            })),
            trees: Arc::from([]),
            landmarks: Arc::from([]),
            props: Arc::from([]),
            water: None,
            plants: None,
            drains: crate::wet_ground::drains_of(None),
            habitat: None,
        }
    }

    /// The chunks of a square of `side` chunks from the origin, under `height`.
    fn lands(side: i32, height: &impl Fn(f64, f64) -> f64) -> Vec<(Piece, Land)> {
        (0..side)
            .flat_map(|row| (0..side).map(move |column| Piece::new(column, row)))
            .map(|piece| (piece, land(piece, height)))
            .collect()
    }

    fn kept(lands: &[(Piece, Land)]) -> (GroundShadows, Terrain) {
        let mut shadows = GroundShadows::default();
        let mut terrain = Terrain::new();
        for (piece, land) in lands {
            shadows.insert(*piece, land);
            terrain.insert(*piece, land);
        }
        (shadows, terrain)
    }

    /// How much of the ground's shadow a point at height `z` takes where the field is `over`, as `fs_ground_shadow`
    /// in `passes.wgsl` takes it with no penumbra: the share of the shadow there, from the lift over the point
    /// (`GROUND_LIFT`, as much of it as the share) over the lift's height again.
    fn taken(over: &Over, z: f64) -> f64 {
        const GROUND_LIFT: f64 = 0.1;
        if over.lit {
            return 0.0;
        }
        let lift = GROUND_LIFT * over.share;
        let under = ((over.top - z - lift) / lift.max(1.0e-6)).clamp(0.0, 1.0);
        under * under * (3.0 - 2.0 * under) * over.share
    }

    /// How far under the ground's shadow's top a point is, by marching from it towards the sun over the mesh's own
    /// surface every 10 cm until the way is over the highest ground: the most that the ground stands over the way
    /// anywhere along it (negative if it is everywhere under the way). The rule, worked out the slow way.
    fn under_the_top_marched(terrain: &Terrain, point: [f64; 3], towards: [f32; 3]) -> f64 {
        let [east, north, up] = towards.map(f64::from);
        let level = east.hypot(north);
        let highest = terrain.highest();
        let mut deepest = f64::NEG_INFINITY;
        let mut along = 0.0;
        loop {
            let at = [
                point[0] + east / level * along,
                point[1] + north / level * along,
                point[2] + up / level * along,
            ];
            if let Some(ground) = terrain.height(at[0], at[1]) {
                deepest = deepest.max(ground - at[2]);
            }
            if at[2] > highest + 0.1 {
                return deepest;
            }
            along += 0.1;
        }
    }

    /// Which of the points of a lattice `spacing` metres apart over `lands`, on the ground and 4 m over it, are in the shadow by the
    /// field and by the march: every point that the march finds clearly in or clearly out of the shadow (more than
    /// `TOLERANCE` metres from its top, and the same 1.5 m to either side across the sun's way, the field's
    /// texels being a metre) must be so by the field. Returns how many points were judged.
    fn the_field_agrees_with_the_march(
        lands: &[(Piece, Land)],
        towards: [f32; 3],
        spacing: f64,
    ) -> usize {
        const TOLERANCE: f64 = 0.4;
        let (shadows, terrain) = kept(lands);
        let field = shadows.under(towards, 0.0, None).expect("there are chunks");
        let level = f64::from(towards[0]).hypot(f64::from(towards[1]));
        let aside = [
            -f64::from(towards[1]) / level,
            f64::from(towards[0]) / level,
        ];
        let mut judged = 0;
        let mut wrong = Vec::new();
        for (piece, _) in lands {
            let (west, north_side) = piece.corner();
            let mut east = west + 3.3;
            while east < west + Piece::SIDE {
                let mut south = 2.9;
                while south < Piece::SIDE {
                    let north = north_side - south;
                    south += spacing;
                    let Some(ground) = terrain.height(east, north) else {
                        continue;
                    };
                    for over in [0.0, 4.0] {
                        let point = [east, north, ground + over];
                        let marched = under_the_top_marched(&terrain, point, towards);
                        if marched.abs() < TOLERANCE {
                            continue;
                        }
                        let clearly = [-1.5, 1.5].into_iter().all(|by| {
                            let beside = [east + aside[0] * by, north + aside[1] * by];
                            terrain
                                .height(beside[0], beside[1])
                                .is_some_and(|ground_beside| {
                                    let lifted = [beside[0], beside[1], ground_beside + over];
                                    let there = under_the_top_marched(&terrain, lifted, towards);
                                    (there > 0.0) == (marched > 0.0)
                                })
                        });
                        if !clearly {
                            continue;
                        }
                        judged += 1;
                        let Over { top, lit, .. } = field.at(east, north);
                        if (!lit && top - point[2] > 0.0) != (marched > 0.0) {
                            wrong.push((point, top - point[2], marched));
                        }
                    }
                }
                east += spacing * 1.09;
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of {judged} points judged otherwise by the field than by the march (point, field, march): {:?}",
            wrong.len(),
            &wrong[..wrong.len().min(8)]
        );
        judged
    }

    /// Plain ground with a sheer-sided block on it: a cliff 60 m high, its face 75 degrees, curving round a
    /// headland whose middle is at 200 m east and 150 m south.
    fn headland(east: f64, north: f64) -> f64 {
        let from_middle = (east - 200.0).hypot(-north - 150.0);
        (60.0 - (from_middle - 90.0) * 3.73).clamp(0.0, 60.0)
    }

    /// Dunes: ridges up to 18 m high, crossing.
    fn dunes(east: f64, north: f64) -> f64 {
        9.0 + 5.0 * (east / 23.0).sin() * (north / 31.0).cos()
            + 4.0 * ((east + 2.0 * north) / 17.0).sin()
    }

    /// The suns of a day, and suns from every side.
    fn suns() -> Vec<[f32; 3]> {
        let mut suns: Vec<[f32; 3]> = [7.0, 9.5, 12.0, 14.0, 17.0, 19.5]
            .into_iter()
            .filter_map(|hour| Light::at(hour).towards)
            .collect();
        for turn in 0..8 {
            let angle = f64::from(turn) * std::f64::consts::FRAC_PI_4 + 0.1;
            let elevation = 20f64.to_radians();
            suns.push([
                (angle.cos() * elevation.cos()) as f32,
                (angle.sin() * elevation.cos()) as f32,
                elevation.sin() as f32,
            ]);
        }
        suns
    }

    #[test]
    fn a_point_is_in_the_ground_s_shadow_when_the_way_to_the_sun_meets_the_ground() {
        for (name, lands) in [
            ("a headland", lands(3, &headland)),
            ("dunes", lands(2, &dunes)),
        ] {
            for towards in suns() {
                let judged = the_field_agrees_with_the_march(&lands, towards, 6.7);
                assert!(judged > 1000, "{name}: only {judged} points judged");
            }
        }
    }

    /// The class of the dots on the downs: a slope that turns from the sun a little takes a little of its shadow,
    /// so the shadow it casts on itself comes on as gradually as the ground turns. A sheet of ground falls away from
    /// a level top, rounding over into its slope over 20 m as the downs' steps do, each line along the sun's way at
    /// a slope of its own, from half the sun's slope to twice it across the sheet; two neighbouring texels whose
    /// ground faces the sun nearly alike (by less than 0.01 in the sine of their turn past the ray) take shares of
    /// the shadow no more than 0.15 apart, at a morning's, an afternoon's and an evening's sun. The shadow is taken
    /// as the pass takes it with no penumbra, as hard as it draws it. (Over a sharp brow the share steps at the brow, as the slope
    /// does: the light of a surface that turns at once changes at once.)
    #[test]
    fn a_slope_takes_its_own_shadow_as_softly_as_it_turns_from_the_sun() {
        const NEARLY_ALIKE: f64 = 0.01;
        const STEP_AT_MOST: f64 = 0.15;
        for hour in [8.0, 17.0, 19.0] {
            let towards = Light::at(hour).towards.unwrap();
            let [east, north, up] = towards.map(f64::from);
            let level = east.hypot(north);
            let slope_of_the_sun = up / level;
            // along: metres away from the sun from the sheet's middle; across: metres to the right of that
            let sheet = move |at_east: f64, at_north: f64| {
                let (east_of, north_of) = (at_east - 128.0, at_north + 128.0);
                let along = -(east_of * east + north_of * north) / level;
                let across = (east_of * north - north_of * east) / level;
                let slope = slope_of_the_sun * (1.25 + 0.75 * (across / 90.0).clamp(-1.0, 1.0));
                const ROUNDING: f64 = 20.0;
                let from_the_top = (along + 60.0).max(0.0);
                let fallen = if from_the_top < ROUNDING {
                    from_the_top * from_the_top / (2.0 * ROUNDING)
                } else {
                    from_the_top - ROUNDING / 2.0
                };
                100.0 - slope * fallen
            };
            let (shadows, terrain) = kept(&lands(2, &sheet));
            let field = shadows.under(towards, 0.0, None).unwrap();
            let facing_and_taken = |at_east: f64, at_north: f64| {
                let ground = terrain.height(at_east, at_north)?;
                let rise = (terrain.height(at_east + east / level, at_north + north / level)?
                    - terrain.height(at_east - east / level, at_north - north / level)?)
                    / 2.0;
                let turn = (rise - slope_of_the_sun) / rise.hypot(1.0) * level / up.hypot(level);
                Some((turn, taken(&field.at(at_east, at_north), ground)))
            };
            let mut judged = 0;
            let mut steps = Vec::new();
            for column in 20..236 {
                for row in 20..236 {
                    let (at_east, at_north) = (f64::from(column), -f64::from(row));
                    let Some((turn, share)) = facing_and_taken(at_east, at_north) else {
                        continue;
                    };
                    for (next_east, next_north) in
                        [(at_east + 1.0, at_north), (at_east, at_north - 1.0)]
                    {
                        let Some((next_turn, next_share)) = facing_and_taken(next_east, next_north)
                        else {
                            continue;
                        };
                        if (turn - next_turn).abs() >= NEARLY_ALIKE {
                            continue;
                        }
                        judged += 1;
                        if (share - next_share).abs() > STEP_AT_MOST {
                            steps.push(([at_east, at_north], turn, share, next_share));
                        }
                    }
                }
            }
            assert!(judged > 50_000, "at {hour}: only {judged} pairs judged");
            assert!(
                steps.is_empty(),
                "at {hour}: {} of {judged} pairs of texels facing the sun alike take shares of the shadow more than {STEP_AT_MOST} apart: {:?}",
                steps.len(),
                &steps[..steps.len().min(5)]
            );
        }
    }

    #[test]
    fn a_wall_s_shadow_is_as_long_as_its_height_over_the_tangent_of_the_sun_s_elevation() {
        // a wall 20 m high along the north south line at 100 m east, the sun in the west at 15 degrees
        let wall = |east: f64, _: f64| {
            if (99.0..=101.0).contains(&east) {
                20.0
            } else {
                0.0
            }
        };
        let (shadows, _) = kept(&lands(2, &wall));
        let elevation = 15f64.to_radians();
        let field = shadows
            .under(
                [-elevation.cos() as f32, 0.0, elevation.sin() as f32],
                0.0,
                None,
            )
            .unwrap();
        let length = 20.0 / elevation.tan();
        for (behind, in_shadow) in [
            (5.0, true),
            (length - 2.0, true),
            (length + 2.0, false),
            (90.0, false),
        ] {
            let Over { top, away, .. } = field.at(101.0 + behind, -60.0);
            assert_eq!(
                top > 0.0,
                in_shadow,
                "{behind} m behind the wall: the top is {top}"
            );
            if in_shadow {
                assert!(
                    (away - behind).abs() < 1.5,
                    "{behind} m behind the wall it says {away}"
                );
            }
        }
        // and in front of it, on the sun's side, there is none
        assert!(field.at(80.0, -60.0).top <= 0.0);
    }

    #[test]
    fn flat_ground_casts_nothing_and_a_sun_overhead_neither() {
        let (shadows, _) = kept(&lands(2, &|_, _| 2.0));
        assert!(!shadows
            .under(Light::at(19.5).towards.unwrap(), 0.0, None)
            .unwrap()
            .any());
        let (shadows, _) = kept(&lands(2, &headland));
        assert!(shadows
            .under(Light::at(19.5).towards.unwrap(), 0.0, None)
            .unwrap()
            .any());
        assert!(!shadows.under([0.0, 0.0, 1.0], 0.0, None).unwrap().any());
    }

    #[test]
    fn a_changed_chunk_makes_the_field_a_whole_sweep_would_and_says_which_texels_changed() {
        let towards = Light::at(17.0).towards.unwrap();
        let before = lands(3, &headland);
        let (mut shadows, _) = kept(&before);
        let old = shadows.under(towards, 0.0, None).unwrap();
        // a hill of 30 m raised in the middle of the south east chunk, none of it on the samples it shares
        let hill = |east: f64, north: f64| {
            headland(east, north).max(30.0 - 0.6 * ((east - 320.0).hypot(-north - 320.0)))
        };
        let piece = Piece::new(2, 2);
        shadows.insert(piece, &land(piece, &hill));
        let edited = shadows.under(towards, 0.0, None).unwrap();
        let mut after = before.clone();
        after[8] = (piece, land(piece, &hill));
        let (whole, _) = kept(&after);
        let whole = whole.under(towards, 0.0, None).unwrap();
        assert_eq!(
            edited.texels, whole.texels,
            "the edit's field is the whole sweep's"
        );
        let changed = edited.changed_since(old.revision()).expect("a part");
        let mut differing = 0;
        for (index, (new, old)) in edited.texels.iter().zip(&old.texels).enumerate() {
            if new != old {
                differing += 1;
                let (column, row) = (index % edited.grid.across, index / edited.grid.across);
                assert!(changed.columns.contains(&column) && changed.rows.contains(&row));
            }
        }
        assert!(differing > 100, "the hill changed {differing} texels");
        // the same chunk again is no change at all
        shadows.insert(piece, &land(piece, &hill));
        assert_eq!(
            shadows.under(towards, 0.0, None).unwrap().revision(),
            edited.revision()
        );
    }

    /// Far off, the ground is drawn with cells of up to 8 m (`terrain::STRIDES`), whose flat triangles cut under a
    /// hill's rounded top or a dike's crest by up to 3 m on the bench's scenarios (by more than the shader's
    /// `GROUND_LIFT` at one in a hundred points on lit ground): where the
    /// march finds the ground and everything 8 m round it in the sun, a point on that coarsest mesh must be lit too
    /// (`ground_at` lights a point whose four texels are lit).
    fn the_far_mesh_is_lit_where_its_ground_is(
        lands: &[(Piece, Land)],
        towards: [f32; 3],
    ) -> usize {
        const CELL: f64 = 8.0;
        let (shadows, terrain) = kept(lands);
        let field = shadows.under(towards, 0.0, None).expect("there are chunks");
        // clearly in the sun: the way to the sun from the ground passes 0.4 m clear of the ground from a metre on (at
        // the point itself the ground meets the way by definition)
        let level = f64::from(towards[0]).hypot(f64::from(towards[1]));
        let lit_by_march = |east: f64, north: f64| {
            terrain.height(east, north).is_some_and(|ground| {
                let on = [
                    east + f64::from(towards[0]) / level,
                    north + f64::from(towards[1]) / level,
                ];
                let way = ground + f64::from(towards[2]) / level;
                under_the_top_marched(&terrain, [on[0], on[1], way], towards) < -0.4
            })
        };
        let mut judged = 0;
        let mut wrong = Vec::new();
        for (piece, _) in lands {
            let (west, north_side) = piece.corner();
            for column in 0..8 {
                for row in 0..8 {
                    // a cell of the coarsest mesh, and a point inside it off its corners
                    let cell_west = west + CELL * f64::from(column);
                    let cell_north = north_side - CELL * f64::from(row);
                    let corners = [(0.0, 0.0), (CELL, 0.0), (0.0, CELL), (CELL, CELL)]
                        .map(|(east, south)| terrain.height(cell_west + east, cell_north - south));
                    let [Some(north_west), Some(north_east), Some(south_west), Some(south_east)] =
                        corners
                    else {
                        continue;
                    };
                    let (along, over) = (0.43, 0.57);
                    let (east, north) = (cell_west + CELL * along, cell_north - CELL * over);
                    let corners_lit = [
                        (0.0, 0.0),
                        (CELL, 0.0),
                        (0.0, CELL),
                        (CELL, CELL),
                        (along * CELL, over * CELL),
                    ]
                    .into_iter()
                    .all(|(east, south)| lit_by_march(cell_west + east, cell_north - south));
                    if !corners_lit {
                        continue;
                    }
                    judged += 1;
                    let mesh = (north_west * (1.0 - along) + north_east * along) * (1.0 - over)
                        + (south_west * (1.0 - along) + south_east * along) * over;
                    let over = field.at(east, north);
                    if taken(&over, mesh) > 0.0 {
                        wrong.push(([east, north, mesh], over.top - mesh, over.share));
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of {judged} points on the far mesh by lit ground are in a shadow: {:?}",
            wrong.len(),
            &wrong[..wrong.len().min(5)]
        );
        judged
    }

    /// The same rule on the ground of every scenario of the bench that has relief, laid out by the generator, by
    /// a morning's sun and an evening's: a cliff, dunes, a dike, a slufter's banks.
    #[test]
    #[ignore = "lays out every scenario of the bench: about a minute, with the pictures (`--include-ignored`)"]
    fn on_every_scenario_with_relief_a_point_is_in_the_ground_s_shadow_when_the_way_to_the_sun_meets_the_ground(
    ) {
        use crate::bench::scenario::{load_all, Scene};
        let mut with_relief = 0;
        let mut on_far_meshes = 0;
        for scenario in load_all(&crate::bench::scenarios_directory()).unwrap() {
            let Scene::Tiles { map, seed } = &scenario.scene else {
                continue;
            };
            let map = atrium_tiles::TileMap::parse(map).unwrap();
            let pieces = atrium_tiles::Layout::new(&map, *seed).pieces();
            let lands: Vec<(Piece, Land)> = pieces
                .fingerprints()
                .filter_map(|(piece, _)| Some((piece, Land::of(&pieces, piece)?)))
                .collect();
            let (shadows, _) = kept(&lands);
            let evening = Light::at(19.0).towards.unwrap();
            if !shadows
                .under(evening, 0.0, None)
                .is_some_and(|field| field.any())
            {
                continue;
            }
            with_relief += 1;
            for hour in [8.0, 19.0] {
                let towards = Light::at(hour).towards.unwrap();
                the_field_agrees_with_the_march(&lands, towards, 11.3);
                on_far_meshes += the_far_mesh_is_lit_where_its_ground_is(&lands, towards);
            }
        }
        assert!(with_relief >= 5, "only {with_relief} scenarios have relief");
        assert!(
            on_far_meshes > 1000,
            "only {on_far_meshes} points on far meshes judged"
        );
    }
}
