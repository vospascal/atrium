//! The bed of the sea is a sandy coast's profile: its depth by the distance from the shore.
//!
//! One slope of 1 in 50 down to 1.5 m, 75 m out, and then one of 1 in 100 down to 2.5 m, 175 m out
//! (`kinds/sea.rs`). The tests read it on the start maps, where the sea is 165 to 187 m across from
//! its shore at the farthest, away from the mouth of the river and from a creek's mouth, where the
//! bed is joined to something else on purpose.

use crate::fixtures::started_layouts;
use crate::kinds::{rules, Bed, Role, TileKind};
use crate::layout::Layout;
use crate::point::Point;

fn is_open(ground: TileKind) -> bool {
    matches!(rules(ground).role, Role::OpenWater(_))
}

fn sea_bed() -> Bed {
    match rules(TileKind::Sea).role {
        Role::OpenWater(bed) => bed,
        _ => unreachable!("the sea is open water"),
    }
}

fn land_distance(layout: &Layout, point: Point) -> f64 {
    layout
        .chains
        .iter()
        .filter(|chain| is_open(chain.grounds.0) != is_open(chain.grounds.1))
        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
        .fold(f64::INFINITY, f64::min)
}

/// The sea of every start map of 30 by 26 tiles, seeds 1 to 6, on a grid `spacing` metres apart, away
/// from the border of a mouth (60 m) and 30 m from the end of a line of water that runs into the sea: each point with its distance to
/// the shore of land and its depth.
fn sea_samples(spacing: f64) -> Vec<(u64, Point, f64, f64)> {
    let mut found = Vec::new();
    for started in started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26) && started.seed <= 6)
    {
        let layout = &started.layout;
        let mouths: Vec<_> = layout
            .chains
            .iter()
            .filter(|chain| is_open(chain.grounds.0) && is_open(chain.grounds.1))
            .collect();
        let (low, high) = layout.bounds;
        let mut north = low.y;
        while north < high.y {
            let mut east = low.x;
            while east < high.x {
                let point = Point::new(east, north);
                if layout.surface.ground(point) == Some(TileKind::Sea)
                    && layout.surface.arrivals().iter().all(|arrival| {
                        arrival
                            .tail_for_test()
                            .last()
                            .is_none_or(|end| end.distance(point) > 30.0)
                    })
                    && mouths
                        .iter()
                        .all(|chain| point.distance_to_line(&chain.line, false) > 60.0)
                    // nor where the water shaped the bed through a mouth (`height/scour.rs`,
                    // `height/drainage.rs`, their tests)
                    && !layout.surface.in_a_channel(point)
                    // nor where a sandy beach has its bar, its trough and its muis
                    // (`height/beach.rs` and its tests)
                    && !layout.surface.on_a_beach_bar(point)
                {
                    let depth = -layout.surface.height(point).unwrap_or(0.0);
                    found.push((started.seed, point, land_distance(layout, point), depth));
                }
                east += spacing;
            }
            north += spacing;
        }
    }
    found
}

#[test]
fn the_seas_depth_at_10_50_100_and_150_m_from_the_shore_is_the_profile_and_it_is_2_5_m_from_175_m_on(
) {
    let samples = sea_samples(2.0);
    // Within half a metre of each distance, the depth is the profile there: 0.2, 1.0, 1.75, 2.25 m,
    // give or take the half metre's slope (1 cm at 1 in 50, 0.5 cm at 1 in 100).
    for (distance, wanted, slack) in [
        (10.0, 0.2, 0.0101),
        (50.0, 1.0, 0.0101),
        (100.0, 1.75, 0.0051),
        (150.0, 2.25, 0.0051),
    ] {
        let near: Vec<_> = samples
            .iter()
            .filter(|(_, _, shore, _)| (shore - distance).abs() < 0.5)
            .collect();
        // (at 50 m only the sea off a shore that is not sand is left, 77 samples: off a beach that is
        // where its bar is)
        assert!(near.len() > 60, "{distance} m: {} samples", near.len());
        for (seed, point, _, depth) in near {
            assert!(
                (depth - wanted).abs() < slack,
                "seed {seed}: {depth} m at {distance} m from the shore at {point:?}"
            );
        }
    }
    let floor: Vec<_> = samples
        .iter()
        .filter(|(_, _, shore, _)| *shore >= 175.0)
        .collect();
    assert!(!floor.is_empty());
    for (seed, point, _, depth) in floor {
        assert!(
            (depth - 2.5).abs() < 1e-9,
            "seed {seed}: {depth} at {point:?}"
        );
    }
    // Everywhere the depth is the bed's, to the last bit: nothing else is laid on the open sea.
    for (seed, point, shore, depth) in &samples {
        assert!(
            (depth - sea_bed().depth_at(*shore)).abs() < 1e-9,
            "seed {seed}: {depth} at {shore} m from the shore at {point:?}"
        );
    }
}

