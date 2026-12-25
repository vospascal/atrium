//! A bird's course: legs flown one after the other through the air, each with its rate of turn, speed, climb
//! and wing posture, which pass into one another over a second or two, and bursts of wingbeats. The way the
//! bird goes is worked out from them once, as the course is made, and the bank follows from the turn and the
//! speed of each moment, so a bank and a turn never disagree. Pure: a function of the course, the wind and the
//! time.
//!
//! As a gull's visit (`flight::Visit`), a course is flown through the air and the air moves over the ground;
//! it is as many times life size as `larger` says, its speeds, way and climb alike, and banks and turns as the
//! life-size one does.

use std::sync::Arc;

use super::flight::{eased, Flying, FADE, GRAVITY};

/// How far apart in time the way is worked out, in seconds. Between two of them the bird flies an arc.
const STEP: f64 = 0.25;

/// Over how many seconds, centred on the change from one leg to the next, a bird rolls from one bank to the
/// other, changes its speed and climb, and takes up another wing posture (by eye).
const TURN_RAMP: f64 = 1.2;
pub const SPEED_RAMP: f64 = 2.0;
const SPREAD_RAMP: f64 = 1.0;

/// How long a bird takes to take up its wingbeat and to stop it, in seconds: a few tenths, so the wings go
/// from a glide into a beat and back without a jump (by eye).
pub const BEAT_BLEND: f64 = 0.25;

/// The shortest a leg may be, in seconds: each change into and out of it fits in it.
pub const SHORTEST_LEG: f64 = SPEED_RAMP;

/// A part of a course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leg {
    /// How long, in seconds, at least `SHORTEST_LEG`.
    pub lasts: f64,
    /// How fast it turns, in radians a second, to the left when over nothing.
    pub turn: f64,
    /// How fast it flies through the air, in metres a second.
    pub speed: f64,
    /// How fast it rises, in metres a second; it sinks when under nothing.
    pub climb: f64,
    /// Its wing posture, from 0 (going somewhere) to 1 (spread to soar).
    pub spread: f64,
}

/// Wingbeats from a moment of the course on, for so long.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burst {
    pub from: f64,
    pub lasts: f64,
}

/// What a course starts from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    /// Where the bird comes into sight, in metres east and north, and the level it flies about, up.
    pub at: [f64; 3],
    /// How far under that level it comes into sight, in metres at life size: it climbs past it.
    pub under: f64,
    /// The heading it comes on, as an angle from east, counter-clockwise seen from above.
    pub heading: f64,
    /// How fast the air it is in moves over the ground, in metres a second east and north, besides the wind it
    /// is asked at: the sky's birds are flown in still air and drift by this.
    pub drift: [f64; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    east: f64,
    north: f64,
    heading: f64,
    climbed: f64,
}

/// A bird's course.
#[derive(Debug, Clone, PartialEq)]
pub struct Course {
    start: Start,
    legs: Vec<Leg>,
    bursts: Vec<Burst>,
    /// The last leg, flown when the bird makes off (`leaving_from`), and the beats it flies it with: how long
    /// after the leg begins each burst comes, and how long it lasts.
    off: (Leg, Vec<(f64, f64)>),
    /// Where in its wingbeat the bird is as it comes, in seconds: two birds never beat in step.
    phase: f64,
    larger: f64,
    lasts: f64,
    /// The way, `STEP` apart, at life size, from the start.
    track: Arc<[Sample]>,
}

impl Course {
    /// A course of legs from a start, with its bursts of beats; `off` is the leg it ends on, with its bursts
    /// as offsets from that leg's beginning.
    pub fn new(
        start: Start,
        mut legs: Vec<Leg>,
        mut bursts: Vec<Burst>,
        off: (Leg, Vec<(f64, f64)>),
        phase: f64,
    ) -> Course {
        let before: f64 = legs.iter().map(|leg| leg.lasts).sum();
        legs.push(off.0);
        bursts.extend(off.1.iter().map(|&(after, lasts)| Burst {
            from: before + after,
            lasts,
        }));
        Course::flown(start, legs, bursts, off, phase, 1.0)
    }

    fn flown(
        start: Start,
        legs: Vec<Leg>,
        bursts: Vec<Burst>,
        off: (Leg, Vec<(f64, f64)>),
        phase: f64,
        larger: f64,
    ) -> Course {
        // checked in every test build, a release one too: the whole suite is run in release, where a
        // `debug_assert` says nothing
        if cfg!(any(test, debug_assertions)) {
            assert!(legs.iter().all(|leg| leg.lasts >= SHORTEST_LEG));
        }
        let lasts: f64 = legs.iter().map(|leg| leg.lasts).sum();
        let mut track = vec![Sample {
            east: 0.0,
            north: 0.0,
            heading: start.heading,
            climbed: -start.under,
        }];
        let steps = (lasts / STEP).ceil() as usize;
        for step in 0..steps {
            let from = step as f64 * STEP;
            track.push(flown_on(&legs, track[step], from, STEP));
        }
        Course {
            start,
            legs,
            bursts,
            off,
            phase,
            larger,
            lasts,
            track: track.into(),
        }
    }

    /// The same course with its start moved so that the bird is over `place` (metres east and north) `into`
    /// seconds into it, in still air.
    pub fn over(mut self, place: [f64; 2], into: f64) -> Course {
        let there = self.sample(into.clamp(0.0, self.lasts));
        let drift = self.start.drift;
        self.start.at[0] = place[0] - self.larger * there.east - drift[0] * into;
        self.start.at[1] = place[1] - self.larger * there.north - drift[1] * into;
        self
    }

