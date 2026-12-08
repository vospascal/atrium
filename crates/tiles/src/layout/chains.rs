//! Border chains: the lines where grounds meet.
//!
//! The border graph is made of the sixths (see `sixths`). A segment lies
//! between two sixths and is a *border* when their grounds differ; a half-edge
//! with no hex beyond it is *rim*. Its nodes are corners, doors and centres,
//! all with exact integer keys.
//!
//! Two kinds of segment make up borders. A half-edge is *free*: nothing is
//! there but the two grounds. A spoke along a line direction of a line hex is
//! *line-borne*: the line runs along it, so it always lies on a line. The
//! spokes of a pass (door, centre, door) are one unit and so are those of an
//! arm of a junction (centre to door); they are not cut at the centre, because
//! a straight line skips the centre of a hex it crosses between opposite doors.
//!
//! A node is a *junction* when it touches the rim, or the number of borders at
//! it is not two, or it has two and one is line-borne and the other is free.
//! A chain is a maximal run of borders through nodes that are not junctions,
//! so it is all free or all line-borne, and it has two grounds, one on each
//! side, all along.
//!
//! A free chain runs through the *doors*, not the corners: a hex boundary
//! zig-zags and its doors lie on a much straighter line, so the outline does
//! not show the grid. Its control points are its end nodes and every door on
//! the way; the corners it passes through are skipped; then a spline, then the
//! warp. A line-borne chain has no geometry of its own: its points are
//! copied from the lines, so the border and the drawn line are the same
//! points, and nothing stands on it.

use std::collections::{BTreeMap, BTreeSet};

use crate::hex::Hex;
use crate::layout::curve;
use crate::layout::ground::{Ground, Grounds};
use crate::layout::lines::{Line, Stretches};
use crate::layout::links::Links;
use crate::layout::sixths::{Node, Segment};
use crate::layout::warp::Warp;
use crate::meet::{meet, Border};
use crate::point::Point;

#[derive(Debug)]
pub(crate) struct Chain {
    /// What stands on the chain. `None` for a line-borne chain: the line is
    /// the border, and nothing stands on it.
    pub(crate) border: Option<Border>,
    /// The two grounds the chain separates: the one on the left when the chain
    /// is walked along `line`, then the one on the right.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) grounds: (Ground, Ground),
    /// Whether the chain closes on itself: an island inside another region, or
    /// a ring of line.
    pub(crate) closed: bool,
    /// The points a free chain's spline goes through, before the warp: for a
    /// chain that is not closed its end nodes and the doors between, for a
    /// closed one the doors. For a line-borne chain, the points of `line`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) control: Vec<Point>,
    /// The chain's points: a free chain's warped spline samples, a line-borne
    /// chain's own points copied from the lines. The regions on both sides use
    /// these, and a closed chain does not repeat its first point at its end.
    pub(crate) line: Vec<Point>,
    /// The segments of the chain in order, each with the node it is entered
    /// from, so that a ring can tell which way it walks the chain.
    pub(crate) segments: Vec<(Segment, Node)>,
}

/// What a unit of the border graph is.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// A free half-edge.
    Half(Segment),
    /// The two spokes of a line hex with two line directions, door to door.
    Pass {
        hex: Hex,
        first: usize,
        second: usize,
    },
    /// The spoke of one arm of a junction: door to centre.
    Arm { hex: Hex, direction: usize },
}

/// One border of the graph: a half-edge, a pass or an arm.
#[derive(Clone, Copy, Debug)]
struct Unit {
    shape: Shape,
    ends: (Node, Node),
    /// The grounds on the left and on the right walking from `ends.0` to `ends.1`.
    sides: (Ground, Ground),
}

impl Unit {
    fn is_line_borne(&self) -> bool {
        !matches!(self.shape, Shape::Half(_))
    }

    fn other_end(&self, node: Node) -> Node {
        if self.ends.0 == node {
            self.ends.1
        } else {
            self.ends.0
        }
    }

    /// The grounds on the left and on the right walking in from `node`.
    fn sides_from(&self, node: Node) -> (Ground, Ground) {
        if self.ends.0 == node {
            self.sides
        } else {
            (self.sides.1, self.sides.0)
        }
    }

