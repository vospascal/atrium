//! Which lines join: no triangle of links survives, a line runs into open
//! water only at its end, and a ditch that runs up to a canal joins one tile.

use std::collections::BTreeSet;

use super::*;
use crate::kinds::{rules, Role};
use crate::layout::links::Links;

/// The hexes `hex` is linked to, through line hexes and ponds (not open water,
/// which only a line links to).
fn linked_hexes(links: &Links, map: &TileMap, hex: Hex) -> Vec<Hex> {
    let is_pond = |hex: Hex| {
        map.kind_at(hex)
            .is_some_and(|kind| matches!(rules(kind).role, Role::Pool(_)))
    };
    let mut linked = Vec::new();
    for direction in 0..6 {
        let other = hex.neighbour(direction);
        let toward = |from: Hex, to: usize| {
            links
                .get(from)
                .is_some_and(|line_hex| line_hex.links.contains(&to))
        };
        let there = toward(hex, direction);
        let back = toward(other, crate::hex::opposite(direction));
        let joined = match (links.get(hex).is_some(), links.get(other).is_some()) {
            (true, true) => there && back,
            (true, false) => there && is_pond(other),
            (false, true) => back && is_pond(hex),
            (false, false) => false,
        };
        if joined {
            linked.push(other);
        }
    }
    linked
}

