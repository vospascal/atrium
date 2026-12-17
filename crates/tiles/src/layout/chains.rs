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
//! a line may skip the centre of a hex it crosses (see `lines`): the sixths are
//! cut at the spokes, but the border is the line's own points, which may run
//! from door to door.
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
//! the way; the corners it passes through are skipped. What is done with them
//! depends on what stands on the border:
//!
//! - a *grown* border (scrub, reeds, alders, peat, beach, mud, a sea dike, a
//!   fade) is smoothed at the scale of a few tiles (`smooth`), then a spline,
//!   then the warp, and then held to the rule that it crosses nothing and
//!   keeps clear of lines and ponds (`obstacles`, `settle`);
//! - a *laid-out* border (a fence, a hedge, a verge) is a polyline of straight
//!   stretches (`straight`), drawn as it is, and the warp is held still along
//!   it (see `Plan::held_segments`), so it stays straight.
//!
//! In both the end nodes stay exactly where they are: they are junctions,
//! shared with other chains, lines and the rim.
//!
//! A line-borne chain has no geometry of its own: its points are
//! copied from the lines, so the border and the drawn line are the same
//! points, and nothing stands on it.

use std::collections::{BTreeMap, BTreeSet};

mod obstacles;
mod settle;
mod smooth;
mod straight;

use crate::hex::Hex;
use crate::layout::ground::{Ground, Grounds};
use crate::layout::lines::{Line, Stretches};
use crate::layout::links::Links;
use crate::layout::patches::Patches;
use crate::layout::ponds::Pool;
use crate::layout::sixths::{Node, Segment, Sixth};
use crate::layout::warp::Warp;
use crate::meet::{is_laid_out, meet, Border};
use crate::parallel::in_parallel;
use crate::point::Point;
use obstacles::Obstacle;
use settle::{Grown, CHAIN_CLEARANCE, FIELD_WOBBLE};

#[derive(Debug)]
pub(crate) struct Chain {
    /// What stands on the chain. `None` for a line-borne chain: the line is
    /// the border, and nothing stands on it.
    pub(crate) border: Option<Border>,
    /// The two grounds the chain separates: the one on the left when the chain
    /// is walked along `line`, then the one on the right.
    pub(crate) grounds: (Ground, Ground),
    /// Whether the chain closes on itself: an island inside another region, or
    /// a ring of line.
    pub(crate) closed: bool,
    /// The points a free chain runs through before it is smoothed or made
    /// straight and before the warp: for a chain that is not closed its end
    /// nodes and the doors between, for a closed one the doors. For a
    /// line-borne chain, the points of `line`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) control: Vec<Point>,
    /// The chain's points: a grown chain's smoothed and warped spline samples,
    /// a laid-out chain's straight stretches (their corners only, it is drawn
    /// as a polyline), a line-borne chain's own points copied from the lines.
    /// The regions on both sides use these, and a closed chain does not repeat
    /// its first point at its end.
    pub(crate) line: Vec<Point>,
    /// The segments of the chain in order, each with the node it is entered
    /// from, so that a ring can tell which way it walks the chain.
    pub(crate) segments: Vec<(Segment, Node)>,
    /// How a laid-out chain was drawn; `None` for any other.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) drawn: Option<Drawn>,
}

/// How a laid-out chain is drawn, from the one that looks best to the one that
/// always keeps the rule of `obstacles`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drawn {
    /// Straight stretches that run through the end nodes (`straight::straighten`).
    Straight,
    /// Straight stretches through the end nodes with one corner added where
    /// they would come nearer to something than they may (`straight::cornered`).
    Cornered,
    /// Through its doors, which is where the chain was before it was laid out.
    Doors,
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
    /// A sixth on either side of it, whose grounds those are.
    beside: [Sixth; 2],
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
    /// The half-edges on the rim, each from its door to its corner.
    rim_segments: Vec<(Point, Point)>,
}

