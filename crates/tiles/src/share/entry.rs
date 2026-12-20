//! The two public methods of the share code. They live here and not in `api.rs`
//! so that the map does not depend on the code, the way `TileMap::started`
//! lives in `start/entry.rs`.

use super::way_code::Paths;
use super::{diff, format};
use crate::api::TileMap;
use crate::start::{Coast, Start};
use crate::TilesError;

impl TileMap {
    /// The map as a short code: the start it was crafted from, the tiles that differ from it, and
    /// the paths: whether the generated one is erased, and every way drawn, exactly.
    ///
    /// `start` (its size and its coast) and `seed` are what `TileMap::started` was given for the start map this map was
    /// crafted from. A map that has nothing to do with it can be shared too, it only costs more:
    /// every tile that differs is in the code. The code is made of the digits and letters of
    /// Crockford's base32 in lower case, in groups of five joined by `-`, with a checksum, and
    /// `TileMap::from_shared` reads it back to an equal map, the days since a storm included. It stands for the
    /// start rules of its coast as this version of the crate has them: after they change it is refused.
    pub fn shared(&self, start: &Start, seed: u64) -> String {
        let changes = diff::changes(&TileMap::started(start, seed), self);
        format::encode(&format::Code {
            format_version: format::FORMAT_VERSION,
            start_version: start.coast().version(),
            columns: start.columns() as u64,
            rows: start.rows() as u64,
            seed,
            reach: diff::reach(&changes, start.columns()),
            changes,
            paths: Paths {
                generated_erased: !self.has_generated_path(),
                ways: self.ways().to_vec(),
            },
            days_since_storm: self.days_since_storm(),
            coast: start.coast().number(),
        })
    }

    /// The map a share code stands for. Reading ignores case, spaces and dashes, takes `o` for `0`
    /// and `i` or `l` for `1`, and refuses a character that is not of a code, a code that is cut
    /// short or mistyped (its checksum does not match), and a code made by another version of the
    /// format or of the start maps.
    pub fn from_shared(code: &str) -> Result<TileMap, TilesError> {
        let code = format::decode(code)?;
        let coast = Coast::from_number(code.coast).ok_or_else(|| {
            TilesError::new(format!(
                "the start map of the code is of a coast this program does not have (coast {})",
                code.coast
            ))
        })?;
        let (made_by, version) = (code.start_version, coast.version());
        if made_by != version {
            return Err(TilesError::new(format!(
                "this code was made by {} version of the start maps (start version {made_by} of the {} coast, this program has {version}): the same size and seed no longer make the map it was made from, so the code cannot be read",
                if made_by < version { "an older" } else { "a newer" },
                coast.name()
            )));
        }
        let start = Start::new(
            usize::try_from(code.columns).unwrap_or(usize::MAX),
            usize::try_from(code.rows).unwrap_or(usize::MAX),
        )
        .map_err(|error| TilesError::new(format!("the start map of the code: {error}")))?
        .with_coast(coast);
        let tiles = diff::apply(&TileMap::started(&start, code.seed), &code.changes)?;
        let tiles = if code.paths.generated_erased {
            tiles.without_generated_path()
        } else {
            tiles
        };
        Ok(tiles
            .with_ways_as_they_are(code.paths.ways)?
            .with_days_since_storm(code.days_since_storm))
    }
}
