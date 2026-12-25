//! How an animal that has noticed something moves: a body with a place, a heading and a speed, stepped ten times a
//! second (`TICK`). It speeds up, slows down and comes round as fast as its kind can and no faster, its steps are as
//! long as the ground it covers, and it goes over from one loop to the next only when the last change is done, so
//! nothing snaps. Pure: a function of the body before and what it is to do.

use super::behaviour::{State, CROSSFADE, HEAD_BENDS, LIE_DOWN};
use super::flight::{apart, Point};
use super::habitat::HAUL;
use super::herds::{unit, Member};
use super::species::{Clip, Home, Species};

/// How often it is decided and stepped, in seconds.
pub const TICK: f64 = 0.1;
const DT: f32 = TICK as f32;

/// How long it takes to get up to a run, or to stop from one, and to a walk, in seconds (by eye).
const TO_A_RUN: f32 = 1.1;
const TO_A_WALK: f32 = 0.6;
/// How long it takes to come round as fast as it can.
const TO_A_TURN: f32 = 0.25;
/// The hardest it leans into a curve, in metres a second squared: about half its weight (by eye).
const LEANS: f32 = 5.0;
/// From how many times its walking speed it runs, and down to how many it goes on running.
const RUNS_FROM: f32 = 2.2;
const RUNS_TO: f32 = 1.5;
/// How fast a head follows what it looks at, in radians a second: a mammal's and a bird's.
const HEAD_TURNS: [f32; 2] = [2.5, 6.0];
/// By how much an animal that lies may face another way than it should without getting up, in radians.
const LIES_ON: f32 = 0.35;
/// How near a place it has got there, in metres.
const THERE: f64 = 0.06;

/// Where a body is: whether it swims there, and where it may be.
pub struct Footing<'a> {
    pub water: bool,
    pub may_be: &'a dyn Fn(Point) -> bool,
}

/// What a body is to do for a tick.
#[derive(Debug, Clone, Copy)]
pub enum Drive {
    /// Stand (float, lie) in a loop, facing this way if it says one, the head turned to look that way if it says one.
    Hold {
        clip: Clip,
        face: Option<f32>,
        looks: Option<f32>,
    },
    /// Go along its way at most this fast.
    Go(f32),
    /// Be here, facing this way: its feet go as far as it is moved (`wing.rs`).
    Carried { at: Point, heading: f32 },
    /// Take up the life it left: this is what it would be doing.
    Join(State),
}

#[derive(Debug, Clone)]
pub struct Body {
    pub at: Point,
    pub heading: f32,
    pub speed: f32,
    /// What is left of the way it goes.
    pub way: Vec<Point>,
    spin: f32,
    clip: Clip,
    phase: f32,
    from: Clip,
    from_phase: f32,
    blend: f32,
    bend: [f32; 2],
    /// How far it got this tick, in metres: as far as its feet carry it.
    covered: f32,
    /// How far it stepped aside this tick, east and north.
    aside: Point,
}

