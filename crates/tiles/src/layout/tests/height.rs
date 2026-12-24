//! Height: the profiles of the kinds, the borders, continuity, and what the
//! contours and the summary make of it.

use super::*;
use crate::kinds::{rules, Role};
use crate::meet::Border;
use crate::random::Random;

/// A map of the given text, laid out with `seed`.
fn laid(text: &str, seed: u64) -> (TileMap, Layout) {
    let map = TileMap::parse(text).unwrap();
    let layout = Layout::new(&map, seed);
    (map, layout)
}

pub(super) fn height_at(layout: &Layout, point: Point) -> f64 {
    layout
        .surface
        .height(point)
        .unwrap_or_else(|| panic!("{point:?} is outside the map"))
}

/// A unit vector across the line at `index` of `points`, to its left.
pub(super) fn across(points: &[Point], index: usize, closed: bool) -> Point {
    let count = points.len();
    let before = if index == 0 && closed {
        points[count - 1]
    } else {
        points[index.saturating_sub(1)]
    };
    let after = if index + 1 == count && closed {
        points[0]
    } else {
        points[(index + 1).min(count - 1)]
    };
    let along = after - before;
    Point::new(-along.y, along.x) * (1.0 / along.length())
}

/// Whether `point` is clear of everything that is laid over the ground: the
/// lines, the ponds and the sea dikes, a generous reach from each.
fn is_bare(layout: &Layout, point: Point) -> bool {
    layout
        .lines
        .iter()
        .all(|line| point.distance_to_line(&line.points, line.closed) > line.width / 2.0 + 14.0)
        && layout
            .ponds
            .iter()
            .all(|pond| point.distance(pond.centre) > pond.radius + 14.0)
        && layout
            .chains
            .iter()
            .filter(|chain| chain.border == Some(Border::Dike))
            .all(|chain| point.distance_to_line(&chain.line, chain.closed) > 11.0)
}

/// The points of a chain that are not its ends.
pub(super) fn inner_points(chain: &Chain) -> impl Iterator<Item = (usize, Point)> + '_ {
    let last = chain.line.len() - 1;
    chain
        .line
        .iter()
        .copied()
        .enumerate()
        .filter(move |(index, _)| chain.closed || (*index > 0 && *index < last))
}

/// A pasture map with a block of crop in one corner.
fn pasture_with_a_corner_of_crop() -> TileMap {
    TileMap::parse(
        "cr cr pa pa pa pa pa pa\n cr pa pa pa pa pa pa pa\npa pa pa pa pa pa pa pa\n pa pa pa pa pa pa pa pa\npa pa pa pa pa pa pa pa\n pa pa pa pa pa pa pa pa\n",
    )
    .unwrap()
}

/// Every point of a 1 m grid over the map, in a fixed order.
pub(super) fn grid(layout: &Layout) -> Vec<Point> {
    let (low, high) = layout.bounds;
    let mut points = Vec::new();
    let mut y = low.y.floor();
    while y <= high.y {
        let mut x = low.x.floor();
        while x <= high.x {
            points.push(Point::new(x, y));
            x += 1.0;
        }
        y += 1.0;
    }
    points
}

#[test]
fn deep_inside_a_big_pasture_the_ground_is_at_the_pastures_level_within_its_roughness() {
    let map = pasture_with_a_corner_of_crop();
    let Role::Ground(pasture) = rules(TileKind::Pasture).role else {
        panic!("pasture is land");
    };
    for seed in 1..=3 {
        let layout = Layout::new(&map, seed);
        let mut far = 0;
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for point in grid(&layout) {
            let nearest = layout
                .chains
                .iter()
                .map(|chain| point.distance_to_line(&chain.line, chain.closed))
                .fold(f64::INFINITY, f64::min);
            if nearest < 20.0 || layout.surface.ground(point) != Some(TileKind::Pasture) {
                continue;
            }
            far += 1;
            let height = height_at(&layout, point);
            assert!(
                (height - pasture.level).abs() <= 0.08 + 1e-9,
                "seed {seed}: {height} at {point:?}"
            );
            lowest = lowest.min(height);
            highest = highest.max(height);
        }
        assert!(far > 1000, "seed {seed}: only {far} points");
        // The roughness is really used: the ground is not dead flat.
        assert!(highest - lowest > 0.04, "seed {seed}");
    }
}

