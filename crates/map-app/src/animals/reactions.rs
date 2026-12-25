//! Which animals are not living their life at the moment, and what they do instead: those a walker has come near to,
//! and the herds that stand out bad weather. An animal's life is a function of the time and remembers nothing
//! (`behaviour.rs`); one that reacts is taken out of it, stepped ten times a second (`body.rs`) by what `wary.rs`,
//! `flight.rs` and `foul.rs` decide, and put back into it where its life is by then.
//!
//! The steps are a tick ahead of the picture, which shows what lies between the last two, so nothing jumps between
//! them however the frames fall.

use std::collections::HashMap;

use super::behaviour::{self, Sky, State};
use super::body::{between, turned, Body, Drive, Footing, TICK};
use super::flight::{self, apart, Point};
use super::foul::{self, Slot, Weather};
use super::habitat::{mix, Habitat, GRAZE, HAUL, SWIM, WATERSIDE};
use super::herds::{unit, Herd, Random};
use super::species::{Clip, Home, Species, ALL};
use super::wary::{self, Foul, Mood, Temper, Walker, STANDS};
use super::wing::{self, Country, Flight};
use crate::birds::Aloft;

/// The longest gap in the time that is stepped through, in seconds; past it, or back in time, all are at their life.
const LONGEST_GAP: f64 = 60.0;
/// How long a herd that is out of sight goes on reacting, in ticks.
const FORGOTTEN: i64 = 300;
/// The longest a herd waits after the weather turned before it goes to shelter or leaves it, in seconds (by eye).
const TURNS_WITHIN: f64 = 25.0;
/// How much faster than it paddles a bird on the water gets away.
const PADDLES_OFF: f32 = 1.6;
/// How many ways back are looked for in one tick at the most, over all the animals.
const SEARCHES: usize = 2;
/// How long its life has to stay in one place for an animal to take it up, in seconds.
const STAYS: f64 = 4.0;
/// How long a head stays still before the body comes round to look, in seconds, and from what angle.
const LOOKS_BACK: f32 = 1.9;

/// How near the first of a group the others go, in metres.
const KEEPS_WITHIN: f64 = 8.0;

/// How long till a bird that found no clear way looks again, in ticks.
const LOOKS_AGAIN: i64 = 20;
/// How long after it is told to go one waits at the most till its way is clear of another's, in ticks.
const LETS_GO_FIRST: i64 = 60;
/// How long after the first of a pair the second takes off, in seconds (by eye).
const AFTER_THE_FIRST: f64 = 0.8;

/// A person on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Person {
    pub at: Point,
    /// Metres a second, east and north.
    pub goes: Point,
}

impl Person {
    fn seen_from(&self, at: Point) -> Walker {
        let to = (at.0 - self.at.0, at.1 - self.at.1);
        let distance = to.0.hypot(to.1);
        let pace = self.goes.0.hypot(self.goes.1);
        Walker {
            distance: distance as f32,
            pace: pace as f32,
            closing: if pace < f64::from(STANDS) || distance < 0.01 {
                0.0
            } else {
                ((to.0 * self.goes.0 + to.1 * self.goes.1) / (distance * pace)) as f32
            },
        }
    }
}

/// What the animals have round them at one moment.
#[derive(Debug, Clone, Copy, Default)]
pub struct Around {
    pub person: Option<Person>,
    pub weather: Weather,
    pub sky: Sky,
}

#[derive(Debug)]
struct Actor {
    body: Body,
    temper: Temper,
    mood: Mood,
    /// The tick it came into its mood.
    since: i64,
    /// What it showed at the last tick but one and at the last, and how much of it is to be seen.
    shows: [State; 2],
    seen: [f32; 2],
    /// The tick it was taken out of its life.
    born: i64,
    /// When it goes, if the group is off, and where to.
    goes: Option<(i64, Goes)>,
    /// Its flight, while it is in the air or about to be.
    flight: Option<Flight>,
    /// When and where it takes its life up again.
    joins: Option<(f64, State)>,
    /// The tick it is at rest from, sheltering: it is not stepped until something happens.
    rests: Option<i64>,
    /// It is back in its life.
    joined: bool,
    /// How often no way back was found.
    lost: u32,
}

/// How it gets away.
#[derive(Debug)]
enum Goes {
    /// On its feet, or paddling, along a way.
    Along(Vec<Point>),
    /// Through the air.
    Up(Box<Flight>),
}

impl Actor {
    fn turn_to_mood(&mut self, mood: Mood, tick: i64) {
        if self.mood != mood {
            (self.mood, self.since) = (mood, tick);
            self.rests = None;
        }
    }
}

/// A herd some of which react.
#[derive(Debug)]
struct Reacting {
    members: Vec<Option<Actor>>,
    /// Where each stands the weather out, while it does.
    shelter: Option<Vec<Slot>>,
    /// The tick it was last in sight or near the walker.
    called: i64,
    /// How far from the herd's origin any of it is.
    reach: f32,
    /// The tick from which a clear way through the air is looked for again, when there was none.
    no_way: i64,
}

/// What the animals remember.
#[derive(Debug, Default)]
pub struct Reactions {
    tick: Option<i64>,
    herds: HashMap<u64, Reacting>,
    /// How foul the weather is to them: it follows the weather in a few seconds.
    foulness: f32,
    /// Whether it is so foul that they shelter, and the tick it turned.
    foul: bool,
    turned: i64,
}