/// The turn from one heading to another the short way round, in radians.
pub fn turned(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn toward(from: f32, to: f32, most: f32) -> f32 {
    from + (to - from).clamp(-most, most)
}

fn heading_to(from: Point, to: Point) -> f32 {
    (to.1 - from.1).atan2(to.0 - from.0) as f32
}

/// Whether an animal gets up from lying before it goes: all that lie on folded legs, not a seal.
fn gets_up(species: &Species) -> bool {
    !matches!(species.home, Home::Territory { ground: HAUL, .. })
}

/// How long it takes to get up when it is alarmed: a cow takes two seconds, a hare is off (by eye).
fn springs_up(species: &Species) -> f32 {
    0.45 + species.length * 0.6
}

impl Body {
    /// The body of an animal that leaves its life in `state`, going on as it went since `before`, a tick ago.
    pub fn of(before: &State, state: &State) -> Body {
        let gone = apart((before.east, before.north), (state.east, state.north));
        Body {
            at: (state.east, state.north),
            heading: state.heading,
            speed: gone as f32 / DT,
            way: Vec::new(),
            spin: turned(before.heading, state.heading) / DT,
            clip: state.clip,
            phase: state.phase,
            from: state.from,
            from_phase: state.from_phase,
            blend: state.blend,
            bend: state.bend,
            covered: 0.0,
            aside: (0.0, 0.0),
        }
    }

    /// A body that has long been standing in a loop.
    pub fn settled(at: Point, heading: f32, clip: Clip) -> Body {
        Body {
            at,
            heading,
            speed: 0.0,
            way: Vec::new(),
            spin: 0.0,
            clip,
            phase: 0.0,
            from: clip,
            from_phase: 0.0,
            blend: 1.0,
            bend: [0.0; 2],
            covered: 0.0,
            aside: (0.0, 0.0),
        }
    }

    pub fn clip(&self) -> Clip {
        self.clip
    }

    /// It at rest at `time`: its loop goes on by the clock.
    pub fn rests(&self, member: &Member, wet: f32, time: f64) -> State {
        let phase = around(self.clip, member, time);
        State {
            phase,
            from: self.clip,
            from_phase: phase,
            ..self.state(wet)
        }
    }

    pub fn state(&self, wet: f32) -> State {
        State {
            east: self.at.0,
            north: self.at.1,
            heading: self.heading,
            clip: self.clip,
            phase: self.phase,
            from: self.from,
            from_phase: self.from_phase,
            blend: self.blend,
            wet,
            bend: self.bend,
        }
    }

    /// Whether nothing of it changes but the round of its loop.
    pub fn at_rest(&self) -> bool {
        self.speed == 0.0 && self.spin == 0.0 && self.blend >= 1.0 && self.way.is_empty()
    }

    /// Starts to go over to a loop, if it is not still going over to the last.
    fn show(&mut self, clip: Clip, phase: f32) -> bool {
        if self.clip == clip {
            return true;
        }
        if self.blend < 1.0 {
            return false;
        }
        (self.from, self.from_phase) = (self.clip, self.phase);
        (self.clip, self.phase, self.blend) = (clip, phase, 0.0);
        true
    }

    /// Whether it is up from lying; if not, it gets up.
    fn is_up(&mut self, species: &Species) -> bool {
        if !gets_up(species) {
            return true;
        }
        match self.clip {
            Clip::Lie => {
                self.show(Clip::LieDown, 1.0);
                false
            }
            Clip::LieDown => {
                self.phase = (self.phase - DT / springs_up(species)).max(0.0);
                self.phase == 0.0 && self.blend >= 1.0
            }
            _ => true,
        }
    }

    /// Goes over to a loop it stays in, lying down first for one it lies in.
    fn settle(&mut self, species: &Species, member: &Member, clip: Clip, time: f64) {
        if clip == Clip::Lie && gets_up(species) && self.clip != Clip::Lie {
            if self.clip == Clip::LieDown {
                self.phase = (self.phase + DT / LIE_DOWN).min(1.0);
                if self.phase >= 1.0 {
                    self.show(Clip::Lie, around(Clip::Lie, member, time));
                }
            } else {
                self.show(Clip::LieDown, 0.0);
            }
            return;
        }
        if clip != Clip::Lie && !self.is_up(species) {
            return;
        }
        self.show(clip, starts_at(clip, member, time));
    }

    /// One tick, to `time`. Whether it has got to where it was going and, if
    /// it joins its life again, whether it is all there.
    pub fn step(
        &mut self,
        species: &Species,
        member: &Member,
        drive: Drive,
        footing: &Footing,
        time: f64,
    ) -> bool {
        let water = footing.water;
        let done = match drive {
            Drive::Hold { clip, face, looks } => {
                self.stop(species);
                // one that lies does not get up for a little
                let lies = matches!(self.clip, Clip::Lie | Clip::LieDown);
                let face = face.filter(|&face| {
                    !(lies && clip == Clip::Lie && turned(self.heading, face).abs() < LIES_ON)
                });
                let up = clip == Clip::Lie && face.is_none() || self.is_up(species);
                let turning = match face {
                    Some(face) => !up || self.turn_to(species, face),
                    None => self.steady(species),
                };
                self.look(species, looks.map(|way| turned(self.heading, way)));
                if up && (self.speed > 0.0 || turning) {
                    self.stride(species, water, time);
                } else if up {
                    self.settle(species, member, clip, time);
                }
                self.speed == 0.0 && !turning
            }
            Drive::Go(top) => self.go(species, top, footing, time),
            Drive::Carried { at, heading } => {
                let gone = apart(self.at, at) as f32;
                (self.speed, self.spin) = (gone / DT, 0.0);
                (self.at, self.heading) = (at, heading);
                self.covered += gone;
                self.look(species, None);
                self.stride(species, false, time);
                true
            }
            Drive::Join(life) => self.join(species, member, &life, water, time),
        };
        self.advance(species, member, time);
        self.blend = (self.blend + DT / CROSSFADE).min(1.0);
        done
    }

    fn brake(species: &Species, top: f32) -> f32 {
        (species.walk_speed.max(species.swim_speed) / TO_A_WALK).max(top / TO_A_RUN)
    }

    /// About where it comes to stand if it stops now.
    pub fn stops_at(&self, species: &Species) -> Point {
        let brake = Self::brake(species, self.speed.max(species.wary.speed));
        let far = f64::from(self.speed * self.speed / (2.0 * brake));
        let (north, east) = f64::from(self.heading).sin_cos();
        (self.at.0 + east * far, self.at.1 + north * far)
    }

    /// Slows down where it goes, and comes to stand.
    fn stop(&mut self, species: &Species) {
        self.speed =
            (self.speed - Self::brake(species, self.speed.max(species.wary.speed)) * DT).max(0.0);
        self.at.0 += f64::from(self.heading.cos() * self.speed * DT);
        self.at.1 += f64::from(self.heading.sin() * self.speed * DT);
        self.covered += self.speed * DT;
        self.way.clear();
    }

    /// Leaves off turning. Whether it still turns.
    fn steady(&mut self, species: &Species) -> bool {
        self.spin = toward(
            self.spin,
            0.0,
            species.turn_rate.to_radians() / TO_A_TURN * DT,
        );
        self.heading += self.spin * DT;
        self.spin != 0.0
    }

    /// Comes round towards a heading. Whether it still has some way to go.
    fn turn_to(&mut self, species: &Species, heading: f32) -> bool {
        let by = turned(self.heading, heading);
        if by.abs() < 0.02 && self.spin.abs() < 0.3 {
            self.heading += by;
            self.spin = 0.0;
            return false;
        }
        self.spin_by(species, by, species.turn_rate.to_radians());
        true
    }

    /// Turns by up to `by` for a tick, no faster than `most`, coming up to speed and slowing down.
    fn spin_by(&mut self, species: &Species, by: f32, most: f32) {
        let quickens = species.turn_rate.to_radians() / TO_A_TURN;
        let wanted = by.signum()
            * most
                .min((2.0 * quickens * by.abs()).sqrt() * 0.8)
                .min(by.abs() / DT);
        self.spin = toward(self.spin, wanted, quickens * DT);
        self.heading += self.spin * DT;
    }

    /// Turns the head `by` from the body, or straight on.
    fn look(&mut self, species: &Species, by: Option<f32>) {
        let most = HEAD_TURNS[usize::from(species.bird)] * DT;
        let by = by.unwrap_or(0.0).clamp(-HEAD_BENDS, HEAD_BENDS);
        self.bend[0] = toward(self.bend[0], by, most);
        self.bend[1] = toward(self.bend[1], 0.0, most);
    }

    fn go(&mut self, species: &Species, top: f32, footing: &Footing, time: f64) -> bool {
        if !self.is_up(species) {
            return false;
        }
        while self.way.len() > 1 && apart(self.at, self.way[0]) < f64::from(0.2 + self.speed * 0.1)
        {
            self.way.remove(0);
        }
        let Some(&next) = self.way.first() else {
            return true;
        };
        let near = apart(self.at, next);
        let by = turned(self.heading, heading_to(self.at, next));
        let last = self.way.len() == 1;
        // there, or just past it
        if last && (near < THERE || near < 0.35 && by.abs() > 1.2) {
            self.stop(species);
            self.steady(species);
            return true;
        }
        let brake = Self::brake(species, top);
        // slow till it has come round, and no faster than it can lean into the curve
        let aligned = by.cos().max(0.0).powi(4);
        let creeps = 0.3 * top.min(species.walk_speed.max(species.swim_speed));
        let curve = LEANS / self.spin.abs().max(0.05);
        let mut wanted = (creeps + (top - creeps) * aligned).min(curve);
        // what is left: to the end, or to a corner it has to come round
        let left = if last { near as f32 } else { near as f32 + 0.8 };
        wanted = wanted.min((2.0 * brake * 0.8 * left).sqrt());
        // it swings out as it turns: slower where that would take it off its ground
        let (east, north) = (f64::from(self.heading.cos()), f64::from(self.heading.sin()));
        let ahead = |metres: f64| (self.at.0 + east * metres, self.at.1 + north * metres);
        if near > 1.0 && !(footing.may_be)(ahead(f64::from(0.2 + self.speed * 0.4))) {
            wanted = wanted.min(creeps);
        }
        self.speed = toward(self.speed, wanted, brake * DT);
        let blocked = !(footing.may_be)(ahead(f64::from(self.speed * DT)));
        if blocked {
            self.speed = 0.0;
        }
        let turns = species
            .turn_rate
            .to_radians()
            .min(LEANS / self.speed.max(0.1));
        self.spin_by(species, by, turns);
        // the head goes first into a turn
        self.look(species, Some(by * 0.5));
        if blocked && by.abs() < 0.1 {
            self.way.clear();
            return true;
        }
        let gone = f64::from(self.speed * DT).min(near.max(0.02));
        self.at.0 += f64::from(self.heading.cos()) * gone;
        self.at.1 += f64::from(self.heading.sin()) * gone;
        self.covered += gone as f32;
        self.stride(species, footing.water, time);
        false
    }

    /// Makes way for another animal it would walk through, a little to the side.
    pub fn aside(&mut self, by: Point) {
        self.at = (self.at.0 + by.0, self.at.1 + by.1);
        self.aside = (self.aside.0 + by.0, self.aside.1 + by.1);
    }

    /// Shows the loop of how it goes: paddling, a walk or a run.
    fn stride(&mut self, species: &Species, water: bool, time: f64) {
        let running = self.clip == Clip::Run;
        let runs = species.measures().stride_run > 0.0
            && self.speed > species.walk_speed * if running { RUNS_TO } else { RUNS_FROM };
        let clip = match (water, runs) {
            (true, _) => Clip::Swim,
            (false, true) => Clip::Run,
            (false, false) => Clip::Walk,
        };
        let phase = if water {
            (time / clip.period()).rem_euclid(1.0) as f32
        } else {
            0.0
        };
        self.show(clip, phase);
    }

    fn join(
        &mut self,
        species: &Species,
        member: &Member,
        life: &State,
        water: bool,
        time: f64,
    ) -> bool {
        self.stop(species);
        let turning = self.turn_to(species, life.heading);
        self.look(species, None);
        // the last few centimetres
        let place = (life.east, life.north);
        let off = apart(self.at, place);
        let step = (0.12 * TICK).min(off);
        self.covered += step as f32;
        if off > 0.0 {
            self.at.0 += (place.0 - self.at.0) / off * step;
            self.at.1 += (place.1 - self.at.1) / off * step;
        }
        if off <= step {
            self.at = place;
        }
        if turning || off > step {
            if self.clip != Clip::Lie && self.clip != Clip::LieDown || self.is_up(species) {
                self.stride(species, water, time);
            }
            return false;
        }
        // while its life goes from one thing to another it waits: it would come in halfway a step
        if matches!(
            life.clip,
            Clip::Walk | Clip::GrazeWalk | Clip::Run | Clip::Swim | Clip::LieDown
        ) {
            return false;
        }
        self.settle(species, member, life.clip, time);
        if self.clip == life.clip {
            self.phase = life.phase;
        }
        life.blend >= 1.0
            && self.clip == life.clip
            && self.blend >= 1.0
            && self.bend == [0.0; 2]
            && self.speed == 0.0
    }

    /// The loops go on: a walk by the ground covered, the others by the time.
    fn advance(&mut self, species: &Species, member: &Member, time: f64) {
        let measures = species.measures();
        // on the spot: as far as the feet go round
        let round = self.spin.abs()
            * species.length
            * 0.3
            * (1.0 - self.speed / species.walk_speed).max(0.0);
        let aside = std::mem::take(&mut self.aside);
        let covered = std::mem::take(&mut self.covered).hypot(aside.0.hypot(aside.1) as f32);
        let walked = (covered + round * DT) / member.size;
        let on = |clip: Clip, phase: f32| match clip {
            Clip::Walk => (phase + walked / measures.stride_walk).rem_euclid(1.0),
            Clip::GrazeWalk => (phase + walked / measures.stride_graze).rem_euclid(1.0),
            Clip::Run => (phase + walked / measures.stride_run).rem_euclid(1.0),
            Clip::LieDown => phase,
            Clip::Dabble | Clip::Preen | Clip::Look | Clip::Strike => {
                (phase + DT / clip.period() as f32).rem_euclid(1.0)
            }
            clip => around(clip, member, time),
        };
        self.phase = on(self.clip, self.phase);
        self.from_phase = on(self.from, self.from_phase);
    }
}

/// How far round a loop that goes by the clock an animal is: as in its life (`behaviour::phase`).
pub fn around(clip: Clip, member: &Member, time: f64) -> f32 {
    (time / clip.period() + unit(member.seed, 9)).rem_euclid(1.0) as f32
}

/// Where in a loop an animal begins that goes over to it.
fn starts_at(clip: Clip, member: &Member, time: f64) -> f32 {
    match clip {
        Clip::Dabble | Clip::Preen | Clip::Look | Clip::Strike => 0.0,
        clip => around(clip, member, time),
    }
}

/// An animal between two ticks, `share` of the way from the first to the second.
pub fn between(before: &State, after: &State, share: f32) -> State {
    let mix = |from: f32, to: f32| from + (to - from) * share;
    // round a loop, the way it goes on
    let round = |clip: Clip, from: f32, to: f32| {
        if clip.once() {
            return mix(from, to);
        }
        let on = (to - from + 0.25).rem_euclid(1.0) - 0.25;
        (from + on * share).rem_euclid(1.0)
    };
    // it began to go over to another loop in this tick
    let changed = (before.clip, before.from) != (after.clip, after.from);
    let (from_phase, phase, blend) = if changed {
        (before.phase, after.phase, 0.0)
    } else {
        (before.from_phase, before.phase, before.blend)
    };
    State {
        east: before.east + (after.east - before.east) * f64::from(share),
        north: before.north + (after.north - before.north) * f64::from(share),
        heading: before.heading + turned(before.heading, after.heading) * share,
        clip: after.clip,
        phase: round(after.clip, phase, after.phase),
        from: after.from,
        from_phase: round(after.from, from_phase, after.from_phase),
        blend: if changed && after.blend >= 1.0 {
            1.0
        } else {
            mix(blend, after.blend)
        },
        wet: mix(before.wet, after.wet),
        bend: [
            mix(before.bend[0], after.bend[0]),
            mix(before.bend[1], after.bend[1]),
        ],
    }
}
