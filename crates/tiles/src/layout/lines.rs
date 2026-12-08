//! Lines: the streams, ditches, canals, dikes and willow lanes that run through hexes.
//!
//! A line crosses each of its hexes from door to door. The hexes of a line
//! are cut into *pieces*: a hex with two line directions is one piece (a
//! pass, door to door), and a junction hex where three or more lines meet is
//! one piece per link (an arm, centre to door). Pieces that meet at a door
//! between two hexes of the same kind are glued; a maximal glued run is one
//! line, and a run that comes back on itself is one closed line. Where two
//! different kinds link (a ditch meeting a canal) the glue stops: they are two
//! lines that both end at the shared door.
//!
//! The control points of a line are `door, centre, door, centre, ...`. A
//! *winding* line is a spline through them with every sample warped. A
//! *straight* line skips the centre of a hex it crosses between opposite doors,
//! so a run of collinear hexes has only doors and is dead straight: it is the
//! polyline of its raw control points, and the warp is held still along it (see
//! `warp`), so it meets what it joins without any adjustment: a pond it runs to
//! keeps its centre, and a winding line that ends at one of its doors ends on
//! the raw door. The one extension is at open water: a straight line that ends
//! at a lake or the sea runs on 4.5 m past the door, as one more vertex after
//! the door, so that it reaches under the warped shore.
//!
//! Building is two steps so that the warp can be built from the raw polylines
//! of the straight lines: a `Plan` finds every run and its control points (and
//! the raw polyline of a straight one), and `Plan::into_lines` samples and
//! warps the winding ones.

use std::collections::BTreeMap;

use crate::hex::{door_point, opposite, Hex};
use crate::kinds::{rules, LineFamily, Role, TileKind};
use crate::layout::curve;
use crate::layout::ground::Grounds;
use crate::layout::links::Links;
use crate::layout::warp::Warp;
use crate::point::Point;

/// How far a straight line that ends at open water runs on past the door, in metres.
const OVERRUN: f64 = 4.5;

/// Where a line came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Laid by the tiles of a line kind.
    Tiles,
    /// Grown by a region that has tidal creeks (see `creeks`).
    Creek,
}

/// Which way the water of a water line flows along it, decided for the whole
/// network at once by `flow`. A line's points are never reordered for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Flow {
    /// Towards the last point.
    Forward,
    /// Towards the first point.
    Backward,
}

