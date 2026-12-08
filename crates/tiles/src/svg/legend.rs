//! The legend, in its column left of the map, and a 30 m scale bar under it,
//! which measures east-west distance.

use crate::kinds::{rules, TileKind};
use crate::meet::Border;

use super::border::{border_drawing, outline_style, stroke_attributes, BorderDrawing, BorderStyle};
use super::flow_arrows;
use super::format::number;
use super::halfway::DASH;
use super::palette::{
    CONTOUR_INDEX_LAND_OPACITY, CONTOUR_INDEX_WIDTH, CONTOUR_LAND, CONTOUR_LAND_OPACITY,
    CONTOUR_WIDTH, LEGEND_LINE, MARGIN, OUTLINE, TICK_OPACITY, TICK_WIDTH,
};

/// A label longer than this does not fit beside the bar in the legend column, so
/// it goes under the bar.
const LABEL_BESIDE_THE_BAR: usize = 8;

/// What the legend says of the chevrons along the water lines.
const FLOW_KEY: &str = "arrow: the way the water flows";

/// A line of legend text is wrapped at this many characters, which is what
/// fits in the column beside a 3 m sample.
const WRAP_AT: usize = 22;

/// What the legend says about the contours of a map: how far apart the lines
/// are, how far apart the heavy ones, whether some are dashed half-way lines,
/// and whether some lines have ticks.
#[derive(Clone, Copy, Debug)]
pub(super) struct ContourKey {
    pub(super) interval: f64,
    /// How far apart the heavy lines are, when the map has any.
    pub(super) heavy: Option<f64>,
    /// Whether any half-way line is drawn.
    pub(super) halfway: bool,
    pub(super) ticks: bool,
}

