//! Where an animal goes when it goes: away from the walker, to its cover if some is near, over ground it may be on,
//! and the way back round what stands between. Pure, over the ground of its piece (`habitat.rs`).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::habitat::{Habitat, ACROSS};
use super::herds::Random;

pub type Point = (f64, f64);

/// How clear round the way it walks back.
const NARROW: f32 = 0.45;
/// The shortest way that is worth going, in metres.
const SHORTEST: f64 = 3.0;
/// How near its way may come to another animal, in metres.
const PASSES: f64 = 1.6;

pub fn apart(one: Point, other: Point) -> f64 {
    (one.0 - other.0).hypot(one.1 - other.1)
}

/// How near the straight way from `from` to `to` comes to a point.
fn off(point: Point, from: Point, to: Point) -> f64 {
    let along = (to.0 - from.0, to.1 - from.1);
    let length = along.0 * along.0 + along.1 * along.1;
    let share = if length > 0.0 {
        (((point.0 - from.0) * along.0 + (point.1 - from.1) * along.1) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    apart(point, (from.0 + along.0 * share, from.1 + along.1 * share))
}

/// What a flight is looked for in.
pub struct Ground<'a> {
    pub habitat: &'a Habitat,
    /// What may be gone over.
    pub over: u16,
    /// How good a place is to end in: 0 for no cover.
    pub cover: &'a dyn Fn(Point) -> f32,
    /// The other animals near.
    pub others: &'a [Point],
    /// How clear the ground must be round the way it runs, in metres: it swings out as it turns.
    pub room: f32,
    /// Where the rest of its group is going, to be kept to.
    pub near: Option<Point>,
}

/// Whether an animal can go straight from one place to the other. The first metre may be close to an edge: it may
/// have been standing there.
fn open(ground: &Ground, from: Point, to: Point, room: f32) -> bool {
    let length = apart(from, to);
    let steps = (length / 0.5).ceil().max(1.0) as usize;
    (0..=steps).all(|step| {
        let share = step as f64 / steps as f64;
        let at = (
            from.0 + (to.0 - from.0) * share,
            from.1 + (to.1 - from.1) * share,
        );
        let near = (share * length) as f32;
        ground
            .habitat
            .clear(at.0, at.1, room.min(near * 0.7), ground.over)
    }) && ground
        .others
        .iter()
        .all(|&other| off(other, from, to) > PASSES.min(apart(other, from) * 0.8))
}

/// Where a group at `places` goes from a walker at `walker`, `far` metres at the most: a place for each, all the same
/// way so that none runs into another, or drawn together a little where the ground is narrow. None where there is
/// nowhere to go.
pub fn escape(
    ground: &Ground,
    places: &[Point],
    walker: Point,
    far: f32,
    random: &mut Random,
) -> Option<Vec<Point>> {
    let count = places.len() as f64;
    let middle = (
        places.iter().map(|place| place.0).sum::<f64>() / count,
        places.iter().map(|place| place.1).sum::<f64>() / count,
    );
    let away = (middle.1 - walker.1).atan2(middle.0 - walker.0) + (random.unit() - 0.5) * 0.3;
    let now = apart(middle, walker);
    let mut tried: Vec<(f64, Point)> = Vec::with_capacity(17 * 6);
    for turn in -8i32..=8 {
        let way = away + f64::from(turn) * 0.27;
        for share in [1.0, 0.75, 0.5, 0.33, 0.2, 0.1] {
            let length = f64::from(far) * share;
            // a hop is no flight
            if length < SHORTEST {
                continue;
            }
            let shift = (way.cos() * length, way.sin() * length);
            let end = (middle.0 + shift.0, middle.1 + shift.1);
            let gained = apart(end, walker) - now;
            // round the walker is no way out, nor is one that starts toward them
            if gained < (length * 0.15).max(0.8) || off(walker, middle, end) < now * 0.75 {
                continue;
            }
            let cover = f64::from((ground.cover)(end));
            let astray = ground.near.map_or(0.0, |near| apart(end, near));
            tried.push((gained + cover * f64::from(far) - astray, shift));
        }
    }
    tried.sort_by(|one, other| other.0.total_cmp(&one.0));
    let closer: &[f64] = if places.len() > 1 {
        &[1.0, 0.75, 0.5]
    } else {
        &[1.0]
    };
    for &draws in closer {
        for (_, shift) in &tried {
            let end = |place: Point| {
                (
                    middle.0 + shift.0 + (place.0 - middle.0) * draws,
                    middle.1 + shift.1 + (place.1 - middle.1) * draws,
                )
            };
            if places
                .iter()
                .all(|&place| open(ground, place, end(place), ground.room))
            {
                return Some(places.iter().map(|&place| end(place)).collect());
            }
        }
    }
    None
}

/// Whether a way from `from` keeps well off a walker who is `now` metres from it.
pub fn keeps_off(way: &[Point], from: Point, walker: Point) -> bool {
    let now = apart(from, walker);
    let mut at = from;
    way.iter().all(|&next| {
        let far = off(walker, at, next);
        at = next;
        far >= now * 0.75
    })
}

/// The way from one place to another over `over`: straight if it can be, or round what is between, by the grid of
/// samples. None where there is no way.
pub fn way(habitat: &Habitat, over: u16, from: Point, to: Point) -> Option<Vec<Point>> {
    let ground = Ground {
        habitat,
        over,
        cover: &|_| 0.0,
        others: &[],
        room: NARROW,
        near: None,
    };
    let clear = |one: Point, other: Point| {
        open(&ground, one, other, NARROW) && habitat.clear(other.0, other.1, 0.0, over)
    };
    if clear(from, to) {
        return Some(vec![to]);
    }
    let corner = habitat.corner();
    let last = (ACROSS - 1) as f64;
    let sample = |at: Point| {
        let column = (at.0 - corner.0).round().clamp(0.0, last) as usize;
        let row = (corner.1 - at.1).round().clamp(0.0, last) as usize;
        row * ACROSS + column
    };
    let place = |index: usize| {
        (
            corner.0 + (index % ACROSS) as f64,
            corner.1 - (index / ACROSS) as f64,
        )
    };
    let (start, goal) = (sample(from), sample(to));
    // the shortest way in centimetres, the nearest to the goal looked at first
    let guess = |index: usize| (apart(place(index), place(goal)) * 100.0) as u32;
    let mut before = vec![usize::MAX; ACROSS * ACROSS];
    let mut far = vec![u32::MAX; ACROSS * ACROSS];
    let mut heap = BinaryHeap::from([(Reverse(guess(start)), start)]);
    far[start] = 0;
    while let Some((_, at)) = heap.pop() {
        if at == goal {
            break;
        }
        let (column, row) = ((at % ACROSS) as i32, (at / ACROSS) as i32);
        for (across, down, cost) in [
            (1, 0, 100),
            (-1, 0, 100),
            (0, 1, 100),
            (0, -1, 100),
            (1, 1, 141),
            (1, -1, 141),
            (-1, 1, 141),
            (-1, -1, 141),
        ] {
            let (column, row) = (column + across, row + down);
            let within = 0..ACROSS as i32;
            if !within.contains(&column) || !within.contains(&row) {
                continue;
            }
            let next = row as usize * ACROSS + column as usize;
            let there = place(next);
            // rather not along an edge, where it would cut the corners
            let length = far[at]
                + if habitat.clear(there.0, there.1, NARROW, over) {
                    cost
                } else {
                    cost * 4
                };
            if length < far[next] && (next == goal || habitat.clear(there.0, there.1, 0.0, over)) {
                far[next] = length;
                before[next] = at;
                heap.push((Reverse(length + guess(next)), next));
            }
        }
    }
    if far[goal] == u32::MAX {
        return None;
    }
    let mut steps = vec![to];
    let mut at = goal;
    while before[at] != usize::MAX {
        at = before[at];
        if at != start {
            steps.push(place(at));
        }
    }
    steps.reverse();
    // straight on past every step that can be left out
    let mut drawn = Vec::new();
    let mut at = from;
    let mut next = 0;
    while next < steps.len() {
        let furthest = (next..steps.len())
            .rev()
            .find(|&step| clear(at, steps[step]))
            .unwrap_or(next);
        at = steps[furthest];
        drawn.push(at);
        next = furthest + 1;
    }
    Some(drawn)
}

#[cfg(test)]
mod tests {
    use super::super::habitat::{Sample, GRAZE, LAND, ROUGH};
    use super::*;

    /// Pasture with a fence across it at row 60, a gap in it at columns 100 to 106, and rough ground west of 30.
    fn field() -> Habitat {
        Habitat::new((0.0, 0.0), |column, row| {
            let fenced = (59..=61).contains(&row) && !(100..=106).contains(&column);
            Sample {
                graze: !fenced,
                wild: match (fenced, column < 30) {
                    (true, _) => 0,
                    (false, true) => LAND | ROUGH,
                    (false, false) => LAND,
                },
                ..Sample::default()
            }
        })
    }

    #[test]
    fn a_flight_leads_away_and_never_over_a_fence() {
        let habitat = field();
        for seed in 0..200u64 {
            let mut random = Random(seed);
            let at = (20.0 + random.unit() * 90.0, -5.0 - random.unit() * 48.0);
            let way = random.unit() * std::f64::consts::TAU;
            let walker = (at.0 + way.cos() * 15.0, at.1 + way.sin() * 15.0);
            let ground = Ground {
                habitat: &habitat,
                over: GRAZE,
                cover: &|_| 0.0,
                others: &[],
                room: NARROW,
                near: None,
            };
            let Some(ends) = escape(&ground, &[at], walker, 25.0, &mut random) else {
                panic!("nowhere to go from {at:?} with a walker at {walker:?}");
            };
            assert!(apart(ends[0], walker) > 15.0, "{at:?} to {:?}", ends[0]);
            assert!(
                habitat.corridor(at, ends[0], 0.0, GRAZE),
                "{at:?} to {:?}",
                ends[0]
            );
        }
    }

    #[test]
    fn a_hare_makes_for_rough_ground_where_some_is_in_reach() {
        let habitat = field();
        let rough = |at: Point| f32::from(u8::from(habitat.at(at.0, at.1, ROUGH)));
        let ground = Ground {
            habitat: &habitat,
            over: LAND,
            cover: &rough,
            others: &[],
            room: NARROW,
            near: None,
        };
        let ends = escape(
            &ground,
            &[(60.0, -30.0)],
            (75.0, -30.0),
            60.0,
            &mut Random(3),
        );
        assert!(habitat.at(ends.unwrap()[0].0, -30.0, ROUGH));
    }

    #[test]
    fn the_way_back_goes_round_a_fence_by_its_gap() {
        let habitat = field();
        let way = way(&habitat, GRAZE, (50.0, -40.0), (50.0, -80.0)).unwrap();
        assert!(way.len() > 1 && way.iter().any(|at| at.0 > 98.0), "{way:?}");
        let mut at = (50.0, -40.0);
        for &next in &way {
            assert!(habitat.corridor(at, next, 0.0, GRAZE), "{at:?} to {next:?}");
            at = next;
        }
        assert_eq!(at, (50.0, -80.0));
    }
}
