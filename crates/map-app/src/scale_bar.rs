//! The scale in the bottom right corner of the map: a line with the metres of ground it stands for,
//! and above it a stack of buttons, as a map app has: a person who walks on the map (and back), one
//! that shows the whole map again, then the + and the - that step the zoom. This file is the arithmetic the drawing
//! (`scale_bar_svg.rs`, `scene.rs`) and a click agree on; sizes are logical pixels.
//!
//! The line is always as long, and its number says how many metres of ground that length is: 114 m, 23 m,
//! 4.7 m as the camera comes nearer. So the number alone says how far in the map is seen from, which a
//! person can say to someone who does not see their screen (Pascal, 2026-12-17: "keep the bar this size
//! but change the meters zoom"; before that the line was the longest round number of metres that fitted,
//! and both its length and its number changed). The scale is the one at the point the camera looks at,
//! across the screen: a tilted view has no one scale, and the ground nearer than that point is larger than
//! the line says.
//!
//! Over the line's number the panel says how far over the ground the eye is (Pascal, 2026-12-17: "can we
//! in the zoom meter thing also show distance to ground?"): the height of the camera over the ground at
//! the point it looks at, which is also what the birds' level is a share of. Looking straight down it is
//! the distance to that ground; tilted, the eye is lower than it is far.
//!
//! The same steps are the measure of what is worth drawing: a thing of a size is so many pixels
//! on a screen that has so many to the metre.

/// How long the line is.
pub const MOST_BAR: f64 = 120.0;

/// Space between the picture and the window's right and bottom edges.
const MARGIN: f64 = 14.0;

/// Space round the line and its number inside their panel.
pub const PADDING: f64 = 8.0;

/// The side of a button.
pub const BUTTON: f64 = 30.0;

/// Space between the button of the whole map, the zoom's two and the panel.
const GAP: f64 = 8.0;

/// Where the button of the whole map is, from the picture's top: under the person's.
pub const WHOLE_TOP: f64 = BUTTON + GAP;

/// Where the + is, from the picture's top: under the button of the whole map.
pub const ZOOM_TOP: f64 = WHOLE_TOP + BUTTON + GAP;

/// What the panel says walking, in place of a scale: from eye height there is none.
pub const WALKING_LABEL: &str = "eye height 1.9 m";

/// What the scale's picture shows: the panel's words, and whether the person's button is dark (they
/// are being placed or walk).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Says {
    pub label: String,
    /// How far over the ground the eye is, as the panel's upper row says it; none walking, where the
    /// label says the eye's height.
    pub above_ground: Option<String>,
    pub person: bool,
}

/// What the upper row is called.
pub const ABOVE_GROUND: &str = "above ground";

/// How tall the row that says how far over the ground the eye is, is.
pub const ROW: f64 = 16.0;

/// How tall the panel with the eye's height, the line's number and the line is.
pub const PANEL_HEIGHT: f64 = 34.0 + ROW;

/// So many metres in the unit and to the figure that keep it short: `1.24 km`, `114 m`, `4.7 m`, `85 cm`.
pub fn metres_said(metres: f64) -> String {
    if metres >= 999.5 {
        format!("{:.2} km", metres / 1000.0)
    } else if metres >= 9.95 {
        format!("{metres:.0} m")
    } else if metres >= 0.995 {
        format!("{metres:.1} m")
    } else {
        format!("{:.0} cm", metres * 100.0)
    }
}

/// The picture of the control: the buttons in a stack at its top right, the panel across its bottom.
pub const WIDTH: f64 = MOST_BAR + 2.0 * PADDING;
pub const HEIGHT: f64 = PANEL_TOP + PANEL_HEIGHT;

/// Where the panel begins, from the picture's top.
pub const PANEL_TOP: f64 = ZOOM_TOP + 2.0 * BUTTON + GAP;

/// Where the line is, from the picture's top, and how thick it and its end marks are.
const LINE_TOP: f64 = PANEL_TOP + PANEL_HEIGHT - PADDING - LINE;
const LINE: f64 = 2.0;
const END_MARK: f64 = 6.0;

/// How many times nearer or further a step of a button is: half or twice the ground across.
const ZOOM_PER_STEP: f64 = 2.0;

/// The line: the metres of ground it stands for and how long it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub metres: f64,
    pub pixels: f64,
}

/// The line of a screen with `pixels_per_metre`: its length, and the metres of ground that is.
pub fn bar(pixels_per_metre: f64) -> Bar {
    Bar {
        metres: MOST_BAR / pixels_per_metre,
        pixels: MOST_BAR,
    }
}

impl Bar {
    /// What is written over the line: the metres it stands for (`metres_said`).
    pub fn label(&self) -> String {
        metres_said(self.metres)
    }

    /// The line and the marks at its two ends, as rectangles of the picture (left, top, width,
    /// height): its right end is where the number's is.
    pub fn strokes(&self) -> [[f64; 4]; 3] {
        let right = WIDTH - PADDING;
        let left = right - self.pixels;
        let mark_top = LINE_TOP + LINE - END_MARK;
        [
            [left, LINE_TOP, self.pixels, LINE],
            [left, mark_top, LINE, END_MARK],
            [right - LINE, mark_top, LINE, END_MARK],
        ]
    }
}

/// A step of the zoom, as a button makes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    In,
    Out,
    /// The whole map in view again, from the tilt and the turn the camera has: the way back after
    /// a walk across it.
    Whole,
    /// A person standing at the point looked at, or, walking, back to the map.
    Walk,
}

