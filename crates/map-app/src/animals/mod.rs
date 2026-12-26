//! The animals that live on the map: sheep and cows on its pastures, mallards, swans and geese on its waters, and
//! seldom seen a heron, a stork, a hare, a fox, roe deer and grey seals.
//! They belong to the map, not to the view: which live where follows from the ground (`herds.rs`), and what each
//! is doing at any moment from its herd, its own seed and the time (`behaviour.rs`), so the same map at the same
//! time shows the same animals, but for those a walker has come near to and the herds that sit out bad weather
//! (`reactions.rs`). README, "Animals".
//!
//! A species is one file (`sheep.rs`, ...) and its two models; `species.rs` lists them.

mod behaviour;
mod body;
mod brackish;
mod cow;
mod earshot;
#[cfg(test)]
mod feet_tests;
mod flight;
mod foul;
mod fox;
#[cfg(test)]
mod fresh_tests;
mod goose;
mod gpu;
#[cfg(test)]
mod ground_tests;
mod habitat;
mod hare;
mod herds;
mod heron;
mod mallard;
mod pose;
#[cfg(test)]
mod reaction_tests;
mod reactions;
mod roe_deer;
mod route;
mod seal;
#[cfg(test)]
mod shadow_tests;
mod sheep;
#[cfg(test)]
mod shore_tests;
#[cfg(test)]
mod skin_tests;
#[cfg(test)]
mod smooth_tests;
mod species;
mod stork;
mod swan;
#[cfg(test)]
mod tests;
mod view;
mod wary;
mod wing;
#[cfg(test)]
mod wing_tests;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use atrium_tiles::{Piece, Pieces};

pub use behaviour::Sky;
pub use foul::Weather;
pub(crate) use gpu::{Bodies, Painter, Pipelines, Target};
pub use habitat::Habitat;
pub use view::Drawing;
pub(crate) use view::Shadow;

use herds::Herd;
use reactions::{Around, Person, Reactions};
use species::{Clip, Species, ALL};

use crate::by_size::Steps;
use crate::camera::Eye;

/// What an animal is and does, for the probe.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Found {
    pub species: &'static str,
    pub doing: &'static str,
    pub east: f64,
    pub north: f64,
}

/// How many of each species live somewhere, by their names.
pub type Census = BTreeMap<&'static str, usize>;

/// One animal put down by hand to do one thing: a scenario's `animal:` line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    species: usize,
    at: (f64, f64),
    /// Radians counter-clockwise from east.
    heading: f32,
    doing: Clip,
}

impl Placed {
    /// `<species> at=east,north [heading=degrees] [doing=loop]`: the heading is where it faces as a compass
    /// says it (0 north, 90 east, the default), and it stands unless it is said to do something else.
    pub fn parse(text: &str) -> Result<Placed, String> {
        let mut words = text.split_whitespace();
        let name = words.next().ok_or("an animal has a species")?;
        let species = Species::named(name).ok_or_else(|| {
            let names = ALL.map(|species| species.name);
            format!("an animal is one of {}, not `{name}`", names.join(", "))
        })?;
        let (mut at, mut compass, mut doing) = (None, 90.0f64, Clip::Stand);
        for word in words {
            let (key, value) = word
                .split_once('=')
                .ok_or_else(|| format!("`{word}` is not `name=value`"))?;
            match key {
                "at" => {
                    let metres = |part: &str| part.parse::<f64>().ok().filter(|m| m.is_finite());
                    at = value
                        .split_once(',')
                        .and_then(|(east, north)| metres(east).zip(metres(north)));
                    if at.is_none() {
                        return Err(format!("at is east,north in metres, not `{value}`"));
                    }
                }
                "heading" => {
                    compass = value
                        .parse()
                        .ok()
                        .filter(|degrees: &f64| degrees.is_finite())
                        .ok_or_else(|| format!("heading is compass degrees, not `{value}`"))?;
                }
                "doing" => {
                    doing = Clip::named(value).ok_or_else(|| {
                        let names = Clip::ALL.map(Clip::name);
                        format!("doing is one of {}, not `{value}`", names.join(", "))
                    })?;
                }
                other => return Err(format!("`{other}` is not at, heading or doing")),
            }
        }
        Ok(Placed {
            species,
            at: at.ok_or("an animal has an `at=east,north`")?,
            heading: (90.0 - compass).to_radians() as f32,
            doing,
        })
    }
}

