//! The chevrons of the flow, by number: where they are, which way they point,
//! how many there are, and that a map with no water has none and says nothing of them.

use super::flow_arrows::{chevrons, Chevron};
use super::palette::FLOW_ARROW;
use super::tests::{full_map, mixed_map};
use super::*;
use crate::api::TileMap;
use crate::layout::Line;
use crate::point::Point;

const LEGEND_TEXT: &str = "arrow: the way the water flows";

fn layout_of(text: &str, seed: u64) -> Layout {
    Layout::new(&TileMap::parse(text).unwrap(), seed)
}

/// The unit tangent of `line` at the point of it nearest to `point`, turned the way the water runs.
fn downstream_tangent(line: &Line, point: Point) -> Point {
    let (mut best, mut tangent) = (f64::INFINITY, Point::new(1.0, 0.0));
    for step in line.points.windows(2) {
        let distance = point.distance_to_segment(step[0], step[1]);
        let length = step[0].distance(step[1]);
        if distance < best && length > 1e-9 {
            best = distance;
            tangent = (step[1] - step[0]) * (1.0 / length);
        }
    }
    tangent * line.flow.expect("a flow").sign()
}

fn angle_between(one: Point, other: Point) -> f64 {
    (one.x * other.x + one.y * other.y)
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

fn length_of(line: &Line) -> f64 {
    line.points
        .windows(2)
        .map(|step| step[0].distance(step[1]))
        .sum::<f64>()
        + if line.closed {
            line.points[0].distance(*line.points.last().unwrap())
        } else {
            0.0
        }
}

fn water_lines(layout: &Layout) -> Vec<&Line> {
    layout
        .lines
        .iter()
        .filter(|line| line.family.is_water())
        .collect()
}

#[test]
fn every_chevron_points_within_thirty_degrees_of_the_downstream_tangent_of_the_line_it_is_on() {
    let mut seen = 0;
    for (layout, label) in [
        (layout_of("di di di di di di\n", 3), "ditch"),
        (layout_of("st st st la\n", 2), "stream"),
        (Layout::new(&mixed_map(), 1), "mixed"),
        (Layout::new(&full_map(), 2), "full"),
    ] {
        let water = water_lines(&layout);
        for chevron in chevrons(&layout) {
            // The line it is on: the water line nearest its middle.
            let line = water
                .iter()
                .min_by(|one, other| {
                    let near =
                        |line: &&&Line| chevron.centre.distance_to_line(&line.points, line.closed);
                    near(one).total_cmp(&near(other))
                })
                .unwrap();
            assert!(
                chevron.centre.distance_to_line(&line.points, line.closed) < 1e-6,
                "{label}: a chevron is off its line"
            );
            let wanted = downstream_tangent(line, chevron.centre);
            let found = angle_between(chevron.direction, wanted);
            assert!(found < 30.0, "{label}: {found} degrees");
            // And the drawn shape points the same way: from the middle of its arms to its tip.
            let [arm, tip, other] = chevron.points();
            let behind = (arm + other) * 0.5;
            let drawn = (tip - behind) * (1.0 / tip.distance(behind));
            assert!(angle_between(drawn, wanted) < 30.0, "{label}");
            seen += 1;
        }
    }
    assert!(seen > 20, "{seen}");
}

#[test]
fn a_line_has_about_one_chevron_for_every_fifteen_metres_and_one_at_least_when_longer_than_eight() {
    let layout = layout_of("di di di di di di\n", 3);
    let ditch = &layout.lines[0];
    let length = length_of(ditch);
    assert!(length > 100.0, "{length}");
    let count = chevrons(&layout).len();
    assert_eq!(count, (length / 15.0).round() as usize);
    // Spread along the line, none close to another than half the spacing.
    let found = chevrons(&layout);
    for (index, one) in found.iter().enumerate() {
        for other in &found[index + 1..] {
            assert!(one.centre.distance(other.centre) > 7.0);
        }
    }
    // Every line of a map longer than eight metres that is not under water has one.
    for (layout, label) in [
        (layout_of("st st st la\n", 2), "stream"),
        (layout_of("ca ca ca ca\n", 1), "canal"),
        (
            layout_of("pa pa pa\n pa di di\n pa pa pa\n", 4),
            "short ditch",
        ),
    ] {
        let found = chevrons(&layout);
        for line in water_lines(&layout) {
            if length_of(line) > 8.0 {
                let on_it = found
                    .iter()
                    .filter(|chevron| {
                        chevron.centre.distance_to_line(&line.points, line.closed) < 1e-6
                    })
                    .count();
                assert!(
                    on_it >= 1,
                    "{label}: a line of {} m has none",
                    length_of(line)
                );
            }
        }
    }
}

#[test]
fn no_chevron_is_in_open_water_or_a_pond() {
    let layout = layout_of("di di di di la\n", 5);
    let found = chevrons(&layout);
    assert!(!found.is_empty());
    for chevron in &found {
        for point in chevron.points().into_iter().chain([chevron.centre]) {
            for region in &layout.regions {
                if matches!(
                    crate::kinds::rules(region.ground).role,
                    crate::kinds::Role::OpenWater(_)
                ) {
                    assert!(!point.inside(&region.rings), "{point:?}");
                }
            }
        }
    }
}

#[test]
fn the_drawn_chevrons_are_the_computed_ones_and_the_legend_names_them_once() {
    let layout = layout_of("st st st la\n", 2);
    let svg = layout.svg(View::Top);
    let found = chevrons(&layout);
    let drawn: Vec<&str> = svg
        .lines()
        .filter(|line| {
            line.contains(&format!("stroke=\"{FLOW_ARROW}\"")) && line.contains("stroke-opacity")
        })
        .collect();
    assert_eq!(drawn.len(), found.len());
    for (line, chevron) in drawn.iter().zip(&found) {
        let data = line
            .split("d=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        let numbers: Vec<f64> = data
            .replace(['M', 'L'], " ")
            .replace(',', " ")
            .split_whitespace()
            .map(|word| word.parse().unwrap())
            .collect();
        assert_eq!(numbers.len(), 6);
        let (arms_x, arms_y) = (
            (numbers[0] + numbers[4]) / 2.0,
            (numbers[1] + numbers[5]) / 2.0,
        );
        let (east, north) = (numbers[2] - arms_x, numbers[3] - arms_y);
        let length = east.hypot(north);
        let drawn_direction = Point::new(east / length, north / length);
        assert!(angle_between(drawn_direction, chevron.direction) < 2.0);
    }
    assert_eq!(svg.matches(LEGEND_TEXT).count(), 1);
    // The same in the tilted view: the same number of chevrons, and the legend.
    let tilted = layout.svg(View::Tilted);
    assert_eq!(tilted.matches(LEGEND_TEXT).count(), 1);
    assert_eq!(
        tilted
            .lines()
            .filter(|line| line.contains(&format!("stroke=\"{FLOW_ARROW}\""))
                && line.contains("stroke-opacity"))
            .count(),
        found.len()
    );
}

#[test]
fn a_map_with_no_water_line_has_no_chevron_and_no_legend_line_for_them() {
    for text in ["pa pa pa\n pa pa pa\n", "pa la pa\n pa po pa\n"] {
        let layout = layout_of(text, 1);
        assert!(chevrons(&layout).is_empty());
        for view in [View::Top, View::Tilted] {
            let svg = layout.svg(view);
            assert!(!svg.contains(FLOW_ARROW), "{text}");
            assert!(!svg.contains(LEGEND_TEXT), "{text}");
        }
    }
}

#[test]
fn a_chevron_is_a_right_angle_across_the_size_with_its_tip_ahead_of_its_middle() {
    let chevron = Chevron {
        centre: Point::new(10.0, 5.0),
        direction: Point::new(0.0, 1.0),
        size: 1.0,
    };
    let [arm, tip, other] = chevron.points();
    assert!(tip.distance(Point::new(10.0, 5.25)) < 1e-12);
    assert!((arm.distance(other) - 1.0).abs() < 1e-12);
    assert!(((arm + other) * 0.5).distance(Point::new(10.0, 4.75)) < 1e-12);
    // The angle at the tip is a right angle.
    let (first, second) = (arm - tip, other - tip);
    assert!((first.x * second.x + first.y * second.y).abs() < 1e-12);
}
