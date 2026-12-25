//! What must hold for every mallard and swan that walks ashore, over the maps of `tests.rs`: living its life, and with a
//! walker who comes on it on the bank.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use atrium_tiles::Piece;

use super::behaviour::{self, State};
use super::flight::{apart, Point};
use super::foul::Weather;
use super::habitat::{Habitat, Sample, LAND, SWIM, WATERSIDE};
use super::herds::{self, unit, Herd};
use super::reaction_tests::{snaps, SKY};
use super::reactions::{Around, Person, Reactions};
use super::species::ALL;
use super::tests::{over_every_map, Peopled};
use super::wary::Mood;

/// How often its life is looked at and for how long, in seconds: some eighteen rounds.
const STEP: f64 = 0.2;
const LIVES_FOR: f64 = 1600.0;
/// The longest a bird is off the water at a stretch, and how long after a walker is gone it is back at its life.
const ASHORE_AT_MOST: f64 = 300.0;
const BACK_WITHIN: f64 = 360.0;
/// How much the ground it walks over rises in a metre at the most, and over how much of its way that is measured.
const STEEPEST: f64 = 0.7;
const MEASURED_OVER: f64 = 0.5;

#[derive(Debug, Default)]
struct Tally {
    /// Of each kind: the groups, those with a place ashore, and those that went there while they were watched.
    groups: BTreeMap<&'static str, [usize; 3]>,
    /// The share of their time those that can spend ashore, summed over them.
    ashore: f64,
    longest: f64,
    steepest: f64,
    /// Groups a walker came on ashore, those that got back into the water by it, and the longest any was not at its
    /// life again.
    met: usize,
    swam: usize,
    back: f64,
}

fn at(state: &State) -> Point {
    (state.east, state.north)
}

/// What is wrong with where the birds of a group are.
fn amiss(map: &Peopled, herd: &Herd, states: &[State]) -> Vec<String> {
    let broad = ALL[herd.members[0].species].shadow[1];
    let mut wrong = Vec::new();
    for (index, state) in states.iter().enumerate() {
        if !map.is(state.east, state.north, SWIM | WATERSIDE) {
            wrong.push("is off its ground".to_owned());
        }
        for other in &states[..index] {
            let far = apart(at(state), at(other));
            if far < f64::from(broad) * 1.4 {
                wrong.push(format!("is {far:.2} m into another"));
            }
        }
    }
    wrong
}

/// What is wrong with how a bird went from one look to the next. A float between two paddles may be shorter than its
/// fade, which is so for every bird on the water (README).
fn steps(herd: &Herd, index: usize, before: &State, now: &State, slid: &mut bool) -> Vec<String> {
    let mut wrong = snaps(herd, index, before, now, STEP, slid);
    if before.wet == 1.0 && now.wet == 1.0 {
        wrong.retain(|why| !why.starts_with("snaps"));
    }
    wrong
}

fn live(map: &Peopled, herd: &Herd, tally: &Mutex<Tally>) -> Vec<String> {
    let count = herd.members.len();
    let look = |time: f64| -> Vec<State> {
        (0..count)
            .map(|index| behaviour::state(herd, index, time))
            .collect()
    };
    let mut wrong = Vec::new();
    let mut before = look(0.0);
    let mut slid = vec![false; count];
    // since when each is off the water, how far each has walked and how high the ground was there
    let mut since = vec![None; count];
    let mut foot: Vec<Option<(Point, f64)>> = vec![None; count];
    let (mut ashore, mut longest, mut steepest) = (0.0, 0.0f64, 0.0f64);
    for tick in 1..(LIVES_FOR / STEP) as u32 {
        let time = f64::from(tick) * STEP;
        let now = look(time);
        let what = |index: usize| {
            let (state, name) = (&now[index], ALL[herd.members[index].species].name);
            format!(
                "a {name} at {:.1},{:.1} at {time:.1} s, {:?} from {:?}, wet {:.2}: ",
                state.east, state.north, state.clip, state.from, state.wet
            )
        };
        wrong.extend(amiss(map, herd, &now).into_iter().map(|why| what(0) + &why));
        for index in 0..count {
            for why in steps(herd, index, &before[index], &now[index], &mut slid[index]) {
                wrong.push(what(index) + &why);
            }
            if now[index].wet == 1.0 {
                (since[index], foot[index]) = (None, None);
                continue;
            }
            ashore += STEP / count as f64;
            let from = *since[index].get_or_insert(time);
            longest = longest.max(time - from);
            let here = at(&now[index]);
            let height = map.ground(here.0, here.1);
            let (last, was) = *foot[index].get_or_insert((here, height));
            let gone = apart(here, last);
            if gone >= MEASURED_OVER {
                steepest = steepest.max((height - was).abs() / gone);
                foot[index] = Some((here, height));
            }
        }
        before = now;
    }
    if longest > ASHORE_AT_MOST {
        wrong.push(format!("birds were off the water for {longest:.0} s"));
    }
    if steepest > STEEPEST {
        wrong.push(format!("birds walked up {steepest:.2} m in a metre"));
    }
    let mut tally = tally.lock().unwrap();
    let name = ALL[herd.members[0].species].name;
    tally.groups.entry(name).or_default()[2] += usize::from(ashore > 0.0);
    tally.ashore += ashore / LIVES_FOR;
    tally.longest = tally.longest.max(longest);
    tally.steepest = tally.steepest.max(steepest);
    wrong
}

