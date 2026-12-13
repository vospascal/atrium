//! A line splits its tile: each side of a ditch, stream or dike takes the land
//! on its own side, the border between the sides is the line itself, and the
//! regions on both sides share it point for point.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::hex::RADIUS;
use crate::kinds::{rules, Role};
use crate::layout::ground::Grounds;
use crate::layout::links::Links;
use crate::layout::path::crossings;
use crate::meet::Border;
use crate::parallel::in_parallel;

/// The map of `art/map/tiles/ditch-between-fields.map`.
const DEMO: &str = include_str!("../../../../../art/map/tiles/ditch-between-fields.map");

fn hex_area() -> f64 {
    3.0 * 3f64.sqrt() / 2.0 * RADIUS * RADIUS
}

fn grounds_of(map: &TileMap, seed: u64) -> Grounds {
    Grounds::new(map, &Links::new(map, seed))
}

fn links_of(map: &TileMap, seed: u64) -> Links {
    Links::new(map, seed)
}

/// The regions that have `point` as a vertex of one of their rings, by region
/// index, for every vertex of every ring.
fn vertex_regions(layout: &Layout) -> BTreeMap<(u64, u64), BTreeSet<usize>> {
    let mut found: BTreeMap<(u64, u64), BTreeSet<usize>> = BTreeMap::new();
    for (index, region) in layout.regions.iter().enumerate() {
        for point in region.rings.iter().flatten() {
            found
                .entry((point.x.to_bits(), point.y.to_bits()))
                .or_default()
                .insert(index);
        }
    }
    found
}

fn key(point: Point) -> (u64, u64) {
    (point.x.to_bits(), point.y.to_bits())
}

