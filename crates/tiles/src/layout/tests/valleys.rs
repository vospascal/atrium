//! Dry valleys: a plain tile of downs between raised ones (`layout/valleys.rs`). Each test is of every kind with a
//! cliff, the kinds that stand as downs.

use super::cliffs::{cliff_kinds, shores};
use super::height::height_at;
use super::*;
use crate::kinds::rules;
use crate::layout::lifts;

/// Seven raised stretches of `kind` along the sea, three tiles wide, with a column of plain `kind` between each two,
/// five rows deep; behind them two rows of `back` and then two of pasture. The `chalk-hanging-valleys-tiles`
/// scenario of the map app's bench was this in chalk with raised chalk behind, until the owner rejected its even
/// pitch; it is now `brow::varied_coast`.
fn sisters(kind: TileKind, back: &str) -> String {
    let code = rules(kind).code;
    let mut text = String::new();
    for row in 0..12 {
        if row % 2 == 1 {
            text.push(' ');
        }
        let cells: Vec<String> = (0..29)
            .map(|column| match row {
                0..=2 => "se".to_string(),
                3..=7 if column % 4 == 0 => code.to_string(),
                3..=7 => format!("{code}+"),
                8 | 9 => back.replace("XX", code),
                _ => "pa".to_string(),
            })
            .collect();
        text += &cells.join(" ");
        text.push('\n');
    }
    text
}

/// The valleys of `map` and how high the floor of each of their tiles stands over its kind's level.
fn floors(map: &TileMap) -> Vec<(Vec<(Point, f64)>, crate::layout::valleys::Valley)> {
    lifts::downs(map, 1)
        .1
        .into_iter()
        .map(|valley| {
            let floors = valley
                .floor
                .iter()
                .flat_map(|stretch| {
                    [
                        (stretch.from, stretch.floors[0]),
                        (stretch.to, stretch.floors[1]),
                    ]
                })
                .collect();
            (floors, valley)
        })
        .collect()
}

#[test]
fn a_valley_that_heads_in_the_down_falls_to_the_sea_at_1_in_25_and_hangs_at_its_kind_s_level() {
    for (kind, land, _) in cliff_kinds() {
        let map = TileMap::parse(&sisters(kind, "XX+")).unwrap();
        let valleys = floors(&map);
        // the six columns of plain tiles between raised ones, and at the west end the plain column's last tile, in the
        // corner of the raised tile beside it and the raised rows behind
        assert_eq!(valleys.len(), 7, "{kind:?}");
        for column in (4..28).step_by(4) {
            for row in 3..=7 {
                // a row of tiles is a ring: the floor 1.18 m higher for each ring from the mouth, far under its sides
                let ring = f64::from(row - 2);
                let wanted = (ring - 1.0) * crate::hex::SPACING / 25.0;
                let centre = crate::api::hex_at(row, column).centre();
                let floor = valleys
                    .iter()
                    .flat_map(|(floors, _)| floors)
                    .find(|(at, _)| at.distance(centre) < 1e-9)
                    .map(|(_, floor)| *floor);
                assert!(
                    floor.is_some_and(|floor| (floor - wanted).abs() < 1e-9),
                    "{kind:?}: {floor:?} at row {row} column {column}, not {wanted}"
                );
            }
        }
        // the valley is cut on to the sea at its floor, so the cliff cuts it off there: the height a little in from
        // the shore at a mouth is the kind's level, with its wander
        let layout = Layout::new(&map, 1);
        let shore: Vec<Point> = shores(&layout, kind)
            .iter()
            .flat_map(|chain| chain.line.iter().copied())
            .collect();
        let mut mouths = 0;
        for column in (4..28).step_by(4) {
            let mouth = crate::api::hex_at(3, column).centre();
            let at_shore = shore
                .iter()
                .copied()
                .filter(|point| (point.x - mouth.x).abs() < 4.0)
                .max_by(|one, other| one.y.total_cmp(&other.y))
                .unwrap();
            // the lowest of the valley's top on the cliff, 20 m in from the shore, across the mouth
            let hanging = (-60..=60)
                .map(|step| {
                    height_at(
                        &layout,
                        at_shore + Point::new(f64::from(step) * 0.25, -20.0),
                    )
                })
                .fold(f64::INFINITY, f64::min);
            eprintln!("{kind:?}: the valley at column {column} hangs at {hanging:.1} m");
            assert!(
                (hanging - land.level).abs() <= land.roughness + 2.0,
                "{kind:?}: {hanging} at column {column}"
            );
            mouths += 1;
        }
        assert_eq!(mouths, 6);
    }
}

