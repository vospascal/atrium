//! A way along an edge: a wood's side, a fence, a dike's or the dunes' foot, a few metres out from it, for the
//! animal that keeps to edges rather than crossing the open (`EDGE`, the fox). Made once for its herd, by following
//! the lines of equal distance from the edge both ways from its home, and smoothed, so it cuts the corners a little.
//! Where the animal is on it is a length along it.

use super::habitat::{Habitat, EDGE};

/// How far out from the edge it goes, in metres (by eye).
const OUT: f32 = 3.0;
/// The step it is followed in, in metres, how many to either side at the most, and the shortest way worth taking.
const STEP: f32 = 1.0;
const MOST_STEPS: usize = 45;
const SHORTEST: f32 = 12.0;
/// How often it is smoothed: what rounds a corner off.
const SMOOTHED: usize = 6;
/// The disk that must be clear round each of its points, in metres.
const CLEAR: f32 = 0.3;
/// Over how much of the way before and after a point its direction is taken, in metres.
const AHEAD: f32 = 0.9;

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// Its points, metres east and north of the herd's origin.
    points: Vec<(f32, f32)>,
    /// How far along the way each is.
    along: Vec<f32>,
}

/// Away from the edge at a point: the way the distance from it grows fastest, of length 1, or none.
pub fn away_from_edge(habitat: &Habitat, east: f64, north: f64) -> Option<(f32, f32)> {
    let reach = 1.5;
    let across = habitat.off_edge(east + reach, north) - habitat.off_edge(east - reach, north);
    let up = habitat.off_edge(east, north + reach) - habitat.off_edge(east, north - reach);
    let length = across.hypot(up);
    (length > 0.4).then(|| (across / length, up / length))
}

impl Route {
    /// The way past `start`, in metres of the herd's `origin`, if there is one long enough.
    pub fn along_edge(habitat: &Habitat, origin: (f64, f64), start: (f64, f64)) -> Option<Route> {
        let off = |at: (f64, f64)| habitat.off_edge(at.0, at.1);
        let free = |at: (f64, f64)| habitat.clear(at.0, at.1, CLEAR, EDGE);
        // towards the line it follows
        let mut middle = start;
        for _ in 0..24 {
            let Some(away) = away_from_edge(habitat, middle.0, middle.1) else {
                break;
            };
            let by = f64::from((OUT - off(middle)).clamp(-STEP, STEP) * 0.6);
            let next = (
                middle.0 + f64::from(away.0) * by,
                middle.1 + f64::from(away.1) * by,
            );
            if !free(next) {
                break;
            }
            middle = next;
        }
        if !free(middle) {
            return None;
        }
        let follow = |turn: f32| {
            let mut points: Vec<(f64, f64)> = Vec::new();
            let mut at = middle;
            let mut before: Option<(f32, f32)> = None;
            for _ in 0..MOST_STEPS {
                let away = away_from_edge(habitat, at.0, at.1);
                let way = match (away, before) {
                    (Some(away), before) => {
                        let beside = (-away.1, away.0);
                        let sign = before.map_or(turn, |before| {
                            (beside.0 * before.0 + beside.1 * before.1).signum()
                        });
                        (beside.0 * sign, beside.1 * sign)
                    }
                    (None, Some(before)) => before,
                    (None, None) => break,
                };
                let back = away.map_or((0.0, 0.0), |away| {
                    let by = (OUT - off(at)).clamp(-STEP, STEP) * 0.5;
                    (away.0 * by, away.1 * by)
                });
                let step = (way.0 * STEP + back.0, way.1 * STEP + back.1);
                let next = (at.0 + f64::from(step.0), at.1 + f64::from(step.1));
                let round = points
                    .iter()
                    .rev()
                    .skip(6)
                    .any(|old| (old.0 - next.0).hypot(old.1 - next.1) < 1.5);
                if !free(next) || round {
                    break;
                }
                points.push(next);
                let length = step.0.hypot(step.1).max(1e-3);
                before = Some((step.0 / length, step.1 / length));
                at = next;
            }
            points
        };
        let mut points = follow(-1.0);
        points.reverse();
        let mut kept = points.len();
        points.push(middle);
        points.extend(follow(1.0));
        for _ in 0..SMOOTHED {
            let old = points.clone();
            for at in 1..points.len().saturating_sub(1) {
                points[at] = (
                    (old[at - 1].0 + 2.0 * old[at].0 + old[at + 1].0) / 4.0,
                    (old[at - 1].1 + 2.0 * old[at].1 + old[at + 1].1) / 4.0,
                );
            }
        }
        // smoothing may have taken a corner over something: only the stretch round its home that is still free
        let from = (0..kept)
            .rev()
            .find(|&at| !free(points[at]))
            .map_or(0, |at| at + 1);
        kept = kept.min(points.len() - 1);
        let to = (kept..points.len())
            .find(|&at| !free(points[at]))
            .unwrap_or(points.len());
        let mut route = Route {
            points: Vec::new(),
            along: Vec::new(),
        };
        for point in &points[from..to.max(from)] {
            let point = ((point.0 - origin.0) as f32, (point.1 - origin.1) as f32);
            let far = route.points.last().map_or(0.0, |last| {
                route.length() + (point.0 - last.0).hypot(point.1 - last.1)
            });
            route.points.push(point);
            route.along.push(far);
        }
        (route.length() >= SHORTEST).then_some(route)
    }

    /// How long the way is, in metres.
    pub fn length(&self) -> f32 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// The point `along` metres of the way.
    pub fn at(&self, along: f32) -> (f32, f32) {
        let along = along.clamp(0.0, self.length());
        let after = self
            .along
            .partition_point(|&far| far < along)
            .clamp(1, self.points.len() - 1);
        let (from, to) = (self.points[after - 1], self.points[after]);
        let span = (self.along[after] - self.along[after - 1]).max(1e-6);
        let share = (along - self.along[after - 1]) / span;
        (
            from.0 + (to.0 - from.0) * share,
            from.1 + (to.1 - from.1) * share,
        )
    }

    /// Which way the way goes there, towards its far end, radians counter-clockwise from east.
    pub fn heading(&self, along: f32) -> f32 {
        let along = along.clamp(0.0, self.length());
        let (from, to) = (self.at(along - AHEAD), self.at(along + AHEAD));
        (to.1 - from.1).atan2(to.0 - from.0)
    }

    /// The furthest any of it is from the origin.
    pub fn reach(&self) -> f32 {
        self.points
            .iter()
            .fold(0.0, |most, point| most.max(point.0.hypot(point.1)))
    }
}