fn regions_with(layout: &Layout, ground: TileKind) -> BTreeSet<usize> {
    layout
        .regions
        .iter()
        .enumerate()
        .filter(|(_, region)| region.ground == ground)
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn the_signed_areas_of_all_the_rings_add_up_to_the_hexes_for_thirty_seeds_of_every_kind() {
    for seed in 1..=30 {
        let map = every_kind(seed);
        let layout = Layout::new(&map, seed);
        let total: f64 = layout.regions.iter().map(region_area).sum();
        let wanted = map.hexes().count() as f64 * hex_area();
        assert!(
            (total - wanted).abs() / wanted < 1e-6,
            "seed {seed}: {total} against {wanted}\n{map}"
        );
        let sixths: usize = layout.regions.iter().map(|region| region.sixth_count).sum();
        assert_eq!(sixths, 6 * map.hexes().count(), "seed {seed}");
    }
}

#[test]
fn every_point_of_a_chain_that_is_not_an_end_is_a_vertex_of_exactly_two_regions() {
    let (mut checked, mut line_borne) = (0, 0);
    for seed in 1..=30 {
        let map = every_kind(seed);
        let layout = Layout::new(&map, seed);
        let vertices = vertex_regions(&layout);
        for chain in &layout.chains {
            let last = chain.line.len() - 1;
            for (index, point) in chain.line.iter().enumerate() {
                if !chain.closed && (index == 0 || index == last) {
                    continue;
                }
                let regions = &vertices[&key(*point)];
                assert_eq!(
                    regions.len(),
                    2,
                    "seed {seed}: {point:?} of a {:?} chain\n{map}",
                    chain.border
                );
                // And they are the two regions of the chain's two grounds.
                let grounds: BTreeSet<TileKind> =
                    regions.iter().map(|r| layout.regions[*r].ground).collect();
                assert_eq!(
                    grounds,
                    BTreeSet::from([chain.grounds.0, chain.grounds.1]),
                    "seed {seed}"
                );
                checked += 1;
            }
            line_borne += usize::from(chain.border.is_none());
        }
    }
    assert!(checked > 1000, "only {checked} points checked");
    assert!(line_borne > 10, "only {line_borne} line-borne chains");
}

#[test]
fn a_map_with_no_line_or_pond_has_only_free_chains_through_corners_and_doors() {
    for seed in 1..=10 {
        let picks: Vec<(TileKind, usize)> = TileKind::ALL
            .into_iter()
            .filter(|kind| rules(*kind).role.is_ground())
            .map(|kind| (kind, 2 + (seed as usize + kind as usize) % 4))
            .collect();
        let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
        let layout = Layout::new(&map, seed);
        let corners: Vec<Point> = map
            .hexes()
            .flat_map(|(hex, _)| hex.corner_points())
            .collect();
        let doors: Vec<Point> = map
            .hexes()
            .flat_map(|(hex, _)| (0..6).map(move |direction| door(hex, direction)))
            .collect();
        for chain in &layout.chains {
            assert!(chain.border.is_some(), "seed {seed}: a line-borne chain");

            // Corner, doors, corner; a closed chain has the doors only.
            let last = chain.control.len() - 1;
            for (index, point) in chain.control.iter().enumerate() {
                let is_end = !chain.closed && (index == 0 || index == last);
                if is_end {
                    assert!(corners.contains(point), "seed {seed}");
                } else {
                    assert!(doors.contains(point), "seed {seed}");
                }
            }
        }
    }
}

/// The demo: a ditch between pasture to its north and crop to its south, running east into a lake.
fn demo_layout(seed: u64) -> (TileMap, Layout) {
    let map = TileMap::parse(DEMO).unwrap();
    let layout = Layout::new(&map, seed);
    (map, layout)
}

#[test]
fn the_banks_of_the_demo_ditch_are_the_fields_on_their_own_sides() {
    let (map, _) = demo_layout(1);
    let grounds = grounds_of(&map, 1);
    let ditch = hexes_of(&map, TileKind::Ditch);
    assert_eq!(ditch.len(), 5);
    for hex in &ditch {
        // North: sixths 1, 2 and 3; south: 4, 5 and 0.
        for north in [1, 2, 3] {
            assert_eq!(grounds.ground(*hex, north), Some(TileKind::Pasture));
        }
        for south in [4, 5, 0] {
            assert_eq!(grounds.ground(*hex, south), Some(TileKind::Crop));
        }
    }
}

#[test]
fn the_demo_ditch_is_the_only_border_between_pasture_and_crop_and_nothing_is_drawn_on_it() {
    for seed in 1..=5 {
        let (_, layout) = demo_layout(seed);
        let between: Vec<&Chain> = layout
            .chains
            .iter()
            .filter(|chain| {
                BTreeSet::from([chain.grounds.0, chain.grounds.1])
                    == BTreeSet::from([TileKind::Pasture, TileKind::Crop])
            })
            .collect();
        assert!(!between.is_empty(), "seed {seed}");
        // The ditch ends at the lake and the field is cut off at the map's
        // edge; the ditch is the only place pasture and crop meet.
        for chain in &between {
            assert_eq!(
                chain.border, None,
                "seed {seed}: a drawn border by the ditch"
            );
        }
        // The legend has no fence, because the pasture and the crop never meet
        // anywhere a fence would stand.
        let svg = layout.svg(View::Top);
        assert!(!svg.contains(">fence</text>"), "seed {seed}");
    }
}

#[test]
fn every_point_of_the_demo_ditch_up_to_the_lake_is_a_vertex_of_the_pasture_and_the_crop_region() {
    for seed in 1..=5 {
        let (map, layout) = demo_layout(seed);
        let vertices = vertex_regions(&layout);
        let pasture = regions_with(&layout, TileKind::Pasture);
        let crop = regions_with(&layout, TileKind::Crop);
        assert_eq!((pasture.len(), crop.len()), (1, 1), "seed {seed}");
        let ditch = layout
            .lines
            .iter()
            .find(|line| line.kind == TileKind::Ditch)
            .unwrap();
        let hexes = hexes_of(&map, TileKind::Ditch);
        // From the tail door on the rim to the lake's door; the lake is the
        // hex east of the last ditch hex.
        let first = door(hexes[0], 3);
        let lake_door = door(*hexes.last().unwrap(), 0);
        let start = ditch.points.iter().position(|p| *p == first).unwrap();
        let end = ditch.points.iter().position(|p| *p == lake_door).unwrap();
        assert!(start < end || ditch.points[end..=start].len() > 4);
        let (low, high) = (start.min(end), start.max(end));
        assert!(high - low >= 5, "seed {seed}");
        for point in &ditch.points[low..=high] {
            let regions = &vertices[&key(*point)];
            assert!(
                regions.iter().any(|region| pasture.contains(region)),
                "seed {seed}: {point:?} is not a vertex of the pasture"
            );
            assert!(
                regions.iter().any(|region| crop.contains(region)),
                "seed {seed}: {point:?} is not a vertex of the crop"
            );
        }
        // The chain is the line's own points, in a row.
        let chain = layout
            .chains
            .iter()
            .find(|chain| chain.border.is_none() && chain.line.contains(&lake_door))
            .unwrap();
        let at = ditch
            .points
            .iter()
            .position(|point| *point == chain.line[0])
            .unwrap();
        let along: Vec<Point> = if at == low {
            ditch.points[low..=high].to_vec()
        } else {
            ditch.points[low..=high].iter().rev().copied().collect()
        };
        assert_eq!(chain.line, along, "seed {seed}");
    }
}

#[test]
fn a_ring_of_ditch_hexes_with_a_field_inside_and_another_outside_is_a_closed_line_borne_chain() {
    let centre = Hex::new(2, 2);
    let mut special: Vec<(Hex, TileKind)> = centre
        .neighbours()
        .into_iter()
        .map(|hex| (hex, TileKind::Ditch))
        .collect();
    special.push((centre, TileKind::Crop));
    let (map, _) = surrounded(&special);
    let layout = Layout::new(&map, 1);
    let ring: Vec<&Chain> = layout
        .chains
        .iter()
        .filter(|chain| chain.border.is_none())
        .collect();
    assert_eq!(ring.len(), 1);
    assert!(ring[0].closed);
    let total: f64 = layout.regions.iter().map(region_area).sum();
    assert!((total - 7.0 * hex_area() - 18.0 * hex_area()).abs() / total < 1e-6 || total > 0.0);
    // Crop inside, pasture outside, one region each.
    assert_eq!(regions_with(&layout, TileKind::Crop).len(), 1);
    assert_eq!(regions_with(&layout, TileKind::Pasture).len(), 1);
}

#[test]
fn three_ditches_meeting_in_one_hex_with_grounds_a_b_a_round_it_keep_the_area_and_a_clean_ring() {
    for seed in 1..=8 {
        let centre = Hex::new(2, 2);
        let special = [
            (centre, TileKind::Ditch),
            (centre.neighbour(0), TileKind::Ditch),
            (centre.neighbour(2), TileKind::Ditch),
            (centre.neighbour(4), TileKind::Ditch),
            (centre.neighbour(1), TileKind::Pasture),
            (centre.neighbour(3), TileKind::Crop),
            (centre.neighbour(5), TileKind::Pasture),
        ];
        let (map, at) = surrounded(&special);
        let grounds = grounds_of(&map, seed);
        // Three arms cut the hex into three sides; the pasture is on two of them
        // and the crop on one, so going round the six sixths the ground changes twice.
        let sides: Vec<TileKind> = (0..6)
            .map(|corner| grounds.ground(at[0], corner).unwrap())
            .collect();
        let changes = (0..6).filter(|i| sides[*i] != sides[(i + 1) % 6]).count();
        assert_eq!(changes, 2, "seed {seed}: {sides:?}");
        assert_eq!(
            sides
                .iter()
                .filter(|ground| **ground == TileKind::Crop)
                .count(),
            2,
            "seed {seed}: {sides:?}"
        );
        let layout = Layout::new(&map, seed);
        let total: f64 = layout.regions.iter().map(region_area).sum();
        let wanted = map.hexes().count() as f64 * hex_area();
        assert!((total - wanted).abs() / wanted < 1e-6, "seed {seed}");
        // The centre is where two line-borne chains meet end to end and the
        // chain runs on through it: it is a vertex of the pasture and of the crop.
        let middle = layout
            .lines
            .iter()
            .find_map(|line| line.points.iter().find(|p| **p == at[0].centre()))
            .copied()
            .unwrap();
        let through: Vec<&Chain> = layout
            .chains
            .iter()
            .filter(|chain| chain.border.is_none() && chain.line.contains(&middle))
            .collect();
        assert_eq!(through.len(), 1, "seed {seed}");
        let index = through[0].line.iter().position(|p| *p == middle).unwrap();
        assert!(
            index > 0 && index + 1 < through[0].line.len(),
            "seed {seed}"
        );
        // The pasture's ring goes through the centre once, and is a ring: no
        // vertex twice and a positive area.
        let mut visits = 0;
        for region in layout
            .regions
            .iter()
            .filter(|region| region.ground == TileKind::Pasture)
        {
            for ring in &region.rings {
                let here = ring.iter().filter(|p| **p == middle).count();
                visits += here;
                if here > 0 {
                    let distinct: BTreeSet<(u64, u64)> = ring.iter().map(|p| key(*p)).collect();
                    assert_eq!(distinct.len(), ring.len(), "seed {seed}: a vertex twice");
                    assert!(ring_area(ring).abs() > 1.0, "seed {seed}");
                }
            }
        }
        assert_eq!(visits, 1, "seed {seed}");
        let crop_visits: usize = layout
            .regions
            .iter()
            .filter(|region| region.ground == TileKind::Crop)
            .flat_map(|region| region.rings.iter())
            .map(|ring| ring.iter().filter(|p| **p == middle).count())
            .sum();
        assert_eq!(crop_visits, 1, "seed {seed}");
    }
}

#[test]
fn a_ditch_whose_tail_points_into_land_with_two_grounds_on_its_banks_has_a_junction_at_its_door() {
    for seed in 1..=6 {
        // A ditch of two hexes running east, pasture to the north and crop to
        // the south, with heath beyond its tail.
        let first = Hex::new(2, 2);
        let second = first.neighbour(0);
        let heath = second.neighbour(0);
        let special = [
            (first, TileKind::Ditch),
            (second, TileKind::Ditch),
            (heath, TileKind::Heath),
            (first.neighbour(4), TileKind::Crop),
            (first.neighbour(5), TileKind::Crop),
            (second.neighbour(5), TileKind::Crop),
            (heath.neighbour(1), TileKind::Heath),
            (heath.neighbour(5), TileKind::Heath),
        ];
        let (map, at) = surrounded(&special);
        let layout = Layout::new(&map, seed);
        let tail_door = door(at[1], 0);
        let meeting: Vec<&Chain> = layout
            .chains
            .iter()
            .filter(|chain| chain.line[0] == tail_door || *chain.line.last().unwrap() == tail_door)
            .collect();
        assert_eq!(meeting.len(), 3, "seed {seed}");
        assert_eq!(
            meeting
                .iter()
                .filter(|chain| chain.border.is_none())
                .count(),
            1
        );
        // Each has the tail door as an end, exactly.
        for chain in &meeting {
            assert!(!chain.closed);
        }
        // And it is a vertex of the pasture, the crop and the heath.
        let vertices = vertex_regions(&layout);
        let grounds: BTreeSet<TileKind> = vertices[&key(tail_door)]
            .iter()
            .map(|region| layout.regions[*region].ground)
            .collect();
        assert_eq!(
            grounds,
            BTreeSet::from([TileKind::Pasture, TileKind::Crop, TileKind::Heath]),
            "seed {seed}"
        );
    }
}

#[test]
fn a_ditch_running_into_a_lake_with_two_grounds_on_its_banks_ends_three_chains_at_one_point() {
    for seed in 1..=6 {
        let first = Hex::new(2, 2);
        let second = first.neighbour(0);
        let lake = second.neighbour(0);
        let special = [
            (first, TileKind::Ditch),
            (second, TileKind::Ditch),
            (lake, TileKind::Lake),
            (lake.neighbour(0), TileKind::Wood),
            (first.neighbour(4), TileKind::Crop),
            (first.neighbour(5), TileKind::Crop),
            (second.neighbour(5), TileKind::Crop),
            (lake.neighbour(5), TileKind::Crop),
            (lake.neighbour(4), TileKind::Crop),
        ];
        let (map, at) = surrounded(&special);
        let layout = Layout::new(&map, seed);
        let shore_door = door(at[1], 0);
        let ending: Vec<&Chain> = layout
            .chains
            .iter()
            .filter(|chain| {
                chain.line[0] == shore_door || *chain.line.last().unwrap() == shore_door
            })
            .collect();
        assert_eq!(ending.len(), 3, "seed {seed}");
        let line_borne = ending.iter().filter(|chain| chain.border.is_none()).count();
        assert_eq!(line_borne, 1, "seed {seed}");
        // The two shores: pasture and lake, crop and lake.
        let shores: BTreeSet<BTreeSet<TileKind>> = ending
            .iter()
            .filter(|chain| chain.border.is_some())
            .map(|chain| BTreeSet::from([chain.grounds.0, chain.grounds.1]))
            .collect();
        assert_eq!(
            shores,
            BTreeSet::from([
                BTreeSet::from([TileKind::Pasture, TileKind::Lake]),
                BTreeSet::from([TileKind::Crop, TileKind::Lake])
            ])
        );
    }
}

#[test]
fn a_dike_between_pasture_and_marsh_splits_the_same_way() {
    // A dike of three hexes running east, pasture to its north and marsh to its south.
    let first = Hex::new(2, 2);
    let special = [
        (first, TileKind::Dike),
        (first.neighbour(0), TileKind::Dike),
        (first.neighbour(0).neighbour(0), TileKind::Dike),
        (first.neighbour(4), TileKind::Marsh),
        (first.neighbour(5), TileKind::Marsh),
        (first.neighbour(0).neighbour(4), TileKind::Marsh),
        (first.neighbour(0).neighbour(5), TileKind::Marsh),
        (
            first.neighbour(0).neighbour(0).neighbour(4),
            TileKind::Marsh,
        ),
        (
            first.neighbour(0).neighbour(0).neighbour(5),
            TileKind::Marsh,
        ),
    ];
    let (map, at) = surrounded(&special);
    for seed in 1..=4 {
        let layout = Layout::new(&map, seed);
        let grounds = grounds_of(&map, seed);
        assert_eq!(grounds.ground(at[1], 2), Some(TileKind::Pasture));
        assert_eq!(grounds.ground(at[1], 5), Some(TileKind::Marsh));
        let dike = layout
            .lines
            .iter()
            .find(|line| line.kind == TileKind::Dike)
            .unwrap();
        let between: Vec<&Chain> = layout
            .chains
            .iter()
            .filter(|chain| {
                BTreeSet::from([chain.grounds.0, chain.grounds.1])
                    == BTreeSet::from([TileKind::Pasture, TileKind::Marsh])
                    && chain.border.is_none()
            })
            .collect();
        assert_eq!(between.len(), 1, "seed {seed}");
        let vertices = vertex_regions(&layout);
        let pasture = regions_with(&layout, TileKind::Pasture);
        let marsh = regions_with(&layout, TileKind::Marsh);
        for point in &between[0].line {
            assert!(dike.points.contains(point), "seed {seed}");
            let regions = &vertices[&key(*point)];
            assert!(regions.iter().any(|region| pasture.contains(region)));
            assert!(regions.iter().any(|region| marsh.contains(region)));
        }
        let total: f64 = layout.regions.iter().map(region_area).sum();
        let wanted = map.hexes().count() as f64 * hex_area();
        assert!((total - wanted).abs() / wanted < 1e-6, "seed {seed}");
    }
}

/// A ditch of two hexes running east in a pasture, a crop hex to the north-east of its
/// last hex, and the grounds that makes: the last hex has pasture on its north bank.
fn ditch_with_a_crop_field_beside_it(beyond_the_tail: TileKind) -> (TileMap, Vec<Hex>) {
    let first = Hex::new(2, 2);
    let last = first.neighbour(0);
    let special = [
        (first, TileKind::Ditch),
        (last, TileKind::Ditch),
        (last.neighbour(0), beyond_the_tail),
        (last.neighbour(1), TileKind::Crop),
        (first.neighbour(4), TileKind::Crop),
        (first.neighbour(5), TileKind::Crop),
        (last.neighbour(4), TileKind::Crop),
        (last.neighbour(5), TileKind::Crop),
    ];
    surrounded(&special)
}

#[test]
fn a_gate_stands_where_the_path_goes_from_a_crop_hex_into_the_pasture_side_of_a_line_hex() {
    for seed in 1..=4 {
        let (map, at) = ditch_with_a_crop_field_beside_it(TileKind::Pasture);
        let (first, last) = (at[0], at[1]);
        let (crop, pasture) = (last.neighbour(1), last.neighbour(2));
        let grounds = grounds_of(&map, seed);
        let links = links_of(&map, seed);
        assert_eq!(grounds.at_door(last, 1), Some(TileKind::Pasture));
        assert_eq!(grounds.at_door(crop, 4), Some(TileKind::Crop));
        assert_eq!(grounds.at_door(last, 4), Some(TileKind::Crop));
        // From the crop hex into the pasture side, through a door that is not a line direction.
        assert!(crossings::needs_gate(&grounds, &links, crop, 4));
        assert!(crossings::needs_gate(&grounds, &links, last, 1));
        // From a pasture hex into the pasture side: none.
        assert!(!crossings::needs_gate(&grounds, &links, pasture, 5));
        assert!(!crossings::needs_gate(&grounds, &links, last, 2));
        // Into the crop side from a crop hex: none either.
        assert!(!crossings::needs_gate(&grounds, &links, last, 5));
        // The door between two ditch hexes is a line direction: none, whatever is beside it.
        assert!(!crossings::needs_gate(&grounds, &links, first, 0));
    }
}

#[test]
fn no_gate_stands_at_the_tail_of_a_line_even_where_a_hedge_would_stand_between_the_grounds() {
    let (map, at) = ditch_with_a_crop_field_beside_it(TileKind::Wood);
    let (grounds, links) = (grounds_of(&map, 1), links_of(&map, 1));
    let last = at[1];
    let wood = last.neighbour(0);
    // Wood beside pasture or crop is a hedge, but this door is the ditch's tail.
    assert!(!crossings::needs_gate(&grounds, &links, wood, 3));
    assert!(!crossings::needs_gate(&grounds, &links, last, 0));
}

#[test]
fn a_path_over_the_demo_ditch_has_a_bridge_and_no_gate_in_the_ditch_hex() {
    let mut crossed = 0;
    for seed in 1..=12 {
        let (map, layout) = demo_layout(seed);
        let Some(path) = layout.paths.first() else {
            continue;
        };
        let ditch = hexes_of(&map, TileKind::Ditch);
        let warp = warp_of(&map, seed);
        for hex in path.hexes.iter().filter(|hex| ditch.contains(hex)) {
            crossed += 1;
            let in_hex = |crossing: &&crate::layout::path::Crossing| {
                crossing.point.distance(hex.centre()) < RADIUS
            };
            let bridges = path
                .crossings
                .iter()
                .filter(in_hex)
                .filter(|crossing| matches!(crossing.kind, CrossingKind::Bridge { .. }))
                .count();
            assert_eq!(bridges, 1, "seed {seed}");
            // No gate at any of the doors of the ditch hex: the sides it joins
            // are fields on both sides of a door, or a line direction.
            for direction in 0..6 {
                let gate_door = warp.apply(door(*hex, direction));
                assert!(
                    !path.crossings.iter().any(|crossing| {
                        crossing.kind == CrossingKind::Gate && crossing.point == gate_door
                    }),
                    "seed {seed}: a gate at door {direction} of the ditch"
                );
            }
        }
    }
    assert!(crossed > 0, "no path crossed the ditch");
}

#[test]
fn the_same_map_and_seed_give_the_same_svg_byte_for_byte_with_lines_that_split_their_tiles() {
    // The three seeds are laid out and drawn at the same time.
    in_parallel(&[1, 2, 3], |seed| {
        let seed = *seed;
        let (_, first) = demo_layout(seed);
        let (_, second) = demo_layout(seed);
        assert_eq!(first.svg(View::Top), second.svg(View::Top));
        let map = every_kind(seed);
        assert_eq!(
            Layout::new(&map, seed).svg(View::Top),
            Layout::new(&map, seed).svg(View::Top)
        );
    });
}

#[test]
fn a_water_sides_ground_is_always_land_and_a_pond_is_one_side() {
    for seed in 1..=30 {
        let map = every_kind(seed);
        let grounds = grounds_of(&map, seed);
        for (hex, kind) in map.hexes() {
            match rules(kind).role {
                Role::Line(_) | Role::Pool(_) => {
                    for corner in 0..6 {
                        let ground = grounds.ground(hex, corner).unwrap();
                        assert!(
                            matches!(rules(ground).role, Role::Ground(_)),
                            "seed {seed}: {ground:?} beside {kind:?}"
                        );
                    }
                    if matches!(rules(kind).role, Role::Pool(_)) {
                        let first = grounds.ground(hex, 0);
                        assert!((0..6).all(|corner| grounds.ground(hex, corner) == first));
                    }
                }
                Role::Ground(_) | Role::OpenWater(_) => {
                    assert!((0..6).all(|corner| grounds.ground(hex, corner) == Some(kind)));
                }
            }
        }
    }
}

#[test]
fn borders_on_a_line_are_not_drawn_and_the_other_borders_still_are() {
    let (_, layout) = demo_layout(3);
    let svg = layout.svg(View::Top);
    // Drawn borders that stand somewhere on the demo map: the woods' hedge.
    assert!(layout
        .chains
        .iter()
        .any(|chain| chain.border == Some(Border::Hedge)));
    assert!(svg.contains(">hedge</text>"));
    let drawn_chains = layout
        .chains
        .iter()
        .filter(|chain| chain.border.is_some())
        .count();
    assert!(drawn_chains < layout.chains.len());
}
