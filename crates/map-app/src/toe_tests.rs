//! The toe of a slate wall behind a beach, on the Cornish start maps: no sample of sand drawn as sand stands inside
//! the rock or up its face, where it showed as a yellow sliver (`land.rs`, `under_a_face`), and no triangle that stands
//! out of the sea between the water and bare rock is anything but bare rock, where the sea's colour showed in the rock
//! as a hole (`Ground::with_rock_to_the_sea`).

use std::sync::atomic::AtomicBool;

use atrium_tiles::{Coast, Heights, Layout, Start, TileKind, TileMap};

use crate::land::Land;
use crate::parallel;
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

/// How far over the sea ground stands to be seen as ground and not as water, in metres: the swash the shader paints
/// (`ROCK_WET_TO` in `water.wgsl`).
const OUT_OF_THE_WATER: f32 = 0.3;

/// The cells of the mesh that stand out of the sea with the sea's ground at one corner and bare slate at another, and
/// those of them the shader does not paint as bare rock whole: it paints a cell by its north-west corner, and turf in
/// the pockets of a wall in the colour of the ground there, which is the sea's. With where the first of them is.
fn holes(columns: usize, rows: usize, seed: u64) -> (usize, usize, Option<[f64; 2]>) {
    let start = Start::new(columns, rows)
        .unwrap()
        .with_coast(Coast::Cornish);
    let pieces = Layout::new(&TileMap::started(&start, seed), seed).pieces();
    let (slate, _) = rock::rock_of(TileKind::Slate).unwrap();
    let bare_from = TileKind::Slate.bare_from().unwrap();
    let (mut cells, mut open, mut first) = (0, 0, None);
    for (piece, _) in pieces.fingerprints() {
        let Some(grounds) = pieces.grounds(piece) else {
            continue;
        };
        let (mut sea, mut rock) = (false, false);
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let kind = grounds.at(column, row);
                sea |= kind == Some(TileKind::Sea);
                rock |= kind == Some(TileKind::Slate) || grounds.foot_rock(column, row).is_some();
            }
        }
        if !(sea && rock) {
            continue;
        }
        let Some(land) = Land::of(&pieces, piece) else {
            continue;
        };
        let ground = &land.heights;
        for row in 0..Heights::ACROSS - 1 {
            for column in 0..Heights::ACROSS - 1 {
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .map(|(across, down)| (column + across, row + down));
                let out = corners.iter().any(|&(column, row)| {
                    ground
                        .at(column, row)
                        .is_some_and(|height| height > OUT_OF_THE_WATER)
                });
                let sea = corners
                    .iter()
                    .any(|&(column, row)| grounds.at(column, row) == Some(TileKind::Sea));
                let bare = corners.iter().any(|&(column, row)| {
                    grounds.foot_rock(column, row).is_some()
                        || (grounds.at(column, row) == Some(TileKind::Slate)
                            && ground.slope(column, row) >= bare_from)
                });
                if !(out && sea && bare) {
                    continue;
                }
                cells += 1;
                let [byte, ..] = ground.rock(column, row);
                if byte & 3 != slate || byte >> 2 != rock::FOOT_ROCK_STEPS {
                    open += 1;
                    let (west, north) = piece.corner();
                    first.get_or_insert([west + column as f64, north - row as f64]);
                }
            }
        }
    }
    (cells, open, first)
}

/// Every one of `seeds` on a map of `columns` by `rows` has rock at the sea and no hole in it.
fn no_holes(columns: usize, rows: usize, seeds: std::ops::RangeInclusive<u64>) {
    let seeds: Vec<u64> = seeds.collect();
    let (mut cells, mut found) = (0, Vec::new());
    parallel::in_finishing_order(
        &seeds,
        4,
        &AtomicBool::new(false),
        |&seed| holes(columns, rows, seed),
        |seed, (at_the_sea, open, first)| {
            cells += at_the_sea;
            if let Some([east, north]) = first {
                found.push(format!(
                    "{columns}x{rows} seed {seed}: {open} of {at_the_sea}, the first at {east},{north}"
                ));
            }
        },
    );
    assert!(
        cells > 100 * seeds.len(),
        "only {cells} cells of rock at the sea"
    );
    assert!(found.is_empty(), "holes in the slate: {found:#?}");
}

#[test]
fn no_sea_shows_through_the_slate() {
    no_holes(20, 16, 1..=2);
}

/// A test for each size of the start maps' own tests (`crates/tiles/src/start/tests.rs`), so they run side by side.
#[test]
#[ignore = "meshes forty maps"]
fn no_sea_shows_through_the_slate_of_the_smallest_start_maps() {
    no_holes(20, 16, 1..=40);
}

#[test]
#[ignore = "meshes forty maps"]
fn no_sea_shows_through_the_slate_of_the_app_s_start_maps() {
    no_holes(30, 26, 1..=40);
}

#[test]
#[ignore = "meshes forty maps"]
fn no_sea_shows_through_the_slate_of_large_start_maps() {
    no_holes(44, 36, 1..=40);
}

#[test]
#[ignore = "meshes forty maps"]
fn no_sea_shows_through_the_slate_of_the_largest_start_maps() {
    no_holes(70, 70, 1..=40);
}
