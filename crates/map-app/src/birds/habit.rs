//! The ways a species flies, and the flight each makes of a start and a visit's own numbers: a gull's visit
//! (`flight::Visit`), a soarer's thermal and glide, and a crow's way across. The numbers of each are in the
//! species' files.

use std::f64::consts::TAU;

use super::course::{Burst, Course, Leg, Start, BEAT_BLEND, SHORTEST_LEG};
use super::flight::{Flight, Manner, Visit, AWAY};

/// How far a soarer's circle may be narrower and wider than its species' own, each half of its climb (by eye:
/// a thermal is not round and a bird closes on its core).
const NARROWER: f64 = 0.9;
const WIDER: f64 = 1.15;

/// How fast a soarer drifts with the air at most, in metres a second at life size. A thermal goes with the
/// wind, but the window shows some 60 m of the birds' level and a map's wind of 4 m/s would have the bird out
/// of it in ten seconds (by eye: at 1.2 m/s a circle of a minute is seen to march downwind and stays).
pub const DRIFT_MOST: f64 = 1.2;

/// How far under its level a soarer comes into sight at most, in metres at life size: it climbs on past the
/// level, and never begins among the trees or under the ground (by eye).
const UNDER_MOST: f64 = 6.0;

/// How long a bird that only passes flies, in seconds, at most: the window is crossed in a quarter of that.
const PASSES_FOR: f64 = 30.0;

/// How long after a crow that was asked for or put by hand comes it is over its place, in seconds.
pub const OVER_AT: f64 = 6.0;

/// How a gull, a buzzard and a stork, or a crow flies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Habit {
    Visits { manner: Manner, radius: f64 },
    Soars(Soaring),
    Passes(Passing),
}

/// A bird that climbs in a thermal, circling on spread wings, then glides straight away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Soaring {
    /// How fast it circles and how fast it glides away, in metres a second through the air.
    pub circles_at: f64,
    pub glides_at: f64,
    /// The radius of its circle, in metres.
    pub radius: f64,
    /// How many times it goes round, at least and at most.
    pub turns: [f64; 2],
    /// How fast it climbs as it circles and sinks as it glides, in metres a second.
    pub climbs: f64,
    pub sinks: f64,
    /// For how many seconds it glides before its visit is over.
    pub glides_for: f64,
    pub beats_a_second: f64,
    /// How many times at most it beats as it circles, and how many beats at a time.
    pub flaps_circling: (u32, u32),
    /// The beats it takes as it glides: how many seconds into the glide each burst comes, and how many beats.
    pub flaps_gliding: &'static [(f64, u32)],
}

/// A bird that flies straight across with small changes of course, beating all the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passing {
    /// How fast it flies through the air, in metres a second.
    pub speed: f64,
    /// The most it turns, in radians a second, and the most its course strays from the one it came on.
    pub turns_most: f64,
    pub strays_most: f64,
    /// How long it holds a course before it changes it, in seconds, at least and at most.
    pub holds: [f64; 2],
}

/// How long a burst of `beats` lasts, its beats mostly full: the wings are taken up and let go in
/// `BEAT_BLEND` at each end.
fn burst(beats: u32, beats_a_second: f64) -> f64 {
    f64::from(beats) / beats_a_second + BEAT_BLEND
}

impl Soaring {
    /// How long once round its circle takes, in seconds.
    fn once(&self, radius: f64) -> f64 {
        TAU * radius / self.circles_at
    }

    /// The longest a visit of it is, in seconds.
    fn longest(&self, radius: f64) -> f64 {
        self.turns[1] * self.once(radius) + self.glides_for
    }