/// The habitat of a piece, to be given to the animals with its land.
pub fn habitat_of(pieces: &Pieces, piece: Piece) -> Option<Arc<Habitat>> {
    Habitat::of(pieces, piece).map(Arc::new)
}

/// The animals of the whole of `pieces`.
pub fn census(pieces: &Pieces) -> Census {
    let mut animals = Animals::default();
    for (piece, _) in pieces.fingerprints() {
        animals.insert(piece, habitat_of(pieces, piece));
    }
    animals.census()
}

/// The animals of the pieces that are loaded, and those put down by hand. The herds are made when they are
/// first asked for after the ground changed: once for all the pieces that arrived in between.
#[derive(Debug, Default)]
pub struct Animals {
    habitats: BTreeMap<Piece, Arc<Habitat>>,
    made: Mutex<Made>,
    placed: Vec<Herd>,
    /// A walker who goes by a scenario's word.
    walk: Option<Walk>,
    noticed: Mutex<Noticed>,
}

/// What there is to take notice of at a frame: a person on the ground, east and north, and the weather.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Notice {
    pub person: Option<(f64, f64)>,
    pub weather: Weather,
}

/// What the animals remember from frame to frame.
#[derive(Debug, Default)]
struct Noticed {
    reactions: Reactions,
    /// When the person was last seen, where, and how fast they went.
    person: Option<(f64, Person)>,
}

/// A walker who goes straight from one place to another and stands there: a scenario's `walker:` line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walk {
    from: (f64, f64),
    to: (f64, f64),
    /// Metres a second.
    speed: f64,
    /// When they set out, in seconds.
    starts: f64,
}

impl Walk {
    /// `from=east,north to=east,north [speed=1.4] [at=0]`.
    pub fn parse(text: &str) -> Result<Walk, String> {
        let number = |value: &str| value.parse::<f64>().ok().filter(|value| value.is_finite());
        let (mut from, mut to, mut speed, mut starts) = (None, None, 1.4, 0.0);
        for word in text.split_whitespace() {
            let (key, value) = word
                .split_once('=')
                .ok_or_else(|| format!("`{word}` is not `name=value`"))?;
            let wrong = || format!("{key} cannot be `{value}`");
            let place = || {
                value
                    .split_once(',')
                    .and_then(|(east, north)| number(east).zip(number(north)))
                    .ok_or_else(wrong)
            };
            match key {
                "from" => from = Some(place()?),
                "to" => to = Some(place()?),
                "speed" => {
                    speed = number(value)
                        .filter(|speed| *speed > 0.0)
                        .ok_or_else(wrong)?
                }
                "at" => starts = number(value).filter(|at| *at >= 0.0).ok_or_else(wrong)?,
                other => return Err(format!("`{other}` is not from, to, speed or at")),
            }
        }
        Ok(Walk {
            from: from.ok_or("a walker has a `from=east,north`")?,
            to: to.ok_or("a walker has a `to=east,north`")?,
            speed,
            starts,
        })
    }

    fn at(&self, time: f64) -> Person {
        let way = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let length = way.0.hypot(way.1).max(0.001);
        let gone = ((time - self.starts) * self.speed).clamp(0.0, length);
        let pace = if gone > 0.0 && gone < length {
            self.speed / length
        } else {
            0.0
        };
        Person {
            at: (
                self.from.0 + way.0 * gone / length,
                self.from.1 + way.1 * gone / length,
            ),
            goes: (way.0 * pace, way.1 * pace),
        }
    }
}