    /// The same course flown `times` as large.
    pub fn flown_larger(mut self, times: f64) -> Course {
        self.larger *= times;
        self.start.drift = self.start.drift.map(|part| part * times);
        self
    }

    /// How many times life size its flight is.
    pub fn larger(&self) -> f64 {
        self.larger
    }

    /// For how many seconds the bird is in sight.
    pub fn lasts(&self) -> f64 {
        self.lasts
    }

    /// The course with the bird making off from `into` seconds into it: it straightens out and flies on as
    /// its last leg does, from a moment after. One on its last leg already is left as it is.
    pub fn leaving_from(&self, into: f64) -> Course {
        let cut = into.max(0.0) + SPEED_RAMP / 2.0;
        let mut began = 0.0;
        let mut at_leg = None;
        for (index, leg) in self.legs.iter().enumerate() {
            if cut < began + leg.lasts {
                at_leg = Some((index, began));
                break;
            }
            began += leg.lasts;
        }
        let Some((index, began)) = at_leg.filter(|(index, _)| index + 1 < self.legs.len()) else {
            return self.clone();
        };
        let mut legs = self.legs[..=index].to_vec();
        legs[index].lasts = (cut - began).max(SHORTEST_LEG);
        let off_at = began + legs[index].lasts;
        legs.push(self.off.0);
        let mut bursts: Vec<Burst> = self
            .bursts
            .iter()
            .copied()
            .filter(|burst| burst.from < off_at)
            .collect();
        bursts.extend(self.off.1.iter().map(|&(after, lasts)| Burst {
            from: off_at + after,
            lasts,
        }));
        Course::flown(
            self.start,
            legs,
            bursts,
            self.off.clone(),
            self.phase,
            self.larger,
        )
    }

    /// Where the way is `into` seconds into the course.
    fn sample(&self, into: f64) -> Sample {
        let step = ((into / STEP) as usize).min(self.track.len() - 1);
        let from = step as f64 * STEP;
        flown_on(&self.legs, self.track[step], from, into - from)
    }

    /// The bird `into` seconds into the course, in a wind (how far the air moves east and north, in metres a
    /// second); nothing before it comes into sight and after it has gone out of it.
    pub fn at(&self, into: f64, wind: [f64; 2]) -> Option<Flying> {
        if !(0.0..self.lasts).contains(&into) {
            return None;
        }
        let there = self.sample(into);
        let [east, north, up] = self.start.at;
        let drift = self.start.drift;
        let turn = blended(&self.legs, into, TURN_RAMP, |leg| leg.turn);
        let speed = blended(&self.legs, into, SPEED_RAMP, |leg| leg.speed);
        // the beats of the burst that has hold of the wings most
        let (flapping, beat) = self
            .bursts
            .iter()
            .map(|burst| {
                let since = into - burst.from;
                let share =
                    eased(since / BEAT_BLEND).min(eased((burst.lasts - since) / BEAT_BLEND));
                (share, since)
            })
            .fold(
                (0.0, 0.0),
                |held, now| if now.0 > held.0 { now } else { held },
            );
        Some(Flying {
            at: [
                east + self.larger * there.east + (drift[0] + wind[0]) * into,
                north + self.larger * there.north + (drift[1] + wind[1]) * into,
                up + self.larger * there.climbed,
            ],
            heading: there.heading,
            bank: (speed * turn / GRAVITY).atan(),
            flapping,
            beat: beat + self.phase,
            spread: blended(&self.legs, into, SPREAD_RAMP, |leg| leg.spread),
            seen: eased(into / FADE).min(eased((self.lasts - into) / FADE)),
        })
    }
}

/// A value of the legs `into` seconds into the course: the leg's own, mixed with the next one's or the one
/// before's within half a `ramp` of the change between them.
pub fn blended(legs: &[Leg], into: f64, ramp: f64, value: impl Fn(&Leg) -> f64) -> f64 {
    let mixed = |one: f64, other: f64, share: f64| one + (other - one) * eased(share);
    let mut began = 0.0;
    for (index, leg) in legs.iter().enumerate() {
        let ends = began + leg.lasts;
        if into < ends || index + 1 == legs.len() {
            let here = value(leg);
            if index > 0 && into - began < ramp / 2.0 {
                return mixed(value(&legs[index - 1]), here, 0.5 + (into - began) / ramp);
            }
            if index + 1 < legs.len() && ends - into < ramp / 2.0 {
                return mixed(here, value(&legs[index + 1]), 0.5 - (ends - into) / ramp);
            }
            return here;
        }
        began = ends;
    }
    0.0
}

/// The way from a sample `from` seconds into the course on for `seconds`: an arc at the turn and speed of the
/// middle of that time.
fn flown_on(legs: &[Leg], sample: Sample, from: f64, seconds: f64) -> Sample {
    let middle = from + seconds / 2.0;
    let turn = blended(legs, middle, TURN_RAMP, |leg| leg.turn);
    let speed = blended(legs, middle, SPEED_RAMP, |leg| leg.speed);
    let turned = turn * seconds;
    let chord = if turn.abs() < 1e-9 {
        speed * seconds
    } else {
        2.0 * speed / turn * (turned / 2.0).sin()
    };
    let (sin, cos) = (sample.heading + turned / 2.0).sin_cos();
    Sample {
        east: sample.east + chord * cos,
        north: sample.north + chord * sin,
        heading: sample.heading + turned,
        climbed: sample.climbed + blended(legs, middle, SPEED_RAMP, |leg| leg.climb) * seconds,
    }
}
