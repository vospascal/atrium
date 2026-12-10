//! The decision: which way each line of a network flows. It is pure: it reads a
//! graph of nodes and segments and no geometry, so what it does is testable
//! without a map.
//!
//! One rule for the whole network. The *outlets* of a connected network:
//!
//! - if it reaches the sea, the sea and nothing else: every node at it. The lakes
//!   and ponds on the way are passed through (a crossing costs the straight
//!   distance between the two places in the body, `Network::crossings`) and are
//!   not ends;
//! - if not, every node at standing water (a lake, a pond), if it touches any;
//! - if not, exactly ONE node: a rim end of its widest kind of line (the next
//!   widest if no line of the widest kind ends on the rim), and if it has no rim
//!   end at all, one of its free ends. The seed picks when there are several
//!   candidates, except that on a map with a sea the candidate nearest the sea
//!   as the crow flies is taken, so that the water at least runs the sea's way.
//!
//! Every line flows towards the end of it that is nearer to an outlet, measured
//! along the network in metres, and a tie is broken from the seed. A map with no
//! sea has no sea node and no distance to it, and gets the rule it always had.
//!
//! Why one rim end and the widest line's: standing water is where water really
//! ends, so every node at it may stand in for it; the rim of the map is only
//! where the drawing stops, so it is not an outlet, and if every rim end were
//! one, a canal that crosses the map would run away from its junction both ways
//! and a ditch would run off the map instead of into the canal. One outlet, on
//! the main channel, makes the narrow line run into the wide one and a channel
//! that crosses the map run one way.

use crate::layout::Flow;
use crate::random::cell_hash;

const SALT_OUTLET: u64 = 0x666c_6f77_0001;
const SALT_TIE: u64 = 0x666c_6f77_0002;
/// Two distances closer than this are a tie, in metres.
const TIE: f64 = 1e-9;

/// A stretch of one line between two nodes, in metres long.
#[derive(Clone, Copy, Debug)]
pub(super) struct Segment {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) length: f64,
}

/// The water lines as a graph. A node is a line end or a place where a line is
/// joined by another; a line is a run of segments between its two end nodes.
#[derive(Debug, Default)]
pub(super) struct Network {
    pub(super) node_count: usize,
    pub(super) segments: Vec<Segment>,
    /// For each line of the layout its two end nodes, or `None` for a line that
    /// is not in the graph (not water, or a ring, which has no ends).
    pub(super) ends: Vec<Option<(usize, usize)>>,
    /// For each line of the layout how wide it is, in metres (0 for a line not in the graph).
    pub(super) widths: Vec<f64>,
    /// For each node: whether it is at standing water, a lake, the sea or a pond.
    pub(super) at_standing_water: Vec<bool>,
    /// For each node: whether it is at the sea. Always a node at standing water as well.
    pub(super) at_sea: Vec<bool>,
    /// For each node: whether it is on the rim of the map.
    pub(super) on_rim: Vec<bool>,
    /// Ways through a body of standing water that no line runs along: between two
    /// places in a lake or a pond, as long as the straight distance. Water is carried
    /// along them but no line is turned by them.
    pub(super) crossings: Vec<Segment>,
    /// For each node: how far it is from the sea as the crow flies, in metres,
    /// or infinity when the map has no sea.
    pub(super) sea_distance: Vec<f64>,
}

impl Network {
    /// Every way water can go between two nodes: the lines' segments and the crossings.
    fn ways(&self) -> impl Iterator<Item = &Segment> {
        self.segments.iter().chain(&self.crossings)
    }

    /// Whether the map has a sea.
    fn has_sea(&self) -> bool {
        self.sea_distance
            .iter()
            .any(|distance| distance.is_finite())
    }
}

/// The way each line flows, `None` for the lines that are not in the graph.
pub(super) fn decide(network: &Network, seed: u64) -> Vec<Option<Flow>> {
    let outlets = outlets(network, seed);
    let distance = distances(network, &outlets);
    network
        .ends
        .iter()
        .enumerate()
        .map(|(line, ends)| {
            let (first, last) = (*ends)?;
            let (to_first, to_last) = (distance[first], distance[last]);
            Some(if (to_first - to_last).abs() <= TIE {
                // Equally near from both ends: the seed says.
                if cell_hash(seed, line as i64, 0, SALT_TIE) & 1 == 0 {
                    Flow::Forward
                } else {
                    Flow::Backward
                }
            } else if to_last < to_first {
                Flow::Forward
            } else {
                Flow::Backward
            })
        })
        .collect()
}