impl Noticed {
    /// What is round the animals at a moment about `time`, now that `notice` is; from the start of its walk where a
    /// scenario has a walker, and with nothing remembered where the time has jumped.
    fn around(
        &mut self,
        time: f64,
        walk: Option<Walk>,
        notice: Notice,
        sky: Sky,
    ) -> impl Fn(f64) -> Around {
        self.person = notice.person.map(|at| {
            let goes = match self.person {
                Some((then, last)) if time > then && time - then < 1.0 => {
                    let share = ((time - then) / PACE_SETTLES).min(1.0);
                    let settled = |from: f64, to: f64, went: f64| {
                        went + ((to - from) / (time - then) - went) * share
                    };
                    (
                        settled(last.at.0, at.0, last.goes.0),
                        settled(last.at.1, at.1, last.goes.1),
                    )
                }
                Some((then, last)) if time == then => last.goes,
                _ => (0.0, 0.0),
            };
            (time, Person { at, goes })
        });
        if !self.reactions.goes_on(time) {
            match walk {
                Some(_) => self.reactions.begin(0.0, &Weather::default()),
                None => self.reactions.begin(time, &notice.weather),
            }
        }
        let live = self.person;
        move |moment| Around {
            person: walk
                .map(|walk| walk.at(moment))
                .or(live.map(|(seen, person)| {
                    let ahead = moment - seen;
                    Person {
                        at: (
                            person.at.0 + person.goes.0 * ahead,
                            person.at.1 + person.goes.1 * ahead,
                        ),
                        ..person
                    }
                })),
            weather: notice.weather,
            sky,
        }
    }
}

/// How high a wood may be: the trees of a chunk without a habitat, in metres.
const MAY_BE_A_WOOD: f64 = 40.0;

/// How high over the ground what stands at a point reaches, in metres: a chunk nothing is known of may be a wood.
fn stands(habitats: &BTreeMap<Piece, Arc<Habitat>>, east: f64, north: f64) -> f64 {
    habitats
        .get(&Piece::at(east, north))
        .map_or(MAY_BE_A_WOOD, |habitat| habitat.top(east, north))
}

/// How long a person's speed takes to be believed, in seconds: a frame's is uneven.
const PACE_SETTLES: f64 = 0.25;

/// All the herds: the pieces' and those put down by hand.
fn all<'a>(made: &'a Made, placed: &'a [Herd]) -> impl Iterator<Item = &'a Herd> {
    made.herds
        .values()
        .flat_map(|(_, _, herds)| herds.iter())
        .chain(placed)
}

/// A piece's herds, with the signature of its fields and waters and the ground they were made from.
type PieceHerds = (u64, Arc<Habitat>, Arc<[Herd]>);

#[derive(Debug, Default)]
struct Made {
    /// Each piece's herds, with what they were made from.
    herds: BTreeMap<Piece, PieceHerds>,
    stale: bool,
}

impl Animals {
    /// The habitat of a piece that arrived, or none for one with no pasture and no water.
    pub fn insert(&mut self, piece: Piece, habitat: Option<Arc<Habitat>>) {
        match habitat {
            Some(habitat) => {
                self.habitats.insert(piece, habitat);
            }
            None => {
                self.habitats.remove(&piece);
            }
        }
        self.changed();
    }

    pub fn remove(&mut self, piece: Piece) {
        self.habitats.remove(&piece);
        self.changed();
    }

    fn changed(&mut self) {
        self.made
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .stale = true;
    }

    /// Puts one animal down by hand.
    pub fn place(&mut self, placed: &Placed) {
        let seed = habitat::mix(self.placed.len() as u64 ^ 0xA11);
        self.placed.push(Herd::placed(
            placed.species,
            placed.at,
            placed.heading,
            placed.doing,
            seed,
        ));
    }

    pub fn clear_placed(&mut self) {
        self.placed.clear();
    }

