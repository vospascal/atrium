//! The ground the fog lies on: the ground and the water's surface smoothed over some tens of metres, the water's
//! surface as it is, and how low and wet the ground is there, one texel every `CELL` metres over the map. Fog is
//! measured from the smoothed height, so it is deeper in hollows and over ditches, and a dike or a dune's top
//! stands out of a shallow one; and it is denser and deeper the lower and wetter the ground (`fog::on`).
//!
//! Made only when there is a fog or a haze to draw: when a frame first needs it, and again after a chunk or the
//! tide (by `TIDE_STEP`) has changed, never once a frame, and in a window off the frame's thread (`derived.rs`), the
//! field made before staying until the new one is ready. A chunk's own cells are kept, so a change redoes one
//! chunk's and then joins and smooths the whole field: 1.1 ms for a map of 9 chunks and 2.5 ms for one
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
use crate::wet_ground::{Drains, ALONG as SOILS};

/// The metres a cell of the field stands for; twice that, and so on, where the map is wider than `MOST_ACROSS`
/// cells.
const CELL: usize = 4;
const MOST_ACROSS: usize = 1024;
/// How far either way a cell of the smoothed ground is the mean of, in metres.
const SMOOTHED_REACH: usize = 24;
/// A mean is taken so many times: twice gives a weight that falls off in a straight line to nothing at twice the
/// reach.
const SMOOTHED_TIMES: usize = 2;
/// How many times what stands over that mean is first cut down to it: a dike of 4 m, cut twice, lifts the ground at
/// its foot by centimetres.
const RIDGES_CUT: usize = 2;
/// The water's surface where there is no water: far under any ground, and still a number the texture holds.
const DRY: f32 = -1000.0;
/// A cell this far in metres under the smoothed ground, and any with water in it, is where the cold air collects
/// wholly: a fog is densest there. By eye.
const LOWEST: f32 = 0.6;
/// Ground that takes this many mm of rain an hour, a pasture's clay, is ordinary: a half of the wettest there is, and
/// what drains faster the drier. Half a pasture and full a bog is by eye.
const ORDINARY_DRAINS: f32 = 7.0;
/// How far over its banks the cold air of a ditch or a pond spills, in cells, and over how many cells either way it
/// goes over into the fog beside it; and the same of one soil into the next, whose own cells are 16 m. By eye.
const SPILLS: usize = 1;
const LOW_REACH: usize = 1;
const SOIL_REACH: usize = 2;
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
    /// How wet the soil is that the ground's kind has: a half on a pasture.
    wet: Vec<f32>,
}

#[derive(Debug, Clone)]
struct Chunk {
    heights: Arc<Ground>,
    water: Option<Arc<WaterField>>,
    drains: Drains,
}

/// How wet the soil is of ground that takes `drains` mm of rain an hour, 0 to 1.
fn wet_soil(drains: f32) -> f32 {
    ORDINARY_DRAINS / (ORDINARY_DRAINS + drains)
}

