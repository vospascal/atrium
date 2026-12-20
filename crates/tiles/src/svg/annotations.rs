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

use crate::layout::{Contour, Relief};
use crate::parallel::in_parallel;
use crate::point::Point;

use super::contour_numbers::{stretches, Taken, RIM_MARGIN};
use super::drawing::Drawing;
use super::format::number;
use super::halfway::{self, Halfway, DASH};
use super::labels::{readable_angle, text_width, Label, Rectangle, DOT_RADIUS};
use super::palette::{
    CONTOUR_LAND, CONTOUR_WIDTH, HALFWAY_OPACITY, LABEL_FONT_SIZE, TICK_OPACITY, TICK_WIDTH,
};
use super::sheet::{Group, Paint, Part, PathShape};
use super::spot_heights::{choose, is_prominent, top_of, Spot};
use super::ticks::{self, LineTicks};

/// A line number's stretch is its text and this much more, in metres.
const WINDOW_EXTRA: f64 = 1.0;
/// The steepest ground an index line is numbered on, rise over run: on a cliff's face (`Cliff::face_slope`, 3.7) the
/// lines are a metre or less apart on the page and a number there stands on its neighbours. Nothing but a
/// cliff is steeper than 2 (63 degrees), so no other number moves.
const STEEPEST_NUMBERED: f64 = 2.0;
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

/// What of the notes is of the heights alone: the half-way lines, the ticks and the spot heights.
/// The same for the same ground; the labels keep clear of the paths and trees and are placed again.
#[derive(Debug, Clone)]
pub(super) struct OfGround {
    halfway: Vec<Halfway>,
    lines: Vec<LineTicks>,
    spots: Vec<Spot>,
}

impl Annotations {
    pub(super) fn new(drawing: &Drawing) -> Annotations {
        Annotations::on(drawing, None)
    }

    /// The notes of `drawing`, with what is of its ground taken from `ground` when it is given: the
    /// notes of a drawing of the same ground (`Layout::ground_id`).
    pub(super) fn on(drawing: &Drawing, ground: Option<OfGround>) -> Annotations {
        let layout = drawing.layout;
        let relief = layout.relief();
        let OfGround {
            halfway,
            lines,
            spots,
        } = ground.unwrap_or_else(|| {
            let halfway = halfway::drawn(&relief.contours, relief.interval, |point| {
                relief.samples.slope_at(point)
            });
            let lines = ticks::all(&relief.contours, &halfway, |point| {
                layout.surface.height(point)
            });
            // A top is a spot height when it is the top of a ring that is a hilltop
            // (a hill the rim cuts has no top that is known) and stands out of its surroundings.
            let hilltops: Vec<&LineTicks> = lines
                .iter()
                .filter(|line| line.hilltop && relief.contours[line.contour].closed)
                .collect();
            // Each ring's top is found from that ring alone: on every core, kept in the order of the lines.
            let tops: Vec<Spot> = in_parallel(&hilltops, |line| {
                top_of(&relief.contours[line.contour].points, &relief.samples).filter(|top| {
                    is_prominent(top.height, top.point, |point| layout.surface.height(point))
                })
            })
            .into_iter()
            .flatten()
            .collect();
            OfGround {
                halfway,
                lines,
                spots: choose(tops),
            }
        });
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

    /// What of these notes is of the ground alone, for the notes of a drawing of the same ground.
    pub(super) fn of_ground(&self) -> OfGround {
        OfGround {
            halfway: self.halfway.clone(),
            lines: self.lines.clone(),
            spots: self.spots.clone(),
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
    pub(super) fn halfway_lines(&self, drawing: &Drawing) -> Option<Group> {
        let relief = drawing.layout.relief();
        let parts: Vec<Part> = self
            .halfway
            .iter()
            .flat_map(|line| {
                let level = relief.contours[line.contour].level;
                line.pieces
                    .iter()
                    .map(move |piece| Part::line(drawing.line_at(piece, level), false))
            })
            .collect();
        if parts.is_empty() {
            return None;
        }
        Group::clipped(vec![PathShape::shape(
            format!(
                "fill=\"none\" stroke=\"{CONTOUR_LAND}\" stroke-width=\"{}\" stroke-opacity=\"{}\" stroke-dasharray=\"{} {}\" stroke-linejoin=\"round\"",
                number(CONTOUR_WIDTH),
                number(HALFWAY_OPACITY),
                number(DASH.0),
                number(DASH.1)
            ),
            Paint::Dashed,
            parts,
        )])
    }

    /// The ticks as one path, each at the level of its ring, or nothing.
    pub(super) fn ticks(&self, drawing: &Drawing) -> Option<Group> {
        let strokes: Vec<Part> = self
            .lines
            .iter()
            .flat_map(|line| {
                line.ticks.iter().map(move |tick| {
                    Part::line(
                        vec![
                            drawing.at(tick.foot, line.level),
                            drawing.at(tick.tip, line.level),
                        ],
                        false,
                    )
                })
            })
            .collect();
        if strokes.is_empty() {
            return None;
        }
        Group::clipped(vec![PathShape::shape(
            format!(
                "fill=\"none\" stroke=\"{CONTOUR_LAND}\" stroke-width=\"{}\" stroke-opacity=\"{}\" stroke-linecap=\"round\"",
                number(TICK_WIDTH),
                number(TICK_OPACITY)
            ),
            Paint::Line,
            strokes,
        )])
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
/// has a stretch to stand on that covers nothing placed and is free of the paths
/// and the crowns of trees.
fn number_the_index_lines(drawing: &Drawing, relief: &Relief, labels: &mut Vec<Label>) {
    let layout = drawing.layout;
    let taken = Taken::new(
        layout.bounds,
        layout
            .paths
            .iter()
            .map(|path| (path.line.as_slice(), path.width())),
        layout
            .trees
            .iter()
            .map(|tree| (tree.point, tree.radius))
            .collect(),
    );
    let lines: Vec<(&Contour, String, f64)> = relief
        .contours
        .iter()
        .filter(|contour| contour.is_index() && !contour.below_water())
        .map(|contour| {
            let text = format!("{}", contour.level);
            let window = text_width(&text, LABEL_FONT_SIZE) + WINDOW_EXTRA;
            (contour, text, window)
        })
        .collect();
    // The stretches of a line depend on that line alone (what is placed is asked about after):
    // they are worked out on every core, and the numbers are placed one line after the other.
    let outline = &drawing.outline;
    // read from the relief's 1 m grid, as the half-way lines read it
    let gentle = |point: Point| {
        relief
            .samples
            .slope_at(point)
            .is_none_or(|slope| slope <= STEEPEST_NUMBERED)
    };
    let stretches_of_lines = in_parallel(&lines, |(contour, _, window)| {
        stretches(&contour.points, contour.closed, *window, |point| {
            outline.clear_by(point, RIM_MARGIN) && taken.is_free(point) && gentle(point)
        })
    });
    for ((contour, text, _), sections) in lines.iter().zip(stretches_of_lines) {
        for section in sections {
            for stretch in section {
                let page = drawing.at(stretch.middle, contour.level);
                // The way the line runs on the page: in the tilted view the
                // projection of its direction, not the direction itself.
                let ahead = drawing.at(stretch.middle + stretch.direction, contour.level);
                let behind = drawing.at(stretch.middle - stretch.direction, contour.level);
                let angle = readable_angle(ahead - behind);
                let covers = Rectangle::of_text(page, text, angle);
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