/// A row of three line hexes of `kind` in the middle of pasture, and the points
/// of the line they make, with a unit vector across it at its middle.
fn line_through_pasture(kind: TileKind, seed: u64) -> (Layout, Vec<Point>, usize) {
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), kind),
        (Hex::new(1, 0), kind),
        (Hex::new(2, 0), kind),
    ]);
    let layout = Layout::new(&map, seed);
    let line = layout
        .lines
        .iter()
        .find(|line| line.kind == kind)
        .expect("the line");
    let points = line.points.clone();
    let middle = points.len() / 2;
    (layout, points, middle)
}

#[test]
fn a_ditch_through_pasture_is_0_6_deep_on_its_line_level_at_half_its_width_and_the_ground_past_its_bank(
) {
    for seed in 1..=4 {
        let (layout, points, middle) = line_through_pasture(TileKind::Ditch, seed);
        // Half way along a straight piece, so the way across is exact.
        let (start, end) = (points[middle], points[middle + 1]);
        let centre = (start + end) * 0.5;
        let along = end - start;
        let sideways = Point::new(-along.y, along.x) * (1.0 / along.length());
        assert!(
            (height_at(&layout, centre) + 0.6).abs() < 1e-9,
            "seed {seed}"
        );
        // The ditch is 2 m wide: half its width is 1 m.
        assert!(
            height_at(&layout, centre + sideways).abs() < 1e-9,
            "seed {seed}"
        );
        assert!(
            height_at(&layout, centre - sideways).abs() < 1e-9,
            "seed {seed}"
        );
        // The bank runs as many metres as the ground is high, 0.5 at least;
        // a metre beyond it is the pasture's own ground.
        let ground = height_at(&layout, centre + sideways * 6.0);
        assert!((ground - 0.5).abs() <= 0.08 + 1e-9, "seed {seed}: {ground}");
        let run = ground.max(0.5);
        let past = height_at(&layout, centre + sideways * (1.0 + run + 1.0));
        assert!((past - 0.5).abs() <= 0.08 + 1e-9, "seed {seed}: {past}");
        // Between, the bank climbs from the water to the ground.
        let halfway = height_at(&layout, centre + sideways * (1.0 + run / 2.0));
        assert!(halfway > 0.05 && halfway < ground, "seed {seed}: {halfway}");
    }
}

#[test]
fn a_dike_through_pasture_is_3_m_above_the_ground_on_its_crest_and_the_ground_past_its_slopes() {
    for seed in 1..=4 {
        let (layout, points, _) = line_through_pasture(TileKind::Dike, seed);
        let dike = layout
            .lines
            .iter()
            .find(|line| line.kind == TileKind::Dike)
            .unwrap();
        let mut crests = 0;
        let mut feet = 0;
        for index in 1..points.len() - 1 {
            let point = points[index];
            let height = height_at(&layout, point);
            assert!(
                (height - 3.5).abs() <= 0.08 + 1e-9,
                "seed {seed}: {height} on the crest"
            );
            crests += 1;
            // The crest is 4 m across, so flat 2 m out; the slope runs 7.5 m
            // beyond that, 2.5 m for every metre of the 3 it rises.
            let normal = across(&points, index, false);
            for side in [1.0, -1.0] {
                let flat = point + normal * (2.0 * side);
                if flat.distance_to_line(&dike.points, false) >= 2.0 - 1e-9 {
                    assert!((height_at(&layout, flat) - 3.5).abs() <= 0.08 + 1e-9);
                }
                let foot = point + normal * (9.5 * side);
                if foot.distance_to_line(&dike.points, false) >= 9.5 {
                    let ground = height_at(&layout, foot);
                    assert!((ground - 0.5).abs() <= 0.08 + 1e-9, "seed {seed}: {ground}");
                    feet += 1;
                }
            }
        }
        assert!(crests > 10 && feet > 5, "seed {seed}: {crests} {feet}");
    }
}

