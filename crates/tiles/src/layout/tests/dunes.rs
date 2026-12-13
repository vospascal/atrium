//! The foredune: what sand does where it meets the sea, and what it does not do
//! beside a lake or where the strip of sand is narrow.

use super::shores::*;
use super::*;
use crate::fixtures::{laid_out_by, started_layouts};
use crate::kinds::{rules, Role};
use crate::parallel::in_parallel;

const SEEDS: std::ops::RangeInclusive<u64> = 1..=4;

/// The layout of three rows (or columns) of `water`, `sand_rows` of sand and then
/// heath, with the water on `side`, at `seed`.
fn coast(water: TileKind, sand_rows: usize, side: Side, seed: u64) -> &'static Layout {
    let key = match (water, sand_rows, side) {
        (TileKind::Sea, 3, Side::North) => "sea 3, sand 3, heath 3 from the north",
        (TileKind::Sea, 3, Side::South) => "sea 3, sand 3, heath 3 from the south",
        (TileKind::Sea, 3, Side::West) => "sea 3, sand 3, heath 3 from the west",
        (TileKind::Sea, 3, Side::East) => "sea 3, sand 3, heath 3 from the east",
        (TileKind::Lake, 3, Side::North) => "lake 3, sand 3, heath 3 from the north",
        (TileKind::Sea, 1, Side::North) => "sea 3, sand 1, heath 5 from the north",
        (TileKind::Lake, 1, Side::North) => "lake 3, sand 1, heath 5 from the north",
        _ => panic!("a coast the tests do not use"),
    };
    laid_out_by(key, seed, || {
        let behind = if sand_rows == 3 { 3 } else { 5 };
        let (_, map) = strip_map(
            side,
            [
                (water, 3),
                (TileKind::Sand, sand_rows),
                (TileKind::Heath, behind),
            ],
            12,
        );
        Layout::new(&map, seed)
    })
}

/// The lines straight inland from the sea shore of `layout`: 80 m long, about 20 m apart.
fn inland(layout: &Layout) -> Vec<Inland> {
    inland_lines(layout, TileKind::Sea, TileKind::Sand, 20.0, 40.0, 80.0)
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
    sum / f64::from(count)
}

#[test]
fn inland_from_the_sea_the_height_rises_to_a_crest_and_is_lower_behind_it_and_never_steps() {
    for seed in SEEDS {
        let lines = inland(coast(TileKind::Sea, 3, Side::North, seed));
        assert!(lines.len() >= 10, "seed {seed}: {} lines", lines.len());
        let mut typical = 0;
        let mut crests = Vec::new();
        for line in &lines {
            let (from_shore, crest) = line.crest(0.0, 80.0);
            assert!(
                (25.0..=45.0).contains(&from_shore),
                "seed {seed}: the crest is {from_shore} m from the shore"
            );
            // A notch is lower than 6 m, never lower than the dune foot (3 m) and a little more.
            assert!((4.5..=11.5).contains(&crest), "seed {seed}: crest {crest}");
            crests.push((from_shore, crest));
            if (6.0..=11.0).contains(&crest) {
                typical += 1;
                // Lower again behind it: 30 m past the crest it is two metres down.
                let behind = line.height(from_shore + 30.0);
                assert!(
                    behind <= crest - 2.0,
                    "seed {seed}: {crest} at {from_shore} m, {behind} at 30 m past it"
                );
            }
            // Samples are half a metre apart along the line, and the surface has no step:
            // as far as 60 m, past which the heath's border (at 76 m, pulling over its
            // last 4 m) takes the sand down to the mean of the two levels, as it always did.
            for pair in line.samples.windows(2).filter(|pair| pair[1].0 < 60.0) {
                assert!(
                    (pair[1].1 - pair[0].1).abs() < 0.5,
                    "seed {seed}: a step from {} to {} at {} m",
                    pair[0].1,
                    pair[1].1,
                    pair[0].0
                );
            }
        }
        assert!(
            typical * 5 >= lines.len() * 4,
            "seed {seed}: {typical} of {} crests are 6 to 11 m",
            lines.len()
        );
        // The crest is higher in one place than another, and its distance stays in a band.
        let highest = crests.iter().map(|(_, crest)| *crest).fold(0.0, f64::max);
        let lowest = crests.iter().map(|(_, crest)| *crest).fold(99.0, f64::min);
        assert!(highest - lowest > 1.0, "seed {seed}: {lowest} to {highest}");
        let farthest = crests.iter().map(|(from, _)| *from).fold(0.0, f64::max);
        let nearest = crests.iter().map(|(from, _)| *from).fold(99.0, f64::min);
        assert!(
            farthest - nearest < 15.0,
            "seed {seed}: {nearest} to {farthest}"
        );
    }
}

