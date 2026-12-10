//! Maps and their pieces laid out once per test run: laying a map out costs
//! more than the test that wants it, and a lot of tests want the same one.

use std::sync::{Arc, OnceLock};

use atrium_tiles::{Heights, Layout, Piece, Pieces, Start, TileMap};

use crate::control::survey::Survey;
use crate::land::Land;
use crate::terrain::Terrain;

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

/// The pieces of the 30x26 start map at seed 1, the one the pictures are made of, which has
/// scrub and willow lanes the small one lacks.
pub fn large_pieces() -> &'static Pieces {
    large_survey().pieces()
}

/// The same, with what the tools' questions cost kept (`control/survey.rs`).
pub fn large_survey() -> &'static Survey {
    large_shared_survey()
}

/// The same, shared: a world that is to be asked about the 30x26 start map at seed 1 is given this one
/// (`Headless::with_survey`) instead of laying the map out again.
pub fn large_shared_survey() -> &'static Arc<Survey> {
    static SURVEY: OnceLock<Arc<Survey>> = OnceLock::new();
    SURVEY.get_or_init(|| {
        let map = TileMap::started(&Start::new(30, 26).expect("a size the start allows"), 1);
        Arc::new(Survey::new(Arc::new(Layout::new(&map, 1).pieces())))
    })
}

/// The terrain of every piece of the start map.
pub fn started_terrain() -> &'static Terrain {
    static TERRAIN: OnceLock<Terrain> = OnceLock::new();
    TERRAIN.get_or_init(|| {
        let pieces = started_pieces();
        let mut terrain = Terrain::new();
        for (piece, _) in pieces.fingerprints() {
            if let Some(land) = Land::of(pieces, piece) {
                terrain.insert(piece, &land);
            }
        }
        terrain
    })
}

/// A piece of the start map, and the east, north and height of its highest sample.
pub fn highest_piece() -> (Piece, (f64, f64, f64)) {
    let pieces = started_pieces();
    let mut best = None;
    for (piece, _) in pieces.fingerprints() {
        let Some(heights) = pieces.heights(piece) else {
            continue;
        };
        let (corner_east, corner_north) = piece.corner();
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let Some(height) = heights.at(column, row) else {
                    continue;
                };
                if best.is_none_or(|(_, (_, _, highest))| f64::from(height) > highest) {
                    best = Some((
                        piece,
                        (
                            corner_east + column as f64,
                            corner_north - row as f64,
                            f64::from(height),
                        ),
                    ));
                }
            }
        }
    }
    best.expect("the start map has ground")
}

/// The land of some piece of the start map, for tests that need a chunk to have some.
pub fn some_land() -> Land {
    let pieces = started_pieces();
    let (piece, _) = pieces
        .fingerprints()
        .next()
        .expect("the start map has pieces");
    Land::of(pieces, piece).expect("it has heights")
}
