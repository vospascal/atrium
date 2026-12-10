//! The drawing as data: what the layers make, before any of it is written.
//!
//! Each layer makes groups of shapes, in drawing order, and each shape knows
//! where it lies. The whole drawing is written from this list (`whole`), and
//! so is every piece of ground (`pieces`), which is why a shape says where it
//! is and not only what it looks like. Nothing here knows a view: a layer has
//! already put every point where the view says (`Drawing::at`).
//!
//! A group is written inside the flipped group of the map (north up: a point
//! is `(east, north)`) except the labels, which are written after it in the
//! page's own frame (`(east, -north)`); `Sheet` keeps the two apart.

use std::ops::Range;

use crate::kinds::TileKind;
use crate::parallel::{in_parallel, runs};
use crate::point::Point;

use super::format::{end_path, number, path_data, polygon_data, push_points};

/// How many points of a line one job of `Part::lines` writes.
const STRETCH: usize = 4096;

/// What wraps a group of shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wrap {
    /// Nothing: the shapes stand in the map's group themselves.
    Bare,
    /// A group clipped to the map: what a line draws ends flat at the rim.
    Clipped,
    /// A group blurred by `SOFTEN` and then clipped to the map.
    Softened,
    /// The group of dots and text, with the font and the halo they share. Written
    /// after the flipped group of the map, in the page's own frame.
    Labels,
}

/// Shapes in drawing order and what wraps them.
#[derive(Clone, Debug)]
pub(super) struct Group {
    pub(super) wrap: Wrap,
    pub(super) shapes: Vec<Shape>,
}

impl Group {
    /// The shapes, or `None` for no shapes: an empty group writes nothing.
    pub(super) fn new(wrap: Wrap, shapes: Vec<Shape>) -> Option<Group> {
        (!shapes.is_empty()).then_some(Group { wrap, shapes })
    }

    pub(super) fn bare(shapes: Vec<Shape>) -> Option<Group> {
        Group::new(Wrap::Bare, shapes)
    }

    pub(super) fn clipped(shapes: Vec<Shape>) -> Option<Group> {
        Group::new(Wrap::Clipped, shapes)
    }

    pub(super) fn softened(shapes: Vec<Shape>) -> Option<Group> {
        Group::new(Wrap::Softened, shapes)
    }

    /// Whether anything in the group is clipped to the map, so that the document must define the clip.
    pub(super) fn uses_clip(&self) -> bool {
        matches!(self.wrap, Wrap::Clipped | Wrap::Softened)
            || self.shapes.iter().any(|shape| match shape {
                Shape::Placed(placed) => placed.clipped,
                Shape::Path(_) | Shape::Circle(_) => false,
            })
    }
}

/// All the groups of a drawing: those of the map, bottom to top, and the labels over them.
#[derive(Debug, Default)]
pub(super) struct Sheet {
    pub(super) map: Vec<Group>,
    /// Which of the groups of the map are things that stand over the water, in order: the
    /// layers a consumer that paints its own water over the drawing draws again on top
    /// (`Pieces::water`). The labels are over everything and are not listed.
    pub(super) over: Vec<usize>,
    pub(super) labels: Option<Group>,
}

impl Sheet {
    /// Puts a layer on top of those so far; a layer with nothing to draw is not put on.
    pub(super) fn add(&mut self, layer: Option<Group>) {
        self.map.extend(layer);
    }

    /// The same, for a layer that is a thing standing over the water.
    pub(super) fn add_over(&mut self, layer: Option<Group>) {
        if layer.is_some() {
            self.over.push(self.map.len());
        }
        self.add(layer);
    }

    /// Whether anything is clipped to the map, so that the document defines the clip.
    pub(super) fn uses_clip(&self) -> bool {
        self.map.iter().any(Group::uses_clip)
    }
}

/// A shape, and where it lies.
#[derive(Clone, Debug)]
pub(super) enum Shape {
    Path(PathShape),
    Circle(Circle),
    Placed(Placed),
}

/// How a path is painted, which says how it is cut to a piece of ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Paint {
    /// Filled: what is cut is a polygon.
    Filled,
    /// A stroke with nothing in it: what is cut is the stretches of the line.
    Line,
    /// A stroke in dashes: kept whole, so that no dash moves.
    Dashed,
}

/// One `<path>`: its attributes and the parts of its data.
#[derive(Clone, Debug)]
pub(super) struct PathShape {
    /// Everything after the data, as written (`fill="none" stroke=...`).
    pub(super) attributes: String,
    pub(super) paint: Paint,
    /// The kind whose pattern the path is filled with, if it is.
    pub(super) pattern: Option<TileKind>,
    pub(super) parts: Vec<Part>,
}

