//! Lines: what a hex of a line kind links to, how the lines are chained, and
//! where they end.

use super::*;
use crate::hex::opposite;
use crate::meet::Border;

fn lines_of(layout: &Layout, kind: TileKind) -> Vec<&Line> {
    layout
        .lines
        .iter()
        .filter(|line| line.kind == kind)
        .collect()
}

/// The first and the last point of a line's control points.
fn control_ends(line: &Line) -> [Point; 2] {
    [line.control[0], *line.control.last().unwrap()]
}

fn is_among(point: Point, candidates: &[Point]) -> bool {
    candidates
        .iter()
        .any(|candidate| candidate.distance(point) < 1e-9)
}

#[test]
fn three_collinear_ditch_hexes_are_one_dead_straight_line_through_raw_doors() {
    let row: Vec<(Hex, TileKind)> = (0..3).map(|q| (Hex::new(q, 0), TileKind::Ditch)).collect();
    let (map, at) = surrounded(&row);
    let layout = Layout::new(&map, 3);
    assert_eq!(layout.lines.len(), 1);
    let line = &layout.lines[0];
    assert!(line.straight);
    assert!(!line.closed);
    assert_eq!(line.width, 2.0);
    // Tail door, two doors between the hexes, tail door: no centres.
    assert_eq!(line.points.len(), 4);
    let (first, last) = (line.points[0], line.points[3]);
    for point in &line.points {
        let cross = (*point - first).x * (last - first).y - (*point - first).y * (last - first).x;
        assert!(cross.abs() < 1e-9, "{cross}");
    }
    let wanted = [door(at[0], 0), door(at[1], 0)];
    for interior in &line.points[1..3] {
        assert!(is_among(*interior, &wanted), "{interior:?}");
    }
    assert!(is_among(first, &[door(at[0], 3), door(at[2], 0)]));
    // A straight line is not warped: the raw points are the points.
    assert_eq!(line.points, line.control);
}

#[test]
fn a_collinear_run_along_any_axis_is_straight() {
    for direction in 0..3 {
        let mut row = vec![(Hex::new(0, 0), TileKind::Canal)];
        for step in 1..4 {
            let mut hex = Hex::new(0, 0);
            for _ in 0..step {
                hex = hex.neighbour(direction);
            }
            row.push((hex, TileKind::Canal));
        }
        let layout = Layout::new(&surrounded(&row).0, 1);
        assert_eq!(layout.lines.len(), 1, "direction {direction}");
        let points = &layout.lines[0].points;
        let (first, last) = (points[0], *points.last().unwrap());
        for point in points {
            let cross =
                (*point - first).x * (last - first).y - (*point - first).y * (last - first).x;
            assert!(cross.abs() < 1e-9, "direction {direction}: {cross}");
        }
    }
}

#[test]
fn a_ditch_that_turns_by_sixty_degrees_keeps_the_centre_of_the_hex_where_it_turns() {
    // Three hexes that touch each other: one link of the triangle goes, and the
    // middle hex of what is left has its two doors next to each other.
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Ditch),
        (Hex::new(1, 0), TileKind::Ditch),
        (Hex::new(0, 1), TileKind::Ditch),
    ]);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 1);
    let links = crate::layout::links::Links::new(&map, 1);
    let middle = at
        .iter()
        .find(|hex| links.get(**hex).unwrap().links.len() == 2)
        .unwrap();
    let points = &layout.lines[0].points;
    assert!(points.contains(&middle.centre()));
    for hex in at.iter().filter(|hex| *hex != middle) {
        assert!(!points.contains(&hex.centre()));
    }
}

