//! Hills and hollows: raised and lowered tiles. Each test lays a map with marks
//! beside the same map without them, from the same seed, so what a hill adds is
//! the difference of the two heights.

use super::height::{across, grid, height_at, inner_points};
use super::*;
use crate::api::Tile;
use crate::hex::SPACING;
use crate::kinds::{rules, Role};
use crate::layout::height::Hill;
use crate::layout::links::Links;
use crate::layout::{ground, lifts};
use crate::place::Place;
use crate::point::smoothstep;
use crate::random::Random;

/// Seven heath tiles, one with six round it, so that no border of its kind
/// pulls: the middle tile raised, and lowered.
const RING_RAISED: &str = ".. he he\n he he+ he\n.. he he\n";
const RING_LOWERED: &str = ".. he he\n he he- he\n.. he he\n";

/// `hills.map` of `art/map/tiles`.
const HILLS_MAP: &str = "\
# Hills and hollows: a heath ridge that runs on into a wooded hill, a hollow beside a pond,
# high dunes in the south-west, a low rise and a wet dip in the pasture.
he  he+ he+ he  wo  wo  pa
 he  he+ he+ wo+ wo  pa  pa
he  he  he  he- po  pa  pa-
 sa  sa+ sa+ he  pa  pa  pa
sa  sa+ sa  he  pa+ pa  pa
";

fn without_marks(map: &TileMap) -> TileMap {
    TileMap::from_tiles(
        map.hexes()
            .map(|(hex, kind)| (hex, Tile::plain(kind)))
            .collect(),
    )
}

/// The marked map and the same map with no marks, laid out from `seed`.
fn pair(text: &str, seed: u64) -> (TileMap, Layout, Layout) {
    let map = TileMap::parse(text).unwrap();
    let marked = Layout::new(&map, seed);
    let plain = Layout::new(&without_marks(&map), seed);
    (map, marked, plain)
}

/// What the marks add at `point`.
fn added(marked: &Layout, plain: &Layout, point: Point) -> f64 {
    height_at(marked, point) - height_at(plain, point)
}

/// The tile with all six neighbours in the map.
fn middle_of(map: &TileMap) -> Hex {
    map.hexes()
        .map(|(hex, _)| hex)
        .find(|hex| {
            hex.neighbours()
                .iter()
                .all(|beside| map.kind_at(*beside).is_some())
        })
        .expect("a tile with six neighbours")
}

/// The raised tiles of `map` and their amplitudes, as the layout makes them.
fn hills_of(map: &TileMap, seed: u64) -> Vec<Hill> {
    let grounds = ground::Grounds::new(map, &Links::new(map, seed));
    lifts::raised(map, &grounds, seed)
}

/// What the raised tiles `hills` add at `point` before water makes way, from
/// the definition and nothing of the layout: `sum k a / sum k` times
/// `1 - (1 - min(sum k, 1))^2`, with `k = (1 - (d / R)^2)^2` inside `R`.
fn expected_rise(hills: &[Hill], point: Point) -> f64 {
    let (mut total, mut weighted) = (0.0, 0.0);
    for hill in hills {
        let distance = point.distance(hill.hex.centre());
        if distance < SPACING {
            let kernel = (1.0 - (distance / SPACING).powi(2)).powi(2);
            total += kernel;
            weighted += kernel * hill.amplitude;
        }
    }
    if total == 0.0 {
        return 0.0;
    }
    weighted / total * (1.0 - (1.0 - total.min(1.0)).powi(2))
}

/// How far `point` is from open water, the edge of a water line and a pond's outline, by brute force.
fn distance_to_water(layout: &Layout, point: Point) -> f64 {
    let open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
    let mut nearest = f64::INFINITY;
    for chain in &layout.chains {
        if open(chain.grounds.0) || open(chain.grounds.1) {
            nearest = nearest.min(point.distance_to_line(&chain.line, chain.closed));
        }
    }
    for line in layout.lines.iter().filter(|line| line.family.is_water()) {
        let from_edge = point.distance_to_line(&line.points, line.closed) - line.width / 2.0;
        nearest = nearest.min(from_edge.max(0.0));
    }
    for pond in &layout.ponds {
        nearest = nearest.min(if point.inside(std::slice::from_ref(&pond.outline)) {
            0.0
        } else {
            point.distance_to_line(&pond.outline, true)
        });
    }
    nearest
}

