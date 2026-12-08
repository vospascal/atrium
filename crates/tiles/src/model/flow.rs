//! Which way the water moves at a point, and how fast: a vector in metres per
//! second, east and north, read from the water lines the layout decided the
//! flow of (`layout/flow`). Pure, so it is tested by number.
//!
//! The nearest water line whose reach covers the point gives it: the reach is
//! half the line's width plus `FADE`. The direction is the line's tangent at the
//! nearest point, turned the way the water runs. The size is the line's speed
//! (`Channel::speed`, the speed of its middle) in a profile that is fastest in
//! the middle and half as fast at the bank, `1 - 0.5 (across / half)^2`, and
//! that falls smoothly to nothing `FADE` past the bank. A point no line reaches
//! has no flow, which is every point of a lake or the sea.

use crate::kinds::LineFamily;
use crate::layout::Line;
use crate::point::{smoothstep, Point};

/// How far past the bank the flow dies away, in metres.
pub(super) const FADE: f64 = 1.5;

/// How the speed at the bank compares with the speed in the middle.
const BANK_SHARE: f64 = 0.5;

/// The point of `line` nearest to `point`: how far away it is and the unit
/// tangent there, in the direction of the line's points.
fn nearest(line: &Line, point: Point) -> Option<(f64, Point)> {
    let mut best: Option<(f64, Point)> = None;
    for step in line.points.windows(2) {
        let along = step[1] - step[0];
        let length = along.length();
        if length < 1e-9 {
            continue;
        }
        let share = (((point - step[0]).x * along.x + (point - step[0]).y * along.y)
            / (length * length))
            .clamp(0.0, 1.0);
        let distance = point.distance(step[0] + along * share);
        if best.is_none_or(|(nearest_distance, _)| distance < nearest_distance) {
            best = Some((distance, along * (1.0 / length)));
        }
    }
    best
}

/// The speed at `across` metres from the middle of a channel of half width
/// `half` and middle speed `speed`.
fn speed_across(speed: f64, half: f64, across: f64) -> f64 {
    if across <= half {
        speed * (1.0 - BANK_SHARE * (across / half).powi(2))
    } else {
        speed * (1.0 - BANK_SHARE) * (1.0 - smoothstep(half, half + FADE, across))
    }
}

/// The flow at `point`, `(east, north)` in metres per second.
pub(super) fn flow_at(lines: &[Line], point: Point) -> [f64; 2] {
    let mut chosen: Option<(f64, f64, Point)> = None;
    for line in lines {
        let (LineFamily::Water(channel), Some(flow)) = (line.family, line.flow) else {
            continue;
        };
        let half = line.width / 2.0;
        let Some((across, tangent)) = nearest(line, point) else {
            continue;
        };
        if across > half + FADE {
            continue;
        }
        if chosen.is_none_or(|(nearest_across, _, _)| across < nearest_across) {
            let size = speed_across(channel.speed, half, across);
            chosen = Some((across, size, tangent * flow.sign()));
        }
    }
    match chosen {
        Some((_, size, direction)) => [direction.x * size, direction.y * size],
        None => [0.0, 0.0],
    }
}
