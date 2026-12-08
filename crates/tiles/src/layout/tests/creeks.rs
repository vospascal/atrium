//! Tidal creeks: what a marsh grows, from where, and where it stops.

use super::*;
use crate::layout::Origin;

fn creeks_of(layout: &Layout) -> Vec<&Line> {
    layout
        .lines
        .iter()
        .filter(|line| line.origin == Origin::Creek)
        .collect()
}

/// A marsh of seven hexes (a hex and its six neighbours) inside a ring of
/// pasture, with `sea` hexes (as written, relative to the middle of the marsh)
/// beside it.
fn marsh_island(sea: &[Hex]) -> TileMap {
    let middle = Hex::new(0, 0);
    let mut special: Vec<(Hex, TileKind)> = std::iter::once(middle)
        .chain(middle.neighbours())
        .map(|hex| (hex, TileKind::Marsh))
        .collect();
    special.extend(sea.iter().map(|hex| (*hex, TileKind::Sea)));
    surrounded(&special).0
}

fn is_door_of(point: Point, hex: Hex) -> Option<usize> {
    (0..6).find(|direction| door(hex, *direction).distance(point) < 1e-9)
}

#[test]
fn a_marsh_touching_the_sea_grows_creeks_through_every_hex_out_to_the_sea() {
    // A sea hex beside each of the three eastern marsh hexes.
    let middle = Hex::new(0, 0);
    let sea: Vec<Hex> = [0, 1, 5]
        .into_iter()
        .map(|direction| middle.neighbour(direction).neighbour(0))
        .collect();
    let map = marsh_island(&sea);
    let marsh = hexes_of(&map, TileKind::Marsh);
    assert_eq!(marsh.len(), 7);
    for seed in 1..=8 {
        let layout = Layout::new(&map, seed);
        let creeks = creeks_of(&layout);
        assert!(!creeks.is_empty(), "seed {seed}");
        // Every marsh hex's centre is a control point of some creek.
        for hex in &marsh {
            assert!(
                creeks.iter().any(|creek| creek
                    .control
                    .iter()
                    .any(|point| point.distance(hex.centre()) < 1e-9)),
                "seed {seed}: no creek through {hex:?}"
            );
        }
        // At least one creek ends at a door shared with a sea hex.
        let sea_hexes = hexes_of(&map, TileKind::Sea);
        let ends_at_sea = |creek: &Line| {
            let end = *creek.control.last().unwrap();
            marsh.iter().any(|hex| {
                is_door_of(end, *hex)
                    .is_some_and(|direction| sea_hexes.contains(&hex.neighbour(direction)))
            })
        };
        assert!(creeks.iter().any(|creek| ends_at_sea(creek)), "seed {seed}");
        // Creeks never leave the marsh except through a root door: every
        // control point is a marsh centre, or a door between two marsh hexes,
        // or a door between a marsh hex and the sea.
        for creek in &creeks {
            assert!(creek.family.is_water());
            assert!(!creek.straight && !creek.closed);
            for point in &creek.control {
                let on_marsh_centre = marsh.iter().any(|hex| hex.centre().distance(*point) < 1e-9);
                let on_allowed_door = marsh.iter().any(|hex| {
                    is_door_of(*point, *hex).is_some_and(|direction| {
                        let beyond = hex.neighbour(direction);
                        marsh.contains(&beyond) || sea_hexes.contains(&beyond)
                    })
                });
                assert!(on_marsh_centre || on_allowed_door, "seed {seed}: {point:?}");
            }
        }
    }
}

#[test]
fn the_first_creek_out_of_a_root_is_wide_and_the_ones_that_branch_into_it_are_narrow() {
    // One sea hex beside one marsh hex: a single root, so one creek runs out
    // and the other leaves of the tree branch into it.
    let middle = Hex::new(0, 0);
    let map = marsh_island(&[middle.neighbour(0).neighbour(0)]);
    let layout = Layout::new(&map, 1);
    let creeks = creeks_of(&layout);
    assert!(creeks.len() >= 2, "{} creeks", creeks.len());
    assert_eq!(creeks.iter().filter(|creek| creek.width == 3.0).count(), 1);
    assert!(creeks
        .iter()
        .filter(|creek| creek.width != 3.0)
        .all(|creek| creek.width == 1.8));
    // The wide one is the first and it ends at the sea; a narrow one ends at a
    // marsh centre, where it joins a line already there.
    let wide = creeks.iter().find(|creek| creek.width == 3.0).unwrap();
    let sea = hexes_of(&map, TileKind::Sea);
    let marsh = hexes_of(&map, TileKind::Marsh);
    let end = *wide.control.last().unwrap();
    assert!(marsh.iter().any(|hex| is_door_of(end, *hex)
        .is_some_and(|direction| sea.contains(&hex.neighbour(direction)))));
    for narrow in creeks.iter().filter(|creek| creek.width == 1.8) {
        let end = *narrow.control.last().unwrap();
        assert!(marsh.iter().any(|hex| hex.centre().distance(end) < 1e-9));
        assert!(creeks
            .iter()
            .any(|other| !std::ptr::eq(*other, *narrow) && other.control.contains(&end)));
    }
}

