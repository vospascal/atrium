//! The water of the lakes on real layouts: the start map, whose broad river comes in from the
//! east rim and leaves by a mouth into the sea in the west, and small maps drawn by hand.

use crate::api::TileMap;
use crate::fixtures::started_layouts;
use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind};
use crate::layout::{Chain, Layout};
use crate::point::Point;

use crate::layout::tests::surrounded;

fn start() -> &'static Layout {
    &started_layouts()
        .iter()
        .find(|started| (started.columns, started.rows, started.seed) == (30, 26, 1))
        .expect("the start map of 30 by 26 at seed 1")
        .layout
}

fn is_lake(layout: &Layout, point: Point) -> bool {
    layout.surface.ground(point) == Some(TileKind::Lake)
}

fn is_sea(layout: &Layout, point: Point) -> bool {
    layout
        .surface
        .ground(point)
        .is_some_and(|ground| matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea))
}

/// How deep the water is at `point`.
fn depth(layout: &Layout, point: Point) -> f64 {
    -layout.surface.height(point).unwrap_or(0.0).min(0.0)
}

/// The river's speed at the rim, from the kind.
fn river_speed() -> f64 {
    match rules(TileKind::Lake).role {
        Role::OpenWater(bed) => bed.inflow_speed,
        _ => unreachable!("a lake is open water"),
    }
}

/// The lake of the start map that carries the river: the largest.
fn river(layout: &Layout) -> &crate::layout::Region {
    layout
        .regions
        .iter()
        .filter(|region| region.ground == TileKind::Lake)
        .max_by_key(|region| region.sixth_count)
        .expect("a lake")
}

/// The chains where a lake meets the sea.
fn mouths(layout: &Layout) -> Vec<&Chain> {
    layout
        .chains
        .iter()
        .filter(|chain| {
            let (one, other) = chain.grounds;
            let sea =
                |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea);
            let open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
            open(one) && open(other) && sea(one) != sea(other)
        })
        .collect()
}

/// The water that goes east through the line `x` = `at` across the river, in cubic metres a second:
/// speed along x times depth, summed over 0.25 m of the line a time.
fn discharge_through(layout: &Layout, at: f64) -> f64 {
    let region = river(layout);
    let (low, high) = region
        .rings
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| {
            (low.min(point.y), high.max(point.y))
        });
    let mut total = 0.0;
    let mut y = low;
    while y < high {
        let point = Point::new(at, y);
        if is_lake(layout, point) {
            total += layout.lakes.velocity(point)[0] * depth(layout, point) * 0.25;
        }
        y += 0.25;
    }
    total
}

#[test]
fn what_flows_through_three_cross_sections_of_the_river_is_the_same_within_a_few_percent() {
    let layout = start();
    let region = river(layout);
    let (west, east) = region
        .rings
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| {
            (low.min(point.x), high.max(point.x))
        });
    // Between the mouth and the rim, well away from both, and from where lines join it.
    let sections: Vec<f64> = [0.35, 0.5, 0.65]
        .iter()
        .map(|share| west + (east - west) * share)
        .collect();
    let through: Vec<f64> = sections
        .iter()
        .map(|at| discharge_through(layout, *at))
        .collect();
    // Westwards, so negative, and a river: tens of cubic metres a second.
    for discharge in &through {
        assert!(*discharge < -20.0, "{through:?}");
    }
    let mean = through.iter().sum::<f64>() / 3.0;
    for discharge in &through {
        assert!(
            (discharge - mean).abs() / mean.abs() < 0.04,
            "{through:?} at {sections:?}"
        );
    }
}