#[test]
fn with_the_sea_on_any_side_the_profile_is_the_same() {
    // The beach and the foot of the face do not depend on the noise at all: the same
    // from every side. The crest's height does, so it is held to its band.
    let mut means: Vec<(Side, Vec<f64>, f64, f64)> = Vec::new();
    for side in SIDES {
        let lines: Vec<Inland> = SEEDS
            .flat_map(|seed| inland(coast(TileKind::Sea, 3, side, seed)))
            .collect();
        assert!(lines.len() >= 30, "{side:?}: {} lines", lines.len());
        let beach: Vec<f64> = [5.0, 10.0, 15.0, 20.0]
            .iter()
            .map(|metres| mean(lines.iter().map(|line| line.height(*metres))))
            .collect();
        let crest_at = mean(lines.iter().map(|line| line.crest(0.0, 80.0).0));
        let crest = mean(lines.iter().map(|line| line.crest(0.0, 80.0).1));
        for line in &lines {
            let (from_shore, _) = line.crest(0.0, 80.0);
            assert!(
                (25.0..=45.0).contains(&from_shore),
                "{side:?}: {from_shore}"
            );
        }
        means.push((side, beach, crest_at, crest));
    }
    let (_, north_beach, north_crest_at, north_crest) = means[0].clone();
    for (side, beach, crest_at, crest) in &means[1..] {
        for (index, height) in beach.iter().enumerate() {
            assert!(
                (height - north_beach[index]).abs() < 0.3,
                "{side:?}: {beach:?} against {north_beach:?}"
            );
        }
        assert!((crest_at - north_crest_at).abs() < 3.0, "{side:?}");
        assert!(
            (crest - north_crest).abs() < 1.2,
            "{side:?}: {crest} against {north_crest}"
        );
        assert!((7.0..=10.0).contains(crest), "{side:?}: {crest}");
    }
}

#[test]
fn sand_beside_a_lake_has_no_foredune() {
    for seed in SEEDS {
        let layout = coast(TileKind::Lake, 3, Side::North, seed);
        let lines = inland_lines(layout, TileKind::Lake, TileKind::Sand, 20.0, 40.0, 80.0);
        assert!(lines.len() >= 10);
        for line in &lines {
            // The sand's own level, 3 m, and its wander of 2.2 m at the most.
            let (_, highest) = line.crest(0.0, 80.0);
            assert!(highest < 5.3, "seed {seed}: {highest} m beside a lake");
        }
        // And the sea's beach is not there: a lake's shore climbs to the level in 12 m.
        let near = mean(lines.iter().map(|line| line.height(10.0)));
        assert!(near > 2.0, "seed {seed}: {near} m at 10 m from a lake");
    }
}

#[test]
fn one_row_of_sand_between_the_sea_and_heath_raises_no_heath_and_is_cut_off_by_its_border() {
    for seed in SEEDS {
        let by_sea = coast(TileKind::Sea, 1, Side::North, seed);
        let by_lake = coast(TileKind::Lake, 1, Side::North, seed);
        let mut heath = 0;
        let mut sand_by_sea = 0.0_f64;
        let mut sand_by_lake = 0.0_f64;
        for point in super::height::grid(by_sea) {
            let (Some(sea), Some(lake)) =
                (by_sea.surface.height(point), by_lake.surface.height(point))
            else {
                continue;
            };
            match by_sea.surface.ground(point) {
                Some(TileKind::Heath) => {
                    heath += 1;
                    assert_eq!(sea, lake, "seed {seed}: heath is raised at {point:?}");
                }
                Some(TileKind::Sand) => {
                    sand_by_sea = sand_by_sea.max(sea);
                    sand_by_lake = sand_by_lake.max(lake);
                }
                _ => {}
            }
        }
        assert!(heath > 1000, "seed {seed}: {heath} heath points");
        // The strip is as wide as the face is long, and the border takes the profile
        // down to the mean of the levels well before the crest: a low dune, not 9 m.
        assert!(sand_by_sea > sand_by_lake, "seed {seed}");
        assert!(sand_by_sea < 7.0, "seed {seed}: {sand_by_sea}");
    }
}

