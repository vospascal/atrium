//! How far outside its square a piece of ground still takes a shape along, in
//! one place.
//!
//! A piece is a drawing of its own square, and what is seen in it is more than
//! what lies in it: a stroke is wide, and a blur spreads. A shape that lies
//! outside the square but within the margin of it can still colour a pixel
//! inside, so it goes in the piece; one farther out cannot, so it does not.
//! The margin is what the widest stroke and the blur need, and no more, because
//! every metre of it is shapes that more than one piece has to carry.
//!
//! A line cut to the grown square ends in its margin, and a cap or an edge
//! there is outside the square, since the margin is at least half the widest
//! stroke. The blur's reach is three of its standard deviations, which is
//! where a Gaussian is under a thousandth of its height.

use crate::kinds::{rules, Role, TileKind};
use crate::meet::Border;
use crate::way::WayKind;

use super::border::{border_drawing, BorderDrawing};
use super::palette::{
    CONTOUR_INDEX_WIDTH, CONTOUR_WIDTH, DIKE_CREST_WIDTH, FLOW_ARROW_WIDTH, OUTLINE_WIDTH,
    TICK_WIDTH,
};
use super::shading::SOFTEN;

/// How far a blur of `SOFTEN` reaches, in metres.
const BLUR_REACH: f64 = 3.0 * SOFTEN;
/// Metres on top of what is needed, so that a rounded cap or a pixel's edge is not on the line.
const SLACK: f64 = 1.0;

/// Every border there is, for the widest of their strokes.
const BORDERS: [Border; 11] = [
    Border::Fence,
    Border::Hedge,
    Border::Verge,
    Border::Scrub,
    Border::Reeds,
    Border::Alders,
    Border::Peat,
    Border::Beach,
    Border::Mud,
    Border::Dike,
    Border::Fade,
];

/// The widest stroke the top view draws, in metres: a water line with its
/// casing (the widest line a kind has, or a creek's trunk, and a thin outline
/// on both sides), a border's stroke, the widest way with its edge, or any of the
/// thin lines.
pub(super) fn widest_stroke() -> f64 {
    let casing = 2.0 * OUTLINE_WIDTH;
    let widest_way = WayKind::ALL
        .into_iter()
        .map(WayKind::width)
        .fold(0.0, f64::max);
    let mut widest = [
        OUTLINE_WIDTH,
        CONTOUR_WIDTH,
        CONTOUR_INDEX_WIDTH,
        TICK_WIDTH,
        FLOW_ARROW_WIDTH,
        DIKE_CREST_WIDTH,
        widest_way + casing,
    ]
    .into_iter()
    .fold(0.0, f64::max);
    for kind in TileKind::ALL {
        let kind_rules = rules(kind);
        if let Role::Line(line) = kind_rules.role {
            widest = widest.max(line.width + casing);
        }
        if let Some(creeks) = kind_rules.creeks {
            for width in [creeks.trunk_width, creeks.reach_width, creeks.tip_width] {
                widest = widest.max(width + casing);
            }
        }
    }
    for border in BORDERS {
        if let Some(BorderDrawing::Stroke(style)) = border_drawing(border) {
            widest = widest.max(style.width);
        }
    }
    widest
}

/// The margin of a piece, in metres: half the widest stroke or the reach of the
/// blur, whichever is more, to the next whole metre, and a metre of slack.
pub(super) fn margin() -> f64 {
    (widest_stroke() / 2.0).max(BLUR_REACH).ceil() + SLACK
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::started_layouts;
    use crate::parallel::in_parallel;
    use crate::{Layout, View};

    #[test]
    fn the_margin_is_more_than_half_the_widest_stroke_and_more_than_the_reach_of_the_blur() {
        let widest = widest_stroke();
        // The canal's casing is the widest there is: 8 m and a thin outline on both sides.
        assert!(
            (widest - (8.0 + 2.0 * OUTLINE_WIDTH)).abs() < 1e-9,
            "{widest}"
        );
        assert!(margin() > widest / 2.0 && margin() > BLUR_REACH);
        assert_eq!(margin(), 6.0);
    }

    /// The numbers after every `stroke-width="` in `attributes`.
    fn stroke_widths(attributes: &str) -> Vec<f64> {
        attributes
            .split("stroke-width=\"")
            .skip(1)
            .map(|rest| {
                rest.split('"')
                    .next()
                    .and_then(|width| width.parse().ok())
                    .expect("a stroke width that is a number")
            })
            .collect()
    }

    /// Every stroke the drawings of the start maps have is within what the margin was made for.
    /// A wider stroke added anywhere fails this, and the margin then has to grow with it.
    #[test]
    fn no_stroke_of_a_drawing_is_wider_than_the_margin_was_made_for() {
        let widest = widest_stroke();
        // Each layout is drawn on a core of its own: all 36 drawn one after another took 14 s,
        // three quarters of the whole suite.
        // The smallest size at every seed has every kind of line there is (the test below the loop
        // holds that the canal's casing was among them); the larger sizes add seconds and no stroke.
        let smallest = started_layouts()
            .iter()
            .map(|started| started.columns)
            .min()
            .expect("start layouts");
        let small: Vec<_> = started_layouts()
            .iter()
            .filter(|started| started.columns == smallest)
            .collect();
        let per_layout = in_parallel(&small, |started| {
            let (mut checked, mut seen_widest) = (0usize, 0.0f64);
            for shape in shapes_of(&started.layout) {
                for width in stroke_widths(&shape) {
                    assert!(
                        width <= widest + 1e-9,
                        "a stroke of {width} m in `{shape}` is wider than the {widest} m the margin allows for"
                    );
                    seen_widest = seen_widest.max(width);
                    checked += 1;
                }
            }
            (checked, seen_widest)
        });
        let checked: usize = per_layout.iter().map(|(checked, _)| checked).sum();
        let seen_widest = per_layout
            .iter()
            .map(|(_, widest)| *widest)
            .fold(0.0, f64::max);
        assert!(checked > 1000, "{checked}");
        // And the margin is not larger than it needs to be by more than the slack and a rounding up.
        assert!(
            margin() - seen_widest / 2.0 <= 1.0 + 1.0 + 1e-9,
            "{} {seen_widest}",
            margin()
        );
    }

    /// The attributes of every path and circle of the top view.
    fn shapes_of(layout: &Layout) -> Vec<String> {
        let drawing = super::super::drawing::Drawing::new(layout, View::Top);
        let notes = super::super::annotations::Annotations::new(&drawing);
        let shading = super::super::shading::Shading::new(&drawing);
        let assembled = super::super::assemble::assemble(
            &drawing,
            &notes,
            &shading.layers(&drawing),
            super::super::assemble::Trees::Drawn,
        );
        assembled
            .sheet
            .map
            .iter()
            .flat_map(|group| &group.shapes)
            .filter_map(|shape| match shape {
                super::super::sheet::Shape::Path(path) => Some(path.attributes.clone()),
                super::super::sheet::Shape::Circle(circle) => Some(circle.attributes.clone()),
                super::super::sheet::Shape::Placed(_) => None,
            })
            .collect()
    }
}