#[test]
fn the_river_runs_at_the_speed_of_a_lowland_river_where_it_comes_in_at_the_rim() {
    let layout = start();
    let region = river(layout);
    let hexes: Vec<Hex> = layout.hexes.iter().map(|(hex, _)| *hex).collect();
    // Points 1.5 m inside the lake along the rim edges it touches: the water there runs in at the
    // river's speed along one way, the way the stretch faces, so the mean velocity has that length.
    let mut velocities = Vec::new();
    for hex in &hexes {
        let corners = hex.corner_points();
        for side in 0..6 {
            if hexes.contains(&hex.neighbour(side)) {
                continue;
            }
            let (from, to) = (corners[side], corners[(side + 1) % 6]);
            let outward = rim_normal(hex.centre(), from, to);
            let steps = from.distance(to).floor() as usize;
            for step in 0..steps {
                let on_rim = from + (to - from) * ((step as f64 + 0.5) / steps as f64);
                let point = on_rim - outward * 1.5;
                if point.inside(&region.rings) && is_lake(layout, point) {
                    velocities.push(layout.lakes.velocity(point));
                }
            }
        }
    }
    assert!(
        velocities.len() > 20,
        "{} points along the rim",
        velocities.len()
    );
    let count = velocities.len() as f64;
    let mean = [
        velocities.iter().map(|v| v[0]).sum::<f64>() / count,
        velocities.iter().map(|v| v[1]).sum::<f64>() / count,
    ];
    let along = mean[0].hypot(mean[1]);
    assert!(
        (along - river_speed()).abs() < 0.1 * river_speed(),
        "{along} against {}",
        river_speed()
    );
    // And it runs in, not along the rim: west to east at the east rim of this map.
    assert!(
        mean[0] < 0.0 && mean[0].abs() > 3.0 * mean[1].abs(),
        "{mean:?}"
    );
}

/// The unit vector pointing out of the map from the edge `from`-`to` of the hex at `centre`.
fn rim_normal(centre: Point, from: Point, to: Point) -> Point {
    let outward = (from + to) * 0.5 - centre;
    outward * (1.0 / outward.length())
}

#[test]
fn at_the_mouth_the_water_runs_into_the_sea() {
    let layout = start();
    let mouths = mouths(layout);
    assert!(
        !mouths.is_empty(),
        "the start map has a lake that meets the sea"
    );
    let mut checked = 0;
    for chain in mouths {
        for pair in chain.line.windows(2) {
            let length = pair[0].distance(pair[1]);
            if length < 1e-6 {
                continue;
            }
            let along = (pair[1] - pair[0]) * (1.0 / length);
            let across = Point::new(-along.y, along.x);
            for step in 0..(length as usize) {
                let on_chain = pair[0] + along * (step as f64 + 0.5);
                // The sides of the chain, 2 m off: one is the lake and one the sea.
                let (lake_side, sea_side) = if is_lake(layout, on_chain + across * 2.0)
                    && is_sea(layout, on_chain - across * 2.0)
                {
                    (across, across * -1.0)
                } else if is_lake(layout, on_chain - across * 2.0)
                    && is_sea(layout, on_chain + across * 2.0)
                {
                    (across * -1.0, across)
                } else {
                    continue;
                };
                let velocity = layout.lakes.velocity(on_chain + lake_side * 2.0);
                let into_the_sea = velocity[0] * sea_side.x + velocity[1] * sea_side.y;
                assert!(
                    into_the_sea > 0.0,
                    "{velocity:?} at the mouth {on_chain:?}, towards the sea {sea_side:?}"
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 10, "{checked}");
}

/// The lake points of `layout` on a grid 3 m apart, with their velocity.
fn lake_points(layout: &Layout) -> Vec<(Point, [f64; 2])> {
    let mut found = Vec::new();
    let mut y = layout.bounds.0.y;
    while y < layout.bounds.1.y {
        let mut x = layout.bounds.0.x;
        while x < layout.bounds.1.x {
            let point = Point::new(x, y);
            if is_lake(layout, point) {
                found.push((point, layout.lakes.velocity(point)));
            }
            x += 3.0;
        }
        y += 3.0;
    }
    found
}

#[test]
fn a_lake_with_no_outlet_stands_still_with_a_stream_running_into_it_or_the_rim_beside_it() {
    // A stream into a lake in the middle of the map, and one at the rim: nowhere for the water to
    // go, so none moves, exactly.
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), TileKind::Stream),
        (Hex::new(1, 0), TileKind::Lake),
    ]);
    let rim = TileMap::parse("st st st la\n").unwrap();
    for seed in 1..=6 {
        for map in [&map, &rim] {
            let layout = Layout::new(map, seed);
            let points = lake_points(&layout);
            assert!(
                points.len() > 20,
                "seed {seed}: {} lake points",
                points.len()
            );
            assert!(
                points.iter().all(|(_, velocity)| *velocity == [0.0, 0.0]),
                "seed {seed}"
            );
        }
    }
}

