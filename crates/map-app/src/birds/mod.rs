//! The birds that fly over the map: each species a model of Pascal's made light in Blender and given a skeleton
//! and clips (`scripts/rig-bird.py`), drawn with its own picture as a landmark is. A herring gull, a buzzard, a
//! carrion crow and a white stork, each flying its own way (`habit.rs`): a gull's visit (`flight.rs`), a
//! soarer's thermal and glide and a crow's way across (`course.rs`). The birds of the sky come into the window
//! while the map is seen from afar (`sky.rs`), the species by what is under it (`choice.rs`), and a scenario of
//! the bench may put one over a place by hand. Every frame a bird's model is posed for that moment and its
//! points worked out on the processor (`crate::skeleton`). Each species' model and numbers are in a file of its
//! own; this one places them. Pure: the triangles are a function of the birds, the wind and the time.

mod buzzard;
mod carrion_crow;
mod choice;
mod course;
mod earshot;
mod flight;
mod habit;
mod herring_gull;
mod outing;
mod sky;
mod white_stork;

use crate::skeleton::Rigged;
pub use choice::Underfoot;
pub use earshot::within_earshot;
use outing::{Afoot, Grounded};
pub use outing::{Moment, Outing, Wish};
use sky::InSight;
pub use sky::{Called, Comes, Sky, View};

use std::sync::{Arc, OnceLock};

use crate::model::ModelledVertex;
use crate::shadow_bar::Bar;
use flight::Returning;
use habit::Habit;

/// A species of bird that flies over the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species {
    HerringGull,
    Buzzard,
    CarrionCrow,
    WhiteStork,
}

/// How many times life size a bird of the sky is drawn, at least and at most, unless a call for one says
/// otherwise: each bird has a size of its own between the two, as birds seen from above are larger and smaller
/// by how high each flies. In the game Pascal found life size "to small" and three times "better", then
/// "between live size and 3x is good", and then: "1.5x and 3.5x or something is fine as well just change sizes
/// up bit once a while they dont all are at same height right" (2026-12-17). One range for all, so a stork is
/// as much larger than a crow as it is.
const DRAWN_AT: [f64; 2] = [1.5, 3.5];

/// The size a bird is drawn at whose own number, from 0 up to 1, is `share`.
fn drawn(share: f64) -> f64 {
    DRAWN_AT[0] + (DRAWN_AT[1] - DRAWN_AT[0]) * share
}

/// How a species is made and flies: its name in a scenario, its model with its skeleton and clips (`Glide`,
/// `Flap` and, for one that soars with a wing of its own for it, `Soar`, each a loop: `scripts/rig-bird.py`),
/// its wingspan in metres and how it flies.
struct Form {
    name: &'static str,
    model: &'static [u8],
    span: f64,
    /// How one that also stands on the map as an animal takes off and lands (`outing.rs`): its model has the clips
    /// `Reach`, `Run` and `Fold` besides (`scripts/bird-afoot.py`).
    grounded: Option<Grounded>,
    habit: Habit,
}

impl Species {
    pub const ALL: [Species; 4] = [
        Species::HerringGull,
        Species::Buzzard,
        Species::CarrionCrow,
        Species::WhiteStork,
    ];

    /// The name a scenario and a tool call it by.
    pub fn name(self) -> &'static str {
        self.form().name
    }

    pub fn named(name: &str) -> Option<Species> {
        Species::ALL
            .into_iter()
            .find(|species| species.name() == name)
    }

    /// The species' names, as a list for a message.
    pub fn names() -> String {
        Species::ALL.map(Species::name).join(", ")
    }

    fn form(self) -> &'static Form {
        match self {
            Species::HerringGull => &herring_gull::FORM,
            Species::Buzzard => &buzzard::FORM,
            Species::CarrionCrow => &carrion_crow::FORM,
            Species::WhiteStork => &white_stork::FORM,
        }
    }
}

/// The model of a species with its skeleton and clips, read once.
pub fn rigged(species: Species) -> &'static Rigged {
    static READ: [OnceLock<Rigged>; Species::ALL.len()] =
        [const { OnceLock::new() }; Species::ALL.len()];
    READ[species as usize].get_or_init(|| {
        let form = species.form();
        Rigged::read(form.model).unwrap_or_else(|why| {
            panic!(
                "the {} model in the program does not read: {why}",
                form.name
            )
        })
    })
}

/// A bird put over a place of the map by hand: it comes to fly there, goes, and comes again
/// (`flight::Returning`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bird {
    species: Species,
    /// The place it flies over, in metres east and north.
    place: [f64; 2],
    /// How high it flies, in the map's metres up.
    up: f64,
    /// The radius of its circles, in metres; nothing to a bird that does not circle.
    radius: f64,
    /// The heading a bird that passes comes on, as an angle from east, counter-clockwise; each visit's own
    /// when not said.
    heading: Option<f64>,
}