impl PathShape {
    pub(super) fn shape(attributes: String, paint: Paint, parts: Vec<Part>) -> Shape {
        Shape::Path(PathShape {
            attributes,
            paint,
            pattern: None,
            parts,
        })
    }

    /// The same, filled with the pattern of `kind`.
    pub(super) fn patterned(attributes: String, kind: TileKind, parts: Vec<Part>) -> Shape {
        Shape::Path(PathShape {
            attributes,
            paint: Paint::Filled,
            pattern: Some(kind),
            parts,
        })
    }

    /// The element as the document writes it, with `data` (the data of some of
    /// its parts, or of what was cut of them) joined by a space as its data.
    pub(super) fn written<S: AsRef<str>>(&self, data: &[S]) -> String {
        let data: Vec<&str> = data.iter().map(AsRef::as_ref).collect();
        format!("<path d=\"{}\" {}/>\n", data.join(" "), self.attributes)
    }
}

/// How the data of a part is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DataStyle {
    /// `M x,y L x,y`, closed with `Z` (`path_data`).
    Absolute,
    /// Relative moves along an axis, as short as can be (`polygon_data`); only for a ring.
    Relative,
}

impl DataStyle {
    /// The data of `points` in this style; a line (not closed) is always absolute.
    pub(super) fn written(self, points: &[Point], closed: bool) -> String {
        match self {
            DataStyle::Relative if closed => polygon_data(points),
            DataStyle::Relative | DataStyle::Absolute => path_data(points, closed),
        }
    }
}

/// One subpath: its points, whether it is closed, and its data as the document
/// writes it, which is not always the same for the same points (the shading
/// writes relative moves).
#[derive(Clone, Debug)]
pub(super) struct Part {
    pub(super) points: Vec<Point>,
    pub(super) closed: bool,
    /// How its data is written, which a stretch cut from it is written in too.
    pub(super) style: DataStyle,
    pub(super) data: String,
    /// The box round the points: the lowest and the highest.
    pub(super) low: Point,
    pub(super) high: Point,
}

impl Part {
    /// A line or a ring in absolute data (`M x,y L x,y`).
    pub(super) fn line(points: Vec<Point>, closed: bool) -> Part {
        let data = path_data(&points, closed);
        Part::with_data(points, closed, DataStyle::Absolute, data)
    }

    /// A part for each line or ring, as `line` makes it, written on every core, a long one in
    /// stretches of `STRETCH` points: the foot line of a map's land is one line of hundreds of
    /// thousands of points, and most of the work of the height lines.
    pub(super) fn lines(lines: Vec<(Vec<Point>, bool)>) -> Vec<Part> {
        let stretches: Vec<(usize, Range<usize>)> = lines
            .iter()
            .enumerate()
            .flat_map(|(line, (points, _))| {
                runs(points.len(), STRETCH)
                    .into_iter()
                    .map(move |stretch| (line, stretch))
            })
            .collect();
        let written = in_parallel(&stretches, |(line, stretch)| {
            let mut data = String::new();
            push_points(
                &mut data,
                &lines[*line].0[stretch.clone()],
                stretch.start == 0,
            );
            data
        });
        let mut data: Vec<String> = lines.iter().map(|_| String::new()).collect();
        for ((line, _), stretch) in stretches.iter().zip(written) {
            data[*line].push_str(&stretch);
        }
        lines
            .into_iter()
            .zip(data)
            .map(|((points, closed), mut data)| {
                end_path(&mut data, closed);
                Part::with_data(points, closed, DataStyle::Absolute, data)
            })
            .collect()
    }

    /// A ring in the shortest relative data (`h`, `v`, `l`).
    pub(super) fn relative(points: Vec<Point>) -> Part {
        let data = polygon_data(&points);
        Part::with_data(points, true, DataStyle::Relative, data)
    }

    fn with_data(points: Vec<Point>, closed: bool, style: DataStyle, data: String) -> Part {
        let (mut low, mut high) = (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        for point in &points {
            low = Point::new(low.x.min(point.x), low.y.min(point.y));
            high = Point::new(high.x.max(point.x), high.y.max(point.y));
        }
        Part {
            points,
            closed,
            style,
            data,
            low,
            high,
        }
    }
}

/// A circle: where it is, how far it reaches, and what else the document says of it.
#[derive(Clone, Debug)]
pub(super) struct Circle {
    pub(super) centre: Point,
    pub(super) radius: f64,
    /// Everything after the centre, starting with the radius as it is written.
    pub(super) attributes: String,
}

impl Circle {
    pub(super) fn shape(centre: Point, radius: f64, attributes: String) -> Shape {
        Shape::Circle(Circle {
            centre,
            radius,
            attributes,
        })
    }