#[test]
fn a_valley_open_inland_onto_plain_ground_runs_through_at_its_level() {
    for (kind, ..) in cliff_kinds() {
        let valleys = floors(&TileMap::parse(&sisters(kind, "XX")).unwrap());
        assert!(!valleys.is_empty(), "{kind:?}");
        assert!(valleys
            .iter()
            .flat_map(|(floors, _)| floors)
            .all(|(_, floor)| *floor == 0.0));
    }
}

#[test]
fn valleys_painted_alike_are_alike_and_not_the_same() {
    let (low, high) = (19.0_f64.to_radians().tan(), 23.0_f64.to_radians().tan());
    for (kind, ..) in cliff_kinds() {
        let valleys = floors(&TileMap::parse(&sisters(kind, "XX+")).unwrap());
        let figures: Vec<[f64; 3]> = valleys
            .iter()
            .map(|(_, valley)| [valley.sides[0], valley.sides[1], valley.half_floor])
            .collect();
        eprintln!("{kind:?}: sides and half floors {figures:.2?}");
        for [left, right, half_floor] in &figures {
            assert!([left, right]
                .iter()
                .all(|side| (low..=high).contains(*side)));
            assert!((0.2..=0.5).contains(&(half_floor / (crate::hex::SPACING / 2.0))));
        }
        for (index, one) in figures.iter().enumerate() {
            assert!(
                figures[index + 1..].iter().all(|other| other != one),
                "{kind:?}"
            );
        }
    }
}

#[test]
fn across_a_valley_the_ground_is_rounded_and_its_sides_are_as_steep_as_a_dry_valley_s() {
    for (kind, land, _) in cliff_kinds() {
        let layout = Layout::new(&TileMap::parse(&sisters(kind, "XX+")).unwrap(), 1);
        // across the third valley, along its middle row, from its floor 40 m to each side: the slope of the ground
        // whichever way it falls, as the valley's middle line zigzags from tile to tile
        let middle = crate::api::hex_at(5, 12).centre();
        let gradient = |at: Point| {
            let east = height_at(&layout, at + Point::new(0.05, 0.0))
                - height_at(&layout, at - Point::new(0.05, 0.0));
            let north = height_at(&layout, at + Point::new(0.0, 0.05))
                - height_at(&layout, at - Point::new(0.0, 0.05));
            east.hypot(north) / 0.1
        };
        let walk: Vec<(f64, f64)> = (-160..=160)
            .map(|step| {
                let at = middle + Point::new(f64::from(step) * 0.25, 0.0);
                (height_at(&layout, at), gradient(at))
            })
            .collect();
        let floor = walk
            .iter()
            .map(|(height, _)| *height)
            .fold(f64::INFINITY, f64::min);
        let steepest = walk.iter().map(|(_, slope)| *slope).fold(0.0_f64, f64::max);
        let degrees = steepest.atan().to_degrees();
        eprintln!(
            "{kind:?}: {:.1} m deep 40 m out, the sides at most {degrees:.1} degrees",
            walk[0].0.min(walk[320].0) - floor
        );
        // the steep side of a chalk dry valley is at most 19 to 23 degrees (French), and the wander tilts it a little
        let wander = land.roughness / 20.0;
        let (low, high) = (19.0_f64.to_radians().tan(), 23.0_f64.to_radians().tan());
        assert!(
            (low - wander..=high + wander).contains(&steepest),
            "{kind:?}: {degrees}"
        );
        // rounded: the floor's slope goes through nothing at the middle, not a V
        let lowest = walk
            .iter()
            .position(|(height, _)| *height == floor)
            .expect("the floor is on the walk");
        assert!(
            walk[lowest].1 < 0.15,
            "{kind:?}: {} at the floor",
            walk[lowest].1
        );
    }
}
