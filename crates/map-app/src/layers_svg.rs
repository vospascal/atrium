//! The layers control's picture as an SVG text, drawn by resvg like the scale's (`scale_bar_svg.rs`): the
//! button with the layer shown and, when it is open, the panel of layers above it. Where everything
//! is comes from `layers.rs`, which a click reads too.

use std::fmt::Write;

use crate::layers::{self, Layer, BUTTON, TILE_LABEL};
use crate::rasterise;
use crate::renderer::Renderer;
use crate::scene::Slot;
use crate::screen::Screen;

const PAPER: &str = "#f4f1ea";
const TEXT: &str = "#2b2b26";
const OUTLINE: &str = "#00000033";

/// A small picture of what a layer shows, in the rectangle `[left, top, width, height]`: a field, a
/// stream and two trees for the look, the field's tufts and furrows for the ground, the paper with a field's outline
/// and a height line for the drawing, false colours for a debug view. Drawn by hand, not taken from the map: it says which
/// kind of layer it is.
fn swatch(svg: &mut String, layer: Layer, [left, top, width, height]: [f64; 4]) {
    // a clip of its own place: a layer's swatch is in the button and in the panel, at two sizes
    let id = format!("clip-{}-{}", left.round(), top.round());
    let _ = writeln!(svg, "<g transform=\"translate({left} {top})\">");
    let _ = writeln!(
        svg,
        "<clipPath id=\"{id}\"><rect width=\"{width}\" height=\"{height}\" rx=\"5\"/></clipPath><g clip-path=\"url(#{id})\">"
    );
    match layer {
        Layer::Look => {
            let _ = writeln!(
                svg,
                "<rect width=\"{width}\" height=\"{height}\" fill=\"#a9c26a\"/>"
            );
            let _ = writeln!(
                svg,
                "<path d=\"M0 {} C {} {} {} {} {width} {}\" stroke=\"#7fa9b3\" stroke-width=\"{}\" fill=\"none\"/>",
                height * 0.7,
                width * 0.35,
                height * 0.45,
                width * 0.6,
                height * 0.95,
                height * 0.55,
                height * 0.16
            );
            for (x, y) in [(0.25, 0.3), (0.72, 0.28)] {
                let _ = writeln!(
                    svg,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"#4f7a3a\"/>",
                    width * x,
                    height * y,
                    height * 0.17
                );
            }
        }
        Layer::Ground => {
            let _ = writeln!(
                svg,
                "<rect width=\"{width}\" height=\"{height}\" fill=\"#a9a55c\"/><path d=\"M{} 0 L{width} 0 L{width} {height} L{} {height} Z\" fill=\"#b57f86\"/>",
                width * 0.6,
                width * 0.42
            );
            // rows on the one field, patches on the other
            for row in 0..4 {
                let along = 0.68 + 0.11 * f64::from(row);
                let _ = writeln!(
                    svg,
                    "<path d=\"M{} 0 L{} {height}\" stroke=\"#d9bf7c\" stroke-width=\"2\"/>",
                    width * along,
                    width * (along - 0.18)
                );
            }
            for (x, y) in [(0.12, 0.25), (0.34, 0.45), (0.16, 0.7), (0.4, 0.12)] {
                let _ = writeln!(
                    svg,
                    "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"#8f9150\"/>",
                    width * x,
                    height * y,
                    width * 0.09,
                    height * 0.08
                );
            }
        }
        Layer::Drawing => {
            let _ = writeln!(
                svg,
                "<rect width=\"{width}\" height=\"{height}\" fill=\"{PAPER}\"/>"
            );
            let _ = writeln!(
                svg,
                "<path d=\"M{} {} L{} {} L{} {} L{} {} Z\" fill=\"#d5dc9e\" stroke=\"#8a8a70\" stroke-width=\"0.8\"/>",
                width * 0.1,
                height * 0.2,
                width * 0.62,
                height * 0.12,
                width * 0.7,
                height * 0.8,
                width * 0.18,
                height * 0.88
            );
            let _ = writeln!(
                svg,
                "<path d=\"M{} 0 C {} {} {} {} {width} {}\" stroke=\"#8a7a5a\" stroke-width=\"0.8\" fill=\"none\"/>",
                width * 0.55,
                width * 0.8,
                height * 0.4,
                width * 0.75,
                height * 0.7,
                height * 0.9
            );
        }
        Layer::Debug(_) => {
            for (index, colour) in ["#2c7bb6", "#abd9e9", "#fdae61", "#d7191c"]
                .iter()
                .enumerate()
            {
                let _ = writeln!(
                    svg,
                    "<rect x=\"{}\" width=\"{}\" height=\"{height}\" fill=\"{colour}\"/>",
                    width * index as f64 / 4.0,
                    width / 4.0 + 0.5
                );
            }
        }
    }
    let _ = writeln!(svg, "</g>");
    let _ = writeln!(
        svg,
        "<rect x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"none\" stroke=\"{OUTLINE}\"/>",
        width - 1.0,
        height - 1.0
    );
    let _ = writeln!(svg, "</g>");
}