/// Every set of three hexes that all touch each other and are all linked.
fn triangles(links: &Links, map: &TileMap) -> Vec<[Hex; 3]> {
    let mut found = Vec::new();
    for (hex, _) in map.hexes() {
        let linked = linked_hexes(links, map, hex);
        for (index, second) in linked.iter().enumerate() {
            for third in &linked[index + 1..] {
                if second.distance(*third) == 1 && linked_hexes(links, map, *second).contains(third)
                {
                    let mut triple = [hex, *second, *third];
                    triple.sort();
                    found.push(triple);
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

#[test]
fn a_ditch_that_runs_up_to_a_row_of_canal_tiles_joins_exactly_one_canal_tile_with_three_links() {
    // Four canal tiles in a row and a ditch that touches the middle two.
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Canal),
        (Hex::new(1, 0), TileKind::Canal),
        (Hex::new(2, 0), TileKind::Canal),
        (Hex::new(3, 0), TileKind::Canal),
        (Hex::new(2, -1), TileKind::Ditch),
    ]);
    for seed in 1..=4 {
        let links = Links::new(&map, seed);
        let ditch = links.get(at[4]).unwrap();
        assert_eq!(ditch.links.len(), 1, "seed {seed}");
        let joined = at[4].neighbour(ditch.links[0]);
        assert_eq!(map.kind_at(joined), Some(TileKind::Canal));
        assert!(at[1..3].contains(&joined), "seed {seed}: {joined:?}");
        assert_eq!(links.get(joined).unwrap().links.len(), 3, "seed {seed}");
        let touched_canals = (0..6)
            .map(|direction| at[4].neighbour(direction))
            .filter(|hex| map.kind_at(*hex) == Some(TileKind::Canal))
            .count();
        assert_eq!(touched_canals, 2, "the ditch touches two canal tiles");
        // The ditch is a narrower line than the canal: the canal passes through that
        // tile as one line and the ditch runs into it, so there are two lines.
        assert_eq!(Layout::new(&map, seed).lines.len(), 2, "seed {seed}");
    }
}

#[test]
fn three_canal_tiles_in_a_triangle_make_one_line_with_two_ends_and_no_ring() {
    let centre = Hex::new(0, 0);
    let (map, at) = surrounded(&[
        (centre, TileKind::Canal),
        (centre.neighbour(0), TileKind::Canal),
        (centre.neighbour(1), TileKind::Canal),
    ]);
    let links = Links::new(&map, 1);
    let counts: Vec<usize> = at
        .iter()
        .map(|hex| links.get(*hex).unwrap().links.len())
        .collect();
    assert_eq!(counts.iter().sum::<usize>(), 4, "two links, counted twice");
    assert_eq!(counts.iter().filter(|count| **count == 1).count(), 2);
    assert_eq!(counts.iter().filter(|count| **count == 2).count(), 1);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 1);
    assert!(!layout.lines[0].closed);
    assert!(triangles(&links, &map).is_empty());
}

#[test]
fn a_clump_of_seven_canal_tiles_has_no_triangle_and_is_still_all_connected() {
    let centre = Hex::new(0, 0);
    let mut special = vec![(centre, TileKind::Canal)];
    special.extend(
        centre
            .neighbours()
            .into_iter()
            .map(|hex| (hex, TileKind::Canal)),
    );
    let (map, at) = surrounded(&special);
    for seed in 1..=6 {
        let links = Links::new(&map, seed);
        assert!(triangles(&links, &map).is_empty(), "seed {seed}");
        // Every hex is reached from the first through links.
        let mut reached = BTreeSet::from([at[0]]);
        let mut frontier = vec![at[0]];
        while let Some(hex) = frontier.pop() {
            for other in linked_hexes(&links, &map, hex) {
                if reached.insert(other) {
                    frontier.push(other);
                }
            }
        }
        assert_eq!(reached.len(), 7, "seed {seed}");
    }
}

#[test]
fn two_ditch_tiles_that_touch_each_other_and_a_pond_join_the_pond_once() {
    let first = Hex::new(0, 0);
    let (map, at) = surrounded(&[
        (first, TileKind::Ditch),
        (first.neighbour(0), TileKind::Ditch),
        (first.neighbour(1), TileKind::Pond),
    ]);
    let links = Links::new(&map, 1);
    assert!(triangles(&links, &map).is_empty());
    let to_pond = [at[0], at[1]]
        .into_iter()
        .filter(|ditch| linked_hexes(&links, &map, *ditch).contains(&at[2]))
        .count();
    assert_eq!(to_pond, 1);
    // The link between the two ditch tiles stays: a link between two lines
    // of one kind is dropped last.
    assert!(linked_hexes(&links, &map, at[0]).contains(&at[1]));
}

#[test]
fn a_ditch_and_a_stream_and_a_pond_that_all_touch_drop_the_link_between_the_two_kinds() {
    let first = Hex::new(0, 0);
    let (map, at) = surrounded(&[
        (first, TileKind::Ditch),
        (first.neighbour(0), TileKind::Stream),
        (first.neighbour(1), TileKind::Pond),
    ]);
    let links = Links::new(&map, 1);
    assert!(triangles(&links, &map).is_empty());
    assert!(!linked_hexes(&links, &map, at[0]).contains(&at[1]));
    assert!(linked_hexes(&links, &map, at[0]).contains(&at[2]));
    assert!(linked_hexes(&links, &map, at[1]).contains(&at[2]));
}

#[test]
fn of_equals_the_link_that_leaves_more_hexes_straight_is_dropped() {
    // A row of four canal tiles with a fifth beside the two middle ones: of the
    // three links of the triangle two are between canal tiles of one kind, so
    // the choice is by straightness. Dropping the link from the fifth to
    // a middle one keeps that middle one running straight; dropping the link
    // between the two middle ones would not leave it straight. The fifth is
    // joined to one middle tile and the row stays whole.
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Canal),
        (Hex::new(1, 0), TileKind::Canal),
        (Hex::new(2, 0), TileKind::Canal),
        (Hex::new(3, 0), TileKind::Canal),
        (Hex::new(2, -1), TileKind::Canal),
    ]);
    let links = Links::new(&map, 1);
    assert!(triangles(&links, &map).is_empty());
    for pair in at[..4].windows(2) {
        assert!(linked_hexes(&links, &map, pair[0]).contains(&pair[1]));
    }
    assert_eq!(linked_hexes(&links, &map, at[4]).len(), 1);
}

#[test]
fn a_canal_along_a_lake_has_no_link_to_it_except_at_its_ends() {
    let map = TileMap::parse("pa pa pa pa pa pa\n cn cn cn cn cn cn\nla la la la la la\n").unwrap();
    let links = Links::new(&map, 1);
    let canals = hexes_of(&map, TileKind::Canal);
    assert_eq!(canals.len(), 6);
    let mut lake_links = 0;
    for (index, canal) in canals.iter().enumerate() {
        let line_hex = links.get(*canal).unwrap();
        let to_lake = line_hex
            .links
            .iter()
            .filter(|direction| map.kind_at(canal.neighbour(**direction)) == Some(TileKind::Lake))
            .count();
        if index != 0 && index != canals.len() - 1 {
            assert_eq!(to_lake, 0, "canal tile {index}");
            assert_eq!(line_hex.links.len(), 2, "canal tile {index}");
        }
        lake_links += to_lake;
    }
    assert!(lake_links <= 2, "{lake_links} links to the lake");
}

