//! A flight from the ground and back: a bird that stands on the map as an animal (`crate::animals`) and is put up
//! runs, lifts off into the wind, climbs out, goes round over its ground for as long as it is made to wait, glides
//! round to come in against the wind again, and lands running on a place it was given. The whole of it is planned
//! before the bird goes, so that it leaves only if there is a way that is clear of all that stands and a place to
//! come down on. Pure: a function of the wish, of what the ground says and of the time.
//!
//! The flight itself is a course of legs like the sky birds' (`course.rs`), but told over the ground, not through
//! the air: its straight legs are as much slower or faster as the wind along them is, and its circles stay where
//! they are, for this bird keeps over its ground where a bird of the sky drifts with its thermal. Which way it points is
//! the way it flies through the air: across the wind, partly into it (`Outing::turned_upwind`).

use std::f64::consts::{PI, TAU};

use super::course::{blended, Burst, Course, Leg, Start, BEAT_BLEND, SHORTEST_LEG, SPEED_RAMP};
use super::flight::{eased, Flying};
use super::Species;

/// How a species leaves the ground and comes back to it: metres, seconds, metres a second, at life size. README, "A
/// stork takes wing", says where each number is from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grounded {
    /// How high the middle of the bird is as it stands (`Run` in its model), and how far a running stride goes.
    pub stands: f64,
    pub stride: f64,
    /// How light its white is, as a share of the flying model's: the standing model's picture is a little darker.
    pub white: f64,
    /// How fast it runs at the most, and how fast it gets there and stops from it, a second.
    pub runs: f64,
    pub quickens: f64,
    /// The speeds through the air it lifts off, climbs out, comes in and touches down at.
    pub lifts_at: f64,
    pub climbs_at: f64,
    pub comes_in_at: f64,
    pub touches_at: f64,
    /// How fast it climbs on beating wings, then going round, and the most it sinks as it comes in.
    pub climbs: f64,
    pub climbs_round: f64,
    pub sinks: f64,
    /// Its circle: how fast and how wide.
    pub circles_at: f64,
    pub radius: f64,
}

/// What a flight is wanted for. Places are metres east, north and up, of the bird's feet.
pub struct Wish<'a> {
    pub from: [f64; 3],
    /// Where it may come to stand again, the best first.
    pub places: &'a [[f64; 3]],
    /// How the air moves over the ground, metres a second east and north.
    pub wind: [f64; 2],
    /// Whom it flees.
    pub person: Option<[f64; 2]>,
    /// How many times its species' size it is.
    pub size: f64,
    /// For how many seconds longer than need be it climbs out: a second bird goes round above the first.
    pub higher: f64,
    /// Whether it may run over a place.
    pub firm: &'a dyn Fn([f64; 2]) -> bool,
    /// How high the ground is at a place, and how high what stands there is over it.
    pub over: &'a dyn Fn([f64; 2]) -> [f64; 2],
    /// Whether the air is free there so many seconds into the flight: another bird may be in it.
    pub free: &'a dyn Fn(f64, [f64; 3]) -> bool,
}

/// How a bird holds its legs, neck and wings on the ground and near it, each from 0 (as it flies) to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Afoot {
    /// Legs down, body up, neck raised (`Reach`).
    pub reaches: f64,
    /// Running, and how far through its stride it is (`Run`).
    pub runs: f64,
    pub stride: f64,
    /// Its wings against its body (`Fold`).
    pub folded: f64,
}

/// A moment of an outing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// The bird as it flies, as much of it seen as the flying model shows.
    pub flying: Flying,
    pub afoot: Afoot,
    /// How much of the standing model shows.
    pub standing: f64,
    /// Where its feet are, or would be if it stood where it is.
    pub feet: [f64; 3],
}

/// A run on the ground: from standing to `speed` over `lasts`, or from it to standing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Run {
    speed: f64,
    lasts: f64,
    /// Where it stands, and where it leaves the ground or touches it.
    stands: [f64; 3],
    airs: [f64; 3],
}

impl Run {
    /// How far it goes on the ground: it gains and loses its speed evenly.
    fn length(&self) -> f64 {
        self.speed * self.lasts / 2.0
    }
}