/// A herd's name: two of the same seed are not in one place.
fn key(herd: &Herd) -> u64 {
    mix(herd.seed ^ herd.origin.0.to_bits().rotate_left(17) ^ herd.origin.1.to_bits())
}

fn place(state: &State) -> Point {
    (state.east, state.north)
}

fn ground_of(species: &Species) -> u16 {
    match species.home {
        Home::Pasture { .. } => GRAZE,
        Home::Waterside { .. } => GRAZE | SWIM,
        Home::Pairs { .. } | Home::Flocks { .. } | Home::Mate => SWIM,
        Home::Territory { ground, .. } => ground,
    }
}

/// What an animal of a herd may go over.
fn over(herd: &Herd, species: &Species) -> u16 {
    if herd.swimmers() {
        SWIM
    } else if herd.at_home_on_water() {
        SWIM | WATERSIDE
    } else {
        species.wary.over | ground_of(species)
    }
}

fn afloat(herd: &Herd, species: &Species, at: Point) -> bool {
    species.swims() && (herd.swimmers() || behaviour::afloat_at(herd, at) > 0.5)
}

fn wet(herd: &Herd, species: &Species, at: Point) -> f32 {
    if herd.swimmers() {
        1.0
    } else if species.swims() {
        behaviour::afloat_at(herd, at)
    } else {
        0.0
    }
}

fn temper(herd: &Herd, index: usize) -> Temper {
    let member = &herd.members[index];
    Temper::of(
        &ALL[member.species].wary,
        unit(herd.seed, 21) as f32,
        [unit(member.seed, 22) as f32, unit(member.seed, 23) as f32],
    )
}

/// The furthest off any of a herd takes notice of a walker.
fn alert_of(herd: &Herd) -> f32 {
    (0..herd.members.len())
        .map(|index| temper(herd, index).alert)
        .fold(0.0, f32::max)
}

fn reacts(herd: &Herd) -> bool {
    herd.fixed.is_none() && herd.habitat.is_some()
}

fn shelters(herd: &Herd) -> bool {
    matches!(
        ALL[herd.members[0].species].wary.foul,
        Foul::Bunch | Foul::FaceWind(_)
    )
}

/// How long a herd takes to mind that the weather turned, in ticks.
fn delay(herd: &Herd) -> i64 {
    (unit(herd.seed, 24) * TURNS_WITHIN / TICK) as i64
}

impl Reactions {
    /// Whether the time went on from what is remembered, so that it can be stepped to.
    pub fn goes_on(&self, time: f64) -> bool {
        self.tick.is_some_and(|tick| {
            let last = tick as f64 * TICK;
            time > last - 2.0 * TICK && time - last < LONGEST_GAP
        })
    }

    /// Forgets all, at `time`: nothing reacts, and if the weather is foul the herds are already in shelter.
    pub fn begin(&mut self, time: f64, weather: &Weather) {
        let foulness = weather.foulness();
        *self = Reactions {
            tick: Some((time / TICK).floor() as i64 - 1),
            foulness,
            foul: foulness >= 1.0,
            turned: i64::MIN / 2,
            herds: HashMap::new(),
        };
    }

    /// Steps on to `time`, from where it `begin`s or was last: `around` says what is round the animals at a moment,
    /// `country` what a bird flies over, and
    /// `seen` whether a herd is in sight, with how far from its origin its animals are.
    pub fn follow<'a, Herds: Iterator<Item = &'a Herd>>(
        &mut self,
        time: f64,
        herds: impl Fn() -> Herds,
        around: impl Fn(f64) -> Around,
        country: &Country,
        seen: impl Fn(&Herd, f32) -> bool,
    ) {
        let upto = (time / TICK).ceil() as i64;
        while let Some(tick) = self.tick.filter(|&tick| tick < upto) {
            let around = around((tick + 1) as f64 * TICK);
            self.step(tick + 1, herds(), &around, country, &seen);
        }
    }

