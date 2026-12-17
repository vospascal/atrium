//! What a chain must keep clear of: the lines, the ponds, the rim of the map
//! and the other chains.
//!
//! The rule is the same for all of them and does not say where a chain may be
//! but how it may differ from what it was: a chain must not come nearer to an
//! obstacle than that obstacle's clearance, or nearer than the chain as it was
//! before it was changed came to it, if that was nearer. The second part is
//! there because a chain ends on a line, on a pond's outline and on other
//! chains, where it is at distance 0 and cannot be 6 m off; it keeps what the
//! grid gave it, and changing it may not make that worse. A chain that is
//! exactly as it was therefore never breaks the rule, however near it was.
//! Crossing is the same rule at distance 0: the unchanged chain does not cross,
//! so no chain that does is allowed. For a laid-out chain, which is drawn from
//! node to node and may leave the doors by several metres, the second part
//! is wider next to a meeting with an obstacle: see `LEAVES_AT`.

use crate::layout::index::{segments_of, Segment, SegmentIndex};
use crate::point::Point;

/// How near a changed chain may come to an obstacle nearer than this and not
/// be told, in metres: rounding.
const SLACK: f64 = 0.02;

/// The longest piece an obstacle is kept in, in metres. What a chain was
/// before is measured against a piece, so a straight canal (whose points are a
/// tile apart) that a chain touches at one end would else be touched all along.
const PIECE: f64 = 4.0;

/// The side of a bucket of the replacements, in metres: few segments, asked
/// about from all over the map.
const REPLACEMENT_BUCKET: f64 = 32.0;

/// How near to an obstacle a point of a chain lies for the chain to meet it
/// there (end on it, or cross it at a door), in metres.
const MEETS: f64 = 2.0;

/// The angle, in degrees, that a laid-out chain leaves an obstacle at where it
/// meets it, for the rule near that meeting: a piece of the obstacle a distance
/// `d` from the meeting may be approached to `d` times the sine of this angle,
/// up to the clearance. A fence that ends on a ditch has to come to it, so
/// within `clearance / sin(angle)` of the meeting (17 m for a stream's 6 m, 6 m
/// for a pond's 2) it cannot be the whole clearance off, and a fence at 20
/// degrees or more to the ditch is as far off as it can be.
const LEAVES_AT: f64 = 20.0;

/// A set of obstacles, each a polyline with the clearance to keep from it.
#[derive(Debug)]
pub(super) struct Obstacles {
    bounds: (Point, Point),
    index: SegmentIndex,
    /// The obstacles that `replace` put in place of the ones `index` was made
    /// from: `index` still holds the old ones, which are skipped.
    replaced: Vec<bool>,
    replacements: Option<SegmentIndex>,
    /// The clearance of each owner, in metres.
    clearance: Vec<f64>,
    widest: f64,
}

/// A polyline in the set, and the clearance to keep from it.
pub(super) struct Obstacle<'a> {
    pub(super) points: &'a [Point],
    pub(super) closed: bool,
    pub(super) clearance: f64,
}

impl Obstacles {
    /// The set of `obstacles`, for a map inside `bounds`. The owner of an
    /// obstacle, in `breaks`, is its place in `obstacles`.
    pub(super) fn new(bounds: (Point, Point), obstacles: &[Obstacle]) -> Obstacles {
        let segments: Vec<Segment> = obstacles
            .iter()
            .enumerate()
            .flat_map(|(owner, obstacle)| {
                segments_of(obstacle.points, obstacle.closed, owner)
                    .into_iter()
                    .flat_map(cut)
            })
            .collect();
        Obstacles {
            bounds,
            index: SegmentIndex::new(bounds, segments),
            replaced: vec![false; obstacles.len()],
            replacements: None,
            clearance: obstacles
                .iter()
                .map(|obstacle| obstacle.clearance)
                .collect(),
            widest: obstacles
                .iter()
                .map(|obstacle| obstacle.clearance)
                .fold(0.0, f64::max),
        }
    }

