//! Inland water runs to the sea, on the start maps (which have one, in the west): from every
//! line the water is followed to where it ends, and every line is checked against the sea's
//! distance along the water, worked out here from the graph by another way (Dijkstra) than the one
//! the decision is made by (relaxation).

use std::collections::BTreeSet;

use super::direction::Network;
use super::graph::{build, Around};
use crate::fixtures::{started_layouts, StartedLayout};
use crate::kinds::{rules, LineFamily, Role};
use crate::layout::{Flow, Layout, Line};
use crate::point::Point;

/// How close a point is to a ring, or a shore, to be on it, in metres.
const TOUCH: f64 = 0.5;

fn hexes_of(layout: &Layout) -> Vec<crate::hex::Hex> {
    layout.hexes.iter().map(|(hex, _)| *hex).collect()
}

/// The start maps that have a sea.
fn with_a_sea() -> Vec<&'static StartedLayout> {
    started_layouts()
        .iter()
        .filter(|started| layout_has_sea(&started.layout))
        .collect()
}

fn is_sea(ground: crate::kinds::TileKind) -> bool {
    matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea)
}

fn layout_has_sea(layout: &Layout) -> bool {
    layout.regions.iter().any(|region| is_sea(region.ground))
}

/// How far `point` is from the sea as the crow flies.
fn crow_to_sea(layout: &Layout, point: Point) -> f64 {
    layout
        .regions
        .iter()
        .filter(|region| is_sea(region.ground))
        .flat_map(|region| &region.rings)
        .map(|ring| point.distance_to_line(ring, true))
        .fold(f64::INFINITY, f64::min)
}

/// The shortest way along the water from every node to the sea, in metres, infinity where there is
/// none, by Dijkstra's algorithm over the lines' segments and the crossings of the lakes.
fn distances_to_the_sea(network: &Network) -> Vec<f64> {
    let mut distance = vec![f64::INFINITY; network.node_count];
    let mut settled = vec![false; network.node_count];
    for (node, at_sea) in network.at_sea.iter().enumerate() {
        if *at_sea {
            distance[node] = 0.0;
        }
    }
    loop {
        let Some(next) = (0..network.node_count)
            .filter(|node| !settled[*node] && distance[*node].is_finite())
            .min_by(|one, other| distance[*one].total_cmp(&distance[*other]))
        else {
            return distance;
        };
        settled[next] = true;
        for way in network.segments.iter().chain(&network.crossings) {
            for (from, to) in [(way.from, way.to), (way.to, way.from)] {
                if from == next && distance[next] + way.length < distance[to] {
                    distance[to] = distance[next] + way.length;
                }
            }
        }
    }
}

/// Where the water of line `start` ends up: along the lines, through the lakes and the ponds on
/// the way (a lake with a mouth ends at the sea), until it is in the sea or has nowhere to go.
/// `true` when it is in the sea.
fn reaches_the_sea(layout: &Layout, start: usize, label: &str) -> bool {
    let mut visited = BTreeSet::from([start]);
    let mut current = start;
    loop {
        let end = match layout.lines[current].flow.expect("a water line has a flow") {
            Flow::Forward => *layout.lines[current].points.last().unwrap(),
            Flow::Backward => layout.lines[current].points[0],
        };
        // The body of standing water the line ends in, if it does.
        let lake = layout.regions.iter().find(|region| {
            matches!(rules(region.ground).role, Role::OpenWater(_))
                && (end.inside(&region.rings)
                    || region
                        .rings
                        .iter()
                        .any(|ring| end.distance_to_line(ring, true) <= TOUCH))
        });
        let held_by = |point: Point| -> bool {
            match lake {
                Some(region) => {
                    point.inside(&region.rings)
                        || region
                            .rings
                            .iter()
                            .any(|ring| point.distance_to_line(ring, true) <= TOUCH)
                }
                None => layout.ponds.iter().any(|pond| {
                    point.distance_to_line(&pond.outline, true) <= TOUCH
                        || point.inside(std::slice::from_ref(&pond.outline))
                }),
            }
        };
        let in_a_body = lake.is_some() || held_by(end);
        if in_a_body {
            if let Some(region) = lake {
                if is_sea(region.ground) {
                    return true;
                }
                // A lake with a mouth is open to the sea: some chain between it and the sea has
                // points on its ring.
                let mouth = layout.chains.iter().any(|chain| {
                    let (one, other) = chain.grounds;
                    matches!(rules(one).role, Role::OpenWater(_))
                        && matches!(rules(other).role, Role::OpenWater(_))
                        && is_sea(one) != is_sea(other)
                        && region.rings.iter().any(|ring| {
                            chain
                                .line
                                .iter()
                                .any(|point| point.distance_to_line(ring, true) <= 0.01)
                        })
                });
                if mouth {
                    return true;
                }
            }
            // On through a line that leaves the body.
            let leaving = layout.lines.iter().enumerate().find(|(index, line)| {
                !visited.contains(index)
                    && line.family.is_water()
                    && !line.closed
                    && line.flow.is_some_and(|flow| {
                        let upstream = match flow {
                            Flow::Forward => line.points[0],
                            Flow::Backward => *line.points.last().unwrap(),
                        };
                        held_by(upstream)
                    })
            });
            let Some((next, _)) = leaving else {
                return false;
            };
            visited.insert(next);
            current = next;
            continue;
        }
        // A line that has the point on it and does not itself run into it takes the water on.
        let next = layout.lines.iter().enumerate().find(|(index, line)| {
            *index != current
                && line.family.is_water()
                && !line.closed
                && line
                    .points
                    .iter()
                    .any(|vertex| vertex.distance(end) <= 0.05)
                && !downstream_is(line, end)
        });
        let Some((next, _)) = next else {
            return false;
        };
        assert!(
            visited.insert(next),
            "{label}: the water of line {start} goes round in a circle through line {next}"
        );
        current = next;
    }
}

