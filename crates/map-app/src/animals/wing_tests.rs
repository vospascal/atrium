//! What must hold wherever a walker puts a stork up: over the maps of `tests.rs`, a walker on every pair, in winds from
//! still air to a strong breeze.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use atrium_tiles::Piece;

use super::behaviour::{Sky, State};
use super::body::{turned, TICK};
use super::flight::{apart, Point};
use super::foul::Weather;
use super::habitat::{mix, Habitat, Sample, LAND, MEADOW};
use super::herds::{Herd, Random};
use super::reactions::{Around, Person, Reactions};
use super::species::ALL;
use super::tests::{over_every_map, Peopled};
use super::wary::Mood;
use super::wing::Country;
use super::{Animals, Notice, Walk};
use crate::birds::Aloft;

const SKY: Sky = Sky {
    fall: 0.0,
    hour: Some(10.0),
};

/// How long after the walker is gone every stork is back at its life, in seconds.
const BACK_WITHIN: f64 = 240.0;
/// How much more, less or otherwise it moves in a tick than in the one before, in metres: 30 m/s² at the most.
const JERK: f64 = 0.3;
/// How far a wing tip is from the middle of a stork, in metres.
const TIP: f64 = 0.95;

/// Straight at a herd's middle from 110 m off, on to 60 m past it, and gone.
struct Walker {
    through: Point,
    way: f64,
}

const PACE: f64 = 1.4;
const FROM: f64 = 110.0;
const PAST: f64 = 60.0;
const GONE: f64 = (FROM + PAST) / PACE;

impl Walker {
    fn at(&self, time: f64) -> Option<Person> {
        let far = time * PACE - FROM;
        let (north, east) = self.way.sin_cos();
        (time < GONE).then_some(Person {
            at: (self.through.0 + east * far, self.through.1 + north * far),
            goes: (east * PACE, north * PACE),
        })
    }
}

#[derive(Debug, Default)]
struct Tally {
    storks: usize,
    /// Those that got off on foot: how often, by the wind.
    walked: BTreeMap<u8, usize>,
    /// Those of them that never took wing.
    never: usize,
    flights: usize,
    /// How far off the wind they lifted off and touched down: within 45 degrees, within 90 and beyond.
    off_the_wind: [[usize; 3]; 2],
    /// The furthest off it one of them touched down, in degrees.
    lands_off: f32,
    highest: f64,
    longest: f64,
    back: f64,
    nearest: f64,
    /// The longest a tick took, in milliseconds.
    tick: f64,
}

/// What is wrong with where a bird is in the air: in a tree, in the ground, or in something that stands.
fn in_the_way(map: &Peopled, up: &Aloft) -> Option<String> {
    let [east, north, high] = up.moment.feet;
    let ground = map.ground(east, north);
    if high < ground - 0.3 {
        return Some(format!("is {:.2} m in the ground", ground - high));
    }
    let (sin, cos) = up.moment.flying.heading.sin_cos();
    let bank = up.moment.flying.bank;
    let middle = up.moment.flying.at[2];
    for side in [0.0, 1.0, -1.0] {
        let out = side * TIP * bank.cos();
        let at = (east - sin * out, north + cos * out);
        let level = if side == 0.0 {
            high
        } else {
            middle - side * TIP * bank.sin()
        };
        if side != 0.0 && !up.on_the_ground() && level < map.ground(at.0, at.1) - 0.05 {
            return Some("has a wing in the ground".to_owned());
        }
        for &(foot, radius, height) in map.standing_near(at) {
            let far = apart(at, foot);
            if far < radius + 0.3 && level < map.ground(foot.0, foot.1) + height {
                return Some(format!("is {far:.1} m from a thing {height:.0} m high"));
            }
        }
    }
    None
}