    /// Puts `moved`, each with its owner, in place of the obstacles of those
    /// owners; the ones put in place by an earlier call must be in `moved`
    /// again. Only the obstacles that changed are made into segments again,
    /// which is far fewer than all of them when a few of 213 chains are
    /// reshaped in a round: `new` was 2.3 ms of a 3.5 ms round of `settle`.
    pub(super) fn replace(&mut self, moved: &[(usize, Obstacle)]) {
        let segments: Vec<Segment> = moved
            .iter()
            .flat_map(|(owner, obstacle)| {
                self.replaced[*owner] = true;
                segments_of(obstacle.points, obstacle.closed, *owner)
                    .into_iter()
                    .flat_map(cut)
            })
            .collect();
        self.replacements = Some(SegmentIndex::with_buckets(
            self.bounds,
            segments,
            REPLACEMENT_BUCKET,
        ));
    }

    /// The segments of `candidate`, counted from its first point, that come
    /// nearer to an obstacle than the rule allows, given `reference`, the
    /// chain as it was. The obstacle that is the chain itself, `own`, is left out.
    pub(super) fn breaks(
        &self,
        candidate: &[Point],
        closed: bool,
        reference: &[Point],
        own: Option<usize>,
    ) -> Vec<usize> {
        self.broken(candidate, closed, reference, own, false, false)
    }

    /// The same as `breaks`, but only for what `replace` has put in: the
    /// answer for a candidate that is known not to break the rule against
    /// anything else, because it did not before and has not changed since.
    /// Obstacles can only add breaks by being new, so this is the whole answer.
    pub(super) fn breaks_among_replacements(
        &self,
        candidate: &[Point],
        closed: bool,
        reference: &[Point],
        own: Option<usize>,
    ) -> Vec<usize> {
        self.broken(candidate, closed, reference, own, false, true)
    }

    /// The same as `breaks`, for a laid-out chain, which is drawn from node to
    /// node through the doors and meets lines and ponds where it ends and
    /// where it crosses one at a door: near such a meeting `reference` makes,
    /// the chain may come as near as a fence that leaves the obstacle at
    /// `LEAVES_AT` degrees does, and not only as near as the doors did.
    pub(super) fn breaks_near_meetings(
        &self,
        candidate: &[Point],
        closed: bool,
        reference: &[Point],
        own: Option<usize>,
    ) -> Vec<usize> {
        self.broken(candidate, closed, reference, own, true, false)
    }

    /// Calls `visit` with the segments near `point` of the obstacles as they are
    /// now: those `index` was made from that were not replaced, and the
    /// replacements; with `only_replacements`, the replacements alone.
    fn near(
        &self,
        point: Point,
        radius: f64,
        only_replacements: bool,
        mut visit: impl FnMut(&Segment),
    ) {
        if !only_replacements {
            self.index.near(point, radius, |segment| {
                if !self.replaced[segment.owner] {
                    visit(segment);
                }
            });
        }
        if let Some(replacements) = &self.replacements {
            replacements.near(point, radius, visit);
        }
    }

    fn broken(
        &self,
        candidate: &[Point],
        closed: bool,
        reference: &[Point],
        own: Option<usize>,
        near_meetings: bool,
        only_replacements: bool,
    ) -> Vec<usize> {
        let before_segments = segments_of(reference, closed, 0);
        // The points where the chain as it was meets an obstacle: where it
        // ends on one, and where it crosses one at a door.
        let mut meetings: Vec<(Point, usize)> = Vec::new();
        if near_meetings {
            for point in reference {
                self.near(*point, MEETS, only_replacements, |piece| {
                    if point.distance_to_segment(piece.start, piece.end) <= MEETS
                        && !meetings.contains(&(*point, piece.owner))
                    {
                        meetings.push((*point, piece.owner));
                    }
                });
            }
        }
        let leaving = LEAVES_AT.to_radians().sin();
        let mut broken = Vec::new();
        for (number, segment) in segments_of(candidate, closed, 0).iter().enumerate() {
            let middle = (segment.start + segment.end) * 0.5;
            let radius = segment.start.distance(segment.end) / 2.0 + self.widest;
            let mut breaks = false;
            self.near(middle, radius, only_replacements, |other| {
                if breaks || Some(other.owner) == own {
                    return;
                }
                let clearance = self.clearance[other.owner];
                let apart = distance_between(segment, other);
                if apart >= clearance {
                    return;
                }
                let mut allowed = reference_distance(&before_segments, other);
                for (point, owner) in &meetings {
                    if *owner == other.owner {
                        let from_meeting = point.distance_to_segment(other.start, other.end);
                        allowed = allowed.min(from_meeting * leaving);
                    }
                }
                if apart < clearance.min(allowed) - SLACK {
                    breaks = true;
                }
            });
            if breaks {
                broken.push(number);
            }
        }
        broken
    }
}

