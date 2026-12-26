//! What an animal is: its models, its size, how it moves and where it lives. Each species is one file holding
//! one [`Species`] and its two models; a new animal is such a file, its models and its line in [`ALL`].
//!
//! Sizes and speeds are metres and metres a second. Where a figure is by eye the species' file says so; the
//! README's "Animals" has the sources of the others.

use std::sync::OnceLock;

use serde_json::Value;

use super::wary::Wary;
use crate::model::File;

/// Every species, in the order instances are drawn in and counts are given.
/// Each is a `static`: as a `const` its models were in the program once for every place that names this list.
pub const ALL: [&Species; 12] = [
    &super::sheep::SPECIES,
    &super::cow::SPECIES,
    &super::mallard::DRAKE,
    &super::mallard::DUCK,
    &super::swan::SPECIES,
    &super::goose::SPECIES,
    &super::heron::SPECIES,
    &super::stork::SPECIES,
    &super::hare::SPECIES,
    &super::fox::SPECIES,
    &super::roe_deer::SPECIES,
    &super::seal::SPECIES,
];

pub struct Species {
    pub name: &'static str,
    /// The model drawn close, and the light one drawn small.
    pub near: &'static [u8],
    pub far: &'static [u8],
    /// The picture some of them have in place of the model's own.
    pub other_coat: Option<Coat>,
    /// Nose to tail: how large it is on the screen.
    pub length: f32,
    /// The soft shadow under it: half its length and half its width.
    pub shadow: [f32; 2],
    /// A bird turns its head in quick steps, a mammal in one glide.
    pub bird: bool,
    pub walk_speed: f32,
    /// A grazing step (0 for one that does not graze).
    pub graze_speed: f32,
    /// Paddling (0 for one that does not swim).
    pub swim_speed: f32,
    /// Degrees a second.
    pub turn_rate: f32,
    /// Between the middles of two of a group at rest.
    pub spacing: f32,
    /// How far each strays from its own place in the group.
    pub wander: f32,
    /// Sizes differ by up to this share either way.
    pub size_spread: f32,
    pub home: Home,
    /// The bird of the sky it is in the air, if there is a model of it flying: it takes wing from a walker (`wing.rs`).
    pub flies: Option<crate::birds::Species>,
    /// How it takes a walker and bad weather (`wary.rs`).
    pub wary: Wary,
}

/// A second coat of a species on the same models: its picture (a PNG file) and the share of the animals that have it.
pub struct Coat {
    pub picture: &'static [u8],
    pub share: f32,
}

/// Where a species lives and how many of it there are.
pub enum Home {
    /// A flock or herd on a pasture field, `per_hectare` of it (the published range), on a field of at least
    /// `least_hectares`. A field holds one of these species, picked by `share` among those it is large enough
    /// for.
    Pasture {
        per_hectare: [f32; 2],
        least_hectares: f32,
        share: f32,
    },
    /// A flock on a pasture beside a water of at least `water_square_metres`, walking into it too; such a field
    /// is theirs with `share`, before the pasture species are asked.
    Waterside {
        per_hectare: [f32; 2],
        least_hectares: f32,
        water_square_metres: f32,
        share: f32,
    },
    /// Groups on any fresh water, one for each `square_metres_a_group` of it, of 2 to `most` birds, a drake and
    /// duck first (`mate`, the index in [`ALL`] of the duck).
    Flocks {
        square_metres_a_group: f32,
        most: u32,
        mate: usize,
    },
    /// Placed with the species that names it as its mate.
    Mate,
    /// A pair on a fresh water of at least `least_square_metres`, and one more pair for each
    /// `square_metres_a_pair` of it past that, on a water with `share`.
    Pairs {
        least_square_metres: f32,
        square_metres_a_pair: f32,
        share: f32,
    },
    /// A few animals of their own, seldom seen: of each `span` by `span` pieces one, picked by where they are, may
    /// hold a group of `group` of them, with `share`, if it has at least `least_samples` square metres of `ground`
    /// (`habitat`). It looks at its own piece only, so a painted piece changes only its own.
    Territory {
        ground: u16,
        span: i32,
        share: f32,
        group: [u32; 2],
        least_samples: u32,
        /// How long one of its rounds is, about, in seconds.
        round: f32,
        /// What it does between rounds.
        rest: Clip,
        /// The share of them out in the middle of the day; at dawn, at dusk and by night all are.
        out_at_noon: f32,
        /// What it does, each with its weight against the others.
        deeds: &'static [(f32, Deed)],
    },
}

/// One thing an animal of a territory does, for a time picked between two.
#[derive(Debug, Clone, Copy)]
pub enum Deed {
    /// Stays where it is in a loop, seconds.
    Stay(Clip, [f32; 2]),
    /// Goes so many metres in a walking loop, so many times as fast as that loop's speed.
    Move(Clip, [f32; 2], f32),
    /// Lies down, lies for so many seconds and gets up.
    Lie([f32; 2]),
}

/// What the rig wrote on the model's skeleton (`scripts/rig-animal.py`, `rig-wild.py`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measures {
    pub stride_walk: f32,
    pub stride_graze: f32,
    /// The stride of its run, 0 for one that has none (`scripts/run-gait.py`).
    pub stride_run: f32,
    /// How high above its feet the water stands when it swims.
    pub waterline: f32,
    /// How high it stands, to the top of its head.
    pub height: f32,
}

