//! Tidal creeks: what a marsh grows, from where, and where it stops. The hex
//! side of it (the forest, pruning, the cutting into reaches) is tested in the
//! files of `layout::creeks`; this is what comes out as lines.

use std::collections::BTreeSet;

use super::*;
use crate::fixtures::{in_parallel, started_layouts};
use crate::hex::{RADIUS, SPACING};
use crate::kinds::{rules, Role};
use crate::layout::Origin;

/// How close two line ends are when they are one joint, in metres.
const JOINT: f64 = 0.01;

/// How far a creek's course is from the centre of a hex it runs through, at
/// most: the meander of the marsh, with a little over for rounding.
fn meander() -> f64 {
    rules(TileKind::Marsh).creeks.unwrap().meander + 0.01
}

fn trunk_width() -> f64 {
    rules(TileKind::Marsh).creeks.unwrap().trunk_width
}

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

/// The side of a marsh that the sea lies along.
#[derive(Clone, Copy, Debug)]
enum Side {
    North,
    East,
    South,
    West,
}

/// A marsh of `columns` by `rows` hexes in pasture, with the sea along `side`.
fn marsh_block(columns: i32, rows: i32, side: Side) -> TileMap {
    let marsh: Vec<Hex> = (0..rows)
        .flat_map(|row| {
            (0..columns).map(move |column| Hex::new(column - (row - (row & 1)) / 2, row))
        })
        .collect();
    let centres: Vec<Point> = marsh.iter().map(|hex| hex.centre()).collect();
    let middle = Point::new(
        centres.iter().map(|point| point.x).sum::<f64>() / centres.len() as f64,
        centres.iter().map(|point| point.y).sum::<f64>() / centres.len() as f64,
    );
    let half_width = centres
        .iter()
        .map(|point| (point.x - middle.x).abs())
        .fold(0.0, f64::max)
        + SPACING;
    let half_height = centres
        .iter()
        .map(|point| (point.y - middle.y).abs())
        .fold(0.0, f64::max)
        + 1.5 * RADIUS;
    let beside: BTreeSet<Hex> = marsh
        .iter()
        .flat_map(|hex| hex.neighbours())
        .filter(|hex| !marsh.contains(hex))
        .collect();
    let mut special: Vec<(Hex, TileKind)> =
        marsh.iter().map(|hex| (*hex, TileKind::Marsh)).collect();
    for hex in beside {
        let across = (hex.centre().x - middle.x) / half_width;
        let up = (hex.centre().y - middle.y) / half_height;
        let along = match (across.abs() > up.abs(), across > 0.0, up > 0.0) {
            (true, true, _) => Side::East,
            (true, false, _) => Side::West,
            (false, _, true) => Side::North,
            (false, _, false) => Side::South,
        };
        if std::mem::discriminant(&along) == std::mem::discriminant(&side) {
            special.push((hex, TileKind::Sea));
        }
    }
    surrounded(&special).0
}

/// Whether a creek that ends at `point`, a control point, leaves its marsh
/// there: the point is a door of a marsh hex that has open water or the edge of
/// the map beyond.
fn leaves_the_marsh_at(map: &TileMap, point: Point) -> bool {
    map.hexes()
        .filter(|(_, kind)| *kind == TileKind::Marsh)
        .any(|(hex, _)| {
            is_door_of(point, hex).is_some_and(|direction| {
                map.kind_at(hex.neighbour(direction))
                    .is_none_or(|kind| matches!(rules(kind).role, Role::OpenWater(_)))
            })
        })
}

/// The creeks of a layout as a graph: a node for every joint (the ends of
/// lines that are within `JOINT` of each other) and every line an edge.
struct Forest<'a> {
    lines: Vec<&'a Line>,
    /// For each line the nodes at its first and its last point.
    nodes: Vec<[usize; 2]>,
    node_count: usize,
    /// For each node whether a creek leaves its marsh by it.
    mouth: Vec<bool>,
}

