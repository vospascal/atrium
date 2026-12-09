//! The foredune: what sand does where it meets the sea, and what it does not do
//! beside a lake or where the strip of sand is narrow.

use super::shores::*;
use super::*;
use crate::fixtures::{laid_out_by, started_layouts};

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
        assert!(layout.path.is_some(), "seed {seed}: no path");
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
        let Some(path) = &laid.layout.path else {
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