/// A flight from the ground and back.
#[derive(Debug, Clone, PartialEq)]
pub struct Outing {
    form: Grounded,
    size: f64,
    off: Run,
    on: Run,
    /// The headings it runs off and on by.
    headings: [f64; 2],
    course: Course,
    /// The legs of the course again, each at its speed through the air, and how the air moves over the ground.
    through_air: Vec<Leg>,
    wind: [f64; 2],
    /// What the course comes short of the place it lands on: made up for evenly over the flight, centimetres.
    short: [f64; 3],
    waits_at: f64,
    round: f64,
}

/// For how long it runs at least, off and on, in seconds: the change between its two models fits in it.
const RUNS_OFF: f64 = 1.3;
const RUNS_ON: f64 = 1.6;
/// The change from the standing model to the flying one, seconds into the run: the flying one comes in over the
/// standing one and then that goes, so there is never less than a whole bird. The wings are shut till it is done.
const COMES: [f64; 2] = [0.3, 0.5];
const GOES: [f64; 2] = [0.6, 0.8];
const OPENS: [f64; 2] = [0.65, 1.1];
/// From when it beats its wings.
const BEATS_FROM: f64 = 0.95;
/// And back, seconds after it touches down.
const STOPS_BEATING: f64 = 0.3;
const SHUTS: [f64; 2] = [0.45, 0.95];
const COMES_BACK: [f64; 2] = [1.0, 1.2];
const GOES_BACK: [f64; 2] = [1.3, 1.5];
/// How long it takes to draw up its legs and stretch its neck, and how long before it lands it lets them down.
const DRAWS_UP: [f64; 2] = [0.2, 2.2];
const LETS_DOWN: f64 = 3.2;
const FALLS_IN: f64 = 0.25;

/// How long and how fast it rises as it lifts off, and sinks as it flares, at life size.
const LIFTS: Leg = Leg {
    lasts: SHORTEST_LEG,
    turn: 0.0,
    speed: 0.0,
    climb: 0.9,
    spread: 0.0,
};
const FLARES: f64 = 0.4;
/// Which ways are looked for: how far off the wind it leaves and lands, to how many of the places, how finely its way
/// round is cut, how often more than need be it goes round on its way down, and which way round it comes in after how
/// many seconds of climbing straight out.
struct Search {
    leaves: f64,
    lands: f64,
    places: usize,
    rounds: u32,
    spirals: u32,
    ways: &'static [(f64, f64)],
}

/// The ways of open land first; if none is free those of a meadow between trees, a hundredth of the storks': up in a
/// spiral and down in one, further off the wind.
const SEARCHES: [Search; 2] = [
    Search {
        leaves: PI / 2.0,
        lands: PI / 3.0,
        places: 5,
        rounds: 12,
        spirals: 0,
        ways: &[(1.0, 4.0), (-1.0, 4.0)],
    },
    Search {
        leaves: PI * 0.7,
        lands: PI / 2.0,
        places: 3,
        rounds: 8,
        spirals: 1,
        ways: &[(1.0, 2.0), (-1.0, 2.0), (1.0, 7.0), (-1.0, 7.0)],
    },
];

/// How long after it lifts off it has come round into the wind, and before it touches down it begins to come back in
/// line with its run, in seconds (by eye).
const TURNS_INTO_WIND: f64 = 2.0;
/// The most of its speed through the air that goes into holding against a wind from the side.
const HOLDS_AGAINST: f64 = 0.95;

/// How long it goes round level where it may wait.
const LEVEL_FOR: f64 = 4.0;

/// How far clear of what stands it keeps, body and wing tips, and of open ground once it is well up, in metres.
const CLEAR: f64 = 1.5;
/// And its feet of a fence, a hedge or reeds, no higher than `HANGS_OVER`.
const CLEAR_OF_LOW: f64 = 0.4;
const TIPS_CLEAR: f64 = 0.7;
const OVER_GROUND: f64 = 1.5;
/// How much of `OVER_GROUND` it has for each metre from where it left the ground.
const RISES: f64 = 0.03;
/// How near a person it passes at the least while it is lower than `LOW`, in metres, or as a share of how near they
/// were.
const FROM_PERSON: f64 = 15.0;
const NO_NEARER: f64 = 0.6;
const LOW: f64 = 12.0;
/// How long it is known about where the person is, in seconds; whether it may come down is asked again up there.
const KNOWN_FOR: f64 = 12.0;

