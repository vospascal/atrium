//! The ground the fog lies on: the ground and the water's surface smoothed over some tens of metres, the water's
//! surface as it is, and how much the cold air collects there, one texel every `CELL` metres over the map. Fog is
//! measured from the smoothed height, so it is deeper in hollows and over ditches, and a dike or a dune's top
//! stands out of a shallow one.
//!
//! Made only when there is a fog or a haze to draw: when a frame first needs it, and again after a chunk or the
//! tide (by `TIDE_STEP`) has changed, never once a frame, and in a window off the frame's thread (`derived.rs`), the
//! field made before staying until the new one is ready. A chunk's own cells are kept, so a change redoes one
//! chunk's and then joins and smooths the whole field: 0.7 ms for a map of 9 chunks and 1.8 ms for one
//! of 17, all of them new (M-series, other work running).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use atrium_tiles::Piece;

use crate::derived::{Derived, Worker};
use crate::ground::Ground;
use crate::land::Land;
use crate::water_field::WaterField;

/// The metres a cell of the field stands for; twice that, and so on, where the map is wider than `MOST_ACROSS`
/// cells.
const CELL: usize = 4;
const MOST_ACROSS: usize = 1024;
/// How far either way a cell of the smoothed ground is the mean of, in metres, and how many times that mean is
/// taken: twice gives a weight that falls off in a straight line to nothing at twice the reach.
const SMOOTHED_REACH: usize = 24;
const SMOOTHED_TIMES: usize = 2;
/// The water's surface where there is no water: far under any ground, and still a number the texture holds.
const DRY: f32 = -1000.0;
/// A cell this far in metres under the smoothed ground, and any with water in it, is where the cold air collects
/// wholly: a fog is densest there. By eye.
const LOWEST: f32 = 0.6;
/// The tide is taken in steps of this many metres: a smaller change moves no fog.
const TIDE_STEP: f32 = 0.25;

/// The cells along a chunk's side.
const CELLS: usize = Piece::SIDE as usize / CELL;

/// A chunk's own cells.
#[derive(Debug, Clone)]
struct Own {
    /// The mean height of the ground, or of the water's surface where it is wet; NaN where there is no map.
    ground: Vec<f32>,
    /// The highest water's surface, `DRY` where there is none.
    water: Vec<f32>,
    sea: Vec<bool>,
}

#[derive(Debug, Clone)]
struct Chunk {
    heights: Arc<Ground>,
    water: Option<Arc<WaterField>>,
}

impl Chunk {
    fn own(&self, tide_fall: f32) -> Own {
        let mut own = Own {
            ground: vec![f32::NAN; CELLS * CELLS],
            water: vec![DRY; CELLS * CELLS],
            sea: vec![false; CELLS * CELLS],
        };
        for cell_row in 0..CELLS {
            for cell_column in 0..CELLS {
                let index = cell_row * CELLS + cell_column;
                let (mut sum, mut count) = (0.0, 0);
                for row in cell_row * CELL..(cell_row + 1) * CELL {
                    for column in cell_column * CELL..(cell_column + 1) * CELL {
                        let Some(height) = self.heights.at(column, row) else {
                            continue;
                        };
                        let water = self.water.as_ref().and_then(|water| {
                            let depth = water.depth_at_tide(column, row, tide_fall)?;
                            // the sea's share is in the wetness, which is 1 and more
                            let sea = water.at(column, row)[3] >= 1.5;
                            Some((height + depth, sea))
                        });
                        let top = match water {
                            Some((surface, sea)) => {
                                own.water[index] = own.water[index].max(surface);
                                own.sea[index] |= sea;
                                surface
                            }
                            None => height,
                        };
                        sum += top;
                        count += 1;
                    }
                }
                if count > 0 {
                    own.ground[index] = sum / count as f32;
                }
            }
        }
        own
    }
}

/// The field: its cells, row by row from the north, each the smoothed ground, the water's surface, how much the
/// cold air collects there (0 to 1) and nothing.
#[derive(Debug, PartialEq)]
pub struct FogField {
    revision: u64,
    west: f64,
    north: f64,
    cell: f64,
    across: usize,
    down: usize,
    texels: Vec<[f32; 4]>,
    /// The same in 16 bit floats, as the texture has them: it is read between its texels.
    halves: Vec<[u16; 4]>,
    /// The middle of its coast (east, north), where there is sea and land.
    coast: Option<[f32; 2]>,
}