#[test]
fn on_every_shore_the_height_is_0_with_land_above_it_and_water_below_it() {
    let (mut tested, mut sides) = (0, 0);
    for seed in 1..=30 {
        let map = every_kind(seed);
        let layout = Layout::bare_of_reefs(&map, seed);
        for chain in &layout.chains {
            let roles = (rules(chain.grounds.0).role, rules(chain.grounds.1).role);
            let (land, water) = match roles {
                (Role::Ground(_), Role::OpenWater(_)) => (chain.grounds.0, chain.grounds.1),
                (Role::OpenWater(_), Role::Ground(_)) => (chain.grounds.1, chain.grounds.0),
                _ => continue,
            };
            if chain.border == Some(Border::Dike) {
                continue;
            }
            for (index, point) in inner_points(chain) {
                if !is_bare(&layout, point) {
                    continue;
                }
                assert!(
                    height_at(&layout, point).abs() < 1e-6,
                    "seed {seed}: {} at {point:?}",
                    height_at(&layout, point)
                );
                tested += 1;
                let normal = across(&chain.line, index, chain.closed);
                let (left, right) = (point + normal, point - normal);
                let by_ground = |ground: TileKind| {
                    [left, right]
                        .into_iter()
                        .find(|probe| layout.surface.ground(*probe) == Some(ground))
                };
                let (Some(on_land), Some(on_water)) = (by_ground(land), by_ground(water)) else {
                    continue;
                };
                assert!(height_at(&layout, on_land) > 0.0, "seed {seed}: {land:?}");
                assert!(height_at(&layout, on_water) < 0.0, "seed {seed}: {water:?}");
                sides += 1;
            }
        }
    }
    assert!(tested > 500 && sides > 500, "{tested} {sides}");
}

/// The height on a border between two lands: the mean of their levels, but a down comes down to other land on its
/// own ground, and that border is at the other land's level.
fn border_height(first: crate::kinds::Land, second: crate::kinds::Land) -> f64 {
    match (first.downs, second.downs) {
        (Some(_), None) => second.level,
        (None, Some(_)) => first.level,
        (Some(_), Some(_)) | (None, None) => (first.level + second.level) / 2.0,
    }
}

#[test]
fn on_a_border_between_two_lands_the_height_is_the_mean_of_their_levels_or_the_other_s_beside_a_down(
) {
    let mut tested = 0;
    for seed in 1..=30 {
        let map = every_kind(seed);
        let layout = Layout::bare_of_reefs(&map, seed);
        for chain in layout.chains.iter().filter(|chain| chain.border.is_some()) {
            let (Role::Ground(first), Role::Ground(second)) =
                (rules(chain.grounds.0).role, rules(chain.grounds.1).role)
            else {
                continue;
            };
            let ends = [chain.line[0], chain.line[chain.line.len() - 1]];
            for (_, point) in inner_points(chain) {
                if !is_bare(&layout, point) {
                    continue;
                }
                let wanted = border_height(first, second);
                // where a border of a cliff's ground comes to the sea, the cliff stands under the level of the
                // land beside it as far from the shore as its profile takes to climb a brow over that level
                // (`cliff::capped`) with the widest foot, a bay's, and a metre more; where two kinds with a cliff
                // meet, the higher of the two
                let under = [first.cliff, second.cliff]
                    .into_iter()
                    .flatten()
                    .map(|cliff| {
                        let widest = crate::kinds::Cliff {
                            foot: cliff.bay_foot.max(cliff.foot),
                            ..cliff
                        };
                        crate::layout::height::cliff_distance_to(widest, wanted + cliff.brow) + 1.0
                    })
                    .fold(0.0, f64::max);
                if !chain.closed && ends.iter().any(|end| end.distance(point) < under) {
                    continue;
                }
                let height = height_at(&layout, point);
                assert!(
                    (height - wanted).abs() < 1e-6,
                    "seed {seed}: {height} against {wanted} between {:?} and {:?}",
                    chain.grounds.0,
                    chain.grounds.1
                );
                tested += 1;
            }
        }
    }
    assert!(tested > 1000, "{tested}");
}

