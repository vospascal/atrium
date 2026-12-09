//! Swales: the troughs of damp ground by open water, and the long pools in them.

use super::shores::*;
use super::*;
use crate::fixtures::laid_out_by;
use crate::kinds::{rules, Role};

const SEEDS: std::ops::RangeInclusive<u64> = 1..=4;
/// How far the swales of damp ground reach, in metres (the kind's own number).
const REACH: f64 = 80.0;

/// Two rows of lake, six of damp ground and two of pasture, along the north.
fn foreland(seed: u64) -> &'static Layout {
    laid_out_by("lake 2, damp 6, pasture 2", seed, || {
        let (_, map) = strip_map(
            Side::North,
            [
                (TileKind::Lake, 2),
                (TileKind::Damp, 6),
                (TileKind::Pasture, 2),
            ],
            12,
        );
        Layout::new(&map, seed)
    })
}

fn inland(layout: &Layout, spacing: f64) -> Vec<Inland> {
    inland_lines(layout, TileKind::Lake, TileKind::Damp, spacing, 40.0, 100.0)
}

/// The range of heights: highest less lowest.
fn range(heights: impl Iterator<Item = f64>) -> f64 {
    let (low, high) = heights.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), height| {
        (low.min(height), high.max(height))
    });
    high - low
}

#[test]
fn damp_ground_beside_a_lake_has_troughs_along_the_shore_and_stays_above_the_water() {
    let Role::Ground(damp) = rules(TileKind::Damp).role else {
        panic!("damp is land");
    };
    let swales = damp.swales.expect("damp ground has swales");
    // The numbers the kind states: they reach 80 m, 20 m apart, 0.2 m above and below the level.
    assert_eq!(
        (swales.reach, swales.spacing, swales.relief),
        (REACH, 20.0, 0.2)
    );
    for seed in SEEDS {
        let lines = inland(foreland(seed), 25.0);
        assert!(lines.len() >= 8, "seed {seed}: {} lines", lines.len());
        let mut with_a_trough = 0;
        for line in &lines {
            // Every point of the damp ground is above the water, but on the shore itself.
            for (from_shore, height) in &line.samples {
                if *from_shore > 1.0 && *from_shore < 100.0 {
                    assert!(
                        *height > 0.05,
                        "seed {seed}: {height} m at {from_shore} m from the shore"
                    );
                }
            }
            // Down and up again within the reach: a point with ground at least
            // 0.15 m higher before it, and again after it, between 12 and 70 m.
            let within: Vec<(f64, f64)> = line
                .samples
                .iter()
                .copied()
                .filter(|(from_shore, _)| (12.0..=70.0).contains(from_shore))
                .collect();
            let has_trough = (0..within.len()).any(|index| {
                let height = within[index].1;
                within[..index]
                    .iter()
                    .any(|(_, before)| *before >= height + 0.15)
                    && within[index..]
                        .iter()
                        .any(|(_, after)| *after >= height + 0.15)
            });
            with_a_trough += usize::from(has_trough);
        }
        assert!(
            with_a_trough == lines.len(),
            "seed {seed}: {with_a_trough} of {} lines have a trough",
            lines.len()
        );
    }
}

#[test]
fn along_the_shore_the_ground_of_a_foreland_varies_far_less_than_across_it() {
    for seed in SEEDS {
        // Lines three metres apart: one per step along the shore at a fixed distance from it.
        let lines = inland(foreland(seed), 3.0);
        let across = mean(
            lines
                .iter()
                .step_by(8)
                .map(|line| range((12..70).map(|metres| line.height(f64::from(metres))))),
        );
        let mut along = Vec::new();
        for window in lines.chunks(20).filter(|window| window.len() == 20) {
            for metres in (20..60).step_by(4) {
                along.push(range(
                    window.iter().map(|line| line.height(f64::from(metres))),
                ));
            }
        }
        let along = mean(along.into_iter());
        assert!(across > 0.3, "seed {seed}: {across} m across");
        assert!(
            along < 0.4 * across,
            "seed {seed}: {along} m along a 57 m stretch against {across} m across"
        );
    }
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
    sum / f64::from(count)
}

/// The length and width of the outline of `pool`, and the direction it lies in
/// (an angle in radians in 0 to pi): the principal axis of its points.
fn shape_of(pool: &Pool) -> (f64, f64, f64) {
    let count = pool.outline.len() as f64;
    let middle = pool
        .outline
        .iter()
        .fold(Point::new(0.0, 0.0), |sum, point| sum + *point)
        * (1.0 / count);
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for point in &pool.outline {
        let offset = *point - middle;
        xx += offset.x * offset.x;
        yy += offset.y * offset.y;
        xy += offset.x * offset.y;
    }
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    let along = Point::new(angle.cos(), angle.sin());
    let across = Point::new(-along.y, along.x);
    let extent = |direction: Point| {
        range(pool.outline.iter().map(|point| {
            let offset = *point - middle;
            offset.x * direction.x + offset.y * direction.y
        }))
    };
    (
        extent(along),
        extent(across),
        angle.rem_euclid(std::f64::consts::PI),
    )
}