/// The control with the panel `open` or not, `shown` the layer the map shows.
pub fn write(open: bool, shown: Layer) -> String {
    let (width, height) = layers::size(open);
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" font-family=\"sans-serif\">"
    );
    if open {
        let (panel_width, panel_height) = layers::panel_size();
        let _ = writeln!(
            svg,
            "<rect x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{PAPER}\" fill-opacity=\"0.95\" stroke=\"{OUTLINE}\"/>",
            panel_width - 1.0,
            panel_height - 1.0
        );
        for (layer, place) in layers::places() {
            let [left, top, place_width, place_height] = place;
            let chosen = layer == shown;
            match layer {
                Layer::Look | Layer::Ground | Layer::Drawing => {
                    swatch(&mut svg, layer, place);
                    if chosen {
                        let _ = writeln!(
                            svg,
                            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"none\" stroke=\"{TEXT}\" stroke-width=\"2\"/>",
                            left - 1.0,
                            top - 1.0,
                            place_width + 2.0,
                            place_height + 2.0
                        );
                    }
                    let _ = writeln!(
                        svg,
                        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-size=\"11\" fill=\"{TEXT}\" font-weight=\"{}\">{}</text>",
                        left + place_width / 2.0,
                        top + place_height + TILE_LABEL / 2.0 + 1.0,
                        if chosen { "bold" } else { "normal" },
                        layer.label()
                    );
                }
                Layer::Debug(_) => {
                    let (fill, ink) = if chosen { (TEXT, PAPER) } else { (PAPER, TEXT) };
                    let _ = writeln!(
                        svg,
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"{fill}\" stroke=\"{OUTLINE}\"/>",
                        left + 0.5,
                        top + 0.5,
                        place_width - 1.0,
                        place_height - 1.0
                    );
                    let _ = writeln!(
                        svg,
                        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-size=\"11\" fill=\"{ink}\">{}</text>",
                        left + place_width / 2.0,
                        top + place_height / 2.0,
                        layer.label()
                    );
                }
            }
        }
    }
    // the button: the layer shown, and the word under it on a band
    let [left, top, _, _] = layers::button(open);
    let _ = writeln!(
        svg,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{PAPER}\" stroke=\"{OUTLINE}\"/>",
        left + 0.5,
        top + 0.5,
        BUTTON - 1.0,
        BUTTON - 1.0
    );
    swatch(
        &mut svg,
        shown,
        [left + 4.0, top + 4.0, BUTTON - 8.0, BUTTON - 24.0],
    );
    let _ = writeln!(
        svg,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-size=\"11\" fill=\"{TEXT}\">Layers</text>",
        left + BUTTON / 2.0,
        top + BUTTON - 10.0
    );
    svg.push_str("</svg>\n");
    svg
}

/// Draws the control's picture again and gives it to the renderer if the one it has is not of what the
/// screen shows now (`Screen::layers_wanted`): before a frame, in the window and offscreen.
pub fn keep_current(screen: &mut Screen, renderer: &mut Renderer) -> Result<(), String> {
    if let Some((open, shown, scale_factor)) = screen.layers_wanted() {
        let image = rasterise::draw_svg(&write(open, shown), scale_factor)?;
        screen.layers_drawn(open, shown, scale_factor, image.width, image.height);
        renderer.set_image(Slot::Layers, &[image]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debug_view::DebugView;

    #[test]
    fn closed_it_is_the_button_and_open_it_names_every_layer_once() {
        let closed = write(false, Layer::Look);
        assert!(closed.contains(&format!("width=\"{BUTTON}\" height=\"{BUTTON}\"")));
        assert_eq!(closed.matches(">Layers</text>").count(), 1);
        assert!(!closed.contains(">Drawing</text>"));
        let open = write(true, Layer::Debug(DebugView::Flow));
        for layer in Layer::all() {
            assert_eq!(
                open.matches(&format!(">{}</text>", layer.label())).count(),
                1,
                "{layer:?}"
            );
        }
        // the chosen view is the one dark chip
        assert_eq!(open.matches(&format!("fill=\"{TEXT}\" stroke")).count(), 1);
        assert!(open.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn every_picture_of_it_is_drawn_by_resvg() {
        for layer in layers::MAPS
            .into_iter()
            .chain([Layer::Debug(DebugView::Depth)])
        {
            for open in [false, true] {
                let image =
                    rasterise::draw_svg(&write(open, layer), 2.0).expect("an svg resvg reads");
                let (width, height) = layers::size(open);
                assert_eq!(
                    (image.width, image.height),
                    ((width * 2.0) as u32, (height * 2.0) as u32)
                );
            }
        }
    }
}