#[test]
fn a_ditch_that_turns_by_a_hundred_and_twenty_degrees_is_cut_from_door_to_door() {
    // In the middle hex the line comes in by the west door and leaves by the
    // south-east one, two doors on: no centre, a corner cut from door to door.
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Ditch),
        (Hex::new(1, 0), TileKind::Ditch),
        (Hex::new(1, 1), TileKind::Ditch),
    ]);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 1);
    let points = &layout.lines[0].points;
    for hex in &at {
        assert!(!points.contains(&hex.centre()));
    }
    assert!(points.contains(&door(at[1], 3)));
    assert!(points.contains(&door(at[1], 5)));
    // The two doors are neighbours in the polyline: nothing lies between them.
    let first = points
        .iter()
        .position(|point| *point == door(at[1], 3))
        .unwrap();
    let second = points
        .iter()
        .position(|point| *point == door(at[1], 5))
        .unwrap();
    assert_eq!(first.abs_diff(second), 1);
}

#[test]
fn a_ditch_next_to_a_lake_runs_four_and_a_half_metres_past_the_shore_door() {
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Ditch),
        (Hex::new(1, 0), TileKind::Lake),
    ]);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 1);
    let line = &layout.lines[0];
    let shore = door(at[0], 0);
    let beyond = shore + Point::new(4.5, 0.0);
    let ends = [line.points[0], *line.points.last().unwrap()];
    assert!(is_among(beyond, &ends), "{ends:?} against {beyond:?}");
    // The other end is the tail, the opposite door, unadjusted.
    assert!(is_among(door(at[0], 3), &ends));
    // The control points stop at the door itself, and the door is a vertex of
    // the polyline, the one before the overrun.
    assert!(is_among(shore, &control_ends(line)));
    let last = line.points.len() - 1;
    let (door_at, overrun_at) = if line.points[0].distance(beyond) < 1e-9 {
        (1, 0)
    } else {
        (last - 1, last)
    };
    assert!(line.points[door_at].distance(shore) < 1e-9);
    assert!(line.points[overrun_at].distance(beyond) < 1e-9);
}

#[test]
fn a_ditch_between_a_lake_and_a_sea_runs_four_and_a_half_metres_into_each() {
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Ditch),
        (Hex::new(1, 0), TileKind::Lake),
        (Hex::new(-1, 0), TileKind::Sea),
    ]);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 1);
    let ends = [
        layout.lines[0].points[0],
        *layout.lines[0].points.last().unwrap(),
    ];
    assert!(is_among(door(at[0], 0) + Point::new(4.5, 0.0), &ends));
    assert!(is_among(door(at[0], 3) - Point::new(4.5, 0.0), &ends));
}

#[test]
fn a_ditch_meeting_a_canal_runs_on_into_it_and_ends_on_the_canals_line() {
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Ditch),
        (Hex::new(1, 0), TileKind::Canal),
    ]);
    for seed in 1..=6 {
        let layout = Layout::new(&map, seed);
        assert_eq!(layout.lines.len(), 2, "seed {seed}");
        let ditch = lines_of(&layout, TileKind::Ditch)[0];
        let canal = lines_of(&layout, TileKind::Canal)[0];
        assert_eq!(ditch.width, 2.0);
        assert_eq!(canal.width, 8.0);
        // The ditch goes on from the shared door, straight on, to the canal's
        // line, and the canal has a vertex where it ends.
        let shared = door(at[0], 0);
        assert!(ditch.points.contains(&shared), "seed {seed}");
        let end = if ditch.points[0].distance(shared) < 1e-9 {
            ditch.points[1]
        } else {
            ditch.points[ditch.points.len() - 2]
        };
        let end = [ditch.points[0], *ditch.points.last().unwrap()]
            .into_iter()
            .find(|point| point.distance(at[1].centre()) < 20.0 && point.distance(shared) > 1.0)
            .unwrap_or(end);
        assert!(canal.points.contains(&end), "seed {seed}: {end:?}");
        assert!(end.distance(shared) > 1.0, "seed {seed}");
        // Neither end of the canal is the shared door: the canal passes through its hex.
        for point in [canal.points[0], *canal.points.last().unwrap()] {
            assert!(point.distance(shared) > 1.0, "seed {seed}");
        }
    }
}