/// The legend's entries for the contours, each as a sample and its lines of text.
fn contour_entries(key: &ContourKey) -> Vec<(Sample, Vec<String>)> {
    let mut entries = vec![(
        Sample::Light,
        wrapped(&format!("contours every {} m", key.interval)),
    )];
    if let Some(heavy) = key.heavy {
        entries.push((
            Sample::Heavy,
            wrapped(&format!(
                "heavy every {heavy} m, numbers are metres above the water"
            )),
        ));
    }
    if key.halfway {
        entries.push((
            Sample::Dashed,
            wrapped("dashed: half-way lines on gentle ground"),
        ));
    }
    if key.ticks {
        entries.push((Sample::Tick, wrapped("tick points downhill")));
    }
    entries
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sample {
    Light,
    Heavy,
    Dashed,
    Tick,
}

/// `text` broken at spaces into lines of at most `WRAP_AT` characters.
fn wrapped(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= WRAP_AT => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// How many legend lines the contours take, 0 for a map with none.
pub(super) fn contour_lines(key: Option<&ContourKey>) -> usize {
    key.map_or(0, |key| {
        contour_entries(key)
            .iter()
            .map(|(_, lines)| lines.len())
            .sum()
    })
}

/// How many legend lines the scale bar takes: one, or two when its label goes
/// under it.
pub(super) fn scale_lines(scale_label: &str) -> usize {
    if scale_label.chars().count() > LABEL_BESIDE_THE_BAR {
        2
    } else {
        1
    }
}

/// The little line, 3 m long, that stands for a kind of contour: thin, heavy,
/// thin and dashed, or a thin one with two ticks under it on its downhill side.
fn contour_sample(sample: Sample, x: f64, y: f64) -> String {
    let (width, opacity) = match sample {
        Sample::Heavy => (CONTOUR_INDEX_WIDTH, CONTOUR_INDEX_LAND_OPACITY),
        Sample::Light | Sample::Dashed | Sample::Tick => {
            (CONTOUR_WIDTH * 2.0, CONTOUR_LAND_OPACITY * 1.5)
        }
    };
    // The dashes of the sample are those of the lines.
    let dashes = if sample == Sample::Dashed {
        format!(
            " stroke-dasharray=\"{} {}\"",
            number(DASH.0),
            number(DASH.1)
        )
    } else {
        String::new()
    };
    let mut svg = format!(
        "<path d=\"M{},{} L{},{}\" fill=\"none\" stroke=\"{CONTOUR_LAND}\" stroke-width=\"{}\" stroke-opacity=\"{}\"{dashes}/>\n",
        number(x),
        number(y - 1.5),
        number(x + 3.0),
        number(y - 1.5),
        number(width),
        number(opacity)
    );
    if sample == Sample::Tick {
        svg.push_str(&format!(
            "<path d=\"M{},{} L{},{} M{},{} L{},{}\" fill=\"none\" stroke=\"{CONTOUR_LAND}\" stroke-width=\"{}\" stroke-opacity=\"{}\" stroke-linecap=\"round\"/>\n",
            number(x + 0.8),
            number(y - 1.5),
            number(x + 0.8),
            number(y - 0.3),
            number(x + 2.2),
            number(y - 1.5),
            number(x + 2.2),
            number(y - 0.3),
            number(TICK_WIDTH),
            number(TICK_OPACITY)
        ));
    }
    svg
}

pub(super) fn legend(
    left: f64,
    top: f64,
    kinds: &[TileKind],
    borders: &[Border],
    contours: Option<&ContourKey>,
    flow: bool,
    scale_label: &str,
) -> String {
    let (x, line_height) = (left + MARGIN, LEGEND_LINE);
    let mut svg = format!("<g font-family=\"sans-serif\" font-size=\"3\" fill=\"{OUTLINE}\">\n");
    let mut y = top + MARGIN + line_height;
    for kind in kinds {
        let kind_rules = rules(*kind);
        svg.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"3\" height=\"3\" fill=\"{}\" stroke=\"{OUTLINE}\" stroke-width=\"0.2\"/>\n<text x=\"{}\" y=\"{}\">{} {}</text>\n",
            number(x),
            number(y - 3.0),
            kind_rules.fill,
            number(x + 4.5),
            number(y - 0.3),
            kind_rules.code,
            kind_rules.name
        ));
        y += line_height;
    }
    for border in borders {
        let style = match border_drawing(*border) {
            Some(BorderDrawing::Stroke(style)) => Some(BorderStyle {
                width: style.width.min(1.6),
                ..style
            }),
            Some(BorderDrawing::LineOnly) => Some(outline_style()),
            None => None,
        };
        if let Some(style) = style {
            svg.push_str(&format!(
                "<path d=\"M{},{} L{},{}\" {}/>\n<text x=\"{}\" y=\"{}\">{}</text>\n",
                number(x),
                number(y - 1.5),
                number(x + 3.0),
                number(y - 1.5),
                stroke_attributes(&style, style.colour),
                number(x + 4.5),
                number(y - 0.3),
                border.name()
            ));
        }
        y += line_height;
    }
    if let Some(key) = contours {
        for (sample, lines) in contour_entries(key) {
            svg.push_str(&contour_sample(sample, x, y));
            for (number_of_line, line) in lines.iter().enumerate() {
                svg.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\">{line}</text>\n",
                    number(x + 4.5),
                    number(y - 0.3 + number_of_line as f64 * line_height)
                ));
            }
            y += line_height * lines.len() as f64;
        }
    }
    if flow {
        svg.push_str(&flow_arrows::sample(x, y));
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\">{FLOW_KEY}</text>\n",
            number(x + 4.5),
            number(y - 0.3)
        ));
        y += line_height;
    }
    let under = scale_lines(scale_label) == 2;
    svg.push_str(&format!(
        "<path d=\"M{},{} L{},{} M{},{} L{},{} M{},{} L{},{}\" fill=\"none\" stroke=\"{OUTLINE}\" stroke-width=\"0.4\"/>\n",
        number(x),
        number(y - 1.5),
        number(x + 30.0),
        number(y - 1.5),
        number(x),
        number(y - 2.5),
        number(x),
        number(y - 0.5),
        number(x + 30.0),
        number(y - 2.5),
        number(x + 30.0),
        number(y - 0.5),
    ));
    let (text_x, text_y) = if under {
        (x, y + line_height - 0.3)
    } else {
        (x + 31.5, y - 0.3)
    };
    svg.push_str(&format!(
        "<text x=\"{}\" y=\"{}\">{scale_label}</text>\n</g>\n",
        number(text_x),
        number(text_y)
    ));
    svg
}
