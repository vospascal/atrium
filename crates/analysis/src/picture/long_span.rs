//! The long span's picture: the self-similarity matrix of the windows' note
//! profiles as a grey square (white = alike, black = the least alike the
//! file has), time running right and down, the change points as red lines;
//! under it the novelty curve with its threshold.

use super::canvas::{Canvas, Colour, BLACK, CHARACTER_WIDTH, LINE_HEIGHT, MUTED};
use super::{time_step, wrap};
use crate::long_span::clock;
use crate::report::LongSpan;

const LEFT: usize = 110;
const RIGHT: usize = 30;
/// The matrix is about this many pixels on a side (cells are whole pixels).
const MATRIX_SIDE: usize = 640;
const NOVELTY_HEIGHT: usize = 110;
const GAP: usize = 14;
const MINIMUM_WIDTH: usize = 760;
const CHANGE: Colour = [214, 39, 40];
const CURVE: Colour = [31, 119, 180];

/// The picture of `long_span`, under `heading`, as a PNG file.
pub fn long_span_picture(heading: &str, long_span: &LongSpan) -> Vec<u8> {
    let count = long_span.windows.len().max(1);
    let cell = (MATRIX_SIDE / count).max(1);
    let side = cell * count;
    let width = (LEFT + side + RIGHT).max(MINIMUM_WIDTH);
    let fitting = (width - 20) / CHARACTER_WIDTH;
    let mut heading_lines = wrap(heading, fitting);
    heading_lines.truncate(2);
    let key = wrap(&key_line(long_span), fitting);
    let top = 8 + (heading_lines.len() + key.len()) * LINE_HEIGHT + GAP + LINE_HEIGHT;
    let novelty_top = top + side + LINE_HEIGHT + GAP + LINE_HEIGHT;
    let height = novelty_top + NOVELTY_HEIGHT + 2 * LINE_HEIGHT;
    let mut canvas = Canvas::new(width, height);

    let mut y = 8;
    for line in &heading_lines {
        canvas.text(10, y, line, BLACK);
        y += LINE_HEIGHT;
    }
    for line in &key {
        canvas.text(10, y, line, MUTED);
        y += LINE_HEIGHT;
    }

    // The matrix: the least alike pair is black.
    let least = long_span
        .similarity
        .iter()
        .flatten()
        .copied()
        .fold(1.0f64, f64::min);
    for (row, values) in long_span.similarity.iter().enumerate() {
        for (column, value) in values.iter().enumerate() {
            let grey = ((value - least) / (1.0 - least).max(1e-9)).clamp(0.0, 1.0);
            let level = (grey * 255.0).round() as u8;
            canvas.fill(
                LEFT + column * cell,
                top + row * cell,
                cell,
                cell,
                [level, level, level],
            );
        }
    }
    canvas.outline(LEFT, top, side, side, BLACK);
    let seconds = count as f64 * long_span.window_seconds;
    let step = time_step(seconds);
    let pixels_per_second = side as f64 / seconds;
    let mut tick = 0.0;
    while tick <= seconds + 1e-9 {
        let offset = (tick * pixels_per_second) as usize;
        canvas.fill(LEFT + offset, top + side, 1, 5, BLACK);
        canvas.text_centred(LEFT + offset, top + side + 7, &clock(tick), BLACK);
        canvas.fill(LEFT - 5, top + offset.min(side - 1), 5, 1, BLACK);
        canvas.text_right(
            LEFT - 8,
            (top + offset).saturating_sub(7),
            &clock(tick),
            BLACK,
        );
        tick += step;
    }
    for point in &long_span.change_points {
        let offset = (point.seconds * pixels_per_second) as usize;
        canvas.fill(LEFT + offset, top, 1, side, CHANGE);
        canvas.fill(LEFT, top + offset.min(side - 1), side, 1, CHANGE);
    }

    // The novelty curve on the matrix's time axis, 0 to 1.
    let panel_top = novelty_top;
    canvas.text(LEFT, panel_top - LINE_HEIGHT - 2, "novelty (0 to 1)", BLACK);
    canvas.outline(LEFT, panel_top, side, NOVELTY_HEIGHT, BLACK);
    let row = |value: f64| {
        panel_top + ((1.0 - value.clamp(0.0, 1.0)) * (NOVELTY_HEIGHT - 1) as f64) as usize
    };
    canvas.dotted(LEFT, row(long_span.novelty_threshold), side, 4, CHANGE);
    canvas.text_right(
        LEFT - 8,
        row(long_span.novelty_threshold).saturating_sub(7),
        &format!("{:.2}", long_span.novelty_threshold),
        CHANGE,
    );
    let at = |boundary: usize| {
        LEFT + (boundary as f64 * long_span.window_seconds * pixels_per_second) as usize
    };
    for boundary in 1..long_span.novelty.len() {
        canvas.line(
            (
                at(boundary - 1) as isize,
                row(long_span.novelty[boundary - 1]) as isize,
            ),
            (
                at(boundary) as isize,
                row(long_span.novelty[boundary]) as isize,
            ),
            CURVE,
        );
    }
    for point in &long_span.change_points {
        let offset = (point.seconds * pixels_per_second) as usize;
        canvas.fill(LEFT + offset, panel_top, 1, NOVELTY_HEIGHT, CHANGE);
    }
    canvas.text(
        LEFT,
        panel_top + NOVELTY_HEIGHT + 6,
        "white: alike; black: least alike; red: change points",
        MUTED,
    );
    canvas.png()
}

fn key_line(long_span: &LongSpan) -> String {
    let least = long_span
        .similarity
        .iter()
        .flatten()
        .copied()
        .fold(1.0f64, f64::min);
    format!(
        "{} windows of {:.0} s; the note profiles' likeness runs from {least:.2} (black) to 1 \
         (white); {} change points",
        long_span.windows.len(),
        long_span.window_seconds,
        long_span.change_points.len()
    )
}
