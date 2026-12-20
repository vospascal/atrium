//! The path over ground of a made-up height, for the high ground that is coming: a 100 m cliff with a
//! dry valley cut through it, a valley that bends and a ridge that bends, each on a map of pasture;
//! and on flat ground every step costs what its ground does, to the bit, so the path of a map with
//! no slopes is what it was before the search asked the ground.

use super::*;
use crate::api::TileMap;

/// A map of `columns` by `rows` tiles of pasture.
fn pasture(columns: usize, rows: usize) -> TileMap {
    let row = vec!["pa"; columns].join(" ");
    TileMap::parse(&vec![row; rows].join("\n")).expect("a map of pasture")
}

/// The lowest and the highest corner of the centres of `map`'s hexes.
fn corners(map: &TileMap) -> (Point, Point) {
    map.hexes().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(low, high), (hex, _)| {
            let centre = hex.centre();
            (
                Point::new(low.x.min(centre.x), low.y.min(centre.y)),
                Point::new(high.x.max(centre.x), high.y.max(centre.y)),
            )
        },
    )
}

/// The hex of `map` whose centre is nearest `point`.
fn nearest(map: &TileMap, point: Point) -> Hex {
    map.hexes()
        .map(|(hex, _)| hex)
        .min_by(|one, other| {
            one.centre()
                .distance(point)
                .total_cmp(&other.centre().distance(point))
        })
        .expect("a map with hexes")
}

/// The generated path's line over `map` from `start` to `end`, the ground's height being `height`:
/// what `build` lays, between ends given rather than chosen. `None` when they cannot be joined.
fn walked_between(
    map: &TileMap,
    height: &(dyn Fn(Point) -> f64 + Sync),
    start: Hex,
    end: Hex,
) -> Option<Vec<Point>> {
    let links = Links::new(map, 1);
    let grounds = Grounds::new(map, &links);
    let warp = Warp::new(map, 1, &[]);
    let ground = Ground {
        height,
        warp: &warp,
        earlier: None,
    };
    let (mut terrain, _) = Terrain::new(&grounds, &links, &[], &ground);
    let world = World {
        grounds: &grounds,
        links: &links,
        lines: &[],
        chains: &[],
        ground: &ground,
    };
    found(&mut terrain, &world, Some((start, end)), |_| None).map(|path| path.line)
}

/// The heights of `line` cut every metre.
fn heights_along(line: &[Point], height: impl Fn(Point) -> f64) -> Vec<f64> {
    walking::cut(line, 1.0).into_iter().map(height).collect()
}

#[test]
fn on_flat_ground_every_step_costs_what_its_ground_does_to_the_bit() {
    let mut maps: Vec<TileMap> = (1..=6).map(crate::layout::tests::every_kind).collect();
    maps.push(TileMap::started(
        &crate::Start::new(30, 26).expect("a start of this size"),
        1,
    ));
    let mut crests = 0;
    for (index, map) in maps.iter().enumerate() {
        let links = Links::new(map, 1);
        let grounds = Grounds::new(map, &links);
        let warp = Warp::new(map, 1, &[]);
        // the dikes' lines, whose crests the path walks along
        let lines = crate::layout::Layout::new(map, 1).lines;
        crests += lines
            .iter()
            .filter(|line| line.kind == TileKind::Dike)
            .map(|line| line.stretches.len())
            .sum::<usize>();
        for level in [0.0, 3.7] {
            let ground = Ground {
                height: &|_| level,
                warp: &warp,
                earlier: None,
            };
            let (terrain, _) = Terrain::new(&grounds, &links, &lines, &ground);
            let mut steps = 0;
            for (hex, _) in grounds.kinds() {
                for entry in std::iter::once(None).chain((0..6).map(Some)) {
                    for ((next, back), cost) in terrain.steps((hex, entry)) {
                        let back = back.expect("a step comes in by a door");
                        let by_ground = terrain.entering(next, back).expect("a step it may take");
                        assert_eq!(cost.to_bits(), by_ground.to_bits(), "map {index}");
                        steps += 1;
                    }
                }
                // and an end may leave by any door on the rim, as before
                assert!((0..6).all(
                    |direction| !terrain.is_enterable(hex) || terrain.walks_to(hex, direction)
                ));
            }
            assert!(steps > 0, "map {index}");
        }
    }
    assert!(
        crests > 0,
        "the maps have dikes, so a step along a crest is costed too"
    );
}

