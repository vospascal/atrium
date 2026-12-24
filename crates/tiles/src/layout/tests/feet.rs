//! The foot of a cliff follows the shore's plan, and the sea's bed off a cliff with a platform is that platform
//! (`layout/height/foot.rs`, `platform.rs`). Each test is of every kind with a cliff.

use super::cliffs::{cliff_kinds, of, shores, BAY, BLUFF, HEADLAND, PLATEAU, RIDGE};
use super::height::height_at;
use super::*;
use crate::kinds::{rules, Role, TIDE_RANGE_METRES};

/// The width of the foot at the end of a segment of a foot nearest `point`.
fn width_near(feet: &[(Point, Point, [f64; 2])], point: Point) -> f64 {
    feet.iter()
        .flat_map(|(start, end, widths)| [(*start, widths[0]), (*end, widths[1])])
        .min_by(|one, other| one.0.distance(point).total_cmp(&other.0.distance(point)))
        .map(|(_, width)| width)
        .expect("a map with a foot")
}

#[test]
fn a_cliff_s_foot_is_a_bay_s_at_the_head_of_a_bay_the_kind_s_along_a_straight_shore_and_none_at_a_point(
) {
    for (kind, _, cliff) in cliff_kinds() {
        for seed in 1..=3 {
            let bay = Layout::new(&TileMap::parse(&of(BAY, kind)).unwrap(), seed);
            let feet = bay.surface.cliff_feet();
            if cliff.foot == 0.0 && cliff.bay_foot == 0.0 {
                // a kind with no foot has none anywhere, and nothing is measured for it
                assert!(feet.is_empty(), "{kind:?}");
                continue;
            }
            let shore: Vec<Point> = shores(&bay, kind)
                .iter()
                .flat_map(|chain| chain.line.iter().copied())
                .collect();
            // the head of the bay is its shore farthest from the open sea, which is to the south; the points' tips
            // are the shore farthest out into it
            let head = shore
                .iter()
                .copied()
                .filter(|point| {
                    bay.surface
                        .ground(*point + Point::new(0.0, -20.0))
                        .is_some_and(|ground| ground == TileKind::Sea)
                })
                .max_by(|one, other| one.y.total_cmp(&other.y))
                .unwrap();
            let head_width = width_near(&feet, head);
            // the head of a bay of hexes zigzags, and where a land hex's corner juts into it the foot narrows
            assert!(
                head_width >= 0.75 * cliff.bay_foot,
                "{kind:?} seed {seed}: {head_width} at the head of the bay {head:?}"
            );
            let middle_x = (bay.bounds.0.x + bay.bounds.1.x) / 2.0;
            for west in [true, false] {
                let tip = shore
                    .iter()
                    .copied()
                    .filter(|point| (point.x < middle_x) == west)
                    .min_by(|one, other| one.y.total_cmp(&other.y))
                    .unwrap();
                let tip_width = width_near(&feet, tip);
                assert!(
                    tip_width <= 0.05 * cliff.foot,
                    "{kind:?} seed {seed}: {tip_width} at the tip of a point {tip:?}"
                );
            }
            // a straight shore seven rows long: the kind's own foot away from the rim
            let plateau = Layout::new(&TileMap::parse(&of(PLATEAU, kind)).unwrap(), seed);
            let (low, high) = plateau.bounds;
            let straight: Vec<f64> = plateau
                .surface
                .cliff_feet()
                .iter()
                .filter(|(start, ..)| start.y > low.y + 60.0 && start.y < high.y - 60.0)
                .flat_map(|(.., widths)| *widths)
                .collect();
            assert!(straight.len() > 20, "{kind:?}: {}", straight.len());
            assert!(
                straight.iter().all(|width| *width == cliff.foot),
                "{kind:?} seed {seed}: {straight:?}"
            );
        }
    }
}

#[test]
fn a_cliff_s_foot_is_never_wider_than_a_bay_s_and_goes_on_from_one_segment_of_the_shore_to_the_next(
) {
    let widest = cliff_kinds()
        .iter()
        .map(|(.., cliff)| cliff.bay_foot.max(cliff.foot))
        .fold(0.0, f64::max);
    let check = |feet: &[(Point, Point, [f64; 2])], wide: f64, what: &str| {
        for (index, (_, end, widths)) in feet.iter().enumerate() {
            for width in widths {
                assert!((0.0..=wide).contains(width), "{what}: {width}");
            }
            if let Some((next_start, _, next)) = feet.get(index + 1) {
                if next_start.distance(*end) < 1e-9 {
                    assert_eq!(widths[1], next[0], "{what} at {end:?}");
                }
            }
        }
    };
    for (kind, _, cliff) in cliff_kinds() {
        let mut segments = 0;
        for seed in 1..=3 {
            for template in [BLUFF, HEADLAND, BAY, RIDGE] {
                let layout = Layout::new(&TileMap::parse(&of(template, kind)).unwrap(), seed);
                let feet = layout.surface.cliff_feet();
                check(
                    &feet,
                    cliff.bay_foot.max(cliff.foot),
                    &format!("{kind:?} seed {seed}"),
                );
                segments += feet.len();
            }
        }
        // a kind with no foot is measured nowhere: its maps are as they were
        assert_eq!(
            segments > 0,
            cliff.foot > 0.0 || cliff.bay_foot > 0.0,
            "{kind:?}: {segments}"
        );
    }
    // every kind beside every other, the cliffs' shores among them
    for seed in [2, 10, 17] {
        let layout = Layout::new(&every_kind(seed), seed);
        check(
            &layout.surface.cliff_feet(),
            widest,
            &format!("every kind, seed {seed}"),
        );
    }
}

