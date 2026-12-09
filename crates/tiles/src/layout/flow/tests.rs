//! Flow on real layouts: the maps are small and drawn by hand, so which way
//! the water must run is known before the layout is made. The rule itself is
//! tested on bare graphs in `direction`.

use super::graph::{build, Around};
use crate::api::TileMap;
use crate::fixtures::{laid_out_by_seeds, laid_out_seeds};
use crate::hex::Hex;
use crate::kinds::TileKind;
use crate::layout::tests::{every_kind, surrounded};
use crate::layout::{Flow, Layout, Line, Origin};
use crate::point::Point;

/// How close two points are when they are one, in metres.
const SAME: f64 = 0.05;

/// The hexes of a layout, for `around`.
fn hexes_of(layout: &Layout) -> Vec<Hex> {
    layout.hexes.iter().map(|(hex, _)| *hex).collect()
}

fn around<'a>(layout: &'a Layout, hexes: &'a [Hex]) -> Around<'a> {
    Around {
        regions: &layout.regions,
        chains: &layout.chains,
        ponds: &layout.ponds,
        hexes,
    }
}

/// The end of `line` the water runs to.
fn downstream_end(line: &Line) -> Point {
    match line.flow.expect("a water line has a flow") {
        Flow::Forward => *line.points.last().unwrap(),
        Flow::Backward => line.points[0],
    }
}

/// The end of `line` the water comes from.
fn upstream_end(line: &Line) -> Point {
    match line.flow.expect("a water line has a flow") {
        Flow::Forward => line.points[0],
        Flow::Backward => *line.points.last().unwrap(),
    }
}

fn is_on(line: &Line, point: Point) -> bool {
    line.points
        .iter()
        .any(|vertex| vertex.distance(point) <= SAME)
}

fn lines_of(layout: &Layout, kind: TileKind) -> Vec<&Line> {
    layout
        .lines
        .iter()
        .filter(|line| line.kind == kind && line.origin == Origin::Tiles)
        .collect()
}

fn water_indices(layout: &Layout) -> Vec<usize> {
    (0..layout.lines.len())
        .filter(|index| layout.lines[*index].family.is_water())
        .collect()
}

/// Walks downstream from line `start`: to the end the water leaves it by, then
/// onto a line that takes the water on from there, and so on until standing
/// water or the rim. Panics when the water has nowhere to go or goes round in a
/// circle. Returns the place it stopped at.
fn walk_downstream(layout: &Layout, around: &Around, start: usize, label: &str) -> Point {
    let mut visited = vec![start];
    let mut current = start;
    loop {
        let end = downstream_end(&layout.lines[current]);
        if around.at_standing_water(end) {
            return end;
        }
        // A line that has the point on it and does not itself run into it takes the water on.
        let next = layout.lines.iter().enumerate().find(|(index, line)| {
            *index != current
                && line.family.is_water()
                && !line.closed
                && is_on(line, end)
                && downstream_end(line).distance(end) > SAME
        });
        let Some((next, _)) = next else {
            if around.on_rim(end) {
                return end;
            }
            panic!("{label}: the water of line {start} runs into a dead end at {end:?}");
        };
        assert!(
            !visited.contains(&next),
            "{label}: the water of line {start} goes round in a circle through line {next}"
        );
        visited.push(next);
        current = next;
    }
}

fn nearer_to(hex: Hex, near: Point, far: Point) -> bool {
    near.distance(hex.centre()) < far.distance(hex.centre())
}

#[test]
fn a_stream_that_ends_in_a_lake_flows_towards_the_lake() {
    let row: Vec<(Hex, TileKind)> = (0..3)
        .map(|q| (Hex::new(q, 0), TileKind::Stream))
        .chain([(Hex::new(3, 0), TileKind::Lake)])
        .collect();
    let (map, at) = surrounded(&row);
    for seed in 1..=16 {
        let layout = Layout::new(&map, seed);
        let streams = lines_of(&layout, TileKind::Stream);
        assert_eq!(streams.len(), 1, "seed {seed}");
        let stream = streams[0];
        assert!(
            nearer_to(at[3], downstream_end(stream), upstream_end(stream)),
            "seed {seed}: the stream does not run to the lake"
        );
        let hexes = hexes_of(&layout);
        assert!(
            around(&layout, &hexes).at_standing_water(downstream_end(stream)),
            "seed {seed}"
        );
    }
}