impl Flow {
    /// +1 when the water runs the way the points do, -1 when it runs against them.
    pub(crate) fn sign(self) -> f64 {
        match self {
            Flow::Forward => 1.0,
            Flow::Backward => -1.0,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Line {
    pub(crate) origin: Origin,
    /// The kind of the hexes the line runs through; for a creek, of the region that grew it.
    pub(crate) kind: TileKind,
    pub(crate) family: LineFamily,
    pub(crate) straight: bool,
    /// How wide it is, in metres.
    pub(crate) width: f64,
    /// A ring of hexes with no end.
    pub(crate) closed: bool,
    /// The points the line is made through, before any warp.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) control: Vec<Point>,
    /// The line as drawn: the warped samples of a winding line, the raw
    /// polyline of a straight one (its control points, and at open water the
    /// point 4.5 m past the door).
    pub(crate) points: Vec<Point>,
    /// Which of the points belong to which hex, in the order the line runs
    /// through them. Empty for a creek, which no border runs along.
    pub(crate) stretches: Vec<Stretch>,
    /// The way the water flows along it: `None` for a line that is not water.
    pub(crate) flow: Option<Flow>,
}

/// The points of a line inside one hex: a pass from door to door, or an arm
/// between a junction's centre and a door. `entry` and `exit` are the doors the
/// line runs in and out by; `None` is the centre of the hex, so an arm has one
/// of each. `first` and `last` are indices into the line's points, the stretch
/// running from `first` to `last` in the order of the line; on a closed line
/// that may wrap round past the end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stretch {
    pub(crate) hex: Hex,
    pub(crate) entry: Option<usize>,
    pub(crate) exit: Option<usize>,
    first: usize,
    last: usize,
}

/// Finds the stretch of a line that a hex's door belongs to, among all lines.
pub(crate) struct Stretches {
    by_door: BTreeMap<(Hex, usize), (usize, usize)>,
}

impl Stretches {
    pub(crate) fn new(lines: &[Line]) -> Stretches {
        let mut by_door = BTreeMap::new();
        for (line_index, line) in lines.iter().enumerate() {
            for (stretch_index, stretch) in line.stretches.iter().enumerate() {
                for door in [stretch.entry, stretch.exit].into_iter().flatten() {
                    by_door.insert((stretch.hex, door), (line_index, stretch_index));
                }
            }
        }
        Stretches { by_door }
    }

    /// The points of the line's stretch through `hex` that uses `door`, running
    /// from the door `start` (`None` is the hex's centre) to its other end. The
    /// points are the line's own, so a border drawn along it is the line.
    pub(crate) fn points(
        &self,
        lines: &[Line],
        hex: Hex,
        door: usize,
        start: Option<usize>,
    ) -> Option<Vec<Point>> {
        let (line_index, stretch_index) = *self.by_door.get(&(hex, door))?;
        let line = &lines[line_index];
        let stretch = line.stretches[stretch_index];
        let count = line.points.len();
        let mut points: Vec<Point> = if stretch.first <= stretch.last {
            line.points[stretch.first..=stretch.last].to_vec()
        } else {
            line.points[stretch.first..]
                .iter()
                .chain(&line.points[..=stretch.last])
                .copied()
                .collect()
        };
        debug_assert!(points.len() <= count);
        if stretch.entry != start {
            points.reverse();
        }
        Some(points)
    }
}

/// One hex's share of a line: a pass from door to door, or an arm from the
/// centre of a junction to one door.
#[derive(Clone, Copy, Debug)]
enum Piece {
    Pass {
        hex: Hex,
        first: usize,
        second: usize,
    },
    Arm {
        hex: Hex,
        direction: usize,
    },
}

impl Piece {
    fn hex(self) -> Hex {
        match self {
            Piece::Pass { hex, .. } | Piece::Arm { hex, .. } => hex,
        }
    }
}

/// What a run of pieces ends at.
#[derive(Clone, Copy, Debug)]
enum End {
    /// At a door where the line simply stops: a tail, the map's rim, or a door
    /// shared with a line of another kind.
    Tail,
    /// At the centre of a pond.
    Pond(Hex),
    /// At a door on the shore of open water.
    Open,
    /// At the centre of a junction.
    Junction,
}

/// A piece in a run, with the doors it is entered and left by (an arm has one).
#[derive(Clone, Copy, Debug)]
struct Step {
    piece: usize,
    entry: Option<usize>,
    exit: Option<usize>,
}

struct Run {
    steps: Vec<Step>,
    closed: bool,
}

/// A step's share of the control points: `first` and `last` index them, and
/// on a closed run the first step's `first` is the last control point.
struct Span {
    hex: Hex,
    entry: Option<usize>,
    exit: Option<usize>,
    first: usize,
    last: usize,
}

/// What a run is made through.
struct Control {
    points: Vec<Point>,
    ends: [End; 2],
    spans: Vec<Span>,
}

struct Network<'a> {
    grounds: &'a Grounds,
    links: &'a Links,
    pieces: Vec<Piece>,
    by_door: BTreeMap<(Hex, usize), usize>,
}

impl<'a> Network<'a> {
    fn new(grounds: &'a Grounds, links: &'a Links) -> Network<'a> {
        let mut pieces = Vec::new();
        let mut by_door = BTreeMap::new();
        for (hex, line_hex) in links.hexes() {
            if line_hex.is_junction() {
                for &direction in &line_hex.links {
                    by_door.insert((hex, direction), pieces.len());
                    pieces.push(Piece::Arm { hex, direction });
                }
            } else {
                let directions = line_hex.directions();
                let (first, second) = (directions[0], directions[1]);
                by_door.insert((hex, first), pieces.len());
                by_door.insert((hex, second), pieces.len());
                pieces.push(Piece::Pass { hex, first, second });
            }
        }
        Network {
            grounds,
            links,
            pieces,
            by_door,
        }
    }

    /// The piece glued to `piece` at its door `door`, and the door of that
    /// piece it is glued by; `None` where the line stops.
    fn glued(&self, piece: usize, door: usize) -> Option<(usize, usize)> {
        let hex = self.pieces[piece].hex();
        let line_hex = self.links.get(hex)?;
        if !line_hex.links.contains(&door) {
            return None;
        }
        let neighbour = hex.neighbour(door);
        let back = opposite(door);
        let other = self.links.get(neighbour)?;
        if other.kind != line_hex.kind || !other.links.contains(&back) {
            return None;
        }
        self.by_door
            .get(&(neighbour, back))
            .map(|found| (*found, back))
    }

    fn other_door(&self, piece: usize, door: usize) -> usize {
        match self.pieces[piece] {
            Piece::Pass { first, second, .. } => {
                if door == first {
                    second
                } else {
                    first
                }
            }
            Piece::Arm { direction, .. } => direction,
        }
    }

