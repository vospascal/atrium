//! Text on the drawing: how wide it is, which way it may run, the box it takes
//! on the page, and the group of `<text>` elements that writes it.
//!
//! The map is drawn inside a group flipped so that north is up, and text in it
//! would come out mirrored. Labels are therefore written after that group, in
//! the page's own coordinates (y down), each with a `translate` and a
//! `rotate` of its own and never a scale. The labels themselves are placed in
//! the same north-up coordinates as the rest of the drawing, as pages, and
//! turned over only when written.
//!
//! Which way a label runs (`readable_angle`) and whether two labels collide
//! (`Rectangle::overlaps`) are decided from numbers alone.

use crate::point::Point;

use super::format::number;
use super::palette::{
    LABEL_FONT_SIZE, LABEL_HALO, LABEL_HALO_OPACITY, LABEL_HALO_WIDTH, LABEL_TEXT,
};
use super::sheet::{Circle, Group, Placed, Shape, Wrap};

/// How far a label's box reaches beyond its text, in metres.
const PADDING: f64 = 0.35;
/// How high the digits stand, as a fraction of the font size, and the box's
/// half height with them.
const DIGIT_HEIGHT: f64 = 0.72;
/// The advance of a digit, a point and a minus sign, as a fraction of the font size.
const DIGIT_WIDTH: f64 = 0.556;
const POINT_WIDTH: f64 = 0.278;
const MINUS_WIDTH: f64 = 0.333;
/// The radius of the dot that marks a spot height, in metres.
pub(super) const DOT_RADIUS: f64 = 0.55;

/// How wide `text` is at `size`, in metres: digits, a point and a minus sign.
pub(super) fn text_width(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|character| match character {
            '.' => POINT_WIDTH,
            '-' => MINUS_WIDTH,
            _ => DIGIT_WIDTH,
        })
        .sum::<f64>()
        * size
}

/// The angle to write text along `direction` at, in degrees counter-clockwise
/// from east, north up: in the half open range from -90 (exclusive) to 90
/// (inclusive). Text never runs west and so is never upside down; a line that
/// runs straight up or down is written going up.
pub(super) fn readable_angle(direction: Point) -> f64 {
    let degrees = direction.y.atan2(direction.x).to_degrees();
    if degrees > 90.0 {
        degrees - 180.0
    } else if degrees <= -90.0 {
        degrees + 180.0
    } else {
        degrees
    }
}

/// A rectangle on the page, turned by `angle` degrees: what a label covers.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rectangle {
    pub(super) centre: Point,
    /// Half its length along its direction and half across it, in metres.
    pub(super) half_along: f64,
    pub(super) half_across: f64,
    pub(super) angle: f64,
}

impl Rectangle {
    /// The box of `text` centred at `centre` and written at `angle` degrees.
    pub(super) fn of_text(centre: Point, text: &str, angle: f64) -> Rectangle {
        Rectangle {
            centre,
            half_along: text_width(text, LABEL_FONT_SIZE) / 2.0 + PADDING,
            half_across: LABEL_FONT_SIZE * DIGIT_HEIGHT / 2.0 + PADDING,
            angle,
        }
    }

    /// The four corners, going round.
    pub(super) fn corners(&self) -> [Point; 4] {
        let [along, across] = self.axes();
        let (long, wide) = (along * self.half_along, across * self.half_across);
        [
            self.centre + long + wide,
            self.centre - long + wide,
            self.centre - long - wide,
            self.centre + long - wide,
        ]
    }

    /// The unit vectors along the rectangle and across it.
    fn axes(&self) -> [Point; 2] {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        [Point::new(cos, sin), Point::new(-sin, cos)]
    }

    /// Whether two rectangles share any area (separating axis test).
    pub(super) fn overlaps(&self, other: &Rectangle) -> bool {
        let between = other.centre - self.centre;
        let (mine, theirs) = (self.axes(), other.axes());
        for axis in mine.into_iter().chain(theirs) {
            let reach = |rectangle: &Rectangle, axes: &[Point; 2]| {
                rectangle.half_along * dot(axes[0], axis).abs()
                    + rectangle.half_across * dot(axes[1], axis).abs()
            };
            if dot(between, axis).abs() > reach(self, &mine) + reach(other, &theirs) {
                return false;
            }
        }
        true
    }
}

fn dot(first: Point, second: Point) -> f64 {
    first.x * second.x + first.y * second.y
}

/// One piece of text on the drawing.
#[derive(Clone, Debug)]
pub(super) struct Label {
    pub(super) text: String,
    /// The point of the world it is about, and how high that is: a point of a
    /// contour line and its level, or a hilltop and its height.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) world: Point,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) height: f64,
    /// The middle of the text on the page, north up.
    pub(super) page: Point,
    /// Which way the text runs, in degrees as `readable_angle` gives them.
    pub(super) angle: f64,
    /// Where the dot that goes with the text is on the page, if there is one.
    pub(super) dot: Option<Point>,
    /// What it covers on the page.
    pub(super) covers: Rectangle,
}

impl Label {
    /// The `transform` that puts the text where it goes on the page, which is
    /// y down: a move and a turn, nothing that would mirror it.
    pub(super) fn transform(&self) -> String {
        format!(
            "translate({} {}) rotate({})",
            number(self.page.x),
            number(-self.page.y),
            number(-self.angle)
        )
    }
}

