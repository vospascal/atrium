//! The scale's picture as an SVG text, drawn by resvg like the palette: the stack of buttons and
//! the panel with the number. The line under the number is not in it: it is three rectangles the frame
//! draws over the panel (`scene.rs`). The picture is drawn again when the number changes, which it does
//! with every step of the zoom that moves it a whole metre (or a tenth under ten metres).

use std::fmt::Write;

use crate::image::Image;
use crate::rasterise;
use crate::renderer::Renderer;
use crate::scale_bar::{
    self, Says, ABOVE_GROUND, BUTTON, HEIGHT, PADDING, PANEL_HEIGHT, PANEL_TOP, ROW, WHOLE_TOP,
    WIDTH, ZOOM_TOP,
};
use crate::scene::Slot;
use crate::screen::Screen;

/// The paper's colour, which the buttons and the panel are of.
const PAPER: &str = "#f4f1ea";
const TEXT: &str = "#2b2b26";
const OUTLINE: &str = "#00000033";

/// The picture saying `says`: the panel's words, and the person's button dark or not.
pub fn write(says: &Says) -> String {
    let label = &says.label;
    let walking = says.person;
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{HEIGHT}\" font-family=\"sans-serif\">"
    );
    let left = scale_bar::buttons_left();
    let middle = left + BUTTON / 2.0;
    // the person: a head and a body, dark while placed or walking, as a chosen layer is
    let (fill, ink) = if walking {
        (TEXT, PAPER)
    } else {
        (PAPER, TEXT)
    };
    let _ = writeln!(
        svg,
        "<rect x=\"{}\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{fill}\" stroke=\"{OUTLINE}\"/>",
        left + 0.5,
        BUTTON - 1.0,
        BUTTON - 1.0
    );
    let _ = writeln!(
        svg,
        "<circle cx=\"{middle}\" cy=\"8.5\" r=\"3.2\" fill=\"{ink}\"/><path d=\"M {} 24 L {} 15.5 Q {middle} 12.5 {} 15.5 L {} 24 Z\" fill=\"{ink}\"/>",
        middle - 5.0,
        middle - 4.5,
        middle + 4.5,
        middle + 5.0
    );
    // the button of the whole map: a box of its own, a ring with a dot and four ticks
    let _ = writeln!(
        svg,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{PAPER}\" stroke=\"{OUTLINE}\"/>",
        left + 0.5,
        WHOLE_TOP + 0.5,
        BUTTON - 1.0,
        BUTTON - 1.0
    );
    let centre = WHOLE_TOP + BUTTON / 2.0;
    let _ = writeln!(
        svg,
        "<circle cx=\"{middle}\" cy=\"{centre}\" r=\"6\" fill=\"none\" stroke=\"{TEXT}\" stroke-width=\"1.8\"/><circle cx=\"{middle}\" cy=\"{centre}\" r=\"2\" fill=\"{TEXT}\"/>"
    );
    for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        let _ = writeln!(
            svg,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{TEXT}\" stroke-width=\"1.8\" stroke-linecap=\"round\"/>",
            middle + dx * 7.5,
            centre + dy * 7.5,
            middle + dx * 10.0,
            centre + dy * 10.0
        );
    }
    // the zoom's buttons: one box, a line between the two
    let _ = writeln!(
        svg,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{PAPER}\" stroke=\"{OUTLINE}\"/>",
        left + 0.5,
        ZOOM_TOP + 0.5,
        BUTTON - 1.0,
        2.0 * BUTTON - 1.0
    );
    let _ = writeln!(
        svg,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{OUTLINE}\"/>",
        left + 6.0,
        ZOOM_TOP + BUTTON,
        WIDTH - 6.0,
        ZOOM_TOP + BUTTON
    );
    // a plus and a minus as strokes, so that no font decides how they sit in their boxes
    let arm = 6.0;
    for (centre, upright) in [
        (ZOOM_TOP + BUTTON / 2.0, true),
        (ZOOM_TOP + BUTTON * 1.5, false),
    ] {
        let _ = writeln!(
            svg,
            "<line x1=\"{}\" y1=\"{centre}\" x2=\"{}\" y2=\"{centre}\" stroke=\"{TEXT}\" stroke-width=\"2\" stroke-linecap=\"round\"/>",
            middle - arm,
            middle + arm
        );
        if upright {
            let _ = writeln!(
                svg,
                "<line x1=\"{middle}\" y1=\"{}\" x2=\"{middle}\" y2=\"{}\" stroke=\"{TEXT}\" stroke-width=\"2\" stroke-linecap=\"round\"/>",
                centre - arm,
                centre + arm
            );
        }
    }
    // the panel the eye's height, the number and the line are on, a little see-through
    let _ = writeln!(
        svg,
        "<rect x=\"0\" y=\"{PANEL_TOP}\" width=\"{WIDTH}\" height=\"{PANEL_HEIGHT}\" rx=\"6\" fill=\"{PAPER}\" fill-opacity=\"0.85\"/>"
    );
    let _ = writeln!(
        svg,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"end\" dominant-baseline=\"central\" font-size=\"12\" fill=\"{TEXT}\">{label}</text>",
        WIDTH - PADDING,
        PANEL_TOP + ROW + PADDING + 4.0
    );
    // over it how far over the ground the eye is: what it is on the left, lighter, the metres on the right
    if let Some(above) = &says.above_ground {
        let middle = PANEL_TOP + PADDING + 4.0;
        let _ = writeln!(
            svg,
            "<text x=\"{PADDING}\" y=\"{middle}\" dominant-baseline=\"central\" font-size=\"11\" fill=\"{TEXT}\" fill-opacity=\"0.6\">{ABOVE_GROUND}</text>"
        );
        let _ = writeln!(
            svg,
            "<text x=\"{}\" y=\"{middle}\" text-anchor=\"end\" dominant-baseline=\"central\" font-size=\"12\" fill=\"{TEXT}\">{above}</text>",
            WIDTH - PADDING
        );
    }
    svg.push_str("</svg>\n");
    svg
}