/// How often on its way it is looked at whether it is clear, in seconds.
const LOOKS_EVERY: f64 = 0.25;

/// How many ways are worked out to the metre before it gives up.
const TRIES: usize = 30;
/// How many metres two last straights may differ and still be blocked by the same thing.
const ALIKE: f64 = 25.0;
/// Under what stands this high it does not run: it has no room to open its wings.
const HANGS_OVER: f64 = 3.5;
/// The longest it glides straight, in seconds, in all.
const GLIDES_FOR: f64 = 45.0;

fn way(heading: f64) -> [f64; 2] {
    [heading.cos(), heading.sin()]
}

fn share([from, to]: [f64; 2], at: f64) -> f64 {
    eased((at - from) / (to - from))
}

fn mixed(from: [f64; 3], to: [f64; 3], share: f64) -> [f64; 3] {
    std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * share)
}

fn far(from: [f64; 3], to: [f64; 3]) -> f64 {
    (to[0] - from[0]).hypot(to[1] - from[1])
}

/// The choices of a flight that are tried: its headings off and on, which way round it goes and how far, which way
/// round it comes in and how far, the place, and how many metres longer than the least its two straights are.
#[derive(Debug, Clone, Copy)]
struct Choice {
    headings: [f64; 2],
    round: f64,
    comes_in: f64,
    place: usize,
    /// For how long it climbs straight out.
    climbs: f64,
    straights: [f64; 2],
    costs: f64,
}

/// Which part of a way is not free: that of all choices that share it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Blocked {
    /// Off the ground and straight out.
    Out,
    /// Going round.
    Round,
    /// Coming in, or it does not lead there.
    Here,
    /// The last of it, to the ground.
    In,
}

impl Choice {
    /// Whether another choice has the part of this one that is not free.
    fn shares(&self, blocked: Blocked, other: &Choice) -> bool {
        let out = self.headings[0] == other.headings[0] && self.climbs == other.climbs;
        let lands = self.place == other.place && self.headings[1] == other.headings[1];
        let sides = |one: f64, two: f64| one.signum() == two.signum();
        match blocked {
            Blocked::Out => out,
            Blocked::Round => out && sides(self.round, other.round),
            Blocked::In => lands && (self.straights[1] - other.straights[1]).abs() < ALIKE,
            Blocked::Here => {
                (self.comes_in - other.comes_in).abs() < TAU
                    && out
                    && lands
                    && sides(self.round, other.round)
                    && sides(self.comes_in, other.comes_in)
                    && (self.round - other.round).abs() < 1.0
            }
        }
    }
}

struct Planner<'a> {
    form: Grounded,
    wish: &'a Wish<'a>,
}

