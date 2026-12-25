//! What each animal is doing and where it is at any moment: a pure function of its herd, its own seed and the
//! time, so a herd out of view costs nothing and a herd come into view needs no catching up.
//!
//! A herd's life goes in long, uneven **rounds** (epochs). In one round the herd may go over to another of its
//! places (`herds::Station`), and each animal has a place at the round's end: its own place in the group and a
//! step this way or that from it. Between, it lives a program of its own, built from its seed and the round: a
//! grazer grazes, steps, looks up, lies down to chew the cud with most of the herd; a water bird floats,
//! paddles, dabbles, preens or sleeps. A program is a list of steps, each a loop of the rig held for a while,
//! a turn or a walk; it starts where the last round ended and ends where the next begins.
//!
//! Nothing teleports: a walk or a paddle goes at the species' speed, speeding up and slowing down, and a turn at
//! its turn rate. **Feet do not slide**: the walking loop's place in its stride is the distance walked over the
//! stride. No two get inside each other: each stays within `wander` of its own place in a group spaced
//! `spacing` apart, and the whole group moves over together.

use std::f64::consts::TAU;
use std::sync::{Mutex, PoisonError};

use super::habitat::{mix, HAUL, SWIM, SWIM_DEPTH};
use super::herds::{drifts, unit, Herd, Member, Random};
use super::route::{away_from_edge, Route};
use super::species::{Clip, Deed, Home, Species, ALL};

/// How long it takes a new loop to take over from the last.
pub(super) const CROSSFADE: f32 = 0.5;
/// The share of a turn on the spot the body takes over: before it the head has begun to look the new way, and
/// after it the hindquarters come round (by eye).
const BODY_TURNS: f32 = 0.65;
const BODY_FROM: f32 = 0.2;
const HINDQUARTERS_FROM: f32 = 0.35;
/// How far the head and neck, and the hindquarters, bend from the body at the most, radians.
pub(super) const HEAD_BENDS: f32 = 1.3;
const HIND_BENDS: f32 = 0.6;
/// How far a paddling bird strays to either side of and along the group's course, over how long a paddle it
/// settles into that, and how far the group's course bows off the straight at the most, in metres and seconds (by
/// eye).
const WOBBLE: f32 = 0.12;
const ASTRAY_ALONG: f32 = 0.18;
const SETTLES: f32 = 2.0;
const BOW: f32 = 0.6;
/// How much later than the first a bird of the group may set off, in seconds.
const LATE: f32 = 0.8;
/// The share of its swimming speed a bird goes at when it has somewhere to get to: its own way round the group's
/// comes on top, and the two together stay within what it can do.
pub(super) const HOMEWARD: f32 = 0.75;
/// How long it takes to get up to speed, or to stop.
const SPEED_UP: f32 = 0.6;
/// The share of rounds a grazing herd lies down in, and of its animals that graze on while it does: a flock
/// spends 8.6 of 14 daylight hours grazing and 1.4 chewing the cud lying down, the rest idle (README).
const RESTS_EVERY: i64 = 6;
const STRAGGLERS: f64 = 0.2;
/// The share of rounds a group of water birds sleeps through.
const SLEEPS: f64 = 0.12;
/// How often a group of water birds that has somewhere to go ashore does when it leaves its place, every fourth
/// round and the one after, and the share of those second rounds it lies down in (by eye).
const GOES_ASHORE: f64 = 0.6;
const LIES_ASHORE: f64 = 0.5;
/// How far a water bird's body reaches from its middle, in its lengths.
const HALF_A_BODY: f32 = 0.45;
/// How far round a bird's place on the water there is water for certain, in metres.
const CLEAR_ROUND: f32 = 0.3;
/// How far a pair or group on the water paddles off together, as a share of how far each strays, where
/// there is room for it.
pub(super) const PADDLE_REACH: f32 = 8.0;
/// The most places a group paddles to in a round, one after the other.
const LEGS: usize = 3;
/// How often the way of a leg is looked at for water, in metres.
const LOOK_EVERY: f32 = 0.2;
/// How long lying down takes, and getting up.
pub(super) const LIE_DOWN: f32 = 3.0;
/// The most steps one round's program has.
const STEPS: usize = 64;
/// How long a grazer is from one step to the next, about, and the most walks of a round's grazing.
const SECONDS_A_STEP: f32 = 11.0;
const MOST_WALKS: usize = 18;

/// What a herd is doing this round, kept from when it was first asked for so that a frame only reads it: each
/// animal's program, and on the water the route the group paddles. It follows from the herd and the round alone,
/// so a copy of a herd starts without.
#[derive(Debug, Default)]
pub(super) struct Kept {
    programs: Mutex<Vec<Option<Programmed>>>,
    tour: Mutex<Option<(i64, Tour)>>,
}

/// A round's number and its steps.
type Programmed = (i64, Box<[Step]>);

impl Clone for Kept {
    fn clone(&self) -> Kept {
        Kept::default()
    }
}

impl Kept {
    /// The step the animal `index` is in at `round`, and the one before it if the round has had one.
    fn now(
        &self,
        index: usize,
        round: Round,
        make: impl FnOnce() -> Program,
    ) -> (Step, Option<Step>) {
        let mut kept = self.programs.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() <= index {
            kept.resize_with(index + 1, || None);
        }
        let held = &mut kept[index];
        if held
            .as_ref()
            .is_none_or(|(number, _)| *number != round.number)
        {
            let program = make();
            *held = Some((round.number, program.steps[..program.count].into()));
        }
        let steps = &held.as_ref().expect("made just above").1;
        let at = steps
            .partition_point(|step| step.ends <= round.into)
            .min(steps.len() - 1);
        (steps[at], at.checked_sub(1).map(|before| steps[before]))
    }

    /// The route of round `number`, worked out by the first of the group to ask.
    fn tour(&self, number: i64, make: impl FnOnce() -> Tour) -> Tour {
        let mut held = self.tour.lock().unwrap_or_else(PoisonError::into_inner);
        match *held {
            Some((kept, tour)) if kept == number => tour,
            _ => held.insert((number, make())).1,
        }
    }
}