/// The picture of the scale that says `says`, at the screen's scale.
fn picture(says: &Says, scale_factor: f64) -> Result<Image, String> {
    rasterise::draw_svg(&write(says), scale_factor)
}

/// Draws the scale's picture again and gives it to the renderer if the one it has does not say what
/// the screen's line says now (`Screen::scale_wanted`): before a frame, in the window and offscreen.
pub fn keep_current(screen: &mut Screen, renderer: &mut Renderer) -> Result<(), String> {
    if let Some((says, scale_factor)) = screen.scale_wanted() {
        let image = picture(&says, scale_factor)?;
        screen.scale_drawn(says, scale_factor, image.width, image.height);
        renderer.set_image(Slot::Scale, &[image]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(label: &str, person: bool) -> Says {
        Says {
            label: label.to_string(),
            above_ground: None,
            person,
        }
    }

    #[test]
    fn the_panel_says_how_far_over_the_ground_the_eye_is_over_the_lines_number() {
        let svg = write(&Says {
            above_ground: Some("150 m".to_string()),
            ..says("114 m", false)
        });
        assert_eq!(svg.matches(&format!(">{ABOVE_GROUND}</text>")).count(), 1);
        let (above, line) = (
            svg.find(">150 m</text>").unwrap(),
            svg.find(">114 m</text>").unwrap(),
        );
        let row_of = |at: usize| {
            let text = &svg[svg[..at].rfind("<text").unwrap()..at];
            let y = text.split(" y=\"").nth(1).unwrap();
            y[..y.find('"').unwrap()].parse::<f64>().unwrap()
        };
        assert_eq!(row_of(line) - row_of(above), ROW);
        assert!(row_of(above) > PANEL_TOP && row_of(line) < PANEL_TOP + PANEL_HEIGHT);
        // walking the label is the eye's height and there is no such row
        assert!(!write(&says(scale_bar::WALKING_LABEL, true)).contains(ABOVE_GROUND));
    }

    #[test]
    fn the_text_is_an_svg_of_the_pictures_size_that_says_the_number_once() {
        let svg = write(&says("100 m", false));
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains(&format!("width=\"{WIDTH}\" height=\"{HEIGHT}\"")));
        assert_eq!(svg.matches(">100 m</text>").count(), 1);
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn walking_the_person_is_dark_and_the_panel_says_the_eye_height() {
        let label = scale_bar::WALKING_LABEL;
        let svg = write(&says(label, true));
        assert!(svg.contains(&format!(">{label}</text>")));
        assert!(svg.contains(&format!("fill=\"{TEXT}\" stroke")));
        assert!(!write(&says("5 m", false)).contains(&format!("fill=\"{TEXT}\" stroke")));
    }

    #[test]
    fn the_whole_map_has_four_ticks_the_plus_two_strokes_and_the_minus_one() {
        let svg = write(&says("5 m", false));
        // the whole map's four ticks, the divider, the plus's two and the minus's one
        assert_eq!(svg.matches("<line ").count(), 8);
        assert_eq!(svg.matches("stroke-linecap").count(), 7);
    }
}
