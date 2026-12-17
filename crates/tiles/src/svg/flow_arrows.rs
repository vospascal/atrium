//! Which way the water flows, as small quiet chevrons along every water line.
//!
//! One for about every `SPACING` metres of line, and one at least for every
//! line longer than `LONGEST_WITHOUT`, placed where the line is not under open
//! water or a pond (a straight line runs on under the shore, and an arrow there
//! would be drawn over the lake). A chevron points the way the water runs, which
//! is the line's tangent there turned by its `Flow`. Where they are is decided
//! in the map's own coordinates (`chevrons`) and only then projected, so the
//! placing is tested by number and the two views agree.

use crate::kinds::{rules, Role};
use crate::layout::{Layout, Line};
use crate::parallel::{in_parallel, runs};
use crate::point::Point;

use super::drawing::Drawing;
use super::format::{number, path_data};
use super::palette::{FLOW_ARROW, FLOW_ARROW_OPACITY, FLOW_ARROW_WIDTH};
use super::sheet::{Group, Paint, Part, PathShape};

/// About how far apart the chevrons of a line are, in metres.
const SPACING: f64 = 15.0;
/// A line this short or shorter has no chevron, in metres.
const LONGEST_WITHOUT: f64 = 8.0;
/// How far a chevron is moved along the line to find dry ground, in steps of this many metres.
const SEARCH_STEP: f64 = 0.5;

/// How many lines one job looks for chevrons along (see `parallel::runs`).
const LINES_PER_JOB: usize = 4;

/// A chevron, in the map's coordinates: it points along `direction`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Chevron {
    /// The middle of the chevron, on the line.
    pub(super) centre: Point,
    /// The unit vector of the way the water runs.
    pub(super) direction: Point,
    /// How far across the chevron is, in metres.
    pub(super) size: f64,
}

impl Chevron {
    /// The three points of the chevron, an arm, the tip and the other arm: a
    /// right angle at the tip, as wide as `size` and half as deep, the middle
    /// halfway between the tip and the line that joins the arms.
    pub(super) fn points(&self) -> [Point; 3] {
        let half = self.size / 2.0;
        let across = Point::new(-self.direction.y, self.direction.x);
        let back = self.centre - self.direction * (half / 2.0);
        [
            back + across * half,
            self.centre + self.direction * (half / 2.0),
            back - across * half,
        ]
    }
}

/// How far across the chevron of a line of `width` metres is: a third of the
/// width, within what can be seen and what a canal can carry.
fn size_for(width: f64) -> f64 {
    (width * 0.4).clamp(0.8, 1.6)
}

fn in_standing_water(layout: &Layout, point: Point) -> bool {
    layout.regions.iter().any(|region| {
        matches!(rules(region.ground).role, Role::OpenWater(_)) && point.inside(&region.rings)
    }) || layout
        .ponds
        .iter()
        .any(|pond| point.inside(std::slice::from_ref(&pond.outline)))
}

/// The point `along` metres from the start of the polyline `points` and the
/// unit tangent of its segment there.
fn at_distance(points: &[Point], along: f64) -> (Point, Point) {
    let mut left = along;
    for step in points.windows(2) {
        let length = step[0].distance(step[1]);
        if length < 1e-9 {
            continue;
        }
        if left <= length {
            let direction = (step[1] - step[0]) * (1.0 / length);
            return (step[0] + direction * left, direction);
        }
        left -= length;
    }
    // Past the end (rounding): the last segment's end.
    let last = points.len() - 1;
    let direction =
        (points[last] - points[last - 1]) * (1.0 / points[last].distance(points[last - 1]));
    (points[last], direction)
}

fn is_dry(layout: &Layout, chevron: &Chevron) -> bool {
    !in_standing_water(layout, chevron.centre)
        && chevron
            .points()
            .iter()
            .all(|point| !in_standing_water(layout, *point))
}

/// The chevrons of one water line, none for one that is not water, has no flow or is short.
fn chevrons_of(layout: &Layout, line: &Line) -> Vec<Chevron> {
    let (true, Some(flow)) = (line.family.is_water(), line.flow) else {
        return Vec::new();
    };
    let mut points = line.points.clone();
    if line.closed {
        points.extend(line.points.first());
    }
    let length: f64 = points
        .windows(2)
        .map(|step| step[0].distance(step[1]))
        .sum();
    if length <= LONGEST_WITHOUT || points.len() < 2 {
        return Vec::new();
    }
    let count = ((length / SPACING).round() as usize).max(1);
    let share = length / count as f64;
    let size = size_for(line.width);
    let chevron_at = |along: f64| {
        let (centre, tangent) = at_distance(&points, along.clamp(0.0, length));
        Chevron {
            centre,
            direction: tangent * flow.sign(),
            size,
        }
    };
    let mut chevrons = Vec::new();
    for index in 0..count {
        let middle = (index as f64 + 0.5) * share;
        // The middle of its share of the line, or the dry place nearest to it within the share.
        let steps = (share / 2.0 / SEARCH_STEP) as usize;
        let found = (0..=steps).find_map(|step| {
            [
                middle,
                middle - step as f64 * SEARCH_STEP,
                middle + step as f64 * SEARCH_STEP,
            ]
            .into_iter()
            .map(chevron_at)
            .find(|chevron| is_dry(layout, chevron))
        });
        chevrons.extend(found);
    }
    chevrons
}

/// Every chevron of the map, line by line. The lines do not depend on one another, so a few at a
/// time are done on every core and put together in the order of the lines (19 ms at 70x70 tiles
/// when done one after the other).
pub(super) fn chevrons(layout: &Layout) -> Vec<Chevron> {
    in_parallel(&runs(layout.lines.len(), LINES_PER_JOB), |lines| {
        lines
            .clone()
            .flat_map(|line| chevrons_of(layout, &layout.lines[line]))
            .collect::<Vec<Chevron>>()
    })
    .into_iter()
    .flatten()
    .collect()
}

/// The chevrons, over the water lines and the open water: thin, round, and
/// see-through, so that they are read and not looked at.
pub(super) fn arrows(drawing: &Drawing) -> Option<Group> {
    let arrows = chevrons(drawing.layout)
        .iter()
        .map(|chevron| {
            let points = chevron.points().map(|point| drawing.at(point, 0.0));
            PathShape::shape(
                format!(
                    "fill=\"none\" stroke=\"{FLOW_ARROW}\" stroke-width=\"{}\" stroke-opacity=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
                    number(FLOW_ARROW_WIDTH),
                    number(FLOW_ARROW_OPACITY)
                ),
                Paint::Line,
                vec![Part::line(points.to_vec(), false)],
            )
        })
        .collect();
    Group::clipped(arrows)
}

/// The legend's sample: one chevron pointing right, 3 m wide.
pub(super) fn sample(x: f64, y: f64) -> String {
    let chevron = Chevron {
        centre: Point::new(x + 1.5, y - 1.5),
        direction: Point::new(1.0, 0.0),
        size: 2.0,
    };
    format!(
        "<path d=\"{}\" fill=\"none\" stroke=\"{FLOW_ARROW}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>\n",
        path_data(&chevron.points(), false),
        number(FLOW_ARROW_WIDTH * 1.5)
    )
}