/// How far `point` is from the lake, and the direction of the shore there, in 0 to pi:
/// the direction a few tens of metres of it make, as the shore itself wiggles by a metre
/// or two in a few metres.
fn shore_near(layout: &Layout, point: Point) -> (f64, f64) {
    let mut nearest = (f64::INFINITY, 0.0);
    for chain in layout
        .chains
        .iter()
        .filter(|chain| chain.grounds.0 == TileKind::Lake || chain.grounds.1 == TileKind::Lake)
    {
        for (index, shore) in chain.line.iter().enumerate() {
            let distance = point.distance(*shore);
            if distance < nearest.0 {
                let along = smoothed_along(&chain.line, index, chain.closed);
                nearest = (
                    distance,
                    along.y.atan2(along.x).rem_euclid(std::f64::consts::PI),
                );
            }
        }
    }
    nearest
}

#[test]
fn the_pools_of_damp_ground_within_reach_of_a_lake_are_long_and_lie_along_its_shore() {
    // Whether a pool is long is decided where its candidate is, before the warp moves a
    // round one by up to 4.6 m and the trough moves a long one by up to half the spacing
    // (10 m): so the pools that are long are within the reach and 10 m, the round ones
    // beyond it less 5 m, and so every pool within 75 m is long.
    let (mut long, mut round) = (0, 0);
    for seed in SEEDS {
        let layout = foreland(seed);
        for pool in &layout.pools {
            let (length, width, angle) = shape_of(pool);
            let (from_shore, shore) = shore_near(layout, pool.centre);
            // A long pool's radius is half its length, 3 m or more; a round one's is 1.4 m or less.
            if pool.radius >= 3.0 {
                long += 1;
                assert!(
                    from_shore <= REACH + 10.0,
                    "seed {seed}: a long pool at {from_shore} m"
                );
                assert!(
                    (6.0..=14.5).contains(&length) && (1.1..=2.1).contains(&width),
                    "seed {seed}: {length} by {width} m"
                );
                let turned = (angle - shore).abs();
                let turned = turned.min(std::f64::consts::PI - turned).to_degrees();
                assert!(
                    turned <= 25.0,
                    "seed {seed}: {turned} degrees off the shore at {from_shore} m"
                );
            } else {
                round += 1;
                assert!(
                    from_shore > REACH - 5.0,
                    "seed {seed}: a round pool at {from_shore} m"
                );
                // A round pool is round as before: radius 0.7 to 1.4 m (a little out of round by the warp).
                assert!(
                    (0.7..=1.4).contains(&pool.radius),
                    "seed {seed}: radius {}, {length} by {width} m at {from_shore} m",
                    pool.radius
                );
            }
        }
    }
    assert!(long >= 20, "{long} long pools");
    assert!(round >= 20, "{round} round pools");
}

#[test]
fn every_pool_of_a_foreland_is_level_inside_its_patch_and_clear_of_the_path() {
    for seed in SEEDS {
        let layout = foreland(seed);
        for pool in &layout.pools {
            let middle = layout.surface.height_near(pool.centre);
            for point in &pool.outline {
                // A long pool is wholly inside its patch (a round one only its middle is).
                if pool.radius >= 3.0 {
                    assert_eq!(
                        layout.surface.ground(*point),
                        Some(TileKind::Damp),
                        "seed {seed}"
                    );
                }
                let drop = (layout.surface.height_near(*point) - middle).abs();
                assert!(drop <= 0.3 + 1e-9, "seed {seed}: {drop} m off level");
                if let Some(path) = &layout.path {
                    assert!(
                        point.distance_to_line(&path.line, false) > 2.0,
                        "seed {seed}"
                    );
                }
            }
        }
        // The long pools of one trough do not run into each other.
        let long: Vec<&Pool> = layout
            .pools
            .iter()
            .filter(|pool| pool.radius >= 3.0)
            .collect();
        for (index, first) in long.iter().enumerate() {
            for second in &long[index + 1..] {
                assert!(
                    first.centre.distance(second.centre) >= first.radius + second.radius,
                    "seed {seed}: two long pools overlap"
                );
            }
        }
    }
}

#[test]
fn a_long_pool_is_an_ellipse_that_the_height_the_drawing_and_the_scatter_all_read_as_its_outline() {
    use crate::layout::ponds::long;
    let along = Point::new(0.6, 0.8);
    let pool = long(TileKind::Damp, Point::new(40.0, 10.0), 10.0, 1.6, along);
    let (length, width, angle) = shape_of(&pool);
    assert!((length - 10.0).abs() < 0.05, "{length}");
    assert!((width - 1.6).abs() < 0.05, "{width}");
    assert!((angle - along.y.atan2(along.x)).abs() < 1e-3);
    // Its centre is the middle of its outline and its radius is how far the outline gets from it.
    assert_eq!(pool.radius, 5.0);
    let farthest = pool
        .outline
        .iter()
        .map(|point| point.distance(pool.centre))
        .fold(0.0, f64::max);
    assert!((farthest - pool.radius).abs() < 0.01, "{farthest}");
    assert!(Point::new(40.0, 10.0).inside(std::slice::from_ref(&pool.outline)));
}