/// A straight shore of `kind` along the south of a sea eight rows wide, the land seven rows deep.
fn straight_shore(kind: TileKind) -> String {
    let mut text = String::new();
    for row in 0..15 {
        if row % 2 == 1 {
            text.push(' ');
        }
        let code = if row < 8 { "se" } else { rules(kind).code };
        text += &[code; 9].join(" ");
        text.push('\n');
    }
    text
}

#[test]
fn off_a_cliff_with_a_platform_the_sea_s_bed_falls_at_its_slope_and_dries_at_low_water_that_far_out(
) {
    for (kind, _, cliff) in cliff_kinds() {
        let layout = Layout::bare_of_reefs(&TileMap::parse(&straight_shore(kind)).unwrap(), 1);
        let Role::OpenWater(sea) = rules(TileKind::Sea).role else {
            panic!("the sea is open water");
        };
        let shore: Vec<Point> = shores(&layout, kind)
            .iter()
            .flat_map(|chain| chain.line.iter().copied())
            .collect();
        let middle_x = (layout.bounds.0.x + layout.bounds.1.x) / 2.0;
        let mut tested = 0;
        for start in shore
            .iter()
            .filter(|point| (point.x - middle_x).abs() < 60.0)
        {
            for step in 1..=28 {
                let from = f64::from(step) * 5.0;
                let point = *start + Point::new(0.0, from);
                // only where this shore is the nearest and the map's rim is far
                let nearest = shore
                    .iter()
                    .map(|other| other.distance(point))
                    .fold(f64::INFINITY, f64::min);
                if (nearest - from).abs() > 0.5 || point.y > layout.bounds.1.y - 10.0 {
                    continue;
                }
                let wanted = match cliff.platform {
                    Some(slope) => (slope * nearest).min(sea.deepest),
                    None => sea.depth_at(nearest),
                };
                let depth = -height_at(&layout, point);
                assert!(
                    (depth - wanted).abs() < 0.02,
                    "{kind:?}: {depth} m deep {nearest} m out, not {wanted}"
                );
                tested += 1;
            }
        }
        assert!(tested > 100, "{kind:?}: {tested}");
        if let Some(slope) = cliff.platform {
            // the shelf the low tide uncovers: Dover's platform's slope under the map's tide
            let dries = TIDE_RANGE_METRES / slope;
            assert!((80.0..90.0).contains(&dries), "{kind:?}: {dries}");
        }
    }
}

/// A shore of `kind` meeting a shore of sand halfway along, the sea eight rows wide to the north.
fn beside_sand(kind: TileKind) -> String {
    let mut text = String::new();
    for row in 0..14 {
        if row % 2 == 1 {
            text.push(' ');
        }
        let cells: Vec<&str> = (0..12)
            .map(|column| match (row < 8, column < 6) {
                (true, _) => "se",
                (false, true) => rules(kind).code,
                (false, false) => "sa",
            })
            .collect();
        text += &cells.join(" ");
        text.push('\n');
    }
    text
}

#[test]
fn the_sea_s_bed_has_no_step_where_a_shore_with_a_platform_meets_a_shore_without() {
    for (kind, ..) in cliff_kinds() {
        for seed in 1..=2 {
            let layout = Layout::bare_of_reefs(&TileMap::parse(&beside_sand(kind)).unwrap(), seed);
            // the same map with heath for the cliff's kind: what the bed does there without any platform
            let without = Layout::bare_of_reefs(
                &TileMap::parse(&beside_sand(TileKind::Heath)).unwrap(),
                seed,
            );
            let steepest = |layout: &Layout| {
                let (low, high) = layout.bounds;
                let middle_x = (low.x + high.x) / 2.0;
                let (mut steepest, mut walked) = (0.0_f64, 0);
                let mut y = high.y - 200.0;
                while y < high.y - 5.0 {
                    let mut x = middle_x - 120.0;
                    while x < middle_x + 120.0 {
                        let point = Point::new(x, y);
                        x += 1.0;
                        if layout.surface.ground(point) != Some(TileKind::Sea) {
                            continue;
                        }
                        for next in [point + Point::new(0.25, 0.0), point + Point::new(0.0, 0.25)] {
                            if layout.surface.ground(next) != Some(TileKind::Sea) {
                                continue;
                            }
                            let slope =
                                (height_at(layout, next) - height_at(layout, point)).abs() / 0.25;
                            steepest = steepest.max(slope);
                            walked += 1;
                        }
                    }
                    y += 1.0;
                }
                assert!(walked > 10_000, "{walked}");
                steepest
            };
            let (with_platform, sand_alone) = (steepest(&layout), steepest(&without));
            eprintln!("{kind:?} seed {seed}: steepest bed {with_platform:.3}, without a platform {sand_alone:.3}");
            // the platform's bed and the sand's meet with no step: no steeper than the sand's own bed makes it
            assert!(
                with_platform <= sand_alone + 0.02,
                "{kind:?} seed {seed}: {with_platform} against {sand_alone}"
            );
        }
    }
}