/// Where an animal is and what it shows at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    pub east: f64,
    pub north: f64,
    /// Which way it faces, radians counter-clockwise from east.
    pub heading: f32,
    /// The loop it shows and how far round it is, 0 to 1.
    pub clip: Clip,
    pub phase: f32,
    /// The loop it is coming from and how far round, and how far over to `clip` it is (1 is all of it).
    pub from: Clip,
    pub from_phase: f32,
    pub blend: f32,
    /// How far it is in the water, 0 on land to 1 afloat.
    pub wet: f32,
    /// How far the head and the hindquarters are turned from the body, radians counter-clockwise.
    pub bend: [f32; 2],
}

/// What of the hour and the tide says which animals are there to be seen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sky {
    /// How far the sea stands below high water, in metres.
    pub fall: f64,
    /// The hour of the day, `None` for the drawing's own light, when all are out.
    pub hour: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Motion {
    Stay,
    /// A turn on the spot.
    Turn,
    /// A walk or a paddle, at most this fast.
    Go(f32),
    /// A paddle out with the group or back from it, along a way looked at for water: each bird takes its own
    /// course round it.
    Paddle(f32),
    /// The same along the herd's way (`route.rs`), from and to the lengths along it in `Step::arc`.
    Along(f32),
    /// A clip played once, or back again.
    Once {
        back: bool,
    },
}

#[derive(Debug, Clone, Copy)]
struct Step {
    starts: f32,
    ends: f32,
    clip: Clip,
    motion: Motion,
    from: (f32, f32),
    to: (f32, f32),
    heading: (f32, f32),
    arc: (f32, f32),
}

struct Program {
    steps: [Step; STEPS],
    count: usize,
    at: (f32, f32),
    facing: f32,
    now: f32,
    turn_rate: f32,
}

impl Program {
    fn new(at: (f32, f32), facing: f32, turn_rate: f32) -> Program {
        let step = Step {
            starts: 0.0,
            ends: 0.0,
            clip: Clip::Stand,
            motion: Motion::Stay,
            from: at,
            to: at,
            heading: (facing, facing),
            arc: (0.0, 0.0),
        };
        Program {
            steps: [step; STEPS],
            count: 0,
            at,
            facing,
            now: 0.0,
            turn_rate: turn_rate.to_radians(),
        }
    }

    /// A step takes at least as long as its loop needs to take over from the last: the next one goes over from the whole of
    /// it.
    fn push(&mut self, clip: Clip, motion: Motion, to: (f32, f32), facing: f32, seconds: f32) {
        if self.count == STEPS || seconds <= 0.0 {
            return;
        }
        let seconds = seconds.max(CROSSFADE);
        self.steps[self.count] = Step {
            starts: self.now,
            ends: self.now + seconds,
            clip,
            motion,
            from: self.at,
            to,
            heading: (self.facing, facing),
            arc: (0.0, 0.0),
        };
        self.count += 1;
        self.now += seconds;
        self.at = to;
        self.facing = facing;
    }

    /// Stays where it is. A wait too short for a loop of its own is spent in the step before.
    fn stay(&mut self, clip: Clip, seconds: f32) {
        if let Some(last) = self.steps[..self.count].last_mut() {
            if (0.0..CROSSFADE).contains(&seconds) {
                last.ends += seconds;
                self.now += seconds;
                return;
            }
        }
        self.push(clip, Motion::Stay, self.at, self.facing, seconds);
    }

    fn once(&mut self, clip: Clip, back: bool) {
        self.push(clip, Motion::Once { back }, self.at, self.facing, LIE_DOWN);
    }

    /// Turns on the spot to face `heading`, the legs or feet working as in `clip`.
    fn turn(&mut self, heading: f32, clip: Clip) {
        let by = turned(self.facing, heading);
        if by.abs() < 0.05 {
            return;
        }
        let seconds = by.abs() / self.turn_rate / BODY_TURNS + 0.45;
        self.push(clip, Motion::Turn, self.at, self.facing + by, seconds);
    }

    /// Faces along `route` and goes from `from` metres of it to `to`.
    fn along(&mut self, route: &Route, (from, to): (f32, f32), clip: Clip, speed: f32) {
        let length = (to - from).abs();
        if length < 0.3 || speed <= 0.0 || self.count + 1 >= STEPS {
            return;
        }
        let back = if to < from { std::f32::consts::PI } else { 0.0 };
        self.turn(route.heading(from) + back, clip);
        let end = self.facing + turned(self.facing, route.heading(to) + back);
        let seconds = length / speed + SPEED_UP.min(length / speed);
        self.push(clip, Motion::Along(speed), route.at(to), end, seconds);
        self.steps[self.count - 1].arc = (from, to);
    }

    /// Faces `to` and goes there.
    fn go(&mut self, to: (f32, f32), clip: Clip, speed: f32) {
        let (east, north) = (to.0 - self.at.0, to.1 - self.at.1);
        let length = east.hypot(north);
        if length < 0.05 || speed <= 0.0 {
            return;
        }
        self.turn(north.atan2(east), clip);
        let speed_up = SPEED_UP.min(length / speed);
        self.push(
            clip,
            Motion::Go(speed),
            to,
            self.facing,
            length / speed + speed_up,
        );
    }

    /// The last walk or paddle, taken as a course of its own round the group's if it was one.
    fn astray_on_the_way(&mut self) {
        if let Some(step) = self.steps[..self.count].last_mut() {
            if let Motion::Go(speed) = step.motion {
                step.motion = Motion::Paddle(speed);
            }
        }
    }
}

/// The longest a turn on the spot takes.
fn turning_takes(species: &Species) -> f32 {
    180.0 / species.turn_rate / BODY_TURNS + 0.45
}

