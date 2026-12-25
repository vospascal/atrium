//! The ground the fog lies on: the ground and the water's surface smoothed over some tens of metres, the water's
//! surface as it is, and how far each place is from the sea, one texel every `CELL` metres over the map. Fog is
//! measured from the smoothed height, so it is deeper in hollows and over ditches, and a dike or a dune's top
//! stands out of a shallow one.
//!
//! Made only when there is a fog or a haze to draw: when a frame first needs it, and again after a chunk or the
//! tide (by `TIDE_STEP`) has changed, never once a frame. A chunk's own cells are kept, so a change redoes one
//! chunk's and then joins, smooths and measures the whole field: 0.7 ms for a map of 9 chunks and 1.8 ms for one
//! of 17, all of them new (M-series, other work running).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use atrium_tiles::Piece;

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
/// The water's surface where there is no water (far under any ground, and still a number the texture holds), and
/// the distance to a sea that is not there (the most it holds).
const DRY: f32 = -1000.0;
const NO_SEA: f32 = 60_000.0;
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

/// The field: its cells, row by row from the north, each the smoothed ground, the water's surface, the metres to
/// the sea and nothing.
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
    sea: bool,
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

    /// Whether there is any sea on the map.
    pub fn has_sea(&self) -> bool {
        self.sea
    }

    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.halves)
    }
}

#[derive(Debug, Default)]
struct Kept {
    /// The chunks' own cells, at the tide of `made`.
    own: BTreeMap<Piece, Own>,
    made: Option<(i32, Arc<FogField>)>,
}

/// The fog's ground of the chunks that are shown.
#[derive(Debug, Default)]
pub struct FogGrounds {
    chunks: BTreeMap<Piece, Chunk>,
    kept: RefCell<Kept>,
}

impl FogGrounds {
    pub fn insert(&mut self, piece: Piece, land: &Land) {
        self.chunks.insert(
            piece,
            Chunk {
                heights: Arc::clone(&land.heights),
                water: land.water.clone(),
            },
        );
        let kept = self.kept.get_mut();
        kept.own.remove(&piece);
        kept.made = None;
    }

    pub fn remove(&mut self, piece: Piece) {
        if self.chunks.remove(&piece).is_some() {
            let kept = self.kept.get_mut();
            kept.own.remove(&piece);
            kept.made = None;
        }
    }

    /// The field with the sea `tide_fall` metres below high water, or `None` before any chunk has arrived.
    pub fn under(&self, tide_fall: f32) -> Option<Arc<FogField>> {
        let tide = (tide_fall / TIDE_STEP).round() as i32;
        let mut kept = self.kept.borrow_mut();
        if let Some((held, field)) = &kept.made {
            if *held == tide {
                return Some(Arc::clone(field));
            }
            kept.own.clear();
        }
        for (piece, chunk) in &self.chunks {
            kept.own
                .entry(*piece)
                .or_insert_with(|| chunk.own(tide as f32 * TIDE_STEP));
        }
        let field = Arc::new(joined(&kept.own)?);
        kept.made = Some((tide, Arc::clone(&field)));
        Some(field)
    }
}

fn joined(chunks: &BTreeMap<Piece, Own>) -> Option<FogField> {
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
    let mut to_sea = vec![NO_SEA; cells];
    for (piece, own) in chunks {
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
                if own.sea[at] {
                    to_sea[index] = 0.0;
                }
            }
        }
    }
    let cell = (CELL * coarser) as f32;
    let sea = to_sea.contains(&0.0);
    measure_to_sea(&mut to_sea, across, cell);
    let reach = (SMOOTHED_REACH as f32 / cell).round().max(1.0) as usize;
    // the sums and counts of what there is, each smoothed, so that the map's rim is the mean of what is inside it
    for _ in 0..SMOOTHED_TIMES {
        for values in [&mut sum, &mut count] {
            box_sums(values, across, down, reach);
        }
    }
    let water = widened(&water, across);
    let texels: Vec<[f32; 4]> = (0..cells)
        .map(|index| {
            let ground = if count[index] > 0.0 {
                sum[index] / count[index]
            } else {
                0.0
            };
            [ground, water[index], to_sea[index], 0.0]
        })
        .collect();
    let (west, north) = first.corner();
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
        sea,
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

/// The distance of every cell to the nearest of those that are nought, in metres, by the two sweeps of a
/// chamfer (a straight step `cell`, a slanted one 1.414 of it).
fn measure_to_sea(away: &mut [f32], across: usize, cell: f32) {
    let down = away.len() / across;
    let slanted = cell * std::f32::consts::SQRT_2;
    for backwards in [false, true] {
        for index in 0..away.len() {
            let index = if backwards {
                away.len() - 1 - index
            } else {
                index
            };
            let (column, row) = ((index % across) as isize, (index / across) as isize);
            let way: isize = if backwards { 1 } else { -1 };
            for (east, south, step) in [
                (way, 0, cell),
                (0, way, cell),
                (way, way, slanted),
                (-way, way, slanted),
            ] {
                let (column, row) = (column + east, row + south);
                if (0..across as isize).contains(&column) && (0..down as isize).contains(&row) {
                    let other = away[row as usize * across + column as usize] + step;
                    away[index] = away[index].min(other);
                }
            }
        }
    }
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
        let field = grounds.under(0.0).unwrap();
        assert_eq!(field.size(), (32, 32));
        let smoothed = |column: usize| field.texels[16 * 32 + column / CELL][0];
        assert!(4.0 - smoothed(40) > 3.0, "{}", smoothed(40));
        assert!(-1.5 - smoothed(90) < -1.0, "{}", smoothed(90));
        assert!(smoothed(4).abs() < 1.0);
        assert!(!field.has_sea());
        assert_eq!(grounds.under(0.1).unwrap().revision(), field.revision());
    }

    #[test]
    fn a_16_bit_float_holds_what_the_field_has_in_it() {
        assert_eq!(half(0.0), 0);
        assert_eq!(half(1.0), 0x3c00);
        assert_eq!(half(-2.0), 0xc000);
        assert_eq!(half(NO_SEA), 0x7b53);
        assert_eq!(half(1.0e9), 0x7bff);
    }

    #[test]
    fn a_way_to_the_sea_is_measured_across_the_cells() {
        let mut away = vec![NO_SEA; 25];
        away[0] = 0.0;
        measure_to_sea(&mut away, 5, 4.0);
        assert_eq!(away[4], 16.0);
        assert!((away[24] - 16.0 * std::f32::consts::SQRT_2).abs() < 1e-3);
    }
}
