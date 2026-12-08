//! How deep a point is inside its patch, and what the trees make of it: the
//! rim of the map does not count, a kind can have scrub at its edge, a core in
//! its middle and trees only round its edge.

use super::*;
use crate::layout::TreeClass;

fn of_class(layout: &Layout, class: TreeClass) -> Vec<&crate::layout::Tree> {
    layout
        .trees
        .iter()
        .filter(|tree| tree.class == class)
        .collect()
}

/// A patch of `kind` of all the hexes within `size` of one hex, in pasture.
fn patch(kind: TileKind, size: i32) -> (TileMap, Vec<Hex>) {
    let middle = Hex::new(0, 0);
    let special: Vec<(Hex, TileKind)> = (-size..=size)
        .flat_map(|q| (-size..=size).map(move |r| Hex::new(q, r)))
        .filter(|hex| hex.distance(middle) <= size)
        .map(|hex| (hex, kind))
        .collect();
    let (map, placed) = surrounded(&special);
    (map, placed)
}

fn largest(trees: &[&crate::layout::Tree]) -> f64 {
    trees.iter().map(|tree| tree.radius).fold(0.0, f64::max)
}

#[test]
fn a_single_wood_hex_has_scrub_at_its_edge_and_no_core_because_it_is_too_small_to_be_deep() {
    for seed in 1..=40 {
        let (map, _) = surrounded(&[(Hex::new(0, 0), TileKind::Wood)]);
        let layout = Layout::new(&map, seed);
        assert!(
            !of_class(&layout, TreeClass::Scrub).is_empty(),
            "seed {seed}"
        );
        assert!(
            !of_class(&layout, TreeClass::Plain).is_empty(),
            "seed {seed}"
        );
        assert!(of_class(&layout, TreeClass::Core).is_empty(), "seed {seed}");
        // The middle of a hex is as deep as a hex is wide from side to side, half of it.
        let deepest = layout
            .trees
            .iter()
            .map(|tree| layout.surface.depth(tree.point, TileKind::Wood))
            .fold(0.0, f64::max);
        assert!(deepest < 15.0, "seed {seed}: {deepest}");
    }
}

#[test]
fn a_wood_of_nineteen_hexes_has_a_scrub_edge_and_a_core_with_larger_crowns_than_any_plain_tree() {
    for seed in 1..=4 {
        let (map, _) = patch(TileKind::Wood, 2);
        assert_eq!(
            map.hexes()
                .filter(|(_, kind)| *kind == TileKind::Wood)
                .count(),
            19
        );
        let layout = Layout::new(&map, seed);
        let (scrub, plain, core) = (
            of_class(&layout, TreeClass::Scrub),
            of_class(&layout, TreeClass::Plain),
            of_class(&layout, TreeClass::Core),
        );
        assert!(
            scrub.len() > 20 && plain.len() > 20 && core.len() > 20,
            "seed {seed}"
        );
        assert!(largest(&core) > largest(&plain), "seed {seed}");
        // Every class is where its depth says: the core deep, the scrub at the edge.
        for tree in &layout.trees {
            let depth = layout.surface.depth(tree.point, TileKind::Wood);
            match tree.class {
                TreeClass::Scrub => assert!(depth < 3.0, "seed {seed}: scrub at {depth}"),
                TreeClass::Plain => assert!((3.0..15.0).contains(&depth), "seed {seed}: {depth}"),
                TreeClass::Core => assert!(depth >= 15.0, "seed {seed}: core at {depth}"),
                TreeClass::Row => panic!("seed {seed}: a row tree in a wood"),
            }
        }
        // The scrub is half a crown, the core is a third larger than a crown.
        assert!(largest(&scrub) <= 2.0 + 1e-9, "seed {seed}");
        assert!(
            largest(&core) > 4.0 && largest(&core) <= 5.2 + 1e-9,
            "seed {seed}"
        );
    }
}

#[test]
fn a_heath_of_nineteen_hexes_has_trees_only_within_ten_metres_of_its_edge() {
    let mut total = 0;
    for seed in 1..=8 {
        let (map, _) = patch(TileKind::Heath, 2);
        let layout = Layout::new(&map, seed);
        for tree in &layout.trees {
            let depth = layout.surface.depth(tree.point, TileKind::Heath);
            assert!(depth <= 10.0, "seed {seed}: a tree {depth} m in");
            assert_ne!(tree.class, TreeClass::Core);
        }
        total += layout.trees.len();
        // The middle is open: far fewer trees than a wood of the same size has.
        let (wood_map, _) = patch(TileKind::Wood, 2);
        assert!(layout.trees.len() * 10 < Layout::new(&wood_map, seed).trees.len());
    }
    assert!(total >= 8, "{total}");
}