    fn step<'a>(
        &mut self,
        tick: i64,
        herds: impl Iterator<Item = &'a Herd>,
        around: &Around,
        country: &Country,
        seen: &impl Fn(&Herd, f32) -> bool,
    ) {
        self.tick = Some(tick);
        let foulness = around.weather.foulness();
        let most = TICK as f32 * 0.3;
        self.foulness += (foulness - self.foulness).clamp(-most, most);
        let foul = self.foulness >= if self.foul { foul::CLEARS_AT } else { 1.0 };
        if foul != self.foul {
            (self.foul, self.turned) = (foul, tick);
        }
        if around.person.is_none() && !self.foul && self.herds.is_empty() {
            return;
        }
        let mut searches = SEARCHES;
        for herd in herds.filter(|herd| reacts(herd)) {
            let key = key(herd);
            let held = self.herds.get(&key);
            let reach = held.map_or(herd.reach, |held| held.reach);
            let near = around.person.is_some_and(|person| {
                apart(person.at, herd.origin) < f64::from(reach + alert_of(herd))
            });
            let in_time = tick - self.turned >= delay(herd);
            // no herd goes to shelter or leaves it out of sight: it is there when it is next seen
            let shelter = self.foul && in_time && shelters(herd);
            if !near && held.is_none() && !(shelter && seen(herd, reach)) {
                continue;
            }
            let called = near || seen(herd, reach);
            let reacting = self.herds.entry(key).or_insert_with(|| Reacting {
                members: herd.members.iter().map(|_| None).collect(),
                shelter: None,
                called: tick,
                reach: herd.reach,
                no_way: tick,
            });
            if reacting.members.len() != herd.members.len() {
                reacting.members = herd.members.iter().map(|_| None).collect();
                reacting.shelter = None;
            }
            if called {
                reacting.called = tick;
            }
            let late = tick - self.turned > delay(herd) + 20;
            match (shelter, &reacting.shelter) {
                (true, None) => reacting.take_shelter(herd, tick, around, late),
                (false, Some(_)) if !self.foul && in_time => reacting.leave_shelter(tick),
                _ => {}
            }
            if near || reacting.moves() {
                let sees = Sees {
                    around,
                    country,
                    foulness: self.foulness,
                };
                reacting.step(herd, tick, &sees, &mut searches);
            }
        }
        self.herds.retain(|_, held| {
            tick - held.called < FORGOTTEN
                && (tick == held.called || held.members.iter().any(Option::is_some))
        });
    }

    fn actor(&self, herd: &Herd, index: usize) -> Option<&Actor> {
        if self.herds.is_empty() {
            return None;
        }
        self.herds.get(&key(herd))?.members.get(index)?.as_ref()
    }

    /// How far from its origin the animals of a herd are.
    pub fn reach(&self, herd: &Herd) -> f32 {
        if self.herds.is_empty() {
            return herd.reach;
        }
        self.herds
            .get(&key(herd))
            .map_or(herd.reach, |held| held.reach)
    }

    /// Where an animal of a herd is, what it shows and how much of it is to be seen at `time`.
    pub fn state(&self, herd: &Herd, index: usize, time: f64, sky: Sky) -> (State, f32) {
        let out = foul::out(ALL[herd.members[index].species], self.foulness);
        let Some(actor) = self.actor(herd, index) else {
            let state = behaviour::state(herd, index, time);
            return (state, behaviour::presence(herd, &state, sky) * out);
        };
        let tick = self.tick.expect("an animal that reacts was stepped");
        let share = (time / TICK - (tick - 1) as f64).clamp(0.0, 1.0) as f32;
        let seen = actor.seen[0] + (actor.seen[1] - actor.seen[0]) * share;
        let state = if actor.born == tick {
            behaviour::state(herd, index, time)
        } else if actor.rests.is_some_and(|from| from < tick) {
            actor
                .body
                .rests(&herd.members[index], actor.shows[1].wet, time)
        } else {
            between(&actor.shows[0], &actor.shows[1], share)
        };
        (state, seen * out)
    }

    /// An animal of a herd as the bird it is in the air at `time`, if it is there or running to be. Until the flying
    /// model shows, and again as it goes, the standing one is drawn too (`state`).
    pub fn aloft(&self, herd: &Herd, index: usize, time: f64) -> Option<Aloft> {
        let flight = self.actor(herd, index)?.flight.as_ref()?;
        let member = &herd.members[index];
        let last = self.tick.expect("an animal that reacts was stepped") as f64 * TICK;
        let (into, moment) = flight.at(last - time)?;
        Some(Aloft {
            species: ALL[member.species].flies?,
            moment,
            into,
            size: f64::from(member.size),
            // as `animals.wgsl` has it
            coat: 1.0 + f64::from(member.tint) * 0.07,
        })
    }

    /// What an animal that reacts is about, in words.
    pub fn doing(&self, herd: &Herd, index: usize) -> Option<&'static str> {
        let actor = self.actor(herd, index)?;
        Some(match actor.mood {
            Mood::Calm => return None,
            Mood::Alert => "on its guard",
            Mood::Edging => "walking off a little",
            Mood::Fleeing => "getting away",
            Mood::Flying => actor.flight.as_ref()?.doing(),
            Mood::Watching => "looking back",
            Mood::Returning => "on its way back",
            Mood::Sheltering => "sitting out the weather",
        })
    }

    #[cfg(test)]
    pub fn mood(&self, herd: &Herd, index: usize) -> Mood {
        self.actor(herd, index)
            .map_or(Mood::Calm, |actor| actor.mood)
    }

    #[cfg(test)]
    pub fn alert(&self, herd: &Herd) -> f32 {
        alert_of(herd)
    }

    #[cfg(test)]
    pub fn temper_of(&self, herd: &Herd, index: usize) -> Temper {
        temper(herd, index)
    }

    #[cfg(test)]
    pub fn may_be(&self, herd: &Herd, index: usize) -> u16 {
        over(herd, ALL[herd.members[index].species])
    }
}

/// How much of a seal is to be seen where the sea is `depth` metres over its ground: it goes under in the shallows.
fn above_water(habitat: &Habitat, at: Point, sky: Sky) -> f32 {
    let depth = habitat.covered(at.0, at.1) - sky.fall as f32;
    1.0 - ((depth - 0.1) / 0.4).clamp(0.0, 1.0)
}

/// What a herd that reacts has round it at a tick.
struct Sees<'a> {
    around: &'a Around,
    country: &'a Country<'a>,
    foulness: f32,
}

impl Reacting {
    /// Whether any of it has to be stepped.
    fn moves(&self) -> bool {
        self.members
            .iter()
            .flatten()
            .any(|actor| actor.rests.is_none())
    }