impl Planner<'_> {
    /// How fast it goes over the ground on a heading, flying at `air`.
    fn over_ground(&self, air: f64, heading: f64, least: f64) -> f64 {
        let [east, north] = way(heading);
        (air + self.wish.wind[0] * east + self.wish.wind[1] * north).max(least)
    }

    fn run(&self, stands: [f64; 3], air: f64, heading: f64, least: f64, on: bool) -> Run {
        let speed = self.over_ground(air, heading, 1.5).min(self.form.runs);
        let lasts = (speed / self.form.quickens).max(least);
        let goes = speed * lasts / 2.0 * if on { -1.0 } else { 1.0 };
        let [east, north] = way(heading);
        let at = [stands[0] + east * goes, stands[1] + north * goes];
        Run {
            speed,
            lasts,
            stands,
            airs: [at[0], at[1], (self.wish.over)(at)[0]],
        }
    }

    /// Whether it can run there: over firm ground all the way and a little past it.
    fn runs_free(&self, run: &Run, heading: f64) -> bool {
        let [east, north] = way(heading);
        let along = |at: [f64; 3]| (at[0] - run.stands[0]) * east + (at[1] - run.stands[1]) * north;
        let (from, to) = (
            along(run.airs).min(0.0) - 0.5,
            along(run.airs).max(0.0) + 0.5,
        );
        let steps = ((to - from) / 0.5).ceil() as usize;
        (0..=steps).all(|step| {
            let far = from + (to - from) * step as f64 / steps as f64;
            let at = [run.stands[0] + east * far, run.stands[1] + north * far];
            (self.wish.firm)(at) && (self.wish.over)(at)[1] < HANGS_OVER
        })
    }

    /// The headings to try, against the wind first, no further off it than `most`; any in still air.
    fn headings(&self, most: f64) -> Vec<f64> {
        let [east, north] = self.wish.wind;
        if east.hypot(north) < 1.5 {
            return (0..10).map(|part| f64::from(part) * TAU / 10.0).collect();
        }
        let against = (-north).atan2(-east);
        (-4..=4)
            .map(|step| f64::from(step) * PI / 6.0)
            .filter(|off| off.abs() <= most + 1e-9)
            .map(|off| against + off)
            .collect()
    }

    /// The legs of a choice, all but the flare its last: the lift, the climb, round and up, round level, out, round to
    /// come in, in, and the flare.
    fn legs(&self, choice: &Choice, on: &Run, off: &Run) -> [Leg; 8] {
        let form = &self.form;
        let turn = form.circles_at / form.radius;
        let [leaves, lands] = choice.headings;
        let out = leaves + choice.round;
        let leg = |lasts: f64, turn: f64, speed: f64, climb: f64, spread: f64| Leg {
            lasts,
            turn,
            speed,
            climb,
            spread,
        };
        let climb = choice.climbs + self.wish.higher;
        let round = choice.round.abs() / turn - LEVEL_FOR;
        let speeds = [out, lands].map(|heading| self.over_ground(form.comes_in_at, heading, 4.0));
        let straights = [0, 1].map(|at| SHORTEST_LEG + choice.straights[at] / speeds[at]);
        let comes_round = choice.comes_in.abs() / turn;
        let up = LIFTS.climb * LIFTS.lasts + form.climbs * climb + form.climbs_round * round
            - FLARES * SHORTEST_LEG;
        let down = up + off.airs[2] - on.airs[2];
        let sink = -down / (straights[0] + straights[1] + comes_round);
        [
            Leg {
                speed: (off.speed + self.over_ground(form.lifts_at, leaves, 1.5)) / 2.0,
                ..LIFTS
            },
            leg(
                climb,
                0.0,
                self.over_ground(form.climbs_at, leaves, 3.0),
                form.climbs,
                0.0,
            ),
            leg(
                round,
                turn * choice.round.signum(),
                form.circles_at,
                form.climbs_round,
                1.0,
            ),
            leg(
                LEVEL_FOR,
                turn * choice.round.signum(),
                form.circles_at,
                0.0,
                1.0,
            ),
            leg(straights[0], 0.0, speeds[0], sink, 0.0),
            leg(
                comes_round,
                turn * choice.comes_in.signum(),
                form.circles_at,
                sink,
                0.6,
            ),
            leg(straights[1], 0.0, speeds[1], sink, 0.6),
            leg(SHORTEST_LEG, 0.0, on.speed, -FLARES, 1.0),
        ]
    }

    /// The legs with the speed through the air of each.
    fn through_air(&self, legs: &[Leg; 8]) -> Vec<Leg> {
        let form = &self.form;
        let (circles, comes_in) = (form.circles_at, form.comes_in_at);
        let speeds = [
            form.lifts_at,
            form.climbs_at,
            circles,
            circles,
            comes_in,
            circles,
            comes_in,
            form.touches_at,
        ];
        legs.iter()
            .zip(speeds)
            .map(|(leg, speed)| Leg { speed, ..*leg })
            .collect()
    }

    /// About where legs lead from a heading, in metres east and north, taking each as flown at its own turn and speed
    /// from its beginning to its end.
    fn about(legs: &[Leg], mut heading: f64) -> [f64; 2] {
        let mut at = [0.0; 2];
        for leg in legs {
            let turned = leg.turn * leg.lasts;
            let chord = if turned == 0.0 {
                leg.speed * leg.lasts
            } else {
                2.0 * leg.speed / leg.turn * (turned / 2.0).sin()
            };
            let [east, north] = way(heading + turned / 2.0);
            at = [at[0] + chord * east, at[1] + chord * north];
            heading += turned;
        }
        at
    }

    /// How much longer the two straights have to be to make up for `short`; none where they point about one way.
    fn longer(choice: &Choice, short: [f64; 2]) -> Option<[f64; 2]> {
        let [out, lands] = [
            way(choice.headings[0] + choice.round),
            way(choice.headings[1]),
        ];
        let across = out[0] * lands[1] - out[1] * lands[0];
        (across.abs() > 0.2).then(|| {
            [
                (short[0] * lands[1] - short[1] * lands[0]) / across,
                (out[0] * short[1] - out[1] * short[0]) / across,
            ]
        })
    }

    /// The choices that lead to a place, the best first.
    fn choices(&self, search: &Search) -> Vec<Choice> {
        let form = &self.form;
        let wish = self.wish;
        let turn = form.circles_at / form.radius;
        let wind = wish.wind[0].hypot(wish.wind[1]);
        let against = (-wish.wind[1]).atan2(-wish.wind[0]);
        let off_the_wind = |heading: f64| 3.0 * wind * (1.0 - (heading - against).cos());
        let ons: Vec<(usize, f64, Run)> = self
            .headings(search.lands)
            .into_iter()
            .flat_map(|heading| {
                wish.places
                    .iter()
                    .take(search.places)
                    .enumerate()
                    .map(move |(at, place)| {
                        (
                            at,
                            heading,
                            self.run(*place, form.touches_at, heading, RUNS_ON, true),
                        )
                    })
            })
            .filter(|(_, heading, on)| self.runs_free(on, *heading))
            .collect();
        let mut choices = Vec::new();
        for leaves in self.headings(search.leaves) {
            let off = self.run(wish.from, form.lifts_at, leaves, RUNS_OFF, false);
            if !self.runs_free(&off, leaves) {
                continue;
            }
            let towards = wish.person.map_or(0.0, |person| {
                let to = (person[1] - wish.from[1]).atan2(person[0] - wish.from[0]);
                (leaves - to).cos()
            });
            if towards > 0.8 {
                continue;
            }
            for side in [1.0, -1.0] {
                for step in 0..search.rounds {
                    let round = side * (1.0 + f64::from(step) / f64::from(search.rounds)) * TAU;
                    for (place, lands, on) in &ons {
                        for &(comes, climbs) in search.ways {
                            let least = (comes * (lands - leaves - round)).rem_euclid(TAU);
                            for more in 0..=search.spirals {
                                let comes_in = least + f64::from(more) * TAU;
                                if comes_in / turn < SHORTEST_LEG {
                                    continue;
                                }
                                let mut choice = Choice {
                                    climbs,
                                    headings: [leaves, *lands],
                                    round,
                                    comes_in: comes * comes_in,
                                    place: *place,
                                    straights: [0.0; 2],
                                    costs: 0.0,
                                };
                                let to = Self::about(&self.legs(&choice, on, &off), leaves);
                                let short =
                                    [0, 1].map(|axis| on.airs[axis] - off.airs[axis] - to[axis]);
                                let Some(longer) = Self::longer(&choice, short) else {
                                    continue;
                                };
                                // a little short of nothing may be enough once it is worked out
                                if longer.iter().any(|metres| *metres < -3.0) {
                                    continue;
                                }
                                choice.straights = longer.map(|metres| metres.max(0.0));
                                let legs = self.legs(&choice, on, &off);
                                let glides = legs[4].lasts + legs[6].lasts;
                                if glides > GLIDES_FOR
                                    || !(-form.sinks..-0.1).contains(&legs[4].climb)
                                {
                                    continue;
                                }
                                choice.costs = glides
                                    + 2.0 * climbs
                                    + (round.abs() + comes_in) / turn
                                    + off_the_wind(leaves)
                                    + off_the_wind(*lands)
                                    + 6.0 * towards
                                    + 3.0 * *place as f64;
                                choices.push(choice);
                            }
                        }
                    }
                }
            }
        }
        choices.sort_by(|one, other| one.costs.total_cmp(&other.costs));
        choices
    }

    /// The first of some choices that is free all the way.
    fn first_free(&self, mut choices: Vec<Choice>) -> Option<Outing> {
        for _ in 0..TRIES {
            let choice = choices.first().copied()?;
            match self.outing(choice) {
                Ok(outing) => return Some(outing),
                // what fails one way fails for all that share that part of it
                Err(blocked) => choices.retain(|other| !choice.shares(blocked, other)),
            }
        }
        None
    }

    /// The outing of a choice, worked out: none if it does not lead there, or not clear.
    fn outing(&self, mut choice: Choice) -> Result<Outing, Blocked> {
        let form = &self.form;
        let [leaves, lands] = choice.headings;
        let off = self.run(self.wish.from, form.lifts_at, leaves, RUNS_OFF, false);
        let place = self.wish.places[choice.place];
        let on = self.run(place, form.touches_at, lands, RUNS_ON, true);
        let stands = form.stands * self.wish.size;
        let mut found = None;
        let (mut began_round, mut began_in) = (0.0, 0.0);
        for round in 0..2 {
            let legs = self.legs(&choice, &on, &off);
            if !(-form.sinks..-0.1).contains(&legs[4].climb) {
                return Err(Blocked::Here);
            }
            let began: Vec<f64> = legs
                .iter()
                .scan(0.0, |sum, leg| {
                    let began = *sum;
                    *sum += leg.lasts;
                    Some(began)
                })
                .collect();
            let lasts: f64 = legs.iter().map(|leg| leg.lasts).sum();
            let bursts = vec![
                Burst {
                    from: BEATS_FROM - off.lasts,
                    lasts: off.lasts - BEATS_FROM + began[2] + 1.0,
                },
                Burst {
                    from: lasts - 2.4,
                    lasts: 2.4 + STOPS_BEATING,
                },
            ];
            let start = Start {
                at: [off.airs[0], off.airs[1], off.airs[2] + stands],
                under: 0.0,
                heading: leaves,
                drift: [0.0; 2],
            };
            let (last, before) = legs.split_last().expect("it has legs");
            let course = Course::new(start, before.to_vec(), bursts, (*last, Vec::new()), 0.0);
            let ends = course.at(lasts - 1e-9, [0.0; 2]).ok_or(Blocked::Here)?.at;
            let short = [
                on.airs[0] - ends[0],
                on.airs[1] - ends[1],
                on.airs[2] + stands - ends[2],
            ];
            if round == 0 {
                let longer = Self::longer(&choice, [short[0], short[1]]).ok_or(Blocked::Here)?;
                choice.straights = [0, 1].map(|at| choice.straights[at] + longer[at]);
                if choice.straights.iter().any(|metres| *metres < 0.0) {
                    return Err(Blocked::Here);
                }
                continue;
            }
            (began_round, began_in) = (off.lasts + began[2], off.lasts + began[6]);
            found = Some(Outing {
                form: *form,
                size: self.wish.size,
                off,
                on,
                headings: [leaves, lands],
                course,
                through_air: self.through_air(&legs),
                wind: self.wish.wind,
                short,
                waits_at: off.lasts + began[3] + LEVEL_FOR / 2.0,
                round: TAU * form.radius / form.circles_at,
            });
        }
        let outing = found.ok_or(Blocked::Here)?;
        match self.blocked_at(&outing) {
            None => Ok(outing),
            Some(into) if into < began_round => Err(Blocked::Out),
            Some(into) if into < outing.waits_at => Err(Blocked::Round),
            Some(into) if into > began_in => Err(Blocked::In),
            Some(_) => Err(Blocked::Here),
        }
    }

    /// When it first comes too near the ground, what stands on it, the person or another bird, if it does.
    fn blocked_at(&self, outing: &Outing) -> Option<f64> {
        let wish = self.wish;
        let person = wish.person.map(|person| {
            let away = (person[0] - wish.from[0]).hypot(person[1] - wish.from[1]);
            (person, FROM_PERSON.min(NO_NEARER * away))
        });
        let steps = (outing.course.lasts() / LOOKS_EVERY).floor() as usize;
        (0..=steps)
            .map(|step| outing.off.lasts + step as f64 * LOOKS_EVERY)
            .find(|&into| {
                let now = outing.at(into, 0);
                let [east, north, up] = now.feet;
                let [ground, stands] = (wish.over)([east, north]);
                let run = far(outing.off.airs, now.feet).min(far(outing.on.airs, now.feet));
                let least = if stands > 0.0 {
                    stands
                        + if stands < HANGS_OVER {
                            CLEAR_OF_LOW
                        } else {
                            CLEAR
                        }
                } else {
                    OVER_GROUND.min(RISES * run) - 0.1
                };
                if up < ground + least {
                    return true;
                }
                let [along_east, along_north] = way(now.flying.heading);
                let clear_tips = [1.0, -1.0].into_iter().all(|side| {
                    let out = side * wish.size * now.flying.bank.cos();
                    let tip = [east - along_north * out, north + along_east * out];
                    let [ground, stands] = (wish.over)(tip);
                    let up = now.flying.at[2] - side * wish.size * now.flying.bank.sin();
                    up > ground
                        + if stands > 0.0 {
                            stands + TIPS_CLEAR
                        } else {
                            0.2
                        }
                });
                let clear_of_person = person.is_none_or(|(person, least)| {
                    into > KNOWN_FOR
                        || up > ground + LOW
                        || (person[0] - east).hypot(person[1] - north) > least
                });
                !(clear_tips && clear_of_person && (wish.free)(into, now.feet))
            })
    }
}

