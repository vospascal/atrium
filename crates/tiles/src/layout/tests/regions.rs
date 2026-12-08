//! Regions, their borders and their areas.

use super::*;
use crate::hex::{RADIUS, SPACING};
use crate::meet::Border;

fn regions_of(layout: &Layout, ground: TileKind) -> Vec<&Region> {
    layout
        .regions
        .iter()
        .filter(|region| region.ground == ground)
        .collect()
}

#[test]
fn one_lake_hex_ringed_by_pasture_is_a_blob_with_one_closed_shore() {
    let layout = Layout::new(&surrounded(&[(Hex::new(0, 0), TileKind::Lake)]).0, 1);
    let lakes = regions_of(&layout, TileKind::Lake);
    assert_eq!(lakes.len(), 1);
    assert_eq!(lakes[0].sixth_count, 6);
    assert_eq!(lakes[0].rings.len(), 1);
    assert!(ring_area(&lakes[0].rings[0]) > 0.0);
    assert_eq!(layout.chains.len(), 1);
    assert!(layout.chains[0].closed);
    // Rounded through its six doors.
    assert_eq!(layout.chains[0].control.len(), 6);
    assert_eq!(layout.chains[0].border, Some(Border::Reeds));
    assert!(layout.lines.is_empty());
    assert!(layout.ponds.is_empty());
    // The pasture round the lake has the lake as a hole.
    let pasture = regions_of(&layout, TileKind::Pasture);
    assert_eq!(pasture.len(), 1);
    assert_eq!(pasture[0].rings.len(), 2);
    assert_eq!(pasture[0].sixth_count, 36);
}

#[test]
fn two_adjacent_lake_hexes_are_one_lake_of_two_hexes() {
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), TileKind::Lake),
        (Hex::new(1, 0), TileKind::Lake),
    ]);
    let layout = Layout::new(&map, 1);
    let lakes = regions_of(&layout, TileKind::Lake);
    assert_eq!(lakes.len(), 1);
    assert_eq!(lakes[0].sixth_count, 12);
    assert_eq!(layout.chains.len(), 1);
    assert!(layout.chains[0].closed);
    assert!(layout.ponds.is_empty());
}

#[test]
fn lakes_and_seas_that_touch_are_separate_regions_with_nothing_between() {
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), TileKind::Lake),
        (Hex::new(1, 0), TileKind::Sea),
    ]);
    let layout = Layout::new(&map, 1);
    assert_eq!(regions_of(&layout, TileKind::Lake).len(), 1);
    assert_eq!(regions_of(&layout, TileKind::Sea).len(), 1);
    assert!(layout
        .chains
        .iter()
        .any(|chain| chain.border == Some(Border::Fade)));
}

#[test]
fn two_adjacent_ponds_are_two_pools_in_one_region_of_pasture() {
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), TileKind::Pond),
        (Hex::new(1, 0), TileKind::Pond),
    ]);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.ponds.len(), 2);
    assert!(layout.ponds.iter().all(|pond| pond.radius == 9.0));
    assert!(layout
        .ponds
        .iter()
        .all(|pond| pond.source == TileKind::Pond));
    assert!(layout.lines.is_empty());
    assert_eq!(layout.regions.len(), 1);
    assert_eq!(layout.regions[0].ground, TileKind::Pasture);
    assert_eq!(layout.regions[0].sixth_count, 60);
    assert!(layout.chains.is_empty());
    // About 1.5 m between the points of a circle of radius 9 m.
    for pond in &layout.ponds {
        assert!(
            (36..=40).contains(&pond.outline.len()),
            "{}",
            pond.outline.len()
        );
    }
}

