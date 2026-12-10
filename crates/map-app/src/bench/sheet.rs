//! The sheet: every scenario drawn at its first time, with its name, what it shows, the wind and
//! the time, and, where it names a sketch, the part of the sketch it is judged against beside it.
//! One SVG with the pictures embedded, drawn by resvg (which has the text and scales the
//! pictures), so there is no image library beyond the two the app has; a long list is cut into
//! pages of a few rows.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::bench::scenario::{Scenario, Scene};
use crate::bench::show::Show;
use crate::image::Image;
use crate::rasterise;

/// The size every scenario is drawn at on the sheet.
pub const PICTURE_SIZE: (u32, u32) = (640, 400);

/// How many scenarios a page of the sheet has.
pub const ROWS_PER_PAGE: usize = 4;

const MARGIN: u32 = 16;
const LABEL_HEIGHT: u32 = 54;
const PAPER: &str = "#f3f1ea";
const INK: &str = "#2b2b26";
const MUTED: &str = "#6b6a60";

/// What drawing a scenario took.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub chunks: usize,
    /// Making the scene (the generator, or the shapes) and giving it to the renderer.
    pub made: Duration,
    pub given: Duration,
    /// The first frame, drawn and read back, and the same frame again.
    pub first_frame: Duration,
    pub next_frame: Duration,
}

pub struct Entry {
    pub scenario: Scenario,
    pub picture: Image,
    pub timing: Timing,
}

pub fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let word = (u32::from(group[0]) << 16)
            | (u32::from(*group.get(1).unwrap_or(&0)) << 8)
            | u32::from(*group.get(2).unwrap_or(&0));
        for (index, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if index <= group.len() {
                text.push(DIGITS[((word >> shift) & 63) as usize] as char);
            } else {
                text.push('=');
            }
        }
    }
    text
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn embedded(image: &Image) -> Result<String, String> {
    Ok(format!(
        "data:image/png;base64,{}",
        base64(&image.png_bytes()?)
    ))
}

/// The part of a sketch the scenario names, as a picture, read from `repository`.
fn sketch_crop(scenario: &Scenario, repository: &Path) -> Result<Option<Image>, String> {
    let Some(sketch) = &scenario.sketch else {
        return Ok(None);
    };
    let whole = Image::read_png(&repository.join(&sketch.path))?;
    let [left, top, right, bottom] = sketch.crop;
    let pixel = |fraction: f64, across: u32| (fraction * f64::from(across)).round() as u32;
    let (left, top) = (pixel(left, whole.width), pixel(top, whole.height));
    let width = pixel(right, whole.width).saturating_sub(left).max(1);
    let height = pixel(bottom, whole.height).saturating_sub(top).max(1);
    Ok(Some(whole.cropped(left, top, width, height)))
}

fn describe(scenario: &Scenario, timing: &Timing) -> String {
    let scene = match &scenario.scene {
        Scene::Tiles { .. } => "a few real tiles".to_string(),
        Scene::Faked { .. } => "faked surroundings".to_string(),
    };
    format!(
        "{} · t = {} s · {scene} · {} chunks · {:.0} ms a frame",
        scenario.wind,
        scenario.times[0],
        timing.chunks,
        timing.next_frame.as_secs_f64() * 1000.0
    )
}

