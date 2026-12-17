//! The ways a person drew: each is a path of the layout with its own width, bridged where it
//! crosses a water line, gated where it crosses a fence or a hedge, and the generated path may
//! be erased.

use super::*;
use crate::kinds::{rules, Role};
use crate::layout::path::Crossing;
use crate::meet::Border;
use crate::place::Place;
use crate::{Way, WayKind};

fn centre(row: i32, column: i32) -> (f64, f64) {
    Place::new(row, column).centre()
}

fn drawn(kind: WayKind, points: &[(f64, f64)]) -> Way {
    Way::new(kind, points).expect("a way")
}

fn map_with(text: &str, ways: &[Way]) -> TileMap {
    ways.iter().fold(TileMap::parse(text).unwrap(), |map, way| {
        map.with_way(way.clone()).expect("a way that fits the map")
    })
}

fn bridges(path: &Path) -> Vec<&Crossing> {
    path.crossings
        .iter()
        .filter(|crossing| matches!(crossing.kind, CrossingKind::Bridge { .. }))
        .collect()
}

fn gates(path: &Path) -> Vec<&Crossing> {
    path.crossings
        .iter()
        .filter(|crossing| crossing.kind == CrossingKind::Gate)
        .collect()
}

const DITCH: &str = "pa pa di pa pa\n pa pa di pa pa\npa pa di pa pa\n pa pa di pa pa\n";

#[test]
fn a_way_across_a_ditch_has_a_bridge_where_it_crosses_the_line() {
    let Role::Line(ditch) = rules(TileKind::Ditch).role else {
        panic!("a ditch is a line")
    };
    let ditch_width = ditch.width;
    let way = drawn(WayKind::Footpath, &[centre(1, 0), centre(1, 4)]);
    for seed in 1..=3 {
        let layout = Layout::new(&map_with(DITCH, std::slice::from_ref(&way)), seed);
        let path = layout
            .paths
            .iter()
            .find(|path| path.line == way.line())
            .expect("the way is a path of the layout");
        let found = bridges(path);
        assert_eq!(found.len(), 1, "seed {seed}");
        let bridge = found[0];
        assert_eq!(
            bridge.kind,
            CrossingKind::Bridge { width: ditch_width },
            "seed {seed}"
        );
        // On the way and on the ditch, running along the way.
        assert!(bridge.point.distance_to_line(&path.line, false) < 1e-6);
        assert!(layout.lines.iter().any(|line| {
            line.kind == TileKind::Ditch
                && bridge.point.distance_to_line(&line.points, line.closed) < 1e-6
        }));
        assert!((bridge.direction.x - 1.0).abs() < 1e-9 && bridge.direction.y.abs() < 1e-9);
        assert!(gates(path).is_empty(), "seed {seed}");
    }
}

#[test]
fn a_way_through_a_fence_or_a_hedge_has_a_gate_in_it() {
    for (text, border) in [
        ("pa pa pa ha ha ha\n pa pa pa ha ha ha\n", Border::Fence),
        ("pa pa pa wo wo wo\n pa pa pa wo wo wo\n", Border::Hedge),
    ] {
        let way = drawn(WayKind::Track, &[centre(1, 0), centre(1, 5)]);
        let layout = Layout::new(&map_with(text, std::slice::from_ref(&way)), 1);
        assert!(
            layout
                .chains
                .iter()
                .any(|chain| chain.border == Some(border)),
            "{border:?}"
        );
        let path = layout
            .paths
            .iter()
            .find(|path| path.line == way.line())
            .expect("the way is a path of the layout");
        let found = gates(path);
        assert_eq!(found.len(), 1, "{border:?}");
        let gate = found[0];
        assert!(gate.point.distance_to_line(&path.line, false) < 1e-6);
        assert!(layout.chains.iter().any(|chain| {
            chain.border == Some(border)
                && gate.point.distance_to_line(&chain.line, chain.closed) < 1e-6
        }));
        assert!(bridges(path).is_empty());
    }
}

