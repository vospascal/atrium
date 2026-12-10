//! The mouth of a river, where a lake meets the sea: the water runs on through it, and so does the
//! bed. The border between the lake and the sea is no shore, so the depth does not fall to nothing
//! on it, and the two beds are joined smoothly (`layout/height/bed.rs`).
//!
//! The start maps of 30 by 26 tiles have each a river that leaves a lake by a mouth into the sea.
use crate::fixtures::{laid_out, started_layouts, START_SEEDS};
use crate::kinds::{rules, Role, TileKind};
use crate::layout::{Chain, Layout};
use crate::meet::Border;
use crate::point::Point;

fn is_open(ground: TileKind) -> bool {
    matches!(rules(ground).role, Role::OpenWater(_))
}

fn mouths(layout: &Layout) -> Vec<&Chain> {
    layout
        .chains
        .iter()
        .filter(|chain| is_open(chain.grounds.0) && is_open(chain.grounds.1))
        .collect()
}

/// The distance from `point` to the nearest shore of land.
fn land_distance(layout: &Layout, point: Point) -> f64 {
    layout
        .chains
        .iter()
        .filter(|chain| is_open(chain.grounds.0) != is_open(chain.grounds.1))
        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
        .fold(f64::INFINITY, f64::min)
}

fn depth(layout: &Layout, point: Point) -> f64 {
    -layout.surface.height(point).unwrap_or(0.0).min(0.0)
}

/// The middle of the mouth: the point of its chain farthest from land, and the unit vector from the
/// sea into the river there.
fn middle(layout: &Layout, chain: &Chain) -> (Point, Point) {
    let mut best = (f64::NEG_INFINITY, chain.line[0]);
    for pair in chain.line.windows(2) {
        let length = pair[0].distance(pair[1]);
        let steps = (length / 1.0).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let point = pair[0] + (pair[1] - pair[0]) * (step as f64 / steps as f64);
            let from = land_distance(layout, point);
            if from > best.0 {
                best = (from, point);
            }
        }
    }
    let first = chain.line[0];
    let last = *chain.line.last().unwrap();
    let along = (last - first) * (1.0 / first.distance(last));
    let mut into = Point::new(-along.y, along.x);
    let probe = best.1 + into * 3.0;
    if layout.surface.ground(probe) != Some(TileKind::Lake) {
        into = into * -1.0;
    }
    (best.1, into)
}

/// The seeds of the start maps of 30 by 26 tiles, with their layouts.
fn starts() -> impl Iterator<Item = (u64, &'static Layout)> {
    started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
        .map(|started| (started.seed, &started.layout))
}

fn bed_of(ground: TileKind) -> crate::kinds::Bed {
    match rules(ground).role {
        Role::OpenWater(bed) => bed,
        _ => unreachable!("open water"),
    }
}

/// How the bed of `ground` was read before a mouth was a thing: the distance to the nearest chain
/// the ground is on one side of, at the slope, down to the deepest.
fn depth_before_mouths(layout: &Layout, point: Point, ground: TileKind) -> f64 {
    let bed = bed_of(ground);
    let from_shore = layout
        .chains
        .iter()
        .filter(|chain| chain.grounds.0 == ground || chain.grounds.1 == ground)
        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
        .fold(f64::INFINITY, f64::min);
    (from_shore * bed.slope).min(bed.deepest)
}

#[test]
fn along_the_middle_of_a_mouth_the_depth_runs_on_from_the_river_to_the_sea_and_never_falls_away() {
    let (lake, sea) = (bed_of(TileKind::Lake), bed_of(TileKind::Sea));
    let mut seeds = 0;
    for (seed, layout) in starts() {
        seeds += 1;
        let chain = mouths(layout)[0];
        let (centre, into) = middle(layout, chain);
        // What each bed is where the channel is farthest from land: the least of the two is what
        // the depth along the middle must not drop below.
        let from_land = land_distance(layout, centre);
        let floor = (from_land * lake.slope)
            .min(lake.deepest)
            .min((from_land * sea.slope).min(sea.deepest));
        assert!(
            floor > 1.4,
            "seed {seed}: a mouth wide enough to be a river's: {floor}"
        );
        let mut before = f64::INFINITY;
        let mut previous: Option<f64> = None;
        // From 60 m out at sea to 60 m inside the river, every metre.
        for step in 0..=120 {
            let offset = f64::from(step) - 60.0;
            let point = centre + into * offset;
            let here = depth(layout, point);
            assert!(
                here >= floor - 0.05,
                "seed {seed}: {here} at {offset} m, the beds are {floor} at the middle"
            );
            // It does not rise again towards the river: the sea is the deeper bed.
            if let Some(last) = previous {
                assert!(
                    here <= last + 0.01 && last - here < 0.1,
                    "seed {seed}: {last} then {here} at {offset} m"
                );
            }
            previous = Some(here);
            before = before.min(here);
        }
        // On the border itself: no dip between the two sides, 5 m either side of it.
        let on_the_border = depth(layout, centre);
        let (sea_side, lake_side) = (
            depth(layout, centre - into * 5.0),
            depth(layout, centre + into * 5.0),
        );
        assert!(
            on_the_border >= lake_side.min(sea_side) - 0.01
                && on_the_border <= lake_side.max(sea_side) + 0.01,
            "seed {seed}: {sea_side} {on_the_border} {lake_side}"
        );
        // Half of each bed, on the border where the land is farther than either bed reaches.
        let half = 0.5 * (lake.deepest + sea.deepest);
        assert!(
            (on_the_border - half).abs() < 0.02,
            "seed {seed}: {on_the_border} is not {half}"
        );
    }
    assert!(seeds as u64 == START_SEEDS, "{seeds} seeds");
}