    /// The course from over `centre`, round a circle of `radius`, its circle's middle `centre` as it comes
    /// into sight and its middle height `up`; the visit's own numbers from 0 up to 1 are asked by salt.
    pub fn course(
        &self,
        centre: [f64; 2],
        up: f64,
        radius: f64,
        drift: [f64; 2],
        own: impl Fn(u64) -> f64,
    ) -> Course {
        let heading = own(1) * TAU;
        // 1 to the left, counter-clockwise seen from above, -1 to the right
        let side = if own(2) < 0.5 { 1.0 } else { -1.0 };
        let turns = self.turns[0] + (self.turns[1] - self.turns[0]) * own(3);
        let circling = turns * self.once(radius);
        let radii = [4, 5].map(|salt| radius * (NARROWER + (WIDER - NARROWER) * own(salt)));
        let legs: Vec<Leg> = radii
            .iter()
            .map(|radius| Leg {
                lasts: (circling / 2.0).max(SHORTEST_LEG),
                turn: side * self.circles_at / radius,
                speed: self.circles_at,
                climb: self.climbs,
                spread: 1.0,
            })
            .collect();
        let (most, beats) = self.flaps_circling;
        let lasts = burst(beats, self.beats_a_second);
        let many = (own(6) * f64::from(most + 1)) as u64;
        let bursts = (0..many)
            .map(|number| Burst {
                // one in each share of the circling, so two never fall on one another
                from: circling * (number as f64 + 0.15 + 0.6 * own(7 + number)) / many as f64,
                lasts,
            })
            .collect();
        let gliding = self
            .flaps_gliding
            .iter()
            .map(|&(after, beats)| (after, burst(beats, self.beats_a_second)))
            .collect();
        let off = Leg {
            lasts: self.glides_for,
            turn: 0.0,
            speed: self.glides_at,
            climb: -self.sinks,
            spread: 0.0,
        };
        // the bird comes into sight on its circle, at the side of it its centre is away from
        let (sin, cos) = heading.sin_cos();
        let at = [
            centre[0] + side * radii[0] * sin,
            centre[1] - side * radii[0] * cos,
            up,
        ];
        // it climbs past its level
        let under = (self.climbs * circling / 2.0).min(UNDER_MOST);
        let start = Start {
            at,
            under,
            heading,
            drift,
        };
        Course::new(
            start,
            legs,
            bursts,
            (off, gliding),
            own(15) / self.beats_a_second,
        )
    }
}

impl Passing {
    /// The course of a bird that comes on `heading` at `at` (metres east, north and up); the visit's own
    /// numbers from 0 up to 1 are asked by salt.
    pub fn course(&self, at: [f64; 3], heading: f64, own: impl Fn(u64) -> f64) -> Course {
        let mut legs = Vec::new();
        let (mut flown, mut strayed) = (0.0, 0.0);
        // the legs stop while the last one, straight on, still has its shortest length left
        while flown < PASSES_FOR - self.holds[1] - SHORTEST_LEG {
            let salt = 20 + 2 * legs.len() as u64;
            let lasts = self.holds[0] + (self.holds[1] - self.holds[0]) * own(salt);
            let towards = (2.0 * own(salt + 1) - 1.0) * self.strays_most;
            let turn = ((towards - strayed) / lasts).clamp(-self.turns_most, self.turns_most);
            strayed += turn * lasts;
            flown += lasts;
            legs.push(Leg {
                lasts,
                turn,
                speed: self.speed,
                climb: 0.0,
                spread: 0.0,
            });
        }
        let off = Leg {
            lasts: PASSES_FOR - flown,
            turn: 0.0,
            speed: self.speed,
            climb: 0.0,
            spread: 0.0,
        };
        // it beats all the way: one burst from before it comes to after it has gone
        let beating = Burst {
            from: -1.0,
            lasts: 10.0 * PASSES_FOR,
        };
        let start = Start {
            at,
            under: 0.0,
            heading,
            drift: [0.0, 0.0],
        };
        Course::new(start, legs, vec![beating], (off, Vec::new()), own(16))
    }
}

impl Habit {
    /// The radius of its circles, in metres, if it circles.
    pub fn circles_round(&self) -> Option<f64> {
        match self {
            Habit::Visits { radius, .. } => Some(*radius),
            Habit::Soars(soaring) => Some(soaring.radius),
            Habit::Passes(_) => None,
        }
    }

    /// The longest a visit of it is round a circle of `radius`, in seconds.
    pub fn longest(&self, radius: f64) -> f64 {
        match self {
            Habit::Visits { manner, .. } => manner.longest(radius),
            Habit::Soars(soaring) => soaring.longest(radius),
            Habit::Passes(_) => PASSES_FOR,
        }
    }

    /// From one coming of a bird put by hand to the next, in seconds.
    pub fn period(&self, radius: f64) -> f64 {
        self.longest(radius) + AWAY
    }

    /// The flight of a bird put by hand over `place` at `up` metres, round a circle of `radius` (nothing to a
    /// bird that passes, which comes on `heading` and is over the place `OVER_AT` seconds after). The
    /// visit's own numbers from 0 up to 1 are asked by salt, from 1.
    pub fn by_hand(
        &self,
        place: [f64; 2],
        up: f64,
        radius: f64,
        heading: Option<f64>,
        own: impl Fn(u64) -> f64,
    ) -> Flight {
        match self {
            Habit::Visits { manner, .. } => Flight::Visit(Visit::new(
                place,
                up,
                radius,
                manner,
                [own(1), own(2), own(3)],
            )),
            Habit::Soars(soaring) => {
                Flight::Course(soaring.course(place, up, radius, [0.0, 0.0], own))
            }
            Habit::Passes(passing) => {
                let heading = heading.unwrap_or_else(|| own(1) * TAU);
                Flight::Course(
                    passing
                        .course([place[0], place[1], up], heading, own)
                        .over(place, OVER_AT),
                )
            }
        }
    }
}