#[test]
fn a_way_that_stays_in_one_ground_has_no_gate_and_no_bridge() {
    let way = drawn(WayKind::Footpath, &[centre(0, 0), centre(0, 1)]);
    let layout = Layout::new(
        &map_with("pa pa pa\n pa pa pa\n", std::slice::from_ref(&way)),
        1,
    );
    let path = layout.paths.last().unwrap();
    assert_eq!(path.line, way.line());
    assert!(path.crossings.is_empty());
}

#[test]
fn every_way_is_a_path_with_its_own_width_its_own_line_and_the_hexes_it_goes_through() {
    let footpath = drawn(
        WayKind::Footpath,
        &[centre(0, 0), centre(0, 2), centre(1, 2)],
    );
    let track = drawn(WayKind::Track, &[centre(2, 0), centre(2, 2)]);
    let map = map_with(
        "pa pa pa\n pa pa pa\npa pa pa\n",
        &[footpath.clone(), track.clone()],
    );
    let layout = Layout::new(&map, 1);
    let generated = Layout::new(
        &TileMap::parse("pa pa pa\n pa pa pa\npa pa pa\n").unwrap(),
        1,
    );
    // The generated path first, as it was, then the ways in the order drawn.
    assert_eq!(layout.paths.len(), generated.paths.len() + 2);
    let generated_count = generated.paths.len();
    for (path, before) in layout.paths.iter().zip(&generated.paths) {
        assert_eq!(path.line, before.line);
        assert_eq!(path.width(), 1.4);
    }
    let [first, second] = &layout.paths[generated_count..] else {
        panic!("two ways")
    };
    assert_eq!((first.width(), second.width()), (1.4, 3.0));
    // The line is the way's points, as given: no warp.
    assert_eq!(first.line, footpath.line());
    assert_eq!(second.line, track.line());
    // The hexes are those the line passes through, in order, from the first to the last.
    let hex = |row: i32, column: i32| Place::new(row, column).hex();
    assert_eq!(first.hexes.first(), Some(&hex(0, 0)));
    assert_eq!(first.hexes.last(), Some(&hex(1, 2)));
    assert!(first.hexes.contains(&hex(0, 1)));
    assert!(first
        .hexes
        .windows(2)
        .all(|pair| pair[0].distance(pair[1]) == 1));
    assert_eq!(second.hexes, [hex(2, 0), hex(2, 1), hex(2, 2)]);
}

#[test]
fn a_map_without_the_generated_path_has_none_and_keeps_its_ways() {
    let text = "pa pa pa pa pa\n pa pa pa pa pa\npa pa pa pa pa\n pa pa pa pa pa\n";
    let with = Layout::new(&TileMap::parse(text).unwrap(), 1);
    assert_eq!(with.paths.len(), 1);
    let erased = TileMap::parse(text).unwrap().without_generated_path();
    assert!(Layout::new(&erased, 1).paths.is_empty());
    let way = drawn(WayKind::Footpath, &[centre(1, 0), centre(1, 3)]);
    let layout = Layout::new(&erased.with_way(way.clone()).unwrap(), 1);
    assert_eq!(layout.paths.len(), 1);
    assert_eq!(layout.paths[0].line, way.line());
    assert!(
        layout.summary().contains("path: yes"),
        "{}",
        layout.summary()
    );
    assert!(Layout::new(&erased, 1).summary().contains("path: no"));
}

#[test]
fn a_map_with_a_way_changes_nothing_that_is_not_the_way_or_what_keeps_off_it() {
    // The regions, lines and borders do not know the ways.
    let text = "pa pa pa pa pa\n pa he pa pa pa\npa pa di pa pa\n pa pa pa pa pa\n";
    let plain = Layout::new(&TileMap::parse(text).unwrap(), 1);
    let way = drawn(WayKind::Track, &[centre(0, 0), centre(3, 4)]);
    let drawn_on = Layout::new(&map_with(text, &[way]), 1);
    assert_eq!(plain.paths[0].line, drawn_on.paths[0].line);
    assert_eq!(plain.regions.len(), drawn_on.regions.len());
    assert_eq!(plain.lines.len(), drawn_on.lines.len());
    assert_eq!(plain.chains.len(), drawn_on.chains.len());
}