fn is_land(layout: &Layout, point: Point) -> bool {
    layout
        .surface
        .ground(point)
        .is_some_and(|ground| matches!(rules(ground).role, Role::Ground(_)))
}

#[test]
fn one_raised_heath_tile_in_a_ring_adds_its_amplitude_at_its_centre_nothing_at_its_neighbours_and_never_more_further_out(
) {
    for seed in 1..=10 {
        let (map, marked, plain) = pair(RING_RAISED, seed);
        let middle = middle_of(&map);
        let hills = hills_of(&map, seed);
        assert_eq!(hills.len(), 1);
        assert_eq!(hills[0].hex, middle);
        let amplitude = hills[0].amplitude;
        assert!(
            (3.75..=6.25).contains(&amplitude),
            "seed {seed}: {amplitude}"
        );
        assert!(
            (added(&marked, &plain, middle.centre()) - amplitude).abs() < 1e-9,
            "seed {seed}"
        );
        for beside in middle.neighbours() {
            assert!(
                added(&marked, &plain, beside.centre()).abs() < 1e-9,
                "seed {seed}: {beside:?}"
            );
        }
        // Along a ray from the centre the hill only goes down.
        for direction in 0..24 {
            let angle = std::f64::consts::TAU * f64::from(direction) / 24.0;
            let unit = Point::new(angle.cos(), angle.sin());
            let mut before = f64::INFINITY;
            for step in 0..=112 {
                let point = middle.centre() + unit * (f64::from(step) * 0.25);
                let now = added(&marked, &plain, point);
                assert!(now <= before + 1e-12, "seed {seed}: it rises at {point:?}");
                assert!(now >= -1e-12, "seed {seed}: {now}");
                before = now;
            }
        }
    }
}

#[test]
fn every_land_kind_has_a_rise_and_a_raised_tile_of_it_is_at_that_rise_to_a_quarter() {
    for kind in TileKind::ALL {
        let Role::Ground(land) = rules(kind).role else {
            continue;
        };
        assert!(land.rise > 0.0, "{kind:?}");
        let code = rules(kind).code;
        let text = format!(".. {code} {code}\n {code} {code}+ {code}\n.. {code} {code}\n");
        // A raised tile of a kind that stands as downs is no hill with a factor but a down one ring deep: it
        // stands the rise of one ring, whatever the seed (`cliffs::a_lone_raised_tile_of_a_kind_with_a_cliff_is_no_needle`).
        if let Some(downs) = land.downs {
            for seed in 1..=5 {
                let (map, marked, plain) = pair(&text, seed);
                assert!(hills_of(&map, seed).is_empty(), "{kind:?}");
                let down = lifts::downs(&map, 1).0;
                assert_eq!(down.len(), 1, "{kind:?}");
                assert_eq!(down[0].amplitude, downs.rise_per_ring);
                let centre = middle_of(&map).centre();
                assert!(
                    (added(&marked, &plain, centre) - downs.rise_per_ring).abs() < 1e-9,
                    "{kind:?}, seed {seed}"
                );
            }
            continue;
        }
        let mut factors = Vec::new();
        for seed in 1..=40 {
            let (map, marked, plain) = pair(&text, seed);
            let hills = hills_of(&map, seed);
            let amplitude = hills[0].amplitude;
            assert!(
                (0.75 * land.rise - 1e-9..=1.25 * land.rise + 1e-9).contains(&amplitude),
                "{kind:?}, seed {seed}: {amplitude} against a rise of {}",
                land.rise
            );
            factors.push(amplitude / land.rise);
            // Where nothing else is laid (marsh grows creeks), the height shows it.
            if marked.lines.is_empty() && marked.ponds.is_empty() {
                let centre = middle_of(&map).centre();
                assert!(
                    (added(&marked, &plain, centre) - amplitude).abs() < 1e-9,
                    "{kind:?}, seed {seed}"
                );
            }
        }
        // The factor is not one number: a ridge of several tiles is not level.
        let (lowest, highest) = factors
            .iter()
            .fold((f64::MAX, f64::MIN), |(low, high), factor| {
                (low.min(*factor), high.max(*factor))
            });
        assert!(highest - lowest > 0.2, "{kind:?}: {lowest} to {highest}");
    }
}

