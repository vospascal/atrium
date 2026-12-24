//! The two tiling pictures the storm's sea is read from (`storm.wgsl`), worked out once at the start: the water's
//! short waves and the pattern of its foam. A texture read costs a small part of the noise it replaces, and its
//! smaller copies (mipmaps) keep far water from glittering.
//!
//! `waves`: the slope of a short crested sea running to +x, in x and y, and in z how high it stands, each as
//! 0 to 1 about one half. Waves of many lengths and ways cross in it, so its crests are short and come in groups.
//!
//! `foam`: in x the order in which foam leaves a place as it thins (a threshold: the foam covers where it is below
//! the amount there is, and it is spread evenly over 0 to 1, so an amount of 0.3 covers 0.3 of the surface), with
//! holes of many sizes and strands thick and thin. In y and z two smooth noises, also spread evenly.

use std::f64::consts::TAU;

/// The waves' picture is this many texels square, and the foam's.
pub const WAVES_ACROSS: usize = 256;
pub const FOAM_ACROSS: usize = 512;
/// What of a slope's standard deviations the bytes hold.
const SLOPE_HELD: f64 = 3.0;

/// A square RGBA picture that tiles, and its smaller copies down to one texel.
pub struct Tile {
    pub across: usize,
    pub levels: Vec<Vec<u8>>,
}

impl Tile {
    fn new(across: usize, texels: Vec<u8>) -> Tile {
        let mut levels = vec![texels];
        let mut side = across;
        while side > 1 {
            let larger = &levels[levels.len() - 1];
            let half = side / 2;
            let mut smaller = Vec::with_capacity(half * half * 4);
            for row in 0..half {
                for column in 0..half {
                    for channel in 0..4 {
                        let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                            .iter()
                            .map(|(east, south)| {
                                let at = ((2 * row + south) * side + 2 * column + east) * 4;
                                u32::from(larger[at + channel])
                            })
                            .sum();
                        smaller.push(((sum + 2) / 4) as u8);
                    }
                }
            }
            levels.push(smaller);
            side = half;
        }
        Tile { across, levels }
    }
}

