//! The toe of a slate wall behind a beach, on the Cornish start maps: no sample of sand drawn as sand stands inside
//! the rock or up its face, where it showed as a yellow sliver (`land.rs`, `under_a_face`).

use atrium_tiles::{Coast, Heights, Layout, Start, TileKind, TileMap};

use crate::land::Land;
use crate::rock;

/// The samples of sand drawn as sand that have slate's face on two opposite sides, and those on a face themselves.
fn slivers(coast: Coast, columns: usize, rows: usize, seed: u64) -> (usize, usize) {
    let start = Start::new(columns, rows).unwrap().with_coast(coast);
    let pieces = Layout::new(&TileMap::started(&start, seed), seed).pieces();
    let slate = rock::rock_of(TileKind::Slate).unwrap().0;
    let (mut enclosed, mut on_a_face) = (0, 0);
    for (piece, _) in pieces.fingerprints() {
        let (Some(land), Some(grounds)) = (Land::of(&pieces, piece), pieces.grounds(piece)) else {
            continue;
        };
        for row in 1..Heights::ACROSS - 1 {
            for column in 1..Heights::ACROSS - 1 {
                // whether the shader draws the face at a sample: slate's number, where it is steep
                let face = |column: usize, row: usize| {
                    // (the marks of a dike, a meadow and a heath have no rock in their two low bits)
                    land.heights.rock(column, row)[0] & 3 == slate
                        && land.heights.slope(column, row) >= rock::FACE_FROM
                };
                if grounds.at(column, row) != Some(TileKind::Sand) || face(column, row) {
                    continue;
                }
                let between =
                    [(1, 0), (0, 1), (1, 1), (1, usize::MAX)]
                        .into_iter()
                        .any(|(across, down)| {
                            face(column + across, row.wrapping_add(down))
                                && face(column - across, row.wrapping_sub(down))
                        });
                enclosed += usize::from(between);
                on_a_face += usize::from(land.heights.slope(column, row) >= rock::FACE_FROM);
            }
        }
    }
    (enclosed, on_a_face)
}

#[test]
fn no_sand_stands_in_a_slate_wall() {
    assert_eq!(slivers(Coast::Cornish, 30, 26, 5), (0, 0));
}

#[test]
#[ignore = "meshes eighteen maps, a minute and a half in a release build"]
fn no_sand_stands_in_a_slate_wall_on_a_cornish_start_map() {
    for (columns, rows) in [(30, 26), (44, 36), (70, 70)] {
        for seed in 1..=6 {
            let found = slivers(Coast::Cornish, columns, rows, seed);
            assert_eq!(found, (0, 0), "{columns}x{rows} seed {seed}");
        }
    }
}