#[test]
fn a_lake_on_the_way_to_the_sea_that_a_stream_runs_into_and_another_leaves_moves_from_the_one_to_the_other(
) {
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), TileKind::Stream),
        (Hex::new(1, 0), TileKind::Lake),
        (Hex::new(2, 0), TileKind::Stream),
        (Hex::new(3, 0), TileKind::Sea),
    ]);
    let mut moving = 0;
    for seed in 1..=6 {
        let layout = Layout::new(&map, seed);
        // The lake's own end of each stream: the one the water arrives by and the one it leaves by.
        let streams: Vec<&crate::layout::Line> = layout
            .lines
            .iter()
            .filter(|line| line.kind == TileKind::Stream)
            .collect();
        assert_eq!(streams.len(), 2, "seed {seed}");
        let in_lake = |point: Point| {
            layout.regions.iter().any(|region| {
                region.ground == TileKind::Lake
                    && region
                        .rings
                        .iter()
                        .any(|ring| point.distance_to_line(ring, true) <= 0.5)
            })
        };
        let arrives = streams.iter().find(|line| {
            let end = match line.flow.unwrap() {
                crate::layout::Flow::Forward => *line.points.last().unwrap(),
                crate::layout::Flow::Backward => line.points[0],
            };
            in_lake(end)
        });
        let leaves = streams.iter().find(|line| {
            let start = match line.flow.unwrap() {
                crate::layout::Flow::Forward => line.points[0],
                crate::layout::Flow::Backward => *line.points.last().unwrap(),
            };
            in_lake(start)
        });
        // The sea is the outlet, so the one stream runs into the lake and the other out of it.
        let (Some(arrives), Some(leaves)) = (arrives, leaves) else {
            panic!("seed {seed}: the lake has no stream running into it and another out of it");
        };
        let (from, to) = (
            match arrives.flow.unwrap() {
                crate::layout::Flow::Forward => *arrives.points.last().unwrap(),
                crate::layout::Flow::Backward => arrives.points[0],
            },
            match leaves.flow.unwrap() {
                crate::layout::Flow::Forward => leaves.points[0],
                crate::layout::Flow::Backward => *leaves.points.last().unwrap(),
            },
        );
        // The water goes from the one end to the other: on average along the way between them.
        let along = (to - from) * (1.0 / from.distance(to));
        let points = lake_points(&layout);
        let mean: f64 = points
            .iter()
            .map(|(_, velocity)| velocity[0] * along.x + velocity[1] * along.y)
            .sum::<f64>()
            / points.len() as f64;
        assert!(mean > 0.0, "seed {seed}: {mean}");
        // And it is the water of one small stream, not of a river: well under the river's speed.
        assert!(
            points
                .iter()
                .all(|(_, velocity)| velocity[0].hypot(velocity[1]) < river_speed()),
            "seed {seed}"
        );
        moving += 1;
    }
    assert_eq!(moving, 6);
}

/// The discharge of lake `region` through the line across it at `at` (along x when `along_x`, in
/// cubic metres a second towards the greater x or y).
fn discharge_across(layout: &Layout, at: f64, along_x: bool) -> f64 {
    let (low, high) = (
        if along_x {
            layout.bounds.0.y
        } else {
            layout.bounds.0.x
        },
        if along_x {
            layout.bounds.1.y
        } else {
            layout.bounds.1.x
        },
    );
    let mut total = 0.0;
    let mut position = low;
    while position < high {
        let point = if along_x {
            Point::new(at, position)
        } else {
            Point::new(position, at)
        };
        if is_lake(layout, point) {
            let velocity = layout.lakes.velocity(point);
            total += velocity[usize::from(!along_x)] * depth(layout, point) * 0.25;
        }
        position += 0.25;
    }
    total
}

