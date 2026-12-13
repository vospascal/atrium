//! Swales: the troughs of damp ground by open water, and the long pools in them.

use super::shores::*;
use super::*;
use crate::fixtures::{laid_out, laid_out_by, started_layouts};
use crate::kinds::{rules, Role};
use crate::parallel::in_parallel;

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

/// The gap damp ground keeps between its long pools, in metres.
fn gap_of_damp() -> f64 {
    rules(TileKind::Damp)
        .pools
        .and_then(|pools| pools.troughs)
        .expect("damp ground has long pools")
        .gap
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

/// How far `point` is from the open water `waters`, and the direction a trough has there, in 0 to pi:
/// across the line from the point to the nearest point of the shore (a trough is a line of equal
/// distance from it). Read at the nearest point and not by smoothing the shore's own direction,
/// which is not defined at the tip of a spit or a star-shaped lake.
fn shore_near_of(layout: &Layout, point: Point, waters: &[TileKind]) -> (f64, f64) {
    let mut nearest = (f64::INFINITY, Point::new(0.0, 0.0));
    for chain in layout
        .chains
        .iter()
        .filter(|chain| waters.contains(&chain.grounds.0) || waters.contains(&chain.grounds.1))
    {
        let count = chain.line.len();
        let segments = if chain.closed { count } else { count - 1 };
        for index in 0..segments {
            let (start, end) = (chain.line[index], chain.line[(index + 1) % count]);
            let along = end - start;
            let length_squared = along.x * along.x + along.y * along.y;
            let fraction = if length_squared == 0.0 {
                0.0
            } else {
                (((point - start).x * along.x + (point - start).y * along.y) / length_squared)
                    .clamp(0.0, 1.0)
            };
            let foot = start + along * fraction;
            let distance = point.distance(foot);
            if distance < nearest.0 {
                nearest = (distance, foot);
            }
        }
    }
    let away = point - nearest.1;
    (
        nearest.0,
        (-away.x).atan2(away.y).rem_euclid(std::f64::consts::PI),
    )
}

fn shore_near_any(layout: &Layout, point: Point) -> (f64, f64) {
    shore_near_of(layout, point, &[TileKind::Lake, TileKind::Sea])
}

fn shore_near(layout: &Layout, point: Point) -> (f64, f64) {
    shore_near_of(layout, point, &[TileKind::Lake])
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
                // The outline is moved across by up to a fifth of the width either way: 1.4 of it at the most.
                assert!(
                    (6.0..=14.5).contains(&length) && (1.1..=2.9).contains(&width),
                    "seed {seed}: {length} by {width} m"
                );
                assert!(length > 3.0 * width, "seed {seed}: {length} by {width} m");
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
                if let Some(path) = layout.paths.first() {
                    assert!(
                        point.distance_to_line(&path.line, false) > 2.0,
                        "seed {seed}"
                    );
                }
            }
        }
        // The long pools keep the kind's gap clear of each other.
        let long: Vec<&Pool> = layout
            .pools
            .iter()
            .filter(|pool| pool.radius >= 3.0)
            .collect();
        for (index, first) in long.iter().enumerate() {
            for second in &long[index + 1..] {
                assert!(
                    first.centre.distance(second.centre)
                        >= first.radius + second.radius + gap_of_damp(),
                    "seed {seed}: two long pools too close"
                );
            }
        }
    }
}

#[test]
fn a_long_pool_is_an_ellipse_the_warp_moves_a_little_and_its_outline_is_what_everything_reads() {
    use crate::layout::ponds::long;
    let (map, placed) = surrounded(&[(Hex::new(0, 0), TileKind::Damp)]);
    let warp = warp_of(&map, 5);
    let along = Point::new(0.6, 0.8);
    let across = Point::new(-along.y, along.x);
    let (length, width) = (10.0, 1.6);
    let mut moved_most = 0.0_f64;
    // Every spot of the tile, a few metres apart: wherever it is the outline stays within a fifth of
    // the width of its ellipse, so a pool is never folded, and it is still more than three times as long as wide.
    for column in -3..=3 {
        for row in -3..=3 {
            let middle = placed[0].centre() + Point::new(f64::from(column), f64::from(row)) * 4.0;
            let pool = long(TileKind::Damp, middle, length, width, along, &warp);
            for point in &pool.outline {
                let offset = *point - middle;
                let lengthwise = offset.x * along.x + offset.y * along.y;
                let sideways = offset.x * across.x + offset.y * across.y;
                // The ellipse's half width at that place along it.
                let half = width / 2.0
                    * (1.0 - (lengthwise / (length / 2.0)).powi(2))
                        .max(0.0)
                        .sqrt();
                let moved = (sideways.abs() - half).abs();
                assert!(moved <= 0.2 * width + 1e-9, "{moved} m off the ellipse");
                moved_most = moved_most.max(moved);
            }
            let (long_extent, wide_extent, angle) = shape_of(&pool);
            assert!(
                long_extent > 3.0 * wide_extent,
                "{long_extent} by {wide_extent}"
            );
            assert!((long_extent - length).abs() < 0.2, "{long_extent}");
            let turned = (angle - along.y.atan2(along.x)).abs();
            assert!(turned.min(std::f64::consts::PI - turned) < 0.15, "{turned}");
            // Its centre is where it was put, and its radius is half its length.
            assert_eq!(pool.centre, middle);
            assert_eq!(pool.radius, 5.0);
            assert!(middle.inside(std::slice::from_ref(&pool.outline)));
        }
    }
    // The warp does move it: a pool is not the smooth ellipse it was.
    assert!(moved_most > 0.05, "{moved_most}");
}

