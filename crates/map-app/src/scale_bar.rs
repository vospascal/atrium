//! The scale in the bottom right corner of the map: a line with the metres of ground it stands for,
//! and above it a stack of buttons, as a map app has: a person who walks on the map (and back), one
//! that shows the whole map again, then the + and the - that step the zoom. This file is the arithmetic the drawing
//! (`scale_bar_svg.rs`, `scene.rs`) and a click agree on; sizes are logical pixels.
//!
//! The line is as long as a round number of metres is on the screen (1, 2 or 5 times a power of
//! ten), the longest that fits, so it steps 100 m, 50 m, 20 m, 10 m as the camera comes nearer. The
//! scale is the one at the point the camera looks at, across the screen: a tilted view has no one
//! scale, and the ground nearer than that point is larger than the line says.
//!
//! The same steps are the measure of what is worth drawing: a thing of a size is so many pixels
//! on a screen that has so many to the metre.

/// The longest the line is.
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
    pub person: bool,
}

/// How tall the panel with the number and the line is.
pub const PANEL_HEIGHT: f64 = 34.0;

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

/// The line of a screen with `pixels_per_metre`: the longest round number of metres that is no
/// longer than `MOST_BAR`.
pub fn bar(pixels_per_metre: f64) -> Bar {
    let most = MOST_BAR / pixels_per_metre;
    // the power of ten under it; a hair under a power of ten rounds down a whole power, so ten
    // times it is tried too
    let power = 10f64.powf(most.log10().floor());
    let metres = [10.0, 5.0, 2.0, 1.0]
        .into_iter()
        .map(|round| round * power)
        .find(|metres| *metres <= most)
        .unwrap_or(power);
    Bar {
        metres,
        pixels: metres * pixels_per_metre,
    }
}

impl Bar {
    /// What is written over the line: `100 m`, `2 km`, `50 cm`.
    pub fn label(&self) -> String {
        if self.metres >= 1000.0 {
            format!("{} km", (self.metres / 1000.0).round())
        } else if self.metres >= 1.0 {
            format!("{} m", self.metres.round())
        } else {
            format!("{} cm", (self.metres * 100.0).round())
        }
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
    fn the_line_is_the_longest_round_number_of_metres_that_fits() {
        // a screen with one pixel to the metre has room for 120 m: 100 m it is
        assert_eq!(
            bar(1.0),
            Bar {
                metres: 100.0,
                pixels: 100.0
            }
        );
        for (pixels_per_metre, metres) in [
            (0.05, 2000.0),
            (0.1, 1000.0),
            (0.12, 1000.0),
            (0.5, 200.0),
            (2.0, 50.0),
            (4.0, 20.0),
            (6.0, 20.0),
            (12.0, 10.0),
            (24.0, 5.0),
            (48.0, 2.0),
            (200.0, 0.5),
        ] {
            let bar = bar(pixels_per_metre);
            assert_eq!(bar.metres, metres, "{pixels_per_metre}");
            assert!(bar.pixels <= MOST_BAR + 1e-9, "{pixels_per_metre}");
            // never so short that the next round number up would have fitted
            assert!(bar.pixels > MOST_BAR / 2.5 - 1e-9, "{pixels_per_metre}");
        }
    }

    #[test]
    fn every_scale_from_the_whole_map_to_the_nearest_has_a_round_line_that_fits() {
        let mut pixels_per_metre = 0.01;
        while pixels_per_metre < 100.0 {
            let bar = bar(pixels_per_metre);
            assert!(bar.pixels <= MOST_BAR + 1e-9 && bar.pixels > MOST_BAR / 2.5 - 1e-9);
            let digits = bar.metres / 10f64.powf(bar.metres.log10().round());
            assert!(
                [0.1, 0.2, 0.5, 1.0, 2.0, 5.0]
                    .iter()
                    .any(|round| (digits - round).abs() < 1e-9),
                "{} m at {pixels_per_metre}",
                bar.metres
            );
            pixels_per_metre *= 1.07;
        }
    }

    #[test]
    fn the_number_is_said_in_the_unit_that_keeps_it_short() {
        let said = |metres: f64| {
            Bar {
                metres,
                pixels: 100.0,
            }
            .label()
        };
        assert_eq!(said(2000.0), "2 km");
        assert_eq!(said(1000.0), "1 km");
        assert_eq!(said(500.0), "500 m");
        assert_eq!(said(5.0), "5 m");
        assert_eq!(said(0.5), "50 cm");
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
