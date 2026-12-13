//! The path tools' decisions, apart from doing them: what a drag and a pair of clicks make of a way
//! (`footpath` and `track`), and which path a click of the eraser is on (`erase path`). Pure: the
//! ground points come from the window, the other paths from the pieces (`path_snap.rs`), and the
//! session (`session.rs`) commits what is decided here.
//!
//! A way is drawn in one of two ways, as a city builder's road is. Dragging draws it free, and the
//! pointer's points are smoothed into a curve as every path's line is (`atrium_tiles::smoothed_line`). A click with
//! no drag sets a start; the next click ends a straight way from it. Both ends of either way snap
//! to the paths near them (`path_snap.rs`).

use atrium_tiles::{smoothed_line, Stretch, Way};

use crate::path_snap;

type Point = (f64, f64);

/// The shortest drag, in metres along the ground, that draws a path: shorter is a slip of the hand.
pub const SHORTEST_DRAG_METRES: f64 = 2.0;

/// How far from the pointer, in metres, the eraser takes the drawn paths away.
pub const ERASE_RADIUS_METRES: f64 = 2.0;

/// A click of the eraser is on the generated path when it is within this far of the path's edge, in
/// metres, so a path 1.4 m wide is hit from 1.7 m off its line.
const CLICK_MARGIN_METRES: f64 = 1.0;

/// A point of a stretch is on a drawn way when the way's line runs this near it, in metres: half
/// the decimetre the way's points are rounded to.
const ON_THE_LINE_METRES: f64 = 0.05;

/// A point of a drag closer than this to the one before it, in metres, is the hand shaking.
const SMALLEST_STEP_METRES: f64 = 0.05;

/// The paths near a point: what the app finds in the pieces for the point's end of a way, within
/// `SNAP_METRES` of it.
pub type Others<'a> = &'a dyn Fn(Point) -> Vec<Stretch>;

/// What the path tools hold between one report of the pointer and the next.
#[derive(Debug, Default, PartialEq)]
pub struct PathTool {
    /// Where a straight way starts, after its first click.
    start: Option<Point>,
    /// The ground the pointer has gone over since the press, while a drag is going on.
    drag: Option<Vec<Point>>,
}

impl PathTool {
    /// Where the straight way being drawn starts, if a click has set it.
    pub fn start(&self) -> Option<Point> {
        self.start
    }

    pub fn set_start(&mut self, point: Point) {
        self.start = Some(point);
    }

    /// The ground the pointer has gone over in the drag going on, if one is.
    pub fn dragged(&self) -> Option<&[Point]> {
        self.drag.as_deref()
    }

    /// The pointer went down at `point`.
    pub fn begin_drag(&mut self, point: Point) {
        self.drag = Some(vec![point]);
    }

    /// The pointer moved to `point` with the button down: kept unless it is no distance from the
    /// last point kept.
    pub fn drag_to(&mut self, point: Point) {
        let Some(points) = &mut self.drag else {
            return;
        };
        let moved = points
            .last()
            .is_none_or(|last| (point.0 - last.0).hypot(point.1 - last.1) >= SMALLEST_STEP_METRES);
        if moved {
            points.push(point);
        }
    }

    /// The button came up: the ground the drag went over, and no drag going on.
    pub fn finish_drag(&mut self) -> Option<Vec<Point>> {
        self.drag.take()
    }

    /// Forgets the start and the drag (Escape, another tool).
    pub fn forget(&mut self) {
        *self = PathTool::default();
    }

    /// Forgets the start only.
    pub fn forget_start(&mut self) {
        self.start = None;
    }
}

/// The line of a freehand way from the ground a drag went over: the ends snapped to the paths near
/// them, then smoothed. None for a drag shorter than `SHORTEST_DRAG_METRES`.
pub fn freehand_line(ground: &[Point], others: Others) -> Option<Vec<Point>> {
    let length: f64 = ground
        .windows(2)
        .map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1))
        .sum();
    if length < SHORTEST_DRAG_METRES {
        return None;
    }
    let mut ground = ground.to_vec();
    let last = ground.len() - 1;
    ground[0] = snapped(ground[0], others);
    ground[last] = snapped(ground[last], others);
    Some(smoothed_line(&ground))
}

/// The line of a straight way from `start` to `end`, both snapped to the paths near them. None if
/// they are the same place.
pub fn straight_line(start: Point, end: Point, others: Others) -> Option<Vec<Point>> {
    let (start, end) = (snapped(start, others), snapped(end, others));
    (start != end).then(|| vec![start, end])
}

fn snapped(point: Point, others: Others) -> Point {
    path_snap::snapped(point, &others(point))
}