impl Outing {
    /// The outing of a bird that is put up, if its species runs, lifts off and lands and there is a clear way.
    pub fn plan(species: Species, wish: &Wish) -> Option<Outing> {
        let planner = Planner {
            form: species.form().grounded?,
            wish,
        };
        SEARCHES
            .iter()
            .find_map(|search| planner.first_free(planner.choices(search)))
    }

    /// The heading it runs off on: it comes round to it before.
    pub fn leaves_on(&self) -> f64 {
        self.headings[0]
    }

    /// Where it stands before it goes.
    pub fn leaves(&self) -> [f64; 3] {
        self.off.stands
    }

    /// Where it comes to stand.
    pub fn lands(&self) -> [f64; 3] {
        self.on.stands
    }

    /// How long it takes if it does not wait, in seconds.
    fn lasts(&self) -> f64 {
        self.off.lasts + self.course.lasts() + self.on.lasts
    }

    /// When it is asked whether it may come down, having gone round once more so many times.
    pub fn asks_at(&self, rounds: u32) -> f64 {
        self.waits_at + f64::from(rounds) * self.round
    }

    /// How long it takes from there till it stands, in seconds.
    pub fn comes_down_in(&self) -> f64 {
        self.lasts() - self.waits_at
    }

    /// Whether it is off the ground, `rounds` of waiting in its flight.
    pub fn flies(&self, into: f64, rounds: u32) -> bool {
        let landing = self.asks_at(rounds) + self.comes_down_in() - self.on.lasts;
        (self.off.lasts..landing).contains(&into)
    }