impl Bird {
    /// `herring-gull at=30,-20 up=25 radius=40`: a bird of a species that comes to soar in circles of a radius
    /// in metres over a place, at a height in the map's metres. A carrion crow does not circle: it passes over
    /// the place, on a compass heading in degrees if said (`carrion-crow at=30,-20 up=12 heading=90`).
    pub fn parse(text: &str) -> Result<Bird, String> {
        let mut words = text.split_whitespace();
        let name = words.next().ok_or("a bird has a species")?;
        let species = Species::named(name)
            .ok_or_else(|| format!("a bird is one of {}, not `{name}`", Species::names()))?;
        let circles = species.form().habit.circles_round().is_some();
        let (mut at, mut up, mut radius, mut heading) = (None, None, None, None);
        for word in words {
            let (key, value) = word
                .split_once('=')
                .ok_or_else(|| format!("`{word}` is not `name=value`"))?;
            let number = |what: &str| {
                value
                    .parse::<f64>()
                    .ok()
                    .filter(|number| number.is_finite())
                    .ok_or_else(|| format!("{key} is {what}, not `{value}`"))
            };
            match key {
                "at" => {
                    let not_a_place = || format!("at is east,north in metres, not `{value}`");
                    let (east, north) = value.split_once(',').ok_or_else(not_a_place)?;
                    let metres = |part: &str| {
                        part.parse::<f64>()
                            .ok()
                            .filter(|metres| metres.is_finite())
                            .ok_or_else(not_a_place)
                    };
                    at = Some([metres(east)?, metres(north)?]);
                }
                "up" => up = Some(number("metres")?),
                "radius" if circles => {
                    radius = Some(
                        number("metres over 0")
                            .ok()
                            .filter(|radius| *radius > 0.0)
                            .ok_or_else(|| format!("radius is metres over 0, not `{value}`"))?,
                    );
                }
                "radius" => return Err(format!("a {name} does not circle: it has no radius")),
                "heading" if !circles => {
                    // a compass heading, clockwise from north, as an angle from east, counter-clockwise
                    heading = Some((90.0 - number("degrees from north")?).to_radians());
                }
                other => return Err(format!("`{other}` is not at, up, radius or heading")),
            }
        }
        Ok(Bird {
            species,
            place: at.ok_or("a bird has an `at=east,north`")?,
            up: up.ok_or("a bird has an `up=` in metres")?,
            radius: match radius {
                Some(radius) => radius,
                None if circles => return Err("a bird has a `radius=` in metres".to_owned()),
                None => 0.0,
            },
            heading,
        })
    }

    /// Where it is `seconds` into its flight, which begins as it first comes into sight, and how long it has
    /// been in sight; nothing while it is out of sight.
    fn at(&self, seconds: f64, wind: [f64; 2]) -> Option<(flight::Flying, f64)> {
        let habit = &self.species.form().habit;
        let returning = Returning {
            place: self.place,
            period: habit.period(self.radius),
        };
        let (number, into) = returning.now(seconds);
        let flight = habit.by_hand(self.place, self.up, self.radius, self.heading, |salt| {
            flight::chance(self.place, number, salt)
        });
        Some((flight.at(into, wind)?, into))
    }
}

/// The birds in the air at a moment.
#[derive(Debug, Default)]
pub struct InTheAir {
    /// By species, the triangles of all of that species that are in sight, species with none left out.
    pub drawn: Vec<(Species, Arc<[ModelledVertex]>)>,
    /// What casts their shadows by the sun: the plates of each (`Rigged::plates`).
    pub casting: Vec<Bar>,
}

/// An animal of the map that is up in the air, or running to be (`Outing`), as it is drawn: at its own size, on its
/// way back to where it lives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aloft {
    pub species: Species,
    pub moment: Moment,
    /// How long it has been gone, in seconds.
    pub into: f64,
    /// How many times its species' size it is.
    pub size: f64,
    /// How light its own coat is, 1 in the middle.
    pub coat: f64,
}

impl Aloft {
    /// Whether it still runs, or runs again.
    #[cfg(test)]
    pub fn on_the_ground(&self) -> bool {
        self.moment.afoot.runs == 1.0
    }

    /// How high its feet are over ground at a level, in metres.
    pub fn over(&self, ground: f64) -> f64 {
        (self.moment.feet[2] - ground).max(0.0)
    }
}

