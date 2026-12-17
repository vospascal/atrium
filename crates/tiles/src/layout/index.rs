//! A world-aligned grid of buckets of segments, so that a question about the
//! neighbourhood of a point looks at the segments near it and not at every
//! segment of the map.
//!
//! A segment is entered in every bucket its bounding box touches. A query
//! visits the buckets that cover its box, so it may see a segment more than
//! once and some that are a little farther than asked: what it is told about a
//! segment must be a minimum or a maximum, never a count.

use crate::point::Point;
use crate::way::WayKind;

/// The side of a bucket, in metres, unless another is asked for.
const BUCKET: f64 = 8.0;
/// How far past the corners of the map the grid reaches, in metres: lines that
/// run on under water, and creeks, end a little way outside the hexes.
const MARGIN: f64 = 24.0;
/// How much wider than asked a question about "within a distance" looks, in metres: a distance is
/// rounded when it is taken, so a segment that measures exactly the distance asked may have its
/// nearest point a hair outside the square of that half-side.
pub(crate) const SLACK: f64 = 1e-6;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Segment {
    pub(crate) start: Point,
    pub(crate) end: Point,
    /// What the segment belongs to: the index of its chain or its line.
    pub(crate) owner: usize,
}

impl Segment {
    pub(crate) fn distance(&self, point: Point) -> f64 {
        point.distance_to_segment(self.start, self.end)
    }
}

#[derive(Debug)]
pub(crate) struct SegmentIndex {
    /// The side of a bucket, in metres.
    bucket: f64,
    origin: Point,
    columns: usize,
    rows: usize,
    buckets: Vec<Vec<u32>>,
    segments: Vec<Segment>,
    /// The lowest and the highest corner of the box round every segment; `None` with no segment.
    extent: Option<(Point, Point)>,
}

impl SegmentIndex {
    /// The index of `segments`, for a map inside `bounds`.
    pub(crate) fn new(bounds: (Point, Point), segments: Vec<Segment>) -> SegmentIndex {
        SegmentIndex::with_buckets(bounds, segments, BUCKET)
    }

    /// The same with buckets of `bucket` metres: wide ones for few segments that are asked about
    /// from far away, where most of what a search with small buckets visits is empty. What a
    /// question is answered does not depend on the size.
    pub(crate) fn with_buckets(
        bounds: (Point, Point),
        segments: Vec<Segment>,
        bucket: f64,
    ) -> SegmentIndex {
        let origin = Point::new(bounds.0.x - MARGIN, bounds.0.y - MARGIN);
        let columns = ((bounds.1.x + MARGIN - origin.x) / bucket).ceil() as usize + 1;
        let rows = ((bounds.1.y + MARGIN - origin.y) / bucket).ceil() as usize + 1;
        let mut index = SegmentIndex {
            bucket,
            origin,
            columns,
            rows,
            buckets: vec![Vec::new(); columns * rows],
            segments: Vec::new(),
            extent: None,
        };
        for (number, segment) in segments.iter().enumerate() {
            let (first_column, first_row) = index.cell_of(Point::new(
                segment.start.x.min(segment.end.x),
                segment.start.y.min(segment.end.y),
            ));
            let (last_column, last_row) = index.cell_of(Point::new(
                segment.start.x.max(segment.end.x),
                segment.start.y.max(segment.end.y),
            ));
            for row in first_row..=last_row {
                for column in first_column..=last_column {
                    index.buckets[row * columns + column].push(number as u32);
                }
            }
        }
        index.extent = segments.iter().fold(None, |extent, segment| {
            let (low, high) = extent.unwrap_or((segment.start, segment.start));
            Some((
                Point::new(
                    low.x.min(segment.start.x).min(segment.end.x),
                    low.y.min(segment.start.y).min(segment.end.y),
                ),
                Point::new(
                    high.x.max(segment.start.x).max(segment.end.x),
                    high.y.max(segment.start.y).max(segment.end.y),
                ),
            ))
        });
        index.segments = segments;
        index
    }

    /// Whether every segment is farther than `reach` from `point`, known from the box round them all: a
    /// question from far off, such as the tide's from every sample of a long lake to the border at its
    /// mouth, is answered without walking the empty rings of buckets between.
    fn wholly_beyond(&self, point: Point, reach: f64) -> bool {
        self.extent.is_none_or(|(low, high)| {
            let across = (low.x - point.x).max(point.x - high.x).max(0.0);
            let up = (low.y - point.y).max(point.y - high.y).max(0.0);
            across.hypot(up) > reach + SLACK
        })
    }

    /// The bucket a point is in, the nearest one if it is off the grid.
    fn cell_of(&self, point: Point) -> (usize, usize) {
        let clamp = |value: f64, count: usize| (value.floor().max(0.0) as usize).min(count - 1);
        (
            clamp((point.x - self.origin.x) / self.bucket, self.columns),
            clamp((point.y - self.origin.y) / self.bucket, self.rows),
        )
    }