#[test]
fn a_ditch_that_runs_into_a_stream_ends_exactly_on_the_streams_line_which_is_still_warped() {
    for seed in 1..=6 {
        let (map, at) = surrounded(&[
            (Hex::new(0, 0), TileKind::Ditch),
            (Hex::new(1, 0), TileKind::Stream),
        ]);
        let layout = Layout::new(&map, seed);
        let ditch = lines_of(&layout, TileKind::Ditch)[0];
        let stream = lines_of(&layout, TileKind::Stream)[0];
        let shared = door(at[0], 0);
        assert!(ditch.points.contains(&shared), "seed {seed}");
        // The end of the ditch that is not its tail is a vertex of the stream, to the bit.
        let end = [ditch.points[0], *ditch.points.last().unwrap()]
            .into_iter()
            .find(|point| point.distance(at[1].centre()) < 20.0 && *point != shared)
            .unwrap_or_else(|| panic!("seed {seed}: the ditch does not run on past the door"));
        assert!(stream.points.contains(&end), "seed {seed}");
        // Away from there the stream is still warped.
        assert!(stream
            .points
            .iter()
            .any(|point| point.distance_to_line(&stream.control, false) > 0.5));
    }
}

#[test]
fn the_warp_moves_no_point_of_any_straight_line() {
    let mut checked = 0;
    for seed in 1..=8 {
        for map in [every_kind(seed), mixed(seed), straight_lines_map(seed)] {
            let warp = warp_of(&map, seed);
            let layout = Layout::new(&map, seed);
            for line in layout.lines.iter().filter(|line| line.straight) {
                for point in &line.points {
                    assert_eq!(warp.apply(*point), *point, "seed {seed}: {point:?}");
                    checked += 1;
                }
                // Between the vertices too.
                for pair in line.points.windows(2) {
                    for step in 1..8 {
                        let point = pair[0] + (pair[1] - pair[0]) * (f64::from(step) / 8.0);
                        assert!(warp.apply(point).distance(point) < 1e-9, "seed {seed}");
                    }
                }
            }
        }
    }
    assert!(checked > 100, "only {checked} points checked");
}

/// Ditches and canals in pasture, some of them meeting a stream, a pond and a lake.
fn straight_lines_map(seed: u64) -> TileMap {
    TileMap::arranged(
        &crate::Picks::new(&[
            (TileKind::Pasture, 10),
            (TileKind::Ditch, 5),
            (TileKind::Canal, 3),
            (TileKind::Stream, 2),
            (TileKind::Pond, 1),
            (TileKind::Lake, 2),
        ]),
        seed,
    )
    .unwrap()
}

#[test]
fn the_warp_grows_from_nothing_on_a_straight_line_to_full_strength_six_metres_away() {
    let row: Vec<(Hex, TileKind)> = (0..3).map(|q| (Hex::new(q, 0), TileKind::Ditch)).collect();
    let (map, at) = surrounded(&row);
    let warp = warp_of(&map, 5);
    let on_line = door(at[1], 0);
    assert_eq!(warp.apply(on_line), on_line);
    // The same noise with no line to hold it still, at the same points: the
    // displacement is the weight times the unheld displacement.
    let free = Warp::new(&map, 5, &[]);
    let mut previous = 0.0;
    for step in 0..=12 {
        let away = on_line + Point::new(0.0, f64::from(step) * 0.5);
        let held = warp.apply(away).distance(away);
        let loose = free.apply(away).distance(away);
        if step >= 12 {
            assert!((held - loose).abs() < 1e-9, "full strength at 6 m");
        }
        assert!(held <= loose + 1e-9);
        // It does not jump about on the way.
        assert!((held - previous).abs() < 0.9, "step {step}");
        previous = held;
    }
}

