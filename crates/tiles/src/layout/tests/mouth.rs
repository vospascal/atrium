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

/// The distance from `point` to the nearest shore of land, a sandbank in the water (`layout/bars`)
/// counted as land.
fn land_distance(layout: &Layout, point: Point) -> f64 {
    layout
        .chains
        .iter()
        .filter(|chain| is_open(chain.grounds.0) != is_open(chain.grounds.1))
        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
        .fold(f64::INFINITY, f64::min)
}

/// The distance from `point` to the nearest shore of the land, the sandbanks left out: a bank
/// is made by `layout/bars` and has no segments, as a chain grown from the map's hexes has.
fn shore_distance(layout: &Layout, point: Point) -> f64 {
    layout
        .chains
        .iter()
        .filter(|chain| is_open(chain.grounds.0) != is_open(chain.grounds.1))
        .filter(|chain| !chain.segments.is_empty())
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
            let from = shore_distance(layout, point);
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
    bed.depth_at(from_shore)
}

#[test]
fn along_the_middle_of_a_mouth_the_depth_runs_on_from_the_river_to_the_sea_and_never_falls_away() {
    let (lake, sea) = (bed_of(TileKind::Lake), bed_of(TileKind::Sea));
    let mut seeds = 0;
    for (seed, layout) in starts() {
        seeds += 1;
        let chain = mouths(layout)[0];
        let (centre, into) = middle(layout, chain);
        // What each bed is where the channel is farthest from the shore: the least of the two.
        let from_shore = shore_distance(layout, centre);
        let floor = lake.depth_at(from_shore).min(sea.depth_at(from_shore));
        assert!(
            floor > 1.2,
            "seed {seed}: a mouth wide enough to be a river's: {floor}"
        );
        let mut before = f64::INFINITY;
        let mut previous: Option<f64> = None;
        // From 60 m out at sea to 60 m inside the river, every metre.
        for step in 0..=120 {
            let offset = f64::from(step) - 60.0;
            let point = centre + into * offset;
            // A sandbank in the middle is dry, and the water round it is as shallow as the beds are
            // at its distance from the bank: the least of the two beds there is the floor.
            if layout
                .surface
                .height(point)
                .is_some_and(|height| height >= 0.0)
            {
                previous = None;
                continue;
            }
            let here = depth(layout, point);
            let near = land_distance(layout, point);
            let floor_here = lake.depth_at(near).min(sea.depth_at(near)).min(floor);
            assert!(
                here >= floor_here - 0.05,
                "seed {seed}: {here} at {offset} m, the beds are {floor_here} there"
            );
            // No step either way: a metre on, the depth has moved by less than the steepest side
            // the water shapes in the bed, which the line may cross where a channel bends: about 1
            // in 4 at the worst of the start maps (seed 6, 0.23), and 1 in 3 allowed, gentler than
            // sand stands under water (about 30 degrees, a slope of 0.58; `height/scour.rs`). Not
            // within 8 m of a sandbank's shore, where the bed falls away at its own slope.
            if let Some(last) = previous.filter(|_| near >= 8.0) {
                assert!(
                    (here - last).abs() < 0.34,
                    "seed {seed}: {last} then {here} at {offset} m"
                );
            }
            previous = Some(here);
            before = before.min(here);
        }
        // On the border itself: no dip between the two sides, 5 m either side of it (within 3 cm: the
        // land is not as far at the two points, and the sea's bed falls 2 cm for each metre of it).
        let on_the_border = depth(layout, centre);
        let (sea_side, lake_side) = (
            depth(layout, centre - into * 5.0),
            depth(layout, centre + into * 5.0),
        );
        // It may be deeper: the river's water scours deepest where it is narrowest, which may be the
        // border (seed 11: 4.23 m there against 3.72 inside and 3.49 out, `height/scour.rs`).
        assert!(
            on_the_border >= lake_side.min(sea_side) - 0.03,
            "seed {seed}: {sea_side} {on_the_border} {lake_side}"
        );
        // Half of each bed on the border, each read at the distance to land there, or deeper in the
        // channel the water shaped (`height/scour.rs`, `height/drainage.rs`).
        let from_land = land_distance(layout, centre);
        let half = 0.5 * (lake.depth_at(from_land) + sea.depth_at(from_land));
        if layout.surface.in_a_channel(centre) {
            assert!(
                on_the_border >= half - 0.02,
                "seed {seed}: {on_the_border} under {half}"
            );
        } else {
            assert!(
                (on_the_border - half).abs() < 0.02,
                "seed {seed}: {on_the_border} is not {half}"
            );
        }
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
        // Deep in the middle, as deep as the sandbanks a way up the water leave it: they count as
        // land, and the sea's bed is the shallower.
        assert!(
            depth(layout, centre) > 0.8,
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
                // Across the border the river's channel comes out into the sea's, and its side is
                // the steepest the water shapes: the worst of the start maps is 0.091 over the
                // 0.2 m (seed 12), a slope of 0.46, still gentler than sand stands under water
                // (about 30 degrees, 0.58, which is 0.115 here; `height/scour.rs`).
                assert!(
                    (one - other).abs() < 0.115,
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
/// taken before a mouth was a thing, with the number of samples that are open water. The lake's is
/// as it was then; the two with a sea were taken again when the sea got its profile of the Holland
/// coast (1 in 50 to 1.5 m, then 1 in 100: `kinds/sea.rs`), with the same count of samples of water.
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
        3509790998529989202,
        719,
    ),
    (
        "se se se pa pa\n se se se pa la\nse se pa pa la\n se se pa pa pa\nse pa pa pa pa\n",
        5,
        11388708869824869795,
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

/// A line of water that runs into open water or a pond, as a walk along its middle.
struct Join {
    kind: TileKind,
    /// Whether the line was laid by the tiles (and not grown as a creek).
    creek: bool,
    /// How deep the middle of the line is, in metres.
    depth: f64,
    in_open_water: bool,
    /// The points of the walk, each with its distance in metres from the door of the water: negative
    /// inside the line, positive in the water, a metre apart, from 15 m inside to 15 m in. A walk
    /// into a pond stops at the end of the line, in the middle of the pond.
    walk: Vec<(f64, Point)>,
    /// Where the line crosses the shore, and the way it goes on there.
    door: Point,
    direction: Point,
}

fn joins(layout: &Layout) -> Vec<Join> {
    let in_pond = |point: Point| layout.ponds.iter().any(|pond| pond.contains(point));
    let in_open_water = |point: Point| layout.surface.ground(point).is_some_and(is_open);
    let mut found = Vec::new();
    for line in &layout.lines {
        let crate::kinds::LineFamily::Water(channel) = line.family else {
            continue;
        };
        if line.closed || line.points.len() < 2 {
            continue;
        }
        for reversed in [false, true] {
            let mut points = line.points.clone();
            if reversed {
                points.reverse();
            }
            let end = points[points.len() - 1];
            let open = in_open_water(end);
            if !open && !in_pond(end) {
                continue;
            }
            let wet = |point: Point| {
                if open {
                    in_open_water(point)
                } else {
                    in_pond(point)
                }
            };
            // The door is the first point of the last run of points in the water.
            let mut first = points.len() - 1;
            while first > 0 && wet(points[first - 1]) {
                first -= 1;
            }
            let door = points[first];
            // Distance along the line from its start to each point.
            let mut along = vec![0.0];
            for pair in points.windows(2) {
                along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
            }
            let at_arc = |arc: f64| -> Point {
                let index = along
                    .partition_point(|value| *value < arc)
                    .clamp(1, points.len() - 1);
                let fraction =
                    (arc - along[index - 1]) / (along[index] - along[index - 1]).max(1e-12);
                points[index - 1] + (points[index] - points[index - 1]) * fraction
            };
            let before = points
                .iter()
                .rev()
                .find(|point| point.distance(end) > 1e-9)
                .copied()
                .unwrap();
            let direction = (end - before) * (1.0 / end.distance(before));
            let to_end = along[along.len() - 1] - along[first];
            let mut walk = Vec::new();
            for step in -15..=15 {
                let offset = f64::from(step);
                let arc = along[first] + offset;
                if arc < 0.0 {
                    continue;
                }
                if offset <= to_end {
                    walk.push((offset, at_arc(arc)));
                } else if open {
                    walk.push((offset, end + direction * (offset - to_end)));
                }
            }
            found.push(Join {
                kind: line.kind,
                creek: line.origin == crate::layout::Origin::Creek,
                depth: channel.depth,
                in_open_water: open,
                walk,
                door,
                direction,
            });
        }
    }
    found
}

#[test]
fn along_the_middle_of_a_line_that_runs_into_water_the_depth_runs_on_with_no_dip() {
    let (mut canals, mut streams, mut creeks, mut ponds) = (0, 0, 0, 0);
    for (seed, layout) in starts().filter(|(seed, _)| *seed <= 6) {
        for join in joins(layout) {
            match (join.in_open_water, join.creek, join.kind) {
                (false, _, _) => ponds += 1,
                (true, true, _) => creeks += 1,
                (true, false, TileKind::Canal) => canals += 1,
                (true, false, _) => streams += 1,
            }
            let depths: Vec<(f64, f64)> = join
                .walk
                .iter()
                .map(|(offset, point)| (*offset, depth(layout, *point)))
                .collect();
            let name = format!(
                "seed {seed} {:?} at {:?}: {depths:.2?}",
                join.kind, join.door
            );
            // Inside the line, up to its door, it is as deep as the line, give or take the rounding off
            // where the line and a bed are about as deep (at most 2 cm).
            for (offset, depth) in &depths {
                if *offset <= 0.0 {
                    assert!(*depth >= join.depth - 0.05, "{name}");
                }
            }
            // No dip: in the water it runs into, nowhere is it more than 10 cm shallower than the lower
            // of the line's own depth and the bed there (a creek is deeper than the sea's bed at the
            // shore, so the depth falls from the creek's to the bed's and then follows it down).
            // Into a pond the bed is the pond's, and the far end of the walk stands for it.
            let last = depths[depths.len() - 1].1;
            for ((offset, depth), (_, point)) in depths.iter().zip(&join.walk) {
                if *offset <= 0.0 {
                    continue;
                }
                let bed = match layout.surface.ground(*point) {
                    Some(ground) if is_open(ground) && join.in_open_water => {
                        bed_of(ground).depth_at(land_distance(layout, *point))
                    }
                    _ => last,
                };
                assert!(*depth >= join.depth.min(bed) - 0.1, "{name}: {offset} m");
            }
            if join.in_open_water {
                assert!(
                    depths[depths.len() - 1].0 >= 14.0,
                    "{name}: the walk reaches 15 m out"
                );
            }
        }
    }
    assert!(
        canals >= 6 && streams >= 3 && creeks >= 4 && ponds >= 6,
        "{canals} {streams} {creeks} {ponds}"
    );
}

/// The lake's bed as it was before a line's water was a thing: the distance to the nearest shore of
/// the lake, with nothing taken out of it, at the lake's slope, down to its deepest.
fn lake_bed_before(layout: &Layout, point: Point) -> f64 {
    let bed = bed_of(TileKind::Lake);
    let from_shore = layout
        .chains
        .iter()
        .filter(|chain| chain.grounds.0 == TileKind::Lake || chain.grounds.1 == TileKind::Lake)
        .filter(|chain| is_open(chain.grounds.0) != is_open(chain.grounds.1))
        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
        .fold(f64::INFINITY, f64::min);
    bed.depth_at(from_shore)
}

#[test]
fn across_the_mouth_of_the_canal_the_water_in_front_of_it_is_as_deep_as_the_canal_and_10_m_along_the_bank_it_is_shallow_as_before(
) {
    let (_, layout) = starts().find(|(seed, _)| *seed == 1).unwrap();
    let join = joins(layout)
        .into_iter()
        .find(|join| join.kind == TileKind::Canal && join.in_open_water)
        .expect("the canal of the start map runs into the river");
    // The door is at (329, -348) or near it: the canal of the start map at seed 1.
    assert!(
        join.door.distance(Point::new(334.0, -345.0)) < 10.0,
        "{:?}",
        join.door
    );
    // Right in front of the mouth, in the middle (the first 2 m): the canal's depth, 2 m. Beyond it the
    // depth falls smoothly to the lake's own deepest, 1.5 m, over the stretch.
    for offset in [1.0, 2.0] {
        let (_, point) = join.walk.iter().find(|(at, _)| *at == offset).unwrap();
        assert!(
            depth(layout, *point) >= join.depth - 0.05,
            "{offset} m: {}",
            depth(layout, *point)
        );
    }
    // 10 m either side of the mouth along the bank, a little out into the water: no deeper than the bed
    // it was, so the canal's depth does not spread along the bank. (It was exactly that bed until the
    // river's mouth mixed the sea's gentler bed into the river's for 150 m up, `height/bed.rs`, which
    // reaches the canal: 0.062 m there now, against 0.071.) Or no deeper than the water scoured it: the tide
    // reaches the canal, and the channel the river keeps at low water runs past its mouth on the
    // north-west side, 1.69 m deep 2 m out (`height/scour.rs`). On the side where the bank runs straight on
    // (south-east here) it is shallow; on the other the shore bends away from the mouth and the lake is
    // deep 2 m out.
    let along_bank = Point::new(-join.direction.y, join.direction.x);
    for side in [-10.0, 10.0] {
        for out in [1.0, 2.0, 4.0] {
            let point = join.door + along_bank * side + join.direction * out;
            assert!(is_lake_water(layout, point), "{point:?}");
            let (now, before) = (depth(layout, point), lake_bed_before(layout, point));
            let scoured = layout.surface.scoured(point);
            assert!(
                now <= before + scoured + 1e-6,
                "{side} m, {out} out: {now} against {before}"
            );
        }
    }
    let shallow = join.door + along_bank * -10.0 + join.direction * 2.0;
    assert!(depth(layout, shallow) < 0.5, "{}", depth(layout, shallow));
}

fn is_lake_water(layout: &Layout, point: Point) -> bool {
    layout.surface.ground(point) == Some(TileKind::Lake)
}

/// Maps with a line on them and no line that runs into water: a canal that runs off the map and a
/// ditch on land. Each with the hash of the height every 3 m, as `NO_MOUTH` has, taken before.
const NO_JOIN: [(&str, u64, u64); 2] = [
    (
        "pa cn pa\n pa cn pa\npa cn pa\n pa pa pa\n",
        1,
        18345921320327606944,
    ),
    (
        "pa pa pa pa\n pa di di pa\npa pa pa pa\n pa pa pa pa\n",
        2,
        13312010454809589783,
    ),
];

#[test]
fn a_map_whose_lines_run_into_no_water_is_as_deep_as_it_was() {
    for (text, seed, hash) in NO_JOIN {
        let layout = laid_out(text, seed);
        assert!(layout.surface.arrivals().is_empty(), "{text}");
        assert_eq!(height_hash(layout).0, hash, "{text}");
    }
}
