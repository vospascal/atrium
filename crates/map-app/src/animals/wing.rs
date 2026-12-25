//! How a bird that a walker puts up gets away through the air: where it may come down again, and its flight there
//! (`crate::birds::Outing`), which is planned before it goes. A bird in the air is still its herd's and its chunk's:
//! only where it is drawn and heard is elsewhere, and it comes down on its own ground. Pure.

use super::flight::{self, apart, Point};
use super::habitat::MEADOW;
use super::herds::Herd;
use super::reactions::{Around, Person};
use super::species::{Species, ALL};
use crate::birds::{Moment, Outing, Wish};

/// The land as one that flies over it needs it, chunk after chunk.
#[derive(Clone, Copy)]
pub struct Country<'a> {
    /// How high the ground is, in the map's metres.
    pub ground: &'a dyn Fn(f64, f64) -> f64,
    /// How high over the ground what stands there reaches: nothing, a tree, a lighthouse (`Habitat::top`).
    pub stands: &'a dyn Fn(f64, f64) -> f64,
}

/// How far round its herd's middle a bird comes down, in metres, and how many places are tried.
const COMES_DOWN_WITHIN: [f64; 5] = [0.0, 5.0, 10.0, 15.0, 20.0];
const PLACES: usize = 5;
/// How much room it has round it where it comes to stand, and how far from another of its herd, in metres.
const ROOM: f32 = 1.5;
const FROM_ANOTHER: f64 = 5.0;
/// How near two birds in the air come, in metres, and how far ahead of a second one's plan the first is once that is
/// off, about, in seconds: it is looked at again when it is (`Flight::goes`).
const WINGS_APART: f64 = 3.5;
const AHEAD: [f64; 2] = [0.5, 1.3];
/// How far ahead it looks whether it passes another, in seconds: a round and the way down; and the speed at which two
/// come together at the most, in metres a second.
const LOOKS_AHEAD: f64 = 80.0;
const CLOSE_AT: f64 = 40.0;
/// How much longer the second of a pair climbs, in seconds: it goes round over the first.
const HIGHER: f64 = 3.0;
/// How long it takes to come to its plan, in seconds: as long as it runs, about.
const COMES_TO_IT: f64 = 1.3;
/// How near a walker may be to the place for one that has to come down, in foul weather, in metres (by eye).
const HAS_TO: f64 = 15.0;

/// An animal in the air.
#[derive(Debug)]
pub struct Flight {
    outing: Outing,
    /// How long it has been gone, in seconds; none while it still comes round to the way it runs off.
    into: Option<f64>,
    /// How often it has gone round once more because it could not come down.
    rounds: u32,
    /// How far from where its plan begins it stood as it went, east and north: it comes to its plan as it runs.
    off: Point,
}

impl Flight {
    pub fn new(outing: Outing) -> Flight {
        Flight {
            outing,
            into: None,
            rounds: 0,
            off: (0.0, 0.0),
        }
    }

    /// The way it is to face before it goes.
    pub fn faces(&self) -> Option<f32> {
        self.into.is_none().then(|| self.outing.leaves_on() as f32)
    }

    /// It is off from where it stands, if its way is clear of the others that are.
    pub fn goes(&mut self, at: Point, others: &[&Flight]) -> bool {
        let clear = self.passes(0.0, 0, others) > WINGS_APART;
        let [east, north, _] = self.outing.leaves();
        self.off = (at.0 - east, at.1 - north);
        self.into = clear.then_some(0.0);
        clear
    }

    pub fn lands(&self) -> Point {
        let [east, north, _] = self.outing.lands();
        (east, north)
    }

    /// It flies on for a tick. `may_land` says, when it is time to, whether it may come down so many seconds on; if not,
    /// or if that leads it through `others` in the air, it goes round once more. Where it is now, and whether it is
    /// down.
    pub fn on(
        &mut self,
        tick: f64,
        others: &[&Flight],
        may_land: impl Fn(f64) -> bool,
    ) -> (Moment, bool) {
        let before = self.into.unwrap_or(0.0);
        let into = before + tick;
        let asks_at = self.outing.asks_at(self.rounds);
        let comes_down_in = self.outing.comes_down_in();
        if before < asks_at && into >= asks_at {
            let [down, round] = [0, 1].map(|more| self.passes(into, self.rounds + more, others));
            let waits = if down.min(round) < WINGS_APART {
                round > down
            } else {
                !may_land(comes_down_in)
            };
            self.rounds += u32::from(waits);
        }
        self.into = Some(into);
        let ends = self.outing.asks_at(self.rounds) + comes_down_in;
        (self.moment(into), into >= ends)
    }

    /// Where it is `ago` seconds before the last tick, and how long it has been gone then.
    pub fn at(&self, ago: f64) -> Option<(f64, Moment)> {
        let into = (self.into? - ago).max(0.0);
        Some((into, self.moment(into)))
    }

    fn moment(&self, into: f64) -> Moment {
        let mut now = self.outing.at(into, self.rounds);
        let left = (1.0 - into / COMES_TO_IT).max(0.0);
        for (axis, off) in [self.off.0, self.off.1].into_iter().enumerate() {
            now.feet[axis] += off * left;
            now.flying.at[axis] += off * left;
        }
        now
    }

