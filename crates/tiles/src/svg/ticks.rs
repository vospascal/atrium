//! Ticks: short strokes at right angles to a line, on its downhill side, so
//! that a hilltop can be told from a hollow.
//!
//! A line of equal height does not say which side is up. Ticks are put on the
//! innermost lines only, those that enclose no other line that is drawn: a
//! line with another inside it already tells which way is up from the heavier
//! numbers and from the next line, and ticks on every line would be a hedge of
//! them across a hillside. The innermost line is a ring (a closed line), or a
//! line that runs from the rim to the rim and with the straight chord between
//! its ends encloses a top or a hollow that the rim cuts, when that is at
//! least `MIN_CUT_AREA` of ground. A half-way line has ticks only on the
//! stretches of it that are drawn.
//!
//! Which side is downhill is read from the surface, a short step to each side
//! of the line, and never from which way the line was traced. On a hilltop
//! the ticks point outward and in a hollow inward.
//!
//! A bank or a shore has none. Ticks that point at water say nothing of a top
//! or a hollow, and a flat polder's ditches, the lines at the foot of every
//! bank, would be hedged with them: where the surface 3 m or 6 m beyond a tick,
//! the way it points, is at or under the water, the whole line has none.

use crate::layout::Contour;
use crate::parallel::in_parallel;
use crate::point::Point;

use super::halfway::Halfway;
use super::line_walk::{area, bounds, length, resample};

/// A line shorter than this has no ticks, in metres.
pub(super) const MIN_LENGTH: f64 = 12.0;
/// An open line, with its chord, must enclose at least this much, in square
/// metres: about a quarter of a tile. A bit of a hill or a hollow that the rim
/// leaves less than that of is the rim's bit of ground and not the feature's,
/// and on flat heath the little bumps that are a few centimetres high would
/// each have ticks.
pub(super) const MIN_CUT_AREA: f64 = 200.0;
/// About how far apart the ticks are, in metres, and the fewest a line has.
pub(super) const SPACING: f64 = 8.0;
pub(super) const LEAST: usize = 3;
/// How long a tick is, in metres.
pub(super) const LENGTH: f64 = 1.0;
/// How far from the line each side is read for the direction of the tick: the
/// end of the tick itself, so that what a tick says is what the surface does there.
const DIRECTION_BASELINE: f64 = 1.5;
/// A tick's far end must be this much lower than its foot, in metres.
const DROP: f64 = 0.005;
/// How far beyond a tick, from its foot, the surface is read for water, in metres.
pub(super) const WATER_REACH: [f64; 2] = [3.0, 6.0];
/// Of the other lines, one in this many points is looked at when asking whether
/// an open line encloses one: a line that dips into the region does so for more than this.
const LOOK_EVERY: usize = 3;

/// One tick: the foot is on the line and the tip is downhill of it, both in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tick {
    pub(super) foot: Point,
    pub(super) tip: Point,
}

/// The ticks of one line, and which side of it is down.
#[derive(Debug, Clone)]
pub(super) struct LineTicks {
    /// Which contour of the relief this is, and the level it is at.
    pub(super) contour: usize,
    pub(super) level: f64,
    pub(super) ticks: Vec<Tick>,
    /// Whether the ticks point out of the line (and its chord, for an open
    /// line): it is a hilltop.
    pub(super) hilltop: bool,
}

/// How many ticks a line of `length` metres gets: one per `SPACING`, rounded, at least `LEAST`.
pub(super) fn how_many(length: f64) -> usize {
    ((length / SPACING).round() as usize).max(LEAST)
}

/// A place where a tick could stand.
struct Foot {
    /// How far along the line it is, in metres.
    along: f64,
    point: Point,
    /// The unit vector at right angles to the line there, to its left as it is traced.
    normal: Point,
}