#[test]
fn a_stream_next_to_a_pond_ends_at_the_pond_centre_and_the_pool_exists() {
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Stream),
        (Hex::new(1, 0), TileKind::Pond),
    ]);
    let layout = Layout::new(&map, 2);
    assert_eq!(layout.ponds.len(), 1);
    assert_eq!(layout.lines.len(), 1);
    let line = &layout.lines[0];
    assert!(!line.straight);
    let pond_centre = at[1].centre();
    assert!(
        is_among(pond_centre, &control_ends(line)),
        "{:?}",
        line.control
    );
    // After the warp the line still ends at the pool's own centre.
    let ends = [line.points[0], *line.points.last().unwrap()];
    assert!(is_among(layout.ponds[0].centre, &ends));
    // The other end is the tail: the opposite door.
    assert!(is_among(door(at[0], 3), &control_ends(line)));
}

#[test]
fn a_ditch_that_runs_to_a_pond_ends_at_the_ponds_centre_exactly_and_the_pond_is_not_moved() {
    for seed in 1..=6 {
        let (map, at) = surrounded(&[
            (Hex::new(0, 0), TileKind::Ditch),
            (Hex::new(1, 0), TileKind::Pond),
        ]);
        let layout = Layout::new(&map, seed);
        let ends = [
            layout.lines[0].points[0],
            *layout.lines[0].points.last().unwrap(),
        ];
        assert_eq!(layout.ponds[0].centre, at[1].centre(), "seed {seed}");
        assert!(ends.contains(&at[1].centre()), "seed {seed}");
        // The outline is still a warped circle round the unmoved centre.
        let nearest = layout.ponds[0]
            .outline
            .iter()
            .map(|point| point.distance(at[1].centre()))
            .fold(f64::INFINITY, f64::min);
        assert!(nearest > 9.0 - 3.0, "seed {seed}: {nearest}");
    }
}

#[test]
fn a_lone_stream_hex_is_one_line_with_two_tails_on_one_axis() {
    for seed in 1..=6 {
        let (map, at) = surrounded(&[(Hex::new(0, 0), TileKind::Stream)]);
        let layout = Layout::new(&map, seed);
        assert_eq!(layout.lines.len(), 1, "seed {seed}");
        let line = &layout.lines[0];
        assert!(!line.closed);
        // Tail door, centre, tail door.
        assert_eq!(line.control.len(), 3);
        assert_eq!(line.control[1], at[0].centre());
        let axis = (0..3)
            .find(|axis| is_among(door(at[0], *axis), &control_ends(line)))
            .unwrap_or_else(|| panic!("seed {seed}: the ends are not doors"));
        let ends = control_ends(line);
        assert!(is_among(door(at[0], axis), &ends));
        assert!(is_among(door(at[0], opposite(axis)), &ends));
    }
}

#[test]
fn the_axis_of_a_lone_line_hex_depends_on_the_hex_and_the_seed_only() {
    let axis = |seed: u64| {
        let (map, at) = surrounded(&[(Hex::new(0, 0), TileKind::Ditch)]);
        let layout = Layout::new(&map, seed);
        let ends = [
            layout.lines[0].points[0],
            *layout.lines[0].points.last().unwrap(),
        ];
        (0..3)
            .find(|axis| is_among(door(at[0], *axis), &ends))
            .unwrap()
    };
    assert_eq!(axis(7), axis(7));
    let axes: std::collections::BTreeSet<usize> = (1..=30).map(axis).collect();
    assert!(axes.len() > 1, "the axis never changes with the seed");
}

#[test]
fn a_stream_with_one_link_runs_on_to_the_opposite_door() {
    // Two stream hexes in a row: each has one link, so each has a tail.
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Stream),
        (Hex::new(1, 0), TileKind::Stream),
    ]);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 1);
    let line = &layout.lines[0];
    // Tail door, centre, door, centre, tail door.
    assert_eq!(line.control.len(), 5);
    let ends = control_ends(line);
    assert!(is_among(door(at[0], 3), &ends));
    assert!(is_among(door(at[1], 0), &ends));
}

