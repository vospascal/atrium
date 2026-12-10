//! Where a line of water runs into open water or a pond: the water that arrives.
//!
//! Water that meets water has no bank between. Three things follow from one fact, that
//! the last stretch of a line lies in the water it runs into:
//!
//! - the shore of the open water is no shore where the line comes in: the part of a chain
//!   inside the arriving water is cut out (`cut`), for the bed's distance to land and for
//!   the bank stroke the drawing puts along the chain, so the bed does not rise to nothing
//!   in front of the mouth and the stroke is not a dam across it;
//! - the line's own depth runs on into the open water and is joined to its bed over a
//!   stretch (`Arrival::depth_beyond`), where the line's end alone would stop it bluntly;
//! - a trough and the bed it is in are laid together smoothly (`excess_over`): the water is as
//!   deep as the bed, and deeper by what the line is deeper than the bed, with no corner where
//!   the one overtakes the other.
//!
//! Only the line's own end counts as an arrival: a line that crosses another line, or
//! ends on one, is its own trough and the lower wins, which has no bank to take away.

use crate::kinds::Channel;
use crate::layout::lines::Line;
use crate::point::{smoothstep, Point};

use super::locate::Locator;
use super::Pond;
use crate::kinds::{rules, LineFamily, Role};

/// How far back from the water the part of a line is that takes a chain's shore away, in
/// metres of line: the door of the open water is a few metres from the end of the line.
const LEAD: f64 = 10.0;
/// How far the arriving water goes on into open water before it is the bed's, in widths of
/// the line: the water that comes in spreads over about two of its widths before it is
/// the lake's and not the canal's.
const STRETCH_IN_WIDTHS: f64 = 2.0;
/// How much deeper than the bed a line has to be for it to be the depth, in metres: a line less
/// deeper than this has its depth rounded off, so that where it comes to the bed there is no corner.
const BLEND: f64 = 0.15;

/// A line that runs into open water or a pond.
#[derive(Debug, Clone)]
pub(crate) struct Arrival {
    /// The last stretch of the line, towards the water: from `LEAD` metres before it
    /// is in the water to the end of the line, which is some metres into it.
    pub(super) tail: Vec<Point>,
    /// Half the width of the line, in metres.
    pub(super) half: f64,
    /// The unit vector in which the line goes on past its end.
    pub(super) direction: Point,
    depth: f64,
    /// Metres the bank of the line runs for each metre it rises: the water of the line is no deeper
    /// than its bank allows from the land.
    bank_run: f64,
    /// Whether the line ends in open water (and not in a pond).
    pub(crate) in_open_water: bool,
}

impl Arrival {
    #[cfg(test)]
    pub(crate) fn tail_for_test(&self) -> &[Point] {
        &self.tail
    }
    #[cfg(test)]
    pub(crate) fn half_for_test(&self) -> f64 {
        self.half
    }
    /// Whether `point` is in the water of the line, in the last stretch of it.
    pub(super) fn holds(&self, point: Point) -> bool {
        point.distance_to_line(&self.tail, false) < self.half
    }

    /// The end of the line, in the water.
    pub(super) fn end(&self) -> Point {
        self.tail[self.tail.len() - 1]
    }

    /// How far the line's depth goes on into the open water, in metres.
    pub(super) fn stretch(&self) -> f64 {
        STRETCH_IN_WIDTHS * 2.0 * self.half
    }

    /// The water that arrives at `point` past the end of the line, which it goes on into as a strip as
    /// wide as the line: how deep the line is there, across it, and how much of that is kept, which
    /// falls from all of it at the end of the line to none over `stretch`. `None` for a point that
    /// is not past the end or is not across the strip.
    pub(super) fn beyond(&self, point: Point) -> Option<(f64, f64)> {
        let from_end = point - self.end();
        let along = from_end.x * self.direction.x + from_end.y * self.direction.y;
        if along <= 0.0 {
            return None;
        }
        let across = (from_end.x * self.direction.y - from_end.y * self.direction.x).abs();
        if across >= self.half {
            return None;
        }
        let fraction = across / self.half;
        let kept = 1.0 - smoothstep(0.0, self.stretch(), along);
        (kept > 0.0).then_some((self.depth * (1.0 - fraction * fraction), kept))
    }

    /// How far from land the water that arrives is as deep as the line is: where it is no deeper than
    /// its bank allows, `depth_beyond` is cut off at this much a metre from land.
    pub(super) fn reach_from_land(&self) -> f64 {
        self.depth * self.bank_run
    }

    /// The depth the bank of the line allows `from_land` metres from the land.
    pub(super) fn allowed_from_land(&self, from_land: f64) -> f64 {
        from_land / self.bank_run
    }
}