    /// Calls `visit` with every segment in the buckets that cover the square of
    /// half-side `radius` round `point`, which includes every segment within
    /// `radius` of it.
    pub(crate) fn near(&self, point: Point, radius: f64, mut visit: impl FnMut(&Segment)) {
        let (first_column, first_row) =
            self.cell_of(Point::new(point.x - radius, point.y - radius));
        let (last_column, last_row) = self.cell_of(Point::new(point.x + radius, point.y + radius));
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                for number in &self.buckets[row * self.columns + column] {
                    visit(&self.segments[*number as usize]);
                }
            }
        }
    }

    /// Every segment it holds, in the order they were given: the order a bucket hands its own over in.
    pub(crate) fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// How many segments it holds.
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.segments.len()
    }

    /// Whether no segment is nearer to `point` than `reach`: what "the nearest of all of them is at
    /// least `reach` away" says, asked of the segments near the point alone.
    pub(crate) fn clear_by(&self, point: Point, reach: f64) -> bool {
        let mut clear = true;
        self.near(point, reach + SLACK, |segment| {
            clear &= segment.distance(point) >= reach;
        });
        clear
    }

    /// Calls `visit` with every segment that may be within `reach` of `point`, `reach` itself
    /// included, and with some that are farther: for a question whose distance depends on the
    /// segment's owner, where `reach` is the most any owner asks.
    pub(crate) fn within(&self, point: Point, reach: f64, visit: impl FnMut(&Segment)) {
        self.near(point, reach + SLACK, visit);
    }

    /// The distance from `point` to the nearest segment whose owner `keep`
    /// accepts, or `cap` if none is nearer. It looks in rings of buckets round
    /// the point and stops when the next ring cannot hold anything nearer.
    pub(crate) fn nearest(&self, point: Point, cap: f64, keep: impl Fn(usize) -> bool) -> f64 {
        if self.wholly_beyond(point, cap) {
            return cap;
        }
        let (column, row) = self.cell_of(point);
        let mut nearest = cap;
        let farthest_ring = self.columns.max(self.rows);
        for ring in 0..=farthest_ring {
            // Every bucket of this ring is at least this far from the point.
            if (ring as f64 - 1.0) * self.bucket > nearest {
                break;
            }
            let (low_row, high_row) = (row.saturating_sub(ring), (row + ring).min(self.rows - 1));
            let (low_column, high_column) = (
                column.saturating_sub(ring),
                (column + ring).min(self.columns - 1),
            );
            for visited_row in low_row..=high_row {
                for visited_column in low_column..=high_column {
                    let on_edge = visited_row.abs_diff(row) == ring
                        || visited_column.abs_diff(column) == ring;
                    if !on_edge {
                        continue;
                    }
                    for number in &self.buckets[visited_row * self.columns + visited_column] {
                        let segment = &self.segments[*number as usize];
                        if keep(segment.owner) {
                            nearest = nearest.min(segment.distance(point));
                        }
                    }
                }
            }
        }
        nearest
    }
}

/// Middles with a radius each, in a grid of buckets.
pub(crate) struct Discs {
    middles: SegmentIndex,
    radii: Vec<f64>,
    widest: f64,
}

impl Discs {
    pub(crate) fn new(bounds: (Point, Point), discs: impl Iterator<Item = (Point, f64)>) -> Discs {
        let (middles, radii): (Vec<Point>, Vec<f64>) = discs.unzip();
        Discs {
            middles: SegmentIndex::new(
                bounds,
                middles
                    .iter()
                    .enumerate()
                    .map(|(owner, middle)| spot(*middle, owner))
                    .collect(),
            ),
            widest: radii.iter().copied().fold(0.0, f64::max),
            radii,
        }
    }

    /// Calls `visit` with the number of a disc, the distance from `point` to its middle and its
    /// radius, for every disc whose middle is within its radius and `extra` of the point, and for
    /// some that are farther.
    pub(crate) fn near(&self, point: Point, extra: f64, mut visit: impl FnMut(usize, f64, f64)) {
        self.middles.within(point, self.widest + extra, |middle| {
            visit(
                middle.owner,
                middle.distance(point),
                self.radii[middle.owner],
            );
        });
    }
}

/// The lines of the paths, each with its width, in a grid of buckets. A distance is asked as it is
/// kept from the edge of a footpath: a path wider than a footpath has its edge nearer its line by
/// half the difference, so the same distance is kept farther from its line.
pub(crate) struct PathIndex {
    /// The segments of every path, each owned by its path's place in the paths.
    segments: SegmentIndex,
    /// How much wider each path is than a footpath, on each side, in metres.
    extra: Vec<f64>,
    widest_extra: f64,
}

impl PathIndex {
    /// The index of `paths`, each a line and its width in metres, for a map inside `bounds`.
    pub(crate) fn new<'a>(
        bounds: (Point, Point),
        paths: impl Iterator<Item = (&'a [Point], f64)>,
    ) -> PathIndex {
        let (segments, extra): (Vec<Vec<Segment>>, Vec<f64>) = paths
            .enumerate()
            .map(|(owner, (line, width))| {
                (
                    measured_segments(line, false, owner),
                    ((width - WayKind::Footpath.width()) / 2.0).max(0.0),
                )
            })
            .unzip();
        PathIndex {
            segments: SegmentIndex::new(bounds, segments.into_iter().flatten().collect()),
            widest_extra: extra.iter().copied().fold(0.0, f64::max),
            extra,
        }
    }