    /// What the line ends at when it leaves `hex` through `door`.
    fn end_at(&self, hex: Hex, door: usize) -> End {
        let linked = self
            .links
            .get(hex)
            .is_some_and(|line_hex| line_hex.links.contains(&door));
        if !linked {
            return End::Tail;
        }
        let neighbour = hex.neighbour(door);
        match self
            .grounds
            .kind(neighbour)
            .map(|kind| (kind, rules(kind).role))
        {
            Some((_, Role::Pool(_))) => End::Pond(neighbour),
            Some((_, Role::OpenWater(_))) => End::Open,
            Some((_, Role::Line(_) | Role::Ground(_))) | None => End::Tail,
        }
    }

    /// The run of pieces through `start`: found by walking back to where it
    /// begins, then forward to where it ends.
    fn run_through(&self, start: usize, visited: &mut [bool]) -> Run {
        let mut current = start;
        let mut entry = None;
        let mut closed = false;
        if let Piece::Pass { first, .. } = self.pieces[start] {
            let mut towards_previous = first;
            loop {
                match self.glued(current, towards_previous) {
                    None => {
                        entry = Some(towards_previous);
                        break;
                    }
                    Some((previous, _)) if previous == start => {
                        closed = true;
                        current = start;
                        entry = Some(first);
                        break;
                    }
                    Some((previous, door)) => match self.pieces[previous] {
                        Piece::Arm { .. } => {
                            current = previous;
                            entry = None;
                            break;
                        }
                        Piece::Pass { .. } => {
                            current = previous;
                            towards_previous = self.other_door(previous, door);
                        }
                    },
                }
            }
        }

        let first_piece = current;
        let mut steps = Vec::new();
        loop {
            visited[current] = true;
            let exit = match self.pieces[current] {
                Piece::Pass { .. } => entry.map(|door| self.other_door(current, door)),
                Piece::Arm { direction, .. } => steps.is_empty().then_some(direction),
            };
            steps.push(Step {
                piece: current,
                entry,
                exit,
            });
            let Some(exit) = exit else { break };
            match self.glued(current, exit) {
                Some((next, door)) if next != first_piece => {
                    current = next;
                    entry = Some(door);
                }
                _ => break,
            }
        }
        Run { steps, closed }
    }

    /// The control points of a run, what it ends at at each end, and which
    /// control points each step owns.
    fn control_points(&self, run: &Run, straight: bool) -> Control {
        let first = run.steps[0];
        let last = run.steps[run.steps.len() - 1];
        let mut control = Vec::new();
        // The control point of the door the next step is entered by.
        let mut entry_point: Option<usize> = None;
        let start_end = match (run.closed, first.entry) {
            (true, _) => End::Tail,
            (false, Some(entry)) => {
                let hex = self.pieces[first.piece].hex();
                let end = self.end_at(hex, entry);
                if let End::Pond(pond) = end {
                    control.push(pond.centre());
                }
                entry_point = Some(control.len());
                control.push(door_point(hex.door_key(entry)));
                end
            }
            (false, None) => {
                entry_point = Some(control.len());
                control.push(self.pieces[first.piece].hex().centre());
                End::Junction
            }
        };
        let mut spans = Vec::new();
        for step in &run.steps {
            let hex = self.pieces[step.piece].hex();
            let begins = entry_point.unwrap_or(usize::MAX);
            let ends_at = match (step.entry, step.exit) {
                (Some(entry), Some(exit)) => {
                    if !(straight && exit == opposite(entry)) {
                        control.push(hex.centre());
                    }
                    control.push(door_point(hex.door_key(exit)));
                    control.len() - 1
                }
                (None, Some(exit)) => {
                    control.push(door_point(hex.door_key(exit)));
                    control.len() - 1
                }
                (Some(_), None) => {
                    control.push(hex.centre());
                    control.len() - 1
                }
                (None, None) => begins,
            };
            spans.push(Span {
                hex,
                entry: step.entry,
                exit: step.exit,
                first: begins,
                last: ends_at,
            });
            entry_point = Some(ends_at);
        }
        if run.closed {
            // The first step is entered by the door the last one leaves by,
            // which is the last control point.
            spans[0].first = control.len() - 1;
        }
        let end_end = match (run.closed, last.exit) {
            (true, _) => End::Tail,
            (false, Some(exit)) => {
                let hex = self.pieces[last.piece].hex();
                let end = self.end_at(hex, exit);
                if let End::Pond(pond) = end {
                    control.push(pond.centre());
                }
                end
            }
            (false, None) => End::Junction,
        };
        Control {
            points: control,
            ends: [start_end, end_end],
            spans,
        }
    }
}