fn follow(map: &Peopled, herd: &Herd, wind: f32, tally: &Mutex<Tally>) -> Vec<String> {
    let mut random = Random(mix(herd.seed ^ u64::from(wind.to_bits())));
    let blows = random.unit() as f32 * std::f32::consts::TAU;
    let walker = Walker {
        through: herd.origin,
        way: random.unit() * std::f64::consts::TAU,
    };
    let weather = Weather {
        wind,
        blows,
        rain: 0.0,
    };
    let mut wrong = Vec::new();
    let mut reactions = Reactions::default();
    reactions.begin(0.0, &weather);
    let count = herd.members.len();
    let look = |reactions: &Reactions, time: f64| -> Vec<(State, f32, Option<Aloft>)> {
        (0..count)
            .map(|index| {
                let (state, seen) = reactions.state(herd, index, time, SKY);
                (state, seen, reactions.aloft(herd, index, time))
            })
            .collect()
    };
    let mut before = look(&reactions, 0.0);
    let mut went = vec![(0.0f64, 0.0f64); count];
    let mut moods = vec![Mood::Calm; count];
    let mut flown = vec![0.0f64; count];
    let mut fled = vec![false; count];
    let (mut nearest, mut highest, mut longest, mut slowest) = (f64::MAX, 0.0f64, 0.0f64, 0.0f64);
    let mut back = None;
    let mut ticks = 1;
    while f64::from(ticks) * TICK < GONE + 600.0 {
        let time = f64::from(ticks) * TICK - 0.037;
        ticks += 1;
        let began = std::time::Instant::now();
        map.follow(&mut reactions, time, herd, |moment| Around {
            person: walker.at(moment),
            weather,
            sky: SKY,
        });
        slowest = slowest.max(began.elapsed().as_secs_f64() * 1000.0);
        let now = look(&reactions, time);
        for index in 0..count {
            let mood = reactions.mood(herd, index);
            let step = (
                now[index].0.east - before[index].0.east,
                now[index].0.north - before[index].0.north,
            );
            let jerk = apart(step, std::mem::replace(&mut went[index], step));
            let was = std::mem::replace(&mut moods[index], mood);
            let (state, seen, aloft) = &now[index];
            let (old, _, old_aloft) = &before[index];
            let mut fault = |why: String| {
                wrong.push(format!(
                    "the stork {index} at {:.1},{:.1} at {time:.1} s, {mood:?} after {was:?}, wind {wind}: {why}",
                    state.east, state.north
                ));
            };
            fled[index] |= mood == Mood::Fleeing && !fled[index] && {
                *tally.lock().unwrap().walked.entry(wind as u8).or_default() += 1;
                true
            };
            if mood == Mood::Watching && was == Mood::Flying && old_aloft.is_some() {
                if !herd
                    .habitat
                    .as_ref()
                    .is_some_and(|own| own.at(state.east, state.north, MEADOW))
                {
                    fault("came down where a stork does not stand".into());
                }
                let off = apart((state.east, state.north), herd.origin);
                if off > 21.0 {
                    fault(format!("came down {off:.0} m from its own ground"));
                }
                tally.lock().unwrap().flights += 1;
            }
            if jerk > JERK {
                fault(format!("jumped {jerk:.2} m"));
            }
            let Some(up) = aloft else { continue };
            // it left the ground or came down to it since the last tick
            let on_ground = |up: &Option<Aloft>| up.as_ref().is_none_or(Aloft::on_the_ground);
            if wind > 0.0 && on_ground(aloft) != on_ground(old_aloft) {
                let into = blows + std::f32::consts::PI;
                let off = turned(up.moment.flying.heading as f32, into).abs();
                let within = (off / std::f32::consts::FRAC_PI_4) as usize;
                let landed = usize::from(on_ground(aloft));
                let mut tally = tally.lock().unwrap();
                tally.off_the_wind[landed][within.min(2)] += 1;
                if landed == 1 {
                    tally.lands_off = tally.lands_off.max(off.to_degrees());
                }
            }
            flown[index] += TICK;
            longest = longest.max(flown[index]);
            highest = highest.max(up.over(map.ground(state.east, state.north)));
            if let Some(why) = in_the_way(map, up) {
                fault(why);
            }
            let shows = f64::from(*seen).max(up.moment.flying.seen);
            if shows < 0.99 {
                fault(format!("only {shows:.2} of it shows"));
            }
            // while both models show they are in one place, facing one way
            let off = apart(
                (state.east, state.north),
                (up.moment.feet[0], up.moment.feet[1]),
            );
            let faces = turned(state.heading, up.moment.flying.heading as f32).abs();
            if *seen > 0.0 && up.moment.flying.seen > 0.0 && (off > 0.05 || faces > 0.03) {
                fault(format!(
                    "its two models are {off:.2} m and {faces:.2} apart"
                ));
            }
            let moved = apart((old.east, old.north), (state.east, state.north));
            let spun = turned(old.heading, state.heading).abs().to_degrees();
            if moved > (12.0 + f64::from(wind)) * TICK || spun > 9.0 {
                fault(format!("moved {moved:.2} m and turned {spun:.0} degrees"));
            }
            if let Some(old) = old_aloft {
                let rose = (up.moment.feet[2] - old.moment.feet[2]).abs();
                if rose > 2.6 * TICK {
                    fault(format!("rose or sank {rose:.2} m"));
                }
            }
            for other in &now[..index] {
                if let Some(other) = other
                    .2
                    .filter(|other| !other.on_the_ground() && !up.on_the_ground())
                {
                    let [a, b] = [up.moment.feet, other.moment.feet];
                    nearest = nearest.min((a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]));
                }
            }
        }
        before = now;
        if time > GONE && moods.iter().all(|mood| *mood == Mood::Calm) {
            back = Some(time - GONE);
            break;
        }
    }
    if nearest < 2.5 {
        wrong.push(format!(
            "the storks at {:.0?} pass {nearest:.1} m apart, wind {wind}",
            herd.origin
        ));
    }
    match back {
        Some(back) if back <= BACK_WITHIN => {}
        other => wrong.push(format!(
            "the storks at {:.0?} are back after {other:.0?} s, wind {wind}: {moods:?}",
            herd.origin
        )),
    }
    let mut tally = tally.lock().unwrap();
    tally.never += (0..count)
        .filter(|&index| fled[index] && flown[index] == 0.0)
        .count();
    tally.storks += count;
    tally.highest = tally.highest.max(highest);
    tally.longest = tally.longest.max(longest);
    tally.back = tally.back.max(back.unwrap_or(f64::MAX));
    tally.tick = tally.tick.max(slowest);
    if nearest < tally.nearest || tally.nearest == 0.0 {
        tally.nearest = nearest;
    }
    wrong
}