    fn places(&self, herd: &Herd, time: f64) -> Vec<Point> {
        self.members
            .iter()
            .enumerate()
            .map(|(index, actor)| match actor {
                Some(actor) => actor.body.at,
                None => {
                    let state = behaviour::state(herd, index, time);
                    (state.east, state.north)
                }
            })
            .collect()
    }

    /// Takes an animal out of its life.
    fn take(&mut self, herd: &Herd, index: usize, tick: i64, mood: Mood, sky: Sky) -> &mut Actor {
        self.members[index].get_or_insert_with(|| {
            let time = tick as f64 * TICK;
            let state = behaviour::state(herd, index, time);
            let body = Body::of(&behaviour::state(herd, index, time - TICK), &state);
            let seen = behaviour::presence(herd, &state, sky);
            Actor {
                body,
                temper: temper(herd, index),
                mood,
                since: tick,
                shows: [state; 2],
                seen: [seen; 2],
                born: tick,
                goes: None,
                flight: None,
                joins: None,
                rests: None,
                joined: false,
                lost: 0,
            }
        })
    }

    /// The herd goes to its shelter, or is `settled` there already.
    fn take_shelter(&mut self, herd: &Herd, tick: i64, around: &Around, settled: bool) {
        let time = tick as f64 * TICK;
        let habitat = herd.habitat.as_ref().expect("a herd that reacts has one");
        let species = ALL[herd.members[0].species];
        let ground = if herd.swimmers() {
            SWIM
        } else {
            ground_of(species)
        };
        // one in the air sits it out where it comes down
        let mut places = self.places(herd, time);
        for (place, actor) in places.iter_mut().zip(&self.members) {
            if let Some(flight) = actor.as_ref().and_then(|actor| actor.flight.as_ref()) {
                *place = flight.lands();
            }
        }
        let slots = foul::shelter(
            habitat,
            species,
            ground,
            &places,
            &around.weather,
            |at| afloat(herd, species, at),
            &mut Random(mix(herd.seed ^ 0x5E17)),
        );
        let Some(slots) = slots else { return };
        for (index, slot) in slots.iter().enumerate() {
            let free = self.members[index].is_none();
            let actor = self.take(herd, index, tick, Mood::Returning, around.sky);
            actor.joins = None;
            if settled && free {
                actor.body = Body::settled(slot.at, slot.heading, slot.clip);
                let at = wet(herd, species, slot.at);
                actor.shows = [actor.body.rests(&herd.members[index], at, time); 2];
                actor.mood = Mood::Sheltering;
                actor.rests = Some(tick - 1);
                actor.born = tick - 1;
            }
        }
        self.shelter = Some(slots);
        self.measure(herd);
    }

    fn leave_shelter(&mut self, tick: i64) {
        self.shelter = None;
        for (index, actor) in self.members.iter_mut().enumerate() {
            if let Some(actor) = actor.as_mut() {
                actor.joins = None;
                if actor.mood == Mood::Sheltering {
                    // one after another
                    actor.turn_to_mood(Mood::Watching, tick - (index as i64 * 7) % 40);
                }
            }
        }
    }

    fn measure(&mut self, herd: &Herd) {
        self.reach = self
            .members
            .iter()
            .flatten()
            .map(|actor| {
                let height = actor.flight.as_ref().map_or(0.0, Flight::height);
                apart(actor.body.at, herd.origin).hypot(height) as f32 + 1.0
            })
            .fold(herd.reach, f32::max);
    }

    fn step(&mut self, herd: &Herd, tick: i64, sees: &Sees, searches: &mut usize) {
        let time = tick as f64 * TICK;
        for member in &mut self.members {
            if member.as_ref().is_some_and(|actor| actor.joined) {
                *member = None;
            }
        }
        let places = self.places(herd, time);
        self.decide(herd, tick, &places, sees);
        for index in 0..self.members.len() {
            self.move_on(herd, index, tick, &places, sees, searches);
        }
        self.measure(herd);
    }

