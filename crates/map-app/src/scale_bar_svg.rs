//! The scale's picture as an SVG text, drawn by resvg like the palette: the two buttons and the
//! panel with the number. The line under the number is not in it: its length changes with every
//! step of a wheel, and it is three rectangles the frame draws over the panel (`scene.rs`), so the
//! picture is drawn again only when the number changes.

use std::fmt::Write;

use crate::image::Image;
use crate::rasterise;
use crate::renderer::Renderer;
use crate::scale_bar::{self, BUTTON, HEIGHT, PADDING, PANEL_HEIGHT, PANEL_TOP, WIDTH, ZOOM_TOP};
use crate::scene::Slot;
use crate::screen::Screen;

/// The paper's colour, which the buttons and the panel are of.
const PAPER: &str = "#f4f1ea";
const TEXT: &str = "#2b2b26";
const OUTLINE: &str = "#00000033";

pub fn write(label: &str) -> String {
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{HEIGHT}\" font-family=\"sans-serif\">"
    );
    let left = scale_bar::buttons_left();
    let middle = left + BUTTON / 2.0;
    // the button of the whole map: a box of its own, a ring with a dot and four ticks
    let _ = writeln!(
        svg,
        "<rect x=\"{}\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{PAPER}\" stroke=\"{OUTLINE}\"/>",
        left + 0.5,
        BUTTON - 1.0,
        BUTTON - 1.0
    );
    let centre = BUTTON / 2.0;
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
    // the panel the number and the line are on, a little see-through
    let _ = writeln!(
        svg,
        "<rect x=\"0\" y=\"{PANEL_TOP}\" width=\"{WIDTH}\" height=\"{PANEL_HEIGHT}\" rx=\"6\" fill=\"{PAPER}\" fill-opacity=\"0.85\"/>"
    );
    let _ = writeln!(
        svg,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"end\" dominant-baseline=\"central\" font-size=\"12\" fill=\"{TEXT}\">{label}</text>",
        WIDTH - PADDING,
        PANEL_TOP + PADDING + 4.0
    );
    svg.push_str("</svg>\n");
    svg
}

/// The picture of the scale that says `label`, at the screen's scale.
fn picture(label: &str, scale_factor: f64) -> Result<Image, String> {
    rasterise::draw_svg(&write(label), scale_factor)
}

/// Draws the scale's picture again and gives it to the renderer if the one it has does not say what
/// the screen's line says now (`Screen::scale_wanted`): before a frame, in the window and offscreen.
pub fn keep_current(screen: &mut Screen, renderer: &mut Renderer) -> Result<(), String> {
    if let Some((label, scale_factor)) = screen.scale_wanted() {
        let image = picture(&label, scale_factor)?;
        screen.scale_drawn(label, scale_factor, image.width, image.height);
        renderer.set_image(Slot::Scale, &[image]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_is_an_svg_of_the_pictures_size_that_says_the_number_once() {
        let svg = write("100 m");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains(&format!("width=\"{WIDTH}\" height=\"{HEIGHT}\"")));
        assert_eq!(svg.matches(">100 m</text>").count(), 1);
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn the_whole_map_has_four_ticks_the_plus_two_strokes_and_the_minus_one() {
        let svg = write("5 m");
        // the whole map's four ticks, the divider, the plus's two and the minus's one
        assert_eq!(svg.matches("<line ").count(), 8);
        assert_eq!(svg.matches("stroke-linecap").count(), 7);
    }
}
