//! The water lines as a graph, from what the layout already knows of them.
//!
//! Nodes are found by position, with a tolerance of `JOIN` metres, which is
//! exact enough because lines that meet are made to meet at the very same point
//! (a shared door or a hex centre goes through the same warp, a straight line
//! is held still where it meets one that winds; see `lines` and `warp`):
//!
//! - the two ends of a line that are within `JOIN` of each other are one node
//!   (the arms of a junction, a ditch that ends at a canal's door, a creek's
//!   branch that ends at the centre of a hex another creek runs through);
//! - an end of a line that lies on a vertex inside another line is a node of
//!   that other line too, which splits it there, so a ditch joined to the middle
//!   of a canal is at a place along the canal and not at its end.
//!
//! A node is at standing water when it is inside a region of open water or
//! on its shore (within `TOUCH` of a chain with open water on one side), or in a
//! pond or on its outline; it is on the rim when it is within `TOUCH` of a rim
//! edge of the map. A ring of water has no ends and is left out.
//!
//! The bodies of standing water are part of the graph too: every region of open
//! water (a lake, the sea) and every pond. The nodes that lie in one body are
//! joined to each other by crossings as long as the straight distance between them,
//! except in the sea, where every node is an outlet and no way is needed. A lake
//! that shares a shore with the sea is joined to it by a node of its own, the mouth:
//! in the middle of the shared chain, in the lake and in the sea. A node at the sea
//! is marked, and so is every node's distance to the sea as the crow flies.

use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind};
use crate::layout::{Chain, Line, Pool, Region};
use crate::point::Point;

use super::direction::{Network, Segment};

/// Two points this close are the same point, in metres.
const JOIN: f64 = 0.05;
/// How close to a shore, an outline or the rim counts as being on it, in metres.
const TOUCH: f64 = 0.5;

/// What the graph is built beside: the layout's open water, ponds and rim.
pub(super) struct Around<'a> {
    pub(super) regions: &'a [Region],
    pub(super) chains: &'a [Chain],
    pub(super) ponds: &'a [Pool],
    pub(super) hexes: &'a [Hex],
}

fn is_open_water(ground: TileKind) -> bool {
    matches!(rules(ground).role, Role::OpenWater(_))
}

impl Around<'_> {
    /// Whether `point` is in open water or a pond, or on the edge of one.
    pub(super) fn at_standing_water(&self, point: Point) -> bool {
        let in_a_lake = self
            .regions
            .iter()
            .any(|region| is_open_water(region.ground) && point.inside(&region.rings));
        let on_a_shore = self.chains.iter().any(|chain| {
            (is_open_water(chain.grounds.0) || is_open_water(chain.grounds.1))
                && point.distance_to_line(&chain.line, chain.closed) <= TOUCH
        });
        let in_a_pond = self.ponds.iter().any(|pond| {
            point.distance(pond.centre) <= TOUCH
                || point.inside(std::slice::from_ref(&pond.outline))
                || point.distance_to_line(&pond.outline, true) <= TOUCH
        });
        in_a_lake || on_a_shore || in_a_pond
    }

    /// Whether `point` is on an edge of the map that has no hex beyond it.
    pub(super) fn on_rim(&self, point: Point) -> bool {
        self.hexes.iter().any(|hex| {
            let corners = hex.corner_points();
            (0..6).any(|edge| {
                // The near edges are few, and looking a neighbour up in the list of every hex is
                // not: ask the distance first.
                point.distance_to_segment(corners[edge], corners[(edge + 1) % 6]) <= TOUCH
                    && !self.hexes.contains(&hex.neighbour(edge))
            })
        })
    }
}

/// What a body of standing water is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BodyKind {
    Sea,
    Lake,
    Pond,
}

/// A region of open water or a pond: its kind, its rings and the box round them.
struct Body<'a> {
    kind: BodyKind,
    rings: &'a [Vec<Point>],
    low: Point,
    high: Point,
}

impl Body<'_> {
    /// Whether `point` is in the body or within `TOUCH` of its edge.
    fn holds(&self, point: Point) -> bool {
        if point.x < self.low.x - TOUCH
            || point.x > self.high.x + TOUCH
            || point.y < self.low.y - TOUCH
            || point.y > self.high.y + TOUCH
        {
            return false;
        }
        point.inside(self.rings)
            || self
                .rings
                .iter()
                .any(|ring| point.distance_to_line(ring, true) <= TOUCH)
    }

    /// How far `point` is from the body, 0 inside it.
    fn distance(&self, point: Point) -> f64 {
        if point.inside(self.rings) {
            return 0.0;
        }
        self.rings
            .iter()
            .map(|ring| point.distance_to_line(ring, true))
            .fold(f64::INFINITY, f64::min)
    }
}

fn is_sea(ground: TileKind) -> bool {
    matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea)
}

/// The box round the rings.
fn box_round(rings: &[Vec<Point>]) -> (Point, Point) {
    let points = rings.iter().flatten();
    (
        Point::new(
            points
                .clone()
                .map(|point| point.x)
                .fold(f64::INFINITY, f64::min),
            points
                .clone()
                .map(|point| point.y)
                .fold(f64::INFINITY, f64::min),
        ),
        Point::new(
            points
                .clone()
                .map(|point| point.x)
                .fold(f64::NEG_INFINITY, f64::max),
            points
                .map(|point| point.y)
                .fold(f64::NEG_INFINITY, f64::max),
        ),
    )
}