#[test]
fn trees_keep_off_every_way_by_its_own_width() {
    let text = "wo wo wo wo wo\n wo wo wo wo wo\nwo wo wo wo wo\n wo wo wo wo wo\n";
    let map = TileMap::parse(text).unwrap();
    let (west, north) = centre(1, 0);
    let (east, _) = centre(1, 4);
    let track = drawn(WayKind::Track, &[(west, north), (east, north)]);
    let line = track.line();
    let near = |layout: &Layout, reach: f64| {
        layout
            .trees
            .iter()
            .filter(|tree| tree.point.distance_to_line(&line, false) <= reach)
            .count()
    };
    let before = Layout::new(&map, 1);
    // The wood stands at the track's place, to the very edge: a test that finds no trees
    // there would find nothing in the layout with the way either.
    assert!(
        near(&before, 3.0) > 0,
        "no trees near the place of the track"
    );
    let after = Layout::new(&map.with_way(track).unwrap(), 1);
    // A tree keeps 2.5 m or more from the edge of a footpath, and a track's edge is 0.8 m nearer
    // its line than a footpath's.
    assert_eq!(near(&after, 2.5 + 0.8 - 1e-6), 0);
    assert!(after.trees.len() < before.trees.len());
}

#[test]
fn the_drawing_draws_a_footpath_across_its_width_and_a_track_as_two_ruts_edges_under_the_fills() {
    use crate::svg::PATH_FILL;
    let text = "pa pa pa pa\n pa pa pa pa\n";
    let track = drawn(WayKind::Track, &[centre(0, 0), centre(0, 3)]);
    let footpath = drawn(WayKind::Footpath, &[centre(1, 0), centre(1, 3)]);
    let layout = Layout::new(
        &map_with(text, &[track, footpath]).without_generated_path(),
        1,
    );
    let svg = layout.map_svg(View::Top);
    // A footpath's edge is its width and 0.35 m each side; a track is two ruts of 0.5 m with an edge
    // of 0.12 m each side, and nothing of 3 m.
    let count = |needle: &str| svg.matches(needle).count();
    assert_eq!(count("stroke-width=\"0.74\""), 2, "the two ruts' edges");
    assert_eq!(
        count(&format!("stroke=\"{PATH_FILL}\" stroke-width=\"0.50\"")),
        2
    );
    assert_eq!(
        count("stroke-width=\"3.00\""),
        0,
        "no band of the track's whole width"
    );
    let positions: Vec<usize> = [
        "stroke-width=\"0.74\"".to_owned(),
        "stroke-width=\"2.10\"".to_owned(),
        format!("stroke=\"{PATH_FILL}\" stroke-width=\"0.50\""),
        format!("stroke=\"{PATH_FILL}\" stroke-width=\"1.40\""),
    ]
    .iter()
    .map(|needle| svg.find(needle).unwrap_or_else(|| panic!("no {needle}")))
    .collect();
    assert!(
        positions[0] < positions[1] && positions[1] < positions[2] && positions[2] < positions[3]
    );
}