#[test]
fn a_tail_on_the_rim_runs_off_the_map_unmoved_by_the_warp() {
    let map = TileMap::parse("st st pa pa\n pa pa pa pa\n").unwrap();
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 1);
    assert!(layout.ponds.is_empty());
    let line = &layout.lines[0];
    let rim_door = door(Hex::new(0, 0), 3);
    // The line's drawn points start or end exactly on the rim door.
    let ends = [line.points[0], *line.points.last().unwrap()];
    assert!(is_among(rim_door, &ends), "{ends:?}");
    assert!(is_among(rim_door, &control_ends(line)));
}

#[test]
fn a_ring_of_stream_hexes_is_one_closed_line() {
    let centre = Hex::new(0, 0);
    let mut special: Vec<(Hex, TileKind)> = centre
        .neighbours()
        .into_iter()
        .map(|hex| (hex, TileKind::Stream))
        .collect();
    special.push((centre, TileKind::Heath));
    let (map, at) = surrounded(&special);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 1);
    assert!(layout.lines[0].closed);
    // The ring turns by 120 degrees in every hex, so it is six doors and no
    // centres: a winding line skips a centre only where it crosses between
    // doors two apart.
    assert_eq!(layout.lines[0].control.len(), 6);
    let centres: Vec<Point> = at.iter().map(|hex| hex.centre()).collect();
    assert!(layout.lines[0]
        .control
        .iter()
        .all(|point| !is_among(*point, &centres)));
    assert!(layout.ponds.is_empty());
}

#[test]
fn a_fork_is_three_lines_that_meet_at_the_centre_of_the_forking_hex() {
    let centre = Hex::new(0, 0);
    let mut special: Vec<(Hex, TileKind)> = [0, 2, 4]
        .into_iter()
        .map(|direction| (centre.neighbour(direction), TileKind::Ditch))
        .collect();
    special.push((centre, TileKind::Ditch));
    let (map, at) = surrounded(&special);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.lines.len(), 3);
    let middle = at[3].centre();
    for line in &layout.lines {
        assert!(is_among(middle, &control_ends(line)));
    }
}

#[test]
fn a_dike_is_a_winding_raised_line_that_links_only_to_dikes() {
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Dike),
        (Hex::new(1, 0), TileKind::Dike),
        (Hex::new(2, 0), TileKind::Ditch),
        (Hex::new(0, 1), TileKind::Stream),
    ]);
    let layout = Layout::new(&map, 1);
    let dikes = lines_of(&layout, TileKind::Dike);
    assert_eq!(dikes.len(), 1);
    assert!(dikes[0].family.is_raised());
    assert!(!dikes[0].straight);
    assert_eq!(dikes[0].width, 4.0);
    // The ditch and the stream do not link to the dike: they have only tails.
    assert_eq!(lines_of(&layout, TileKind::Ditch).len(), 1);
    assert_eq!(lines_of(&layout, TileKind::Stream).len(), 1);
    // A winding line keeps its centres, so a path can lie exactly on a dike.
    assert!(dikes[0].control.contains(&at[0].centre()));
    assert!(dikes[0].control.contains(&at[1].centre()));
}

#[test]
fn a_line_keeps_a_region_whole_because_its_hexes_take_the_banks_ground() {
    let row: Vec<(Hex, TileKind)> = (0..3).map(|q| (Hex::new(q, 0), TileKind::Canal)).collect();
    let layout = Layout::new(&surrounded(&row).0, 1);
    assert_eq!(layout.regions.len(), 1);
    assert_eq!(layout.regions[0].ground, TileKind::Pasture);
    assert!(layout.chains.is_empty());
    assert!(layout
        .chains
        .iter()
        .all(|chain| chain.border != Some(Border::Reeds)));
}