    /// The bird `into` seconds after it began to run, going round once more `rounds` times where it waits.
    pub fn at(&self, into: f64, rounds: u32) -> Moment {
        let mut now = self.on_its_way(into, rounds);
        let waited = (into - self.waits_at).clamp(0.0, f64::from(rounds) * self.round);
        now.flying.heading += self.turned_upwind(now.flying.heading, into - waited);
        now
    }

    /// How far its bill is off its way over the ground, `into` seconds into its plan and on the heading `goes`: as much
    /// into the wind as has its speed through the air, on the leg it is on, make up for what the wind blows it aside. On
    /// its feet it faces the way it runs.
    fn turned_upwind(&self, goes: f64, into: f64) -> f64 {
        let flown = into - self.off.lasts;
        let before = self.course.lasts() - flown;
        if flown <= 0.0 || before <= 0.0 {
            return 0.0;
        }
        let [east, north] = way(goes);
        let blown_left = self.wind[1] * east - self.wind[0] * north;
        let speed = blended(&self.through_air, flown, SPEED_RAMP, |leg| leg.speed);
        let share = (blown_left / speed).clamp(-HOLDS_AGAINST, HOLDS_AGAINST);
        -share.asin() * eased(flown / TURNS_INTO_WIND) * eased(before / TURNS_INTO_WIND)
    }