/// The places on a line where a tick could stand, evenly along it (a ring: round it).
fn feet(line: &[Point], closed: bool) -> Vec<Foot> {
    let total = length(line, closed);
    let wanted = how_many(total);
    // Points a metre apart, from which both the feet and the direction are read.
    let samples = resample(line, closed, 1.0);
    let count = samples.len();
    if count < 2 {
        return Vec::new();
    }
    let step = total / if closed { count } else { count - 1 } as f64;
    let reach = DIRECTION_BASELINE.round().max(1.0) as usize;
    (0..wanted)
        .filter_map(|number| {
            // Half a spacing in, so that the line's ends are not ticks.
            let wanted_along = (number as f64 + 0.5) / wanted as f64 * total;
            let (index, before, after) = if closed {
                let index = (wanted_along / step) as usize % count;
                (
                    index,
                    samples[(index + count - reach) % count],
                    samples[(index + reach) % count],
                )
            } else {
                let index = ((wanted_along / step).round() as usize).min(count - 1);
                (
                    index,
                    samples[index.saturating_sub(reach)],
                    samples[(index + reach).min(count - 1)],
                )
            };
            let along = after - before;
            (along.length() > 1e-9).then(|| {
                let along = along * (1.0 / along.length());
                Foot {
                    along: index as f64 * step,
                    point: samples[index],
                    normal: Point::new(-along.y, along.x),
                }
            })
        })
        .collect()
}

/// Whether `along` metres from the start of a line `total` metres long is in
/// one of the `ranges` (a ring's may go past its length).
fn in_ranges(along: f64, total: f64, closed: bool, ranges: &[(f64, f64)]) -> bool {
    ranges.iter().any(|(from, to)| {
        (*from..=*to).contains(&along) || (closed && (*from..=*to).contains(&(along + total)))
    })
}

/// Whether the surface 3 m or 6 m beyond `foot`, the way `direction` points, is
/// at or under the water, 0 m. Where there is no surface (off the map) there is no water.
fn reaches_water(foot: Point, direction: Point, height: &impl Fn(Point) -> Option<f64>) -> bool {
    WATER_REACH
        .iter()
        .any(|reach| height(foot + direction * *reach).is_some_and(|there| there <= 0.0))
}

/// The ticks of `line` for a `height` function, or `None` when fewer than
/// `LEAST` of them have downhill to point to (a line that is level to within
/// the noise has no side that is down), or when it is a bank or a shore.
///
/// `drawn` says which stretches of the line are drawn, as distances along it
/// (a half-way line), or `None` for all of it. The side is the one the surface
/// is lower on over the line as a whole, the sum of the drops at the tips; a
/// tick is kept only where its own tip is lower than its foot, so that what is
/// drawn is what the surface says there.
pub(super) fn ticks_of(
    line: &[Point],
    closed: bool,
    drawn: Option<&[(f64, f64)]>,
    height: impl Fn(Point) -> Option<f64>,
) -> Option<(Vec<Tick>, bool)> {
    let total = length(line, closed);
    if total <= MIN_LENGTH || (!closed && area(line) < MIN_CUT_AREA) {
        return None;
    }
    let mut left_drop = 0.0;
    let mut read: Vec<(Point, Point, f64, f64, f64)> = Vec::new();
    for foot in feet(line, closed) {
        if drawn.is_some_and(|ranges| !in_ranges(foot.along, total, closed, ranges)) {
            continue;
        }
        let (Some(here), Some(left), Some(right)) = (
            height(foot.point),
            height(foot.point + foot.normal * LENGTH),
            height(foot.point - foot.normal * LENGTH),
        ) else {
            continue;
        };
        left_drop += (here - left) - (here - right);
        read.push((foot.point, foot.normal, here, left, right));
    }
    // Downhill is to the left when the surface is lower there, over the line.
    let to_the_left = left_drop > 0.0;
    let ticks: Vec<Tick> = read
        .into_iter()
        .filter_map(|(foot, normal, here, left, right)| {
            let (sign, there) = if to_the_left {
                (1.0, left)
            } else {
                (-1.0, right)
            };
            (there < here - DROP).then_some(Tick {
                foot,
                tip: foot + normal * (sign * LENGTH),
            })
        })
        .collect();
    if ticks.len() < LEAST {
        return None;
    }
    // A bank or a shore: the ground goes down to the water.
    if ticks.iter().any(|tick| {
        let direction = (tick.tip - tick.foot) * (1.0 / LENGTH);
        reaches_water(tick.foot, direction, &height)
    }) {
        return None;
    }
    // On a hilltop the downhill side is the outside of the line.
    let enclosed = line.to_vec();
    let rings = std::slice::from_ref(&enclosed);
    let outside = ticks.iter().filter(|tick| !tick.tip.inside(rings)).count();
    Some((ticks.clone(), outside * 2 > ticks.len()))
}