    /// What each does from this tick.
    fn decide(&mut self, herd: &Herd, tick: i64, places: &[Point], sees: &Sees) {
        let around = sees.around;
        let time = tick as f64 * TICK;
        let (mut off, mut looks) = (None, None);
        for (index, &at) in places.iter().enumerate() {
            let walker = around.person.map(|person| person.seen_from(at));
            let Some(actor) = self.members[index].as_mut() else {
                let Some(walker) = walker else { continue };
                let temper = temper(herd, index);
                if wary::next(&temper, Mood::Calm, 0.0, Some(&walker), true, 0.0) == Mood::Alert {
                    let species = ALL[herd.members[index].species];
                    let state = behaviour::state(herd, index, time);
                    // one that is not to be seen is not there
                    if behaviour::presence(herd, &state, around.sky) > 0.95
                        && foul::out(species, sees.foulness) > 0.5
                    {
                        self.take(herd, index, tick, Mood::Alert, around.sky);
                    }
                }
                continue;
            };
            if actor.flight.is_some() {
                continue;
            }
            if actor.goes.as_ref().is_some_and(|(when, _)| tick >= *when) {
                let (_, to) = actor.goes.take().expect("just looked at");
                match to {
                    Goes::Along(way) => {
                        actor.body.way = way;
                        actor.turn_to_mood(Mood::Fleeing, tick);
                    }
                    Goes::Up(flight) => {
                        actor.body.way.clear();
                        actor.flight = Some(*flight);
                        actor.turn_to_mood(Mood::Flying, tick);
                    }
                }
                actor.since = tick;
                continue;
            }
            let since = ((tick - actor.since) as f64 * TICK) as f32;
            let there = actor.body.way.is_empty();
            let home = match (&self.shelter, around.person) {
                (_, None) => f32::MAX,
                (Some(slots), Some(person)) => apart(person.at, slots[index].at) as f32,
                // its life now is near where its life will be when it gets there
                (None, Some(person)) if actor.mood == Mood::Watching => {
                    let life = behaviour::state(herd, index, time);
                    apart(person.at, (life.east, life.north)) as f32
                }
                _ => f32::MAX,
            };
            let mood = wary::next(
                &actor.temper,
                actor.mood,
                since,
                walker.as_ref(),
                there,
                home,
            );
            if mood == actor.mood {
                // one that had to get off on foot looks for a way up as it goes
                if mood == Mood::Fleeing && actor.goes.is_none() {
                    looks = looks.or(Some(index));
                }
                continue;
            }
            match mood {
                Mood::Fleeing if actor.goes.is_none() => off = off.or(Some(index)),
                Mood::Fleeing => {}
                Mood::Edging => {
                    let person = around.person.expect("it walks off from somebody");
                    let to = Self::away(
                        herd,
                        index,
                        &places[index..=index],
                        places,
                        None,
                        person,
                        4.0,
                        tick,
                    );
                    match to {
                        Some(to) => {
                            actor.body.way = to;
                            actor.turn_to_mood(mood, tick);
                        }
                        // nowhere to: it looks on
                        None => actor.since = tick,
                    }
                }
                mood => {
                    actor.joins = None;
                    actor.turn_to_mood(mood, tick);
                }
            }
        }
        if let (Some(first), Some(person)) = (off, around.person) {
            if !self.takes_wing(herd, first, tick, places, sees) {
                self.flee(herd, first, tick, places, person, around.sky);
            }
        } else if let Some(index) = looks {
            self.takes_wing(herd, index, tick, places, sees);
        }
    }

    /// Birds that fly get away through the air, `first` and a moment later the others, each if there is a clear way
    /// and the weather is not foul. Whether the first does.
    fn takes_wing(
        &mut self,
        herd: &Herd,
        first: usize,
        tick: i64,
        places: &[Point],
        sees: &Sees,
    ) -> bool {
        let species = ALL[herd.members[first].species];
        if tick < self.no_way
            || species.flies.is_none()
            || sees.foulness >= foul::CLEARS_AT
            || self.shelter.is_some()
        {
            return false;
        }
        let others = (0..places.len()).filter(|&index| index != first && species.wary.together);
        // one that walks stands a little further on when it goes
        let stand = |(actor, at): (&Option<Actor>, &Point)| {
            actor
                .as_ref()
                .map_or(*at, |actor| actor.body.stops_at(species))
        };
        let places: Vec<Point> = self.members.iter().zip(places).map(stand).collect();
        let mut gone = 0;
        for index in std::iter::once(first).chain(others) {
            if self.is_up(index) {
                continue;
            }
            let aloft: Vec<&Flight> = self
                .members
                .iter()
                .flatten()
                .filter_map(|actor| match &actor.goes {
                    Some((_, Goes::Up(flight))) => Some(&**flight),
                    _ => actor.flight.as_ref(),
                })
                .collect();
            let flight = wing::flight(herd, index, &places, &aloft, sees.around, sees.country);
            let Some(flight) = flight else {
                self.no_way = tick + LOOKS_AGAIN;
                if index == first {
                    return false;
                }
                continue;
            };
            let actor = self.take(herd, index, tick, Mood::Alert, sees.around.sky);
            actor.joins = None;
            if actor.mood != Mood::Alert {
                actor.turn_to_mood(Mood::Alert, tick);
                actor.body.way.clear();
            }
            let lag = gone as f64 * AFTER_THE_FIRST;
            actor.goes = Some((tick + 1 + (lag / TICK) as i64, Goes::Up(Box::new(flight))));
            gone += 1;
        }
        true
    }

    /// The flights of those of the herd that have taken wing or are about to.
    fn in_the_air(&self) -> Vec<&Flight> {
        let actors = self.members.iter().flatten();
        actors.filter_map(|actor| actor.flight.as_ref()).collect()
    }

    /// Whether one of the herd is in the air, or about to be.
    fn is_up(&self, index: usize) -> bool {
        self.members[index].as_ref().is_some_and(|actor| {
            actor.flight.is_some() || matches!(actor.goes, Some((_, Goes::Up(_))))
        })
    }

    /// Where some of a herd's animals can go from a person.
    #[allow(clippy::too_many_arguments)]
    fn away(
        herd: &Herd,
        index: usize,
        of: &[Point],
        places: &[Point],
        near: Option<Point>,
        person: Person,
        far: f32,
        tick: i64,
    ) -> Option<Vec<Point>> {
        let species = ALL[herd.members[index].species];
        let habitat = herd.habitat.as_ref()?;
        let others: Vec<Point> = if of.len() > 1 {
            Vec::new()
        } else {
            places
                .iter()
                .copied()
                .filter(|&other| other != of[0] && apart(other, person.at) > 1.0)
                .collect()
        };
        let (over, cover) = match herd.at_home_on_water() {
            // on the water it stays there, and ashore that is where it goes
            true if afloat(herd, species, of[0]) => (SWIM, species.wary.cover),
            true => (over(herd, species), SWIM),
            false => (over(herd, species), species.wary.cover),
        };
        let covered = |at: Point| {
            if habitat.at(at.0, at.1, cover) {
                1.0
            } else {
                0.0
            }
        };
        flight::escape(
            &flight::Ground {
                habitat,
                over,
                cover: &covered,
                others: &others,
                room: 0.55 + 0.05 * species.wary.speed,
                near,
            },
            of,
            person.at,
            far,
            &mut Random(mix(herd.seed ^ tick as u64 ^ (index as u64) << 40)),
        )
    }

