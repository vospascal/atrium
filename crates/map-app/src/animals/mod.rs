//! The animals that live on the map: sheep and cows on its pastures, mallards, swans and geese on its waters, and
//! seldom seen a heron, a stork, a hare, a fox, roe deer and grey seals.
//! They belong to the map, not to the view: which live where follows from the ground (`herds.rs`), and what each
//! is doing at any moment from its herd, its own seed and the time (`behaviour.rs`), so the same map at the same
//! time shows the same animals. README, "Animals".
//!
//! A species is one file (`sheep.rs`, ...) and its two models; `species.rs` lists them.

mod behaviour;
mod cow;
mod fox;
mod goose;
mod gpu;
mod habitat;
mod hare;
mod herds;
mod heron;
mod mallard;
mod pose;
mod roe_deer;
mod route;
mod seal;
mod sheep;
mod species;
mod stork;
mod swan;
#[cfg(test)]
mod tests;
mod view;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use atrium_tiles::{Piece, Pieces};

pub use behaviour::Sky;
pub(crate) use gpu::{Painter, Target};
pub use habitat::Habitat;
pub use view::Drawing;
pub(crate) use view::Shadow;

use herds::Herd;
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

    fn all<'a>(&'a self, made: &'a Made) -> impl Iterator<Item = &'a Herd> {
        made.herds
            .values()
            .flat_map(|(_, _, herds)| herds.iter())
            .chain(&self.placed)
    }

    pub fn census(&self) -> Census {
        let mut census = Census::new();
        for herd in self.all(&self.made()) {
            for member in &herd.members {
                *census.entry(ALL[member.species].name).or_default() += 1;
            }
        }
        census
    }

    /// The frame's animals at `time`.
    pub fn frame(
        &self,
        time: f64,
        eye: &Eye,
        steps: &Steps,
        ground: impl Fn(f64, f64) -> f64,
        sky: Sky,
    ) -> Drawing {
        view::frame(self.all(&self.made()), time, eye, steps, ground, sky)
    }

    /// Whether any animal is large enough on the screen to be drawn: while one is, the picture moves.
    pub fn any_seen(&self, eye: &Eye, steps: &Steps, ground: impl Fn(f64, f64) -> f64) -> bool {
        self.all(&self.made())
            .any(|herd| view::herd_seen(herd, eye, steps, &ground).is_some())
    }

    /// The animal at a point at `time`, if one is there.
    pub fn at(&self, east: f64, north: f64, time: f64, sky: Sky) -> Option<Found> {
        let made = self.made();
        let mut nearest: Option<(f64, Found)> = None;
        for herd in self.all(&made) {
            if (herd.origin.0 - east).hypot(herd.origin.1 - north) > f64::from(herd.reach) + 3.0 {
                continue;
            }
            for member in 0..herd.members.len() {
                let state = behaviour::state(herd, member, time);
                let species = ALL[herd.members[member].species];
                let off = (state.east - east).hypot(state.north - north);
                if off <= f64::from(species.length) * 0.6
                    && behaviour::presence(herd, &state, sky) > 0.5
                    && nearest.is_none_or(|(held, _)| off < held)
                {
                    nearest = Some((
                        off,
                        Found {
                            species: species.name,
                            doing: behaviour::doing(&state),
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
