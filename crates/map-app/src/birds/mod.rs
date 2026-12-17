//! The birds that fly over the map: each species a model of Pascal's made light in Blender and given a skeleton
//! and two clips, a glide and a wingbeat (`scripts/rig-bird.py`), drawn with its own picture as a landmark is.
//! A bird flies a path in the map's wind (`flight.rs`), and every frame its model is posed for that moment and
//! its points worked out on the processor (`skeleton.rs`): a gull is 600 triangles, and a flock of them is
//! little work. Each species' model and numbers are in a file of its own; this one places them. Pure: the
//! triangles are a function of the birds, the wind and the time.

mod flight;
mod herring_gull;
mod skeleton;

pub use skeleton::Rigged;

use std::sync::{Arc, OnceLock};

use crate::model::ModelledVertex;
use flight::Soaring;

/// A species of bird that flies over the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species {
    HerringGull,
}

/// How a species is made and flies: its name in a scenario, its model with its skeleton and clips (`Glide`
/// and `Flap`, each a loop: `scripts/rig-bird.py`), how fast it flies through the air circling without a
/// wingbeat and flapping on a straight leg, in metres a second, and how many times it goes round over a place
/// before it leaves.
struct Form {
    name: &'static str,
    model: &'static [u8],
    soars_at: f64,
    travels_at: f64,
    turns: f64,
}

impl Species {
    pub const ALL: [Species; 1] = [Species::HerringGull];

    fn form(self) -> &'static Form {
        match self {
            Species::HerringGull => &herring_gull::FORM,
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

/// A bird that soars in circles over a place of the map, and over a second one if it has one, flying between
/// them (`flight::Soaring`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bird {
    species: Species,
    /// The places it soars over, in metres east and north: the same twice if it has one.
    places: [[f64; 2]; 2],
    /// How high it flies, in the map's metres up.
    up: f64,
    /// The radius of its circles, in metres.
    radius: f64,
}

impl Bird {
    /// `herring-gull at=30,-20 up=25 radius=40 to=150,-20`: a bird of a species soaring in circles of a radius
    /// in metres over a place, at a height in the map's metres, and flying to a second place and back if it is
    /// given one (`to`).
    pub fn parse(text: &str) -> Result<Bird, String> {
        let mut words = text.split_whitespace();
        let name = words.next().ok_or("a bird has a species")?;
        let species = Species::ALL
            .into_iter()
            .find(|species| species.form().name == name)
            .ok_or_else(|| {
                let names: Vec<&str> = Species::ALL.iter().map(|one| one.form().name).collect();
                format!("a bird is one of {}, not `{name}`", names.join(", "))
            })?;
        let (mut at, mut to, mut up, mut radius) = (None, None, None, None);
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
            let place = || {
                let not_a_place = || format!("{key} is east,north in metres, not `{value}`");
                let (east, north) = value.split_once(',').ok_or_else(not_a_place)?;
                let metres = |part: &str| {
                    part.parse::<f64>()
                        .ok()
                        .filter(|metres| metres.is_finite())
                        .ok_or_else(not_a_place)
                };
                Ok::<_, String>([metres(east)?, metres(north)?])
            };
            match key {
                "at" => at = Some(place()?),
                "to" => to = Some(place()?),
                "up" => up = Some(number("metres")?),
                "radius" => {
                    radius = Some(
                        number("metres over 0")
                            .ok()
                            .filter(|radius| *radius > 0.0)
                            .ok_or_else(|| format!("radius is metres over 0, not `{value}`"))?,
                    );
                }
                other => return Err(format!("`{other}` is not at, to, up or radius")),
            }
        }
        let at = at.ok_or("a bird has an `at=east,north`")?;
        Ok(Bird {
            species,
            places: [at, to.unwrap_or(at)],
            up: up.ok_or("a bird has an `up=` in metres")?,
            radius: radius.ok_or("a bird has a `radius=` in metres")?,
        })
    }

    /// Its flight in a wind (how far the air moves east and north, in metres a second): over the places it was
    /// given, flown as its species flies.
    fn soaring(&self, wind: [f64; 2]) -> Soaring {
        let form = self.species.form();
        Soaring {
            places: self.places,
            up: self.up,
            radius: self.radius,
            turns: form.turns,
            soars_at: form.soars_at,
            travels_at: form.travels_at,
            wind,
        }
    }
}

/// The birds as they are in the air `seconds` into the living water's time, in a wind (how far the air moves
/// east and north, in metres a second): by species, the triangles of all of that species, species with none
/// left out.
pub fn flying(
    birds: &[Bird],
    seconds: f64,
    wind: [f64; 2],
) -> Vec<(Species, Arc<[ModelledVertex]>)> {
    Species::ALL
        .into_iter()
        .filter_map(|species| {
            let mut triangles = Vec::new();
            for bird in birds.iter().filter(|bird| bird.species == species) {
                placed(bird, seconds, wind, &mut triangles);
            }
            (!triangles.is_empty()).then(|| (species, Arc::from(triangles)))
        })
        .collect()
}