/// How many horizontal bands a ring's edges are sorted into, at most, and the fewest edges per band
/// worth having.
const MOST_BANDS: usize = 64;
const EDGES_PER_BAND: usize = 8;

/// A closed line (an open one joined end to start) that answers "is this point inside" as
/// `Point::inside` does, but looks only at the edges whose height range holds the point's height.
/// The answer is a count of crossings, so which edges are looked at and in what order changes
/// nothing; the edges the ray cannot cross are the ones left out. Asking every point of every other
/// line about every edge of a ring was 474 million edge tests on a 70 by 70 map, about
/// 60 % of the notes step.
struct Ring<'a> {
    points: &'a [Point],
    low: f64,
    /// A band's height in metres, zero when the ring has no height.
    band_height: f64,
    high: f64,
    /// For each band, the edges (the point they start at) that reach into it.
    bands: Vec<Vec<u32>>,
}

impl<'a> Ring<'a> {
    /// The ring of `points`, whose lowest and highest `y` are `low` and `high`.
    fn new(points: &'a [Point], low: f64, high: f64) -> Ring<'a> {
        let count = (points.len() / EDGES_PER_BAND).clamp(1, MOST_BANDS);
        let band_height = (high - low) / count as f64;
        let mut ring = Ring {
            points,
            low,
            high,
            band_height,
            bands: vec![Vec::new(); count],
        };
        for (index, from) in points.iter().enumerate() {
            let to = points[(index + 1) % points.len()];
            for band in ring.band_of(from.y.min(to.y))..=ring.band_of(from.y.max(to.y)) {
                ring.bands[band].push(index as u32);
            }
        }
        ring
    }

    /// The band `y` falls in; the order of `y` is kept, so an edge from `y` to `y'` is in every band
    /// from the one of the lower to the one of the higher.
    fn band_of(&self, y: f64) -> usize {
        if self.band_height > 0.0 {
            (((y - self.low) / self.band_height) as usize).min(self.bands.len() - 1)
        } else {
            0
        }
    }

    /// Whether `point` is inside, by the even-odd rule of `Point::inside`: a ray to the east
    /// crosses an odd number of edges. Outside the ring's heights no edge is crossed.
    fn contains(&self, point: Point) -> bool {
        if !(point.y >= self.low && point.y <= self.high) {
            return false;
        }
        let mut crossings = 0;
        for &index in &self.bands[self.band_of(point.y)] {
            let from = self.points[index as usize];
            let to = self.points[(index as usize + 1) % self.points.len()];
            if point.ray_east_crosses(from, to) {
                crossings += 1;
            }
        }
        crossings % 2 == 1
    }
}

/// The ticks of the lines of `contours` that have some, and have no line with
/// ticks inside them: the half-way lines (`halfway`) on their drawn stretches only.
///
/// The innermost line is the innermost that has ticks to draw, and not just the
/// innermost: a ring too short for ticks, or a half-way ring that is drawn on
/// too little of it, does not take the ticks from the line outside it.
pub(super) fn all(
    contours: &[Contour],
    halfway: &[Halfway],
    height: impl Fn(Point) -> Option<f64> + Sync,
) -> Vec<LineTicks> {
    // A line's ticks depend on that line alone, and whether it is the innermost on the others
    // as they are: both are worked out on every core and kept in the order of the lines.
    let above_water: Vec<(usize, &Contour)> = contours
        .iter()
        .enumerate()
        .filter(|(_, contour)| !contour.below_water())
        .collect();
    let candidates: Vec<LineTicks> = in_parallel(&above_water, |&(number, contour)| {
        let drawn = contour.is_halfway().then(|| {
            halfway
                .iter()
                .find(|line| line.contour == number)
                .map_or(&[][..], |line| &line.ranges[..])
        });
        ticks_of(&contour.points, contour.closed, drawn, &height).map(|(ticks, hilltop)| {
            LineTicks {
                contour: number,
                level: contour.level,
                ticks,
                hilltop,
            }
        })
    })
    .into_iter()
    .flatten()
    .collect();
    let boxes: Vec<(Point, Point)> = candidates
        .iter()
        .map(|line| bounds(&contours[line.contour].points))
        .collect();
    let numbered: Vec<(usize, &LineTicks)> = candidates.iter().enumerate().collect();
    let innermost: Vec<bool> =
        in_parallel(&numbered, |&(number, outer)| {
            let outline = &contours[outer.contour];
            let (low, high) = boxes[number];
            let ring = Ring::new(&outline.points, low.y, high.y);
            // A closed line is not crossed by another, so one point of each
            // other line says if it is inside; an open one's chord is crossed,
            // so more are looked at.
            let every = if outline.closed {
                usize::MAX
            } else {
                LOOK_EVERY
            };
            !candidates.iter().zip(&boxes).enumerate().any(
                |(other, (inner, (box_low, box_high)))| {
                    other != number
                        && box_low.x <= high.x
                        && box_high.x >= low.x
                        && box_low.y <= high.y
                        && box_high.y >= low.y
                        && contours[inner.contour]
                            .points
                            .iter()
                            .step_by(every)
                            .any(|point| ring.contains(*point))
                },
            )
        });
    candidates
        .into_iter()
        .zip(innermost)
        .filter_map(|(line, innermost)| innermost.then_some(line))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(radius: f64, points: usize) -> Vec<Point> {
        (0..points)
            .map(|step| {
                let angle = step as f64 / points as f64 * std::f64::consts::TAU;
                Point::new(radius * angle.cos(), radius * angle.sin())
            })
            .collect()
    }

    /// The half of a circle north of the x axis, from east to west: a hill cut
    /// by the rim along the axis.
    fn half_circle(radius: f64, points: usize) -> Vec<Point> {
        (0..=points)
            .map(|step| {
                let angle = step as f64 / points as f64 * std::f64::consts::PI;
                Point::new(radius * angle.cos(), radius * angle.sin())
            })
            .collect()
    }

    #[test]
    fn a_hilltop_has_ticks_pointing_outward_and_a_hollow_inward_whichever_way_the_ring_is_traced() {
        let hill = |point: Point| Some(5.0 - 0.3 * point.length());
        let hollow = |point: Point| Some(1.0 + 0.3 * point.length());
        let mut ring = circle(10.0, 90);
        for reversed in [false, true] {
            if reversed {
                ring.reverse();
            }
            let (ticks, hilltop) = ticks_of(&ring, true, None, hill).unwrap();
            assert!(hilltop && ticks.len() >= LEAST);
            for tick in &ticks {
                assert!(tick.tip.length() > tick.foot.length(), "{tick:?}");
                assert!((tick.tip.distance(tick.foot) - LENGTH).abs() < 1e-9);
            }
            let (ticks, hilltop) = ticks_of(&ring, true, None, hollow).unwrap();
            assert!(!hilltop);
            for tick in &ticks {
                assert!(tick.tip.length() < tick.foot.length(), "{tick:?}");
            }
        }
    }

    #[test]
    fn a_tick_is_at_right_angles_to_the_ring_and_there_is_one_per_8_m_and_at_least_three() {
        let hill = |point: Point| Some(5.0 - 0.3 * point.length());
        // 62.8 m round: 8 ticks. 12.6 m round (2 m radius): the three it must have.
        let (ticks, _) = ticks_of(&circle(10.0, 90), true, None, hill).unwrap();
        assert_eq!(ticks.len(), 8);
        for tick in &ticks {
            let outward = tick.foot * (1.0 / tick.foot.length());
            let along = tick.tip - tick.foot;
            let cross = outward.x * along.y - outward.y * along.x;
            assert!(cross.abs() < 0.05, "{cross}");
        }
        let (small, _) = ticks_of(&circle(2.1, 30), true, None, hill).unwrap();
        assert_eq!(small.len(), 3);
        // Ticks are evenly spaced round the ring: no two within 3 m of each other.
        for (index, first) in ticks.iter().enumerate() {
            for second in &ticks[index + 1..] {
                assert!(first.foot.distance(second.foot) > 3.0);
            }
        }
        // 12 m and shorter has none: a circle of 1.9 m radius is 11.9 m round.
        assert!(ticks_of(&circle(1.9, 30), true, None, hill).is_none());
    }

    #[test]
    fn a_ring_that_is_level_has_no_downhill_and_so_no_ticks() {
        assert!(ticks_of(&circle(10.0, 90), true, None, |_| Some(1.0)).is_none());
        // Nor where the height is not known (outside the map).
        assert!(ticks_of(&circle(10.0, 90), true, None, |_| None).is_none());
    }

    #[test]
    fn an_open_line_from_rim_to_rim_has_ticks_on_the_downhill_side_by_the_surface() {
        // A hill cut in half by the rim along the x axis: the line is the half
        // circle and the chord is the axis. It is 47.1 m long: 6 ticks, and
        // encloses 353 m2.
        let line = half_circle(15.0, 60);
        let hill = |point: Point| Some(12.0 - 0.3 * point.length());
        let (ticks, hilltop) = ticks_of(&line, false, None, hill).unwrap();
        assert!(hilltop);
        assert_eq!(ticks.len(), 6);
        for tick in &ticks {
            assert!(tick.tip.length() > tick.foot.length(), "{tick:?}");
            assert!(tick.foot.y > 0.5, "a tick at the very end: {tick:?}");
        }
        // A hollow cut the same way points inward, and in whichever way the line is traced.
        let hollow = |point: Point| Some(1.0 + 0.3 * point.length());
        let mut backwards = line.clone();
        backwards.reverse();
        for traced in [&line, &backwards] {
            let (ticks, hilltop) = ticks_of(traced, false, None, hollow).unwrap();
            assert!(!hilltop && ticks.len() == 6);
            assert!(ticks
                .iter()
                .all(|tick| tick.tip.length() < tick.foot.length()));
        }
        // 12 m or less has none, and one that leaves less than 200 m2 of ground
        // has none: a half circle of 11 m radius is 173 m2 and 34.6 m long.
        assert!(ticks_of(&half_circle(3.8, 30), false, None, hill).is_none());
        assert!(ticks_of(&half_circle(11.0, 60), false, None, hill).is_none());
        // A ring of the same size is not held to it: it is the whole of the feature.
        assert!(ticks_of(&circle(7.0, 60), true, None, hill).is_some());
        // 12 m radius is 226 m2 and has them.
        assert!(ticks_of(&half_circle(12.0, 60), false, None, hill).is_some());
    }

    #[test]
    fn a_half_way_line_has_ticks_only_where_it_is_drawn() {
        let hill = |point: Point| Some(5.0 - 0.3 * point.length());
        // The ring of 62.8 m has 8 feet, 7.85 m apart. Drawn on the east half
        // only (a quarter of the way either side of east, going round the start
        // of the ring): the four feet there.
        let ring = circle(10.0, 90);
        let total = length(&ring, true);
        let wrapped = [(total * 0.75, total * 1.25)];
        let (all, _) = ticks_of(&ring, true, None, hill).unwrap();
        let (some, _) = ticks_of(&ring, true, Some(&wrapped), hill).unwrap();
        assert_eq!((some.len(), all.len()), (4, 8));
        for tick in &some {
            assert!(tick.foot.x > -1.0, "a tick off the drawn stretch: {tick:?}");
        }
        // Drawn nowhere: no ticks. Drawn on too little of it for three: none.
        assert!(ticks_of(&ring, true, Some(&[]), hill).is_none());
        assert!(ticks_of(&ring, true, Some(&[(0.0, 10.0)]), hill).is_none());
    }

    #[test]
    fn where_a_stretch_is_in_the_ranges_a_ring_counts_the_lap_round() {
        assert!(in_ranges(5.0, 40.0, false, &[(4.0, 6.0)]));
        assert!(!in_ranges(7.0, 40.0, false, &[(4.0, 6.0)]));
        // A ring's stretch from 36 to 44 includes 2, which is 42 on the second lap.
        assert!(in_ranges(2.0, 40.0, true, &[(36.0, 44.0)]));
        assert!(!in_ranges(2.0, 40.0, false, &[(36.0, 44.0)]));
        assert!(!in_ranges(10.0, 40.0, true, &[(36.0, 44.0)]));
    }

    #[test]
    fn a_line_with_water_3_m_or_6_m_beyond_its_ticks_is_a_bank_and_has_none() {
        // A ring round a hill, 8 m high in the middle, with a moat out beyond it
        // from `from` to `to` metres from the middle, and land again past that.
        let ring = circle(10.0, 90);
        let with_a_moat = |from: f64, to: f64| {
            move |point: Point| {
                let radius = point.length();
                Some(if (from..to).contains(&radius) {
                    -1.0
                } else {
                    8.0 - 0.3 * radius
                })
            }
        };
        // Water 3 m beyond the ring: a shore.
        assert!(ticks_of(&ring, true, None, with_a_moat(12.5, 14.0)).is_none());
        // Water 6 m beyond it and not 3: a shore too.
        assert!(ticks_of(&ring, true, None, with_a_moat(15.5, 17.0)).is_none());
        // Water that is neither 3 m nor 6 m beyond, only between and past: not
        // what the rule looks at, and the ring is a hill.
        assert!(ticks_of(&ring, true, None, with_a_moat(13.5, 15.0)).is_some());
        assert!(ticks_of(&ring, true, None, with_a_moat(17.0, 30.0)).is_some());
        // Water exactly at 0 counts: at or below.
        assert!(
            ticks_of(&ring, true, None, |point| Some(if point.length() >= 13.0 {
                0.0
            } else {
                8.0 - 0.3 * point.length()
            }))
            .is_none()
        );
        // A hollow with water in its middle: the ticks point in, and 3 m in is water.
        let pond = |point: Point| {
            let radius = point.length();
            Some(if radius <= 7.0 {
                -0.5
            } else {
                0.3 * radius - 2.0
            })
        };
        assert!(ticks_of(&ring, true, None, pond).is_none());
        // Where nothing is known beyond (off the map) there is no water.
        let near_the_rim =
            |point: Point| (point.length() < 11.5).then(|| 5.0 - 0.3 * point.length());
        assert!(ticks_of(&ring, true, None, near_the_rim).is_some());
    }

    #[test]
    fn what_the_surface_does_beyond_a_tick_is_read_along_the_way_it_points() {
        let height = |point: Point| Some(if point.x >= 5.9 { -0.1 } else { 2.0 });
        let foot = Point::new(0.0, 0.0);
        // East: 6 m is water. West: no water at all.
        assert!(reaches_water(foot, Point::new(1.0, 0.0), &height));
        assert!(!reaches_water(foot, Point::new(-1.0, 0.0), &height));
        assert!(!reaches_water(foot, Point::new(0.0, 1.0), &height));
        assert!(!reaches_water(foot, Point::new(1.0, 0.0), &|_| None));
    }
}