const UITERWAARD: &str = include_str!("../../../../../art/map/tiles/sketches/uiterwaard.map");

/// The area of a tile, in square metres.
const TILE_AREA: f64 = crate::hex::SPACING * crate::hex::SPACING * 0.866_025_403_784_438_6;

/// For every patch of damp ground in `layout`: the area of it that is within the reach of open water,
/// in square metres, and how many long pools have their middle in it. The area is counted from samples
/// 4 m apart.
fn patches(layout: &Layout) -> Vec<(f64, usize)> {
    let Role::Ground(damp) = rules(TileKind::Damp).role else {
        panic!("damp is land");
    };
    let swales = damp.swales.expect("damp ground has swales");
    layout
        .regions
        .iter()
        .filter(|region| region.ground == TileKind::Damp)
        .map(|region| {
            let points = region.rings.iter().flatten();
            let low = points
                .clone()
                .fold(Point::new(f64::INFINITY, f64::INFINITY), |low, point| {
                    Point::new(low.x.min(point.x), low.y.min(point.y))
                });
            let high = points.fold(
                Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
                |high, point| Point::new(high.x.max(point.x), high.y.max(point.y)),
            );
            let mut samples = 0;
            let mut y = low.y;
            while y < high.y {
                let mut x = low.x;
                while x < high.x {
                    let point = Point::new(x, y);
                    x += 4.0;
                    if point.inside(&region.rings) && layout.surface.has_swales_near(point, swales)
                    {
                        samples += 1;
                    }
                }
                y += 4.0;
            }
            let pools = layout
                .pools
                .iter()
                .filter(|pool| pool.source == TileKind::Damp && pool.radius >= 3.0)
                .filter(|pool| pool.centre.inside(&region.rings))
                .count();
            (f64::from(samples) * 16.0, pools)
        })
        .collect()
}

/// The 30 by 26 start maps and the damp patches of each.
fn started_patches() -> Vec<(u64, Vec<(f64, usize)>)> {
    let maps: Vec<_> = started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
        .collect();
    assert_eq!(maps.len(), 12);
    in_parallel(&maps, |started| (started.seed, patches(&started.layout)))
}

#[test]
fn over_twelve_start_maps_a_damp_patch_by_open_water_has_long_pools_at_about_one_per_eight_hundred_square_metres(
) {
    let (mut area, mut pools) = (0.0, 0);
    let mut patches_counted = 0;
    for (seed, patches) in started_patches() {
        for (within_reach, count) in patches {
            // Three tiles within reach or more: a pool for every 450 to 1300 m2 of it (one in 600
            // to 1000 on average, below), and four tiles or more have at least two.
            if within_reach >= 3.0 * TILE_AREA {
                let per_pool = within_reach / count.max(1) as f64;
                assert!(
                    count >= 1 && (450.0..=1300.0).contains(&per_pool),
                    "seed {seed}: {count} long pools on {within_reach} m2 within reach"
                );
                area += within_reach;
                pools += count;
                patches_counted += 1;
            }
            if within_reach >= 4.0 * TILE_AREA {
                assert!(
                    count >= 2,
                    "seed {seed}: {count} long pools on {within_reach} m2 within reach"
                );
            }
        }
    }
    assert!(patches_counted >= 15, "{patches_counted} patches");
    let per_pool = area / pools as f64;
    assert!(
        (650.0..=950.0).contains(&per_pool),
        "one long pool per {per_pool} m2 of {patches_counted} patches"
    );
}

#[test]
fn uiterwaard_seed_three_has_long_pools_though_its_damp_ground_is_under_three_tiles() {
    let layout = laid_out(UITERWAARD, 3);
    let found = patches(layout);
    assert_eq!(found.len(), 1);
    let (within_reach, count) = found[0];
    assert!(within_reach > 1500.0, "{within_reach} m2");
    assert!(count >= 2, "{count} long pools on {within_reach} m2");
    // They are pools of damp ground only.
    assert!(layout
        .pools
        .iter()
        .all(|pool| pool.source == TileKind::Damp));
}