#[test]
fn walking_a_tenth_of_a_metre_at_a_time_the_height_never_steps_by_more_than_a_quarter() {
    let mut random = Random::new(77);
    let (mut steps, mut biggest) = (0, 0.0_f64);
    for seed in 1..=30 {
        let map = every_kind(seed);
        let layout = Layout::new(&map, seed);
        let hexes: Vec<Hex> = map.hexes().map(|(hex, _)| hex).collect();
        // Where three grounds meet the pulls of the borders fan out: round the
        // point the height depends on the direction, and within a metre of it
        // a step can be more than a quarter metre. Steps there are not counted.
        let junctions: Vec<Point> = layout
            .chains
            .iter()
            .filter(|chain| !chain.closed)
            .flat_map(|chain| [chain.line[0], chain.line[chain.line.len() - 1]])
            .collect();
        let near_junction = |point: Point| {
            junctions
                .iter()
                .any(|junction| junction.distance(point) < 1.0)
        };
        for _ in 0..24 {
            let hex = hexes[random.below(hexes.len())];
            let mut point =
                hex.centre() + Point::new(random.unit() * 20.0 - 10.0, random.unit() * 20.0 - 10.0);
            let angle = random.unit() * std::f64::consts::TAU;
            let mut direction = Point::new(angle.cos(), angle.sin()) * 0.1;
            let mut previous = layout.surface.height(point);
            for _ in 0..300 {
                let next = point + direction;
                let Some(height) = layout.surface.height(next) else {
                    // At the rim: turn round.
                    direction = direction * -1.0;
                    continue;
                };
                if let Some(before) =
                    previous.filter(|_| !near_junction(next) && !near_junction(point))
                {
                    let step = (height - before).abs();
                    // a cliff's face is steeper than this, by its own figure
                    // (`cliffs::only_the_face_of_a_cliff_is_steeper_than_turf_holds...`)
                    let on_a_cliff = || {
                        let Some(ground) = layout.surface.ground(point) else {
                            return false;
                        };
                        let Some((land, cliff)) = super::cliffs::with_a_cliff(ground) else {
                            return false;
                        };
                        let reach = super::cliffs::face_reach(land, cliff) + 0.1;
                        step <= cliff.face_slope * 0.1 + 1e-9
                            && [point, next].iter().all(|at| {
                                layout.surface.ground(*at) == Some(ground)
                                    && super::cliffs::from_a_shore(&layout, ground, *at) < reach
                            })
                    };
                    if step <= 0.25 {
                        biggest = biggest.max(step);
                    }
                    // broken rock at a hard-rock cliff's foot is as steep as a wall, with no step
                    let on_rock = || {
                        step <= 0.4
                            && [point, next]
                                .iter()
                                .any(|at| layout.surface.foot_rock(*at).is_some())
                    };
                    assert!(
                        step <= 0.25 || on_a_cliff() || on_rock(),
                        "seed {seed}: {step} m between {point:?} and {next:?}"
                    );
                }
                steps += 1;
                point = next;
                previous = Some(height);
            }
        }
    }
    assert!(steps > 100_000, "{steps}");
    assert!(biggest > 0.01, "the height never moves: {biggest}");
}

/// A square of one ground, `inner` hexes across, in a ring of `outer` ground.
fn ringed(inner: TileKind, outer: TileKind, inner_width: usize) -> TileMap {
    let width = inner_width + 4;
    let mut text = String::new();
    for row in 0..width {
        if row % 2 == 1 {
            text.push(' ');
        }
        for column in 0..width {
            let inside = (2..width - 2).contains(&row) && (2..width - 2).contains(&column);
            text.push_str(rules(if inside { inner } else { outer }).code);
            text.push(' ');
        }
        text.push('\n');
    }
    TileMap::parse(&text).unwrap()
}

#[test]
fn far_from_the_shore_a_lake_is_1_5_m_deep_and_a_sea_falls_1_in_50_to_1_5_m_and_then_1_in_100_to_2_5(
) {
    let lake = Layout::new(&ringed(TileKind::Lake, TileKind::Pasture, 5), 3);
    let mut deep = 0;
    for point in grid(&lake) {
        if lake.surface.ground(point) != Some(TileKind::Lake) {
            continue;
        }
        let from_shore = lake.surface.depth(point, TileKind::Lake);
        if from_shore >= 10.0 {
            assert!((height_at(&lake, point) + 1.5).abs() < 1e-9, "{from_shore}");
            deep += 1;
        }
    }
    assert!(deep > 500, "{deep}");

    let sea = Layout::new(&ringed(TileKind::Sea, TileKind::Pasture, 9), 3);
    let (mut twenty, mut far) = (0, 0);
    for point in grid(&sea) {
        if sea.surface.ground(point) != Some(TileKind::Sea) {
            continue;
        }
        let from_shore = sea.surface.depth(point, TileKind::Sea);
        if (20.0..40.0).contains(&from_shore) {
            let wanted = -sea_bed().depth_at(from_shore);
            assert!(
                (height_at(&sea, point) - wanted).abs() < 1e-9,
                "{from_shore}"
            );
            if (from_shore - 20.0).abs() < 0.5 {
                assert!((height_at(&sea, point) + 0.4).abs() < 0.05);
                twenty += 1;
            }
            far += 1;
        }
    }
    assert!(twenty > 20 && far > 500, "{twenty} {far}");
}

/// The bed of the sea.
fn sea_bed() -> crate::kinds::Bed {
    match crate::kinds::rules(TileKind::Sea).role {
        crate::kinds::Role::OpenWater(bed) => bed,
        _ => unreachable!("the sea is open water"),
    }
}