/// For each node whether it is an outlet of its connected network.
fn outlets(network: &Network, seed: u64) -> Vec<bool> {
    // Connected networks, by the smallest node in each.
    let mut group: Vec<usize> = (0..network.node_count).collect();
    loop {
        let mut changed = false;
        for segment in network.ways() {
            let smaller = group[segment.from].min(group[segment.to]);
            for node in [segment.from, segment.to] {
                if group[node] != smaller {
                    group[node] = smaller;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    // A free end is a node only one segment reaches: water leaves a network
    // by an end of it and never in the middle of a chain.
    let mut reached = vec![0usize; network.node_count];
    for segment in &network.segments {
        reached[segment.from] += 1;
        reached[segment.to] += 1;
    }
    let mut outlet = vec![false; network.node_count];
    for root in (0..network.node_count).filter(|node| group[*node] == *node) {
        let members: Vec<usize> = (0..network.node_count)
            .filter(|node| group[*node] == root)
            .collect();
        let at = |flags: &[bool]| -> Vec<usize> {
            members
                .iter()
                .copied()
                .filter(|node| flags[*node])
                .collect()
        };
        let (sea, standing) = (at(&network.at_sea), at(&network.at_standing_water));
        let chosen: Vec<usize> = if !sea.is_empty() {
            sea
        } else if !standing.is_empty() {
            standing
        } else if let Some(rim_end) = rim_end(network, &members, seed ^ root as u64) {
            vec![rim_end]
        } else {
            // One of its free ends, from the seed and the network's first node;
            // a network that runs in a ring has none and picks any node.
            let mut ends: Vec<usize> = members
                .iter()
                .copied()
                .filter(|node| reached[*node] == 1)
                .collect();
            if ends.is_empty() {
                ends = members
                    .iter()
                    .copied()
                    .filter(|node| reached[*node] > 0)
                    .collect();
            }
            pick(network, &ends, cell_hash(seed, root as i64, 0, SALT_OUTLET))
                .into_iter()
                .collect()
        };
        for node in chosen {
            outlet[node] = true;
        }
    }
    outlet
}

/// The one rim end that stands for the outlet of a network that touches no
/// standing water: a node on the rim that is an end of a line of the widest
/// width that has such an end, picked from the seed when there are several.
fn rim_end(network: &Network, members: &[usize], seed: u64) -> Option<usize> {
    let rim_ends = |width: f64| -> Vec<usize> {
        members
            .iter()
            .copied()
            .filter(|node| network.on_rim[*node])
            .filter(|node| {
                network
                    .ends
                    .iter()
                    .zip(&network.widths)
                    .any(|(ends, line_width)| {
                        *line_width == width
                            && ends.is_some_and(|(first, last)| first == *node || last == *node)
                    })
            })
            .collect()
    };
    let mut widths: Vec<f64> = network
        .ends
        .iter()
        .zip(&network.widths)
        .filter(|(ends, _)| {
            ends.is_some_and(|(first, last)| members.contains(&first) || members.contains(&last))
        })
        .map(|(_, width)| *width)
        .collect();
    widths.sort_by(|one, other| other.total_cmp(one));
    widths.dedup();
    widths.into_iter().find_map(|width| {
        pick(
            network,
            &rim_ends(width),
            cell_hash(seed, 0, 0, SALT_OUTLET),
        )
    })
}

/// The one of `candidates` that stands for the outlet: the nearest the sea as the
/// crow flies when the map has a sea (the seed breaks a tie), and with none the
/// one the hash `chosen` picks. `None` for no candidate.
fn pick(network: &Network, candidates: &[usize], chosen: u64) -> Option<usize> {
    if candidates.is_empty() {
        return None;
    }
    if network.has_sea() {
        let nearest = candidates
            .iter()
            .map(|node| network.sea_distance[*node])
            .fold(f64::INFINITY, f64::min);
        let nearest_ones: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|node| network.sea_distance[*node] <= nearest + TIE)
            .collect();
        return Some(nearest_ones[(chosen % nearest_ones.len() as u64) as usize]);
    }
    Some(candidates[(chosen % candidates.len() as u64) as usize])
}

/// For each node its distance along the network to the nearest outlet, in metres.
fn distances(network: &Network, outlets: &[bool]) -> Vec<f64> {
    let mut distance: Vec<f64> = outlets
        .iter()
        .map(|outlet| if *outlet { 0.0 } else { f64::INFINITY })
        .collect();
    // Relaxed until nothing gets nearer: a network is a few hundred nodes at the most.
    loop {
        let mut changed = false;
        for segment in network.ways() {
            for (from, to) in [(segment.from, segment.to), (segment.to, segment.from)] {
                let through = distance[from] + segment.length;
                if through < distance[to] {
                    distance[to] = through;
                    changed = true;
                }
            }
        }
        if !changed {
            return distance;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines laid between nodes, each one segment of the given length.
    fn network(lines: &[(usize, usize, f64)], standing: &[usize], rim: &[usize]) -> Network {
        let node_count = lines
            .iter()
            .flat_map(|(first, last, _)| [*first, *last])
            .max()
            .map_or(0, |highest| highest + 1);
        let mark = |nodes: &[usize]| (0..node_count).map(|node| nodes.contains(&node)).collect();
        Network {
            node_count,
            segments: lines
                .iter()
                .map(|(from, to, length)| Segment {
                    from: *from,
                    to: *to,
                    length: *length,
                })
                .collect(),
            ends: lines
                .iter()
                .map(|(first, last, _)| Some((*first, *last)))
                .collect(),
            widths: vec![1.0; lines.len()],
            at_standing_water: mark(standing),
            at_sea: vec![false; node_count],
            on_rim: mark(rim),
            crossings: Vec::new(),
            sea_distance: vec![f64::INFINITY; node_count],
        }
    }

    #[test]
    fn a_network_that_touches_no_standing_water_has_one_outlet_and_it_is_a_rim_end_of_its_widest_line(
    ) {
        // A canal 0 -100- 1 -100- 2 (8 m wide) with a ditch 1 -40- 3 (2 m wide); 0, 2 and 3 are on the rim.
        let mut graph = network(
            &[(0, 1, 100.0), (1, 2, 100.0), (1, 3, 40.0)],
            &[],
            &[0, 2, 3],
        );
        graph.widths = vec![8.0, 8.0, 2.0];
        for seed in 0..40 {
            let flows = decide(&graph, seed);
            // The ditch runs into the canal, and the canal runs one way along its whole length.
            assert_eq!(flows[2], Some(Flow::Backward), "seed {seed}");
            let one_way = [Some(Flow::Forward), Some(Flow::Forward)];
            let other_way = [Some(Flow::Backward), Some(Flow::Backward)];
            assert!(
                flows[..2] == one_way || flows[..2] == other_way,
                "seed {seed}: {flows:?}"
            );
        }
        // Both ways occur: the seed picks which canal end it is.
        let forward = (0..40)
            .filter(|seed| decide(&graph, *seed)[0] == Some(Flow::Forward))
            .count();
        assert!(forward > 0 && forward < 40, "{forward}");
    }

    #[test]
    fn with_no_rim_end_on_the_widest_line_the_next_widest_gives_the_outlet() {
        // The canal 0-1-2 touches no rim; the ditch 1-3 (narrower) ends on it at 3.
        let mut graph = network(&[(0, 1, 100.0), (1, 2, 100.0), (1, 3, 40.0)], &[], &[3]);
        graph.widths = vec![8.0, 8.0, 2.0];
        assert_eq!(
            decide(&graph, 7),
            [
                Some(Flow::Forward),
                Some(Flow::Backward),
                Some(Flow::Forward)
            ]
        );
    }

    #[test]
    fn a_network_that_touches_standing_water_ignores_the_rim_altogether() {
        let mut graph = network(&[(0, 1, 100.0), (1, 2, 100.0), (1, 3, 40.0)], &[3], &[0, 2]);
        graph.widths = vec![8.0, 8.0, 2.0];
        // Everything runs to the lake at 3, the canal ends on the rim notwithstanding.
        assert_eq!(
            decide(&graph, 7),
            [
                Some(Flow::Forward),
                Some(Flow::Backward),
                Some(Flow::Forward)
            ]
        );
    }

    #[test]
    fn a_line_flows_to_the_end_nearer_the_standing_water() {
        // 0 --30-- 1 --20-- 2(lake)
        let flows = decide(&network(&[(0, 1, 30.0), (1, 2, 20.0)], &[2], &[]), 1);
        assert_eq!(flows, [Some(Flow::Forward), Some(Flow::Forward)]);
        // The same written the other way round flows the other way round.
        let flows = decide(&network(&[(1, 0, 30.0), (2, 1, 20.0)], &[2], &[]), 1);
        assert_eq!(flows, [Some(Flow::Backward), Some(Flow::Backward)]);
    }

    #[test]
    fn standing_water_beats_the_rim_and_the_rim_beats_the_seed() {
        // 0(rim) --10-- 1 --50-- 2(lake): the lake is the outlet, though the rim is nearer.
        let flows = decide(&network(&[(0, 1, 10.0), (1, 2, 50.0)], &[2], &[0]), 1);
        assert_eq!(flows, [Some(Flow::Forward), Some(Flow::Forward)]);
        // With no lake the rim is.
        let flows = decide(&network(&[(0, 1, 10.0), (1, 2, 50.0)], &[], &[0]), 1);
        assert_eq!(flows, [Some(Flow::Backward), Some(Flow::Backward)]);
    }

    #[test]
    fn a_network_with_no_outlet_picks_an_end_from_the_seed_and_the_same_seed_picks_it_again() {
        let lines = [(0, 1, 10.0), (1, 2, 10.0)];
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let first = decide(&network(&lines, &[], &[]), seed);
            assert_eq!(first, decide(&network(&lines, &[], &[]), seed));
            // Whichever end it is, the two lines agree: they run the same way along the chain.
            assert_eq!(first[0], first[1]);
            seen.insert(first[0]);
        }
        assert_eq!(seen.len(), 2, "both ends get picked by some seed");
    }

    #[test]
    fn a_ditch_that_joins_a_canal_flows_towards_the_canal_and_a_junction_has_no_line_flowing_away()
    {
        // A canal 0 -100- 1 -100- 2(lake); a ditch 1 -40- 3 joins it half way; a second ditch 3 -25- 4.
        let flows = decide(
            &network(
                &[(0, 1, 100.0), (1, 2, 100.0), (1, 3, 40.0), (3, 4, 25.0)],
                &[2],
                &[],
            ),
            9,
        );
        assert_eq!(
            flows,
            [
                Some(Flow::Forward),
                Some(Flow::Forward),
                Some(Flow::Backward),
                Some(Flow::Backward)
            ]
        );
    }

    #[test]
    fn two_networks_are_decided_each_on_its_own() {
        let flows = decide(&network(&[(0, 1, 10.0), (2, 3, 10.0)], &[1, 2], &[]), 1);
        assert_eq!(flows, [Some(Flow::Forward), Some(Flow::Backward)]);
    }

    #[test]
    fn a_line_between_two_outlets_is_a_tie_and_the_seed_breaks_it_the_same_way_every_time() {
        let tied = network(&[(0, 1, 10.0)], &[0, 1], &[]);
        let directions: Vec<Option<Flow>> = (0..40).map(|seed| decide(&tied, seed)[0]).collect();
        assert!(
            directions.contains(&Some(Flow::Forward)) && directions.contains(&Some(Flow::Backward))
        );
        assert_eq!(directions[5], decide(&tied, 5)[0]);
    }

    #[test]
    fn a_line_that_is_not_in_the_graph_has_no_flow() {
        let mut graph = network(&[(0, 1, 10.0)], &[1], &[]);
        graph.ends.insert(0, None);

        assert_eq!(decide(&graph, 1), [None, Some(Flow::Forward)]);
    }

    /// `graph` with the sea at `sea` (nodes that are at standing water too), a lake or a pond
    /// body joined through `crossings` (from, to, metres), and how far every node is from the sea
    /// as the crow flies.
    fn with_sea(
        mut graph: Network,
        sea: &[usize],
        crossings: &[(usize, usize, f64)],
        crow: &[f64],
    ) -> Network {
        for node in sea {
            graph.at_sea[*node] = true;
            graph.at_standing_water[*node] = true;
        }
        graph.crossings = crossings
            .iter()
            .map(|(from, to, length)| Segment {
                from: *from,
                to: *to,
                length: *length,
            })
            .collect();
        graph.sea_distance = crow.to_vec();
        graph
    }

    #[test]
    fn a_ditch_between_a_pond_and_a_canal_that_goes_to_the_sea_flows_to_the_canal() {
        // The canal 0(sea) -100- 1 -100- 2 (rim); the ditch 1 -40- 3(pond). Without the sea the pond is
        // an outlet and the ditch runs into it; with it the sea is the only one.
        let lines = [(1, 0, 100.0), (2, 1, 100.0), (1, 3, 40.0)];
        let dry = network(&lines, &[3], &[2]);
        for seed in 0..20 {
            assert_eq!(decide(&dry, seed)[2], Some(Flow::Forward), "{seed}");
            let wet = with_sea(
                network(&lines, &[3], &[2]),
                &[0],
                &[],
                &[0.0, 80.0, 180.0, 90.0],
            );
            assert_eq!(
                decide(&wet, seed),
                [
                    Some(Flow::Forward),
                    Some(Flow::Forward),
                    Some(Flow::Backward)
                ],
                "{seed}"
            );
        }
    }

    #[test]
    fn a_stream_between_a_closed_lake_and_the_sea_flows_to_the_sea_through_the_lake_on_the_way() {
        // A creek 3 -20- 1 runs into a lake whose shore has the nodes 1 and 2, 30 m apart across the
        // water; the stream 2 -60- 0 leaves it for the sea at 0. Both ends of the stream are at
        // standing water, so with no sea it is a tie, and the seed picks.
        let lines = [(3, 1, 20.0), (2, 0, 60.0)];
        let dry = network(&lines, &[0, 1, 2], &[]);
        let directions: Vec<Option<Flow>> = (0..40).map(|seed| decide(&dry, seed)[1]).collect();
        assert!(
            directions.contains(&Some(Flow::Forward)) && directions.contains(&Some(Flow::Backward))
        );
        for seed in 0..40 {
            let wet = with_sea(
                network(&lines, &[1, 2], &[]),
                &[0],
                &[(1, 2, 30.0)],
                &[0.0, 90.0, 60.0, 120.0],
            );
            // The creek runs into the lake, and the stream out of it to the sea.
            assert_eq!(
                decide(&wet, seed),
                [Some(Flow::Forward), Some(Flow::Forward)],
                "{seed}"
            );
        }
    }

    #[test]
    fn crossing_a_lake_costs_the_straight_distance_so_a_long_way_round_is_not_taken_through_it() {
        // Two ways from node 1 to the sea at 0: a canal 1 -500- 0, and across the lake 1 =40= 2 and
        // down the stream 2 -100- 0, 140 m in all. The ditch 3 -10- 1 joins at 1 and runs into the
        // lake's node, and the canal, with its end 1 at 140 m and its end 0 at the sea, runs to the sea.
        let lines = [(1, 0, 500.0), (2, 0, 100.0), (3, 1, 10.0)];
        let wet = with_sea(
            network(&lines, &[1, 2], &[]),
            &[0],
            &[(1, 2, 40.0)],
            &[0.0, 300.0, 100.0, 300.0],
        );
        let flows = decide(&wet, 3);
        assert_eq!(flows[2], Some(Flow::Forward));
        assert_eq!(flows[0], Some(Flow::Forward));
        assert_eq!(flows[1], Some(Flow::Forward));
    }

    #[test]
    fn a_network_with_no_sea_on_a_map_with_one_runs_to_the_rim_end_nearest_the_sea() {
        // A canal 0 -100- 1 -100- 2 with both ends on the rim, in a network that reaches no sea; the sea
        // is in another network (3 -50- 4, 4 at the sea). End 2 is the nearer to it as the crow flies.
        let lines = [(0, 1, 100.0), (1, 2, 100.0), (3, 4, 50.0)];
        let crow = [900.0, 500.0, 120.0, 40.0, 0.0];
        for seed in 0..40 {
            let graph = with_sea(network(&lines, &[], &[0, 2]), &[4], &[], &crow);
            let flows = decide(&graph, seed);
            assert_eq!(
                flows[..2],
                [Some(Flow::Forward), Some(Flow::Forward)],
                "{seed}"
            );
            assert_eq!(flows[2], Some(Flow::Forward), "{seed}");
        }
        // With the crow's distances equal it is the seed's pick again, both ways occur.
        let tied = [500.0, 500.0, 500.0, 40.0, 0.0];
        let forward = (0..40)
            .filter(|seed| {
                decide(
                    &with_sea(network(&lines, &[], &[0, 2]), &[4], &[], &tied),
                    *seed,
                )[0] == Some(Flow::Forward)
            })
            .count();
        assert!(forward > 0 && forward < 40, "{forward}");
    }

    #[test]
    fn with_no_rim_end_the_free_end_nearest_the_sea_is_the_outlet() {
        // A ditch 0 -100- 1 -100- 2 touching no rim, standing water or sea, on a map with a sea.
        let lines = [(0, 1, 100.0), (1, 2, 100.0), (3, 4, 50.0)];
        let crow = [700.0, 400.0, 150.0, 40.0, 0.0];
        for seed in 0..40 {
            let graph = with_sea(network(&lines, &[], &[]), &[4], &[], &crow);
            assert_eq!(
                decide(&graph, seed)[..2],
                [Some(Flow::Forward), Some(Flow::Forward)],
                "{seed}"
            );
        }
    }

    #[test]
    fn a_network_with_no_sea_that_touches_a_pond_runs_into_it_whatever_the_sea_is_like() {
        // The ditch 0 -100- 1 -100- 2 ends in a pond at 2; its end 0 is on the rim and is the nearer to
        // the sea; the pond is its outlet all the same.
        let lines = [(0, 1, 100.0), (1, 2, 100.0), (3, 4, 50.0)];
        let crow = [10.0, 400.0, 900.0, 40.0, 0.0];
        for seed in 0..20 {
            let graph = with_sea(network(&lines, &[2], &[0]), &[4], &[], &crow);
            assert_eq!(
                decide(&graph, seed)[..2],
                [Some(Flow::Forward), Some(Flow::Forward)],
                "{seed}"
            );
        }
    }

    #[test]
    fn a_map_with_no_sea_gets_the_rule_it_always_had_with_or_without_the_lakes_crossings() {
        // The same graph with lake crossings added and no sea: every answer the same.
        let lines = [(0, 1, 100.0), (1, 2, 100.0), (1, 3, 40.0), (4, 3, 60.0)];
        let plain = network(&lines, &[2, 4], &[0]);
        let mut crossed = network(&lines, &[2, 4], &[0]);
        crossed.crossings = vec![Segment {
            from: 2,
            to: 4,
            length: 50.0,
        }];
        for seed in 0..20 {
            assert_eq!(decide(&plain, seed), decide(&crossed, seed), "{seed}");
        }
    }

    #[test]
    fn the_sea_is_the_only_outlet_of_a_network_that_reaches_it_the_lakes_on_the_way_are_not() {
        // Two lakes in a row, 1 and 2 in the first, 3 and 4 in the second, joined by a canal 2 -50- 3;
        // the second lake has the sea at 5 by a canal 4 -30- 5; a ditch 0 -20- 1 feeds the first.
        let lines = [(0, 1, 20.0), (2, 3, 50.0), (4, 5, 30.0)];
        let graph = with_sea(
            network(&lines, &[1, 2, 3, 4], &[]),
            &[5],
            &[(1, 2, 25.0), (3, 4, 25.0)],
            &[200.0, 180.0, 150.0, 100.0, 60.0, 0.0],
        );
        for seed in 0..20 {
            assert_eq!(
                decide(&graph, seed),
                [
                    Some(Flow::Forward),
                    Some(Flow::Forward),
                    Some(Flow::Forward)
                ],
                "{seed}"
            );
        }
    }
}
