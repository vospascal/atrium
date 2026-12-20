//! How sheltered a place of the sea is from the open sea: whether the waves of the open sea can reach it.
//!
//! The UK's Marine Nature Conservation Review grades a shore's exposure to waves by its fetch, the open water in
//! front of it (Hiscock 1996, as the MarLIN glossary gives it): "extremely sheltered" is a fully enclosed coast with
//! a fetch of no more than about 3 km, "ultra sheltered" one whose fetch is tens or at most a few hundred metres.
//! A Cornish ria's creeks are of those; an open coast is not. On a map a few hundred metres across the fetch out to
//! the map's rim is all there is to ask, and the sea goes on past the rim. So a place is asked, in `DIRECTIONS`
//! ways round it, whether the water runs on from it to the rim or farther than `OPEN_FETCH` without meeting land:
//! the share of the ways it does is how open the place is (`openness`), and it is sheltered when fewer than
//! `SHELTERED_BELOW` of them do. A ria with a narrow mouth sees the open sea only through it.
//!
//! This is the generator's own, of the map and not of the wind: what the bed is (sand the waves work, or mud that
//! settles where they do not) and whether a wood comes down to the water are the shore's over the years. The map
//! app's shelter (`map-app/src/shelter.rs`) is of the wind of the moment, for the waves drawn now.

use crate::point::Point;

/// How many ways round a place are asked.
const DIRECTIONS: usize = 32;
/// How far a way is walked over water before it counts as open, in metres. By eye: the scale of a map, and a
/// third of the 3 km of "extremely sheltered".
const OPEN_FETCH: f64 = 1000.0;
/// The step of the walk, in metres.
const STEP: f64 = 5.0;
/// The share of the ways open to the sea below which a place is sheltered: four of the 32, a window of 45
/// degrees. By eye: "fully enclosed" with a narrow window to the open water.
pub(super) const SHELTERED_BELOW: f64 = 4.0 / DIRECTIONS as f64;

/// How many of the `DIRECTIONS` ways from `from` run over water (`water` says where there is water and `None`
/// past the map's rim) to the rim or `OPEN_FETCH`, as a share; it stops counting, and says 1, once the place is
/// plainly not sheltered. The ways are asked from `facing` (the way to the open water, as a unit vector) outwards,
/// so a place on an open coast is answered after a few.
pub(super) fn openness(from: Point, facing: Point, water: &dyn Fn(Point) -> Option<bool>) -> f64 {
    let start = facing.y.atan2(facing.x);
    let mut open = 0;
    for turn in 0..DIRECTIONS {
        // 0, 1, -1, 2, -2, ...
        let step = (turn as i64 + 1) / 2 * if turn % 2 == 1 { 1 } else { -1 };
        let angle = start + step as f64 * std::f64::consts::TAU / DIRECTIONS as f64;
        let way = Point::new(angle.cos(), angle.sin());
        if runs_open(from, way, water) {
            open += 1;
            if open as f64 >= SHELTERED_BELOW * DIRECTIONS as f64 {
                return 1.0;
            }
        }
    }
    open as f64 / DIRECTIONS as f64
}

/// Whether the water runs on from `from` along `way` to the map's rim or to `OPEN_FETCH` without land.
fn runs_open(from: Point, way: Point, water: &dyn Fn(Point) -> Option<bool>) -> bool {
    let steps = (OPEN_FETCH / STEP) as usize;
    for step in 1..=steps {
        match water(from + way * (step as f64 * STEP)) {
            None => return true,
            Some(false) => return false,
            Some(true) => {}
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sea everywhere south of the line north = 0, land north of it, the map 2 km across.
    fn open_coast(point: Point) -> Option<bool> {
        (point.x.abs() < 1000.0 && point.y.abs() < 1000.0).then_some(point.y < 0.0)
    }

    /// A ria: land all round but for a creek 100 m wide running south from (0, 0) to the rim 1 km off.
    fn ria(point: Point) -> Option<bool> {
        let inside = point.x.abs() < 1000.0 && point.y.abs() < 1000.0;
        // the creek's head is a pool 300 m across round (0, 300), its channel to the south rim
        let pool = point.distance(Point::new(0.0, 300.0)) < 150.0;
        let channel = point.x.abs() < 50.0 && point.y < 300.0;
        inside.then_some(pool || channel)
    }

    #[test]
    fn an_open_coast_is_open_and_a_ria_s_head_is_sheltered() {
        let south = Point::new(0.0, -1.0);
        assert_eq!(openness(Point::new(0.0, -2.0), south, &open_coast), 1.0);
        // at the pool's north shore the channel is a window of a few degrees, 450 m off
        let at_the_head = openness(Point::new(0.0, 448.0), south, &ria);
        assert!(at_the_head < SHELTERED_BELOW, "{at_the_head}");
        // in the channel, looking down it, the window is wider but still under a sixth of the round
        let in_the_channel = openness(Point::new(0.0, 0.0), south, &ria);
        assert!(in_the_channel < SHELTERED_BELOW, "{in_the_channel}");
    }
}