#[test]
fn the_depth_of_open_water_is_the_distance_to_the_shore_and_not_to_the_rim() {
    // A lake that reaches the rim on three sides, in the top row: the north
    // rim is a hex's apothem away, the shore is more than two rows off.
    let map = TileMap::parse("la la la la la\n la la la la la\nla la la la la\n pa pa pa pa pa\n")
        .unwrap();
    let layout = Layout::new(&map, 2);
    let point = Hex::new(2, 0).centre();
    let shore = layout
        .chains
        .iter()
        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
        .fold(f64::INFINITY, f64::min);
    let rim = layout.bounds.1.y - point.y;
    assert!(rim < 20.0 && shore > 40.0, "{rim} {shore}");
    assert_eq!(
        layout.surface.depth(point, TileKind::Lake),
        crate::layout::DEPTH_CAP
    );
    assert!((height_at(&layout, point) + 1.5).abs() < 1e-9);
}

#[test]
fn a_sea_dike_stands_3_m_over_the_water_level_on_its_chain() {
    let mut tested = 0;
    for seed in 1..=30 {
        let map = every_kind(seed);
        let layout = Layout::bare_of_reefs(&map, seed);
        for chain in layout
            .chains
            .iter()
            .filter(|chain| chain.border == Some(Border::Dike))
        {
            for (_, point) in inner_points(chain) {
                let others = layout.lines.iter().all(|line| {
                    point.distance_to_line(&line.points, line.closed) > line.width / 2.0 + 14.0
                }) && layout
                    .ponds
                    .iter()
                    .all(|pond| point.distance(pond.centre) > pond.radius + 14.0);
                if !others {
                    continue;
                }
                let height = height_at(&layout, point);
                assert!((height - 3.0).abs() < 1e-6, "seed {seed}: {height}");
                tested += 1;
            }
        }
    }
    assert!(tested > 100, "{tested}");
}

#[test]
fn a_sea_dike_is_flat_2_m_each_way_then_slopes_down_to_the_ground_on_both_sides() {
    let map = ringed(TileKind::Sea, TileKind::Pasture, 3);
    let layout = Layout::new(&map, 4);
    let chain = layout
        .chains
        .iter()
        .find(|chain| chain.border == Some(Border::Dike))
        .unwrap();
    // A stretch of the dike that is straight: its direction over 3 m and over
    // 24 m is the same to a few degrees, as it is where the warp's small ripple
    // does not turn it. (The shore is smoothed now, and the ripple at one
    // sample, 1.5 m, can point anywhere within 40 degrees; the probe is taken
    // 9.6 m out along the normal and must be across the dike, not across a ripple.)
    let count = chain.line.len();
    let (index, point) = (0..count)
        .map(|offset| (count / 2 + offset) % count)
        .map(|index| (index, chain.line[index]))
        .find(|(index, _)| {
            let near = across(&chain.line, *index, chain.closed);
            let far_before = chain.line[(index + count - 8) % count];
            let far_after = chain.line[(index + 8) % count];
            let along = far_after - far_before;
            let far = Point::new(-along.y, along.x) * (1.0 / along.length());
            near.x * far.x + near.y * far.y > 0.999
        })
        .expect("a straight stretch");
    let normal = across(&chain.line, index, chain.closed);
    let sides = [point + normal, point - normal];
    let land = sides
        .iter()
        .position(|probe| layout.surface.ground(*probe) == Some(TileKind::Pasture))
        .unwrap();
    let toward_land = normal * if land == 0 { 1.0 } else { -1.0 };
    // Flat within 2 m (less the ground's own pull to the shore, which is
    // little over a flat that high): on the land side the dike is 3 m plus
    // what the ground is, 0 at the chain, and its crest is at least 3 m.
    assert!((height_at(&layout, point) - 3.0).abs() < 1e-6);
    let on_land = height_at(&layout, point + toward_land * 2.0);
    assert!((3.0..3.6).contains(&on_land), "{on_land}");
    let on_water = height_at(&layout, point - toward_land * 2.0);
    assert!((on_water - 3.0).abs() < 0.2, "{on_water}");
    // 9.5 m out the slope is over, and the water side is its bed again.
    let bed = height_at(&layout, point - toward_land * 9.6);
    assert!((bed + sea_bed().depth_at(9.6)).abs() < 0.05, "{bed}");
    let ground = height_at(&layout, point + toward_land * 9.6);
    assert!((ground - 0.5).abs() < 0.1, "{ground}");
}