#[test]
fn the_seas_slope_is_1_in_50_near_the_shore_and_1_in_100_in_the_surf_zone() {
    let bed = sea_bed();
    assert_eq!((bed.slope, bed.outer_slope), (0.02, 0.01));
    assert_eq!((bed.knee, bed.deepest), (1.5, 2.5));
    assert!((bed.depth_at(30.0) - bed.depth_at(20.0) - 0.2).abs() < 1e-12);
    assert!((bed.depth_at(110.0) - bed.depth_at(100.0) - 0.1).abs() < 1e-12);
    assert_eq!(bed.depth_at(0.0), 0.0);
    assert!((bed.reach() - 175.0).abs() < 1e-12);
}

#[test]
fn the_depth_of_the_sea_has_no_step_anywhere_two_metres_on_it_is_at_most_the_steepest_slope_deeper()
{
    // On a grid of 2 m, a point and the one east of it and the one north of it: the distance to the
    // shore changes by at most the step, so the depth by at most 0.02 of it, 0.04 over 2 m.
    let samples = sea_samples(2.0);
    let depths: std::collections::HashMap<(u64, i64, i64), f64> = samples
        .iter()
        .map(|(seed, point, _, depth)| {
            (
                (
                    *seed,
                    (point.x / 2.0).round() as i64,
                    (point.y / 2.0).round() as i64,
                ),
                *depth,
            )
        })
        .collect();
    let mut compared = 0;
    for ((seed, east, north), depth) in &depths {
        for next in [(*seed, east + 1, *north), (*seed, *east, north + 1)] {
            let Some(other) = depths.get(&next) else {
                continue;
            };
            assert!(
                (depth - other).abs() < 0.0401,
                "seed {seed}: {depth} then {other} at {east} {north}"
            );
            compared += 1;
        }
    }
    assert!(compared > 100_000, "{compared}");
}

/// A straight beach of sand 70 rows (about 2 km) long facing west, the sea to the west of it.
fn long_beach() -> crate::TileMap {
    let row: Vec<&str> = (0..14)
        .map(|column| if column < 7 { "se" } else { "sa" })
        .collect();
    crate::TileMap::parse(&vec![row.join(" "); 70].join("\n")).expect("a map that reads")
}

#[test]
fn the_days_since_a_storm_change_how_many_muis_a_beach_has_open_and_a_map_that_says_nothing_is_unchanged(
) {
    let map = long_beach();
    // the open muis, with no say and with the storm two days, nine days and ninety days back, over six seeds
    let (mut none, mut storm, mut usual, mut welded, mut groynes) = (0, 0, 0, 0, 0);
    for seed in 1..=6 {
        let after = |days: Option<u32>| Layout::new(&map.with_days_since_storm(days), seed);
        let silent = Layout::new(&map, seed);
        none += silent.surface.beach_muis().len();
        let just_after = after(Some(0));
        storm += just_after.surface.beach_muis().len();
        // every groyne has its open mui just after a storm
        assert!(just_after.surface.beach_muis().len() >= silent.surface.beach_groynes().len());
        groynes += silent.surface.beach_groynes().len();
        let nine = after(Some(9));
        usual += nine.surface.beach_muis().len();
        welded += after(Some(90)).surface.beach_muis().len();
        // nine days back is the beach the generator always made: the same muis and the same pieces
        assert_eq!(nine.surface.beach_muis(), silent.surface.beach_muis());
        assert!(nine
            .pieces()
            .fingerprints()
            .eq(silent.pieces().fingerprints()));
    }
    eprintln!("open muis on six long beaches, {groynes} groynes: {none} with no say, {storm} just after a storm, {usual} nine days after, {welded} ninety days after");
    assert_eq!(none, usual);
    assert!(usual >= groynes, "{usual} {groynes}");
    // the groynes' muis are open just after a storm, and weeks of calm fill more than half of them
    assert!(storm >= groynes, "{storm} {groynes}");
    assert!(welded * 2 < usual, "{welded} {usual}");
}