#[test]
fn a_ditch_joined_to_a_canal_that_ends_in_a_lake_flows_to_the_canal_and_the_canal_to_the_lake() {
    let (map, at) = surrounded(&[
        (Hex::new(0, 0), TileKind::Canal),
        (Hex::new(1, 0), TileKind::Canal),
        (Hex::new(2, 0), TileKind::Canal),
        (Hex::new(3, 0), TileKind::Lake),
        (Hex::new(1, -1), TileKind::Ditch),
    ]);
    for seed in 1..=16 {
        let layout = Layout::new(&map, seed);
        let hexes = hexes_of(&layout);
        let around = around(&layout, &hexes);
        let canals = lines_of(&layout, TileKind::Canal);
        let ditches = lines_of(&layout, TileKind::Ditch);
        assert_eq!(ditches.len(), 1, "seed {seed}");
        let into = downstream_end(ditches[0]);
        assert!(
            canals.iter().any(|canal| is_on(canal, into)),
            "seed {seed}: the ditch does not run into the canal"
        );
        // Every canal arm runs to the lake or on into another arm.
        for canal in &canals {
            let end = downstream_end(canal);
            let to_lake = nearer_to(at[3], end, upstream_end(canal));
            let on_into_another = canals
                .iter()
                .any(|other| !std::ptr::eq(*other, *canal) && is_on(other, end));
            assert!(
                to_lake || on_into_another,
                "seed {seed}: a canal arm runs away from the lake"
            );
        }
        for index in water_indices(&layout) {
            walk_downstream(&layout, &around, index, &format!("seed {seed}"));
        }
    }
}

#[test]
fn the_creeks_of_a_marsh_beside_the_sea_all_flow_towards_it_branches_too() {
    let middle = Hex::new(0, 0);
    let sea: Vec<Hex> = [0, 1, 5]
        .into_iter()
        .map(|direction| middle.neighbour(direction).neighbour(0))
        .collect();
    let mut special: Vec<(Hex, TileKind)> = std::iter::once(middle)
        .chain(middle.neighbours())
        .map(|hex| (hex, TileKind::Marsh))
        .collect();
    special.extend(sea.iter().map(|hex| (*hex, TileKind::Sea)));
    let (map, _) = surrounded(&special);
    let mut branches_seen = 0;
    let layouts = laid_out_by_seeds("marsh island, sea to the east", 1..=12, |seed| {
        Layout::new(&map, seed)
    });
    for (seed, layout) in (1..).zip(layouts) {
        let hexes = hexes_of(layout);
        let around = around(layout, &hexes);
        let creeks: Vec<usize> = (0..layout.lines.len())
            .filter(|index| layout.lines[*index].origin == Origin::Creek)
            .collect();
        assert!(!creeks.is_empty(), "seed {seed}");
        for index in &creeks {
            let line = &layout.lines[*index];
            assert!(line.flow.is_some(), "seed {seed}");
            walk_downstream(layout, &around, *index, &format!("seed {seed}"));
            // A branch runs out onto another creek's line, not into the sea.
            let end = downstream_end(line);
            if creeks
                .iter()
                .any(|other| other != index && is_on(&layout.lines[*other], end))
            {
                branches_seen += 1;
            }
        }
        assert!(
            creeks
                .iter()
                .any(|index| around.at_standing_water(downstream_end(&layout.lines[*index]))),
            "seed {seed}: no creek runs out into the sea"
        );
    }
    assert!(
        branches_seen > 0,
        "no seed had a creek that runs out onto another creek"
    );
}