/// The drifts of heather, marram and dune grass keep off the water and the wrong ground and not off a path,
/// so a layout of the same ground with another way takes them from the one before and lays none: held here
/// against the drifts of the layout made whole, on a start map that has all three, with a way through its
/// heath.
#[test]
fn a_way_lays_no_drifts_again_and_the_drifts_are_those_of_the_layout_made_whole() {
    use crate::drift::Plant;
    let started = crate::fixtures::started_layouts()
        .iter()
        .find(|started| (started.columns, started.rows, started.seed) == (30, 26, 1))
        .expect("a start map of the fixtures");
    let map = &started.map;
    for plant in [Plant::Heather, Plant::Marram, Plant::DuneGrass] {
        assert!(
            started
                .layout
                .drifts
                .iter()
                .any(|drift| drift.plant() == plant),
            "the start map has no {plant:?}"
        );
    }
    // a footpath from a tile of heath to the tile east of it, the first there is that the map takes
    let with_way = (0..26)
        .flat_map(|row| (0..29).map(move |column| (row, column)))
        .filter(|(row, column)| map.kind(Place::new(*row, *column)) == Some(TileKind::Heath))
        .find_map(|(row, column)| {
            let way = drawn(
                WayKind::Footpath,
                &[centre(row, column), centre(row, column + 1)],
            );
            map.with_way(way).ok()
        })
        .expect("a way through the heath");
    let mut kept = Some(Layout::new(map, 1).kept());
    let (after, steps) = Layout::timed_after(&with_way, 1, kept.as_mut());
    let steps = steps.to_string();
    assert!(
        steps.contains("trees") && !steps.contains("heather") && !steps.contains("marram"),
        "{steps}"
    );
    assert!(after.drifts == Layout::new(&with_way, 1).drifts);
}

/// A track that reaches a field of crop gives the whole field its tramlines, and a way through it cuts
/// it in two with a headland each: the grounds of a piece of that field change though the way is drawn
/// nowhere near it. (Taken from the pieces before because the drawing gave the piece the same, such a
/// piece kept the tramlines the field had before the way.)
#[test]
fn a_way_by_a_field_of_crop_changes_the_tramlines_of_pieces_it_does_not_reach() {
    let row = |indent: &str| format!("{indent}{}\n", ["cr"; 14].join(" "));
    let text: String = (0..14)
        .map(|index| row(if index % 2 == 0 { "" } else { " " }))
        .collect();
    let track = drawn(WayKind::Track, &[centre(1, 0), centre(1, 13)]);
    let across = drawn(WayKind::Footpath, &[centre(0, 6), centre(13, 6)]);
    let maps = [
        map_with(&text, &[]).without_generated_path(),
        map_with(&text, std::slice::from_ref(&track)).without_generated_path(),
        map_with(&text, &[track.clone(), across]).without_generated_path(),
        map_with(&text, &[track]).without_generated_path(),
        map_with(&text, &[]).without_generated_path(),
    ];
    let (mut kept, mut earlier) = (None, None::<crate::svg::Pieces>);
    let (mut taken, mut changed_unreached) = (0, 0);
    for (index, map) in maps.iter().enumerate() {
        let (after, _) = Layout::timed_after(map, 2, kept.as_mut());
        let (pieces, _) = after.pieces_timed_after(kept.as_ref(), earlier.as_ref());
        if let Some(differing) = super::kept::difference(&pieces, &Layout::new(map, 2).pieces()) {
            panic!(
                "map {index}: cut after the pieces before, {differing} from the piece cut whole"
            );
        }
        if let Some(earlier) = &earlier {
            taken += pieces.taken;
            // a piece drawn as it was whose grounds are not what they were
            changed_unreached += pieces
                .fingerprints()
                .filter(|(piece, _)| {
                    earlier.svg(*piece) == pieces.svg(*piece)
                        && earlier.grounds(*piece) != pieces.grounds(*piece)
                })
                .count();
        }
        kept = Some(after.kept());
        earlier = Some(pieces);
    }
    assert!(taken > 0, "no piece was taken, so nothing was shown");
    assert!(
        changed_unreached > 0,
        "no piece drawn the same had other grounds: the maps do not show the case"
    );
}

