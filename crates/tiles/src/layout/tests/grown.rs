//! A map that has grown to the north and the west of its corner, into
//! negative rows and columns. A change by hand does not move the other tiles
//! (`edit.rs`), and the layout decides by where a tile lies, so what stood far
//! from the new tiles stands where it stood.

use super::*;
use crate::hex::SPACING;
use crate::{Place, Start};

const SEED: u64 = 3;
/// How many rows are added north of the start and how many columns west of it.
const ADDED: i32 = 2;

/// The start map of 20 by 16, and the same with rows added north and columns
/// added west, each new tile the kind of the edge tile it lies beyond.
fn started_and_grown() -> (TileMap, TileMap) {
    let started = TileMap::started(&Start::new(20, 16).expect("a start of this size"), SEED);
    let mut grown = started.clone();
    for row in -ADDED..16 {
        for column in -ADDED..20 {
            if row >= 0 && column >= 0 {
                continue;
            }
            let edge = Place::new(row.max(0), column.max(0));
            let kind = started.kind(edge).expect("a start map is a full rectangle");
            grown = grown.painted(Place::new(row, column), kind);
        }
    }
    (started, grown)
}

/// How far `point` lies from the north and the west edge of the start, the nearer of the two.
fn inland(point: Point) -> f64 {
    let (west_edge, north_edge) = Place::new(0, 0).centre();
    (point.x - west_edge).min(north_edge - point.y)
}

#[test]
fn a_start_map_grown_north_and_west_is_laid_out_and_what_stood_far_from_the_new_tiles_stands_where_it_stood(
) {
    let (started, grown) = started_and_grown();
    let (before, after) = (Layout::new(&started, SEED), Layout::new(&grown, SEED));
    assert_eq!(
        after.hexes.len(),
        before.hexes.len() + (ADDED * 20 + ADDED * 16 + ADDED * ADDED) as usize
    );
    // The page grows to the north and the west and keeps its east and south edge.
    assert_eq!(after.bounds.1.x, before.bounds.1.x);
    assert_eq!(after.bounds.0.y, before.bounds.0.y);
    assert!(after.bounds.0.x < before.bounds.0.x - SPACING);
    assert!(after.bounds.1.y > before.bounds.1.y + SPACING);

    // Far from the new tiles: more than four tiles from the old north and west edge.
    let far = 4.0 * SPACING;
    let key = |point: Point| {
        (
            (point.x * 100.0).round() as i64,
            (point.y * 100.0).round() as i64,
        )
    };
    let kept = |before: Vec<Point>, after: Vec<Point>| {
        let after: std::collections::BTreeSet<_> = after.into_iter().map(key).collect();
        let far_ones: Vec<Point> = before
            .into_iter()
            .filter(|point| inland(*point) > far)
            .collect();
        let same = far_ones
            .iter()
            .filter(|point| after.contains(&key(**point)))
            .count();
        (same, far_ones.len())
    };
    let trees = kept(
        before.trees.iter().map(|tree| tree.point).collect(),
        after.trees.iter().map(|tree| tree.point).collect(),
    );
    let pools = kept(
        before.pools.iter().map(|pool| pool.centre).collect(),
        after.pools.iter().map(|pool| pool.centre).collect(),
    );
    let reeds = kept(before.reeds.clone(), after.reeds.clone());
    // Measured at seed 3: every one of the 600 trees, 17 of the 22 pools and 249 of the 293
    // clumps of reeds. A tree is placed by where it stands. A pool and a clump of reeds belong
    // to a patch or a shore, and one that reaches the old edge is a bigger patch or a longer
    // shore once the map has grown, so some of those are laid again.
    assert_eq!(
        trees.0, trees.1,
        "trees that stayed, of those far from the new tiles"
    );
    assert!(trees.1 > 400, "{trees:?}");
    assert!(pools.0 * 10 >= pools.1 * 6 && pools.1 > 10, "{pools:?}");
    assert!(reeds.0 * 10 >= reeds.1 * 7 && reeds.1 > 100, "{reeds:?}");
    // And the ground is as high as it was, to the centimetre (measured: 0.2 mm at most), but in the
    // channels the water carves through the mouth (`height/drainage.rs`): they are carved by all
    // the water that reaches it, and a map grown where the river comes in brings it other water.
    let mut worst: f64 = 0.0;
    let mut points = 0;
    for row in 5..16 {
        for column in 5..20 {
            let (east, north) = Place::new(row, column).centre();
            for (step_east, step_north) in [(0.0, 0.0), (7.0, 3.0), (-6.0, 8.0), (4.0, -9.0)] {
                let point = Point::new(east + step_east, north + step_north);
                if before.surface.in_a_channel(point) || after.surface.in_a_channel(point) {
                    continue;
                }
                worst = worst.max(
                    (before.surface.height_near(point) - after.surface.height_near(point)).abs(),
                );
                points += 1;
            }
        }
    }
    // 660 points, of which the bed the water shaped takes 143 (measured).
    assert!(points > 450, "{points}");
    assert!(worst < 0.01, "the ground moved by {worst} m");
}