#[test]
fn a_100_m_cliff_is_gone_down_by_its_dry_valley_and_never_down_its_face() {
    let map = pasture(36, 40);
    let (low, high) = corners(&map);
    // the beach in the south at 2 m, the top in the north at 100 m, the face between 20 m wide
    let foot = low.y + 250.0;
    let top = foot + 20.0;
    let middle = (low.x + high.x) / 2.0;
    let cliff = |point: Point| 2.0 + 98.0 * ((point.y - foot) / (top - foot)).clamp(0.0, 1.0);
    // a dry valley cut north into the top, its floor 30 m wide rising 1 in 5 from the beach, its
    // sides 1 in 1
    let valley = |point: Point| {
        let floor = 2.0 + 0.2 * (point.y - foot).max(0.0);
        floor + ((point.x - middle).abs() - 15.0).max(0.0)
    };
    let with_valley = |point: Point| cliff(point).min(valley(point));
    let (start, end) = (nearest(&map, high), nearest(&map, low));
    assert!(with_valley(start.centre()) > 99.0 && with_valley(end.centre()) < 3.0);

    let line = walked_between(&map, &with_valley, start, end).expect("down the valley");
    let (gradient, _) = steepest(&line, with_valley).expect("a line");
    assert!(gradient <= STEEPEST, "{gradient}");
    // where it goes down past the foot of the face it is on the valley's floor
    for point in walking::cut(&line, 1.0) {
        if point.y > foot - 5.0 && point.y < top + 50.0 {
            assert!(
                (point.x - middle).abs() < 25.0,
                "off the valley's floor at {point:?}"
            );
        }
    }
    // and the valley is the way: without it there is no way down
    assert!(walked_between(&map, &cliff, start, end).is_none());
}

#[test]
fn a_path_round_a_valley_that_bends_back_keeps_to_its_floor_and_not_over_the_spur() {
    let map = pasture(24, 24);
    let (low, high) = corners(&map);
    // a valley cut into ground 45 m high, bending in half a circle of 250 m from the south side of
    // the map round to the south side again: its floor 60 m wide, from 5 m at both feet to 15 m at
    // the top of the bend, its sides rising 1 in 3, which a person walks; the spur inside the bend
    // is 45 m high, and the straight way between the feet goes over it
    let centre = Point::new((low.x + high.x) / 2.0, low.y);
    let height = |point: Point| {
        let across = point - centre;
        let around = across.y.atan2(across.x).clamp(0.0, std::f64::consts::PI);
        let floor = 5.0 + 10.0 * around.sin();
        let off = (across.length() - 250.0).abs();
        (floor + (off - 30.0).max(0.0) / 3.0).min(45.0)
    };
    let start = nearest(&map, centre + Point::new(-250.0, 0.0));
    let end = nearest(&map, centre + Point::new(250.0, 0.0));
    let line = walked_between(&map, &height, start, end).expect("round the valley");
    let heights = heights_along(&line, height);
    let highest = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // a hex is 29 m across, so the path keeps to the floor give or take a few metres of its sides
    assert!(highest < 25.0, "climbed to {highest:.1} m");
    assert!(steepest(&line, height).expect("a line").0 <= STEEPEST);
}

#[test]
fn a_path_along_a_ridge_that_bends_back_keeps_to_the_ridge_and_off_the_low_ground_inside_it() {
    let map = pasture(24, 24);
    let (low, high) = corners(&map);
    // a ridge 60 m high bending in half a circle of 250 m from the south side of the map, its crest
    // 60 m wide, its sides falling 1 in 3 to the low ground at 2 m; the straight way between its
    // feet crosses the low ground inside the bend
    let centre = Point::new((low.x + high.x) / 2.0, low.y);
    let height = |point: Point| {
        let off = ((point - centre).length() - 250.0).abs();
        (60.0 - (off - 30.0).max(0.0) / 3.0).max(2.0)
    };
    let start = nearest(&map, centre + Point::new(-250.0, 0.0));
    let end = nearest(&map, centre + Point::new(250.0, 0.0));
    let line = walked_between(&map, &height, start, end).expect("along the ridge");
    let heights = heights_along(&line, height);
    let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
    // without the slopes the path goes straight across the low ground at 2 m; with them it keeps to
    // the ridge, leaving its crest only along its side at a grade of 1 in 10 or so (`walking::EASY`)
    assert!(lowest > 45.0, "went down to {lowest:.1} m");
    assert!(steepest(&line, height).expect("a line").0 <= STEEPEST);
}