/// A number from 0 to 1 that belongs to a cell and a salt.
fn hash(column: i64, row: i64, salt: u64) -> f64 {
    let mut value = (column as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (row as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ salt.wrapping_mul(0x1656_67B1_9E37_79F9);
    value = (value ^ (value >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((value ^ (value >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Value noise that repeats over a unit square of `cells` cells.
fn noise(u: f64, v: f64, cells: i64, salt: u64) -> f64 {
    let (x, y) = (u * cells as f64, v * cells as f64);
    let (column, row) = (x.floor() as i64, y.floor() as i64);
    let blend = |part: f64| part * part * (3.0 - 2.0 * part);
    let (east, south) = (blend(x - x.floor()), blend(y - y.floor()));
    let at = |column: i64, row: i64| hash(column.rem_euclid(cells), row.rem_euclid(cells), salt);
    let north = at(column, row) + (at(column + 1, row) - at(column, row)) * east;
    let below = at(column, row + 1) + (at(column + 1, row + 1) - at(column, row + 1)) * east;
    north + (below - north) * south
}

/// Four octaves of it.
fn clumps(u: f64, v: f64, cells: i64, salt: u64) -> f64 {
    (0..4)
        .map(|octave| noise(u, v, cells << octave, salt + octave as u64) / f64::from(1 << octave))
        .sum::<f64>()
        / 1.875
}

/// How far a point is from the wall between the two nearest of the points scattered one to a cell, in cells; a
/// quarter of the cells have none, so the holes between the walls are of several sizes.
fn from_wall(u: f64, v: f64, cells: i64, salt: u64) -> f64 {
    let (x, y) = (u * cells as f64, v * cells as f64);
    let (column, row) = (x.floor() as i64, y.floor() as i64);
    let (mut nearest, mut second) = (9.0f64, 9.0f64);
    for south in -2..=2 {
        for east in -2..=2 {
            let (cell_column, cell_row) = (column + east, row + south);
            let (wrapped_column, wrapped_row) =
                (cell_column.rem_euclid(cells), cell_row.rem_euclid(cells));
            if hash(wrapped_column, wrapped_row, salt + 2) < 0.25 {
                continue;
            }
            let at_x = cell_column as f64 + hash(wrapped_column, wrapped_row, salt);
            let at_y = cell_row as f64 + hash(wrapped_column, wrapped_row, salt + 1);
            let far = (x - at_x).hypot(y - at_y);
            if far < nearest {
                second = nearest;
                nearest = far;
            } else {
                second = second.min(far);
            }
        }
    }
    (second - nearest).min(1.0)
}

/// Spreads `values` evenly over 0 to 1, keeping their order, as bytes.
fn spread_evenly(values: &[f64]) -> Vec<u8> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
    let mut bytes = vec![0; values.len()];
    for (rank, place) in order.into_iter().enumerate() {
        bytes[place] = (rank * 256 / values.len()) as u8;
    }
    bytes
}

pub fn foam() -> Tile {
    let count = FOAM_ACROSS * FOAM_ACROSS;
    let mut threshold = vec![0.0; count];
    let mut first = vec![0.0; count];
    let mut second = vec![0.0; count];
    for row in 0..FOAM_ACROSS {
        for column in 0..FOAM_ACROSS {
            let (u, v) = (
                column as f64 / FOAM_ACROSS as f64,
                row as f64 / FOAM_ACROSS as f64,
            );
            // pushed about, or the walls are straight and the cells alike
            let warped_u =
                u + 0.09 * (clumps(u, v, 5, 11) - 0.5) + 0.012 * (noise(u, v, 43, 17) - 0.5);
            let warped_v =
                v + 0.09 * (clumps(u, v, 5, 21) - 0.5) + 0.012 * (noise(u, v, 43, 27) - 0.5);
            let walls = 0.36 * from_wall(warped_u, warped_v, 7, 31)
                + 0.36 * from_wall(warped_u, warped_v, 18, 41)
                + 0.28 * from_wall(warped_u, warped_v, 43, 51);
            let place = row * FOAM_ACROSS + column;
            // thick here and thin there, and shreds that outlast the net
            threshold[place] =
                walls + 0.24 * (clumps(u, v, 7, 61) - 0.5) + 0.07 * noise(u, v, 128, 71);
            first[place] = clumps(u, v, 8, 81);
            second[place] = clumps(u, v, 8, 91);
        }
    }
    let (threshold, first, second) = (
        spread_evenly(&threshold),
        spread_evenly(&first),
        spread_evenly(&second),
    );
    let texels = (0..count)
        .flat_map(|place| [threshold[place], first[place], second[place], 255])
        .collect();
    Tile::new(FOAM_ACROSS, texels)
}

pub fn waves() -> Tile {
    // whole numbers of waves to the tile, so that it repeats: 3 to 11 of them, within 50 degrees of +x
    let mut trains = Vec::new();
    for along in 2..=11i32 {
        for across in -9..=9i32 {
            let length = f64::from(along * along + across * across).sqrt();
            let turn = f64::from(across).atan2(f64::from(along));
            if !(3.0..=11.0).contains(&length) || turn.abs() > 0.9 {
                continue;
            }
            // most in the middle of the lengths and of the ways
            let height = hash(along.into(), across.into(), 101)
                * (-((length - 5.5) / 3.0).powi(2)).exp()
                * turn.cos().powi(4)
                / length;
            let phase = TAU * hash(along.into(), across.into(), 103);
            trains.push((f64::from(along), f64::from(across), height, phase));
        }
    }
    let side = WAVES_ACROSS;
    let mut heights = vec![0.0; side * side];
    for row in 0..side {
        for column in 0..side {
            let (u, v) = (column as f64 / side as f64, row as f64 / side as f64);
            heights[row * side + column] = trains
                .iter()
                .map(|(along, across, height, phase)| {
                    height * (TAU * (along * u + across * v) + phase).cos()
                })
                .sum();
        }
    }
    let deviation = (heights.iter().map(|h| h * h).sum::<f64>() / heights.len() as f64).sqrt();
    // peaked at the crests and flat in the troughs
    for height in &mut heights {
        *height = (0.8 * *height / deviation).exp();
    }
    let mean = heights.iter().sum::<f64>() / heights.len() as f64;
    let deviation =
        (heights.iter().map(|h| (h - mean).powi(2)).sum::<f64>() / heights.len() as f64).sqrt();
    for height in &mut heights {
        *height = (*height - mean) / deviation;
    }
    let at = |column: usize, row: usize| heights[(row % side) * side + column % side];
    let slopes: Vec<(f64, f64)> = (0..side * side)
        .map(|place| {
            let (row, column) = (place / side, place % side);
            (
                at(column + 1, row) - at(column + side - 1, row),
                at(column, row + 1) - at(column, row + side - 1),
            )
        })
        .collect();
    let spread =
        (slopes.iter().map(|(x, y)| x * x + y * y).sum::<f64>() / (2 * slopes.len()) as f64).sqrt();
    let byte = |value: f64| ((value.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u8;
    let texels = slopes
        .iter()
        .zip(&heights)
        .flat_map(|((x, y), height)| {
            [
                byte(x / (SLOPE_HELD * spread)),
                byte(y / (SLOPE_HELD * spread)),
                byte(height / SLOPE_HELD),
                255,
            ]
        })
        .collect();
    Tile::new(side, texels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_of_foam_covers_that_share_of_the_surface() {
        let foam = foam();
        let thresholds: Vec<u8> = foam.levels[0].iter().step_by(4).copied().collect();
        for amount in [0.1, 0.3, 0.7] {
            let covered = thresholds
                .iter()
                .filter(|t| f64::from(**t) < amount * 256.0)
                .count() as f64
                / thresholds.len() as f64;
            assert!((covered - amount).abs() < 0.01, "{amount} {covered}");
        }
    }

    #[test]
    fn the_pictures_repeat_without_a_seam_and_have_every_smaller_copy() {
        for tile in [foam(), waves()] {
            assert_eq!(tile.levels.len(), tile.across.ilog2() as usize + 1);
            assert_eq!(tile.levels[tile.levels.len() - 1].len(), 4);
            let side = tile.across;
            let value = |column: usize, row: usize| {
                i32::from(tile.levels[0][(row * side + column) * 4 + 1])
            };
            // the step over the seam is no greater than steps inside
            let inside: i32 = (0..side)
                .map(|row| (value(9, row) - value(10, row)).abs())
                .sum();
            let seam: i32 = (0..side)
                .map(|row| (value(side - 1, row) - value(0, row)).abs())
                .sum();
            assert!(seam < 3 * inside + side as i32, "{seam} {inside}");
        }
    }
}
