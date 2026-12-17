//! The palette as an SVG text, written by the app and drawn by resvg like the
//! map is. Sizes are logical pixels; the picture is drawn at the screen's scale.

use std::fmt::Write;

use crate::palette::{self, Choice, WIDTH};

/// A row is highlighted with this, a plain grey-green that sits on the paper colour.
const HIGHLIGHT: &str = "#c9d6b8";
const TEXT: &str = "#2b2b26";
const OUTLINE: &str = "#00000033";

/// The palette with the chosen row highlighted, or none of them.
pub fn write(chosen: Option<Choice>) -> String {
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{}\" font-family=\"sans-serif\" font-size=\"13\">",
        palette::height()
    );
    for row in palette::rows() {
        if Some(row.choice) == chosen {
            let _ = writeln!(
                svg,
                "<rect x=\"6\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"{HIGHLIGHT}\"/>",
                row.top,
                WIDTH - 12.0,
                row.height
            );
        }
        let middle = row.top + row.height / 2.0;
        if let Choice::Kind(kind) = row.choice {
            let [red, green, blue] = kind.colour();
            let _ = writeln!(
                svg,
                "<rect x=\"14\" y=\"{}\" width=\"22\" height=\"{}\" rx=\"3\" fill=\"#{red:02x}{green:02x}{blue:02x}\" stroke=\"{OUTLINE}\"/>",
                row.top + 4.0,
                row.height - 8.0
            );
        }
        let _ = writeln!(
            svg,
            "<text x=\"46\" y=\"{}\" dominant-baseline=\"central\" fill=\"{TEXT}\">{}</text>",
            middle,
            row.choice.label()
        );
    }
    svg.push_str("</svg>\n");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_tiles::TileKind;

    #[test]
    fn every_row_is_written_and_only_the_chosen_one_is_highlighted() {
        let svg = write(Some(Choice::Kind(TileKind::Wood)));
        for row in palette::rows() {
            assert!(svg.contains(&format!(">{}</text>", row.choice.label())));
        }
        assert_eq!(svg.matches(HIGHLIGHT).count(), 1);
        let highlighted_at = svg.find(HIGHLIGHT).unwrap();
        let wood_at = svg.find(">wood</text>").unwrap();
        let next_label_before_highlight = svg[..highlighted_at].matches("</text>").count();
        let labels_before_wood = svg[..wood_at].matches("</text>").count();
        assert_eq!(next_label_before_highlight, labels_before_wood);
    }

    #[test]
    fn with_no_row_chosen_every_row_is_written_and_none_is_highlighted() {
        let svg = write(None);
        for row in palette::rows() {
            assert!(svg.contains(&format!(">{}</text>", row.choice.label())));
        }
        assert_eq!(svg.matches(HIGHLIGHT).count(), 0);
    }

    #[test]
    fn a_kind_has_a_swatch_of_its_colour() {
        let [red, green, blue] = TileKind::Lake.colour();
        assert!(write(Some(Choice::Erase)).contains(&format!("#{red:02x}{green:02x}{blue:02x}")));
    }

    #[test]
    fn the_text_is_a_valid_svg_of_the_strips_size() {
        let svg = write(Some(Choice::Raise));
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains(&format!("width=\"{WIDTH}\"")));
        assert!(svg.trim_end().ends_with("</svg>"));
    }
}