/// A line found but not yet sampled: its control points and, for a straight
/// line, its raw polyline.
struct Planned {
    kind: TileKind,
    family: LineFamily,
    straight: bool,
    width: f64,
    closed: bool,
    control: Vec<Point>,
    /// For a straight line: what is drawn, which the warp is held still along.
    polyline: Vec<Point>,
    /// Where the first control point is in the polyline: 1 when the line runs
    /// on into open water in front of it, otherwise 0.
    polyline_start: usize,
    spans: Vec<Span>,
}

/// Every line of the tile kinds, found but not yet warped.
pub(crate) struct Plan {
    planned: Vec<Planned>,
}

impl Plan {
    pub(crate) fn new(grounds: &Grounds, links: &Links) -> Plan {
        let network = Network::new(grounds, links);
        let mut visited = vec![false; network.pieces.len()];
        let mut planned = Vec::new();
        for start in 0..network.pieces.len() {
            if visited[start] {
                continue;
            }
            let run = network.run_through(start, &mut visited);
            let hex = network.pieces[start].hex();
            let Some(line_hex) = links.get(hex) else {
                continue;
            };
            let line_rules = line_hex.rules;
            let control = network.control_points(&run, line_rules.straight);
            let (polyline, polyline_start) = if line_rules.straight {
                with_overrun(&control.points, run.closed, control.ends)
            } else {
                (Vec::new(), 0)
            };
            planned.push(Planned {
                kind: line_hex.kind,
                family: line_rules.family,
                straight: line_rules.straight,
                width: line_rules.width,
                closed: run.closed,
                control: control.points,
                polyline,
                polyline_start,
                spans: control.spans,
            });
        }
        Plan { planned }
    }

    /// The segments of every straight line, raw: the warp is held still along them.
    pub(crate) fn held_segments(&self) -> Vec<(Point, Point)> {
        let mut segments = Vec::new();
        for line in self.planned.iter().filter(|line| line.straight) {
            segments.extend(line.polyline.windows(2).map(|pair| (pair[0], pair[1])));
            if line.closed && line.polyline.len() > 2 {
                segments.push((line.polyline[line.polyline.len() - 1], line.polyline[0]));
            }
        }
        segments
    }

    /// The lines: the raw polyline of a straight one, the warped samples of a winding one.
    pub(crate) fn into_lines(self, warp: &Warp) -> Vec<Line> {
        self.planned
            .into_iter()
            .map(|planned| {
                // Where each control point is among the points.
                let (points, at_control): (Vec<Point>, Vec<usize>) = if planned.straight {
                    let at_control = (0..planned.control.len())
                        .map(|index| index + planned.polyline_start)
                        .collect();
                    (planned.polyline, at_control)
                } else {
                    let sampled = curve::sample(&planned.control, planned.closed);
                    let points = sampled
                        .points
                        .into_iter()
                        .map(|point| warp.apply(point))
                        .collect();
                    (points, sampled.at_control)
                };
                let stretches = planned
                    .spans
                    .iter()
                    .map(|span| Stretch {
                        hex: span.hex,
                        entry: span.entry,
                        exit: span.exit,
                        first: at_control[span.first],
                        last: at_control[span.last],
                    })
                    .collect();
                Line {
                    origin: Origin::Tiles,
                    kind: planned.kind,
                    family: planned.family,
                    straight: planned.straight,
                    width: planned.width,
                    closed: planned.closed,
                    control: planned.control,
                    points,
                    stretches,
                    flow: None,
                }
            })
            .collect()
    }
}

/// The polyline of a straight line: its control points, with one more vertex
/// past the door at each end that runs into open water, and where the first
/// control point is in it.
fn with_overrun(control: &[Point], closed: bool, ends: [End; 2]) -> (Vec<Point>, usize) {
    let mut points = control.to_vec();
    if closed || points.len() < 2 {
        return (points, 0);
    }
    let last = points.len() - 1;
    let beyond = |door: Point, inner: Point| {
        let along = door - inner;
        let length = along.length();
        (length > 0.0).then(|| door + along * (OVERRUN / length))
    };
    if matches!(ends[1], End::Open) {
        if let Some(point) = beyond(control[last], control[last - 1]) {
            points.push(point);
        }
    }
    let mut start = 0;
    if matches!(ends[0], End::Open) {
        if let Some(point) = beyond(control[0], control[1]) {
            points.insert(0, point);
            start = 1;
        }
    }
    (points, start)
}
