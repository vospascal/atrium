//! The public entry to the start maps: how big one is, and `TileMap::started`.

use crate::api::TileMap;
use crate::arrange::MOST_HEXES;
use crate::TilesError;

use super::dispatch::build;

/// The version of the start rules: what a size and a seed make. A share code holds it, and a code
/// made by another version is refused, because the same size and seed would no longer make the
/// map the code was made from. Whoever changes what `TileMap::started` makes for any size and
/// seed must raise it (the test `the_start_maps_are_what_the_share_codes_were_made_from` says when).
pub(crate) const START_VERSION: u64 = 4;

/// The fewest columns and rows of a start map: with less, the belts of the
/// coast (sea, beach, dunes, a wood) leave no room for a polder and the sand country.
const MIN_COLUMNS: usize = 20;
const MIN_ROWS: usize = 16;

/// How big a start map is. `TileMap::started` makes a map of that many columns
/// and rows from a seed: a river that winds from the sand country into the sea,
/// with every Dutch landscape only a few tiles wide. It is where hand crafting
/// begins (see `README.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Start {
    pub(super) columns: i32,
    pub(super) rows: i32,
}

impl Start {
    /// A start map of `columns` by `rows` hexes: at least 20 columns and 16 rows,
    /// and no more hexes than `TileMap::arranged` lays out (5000).
    pub fn new(columns: usize, rows: usize) -> Result<Start, TilesError> {
        if columns < MIN_COLUMNS || rows < MIN_ROWS {
            return Err(TilesError::new(format!(
                "a start map is at least {MIN_COLUMNS} columns by {MIN_ROWS} rows, not {columns} by {rows}: with less there is no room for the coast, the polders and the sand country"
            )));
        }
        if columns
            .checked_mul(rows)
            .is_none_or(|hexes| hexes > MOST_HEXES)
        {
            return Err(TilesError::new(format!(
                "a start map of {columns} by {rows} has too many hexes: at most {MOST_HEXES} can be laid out"
            )));
        }
        Ok(Start {
            columns: columns as i32,
            rows: rows as i32,
        })
    }

    pub(crate) fn columns(&self) -> usize {
        self.columns as usize
    }

    pub(crate) fn rows(&self) -> usize {
        self.rows as usize
    }

    /// A start map of a size `new` refuses for being too big: for measuring how the generator
    /// grows with the map, which is how the most that `new` allows is decided.
    #[cfg(test)]
    pub(crate) fn past_the_most(columns: usize, rows: usize) -> Start {
        Start {
            columns: columns as i32,
            rows: rows as i32,
        }
    }
}

impl TileMap {
    /// A start map of the size `start` asks for, made from a seed: sea on one
    /// side, a river that winds from the sand country into it, a salt marsh,
    /// dunes, polders behind river dikes, a canal, a stream and a duck decoy,
    /// every landscape a few tiles wide. The same size and seed give the same
    /// map. It is a place to begin, not a result: change tiles by hand and draw
    /// it again.
    pub fn started(start: &Start, seed: u64) -> TileMap {
        build(start, seed).map
    }
}