    /// Birds ashore that swim go to the water they know, each its own way to its own place, one after another;
    /// one that has no way there stays on its guard. Whether the first of them can.
    fn swims_off(
        &mut self,
        herd: &Herd,
        first: usize,
        tick: i64,
        places: &[Point],
        person: Person,
        sky: Sky,
    ) -> bool {
        let species = ALL[herd.members[first].species];
        let on_the_water = |at: Point| afloat(herd, species, at);
        let Some(water) = herd.stations.iter().find(|station| station.water) else {
            return false;
        };
        if herd.swimmers() || on_the_water(places[first]) {
            return false;
        }
        let Some(habitat) = herd.habitat.as_ref() else {
            return false;
        };
        let way = |index: usize| {
            let home = herd.members[index].home;
            let to = (
                herd.origin.0 + water.shift.0 + home.0,
                herd.origin.1 + water.shift.1 + home.1,
            );
            (apart(to, person.at) > apart(places[index], person.at))
                .then(|| flight::way(habitat, over(herd, species), places[index], to))
                .flatten()
                .filter(|way| flight::keeps_off(way, places[index], person.at))
        };
        let Some(leads) = way(first) else {
            return false;
        };
        let mut leads = Some(leads);
        // the nearest to the first go after it first
        let mut order: Vec<usize> = (0..places.len()).collect();
        order.sort_by(|&one, &other| {
            let far = |index: usize| apart(places[index], places[first]);
            far(one).total_cmp(&far(other))
        });
        for (rank, index) in order.into_iter().enumerate() {
            let to = if index == first {
                leads.take()
            } else {
                way(index)
            };
            let actor = self.take(herd, index, tick, Mood::Alert, sky);
            if actor.mood != Mood::Fleeing {
                actor.joins = None;
                actor.turn_to_mood(Mood::Alert, tick);
                actor.body.way.clear();
                actor.goes = to.map(|to| (tick + 1 + rank as i64 * 2, Goes::Along(to)));
            }
        }
        true
    }

    /// The way of one of a group to where the first of it goes, round what is between, if it does not lead past the
    /// person.
    fn after(
        herd: &Herd,
        index: usize,
        first: usize,
        places: &[Point],
        lead: Point,
        person: Person,
    ) -> Option<Vec<Point>> {
        let habitat = herd.habitat.as_ref()?;
        let over = over(herd, ALL[herd.members[index].species]);
        let from = places[index];
        [1.0, 0.5].into_iter().find_map(|share| {
            let to = (
                lead.0 + (from.0 - places[first].0) * share,
                lead.1 + (from.1 - places[first].1) * share,
            );
            habitat
                .clear(to.0, to.1, 0.4, over)
                .then(|| flight::way(habitat, over, from, to))
                .flatten()
                .filter(|way| flight::keeps_off(way, from, person.at))
        })
    }

    /// `first` is off: the others of a herd that keeps together too, a moment later, those in front before those
    /// behind them.
    fn flee(
        &mut self,
        herd: &Herd,
        first: usize,
        tick: i64,
        places: &[Point],
        person: Person,
        sky: Sky,
    ) {
        let wary = &ALL[herd.members[first].species].wary;
        if self.swims_off(herd, first, tick, places, person, sky) {
            return;
        }
        let together = (wary.together && places.len() > 1)
            .then(|| Self::away(herd, first, places, places, None, person, wary.far, tick))
            .flatten();
        let Some(ends) = together else {
            // each its own way, those of a group where the first goes
            let mut leads = None;
            let others = (0..places.len()).filter(|&index| index != first && wary.together);
            for index in std::iter::once(first).chain(others) {
                if self.is_up(index) {
                    continue;
                }
                let walker = person.seen_from(places[index]);
                let temper = temper(herd, index);
                if !wary.together && walker.distance > temper.alert_to(&walker) {
                    continue;
                }
                let own = &places[index..=index];
                let mut to = Self::away(herd, index, own, places, leads, person, wary.far, tick);
                if let Some(lead) = leads {
                    if to
                        .as_ref()
                        .is_none_or(|to| apart(to[0], lead) > KEEPS_WITHIN)
                    {
                        to = Self::after(herd, index, first, places, lead, person).or(to);
                    }
                }
                leads = leads.or(to.as_ref().and_then(|to| to.last().copied()));
                let actor = self.take(herd, index, tick, Mood::Alert, sky);
                match to {
                    Some(to) => {
                        actor.goes =
                            Some((tick + 1 + i64::from(index != first) * 4, Goes::Along(to)));
                    }
                    None => actor.since = tick,
                }
            }
            return;
        };
        let way = (
            ends[first].0 - places[first].0,
            ends[first].1 - places[first].1,
        );
        let ahead = |at: Point| at.0 * way.0 + at.1 * way.1;
        let up: Vec<bool> = (0..places.len()).map(|index| self.is_up(index)).collect();
        for index in (0..places.len()).filter(|&index| !up[index]) {
            let before = places
                .iter()
                .filter(|&&other| ahead(other) > ahead(places[index]))
                .count();
            let rank = before as f64 / places.len() as f64;
            let quickness = unit(herd.members[index].seed, 25);
            let lag = if index == first {
                0.0
            } else {
                0.2 + 0.7 * rank + 0.3 * quickness
            };
            let actor = self.take(herd, index, tick, Mood::Alert, sky);
            actor.joins = None;
            if matches!(actor.mood, Mood::Sheltering | Mood::Returning) {
                actor.turn_to_mood(Mood::Alert, tick);
                actor.body.way.clear();
            }
            actor.goes = Some((
                tick + 1 + (lag / TICK) as i64,
                Goes::Along(vec![ends[index]]),
            ));
        }
    }

