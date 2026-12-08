//! The two public methods of the share code. They live here and not in `api.rs`
//! so that the map does not depend on the code, the way `TileMap::started`
//! lives in `start/entry.rs`.

use super::{diff, format};
use crate::api::TileMap;
use crate::start::{Start, START_VERSION};
use crate::TilesError;

impl TileMap {
    /// The map as a short code: the start it was crafted from and the tiles that differ from it.
    ///
    /// `start` and `seed` are what `TileMap::started` was given for the start map this map was
    /// crafted from. A map that has nothing to do with it can be shared too, it only costs more:
    /// every tile that differs is in the code. The code is made of the digits and letters of
    /// Crockford's base32 in lower case, in groups of five joined by `-`, with a checksum, and
    /// `TileMap::from_shared` reads it back to an equal map. It stands for the start rules of
    /// this version of the crate: after they change it is refused.
    pub fn shared(&self, start: &Start, seed: u64) -> String {
        let changes = diff::changes(&TileMap::started(start, seed), self);
        format::encode(&format::Code {
            format_version: format::FORMAT_VERSION,
            start_version: START_VERSION,
            columns: start.columns() as u64,
            rows: start.rows() as u64,
            seed,
            extra_width: diff::extra_width(&changes, start.columns()),
            changes,
        })
    }

    /// The map a share code stands for. Reading ignores case, spaces and dashes, takes `o` for `0`
    /// and `i` or `l` for `1`, and refuses a character that is not of a code, a code that is cut
    /// short or mistyped (its checksum does not match), and a code made by another version of the
    /// format or of the start maps.
    pub fn from_shared(code: &str) -> Result<TileMap, TilesError> {
        let code = format::decode(code)?;
        let start = Start::new(
            usize::try_from(code.columns).unwrap_or(usize::MAX),
            usize::try_from(code.rows).unwrap_or(usize::MAX),
        )
        .map_err(|error| TilesError::new(format!("the start map of the code: {error}")))?;
        diff::apply(&TileMap::started(&start, code.seed), &code.changes)
    }
}