/// Every end of a water line that is in open water (`locator`) or in a pond.
pub(super) fn find(lines: &[Line], locator: &Locator, ponds: &[Pond]) -> Vec<Arrival> {
    let in_pond = |point: Point| {
        ponds.iter().any(|pond| {
            point.distance(pond.centre) <= pond.reach
                && point.inside(std::slice::from_ref(&pond.outline))
        })
    };
    let in_open_water = |point: Point| {
        locator
            .ground(point)
            .is_some_and(|ground| matches!(rules(ground).role, Role::OpenWater(_)))
    };
    let mut found = Vec::new();
    for line in lines {
        let LineFamily::Water(channel) = line.family else {
            continue;
        };
        if line.closed || line.points.len() < 2 {
            continue;
        }
        let forward: Vec<Point> = line.points.clone();
        let backward: Vec<Point> = line.points.iter().rev().copied().collect();
        for points in [forward, backward] {
            let end = points[points.len() - 1];
            let (wet, open) = if in_open_water(end) {
                (true, true)
            } else if in_pond(end) {
                (true, false)
            } else {
                (false, false)
            };
            if !wet {
                continue;
            }
            let is_wet = |point: Point| {
                if open {
                    in_open_water(point)
                } else {
                    in_pond(point)
                }
            };
            found.push(arrival_of(&points, line.width, channel, open, is_wet));
        }
    }
    found
}

/// The arrival of the line `points`, which ends in water that `is_wet` says where it is.
fn arrival_of(
    points: &[Point],
    width: f64,
    channel: Channel,
    in_open_water: bool,
    is_wet: impl Fn(Point) -> bool,
) -> Arrival {
    // Back from the end to the last point that is dry, then on back for `LEAD` metres.
    let mut first = points.len() - 1;
    while first > 0 && is_wet(points[first - 1]) {
        first -= 1;
    }
    let mut lead = 0.0;
    while first > 0 && lead < LEAD {
        lead += points[first].distance(points[first - 1]);
        first -= 1;
    }
    let tail = points[first..].to_vec();
    // The line goes on past its end the way its last segment goes: the trough of that segment and
    // the strip that goes on from it then meet exactly, where the segment's end cap stops and the
    // strip begins.
    let end = points[points.len() - 1];
    let before = points
        .iter()
        .rev()
        .find(|point| point.distance(end) > 1e-9)
        .copied()
        .unwrap_or(points[0]);
    let away = end - before;
    let length = away.length();
    let direction = if length > 1e-9 {
        away * (1.0 / length)
    } else {
        Point::new(1.0, 0.0)
    };
    Arrival {
        tail,
        half: width / 2.0,
        direction,
        depth: channel.depth,
        bank_run: channel.bank_run,
        in_open_water,
    }
}

/// How much deeper than the bed the water of a line is, in metres, where the line is `line` deep and
/// the bed `bed`: 0 where the bed is deeper, the whole difference where the line is deeper by
/// `BLEND` or more, and between them a curve with no corner at either end, so that where the line's
/// water comes to the bed or leaves it there is no corner in the depth.
pub(super) fn excess_over(bed: f64, line: f64) -> f64 {
    let difference = line - bed;
    if difference <= 0.0 {
        0.0
    } else if difference >= BLEND {
        difference
    } else {
        let fraction = difference / BLEND;
        BLEND * fraction * fraction * (2.0 - fraction)
    }
}