/// What the group of dots and text has for attributes: the font, and a soft
/// halo of the paper's colour so that the text can be read over a pattern and a
/// shaded slope.
pub(super) fn group_attributes() -> String {
    format!(
        "font-family=\"sans-serif\" font-size=\"{}\" text-anchor=\"middle\" fill=\"{LABEL_TEXT}\" stroke=\"{LABEL_HALO}\" stroke-width=\"{}\" stroke-opacity=\"{}\" stroke-linejoin=\"round\" paint-order=\"stroke\"",
        number(LABEL_FONT_SIZE),
        number(LABEL_HALO_WIDTH),
        number(LABEL_HALO_OPACITY)
    )
}

/// The group of dots and text for `labels`, to be written outside the flipped
/// group, in the page's own frame (y down), or nothing for no labels. The dots
/// come first and the text over them.
pub(super) fn group(labels: &[Label]) -> Option<Group> {
    let mut shapes: Vec<Shape> = Vec::new();
    for label in labels {
        if let Some(dot) = label.dot {
            shapes.push(Circle::shape(
                Point::new(dot.x, -dot.y),
                DOT_RADIUS,
                format!(
                    "r=\"{}\" stroke-width=\"0.35\" stroke-opacity=\"0.9\"",
                    number(DOT_RADIUS)
                ),
            ));
        }
    }
    for label in labels {
        // The text is inside the box it covers, and the halo goes a little way beyond it.
        let text_box = Rectangle::of_text(label.page, &label.text, label.angle);
        shapes.push(Placed::shape(
            Point::new(label.page.x, -label.page.y),
            text_box.half_along + text_box.half_across + LABEL_HALO_WIDTH,
            format!(
                "<text transform=\"{}\" y=\"{}\">{}</text>\n",
                label.transform(),
                number(LABEL_FONT_SIZE * DIGIT_HEIGHT / 2.0),
                label.text
            ),
        ));
    }
    Group::new(Wrap::Labels, shapes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_as_wide_as_its_characters_and_digits_stand_72_hundredths_of_the_size() {
        assert!((text_width("4.25", 2.0) - (3.0 * 0.556 + 0.278) * 2.0).abs() < 1e-12);
        assert_eq!(text_width("", 2.0), 0.0);
        assert!(text_width("-0.75", 1.0) > text_width("0.75", 1.0));
    }

    #[test]
    fn text_runs_east_or_up_and_never_west_for_any_direction() {
        let at = |degrees: f64| {
            let radians = degrees.to_radians();
            readable_angle(Point::new(radians.cos(), radians.sin()))
        };
        assert!((at(0.0) - 0.0).abs() < 1e-9);
        assert!((at(30.0) - 30.0).abs() < 1e-9);
        assert!((at(150.0) - -30.0).abs() < 1e-9);
        assert!((at(-120.0) - 60.0).abs() < 1e-9);
        assert!((at(-30.0) - -30.0).abs() < 1e-9);
        assert!((at(90.0) - 90.0).abs() < 1e-9);
        assert!((at(-90.0) - 90.0).abs() < 1e-9);
        for step in 0..720 {
            let angle = at(f64::from(step) * 0.5 - 180.0);
            assert!(angle > -90.0 && angle <= 90.0 + 1e-9, "{step}: {angle}");
        }
    }

    #[test]
    fn two_rectangles_overlap_when_they_share_area_whichever_way_they_are_turned() {
        let rectangle = |x: f64, y: f64, angle: f64| Rectangle {
            centre: Point::new(x, y),
            half_along: 3.0,
            half_across: 1.0,
            angle,
        };
        let flat = rectangle(0.0, 0.0, 0.0);
        assert!(flat.overlaps(&rectangle(5.0, 0.0, 0.0)));
        assert!(!flat.overlaps(&rectangle(6.5, 0.0, 0.0)));
        assert!(!flat.overlaps(&rectangle(0.0, 2.5, 0.0)));
        assert!(flat.overlaps(&rectangle(0.0, 1.5, 0.0)));
        // Upright and across the flat one's end: touches at 3 m, apart beyond 4.
        assert!(flat.overlaps(&rectangle(3.5, 0.0, 90.0)));
        assert!(!flat.overlaps(&rectangle(4.5, 0.0, 90.0)));
        // Two diagonals side by side: boxes of the same angle that are
        // apart across their length do not touch, though their bounding boxes do.
        let diagonal = rectangle(0.0, 0.0, 45.0);
        assert!(!diagonal.overlaps(&rectangle(3.0, -2.0, 45.0)));
        assert!(diagonal.overlaps(&rectangle(0.0, 0.5, 45.0)));
        // Symmetric: the answer does not depend on which is asked.
        for (x, y, angle) in [(2.0, 1.0, 20.0), (4.0, 3.0, 70.0), (-3.5, 0.2, 135.0)] {
            let other = rectangle(x, y, angle);
            assert_eq!(flat.overlaps(&other), other.overlaps(&flat));
        }
    }

    #[test]
    fn a_label_is_written_with_a_move_and_a_turn_and_no_scale() {
        let label = Label {
            text: "4.25".to_owned(),
            world: Point::new(1.0, 2.0),
            height: 4.25,
            page: Point::new(10.0, 20.0),
            angle: 30.0,
            dot: None,
            covers: Rectangle::of_text(Point::new(10.0, 20.0), "4.25", 30.0),
        };
        // Page coordinates are y down, and a counter-clockwise angle is a negative rotate.
        assert_eq!(label.transform(), "translate(10.00 -20.00) rotate(-30.00)");
        let svg = super::super::whole::group_text(&group(&[label]).unwrap());
        assert!(svg.contains(">4.25</text>") && !svg.contains("scale"));
        assert!(group(&[]).is_none());
    }
}