#[test]
fn on_twelve_start_maps_the_sea_has_a_ridge_every_map_has_a_path_and_no_pool_lies_on_a_slope() {
    let maps: Vec<_> = started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
        .collect();
    assert_eq!(maps.len(), 12);
    for started in maps {
        let (layout, seed) = (&started.layout, started.seed);
        assert!(!layout.paths.is_empty(), "seed {seed}: no path");
        let lines = inland_lines(layout, TileKind::Sea, TileKind::Sand, 15.0, 10.0, 60.0);
        // Samples that have sand: sand 25 m from the shore.
        let with_sand: Vec<&Inland> = lines
            .iter()
            .filter(|line| {
                layout.surface.ground(line.start + line.direction * 25.0) == Some(TileKind::Sand)
            })
            .collect();
        assert!(
            with_sand.len() >= 5,
            "seed {seed}: {} samples with sand",
            with_sand.len()
        );
        let ridged = with_sand
            .iter()
            .filter(|line| line.crest(0.0, 60.0).1 >= 5.0)
            .count();
        assert!(
            ridged * 5 >= with_sand.len() * 4,
            "seed {seed}: a ridge of 5 m on {ridged} of {} samples",
            with_sand.len()
        );
        for pool in &layout.pools {
            let middle = layout.surface.height_near(pool.centre);
            for point in &pool.outline {
                let drop = (layout.surface.height_near(*point) - middle).abs();
                assert!(
                    drop <= 0.3 + 1e-9,
                    "seed {seed}: a pool on a slope of {drop} m"
                );
            }
        }
    }
}

#[test]
fn the_path_of_a_start_map_never_goes_down_into_the_sea_over_the_foredune() {
    let mut walked = 0;
    for laid in started_layouts() {
        let Some(path) = laid.layout.paths.first() else {
            continue;
        };
        for point in &path.line {
            let Some(ground) = laid.layout.surface.ground(*point) else {
                continue;
            };
            if ground != TileKind::Sand {
                continue;
            }
            let height = laid.layout.surface.height(*point).unwrap();
            assert!(
                height > 0.0,
                "{}x{} seed {}: the path stands at {height} m on sand at {point:?}",
                laid.columns,
                laid.rows,
                laid.seed
            );
            walked += 1;
        }
    }
    assert!(walked > 100, "{walked}");
}

/// The rows of the strip that a tile is raised in: the sand row beside the water, whose tile has
/// water in some of its sixths and so a lower hill, and the row behind it, whose tile stands on the
/// crest of the foredune and has a hill of the full height.
const RAISED_ROWS: [usize; 2] = [3, 4];

/// The strip of three rows of `water`, three of sand and three of heath that `coast` makes, with
/// the sand tile in the middle (column 6 of 12) of `row` raised: a hill on the foredune.
fn raised_coast(water: TileKind, row: usize, seed: u64) -> &'static Layout {
    let key = match (water, row) {
        (TileKind::Sea, 3) => "sea 3, sand 3 (shore tile raised), heath 3 from the north",
        (TileKind::Sea, 4) => "sea 3, sand 3 (second tile raised), heath 3 from the north",
        (TileKind::Lake, 3) => "lake 3, sand 3 (shore tile raised), heath 3 from the north",
        (TileKind::Lake, 4) => "lake 3, sand 3 (second tile raised), heath 3 from the north",
        _ => panic!("a coast the tests do not use"),
    };
    laid_out_by(key, seed, || {
        Layout::new(&raised_coast_map(water, row), seed)
    })
}

fn raised_coast_map(water: TileKind, row: usize) -> TileMap {
    let (text, _) = strip_map(
        Side::North,
        [(water, 3), (TileKind::Sand, 3), (TileKind::Heath, 3)],
        12,
    );
    let mut raised = String::new();
    for (index, line) in text.lines().enumerate() {
        if index == row {
            let mut codes: Vec<String> = line.split_whitespace().map(str::to_string).collect();
            codes[6].push('+');
            // Odd rows are half a tile to the right.
            raised.push_str(if row % 2 == 1 { "  " } else { "" });
            raised.push_str(&codes.join(" "));
        } else {
            raised.push_str(line);
        }
        raised.push('\n');
    }
    TileMap::parse(&raised).expect("a map with one tile raised reads")
}

/// The middle of the raised tile of `raised_coast_map`.
fn raised_centre(row: usize) -> Point {
    let map = raised_coast_map(TileKind::Sea, row);
    let (hex, _) = map.lifted().next().expect("one tile is raised");
    hex.centre()
}