/// The birds as they are in the air `seconds` into the living water's time, in a wind (how far the air moves
/// east and north, in metres a second), those put there by hand, those of the sky and
/// the animals of the map that are `aloft`.
pub fn flying(
    birds: &[Bird],
    sky: &Sky,
    aloft: &[Aloft],
    seconds: f64,
    wind: [f64; 2],
) -> InTheAir {
    let in_sight: Vec<InSight> = birds
        .iter()
        .filter_map(|bird| {
            let (flying, into) = bird.at(seconds, wind)?;
            Some(InSight {
                species: bird.species,
                flying,
                into,
                // its height is said, so it is not one of the higher or the lower: the middle size
                size: drawn(0.5),
                afoot: Afoot::default(),
                coat: 1.0,
            })
        })
        .chain(sky.flying(seconds))
        .chain(aloft.iter().map(|animal| {
            InSight {
                species: animal.species,
                flying: animal.moment.flying,
                into: animal.into,
                size: animal.size,
                afoot: animal.moment.afoot,
                coat: animal.coat
                    * animal
                        .species
                        .form()
                        .grounded
                        .map_or(1.0, |grounded| grounded.white),
            }
        }))
        .collect();
    let mut casting = Vec::new();
    let drawn = Species::ALL
        .into_iter()
        .filter_map(|species| {
            let mut triangles = Vec::new();
            for bird in in_sight.iter().filter(|bird| bird.species == species) {
                placed(bird, &mut triangles, &mut casting);
            }
            (!triangles.is_empty()).then(|| (species, Arc::from(triangles)))
        })
        .collect();
    InTheAir { drawn, casting }
}

/// The triangles of a bird in sight: its model, as many times life size as it is drawn, in the pose of
/// that moment (its glide, as much of it its soaring wing as it spreads, with as much of its wingbeat mixed in
/// as it is flapping, each bird's wings keeping their own time from when it came), rolled by its bank about the way it flies, turned to its heading and put
/// where it is. The model's axes are glTF's with its bill to -z: x is its right wing, y its back. It is lit as
/// a landmark is (`landmarks::lit`), and how much of it is seen is its colour's alpha (`modelled_main` in
/// `shader.wgsl`).
fn placed(bird: &InSight, triangles: &mut Vec<ModelledVertex>, casting: &mut Vec<Bar>) {
    let (flying, into) = (&bird.flying, bird.into);
    let rigged = rigged(bird.species);
    let clip = |name: &str| {
        rigged
            .clip(name)
            .unwrap_or_else(|| panic!("a bird's model has a clip `{name}`"))
    };
    let seen = (flying.seen * 255.0).round() as u8;
    let mut held = rigged.pose(clip("Glide"), into);
    if flying.spread > 0.0 {
        held = held.mixed(&rigged.pose(clip("Soar"), into), flying.spread as f32);
    }
    let mut pose = held.mixed(
        &rigged.pose(clip("Flap"), flying.beat),
        flying.flapping as f32,
    );
    // a bird of the sky is never on its feet, and may have no clips for it
    let Afoot {
        reaches,
        runs,
        stride,
        folded,
    } = bird.afoot;
    for (name, seconds, share) in [
        ("Reach", 0.0, reaches),
        ("Run", stride, runs),
        ("Fold", 0.0, folded),
    ] {
        if share > 0.0 {
            pose = rigged.overlaid(pose, clip(name), seconds, share as f32);
        }
    }
    let (bank_sin, bank_cos) = flying.bank.sin_cos();
    let (heading_sin, heading_cos) = flying.heading.sin_cos();
    // a way in the model's axes, as east, north and up
    let turned = |[x, y, z]: [f64; 3]| {
        let (right, up, forward) = (x * bank_cos - y * bank_sin, x * bank_sin + y * bank_cos, -z);
        [
            forward * heading_cos + right * heading_sin,
            forward * heading_sin - right * heading_cos,
            up,
        ]
    };
    // over a whole map seen from far up a bird is drawn many times life size, and its shadow would lie among
    // the trees as large as one of them: it fades out past the sizes birds are drawn at elsewhere
    let casts = (2.0 - bird.size / DRAWN_AT[1]).clamp(0.0, 1.0) * flying.seen;
    let carried = |way: [f32; 3]| turned(way.map(|part| f64::from(part) * bird.size));
    let plates = (casts > 0.0).then(|| rigged.plates(&pose));
    casting.extend(plates.into_iter().flatten().map(|plate| {
        let middle = carried(plate.middle);
        Bar {
            middle: [0, 1, 2].map(|axis| (flying.at[axis] + middle[axis]) as f32),
            half: plate.half.map(|half| carried(half).map(|part| part as f32)),
            strength: casts as f32,
            // (none of it on the bird itself)
            clear: (bird.species.form().span * bird.size) as f32,
        }
    }));
    let points: Vec<ModelledVertex> = rigged
        .skinned(&pose)
        .iter()
        .map(|point| {
            let out = turned(point.position.map(|part| f64::from(part) * bird.size));
            ModelledVertex {
                position: [0, 1, 2].map(|axis| (flying.at[axis] + out[axis]) as f32),
                uv: point.uv,
                colour: {
                    let [keeps, white, spare, _] =
                        crate::landmarks::lit(turned(point.normal.map(f64::from)));
                    let coat = |share: u8| (f64::from(share) * bird.coat).round() as u8;
                    [coat(keeps), coat(white), spare, seen]
                },
            }
        })
        .collect();
    triangles.extend(
        rigged
            .model
            .triangles
            .iter()
            .flat_map(|triangle| triangle.map(|index| points[index as usize])),
    );
}

#[cfg(test)]
mod tests;