impl FogField {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn size(&self) -> (u32, u32) {
        (self.across as u32, self.down as u32)
    }

    /// The west and north of the middle of its first cell, and a cell's size.
    pub fn place(&self) -> [f32; 3] {
        [
            (self.west + 0.5 * self.cell) as f32,
            (self.north - 0.5 * self.cell) as f32,
            self.cell as f32,
        ]
    }

    /// The middle of the coast (east, north), which the front of a bank off the sea is measured from; `None` with
    /// no coast.
    pub fn coast(&self) -> Option<[f32; 2]> {
        self.coast
    }

    /// The smoothed ground at (east, north), the nearest cell's.
    pub fn ground_at(&self, east: f64, north: f64) -> f32 {
        let along =
            |way: f64, cells: usize| ((way / self.cell) as isize).clamp(0, cells as isize - 1);
        let column = along(east - self.west, self.across);
        let row = along(self.north - north, self.down);
        self.texels[row as usize * self.across + column as usize][0]
    }

    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.halves)
    }
}

/// What a field is of: the revision of the chunks, and the tide in steps of `TIDE_STEP`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Of {
    content: u64,
    tide: i32,
}

/// The field made last, and the chunks' own cells it was joined from, each with the revision it is of.
#[derive(Debug, Clone)]
struct Made {
    tide: i32,
    own: BTreeMap<Piece, (u64, Arc<Own>)>,
    field: Arc<FogField>,
}

/// The fog's ground of the chunks that are shown.
#[derive(Debug, Default)]
pub struct FogGrounds {
    /// Each chunk with the revision it came at.
    chunks: BTreeMap<Piece, (u64, Chunk)>,
    content: u64,
    kept: RefCell<Derived<Of, Option<Arc<Made>>>>,
}

impl FogGrounds {
    pub fn insert(&mut self, piece: Piece, land: &Land) {
        self.content += 1;
        let chunk = Chunk {
            heights: Arc::clone(&land.heights),
            water: land.water.clone(),
        };
        self.chunks.insert(piece, (self.content, chunk));
    }

    pub fn remove(&mut self, piece: Piece) {
        if self.chunks.remove(&piece).is_some() {
            self.content += 1;
        }
    }

    /// The field with the sea `tide_fall` metres below high water, or `None` before any chunk has arrived or,
    /// with a `worker`, before the first is made.
    pub fn under(&self, tide_fall: f32, worker: Option<&Worker>) -> Option<Arc<FogField>> {
        let now = Of {
            content: self.content,
            tide: (tide_fall / TIDE_STEP).round() as i32,
        };
        let mut kept = self.kept.borrow_mut();
        let (_, made) = kept.current(
            now,
            worker,
            |held, now| held != now,
            |previous| {
                let chunks = self.chunks.clone();
                let previous = previous.cloned().flatten();
                move || made_of(&chunks, now.tide, previous.as_deref())
            },
        )?;
        made.as_ref().map(|made| Arc::clone(&made.field))
    }
}

/// The field of `chunks` at `tide`, taking from the `previous` one the own cells of the chunks that have not
/// changed, or `None` with no chunk.
fn made_of(
    chunks: &BTreeMap<Piece, (u64, Chunk)>,
    tide: i32,
    previous: Option<&Made>,
) -> Option<Arc<Made>> {
    let own: BTreeMap<Piece, (u64, Arc<Own>)> = chunks
        .iter()
        .map(|(piece, (revision, chunk))| {
            let held = previous
                .filter(|made| made.tide == tide)
                .and_then(|made| made.own.get(piece))
                .filter(|(of, _)| of == revision);
            let own = held.map_or_else(
                || Arc::new(chunk.own(tide as f32 * TIDE_STEP)),
                |(_, own)| Arc::clone(own),
            );
            (*piece, (*revision, own))
        })
        .collect();
    let field = Arc::new(joined(&own)?);
    Some(Arc::new(Made { tide, own, field }))
}