    /// One animal moves for a tick.
    fn move_on(
        &mut self,
        herd: &Herd,
        index: usize,
        tick: i64,
        places: &[Point],
        sees: &Sees,
        searches: &mut usize,
    ) {
        let around = sees.around;
        let slot = self.shelter.as_ref().map(|slots| slots[index]);
        let Some(actor) = self.members[index].as_mut() else {
            return;
        };
        if actor.born == tick || actor.rests.is_some() && actor.mood == Mood::Sheltering {
            return;
        }
        let time = tick as f64 * TICK;
        let member = &herd.members[index];
        let species = ALL[member.species];
        let gone = |up: &mut Flight| actor.mood == Mood::Flying && up.faces().is_none();
        if let Some(mut flight) = actor.flight.take_if(gone) {
            let place = flight.lands();
            let flees_from = around.person.map_or(0.0, |person| {
                actor.temper.flees_from(&person.seen_from(place))
            });
            let foul = sees.foulness >= foul::CLEARS_AT;
            let (now, down) = flight.on(TICK, &self.in_the_air(), |later| {
                wing::may_land(around, foul, place, later, flees_from)
            });
            let actor = self.members[index].as_mut().expect("it was there");
            let carried = Drive::Carried {
                at: (now.feet[0], now.feet[1]),
                heading: now.flying.heading as f32,
            };
            let footing = Footing {
                water: false,
                may_be: &|_| true,
            };
            actor.body.step(species, member, carried, &footing, time);
            actor.shows = [actor.shows[1], actor.body.state(0.0)];
            actor.seen = [actor.seen[1], now.standing as f32];
            if down {
                actor.turn_to_mood(Mood::Watching, tick);
            } else {
                actor.flight = Some(flight);
            }
            return;
        }
        let water = afloat(herd, species, actor.body.at);
        let stands = |clip: Clip| if water { Clip::Float } else { clip };
        let to_person = around.person.map(|person| {
            let at = actor.body.at;
            (person.at.1 - at.1).atan2(person.at.0 - at.0) as f32
        });
        let walks = if water {
            species.swim_speed
        } else {
            species.walk_speed
        };
        let drive = match actor.mood {
            Mood::Calm | Mood::Alert => Drive::Hold {
                // one that lies looks up first
                clip: if actor.body.clip() == Clip::Lie {
                    Clip::Lie
                } else {
                    stands(species.wary.alarm)
                },
                face: None,
                looks: to_person,
            },
            Mood::Edging => Drive::Go(walks),
            Mood::Fleeing => Drive::Go(if water {
                species.wary.speed.min(species.swim_speed * PADDLES_OFF)
            } else {
                species.wary.speed
            }),
            Mood::Flying => Drive::Hold {
                clip: species.wary.alarm,
                face: actor.flight.as_ref().and_then(Flight::faces),
                looks: None,
            },
            Mood::Watching => Drive::Hold {
                clip: stands(species.wary.alarm),
                face: to_person.and_then(|way| {
                    let by = turned(actor.body.heading, way);
                    // side on, so that it can see and be off again
                    (by.abs() > LOOKS_BACK).then(|| way - by.signum() * 1.2)
                }),
                looks: to_person,
            },
            Mood::Returning | Mood::Sheltering => match slot {
                Some(slot) if apart(actor.body.at, slot.at) < 0.4 => {
                    actor.body.way.clear();
                    Drive::Hold {
                        clip: slot.clip,
                        face: Some(slot.heading),
                        looks: None,
                    }
                }
                _ => {
                    let to_life = slot.is_none();
                    let arrived = actor
                        .joins
                        .filter(|(_, then)| to_life && apart(actor.body.at, place(then)) < 0.4);
                    match arrived {
                        Some((when, then)) => {
                            actor.body.way.clear();
                            let life = behaviour::state(herd, index, time);
                            let moved = apart(place(&life), place(&then)) > 0.05;
                            if time >= when && moved {
                                // too late: its life has gone on without it
                                actor.joins = None;
                            }
                            if time >= when && !moved {
                                Drive::Join(life)
                            } else {
                                Drive::Hold {
                                    clip: then.clip,
                                    face: Some(then.heading),
                                    looks: None,
                                }
                            }
                        }
                        None if actor.body.way.is_empty() => {
                            if *searches > 0 {
                                *searches -= 1;
                                Self::find_way(herd, index, actor, slot, time, tick);
                            }
                            if actor.body.way.is_empty() {
                                Drive::Hold {
                                    clip: stands(Clip::Stand),
                                    face: None,
                                    looks: None,
                                }
                            } else {
                                Drive::Go(walks)
                            }
                        }
                        None => Drive::Go(walks),
                    }
                }
            },
        };
        let habitat = herd.habitat.as_ref().expect("a herd that reacts has one");
        let over = over(herd, species);
        let may_be = |at: Point| habitat.at(at.0, at.1, over);
        let drive = match drive {
            Drive::Go(top) => {
                let mut top = top;
                let (east, north) = (
                    f64::from(actor.body.heading.cos()),
                    f64::from(actor.body.heading.sin()),
                );
                let room = f64::from(species.length + actor.body.speed * 0.35);
                for (other, &at) in places.iter().enumerate() {
                    let to = (at.0 - actor.body.at.0, at.1 - actor.body.at.1);
                    let ahead = to.0 * east + to.1 * north;
                    let aside = (to.1 * east - to.0 * north).abs();
                    // behind one that is slower it goes as slowly, but never stands and waits for it
                    if other != index
                        && ahead > 0.1
                        && ahead < room
                        && aside < f64::from(species.shadow[1]) * 2.2
                    {
                        top = top.min((walks * 0.5).max(top * (ahead / room) as f32 * 0.8));
                    }
                    let far = to.0.hypot(to.1);
                    if other != index && far < f64::from(species.shadow[1]) * 2.4 {
                        let left = to.1 * east - to.0 * north > 0.0;
                        let side = f64::from(walks) * 0.4 * TICK * if left { -1.0 } else { 1.0 };
                        let by = (-north * side, east * side);
                        if may_be((actor.body.at.0 + by.0, actor.body.at.1 + by.1)) {
                            actor.body.aside(by);
                        }
                    }
                }
                Drive::Go(top)
            }
            drive => drive,
        };
        let joining = matches!(drive, Drive::Join(_));
        let turning = actor.mood == Mood::Flying;
        let done = actor.body.step(
            species,
            member,
            drive,
            &Footing {
                water,
                may_be: &may_be,
            },
            time,
        );
        actor.joined = joining && done;
        if let Some(mut flight) = actor.flight.take_if(|_| turning && done) {
            let waited = tick - actor.since;
            let at = actor.body.at;
            let clear = flight.goes(at, &self.in_the_air());
            let actor = self.members[index].as_mut().expect("it was there");
            if clear || waited < LETS_GO_FIRST {
                actor.flight = Some(flight);
            } else {
                // its way does not come clear: it looks for another
                actor.turn_to_mood(Mood::Alert, tick);
            }
            return;
        }
        if let Some(slot) = slot {
            if actor.mood == Mood::Returning
                && done
                && apart(actor.body.at, slot.at) < 0.4
                && actor.body.at_rest()
                && actor.body.clip() == slot.clip
            {
                actor.turn_to_mood(Mood::Sheltering, tick);
                actor.rests = Some(tick);
            }
        }
        actor.shows = [
            actor.shows[1],
            actor.body.state(wet(herd, species, actor.body.at)),
        ];
        let shown = if ground_of(species) == HAUL {
            above_water(habitat, actor.body.at, around.sky)
        } else {
            1.0
        };
        let by_day = behaviour::out_at(herd, around.sky);
        let seen = actor.seen[1];
        let wanted = shown * by_day;
        actor.seen = [seen, seen + (wanted - seen).clamp(-0.12, 0.12)];
        // gone, and so is its life: covered by the tide
        if actor.seen == [0.0; 2] && ground_of(species) == HAUL {
            let life = behaviour::state(herd, index, time);
            actor.joined |= behaviour::presence(herd, &life, around.sky) == 0.0;
        }
    }