#[test]
fn a_lone_island_hex_is_a_closed_chain_through_its_six_doors() {
    let (map, _) = surrounded(&[(Hex::new(0, 0), TileKind::Wood)]);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.chains.len(), 1);
    assert!(layout.chains[0].closed);
    assert_eq!(layout.chains[0].control.len(), 6);
    assert_eq!(layout.chains[0].border, Some(Border::Hedge));
    assert_eq!(layout.regions.len(), 2);
    let woods = regions_of(&layout, TileKind::Wood);
    let wood = woods[0];
    assert_eq!(wood.rings.len(), 1);
    assert!(ring_area(&wood.rings[0]) > 0.0);
    // Rounded: the doors are 14.7 m from the centre, the corners 17 m, and
    // the blob stays between about 10 and 19 m from it.
    let centre = layout.chains[0]
        .control
        .iter()
        .fold(Point::new(0.0, 0.0), |sum, point| sum + *point)
        * (1.0 / 6.0);
    for point in &wood.rings[0] {
        let distance = point.distance(centre);
        assert!((10.0..19.0).contains(&distance), "{distance}");
    }
}

#[test]
fn a_map_of_one_kind_is_one_region_with_no_chains_and_its_rim_is_hex_corners() {
    let map = TileMap::parse("pa pa pa\n pa pa pa\npa pa pa\n").unwrap();
    let layout = Layout::new(&map, 5);
    assert_eq!(layout.regions.len(), 1);
    assert!(layout.chains.is_empty());
    assert_eq!(layout.regions[0].rings.len(), 1);
    let corners: Vec<Point> = map
        .hexes()
        .flat_map(|(hex, _)| hex.corner_points())
        .collect();
    for point in &layout.regions[0].rings[0] {
        assert!(corners.contains(point), "{point:?} is not a corner");
    }
    assert_eq!(layout.regions[0].rings[0].len(), 22);
}

#[test]
fn two_kinds_of_one_class_are_two_regions_with_the_border_their_pair_says() {
    let map = TileMap::parse("pa pa ha ha\n pa pa ha ha\n").unwrap();
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.regions.len(), 2);
    assert!(layout
        .chains
        .iter()
        .all(|chain| chain.border == Some(Border::Fence)));
    assert!(!layout.chains.is_empty());
}

#[test]
fn regions_share_their_borders_so_their_areas_add_up_to_the_hexes() {
    let hex_area = 3.0 * 3f64.sqrt() / 2.0 * RADIUS * RADIUS;
    assert!((hex_area - 3f64.sqrt() / 2.0 * SPACING * SPACING).abs() < 1e-6);
    for seed in 1..=12 {
        for map in [mixed(seed), every_kind(seed)] {
            let layout = Layout::new(&map, seed);
            let count = map.hexes().count();
            let total: f64 = layout.regions.iter().map(region_area).sum();
            let wanted = count as f64 * hex_area;
            assert!(
                (total - wanted).abs() / wanted < 0.001,
                "seed {seed}: {total} against {wanted}"
            );
            for region in &layout.regions {
                assert!(
                    region_area(region) > 0.0,
                    "seed {seed}: a region with no area"
                );
            }
            let sixths: usize = layout.regions.iter().map(|region| region.sixth_count).sum();
            assert_eq!(sixths, 6 * count);
        }
    }
}

#[test]
fn the_same_map_and_seed_give_the_same_layout() {
    for map in [mixed(4), every_kind(4)] {
        let first = Layout::new(&map, 9);
        let second = Layout::new(&map, 9);
        assert_eq!(first.regions.len(), second.regions.len());
        for (one, other) in first.regions.iter().zip(&second.regions) {
            assert_eq!(one.rings, other.rings);
        }
        assert_eq!(first.lines.len(), second.lines.len());
        for (one, other) in first.lines.iter().zip(&second.lines) {
            assert_eq!(one.points, other.points);
        }
        assert_eq!(
            first.path.as_ref().map(|path| path.line.clone()),
            second.path.as_ref().map(|path| path.line.clone())
        );
        assert_eq!(first.svg(View::Top), second.svg(View::Top));
        assert_ne!(
            Layout::new(&map, 10)
                .chains
                .iter()
                .map(|chain| chain.line.clone())
                .collect::<Vec<_>>(),
            first
                .chains
                .iter()
                .map(|chain| chain.line.clone())
                .collect::<Vec<_>>()
        );
    }
}