fn joined(chunks: &BTreeMap<Piece, (u64, Arc<Own>)>) -> Option<FogField> {
    let columns = chunks.keys().copied().map(Piece::column);
    let rows = chunks.keys().copied().map(Piece::row);
    let first = Piece::new(columns.clone().min()?, rows.clone().min()?);
    let wide = (columns.max()? - first.column() + 1) as usize * CELLS;
    let high = (rows.max()? - first.row() + 1) as usize * CELLS;
    let mut coarser = 1;
    while wide.max(high).div_ceil(coarser) > MOST_ACROSS {
        coarser *= 2;
    }
    let (across, down) = (wide.div_ceil(coarser), high.div_ceil(coarser));
    let cells = across * down;
    let (mut sum, mut count) = (vec![0.0f32; cells], vec![0.0f32; cells]);
    let mut water = vec![DRY; cells];
    let mut sea = vec![false; cells];
    for (piece, (_, own)) in chunks {
        let column_from = (piece.column() - first.column()) as usize * CELLS;
        let row_from = (piece.row() - first.row()) as usize * CELLS;
        for row in 0..CELLS {
            for column in 0..CELLS {
                let at = row * CELLS + column;
                let index = (row_from + row) / coarser * across + (column_from + column) / coarser;
                if !own.ground[at].is_nan() {
                    sum[index] += own.ground[at];
                    count[index] += 1.0;
                }
                water[index] = water[index].max(own.water[at]);
                sea[index] |= own.sea[at];
            }
        }
    }
    let cell = (CELL * coarser) as f32;
    // each cell's own height before the smoothing: what lies under the ground round it
    let own_height: Vec<Option<f32>> = sum
        .iter()
        .zip(&count)
        .map(|(sum, count)| (*count > 0.0).then(|| sum / count))
        .collect();
    let reach = (SMOOTHED_REACH as f32 / cell).round().max(1.0) as usize;
    // the sums and counts of what there is, each smoothed, so that the map's rim is the mean of what is inside it
    for _ in 0..SMOOTHED_TIMES {
        for values in [&mut sum, &mut count] {
            box_sums(values, across, down, reach);
        }
    }
    let wet: Vec<bool> = water.iter().map(|surface| *surface > DRY).collect();
    let water = widened(&water, across);
    let texels: Vec<[f32; 4]> = (0..cells)
        .map(|index| {
            let ground = if count[index] > 0.0 {
                sum[index] / count[index]
            } else {
                0.0
            };
            let low =
                own_height[index].map_or(0.0, |own| ((ground - own) / LOWEST).clamp(0.0, 1.0));
            let collects = if wet[index] { 1.0 } else { low };
            [ground, water[index], collects, 0.0]
        })
        .collect();
    let (west, north) = first.corner();
    let coast = middle_of_coast(&sea, &own_height, across).map(|[column, row]| {
        [
            (west + f64::from(column + 0.5) * f64::from(cell)) as f32,
            (north - f64::from(row + 0.5) * f64::from(cell)) as f32,
        ]
    });
    static REVISIONS: AtomicU64 = AtomicU64::new(1);
    Some(FogField {
        revision: REVISIONS.fetch_add(1, Ordering::Relaxed),
        west,
        north,
        cell: f64::from(cell),
        across,
        down,
        halves: texels.iter().map(|texel| texel.map(half)).collect(),
        texels,
        coast,
    })
}

/// Each cell's water the highest of it and the eight round it, so that a surface read between a cell of water and
/// a dry one at the shore is still the water's.
fn widened(water: &[f32], across: usize) -> Vec<f32> {
    let down = water.len() / across;
    (0..water.len())
        .map(|index| {
            let (column, row) = (index % across, index / across);
            (row.saturating_sub(1)..(row + 2).min(down))
                .flat_map(|row| {
                    (column.saturating_sub(1)..(column + 2).min(across))
                        .map(move |column| water[row * across + column])
                })
                .fold(DRY, f32::max)
        })
        .collect()
}

