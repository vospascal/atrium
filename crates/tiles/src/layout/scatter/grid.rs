//! The world-fixed grid of cells that trees and pools are scattered on.

use std::ops::RangeInclusive;

use crate::point::Point;
use crate::random::cell_unit;

/// The salts that tell apart the values one cell needs.
pub(super) const SALT_ACROSS: u64 = 0x7472_6565_0001;
pub(super) const SALT_UP: u64 = 0x7472_6565_0002;
pub(super) const SALT_SIZE: u64 = 0x7472_6565_0003;
pub(super) const SALT_CHANCE: u64 = 0x7472_6565_0004;
pub(super) const SALT_WIDTH: u64 = 0x7472_6565_0005;
pub(super) const SALT_LOBES: [u64; 3] = [0x7472_6565_0006, 0x7472_6565_0007, 0x7472_6565_0008];

/// The cells of side `cell` that cover the box from `bounds.0` to `bounds.1`, a column of them
/// at a time: the column's number across and the numbers up of its cells. Column by column, and
/// up each, is the order the cells are taken in.
pub(super) fn columns(bounds: (Point, Point), cell: f64) -> Vec<(i64, RangeInclusive<i64>)> {
    let of = |coordinate: f64| (coordinate / cell).floor() as i64;
    let (across, up) = (
        (of(bounds.0.x), of(bounds.1.x)),
        (of(bounds.0.y), of(bounds.1.y)),
    );
    (across.0..=across.1)
        .map(|across| (across, up.0..=up.1))
        .collect()
}

/// Where the candidate of a cell is: near the middle of it by `jitter` (a
/// fraction of the cell, 1.0 anywhere in it).
pub(super) fn candidate(seed: u64, across: i64, up: i64, cell: f64, jitter: f64) -> Point {
    let offset = |salt: u64| 0.5 + (cell_unit(seed, across, up, salt) - 0.5) * jitter;
    Point::new(
        (across as f64 + offset(SALT_ACROSS)) * cell,
        (up as f64 + offset(SALT_UP)) * cell,
    )
}

/// A value between `range.0` and `range.1` from the cell's hash.
pub(super) fn size(seed: u64, across: i64, up: i64, range: (f64, f64)) -> f64 {
    range.0 + (range.1 - range.0) * cell_unit(seed, across, up, SALT_SIZE)
}

/// A second value between `range.0` and `range.1` from the cell's hash, that is
/// not the one `size` gives: the width of a pool whose length is the size.
pub(super) fn width(seed: u64, across: i64, up: i64, range: (f64, f64)) -> f64 {
    range.0 + (range.1 - range.0) * cell_unit(seed, across, up, SALT_WIDTH)
}

/// The turns of the waves of a lobed pool's outline (`ponds::lobed`), from the cell's hash.
pub(super) fn turns(seed: u64, across: i64, up: i64) -> [f64; 3] {
    SALT_LOBES.map(|salt| std::f64::consts::TAU * cell_unit(seed, across, up, salt))
}

/// The cell's roll for having a candidate at all: it has one when this is below its chance.
pub(super) fn roll(seed: u64, across: i64, up: i64) -> f64 {
    cell_unit(seed, across, up, SALT_CHANCE)
}

/// Whether the cell has a candidate at all, with `chance`.
pub(super) fn present(seed: u64, across: i64, up: i64, chance: f64) -> bool {
    roll(seed, across, up) < chance
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_candidate_depends_on_its_cell_and_the_seed_only() {
        let place = |seed: u64| candidate(seed, 3, -4, 4.5, 1.0);
        assert_eq!(place(1), place(1));
        assert_ne!(place(1), place(2));
    }

    #[test]
    fn a_candidate_stays_within_its_jitter_of_the_middle_of_its_cell() {
        for seed in 0..50 {
            let point = candidate(seed, 2, -3, 7.0, 0.08);
            let middle = Point::new(2.5 * 7.0, -2.5 * 7.0);
            assert!((point.x - middle.x).abs() <= 7.0 * 0.04 + 1e-9);
            assert!((point.y - middle.y).abs() <= 7.0 * 0.04 + 1e-9);
        }
    }

    #[test]
    fn the_cells_cover_the_box_and_a_chance_of_one_is_always_present() {
        let bounds = (Point::new(-1.0, -1.0), Point::new(10.0, 4.0));
        let found: Vec<(i64, i64)> = columns(bounds, 5.0)
            .into_iter()
            .flat_map(|(across, ups)| ups.map(move |up| (across, up)))
            .collect();
        assert_eq!(found.len(), 4 * 2);
        assert!(found.contains(&(-1, -1)) && found.contains(&(2, 0)));
        assert!((0..200).all(|across| present(1, across, 0, 1.0)));
        assert!((0..200).all(|across| !present(1, across, 0, 0.0)));
    }
}