impl Species {
    /// The model's own stride and waterline, read once.
    pub fn measures(&self) -> Measures {
        static READ: [OnceLock<Measures>; ALL.len()] = [const { OnceLock::new() }; ALL.len()];
        *READ[self.index()]
            .get_or_init(|| read_measures(self.near).expect("the built-in animals are rigged"))
    }

    pub fn swims(&self) -> bool {
        self.swim_speed > 0.0
    }

    pub fn index(&self) -> usize {
        ALL.iter()
            .position(|species| species.name == self.name)
            .expect("every species is in the list")
    }

    pub fn named(name: &str) -> Option<usize> {
        ALL.iter().position(|species| species.name == name)
    }
}

fn read_measures(bytes: &[u8]) -> Result<Measures, String> {
    let file = File::read(bytes)?;
    let extras = file.json["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|node| &node["extras"])
        .find(|extras| extras["stride_walk"].is_number())
        .ok_or("no node says its strides")?;
    let number = |name: &str| {
        extras
            .get(name)
            .and_then(Value::as_f64)
            .map(|number| number as f32)
            .ok_or(format!("it says no {name}"))
    };
    // glTF's y is up
    let position = file.json["meshes"][0]["primitives"][0]["attributes"]["POSITION"]
        .as_u64()
        .ok_or("it has no points")?;
    let height = file.json["accessors"][position as usize]["max"][1]
        .as_f64()
        .ok_or("it does not say its bounds")?;
    Ok(Measures {
        height: height as f32,
        stride_walk: number("stride_walk")?,
        stride_graze: number("stride_graze")?,
        stride_run: number("stride_run").unwrap_or(0.0),
        waterline: number("waterline")?,
    })
}

/// A loop of the rig, in the order its poses are baked in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clip {
    Stand,
    Walk,
    Graze,
    GrazeWalk,
    Look,
    LieDown,
    Lie,
    Swim,
    Float,
    Dabble,
    Preen,
    Sleep,
    /// A stab of a heron's or a stork's bill at the ground or the water.
    Strike,
    /// A gallop, a bound: what a four-legged animal flees in.
    Run,
}

impl Clip {
    /// The loop a word names, case and hyphens aside.
    pub fn named(word: &str) -> Option<Clip> {
        let word = word.replace('-', "");
        Clip::ALL
            .into_iter()
            .find(|clip| clip.name().eq_ignore_ascii_case(&word))
    }

    pub const ALL: [Clip; 14] = [
        Clip::Stand,
        Clip::Walk,
        Clip::Graze,
        Clip::GrazeWalk,
        Clip::Look,
        Clip::LieDown,
        Clip::Lie,
        Clip::Swim,
        Clip::Float,
        Clip::Dabble,
        Clip::Preen,
        Clip::Sleep,
        Clip::Strike,
        Clip::Run,
    ];

    /// The name the model gives it.
    pub fn name(self) -> &'static str {
        match self {
            Clip::Stand => "Stand",
            Clip::Walk => "Walk",
            Clip::Graze => "Graze",
            Clip::GrazeWalk => "GrazeWalk",
            Clip::Look => "Look",
            Clip::LieDown => "LieDown",
            Clip::Lie => "Lie",
            Clip::Swim => "Swim",
            Clip::Float => "Float",
            Clip::Dabble => "Dabble",
            Clip::Preen => "Preen",
            Clip::Sleep => "Sleep",
            Clip::Strike => "Strike",
            Clip::Run => "Run",
        }
    }

    /// How long one round of a loop takes, in seconds (the walking ones go by the distance walked, `LieDown`
    /// is once). The rig's clips are made this long.
    pub fn period(self) -> f64 {
        match self {
            Clip::Stand => 6.0,
            Clip::Walk | Clip::GrazeWalk | Clip::Run => 1.0,
            Clip::Graze => 4.0,
            Clip::Look => 8.0,
            Clip::LieDown => 3.0,
            Clip::Lie => 5.0,
            Clip::Swim => 1.6,
            Clip::Float => 8.0,
            Clip::Dabble => 4.0,
            Clip::Preen => 6.0,
            Clip::Sleep => 6.0,
            Clip::Strike => 2.5,
        }
    }

    /// How many poses of it are baked: enough that its fastest part (a preening bird's nibbling, eleven times a
    /// round) has four to each of its turns.
    pub fn keys(self) -> u32 {
        match self {
            Clip::Stand => 24,
            Clip::Walk | Clip::GrazeWalk => 12,
            Clip::Graze => 40,
            Clip::Look => 32,
            Clip::LieDown => 12,
            Clip::Lie => 40,
            Clip::Swim => 12,
            Clip::Float => 40,
            Clip::Dabble => 32,
            Clip::Preen => 48,
            Clip::Sleep => 8,
            Clip::Strike => 32,
            // a foot is down a tenth of a stride
            Clip::Run => 24,
        }
    }

    /// Whether it is played once from start to end rather than round and round.
    pub fn once(self) -> bool {
        self == Clip::LieDown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_species_reads_its_own_measures_and_its_name() {
        for (index, species) in ALL.iter().enumerate() {
            let measures = species.measures();
            assert_eq!(species.index(), index, "{}", species.name);
            assert_eq!(Species::named(species.name), Some(index));
            assert!(
                (0.05..2.0).contains(&measures.stride_walk)
                    && measures.stride_graze < measures.stride_walk,
                "{}: {measures:?}",
                species.name
            );
            assert_eq!(
                species.swims(),
                measures.waterline > 0.0,
                "{}",
                species.name
            );
        }
    }
}