#[test]
fn a_lake_across_the_map_is_a_river_that_comes_in_at_one_rim_and_leaves_at_the_other() {
    // A row of lake tiles from rim to rim, with no sea: the seed picks which way it flows, and every
    // sample of the water flows that way.
    let text = "pa pa pa pa pa pa pa pa\n la la la la la la la la\npa pa pa pa pa pa pa pa\n";
    let map = TileMap::parse(text).unwrap();
    let mut eastwards = 0;
    let mut westwards = 0;
    for seed in 1..=12 {
        let layout = Layout::new(&map, seed);
        let points = lake_points(&layout);
        let moving: Vec<&(Point, [f64; 2])> = points
            .iter()
            .filter(|(_, velocity)| velocity[0].hypot(velocity[1]) > 0.1)
            .collect();
        assert!(
            moving.len() * 2 > points.len(),
            "seed {seed}: it runs through"
        );
        let way = moving[0].1[0].signum();
        // The same way along the whole of the river (not at the banks, where it is slowing).
        let across = moving.iter().filter(|(_, v)| v[0].signum() == way).count();
        assert!(
            across * 10 > moving.len() * 9,
            "seed {seed}: {across} of {}",
            moving.len()
        );
        if way > 0.0 {
            eastwards += 1;
        } else {
            westwards += 1;
        }
        // The same discharge through sections along the river, to 8 %: it is 5 cells of 4 m across
        // here, and the sections add up the true depth, which the cells only take at their middles.
        let (west, east) = (layout.bounds.0.x, layout.bounds.1.x);
        let through: Vec<f64> = [0.3, 0.5, 0.7]
            .iter()
            .map(|share| discharge_across(&layout, west + (east - west) * share, true))
            .collect();
        let mean = through.iter().sum::<f64>() / 3.0;
        assert!(
            through.iter().all(|q| (q - mean).abs() < 0.08 * mean.abs()),
            "seed {seed}: {through:?}"
        );
        // The water of a lake one tile wide is squeezed where it narrows and at the corners of its
        // shore, where ideal flow is fastest: well under five times the river's speed.
        let fastest = moving
            .iter()
            .map(|(_, v)| v[0].hypot(v[1]))
            .fold(0.0, f64::max);
        assert!(fastest < 5.0 * river_speed(), "seed {seed}: {fastest}");
    }
    assert!(
        eastwards > 0 && westwards > 0,
        "{eastwards} east, {westwards} west"
    );
}

#[test]
fn a_river_across_a_map_with_a_sea_leaves_by_the_rim_nearer_the_sea() {
    // The lake runs from the top rim to the bottom one, with the sea in the south-west corner: the
    // water leaves by the bottom, whatever the seed.
    let text = "pa pa pa la pa pa pa\n pa pa pa la pa pa pa\npa pa pa la pa pa pa\n pa pa pa la pa pa pa\npa pa pa la pa pa pa\n pa pa pa la pa pa pa\nse se pa la pa pa pa\n se se pa la pa pa pa\nse se pa la pa pa pa\n";
    let map = TileMap::parse(text).unwrap();
    for seed in 1..=8 {
        let layout = Layout::new(&map, seed);
        let points = lake_points(&layout);
        assert!(points.len() > 30, "seed {seed}");
        // The two ends of the lake, and the nearer to the sea.
        let low = points
            .iter()
            .map(|(point, _)| point.y)
            .fold(f64::INFINITY, f64::min);
        let high = points
            .iter()
            .map(|(point, _)| point.y)
            .fold(f64::NEG_INFINITY, f64::max);
        let sea: Vec<Point> = {
            let mut found = Vec::new();
            let mut y = layout.bounds.0.y;
            while y < layout.bounds.1.y {
                let mut x = layout.bounds.0.x;
                while x < layout.bounds.1.x {
                    if is_sea(&layout, Point::new(x, y)) {
                        found.push(Point::new(x, y));
                    }
                    x += 6.0;
                }
                y += 6.0;
            }
            found
        };
        assert!(!sea.is_empty(), "seed {seed}");
        let sea_y = sea.iter().map(|point| point.y).sum::<f64>() / sea.len() as f64;
        let towards = if (sea_y - low).abs() < (sea_y - high).abs() {
            -1.0
        } else {
            1.0
        };
        let mean: f64 =
            points.iter().map(|(_, v)| v[1] * towards).sum::<f64>() / points.len() as f64;
        assert!(mean > 0.2, "seed {seed}: {mean} towards y {towards}");
    }
}