    /// The same, facing the way it goes over the ground.
    fn on_its_way(&self, into: f64, rounds: u32) -> Moment {
        let waited = into - self.waits_at;
        let waits = f64::from(rounds) * self.round;
        if waited <= 0.0 || waited >= waits {
            return self.planned(into - waits * f64::from(u8::from(waited > 0.0)));
        }
        // round the circle it is on, on still wings: level, and as steady as at the moment it began to
        let mut now = self.planned(self.waits_at);
        let side = now.flying.bank.signum();
        let middle = {
            let [east, north] = way(now.flying.heading);
            let out = side * self.form.radius;
            [now.feet[0] - north * out, now.feet[1] + east * out]
        };
        let (sin, cos) = (side * waited / self.round * TAU).sin_cos();
        let from = [now.feet[0] - middle[0], now.feet[1] - middle[1]];
        now.feet[0] = middle[0] + from[0] * cos - from[1] * sin;
        now.feet[1] = middle[1] + from[0] * sin + from[1] * cos;
        now.flying.at = [now.feet[0], now.feet[1], now.flying.at[2]];
        now.flying.heading += side * waited / self.round * TAU;
        now
    }

    fn planned(&self, into: f64) -> Moment {
        let stands = self.form.stands * self.size;
        let into = into.clamp(0.0, self.lasts());
        let flown = into - self.off.lasts;
        let landed = flown - self.course.lasts();
        let still = Flying {
            at: [0.0; 3],
            heading: 0.0,
            bank: 0.0,
            flapping: 0.0,
            beat: 0.0,
            spread: 0.0,
            seen: 1.0,
        };
        // on the ground, a share of the way from where it stands to where it leaves the ground or touched it
        let afoot = |run: &Run, share: f64, gone: f64, flying: Flying, folded: f64| {
            let feet = mixed(run.stands, run.airs, share);
            Moment {
                flying: Flying {
                    at: [feet[0], feet[1], feet[2] + stands],
                    ..flying
                },
                afoot: Afoot {
                    reaches: 1.0,
                    runs: 1.0,
                    stride: (gone * run.length() / self.stride()).rem_euclid(1.0),
                    folded,
                },
                standing: 0.0,
                feet,
            }
        };
        if flown < 0.0 {
            let share_gone = (into / self.off.lasts).powi(2);
            let since = into - BEATS_FROM;
            let flying = Flying {
                flapping: eased(since / BEAT_BLEND),
                beat: since,
                heading: self.headings[0],
                seen: share(COMES, into),
                ..still
            };
            let folded = 1.0 - share(OPENS, into);
            return Moment {
                standing: 1.0 - share(GOES, into),
                ..afoot(&self.off, share_gone, share_gone, flying, folded)
            };
        }
        if landed >= 0.0 {
            let left = (1.0 - landed / self.on.lasts).powi(2);
            let flying = Flying {
                flapping: eased((STOPS_BEATING - landed) / BEAT_BLEND),
                beat: 2.4 + landed,
                spread: 1.0,
                heading: self.headings[1],
                seen: 1.0 - share(GOES_BACK, landed),
                ..still
            };
            return Moment {
                standing: share(COMES_BACK, landed),
                ..afoot(&self.on, left, 1.0 - left, flying, share(SHUTS, landed))
            };
        }
        let flying = self
            .course
            .at(flown, [0.0; 2])
            .expect("it is within its course");
        let made_up = eased(flown / self.course.lasts());
        let at = [0, 1, 2].map(|axis| flying.at[axis] + self.short[axis] * made_up);
        let before = self.course.lasts() - flown;
        Moment {
            flying: Flying {
                at,
                seen: 1.0,
                ..flying
            },
            afoot: Afoot {
                reaches: (1.0 - share(DRAWS_UP, flown)).max(1.0 - share([0.4, LETS_DOWN], before)),
                runs: (1.0 - share([0.0, FALLS_IN], flown))
                    .max(1.0 - share([0.0, FALLS_IN], before)),
                // on through the stride it left the ground in, and down on the first it lands on
                stride: if flown < before {
                    (self.off.length() + flown * self.off.speed) / self.stride()
                } else {
                    -before * self.on.speed / self.stride()
                }
                .rem_euclid(1.0),
                folded: 0.0,
            },
            standing: 0.0,
            feet: [at[0], at[1], at[2] - stands],
        }
    }

    fn stride(&self) -> f64 {
        self.form.stride * self.size
    }
}