/// Builds the plain coasts and the raised ones (by the sea and by a lake, in both rows) for every seed
/// at the same time: every test below reads them, and each is made once.
fn prepare_coasts() {
    let jobs: Vec<(u64, usize)> = SEEDS
        .flat_map(|seed| RAISED_ROWS.map(|row| (seed, row)))
        .collect();
    in_parallel(&jobs, |(seed, row)| {
        coast(TileKind::Sea, 3, Side::North, *seed);
        coast(TileKind::Lake, 3, Side::North, *seed);
        raised_coast(TileKind::Sea, *row, *seed);
        raised_coast(TileKind::Lake, *row, *seed);
    });
}

/// The height of the highest point of the map that is sand, from samples 2 m apart: a hill is 30 m
/// across and no steeper than 1.2, so a sample is never more than a metre below the top.
fn highest_sand(layout: &Layout) -> f64 {
    let (low, high) = layout.bounds;
    let mut highest = f64::NEG_INFINITY;
    let mut y = low.y;
    while y < high.y {
        let mut x = low.x;
        while x < high.x {
            let point = Point::new(x, y);
            if layout.surface.ground(point) == Some(TileKind::Sand) {
                highest = highest.max(layout.surface.height(point).unwrap_or(f64::NEG_INFINITY));
            }
            x += 2.0;
        }
        y += 2.0;
    }
    highest
}

#[test]
fn a_raised_sand_tile_on_the_foredune_stands_at_most_one_and_a_half_metres_over_the_higher_of_the_dune_and_the_hill(
) {
    prepare_coasts();
    // Every highest point at once.
    let jobs: Vec<(u64, usize)> = SEEDS
        .flat_map(|seed| RAISED_ROWS.map(|row| (seed, row)))
        .collect();
    let highest = in_parallel(&jobs, |(seed, row)| {
        (
            highest_sand(coast(TileKind::Sea, 3, Side::North, *seed)),
            highest_sand(coast(TileKind::Lake, 3, Side::North, *seed)),
            highest_sand(raised_coast(TileKind::Lake, *row, *seed)),
            highest_sand(raised_coast(TileKind::Sea, *row, *seed)),
        )
    });
    for ((seed, row), (dune, plain_lake, hill, both)) in jobs.iter().zip(highest) {
        // The hill beside a lake, where there is no foredune, is a real hill: the highest sand there is.
        assert!(
            hill > plain_lake + 2.0,
            "seed {seed}, row {row}: {plain_lake} and {hill}"
        );
        // On the foredune the two combine: nowhere near the sum (a dune of 7 to 10 m and a hill of 11 m).
        assert!(
            both <= dune.max(hill) + 1.5,
            "seed {seed}, row {row}: foredune {dune}, hill {hill}, both {both}"
        );
        // A hill only lifts.
        assert!(
            both >= dune - 0.5,
            "seed {seed}, row {row}: {both} below the dune {dune}"
        );
    }
}

/// For every pair of neighbouring samples, half a metre apart, along the lines through `centre` (east to
/// west, north to south and both diagonals, five lines each, 10 m apart) that are sand at both: their
/// heights and the place of the second.
fn pairs_through(layout: &Layout, centre: Point) -> Vec<((f64, f64), Point)> {
    let mut pairs = Vec::new();
    let round = std::f64::consts::FRAC_1_SQRT_2;
    for direction in [
        Point::new(1.0, 0.0),
        Point::new(0.0, 1.0),
        Point::new(round, round),
        Point::new(round, -round),
    ] {
        let across = Point::new(-direction.y, direction.x);
        for offset in [-20.0, -10.0, 0.0, 10.0, 20.0] {
            let start = centre + across * offset - direction * 60.0;
            let mut before: Option<f64> = None;
            for step in 0..=240 {
                let point = start + direction * (f64::from(step) / 2.0);
                let height = (layout.surface.ground(point) == Some(TileKind::Sand))
                    .then(|| layout.surface.height(point))
                    .flatten();
                if let (Some(earlier), Some(later)) = (before, height) {
                    pairs.push(((earlier, later), point));
                }
                before = height;
            }
        }
    }
    pairs
}