/// A number as a 16 bit float (cut off, not rounded; too small is nought, too large the largest).
fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let power = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    if power <= 0 {
        sign
    } else if power >= 31 {
        sign | 0x7bff
    } else {
        sign | ((power as u16) << 10) | ((bits >> 13) & 0x3ff) as u16
    }
}

/// Each value replaced by the sum of those within `reach` of it along its row, then along its column.
fn box_sums(values: &mut [f32], across: usize, down: usize, reach: usize) {
    let mut line = Vec::new();
    let mut run = |values: &mut [f32], start: usize, step: usize, length: usize| {
        line.clear();
        let mut total = 0.0f64;
        line.push(total);
        for index in 0..length {
            total += f64::from(values[start + index * step]);
            line.push(total);
        }
        for index in 0..length {
            let to = (index + reach + 1).min(length);
            let from = index.saturating_sub(reach);
            values[start + index * step] = (line[to] - line[from]) as f32;
        }
    };
    for row in 0..down {
        run(values, row * across, 1, across);
    }
    for column in 0..across {
        run(values, column, across, down);
    }
}

/// The mean column and row of the sea's cells that have land beside them.
fn middle_of_coast(sea: &[bool], height: &[Option<f32>], across: usize) -> Option<[f32; 2]> {
    let land = |index: usize| height.get(index).is_some_and(Option::is_some) && !sea[index];
    let (mut columns, mut rows, mut count) = (0.0, 0.0, 0.0);
    for index in (0..sea.len()).filter(|index| sea[*index]) {
        let column = index % across;
        let beside = column > 0 && land(index - 1)
            || column + 1 < across && land(index + 1)
            || index >= across && land(index - across)
            || land(index + across);
        if beside {
            columns += column as f32;
            rows += (index / across) as f32;
            count += 1.0;
        }
    }
    (count > 0.0).then(|| [columns / count, rows / count])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land(height: impl Fn(usize, usize) -> f32) -> Land {
        Land {
            heights: Arc::new(Ground::from_fn(height)),
            trees: Arc::from([]),
            landmarks: Arc::from([]),
            props: Arc::from([]),
            water: None,
            plants: None,
            habitat: None,
            drains: crate::wet_ground::drains_of(None),
        }
    }

    #[test]
    fn a_dike_stands_over_the_smoothed_ground_and_a_ditch_under_it() {
        let mut grounds = FogGrounds::default();
        // a polder at 0 with a dike 4 m high and 12 m wide at column 40 and a ditch 1.5 m deep at column 90
        grounds.insert(
            Piece::new(0, 0),
            &land(|column, _| match column {
                34..46 => 4.0,
                88..92 => -1.5,
                _ => 0.0,
            }),
        );
        let field = grounds.under(0.0, None).unwrap();
        assert_eq!(field.size(), (32, 32));
        let smoothed = |column: usize| field.texels[16 * 32 + column / CELL][0];
        assert!(4.0 - smoothed(40) > 3.0, "{}", smoothed(40));
        assert!(-1.5 - smoothed(90) < -1.0, "{}", smoothed(90));
        assert!(smoothed(4).abs() < 1.0);
        let collects = |column: usize| field.texels[16 * 32 + column / CELL][2];
        assert_eq!(collects(90), 1.0);
        assert_eq!(collects(40), 0.0);
        assert!(field.coast().is_none());
        assert_eq!(
            grounds.under(0.1, None).unwrap().revision(),
            field.revision()
        );
    }

    #[test]
    fn a_16_bit_float_holds_what_the_field_has_in_it() {
        assert_eq!(half(0.0), 0);
        assert_eq!(half(1.0), 0x3c00);
        assert_eq!(half(-2.0), 0xc000);
        assert_eq!(half(1.0e9), 0x7bff);
    }

    #[test]
    fn the_coast_s_middle_is_between_the_land_and_the_sea() {
        // land in the west two columns of a 4 by 3 field, sea in the east two
        let sea: Vec<bool> = (0..12).map(|index| index % 4 >= 2).collect();
        let height: Vec<Option<f32>> = vec![Some(0.0); 12];
        assert_eq!(middle_of_coast(&sea, &height, 4), Some([2.0, 1.0]));
        assert_eq!(middle_of_coast(&[true; 12], &height, 4), None);
    }
}