/// A bird's triangles `seconds` into its flight: its model in the pose of that moment (its glide with as much
/// of its wingbeat mixed in as it is flapping), rolled by its bank about the way it flies, turned to its heading
/// and put where it is. The model's axes are glTF's with its bill to -z: x is its right wing, y its back. It is
/// lit as a landmark is (`landmarks::lit`).
fn placed(bird: &Bird, seconds: f64, wind: [f64; 2], into: &mut Vec<ModelledVertex>) {
    let rigged = rigged(bird.species);
    let clip = |name: &str| {
        rigged
            .clip(name)
            .unwrap_or_else(|| panic!("a bird's model has a clip `{name}`"))
    };
    let flying = bird.soaring(wind).at(seconds);
    let pose = rigged
        .pose(clip("Glide"), seconds)
        .mixed(&rigged.pose(clip("Flap"), seconds), flying.flapping as f32);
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
    let points: Vec<ModelledVertex> = rigged
        .skinned(&pose)
        .iter()
        .map(|point| {
            let out = turned(point.position.map(f64::from));
            ModelledVertex {
                position: [0, 1, 2].map(|axis| (flying.at[axis] + out[axis]) as f32),
                uv: point.uv,
                colour: crate::landmarks::lit(turned(point.normal.map(f64::from))),
            }
        })
        .collect();
    into.extend(
        rigged
            .model
            .triangles
            .iter()
            .flat_map(|triangle| triangle.map(|index| points[index as usize])),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: [f64; 2] = [0.0, 0.0];

    fn gull(text: &str) -> Bird {
        Bird::parse(text).unwrap()
    }

    #[test]
    fn a_bird_is_read_from_its_line_and_a_line_that_is_not_one_is_refused_with_why() {
        let bird = gull("herring-gull at=30,-20 up=25 radius=40");
        assert_eq!(bird.species, Species::HerringGull);
        assert_eq!(bird.places, [[30.0, -20.0]; 2]);
        assert_eq!((bird.up, bird.radius), (25.0, 40.0));
        let bird = gull("herring-gull at=30,-20 up=25 radius=40 to=150,-25");
        assert_eq!(bird.places, [[30.0, -20.0], [150.0, -25.0]]);
        for (line, why) in [
            ("", "species"),
            ("albatross at=0,0 up=5 radius=9", "herring-gull"),
            ("herring-gull up=5 radius=9", "at="),
            ("herring-gull at=0,0 radius=9", "up="),
            ("herring-gull at=0,0 up=5", "radius="),
            ("herring-gull at=0,0 up=5 radius=0", "over 0"),
            ("herring-gull at=0 up=5 radius=9", "east,north"),
            (
                "herring-gull at=0,0 to=east up=5 radius=9",
                "to is east,north",
            ),
            ("herring-gull at=0,0 up=5 radius=9 speed=3", "speed"),
        ] {
            let refused = Bird::parse(line).unwrap_err();
            assert!(refused.contains(why), "`{line}`: {refused}");
        }
    }

    #[test]
    fn a_flying_bird_is_its_whole_model_where_its_flight_puts_it_at_its_real_size() {
        let bird = gull("herring-gull at=100,-50 up=30 radius=40 to=260,-50");
        let rigged = rigged(Species::HerringGull);
        for wind in [STILL, [3.0, -2.0]] {
            for seconds in [0.0, 1.3, 30.0, 61.7, 600.0] {
                let flown = flying(&[bird], seconds, wind);
                assert_eq!(flown.len(), 1);
                let triangles = &flown[0].1;
                assert_eq!(triangles.len(), rigged.model.triangles.len() * 3);
                let at = bird.soaring(wind).at(seconds).at;
                // every point within a wing's length of where the bird is: a gull's wingspan is 1.36 m
                let farthest = triangles
                    .iter()
                    .map(|vertex| {
                        (0..3)
                            .map(|axis| (f64::from(vertex.position[axis]) - at[axis]).powi(2))
                            .sum::<f64>()
                            .sqrt()
                    })
                    .fold(0.0, f64::max);
                assert!((0.55..0.8).contains(&farthest), "{seconds}: {farthest}");
            }
        }
    }

    #[test]
    fn its_bill_points_the_way_it_flies_and_its_inner_wing_is_the_lower() {
        // a gull over one place in still air only circles; it begins at the east of its circle flying north
        // and turning left: its bill is its northmost point, and its left wing, to the west, is lower than its
        // right
        let bird = gull("herring-gull at=0,0 up=30 radius=40");
        let flown = flying(&[bird], 0.0, STILL);
        let triangles = &flown[0].1;
        let by = |axis: usize, most: bool| {
            triangles
                .iter()
                .map(|vertex| vertex.position)
                .reduce(|one, other| {
                    if (other[axis] > one[axis]) == most {
                        other
                    } else {
                        one
                    }
                })
                .unwrap()
        };
        let (north, south) = (by(1, true), by(1, false));
        // the model is 0.75 m long from bill to tail, along north here
        assert!((f64::from(north[1] - south[1]) - 0.75).abs() < 0.05);
        assert!(
            (north[0] - 40.0).abs() < 0.05,
            "the bill is on the bird's middle line: {north:?}"
        );
        let (west, east) = (by(0, false), by(0, true));
        assert!(west[2] < east[2] - 0.2, "{west:?} {east:?}");
    }

    #[test]
    fn no_birds_draw_nothing() {
        assert!(flying(&[], 3.0, STILL).is_empty());
    }
}