#[test]
fn a_pond_is_1_m_deep_in_the_middle_and_rises_to_the_water_level_at_its_edge() {
    let (map, at) = surrounded(&[(Hex::new(0, 0), TileKind::Pond)]);
    let layout = Layout::new(&map, 2);
    let pond = &layout.ponds[0];
    assert!((height_at(&layout, pond.centre) + 1.0).abs() < 1e-9);
    for point in &pond.outline {
        assert!(height_at(&layout, *point).abs() < 0.02);
    }
    // Half way from the middle to the edge, a parabola: 1 - (1/2)^2 = three quarters.
    let direction = (pond.outline[0] - pond.centre) * (1.0 / pond.centre.distance(pond.outline[0]));
    let halfway = pond.centre + direction * (pond.centre.distance(pond.outline[0]) / 2.0);
    assert!((height_at(&layout, halfway) + 0.75).abs() < 0.1);
    // Outside the edge it climbs to the ground within 2 m.
    let outside = pond.outline[0] + direction * 2.5;
    let ground = height_at(&layout, outside);
    assert!((ground - 0.5).abs() < 0.1, "{ground}");
    assert_eq!(
        layout.surface.ground(at[0].centre()),
        Some(TileKind::Pasture)
    );
}

#[test]
fn a_ditch_that_runs_into_a_lake_runs_on_under_the_water_with_no_step_in_the_bed() {
    let (_, layout) = laid("pa pa pa pa pa\n pa di di la la\npa pa pa la la\n", 3);
    let ditch = layout
        .lines
        .iter()
        .find(|line| line.kind == TileKind::Ditch)
        .unwrap();
    let end = *ditch.points.last().unwrap();
    // Along the ditch, in 0.1 m steps from the land into the lake and past the overrun.
    let start = ditch.points[ditch.points.len().saturating_sub(5)];
    let direction = (end - start) * (1.0 / end.distance(start));
    let mut previous = height_at(&layout, start);
    for step in 1..=150 {
        let point = start + direction * (f64::from(step) * 0.1);
        let Some(height) = layout.surface.height(point) else {
            break;
        };
        assert!((height - previous).abs() <= 0.25, "step {step}");
        previous = height;
    }
}

#[test]
fn adding_a_tile_three_or_more_tiles_away_changes_no_height() {
    let near = "pa cr cr wo wo la\n pa pa cr wo la la\npa st pa pa wo la\n pa st pa he he sa\npa pa di di he sa\n";
    let far = format!("{near} se se se se se se\nse se se se se se\n");
    for seed in 1..=4 {
        let (_, small) = laid(near, seed);
        let (_, big) = laid(&far, seed);
        let mut compared = 0;
        let (low, high) = small.bounds;
        // Rows run down the page: the first two are at least three rows from the new ones.
        let mut y = (high.y - 2.0 * 25.5).floor();
        while y < high.y {
            let mut x = low.x.floor();
            while x <= high.x {
                let point = Point::new(x + 0.37, y + 0.61);
                if let Some(height) = small.surface.height(point) {
                    assert_eq!(
                        Some(height),
                        big.surface.height(point),
                        "seed {seed}: {point:?}"
                    );
                    compared += 1;
                }
                x += 1.0;
            }
            y += 1.0;
        }
        assert!(compared > 3000, "{compared}");
    }
}

#[test]
fn a_map_of_pasture_has_no_contour_and_a_dike_has_them_at_the_levels_between_the_ground_and_its_crest(
) {
    for seed in 1..=3 {
        let (_, flat) = laid("pa pa pa pa\n pa pa pa pa\npa pa pa pa\n", seed);
        assert!(flat.relief().contours.is_empty());
        assert!(!flat.svg(View::Top).contains("0.5 m contours"));
    }
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), TileKind::Dike),
        (Hex::new(1, 0), TileKind::Dike),
        (Hex::new(2, 0), TileKind::Dike),
    ]);
    let layout = Layout::new(&map, 3);
    let mut levels: Vec<f64> = layout
        .relief()
        .contours
        .iter()
        .map(|contour| contour.level)
        .collect();
    levels.dedup();
    assert_eq!(levels, [0.75, 1.25, 1.75, 2.25, 2.75, 3.25]);
    assert!(layout.svg(View::Top).contains("contours every 0.5 m"));
    // Each contour is made of segments across a 1 m cell: its points are close together.
    for contour in &layout.relief().contours {
        assert!(contour.points.len() >= 3);
        for pair in contour.points.windows(2) {
            assert!(pair[0].distance(pair[1]) < 1.5);
        }
    }
}

