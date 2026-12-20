//! The path: where it goes, what it never enters, how it crosses water lines.

use super::*;
use crate::hex::opposite;
use crate::kinds::{rules, Role};
use crate::layout::ground::Grounds;
use crate::layout::links::Links;
use crate::layout::path::Crossing;
use crate::meet::{meet, Border};

fn toward(from: Hex, to: Hex) -> usize {
    (0..6)
        .find(|direction| from.neighbour(*direction) == to)
        .expect("neighbours")
}

/// Which of the two arcs a water line with directions `a` and `b` splits the
/// other four into a direction is in.
fn arc(directions: &[usize], direction: usize) -> bool {
    direction > directions[0] && direction < directions[1]
}

/// The grounds on the two sides of the door of `hex` in `direction`, when the
/// door is one a gate can stand in: not a line direction of either hex.
fn gate_grounds(
    grounds: &Grounds,
    links: &Links,
    hex: Hex,
    direction: usize,
) -> Option<(TileKind, TileKind)> {
    let next = hex.neighbour(direction);
    let on_line = |hex: Hex, door: usize| {
        links
            .get(hex)
            .is_some_and(|line_hex| line_hex.directions().contains(&door))
    };
    if on_line(hex, direction) || on_line(next, opposite(direction)) {
        return None;
    }
    // The sixth beside the door, on each side of it.
    let before = grounds.ground(hex, direction).unwrap();
    let beyond = grounds.ground(next, opposite(direction) + 1).unwrap();
    Some((before, beyond))
}

/// What a path through a map did: the gates and bridges it has.
struct Found {
    gates: usize,
    straight_bridges: usize,
    winding_bridges: usize,
}

fn check_path(map: &TileMap, seed: u64) -> Option<Found> {
    let layout = Layout::new(map, seed);
    let links = Links::new(map, seed);
    let grounds = Grounds::new(map, &links);
    let warp = warp_of(map, seed);
    let path = layout.paths.first()?;
    assert!(path.hexes.len() >= 2);
    for end in [path.hexes[0], *path.hexes.last().unwrap()] {
        assert!(
            (0..6).any(|direction| map.kind_at(end.neighbour(direction)).is_none()),
            "seed {seed}: an end is not on the rim"
        );
        assert!(
            links
                .get(end)
                .is_none_or(|line_hex| !line_hex.rules.family.is_water()),
            "seed {seed}: the path ends on a water line"
        );
    }
    let (mut gates_needed, mut bridges_needed) = (0, 0);
    let (mut straight_bridges, mut winding_bridges) = (0, 0);
    for (index, hex) in path.hexes.iter().enumerate() {
        let kind = grounds.kind(*hex).unwrap();
        match rules(kind).role {
            Role::OpenWater(_) | Role::Pool(_) => {
                panic!("seed {seed}: the path enters {hex:?}, which is {kind:?}")
            }
            Role::Ground(_) => assert!(
                rules(kind).walk_cost.is_some(),
                "seed {seed}: the path enters {kind:?}"
            ),
            Role::Line(line) => {
                let line_hex = links.get(*hex).unwrap();
                assert!(!line_hex.is_junction(), "seed {seed}: through a junction");
                if line.family.is_water() {
                    bridges_needed += 1;
                    assert!(index > 0 && index + 1 < path.hexes.len());
                    let entry = toward(*hex, path.hexes[index - 1]);
                    let exit = toward(*hex, path.hexes[index + 1]);
                    let directions = line_hex.directions();
                    assert_eq!(directions.len(), 2);
                    assert!(
                        !directions.contains(&entry) && !directions.contains(&exit),
                        "seed {seed}: the path follows the water line in {hex:?}"
                    );
                    assert_ne!(
                        arc(&directions, entry),
                        arc(&directions, exit),
                        "seed {seed}: entry and exit in the same arc in {hex:?}"
                    );
                    let bridges: Vec<&Crossing> = path
                        .crossings
                        .iter()
                        .filter(|crossing| {
                            matches!(crossing.kind, CrossingKind::Bridge { .. })
                                && crossing.point.inside(&[hex.corner_points().to_vec()])
                        })
                        .collect();
                    assert_eq!(bridges.len(), 1, "seed {seed}: bridges in {hex:?}");
                    let bridge = bridges[0];
                    assert!(
                        bridge.point.distance_to_line(&path.line, false) < 1e-6,
                        "seed {seed}: a bridge off the path"
                    );
                    let water: Vec<&Line> = layout
                        .lines
                        .iter()
                        .filter(|line| line.family.is_water())
                        .collect();
                    assert!(
                        water.iter().any(|line| bridge
                            .point
                            .distance_to_line(&line.points, line.closed)
                            < 1e-6),
                        "seed {seed}: a bridge off the water line"
                    );
                    assert_eq!(
                        bridge.kind,
                        CrossingKind::Bridge { width: line.width },
                        "seed {seed}"
                    );
                    if line.straight {
                        straight_bridges += 1;
                    } else {
                        winding_bridges += 1;
                    }
                }
            }
        }
        if let Some(next) = path.hexes.get(index + 1) {
            assert_eq!(hex.distance(*next), 1);
            let direction = toward(*hex, *next);
            if let Some((from, to)) = gate_grounds(&grounds, &links, *hex, direction) {
                if from == to || !meet(from, to).needs_gate() {
                    continue;
                }
                gates_needed += 1;
                // The gate is where the path crosses the fence or the hedge, which
                // runs straight and no longer through the door: on the border, on
                // the path, and not far from the door. A fence that runs through
                // its end nodes may be a door's zigzag (14.7 m) and a half of one
                // (7.4 m, the node off the line of the doors) from the door.
                let gate_door = warp.apply(door(*hex, direction));
                assert!(
                    path.crossings
                        .iter()
                        .any(|crossing| crossing.kind == CrossingKind::Gate
                            && crossing.point.distance(gate_door) < 22.0
                            && crossing.point.distance_to_line(&path.line, false) < 1e-6
                            && layout.chains.iter().any(|chain| {
                                matches!(chain.border, Some(Border::Fence | Border::Hedge))
                                    && crossing.point.distance_to_line(&chain.line, chain.closed)
                                        < 1e-6
                            })),
                    "seed {seed}: no gate on the border at the door between {hex:?} and {next:?}"
                );
                assert_eq!(opposite(direction), toward(*next, *hex));
            }
        }
    }
    let gates = path
        .crossings
        .iter()
        .filter(|crossing| crossing.kind == CrossingKind::Gate)
        .count();
    let bridges = path.crossings.len() - gates;
    assert_eq!(
        (gates, bridges),
        (gates_needed, bridges_needed),
        "seed {seed}: crossings with no door or water line"
    );
    for crossing in &path.crossings {
        assert!((crossing.direction.length() - 1.0).abs() < 1e-9);
    }
    Some(Found {
        gates,
        straight_bridges,
        winding_bridges,
    })
}