/// The SVG of one page of the sheet.
pub fn page_svg(entries: &[Entry], repository: &Path) -> Result<String, String> {
    let (width, height) = PICTURE_SIZE;
    let row = height + LABEL_HEIGHT + MARGIN;
    let total_width = 2 * width + 3 * MARGIN;
    let total_height = entries.len() as u32 * row + MARGIN;
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total_width}\" height=\"{total_height}\" font-family=\"sans-serif\">"
    );
    let _ = writeln!(
        svg,
        "<rect width=\"{total_width}\" height=\"{total_height}\" fill=\"{PAPER}\"/>"
    );
    for (index, entry) in entries.iter().enumerate() {
        let top = MARGIN + index as u32 * row;
        let picture_top = top + LABEL_HEIGHT;
        let scenario = &entry.scenario;
        let _ = writeln!(
            svg,
            "<text x=\"{MARGIN}\" y=\"{}\" font-size=\"17\" font-weight=\"bold\" fill=\"{INK}\">{}</text>",
            top + 18,
            escaped(&scenario.name)
        );
        let _ = writeln!(
            svg,
            "<text x=\"{MARGIN}\" y=\"{}\" font-size=\"14\" fill=\"{INK}\">{}</text>",
            top + 36,
            escaped(&scenario.shows)
        );
        let _ = writeln!(
            svg,
            "<text x=\"{MARGIN}\" y=\"{}\" font-size=\"12\" fill=\"{MUTED}\">{}</text>",
            top + 52,
            escaped(&describe(scenario, &entry.timing))
        );
        let _ = writeln!(
            svg,
            "<image x=\"{MARGIN}\" y=\"{picture_top}\" width=\"{width}\" height=\"{height}\" href=\"{}\"/>",
            embedded(&entry.picture)?
        );
        let sketch_left = 2 * MARGIN + width;
        match sketch_crop(scenario, repository)? {
            Some(crop) => {
                let _ = writeln!(
                    svg,
                    "<rect x=\"{sketch_left}\" y=\"{picture_top}\" width=\"{width}\" height=\"{height}\" fill=\"#d9d7cc\"/>\n<image x=\"{sketch_left}\" y=\"{picture_top}\" width=\"{width}\" height=\"{height}\" preserveAspectRatio=\"xMidYMid meet\" href=\"{}\"/>",
                    embedded(&crop)?
                );
                let named = scenario
                    .sketch
                    .as_ref()
                    .map(|sketch| sketch.path.display().to_string())
                    .unwrap_or_default();
                let _ = writeln!(
                    svg,
                    "<text x=\"{sketch_left}\" y=\"{}\" font-size=\"12\" fill=\"{MUTED}\">the sketch it is judged against: {}</text>",
                    top + 52,
                    escaped(&named)
                );
            }
            None => {
                let _ = writeln!(
                    svg,
                    "<text x=\"{sketch_left}\" y=\"{}\" font-size=\"12\" fill=\"{MUTED}\">no sketch is named for this one</text>",
                    top + 52
                );
            }
        }
    }
    svg.push_str("</svg>\n");
    Ok(svg)
}

/// Draws every scenario of `scenarios` at its first time and writes the sheet to `output` (or to
/// `output-1.png`, `output-2.png` ... if it takes more than one page). Returns the files written and
/// what each scenario took.
pub fn draw(
    show: &mut Show,
    scenarios: &[Scenario],
    output: &Path,
    repository: &Path,
) -> Result<(Vec<PathBuf>, Vec<Entry>), String> {
    rasterise::load_fonts();
    let mut entries = Vec::new();
    for scenario in scenarios {
        show.resized(PICTURE_SIZE.0, PICTURE_SIZE.1, 1.0);
        let loaded = show.load(scenario)?;
        let started = Instant::now();
        let picture = show.picture(scenario.times[0], scenario.wind)?;
        let first_frame = started.elapsed();
        let started = Instant::now();
        show.picture(scenario.times[0], scenario.wind)?;
        let next_frame = started.elapsed();
        entries.push(Entry {
            scenario: scenario.clone(),
            picture,
            timing: Timing {
                chunks: loaded.chunks,
                made: loaded.made,
                given: loaded.given,
                first_frame,
                next_frame,
            },
        });
    }
    let pages: Vec<&[Entry]> = entries.chunks(ROWS_PER_PAGE).collect();
    let mut written = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        let path = if pages.len() == 1 {
            output.to_path_buf()
        } else {
            let stem = output
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("sheet");
            output.with_file_name(format!("{stem}-{}.png", index + 1))
        };
        let svg = page_svg(page, repository)?;
        rasterise::draw_svg(&svg, 1.0)?
            .flattened([243, 241, 234])
            .write_png(&path)?;
        written.push(path);
    }
    Ok((written, entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_the_standard_one_with_padding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn text_is_escaped_for_the_svg() {
        assert_eq!(escaped("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
    }
}
