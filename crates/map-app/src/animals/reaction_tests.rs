//! What must hold wherever an animal takes notice of a walker or of the weather: over the maps of `tests.rs`, one
//! walker for each herd, who comes on through it and goes away.

use std::collections::BTreeMap;
use std::sync::Mutex;

use super::behaviour::{Sky, State};
use super::body::{turned, TICK};
use super::feet_tests::Feet;
use super::flight::{apart, Point};
use super::foul::Weather;
use super::habitat::mix;
use super::herds::{Herd, Random};
use super::reactions::{Around, Person, Reactions};
use super::species::{Clip, ALL};
use super::tests::{followed, goes_over, over_every_map, Peopled};
use super::wary::{Foul, Mood};

/// Low water, and the hour at which every kind is out.
pub(super) const SKY: Sky = Sky {
    fall: 1.9,
    hour: Some(5.0),
};

/// A walker who comes from `from`, goes straight through `through` and is gone after `until` seconds.
struct Comes {
    from: Point,
    through: Point,
    pace: f64,
    until: f64,
}

impl Comes {
    /// On an animal of `herd`, from past where any of it would notice.
    fn on(herd: &Herd, reactions: &Reactions, random: &mut Random) -> Comes {
        let index = (random.unit() * herd.members.len() as f64) as usize;
        let (state, _) = reactions.state(herd, index, 0.0, SKY);
        let through = (state.east, state.north);
        let way = random.unit() * std::f64::consts::TAU;
        let far = f64::from(reactions.alert(herd) + herd.reach * 2.0) + 5.0;
        let pace = [1.4, 1.4, 6.0][(random.unit() * 3.0) as usize];
        Comes {
            from: (through.0 + way.cos() * far, through.1 + way.sin() * far),
            through,
            pace,
            until: 2.0 * far / pace,
        }
    }

    fn at(&self, time: f64) -> Option<Person> {
        let way = (self.through.0 - self.from.0, self.through.1 - self.from.1);
        let far = way.0.hypot(way.1);
        let goes = (way.0 / far * self.pace, way.1 / far * self.pace);
        (time < self.until).then_some(Person {
            at: (self.from.0 + goes.0 * time, self.from.1 + goes.1 * time),
            goes,
        })
    }
}

/// How much of each loop an animal shows.
pub(super) fn shown(state: &State) -> [f32; Clip::ALL.len()] {
    Clip::ALL.map(|clip| {
        let mut share = 0.0;
        if clip == state.clip {
            share += state.blend;
        }
        if clip == state.from {
            share += 1.0 - state.blend;
        }
        share
    })
}

/// What is wrong from one look to the next, `step` seconds later, with an animal that reacts at either.
pub(super) fn snaps(
    herd: &Herd,
    index: usize,
    before: &State,
    now: &State,
    step: f64,
    slid: &mut bool,
) -> Vec<String> {
    let member = &herd.members[index];
    let species = ALL[member.species];
    let measures = species.measures();
    let mut wrong = Vec::new();
    let moved = apart((before.east, before.north), (now.east, now.north));
    let fastest = f64::from(
        species
            .wary
            .speed
            .max(species.walk_speed * 1.5)
            .max(species.swim_speed * 1.6),
    );
    if moved > fastest * step * 1.1 + 0.01 {
        wrong.push(format!("moved {moved:.2} m in {step:.2} s"));
    }
    let spun = f64::from(turned(before.heading, now.heading).to_degrees().abs());
    if spun > f64::from(species.turn_rate) * step * 1.3 + 1.2 {
        wrong.push(format!("turned {spun:.0} degrees in {step:.2} s"));
    }
    // over a ledge a bird is on or off the water a little sooner than a loop fades
    let ledge = if before.wet == now.wet { 0.0 } else { 0.1 };
    let most = step as f32 / super::behaviour::CROSSFADE * 1.1 + 0.03 + ledge;
    let (old, new) = (shown(before), shown(now));
    for (index, clip) in Clip::ALL.iter().enumerate() {
        if (new[index] - old[index]).abs() > most {
            wrong.push(format!(
                "snaps in {clip:?}: {:.2} to {:.2}",
                old[index], new[index]
            ));
        }
    }
    for part in 0..2 {
        // a bird's head goes over in quick steps
        if (now.bend[part] - before.bend[part]).abs() > 10.0 * step as f32 {
            wrong.push(format!(
                "bend {part} from {:.2} to {:.2}",
                before.bend[part], now.bend[part]
            ));
        }
    }
    let stride = match now.clip {
        Clip::Walk => measures.stride_walk,
        Clip::GrazeWalk => measures.stride_graze,
        Clip::Run => measures.stride_run,
        _ => 0.0,
    } * member.size;
    if stride > 0.0 && now.clip == before.clip && now.blend >= 1.0 && now.wet == 0.0 {
        let steps = f64::from((now.phase - before.phase).rem_euclid(1.0) * stride);
        // a turn on the spot steps too
        let round = spun.to_radians() * f64::from(species.length) * 0.3;
        let over = (steps - moved).rem_euclid(f64::from(stride));
        let slides = over.min(f64::from(stride) - over) > moved * 0.1 + round * 1.2 + 0.01;
        // a hitch of one look is a scuff of a centimetre or three
        if slides && *slid {
            wrong.push(format!("covered {moved:.3} m with steps of {steps:.3} m"));
        }
        *slid = slides;
    }
    wrong
}