    pub(super) fn written(&self) -> String {
        format!(
            "<circle cx=\"{}\" cy=\"{}\" {}/>\n",
            number(self.centre.x),
            number(self.centre.y),
            self.attributes
        )
    }
}

/// A thing put at a point (a text, a bar with a `translate`, a shadow): where,
/// how far it reaches from there, and its element as written.
#[derive(Clone, Debug)]
pub(super) struct Placed {
    pub(super) at: Point,
    pub(super) reach: f64,
    pub(super) text: String,
    /// Whether the element is clipped to the map by an attribute of its own.
    pub(super) clipped: bool,
}

impl Placed {
    pub(super) fn shape(at: Point, reach: f64, text: String) -> Shape {
        Shape::Placed(Placed {
            at,
            reach,
            text,
            clipped: false,
        })
    }

    /// The same, with `text` clipped to the map by an attribute of its own.
    pub(super) fn clipped(at: Point, reach: f64, text: String) -> Shape {
        Shape::Placed(Placed {
            at,
            reach,
            text,
            clipped: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of `count` points that wanders, some of them just under zero.
    fn wandering(count: usize, closed: bool) -> (Vec<Point>, bool) {
        let points = (0..count)
            .map(|index| {
                let along = index as f64;
                Point::new(along * 0.37 - 3.0, (along * 0.11).sin() * 40.0 - 0.004)
            })
            .collect();
        (points, closed)
    }

    #[test]
    fn lines_written_together_in_stretches_are_each_the_part_written_alone() {
        // Shorter than a stretch, exactly one, one point more, several, a ring, one point, none.
        let lines = vec![
            wandering(17, false),
            wandering(STRETCH, false),
            wandering(STRETCH + 1, true),
            wandering(3 * STRETCH + 5, false),
            wandering(2 * STRETCH, true),
            wandering(1, false),
            wandering(0, false),
            wandering(0, true),
        ];
        let together = Part::lines(lines.clone());
        assert_eq!(together.len(), lines.len());
        for ((points, closed), part) in lines.into_iter().zip(together) {
            let alone = Part::line(points, closed);
            assert_eq!(part.data, alone.data);
            assert_eq!(part.points, alone.points);
            assert_eq!(part.closed, alone.closed);
            assert_eq!(part.style, alone.style);
            // An empty part's box is the same nothing in both.
            assert_eq!((part.low, part.high), (alone.low, alone.high));
        }
    }

    #[test]
    fn an_empty_group_is_nothing_and_a_part_knows_its_box() {
        assert!(Group::clipped(Vec::new()).is_none());
        let part = Part::line(
            vec![
                Point::new(1.0, 5.0),
                Point::new(4.0, -2.0),
                Point::new(2.0, 3.0),
            ],
            false,
        );
        assert_eq!(
            (part.low, part.high),
            (Point::new(1.0, -2.0), Point::new(4.0, 5.0))
        );
        assert_eq!(part.data, "M1.00,5.00 L4.00,-2.00 L2.00,3.00");
        let mut sheet = Sheet::default();
        sheet.add(None);
        assert!(sheet.map.is_empty() && !sheet.uses_clip());
        sheet.add(Group::bare(vec![Placed::clipped(
            Point::new(0.0, 0.0),
            1.0,
            "<ellipse/>\n".to_owned(),
        )]));
        assert!(sheet.uses_clip());
    }

    #[test]
    fn a_path_is_written_with_its_parts_joined_by_a_space() {
        let shape = PathShape::shape(
            "fill=\"none\"".to_owned(),
            Paint::Line,
            vec![
                Part::line(vec![Point::new(0.0, 0.0), Point::new(1.0, 0.0)], false),
                Part::line(vec![Point::new(2.0, 0.0), Point::new(3.0, 0.0)], false),
            ],
        );
        let Shape::Path(path) = shape else {
            unreachable!()
        };
        let data: Vec<&str> = path.parts.iter().map(|part| part.data.as_str()).collect();
        assert_eq!(
            path.written(&data),
            "<path d=\"M0.00,0.00 L1.00,0.00 M2.00,0.00 L3.00,0.00\" fill=\"none\"/>\n"
        );
    }
}
