//! A world-aligned grid of buckets of segments, so that a question about the
//! neighbourhood of a point looks at the segments near it and not at every
//! segment of the map.
//!
//! A segment is entered in every bucket its bounding box touches. A query
//! visits the buckets that cover its box, so it may see a segment more than
//! once and some that are a little farther than asked: what it is told about a
//! segment must be a minimum or a maximum, never a count.

use crate::point::Point;

/// The side of a bucket, in metres.
const BUCKET: f64 = 8.0;
/// How far past the corners of the map the grid reaches, in metres: lines that
/// run on under water, and creeks, end a little way outside the hexes.
const MARGIN: f64 = 24.0;

#[derive(Clone, Copy, Debug)]
pub(in crate::layout) struct Segment {
    pub(in crate::layout) start: Point,
    pub(in crate::layout) end: Point,
    /// What the segment belongs to: the index of its chain or its line.
    pub(in crate::layout) owner: usize,
}

impl Segment {
    pub(in crate::layout) fn distance(&self, point: Point) -> f64 {
        point.distance_to_segment(self.start, self.end)
    }
}

#[derive(Debug)]
pub(in crate::layout) struct SegmentIndex {
    origin: Point,
    columns: usize,
    rows: usize,
    buckets: Vec<Vec<u32>>,
    segments: Vec<Segment>,
}

impl SegmentIndex {
    /// The index of `segments`, for a map inside `bounds`.
    pub(in crate::layout) fn new(bounds: (Point, Point), segments: Vec<Segment>) -> SegmentIndex {
        let origin = Point::new(bounds.0.x - MARGIN, bounds.0.y - MARGIN);
        let columns = ((bounds.1.x + MARGIN - origin.x) / BUCKET).ceil() as usize + 1;
        let rows = ((bounds.1.y + MARGIN - origin.y) / BUCKET).ceil() as usize + 1;
        let mut index = SegmentIndex {
            origin,
            columns,
            rows,
            buckets: vec![Vec::new(); columns * rows],
            segments: Vec::new(),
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
        index.segments = segments;
        index
    }

    /// The bucket a point is in, the nearest one if it is off the grid.
    fn cell_of(&self, point: Point) -> (usize, usize) {
        let clamp = |value: f64, count: usize| (value.floor().max(0.0) as usize).min(count - 1);
        (
            clamp((point.x - self.origin.x) / BUCKET, self.columns),
            clamp((point.y - self.origin.y) / BUCKET, self.rows),
        )
    }

    /// Calls `visit` with every segment in the buckets that cover the square of
    /// half-side `radius` round `point`, which includes every segment within
    /// `radius` of it.
    pub(in crate::layout) fn near(
        &self,
        point: Point,
        radius: f64,
        mut visit: impl FnMut(&Segment),
    ) {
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

    /// The distance from `point` to the nearest segment whose owner `keep`
    /// accepts, or `cap` if none is nearer. It looks in rings of buckets round
    /// the point and stops when the next ring cannot hold anything nearer.
    pub(in crate::layout) fn nearest(
        &self,
        point: Point,
        cap: f64,
        keep: impl Fn(usize) -> bool,
    ) -> f64 {
        let (column, row) = self.cell_of(point);
        let mut nearest = cap;
        let farthest_ring = self.columns.max(self.rows);
        for ring in 0..=farthest_ring {
            // Every bucket of this ring is at least this far from the point.
            if (ring as f64 - 1.0) * BUCKET > nearest {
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

/// The segments of a polyline, a ring's last point joined to its first.
pub(in crate::layout) fn segments_of(points: &[Point], closed: bool, owner: usize) -> Vec<Segment> {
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