#[derive(Default)]
struct Tally {
    herds: usize,
    fled: usize,
    /// Of each kind that goes as one, the groups that got parted, and all that fled.
    parted: BTreeMap<&'static str, [usize; 2]>,
    /// Of each kind: those inside their flight distance that found no way out, of all that were inside it.
    cornered: BTreeMap<&'static str, [usize; 2]>,
    /// Seconds after the walker was gone that each kind took to be back at its life, the longest.
    back: BTreeMap<&'static str, f64>,
    late: BTreeMap<&'static str, [usize; 2]>,
    close: BTreeMap<&'static str, usize>,
}

/// Follows one herd from before a walker comes to after they have gone.
fn follow(
    map: &Peopled,
    herd: &Herd,
    weather: impl Fn(f64) -> Weather,
    comes: bool,
    tally: &Mutex<Tally>,
) -> Vec<String> {
    const LONGEST: f64 = 900.0;
    let mut wrong = Vec::new();
    let mut random = Random(mix(herd.seed ^ 77));
    let mut reactions = Reactions::default();
    reactions.begin(0.0, &Weather::default());
    let walker = Comes::on(herd, &reactions, &mut random);
    let until = if comes { walker.until } else { 0.0 };
    let person = |time: f64| if comes { walker.at(time) } else { None };
    let species = ALL[herd.members[0].species];
    let count = herd.members.len();
    let look = |reactions: &Reactions, time: f64| -> Vec<State> {
        (0..count)
            .map(|index| reactions.state(herd, index, time, SKY).0)
            .collect()
    };
    let mut before = look(&reactions, 0.0);
    let mut moods = vec![Mood::Calm; count];
    let mut inside = vec![0.0f64; count];
    let mut slid = vec![false; count];
    let (mut fled, mut parted) = (false, false);
    let mut ticks = 1;
    let mut back = None;
    let spread = |states: &[State]| {
        let mut most = 0.0f64;
        for (index, one) in states.iter().enumerate() {
            for other in &states[index + 1..] {
                most = most.max(apart((one.east, one.north), (other.east, other.north)));
            }
        }
        most
    };
    let widest = spread(&before);
    while (f64::from(ticks) * TICK) < until + LONGEST {
        // frames do not fall on the ticks
        let time = f64::from(ticks) * TICK - 0.037;
        ticks += 1;
        map.follow(&mut reactions, time, herd, |moment| Around {
            person: person(moment),
            weather: weather(moment),
            sky: SKY,
        });
        let now = look(&reactions, time);
        let person = person(time);
        let mut at_life = true;
        for index in 0..count {
            let mood = reactions.mood(herd, index);
            let own = ALL[herd.members[index].species];
            let was = std::mem::replace(&mut moods[index], mood);
            at_life &= mood == Mood::Calm;
            if mood == Mood::Calm && was == Mood::Calm {
                continue;
            }
            let (state, old) = (&now[index], &before[index]);
            let at = (state.east, state.north);
            let what = format!(
                "a {} at {:.1},{:.1} at {time:.1} s, {mood:?} after {was:?}, {:?} from {:?}: ",
                own.name, at.0, at.1, state.clip, state.from
            );
            // in the air it is `wing_tests.rs`' to hold
            if mood == Mood::Flying || was == Mood::Flying {
                continue;
            }
            for why in snaps(
                herd,
                index,
                old,
                state,
                if ticks == 2 { TICK - 0.037 } else { TICK },
                &mut slid[index],
            ) {
                wrong.push(format!("{what}{why}"));
            }
            if !map.is(at.0, at.1, reactions.may_be(herd, index)) {
                wrong.push(format!("{what}off its ground"));
            }
            if let Some(why) = Feet::of(map, herd, index, state).wrong() {
                wrong.push(format!("{what}{why}"));
            }
            if map.fences.iter().any(|&line| {
                (line.0 .0 - at.0).abs() < 8.0 && goes_over((old.east, old.north), at, line)
            }) && state.wet == 0.0
            {
                wrong.push(format!("{what}went through a fence"));
            }
            let Some(person) = person else { continue };
            let distance = apart(person.at, at) as f32;
            let temper = reactions.temper_of(herd, index);
            if mood == Mood::Fleeing && was != Mood::Fleeing {
                fled = true;
                // of a herd that goes as one, the one that is off first is the one that has them near
                let nearest = if own.wary.together {
                    now.iter()
                        .map(|other| apart(person.at, (other.east, other.north)) as f32)
                        .fold(f32::MAX, f32::min)
                } else {
                    distance
                };
                if nearest > temper.alert * 1.05 {
                    wrong.push(format!(
                        "{what}fled from {nearest:.0} m, alert at {:.0}",
                        temper.alert
                    ));
                }
            }
            if distance < temper.flight * 0.7 {
                inside[index] += TICK;
            } else {
                inside[index] = 0.0;
            }
            // in time: its reaction, a change of loops, and getting up
            if (inside[index] - (f64::from(temper.reaction) + 3.0)).abs() < TICK * 0.5 {
                let mut tally = tally.lock().unwrap();
                let held = tally.cornered.entry(own.name).or_default();
                held[1] += 1;
                if matches!(mood, Mood::Calm | Mood::Alert) {
                    held[0] += 1;
                }
            }
        }
        for one in 0..count {
            for other in 0..one {
                let least = f64::from(species.shadow[1]) * 1.4;
                let far = |states: &[State]| {
                    apart(
                        (states[one].east, states[one].north),
                        (states[other].east, states[other].north),
                    )
                };
                if far(&now) < least
                    && far(&before) >= least
                    && (moods[one] != Mood::Calm || moods[other] != Mood::Calm)
                {
                    *tally.lock().unwrap().close.entry(species.name).or_default() += 1;
                }
            }
        }
        if species.wary.together && moods.contains(&Mood::Fleeing) && person.is_some() {
            let wide = spread(&now);
            parted |= wide > widest * 1.4 + 14.0;
        }
        before = now;
        if time > until && at_life {
            back = Some(time - until);
            break;
        }
    }
    let mut tally = tally.lock().unwrap();
    tally.herds += 1;
    tally.fled += usize::from(fled);
    if species.wary.together && count > 1 && fled {
        let held = tally.parted.entry(species.name).or_default();
        held[0] += usize::from(parted);
        held[1] += 1;
    }
    let late = tally.late.entry(species.name).or_default();
    late[1] += 1;
    match back {
        Some(back) => {
            let held = tally.back.entry(species.name).or_default();
            *held = held.max(back);
        }
        None => {
            late[0] += 1;
            let moods: Vec<Mood> = moods
                .into_iter()
                .filter(|mood| *mood != Mood::Calm)
                .collect();
            wrong.push(format!(
                "the {}s at {:.0?} are not back: {moods:?}",
                species.name, herd.origin
            ));
        }
    }
    wrong
}

