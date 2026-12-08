//! The plane every rule plans in, and how it meets the grid.
//!
//! A *site* is a point of the plane in tile units, x east and y south, in the
//! *canonical* orientation: sea in the west, the salt marsh and the large polder
//! on the north bank. The seed may mirror the real map in either direction; a
//! frame turns a hex of the map into its canonical site and back, so every rule
//! is written once and a mirror costs nothing. Rules that lay chains of tiles
//! (a dike, a canal, a stream) walk the real grid and ask the frame only which
//! way is toward the river.

use crate::api::{column_of, hex_at};
use crate::hex::{Hex, SPACING};
use crate::point::Point;

use super::noise::Dice;

/// The distance between two rows in tile units: `1.5 * RADIUS / SPACING`.
pub(super) const ROW: f64 = 0.866_025_403_784_438_6;

const SALT_MIRRORS: u64 = 0x4D49_5252;

/// A point of the plane, canonical, in tile units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Site {
    pub(super) x: f64,
    pub(super) y: f64,
}

impl Site {
    pub(super) fn new(x: f64, y: f64) -> Site {
        Site { x, y }
    }

    pub(super) fn distance(self, other: Site) -> f64 {
        let (across, down) = (self.x - other.x, self.y - other.y);
        (across * across + down * down).sqrt()
    }
}

/// A bank of the river, in the canonical orientation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    North,
    South,
}

impl Side {
    pub(super) const BOTH: [Side; 2] = [Side::North, Side::South];

    /// -1 for north (smaller y), +1 for south.
    pub(super) fn sign(self) -> f64 {
        match self {
            Side::North => -1.0,
            Side::South => 1.0,
        }
    }
}

/// The size of the map and which way the seed mirrored it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    columns: i32,
    rows: i32,
    sea_east: bool,
    flipped: bool,
}

impl Frame {
    pub(super) fn draw(columns: i32, rows: i32, seed: u64) -> Frame {
        let mut dice = Dice::new(seed, SALT_MIRRORS);
        Frame {
            columns,
            rows,
            sea_east: dice.flip(),
            flipped: dice.flip(),
        }
    }

    pub(super) fn columns(&self) -> i32 {
        self.columns
    }

    pub(super) fn rows(&self) -> i32 {
        self.rows
    }

    /// The largest canonical x of a hex: an odd row is half a hex to the right.
    pub(super) fn extent_x(&self) -> f64 {
        f64::from(self.columns) - 0.5
    }

    /// The canonical y of the last row.
    pub(super) fn extent_y(&self) -> f64 {
        f64::from(self.rows - 1) * ROW
    }

    /// Every hex of the map, row by row from the top.
    pub(super) fn hexes(&self) -> Vec<Hex> {
        (0..self.rows)
            .flat_map(|row| (0..self.columns).map(move |column| hex_at(row, column)))
            .collect()
    }

    pub(super) fn contains(&self, hex: Hex) -> bool {
        (0..self.rows).contains(&hex.r) && (0..self.columns).contains(&column_of(hex))
    }

    /// The hex at a column and a row of the real map.
    pub(super) fn cell(&self, column: i32, row: i32) -> Hex {
        hex_at(row, column)
    }

    /// The canonical site of a hex's centre.
    pub(super) fn site(&self, hex: Hex) -> Site {
        let across = f64::from(hex.q) + f64::from(hex.r) * 0.5;
        let down = f64::from(hex.r) * ROW;
        self.mirrored(across, down)
    }

    /// The hex of the real map that contains a canonical site; it may lie outside the map.
    pub(super) fn hex_at(&self, site: Site) -> Hex {
        let Site { x, y } = self.mirrored_site(site);
        Hex::containing(Point::new(x * SPACING, -y * SPACING))
    }

    fn mirrored(&self, across: f64, down: f64) -> Site {
        Site::new(
            if self.sea_east {
                self.extent_x() - across
            } else {
                across
            },
            if self.flipped {
                self.extent_y() - down
            } else {
                down
            },
        )
    }

    /// A mirror is its own inverse, so the same turn takes a canonical site to the real plane.
    fn mirrored_site(&self, site: Site) -> Site {
        self.mirrored(site.x, site.y)
    }

    /// The row of the real map along the rim on `side` of the river.
    pub(super) fn rim_row(&self, side: Side) -> i32 {
        if (side == Side::North) != self.flipped {
            0
        } else {
            self.rows - 1
        }
    }

    /// The two directions of the real grid that lead from the rim on `side` toward the river.
    pub(super) fn toward_river(&self, side: Side) -> [usize; 2] {
        if (side == Side::North) != self.flipped {
            [4, 5]
        } else {
            [1, 2]
        }
    }
}