#[test]
fn a_stream_tile_between_two_lakes_links_to_both() {
    let map = TileMap::parse("la st la\n").unwrap();
    let links = Links::new(&map, 1);
    let stream = hexes_of(&map, TileKind::Stream)[0];
    assert_eq!(links.get(stream).unwrap().links, [0, 3]);
    assert!(links.get(stream).unwrap().tails.is_empty());
}

#[test]
fn a_water_line_with_no_link_takes_the_first_open_water_and_then_the_one_most_opposite() {
    // A lake to the east, a sea to the west and another lake to the north-east:
    // the first in direction order is the east one, then the most opposite to it.
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Ditch),
        (Hex::new(1, 0), TileKind::Lake),
        (Hex::new(1, -1), TileKind::Lake),
        (Hex::new(-1, 0), TileKind::Sea),
    ]);
    let links = Links::new(&map, 1);
    assert_eq!(links.get(at[0]).unwrap().links, [0, 3]);
    // The same ditch with one link already takes only one more, the most
    // opposite: a second ditch to the east, and open water to the north-east,
    // north-west and west.
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Ditch),
        (Hex::new(1, 0), TileKind::Ditch),
        (Hex::new(0, -1), TileKind::Lake),
        (Hex::new(1, -1), TileKind::Lake),
        (Hex::new(-1, 0), TileKind::Lake),
    ]);
    let links = Links::new(&map, 1);
    assert_eq!(links.get(at[0]).unwrap().links, [0, 3]);
}

#[test]
fn a_hex_with_two_links_takes_no_open_water() {
    let map = TileMap::parse("di di di\n la la la\n").unwrap();
    let links = Links::new(&map, 1);
    let middle = hexes_of(&map, TileKind::Ditch)[1];
    assert_eq!(links.get(middle).unwrap().links, [0, 3]);
}

#[test]
fn a_raised_line_never_links_to_open_water_or_a_pond() {
    let map = TileMap::parse("la dk po\n").unwrap();
    let links = Links::new(&map, 1);
    let dike = hexes_of(&map, TileKind::Dike)[0];
    assert!(links.get(dike).unwrap().links.is_empty());
}

#[test]
fn no_three_hexes_that_touch_each_other_are_all_linked_in_arranged_maps() {
    let picks = [
        (TileKind::Pasture, 12),
        (TileKind::Stream, 6),
        (TileKind::Ditch, 8),
        (TileKind::Canal, 8),
        (TileKind::Dike, 5),
        (TileKind::Pond, 3),
        (TileKind::Lake, 3),
    ];
    for seed in 0..30 {
        let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
        let links = Links::new(&map, seed);
        assert!(triangles(&links, &map).is_empty(), "seed {seed}:\n{map}");
    }
}

#[test]
fn no_three_hexes_that_touch_each_other_are_all_linked_in_maps_packed_with_lines() {
    // Arranged maps lay lines as chains and seldom have three that touch, so
    // fill a block of hexes with lines, ponds and lakes at random.
    let kinds = [
        TileKind::Stream,
        TileKind::Ditch,
        TileKind::Canal,
        TileKind::Dike,
        TileKind::Pond,
        TileKind::Lake,
        TileKind::Pasture,
    ];
    let mut touching = 0;
    for seed in 0..30 {
        let mut random = crate::random::Random::new(seed);
        let hexes = crate::hex::spiral(24)
            .into_iter()
            .map(|hex| (hex, Tile::plain(kinds[random.below(kinds.len())])))
            .collect();
        let map = TileMap::from_tiles(hexes);
        let links = Links::new(&map, seed);
        assert!(triangles(&links, &map).is_empty(), "seed {seed}:\n{map}");
        touching += map
            .hexes()
            .filter(|(hex, kind)| {
                matches!(rules(*kind).role, Role::Line(_))
                    && (0..6).any(|direction| {
                        [hex.neighbour(direction), hex.neighbour(direction + 1)]
                            .iter()
                            .all(|other| {
                                map.kind_at(*other)
                                    .is_some_and(|kind| matches!(rules(kind).role, Role::Line(_)))
                            })
                    })
            })
            .count();
    }
    assert!(
        touching > 100,
        "only {touching} line hexes have two line neighbours that touch"
    );
}