/// A walker straight at a group on the bank from 90 m off, on to 50 m past it, and gone.
fn meet(map: &Peopled, herd: &Herd, tally: &Mutex<Tally>) -> Vec<String> {
    const PACE: f64 = 1.4;
    const FROM: f64 = 90.0;
    const GONE: f64 = (FROM + 50.0) / PACE;
    let count = herd.members.len();
    let stands = |time: f64| (0..count).all(|index| behaviour::state(herd, index, time).wet == 0.0);
    // ashore when the walker gets there
    let Some(there) = (100..3600)
        .map(f64::from)
        .find(|&time| stands(time) && stands(time - 25.0))
    else {
        return Vec::new();
    };
    let starts = there - (FROM - 20.0) / PACE;
    let through = at(&behaviour::state(herd, 0, there));
    let way = unit(herd.seed, 77) * std::f64::consts::TAU;
    let (north, east) = way.sin_cos();
    let person = |time: f64| {
        let far = (time - starts) * PACE - FROM;
        (time - starts < GONE).then_some(Person {
            at: (through.0 + east * far, through.1 + north * far),
            goes: (east * PACE, north * PACE),
        })
    };
    let mut reactions = Reactions::default();
    reactions.begin(starts, &Weather::default());
    let mut wrong = Vec::new();
    let mut before: Option<Vec<State>> = None;
    let mut slid = vec![false; count];
    let (mut fled, mut swam) = (false, vec![false; count]);
    let (mut back, mut last) = (None, Vec::new());
    for tick in 1..((GONE + BACK_WITHIN) / STEP) as u32 {
        let time = starts + f64::from(tick) * STEP - 0.037;
        map.follow(&mut reactions, time, herd, |moment| Around {
            person: person(moment),
            weather: Weather::default(),
            sky: SKY,
        });
        let now: Vec<State> = (0..count)
            .map(|index| reactions.state(herd, index, time, SKY).0)
            .collect();
        let moods: Vec<Mood> = (0..count)
            .map(|index| reactions.mood(herd, index))
            .collect();
        for index in 0..count {
            let state = &now[index];
            let what = || {
                format!(
                    "a {} met ashore, at {:.1},{:.1} at {time:.1} s, {:?}, {:?} from {:?}, wet {:.2}: ",
                    ALL[herd.members[index].species].name,
                    state.east,
                    state.north,
                    moods[index],
                    state.clip,
                    state.from,
                    state.wet
                )
            };
            if !map.is(state.east, state.north, SWIM | WATERSIDE) {
                wrong.push(what() + "is off its ground");
            }
            if let Some(before) = &before {
                for why in steps(herd, index, &before[index], state, &mut slid[index]) {
                    wrong.push(what() + &why);
                }
            }
            fled |= moods[index] == Mood::Fleeing;
            swam[index] |= state.wet == 1.0;
        }
        last = (now.iter().zip(&moods))
            .map(|(state, mood)| format!("{mood:?} at {:.1?} wet {:.2}", at(state), state.wet))
            .collect();
        before = Some(now);
        if time > starts + GONE && moods.iter().all(|mood| *mood == Mood::Calm) {
            back = Some(time - starts - GONE);
            break;
        }
    }
    let mut tally = tally.lock().unwrap();
    if fled {
        tally.met += 1;
        tally.swam += usize::from(swam.iter().all(|swam| *swam));
    }
    match back {
        Some(back) => tally.back = tally.back.max(back),
        None => wrong.push(format!(
            "the {}s at {:.0?} are not back: {}",
            ALL[herd.members[0].species].name,
            herd.origin,
            last.join(", ")
        )),
    }
    wrong
}

#[test]
fn water_birds_walk_ashore_on_a_low_bank_and_not_on_a_steep_one() {
    let of = |bank: u16| -> Vec<Herd> {
        let piece = Piece::new(0, 0);
        let habitat = Arc::new(Habitat::new(piece.corner(), |column, row| {
            let lake = (40..80).contains(&column) && (40..80).contains(&row);
            Sample {
                swim: lake.then_some(1.0),
                wild: if lake { 0 } else { bank },
                ..Sample::default()
            }
        }));
        let habitats = BTreeMap::from([(piece, Arc::clone(&habitat))]);
        herds::of_piece(piece, &habitat, &herds::join(&habitats))
    };
    let (low, steep) = (of(LAND | WATERSIDE), of(LAND));
    let homes = |herds: &[Herd]| herds.iter().map(|herd| herd.origin).collect::<Vec<_>>();
    assert_eq!(homes(&low), homes(&steep), "where it can go moves no bird");
    assert!(steep.iter().all(Herd::swimmers));
    let ashore = low.iter().filter(|herd| herd.ashore().is_some()).count();
    assert!(!low.is_empty() && ashore > 0, "{ashore} of {}", low.len());
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn every_mallard_and_swan_that_walks_ashore_gets_back_to_its_water() {
    let tally = Mutex::new(Tally::default());
    over_every_map(|map| {
        let mut wrong = Vec::new();
        for herd in map.herds.iter().filter(|herd| herd.at_home_on_water()) {
            let ashore = herd.ashore().is_some();
            let name = ALL[herd.members[0].species].name;
            {
                let mut tally = tally.lock().unwrap();
                let held = tally.groups.entry(name).or_default();
                held[0] += 1;
                held[1] += usize::from(ashore);
            }
            if ashore {
                wrong.extend(live(map, herd, &tally));
                wrong.extend(meet(map, herd, &tally));
            }
        }
        wrong
    });
    let tally = tally.into_inner().unwrap();
    let went: usize = tally.groups.values().map(|held| held[2]).sum();
    println!(
        "{tally:#?}\nashore {:.3} of the time",
        tally.ashore / went as f64
    );
    for (name, [groups, can, went]) in tally.groups {
        assert!(can * 20 > groups, "{can} of {groups} {name}s have a place");
        assert!(went * 10 >= can * 9, "{went} of {can} {name}s go there");
    }
}