    /// Looks for the way back: to the shelter, or to where its life will be, staying a while, when it gets there.
    fn find_way(
        herd: &Herd,
        index: usize,
        actor: &mut Actor,
        slot: Option<Slot>,
        time: f64,
        tick: i64,
    ) {
        let species = ALL[herd.members[index].species];
        let habitat = herd.habitat.as_ref().expect("a herd that reacts has one");
        let life = |at: f64| behaviour::state(herd, index, at);
        let to = slot.map_or_else(
            || {
                let far = apart(actor.body.at, place(&life(time)));
                let takes =
                    far / f64::from(species.walk_speed.max(species.swim_speed)) * 1.15 + 2.0;
                let found = (0..90).map(f64::from).find_map(|later| {
                    let when = time + takes + later;
                    let state = life(when);
                    let still = !matches!(
                        state.clip,
                        Clip::Walk | Clip::GrazeWalk | Clip::LieDown | Clip::Swim
                    ) && [0.5, 0.75, 1.0].iter().all(|share| {
                        let then = life(when + STAYS * share);
                        place(&then) == place(&state)
                            && then.heading == state.heading
                            && then.clip == state.clip
                    });
                    still.then_some((when, state))
                });
                let (when, then) = found.unwrap_or_else(|| (time + takes, life(time + takes)));
                actor.joins = Some((when, then));
                place(&then)
            },
            |slot| slot.at,
        );
        if apart(actor.body.at, to) < 0.4 {
            return;
        }
        match flight::way(habitat, over(herd, species), actor.body.at, to) {
            Some(way) => {
                actor.body.way = way;
                actor.lost = 0;
            }
            None => {
                actor.lost += 1;
                actor.joins = None;
                actor.turn_to_mood(Mood::Watching, tick);
            }
        }
    }
}
