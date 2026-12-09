//! What is added to the height lines: the half-way lines on gentle ground, the
//! ticks on the innermost lines, the spot heights at the tops of hills and the
//! numbers on the index lines.
//!
//! The decisions live in `halfway`, `ticks`, `spot_heights` and
//! `contour_numbers`, which read numbers and nothing else. This puts them on
//! the page: it projects each
//! thing at the height it belongs at (a contour's own level, so that in the
//! tilted view a number sits where the lifted line is), turns each label to
//! run along the projected line, and leaves out a number that would cover one
//! already placed. The spot heights are placed first, the line numbers round them.

use crate::layout::Relief;
use crate::point::Point;

use super::contour_numbers::{is_free, stretches, RIM_MARGIN, TREE_CLEARANCE};
use super::drawing::Drawing;
use super::format::{number, path_data};
use super::halfway::{self, Halfway, DASH};
use super::labels::{readable_angle, text_width, Label, Rectangle, DOT_RADIUS};
use super::line_walk::bounds;
use super::palette::{
    CONTOUR_LAND, CONTOUR_WIDTH, HALFWAY_OPACITY, LABEL_FONT_SIZE, TICK_OPACITY, TICK_WIDTH,
};
use super::spot_heights::{choose, is_prominent, top_of, Spot};
use super::ticks::{self, LineTicks};

/// A line number's stretch is its text and this much more, in metres.
const WINDOW_EXTRA: f64 = 1.0;
/// How far the text of a spot height stands from its dot, in metres.
const SPOT_GAP: f64 = 0.8;

/// The half-way lines, ticks, spot heights and numbers of a layout, placed.
#[derive(Debug)]
pub(super) struct Annotations {
    /// The half-way lines that have a stretch to draw, and those stretches.
    pub(super) halfway: Vec<Halfway>,
    /// The lines that have ticks.
    pub(super) lines: Vec<LineTicks>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) spots: Vec<Spot>,
    /// The spot heights' labels first, then the numbers of the index lines.
    pub(super) labels: Vec<Label>,
}

impl Annotations {
    pub(super) fn new(drawing: &Drawing) -> Annotations {
        let layout = drawing.layout;
        let relief = layout.relief();
        let halfway = halfway::drawn(&relief.contours, relief.interval, |point| {
            relief.samples.slope_at(point)
        });
        let lines = ticks::all(&relief.contours, &halfway, |point| {
            layout.surface.height(point)
        });
        // A top is a spot height when it is the top of a ring that is a hilltop
        // (a hill the rim cuts has no top that is known) and stands out of its surroundings.
        let tops: Vec<Spot> = lines
            .iter()
            .filter(|line| line.hilltop && relief.contours[line.contour].closed)
            .filter_map(|line| top_of(&relief.contours[line.contour].points, &relief.samples))
            .filter(|top| is_prominent(top.height, top.point, |point| layout.surface.height(point)))
            .collect();
        let spots = choose(tops);
        let mut labels: Vec<Label> = Vec::new();
        for spot in &spots {
            if let Some(label) = spot_label(drawing, spot, &labels) {
                labels.push(label);
            }
        }
        number_the_index_lines(drawing, relief, &mut labels);
        Annotations {
            halfway,
            lines,
            spots,
            labels,
        }
    }

    /// Whether any line has ticks.
    pub(super) fn has_ticks(&self) -> bool {
        !self.lines.is_empty()
    }

    /// Whether any half-way line has a stretch to draw.
    pub(super) fn has_halfway(&self) -> bool {
        !self.halfway.is_empty()
    }

    /// The stretches of the half-way lines as one thin dashed path, each at the
    /// level of its line, or nothing.
    pub(super) fn halfway_lines(&self, drawing: &Drawing) -> String {
        let relief = drawing.layout.relief();
        let data: Vec<String> = self
            .halfway
            .iter()
            .flat_map(|line| {
                let level = relief.contours[line.contour].level;
                line.pieces
                    .iter()
                    .map(move |piece| path_data(&drawing.line_at(piece, level), false))
            })
            .collect();
        if data.is_empty() {
            return String::new();
        }
        drawing.clipped_group(format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"{CONTOUR_LAND}\" stroke-width=\"{}\" stroke-opacity=\"{}\" stroke-dasharray=\"{} {}\" stroke-linejoin=\"round\"/>\n",
            data.join(" "),
            number(CONTOUR_WIDTH),
            number(HALFWAY_OPACITY),
            number(DASH.0),
            number(DASH.1)
        ))
    }

    /// The ticks as one path, each at the level of its ring, or nothing.
    pub(super) fn ticks(&self, drawing: &Drawing) -> String {
        let strokes: Vec<String> = self
            .lines
            .iter()
            .flat_map(|line| {
                line.ticks.iter().map(move |tick| {
                    let (foot, tip) = (
                        drawing.at(tick.foot, line.level),
                        drawing.at(tick.tip, line.level),
                    );
                    format!(
                        "M{},{} L{},{}",
                        number(foot.x),
                        number(foot.y),
                        number(tip.x),
                        number(tip.y)
                    )
                })
            })
            .collect();
        if strokes.is_empty() {
            return String::new();
        }
        drawing.clipped_group(format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"{CONTOUR_LAND}\" stroke-width=\"{}\" stroke-opacity=\"{}\" stroke-linecap=\"round\"/>\n",
            strokes.join(" "),
            number(TICK_WIDTH),
            number(TICK_OPACITY)
        ))
    }
}

