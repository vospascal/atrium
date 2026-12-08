//! The decision: which way each line of a network flows. It is pure: it reads a
//! graph of nodes and segments and no geometry, so what it does is testable
//! without a map.
//!
//! One rule for the whole network. The *outlets* of a connected network are all
//! its nodes at standing water; if it touches none, exactly ONE node: a rim end
//! of its widest kind of line (the next widest if no line of the widest kind
//! ends on the rim), picked from the seed when there are several; and if it has
//! no rim end at all, one of its free ends, picked from the seed. Every line
//! flows towards the end of it that is nearer to an outlet, measured along the
//! network in metres, and a tie is broken from the seed.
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
    /// For each node: whether it is on the rim of the map.
    pub(super) on_rim: Vec<bool>,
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
        for segment in &network.segments {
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
        let standing: Vec<usize> = members
            .iter()
            .copied()
            .filter(|node| network.at_standing_water[*node])
            .collect();
        let chosen: Vec<usize> = if !standing.is_empty() {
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
            if ends.is_empty() {
                Vec::new()
            } else {
                let pick = cell_hash(seed, root as i64, 0, SALT_OUTLET) % ends.len() as u64;
                vec![ends[pick as usize]]
            }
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
        let candidates = rim_ends(width);
        (!candidates.is_empty()).then(|| {
            candidates[(cell_hash(seed, 0, 0, SALT_OUTLET) % candidates.len() as u64) as usize]
        })
    })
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
        for segment in &network.segments {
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
            on_rim: mark(rim),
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
}