#[test]
fn a_ditch_across_the_whole_map_flows_one_way_along_its_whole_length_the_same_for_the_same_seed() {
    let map = TileMap::parse("di di di di di di").unwrap();
    let mut forward = 0;
    let mut backward = 0;
    for seed in 1..=32 {
        let layout = Layout::new(&map, seed);
        let water = water_indices(&layout);
        assert_eq!(
            water.len(),
            1,
            "seed {seed}: one line, so one direction along all of it"
        );
        let flow = layout.lines[water[0]].flow.expect("a flow");
        assert_eq!(
            Layout::new(&map, seed).lines[water[0]].flow,
            Some(flow),
            "seed {seed}"
        );
        match flow {
            Flow::Forward => forward += 1,
            Flow::Backward => backward += 1,
        }
    }
    assert!(
        forward > 0 && backward > 0,
        "the seed decides: {forward} forward, {backward} backward"
    );
}

#[test]
fn a_ditch_that_runs_up_to_a_lake_flows_into_it_whatever_the_seed() {
    let map = TileMap::parse("di di di di la").unwrap();
    for seed in 1..=16 {
        let layout = Layout::new(&map, seed);
        let lake = layout
            .hexes
            .iter()
            .find(|(_, kind)| *kind == TileKind::Lake)
            .unwrap()
            .0;
        let ditch = lines_of(&layout, TileKind::Ditch)[0];
        assert!(
            nearer_to(lake, downstream_end(ditch), upstream_end(ditch)),
            "seed {seed}"
        );
    }
}

#[test]
fn a_clump_of_canals_with_a_lake_has_no_line_that_flows_away_from_the_outlet() {
    let centre = Hex::new(0, 0);
    let mut special = vec![(centre, TileKind::Canal)];
    special.extend(
        centre
            .neighbours()
            .into_iter()
            .take(5)
            .map(|hex| (hex, TileKind::Canal)),
    );
    special.push((centre.neighbour(5), TileKind::Lake));
    let (map, _) = surrounded(&special);
    for seed in 1..=12 {
        let layout = Layout::new(&map, seed);
        let hexes = hexes_of(&layout);
        let around = around(&layout, &hexes);
        let water = water_indices(&layout);
        assert!(!water.is_empty(), "seed {seed}");
        assert!(
            water
                .iter()
                .any(|index| around.at_standing_water(downstream_end(&layout.lines[*index]))),
            "seed {seed}: no canal runs into the lake"
        );
        for index in water {
            walk_downstream(&layout, &around, index, &format!("seed {seed}"));
        }
    }
}

#[test]
fn only_water_lines_have_a_flow() {
    let mut water = 0;
    for seed in 1..=6 {
        let map = every_kind(seed);
        let layout = Layout::new(&map, seed);
        for line in &layout.lines {
            assert_eq!(
                line.flow.is_some(),
                line.family.is_water(),
                "seed {seed}: {:?}",
                line.kind
            );
            water += usize::from(line.family.is_water());
        }
    }
    assert!(water > 0);
}

#[test]
fn the_arms_of_a_junction_are_one_node_of_the_graph() {
    let centre = Hex::new(0, 0);
    let mut special = vec![(centre, TileKind::Canal)];
    special.extend(
        centre
            .neighbours()
            .into_iter()
            .step_by(2)
            .map(|hex| (hex, TileKind::Canal)),
    );
    let (map, _) = surrounded(&special);
    let layout = Layout::new(&map, 1);
    let hexes = hexes_of(&layout);
    let network = build(&layout.lines, &around(&layout, &hexes));
    for (index, line) in layout.lines.iter().enumerate() {
        if line.family.is_water() && !line.closed {
            assert!(network.ends[index].is_some());
        }
    }
    let mut reached = vec![0usize; network.node_count];
    for (first, last) in network.ends.iter().flatten() {
        reached[*first] += 1;
        reached[*last] += 1;
    }
    assert!(reached.iter().any(|count| *count >= 3), "{reached:?}");
}