#[test]
fn the_field_has_no_step_at_the_edge_of_a_cell_or_a_piece() {
    // Along lines across and along the river, a centimetre at a time: the velocity at one point
    // and the next differ by what a centimetre of a smooth field does, not by a jump. The cells
    // are 4 m and the pieces 128 m, and a line of 600 m crosses many of both.
    let layout = start();
    let mut worst: f64 = 0.0;
    let mut compared = 0;
    for offset in [-460.0, -440.0, -400.0, -380.0, -340.0, -300.0] {
        for along_x in [true, false] {
            let mut last: Option<[f64; 2]> = None;
            let mut position = if along_x { 200.0 } else { -520.0 };
            let end = if along_x { 890.0 } else { -250.0 };
            // Along y a vertical line at an x between the mouth and the rim.
            let at = if along_x {
                offset
            } else {
                300.0 + (offset + 460.0) * 2.0
            };
            while position < end {
                let point = if along_x {
                    Point::new(position, at)
                } else {
                    Point::new(at, position)
                };
                if is_lake(layout, point) && depth(layout, point) > 0.2 {
                    let now = layout.lakes.velocity(point);
                    if let Some(before) = last {
                        worst =
                            worst.max((now[0] - before[0]).abs().max((now[1] - before[1]).abs()));
                        compared += 1;
                    }
                    last = Some(now);
                } else {
                    last = None;
                }
                position += 0.01;
            }
        }
    }
    assert!(compared > 20_000, "{compared} steps compared");
    // A smooth field with the speeds of this river (a metre a second in a few metres at the
    // most) changes by a hundredth of that in a centimetre.
    assert!(
        worst < 0.012,
        "the velocity jumps by {worst} in a centimetre"
    );
}

#[test]
fn the_banks_let_nothing_through_on_the_whole_and_the_water_goes_mostly_along_them() {
    // Round the shore of the river, but not at the rim or the mouth: the flow through it, summed, is
    // nothing next to the river's 50 m3/s (the grid is square and the shore slants, so the water
    // sometimes goes in and sometimes out), and the part of the velocity across the shore, 75 cm
    // in, is a small share of the speed.
    let layout = start();
    let region = river(layout);
    let (mut flux, mut across, mut speeds, mut count) = (0.0, 0.0, 0.0, 0);
    for ring in &region.rings {
        for index in 0..ring.len() {
            let (from, to) = (ring[index], ring[(index + 1) % ring.len()]);
            let length = from.distance(to);
            if length < 1e-6 {
                continue;
            }
            let steps = length.ceil() as usize;
            let along = (to - from) * (1.0 / length);
            // The rings run counter-clockwise: the water is on the left, the bank to the right.
            let outward = Point::new(along.y, -along.x);
            for step in 0..steps {
                let point = from + along * ((step as f64 + 0.5) * length / steps as f64);
                let inside = point - outward * 0.75;
                let beyond = point + outward * 3.0;
                // Not the rim (no map beyond) and not the mouth (the sea beyond).
                if !is_lake(layout, inside)
                    || layout
                        .surface
                        .ground(beyond)
                        .is_none_or(|ground| matches!(rules(ground).role, Role::OpenWater(_)))
                {
                    continue;
                }
                let velocity = layout.lakes.velocity(inside);
                let normal = velocity[0] * outward.x + velocity[1] * outward.y;
                flux += normal * depth(layout, inside) * length / steps as f64;
                across += normal.abs();
                speeds += velocity[0].hypot(velocity[1]);
                count += 1;
            }
        }
    }
    assert!(count > 1000, "{count} points along the shore");
    assert!(
        flux.abs() < 0.02 * 50.0,
        "{flux} m3/s through the banks in all"
    );
    assert!(
        across < 0.3 * speeds,
        "{across} across against {speeds} along and across"
    );
}
