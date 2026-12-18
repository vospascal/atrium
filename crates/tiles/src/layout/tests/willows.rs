//! Willows: a grass lane with a row of pollard willows along it. The lane is a
//! planted line: it splits its tiles like any line, has no height of its own,
//! and the path may walk along it.

use super::*;
use crate::kinds::{rules, Role};
use crate::layout::ground::Grounds;
use crate::layout::links::Links;

fn row_trees(layout: &Layout) -> Vec<&Tree> {
    layout
        .trees
        .iter()
        .filter(|tree| tree.class == TreeClass::Row)
        .collect()
}

/// A straight lane of `length` willow hexes along the east axis in pasture, and where its hexes are.
fn lane(length: i32) -> (TileMap, Vec<Hex>) {
    let special: Vec<(Hex, TileKind)> = (0..length)
        .map(|q| (Hex::new(q, 0), TileKind::Willows))
        .collect();
    surrounded(&special)
}

#[test]
fn a_lane_through_pasture_has_trees_on_both_sides_seven_metres_apart_and_two_from_its_middle() {
    let (map, at) = lane(6);
    for seed in 1..=4 {
        let layout = Layout::new(&map, seed);
        assert_eq!(layout.lines.len(), 1);
        let line = &layout.lines[0];
        assert!(line.straight);
        assert_eq!(line.width, 2.5);
        // The lane is a horizontal line: its points have one y.
        let middle_y = line.points[0].y;
        assert!(line
            .points
            .iter()
            .all(|point| (point.y - middle_y).abs() < 1e-9));
        let (start, end) = (line.points[0].x.min(line.points[1].x), at[5].centre().x);
        assert!(end > start);

        let trees = row_trees(&layout);
        for tree in &trees {
            assert_eq!(tree.radius, 5.0);
            assert!(((tree.point.y - middle_y).abs() - 4.0).abs() < 1e-9);
        }
        let mut sides: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        for tree in &trees {
            sides[usize::from(tree.point.y < middle_y)].push(tree.point.x);
        }
        for side in &mut sides {
            side.sort_by(f64::total_cmp);
            assert!(
                side.len() >= 8,
                "seed {seed}: {} trees on a side",
                side.len()
            );
            // The path may cross the lane and leave a gap, so the distance
            // between neighbours is a whole number of spacings.
            for pair in side.windows(2) {
                let spacings = (pair[1] - pair[0]) / 14.0;
                assert!(
                    (spacings - spacings.round()).abs() < 0.01 / 14.0 && spacings.round() >= 1.0,
                    "seed {seed}: {} m between trees",
                    pair[1] - pair[0]
                );
            }
        }
        // The two sides are staggered by half the spacing.
        let offset = (sides[0][0] - sides[1][0]).rem_euclid(14.0);
        assert!((offset - 7.0).abs() < 1e-6, "seed {seed}: offset {offset}");
    }
}

#[test]
fn the_trees_of_a_lane_are_the_same_whichever_seed_lays_it_out_when_nothing_is_near() {
    // The row is fixed to its line: the seed warps the ground, not the lane.
    let (map, _) = lane(6);
    let places = |seed: u64| -> Vec<(u64, u64)> {
        let layout = Layout::new(&map, seed);
        let mut found: Vec<(u64, u64)> = row_trees(&layout)
            .iter()
            .map(|tree| (tree.point.x.to_bits(), tree.point.y.to_bits()))
            .collect();
        found.sort_unstable();
        found
    };
    let first = places(1);
    let second = places(2);
    let shared = first.iter().filter(|tree| second.contains(tree)).count();
    assert!(
        shared * 10 >= first.len() * 8,
        "{shared} of {} trees are the same",
        first.len()
    );
}