const POLDERMOLEN: &str = include_str!("../../../../../art/map/tiles/sketches/poldermolen.map");
const BEEKDAL: &str = include_str!("../../../../../art/map/tiles/sketches/beekdal.map");
const KWELDER: &str = include_str!("../../../../../art/map/tiles/sketches/kwelder.map");

/// Where the water of every water line ends up, one place for each line.
fn mouths(layout: &Layout, label: &str) -> Vec<Point> {
    let hexes = hexes_of(layout);
    let around = around(layout, &hexes);
    water_indices(layout)
        .into_iter()
        .map(|index| walk_downstream(layout, &around, index, label))
        .collect()
}

#[test]
fn on_poldermolen_the_canal_runs_one_way_and_the_ditch_runs_into_it() {
    let map = TileMap::parse(POLDERMOLEN).unwrap();
    for seed in 1..=5 {
        let layout = Layout::new(&map, seed);
        let label = format!("seed {seed}");
        let canals = lines_of(&layout, TileKind::Canal);
        // The ditch runs into the canal and the canal passes through: it is one line
        // along the map (east-west) with one way to run, not two parts at a junction.
        assert_eq!(canals.len(), 1, "{label}");
        assert!(
            (canals[0].points[0].y - canals[0].points.last().unwrap().y).abs() < 1e-6,
            "{label}"
        );
        assert!(canals[0].flow.is_some(), "{label}");
        // The ditch ends in the canal: its downstream end is on a canal line, its upstream end is not.
        let ditch = lines_of(&layout, TileKind::Ditch)[0];
        assert!(
            canals
                .iter()
                .any(|canal| is_on(canal, downstream_end(ditch))),
            "{label}"
        );
        assert!(
            !canals.iter().any(|canal| is_on(canal, upstream_end(ditch))),
            "{label}"
        );
        // All of it leaves the map at one place.
        let mouths = mouths(&layout, &label);
        assert!(
            mouths.iter().all(|mouth| mouth.distance(mouths[0]) <= SAME),
            "{label}: {mouths:?}"
        );
    }
}

#[test]
fn on_a_canal_down_a_column_every_ditch_that_runs_into_it_ends_on_it_and_all_the_water_has_one_mouth(
) {
    // The canal zigzags down the column of tiles and passes through the hexes the
    // ditches run into: it has a vertex where each ends, so the network sees them joined.
    let map = TileMap::parse(
        "pa pa pa pa cn pa pa pa\n pa pa pa cn pa pa pa pa\ndi di di di cn di di di\n pa pa pa cn pa pa pa pa\npa pa pa pa cn pa pa pa\n di di di cn di di pa pa\npa pa pa pa cn pa pa pa\n pa pa pa cn pa pa pa pa\n",
    )
    .unwrap();
    for seed in 1..=5 {
        let layout = Layout::new(&map, seed);
        let label = format!("seed {seed}");
        let canals = lines_of(&layout, TileKind::Canal);
        assert_eq!(canals.len(), 1, "{label}");
        let ditches = lines_of(&layout, TileKind::Ditch);
        let joined = ditches
            .iter()
            .filter(|ditch| {
                is_on(canals[0], downstream_end(ditch)) || is_on(canals[0], upstream_end(ditch))
            })
            .count();
        assert_eq!(joined, 4, "{label}");
        // The ditches that meet the canal run into it, and it runs on one way to one mouth.
        for ditch in ditches.iter().filter(|ditch| {
            is_on(canals[0], downstream_end(ditch)) || is_on(canals[0], upstream_end(ditch))
        }) {
            assert!(is_on(canals[0], downstream_end(ditch)), "{label}");
        }
        let mouths = mouths(&layout, &label);
        assert!(
            mouths.iter().all(|mouth| mouth.distance(mouths[0]) <= SAME),
            "{label}: {mouths:?}"
        );
    }
}