#[test]
fn across_the_border_of_a_mouth_the_water_is_shallow_at_both_banks_and_deep_in_the_middle() {
    for (seed, layout) in starts() {
        let chain = mouths(layout)[0];
        // Nothing stands on a mouth: its border is the one that draws nothing.
        assert_eq!(chain.border, Some(Border::Fade), "seed {seed}");
        let (centre, _) = middle(layout, chain);
        let end_depth = |from_end: usize| {
            // 2 m along the chain from its end, where it meets land.
            let points = &chain.line;
            let (end, next) = if from_end == 0 {
                (points[0], points[1])
            } else {
                (points[points.len() - 1], points[points.len() - 2])
            };
            let toward = (next - end) * (1.0 / end.distance(next));
            depth(layout, end + toward * 2.0)
        };
        for end in 0..2 {
            assert!(
                end_depth(end) < 0.5,
                "seed {seed}: {} 2 m along from end {end}",
                end_depth(end)
            );
        }
        assert!(
            depth(layout, centre) > 1.9,
            "seed {seed}: {}",
            depth(layout, centre)
        );
    }
}

#[test]
fn the_depth_has_no_step_across_the_border_of_a_mouth() {
    for (seed, layout) in starts() {
        let chain = mouths(layout)[0];
        // Along the whole border, two points 0.2 m apart on its two sides are as deep as each
        // other to within what the beds' slopes allow over that distance.
        let mut checked = 0;
        for pair in chain.line.windows(2) {
            let along = pair[1] - pair[0];
            let length = pair[0].distance(pair[1]);
            let normal = Point::new(-along.y, along.x) * (0.1 / length);
            for step in 0..4 {
                let point = pair[0] + along * (f64::from(step) / 4.0);
                let (one, other) = (depth(layout, point + normal), depth(layout, point - normal));
                // 0.2 m at a slope of 0.2 at most is 0.04.
                assert!(
                    (one - other).abs() < 0.05,
                    "seed {seed}: {one} against {other} at {point:?}"
                );
                checked += 1;
            }
        }
        assert!(checked > 100, "seed {seed}: {checked}");
    }
}

/// The points of the open water of `layout`, `spacing` metres apart.
fn open_water_points(layout: &Layout, spacing: f64) -> Vec<(Point, TileKind)> {
    let (low, high) = layout.bounds;
    let mut found = Vec::new();
    let mut north = low.y;
    while north < high.y {
        let mut east = low.x;
        while east < high.x {
            let point = Point::new(east, north);
            if let Some(ground) = layout.surface.ground(point) {
                if is_open(ground) {
                    found.push((point, ground));
                }
            }
            east += spacing;
        }
        north += spacing;
    }
    found
}

/// The maps with no mouth: a lake in pasture, a sea in pasture, and a coast with a lake that does not
/// reach it. Each with the hash (FNV-1a, over the bits) of the height every 3 m over the whole map,
/// taken before a mouth was a thing, with the number of samples that are open water.
const NO_MOUTH: [(&str, u64, u64, usize); 3] = [
    (
        "pa pa pa pa pa\n pa la la la pa\npa la la la pa\n pa la la la pa\npa pa pa pa pa\n",
        3,
        6294177159436535751,
        719,
    ),
    (
        "pa pa pa pa pa\n pa se se se pa\npa se se se pa\n pa se se se pa\npa pa pa pa pa\n",
        3,
        17207687406282457046,
        719,
    ),
    (
        "se se se pa pa\n se se se pa la\nse se pa pa la\n se se pa pa pa\nse pa pa pa pa\n",
        5,
        1330765674815803272,
        1045,
    ),
];

/// The hash of the height every 3 m of `layout`, and how many of the samples are open water.
fn height_hash(layout: &Layout) -> (u64, usize) {
    let (low, high) = layout.bounds;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut water = 0;
    let mut north = low.y;
    while north < high.y {
        let mut east = low.x;
        while east < high.x {
            let point = Point::new(east, north);
            let height = layout.surface.height(point).unwrap_or(f64::NAN);
            if layout.surface.ground(point).is_some_and(is_open) {
                water += 1;
            }
            for byte in height.to_bits().to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
            east += 3.0;
        }
        north += 3.0;
    }
    (hash, water)
}

#[test]
fn a_lake_that_does_not_meet_the_sea_and_a_sea_shore_with_no_river_are_as_deep_as_they_were() {
    for (text, seed, hash, water) in NO_MOUTH {
        let layout = laid_out(text, seed);
        assert!(mouths(layout).is_empty(), "{text}");
        assert_eq!(height_hash(layout), (hash, water), "{text}");
        assert!(water > 100, "{text}: {water}");
    }
}

#[test]
fn a_lake_that_is_not_the_rivers_is_as_deep_as_it_was_on_a_map_that_has_a_mouth() {
    // The start map's closed lake, in the south, a few tens of metres from the sea at the nearest
    // and with land between: its bed is its own, from its own shore.
    for (seed, layout) in starts().take(3) {
        let river_region = layout
            .regions
            .iter()
            .filter(|region| region.ground == TileKind::Lake)
            .max_by_key(|region| region.sixth_count)
            .unwrap();
        let mut checked = 0;
        for (point, ground) in open_water_points(layout, 3.0) {
            if ground != TileKind::Lake || point.inside(&river_region.rings) {
                continue;
            }
            let (now, then) = (
                depth(layout, point),
                depth_before_mouths(layout, point, ground),
            );
            assert!(
                (now - then).abs() < 1e-9,
                "seed {seed}: {now} against {then} at {point:?}"
            );
            checked += 1;
        }
        // Not every seed has another lake.
        if seed == 1 {
            assert!(checked > 20, "{checked}");
        }
    }
}
