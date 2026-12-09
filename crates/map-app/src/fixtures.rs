//! Maps and their pieces laid out once per test run: laying a map out costs
//! more than the test that wants it, and a lot of tests want the same one.

use std::sync::OnceLock;

use atrium_tiles::{Layout, Pieces, Start, TileMap};

pub const SEED: u64 = 3;

/// The 20x16 start map at `SEED`.
pub fn started_map() -> &'static TileMap {
    static MAP: OnceLock<TileMap> = OnceLock::new();
    MAP.get_or_init(|| {
        TileMap::started(&Start::new(20, 16).expect("a size the start allows"), SEED)
    })
}

/// Its pieces.
pub fn started_pieces() -> &'static Pieces {
    static PIECES: OnceLock<Pieces> = OnceLock::new();
    PIECES.get_or_init(|| Layout::new(started_map(), SEED).pieces())
}
