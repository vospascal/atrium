//! Where water runs into water the drawing has no bank across it.
//!
//! The tests read the shapes the layers make (`sheet`), not pixels: a bank stroke is a list of
//! parts with points, so whether it crosses the mouth of a line of water is a question of
//! whether two segments cross.

use crate::fixtures::started_layouts;
use crate::kinds::{rules, Role};
use crate::layout::Layout;
use crate::point::Point;
use crate::View;

use super::drawing::Drawing;
use super::layers::{self, Seen};
use super::palette::OUTLINE;
use super::sheet::{Group, Paint, Shape};

/// How much of the width of the line, from the middle, the cut across its mouth reaches: not to the
/// corners, where the bank stroke ends with its round cap.
const ACROSS: f64 = 0.8;

/// How far a reed reaches, in metres (the radius it is drawn with from above).
const REED_SIZE: f64 = 0.7;

/// The cut across the mouth of every line of water that runs into open water or a pond: from one
/// side of the line to the other, where the line comes to the water, with half its width.
fn mouths(layout: &Layout) -> Vec<(Point, Point, f64)> {
    let in_pond = |point: Point| layout.ponds.iter().any(|pond| pond.contains(point));
    let in_open_water = |point: Point| {
        layout
            .surface
            .ground(point)
            .is_some_and(|ground| matches!(rules(ground).role, Role::OpenWater(_)))
    };
    let mut found = Vec::new();
    for arrival in layout.surface.arrivals() {
        let tail = arrival.tail_for_test();
        let wet = |point: Point| {
            if arrival.in_open_water {
                in_open_water(point)
            } else {
                in_pond(point)
            }
        };
        let Some(first) = tail.iter().position(|point| wet(*point)) else {
            continue;
        };
        // The way the line goes where it comes to the water.
        let (before, after) = (
            tail[first.saturating_sub(1)],
            tail[(first + 1).min(tail.len() - 1)],
        );
        let along = after - before;
        let along = along * (1.0 / along.distance(Point::default()));
        let across = Point::new(-along.y, along.x);
        let half = arrival.half_for_test();
        found.push((
            tail[first] - across * (half * ACROSS),
            tail[first] + across * (half * ACROSS),
            half,
        ));
    }
    found
}

/// Whether the segments `a`-`b` and `c`-`d` cross each other.
fn cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |from: Point, to: Point, point: Point| {
        (to.x - from.x) * (point.y - from.y) - (to.y - from.y) * (point.x - from.x)
    };
    let (first, second) = (side(a, b, c) * side(a, b, d), side(c, d, a) * side(c, d, b));
    first < 0.0 && second < 0.0
}

/// Whether any stroke of the group that is drawn in the colour of the bank crosses the cut.
fn stroke_crosses(group: &Group, from: Point, to: Point) -> bool {
    group.shapes.iter().any(|shape| {
        let Shape::Path(path) = shape else {
            return false;
        };
        // Only what is stroked as a bank is: not the fill of a pond, which lies under the water.
        if path.paint == Paint::Filled
            || !path.attributes.contains(&format!("stroke=\"{OUTLINE}\""))
        {
            return false;
        }
        path.parts.iter().any(|part| {
            let mut pairs: Vec<(Point, Point)> = part
                .points
                .windows(2)
                .map(|pair| (pair[0], pair[1]))
                .collect();
            if part.closed && part.points.len() > 2 {
                pairs.push((part.points[part.points.len() - 1], part.points[0]));
            }
            pairs
                .iter()
                .any(|(start, end)| cross(*start, *end, from, to))
        })
    })
}

#[test]
fn a_stroke_that_crosses_a_cut_is_found_and_one_that_stops_at_the_corners_is_not() {
    let (from, to) = (Point::new(-2.0, 0.0), Point::new(2.0, 0.0));
    assert!(cross(Point::new(0.0, -1.0), Point::new(0.0, 1.0), from, to));
    assert!(!cross(
        Point::new(-4.0, 1.0),
        Point::new(4.0, 1.0),
        from,
        to
    ));
    assert!(!cross(Point::new(0.0, 0.5), Point::new(0.0, 1.0), from, to));
}

#[test]
fn no_bank_stroke_crosses_where_a_line_of_water_runs_into_open_water_or_a_pond() {
    let mut count = 0;
    for started in started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26) && started.seed <= 6)
    {
        let layout = &started.layout;
        let drawing = Drawing::new(layout, View::Top);
        let banks = [
            layers::borders(&drawing),
            layers::pools(&drawing, Seen::Whole),
        ];
        for (from, to, _) in mouths(layout) {
            count += 1;
            for bank in banks.iter().flatten() {
                assert!(
                    !stroke_crosses(bank, from, to),
                    "seed {}: a bank stroke crosses the mouth at {from:?}",
                    started.seed
                );
            }
        }
    }
    assert!(count >= 25, "{count} mouths");
}

#[test]
fn no_reed_stands_across_the_mouth_of_a_line_of_water() {
    for started in started_layouts()
        .iter()
        .filter(|started| (started.columns, started.rows) == (30, 26) && started.seed <= 6)
    {
        let layout = &started.layout;
        for (from, to, half) in mouths(layout) {
            let middle = (from + to) * 0.5;
            let width = (to - from) * (1.0 / from.distance(to));
            let along = Point::new(-width.y, width.x);
            for reed in &layout.reeds {
                // A reed is on the water if it is across the line by less than the half width less its
                // own size, and about the door: within 4 m of it along the line.
                let offset = *reed - middle;
                let (across, lengthways) = (
                    (offset.x * width.x + offset.y * width.y).abs(),
                    (offset.x * along.x + offset.y * along.y).abs(),
                );
                assert!(
                    across > half - REED_SIZE || lengthways > 4.0,
                    "seed {}: a reed at {reed:?} is in the mouth at {middle:?}",
                    started.seed
                );
            }
        }
    }
}