    /// Whether the edge of some path is within `reach` of `point`, `reach` itself included, by the
    /// measure of a footpath. No path is near when there is none.
    pub(crate) fn reaches(&self, point: Point, reach: f64) -> bool {
        let mut reached = false;
        self.segments
            .within(point, reach + self.widest_extra, |segment| {
                reached |= segment.distance(point) <= reach + self.extra[segment.owner];
            });
        reached
    }

    /// Whether the edge of every path is at least `reach` from `point`, by the same measure. With no
    /// path every place is clear.
    pub(crate) fn clear_by(&self, point: Point, reach: f64) -> bool {
        let mut clear = true;
        self.segments
            .within(point, reach + self.widest_extra, |segment| {
                clear &= segment.distance(point) >= reach + self.extra[segment.owner];
            });
        clear
    }
}

/// A point as a segment with no length: the distance to it is the distance to the point.
pub(crate) fn spot(point: Point, owner: usize) -> Segment {
    Segment {
        start: point,
        end: point,
        owner,
    }
}

/// The segments `Point::distance_to_line` measures to, so that the nearest of them is as far as
/// that says: those of the polyline, a closed one's last point joined to its first, and a line of
/// one point as that point.
pub(crate) fn measured_segments(points: &[Point], closed: bool, owner: usize) -> Vec<Segment> {
    let mut segments: Vec<Segment> = points
        .windows(2)
        .map(|pair| Segment {
            start: pair[0],
            end: pair[1],
            owner,
        })
        .collect();
    if closed && points.len() > 1 {
        segments.push(Segment {
            start: points[points.len() - 1],
            end: points[0],
            owner,
        });
    }
    if let [alone] = points {
        segments.push(spot(*alone, owner));
    }
    segments
}

/// The segments of a polyline, a ring's last point joined to its first.
pub(crate) fn segments_of(points: &[Point], closed: bool, owner: usize) -> Vec<Segment> {
    let mut segments: Vec<Segment> = points
        .windows(2)
        .map(|pair| Segment {
            start: pair[0],
            end: pair[1],
            owner,
        })
        .collect();
    if closed && points.len() > 2 {
        segments.push(Segment {
            start: points[points.len() - 1],
            end: points[0],
            owner,
        });
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wider_path_is_kept_from_by_its_edge_and_not_its_line() {
        let bounds = (Point::new(0.0, 0.0), Point::new(200.0, 200.0));
        let line = [Point::new(10.0, 100.0), Point::new(90.0, 100.0)];
        let footpath = PathIndex::new(bounds, [(&line[..], 1.4)].into_iter());
        let track = PathIndex::new(bounds, [(&line[..], 3.0)].into_iter());
        let above = |height: f64| Point::new(50.0, 100.0 + height);
        // Two metres from the edge of a footpath is two metres from its line; of a track, 2.8.
        assert!(footpath.clear_by(above(2.0), 2.0) && !footpath.clear_by(above(1.99), 2.0));
        assert!(track.clear_by(above(2.81), 2.0) && !track.clear_by(above(2.79), 2.0));
        assert!(footpath.reaches(above(2.0), 2.0) && !footpath.reaches(above(2.01), 2.0));
        assert!(track.reaches(above(2.79), 2.0) && !track.reaches(above(2.81), 2.0));
        // A path narrower than a footpath is no nearer than its line.
        let thin = PathIndex::new(bounds, [(&line[..], 0.5)].into_iter());
        assert!(thin.clear_by(above(2.0), 2.0) && !thin.clear_by(above(1.99), 2.0));
        // No paths: clear, and nothing within reach.
        let none = PathIndex::new(bounds, std::iter::empty());
        assert!(none.clear_by(above(0.0), 5.0) && !none.reaches(above(0.0), 5.0));
    }

    #[test]
    fn a_disc_is_met_from_as_far_as_its_radius_and_what_was_asked() {
        let bounds = (Point::new(0.0, 0.0), Point::new(200.0, 200.0));
        let discs = Discs::new(
            bounds,
            [
                (Point::new(50.0, 50.0), 3.0),
                (Point::new(150.0, 50.0), 20.0),
            ]
            .into_iter(),
        );
        let met = |point: Point, extra: f64| {
            let mut met = Vec::new();
            discs.near(point, extra, |number, distance, radius| {
                if distance <= radius + extra {
                    met.push(number);
                }
            });
            met.sort_unstable();
            met.dedup();
            met
        };
        assert_eq!(met(Point::new(55.0, 50.0), 2.0), vec![0]);
        assert_eq!(met(Point::new(55.0, 50.0), 1.99), Vec::<usize>::new());
        // The wide disc is met from 22 m, past the buckets round the place.
        assert_eq!(met(Point::new(128.0, 50.0), 2.0), vec![1]);
        assert_eq!(met(Point::new(100.0, 50.0), 2.0), Vec::<usize>::new());
    }
}