#[test]
fn the_path_joins_two_rim_hexes_and_never_enters_what_it_may_not() {
    let picks = [
        (TileKind::Pasture, 8),
        (TileKind::Wood, 3),
        (TileKind::Crop, 3),
        (TileKind::Heath, 2),
        (TileKind::Lake, 3),
        (TileKind::Pond, 2),
        (TileKind::Stream, 4),
        (TileKind::Ditch, 4),
        (TileKind::Canal, 3),
        (TileKind::Dike, 3),
        (TileKind::Marsh, 2),
    ];
    let (mut with_path, mut gates) = (0, 0);
    let (mut straight_bridges, mut winding_bridges) = (0, 0);
    for seed in 1..=30 {
        let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
        if let Some(found) = check_path(&map, seed) {
            with_path += 1;
            gates += found.gates;
            straight_bridges += found.straight_bridges;
            winding_bridges += found.winding_bridges;
        }
    }
    assert!(with_path >= 20, "only {with_path} of 30 maps have a path");
    assert!(gates > 0, "no seed had a path through a fence or hedge");
    assert!(straight_bridges > 0, "no path crossed a ditch or a canal");
    assert!(winding_bridges > 0, "no path crossed a stream");
}

#[test]
fn the_path_joins_two_rim_hexes_on_the_older_kinds_too() {
    let (mut with_path, mut gates) = (0, 0);
    for seed in 1..=20 {
        if let Some(found) = check_path(&mixed(seed), seed) {
            with_path += 1;
            gates += found.gates;
        }
    }
    assert!(with_path >= 15, "only {with_path} of 20 maps have a path");
    assert!(gates > 0);
}

#[test]
fn the_path_bridges_each_kind_of_water_line_it_must_cross() {
    // A line of four hexes down the middle of a pasture map: the two middle
    // ones have two links each, and the farthest rim hexes are on either side
    // of it, so the path has to cross it on a through hex.
    for (code, straight) in [("st", false), ("di", true), ("cn", true)] {
        let text = format!(
            "pa pa {code} pa pa\n pa pa {code} pa pa\npa pa {code} pa pa\n pa pa {code} pa pa\n"
        );
        let map = TileMap::parse(&text).unwrap();
        let mut bridges = 0;
        for seed in 1..=10 {
            if let Some(found) = check_path(&map, seed) {
                bridges += if straight {
                    found.straight_bridges
                } else {
                    found.winding_bridges
                };
            }
        }
        assert!(bridges > 0, "the path never crossed the {code}");
    }
}