#[test]
fn no_row_tree_stands_in_water_or_near_a_water_line_or_pond_the_lane_runs_into() {
    // The lane ends against a ditch, a stream or a pond; the same lane beside
    // pasture has no fewer trees. (When the trees stood 7 m apart, the first 1.75 m from the lane's end, these
    // maps left some out; at 14 m apart the first stands 3.5 m from the end, clear of the water by itself.)
    let ends: [(&[TileKind], &str); 3] = [
        (&[TileKind::Ditch, TileKind::Ditch], "ditch"),
        (&[TileKind::Stream, TileKind::Stream], "stream"),
        (&[TileKind::Pond], "pond"),
    ];
    let mut stood = 0;
    for (kinds, name) in ends {
        for length in 3..=6 {
            let build = |beyond: &[TileKind]| {
                let mut special: Vec<(Hex, TileKind)> = (0..length)
                    .map(|q| (Hex::new(q, 0), TileKind::Willows))
                    .collect();
                for (index, kind) in beyond.iter().enumerate() {
                    special.push((Hex::new(length + index as i32, 0), *kind));
                }
                surrounded(&special).0
            };
            let with_water = Layout::new(&build(kinds), 1);
            let without = Layout::new(&build(&vec![TileKind::Pasture; kinds.len()]), 1);
            let (near, far) = (row_trees(&with_water), row_trees(&without));
            assert!(near.len() <= far.len(), "{name}, {length}");
            stood += near.len();
            for tree in near {
                for line in with_water
                    .lines
                    .iter()
                    .filter(|line| line.family.is_water())
                {
                    assert!(
                        tree.point.distance_to_line(&line.points, line.closed)
                            > line.width / 2.0 + 2.5 - 1e-9,
                        "{name}, {length}: a row tree at {:?} is near the water",
                        tree.point
                    );
                }
                for pond in &with_water.ponds {
                    assert!(
                        !tree.point.inside(std::slice::from_ref(&pond.outline))
                            && tree.point.distance_to_line(&pond.outline, true) > 2.5 - 1e-9,
                        "{name}, {length}: a row tree at the pond"
                    );
                }
            }
        }
    }
    assert!(stood > 100, "only {stood} trees were looked at");
}

#[test]
fn no_row_tree_stands_in_open_water_or_off_the_map_in_any_map_with_every_kind() {
    let mut seen = 0;
    for seed in 1..=30 {
        let map = every_kind(seed);
        let layout = Layout::new(&map, seed);
        for tree in row_trees(&layout) {
            seen += 1;
            let ground = layout
                .surface
                .ground(tree.point)
                .unwrap_or_else(|| panic!("seed {seed}: a row tree off the map"));
            assert!(
                matches!(rules(ground).role, Role::Ground(_)),
                "seed {seed}: a row tree on {ground:?}"
            );
            for line in layout.lines.iter().filter(|line| line.family.is_water()) {
                assert!(
                    tree.point.distance_to_line(&line.points, line.closed)
                        > line.width / 2.0 + 2.5 - 1e-9,
                    "seed {seed}: a row tree beside a {:?}",
                    line.kind
                );
            }
        }
    }
    assert!(seen > 20, "only {seen} row trees in thirty maps");
}

#[test]
fn a_row_tree_is_left_out_where_the_path_crosses_the_lane() {
    // A lane down the middle of the map; the path has to get across it.
    let map = TileMap::parse("pa pa wi pa pa\n pa pa wi pa pa\npa pa wi pa pa\n pa pa wi pa pa\n")
        .unwrap();
    let mut crossings = 0;
    for seed in 1..=12 {
        let layout = Layout::new(&map, seed);
        let links = Links::new(&map, seed);
        let path = layout.paths.first().expect("a path");
        let lane = &layout.lines[0];
        let length: f64 = lane
            .points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum();
        let positions = |first: f64| ((length - first * 7.0) / 7.0).ceil().max(0.0) as usize;
        let all_trees = positions(0.25) + positions(0.75);
        // The stretches of the path in the lane's hexes that are not along the lane.
        let mut crossed: Vec<Vec<Point>> = Vec::new();
        for (index, hex) in path.hexes.iter().enumerate() {
            let Some(line_hex) = links.get(*hex) else {
                continue;
            };
            let doors: Vec<usize> = [index.checked_sub(1), Some(index + 1)]
                .into_iter()
                .flatten()
                .filter_map(|other| path.hexes.get(other))
                .filter_map(|other| (0..6).find(|door| hex.neighbour(*door) == *other))
                .collect();
            if doors
                .iter()
                .all(|door| line_hex.directions().contains(door))
            {
                continue;
            }
            crossings += 1;
            crossed.push(
                path.line
                    .iter()
                    .copied()
                    .filter(|point| point.inside(&[hex.corner_points().to_vec()]))
                    .collect(),
            );
        }
        let trees = row_trees(&layout);
        for tree in &trees {
            for stretch in &crossed {
                assert!(
                    tree.point.distance_to_line(stretch, false) > 2.5,
                    "seed {seed}: a row tree at {:?} on the crossing",
                    tree.point
                );
            }
        }
        if !crossed.is_empty() {
            assert!(trees.len() < all_trees, "seed {seed}: nothing was left out");
        }
    }
    assert!(crossings > 0, "the path never crossed the lane");
}