#[test]
fn an_open_contour_ends_on_the_rim_of_the_map_and_none_has_a_point_outside_it() {
    let mut ends = 0;
    for seed in 1..=4 {
        let map = every_kind(seed);
        let layout = Layout::new(&map, seed);
        let mut rim: Vec<(Point, Point)> = Vec::new();
        for (hex, _) in map.hexes() {
            let corners = hex.corner_points();
            for direction in 0..6 {
                if map.kind_at(hex.neighbour(direction)).is_none() {
                    rim.push((corners[direction], corners[(direction + 1) % 6]));
                }
            }
        }
        let from_rim = |point: Point| {
            rim.iter()
                .map(|(from, to)| point.distance_to_segment(*from, *to))
                .fold(f64::INFINITY, f64::min)
        };
        for contour in &layout.relief().contours {
            assert!(
                contour
                    .points
                    .iter()
                    .all(|point| layout.surface.ground(*point).is_some()),
                "seed {seed}: a point of a contour is outside the map"
            );
            if !contour.closed {
                for end in [contour.points[0], contour.points[contour.points.len() - 1]] {
                    assert!(
                        from_rim(end) < 1e-4,
                        "seed {seed}: an end {} m from the rim",
                        from_rim(end)
                    );
                    ends += 1;
                }
            }
        }
    }
    assert!(ends > 20, "only {ends} contour ends were checked");
}

#[test]
fn contours_below_the_water_are_drawn_apart_from_the_ones_on_land() {
    // A lake with no shore is flat at the bottom: no line anywhere.
    let (_, open) = laid("la la la la la\n la la la la la\nla la la la la\n", 2);
    assert!(open.relief().contours.is_empty());
    // With a shore the bed has lines at -0.25, -0.75 and -1.25, and the
    // pasture dips to the shore, so crosses 0.25 on land.
    let layout = Layout::new(&ringed(TileKind::Lake, TileKind::Pasture, 5), 2);
    let mut levels: Vec<f64> = layout
        .relief()
        .contours
        .iter()
        .map(|contour| contour.level)
        .collect();
    levels.dedup();
    assert_eq!(levels, [-1.25, -0.75, -0.25, 0.25]);
    let svg = layout.svg(View::Top);
    let land = svg
        .find("stroke=\"#7a5a3a\" stroke-width=\"0.12\"")
        .expect("land contours");
    let water = svg
        .find("stroke=\"#e4f0ef\" stroke-width=\"0.12\"")
        .expect("water contours");
    let lake = svg.find("fill=\"#8fb0ad\" fill-rule").expect("the lake");
    // The land's are under the water's region, the water's over it.
    assert!(land < lake && lake < water);
}

#[test]
fn no_land_kind_dips_under_the_water_by_its_own_roughness() {
    for kind in TileKind::ALL {
        if let Role::Ground(land) = rules(kind).role {
            assert!(land.level - land.roughness > 0.05, "{kind:?}");
            assert!(land.wavelength > 0.0 && land.roughness >= 0.0);
        }
    }
}

#[test]
fn the_summary_says_how_low_and_how_high_the_map_goes() {
    let (_, layout) = laid("la la pa pa pa\n la sa sa pa pa\nla la pa pa pa\n", 2);
    let relief = layout.relief();
    assert!(relief.lowest < -1.0 && relief.lowest >= -1.5 - 1e-9);
    assert!(relief.highest > 2.0);
    let summary = layout.summary();
    assert!(
        summary.contains(&format!(
            "height {:.1} to {:.1} m",
            relief.lowest, relief.highest
        )),
        "{summary}"
    );
}

#[test]
fn the_summary_says_how_deep_a_patch_goes_in_whole_metres_and_leaves_out_the_shallow_ones() {
    // Two hexes of lake across: deep enough to be said, not so deep as to be capped.
    let layout = Layout::new(&ringed(TileKind::Lake, TileKind::Heath, 2), 3);
    let deepest = &layout.relief().deepest;
    let lake = deepest
        .iter()
        .find(|(kind, _)| *kind == TileKind::Lake)
        .unwrap()
        .1;
    assert!((10.0..crate::layout::DEPTH_CAP).contains(&lake), "{lake}");
    let summary = layout.summary();
    assert!(summary.contains(&format!("lake {lake:.0} m")), "{summary}");
    assert!(deepest.iter().all(|(_, depth)| *depth >= 10.0));
    // A kind is not in it when no point is 10 m inside: a hex-wide strip of sand
    // is never more than a hex's apothem deep, which is 14.7, so a strip of
    // two thirds of that is not enough. Here only what is big is said.
    let (_, small) = laid("pa pa pa\n pa la pa\npa pa pa\n", 3);
    let kinds: Vec<TileKind> = small
        .relief()
        .deepest
        .iter()
        .map(|(kind, _)| *kind)
        .collect();
    assert!(!kinds.contains(&TileKind::Crop));
}