#[test]
fn every_long_pool_of_the_start_maps_and_uiterwaard_is_level_in_its_trough_inside_its_patch_along_the_shore_and_clear_of_everything(
) {
    let Role::Ground(damp) = rules(TileKind::Damp).role else {
        panic!("damp is land");
    };
    let swales = damp.swales.expect("damp ground has swales");
    let mut layouts: Vec<(String, &'static Layout)> = started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
        .map(|started| (format!("start seed {}", started.seed), &started.layout))
        .collect();
    layouts.push(("uiterwaard".to_string(), laid_out(UITERWAARD, 3)));
    let checked = in_parallel(&layouts, |(name, layout)| {
        let (mut long, mut round) = (0, 0);
        for pool in layout
            .pools
            .iter()
            .filter(|pool| pool.source == TileKind::Damp)
        {
            let (from_shore, shore) = shore_near_any(layout, pool.centre);
            if pool.radius < 3.0 {
                // Damp ground beyond the reach keeps its round puddles: radius 0.7 to 1.4 m.
                round += 1;
                assert!(
                    from_shore > REACH - 5.0 && (0.7..=1.4).contains(&pool.radius),
                    "{name}: a round pool of radius {} at {from_shore} m",
                    pool.radius
                );
                continue;
            }
            long += 1;
            // Within the reach, and 10 m more for the move to the trough.
            assert!(
                from_shore <= REACH + 10.0,
                "{name}: a long pool at {from_shore} m"
            );
            // Longer than three times its width.
            let (length, width, angle) = shape_of(pool);
            assert!(length > 3.0 * width, "{name}: {length} by {width} m");
            // Along the shore, within 25 degrees.
            let turned = (angle - shore).abs();
            let turned = turned.min(std::f64::consts::PI - turned).to_degrees();
            assert!(turned <= 25.0, "{name}: {turned} degrees off the shore");
            // In a trough: the middle is the middle of the nearest one.
            let trough = layout
                .surface
                .trough_near(pool.centre, swales)
                .expect("a trough");
            assert!(
                trough.middle.distance(pool.centre) < 1.0,
                "{name}: {} m from the bottom of a trough",
                trough.middle.distance(pool.centre)
            );
            // Level.
            let middle = layout.surface.height_near(pool.centre);
            for point in &pool.outline {
                let drop = (layout.surface.height_near(*point) - middle).abs();
                assert!(drop <= 0.3 + 1e-9, "{name}: {drop} m off level");
            }
            // Wholly inside its patch.
            let region = layout
                .regions
                .iter()
                .find(|region| region.ground == TileKind::Damp && pool.centre.inside(&region.rings))
                .unwrap_or_else(|| panic!("{name}: a long pool outside every damp patch"));
            assert!(
                pool.outline.iter().all(|point| point.inside(&region.rings)),
                "{name}: a long pool leaves its patch"
            );
            // Clear of the path, the lines, the ponds and the other pools.
            if let Some(path) = layout.paths.first() {
                assert!(
                    pool.centre.distance_to_line(&path.line, false) >= 2.5 + pool.radius - 1e-9,
                    "{name}: a long pool on the path"
                );
            }
            for line in &layout.lines {
                assert!(
                    pool.centre.distance_to_line(&line.points, line.closed)
                        >= line.width / 2.0 + pool.radius - 1e-9,
                    "{name}: a long pool on a line"
                );
            }
            for pond in &layout.ponds {
                assert!(
                    pool.centre.distance(pond.centre) >= pond.radius + pool.radius - 1e-9,
                    "{name}: a long pool in a pond"
                );
            }
            for other in layout
                .pools
                .iter()
                .filter(|other| other.source == TileKind::Damp)
            {
                if !std::ptr::eq(other, pool) {
                    assert!(
                        other.centre.distance(pool.centre)
                            >= other.radius + pool.radius + gap_of_damp() - 1e-9,
                        "{name}: two pools too close"
                    );
                }
            }
        }
        (long, round)
    });
    let long: usize = checked.iter().map(|(long, _)| long).sum();
    let round: usize = checked.iter().map(|(_, round)| round).sum();
    assert!(long >= 200, "{long} long pools");
    assert!(round >= 20, "{round} round puddles");
}

#[test]
fn the_same_map_and_seed_lay_the_same_long_pools_and_another_seed_lays_others() {
    let again = Layout::new(&TileMap::parse(UITERWAARD).expect("a map that reads"), 3);
    let first = laid_out(UITERWAARD, 3);
    assert_eq!(first.pools.len(), again.pools.len());
    for (one, other) in first.pools.iter().zip(&again.pools) {
        assert_eq!(one.centre, other.centre);
        assert_eq!(one.outline, other.outline);
    }
    let elsewhere = laid_out(UITERWAARD, 4);
    assert!(
        first.pools.len() != elsewhere.pools.len()
            || first
                .pools
                .iter()
                .zip(&elsewhere.pools)
                .any(|(one, other)| one.centre != other.centre),
        "two seeds, the same pools"
    );
}
