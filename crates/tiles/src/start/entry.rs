//! The public entry to the start maps: how big one is, and `TileMap::started`.

use crate::api::TileMap;
use crate::TilesError;

use super::dispatch;

/// The fewest columns and rows of a start map: with less, the belts of the
/// coast (sea, beach, dunes, a wood) leave no room for a polder and the sand country.
const MIN_COLUMNS: usize = 20;
const MIN_ROWS: usize = 16;

/// The most hexes of a start map. The generator is not what sets it (it makes a hundred thousand
/// tiles): every edit lays the whole map out and cuts it again, about a second at this many in the
/// map app, which holds every chunk (`README.md`, "How long it takes as the map grows").
const MOST_HEXES: usize = 10_000;

/// Which coast a start map is: what landscape the seed lays out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Coast {
    /// A Dutch estuary: a river that winds from the sand country into the sea, with every Dutch
    /// landscape only a few tiles wide.
    #[default]
    Dutch,
    /// A chalk coast: downs cut off at the sea by white cliffs, with a bay, a landslip and a
    /// river's valley where the cliffs end.
    Chalk,
    /// A Cornish coast: slate cliffs with heath over them, a headland, a cove and a wooded tidal
    /// creek.
    Cornish,
}

impl Coast {
    /// Every coast, in the order of their numbers in a share code.
    pub const ALL: [Coast; 3] = [Coast::Dutch, Coast::Chalk, Coast::Cornish];

    /// The coast's name, such as "chalk".
    pub fn name(self) -> &'static str {
        match self {
            Coast::Dutch => "dutch",
            Coast::Chalk => "chalk",
            Coast::Cornish => "cornish",
        }
    }

    /// The coast called `name`, if there is one.
    pub fn from_name(name: &str) -> Option<Coast> {
        Coast::ALL.into_iter().find(|coast| coast.name() == name)
    }

    /// The coast's number in a share code: its place in `ALL`.
    pub(crate) fn number(self) -> u64 {
        Coast::ALL
            .iter()
            .position(|coast| *coast == self)
            .expect("every coast is in ALL") as u64
    }

    /// The version of this coast's start rules, which a share code holds: each coast has its
    /// own, so a change to one coast's rules refuses that coast's codes and no other's.
    pub(crate) fn version(self) -> u64 {
        dispatch::version(self)
    }

    /// The coast of a number of a share code, if there is one.
    pub(crate) fn from_number(number: u64) -> Option<Coast> {
        usize::try_from(number)
            .ok()
            .and_then(|index| Coast::ALL.get(index).copied())
    }
}

/// How big a start map is and which coast it is. `TileMap::started` makes a map of that many
/// columns and rows of that coast from a seed. It is where hand crafting begins (see `README.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Start {
    pub(super) columns: i32,
    pub(super) rows: i32,
    coast: Coast,
}

impl Start {
    /// A Dutch start map of `columns` by `rows` hexes: at least 20 columns and 16 rows,
    /// and no more than ten thousand hexes (`MOST_HEXES`).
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
            coast: Coast::Dutch,
        })
    }

    /// The start map of the same size of another coast.
    pub fn with_coast(self, coast: Coast) -> Start {
        Start { coast, ..self }
    }

    /// Which coast the start map is.
    pub fn coast(&self) -> Coast {
        self.coast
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
            coast: Coast::Dutch,
        }
    }
}

impl TileMap {
    /// A start map of the size and the coast `start` asks for, made from a seed; the Dutch one:
    /// sea on one side, a river that winds from the sand country into it, a salt marsh, dunes,
    /// polders behind river dikes, a canal, a stream and a duck decoy, every landscape a few
    /// tiles wide. The same start and seed give the same map. It is a place to begin, not a
    /// result: change tiles by hand and draw it again.
    pub fn started(start: &Start, seed: u64) -> TileMap {
        dispatch::started(start, seed)
    }
}
