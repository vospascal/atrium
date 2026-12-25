//! How a border is drawn along its chain.

use crate::meet::Border;
use crate::point::Point;

use super::format::number;
use super::palette::{OUTLINE, OUTLINE_WIDTH};

/// A stroke along a chain.
#[derive(Clone, Copy)]
pub(super) struct BorderStyle {
    pub(super) colour: &'static str,
    pub(super) width: f64,
    /// A dash pattern, in metres.
    pub(super) dash: Option<&'static str>,
    /// Round caps: with a dash pattern of tiny dashes, dots.
    pub(super) round: bool,
}

impl BorderStyle {
    /// Whether the stroke is drawn as a ribbon that comes to a point at each
    /// end (see `tapered`): a solid stroke with square ends. A dashed one has
    /// no long end to stick out, and a round-capped one is already rounded.
    pub(super) fn tapers(&self) -> bool {
        self.dash.is_none() && !self.round
    }
}

/// What a border looks like on the map.
pub(super) enum BorderDrawing {
    /// Only the thin dark line: what stands there is drawn elsewhere (the
    /// clumps of reeds).
    LineOnly,
    /// The thin dark line and a stroke over it.
    Stroke(BorderStyle),
}

/// Fade is nothing: nothing stands there.
pub(super) fn border_drawing(border: Border) -> Option<BorderDrawing> {
    let style = |colour, width, dash, round| {
        Some(BorderDrawing::Stroke(BorderStyle {
            colour,
            width,
            dash,
            round,
        }))
    };
    match border {
        // the fence's timber is stood by a consumer (`Pieces::props`)
        Border::Fence => Some(BorderDrawing::LineOnly),
        Border::Hedge => style("#4f6a2c", 2.2, None, true),
        Border::Verge => style("#cfd58a", 2.5, None, false),
        Border::Scrub => style("#6f8a45", 1.6, Some("0.1 1.4"), true),
        Border::Reeds => Some(BorderDrawing::LineOnly),
        Border::Alders => style("#55705a", 2.4, None, false),
        Border::Peat => style("#8a6f5a", 2.4, Some("3 1.5"), false),
        Border::Beach => style("#f3ead0", 3.0, None, false),
        Border::Mud => style("#8f8468", 2.4, Some("3 1.5"), false),
        Border::Dike => style("#8f9a4c", 5.0, None, false),
        Border::Fade => None,
    }
}

/// The outline of a ribbon of `width` along `points` that comes to a point at
/// both ends, widening over a stretch of `width` (or half the line, if it is
/// shorter than two of those). Empty if the line has no length.
///
/// The ends of a stroke with butt caps are cut square across the line. Where a
/// border ends at a junction, the border beside it leaves at an angle, so the
/// corners of the square end stick out over it, and a short border (one half
/// edge between two junctions is only a little longer than the 5 m of a dike
/// is wide) was a wide block. The ribbon has no corner at its ends: the first
/// and the last point of the line are points of the outline itself.
pub(super) fn tapered(points: &[Point], width: f64) -> Vec<Point> {
    let mut along = vec![0.0];
    for pair in points.windows(2) {
        along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
    }
    let length = along.last().copied().unwrap_or(0.0);
    if points.len() < 2 || length <= 0.0 {
        return Vec::new();
    }
    let taper = width.min(length / 2.0);
    let mut left = Vec::new();
    let mut right = Vec::new();
    for (index, point) in points.iter().enumerate() {
        let before = points[index.saturating_sub(1)];
        let after = points[(index + 1).min(points.len() - 1)];
        let direction = after - before;
        let size = direction.length();
        if size == 0.0 {
            continue;
        }
        let normal = Point::new(-direction.y / size, direction.x / size);
        let to_end = along[index].min(length - along[index]);
        let half = width / 2.0 * (std::f64::consts::FRAC_PI_2 * (to_end / taper).min(1.0)).sin();
        left.push(*point + normal * half);
        right.push(*point - normal * half);
    }
    // The ends have no width, so left and right are one point there.
    let inner = right.len().saturating_sub(2);
    left.extend(right.into_iter().rev().skip(1).take(inner));
    left
}