#[test]
fn the_factor_of_a_tile_does_not_depend_on_the_other_tiles_of_the_map() {
    let (alone, _, _) = pair(RING_RAISED, 6);
    let (with_company, _, _) = pair(".. he he+ he+\n he he+ he he\n.. he he he\n", 6);
    let first = hills_of(&alone, 6)[0];
    let other = hills_of(&with_company, 6)
        .into_iter()
        .find(|hill| hill.hex == first.hex)
        .expect("the same tile");
    assert_eq!(first.amplitude, other.amplitude);
}

#[test]
fn two_neighbouring_raised_tiles_make_a_ridge_with_no_saddle_between_them() {
    let text = "he he he he he\n he he+ he+ he he\nhe he he he he\n";
    for seed in 1..=10 {
        let (map, marked, plain) = pair(text, seed);
        let hills = hills_of(&map, seed);
        assert_eq!(hills.len(), 2);
        let (low, high) = (
            hills[0].amplitude.min(hills[1].amplitude),
            hills[0].amplitude.max(hills[1].amplitude),
        );
        let (from, to) = (hills[0].hex.centre(), hills[1].hex.centre());
        for step in 0..=200 {
            let point = from + (to - from) * (f64::from(step) / 200.0);
            let rise = added(&marked, &plain, point);
            assert!(
                (low - 1e-9..=high + 1e-9).contains(&rise),
                "seed {seed}: {rise} between {low} and {high} at step {step}"
            );
        }
    }
}

#[test]
fn three_raised_tiles_make_a_plateau_at_the_mean_of_their_amplitudes() {
    // Three tiles that all touch each other: in the middle of the triangle the
    // three kernels add up to more than one, so the rise is the weighted mean in full.
    let text = "he he he he he\n he he+ he+ he he\nhe he he+ he he\n he he he he he\n";
    for seed in 1..=10 {
        let (map, marked, plain) = pair(text, seed);
        let hills = hills_of(&map, seed);
        assert_eq!(hills.len(), 3);
        let middle =
            (hills[0].hex.centre() + hills[1].hex.centre() + hills[2].hex.centre()) * (1.0 / 3.0);
        let mean = hills.iter().map(|hill| hill.amplitude).sum::<f64>() / 3.0;
        assert!(
            (added(&marked, &plain, middle) - mean).abs() < 1e-9,
            "seed {seed}"
        );
    }
}