/// A segment cut into pieces no longer than `PIECE`.
fn cut(segment: Segment) -> Vec<Segment> {
    let pieces = (segment.start.distance(segment.end) / PIECE)
        .ceil()
        .max(1.0) as usize;
    (0..pieces)
        .map(|piece| {
            let at = |number: usize| {
                segment.start + (segment.end - segment.start) * (number as f64 / pieces as f64)
            };
            Segment {
                start: if piece == 0 { segment.start } else { at(piece) },
                end: if piece + 1 == pieces {
                    segment.end
                } else {
                    at(piece + 1)
                },
                owner: segment.owner,
            }
        })
        .collect()
}

/// How near the segments of the chain as it was come to `other`.
fn reference_distance(reference: &[Segment], other: &Segment) -> f64 {
    reference
        .iter()
        .map(|segment| distance_between(segment, other))
        .fold(f64::INFINITY, f64::min)
}

/// The distance between two segments: 0 where they cross.
fn distance_between(first: &Segment, second: &Segment) -> f64 {
    if crosses(first, second) {
        return 0.0;
    }
    [
        first.start.distance_to_segment(second.start, second.end),
        first.end.distance_to_segment(second.start, second.end),
        second.start.distance_to_segment(first.start, first.end),
        second.end.distance_to_segment(first.start, first.end),
    ]
    .into_iter()
    .fold(f64::INFINITY, f64::min)
}

/// Whether two segments cross each other where neither ends: segments that
/// touch at an end, as chains do at a junction, do not cross.
fn crosses(first: &Segment, second: &Segment) -> bool {
    let along_first = first.end - first.start;
    let along_second = second.end - second.start;
    let cross = along_first.x * along_second.y - along_first.y * along_second.x;
    if cross == 0.0 {
        return false;
    }
    let between = second.start - first.start;
    let on_first = (between.x * along_second.y - between.y * along_second.x) / cross;
    let on_second = (between.x * along_first.y - between.y * along_first.x) / cross;
    let inside = |value: f64| value > 1e-9 && value < 1.0 - 1e-9;
    inside(on_first) && inside(on_second)
}