impl<'a> Around<'a> {
    /// Every body of standing water: the regions of open water and the ponds.
    fn bodies(&self) -> Vec<Body<'a>> {
        let regions = self
            .regions
            .iter()
            .filter(|region| is_open_water(region.ground))
            .map(|region| {
                let (low, high) = box_round(&region.rings);
                Body {
                    kind: if is_sea(region.ground) {
                        BodyKind::Sea
                    } else {
                        BodyKind::Lake
                    },
                    rings: &region.rings,
                    low,
                    high,
                }
            });
        let ponds = self.ponds.iter().map(|pond| {
            let rings = std::slice::from_ref(&pond.outline);
            let (low, high) = box_round(rings);
            Body {
                kind: BodyKind::Pond,
                rings,
                low,
                high,
            }
        });
        regions.chain(ponds).collect()
    }
}

/// The node at `point`, made when there is none within `JOIN`.
fn node_at(nodes: &mut Vec<Point>, point: Point) -> usize {
    if let Some(found) = nodes.iter().position(|node| node.distance(point) <= JOIN) {
        return found;
    }
    nodes.push(point);
    nodes.len() - 1
}

/// The graph of the water lines among `lines`.
pub(super) fn build(lines: &[Line], around: &Around) -> Network {
    let in_graph = |line: &Line| line.family.is_water() && !line.closed && line.points.len() >= 2;
    let mut nodes: Vec<Point> = Vec::new();
    let mut ends = Vec::with_capacity(lines.len());
    for line in lines {
        ends.push(in_graph(line).then(|| {
            let first = node_at(&mut nodes, line.points[0]);
            let last = node_at(&mut nodes, line.points[line.points.len() - 1]);
            (first, last)
        }));
    }

    // Where each line is joined in its middle: the vertex and the node.
    let mut segments = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some((first, last)) = ends[index] else {
            continue;
        };
        let mut stops: Vec<(usize, usize)> = vec![(0, first), (line.points.len() - 1, last)];
        for (node, point) in nodes.iter().enumerate() {
            if node == first || node == last {
                continue;
            }
            // The vertex of the line nearest the node, if it is on it.
            let nearest = (1..line.points.len() - 1)
                .map(|vertex| (vertex, line.points[vertex].distance(*point)))
                .min_by(|one, other| one.1.total_cmp(&other.1));
            if let Some((vertex, _)) = nearest.filter(|(_, distance)| *distance <= JOIN) {
                stops.push((vertex, node));
            }
        }
        stops.sort_unstable();
        for pair in stops.windows(2) {
            let ((from_vertex, from), (to_vertex, to)) = (pair[0], pair[1]);
            let length = line.points[from_vertex..=to_vertex]
                .windows(2)
                .map(|step| step[0].distance(step[1]))
                .sum();
            segments.push(Segment { from, to, length });
        }
    }

    // The mouths: where a lake shares a shore with the sea. A node of their own, in the middle of
    // the shared chain, which belongs to both. Added after the lines are cut, so that none is
    // cut by one.
    let bodies = around.bodies();
    for chain in around.chains {
        let (left, right) = chain.grounds;
        if !(is_open_water(left) && is_open_water(right) && is_sea(left) != is_sea(right)) {
            continue;
        }
        if let Some(middle) = chain.line.get(chain.line.len() / 2) {
            node_at(&mut nodes, *middle);
        }
    }
    // Which bodies each node is in.
    let in_body: Vec<Vec<usize>> = nodes
        .iter()
        .map(|node| {
            (0..bodies.len())
                .filter(|body| bodies[*body].holds(*node))
                .collect()
        })
        .collect();
    let at_sea: Vec<bool> = in_body
        .iter()
        .map(|here| here.iter().any(|body| bodies[*body].kind == BodyKind::Sea))
        .collect();
    let mut crossings = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        if body.kind == BodyKind::Sea {
            continue;
        }
        let members: Vec<usize> = (0..nodes.len())
            .filter(|node| in_body[*node].contains(&index))
            .collect();
        for (position, from) in members.iter().enumerate() {
            for to in &members[position + 1..] {
                crossings.push(Segment {
                    from: *from,
                    to: *to,
                    length: nodes[*from].distance(nodes[*to]),
                });
            }
        }
    }
    let seas: Vec<&Body> = bodies
        .iter()
        .filter(|body| body.kind == BodyKind::Sea)
        .collect();
    let sea_distance = nodes
        .iter()
        .map(|node| {
            seas.iter()
                .map(|sea| sea.distance(*node))
                .fold(f64::INFINITY, f64::min)
        })
        .collect();

    Network {
        node_count: nodes.len(),
        segments,
        crossings,
        sea_distance,
        widths: lines
            .iter()
            .zip(&ends)
            .map(|(line, ends)| if ends.is_some() { line.width } else { 0.0 })
            .collect(),
        ends,
        at_standing_water: nodes
            .iter()
            .zip(&at_sea)
            .map(|(node, at_sea)| *at_sea || around.at_standing_water(*node))
            .collect(),
        on_rim: nodes.iter().map(|node| around.on_rim(*node)).collect(),
        at_sea,
    }
}