#[test]
fn on_poldermolen_the_canal_runs_one_way_for_some_seeds_and_the_other_for_others() {
    let map = TileMap::parse(POLDERMOLEN).unwrap();
    let east = (1..=16)
        .filter(|seed| {
            let layout = Layout::new(&map, *seed);
            let canal = lines_of(&layout, TileKind::Canal)
                .into_iter()
                .find(|canal| canal.points[0].distance(canal.points[canal.points.len() - 1]) > 60.0)
                .unwrap();
            downstream_end(canal).x > upstream_end(canal).x
        })
        .count();
    assert!(east > 0 && east < 16, "{east} of 16 seeds run east");
}

#[test]
fn on_beekdal_the_stream_runs_one_way_from_end_to_end() {
    let map = TileMap::parse(BEEKDAL).unwrap();
    for seed in 1..=6 {
        let layout = Layout::new(&map, seed);
        let streams = lines_of(&layout, TileKind::Stream);
        assert_eq!(streams.len(), 1, "seed {seed}");
        assert!(streams[0].flow.is_some());
        mouths(&layout, &format!("seed {seed}"));
    }
}

#[test]
fn on_kwelder_every_creek_runs_to_the_sea() {
    for (seed, layout) in (1..).zip(laid_out_seeds(KWELDER, 1..=6)) {
        let hexes = hexes_of(layout);
        let around = around(layout, &hexes);
        let creeks: Vec<usize> = (0..layout.lines.len())
            .filter(|index| layout.lines[*index].origin == Origin::Creek)
            .collect();
        assert!(!creeks.is_empty(), "seed {seed}");
        for index in creeks {
            let mouth = walk_downstream(layout, &around, index, &format!("seed {seed}"));
            assert!(
                around.at_standing_water(mouth),
                "seed {seed}: a creek ends at {mouth:?}"
            );
        }
    }
}

#[test]
fn on_twelve_start_maps_every_creek_flows_towards_open_water_and_all_creeks_of_a_tree_to_one_mouth()
{
    let big: Vec<_> = crate::fixtures::started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26))
        .collect();
    assert_eq!(big.len(), 12);
    crate::fixtures::in_parallel(&big, |started| {
        let layout = &started.layout;
        let label = format!("30x26 seed {}", started.seed);
        let hexes = hexes_of(layout);
        let around = around(layout, &hexes);
        let creeks: Vec<usize> = (0..layout.lines.len())
            .filter(|index| layout.lines[*index].origin == Origin::Creek)
            .collect();
        assert!(!creeks.is_empty(), "{label}");
        let mouths: Vec<Point> = creeks
            .iter()
            .map(|index| walk_downstream(layout, &around, *index, &label))
            .collect();
        for mouth in &mouths {
            assert!(
                around.at_standing_water(*mouth),
                "{label}: a creek ends at {mouth:?}"
            );
        }
        // Creeks that share an end are one tree and run to the same mouth.
        for (first, one) in creeks.iter().enumerate() {
            for (second, other) in creeks.iter().enumerate().skip(first + 1) {
                let (line, beside) = (&layout.lines[*one], &layout.lines[*other]);
                let ends = |line: &Line| [line.points[0], *line.points.last().unwrap()];
                let joined = ends(line).iter().any(|end| {
                    ends(beside)
                        .iter()
                        .any(|other_end| end.distance(*other_end) <= SAME)
                });
                if joined {
                    assert!(
                        mouths[first].distance(mouths[second]) <= SAME,
                        "{label}: two creeks of one tree run to different mouths"
                    );
                }
            }
        }
    });
}

#[test]
fn a_network_that_touches_no_standing_water_has_exactly_one_mouth_whatever_the_map() {
    for seed in 1..=4 {
        for text in [POLDERMOLEN, BEEKDAL, "di di di di di di\n"] {
            let layout = Layout::new(&TileMap::parse(text).unwrap(), seed);
            let mouths = mouths(&layout, &format!("seed {seed}"));
            assert!(
                mouths.iter().all(|mouth| mouth.distance(mouths[0]) <= SAME),
                "seed {seed}"
            );
        }
    }
}