/// How many of a pair of storks on a bare meadow are in the air, ten times a second, as a walker comes up to them in a
/// wind and is gone. To the ear they are two all along.
fn put_up(wind: f32) -> Vec<usize> {
    let mut animals = Animals::default();
    let meadow = |corner| {
        Habitat::new(corner, |_, _| Sample {
            wild: MEADOW | LAND,
            ..Sample::default()
        })
    };
    let pair = |animals: &Animals| {
        let made = animals.made();
        let pair = super::all(&made, &[]).find(|herd| herd.members.len() == 2);
        pair.map(|herd| herd.origin)
    };
    let mut pieces = (0..400).map(|at| Piece::new(at % 20, at / 20));
    let origin = loop {
        let piece = pieces.next().expect("one piece in thirty has a pair");
        animals.insert(piece, Some(Arc::new(meadow(piece.corner()))));
        if let Some(origin) = pair(&animals) {
            break origin;
        }
        animals.remove(piece);
    };
    let walk = Walk::parse(&format!(
        "from={0},{1} to={0},{2}",
        origin.0,
        origin.1 - 90.0,
        origin.1 + 60.0
    ));
    animals.set_walk(Some(walk.unwrap()));
    let notice = Notice {
        person: None,
        weather: Weather {
            wind,
            ..Weather::default()
        },
    };
    let country = Country {
        ground: &|_, _| 0.0,
        stands: &|_, _| 0.0,
    };
    let mut up = Vec::new();
    for tenth in 0..3000 {
        let time = f64::from(tenth) * 0.1;
        let made = animals.made();
        let mut noticed = animals.noticed();
        let around = noticed.around(time, animals.walk, notice, SKY);
        let herds = || super::all(&made, &[]);
        noticed
            .reactions
            .follow(time, herds, around, &country, |_, _| true);
        drop((made, noticed));
        let heard = animals.within_earshot(origin.0, origin.1, 400.0, time, |_, _| 0.0, SKY);
        assert_eq!(heard.len(), 2, "each is one bird at {time} s: {heard:?}");
        assert_ne!(heard[0].name, heard[1].name);
        up.push(heard.iter().filter(|bird| bird.height > 1.0).count());
    }
    up
}

#[test]
fn a_stork_that_takes_wing_is_one_bird_all_along_and_comes_back() {
    let up = put_up(4.0);
    assert_eq!(up.iter().max(), Some(&2), "both are up at a time");
    assert_eq!(up.last(), Some(&0), "both are down at the end");
}

#[test]
fn in_a_gale_no_stork_takes_wing() {
    let up = put_up(18.0);
    assert!(up.iter().all(|up| *up == 0));
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn every_stork_a_walker_puts_up_flies_clear_and_lands_on_its_own_meadow() {
    let tally = Mutex::new(Tally::default());
    let wrong = Mutex::new(Vec::new());
    over_every_map(|map| {
        for herd in &map.herds {
            if ALL[herd.members[0].species].flies.is_some() {
                for wind in [0.0, 4.0, 9.0] {
                    let found = follow(map, herd, wind, &tally);
                    let found = found.into_iter().map(|why| format!("{}: {why}", map.name));
                    wrong.lock().unwrap().extend(found);
                }
            }
        }
        Vec::new()
    });
    let (tally, wrong) = (tally.into_inner().unwrap(), wrong.into_inner().unwrap());
    println!("{tally:#?}");
    let step = (wrong.len() / 25).max(1);
    let some: Vec<&str> = wrong.iter().step_by(step).map(String::as_str).collect();
    assert!(
        wrong.is_empty(),
        "{} faults, among them:\n{}",
        wrong.len(),
        some.join("\n")
    );
    assert!(
        tally.lands_off < 90.5,
        "one lands {} degrees off the wind",
        tally.lands_off
    );
    // hemmed in by trees and hedges there may be no way up; those get off on foot, as an animal with no wings does
    assert!(
        tally.never * 100 <= tally.storks * 5,
        "{} of {} never took wing",
        tally.never,
        tally.storks
    );
}