impl Chunk {
    fn own(&self, tide_fall: f32) -> Own {
        let mut own = Own {
            ground: vec![f32::NAN; CELLS * CELLS],
            water: vec![DRY; CELLS * CELLS],
            sea: vec![false; CELLS * CELLS],
            wet: vec![0.0; CELLS * CELLS],
        };
        let soils = CELLS / SOILS;
        for cell_row in 0..CELLS {
            for cell_column in 0..CELLS {
                let index = cell_row * CELLS + cell_column;
                own.wet[index] =
                    wet_soil(self.drains[cell_row / soils * SOILS + cell_column / soils]);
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

/// The field: its cells, row by row from the north, each the smoothed ground, the water's surface, how low and wet the
/// ground is there (0 to 1, a half on a pasture) and nothing.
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

    /// The smoothed ground at (east, north) and how low and wet it is, between the cells as the texture is read, so
    /// that neither jumps under someone who walks.
    pub fn under_the_eye(&self, east: f64, north: f64) -> [f32; 2] {
        let [first_east, first_north, _] = self.place().map(f64::from);
        let along = |way: f64, cells: usize| {
            let place = (way / self.cell).clamp(0.0, (cells - 1) as f64);
            let first = (place as usize).min(cells.saturating_sub(2));
            (
                first,
                (first + 1).min(cells - 1),
                (place - first as f64) as f32,
            )
        };
        let (west, right, over) = along(east - first_east, self.across);
        let (top, bottom, down) = along(first_north - north, self.down);
        [0, 2].map(|channel| {
            let row = |row: usize| {
                let at = |column: usize| self.texels[row * self.across + column][channel];
                at(west) + (at(right) - at(west)) * over
            };
            row(top) + (row(bottom) - row(top)) * down
        })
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
            drains: Arc::clone(&land.drains),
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
    let mut soil = vec![0.0f32; cells];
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
                    soil[index] += own.wet[at];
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
    smoothed(&mut soil, &count, across, down, SOIL_REACH);
    // a ridge no wider than the reach is first cut down to the mean round it, or a dike would make a hollow of the
    // field at its foot
    for _ in 0..RIDGES_CUT {
        let uncut = sum.clone();
        smoothed(&mut sum, &count, across, down, reach);
        for ((mean, uncut), count) in sum.iter_mut().zip(uncut).zip(&count) {
            *mean = uncut.min(*mean * count);
        }
    }
    smoothed(&mut sum, &count, across, down, reach);
    // where the cold air collects, over its banks and softly into what lies beside it
    let mut low: Vec<f32> = (0..cells)
        .map(|index| match own_height[index] {
            Some(_) if water[index] > DRY => 1.0,
            Some(own) => ((sum[index] - own) / LOWEST).clamp(0.0, 1.0),
            None => 0.0,
        })
        .collect();
    for _ in 0..SPILLS {
        low = widened(&low, across);
    }
    for (low, count) in low.iter_mut().zip(&count) {
        *low *= count;
    }
    smoothed(&mut low, &count, across, down, LOW_REACH);
    let water = widened(&water, across);
    let texels: Vec<[f32; 4]> = (0..cells)
        .map(|index| {
            let wet = soil[index] + (1.0 - soil[index]) * low[index];
            [sum[index], water[index], wet, 0.0]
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

/// `values`, each the sum over a cell of what is `counted` there, as their means over the cells within `reach`,
/// `SMOOTHED_TIMES` over: what there is and its count are each summed, so that the map's rim is the mean of what is
/// inside it. Nought where nothing is.
fn smoothed(values: &mut [f32], counted: &[f32], across: usize, down: usize, reach: usize) {
    let mut count = counted.to_vec();
    for _ in 0..SMOOTHED_TIMES {
        box_sums(values, across, down, reach);
        box_sums(&mut count, across, down, reach);
    }
    for (value, count) in values.iter_mut().zip(count) {
        *value = if count > 0.0 { *value / count } else { 0.0 };
    }
}

/// Each cell the greatest of it and the eight round it: of the water, so that a surface read between a cell of water
/// and a dry one at the shore is still the water's.
fn widened(values: &[f32], across: usize) -> Vec<f32> {
    let down = values.len() / across;
    (0..values.len())
        .map(|index| {
            let (column, row) = (index % across, index / across);
            (row.saturating_sub(1)..(row + 2).min(down))
                .flat_map(|row| {
                    (column.saturating_sub(1)..(column + 2).min(across))
                        .map(move |column| values[row * across + column])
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
        let low = |column: usize| field.texels[16 * 32 + column / CELL][2];
        // the ditch, the dike and the field far from both
        assert!(low(90) > 0.85, "{}", low(90));
        for column in (0..32).chain([40]) {
            assert!((low(column) - 0.5).abs() < 0.1, "{}", low(column));
        }
        // and softly from one to the other: no step from a cell to the next of more than a fifth
        let steps = (1..32).map(|cell| (low(cell * CELL) - low((cell - 1) * CELL)).abs());
        assert!(steps.fold(0.0, f32::max) < 0.2);
        // the eye reads the cells and between them: over the middle of the ditch's cell, and half way to the next
        let [west, north, cell] = field.place().map(f64::from);
        let read = |cells: f64| field.under_the_eye(west + cells * cell, north - 16.0 * cell);
        assert!(
            (read(22.0)[1] - low(88)).abs() < 1e-6 && (read(22.0)[0] - smoothed(88)).abs() < 1e-6
        );
        assert!((read(22.5)[1] - 0.5 * (low(88) + low(92))).abs() < 1e-6);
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
