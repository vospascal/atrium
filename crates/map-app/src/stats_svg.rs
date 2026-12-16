//! The stats panel's picture (key `I`, `stats.rs`): its lines in a fixed-width face on the paper's
//! colour, in the map area's top right corner under the day's panel, drawn by resvg like the other
//! panels and drawn again only when its lines change, about twice a second.

use std::fmt::Write;

use crate::rasterise;
use crate::renderer::Renderer;
use crate::scene::Slot;
use crate::screen::Screen;

/// How wide the panel is and how tall a line, in logical pixels.
pub const WIDTH: f64 = 470.0;
const LINE: f64 = 16.0;
const PADDING: f64 = 10.0;

/// Space between the panel and the map area's right edge, and its top: under the day's panel.
const MARGIN: f64 = 14.0;
const TOP: f64 = MARGIN + crate::day_panel::HEIGHT + 10.0;

const PAPER: &str = "#f4f1eaee";
const TEXT: &str = "#2b2b26";
const OUTLINE: &str = "#00000033";

/// How tall the panel of `lines` is, in logical pixels.
pub fn height(lines: usize) -> f64 {
    2.0 * PADDING + LINE * lines as f64
}

/// Where the panel's top left corner is in a map area that begins `map_left` from the window's left
/// and is `map_width` wide: at its right, or at its left if it is narrower than the panel.
pub fn corner(map_left: f64, map_width: f64) -> (f64, f64) {
    (map_left + (map_width - WIDTH - MARGIN).max(MARGIN), TOP)
}

/// The picture of `lines`.
pub fn write(lines: &[String]) -> String {
    let height = height(lines.len());
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{height}\" font-family=\"Menlo, monospace\" font-size=\"11.5\">"
    );
    let _ = writeln!(
        svg,
        "<rect x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{PAPER}\" stroke=\"{OUTLINE}\"/>",
        WIDTH - 1.0,
        height - 1.0
    );
    for (index, line) in lines.iter().enumerate() {
        let baseline = PADDING + LINE * (index as f64 + 0.78);
        let _ = writeln!(
            svg,
            "<text x=\"{PADDING}\" y=\"{baseline}\" fill=\"{TEXT}\" xml:space=\"preserve\">{}</text>",
            escaped(line)
        );
    }
    svg.push_str("</svg>\n");
    svg
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Draws the panel's picture again and gives it to the renderer if the one it has does not say what
/// the screen's panel is to say (`Screen::stats_wanted`).
pub fn keep_current(screen: &mut Screen, renderer: &mut Renderer) -> Result<(), String> {
    if let Some((lines, scale_factor)) = screen.stats_wanted() {
        let image = rasterise::draw_svg(&write(&lines), scale_factor)?;
        screen.stats_drawn(lines, scale_factor, image.width, image.height);
        renderer.set_image(Slot::Stats, &[image]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_is_one_text_a_line_escaped_and_resvg_draws_it() {
        let lines = vec!["60 fps".to_string(), "a < b & c".to_string()];
        let svg = write(&lines);
        assert_eq!(svg.matches("<text ").count(), 2);
        assert!(svg.contains(">a &lt; b &amp; c</text>"));
        let image = rasterise::draw_svg(&svg, 2.0).expect("resvg draws it");
        assert_eq!(image.width, (WIDTH * 2.0) as u32);
        assert_eq!(image.height, (height(2) * 2.0) as u32);
    }

    #[test]
    fn the_panel_stands_at_the_right_of_the_map_area_under_the_days_panel() {
        let (left, top) = corner(220.0, 1060.0);
        assert_eq!(left + WIDTH + MARGIN, 220.0 + 1060.0);
        assert!(top >= MARGIN + crate::day_panel::HEIGHT);
        // a map area narrower than the panel puts it at its left
        assert_eq!(corner(220.0, 300.0).0, 220.0 + MARGIN);
    }
}