impl Step {
    /// What the pixels to the metre are multiplied by, for a step nearer or further.
    pub fn factor(self) -> Option<f64> {
        match self {
            Step::In => Some(ZOOM_PER_STEP),
            Step::Out => Some(1.0 / ZOOM_PER_STEP),
            Step::Whole | Step::Walk => None,
        }
    }

    /// The step a name stands for, as a tool spells it.
    pub fn from_name(name: &str) -> Option<Step> {
        match name {
            "in" => Some(Step::In),
            "out" => Some(Step::Out),
            "whole" => Some(Step::Whole),
            _ => None,
        }
    }
}

/// Where the picture's top left corner is in a window of this size.
pub fn corner(window_width: f64, window_height: f64) -> (f64, f64) {
    (
        window_width - MARGIN - WIDTH,
        window_height - MARGIN - HEIGHT,
    )
}

/// Where the buttons begin, from the picture's left.
pub fn buttons_left() -> f64 {
    WIDTH - BUTTON
}

/// What a click on a point of the picture does: the person is at the picture's top right, under it
/// the button of the whole map, and under that the + over the -.
pub fn step_at(x: f64, y: f64) -> Option<Step> {
    if !(buttons_left()..WIDTH).contains(&x) {
        return None;
    }
    if (0.0..BUTTON).contains(&y) {
        Some(Step::Walk)
    } else if (WHOLE_TOP..WHOLE_TOP + BUTTON).contains(&y) {
        Some(Step::Whole)
    } else if (ZOOM_TOP..ZOOM_TOP + BUTTON).contains(&y) {
        Some(Step::In)
    } else if (ZOOM_TOP + BUTTON..ZOOM_TOP + 2.0 * BUTTON).contains(&y) {
        Some(Step::Out)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_always_as_long_and_its_metres_are_what_that_length_is_on_the_screen() {
        for pixels_per_metre in [0.05, 0.1, 0.5, 1.0, 1.05, 4.0, 6.3, 24.0, 200.0] {
            let bar = bar(pixels_per_metre);
            assert_eq!(bar.pixels, MOST_BAR);
            assert!((bar.metres * pixels_per_metre - MOST_BAR).abs() < 1e-9);
        }
        // 420 pixels of map area over 400 m: the line is 114 m of it
        assert_eq!(bar(420.0 / 400.0).label(), "114 m");
    }

    #[test]
    fn the_number_is_said_in_the_unit_and_to_the_figure_that_keep_it_short() {
        let said = |metres: f64| {
            Bar {
                metres,
                pixels: MOST_BAR,
            }
            .label()
        };
        assert_eq!(said(2400.0), "2.40 km");
        assert_eq!(said(1238.0), "1.24 km");
        assert_eq!(said(999.7), "1.00 km");
        assert_eq!(said(999.4), "999 m");
        assert_eq!(said(114.3), "114 m");
        assert_eq!(said(22.6), "23 m");
        assert_eq!(said(9.96), "10 m");
        assert_eq!(said(9.94), "9.9 m");
        assert_eq!(said(4.72), "4.7 m");
        assert_eq!(said(0.996), "1.0 m");
        assert_eq!(said(0.85), "85 cm");
    }

    #[test]
    fn the_line_ends_where_the_number_ends_and_is_as_long_as_it_says() {
        let bar = bar(2.0);
        let [line, left_mark, right_mark] = bar.strokes();
        assert_eq!(line[2], bar.pixels);
        assert_eq!(line[0] + line[2], WIDTH - PADDING);
        assert_eq!(left_mark[0], line[0]);
        assert_eq!(right_mark[0] + right_mark[2], WIDTH - PADDING);
        // inside the panel
        for [left, top, width, height] in bar.strokes() {
            assert!(left >= PADDING - 1e-9 && left + width <= WIDTH - PADDING + 1e-9);
            assert!(top >= PANEL_TOP && top + height <= HEIGHT - PADDING + 1e-9);
        }
    }

    #[test]
    fn a_click_on_the_plus_comes_nearer_and_on_the_minus_goes_further_and_elsewhere_does_nothing() {
        let middle = buttons_left() + BUTTON / 2.0;
        assert_eq!(step_at(middle, 5.0), Some(Step::Walk));
        assert_eq!(step_at(middle, BUTTON + GAP / 2.0), None, "the gap");
        assert_eq!(step_at(middle, WHOLE_TOP + 5.0), Some(Step::Whole));
        assert_eq!(step_at(middle, ZOOM_TOP + 5.0), Some(Step::In));
        assert_eq!(step_at(middle, ZOOM_TOP + BUTTON + 5.0), Some(Step::Out));
        assert_eq!(step_at(middle, PANEL_TOP + 5.0), None);
        assert_eq!(step_at(10.0, 5.0), None);
        assert_eq!(
            Step::In.factor().unwrap() * Step::Out.factor().unwrap(),
            1.0
        );
        assert_eq!(Step::Whole.factor(), None);
        assert_eq!(Step::from_name("in"), Some(Step::In));
        assert_eq!(Step::from_name("whole"), Some(Step::Whole));
        assert_eq!(Step::from_name("closer"), None);
    }

    #[test]
    fn the_picture_sits_in_the_bottom_right_corner() {
        let (left, top) = corner(1440.0, 900.0);
        assert_eq!(left + WIDTH + MARGIN, 1440.0);
        assert_eq!(top + HEIGHT + MARGIN, 900.0);
    }
}
