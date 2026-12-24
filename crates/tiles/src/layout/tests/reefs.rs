//! The rock at the foot of a hard-rock cliff (`layout/height/reefs.rs`, `kinds::Reefs`) on the Cornish start
//! maps of several sizes and seeds: every one has rock standing out of the sea off its slate, the rock only
//! adds to the sea's bed and only near slate, and a coast with none is untouched.

use crate::kinds::{rules, Role, TileKind};
use crate::landmark::LandmarkKind;
use crate::point::Point;
use crate::{Coast, Layout, Start, TileMap};

/// How far apart the places are that the two surfaces are compared at, in metres.
const APART: f64 = 2.5;
/// Farther than this from slate no rock stands, in metres: the longest rib, and the slack of the rings.
const NEAR_SLATE: f64 = 90.0;

/// The places of `layout`'s bounds, and their ground.
fn places(layout: &Layout) -> impl Iterator<Item = (Point, TileKind)> + '_ {
    let (low, high) = layout.bounds;
    let (columns, rows) = (
        ((high.x - low.x) / APART) as usize,
        ((high.y - low.y) / APART) as usize,
    );
    (0..rows)
        .flat_map(move |row| (0..columns).map(move |column| (column, row)))
        .filter_map(move |(column, row)| {
            let point = low + Point::new(column as f64 * APART, row as f64 * APART);
            layout.surface.ground(point).map(|ground| (point, ground))
        })
}

fn is_sea(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::OpenWater(bed) if bed.sea)
}

/// Whether slate is within `reach` of `point`, looked for on rings.
fn slate_within(layout: &Layout, point: Point, reach: f64) -> bool {
    (0..=(reach / 4.0) as usize).any(|ring| {
        (0..32).any(|way| {
            let turn = std::f64::consts::TAU * f64::from(way) / 32.0;
            let at = point + Point::new(turn.cos(), turn.sin()) * (ring as f64 * 4.0);
            layout.surface.ground(at) == Some(TileKind::Slate)
        })
    })
}

#[test]
fn a_cornish_start_has_rocks_out_of_the_sea_off_its_slate_and_only_there() {
    for (columns, rows) in [(20, 16), (30, 26), (44, 36)] {
        for seed in 1..=4 {
            let start = Start::new(columns, rows)
                .unwrap()
                .with_coast(Coast::Cornish);
            let map = TileMap::started(&start, seed);
            let (with, without) = (Layout::new(&map, seed), Layout::bare_of_reefs(&map, seed));
            let name = format!("{columns}x{rows} seed {seed}");
            let (mut dry, mut islets, mut shoulders, mut boulders) = (0, 0, 0, 0);
            for (point, ground) in places(&with) {
                let (Some(rock), Some(bare)) =
                    (with.surface.height(point), without.surface.height(point))
                else {
                    continue;
                };
                match with.surface.foot_rock(point) {
                    Some(_) if ground == TileKind::Sand => boulders += 1,
                    Some(_) if ground == TileKind::Slate && rock > 4.0 => shoulders += 1,
                    _ => {}
                }
                if (rock - bare).abs() < 1e-9 {
                    continue;
                }
                assert!(
                    slate_within(&with, point, NEAR_SLATE),
                    "{name}: rock {rock} against {bare} far from slate at {point:?}"
                );
                if is_sea(ground) {
                    assert!(rock > bare, "{name}: the bed lowered at {point:?}");
                    // the highest rib, its crest up and its top block up (`kinds::Reefs`)
                    assert!(rock <= 8.0, "{name}: a rock of {rock} m in the sea");
                    dry += usize::from(rock > 0.0);
                    islets += usize::from(rock > 0.0 && !slate_within(&with, point, 14.0));
                }
            }
            // about 6 m2 a place: ribs standing out of the water along the foot, and some clear of it
            assert!(dry > 100, "{name}: {dry} places of rock out of the sea");
            assert!(islets > 5, "{name}: {islets} places of rock off the foot");
            // the coves: bare shoulders over the sand, and boulders where the sand meets them; at a wall behind the
            // beach they give way to the wall's heaps (`back_wall.rs`), which are landmarks
            assert!(
                shoulders > 10,
                "{name}: {shoulders} places of bare shoulder"
            );
            let heaps = with
                .surface
                .landmarks(&with.relief().samples)
                .iter()
                .filter(|mark| mark.kind() == LandmarkKind::SlateBoulders)
                .count();
            assert!(
                boulders > 10 || heaps > 0,
                "{name}: {boulders} places of boulder and {heaps} heaps"
            );
        }
    }
}

#[test]
fn a_chalk_and_a_dutch_start_have_no_rock_at_their_foot() {
    for coast in [Coast::Chalk, Coast::Dutch] {
        let start = Start::new(30, 26).unwrap().with_coast(coast);
        let map = TileMap::started(&start, 2);
        let (with, without) = (Layout::new(&map, 2), Layout::bare_of_reefs(&map, 2));
        for (point, _) in places(&with) {
            assert_eq!(with.surface.height(point), without.surface.height(point));
        }
    }
}