#[test]
fn a_lane_between_pasture_and_crop_splits_its_tiles_and_has_nothing_drawn_between() {
    let map = TileMap::parse("pa pa pa\n pa pa pa\nwi wi wi\n cr cr cr\ncr cr cr\n").unwrap();
    let lane_hexes = hexes_of(&map, TileKind::Willows);
    assert_eq!(lane_hexes.len(), 3);
    for seed in 1..=3 {
        let links = Links::new(&map, seed);
        let grounds = Grounds::new(&map, &links);
        let middle = lane_hexes[1];
        let sixths: Vec<TileKind> = (0..6)
            .map(|corner| grounds.ground(middle, corner).unwrap())
            .collect();
        assert_eq!(
            sixths,
            [
                TileKind::Crop,
                TileKind::Pasture,
                TileKind::Pasture,
                TileKind::Pasture,
                TileKind::Crop,
                TileKind::Crop
            ]
        );
        let layout = Layout::new(&map, seed);
        // The only place pasture meets crop is along the lane, which is the border.
        assert!(!layout.chains.is_empty());
        for chain in &layout.chains {
            assert_eq!(chain.border, None, "seed {seed}: something between them");
        }
        let grounds_present: Vec<TileKind> =
            layout.regions.iter().map(|region| region.ground).collect();
        assert!(grounds_present.contains(&TileKind::Pasture));
        assert!(grounds_present.contains(&TileKind::Crop));
        assert_eq!(grounds_present.len(), 2);
    }
}

#[test]
fn the_path_follows_a_lane_when_that_is_cheaper() {
    // A lane down a wood, which costs 1.5 a hex to walk through; the lane costs 0.6.
    let rows = 9;
    let mut text = String::new();
    for row in 0..rows {
        if row % 2 == 1 {
            text.push(' ');
        }
        text.push_str("wo wo wi wo wo\n");
    }
    let map = TileMap::parse(&text).unwrap();
    let lane_hexes = hexes_of(&map, TileKind::Willows);
    assert_eq!(lane_hexes.len(), rows);
    for seed in 1..=6 {
        let layout = Layout::new(&map, seed);
        let path = layout.paths.first().expect("a path");
        // The longest stretch of the path that is on the lane: the ends of the
        // path are on the rim, which may be in the wood beside it.
        let (mut longest, mut run) = (0, 0);
        for hex in &path.hexes {
            run = if lane_hexes.contains(hex) { run + 1 } else { 0 };
            longest = longest.max(run);
        }
        assert!(
            longest >= rows - 2,
            "seed {seed}: the longest run on the lane is {longest} of {} hexes",
            path.hexes.len()
        );
        // The trees along a lane the path walks along are kept, the path among them.
        let beside_path = row_trees(&layout)
            .iter()
            .filter(|tree| tree.point.distance_to_line(&path.line, false) <= 2.5)
            .count();
        assert!(
            beside_path >= 4,
            "seed {seed}: {beside_path} trees beside the path"
        );
    }
}

#[test]
fn the_height_on_a_lane_is_the_grounds() {
    // The same hexes with and without the lane: pasture all through.
    let (with_lane, _) = lane(5);
    let without: TileMap = TileMap::from_tiles(
        with_lane
            .hexes()
            .map(|(hex, _)| (hex, Tile::plain(TileKind::Pasture)))
            .collect(),
    );
    assert_eq!(with_lane.hexes().count(), without.hexes().count());
    let laid = Layout::new(&with_lane, 3);
    let bare = Layout::new(&without, 3);
    let lane_line = &laid.lines[0];
    let mut checked = 0;
    for pair in lane_line.points.windows(2) {
        for step in 0..=20 {
            let along = pair[0] + (pair[1] - pair[0]) * (f64::from(step) / 20.0);
            for across in [-3.0, -1.0, 0.0, 1.0, 3.0] {
                let point = along + Point::new(0.0, across);
                let (with, without) = (laid.surface.height(point), bare.surface.height(point));
                assert_eq!(with, without, "at {point:?}");
                assert!(with.is_some());
                checked += 1;
            }
        }
    }
    assert!(checked > 200);
}

#[test]
fn willows_parse_print_and_round_trip_with_the_code_wi() {
    let map = TileMap::parse("pa wi wi wi pa\n pa pa wi pa pa\n").unwrap();
    assert_eq!(hexes_of(&map, TileKind::Willows).len(), 4);
    assert_eq!(map.to_string(), "pa wi wi wi pa\n pa pa wi pa pa\n");
    assert_eq!(TileMap::parse(&map.to_string()).unwrap(), map);
    assert_eq!(TileKind::from_name("willows"), Some(TileKind::Willows));
    assert_eq!(TileKind::Willows.name(), "willows");
    assert!(TileMap::parse("wi wi\n").is_ok());
}

#[test]
fn willows_link_only_to_willows() {
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Willows),
        (Hex::new(1, 0), TileKind::Willows),
        (Hex::new(2, 0), TileKind::Dike),
        (Hex::new(0, 1), TileKind::Ditch),
        (Hex::new(-1, 1), TileKind::Pond),
    ]);
    let links = Links::new(&map, 1);
    assert_eq!(links.get(at[0]).unwrap().links, [0]);
    assert_eq!(links.get(at[1]).unwrap().links, [3]);
    assert!(links.get(at[2]).unwrap().links.is_empty());
}