/// The turn from one heading to another the short way round, in radians.
fn turned(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// How far a walk of `length` at most `speed` has come `after` seconds of it.
fn distance(length: f32, speed: f32, after: f32) -> f32 {
    let speed_up = SPEED_UP.min(length / speed);
    let whole = length / speed + speed_up;
    let after = after.clamp(0.0, whole);
    if after < speed_up {
        speed * after * after / (2.0 * speed_up)
    } else if after <= whole - speed_up {
        speed * (after - speed_up / 2.0)
    } else {
        length - speed * (whole - after) * (whole - after) / (2.0 * speed_up)
    }
}

/// A herd's rounds: how long one is, and where in one `time` falls.
#[derive(Debug, Clone, Copy)]
struct Round {
    number: i64,
    into: f32,
    length: f32,
}

fn round(herd: &Herd, time: f64) -> Round {
    let main = ALL[herd.members[0].species];
    let base = if let Home::Territory { round, .. } = main.home {
        f64::from(round)
    } else if herd.at_home_on_water() {
        90.0
    } else if main.swims() {
        150.0
    } else if main.length > 2.0 {
        300.0
    } else {
        240.0
    };
    let length = base * (0.85 + 0.3 * unit(herd.seed, 1));
    let time = time + length * unit(herd.seed, 2);
    let number = (time / length).floor();
    Round {
        number: number as i64,
        into: (time - number * length) as f32,
        length: length as f32,
    }
}

fn herd_unit(herd: &Herd, number: i64, salt: u64) -> f64 {
    unit(mix(herd.seed ^ number as u64), salt)
}

/// Where the herd is for round `number`: home two rounds, away two rounds.
fn station(herd: &Herd, number: i64) -> usize {
    let count = herd.stations.len() as i64;
    if drifts(ALL[herd.members[0].species]) && count > 1 {
        // along its places and back, one for every round that is not for resting: an animal lying down and one
        // grazing on would otherwise go over at different times, through each other
        let grazed = number - (number + rest_offset(herd)).div_euclid(RESTS_EVERY);
        let along = grazed.rem_euclid(2 * (count - 1));
        return along.min(2 * (count - 1) - along) as usize;
    }
    let phase = number.div_euclid(2);
    let ashore = herd.ashore();
    if phase.rem_euclid(2) == 0 {
        return 0;
    }
    if let Some(ashore) = ashore.filter(|_| herd_unit(herd, phase, 20) < GOES_ASHORE) {
        return ashore;
    }
    let others = ashore.unwrap_or(herd.stations.len()) - 1;
    if others == 0 {
        return 0;
    }
    1 + (herd_unit(herd, phase, 3) * others as f64) as usize
}

/// Whether round `number` is one the herd rests in.
fn rests(herd: &Herd, number: i64) -> bool {
    (number + rest_offset(herd)).rem_euclid(RESTS_EVERY) == 0
}

fn rest_offset(herd: &Herd) -> i64 {
    (herd_unit(herd, 0, 7) * RESTS_EVERY as f64) as i64
}

/// A step this way or that from the animal's place, for the end of round `number`: each round's goes a third of
/// a turn round from the last, so it walks on across its place, the whole herd the same way.
fn strayed(herd: &Herd, member: &Member, number: i64) -> (f32, f32) {
    let species = ALL[member.species];
    let way = unit(herd.seed, 4) * TAU + number.rem_euclid(3) as f64 * TAU / 3.0;
    let own = unit(mix(member.seed ^ number as u64), 5) * TAU;
    let reach = f64::from(species.wander);
    (
        (reach * (0.65 * way.cos() + 0.3 * own.cos())) as f32,
        (reach * (0.65 * way.sin() + 0.3 * own.sin())) as f32,
    )
}

/// The animal's place at the end of round `number`, from the herd's origin.
fn place(herd: &Herd, member: &Member, number: i64) -> (f32, f32) {
    let shift = herd.stations[station(herd, number)].shift;
    let strayed = strayed(herd, member, number);
    (
        (member.home.0 + shift.0) as f32 + strayed.0,
        (member.home.1 + shift.1) as f32 + strayed.1,
    )
}

/// Which way it faces at the end of round `number`: the way it went in it, more or less.
fn facing(herd: &Herd, member: &Member, number: i64) -> f32 {
    let (before, after) = (
        strayed(herd, member, number - 1),
        strayed(herd, member, number),
    );
    (after.1 - before.1).atan2(after.0 - before.0)
        + (unit(mix(member.seed ^ number as u64), 6) as f32 - 0.5) * 0.5
}

/// The loop an animal is in between rounds.
fn rest_clip(species: &Species, water: bool) -> Clip {
    match species.home {
        _ if water => Clip::Float,
        Home::Territory { rest, .. } => rest,
        _ => Clip::Graze,
    }
}

/// Where along its way an animal of an edge is at the end of round `number`: about the middle, a stretch this
/// way or that.
fn stands_at(route: &Route, member: &Member, number: i64) -> f32 {
    let spread = route.length().min(30.0);
    route.length() / 2.0 + (unit(mix(member.seed ^ number as u64), 14) as f32 - 0.5) * spread
}

/// A round of an animal that keeps to an edge: it trots along its way, stops to look into the open, and at the end
/// is where the round leaves it, looking on along the way.
fn keep_to_its_edge(
    herd: &Herd,
    member: &Member,
    route: &Route,
    deeds: &[(f32, Deed)],
    round: Round,
) -> Program {
    let species = ALL[member.species];
    let number = round.number;
    let mut along = stands_at(route, member, number - 1);
    let end = stands_at(route, member, number);
    let mut program = Program::new(route.at(along), route.heading(along), species.turn_rate);
    let mut random = Random(mix(member.seed ^ (number as u64).wrapping_mul(0x2545_F491)));
    let total: f32 = deeds.iter().map(|(weight, _)| weight).sum();
    let turning = turning_takes(species);
    // the time it takes from `from` to where the round ends
    let home = |from: f32| (end - from).abs() / species.walk_speed + 3.0 * turning + 2.0;
    while program.count + 12 < STEPS {
        let spare = round.length - program.now - home(along);
        if spare < 3.0 {
            break;
        }
        let mut at = random.unit() as f32 * total;
        let deed = deeds
            .iter()
            .find(|(weight, _)| {
                at -= weight;
                at < 0.0
            })
            .unwrap_or(&deeds[0])
            .1;
        let mut between = |[low, high]: [f32; 2]| low + (high - low) * random.unit() as f32;
        match deed {
            Deed::Stay(clip, seconds) => {
                if matches!(clip, Clip::Look) {
                    // out into the open, away from the edge
                    let point = route.at(along);
                    let open = herd.habitat.as_ref().and_then(|habitat| {
                        away_from_edge(
                            habitat,
                            herd.origin.0 + f64::from(point.0),
                            herd.origin.1 + f64::from(point.1),
                        )
                    });
                    if let Some(open) = open.filter(|_| spare > turning + 4.0) {
                        program.turn(open.1.atan2(open.0), Clip::Walk);
                    }
                }
                let spare = round.length - program.now - home(along);
                program.stay(clip, between(seconds).min(spare));
            }
            Deed::Move(clip, far, faster) => {
                // on the way it has been going, or back from near its end
                let far = between(far) * 2.5;
                let on = if between([0.0, 1.0]) < 0.6 { 1.0 } else { -1.0 };
                let mut to = along + far * on;
                if !(0.0..=route.length()).contains(&to) {
                    to = (along - far * on).clamp(0.0, route.length());
                }
                let speed = species.walk_speed * faster;
                if (to - along).abs() / speed + 2.0 * turning + home(to) <= spare + home(along) {
                    program.along(route, (along, to), clip, speed);
                    along = to;
                } else {
                    program.stay(Clip::Stand, spare);
                }
            }
            Deed::Lie(seconds) => {
                let seconds = between(seconds);
                if 2.0 * LIE_DOWN + seconds <= spare {
                    program.once(Clip::LieDown, false);
                    program.stay(Clip::Lie, seconds);
                    program.once(Clip::LieDown, true);
                } else {
                    program.stay(Clip::Stand, spare);
                }
            }
        }
    }
    program.along(route, (along, end), Clip::Walk, species.walk_speed);
    program.turn(route.heading(end), Clip::Walk);
    program
}

fn program(herd: &Herd, member: &Member, round: Round) -> Program {
    let species = ALL[member.species];
    let number = round.number;
    if let (Some(route), Home::Territory { deeds, .. }) = (&herd.route, &species.home) {
        let mut program = keep_to_its_edge(herd, member, route, deeds, round);
        let left = round.length - program.now;
        program.stay(rest_clip(species, false), left.max(CROSSFADE));
        return program;
    }
    let from = place(herd, member, number - 1);
    let mut program = Program::new(from, facing(herd, member, number - 1), species.turn_rate);
    let mut random = Random(mix(member.seed ^ (number as u64).wrapping_mul(0x2545_F491)));
    let (here, there) = (station(herd, number - 1), station(herd, number));
    let water = herd.stations[there].water;
    let to = place(herd, member, number);
    // the middle of the disk it keeps to
    let strays = strayed(herd, member, number);
    let centre = (to.0 - strays.0, to.1 - strays.1);
    let end_facing = facing(herd, member, number);
    // a drifting herd's way there is its grazing
    let drifts = drifts(species);
    let shifted = (
        (herd.stations[there].shift.0 - herd.stations[here].shift.0) as f32,
        (herd.stations[there].shift.1 - herd.stations[here].shift.1) as f32,
    );
    // to where the herd goes, each a moment after the other
    if here != there && !drifts {
        let (old, new) = (herd.stations[here], herd.stations[there]);
        program.stay(
            if old.water { Clip::Float } else { Clip::Look },
            random.unit() as f32 * 1.6,
        );
        let across = (
            from.0 + (new.shift.0 - old.shift.0) as f32,
            from.1 + (new.shift.1 - old.shift.1) as f32,
        );
        let (clip, speed) = if old.water {
            (Clip::Swim, species.swim_speed * HOMEWARD)
        } else {
            (Clip::Walk, species.walk_speed)
        };
        program.go(across, clip, speed);
    }
    if let Home::Territory { deeds, .. } = species.home {
        keep_to_its_ground(
            &mut program,
            species,
            deeds,
            &mut random,
            round,
            (centre, to),
            end_facing,
        );
    } else if water {
        swim(
            &mut program,
            herd,
            species,
            &mut random,
            round,
            to,
            end_facing,
        );
    } else {
        let rests = if herd.at_home_on_water() {
            here == there && herd_unit(herd, number, 19) < LIES_ASHORE
        } else {
            rests(herd, number)
        };
        let lies = rests && random.unit() >= STRAGGLERS;
        if lies {
            lie(&mut program, species, &mut random, round, to, end_facing);
        } else {
            let was = if drifts {
                (centre.0 - shifted.0, centre.1 - shifted.1)
            } else {
                centre
            };
            graze(
                &mut program,
                species,
                &mut random,
                round,
                ([was, centre], to),
                end_facing,
            );
        }
    }
    let left = round.length - program.now;
    program.stay(rest_clip(species, water), left.max(CROSSFADE));
    program
}

/// A point pulled into the disk of `reach` round `centre`.
fn within(centre: (f32, f32), reach: f32, point: (f32, f32)) -> (f32, f32) {
    let (east, north) = (point.0 - centre.0, point.1 - centre.1);
    let share = (reach / east.hypot(north).max(1e-6)).min(1.0);
    (centre.0 + east * share, centre.1 + north * share)
}

/// Grazing from one place to the next: a step or two every few seconds with the head down, standing to graze
/// between, along a way that bows to one side so that the animal comes round little by little, and a look up
/// now and then.
fn graze(
    program: &mut Program,
    species: &Species,
    random: &mut Random,
    round: Round,
    ([was, centre], end): ([(f32, f32); 2], (f32, f32)),
    end_facing: f32,
) {
    let start = program.at;
    let free = round.length - program.now - 8.0;
    let walks = ((free / SECONDS_A_STEP) as usize).clamp(4, MOST_WALKS);
    let (east, north) = (end.0 - start.0, end.1 - start.1);
    let length = east.hypot(north);
    let aside = if length > 0.05 {
        (-north / length, east / length)
    } else {
        let way = (random.unit() * TAU) as f32;
        (way.cos(), way.sin())
    };
    let side = if random.unit() < 0.5 { -1.0 } else { 1.0 };
    let bow = side * species.wander * (0.5 + 0.5 * random.unit() as f32);
    // how long the walking and turning take at the most, the rest is for standing
    let walking = walks as f32 * (SPEED_UP + 0.8)
        + (length + 2.0 * bow.abs()) / species.graze_speed.max(0.01);
    let spare = (free - walking).max(0.0);
    let mut weights = [0.0f32; MOST_WALKS];
    for weight in &mut weights[..walks] {
        // a herd on its way keeps near enough in step not to walk into one another
        *weight = if was == centre { 0.2 } else { 0.7 }
            + random.unit() as f32 * if was == centre { 1.0 } else { 0.5 };
    }
    let total: f32 = weights.iter().sum::<f32>() + 0.8;
    let looks = (random.unit() * f64::from(MOST_WALKS as u32 * 2)) as usize;
    for (at, weight) in weights[..walks].iter().enumerate() {
        let dwell = spare * weight / total;
        if at == looks && dwell > 3.0 {
            // the head up for one round of looking about, the time of it taken from the grazing
            let look = Clip::Look.period() as f32;
            program.stay(Clip::Graze, (dwell - look).max(0.5));
            program.stay(Clip::Look, look.min(dwell));
        } else {
            program.stay(Clip::Graze, dwell);
        }
        let share = (at + 1) as f32 / walks as f32;
        let out = bow * (std::f32::consts::PI * share).sin();
        // the middle of where it may be goes over with the herd
        let middle = (
            was.0 + (centre.0 - was.0) * share,
            was.1 + (centre.1 - was.1) * share,
        );
        let point = within(
            middle,
            species.wander,
            (
                start.0 + east * share + aside.0 * out,
                start.1 + north * share + aside.1 * out,
            ),
        );
        program.go(point, Clip::GrazeWalk, species.graze_speed);
    }
    program.turn(end_facing, Clip::GrazeWalk);
}

/// A round of an animal of a territory: one of its deeds after another round its place, and at the end to where
/// the round ends.
fn keep_to_its_ground(
    program: &mut Program,
    species: &Species,
    deeds: &[(f32, Deed)],
    random: &mut Random,
    round: Round,
    (centre, end): ((f32, f32), (f32, f32)),
    end_facing: f32,
) {
    // the time kept back to get to where the round ends
    let back = species.wander * 2.0 / species.walk_speed + 2.0 * turning_takes(species) + 3.0;
    let total: f32 = deeds.iter().map(|(weight, _)| weight).sum();
    while program.count + 10 < STEPS && round.length - back - program.now > 3.0 {
        let spare = round.length - back - program.now;
        let mut at = random.unit() as f32 * total;
        let deed = deeds
            .iter()
            .find(|(weight, _)| {
                at -= weight;
                at < 0.0
            })
            .unwrap_or(&deeds[0])
            .1;
        let mut between = |[low, high]: [f32; 2]| low + (high - low) * random.unit() as f32;
        match deed {
            Deed::Stay(clip, seconds) => {
                // a stab of the bill is one whole round of its loop
                let seconds = match clip {
                    Clip::Strike => clip.period() as f32,
                    _ => between(seconds),
                };
                program.stay(clip, seconds.min(spare));
            }
            Deed::Move(clip, far, faster) => {
                let far = between(far);
                let way = between([0.0, std::f32::consts::TAU]);
                let to = within(
                    centre,
                    species.wander,
                    (
                        program.at.0 + way.cos() * far,
                        program.at.1 + way.sin() * far,
                    ),
                );
                let speed = match clip {
                    Clip::GrazeWalk => species.graze_speed,
                    _ => species.walk_speed,
                };
                // a way that would not be done in time is not set out on: it would be cut off half way
                let turning = turning_takes(species);
                let going = (to.0 - program.at.0).hypot(to.1 - program.at.1) / (speed * faster);
                if turning + going + SPEED_UP <= spare {
                    program.go(to, clip, speed * faster);
                } else {
                    program.stay(Clip::Stand, spare);
                }
            }
            Deed::Lie(seconds) => {
                let seconds = between(seconds);
                if 2.0 * LIE_DOWN + seconds <= spare {
                    program.once(Clip::LieDown, false);
                    program.stay(Clip::Lie, seconds);
                    program.once(Clip::LieDown, true);
                } else {
                    program.stay(Clip::Stand, spare);
                }
            }
        }
    }
    let speed = species.walk_speed;
    program.go(end, Clip::Walk, speed);
    program.turn(end_facing, Clip::Walk);
}

/// Walking to the round's end place, lying down there to chew the cud, and up again before it ends.
fn lie(
    program: &mut Program,
    species: &Species,
    random: &mut Random,
    round: Round,
    end: (f32, f32),
    end_facing: f32,
) {
    program.stay(Clip::Graze, 2.0 + random.unit() as f32 * 25.0);
    program.go(end, Clip::Walk, species.walk_speed);
    program.turn(end_facing, Clip::Walk);
    program.stay(Clip::Stand, 2.0 + random.unit() as f32 * 6.0);
    program.once(Clip::LieDown, false);
    let up_at = round.length - LIE_DOWN - 4.0 - random.unit() as f32 * 30.0;
    program.stay(Clip::Lie, up_at - program.now);
    program.once(Clip::LieDown, true);
    program.stay(Clip::Stand, 2.0);
}

/// The legs a group paddles together in a round, as offsets from where each of them ends up: the same for all,
/// so that they stay as they are to each other. A leg is taken only if every one of them has water there and all
/// the way, and if it can be made and the way back before the round is over.
#[derive(Debug, Clone, Copy)]
struct Tour {
    offsets: [(f32, f32); LEGS],
    count: usize,
    /// From the start of one leg's time to the next's.
    slot: f32,
}

impl Tour {
    fn of(herd: &Herd, species: &Species, round: Round, back: f32) -> Tour {
        let mut tour = Tour {
            offsets: [(0.0, 0.0); LEGS],
            count: 0,
            slot: (round.length - back) / (LEGS + 1) as f32,
        };
        let Some(habitat) = &herd.habitat else {
            return tour;
        };
        // not after a move to another station, which may have taken much of the round
        if station(herd, round.number - 1) != station(herd, round.number) || herd.room < 0.6 {
            return tour;
        }
        // from one offset to another, or from where each ended the last round
        let water = |from: Option<(f32, f32)>, to: (f32, f32)| {
            herd.members.iter().all(|member| {
                let home = place(herd, member, round.number);
                let start = from.map_or_else(
                    || place(herd, member, round.number - 1),
                    |offset| (home.0 + offset.0, home.1 + offset.1),
                );
                let end = (home.0 + to.0, home.1 + to.1);
                let steps = ((end.0 - start.0).hypot(end.1 - start.1) / LOOK_EVERY).ceil() as usize;
                let long = (end.0 - start.0).hypot(end.1 - start.1).max(1e-3);
                let left = (-(end.1 - start.1) / long, (end.0 - start.0) / long);
                (0..=steps.max(1)).all(|step| {
                    let share = step as f32 / steps.max(1) as f32;
                    let bow = bow_of(herd, long) * (std::f32::consts::PI * share).sin().powi(2);
                    // a disk is measured with half a sample more, so this keeps well off the bank
                    habitat.clear(
                        herd.origin.0
                            + f64::from(start.0 + (end.0 - start.0) * share + left.0 * bow),
                        herd.origin.1
                            + f64::from(start.1 + (end.1 - start.1) * share + left.1 * bow),
                        0.1 + ASTRAY_ALONG,
                        SWIM,
                    )
                })
            })
        };
        let mut random = Random(mix(
            herd.seed ^ (round.number as u64).wrapping_mul(0x9E37_79B1)
        ));
        let (mut at, mut free_from) = ((0.0, 0.0), 0.0f32);
        for _ in 0..LEGS * 8 {
            if tour.count == LEGS {
                break;
            }
            let way = random.unit() * TAU;
            let far = herd.room * (0.4 + 0.6 * random.unit() as f32);
            let to = (way.cos() as f32 * far, way.sin() as f32 * far);
            // the legs end a little off where each starts, a few seconds more than the way takes
            let seconds = (to.0 - at.0).hypot(to.1 - at.1) / (species.swim_speed * 0.6) + 4.0;
            let ends = (tour.slot * (tour.count + 1) as f32).max(free_from) + seconds * 1.2 + LATE;
            let home = far / (species.swim_speed * HOMEWARD);
            let from = (tour.count > 0).then_some(at);
            if ends + home + back < round.length && water(from, to) && water(Some(to), (0.0, 0.0)) {
                tour.offsets[tour.count] = to;
                tour.count += 1;
                (at, free_from) = (to, ends);
            }
        }
        tour
    }
}

/// A round on the water: asleep, or floating, dabbling and preening, and between those the group paddles off
/// together to another part of the water and in the end back.
fn swim(
    program: &mut Program,
    herd: &Herd,
    species: &Species,
    random: &mut Random,
    round: Round,
    end: (f32, f32),
    end_facing: f32,
) {
    // the time kept back to get to where the round ends
    let back =
        species.wander * 4.0 / (species.swim_speed * HOMEWARD) + 2.0 * turning_takes(species) + 3.0;
    if herd_unit(herd, round.number, 8) < SLEEPS {
        program.go(end, Clip::Swim, species.swim_speed * HOMEWARD);
        program.turn(end_facing, Clip::Swim);
        program.stay(Clip::Sleep, round.length - program.now - 3.0);
        return;
    }
    let tour = herd
        .kept
        .tour(round.number, || Tour::of(herd, species, round, back));
    let turning = turning_takes(species);
    for (leg, offset) in tour.offsets[..tour.count].iter().enumerate() {
        let starts = tour.slot * (leg + 1) as f32;
        potter(program, random, starts - turning);
        let to = (end.0 + offset.0, end.1 + offset.1);
        let (east, north) = (to.0 - program.at.0, to.1 - program.at.1);
        program.turn(north.atan2(east), Clip::Swim);
        // each of them a moment after the first, and none at quite the others' pace
        let late = random.unit() as f32 * LATE;
        program.stay(Clip::Float, starts + late - program.now);
        let pace = 0.54 + 0.12 * random.unit() as f32;
        program.go(to, Clip::Swim, species.swim_speed * pace);
        program.astray_on_the_way();
    }
    let home = tour.offsets[..tour.count].last().map_or(0.0, |offset| {
        offset.0.hypot(offset.1) / (species.swim_speed * HOMEWARD)
    });
    potter(program, random, round.length - back - home);
    program.go(end, Clip::Swim, species.swim_speed * HOMEWARD);
    if tour.count > 0 {
        program.astray_on_the_way();
    }
    program.turn(end_facing, Clip::Swim);
}

/// What a bird on the water does where it is, up to `until` in its round: it floats, comes about a little,
/// dabbles or preens.
fn potter(program: &mut Program, random: &mut Random, until: f32) {
    while program.count + 16 < STEPS && until - program.now > 4.0 {
        let spare = until - program.now;
        let what = random.unit();
        if what < 0.4 {
            program.stay(Clip::Float, (4.0 + random.unit() as f32 * 7.0).min(spare));
        } else if what < 0.55 {
            let by = (random.unit() as f32 - 0.5) * 2.4;
            program.turn(program.facing + by, Clip::Swim);
        } else {
            let (clip, most) = if what < 0.8 {
                (Clip::Dabble, 3.0)
            } else {
                (Clip::Preen, 2.0)
            };
            let times = 1.0 + (random.unit() * most).floor() as f32;
            let seconds = clip.period() as f32 * times;
            if seconds <= spare {
                program.stay(clip, seconds);
            } else {
                program.stay(Clip::Float, spare);
            }
        }
    }
    program.stay(Clip::Float, until - program.now);
}

/// How far round a loop a step is, `into` seconds of it, at the herd's clock `time`.
fn phase(step: &Step, species: &Species, member: &Member, into: f32, time: f64) -> f32 {
    let around = |period: f64| (time / period + unit(member.seed, 9)).rem_euclid(1.0) as f32;
    match step.motion {
        Motion::Once { back } => {
            let share = (into / (step.ends - step.starts)).clamp(0.0, 1.0);
            if back {
                1.0 - share
            } else {
                share
            }
        }
        Motion::Stay => match step.clip {
            // these start from a quiet pose, so they go from the step's start
            Clip::Dabble | Clip::Preen | Clip::Look | Clip::Strike => {
                let period = step.clip.period() as f32;
                let lasts = step.ends - step.starts;
                let whole = (lasts / period).floor().max(1.0) * period;
                // what is left after the last round is too short to begin another in: it holds that quiet pose
                if into >= whole && lasts - whole < CROSSFADE {
                    0.0
                } else {
                    (into / period).rem_euclid(1.0)
                }
            }
            clip => around(clip.period()),
        },
        Motion::Turn | Motion::Go(_) | Motion::Paddle(_) | Motion::Along(_) => {
            let measures = species.measures();
            let stride = match step.clip {
                Clip::Walk => measures.stride_walk,
                Clip::GrazeWalk => measures.stride_graze,
                clip => return around(clip.period()),
            };
            let walked = match step.motion {
                Motion::Go(speed) | Motion::Paddle(speed) => distance(length(step), speed, into),
                Motion::Along(speed) => distance((step.arc.1 - step.arc.0).abs(), speed, into),
                // on the spot: as far as the feet go round
                _ => {
                    (step.heading.1 - step.heading.0).abs()
                        * turned_share(step, into)
                        * species.length
                        * 0.3
                }
            };
            (walked / stride).rem_euclid(1.0)
        }
    }
}

/// Where a paddling bird is off the straight way, `into` seconds of a leg: the group's course bows to one side,
/// and each strays round it in its own time, now a little ahead of the others and now behind. Returns how far
/// off, east and north, and how far to the left of the way alone.
fn astray(herd: &Herd, member: &Member, step: &Step, into: f32, speed: f32) -> (f32, f32, f32) {
    let length = length(step);
    let lasts = step.ends - step.starts;
    let settled = ease(into, 0.0, SETTLES) * ease(lasts - into, 0.0, SETTLES);
    let along = (
        (step.to.0 - step.from.0) / length.max(1e-3),
        (step.to.1 - step.from.1) / length.max(1e-3),
    );
    let share = distance(length, speed, into) / length.max(1e-3);
    let bow = bow_of(herd, length) * (std::f32::consts::PI * share).sin().powi(2);
    let wave = |salt: u64, period: f32| {
        let own = unit(member.seed, salt) as f32;
        ((into / (period * (0.8 + 0.4 * own)) + own * 7.0) * std::f32::consts::TAU).sin()
    };
    // on a water with little room to paddle in, a bird keeps to its course
    let settled = settled * ease(herd.room, 0.6, 1.4);
    let left = bow + WOBBLE * settled * wave(15, 16.0);
    let ahead = ASTRAY_ALONG * settled * wave(16, 21.0);
    (
        along.0 * ahead - along.1 * left,
        along.1 * ahead + along.0 * left,
        left,
    )
}

/// How far to the left of its course a group bows in the middle of a leg `length` metres long, to the same side
/// on every leg, so that there and back are two curves. It grows with the square of a short leg, or its birds
/// swung their heads round faster than they can turn.
fn bow_of(herd: &Herd, length: f32) -> f32 {
    let side = if unit(herd.seed, 17) < 0.5 { -1.0 } else { 1.0 };
    side * ease(herd.room, 0.6, 1.4) * BOW.min(herd.room / 4.0).min(length * length * 0.02)
}

fn length(step: &Step) -> f32 {
    (step.to.0 - step.from.0).hypot(step.to.1 - step.from.1)
}

/// How far round the body is, `into` seconds of a turn.
fn turned_share(step: &Step, into: f32) -> f32 {
    ease(into / (step.ends - step.starts), BODY_FROM, BODY_TURNS)
}

/// 0 before `from`, 1 from `from + over`, and smoothly between.
fn ease(share: f32, from: f32, over: f32) -> f32 {
    let share = ((share - from) / over).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How far the head and the hindquarters are from the body, `into` seconds of a turn on the spot: an animal
/// looks first, the neck follows, then the shoulders, and the hindquarters last. A bird's head goes over in two
/// quick steps and holds between them.
fn bends(species: &Species, step: &Step, into: f32) -> [f32; 2] {
    let share = into / (step.ends - step.starts);
    let by = step.heading.1 - step.heading.0;
    let body = turned_share(step, into);
    let head = if species.bird {
        0.65 * ease(share, 0.02, 0.1) + 0.35 * ease(share, 0.42, 0.1)
    } else {
        ease(share, 0.0, 0.45)
    };
    let hind = ease(share, HINDQUARTERS_FROM, 1.0 - HINDQUARTERS_FROM);
    let stiff = if species.bird { 0.3 } else { 1.0 };
    [
        (by * (head - body)).clamp(-HEAD_BENDS, HEAD_BENDS),
        (stiff * by * (hind - body)).clamp(-HIND_BENDS, HIND_BENDS),
    ]
}

/// How far afloat an animal of the herd is at a place, 0 to 1. One that lives on the water is so as far as its body is
/// where a bird may swim: by its middle alone it went over in a fifth of a second where a bank ends in a ledge.
pub(super) fn afloat_at(herd: &Herd, at: (f64, f64)) -> f32 {
    let Some(habitat) = &herd.habitat else {
        return 0.0;
    };
    if herd.at_home_on_water() {
        let length = ALL[herd.members[0].species].length;
        let half = f64::from((length * HALF_A_BODY).min(CLEAR_ROUND));
        let under = |(east, north): (f64, f64)| {
            let depth = habitat.depth(at.0 + east * half, at.1 + north * half);
            ease(depth, 0.02, SWIM_DEPTH - 0.03)
        };
        let round = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
        // a bill over the bank takes nothing off
        (round.into_iter().map(under).sum::<f32>() / (0.95 * round.len() as f32)).min(1.0)
    } else {
        ease(habitat.depth(at.0, at.1), 0.04, 0.18)
    }
}

/// Where the `member`th animal of a herd is and what it shows at `time`, in seconds, while nothing disturbs it
/// (`reactions.rs`).
pub fn state(herd: &Herd, index: usize, time: f64) -> State {
    let member = &herd.members[index];
    let species = ALL[member.species];
    if let Some((clip, heading)) = herd.fixed {
        return fixed(herd, member, clip, heading, time);
    }
    let round = round(herd, time);
    let (step, before) = herd.kept.now(index, round, || program(herd, member, round));
    let step = &step;
    let into = round.into - step.starts;
    let (position, heading) = match step.motion {
        Motion::Paddle(speed) => {
            let length = length(step);
            let share = distance(length, speed, into) / length;
            let off = astray(herd, member, step, into, speed);
            // it faces the way it goes: the course's, turned as far as it is drifting across it
            let drift = (astray(herd, member, step, into + 0.2, speed).2
                - astray(herd, member, step, into - 0.2, speed).2)
                / 0.4;
            (
                (
                    step.from.0 + (step.to.0 - step.from.0) * share + off.0,
                    step.from.1 + (step.to.1 - step.from.1) * share + off.1,
                ),
                step.heading.1 + (drift / speed).atan(),
            )
        }
        Motion::Go(speed) => {
            let length = length(step);
            let share = distance(length, speed, into) / length;
            (
                (
                    step.from.0 + (step.to.0 - step.from.0) * share,
                    step.from.1 + (step.to.1 - step.from.1) * share,
                ),
                step.heading.1,
            )
        }
        Motion::Along(speed) => {
            let route = herd
                .route
                .as_ref()
                .expect("only a herd with a way goes along it");
            let (from, to) = step.arc;
            let sign = (to - from).signum();
            let along = from + sign * distance((to - from).abs(), speed, into);
            let back = if sign < 0.0 {
                std::f32::consts::PI
            } else {
                0.0
            };
            let way = route.heading(along) + back;
            (route.at(along), way)
        }
        Motion::Turn => (
            step.from,
            step.heading.0 + (step.heading.1 - step.heading.0) * turned_share(step, into),
        ),
        Motion::Stay | Motion::Once { .. } => (step.from, step.heading.1),
    };
    let now = phase(step, species, member, into, time);
    // what it is coming from: the step before, or how the last round ended
    let (from, from_phase) = if let Some(before) = &before {
        let ended = before.ends - before.starts;
        (before.clip, phase(before, species, member, ended, time))
    } else {
        let clip = rest_clip(
            species,
            herd.stations[station(herd, round.number - 1)].water,
        );
        let before = Step {
            clip,
            motion: Motion::Stay,
            ..*step
        };
        (clip, phase(&before, species, member, 0.0, time))
    };
    let east = herd.origin.0 + f64::from(position.0);
    let north = herd.origin.1 + f64::from(position.1);
    let mut state = State {
        east,
        north,
        heading,
        clip: step.clip,
        phase: now,
        from,
        from_phase,
        blend: (into / CROSSFADE).min(1.0),
        wet: if herd.swimmers() { 1.0 } else { 0.0 },
        bend: match step.motion {
            Motion::Turn => bends(species, step, into),
            _ => [0.0; 2],
        },
    };
    if species.swims() && !herd.swimmers() {
        let gone = match step.motion {
            Motion::Go(speed) => distance(length(step), speed, into),
            _ => 0.0,
        };
        let before = before.as_ref().map_or(0.0, length);
        state.wet = afloat_at(herd, (east, north));
        wade(&mut state, species, member, time, [before, gone]);
    }
    state
}

/// How much of an animal of a herd is there to be seen under this `sky`: a seal is gone where the tide covers
/// its bank, and some of the animals that are mostly out at dawn and dusk are not to be seen at noon.
pub fn presence(herd: &Herd, state: &State, sky: Sky) -> f32 {
    let species = ALL[herd.members[0].species];
    let Home::Territory { ground, .. } = species.home else {
        return 1.0;
    };
    let mut presence = 1.0;
    if ground == HAUL && herd.fixed.is_none() {
        let covered = herd
            .habitat
            .as_ref()
            .map_or(0.0, |habitat| habitat.covered(state.east, state.north));
        if covered > 0.0 {
            presence *= smooth((sky.fall - f64::from(covered)) / 0.1);
        }
    }
    presence * out_at(herd, sky)
}

/// Whether the animals of a herd are out at this hour, 0 to 1.
pub(super) fn out_at(herd: &Herd, sky: Sky) -> f32 {
    let (Home::Territory { out_at_noon, .. }, Some(hour), None) =
        (&ALL[herd.members[0].species].home, sky.hour, herd.fixed)
    else {
        return 1.0;
    };
    // all out before 6 and after 20, as few as at noon from 11 to 15 (by eye)
    let towards_night = f64::from(smooth(((hour - 13.0).abs() - 2.0) / 5.0));
    let out = f64::from(*out_at_noon) + (1.0 - f64::from(*out_at_noon)) * towards_night;
    smooth((out - unit(herd.seed, 13)) / 0.05 + 1.0)
}

fn smooth(share: f64) -> f32 {
    let share = share.clamp(0.0, 1.0);
    (share * share * (3.0 - 2.0 * share)) as f32
}

/// A bird that walks in and out of the water, `gone` metres on its way after the metres of the step `before`: as it
/// comes afloat it goes over from walking to paddling.
fn wade(
    state: &mut State,
    species: &Species,
    member: &Member,
    time: f64,
    [before, gone]: [f32; 2],
) {
    let wet = state.wet;
    let paddling = (time / Clip::Swim.period() + unit(member.seed, 9)).rem_euclid(1.0) as f32;
    let walked = |far: f32| (far / species.measures().stride_walk).rem_euclid(1.0);
    // what it comes from is what it showed there, which is not what the step was if that went in or out
    match state.from {
        Clip::Swim if wet < 0.5 => (state.from, state.from_phase) = (Clip::Walk, walked(before)),
        Clip::Walk if wet >= 0.5 => (state.from, state.from_phase) = (Clip::Swim, paddling),
        _ => {}
    }
    let afloat_clip = match state.clip {
        Clip::Walk | Clip::GrazeWalk | Clip::Look if wet > 0.0 => Some(Clip::Swim),
        _ => None,
    };
    let ashore_clip = match state.clip {
        Clip::Swim if wet < 1.0 => Some(Clip::Walk),
        _ => None,
    };
    if let Some(clip) = afloat_clip {
        state.from = state.clip;
        state.from_phase = state.phase;
        state.clip = clip;
        state.phase = paddling;
        state.blend = wet;
    } else if let Some(clip) = ashore_clip {
        state.from = clip;
        state.from_phase = walked(gone);
        state.blend = wet;
    }
}

fn fixed(herd: &Herd, member: &Member, clip: Clip, heading: f32, time: f64) -> State {
    let species = ALL[member.species];
    let phase = match clip {
        Clip::LieDown => 1.0,
        Clip::Walk | Clip::GrazeWalk | Clip::Run => {
            let measures = species.measures();
            let (speed, stride) = match clip {
                Clip::Walk => (species.walk_speed, measures.stride_walk),
                Clip::GrazeWalk => (species.graze_speed, measures.stride_graze),
                _ => (species.wary.speed, measures.stride_run.max(0.1)),
            };
            (time * f64::from(speed / stride)).rem_euclid(1.0) as f32
        }
        clip => (time / clip.period()).rem_euclid(1.0) as f32,
    };
    State {
        east: herd.origin.0,
        north: herd.origin.1,
        heading,
        clip,
        phase,
        from: clip,
        from_phase: phase,
        blend: 1.0,
        wet: if herd.swimmers() { 1.0 } else { 0.0 },
        bend: [0.0; 2],
    }
}

/// What an animal is doing, in words, for the probe.
pub fn doing(state: &State) -> &'static str {
    match state.clip {
        Clip::Stand => "standing",
        Clip::Walk => "walking",
        Clip::Graze | Clip::GrazeWalk => "grazing",
        Clip::Look => "looking about",
        Clip::LieDown => "lying down or getting up",
        Clip::Lie => "lying and chewing the cud",
        Clip::Swim => "paddling",
        Clip::Float => "floating",
        Clip::Dabble => "dabbling",
        Clip::Preen => "preening",
        Clip::Sleep => "asleep",
        Clip::Strike => "striking",
        Clip::Run => "running",
    }
}