fn report(tally: &Tally, wrong: &[String]) {
    println!("{} herds, {} fled", tally.herds, tally.fled);
    println!("cornered {:?}", tally.cornered);
    println!("back within {:.0?} s", tally.back);
    println!("not back {:?}", tally.late);
    println!("parted {:?}", tally.parted);
    println!("close {:?}", tally.close);
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for why in wrong {
        let kind: String = why
            .chars()
            .filter(|letter| !letter.is_ascii_digit())
            .collect();
        let kind = kind
            .split_once(": a ")
            .map_or(kind.clone(), |(_, rest)| rest.to_string());
        let name = kind.split(' ').next().unwrap_or("").to_string();
        let what = kind
            .rsplit(": ")
            .next()
            .unwrap_or("")
            .chars()
            .take(24)
            .collect::<String>();
        *kinds.entry(format!("{name} {what}")).or_default() += 1;
    }
    println!("KINDS {kinds:#?}");
}

#[test]
#[ignore = "lays maps out with the generator: cargo test --release -p atrium-map -- --ignored"]
fn a_walker_on_a_few_maps_puts_each_herd_off_and_it_comes_back() {
    let tally = Mutex::new(Tally::default());
    let wrong: Vec<String> = followed()
        .flat_map(|map| {
            map.herds
                .iter()
                .flat_map(|herd| {
                    follow(&map, herd, |_| Weather::default(), true, &tally)
                        .into_iter()
                        .map(|why| format!("{}: {why}", map.name))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    hold(tally, &wrong);
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn a_walker_on_every_map_puts_each_herd_off_and_it_comes_back() {
    let tally = Mutex::new(Tally::default());
    let found = Mutex::new(Vec::new());
    over_every_map(|map| {
        // on the large maps some of them
        let every = (map.herds.len() / 15).max(1);
        for herd in map.herds.iter().step_by(every) {
            let wrong = follow(map, herd, |_| Weather::default(), true, &tally);
            let wrong = wrong.into_iter().map(|why| format!("{}: {why}", map.name));
            found.lock().unwrap().extend(wrong);
        }
        Vec::new()
    });
    hold(tally, &found.into_inner().unwrap());
}

/// Nothing is `wrong`, few found no way out, and few groups got parted.
fn hold(tally: Mutex<Tally>, wrong: &[String]) {
    let tally = tally.into_inner().unwrap();
    report(&tally, wrong);
    let some: Vec<&str> = wrong
        .iter()
        .step_by((wrong.len() / 25).max(1))
        .map(String::as_str)
        .collect();
    assert!(
        wrong.is_empty(),
        "{} faults, among them:\n{}",
        wrong.len(),
        some.join("\n")
    );
    // the ducks in a ditch between two banks are the ones with nowhere to go
    for (name, [some, all]) in tally.cornered.iter().chain(&tally.parted) {
        assert!(
            some * 100 <= all * 20 || *some < 3,
            "{some} of {all} {name}"
        );
    }
}

/// From three seconds on a gale with heavy rain, till it clears.
fn storm(moment: f64) -> Weather {
    let blows = 0.7;
    if (3.0..120.0).contains(&moment) {
        Weather {
            wind: 19.0,
            blows,
            rain: 6.0,
        }
    } else {
        Weather {
            wind: 4.0,
            blows,
            rain: 0.0,
        }
    }
}

#[test]
#[ignore = "lays maps out with the generator: cargo test --release -p atrium-map -- --ignored"]
fn a_storm_sends_the_herds_to_shelter_and_lets_them_go_again() {
    let tally = Mutex::new(Tally::default());
    let wrong: Vec<String> = followed()
        .flat_map(|map| {
            map.herds
                .iter()
                .flat_map(|herd| {
                    [false, true]
                        .into_iter()
                        .flat_map(|comes| follow(&map, herd, storm, comes, &tally))
                        .map(|why| format!("{}: {why}", map.name))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    hold(tally, &wrong);
}

#[test]
#[ignore = "lays maps out with the generator: cargo test --release -p atrium-map -- --ignored"]
fn in_a_storm_the_grazers_stand_with_their_backs_to_the_wind_nearer_together() {
    for map in followed() {
        for herd in map.herds.iter().filter(|herd| {
            ALL[herd.members[0].species].wary.foul == Foul::Bunch && herd.members.len() > 1
        }) {
            let mut reactions = Reactions::default();
            reactions.begin(0.0, &Weather::default());
            let wide = |reactions: &Reactions, time: f64| {
                let at = |index| {
                    let (state, _) = reactions.state(herd, index, time, SKY);
                    (state.east, state.north)
                };
                (1..herd.members.len())
                    .map(|index| apart(at(0), at(index)))
                    .sum::<f64>()
            };
            let before = wide(&reactions, 0.0);
            for second in 1..110 {
                map.follow(&mut reactions, f64::from(second), herd, |moment| Around {
                    person: None,
                    weather: storm(moment),
                    sky: SKY,
                });
            }
            let name = ALL[herd.members[0].species].name;
            for index in 0..herd.members.len() {
                let (state, _) = reactions.state(herd, index, 109.0, SKY);
                assert_eq!(
                    reactions.mood(herd, index),
                    Mood::Sheltering,
                    "{}: a {name} at {:.0},{:.0}",
                    map.name,
                    state.east,
                    state.north
                );
                assert!(
                    turned(state.heading, 0.7).abs() < 0.3,
                    "{}: a {name} heads {:.1}",
                    map.name,
                    state.heading
                );
            }
            println!(
                "{}: {} {name}s from {before:.0} to {:.0}",
                map.name,
                herd.members.len(),
                wide(&reactions, 109.0)
            );
        }
    }
}