#[test]
fn the_deepest_patches_are_listed_in_the_order_of_the_kinds_and_a_patch_beyond_the_cap_is_forty_plus(
) {
    let sea = Layout::new(&ringed(TileKind::Sea, TileKind::Wood, 11), 5);
    let summary = sea.summary();
    let wood_at = summary.find("wood ").expect("wood is deep");
    let sea_at = summary.find("sea 40+ m").expect("the sea is capped");
    assert!(wood_at < sea_at, "{summary}");
}

#[test]
fn a_map_of_four_hundred_and_twenty_hexes_lays_out() {
    let picks: Vec<(TileKind, usize)> = TileKind::ALL.into_iter().map(|kind| (kind, 20)).collect();
    // Mixed patches: with calm ones every kind is one region and there are not twenty.
    let picks = crate::Picks::new(&picks).patches(crate::PatchSize::Mixed);
    let map = TileMap::arranged(&picks, 11).unwrap();
    assert_eq!(map.hexes().count(), 20 * TileKind::ALL.len());
    let layout = Layout::new(&map, 11);
    assert!(layout.regions.len() > 20);
    let middle = Hex::new(10, 10).centre();
    assert!(layout.surface.height(middle).is_some());
}

#[test]
fn the_ground_under_a_point_is_the_region_whose_rings_hold_it_and_nothing_outside_the_map() {
    for seed in 1..=3 {
        let map = every_kind(seed);
        let layout = Layout::new(&map, seed);
        let (low, high) = layout.bounds;
        let mut random = Random::new(seed);
        let mut inside = 0;
        for _ in 0..4000 {
            let point = Point::new(
                low.x - 5.0 + random.unit() * (high.x - low.x + 10.0),
                low.y - 5.0 + random.unit() * (high.y - low.y + 10.0),
            );
            let held: Vec<TileKind> = layout
                .regions
                .iter()
                .filter(|region| point.inside(&region.rings))
                .map(|region| region.ground)
                .collect();
            let found = layout.surface.ground(point);
            match found {
                Some(ground) => {
                    assert_eq!(held, [ground], "seed {seed}: {point:?}");
                    inside += 1;
                }
                None => assert!(held.is_empty(), "seed {seed}: {point:?} is in {held:?}"),
            }
        }
        assert!(inside > 1000);
    }
}

#[test]
fn the_nearest_chain_of_a_ground_is_found_as_a_brute_force_search_finds_it() {
    for seed in 1..=3 {
        let map = every_kind(seed);
        let layout = Layout::new(&map, seed);
        let mut random = Random::new(seed + 100);
        let hexes: Vec<Hex> = map.hexes().map(|(hex, _)| hex).collect();
        for _ in 0..200 {
            let hex = hexes[random.below(hexes.len())];
            let point =
                hex.centre() + Point::new(random.unit() * 24.0 - 12.0, random.unit() * 24.0 - 12.0);
            let Some(ground) = layout.surface.ground(point) else {
                continue;
            };
            // Open water on a map with a mouth is as far from land as the bed is: the border
            // between a lake and the sea is the edge of neither.
            let open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
            let has_mouth = layout
                .chains
                .iter()
                .any(|chain| open(chain.grounds.0) && open(chain.grounds.1));
            let from_land = has_mouth && open(ground);
            let brute = layout
                .chains
                .iter()
                .filter(|chain| {
                    if from_land {
                        open(chain.grounds.0) != open(chain.grounds.1)
                    } else {
                        chain.grounds.0 == ground || chain.grounds.1 == ground
                    }
                })
                .map(|chain| {
                    // Where a line of water runs into the open water there is no shore.
                    let pieces = if open(ground) {
                        layout
                            .surface
                            .without_arriving_water(&chain.line, chain.closed)
                    } else {
                        None
                    };
                    match pieces {
                        Some(pieces) => pieces
                            .iter()
                            .map(|piece| point.distance_to_line(piece, false))
                            .fold(f64::INFINITY, f64::min),
                        None => point.distance_to_line(&chain.line, chain.closed),
                    }
                })
                .fold(crate::layout::DEPTH_CAP, f64::min);
            assert!(
                (layout.surface.depth(point, ground) - brute).abs() < 1e-9,
                "seed {seed}: {point:?}"
            );
        }
    }
}