/// The segments of `points` that cross another segment of `points` that is
/// not next to them: a chain that has gone through itself.
pub(super) fn crossings_with_itself(points: &[Point], closed: bool) -> Vec<usize> {
    let segments = segments_of(points, closed, 0);
    let mut low = points[0];
    let mut high = points[0];
    for point in points {
        low = Point::new(low.x.min(point.x), low.y.min(point.y));
        high = Point::new(high.x.max(point.x), high.y.max(point.y));
    }
    let numbered: Vec<Segment> = segments
        .iter()
        .enumerate()
        .map(|(number, segment)| Segment {
            owner: number,
            ..*segment
        })
        .collect();
    let index = SegmentIndex::new((low, high), numbered.clone());
    let count = numbered.len();
    let mut crossing = Vec::new();
    for segment in &numbered {
        let middle = (segment.start + segment.end) * 0.5;
        let radius = segment.start.distance(segment.end) / 2.0;
        let mut found = false;
        index.near(middle, radius, |other| {
            let gap = segment.owner.abs_diff(other.owner);
            let next_to = gap <= 1 || (closed && gap + 1 >= count);
            if !found && !next_to && crosses(segment, other) {
                found = true;
            }
        });
        if found {
            crossing.push(segment.owner);
        }
    }
    crossing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> (Point, Point) {
        (Point::new(-100.0, -100.0), Point::new(100.0, 100.0))
    }

    fn line(points: &[(f64, f64)]) -> Vec<Point> {
        points.iter().map(|(x, y)| Point::new(*x, *y)).collect()
    }

    fn one(points: &[Point], clearance: f64) -> Obstacles {
        Obstacles::new(
            bounds(),
            &[Obstacle {
                points,
                closed: false,
                clearance,
            }],
        )
    }

    #[test]
    fn a_chain_that_keeps_its_clearance_breaks_nothing() {
        let ditch = line(&[(-50.0, 0.0), (50.0, 0.0)]);
        let chain = line(&[(-40.0, 10.0), (40.0, 10.0)]);
        assert!(one(&ditch, 6.0)
            .breaks(&chain, false, &chain, None)
            .is_empty());
    }

    #[test]
    fn a_chain_nearer_than_the_clearance_breaks_the_rule_where_it_is_near() {
        let ditch = line(&[(-50.0, 0.0), (50.0, 0.0)]);
        let reference = line(&[(-40.0, 10.0), (40.0, 10.0)]);
        let chain = line(&[(-40.0, 10.0), (0.0, 3.0), (40.0, 10.0)]);
        let broken = one(&ditch, 6.0).breaks(&chain, false, &reference, None);
        assert_eq!(broken, [0, 1]);
    }

    #[test]
    fn a_chain_may_be_as_near_as_it_was() {
        // It ends on the ditch, so 0 away there, and must not be nearer than
        // it was a little way from the end.
        let ditch = line(&[(-50.0, 0.0), (50.0, 0.0)]);
        let reference = line(&[(0.0, 0.0), (10.0, 10.0), (10.0, 40.0)]);
        let chain = reference.clone();
        assert!(one(&ditch, 6.0)
            .breaks(&chain, false, &reference, None)
            .is_empty());
        let nearer = line(&[(0.0, 0.0), (10.0, 4.0), (10.0, 40.0)]);
        assert!(!one(&ditch, 6.0)
            .breaks(&nearer, false, &reference, None)
            .is_empty());
    }

    #[test]
    fn a_chain_that_ends_on_a_ditch_may_leave_it_at_a_fair_angle_but_not_a_slant() {
        // The doors leave the ditch straight up, so a piece of it 10 m along
        // is 10 m from them; a fence at 30 degrees is 5 m from that piece,
        // under its 6 m. Near the node that is allowed (a fence has to leave
        // the ditch somewhere): at 20 degrees or more, and the ditch's own
        // clearance holds beyond.
        let ditch = line(&[(-50.0, 0.0), (50.0, 0.0)]);
        let doors = line(&[(0.0, 0.0), (0.0, 40.0), (40.0, 80.0)]);
        let fair = line(&[(0.0, 0.0), (40.0, 23.1), (40.0, 80.0)]);
        let slant = line(&[(0.0, 0.0), (50.0, 8.8), (50.0, 80.0)]);
        let set = one(&ditch, 6.0);
        assert!(!set.breaks(&fair, false, &doors, None).is_empty());
        assert!(set
            .breaks_near_meetings(&fair, false, &doors, None)
            .is_empty());
        // 10 degrees is under the angle: still too near the ditch.
        assert!(!set
            .breaks_near_meetings(&slant, false, &doors, None)
            .is_empty());
        // Further on, a fence that runs along the ditch at 3 m breaks the rule.
        let along = line(&[(0.0, 0.0), (20.0, 20.0), (45.0, 3.0), (80.0, 3.0)]);
        assert!(!set
            .breaks_near_meetings(&along, false, &doors, None)
            .is_empty());
    }

    #[test]
    fn a_chain_that_crosses_a_ditch_at_a_door_may_leave_the_crossing_at_a_fair_angle_too() {
        // The doors cross the ditch at (0, 0) and run on straight; the fence
        // is a corner there at 45 degrees, so near the crossing it is
        // nearer to the ditch than the doors were, and allowed.
        let ditch = line(&[(-60.0, 0.0), (60.0, 0.0)]);
        let doors = line(&[(0.0, -40.0), (0.0, 0.0), (0.0, 40.0)]);
        let fence = line(&[(-30.0, -30.0), (0.0, 0.0), (30.0, 30.0)]);
        let set = one(&ditch, 6.0);
        assert!(!set.breaks(&fence, false, &doors, None).is_empty());
        assert!(set
            .breaks_near_meetings(&fence, false, &doors, None)
            .is_empty());
    }

    #[test]
    fn a_replaced_obstacle_is_judged_as_the_new_one_and_not_the_old_one() {
        let ditch = line(&[(-50.0, 0.0), (50.0, 0.0)]);
        let far = line(&[(-50.0, 40.0), (50.0, 40.0)]);
        let near = line(&[(-50.0, 12.0), (50.0, 12.0)]);
        let chain = line(&[(-40.0, 10.0), (40.0, 10.0)]);
        let reference = line(&[(-40.0, 30.0), (40.0, 30.0)]);
        let mut set = Obstacles::new(
            bounds(),
            &[
                Obstacle {
                    points: &ditch,
                    closed: false,
                    clearance: 6.0,
                },
                Obstacle {
                    points: &far,
                    closed: false,
                    clearance: 6.0,
                },
            ],
        );
        assert!(set.breaks(&chain, false, &reference, None).is_empty());
        set.replace(&[(
            0,
            Obstacle {
                points: &near,
                closed: false,
                clearance: 6.0,
            },
        )]);
        assert!(!set.breaks(&chain, false, &reference, None).is_empty());
        assert!(!set
            .breaks_among_replacements(&chain, false, &reference, None)
            .is_empty());
        set.replace(&[(
            0,
            Obstacle {
                points: &far,
                closed: false,
                clearance: 6.0,
            },
        )]);
        assert!(set.breaks(&chain, false, &reference, None).is_empty());
    }

    #[test]
    fn a_chain_that_goes_through_an_obstacle_breaks_the_rule() {
        let pond = line(&[(0.0, -10.0), (10.0, 0.0), (0.0, 10.0), (-10.0, 0.0)]);
        let reference = line(&[(-30.0, 30.0), (30.0, 30.0)]);
        let chain = line(&[(-30.0, 30.0), (0.0, 0.0), (30.0, 30.0)]);
        let set = Obstacles::new(
            bounds(),
            &[Obstacle {
                points: &pond,
                closed: true,
                clearance: 2.0,
            }],
        );
        assert!(!set.breaks(&chain, false, &reference, None).is_empty());
        assert!(set.breaks(&reference, false, &reference, None).is_empty());
    }

    #[test]
    fn segments_that_touch_at_an_end_do_not_cross_and_segments_that_pass_do() {
        let bar = |from: (f64, f64), to: (f64, f64)| Segment {
            start: Point::new(from.0, from.1),
            end: Point::new(to.0, to.1),
            owner: 0,
        };
        assert!(!crosses(
            &bar((0.0, 0.0), (10.0, 0.0)),
            &bar((10.0, 0.0), (10.0, 5.0))
        ));
        assert!(crosses(
            &bar((0.0, 0.0), (10.0, 0.0)),
            &bar((5.0, -3.0), (5.0, 5.0))
        ));
    }

    #[test]
    fn a_chain_that_has_gone_through_itself_is_found() {
        let loop_in_it = line(&[
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 10.0),
            (10.0, 10.0),
            (10.0, -10.0),
        ]);
        assert!(!crossings_with_itself(&loop_in_it, false).is_empty());
        let plain = line(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (10.0, 10.0)]);
        assert!(crossings_with_itself(&plain, false).is_empty());
    }
}