/// Whether a click at `point` is on the path the generator makes and not on one drawn: the nearest
/// path within the click's margin of its edge, and no drawn way along its line there.
///
/// `stretches` are the paths near the point (all of them, the generated one among them: the pieces
/// do not say which is which; within the snap's reach, which is more than a track's half width and
/// the margin) and `drawn` the ways of the map, so a stretch that lies on a drawn way is told from
/// the generated path by the way's own line.
pub fn on_generated_path(point: Point, stretches: &[Stretch], drawn: &[Way]) -> bool {
    let nearest = stretches
        .iter()
        .filter_map(|stretch| {
            let (far, at) = path_snap::nearest_point(point, std::slice::from_ref(stretch))?;
            (far <= stretch.width() / 2.0 + CLICK_MARGIN_METRES).then_some((far, at))
        })
        .min_by(|first, second| first.0.total_cmp(&second.0));
    let Some((_, at)) = nearest else {
        return false;
    };
    !drawn.iter().any(|way| {
        path_snap::distance_to_line(at, &way.points()).is_some_and(|far| far < ON_THE_LINE_METRES)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_tiles::WayKind;

    fn stretch(from: Point, to: Point, kind: WayKind) -> Stretch {
        Stretch { from, to, kind }
    }

    fn nothing_near(_: Point) -> Vec<Stretch> {
        Vec::new()
    }

    #[test]
    fn a_drag_keeps_the_points_the_pointer_went_over_and_not_a_hands_shake() {
        let mut tool = PathTool::default();
        assert_eq!(tool.dragged(), None);
        tool.drag_to((1.0, 1.0));
        assert_eq!(tool.dragged(), None, "no press, no drag");
        tool.begin_drag((0.0, 0.0));
        tool.drag_to((0.01, 0.0));
        tool.drag_to((1.0, 0.0));
        tool.drag_to((1.0, 0.02));
        tool.drag_to((2.0, 0.5));
        assert_eq!(
            tool.dragged(),
            Some(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.5)][..])
        );
        assert_eq!(
            tool.finish_drag(),
            Some(vec![(0.0, 0.0), (1.0, 0.0), (2.0, 0.5)])
        );
        assert_eq!(tool.dragged(), None);
    }

    #[test]
    fn forgetting_takes_away_the_start_and_the_drag() {
        let mut tool = PathTool::default();
        tool.set_start((3.0, 4.0));
        tool.begin_drag((0.0, 0.0));
        assert_eq!(tool.start(), Some((3.0, 4.0)));
        tool.forget_start();
        assert_eq!(tool.start(), None);
        assert!(tool.dragged().is_some());
        tool.set_start((3.0, 4.0));
        tool.forget();
        assert_eq!(tool, PathTool::default());
    }

    #[test]
    fn a_drag_shorter_than_two_metres_is_no_way_and_a_longer_one_is_a_curve_with_its_ends() {
        let short = [(0.0, 0.0), (0.8, 0.0), (1.9, 0.0)];
        assert_eq!(freehand_line(&short, &nothing_near), None);
        let long = [(0.0, 0.0), (3.0, 1.0), (6.0, 0.0), (9.0, 1.0)];
        let line = freehand_line(&long, &nothing_near).unwrap();
        assert_eq!(line.first(), long.first());
        assert_eq!(line.last(), long.last());
        assert!(line.len() > long.len());
    }

    #[test]
    fn the_ends_of_a_drag_snap_to_the_paths_near_them_and_the_middle_does_not() {
        let road = stretch((0.0, 2.0), (0.0, 30.0), WayKind::Footpath);
        let near = |point: Point| {
            if point.0.abs() < 20.0 {
                vec![road]
            } else {
                Vec::new()
            }
        };
        // starts 1.5 m off the line of the path, ends 12 m from it: only the start moves, and the curve
        // runs from there to where the hand ended
        let drag = [(1.5, 10.0), (6.0, 11.0), (12.0, 10.0)];
        let line = freehand_line(&drag, &near).unwrap();
        assert_eq!(line.first(), Some(&(0.0, 10.0)));
        assert_eq!(line.last(), Some(&(12.0, 10.0)));
    }

    #[test]
    fn a_straight_way_is_two_snapped_points_and_two_that_land_together_are_none() {
        let road = stretch((0.0, 0.0), (0.0, 20.0), WayKind::Footpath);
        let near = |_: Point| vec![road];
        assert_eq!(
            straight_line((10.0, 10.0), (1.0, 12.0), &near),
            Some(vec![(10.0, 10.0), (0.0, 12.0)])
        );
        assert_eq!(
            straight_line((1.0, 10.0), (-1.0, 10.5), &near),
            Some(vec![(0.0, 10.0), (0.0, 10.5)])
        );
        assert_eq!(straight_line((1.0, 10.0), (-1.0, 10.0), &near), None);
        assert_eq!(straight_line((5.0, 5.0), (5.0, 5.0), &nothing_near), None);
    }

    #[test]
    fn a_click_is_on_the_generated_path_within_its_half_width_and_a_metre() {
        let generated = stretch((0.0, 0.0), (20.0, 0.0), WayKind::Footpath);
        // 1.69 m off a line 1.4 m wide is within 0.7 + 1
        assert!(on_generated_path((10.0, 1.69), &[generated], &[]));
        assert!(!on_generated_path((10.0, 1.8), &[generated], &[]));
        assert!(!on_generated_path((10.0, 0.0), &[], &[]));
    }

    #[test]
    fn a_click_on_a_drawn_way_is_not_on_the_generated_path_and_one_beside_it_is() {
        // the generated path east along the axis, and a track drawn over the same ground to its north
        let generated = stretch((0.0, 0.0), (30.0, 0.0), WayKind::Footpath);
        let track = Way::new(WayKind::Track, &[(0.0, 5.0), (30.0, 5.0)]).unwrap();
        let drawn = stretch((0.0, 5.0), (30.0, 5.0), WayKind::Track);
        let both = [generated, drawn];
        assert!(!on_generated_path(
            (15.0, 5.5),
            &both,
            std::slice::from_ref(&track)
        ));
        assert!(on_generated_path(
            (15.0, 0.5),
            &both,
            std::slice::from_ref(&track)
        ));
        // a drawn way laid over the generated path is what a click there is on: erase it, then the
        // generated path under it can be clicked
        let over = Way::new(WayKind::Footpath, &[(0.0, 0.0), (30.0, 0.0)]).unwrap();
        let along = stretch((0.0, 0.0), (30.0, 0.0), WayKind::Footpath);
        assert!(!on_generated_path(
            (15.0, 0.0),
            &[generated, along],
            &[over]
        ));
    }
}