    /// The herds of the pieces, those whose ground, fields or waters changed made again.
    fn made(&self) -> MutexGuard<'_, Made> {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        if !std::mem::take(&mut made.stale) {
            return made;
        }
        let joined = herds::join(&self.habitats);
        let mut herds = BTreeMap::new();
        for (&piece, habitat) in &self.habitats {
            let signature = joined.signature(piece, habitat);
            let kept = made
                .herds
                .remove(&piece)
                .filter(|(held, ground, _)| *held == signature && Arc::ptr_eq(ground, habitat));
            herds.insert(
                piece,
                kept.unwrap_or_else(|| {
                    let of_piece = herds::of_piece(piece, habitat, &joined);
                    (signature, Arc::clone(habitat), of_piece.into())
                }),
            );
        }
        made.herds = herds;
        made
    }

    pub fn census(&self) -> Census {
        let mut census = Census::new();
        for herd in all(&self.made(), &self.placed) {
            for member in &herd.members {
                *census.entry(ALL[member.species].name).or_default() += 1;
            }
        }
        census
    }

    /// A walker who goes by a scenario's word, or none. Their walk begins at 0 seconds and is followed from there, so
    /// that a picture at a time shows what they brought about; so is the weather, which breaks then.
    pub fn set_walk(&mut self, walk: Option<Walk>) {
        self.walk = walk;
        self.noticed = Mutex::default();
    }

    fn noticed(&self) -> MutexGuard<'_, Noticed> {
        self.noticed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The frame's animals at `time`, once they have taken notice of what is round them until then.
    pub fn frame(
        &self,
        time: f64,
        eye: &Eye,
        steps: &Steps,
        ground: impl Fn(f64, f64) -> f64,
        sky: Sky,
        notice: Notice,
    ) -> Drawing {
        let made = self.made();
        let mut noticed = self.noticed();
        let around = noticed.around(time, self.walk, notice, sky);
        noticed.reactions.follow(
            time,
            || all(&made, &self.placed),
            around,
            &wing::Country {
                ground: &ground,
                stands: &|east, north| stands(&self.habitats, east, north),
            },
            |herd, reach| view::herd_seen(herd, reach, eye, steps, &ground).is_some(),
        );
        let herds = all(&made, &self.placed);
        view::frame(herds, &noticed.reactions, time, eye, steps, ground, sky)
    }

    /// Whether any animal is large enough on the screen to be drawn: while one is, the picture moves.
    pub fn any_seen(&self, eye: &Eye, steps: &Steps, ground: impl Fn(f64, f64) -> f64) -> bool {
        let noticed = self.noticed();
        all(&self.made(), &self.placed).any(|herd| {
            view::herd_seen(herd, noticed.reactions.reach(herd), eye, steps, &ground).is_some()
        })
    }

    /// The animal at a point at `time`, if one is there.
    pub fn at(&self, east: f64, north: f64, time: f64, sky: Sky) -> Option<Found> {
        let made = self.made();
        let reactions = &self.noticed().reactions;
        let mut nearest: Option<(f64, Found)> = None;
        for herd in all(&made, &self.placed) {
            if (herd.origin.0 - east).hypot(herd.origin.1 - north)
                > f64::from(reactions.reach(herd)) + 3.0
            {
                continue;
            }
            for member in 0..herd.members.len() {
                let (state, present) = reactions.state(herd, member, time, sky);
                let species = ALL[herd.members[member].species];
                let present = reactions
                    .aloft(herd, member, time)
                    .map_or(present, |up| present.max(up.moment.flying.seen as f32));
                let off = (state.east - east).hypot(state.north - north);
                if off <= f64::from(species.length) * 0.6
                    && present > 0.5
                    && nearest.is_none_or(|(held, _)| off < held)
                {
                    nearest = Some((
                        off,
                        Found {
                            species: species.name,
                            doing: reactions
                                .doing(herd, member)
                                .unwrap_or(behaviour::doing(&state)),
                            east: state.east,
                            north: state.north,
                        },
                    ));
                }
            }
        }
        nearest.map(|(_, found)| found)
    }
}