#[test]
fn a_bridge_over_a_canal_stores_the_width_it_spans() {
    let map = TileMap::parse("pa pa cn pa pa\n pa pa cn pa pa\npa pa cn pa pa\n pa pa cn pa pa\n")
        .unwrap();
    let layout = Layout::new(&map, 3);
    let path = layout.paths.first().unwrap();
    let widths: Vec<f64> = path
        .crossings
        .iter()
        .filter_map(|crossing| match crossing.kind {
            CrossingKind::Bridge { width } => Some(width),
            CrossingKind::Gate => None,
        })
        .collect();
    assert_eq!(widths, [8.0]);
}

#[test]
fn a_row_of_dikes_from_rim_to_rim_is_the_path() {
    let map = TileMap::parse(".. .. pa .. ..\n dk dk dk dk dk\n.. .. pa .. ..\n").unwrap();
    let row = hexes_of(&map, TileKind::Dike);
    assert_eq!(row.len(), 5);
    for seed in 1..=10 {
        let layout = Layout::new(&map, seed);
        let path = layout.paths.first().unwrap();
        let mut walked = path.hexes.clone();
        walked.sort();
        assert_eq!(walked, row, "seed {seed}");
        assert!(path
            .crossings
            .iter()
            .all(|crossing| crossing.kind == CrossingKind::Gate));
        // The path lies on the dike: both pass through the same centres, so
        // every centre of the row is on both lines after the same warp; the path's
        // line is smoothed (`smoothing.rs`) but held along a dike, so it is the dike's line.
        let dike = layout
            .lines
            .iter()
            .find(|line| line.kind == TileKind::Dike)
            .unwrap();
        let warp = warp_of(&map, seed);
        for hex in &row {
            let centre = warp.apply(hex.centre());
            assert!(dike.points.contains(&centre), "seed {seed}");
            let off = centre.distance_to_line(&path.line, false);
            assert!(
                off < 1e-9,
                "seed {seed}: the path is {off} m off the dike's centre"
            );
        }
        let furthest = dike
            .points
            .iter()
            .map(|point| point.distance_to_line(&path.line, false))
            .fold(0.0, f64::max);
        assert!(
            furthest < 1e-9,
            "seed {seed}: the path is {furthest} m off the dike it walks along"
        );
        check_path(&map, seed);
    }
}

#[test]
fn a_dike_may_be_crossed_and_no_crossing_object_is_made() {
    let map = TileMap::parse("pa dk pa\n pa dk pa\npa dk pa\n pa dk pa\n").unwrap();
    let mut found_a_path = false;
    for seed in 1..=10 {
        if let Some(found) = check_path(&map, seed) {
            found_a_path = true;
            assert_eq!(found.straight_bridges + found.winding_bridges, 0);
        }
    }
    assert!(found_a_path);
}

#[test]
fn no_pair_of_rim_hexes_to_join_means_no_path() {
    // One hex: no pair.
    assert!(Layout::new(&TileMap::parse("pa\n").unwrap(), 1)
        .paths
        .is_empty());
    // Only a lake and a pond: nothing is passable.
    assert!(Layout::new(&TileMap::parse("la la\n po\n").unwrap(), 1)
        .paths
        .is_empty());
    // Marsh is never entered.
    assert!(Layout::new(&TileMap::parse("ma ma ma\n").unwrap(), 1)
        .paths
        .is_empty());
}

#[test]
fn the_path_of_every_start_map_is_nowhere_steeper_than_a_person_walks() {
    // every size and seed of the fixtures: 3 sizes, 12 seeds
    let mut paths = 0;
    for started in crate::fixtures::started_layouts() {
        let layout = &started.layout;
        let path = layout.paths.first().unwrap_or_else(|| {
            panic!(
                "{}x{} seed {}: no path",
                started.columns, started.rows, started.seed
            )
        });
        let (gradient, at) =
            crate::layout::path::steepest(&path.line, |point| layout.surface.height_near(point))
                .expect("a path has a length");
        assert!(
            gradient <= crate::layout::path::STEEPEST,
            "{}x{} seed {}: a stretch of 1 in {:.2} at {at:?}",
            started.columns,
            started.rows,
            started.seed,
            1.0 / gradient
        );
        paths += 1;
    }
    assert!(paths >= 36);
}