/// The parts of the line `points` that are left when the water of every arrival is taken
/// out of it: where it lies within the half width of the tail of an arrival. `None` if
/// nothing is taken, so that the line is as it was.
pub(super) fn cut(points: &[Point], closed: bool, arrivals: &[Arrival]) -> Option<Vec<Vec<Point>>> {
    if arrivals.is_empty() || points.len() < 2 {
        return None;
    }
    let count = if closed {
        points.len()
    } else {
        points.len() - 1
    };
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    let mut current: Vec<Point> = Vec::new();
    let mut taken_any = false;
    for index in 0..count {
        let (from, to) = (points[index], points[(index + 1) % points.len()]);
        let removed = removed_part(from, to, arrivals);
        if removed.is_empty() {
            if current.is_empty() {
                current.push(from);
            }
            current.push(to);
            continue;
        }
        taken_any = true;
        // What is kept of the segment is what lies between the removed parts.
        let point_at = |fraction: f64| from + (to - from) * fraction;
        let mut cursor = 0.0;
        for (low, high) in removed.iter().copied().chain(std::iter::once((1.0, 1.0))) {
            if low > cursor + 1e-9 {
                if current.is_empty() {
                    current.push(point_at(cursor));
                }
                current.push(point_at(low));
            }
            // A removed part begins here, so the piece before it is done.
            if low < 1.0 - 1e-9 && !current.is_empty() {
                pieces.push(std::mem::take(&mut current));
            }
            cursor = cursor.max(high);
        }
    }
    if !taken_any {
        return None;
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces.retain(|piece| piece.len() >= 2);
    // A closed line that was cut has a first and a last piece that are one piece.
    if closed && pieces.len() > 1 {
        let first_starts_at_start = pieces[0][0] == points[0];
        let last_ends_at_start = pieces[pieces.len() - 1].last() == Some(&points[0]);
        if first_starts_at_start && last_ends_at_start {
            let first = pieces.remove(0);
            if let Some(last) = pieces.last_mut() {
                last.extend(first.into_iter().skip(1));
            }
        }
    }
    Some(pieces)
}

/// The parts of the segment `from..to`, as ranges of its length between 0 and 1 in order, that lie
/// in the water of an arrival.
fn removed_part(from: Point, to: Point, arrivals: &[Arrival]) -> Vec<(f64, f64)> {
    let mut ranges: Vec<(f64, f64)> = Vec::new();
    for arrival in arrivals {
        if let Some(range) = inside_tail(from, to, &arrival.tail, arrival.half) {
            ranges.push(range);
        }
    }
    ranges.sort_by(|first, second| first.0.total_cmp(&second.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (low, high) in ranges {
        match merged.last_mut() {
            Some(last) if low <= last.1 + 1e-9 => last.1 = last.1.max(high),
            _ => merged.push((low, high)),
        }
    }
    merged
}

/// The range of `from..to`, as fractions of its length, that is within `radius` of the polyline `tail`:
/// the union of the ranges within `radius` of each of its segments, which is as one range
/// when the tail is joined end to end.
fn inside_tail(from: Point, to: Point, tail: &[Point], radius: f64) -> Option<(f64, f64)> {
    let mut range: Option<(f64, f64)> = None;
    for pair in tail.windows(2) {
        let Some((low, high)) = inside_capsule(from, to, pair[0], pair[1], radius) else {
            continue;
        };
        range = Some(match range {
            Some((first, last)) => (first.min(low), last.max(high)),
            None => (low, high),
        });
    }
    range
}

/// The range of `from..to`, as fractions of its length, that is within `radius` of the segment
/// `c..d` (a capsule: a rectangle and a disc at each end), or `None`.
fn inside_capsule(from: Point, to: Point, c: Point, d: Point, radius: f64) -> Option<(f64, f64)> {
    let step = to - from;
    let mut range: Option<(f64, f64)> = None;
    let mut add = |low: f64, high: f64| {
        let (low, high) = (low.max(0.0), high.min(1.0));
        if low <= high {
            range = Some(match range {
                Some((first, last)) => (first.min(low), last.max(high)),
                None => (low, high),
            });
        }
    };
    // The discs at the two ends: |from + step t - centre| <= radius.
    for centre in [c, d] {
        let start = from - centre;
        let a = step.x * step.x + step.y * step.y;
        let b = 2.0 * (start.x * step.x + start.y * step.y);
        let c0 = start.x * start.x + start.y * start.y - radius * radius;
        if a < 1e-18 {
            if c0 <= 0.0 {
                add(0.0, 1.0);
            }
            continue;
        }
        let discriminant = b * b - 4.0 * a * c0;
        if discriminant >= 0.0 {
            let root = discriminant.sqrt();
            add((-b - root) / (2.0 * a), (-b + root) / (2.0 * a));
        }
    }
    // The rectangle along c..d: 0 <= along <= length and |across| <= radius.
    let axis = d - c;
    let length = axis.length();
    if length > 1e-9 {
        let along_unit = axis * (1.0 / length);
        let across_unit = Point::new(-along_unit.y, along_unit.x);
        let start = from - c;
        // Each quantity is linear in t: value0 + slope t.
        let constraints = [
            (
                start.x * along_unit.x + start.y * along_unit.y,
                step.x * along_unit.x + step.y * along_unit.y,
                0.0,
                length,
            ),
            (
                start.x * across_unit.x + start.y * across_unit.y,
                step.x * across_unit.x + step.y * across_unit.y,
                -radius,
                radius,
            ),
        ];
        let (mut low, mut high) = (0.0_f64, 1.0_f64);
        let mut possible = true;
        for (value, slope, least, most) in constraints {
            if slope.abs() < 1e-12 {
                if value < least || value > most {
                    possible = false;
                }
                continue;
            }
            let (one, other) = ((least - value) / slope, (most - value) / slope);
            low = low.max(one.min(other));
            high = high.min(one.max(other));
        }
        if possible && low <= high {
            add(low, high);
        }
    }
    range
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arrival(tail: Vec<Point>, half: f64) -> Arrival {
        let end = tail[tail.len() - 1];
        let before = tail[tail.len() - 2];
        let away = (end - before) * (1.0 / end.distance(before));
        Arrival {
            tail,
            half,
            direction: away,
            depth: 2.0,
            bank_run: 1.5,
            in_open_water: true,
        }
    }

    #[test]
    fn a_chain_across_a_line_loses_the_width_of_the_line_and_no_more() {
        // A canal 8 m wide runs south into water; the shore runs east along y = 0.
        let canal = arrival(vec![Point::new(0.0, 20.0), Point::new(0.0, -5.0)], 4.0);
        let shore = [Point::new(-30.0, 0.0), Point::new(30.0, 0.0)];
        let pieces = cut(&shore, false, &[canal]).expect("it is cut");
        assert_eq!(pieces.len(), 2);
        assert!((pieces[0][1].x + 4.0).abs() < 1e-9, "{pieces:?}");
        assert!((pieces[1][0].x - 4.0).abs() < 1e-9, "{pieces:?}");
    }

    #[test]
    fn a_chain_that_does_not_touch_the_water_is_not_cut() {
        let canal = arrival(vec![Point::new(0.0, 20.0), Point::new(0.0, -5.0)], 4.0);
        let far = [Point::new(-30.0, -40.0), Point::new(30.0, -40.0)];
        assert!(cut(&far, false, &[canal]).is_none());
    }

    #[test]
    fn a_closed_chain_cut_once_is_one_piece_that_starts_and_ends_at_the_cut() {
        let canal = arrival(vec![Point::new(0.0, 20.0), Point::new(0.0, -5.0)], 2.0);
        let square = [
            Point::new(-10.0, -10.0),
            Point::new(10.0, -10.0),
            Point::new(10.0, 10.0),
            Point::new(-10.0, 10.0),
        ];
        // The canal crosses the top side, y = 10, at x = 0.
        let pieces = cut(&square, true, &[canal]).expect("cut");
        assert_eq!(pieces.len(), 1, "{pieces:?}");
        let piece = &pieces[0];
        assert!((piece[0].x + 2.0).abs() < 1e-9 && (piece[piece.len() - 1].x - 2.0).abs() < 1e-9);
    }

    #[test]
    fn the_depth_goes_on_past_the_end_across_the_line_and_fades_over_two_widths_of_the_line() {
        let canal = arrival(vec![Point::new(0.0, 20.0), Point::new(0.0, 0.0)], 4.0);
        // Straight on from the end, just past it: the line's depth, all of it kept.
        let (profile, kept) = canal.beyond(Point::new(0.0, -0.01)).unwrap();
        assert!((profile - 2.0).abs() < 0.01 && kept > 0.999);
        // At the edge of the line, nothing; beyond the stretch, nothing; before the end, not here.
        assert!(canal.beyond(Point::new(4.0, -1.0)).is_none());
        assert!(canal
            .beyond(Point::new(0.0, -canal.stretch() - 0.1))
            .is_none());
        assert!(canal.beyond(Point::new(0.0, 3.0)).is_none());
        // In the middle of the stretch half of it is kept, and the line's depth is across it.
        let (profile, kept) = canal
            .beyond(Point::new(0.0, -canal.stretch() / 2.0))
            .unwrap();
        assert!((profile - 2.0).abs() < 1e-9 && (kept - 0.5).abs() < 1e-9);
        let (profile, _) = canal.beyond(Point::new(2.0, -1.0)).unwrap();
        assert!((profile - 1.5).abs() < 1e-9, "{profile}");
    }

    #[test]
    fn a_line_deeper_than_its_bed_is_deeper_by_the_difference_and_one_that_is_not_adds_nothing() {
        assert_eq!(excess_over(1.5, 2.0), 0.5);
        assert_eq!(excess_over(1.5, 1.0), 0.0);
        assert_eq!(excess_over(1.5, 1.5), 0.0);
        // No step and no corner where it begins and where it becomes the plain difference.
        let mut last = excess_over(1.0, 1.0);
        for step in 1..=400 {
            let line = 1.0 + f64::from(step) * 0.001;
            let now = excess_over(1.0, line);
            assert!(now >= last && now - last < 0.0021, "{line}: {last} {now}");
            last = now;
        }
        assert!((last - 0.4).abs() < 1e-12);
    }
}