    /// The segments walked from `node` to the other end, each with the node it is entered from.
    fn segments_from(&self, node: Node) -> Vec<(Segment, Node)> {
        match self.shape {
            Shape::Half(segment) => vec![(segment, node)],
            Shape::Pass { hex, first, second } => {
                let (near, far) = if node == Node::Door(hex.door_key(first)) {
                    (first, second)
                } else {
                    (second, first)
                };
                vec![
                    (
                        Segment::Spoke {
                            hex,
                            direction: near,
                        },
                        node,
                    ),
                    (
                        Segment::Spoke {
                            hex,
                            direction: far,
                        },
                        Node::Centre(hex),
                    ),
                ]
            }
            Shape::Arm { hex, direction } => vec![(Segment::Spoke { hex, direction }, node)],
        }
    }
}

/// The border graph: its units, which of them meet at each node, and the nodes on the rim.
struct Graph {
    units: Vec<Unit>,
    at_node: BTreeMap<Node, Vec<usize>>,
    rim: BTreeSet<Node>,
}

impl Graph {
    fn new(grounds: &Grounds, links: &Links) -> Graph {
        let mut units: Vec<Unit> = Vec::new();
        let mut rim: BTreeSet<Node> = BTreeSet::new();
        for (hex, _) in grounds.kinds() {
            for direction in 0..6 {
                let neighbour = hex.neighbour(direction);
                let door = hex.door_key(direction);
                for end in 0..2 {
                    // End 0 is next to corner `direction`, end 1 next to the
                    // next corner. Its sixth is the one of that corner, and it
                    // faces the neighbour's sixth of the corner `direction + 4 - end`.
                    let corner = hex.corner_key(direction + end);
                    let here = grounds.ground(hex, direction + end);
                    let beyond = grounds.ground(neighbour, direction + 4 - end);
                    let ends = if end == 0 {
                        (Node::Corner(corner), Node::Door(door))
                    } else {
                        (Node::Door(door), Node::Corner(corner))
                    };
                    match (here, beyond) {
                        (_, None) => {
                            rim.insert(ends.0);
                            rim.insert(ends.1);
                        }
                        (Some(here), Some(beyond)) if hex < neighbour && here != beyond => {
                            units.push(Unit {
                                shape: Shape::Half(Segment::Half { door, corner }),
                                ends,
                                sides: (here, beyond),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
        for (hex, line_hex) in links.hexes() {
            let sides_of = |direction: usize| {
                (
                    grounds
                        .ground(hex, direction)
                        .expect("a line hex is in the map"),
                    grounds
                        .ground(hex, direction + 1)
                        .expect("a line hex is in the map"),
                )
            };
            if line_hex.is_junction() {
                for &direction in &line_hex.links {
                    let sides = sides_of(direction);
                    if sides.0 != sides.1 {
                        units.push(Unit {
                            shape: Shape::Arm { hex, direction },
                            ends: (Node::Door(hex.door_key(direction)), Node::Centre(hex)),
                            sides,
                        });
                    }
                }
            } else {
                let directions = line_hex.directions();
                let (first, second) = (directions[0], directions[1]);
                let sides = sides_of(first);
                if sides.0 != sides.1 {
                    units.push(Unit {
                        shape: Shape::Pass { hex, first, second },
                        ends: (
                            Node::Door(hex.door_key(first)),
                            Node::Door(hex.door_key(second)),
                        ),
                        sides,
                    });
                }
            }
        }
        let mut at_node: BTreeMap<Node, Vec<usize>> = BTreeMap::new();
        for (index, unit) in units.iter().enumerate() {
            at_node.entry(unit.ends.0).or_default().push(index);
            at_node.entry(unit.ends.1).or_default().push(index);
        }
        Graph {
            units,
            at_node,
            rim,
        }
    }

    /// Where a chain stops: on the rim, where other than two borders meet, or
    /// where a line-borne border meets a free one.
    fn is_junction(&self, node: Node) -> bool {
        if self.rim.contains(&node) {
            return true;
        }
        match self.at_node.get(&node).map(Vec::as_slice) {
            Some(&[first, second]) => {
                self.units[first].is_line_borne() != self.units[second].is_line_borne()
            }
            _ => true,
        }
    }
}

pub(crate) fn build(grounds: &Grounds, links: &Links, lines: &[Line], warp: &Warp) -> Vec<Chain> {
    let graph = Graph::new(grounds, links);
    let stretches = Stretches::new(lines);
    let mut used = vec![false; graph.units.len()];
    let mut chains = Vec::new();
    // Chains that run from junction to junction first, then what is left is closed.
    let starts: Vec<(Node, usize)> = graph
        .at_node
        .iter()
        .filter(|(node, _)| graph.is_junction(**node))
        .flat_map(|(node, incident)| incident.iter().map(|index| (*node, *index)))
        .collect();
    for (node, first) in starts {
        if !used[first] {
            let walk = trace(&graph, &mut used, node, first);
            chains.push(chain_of(&graph, &walk, lines, &stretches, warp));
        }
    }
    for first in 0..graph.units.len() {
        if !used[first] {
            let walk = trace(&graph, &mut used, graph.units[first].ends.0, first);
            chains.push(chain_of(&graph, &walk, lines, &stretches, warp));
        }
    }
    chains
}

/// A chain as walked: the nodes it visits, the unit between each two of them,
/// and whether it came back to where it began.
struct Walk {
    nodes: Vec<Node>,
    units: Vec<usize>,
    closed: bool,
}

/// Follow the units from `start`, through `first`, until a junction, or until
/// back at `start`, which makes a closed chain.
fn trace(graph: &Graph, used: &mut [bool], start: Node, first: usize) -> Walk {
    let mut nodes = vec![start];
    let mut units = Vec::new();
    let mut node = start;
    let mut current = first;
    let closed = loop {
        used[current] = true;
        units.push(current);
        node = graph.units[current].other_end(node);
        nodes.push(node);
        if graph.is_junction(node) {
            break false;
        }
        if node == start {
            break true;
        }
        let incident = &graph.at_node[&node];
        current = if incident[0] == current {
            incident[1]
        } else {
            incident[0]
        };
    };
    Walk {
        nodes,
        units,
        closed,
    }
}

fn chain_of(
    graph: &Graph,
    walk: &Walk,
    lines: &[Line],
    stretches: &Stretches,
    warp: &Warp,
) -> Chain {
    let first_unit = graph.units[walk.units[0]];
    let grounds = first_unit.sides_from(walk.nodes[0]);
    let mut segments = Vec::new();
    for (index, unit_index) in walk.units.iter().enumerate() {
        segments.extend(graph.units[*unit_index].segments_from(walk.nodes[index]));
    }
    let (border, control, line) = if first_unit.is_line_borne() {
        let mut line = line_borne_points(graph, walk, lines, stretches);
        if walk.closed {
            line.pop();
        }
        (None, line.clone(), line)
    } else {
        let control = free_control(walk);
        let line = curve::sample(&control, walk.closed)
            .points
            .into_iter()
            .map(|point| warp.apply(point))
            .collect();
        (Some(meet(grounds.0, grounds.1)), control, line)
    };
    Chain {
        border,
        grounds,
        closed: walk.closed,
        control,
        line,
        segments,
    }
}

/// The points a free chain's spline goes through: its end nodes and every door
/// on the way, or for a closed chain the doors.
fn free_control(walk: &Walk) -> Vec<Point> {
    let doors = |nodes: &[Node]| -> Vec<Point> {
        nodes
            .iter()
            .filter(|node| matches!(node, Node::Door(_)))
            .map(|node| node.point())
            .collect()
    };
    if walk.closed {
        return doors(&walk.nodes[..walk.nodes.len() - 1]);
    }
    let last = walk.nodes.len() - 1;
    std::iter::once(walk.nodes[0].point())
        .chain(doors(&walk.nodes[1..last]))
        .chain(std::iter::once(walk.nodes[last].point()))
        .collect()
}

/// The points of a line-borne chain: each unit's stretch of its line, joined.
fn line_borne_points(
    graph: &Graph,
    walk: &Walk,
    lines: &[Line],
    stretches: &Stretches,
) -> Vec<Point> {
    let mut line: Vec<Point> = Vec::new();
    for (index, unit_index) in walk.units.iter().enumerate() {
        let from = walk.nodes[index];
        let found = match graph.units[*unit_index].shape {
            Shape::Pass { hex, first, second } => {
                let start = if from == Node::Door(hex.door_key(first)) {
                    first
                } else {
                    second
                };
                stretches.points(lines, hex, start, Some(start))
            }
            Shape::Arm { hex, direction } => {
                let start = (from != Node::Centre(hex)).then_some(direction);
                stretches.points(lines, hex, direction, start)
            }
            Shape::Half(_) => unreachable!("a line-borne chain has no half-edges"),
        };
        let part = found.expect("a line-borne border lies on a line");
        // Neighbouring stretches share the point at the door or the centre.
        let skip = usize::from(!line.is_empty());
        debug_assert!(
            line.last().is_none_or(|last| *last == part[0]),
            "stretches of a line meet at the same point"
        );
        line.extend(part.into_iter().skip(skip));
    }
    line
}