#[test]
fn a_bog_has_trees_only_within_eight_metres_of_its_edge() {
    // A bog has a few stunted trees, a handful for a patch of nineteen hexes,
    // and which of the tree grid's cells fall in the band by its edge depends
    // on where the edge runs, so one seed may have none: over many there are some.
    let mut total = 0;
    for seed in 1..=12 {
        let (map, _) = patch(TileKind::Bog, 2);
        let layout = Layout::new(&map, seed);
        for tree in &layout.trees {
            assert!(
                layout.surface.depth(tree.point, TileKind::Bog) <= 8.0,
                "seed {seed}"
            );
        }
        total += layout.trees.len();
    }
    assert!(total >= 8, "{total}");
}

#[test]
fn a_wood_that_fills_the_whole_map_is_all_core_because_it_has_no_edge() {
    for seed in 1..=3 {
        let map = TileMap::parse("wo wo wo wo\n wo wo wo wo\nwo wo wo wo\n wo wo wo wo\n").unwrap();
        let layout = Layout::new(&map, seed);
        assert!(layout.chains.is_empty());
        assert!(layout.trees.len() > 100, "seed {seed}");
        assert!(
            layout
                .trees
                .iter()
                .all(|tree| tree.class == TreeClass::Core),
            "seed {seed}"
        );
        // Even at the rim: the wood runs on beyond it.
        let rim = layout.bounds.0 + Point::new(0.0, 40.0);
        assert_eq!(
            layout.surface.ground(rim + Point::new(1.0, 0.0)),
            Some(TileKind::Wood)
        );
        assert_eq!(
            layout
                .surface
                .depth(rim + Point::new(1.0, 0.0), TileKind::Wood),
            crate::layout::DEPTH_CAP
        );
    }
}

#[test]
fn the_rim_is_not_an_edge_so_a_wood_cut_off_by_the_map_is_deep_up_to_its_one_chain() {
    // Wood in the top two rows, pasture in the bottom one: the only chain is
    // between them, and a point of the wood beside the north rim is as deep
    // as it is far from that chain.
    let map = TileMap::parse("wo wo wo wo wo wo\n wo wo wo wo wo wo\npa pa pa pa pa pa\n").unwrap();
    let layout = Layout::new(&map, 4);
    let point = Hex::new(2, 0).centre();
    let chain_distance = layout
        .chains
        .iter()
        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
        .fold(f64::INFINITY, f64::min);
    let rim_distance = layout.bounds.1.y - point.y;
    assert!(
        rim_distance < chain_distance,
        "{rim_distance} {chain_distance}"
    );
    let depth = layout.surface.depth(point, TileKind::Wood);
    assert!(
        (depth - chain_distance).abs() < 1e-9,
        "{depth} {chain_distance}"
    );
}

#[test]
fn a_wood_a_tile_wide_with_a_stream_along_it_has_only_scrub_and_plain_trees() {
    // A bend in a stream with wood on its inner side: the wood is a hex and a
    // bit more, never deeper than a hex's middle.
    let first = Hex::new(0, 0);
    let special = [
        (first, TileKind::Stream),
        (first.neighbour(0), TileKind::Stream),
        (first.neighbour(0).neighbour(5), TileKind::Stream),
        (first.neighbour(5), TileKind::Wood),
    ];
    for seed in 1..=12 {
        let (map, _) = surrounded(&special);
        let layout = Layout::new(&map, seed);
        assert!(!layout.trees.is_empty(), "seed {seed}");
        assert!(
            of_class(&layout, TreeClass::Core).is_empty(),
            "seed {seed}: core trees at {:?}",
            of_class(&layout, TreeClass::Core)
                .iter()
                .map(|tree| layout.surface.depth(tree.point, TileKind::Wood))
                .collect::<Vec<_>>()
        );
        assert!(
            !of_class(&layout, TreeClass::Scrub).is_empty(),
            "seed {seed}"
        );
    }
}

#[test]
fn the_summary_says_how_deep_a_wood_goes_and_its_trees_agree() {
    // Two hexes: deep enough to be said, not so deep as to be capped.
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), TileKind::Wood),
        (Hex::new(1, 0), TileKind::Wood),
    ]);
    let layout = Layout::new(&map, 2);
    let (_, depth) = layout
        .relief()
        .deepest
        .iter()
        .copied()
        .find(|(kind, _)| *kind == TileKind::Wood)
        .unwrap();
    // The hedge round a two-hex wood is straight, through the midpoints of its
    // doors, so it is 12.75 m from side to middle where the blob through the
    // doors was 14.7 m: the wood is deeper than 12 m, as it was deeper than 14 m.
    assert!((12.0..crate::layout::DEPTH_CAP).contains(&depth), "{depth}");
    assert!(layout.summary().contains(&format!("wood {depth:.0} m")));
    // No tree is deeper than the deepest sample, give or take the metre between samples.
    for tree in &layout.trees {
        assert!(layout.surface.depth(tree.point, TileKind::Wood) <= depth + 0.8);
    }
}
