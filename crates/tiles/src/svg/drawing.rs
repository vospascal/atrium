//! What every layer draws with: the layout, the view, and the way a point of
//! the layout becomes a place on the page.
//!
//! A layer never does the arithmetic of a view. It says where a point stands
//! (on the ground, at the water level, at a height of its own) and gets the
//! page's place for it, through `View::project`. This also keeps track of the
//! lowest and the highest place on the page that anything was projected to, so
//! that the page can be made to hold everything that was drawn.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::layout::Layout;
use crate::parallel::{in_parallel, runs};
use crate::point::Point;

use super::outline::Outline;
use super::sheet::Part;
use super::view::View;

/// How far apart a line that follows the ground is sampled for its height, in
/// metres: a long straight stretch of a rim or a ditch would otherwise be a
/// straight line through the air over a hill.
const SAMPLE_SPACING: f64 = 2.0;

/// How many parts a job of `Drawing::parts_of` makes: a part is small, so a thread takes many.
const PARTS_PER_JOB: usize = 512;

pub(super) struct Drawing<'a> {
    pub(super) layout: &'a Layout,
    pub(super) view: View,
    /// The lowest and highest place up the page that was projected to.
    reach: Cell<(f64, f64)>,
    /// The ground's height at points already asked about: the layers ask about
    /// the same points of a chain or a region again and again.
    heights: RefCell<HashMap<(u64, u64), f64>>,
    /// The rim of the map.
    pub(super) outline: Outline,
}

impl<'a> Drawing<'a> {
    pub(super) fn new(layout: &'a Layout, view: View) -> Drawing<'a> {
        Drawing {
            layout,
            view,
            reach: Cell::new((f64::INFINITY, f64::NEG_INFINITY)),
            heights: RefCell::new(HashMap::new()),
            outline: Outline::new(layout),
        }
    }

    /// The height of what is seen at `point`: the ground, or the water where
    /// the ground is under it, in metres above the water. 0 for a view that
    /// shows no height, so that nothing is sampled for nothing. The ground
    /// under a point on the rim is the nearest inside the map.
    pub(super) fn ground_height(&self, point: Point) -> f64 {
        if !self.view.shows_height() {
            return 0.0;
        }
        let key = (point.x.to_bits(), point.y.to_bits());
        if let Some(height) = self.heights.borrow().get(&key) {
            return *height;
        }
        let height = self.layout.surface.height_near(point).max(0.0);
        self.heights.borrow_mut().insert(key, height);
        height
    }

    /// Where `point` is on the page when it stands `height` metres above the water.
    pub(super) fn at(&self, point: Point, height: f64) -> Point {
        let placed = self.view.project(point, height);
        let (low, high) = self.reach.get();
        self.reach.set((low.min(placed.y), high.max(placed.y)));
        placed
    }

    /// Where `point` is on the page when it stands on the ground.
    pub(super) fn on_ground(&self, point: Point) -> Point {
        self.at(point, self.ground_height(point))
    }

    /// A part for each of `things`, in their order, made on every core: `part` is given the
    /// thing and the view to project its points through. What the parts reach up the page is
    /// noted from their boxes, which is what projecting their points one by one through `at`
    /// notes. For a layer of very many small parts (the strips of the shading), where writing
    /// each part's numbers is the work.
    pub(super) fn parts_of<T: Sync>(
        &self,
        things: &[T],
        part: impl Fn(&T, View) -> Part + Sync,
    ) -> Vec<Part> {
        let view = self.view;
        let made = in_parallel(&runs(things.len(), PARTS_PER_JOB), |run| {
            things[run.clone()]
                .iter()
                .map(|thing| part(thing, view))
                .collect::<Vec<Part>>()
        });
        let parts: Vec<Part> = made.into_iter().flatten().collect();
        for part in parts.iter().filter(|part| !part.points.is_empty()) {
            self.reach_to(part.low.y);
            self.reach_to(part.high.y);
        }
        parts
    }

    /// Notes that something reaches as far up the page as `up`, which the
    /// points it was projected through do not say (the top of a crown is a
    /// radius above its middle).
    pub(super) fn reach_to(&self, up: f64) {
        let (low, high) = self.reach.get();
        self.reach.set((low.min(up), high.max(up)));
    }

    /// The lowest and highest place up the page that anything was projected
    /// to, or `None` if nothing was.
    pub(super) fn reach(&self) -> Option<(f64, f64)> {
        let (low, high) = self.reach.get();
        (low <= high).then_some((low, high))
    }

    /// A line of points at `height` all along it.
    pub(super) fn line_at(&self, points: &[Point], height: f64) -> Vec<Point> {
        points.iter().map(|point| self.at(*point, height)).collect()
    }

    /// A line that follows the ground, `above` metres over it, with a point
    /// sampled at least every `SAMPLE_SPACING` where the view shows height, so
    /// that it follows the ground between its points as well. A closed line
    /// has its last point joined to its first.
    pub(super) fn line_on_ground(&self, points: &[Point], closed: bool, above: f64) -> Vec<Point> {
        let sampled;
        let points = if self.view.shows_height() {
            sampled = sampled_at_least_every(points, closed, SAMPLE_SPACING);
            &sampled
        } else {
            points
        };
        points
            .iter()
            .map(|point| self.at(*point, self.ground_height(*point) + above))
            .collect()
    }
}

/// `points` with points between them so that no two are farther apart than `spacing`.
fn sampled_at_least_every(points: &[Point], closed: bool, spacing: f64) -> Vec<Point> {
    let mut sampled = Vec::with_capacity(points.len());
    let segments = if closed {
        points.len()
    } else {
        points.len().saturating_sub(1)
    };
    for index in 0..segments {
        let (from, to) = (points[index], points[(index + 1) % points.len()]);
        let pieces = (from.distance(to) / spacing).ceil().max(1.0) as usize;
        for piece in 0..pieces {
            sampled.push(from + (to - from) * (piece as f64 / pieces as f64));
        }
    }
    if !closed {
        sampled.extend(points.last());
    }
    sampled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_sampled_so_that_no_two_points_are_farther_apart_than_asked_and_keeps_its_own() {
        let line = [
            Point::new(0.0, 0.0),
            Point::new(9.0, 0.0),
            Point::new(9.0, 1.0),
        ];
        let sampled = sampled_at_least_every(&line, false, 2.0);
        for point in line {
            assert!(sampled.contains(&point));
        }
        assert!(sampled
            .windows(2)
            .all(|pair| pair[0].distance(pair[1]) <= 2.0 + 1e-12));
        assert_eq!(sampled.len(), 5 + 1 + 1);
        // A ring is joined from its last point back to its first, which is not repeated.
        let ring = sampled_at_least_every(&line, true, 2.0);
        assert!(ring
            .iter()
            .chain(ring.first())
            .collect::<Vec<_>>()
            .windows(2)
            .all(|pair| pair[0].distance(*pair[1]) <= 2.0 + 1e-12));
        assert_eq!(ring.iter().filter(|point| **point == line[0]).count(), 1);
        assert!(sampled_at_least_every(&[], false, 2.0).is_empty());
        assert_eq!(
            sampled_at_least_every(&[Point::new(1.0, 2.0)], false, 2.0),
            [Point::new(1.0, 2.0)]
        );
    }
}