    /// How high it is over where it comes down, in metres.
    pub fn height(&self) -> f64 {
        self.at(0.0)
            .map_or(0.0, |(_, now)| now.feet[2] - self.outing.lands()[2])
            .max(0.0)
    }

    pub fn doing(&self) -> &'static str {
        let Some(into) = self.into else {
            return "getting away";
        };
        match (
            self.outing.flies(into, self.rounds),
            into < self.outing.asks_at(0),
        ) {
            (true, _) => "in the air",
            (false, true) => "taking off",
            (false, false) => "landing",
        }
    }

    /// How near it passes any of `others` from `into` on if it goes round `rounds` times, in metres.
    fn passes(&self, into: f64, rounds: u32, others: &[&Flight]) -> f64 {
        let mut nearest = f64::MAX;
        for (other, begun) in others.iter().filter_map(|other| Some((other, other.into?))) {
            let mut on = 0.0;
            while on < LOOKS_AHEAD {
                // on by no more than brings them together
                let mut next = 0.4;
                let both_fly = self.outing.flies(into + on, rounds)
                    && other.outing.flies(begun + on, other.rounds);
                if both_fly {
                    let [a, b] = [
                        self.outing.at(into + on, rounds).feet,
                        other.outing.at(begun + on, other.rounds).feet,
                    ];
                    let apart = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
                    nearest = nearest.min(apart);
                    next = ((apart - WINGS_APART) / CLOSE_AT).max(0.05);
                }
                on += next;
            }
        }
        nearest
    }

    /// Whether it leaves room at a place for one that is `into` seconds into a flight it began about when this one did.
    fn leaves_room(&self, into: f64, at: [f64; 3]) -> bool {
        let begun = self.into.unwrap_or(0.0);
        AHEAD.iter().all(|off| {
            let now = self.outing.at(begun + into + off, self.rounds).feet;
            let apart = (now[0] - at[0]).hypot(now[1] - at[1]).hypot(now[2] - at[2]);
            apart > WINGS_APART
        })
    }
}

/// How near a person is to a place now or will be in `later` seconds.
fn nearest(person: &Person, place: Point, later: f64) -> f64 {
    let then = (
        person.at.0 + person.goes.0 * later,
        person.at.1 + person.goes.1 * later,
    );
    apart(person.at, place).min(apart(then, place))
}

/// Whether a bird may come down on a place `later` seconds from now: not where a person puts it up again, whom it lets
/// come `flees_from` near.
pub fn may_land(around: &Around, foul: bool, place: Point, later: f64, flees_from: f32) -> bool {
    around.person.is_none_or(|person| {
        let least = if foul {
            HAS_TO
        } else {
            f64::from(flees_from) * 1.2
        };
        nearest(&person, place, later) > least
    })
}

/// The flight of an animal of a herd from a walker, if its kind flies, the way is clear and there is a place to come
/// down on: on its own ground, away from where the others stand (`places`) and come down (`aloft`).
pub fn flight(
    herd: &Herd,
    index: usize,
    places: &[Point],
    aloft: &[&Flight],
    around: &Around,
    country: &Country,
) -> Option<Flight> {
    let species: &Species = ALL[herd.members[index].species];
    let flies = species.flies?;
    let habitat = herd.habitat.as_ref()?;
    let from = places[index];
    let up = |at: Point| [at.0, at.1, (country.ground)(at.0, at.1)];
    let over = species.wary.over;
    let taken: Vec<Point> = places
        .iter()
        .enumerate()
        .filter(|(other, _)| *other != index)
        .map(|(_, at)| *at)
        .chain(aloft.iter().map(|flight| flight.lands()))
        .collect();
    let mut lands: Vec<[f64; 3]> = Vec::new();
    for far in COMES_DOWN_WITHIN {
        let round = if far == 0.0 { 1 } else { 6 };
        for part in 0..round {
            let way = f64::from(part) / f64::from(round) * std::f64::consts::TAU + far;
            let at = (
                herd.origin.0 + far * way.cos(),
                herd.origin.1 + far * way.sin(),
            );
            if lands.len() < PLACES
                && habitat.clear(at.0, at.1, ROOM, MEADOW)
                && taken.iter().all(|other| apart(*other, at) > FROM_ANOTHER)
                // it walks back into its life from there: the middle may lie across a ditch from it
                && flight::way(habitat, over, at, from).is_some()
            {
                lands.push(up(at));
            }
        }
    }
    let weather = &around.weather;
    let wind = f64::from(weather.wind);
    let blows = f64::from(weather.blows);
    Outing::plan(
        flies,
        &Wish {
            from: up(from),
            places: &lands,
            wind: [wind * blows.cos(), wind * blows.sin()],
            person: around.person.map(|person| [person.at.0, person.at.1]),
            size: f64::from(herd.members[index].size),
            higher: HIGHER * aloft.len() as f64,
            firm: &|[east, north]| habitat.at(east, north, over),
            over: &|[east, north]| [(country.ground)(east, north), (country.stands)(east, north)],
            free: &|into, at| aloft.iter().all(|other| other.leaves_room(into, at)),
        },
    )
    .map(Flight::new)
}