impl Graph {
    fn new(grounds: &Grounds, links: &Links) -> Graph {
        let mut units: Vec<Unit> = Vec::new();
        let mut rim: BTreeSet<Node> = BTreeSet::new();
        let mut rim_segments: Vec<(Point, Point)> = Vec::new();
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
                            rim_segments.push((ends.0.point(), ends.1.point()));
                        }
                        (Some(here), Some(beyond)) if hex < neighbour && here != beyond => {
                            units.push(Unit {
                                shape: Shape::Half(Segment::Half { door, corner }),
                                ends,
                                sides: (here, beyond),
                                beside: [
                                    Sixth::new(hex, direction + end),
                                    Sixth::new(neighbour, direction + 4 - end),
                                ],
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
            // A hex whose line is cut at the centre: arms of its own, or a pass that
            // narrower lines run into (its centre is where they end).
            let arms: Vec<usize> = if line_hex.has_arms() {
                line_hex.own_links()
            } else if line_hex.feeders.is_empty() {
                Vec::new()
            } else {
                line_hex.own_directions()
            };
            if arms.is_empty() {
                let directions = line_hex.own_directions();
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
                        beside: beside_spoke(hex, first),
                    });
                }
            } else {
                for &direction in arms.iter().chain(&line_hex.feeders) {
                    let sides = sides_of(direction);
                    if sides.0 != sides.1 {
                        units.push(Unit {
                            shape: Shape::Arm { hex, direction },
                            ends: (Node::Door(hex.door_key(direction)), Node::Centre(hex)),
                            sides,
                            beside: beside_spoke(hex, direction),
                        });
                    }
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
            rim_segments,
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

/// The sixths either side of the spoke of `hex` in `direction`.
fn beside_spoke(hex: Hex, direction: usize) -> [Sixth; 2] {
    [Sixth::new(hex, direction), Sixth::new(hex, direction + 1)]
}

/// The fewest sixths a patch has for its borders to be laid out whatever their
/// shape: three tiles. Round a smaller one a border is laid out only where it
/// runs along the patch (a fence across between two ditches, a side with a
/// slight corner); where it goes round the patch, turning by more than `ROUND`
/// from its first stretch to its last, it is grown instead, smoothed like the
/// edge of a wood. Laid out, a lone tile in a field is a hexagon with the tile's
/// exact shape and a pair of them an octagon, and a lone tile on a shore is a
/// triangle that sticks out of the water's edge like a spike. Three tiles are
/// the smallest block with a side longer than a tile.
const SMALLEST_LAID_OUT_PATCH: usize = 3 * 6;

/// How far a border may turn and still run along a patch and not round it, in
/// degrees: a right angle.
const ROUND: f64 = 90.0;

/// What a chain is made of, decided before the warp is made: the warp is held
/// still along the laid-out ones.
enum Course {
    /// Along a line, which gives its points.
    LineBorne,
    /// A grown border, through `control`, which takes `wobble` of the warp.
    Grown { control: Vec<Point>, wobble: f64 },
    /// A laid-out border, through `control` and straightened to `straight`.
    Laid {
        control: Vec<Point>,
        straight: Vec<Point>,
    },
}

/// Every chain found, and what each is made of, before the warp.
pub(crate) struct Plan {
    graph: Graph,
    walks: Vec<Walk>,
    courses: Vec<Course>,
}

impl Plan {
    pub(crate) fn new(grounds: &Grounds, patches: &Patches, links: &Links) -> Plan {
        let graph = Graph::new(grounds, links);
        let mut used = vec![false; graph.units.len()];
        let mut walks = Vec::new();
        // Chains that run from junction to junction first, then what is left is closed.
        let starts: Vec<(Node, usize)> = graph
            .at_node
            .iter()
            .filter(|(node, _)| graph.is_junction(**node))
            .flat_map(|(node, incident)| incident.iter().map(|index| (*node, *index)))
            .collect();
        for (node, first) in starts {
            if !used[first] {
                walks.push(trace(&graph, &mut used, node, first));
            }
        }
        for first in 0..graph.units.len() {
            if !used[first] {
                walks.push(trace(&graph, &mut used, graph.units[first].ends.0, first));
            }
        }
        let courses = walks
            .iter()
            .map(|walk| {
                let first_unit = graph.units[walk.units[0]];
                if first_unit.is_line_borne() {
                    return Course::LineBorne;
                }
                let grounds = first_unit.sides_from(walk.nodes[0]);
                let control = free_control(walk);
                if !is_laid_out(grounds.0, grounds.1) {
                    return Course::Grown {
                        control,
                        wobble: 1.0,
                    };
                }
                let straight = straight::straighten(&control, walk.closed);
                let beside_small_patch = first_unit
                    .beside
                    .iter()
                    .any(|sixth| patches.sixth_count(*sixth) < SMALLEST_LAID_OUT_PATCH);
                let goes_round = walk.closed || straight::turning(&straight).abs() > ROUND;
                if beside_small_patch && goes_round {
                    // A fence all the way round is rounder than a shore.
                    let wobble = if walk.closed { FIELD_WOBBLE } else { 1.0 };
                    Course::Grown { control, wobble }
                } else {
                    Course::Laid { control, straight }
                }
            })
            .collect();
        Plan {
            graph,
            walks,
            courses,
        }
    }

    /// The segments of the laid-out borders, as they will be drawn: the warp
    /// is held still along them.
    pub(crate) fn held_segments(&self) -> Vec<(Point, Point)> {
        let mut segments = Vec::new();
        for (course, walk) in self.courses.iter().zip(&self.walks) {
            let Course::Laid { straight, .. } = course else {
                continue;
            };
            segments.extend(straight.windows(2).map(|pair| (pair[0], pair[1])));
            if walk.closed && straight.len() > 2 {
                segments.push((straight[straight.len() - 1], straight[0]));
            }
        }
        segments
    }

    /// The chains, with the geometry the lines, the ponds and the warp allow.
    pub(crate) fn build(
        self,
        lines: &[Line],
        ponds: &[Pool],
        bounds: (Point, Point),
        warp: &Warp,
    ) -> Vec<Chain> {
        let stretches = Stretches::new(lines);
        let rim: Vec<[Point; 2]> = self
            .graph
            .rim_segments
            .iter()
            .map(|(start, end)| [*start, *end])
            .collect();
        let mut kept: Vec<Obstacle> = lines
            .iter()
            .map(|line| Obstacle {
                points: &line.points,
                closed: line.closed,
                clearance: line.width / 2.0 + LINE_CLEARANCE,
            })
            .collect();
        kept.extend(ponds.iter().map(|pond| Obstacle {
            points: &pond.outline,
            closed: true,
            clearance: POND_CLEARANCE,
        }));
        kept.extend(rim.iter().map(|segment| Obstacle {
            points: segment,
            closed: false,
            clearance: RIM_CLEARANCE,
        }));

        // The grown chains as they would be smoothed, and the laid-out ones
        // as they would be straight, each held to what it must keep clear of.
        // Where a line ends, a chain that runs through that point keeps it
        // (a creek's mouth is a door of the shore).
        let line_ends: Vec<Point> = lines
            .iter()
            .filter(|line| !line.closed)
            .flat_map(|line| [line.control.first(), line.control.last()])
            .flatten()
            .copied()
            .collect();
        let mut grown_of: Vec<Option<usize>> = Vec::new();
        let mut to_grow: Vec<(&[Point], bool, f64)> = Vec::new();
        for (course, walk) in self.courses.iter().zip(&self.walks) {
            match course {
                Course::Grown { control, wobble } => {
                    grown_of.push(Some(to_grow.len()));
                    to_grow.push((control, walk.closed, *wobble));
                }
                Course::LineBorne | Course::Laid { .. } => grown_of.push(None),
            }
        }
        // Each chain is smoothed on its own, so they are made on every core
        // (14 ms to 4 ms on a 70x70 start map).
        let mut grown: Vec<Grown> = in_parallel(&to_grow, |(control, closed, wobble)| {
            Grown::new(control, *closed, &line_ends, warp, *wobble)
        });
        let (laid_out, drawn) = laid_out_lines(&self, &grown, &grown_of, &kept, bounds);
        let mut fixed: Vec<Obstacle> = Vec::new();
        for ((course, walk), line) in self.courses.iter().zip(&self.walks).zip(&laid_out) {
            if matches!(course, Course::Laid { .. }) {
                fixed.push(Obstacle {
                    points: line,
                    closed: walk.closed,
                    clearance: CHAIN_CLEARANCE,
                });
            }
        }
        let mut all_kept: Vec<Obstacle> = kept
            .iter()
            .map(|obstacle| Obstacle {
                points: obstacle.points,
                closed: obstacle.closed,
                clearance: obstacle.clearance,
            })
            .collect();
        all_kept.extend(fixed);
        settle::settle(&mut grown, &all_kept, bounds, warp);

        let mut chains = Vec::with_capacity(self.walks.len());
        for (index, walk) in self.walks.iter().enumerate() {
            let first_unit = self.graph.units[walk.units[0]];
            let grounds = first_unit.sides_from(walk.nodes[0]);
            let mut segments = Vec::new();
            for (position, unit_index) in walk.units.iter().enumerate() {
                segments.extend(self.graph.units[*unit_index].segments_from(walk.nodes[position]));
            }
            let (border, control, line) = match &self.courses[index] {
                Course::LineBorne => {
                    let mut line = line_borne_points(&self.graph, walk, lines, &stretches);
                    if walk.closed {
                        line.pop();
                    }
                    (None, line.clone(), line)
                }
                Course::Grown { control, .. } => {
                    let found = grown_of[index].expect("a grown chain is smoothed");
                    (
                        Some(meet(grounds.0, grounds.1)),
                        control.clone(),
                        std::mem::take(&mut grown[found].line),
                    )
                }
                Course::Laid { control, .. } => (
                    Some(meet(grounds.0, grounds.1)),
                    control.clone(),
                    laid_out[index].clone(),
                ),
            };
            chains.push(Chain {
                border,
                grounds,
                closed: walk.closed,
                control,
                line,
                segments,
                drawn: drawn[index],
            });
        }
        chains
    }
}

/// How far a chain keeps from a line, beside half its width, in metres.
const LINE_CLEARANCE: f64 = 2.0;
/// How far a chain keeps from a pond's outline, in metres.
const POND_CLEARANCE: f64 = 2.0;
/// How far a chain keeps from the rim of the map, in metres.
const RIM_CLEARANCE: f64 = 1.0;

/// The most rounds the laid-out chains are checked against each other as they
/// are. Every round but the last makes a straight chain cornered or ends the
/// checking, so this is only reached by a map where chain after chain needs
/// its corner because of the one before.
const MOST_ROUNDS: usize = 6;

/// The points of every laid-out chain (an empty list for the others) and how
/// each is drawn: its straight stretches through the end nodes, or, if those
/// would break the rule of `obstacles`, the same with one corner added or
/// moved, or, if that would too, the chain through its doors as it always was.
fn laid_out_lines(
    plan: &Plan,
    grown: &[Grown],
    grown_of: &[Option<usize>],
    kept: &[Obstacle],
    bounds: (Point, Point),
) -> (Vec<Vec<Point>>, Vec<Option<Drawn>>) {
    let mut chosen: Vec<Vec<Point>> = Vec::new();
    let mut drawn: Vec<Option<Drawn>> = Vec::new();
    let mut doors: Vec<Option<&[Point]>> = Vec::new();
    for course in &plan.courses {
        match course {
            Course::Laid {
                control, straight, ..
            } => {
                chosen.push(straight.clone());
                drawn.push(Some(Drawn::Straight));
                doors.push(Some(control));
            }
            Course::LineBorne | Course::Grown { .. } => {
                chosen.push(Vec::new());
                drawn.push(None);
                doors.push(None);
            }
        }
    }
    // What is in the way of a chain: the lines, the ponds and the rim, the grown
    // chains, and the laid-out ones either through their doors or as `shapes` has them.
    let obstacles_with = |shapes: Option<&[Vec<Point>]>| {
        let mut set: Vec<Obstacle> = kept
            .iter()
            .map(|obstacle| Obstacle {
                points: obstacle.points,
                closed: obstacle.closed,
                clearance: obstacle.clearance,
            })
            .collect();
        for (index, walk) in plan.walks.iter().enumerate() {
            let points: &[Point] = match (grown_of[index], doors[index], shapes) {
                (Some(found), _, _) => &grown[found].baseline,
                (None, Some(control), None) => control,
                (None, Some(_), Some(shapes)) => &shapes[index],
                (None, None, _) => &[],
            };
            set.push(Obstacle {
                points,
                closed: walk.closed,
                clearance: CHAIN_CLEARANCE,
            });
        }
        obstacles::Obstacles::new(bounds, &set)
    };
    // The segments of `candidate`, a shape for chain `index`, that break the rule.
    let broken_by = |obstacles: &obstacles::Obstacles, index: usize, candidate: &[Point]| {
        let closed = plan.walks[index].closed;
        let control = doors[index].expect("a laid-out chain has doors");
        let mut broken =
            obstacles.breaks_near_meetings(candidate, closed, control, Some(kept.len() + index));
        broken.extend(obstacles::crossings_with_itself(candidate, closed));
        broken.sort_unstable();
        broken.dedup();
        broken
    };
    // The laid-out chains that are not on their doors, in order.
    let straight_ones = |drawn: &[Option<Drawn>], chosen: &[Vec<Point>]| -> Vec<usize> {
        (0..plan.courses.len())
            .filter(|index| {
                doors[*index].is_some_and(|control| {
                    drawn[*index] != Some(Drawn::Doors) && chosen[*index] != control
                })
            })
            .collect()
    };
    // The chain with one corner in the first stretch that breaks the rule, if
    // that is all it takes to keep it against every set of `against`: only an
    // open chain that is still straight is tried.
    let cornered = |against: &[&obstacles::Obstacles],
                    index: usize,
                    shape: &[Point],
                    how: Option<Drawn>,
                    broken: &[usize]| {
        if how != Some(Drawn::Straight) || plan.walks[index].closed {
            return None;
        }
        let control = doors[index].expect("a laid-out chain has doors");
        broken.iter().find_map(|segment| {
            straight::cornered(control, shape, *segment)
                .into_iter()
                .find(|bent| {
                    against
                        .iter()
                        .all(|obstacles| broken_by(obstacles, index, bent).is_empty())
                })
        })
    };

    // First against the others as they were: through their doors. A chain that
    // breaks the rule is tried with one corner, and goes back to its doors if
    // that does not keep it either.
    let through_doors = obstacles_with(None);
    let mut changed: Vec<(usize, Vec<Point>, Drawn)> = Vec::new();
    for index in straight_ones(&drawn, &chosen) {
        let broken = broken_by(&through_doors, index, &chosen[index]);
        if broken.is_empty() {
            continue;
        }
        let control = doors[index].expect("a laid-out chain has doors");
        changed.push(
            match cornered(
                &[&through_doors],
                index,
                &chosen[index],
                drawn[index],
                &broken,
            ) {
                Some(bent) => (index, bent, Drawn::Cornered),
                None => (index, control.to_vec(), Drawn::Doors),
            },
        );
    }
    for (index, points, how) in changed {
        chosen[index] = points;
        drawn[index] = Some(how);
    }
    // Then against the others as they are, in rounds. Two straight chains that
    // leave one node may both keep clear of the other's doors and not of the
    // other's straight stretch: a chain that breaks the rule now is tried with
    // one corner, which must keep it against the others as they are and
    // through their doors (what they fall back to). A round that finds no
    // corner sends what still breaks the rule back to its doors, and that is
    // the end: every other chain was checked against those.
    for round in 0..MOST_ROUNDS {
        let as_they_are = obstacles_with(Some(&chosen));
        let breaking: Vec<(usize, Vec<usize>)> = straight_ones(&drawn, &chosen)
            .into_iter()
            .map(|index| (index, broken_by(&as_they_are, index, &chosen[index])))
            .filter(|(_, broken)| !broken.is_empty())
            .collect();
        if breaking.is_empty() {
            break;
        }
        let bent: Vec<(usize, Vec<Point>)> = if round + 1 < MOST_ROUNDS {
            breaking
                .iter()
                .filter_map(|(index, broken)| {
                    cornered(
                        &[&as_they_are, &through_doors],
                        *index,
                        &chosen[*index],
                        drawn[*index],
                        broken,
                    )
                    .map(|bent| (*index, bent))
                })
                .collect()
        } else {
            Vec::new()
        };
        if bent.is_empty() {
            for (index, _) in breaking {
                chosen[index] = doors[index].expect("a laid-out chain has doors").to_vec();
                drawn[index] = Some(Drawn::Doors);
            }
            break;
        }
        for (index, points) in bent {
            chosen[index] = points;
            drawn[index] = Some(Drawn::Cornered);
        }
    }
    (chosen, drawn)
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
                stretches.arm(lines, hex, direction, from != Node::Centre(hex))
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