#[test]
fn a_hill_on_the_foredune_never_steps_the_height_along_lines_through_the_raised_tile() {
    prepare_coasts();
    let mut checked = 0;
    for seed in SEEDS {
        for row in RAISED_ROWS {
            let layout = raised_coast(TileKind::Sea, row, seed);
            for ((earlier, later), point) in pairs_through(layout, raised_centre(row)) {
                // Half a metre apart: a metre of rise in that is a slope of 2. The hill's own side is the
                // steepest ground (it makes way for the sea over 12 m, so by the water it climbs about
                // 1.2 m a metre); a step would be metres.
                assert!(
                    (later - earlier).abs() < 0.75,
                    "seed {seed}, row {row}: a step from {earlier} to {later} at {point:?}"
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 8000, "{checked} pairs of samples");
}

#[test]
fn the_ridge_of_the_foredune_is_continuous_through_a_raised_tile_and_never_dips_below_the_dune_foot(
) {
    // The foot of the face: a beach of 12 m at 0.10, then 8 m of slope growing from 0.10 to 0.36.
    const DUNE_FOOT: f64 = 3.04;
    prepare_coasts();
    let mut felt = 0;
    for seed in SEEDS {
        let lines =
            |layout: &Layout| inland_lines(layout, TileKind::Sea, TileKind::Sand, 5.0, 40.0, 60.0);
        let plain = lines(coast(TileKind::Sea, 3, Side::North, seed));
        assert!(plain.len() >= 40, "seed {seed}: {} lines", plain.len());
        for row in RAISED_ROWS {
            let raised = lines(raised_coast(TileKind::Sea, row, seed));
            assert_eq!(plain.len(), raised.len(), "seed {seed}, row {row}");
            for (without, with) in plain.iter().zip(&raised) {
                let (_, plain_crest) = without.crest(0.0, 60.0);
                let (_, crest) = with.crest(0.0, 60.0);
                // A hill only lifts, and a ridge is a ridge whether or not a hill is on it.
                assert!(
                    crest >= plain_crest - 1e-9,
                    "seed {seed}, row {row}: {crest} below {plain_crest}"
                );
                assert!(
                    crest > DUNE_FOOT + 1.0,
                    "seed {seed}, row {row}: a crest of {crest} m"
                );
                felt += usize::from(crest > plain_crest + 0.05);
            }
        }
    }
    assert!(felt > 8, "{felt} lines feel the hill at all");
}

#[test]
fn on_twelve_start_maps_no_hill_is_stacked_on_a_foredune_and_the_contours_stay_a_metre_apart() {
    let Role::Ground(sand) = rules(TileKind::Sand).role else {
        panic!("sand is land");
    };
    // The highest a plain raised sand tile gets: the level, the largest hill (1.25 times the kind's
    // rise) and the sand's own wander. Seed 4 has one, 86 m from the sea, of 15.1 m.
    let plain_hill = sand.level + 1.25 * sand.rise + sand.roughness;
    let maps: Vec<_> = started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
        .collect();
    assert_eq!(maps.len(), 12);
    // Each map's height sampled 4 m apart (a hill's top is within 0.3 m of a sample), all of them at once:
    // the contours the layout also holds take 13 s each in a debug build and are not needed here.
    in_parallel(&maps, |started| {
        let layout = &started.layout;
        let sea: Vec<_> = layout
            .chains
            .iter()
            .filter(|chain| chain.grounds.0 == TileKind::Sea || chain.grounds.1 == TileKind::Sea)
            .collect();
        let (low, high) = layout.bounds;
        let mut highest = f64::NEG_INFINITY;
        let mut y = low.y;
        while y < high.y {
            let mut x = low.x;
            while x < high.x {
                let point = Point::new(x, y);
                x += 4.0;
                let Some(height) = layout.surface.height(point) else {
                    continue;
                };
                highest = highest.max(height);
                // Before the two combined (a foredune of 7 to 10 m and a hill of 8 m) the highest land by
                // the sea was 16 to 19 m; now no point within the foredune's reach of the sea (75 m) is
                // above 15 m. Only the points above 15 m are looked at: the others cannot break it.
                if height > 15.0 {
                    let distance = sea
                        .iter()
                        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
                        .fold(f64::INFINITY, f64::min);
                    assert!(
                        distance >= 75.0,
                        "seed {}: {height} m at {distance} m from the sea",
                        started.seed
                    );
                }
            }
            y += 4.0;
        }
        assert!(
            highest <= plain_hill,
            "seed {}: {highest} m, a plain hill reaches {plain_hill}",
            started.seed
        );
        // So the interval stays 1 m (`interval_for`: 0.5 m up to 8 m, 1 m up to 20 m, which its own
        // test in `contours.rs` pins): these coasts are high and a foredune does not take them to 2 m.
        assert!(
            (8.0..=20.0).contains(&highest),
            "seed {}: {highest} m",
            started.seed
        );
    });
}