fn downstream_is(line: &Line, point: Point) -> bool {
    let end = match line.flow.unwrap() {
        Flow::Forward => *line.points.last().unwrap(),
        Flow::Backward => line.points[0],
    };
    end.distance(point) <= 0.05
}

#[test]
fn on_every_start_map_with_a_sea_the_water_of_a_system_that_reaches_it_runs_to_it() {
    let maps = with_a_sea();
    assert!(maps.len() >= 6, "{} start maps have a sea", maps.len());
    let mut reached = 0;
    for started in maps {
        let layout = &started.layout;
        let hexes = hexes_of(layout);
        let around = Around {
            regions: &layout.regions,
            chains: &layout.chains,
            ponds: &layout.ponds,
            hexes: &hexes,
        };
        let network = build(&layout.lines, &around);
        let to_the_sea = distances_to_the_sea(&network);
        let label = format!("{}x{} seed {}", started.columns, started.rows, started.seed);
        for (index, line) in layout.lines.iter().enumerate() {
            let Some((first, last)) = network.ends.get(index).copied().flatten() else {
                continue;
            };
            if !to_the_sea[first].is_finite() || !to_the_sea[last].is_finite() {
                continue;
            }
            // Joined to the sea: the water runs to the end of the line nearer to it along the water,
            // and a line at the sea's own distance at both ends may go either way.
            let (up, down) = match line.flow.unwrap() {
                Flow::Forward => (first, last),
                Flow::Backward => (last, first),
            };
            assert!(
                to_the_sea[down] <= to_the_sea[up] + 1e-6,
                "{label}: line {index} ({:?}) runs from {:.1} m to {:.1} m from the sea",
                line.kind,
                to_the_sea[up],
                to_the_sea[down]
            );
            // And following the water from it, it gets there: no dead end, no circle, no junction
            // with nothing leaving it.
            assert!(
                reaches_the_sea(layout, index, &label),
                "{label}: the water of line {index} ({:?}) does not reach the sea",
                line.kind
            );
            reached += 1;
        }
    }
    assert!(
        reached > 100,
        "{reached} lines joined to a sea were checked"
    );
}

#[test]
fn a_ditch_that_touches_nothing_on_a_map_with_a_sea_runs_to_the_end_nearer_the_sea() {
    // On the start map 30 by 26 at seed 1 four ditches lie in the polders joined to nothing, with
    // no rim end and no water at either end. Which end the water runs to was a pick from the
    // seed; one of them (the second) ran away from the sea, east, and now runs west.
    let started = started_layouts()
        .iter()
        .find(|started| (started.columns, started.rows, started.seed) == (30, 26, 1))
        .expect("the start map");
    let layout = &started.layout;
    let hexes = hexes_of(layout);
    let around = Around {
        regions: &layout.regions,
        chains: &layout.chains,
        ponds: &layout.ponds,
        hexes: &hexes,
    };
    let network = build(&layout.lines, &around);
    let to_the_sea = distances_to_the_sea(&network);
    let touching = |node: usize| {
        network
            .segments
            .iter()
            .filter(|segment| segment.from == node || segment.to == node)
            .count()
    };
    let mut alone = 0;
    for (index, line) in layout.lines.iter().enumerate() {
        let (Some((first, last)), LineFamily::Water(_)) =
            (network.ends.get(index).copied().flatten(), line.family)
        else {
            continue;
        };
        let bare = |node: usize| {
            !network.on_rim[node] && !network.at_standing_water[node] && touching(node) == 1
        };
        if to_the_sea[first].is_finite() || !bare(first) || !bare(last) {
            continue;
        }
        alone += 1;
        let (upstream, downstream) = match line.flow.unwrap() {
            Flow::Forward => (line.points[0], *line.points.last().unwrap()),
            Flow::Backward => (*line.points.last().unwrap(), line.points[0]),
        };
        assert!(
            crow_to_sea(layout, downstream) < crow_to_sea(layout, upstream),
            "line {index} ({:?}) runs away from the sea",
            line.kind
        );
    }
    assert!(alone >= 3, "{alone} lines lie alone");
}

#[test]
fn a_map_with_no_sea_is_decided_as_it_always_was_the_network_has_no_sea_in_it() {
    // The lakes of the two demo maps without a sea are in the network, and nothing in it is at a sea or
    // has a distance to one.
    for text in [
        "pa pa pa pa pa wo wo\n pa pa pa pa pa la wo\ndi di di di di la la\n cr cr cr cr cr la he\ncr cr cr cr cr he he\n",
        "wo wo wo wo wo\n wo wo la pa pa\npa st la la cr\n he he pa cr cr\nhe he he cr cr\n",
    ] {
        let map = crate::api::TileMap::parse(text).unwrap();
        let layout = Layout::new(&map, 1);
        let hexes = hexes_of(&layout);
        let around = Around {
            regions: &layout.regions,
            chains: &layout.chains,
            ponds: &layout.ponds,
            hexes: &hexes,
        };
        let network = build(&layout.lines, &around);
        assert!(network.at_sea.iter().all(|at_sea| !at_sea));
        assert!(network.sea_distance.iter().all(|distance| distance.is_infinite()));
    }
}