#[test]
fn a_marsh_enclosed_by_pasture_and_off_the_rim_has_no_creeks() {
    let map = marsh_island(&[]);
    for seed in 1..=5 {
        let layout = Layout::new(&map, seed);
        assert!(creeks_of(&layout).is_empty(), "seed {seed}");
    }
}

#[test]
fn a_marsh_on_the_rim_with_no_open_water_runs_its_creeks_off_the_map() {
    let map = TileMap::parse("ma ma ma\n ma ma ma\n").unwrap();
    let layout = Layout::new(&map, 2);
    let creeks = creeks_of(&layout);
    assert!(!creeks.is_empty());
    let marsh = hexes_of(&map, TileKind::Marsh);
    for hex in &marsh {
        assert!(creeks.iter().any(|creek| creek
            .control
            .iter()
            .any(|point| point.distance(hex.centre()) < 1e-9)));
    }
    // A creek that runs out ends on a rim door, which the warp leaves alone.
    let wide = creeks.iter().find(|creek| creek.width == 3.0).unwrap();
    let end = *wide.control.last().unwrap();
    assert_eq!(*wide.points.last().unwrap(), end);
    assert!(marsh.iter().any(|hex| {
        is_door_of(end, *hex).is_some_and(|direction| {
            !map.hexes()
                .any(|(other, _)| other == hex.neighbour(direction))
        })
    }));
}

#[test]
fn a_marsh_that_touches_open_water_roots_there_even_when_it_is_on_the_rim() {
    // The marsh is on the rim too, but the lake is what it runs out to.
    let map = TileMap::parse("ma ma la\n ma ma la\n").unwrap();
    let layout = Layout::new(&map, 2);
    let lake = hexes_of(&map, TileKind::Lake);
    let marsh = hexes_of(&map, TileKind::Marsh);
    for creek in creeks_of(&layout).iter().filter(|creek| creek.width == 3.0) {
        let end = *creek.control.last().unwrap();
        assert!(marsh.iter().any(|hex| is_door_of(end, *hex)
            .is_some_and(|direction| lake.contains(&hex.neighbour(direction)))));
    }
}

#[test]
fn creeks_are_deterministic_and_belong_to_the_marsh_that_grew_them() {
    let middle = Hex::new(0, 0);
    let map = marsh_island(&[
        middle.neighbour(0).neighbour(0),
        middle.neighbour(1).neighbour(1),
    ]);
    let first = Layout::new(&map, 4);
    let second = Layout::new(&map, 4);
    let points = |layout: &Layout| -> Vec<Vec<Point>> {
        creeks_of(layout)
            .iter()
            .map(|creek| creek.points.clone())
            .collect()
    };
    assert_eq!(points(&first), points(&second));
    assert!(creeks_of(&first)
        .iter()
        .all(|creek| creek.kind == TileKind::Marsh));
    assert_ne!(points(&first), points(&Layout::new(&map, 5)));
    // A map with no marsh has no creeks.
    assert!(creeks_of(&Layout::new(&mixed(3), 3)).is_empty());
}

#[test]
fn a_creek_is_a_water_line_for_the_drawing_and_the_summary_counts_it_apart() {
    let middle = Hex::new(0, 0);
    let map = marsh_island(&[middle.neighbour(0).neighbour(0)]);
    let layout = Layout::new(&map, 1);
    let creeks = creeks_of(&layout).len();
    assert!(
        layout.summary().contains(&format!("{creeks} creeks")),
        "{}",
        layout.summary()
    );
    assert!(layout.summary().contains("0 lines"), "{}", layout.summary());
    let svg = layout.svg(View::Top);
    assert!(svg.contains("stroke-width=\"3.00\""));
    assert!(svg.contains("stroke-width=\"1.80\""));
}