/// The thin dark line every drawn border has, in the style of a stroke.
pub(super) fn outline_style() -> BorderStyle {
    BorderStyle {
        colour: OUTLINE,
        width: OUTLINE_WIDTH,
        dash: None,
        round: true,
    }
}

/// The attributes of a stroke in the style of `style` but in `colour`.
pub(super) fn stroke_attributes(style: &BorderStyle, colour: &str) -> String {
    let mut attributes = format!(
        "fill=\"none\" stroke=\"{colour}\" stroke-width=\"{}\"",
        number(style.width)
    );
    if let Some(dash) = style.dash {
        attributes.push_str(&format!(" stroke-dasharray=\"{dash}\""));
    }
    if style.round {
        attributes.push_str(" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
    }
    attributes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn along_the_east(length: f64) -> Vec<Point> {
        let count = (length / 1.5).ceil() as usize;
        (0..=count)
            .map(|index| Point::new(length * index as f64 / count as f64, 0.0))
            .collect()
    }

    #[test]
    fn a_short_ribbon_comes_to_a_point_at_both_ends_and_sticks_out_nowhere() {
        // One half-edge of a sea dike: 6.7 m long, drawn 5 m wide.
        let line = along_the_east(6.7);
        let outline = tapered(&line, 5.0);
        assert!(outline.contains(&line[0]) && outline.contains(line.last().unwrap()));
        assert!(outline.iter().all(|corner| (0.0..=6.7).contains(&corner.x)));
        let widest = outline
            .iter()
            .map(|corner| corner.y.abs())
            .fold(0.0, f64::max);
        assert!(widest <= 2.5 + 1e-9 && widest > 2.0, "{widest}");
        // No point has more width than the line is long enough to have grown.
        for corner in &outline {
            let from_an_end = corner.x.min(6.7 - corner.x);
            assert!(
                corner.y.abs()
                    <= 2.5 * (std::f64::consts::FRAC_PI_2 * from_an_end / 3.35).sin() + 1e-9
            );
        }
    }

    #[test]
    fn a_long_ribbon_is_full_width_between_its_ends() {
        let outline = tapered(&along_the_east(60.0), 3.0);
        for corner in &outline {
            if (3.0..=57.0).contains(&corner.x) {
                assert!((corner.y.abs() - 1.5).abs() < 1e-9, "{corner:?}");
            } else {
                assert!(corner.y.abs() < 1.5 - 1e-9 || corner.x == 3.0 || corner.x == 57.0);
            }
        }
        // Left side forwards, right side back: the outline is one ring with no repeated point.
        let mut sorted: Vec<(i64, i64)> = outline
            .iter()
            .map(|corner| ((corner.x * 1e6) as i64, (corner.y * 1e6) as i64))
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), outline.len());
    }

    #[test]
    fn a_line_with_no_length_has_no_ribbon() {
        assert!(tapered(&[], 3.0).is_empty());
        assert!(tapered(&[Point::new(1.0, 1.0)], 3.0).is_empty());
        assert!(tapered(&[Point::new(1.0, 1.0), Point::new(1.0, 1.0)], 3.0).is_empty());
    }

    #[test]
    fn only_solid_square_ended_strokes_are_ribbons() {
        let ribbons: Vec<&str> = [
            Border::Fence,
            Border::Hedge,
            Border::Verge,
            Border::Scrub,
            Border::Alders,
            Border::Peat,
            Border::Beach,
            Border::Mud,
            Border::Dike,
        ]
        .into_iter()
        .filter(|border| match border_drawing(*border) {
            Some(BorderDrawing::Stroke(style)) => style.tapers(),
            Some(BorderDrawing::LineOnly) | None => false,
        })
        .map(Border::name)
        .collect();
        assert_eq!(ribbons, ["verge", "alders", "beach", "dike"]);
    }
}