#[test]
fn a_layout_made_after_one_of_the_same_ground_with_other_ways_is_the_layout_made_whole() {
    use crate::svg::Pieces;
    use std::collections::BTreeMap;
    // everything a piece holds, by piece
    let all_of = |pieces: &Pieces| {
        pieces
            .fingerprints()
            .map(|(piece, print)| {
                let svg = pieces.svg(piece).map(str::to_owned);
                // as text: a height outside the map is NaN, which is not equal to itself
                let heights = format!("{:?}", pieces.heights(piece));
                let grounds = format!("{:?}", pieces.grounds(piece));
                let water = format!("{:?}", pieces.water(piece));
                (piece, (print, svg, heights, grounds, water))
            })
            .collect::<BTreeMap<_, _>>()
    };
    let text = "pa pa wo pa pa\n pa bo di pa pa\npa pa di wo pa\n pa pa di pa pa\n";
    let first = drawn(WayKind::Footpath, &[centre(0, 0), centre(0, 4)]);
    let second = drawn(WayKind::Track, &[centre(3, 0), centre(1, 4)]);
    let joining = drawn(WayKind::Footpath, &[centre(0, 4), centre(3, 4)]);
    let without = TileMap::parse(text).unwrap();
    let maps = [
        without.clone(),
        map_with(text, std::slice::from_ref(&first)),
        map_with(text, &[first.clone(), second.clone()]),
        map_with(text, &[first.clone(), second.clone(), joining]),
        map_with(text, &[second]),
        // not only its ways: the next is made whole, and so is the one after it
        map_with(text, std::slice::from_ref(&first)).without_generated_path(),
        map_with(text, &[]).without_generated_path(),
    ];
    let (mut kept, mut earlier) = (None, None::<Pieces>);
    let (mut reused, mut taken) = (0, Vec::new());
    for (index, map) in maps.iter().enumerate() {
        let (after, steps) = Layout::timed_after(map, 3, kept.as_mut());
        if !steps.to_string().contains("chains") {
            reused += 1;
        }
        let whole = Layout::new(map, 3);
        assert!(
            (after.map_svg(View::Top), after.summary())
                == (whole.map_svg(View::Top), whole.summary()),
            "map {index}: the layout after the one before is not the layout made whole"
        );
        let (pieces, _) = after.pieces_timed_after(kept.as_ref(), earlier.as_ref());
        taken.push((pieces.taken, pieces.fingerprints().count()));
        let pieces_whole = whole.pieces();
        let (cut, cut_whole) = (all_of(&pieces), all_of(&pieces_whole));
        assert_eq!(
            cut.keys().collect::<Vec<_>>(),
            cut_whole.keys().collect::<Vec<_>>()
        );
        for (piece, held) in &cut {
            assert!(
                *held == cut_whole[piece],
                "map {index}: the piece at column {}, row {} cut after the pieces before is not the one cut whole",
                piece.column(),
                piece.row()
            );
        }
        kept = Some(after.kept());
        earlier = Some(pieces);
    }
    // the four maps after the first differ from the one before only in their ways; the last but
    // one erases the generated path, and the last's ground is that one's
    assert_eq!(reused, 5);
    // the pieces a way does not reach are taken from the pieces before and the others written (a
    // way may reach all six of this small map), also after a map laid out whole: a piece takes its
    // text when the drawing gives it the same, on whatever ground
    for (index, (taken, all)) in taken.iter().enumerate() {
        match index {
            0 => assert_eq!(*taken, 0, "the first map has no pieces before it"),
            _ => assert!(taken < all, "map {index}: {taken} of {all} taken"),
        }
    }
    let taken_in_all: usize = taken.iter().map(|(taken, _)| taken).sum();
    assert!(taken_in_all >= 6, "{taken:?}");
    // another seed is another layout
    let (other, steps) = Layout::timed_after(&maps[0], 4, kept.as_mut());
    assert!(steps.to_string().contains("chains"));
    assert!(other.map_svg(View::Top) == Layout::new(&maps[0], 4).map_svg(View::Top));
}