#[test]
fn a_dike_or_a_willow_lane_raised_between_two_raised_heath_tiles_carries_the_ridge_across() {
    for line in ["dk+", "wi+"] {
        let text = format!("he he he he he\n he he+ {line} he+ he\nhe he he he he\n");
        for seed in 1..=10 {
            let (map, marked, plain) = pair(&text, seed);
            let hills = hills_of(&map, seed);
            assert_eq!(hills.len(), 3);
            let dike = hills
                .iter()
                .find(|hill| {
                    matches!(
                        map.kind_at(hill.hex),
                        Some(TileKind::Dike | TileKind::Willows)
                    )
                })
                .expect("the line tile is a hill");
            let rise = added(&marked, &plain, dike.hex.centre());
            assert!(rise >= 0.75 * 5.0 * 0.75, "{line}, seed {seed}: {rise}");
            // Its amplitude is the heath beside it, and the ridge runs on both ways.
            assert!((rise - dike.amplitude).abs() < 1e-9, "{line}, seed {seed}");
            assert!(
                (3.75..=6.25).contains(&dike.amplitude),
                "{line}, seed {seed}: {}",
                dike.amplitude
            );
            for hill in hills.iter().filter(|hill| hill.hex != dike.hex) {
                let (from, to) = (hill.hex.centre(), dike.hex.centre());
                for step in 0..=20 {
                    let point = from + (to - from) * (f64::from(step) / 20.0);
                    let along = added(&marked, &plain, point);
                    assert!(
                        along >= 0.75 * 5.0 * 0.75 - 1e-9,
                        "{line}, seed {seed}: {along} at step {step}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_lake_shore_does_not_move_and_a_hill_is_in_full_from_twelve_metres_of_water() {
    let text = "la la he+ he+ he he\n la he+ he+ he he he\nla la he he he he\n la la he he he he\n";
    let (mut shore_points, mut full, mut fading) = (0, 0, 0);
    for seed in 1..=4 {
        let (map, marked, plain) = pair(text, seed);
        let hills = hills_of(&map, seed);
        assert_eq!(hills.len(), 4);
        for chain in &marked.chains {
            let roles = (rules(chain.grounds.0).role, rules(chain.grounds.1).role);
            if !matches!(roles, (Role::OpenWater(_), _) | (_, Role::OpenWater(_))) {
                continue;
            }
            for point in &chain.line {
                let Some(height) = marked.surface.height(*point) else {
                    continue;
                };
                assert!(height.abs() < 1e-6, "seed {seed}: {height} at {point:?}");
                assert!(
                    (height - height_at(&plain, *point)).abs() < 1e-9,
                    "seed {seed}: the shore moved at {point:?}"
                );
                shore_points += 1;
            }
        }
        for point in grid(&marked) {
            if !is_land(&marked, point) {
                continue;
            }
            let from_water = distance_to_water(&marked, point);
            let rise = expected_rise(&hills, point);
            let wanted = rise * smoothstep(0.0, 12.0, from_water);
            assert!(
                (added(&marked, &plain, point) - wanted).abs() < 1e-9,
                "seed {seed}: {} against {wanted} at {point:?}, {from_water} m from water",
                added(&marked, &plain, point)
            );
            if from_water >= 12.0 && rise > 0.5 {
                assert!((added(&marked, &plain, point) - rise).abs() < 1e-9);
                full += 1;
            } else if from_water > 1.0 && from_water < 11.0 && rise > 0.5 {
                // Strictly between: the hill is there, and not in full.
                assert!(added(&marked, &plain, point) < rise);
                fading += 1;
            }
        }
    }
    assert!(
        shore_points > 100 && full > 100 && fading > 100,
        "{shore_points} {full} {fading}"
    );
}

#[test]
fn a_ditch_through_raised_tiles_keeps_its_edge_and_its_water_and_the_hill_stands_back_from_it() {
    // Raised heath all round a ditch of three tiles that runs east to west.
    let text = "he+ he+ he+ he+ he+ he+\n he+ he+ he+ he+ he+ he+\nhe+ di di di he+ he+\n he+ he+ he+ he+ he+ he+\nhe+ he+ he+ he+ he+ he+\n";
    let mut beside = 0;
    for seed in 1..=6 {
        let (map, marked, plain) = pair(text, seed);
        let hills = hills_of(&map, seed);
        let ditch = marked
            .lines
            .iter()
            .find(|line| line.kind == TileKind::Ditch)
            .unwrap();
        let middle = ditch.points.len() / 2;
        let (start, end) = (ditch.points[middle], ditch.points[middle + 1]);
        let centre = (start + end) * 0.5;
        let along = end - start;
        let sideways = Point::new(-along.y, along.x) * (1.0 / along.length());
        // The ditch is 2 m wide: its edge is 1 m from its middle. There the
        // hill is nothing, and the water in the ditch is where it was.
        for side in [1.0, -1.0] {
            let edge = centre + sideways * side;
            assert!(height_at(&marked, edge).abs() < 1e-9, "seed {seed}");
            assert!(added(&marked, &plain, edge).abs() < 1e-9, "seed {seed}");
        }
        for across_it in [0.0, 0.25, 0.5, 0.75] {
            let point = centre + sideways * across_it;
            assert!(
                added(&marked, &plain, point).abs() < 1e-12,
                "seed {seed}: the water moved at {across_it} m"
            );
        }
        assert!(
            (height_at(&marked, centre) + 0.6).abs() < 1e-9,
            "seed {seed}"
        );
        // Away from it the hill comes back, never more than it is.
        for metres in [3.0, 6.0, 9.0, 12.0, 15.0, 20.0] {
            let point = centre + sideways * (1.0 + metres);
            if marked.surface.height(point).is_none() {
                continue;
            }
            let rise = expected_rise(&hills, point);
            let now = added(&marked, &plain, point);
            assert!(
                (0.0..=rise + 1e-9).contains(&now),
                "seed {seed}: {now} of {rise}"
            );
            if metres >= 12.0 && distance_to_water(&marked, point) >= 12.0 {
                assert!((now - rise).abs() < 1e-9, "seed {seed}: {now} of {rise}");
                beside += 1;
            }
        }
    }
    assert!(beside > 5, "{beside}");
}

/// Whether `point` is on dry land: no water line or pond over it.
fn is_dry(layout: &Layout, point: Point) -> bool {
    layout
        .lines
        .iter()
        .filter(|line| line.family.is_water())
        .all(|line| point.distance_to_line(&line.points, line.closed) > line.width / 2.0)
        && layout
            .ponds
            .iter()
            .all(|pond| !point.inside(std::slice::from_ref(&pond.outline)))
}

#[test]
fn lowered_land_never_goes_under_the_water_and_a_lowered_heath_is_three_tenths_of_itself() {
    // Every land kind, lowered, with a lake beside some of them.
    let text = "la la pa- me- ha- da- cr-\n la bu- or- wo- ca- he- bo-\nla sa- ma- pa- me- wo- he-\n la la ha- cr- da- bo- sa-\n";
    let mut dry_samples = 0;
    for seed in 1..=6 {
        let (_, marked, plain) = pair(text, seed);
        for point in grid(&marked) {
            if !is_land(&marked, point) || !is_dry(&marked, point) {
                continue;
            }
            let height = height_at(&marked, point);
            assert!(height >= -1e-12, "seed {seed}: {height} at {point:?}");
            // (Beside water the bank of a line is as wide as the ground is high, so a
            // lowered ground can have a steeper bank, and be a hair higher on it.)
            if distance_to_water(&marked, point) > 6.0 {
                assert!(
                    height <= height_at(&plain, point) + 1e-12,
                    "seed {seed}: lowered land is higher at {point:?}"
                );
            }
            dry_samples += 1;
        }
    }
    assert!(dry_samples > 10_000, "{dry_samples}");

    for seed in 1..=10 {
        let (map, marked, plain) = pair(RING_LOWERED, seed);
        let middle = middle_of(&map).centre();
        let unmarked = height_at(&plain, middle);
        assert!(unmarked > 1.0, "seed {seed}");
        assert!(
            (height_at(&marked, middle) - 0.3 * unmarked).abs() < 1e-9,
            "seed {seed}: {} against {unmarked}",
            height_at(&marked, middle)
        );
        for beside in middle_of(&map).neighbours() {
            assert!(
                added(&marked, &plain, beside.centre()).abs() < 1e-9,
                "seed {seed}"
            );
        }
    }
}

#[test]
fn a_lowered_pasture_at_half_a_metre_is_a_wet_dip_and_a_lowered_heath_at_two_is_a_hollow() {
    // The figures of the brief: 0.5 m becomes 0.15 m and 2 m becomes 0.6 m.
    let level_of = |kind: TileKind| match rules(kind).role {
        Role::Ground(land) => land.level,
        _ => unreachable!(),
    };
    assert!((level_of(TileKind::Pasture) * 0.3 - 0.15).abs() < 1e-12);
    assert!((level_of(TileKind::Heath) * 0.3 - 0.6).abs() < 1e-12);
    let (map, marked, plain) = pair(".. pa pa\n pa pa- pa\n.. pa pa\n", 3);
    let middle = middle_of(&map).centre();
    assert!((height_at(&marked, middle) - 0.3 * height_at(&plain, middle)).abs() < 1e-9);
    assert!((height_at(&marked, middle) - 0.15).abs() < 0.03);
}

#[test]
fn a_raised_and_a_lowered_tile_side_by_side_are_finite_and_continuous() {
    for text in [
        ".. he he he\n he he+ he- he\n.. he he he\n",
        "he he he he he\n he sa+ he- he he\nhe he wo+ pa- he\n he he he he he\n",
    ] {
        for seed in 1..=3 {
            let (_, marked, plain) = pair(text, seed);
            // The existing fan where three grounds meet is not the hills' doing.
            let junctions: Vec<Point> = marked
                .chains
                .iter()
                .filter(|chain| !chain.closed)
                .flat_map(|chain| [chain.line[0], chain.line[chain.line.len() - 1]])
                .collect();
            let (mut compared, mut smooth) = (0, 0);
            for point in grid(&marked) {
                let Some(height) = marked.surface.height(point) else {
                    continue;
                };
                assert!(height.is_finite(), "seed {seed}: {height} at {point:?}");
                if junctions
                    .iter()
                    .any(|junction| junction.distance(point) < 2.0)
                {
                    continue;
                }
                let from_borders = marked
                    .chains
                    .iter()
                    .map(|chain| point.distance_to_line(&chain.line, chain.closed))
                    .fold(f64::INFINITY, f64::min);
                for step in [Point::new(0.1, 0.0), Point::new(0.0, 0.1)] {
                    let Some(next) = marked.surface.height(point + step) else {
                        continue;
                    };
                    assert!(next.is_finite());
                    assert!(
                        (next - height).abs() <= 0.25,
                        "seed {seed}: {height} to {next} at {point:?}"
                    );
                    compared += 1;
                    // Away from every border nothing but the hills moves the height, and they are gentle.
                    if from_borders > 3.0 {
                        let before = added(&marked, &plain, point);
                        let after = added(&marked, &plain, point + step);
                        assert!(
                            (after - before).abs() < 0.1 * 1.6,
                            "seed {seed}: the hills step from {before} to {after} at {point:?}"
                        );
                        smooth += 1;
                    }
                }
            }
            assert!(compared > 2000 && smooth > 500, "{compared} {smooth}");
        }
    }
}

#[test]
fn the_height_does_not_step_across_any_border_between_two_lands_on_the_hills_map() {
    let mut tested = 0;
    for seed in 1..=4 {
        let map = TileMap::parse(HILLS_MAP).unwrap();
        assert_eq!(map.lifted().count(), 9 + 2 + 1 - 1);
        let layout = Layout::new(&map, seed);
        // Within a metre of where three grounds meet the pulls of the borders
        // fan out and the height is not continuous (see the README).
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
        for chain in &layout.chains {
            let (Role::Ground(_), Role::Ground(_)) =
                (rules(chain.grounds.0).role, rules(chain.grounds.1).role)
            else {
                continue;
            };
            for (index, vertex) in inner_points(chain) {
                let next = chain.line[(index + 1) % chain.line.len()];
                let normal = across(&chain.line, index, chain.closed);
                for fraction in [0.0, 0.25, 0.5, 0.75] {
                    let point = vertex + (next - vertex) * fraction;
                    if near_junction(point) || (index + 1 == chain.line.len() && !chain.closed) {
                        continue;
                    }
                    let (left, right) = (point + normal * 0.005, point - normal * 0.005);
                    let (Some(first), Some(second)) =
                        (layout.surface.height(left), layout.surface.height(right))
                    else {
                        continue;
                    };
                    assert!(
                        (first - second).abs() < 0.02,
                        "seed {seed}: a step of {} at {point:?}",
                        (first - second).abs()
                    );
                    tested += 1;
                }
            }
        }
    }
    assert!(tested > 400, "{tested}");
}

#[test]
fn a_hill_makes_the_surface_smooth_not_flat_cut_and_the_grid_does_not_show_in_it() {
    // Along a line across the tiles of a raised heath ridge the rise is a
    // smooth curve: no step, and its slope is bounded by what the kernel allows.
    let (_, marked, plain) = pair(
        "he he he he he he\n he he+ he+ he+ he he\nhe he he he he he\n",
        2,
    );
    let mut random = Random::new(5);
    let mut biggest = 0.0_f64;
    for _ in 0..200 {
        let hex = marked.hexes[random.below(marked.hexes.len())].0;
        let start =
            hex.centre() + Point::new(random.unit() * 20.0 - 10.0, random.unit() * 20.0 - 10.0);
        let angle = random.unit() * std::f64::consts::TAU;
        let unit = Point::new(angle.cos(), angle.sin());
        let mut previous = None;
        for step in 0..300 {
            let point = start + unit * (f64::from(step) * 0.05);
            if marked.surface.height(point).is_none() {
                break;
            }
            let now = added(&marked, &plain, point);
            if let Some(before) = previous {
                biggest = biggest.max(f64::abs(now - before) / 0.05);
            }
            previous = Some(now);
        }
    }
    // 6.25 m of hill over 29.44 m with a kernel steepest 1.54 / R: about 0.6 m per metre at most.
    assert!(biggest > 0.05 && biggest < 1.5, "{biggest}");
}

#[test]
fn the_summary_counts_raised_and_lowered_tiles_when_there_are_any() {
    let (_, marked, plain) = pair("he he+ he+ he\n he+ he- pa- he\nhe+ he he he\n", 2);
    let summary = marked.summary();
    assert!(
        summary.contains("12 hexes, 4 raised, 2 lowered, "),
        "{summary}"
    );
    assert!(!plain.summary().contains("raised") && !plain.summary().contains("lowered"));
    let only_raised = Layout::new(&TileMap::parse("he he+\n").unwrap(), 1).summary();
    assert!(only_raised.contains("2 hexes, 1 raised, "), "{only_raised}");
    assert!(!only_raised.contains("lowered"), "{only_raised}");
    let only_lowered = Layout::new(&TileMap::parse("he- he\n").unwrap(), 1).summary();
    assert!(
        only_lowered.contains("2 hexes, 1 lowered, "),
        "{only_lowered}"
    );
}

#[test]
fn the_summary_of_the_hills_map_says_how_high_the_dunes_stand() {
    let layout = Layout::new(&TileMap::parse(HILLS_MAP).unwrap(), 1);
    let relief = layout.relief();
    // Sand stands 3 m, and three raised sand tiles side by side are a plateau of
    // 8 m times 0.75 to 1.25 on top of that, and a little rough.
    assert!(
        relief.highest > 9.0 && relief.highest < 16.0,
        "{}",
        relief.highest
    );
    assert!(relief.lowest > -1.5, "{}", relief.lowest);
}

/// Pasture all round, the tile at row 2, column 2 given `middle`, and the line that follows it.
fn with_a_height(middle: &str, lines: &str) -> TileMap {
    let mut text = String::new();
    for row in 0..5 {
        text.push_str(if row % 2 == 1 { " " } else { "" });
        for column in 0..5 {
            text.push_str(if (row, column) == (2, 2) {
                middle
            } else {
                "pa"
            });
            text.push(' ');
        }
        text.push('\n');
    }
    TileMap::parse(&format!("{text}{lines}")).unwrap()
}

#[test]
fn a_tile_with_a_height_is_a_hill_of_that_height_raised_or_not_whatever_the_seed_and_the_kind() {
    let place = Place::new(2, 2);
    let hex = place.hex();
    for text in ["pa", "pa+", "he", "sa+"] {
        let map = with_a_height(text, "height 2 2 7.5\n");
        for seed in [1, 2, 99] {
            let hills = hills_of(&map, seed);
            assert_eq!(hills.len(), 1, "{text} seed {seed}");
            assert_eq!(
                (hills[0].hex, hills[0].amplitude),
                (hex, 7.5),
                "{text} seed {seed}"
            );
        }
    }
    // a tile with no number is what it was: no mark no hill, a mark the kind's rise times the factor
    assert!(hills_of(&with_a_height("pa", ""), 1).is_empty());
    let marked = hills_of(&with_a_height("sa+", ""), 1);
    assert_eq!(marked.len(), 1);
    assert_ne!(marked[0].amplitude, 7.5);
    // a number on water is kept and not used: no hill while the tile is water, and the hill again when it is not
    let flooded = with_a_height("la", "height 2 2 7.5\n");
    assert!(hills_of(&flooded, 1).is_empty());
    let dry = flooded.painted(place, TileKind::Pasture);
    assert_eq!(hills_of(&dry, 1)[0].amplitude, 7.5);
    // a number of 0 is no hill, and is none on a raised tile either: the survey says it is level
    assert!(hills_of(&with_a_height("sa+", "height 2 2 0\n"), 1).is_empty());
}

#[test]
fn the_ground_stands_the_height_of_its_number_at_the_middle_of_the_tile() {
    let map = with_a_height("pa", "height 2 2 7.5\n");
    let plain = Layout::new(&without_marks(&map), 1);
    let layout = Layout::new(&map, 1);
    let middle = Place::new(2, 2).hex().centre();
    assert!((added(&layout, &plain, middle) - 7.5).abs() < 0.05);
    // the tiles beside it have none
    for direction in 0..6 {
        let beside = Place::new(2, 2).hex().neighbour(direction).centre();
        assert!(added(&layout, &plain, beside).abs() < 0.05);
    }
}