/// The label of a spot height: the dot on the hilltop and the text beside it,
/// upright, on the first of the four corners where it covers no label so far.
fn spot_label(drawing: &Drawing, spot: &Spot, placed: &[Label]) -> Option<Label> {
    let text = format!("{:.1}", spot.height);
    let dot = drawing.at(spot.point, spot.height);
    let width = text_width(&text, LABEL_FONT_SIZE);
    for (east, north) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let middle = dot
            + Point::new(
                east * (SPOT_GAP + width / 2.0),
                north * (SPOT_GAP + LABEL_FONT_SIZE * 0.3),
            );
        let text_box = Rectangle::of_text(middle, &text, 0.0);
        // The box of the dot and the text together.
        let corners: Vec<Point> = text_box
            .corners()
            .into_iter()
            .chain([
                dot + Point::new(DOT_RADIUS, DOT_RADIUS),
                dot - Point::new(DOT_RADIUS, DOT_RADIUS),
            ])
            .collect();
        let covers = bounding_box(&corners);
        if placed.iter().any(|label| label.covers.overlaps(&covers)) {
            continue;
        }
        return Some(Label {
            text,
            world: spot.point,
            height: spot.height,
            page: middle,
            angle: 0.0,
            dot: Some(dot),
            covers,
        });
    }
    None
}

/// The upright rectangle that holds `points`.
fn bounding_box(points: &[Point]) -> Rectangle {
    let (mut low, mut high) = (
        Point::new(f64::INFINITY, f64::INFINITY),
        Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for point in points {
        low = Point::new(low.x.min(point.x), low.y.min(point.y));
        high = Point::new(high.x.max(point.x), high.y.max(point.y));
    }
    Rectangle {
        centre: (low + high) * 0.5,
        half_along: (high.x - low.x) / 2.0,
        half_across: (high.y - low.y) / 2.0,
        angle: 0.0,
    }
}

/// The numbers of the index lines on land, one per section of each line that
/// has a stretch to stand on that covers nothing placed and is free of the path
/// and the crowns of trees.
fn number_the_index_lines(drawing: &Drawing, relief: &Relief, labels: &mut Vec<Label>) {
    let layout = drawing.layout;
    let path: &[Point] = layout.path.as_ref().map_or(&[], |path| &path.line);
    let trees: Vec<(Point, f64)> = layout
        .trees
        .iter()
        .map(|tree| (tree.point, tree.radius))
        .collect();
    for contour in relief
        .contours
        .iter()
        .filter(|contour| contour.is_index() && !contour.below_water())
    {
        let text = format!("{}", contour.level);
        let window = text_width(&text, LABEL_FONT_SIZE) + WINDOW_EXTRA;
        // Only the trees near enough to this line to matter are asked about each place.
        let (low, high) = bounds(&contour.points);
        let reach = |radius: f64| radius + TREE_CLEARANCE;
        let near: Vec<(Point, f64)> = trees
            .iter()
            .copied()
            .filter(|(middle, radius)| {
                middle.x >= low.x - reach(*radius)
                    && middle.x <= high.x + reach(*radius)
                    && middle.y >= low.y - reach(*radius)
                    && middle.y <= high.y + reach(*radius)
            })
            .collect();
        let sections = stretches(&contour.points, contour.closed, window, |point| {
            drawing.outline.distance(point) >= RIM_MARGIN && is_free(point, path, &near)
        });
        for section in sections {
            for stretch in section {
                let page = drawing.at(stretch.middle, contour.level);
                // The way the line runs on the page: in the tilted view the
                // projection of its direction, not the direction itself.
                let ahead = drawing.at(stretch.middle + stretch.direction, contour.level);
                let behind = drawing.at(stretch.middle - stretch.direction, contour.level);
                let angle = readable_angle(ahead - behind);
                let covers = Rectangle::of_text(page, &text, angle);
                if labels.iter().any(|label| label.covers.overlaps(&covers)) {
                    continue;
                }
                labels.push(Label {
                    text: text.clone(),
                    world: stretch.middle,
                    height: contour.level,
                    page,
                    angle,
                    dot: None,
                    covers,
                });
                break;
            }
        }
    }
}