impl<'a> Forest<'a> {
    fn new(layout: &'a Layout, map: &TileMap) -> Forest<'a> {
        let lines = creeks_of(layout);
        let mut points: Vec<Point> = Vec::new();
        let mut mouth: Vec<bool> = Vec::new();
        let mut node_at = |point: Point, control: Point| {
            let found = points.iter().position(|node| node.distance(point) <= JOINT);
            let index = found.unwrap_or_else(|| {
                points.push(point);
                mouth.push(false);
                points.len() - 1
            });
            mouth[index] |= leaves_the_marsh_at(map, control);
            index
        };
        let nodes = lines
            .iter()
            .map(|line| {
                [
                    node_at(line.points[0], line.control[0]),
                    node_at(*line.points.last().unwrap(), *line.control.last().unwrap()),
                ]
            })
            .collect();
        Forest {
            lines,
            nodes,
            node_count: points.len(),
            mouth,
        }
    }

    /// The lines of each connected network, by index.
    fn networks(&self) -> Vec<Vec<usize>> {
        let mut group: Vec<usize> = (0..self.node_count).collect();
        loop {
            let mut changed = false;
            for [first, last] in &self.nodes {
                let smaller = group[*first].min(group[*last]);
                for node in [first, last] {
                    if group[*node] != smaller {
                        group[*node] = smaller;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let mut roots: Vec<usize> = (0..self.node_count)
            .filter(|node| group[*node] == *node)
            .collect();
        roots.sort_unstable();
        roots
            .into_iter()
            .map(|root| {
                (0..self.lines.len())
                    .filter(|line| group[self.nodes[*line][0]] == root)
                    .collect()
            })
            .collect()
    }

    /// The mouth nodes of the network of `lines`.
    fn mouths(&self, lines: &[usize]) -> Vec<usize> {
        let mut found: Vec<usize> = lines
            .iter()
            .flat_map(|line| self.nodes[*line])
            .filter(|node| self.mouth[*node])
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// For each line of the network of `lines`, rooted at `mouth`: the node
    /// it runs down to (the nearer to the mouth) and the node it comes from.
    fn rooted(&self, lines: &[usize], mouth: usize) -> Vec<(usize, usize, usize)> {
        let mut reached = vec![mouth];
        let mut rooted = Vec::new();
        while rooted.len() < lines.len() {
            let before = rooted.len();
            for line in lines {
                let [first, last] = self.nodes[*line];
                if rooted.iter().any(|(index, _, _)| index == line) {
                    continue;
                }
                match (reached.contains(&first), reached.contains(&last)) {
                    (true, false) => {
                        reached.push(last);
                        rooted.push((*line, first, last));
                    }
                    (false, true) => {
                        reached.push(first);
                        rooted.push((*line, last, first));
                    }
                    _ => {}
                }
            }
            assert!(
                rooted.len() > before,
                "a network is not connected to its mouth"
            );
        }
        rooted
    }
}

/// Asserts the creeks of `layout` are trees: no cycle, each connected network
/// has exactly one mouth, and the creek out of it is at its door.
fn assert_trees(layout: &Layout, map: &TileMap, label: &str) {
    let forest = Forest::new(layout, map);
    for lines in forest.networks() {
        let nodes: BTreeSet<usize> = lines.iter().flat_map(|line| forest.nodes[*line]).collect();
        assert_eq!(
            lines.len() + 1,
            nodes.len(),
            "{label}: {} lines among {} joints is not a tree",
            lines.len(),
            nodes.len()
        );
        let mouths = forest.mouths(&lines);
        assert_eq!(mouths.len(), 1, "{label}: a network has {mouths:?} mouths");
        let leaving = lines
            .iter()
            .filter(|line| {
                forest.nodes[**line].contains(&mouths[0])
                    && leaves_the_marsh_at(map, *forest.lines[**line].control.last().unwrap())
            })
            .count();
        assert_eq!(leaving, 1, "{label}: the trunk does not reach the door");
    }
}

#[test]
fn a_marsh_touching_the_sea_grows_creeks_that_run_out_to_it_through_some_of_its_hexes() {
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
        // At least one creek ends at a door shared with a sea hex.
        assert!(
            creeks
                .iter()
                .any(|creek| leaves_the_marsh_at(&map, *creek.control.last().unwrap())),
            "seed {seed}"
        );
        // A creek only runs through the marsh: every control point is within
        // the meander of a marsh centre, or is a door between two marsh hexes
        // or between a marsh hex and the sea.
        let sea_hexes = hexes_of(&map, TileKind::Sea);
        for creek in &creeks {
            assert!(creek.family.is_water());
            assert!(!creek.straight && !creek.closed);
            for point in &creek.control {
                let near_a_centre = marsh
                    .iter()
                    .any(|hex| hex.centre().distance(*point) <= meander());
                let on_allowed_door = marsh.iter().any(|hex| {
                    is_door_of(*point, *hex).is_some_and(|direction| {
                        let beyond = hex.neighbour(direction);
                        marsh.contains(&beyond) || sea_hexes.contains(&beyond)
                    })
                });
                assert!(near_a_centre || on_allowed_door, "seed {seed}: {point:?}");
            }
        }
    }
}

#[test]
fn a_marsh_of_five_by_four_tiles_with_the_sea_along_one_side_has_one_or_two_mouths_not_five() {
    let mut counts = BTreeSet::new();
    for side in [Side::North, Side::East, Side::South, Side::West] {
        let map = marsh_block(5, 4, side);
        let sea = hexes_of(&map, TileKind::Sea);
        assert!(sea.len() >= 4, "{side:?}: {} sea hexes", sea.len());
        for seed in 1..=20 {
            let layout = Layout::new(&map, seed);
            let mouths = creeks_of(&layout)
                .iter()
                .filter(|creek| leaves_the_marsh_at(&map, *creek.control.last().unwrap()))
                .count();
            assert!(
                (1..=2).contains(&mouths),
                "{side:?} seed {seed}: {mouths} mouths"
            );
            counts.insert(mouths);
        }
    }
    // Where the shore is five tiles the seed decides between one and two.
    assert_eq!(counts, BTreeSet::from([1, 2]));
}

#[test]
fn the_creeks_of_every_marsh_form_trees_whichever_side_the_sea_is_on() {
    for side in [Side::North, Side::East, Side::South, Side::West] {
        let map = marsh_block(5, 4, side);
        for seed in 1..=10 {
            assert_trees(
                &Layout::new(&map, seed),
                &map,
                &format!("{side:?} seed {seed}"),
            );
        }
    }
    let kwelder = TileMap::parse(KWELDER).unwrap();
    let wad = TileMap::parse(WAD).unwrap();
    for seed in 1..=10 {
        assert_trees(
            &Layout::new(&kwelder, seed),
            &kwelder,
            &format!("kwelder seed {seed}"),
        );
        assert_trees(&Layout::new(&wad, seed), &wad, &format!("wad seed {seed}"));
    }
    let start_layouts: Vec<_> = started_layouts().iter().collect();
    for started in start_layouts {
        assert_trees(
            &started.layout,
            &started.map,
            &format!("{}x{} seed {}", started.columns, started.rows, started.seed),
        );
    }
}

/// How many hexes of `map` of `kind` a creek runs through: those with a control
/// point within the meander of their centre.
fn hexes_with_a_creek(layout: &Layout, map: &TileMap, kind: TileKind) -> (usize, usize) {
    let creeks = creeks_of(layout);
    let region = hexes_of(map, kind);
    let carrying = region
        .iter()
        .filter(|hex| {
            creeks.iter().any(|creek| {
                creek
                    .control
                    .iter()
                    .any(|point| point.distance(hex.centre()) <= meander())
            })
        })
        .count();
    (carrying, region.len())
}

#[test]
fn between_a_third_and_two_thirds_of_the_hexes_of_a_marsh_of_twelve_tiles_or_more_carry_a_creek() {
    for (columns, rows, side) in [(5, 4, Side::North), (4, 3, Side::West), (6, 5, Side::South)] {
        let map = marsh_block(columns, rows, side);
        let mut shares = Vec::new();
        for seed in 1..=20 {
            let layout = Layout::new(&map, seed);
            let (carrying, all) = hexes_with_a_creek(&layout, &map, TileKind::Marsh);
            shares.push(carrying as f64 / all as f64);
        }
        let average = shares.iter().sum::<f64>() / shares.len() as f64;
        assert!(
            (1.0 / 3.0..=2.0 / 3.0).contains(&average),
            "{columns}x{rows}: the average share is {average:.2}"
        );
        let within = shares
            .iter()
            .filter(|share| (1.0 / 3.0 - 1e-9..=2.0 / 3.0 + 1e-9).contains(*share))
            .count();
        assert!(
            within >= 16,
            "{columns}x{rows}: only {within} of 20 in range: {shares:?}"
        );
    }
}

#[test]
fn every_creek_has_one_of_three_widths_that_never_narrow_on_the_way_from_a_tip_to_its_mouth() {
    let creek_rules = rules(TileKind::Marsh).creeks.unwrap();
    let widths = [
        creek_rules.trunk_width,
        creek_rules.reach_width,
        creek_rules.tip_width,
    ];
    assert!(creek_rules.trunk_width > creek_rules.reach_width);
    assert!(creek_rules.reach_width > creek_rules.tip_width);
    let mut seen_all_three = false;
    let check = |label: &str, layout: &Layout, map: &TileMap, seen: &mut bool| {
        let forest = Forest::new(layout, map);
        for line in &forest.lines {
            assert!(
                widths.contains(&line.width),
                "{label}: width {}",
                line.width
            );
        }
        let used: BTreeSet<u64> = forest
            .lines
            .iter()
            .map(|line| line.width.to_bits())
            .collect();
        *seen |= used.len() == 3;
        for lines in forest.networks() {
            let mouth = forest.mouths(&lines)[0];
            let rooted = forest.rooted(&lines, mouth);
            let widest = lines
                .iter()
                .map(|line| forest.lines[*line].width)
                .fold(0.0, f64::max);
            for (line, down, up) in &rooted {
                let width = forest.lines[*line].width;
                // The trunk, the line at the mouth, is the widest of its tree.
                if *down == mouth {
                    assert_eq!(width, widest, "{label}: the trunk is not the widest");
                    assert_eq!(width, creek_rules.trunk_width, "{label}");
                }
                // Every line that leaves the node this one runs down from, uphill,
                // is no wider than the one it runs down to.
                for (other, other_down, _) in &rooted {
                    if other_down == up {
                        assert!(
                            forest.lines[*other].width <= width,
                            "{label}: a creek of {} runs into one of {width}",
                            forest.lines[*other].width
                        );
                    }
                }
            }
        }
    };
    for side in [Side::North, Side::West] {
        let map = marsh_block(5, 4, side);
        for seed in 1..=10 {
            let layout = Layout::new(&map, seed);
            check(
                &format!("{side:?} seed {seed}"),
                &layout,
                &map,
                &mut seen_all_three,
            );
        }
    }
    for started in started_layouts()
        .iter()
        .filter(|started| started.columns == 30)
    {
        let label = format!("30x26 seed {}", started.seed);
        check(&label, &started.layout, &started.map, &mut seen_all_three);
    }
    assert!(seen_all_three, "no network had a trunk, a reach and a tip");
}

#[test]
fn where_a_narrower_creek_joins_a_wider_one_its_end_lies_on_the_wider_ones_points() {
    let mut joins_seen = 0;
    let mut check = |layout: &Layout, label: &str| {
        let creeks = creeks_of(layout);
        for (index, narrow) in creeks.iter().enumerate() {
            for end in [narrow.points[0], *narrow.points.last().unwrap()] {
                for (other_index, wide) in creeks.iter().enumerate() {
                    if other_index == index || wide.width <= narrow.width {
                        continue;
                    }
                    let nearest = end.distance_to_line(&wide.points, false);
                    // Either it does not meet this wider creek at all, or it
                    // meets it exactly, on one of its points.
                    if nearest < 3.0 {
                        let on_a_point =
                            wide.points.iter().any(|point| point.distance(end) <= JOINT);
                        assert!(
                            on_a_point,
                            "{label}: a creek ends {nearest:.3} m from a wider one"
                        );
                        joins_seen += 1;
                    }
                }
            }
        }
    };
    for side in [Side::North, Side::South] {
        let map = marsh_block(5, 4, side);
        for seed in 1..=10 {
            check(&Layout::new(&map, seed), &format!("{side:?} seed {seed}"));
        }
    }
    for started in started_layouts()
        .iter()
        .filter(|started| started.columns == 30)
    {
        check(&started.layout, &format!("30x26 seed {}", started.seed));
    }
    assert!(joins_seen > 20, "{joins_seen} joins seen");
}

/// The least distance between two lines, in metres, between the vertices of
/// each and the segments of the other.
fn gap_between(first: &Line, second: &Line) -> f64 {
    let from_first = first
        .points
        .iter()
        .map(|point| point.distance_to_line(&second.points, false));
    let from_second = second
        .points
        .iter()
        .map(|point| point.distance_to_line(&first.points, false));
    from_first.chain(from_second).fold(f64::INFINITY, f64::min)
}

#[test]
fn no_two_creeks_that_share_no_joint_come_nearer_than_their_half_widths_and_two_metres() {
    let check = |layout: &Layout, map: &TileMap, label: &str| {
        let forest = Forest::new(layout, map);
        for first in 0..forest.lines.len() {
            for second in first + 1..forest.lines.len() {
                let shares_a_joint = forest.nodes[first]
                    .iter()
                    .any(|node| forest.nodes[second].contains(node));
                if shares_a_joint {
                    continue;
                }
                let (one, other) = (forest.lines[first], forest.lines[second]);
                let wanted = (one.width + other.width) / 2.0 + 2.0;
                let gap = gap_between(one, other);
                assert!(
                    gap >= wanted,
                    "{label}: two creeks {gap:.1} m apart, {wanted:.1} wanted"
                );
            }
        }
    };
    for side in [Side::North, Side::East, Side::South, Side::West] {
        let map = marsh_block(6, 5, side);
        for seed in 1..=10 {
            check(
                &Layout::new(&map, seed),
                &map,
                &format!("{side:?} seed {seed}"),
            );
        }
    }
    for started in started_layouts() {
        let label = format!("{}x{} seed {}", started.columns, started.rows, started.seed);
        check(&started.layout, &started.map, &label);
    }
}

#[test]
fn creeks_stay_inside_their_marsh_or_at_its_mouth() {
    let check = |layout: &Layout, label: &str| {
        let marsh: Vec<&Region> = layout
            .regions
            .iter()
            .filter(|region| region.ground == TileKind::Marsh)
            .collect();
        for creek in creeks_of(layout) {
            for point in &creek.points {
                let inside = marsh.iter().any(|region| point.inside(&region.rings));
                // The end of a trunk lies on the shore, which is the edge of the marsh.
                let on_the_edge = marsh.iter().any(|region| {
                    region
                        .rings
                        .iter()
                        .any(|ring| point.distance_to_line(ring, true) <= 1.0)
                });
                let in_open_water = layout.regions.iter().any(|region| {
                    matches!(rules(region.ground).role, Role::OpenWater(_))
                        && point.inside(&region.rings)
                });
                assert!(
                    inside || on_the_edge || in_open_water,
                    "{label}: a creek point {point:?} is outside its marsh"
                );
            }
        }
    };
    for side in [Side::North, Side::East, Side::South, Side::West] {
        let map = marsh_block(5, 4, side);
        for seed in 1..=8 {
            check(&Layout::new(&map, seed), &format!("{side:?} seed {seed}"));
        }
    }
    for started in started_layouts() {
        let label = format!("{}x{} seed {}", started.columns, started.rows, started.seed);
        check(&started.layout, &label);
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
    assert_trees(&layout, &map, "the rim marsh");
    // A creek that runs out ends on a rim door, which the warp leaves alone.
    let wide = creeks
        .iter()
        .find(|creek| creek.width == trunk_width())
        .unwrap();
    let end = *wide.control.last().unwrap();
    assert_eq!(*wide.points.last().unwrap(), end);
    let marsh = hexes_of(&map, TileKind::Marsh);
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
    let trunks: Vec<&Line> = creeks_of(&layout)
        .into_iter()
        .filter(|creek| creek.width == trunk_width())
        .collect();
    assert!(!trunks.is_empty());
    for creek in trunks {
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
fn twenty_seeds_give_at_least_fifteen_different_networks_on_kwelder() {
    let map = TileMap::parse(KWELDER).unwrap();
    let networks: BTreeSet<Vec<Vec<u64>>> = (1..=20)
        .map(|seed| {
            creeks_of(&Layout::new(&map, seed))
                .iter()
                .map(|creek| {
                    creek
                        .points
                        .iter()
                        .flat_map(|point| [point.x.to_bits(), point.y.to_bits()])
                        .collect()
                })
                .collect()
        })
        .collect();
    assert!(
        networks.len() >= 15,
        "{} different networks",
        networks.len()
    );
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
    assert!(svg.contains(&format!("stroke-width=\"{:.2}\"", trunk_width())));
}

#[test]
fn the_layout_of_twelve_start_maps_builds_with_creeks_and_a_summary_that_says_so() {
    let big: Vec<_> = started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
        .collect();
    assert_eq!(big.len(), 12);
    for summary in in_parallel(&big, |started| started.layout.summary()) {
        let creeks: usize = summary
            .split(" creeks")
            .next()
            .and_then(|head| head.rsplit(", ").next())
            .and_then(|count| count.parse().ok())
            .unwrap_or(0);
        assert!(creeks > 0, "{summary}");
    }
    for started in big {
        assert!(
            !creeks_of(&started.layout).is_empty(),
            "seed {}",
            started.seed
        );
    }
}

const KWELDER: &str = include_str!("../../../../../art/map/tiles/sketches/kwelder.map");
const WAD: &str = include_str!("../../../../../art/map/tiles/sketches/wad.map");

/// The hexes of `map` that a creek runs through, and the pairs of neighbouring
/// ones that a creek runs from one into the other.
fn tiles_with_creeks(layout: &Layout, map: &TileMap) -> (BTreeSet<Hex>, BTreeSet<(Hex, Hex)>) {
    let creeks = creeks_of(layout);
    let controls: Vec<Point> = creeks
        .iter()
        .flat_map(|creek| creek.control.iter().copied())
        .collect();
    let mut carrying = BTreeSet::new();
    let mut joined = BTreeSet::new();
    for hex in hexes_of(map, TileKind::Marsh) {
        if controls
            .iter()
            .any(|point| point.distance(hex.centre()) <= meander())
        {
            carrying.insert(hex);
        }
        for direction in 0..6 {
            if controls
                .iter()
                .any(|point| point.distance(door(hex, direction)) < 1e-9)
            {
                joined.insert((hex, hex.neighbour(direction)));
                joined.insert((hex.neighbour(direction), hex));
            }
        }
    }
    (carrying, joined)
}

/// Every way to walk three different tiles along creeks, from `start`.
fn chains_of_three(joined: &BTreeSet<(Hex, Hex)>, start: Hex) -> Vec<[Hex; 3]> {
    let next = |hex: Hex| {
        hex.neighbours()
            .into_iter()
            .filter(move |other| joined.contains(&(hex, *other)))
    };
    next(start)
        .flat_map(|second| {
            next(second)
                .filter(move |third| *third != start)
                .map(move |third| [start, second, third])
        })
        .collect()
}

#[test]
fn no_creek_runs_beside_another_through_three_tiles_without_joining_it() {
    let check = |layout: &Layout, map: &TileMap, label: &str| {
        let (carrying, joined) = tiles_with_creeks(layout, map);
        let beside = |one: Hex, other: Hex| {
            one.distance(other) == 1
                && carrying.contains(&one)
                && carrying.contains(&other)
                && !joined.contains(&(one, other))
        };
        for first in &carrying {
            for chain in chains_of_three(&joined, *first) {
                for opposite in carrying.iter().filter(|hex| beside(*first, **hex)) {
                    for other in chains_of_three(&joined, *opposite) {
                        let distinct = chain.iter().all(|hex| !other.contains(hex));
                        if distinct && (1..3).all(|index| beside(chain[index], other[index])) {
                            panic!("{label}: creeks run beside each other from {first:?} along {chain:?} and {other:?}");
                        }
                    }
                }
            }
        }
    };
    for side in [Side::North, Side::East, Side::South, Side::West] {
        let map = marsh_block(7, 5, side);
        for seed in 1..=8 {
            check(
                &Layout::new(&map, seed),
                &map,
                &format!("{side:?} seed {seed}"),
            );
        }
    }
    for started in started_layouts() {
        let label = format!("{}x{} seed {}", started.columns, started.rows, started.seed);
        check(&started.layout, &started.map, &label);
    }
}
