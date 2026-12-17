//! The birds that fly over the map: each species a model of Pascal's made light in Blender and given a skeleton
//! and two clips, a glide and a wingbeat (`scripts/rig-bird.py`), drawn with its own picture as a landmark is.
//! A bird flies a visit in the map's wind (`flight.rs`): the birds of the sky come into the window while the
//! map is seen from afar (`sky.rs`), and a scenario of the bench may put one over a place by hand. Every frame
//! a bird's model is posed for that moment and its points worked out on the processor (`skeleton.rs`): a gull
//! is 600 triangles, and a flock of them is little work. Each species' model and numbers are in a file of its
//! own; this one places them. Pure: the triangles are a function of the birds, the wind and the time.

mod flight;
mod herring_gull;
mod skeleton;
mod sky;

pub use skeleton::Rigged;
use sky::InSight;
pub use sky::{Called, Sky, View};

use std::sync::{Arc, OnceLock};

use crate::model::ModelledVertex;
use flight::{Manner, Returning};

/// A species of bird that flies over the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species {
    HerringGull,
}

/// How a species is made and flies: its name in a scenario, its model with its skeleton and clips (`Glide`
/// and `Flap`, each a loop: `scripts/rig-bird.py`), how it flies a visit, and the radius of its circles in the
/// sky over the map, in metres.
struct Form {
    name: &'static str,
    model: &'static [u8],
    manner: Manner,
    circles_round: f64,
    /// How many times life size it is drawn, at least and at most, unless a call for one says otherwise:
    /// each bird has a size of its own between the two, as birds seen from above are larger and smaller by
    /// how high each flies.
    drawn_at: [f64; 2],
}

impl Form {
    /// The size a bird is drawn at whose own number, from 0 up to 1, is `share`.
    fn drawn(&self, share: f64) -> f64 {
        self.drawn_at[0] + (self.drawn_at[1] - self.drawn_at[0]) * share
    }
}

impl Species {
    pub const ALL: [Species; 1] = [Species::HerringGull];

    /// The name a scenario and a tool call it by.
    pub fn name(self) -> &'static str {
        self.form().name
    }

    pub fn named(name: &str) -> Option<Species> {
        Species::ALL
            .into_iter()
            .find(|species| species.name() == name)
    }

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

/// A bird put over a place of the map by hand: it comes to soar in circles there, flies on, and comes again
/// (`flight::Returning`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bird {
    species: Species,
    /// The place it soars over, in metres east and north.
    place: [f64; 2],
    /// How high it flies, in the map's metres up.
    up: f64,
    /// The radius of its circles, in metres.
    radius: f64,
}

impl Bird {
    /// `herring-gull at=30,-20 up=25 radius=40`: a bird of a species that comes to soar in circles of a radius
    /// in metres over a place, at a height in the map's metres.
    pub fn parse(text: &str) -> Result<Bird, String> {
        let mut words = text.split_whitespace();
        let name = words.next().ok_or("a bird has a species")?;
        let species = Species::named(name).ok_or_else(|| {
            let names = Species::ALL.map(Species::name);
            format!("a bird is one of {}, not `{name}`", names.join(", "))
        })?;
        let (mut at, mut up, mut radius) = (None, None, None);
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
                "radius" => {
                    radius = Some(
                        number("metres over 0")
                            .ok()
                            .filter(|radius| *radius > 0.0)
                            .ok_or_else(|| format!("radius is metres over 0, not `{value}`"))?,
                    );
                }
                other => return Err(format!("`{other}` is not at, up or radius")),
            }
        }
        Ok(Bird {
            species,
            place: at.ok_or("a bird has an `at=east,north`")?,
            up: up.ok_or("a bird has an `up=` in metres")?,
            radius: radius.ok_or("a bird has a `radius=` in metres")?,
        })
    }

    /// Its flight: over the place it was given, flown as its species flies.
    fn returning(&self) -> Returning {
        Returning {
            place: self.place,
            up: self.up,
            radius: self.radius,
            manner: self.species.form().manner,
        }
    }
}

/// The birds as they are in the air `seconds` into the living water's time, in a wind (how far the air moves
/// east and north, in metres a second), those put there by hand and those of the sky: by species, the
/// triangles of all of that species that are in sight, species with none left out.
pub fn flying(
    birds: &[Bird],
    sky: &Sky,
    seconds: f64,
    wind: [f64; 2],
) -> Vec<(Species, Arc<[ModelledVertex]>)> {
    let in_sight: Vec<InSight> = birds
        .iter()
        .filter_map(|bird| {
            let (flying, into) = bird.returning().at(seconds, wind)?;
            Some(InSight {
                species: bird.species,
                flying,
                into,
                // its height is said, so it is not one of the higher or the lower: the middle size
                size: bird.species.form().drawn(0.5),
            })
        })
        .chain(sky.flying(seconds))
        .collect();
    Species::ALL
        .into_iter()
        .filter_map(|species| {
            let mut triangles = Vec::new();
            for bird in in_sight.iter().filter(|bird| bird.species == species) {
                placed(bird, &mut triangles);
            }
            (!triangles.is_empty()).then(|| (species, Arc::from(triangles)))
        })
        .collect()
}

/// The triangles of a bird in sight: its model, as many times life size as it is drawn, in the pose of
/// that moment (its glide with as much of its wingbeat mixed in as it is flapping, each bird's wings keeping
/// their own time from when it came), rolled by its bank about the way it flies, turned to its heading and put
/// where it is. The model's axes are glTF's with its bill to -z: x is its right wing, y its back. It is lit as
/// a landmark is (`landmarks::lit`), and how much of it is seen is its colour's alpha (`modelled_main` in
/// `shader.wgsl`).
fn placed(bird: &InSight, triangles: &mut Vec<ModelledVertex>) {
    let (flying, into) = (&bird.flying, bird.into);
    let rigged = rigged(bird.species);
    let clip = |name: &str| {
        rigged
            .clip(name)
            .unwrap_or_else(|| panic!("a bird's model has a clip `{name}`"))
    };
    let seen = (flying.seen * 255.0).round() as u8;
    let pose = rigged
        .pose(clip("Glide"), into)
        .mixed(&rigged.pose(clip("Flap"), into), flying.flapping as f32);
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
            let out = turned(point.position.map(|part| f64::from(part) * bird.size));
            ModelledVertex {
                position: [0, 1, 2].map(|axis| (flying.at[axis] + out[axis]) as f32),
                uv: point.uv,
                colour: {
                    let [keeps, white, spare, _] =
                        crate::landmarks::lit(turned(point.normal.map(f64::from)));
                    [keeps, white, spare, seen]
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
        assert_eq!(bird.place, [30.0, -20.0]);
        assert_eq!((bird.up, bird.radius), (25.0, 40.0));
        for (line, why) in [
            ("", "species"),
            ("albatross at=0,0 up=5 radius=9", "herring-gull"),
            ("herring-gull up=5 radius=9", "at="),
            ("herring-gull at=0,0 radius=9", "up="),
            ("herring-gull at=0,0 up=5", "radius="),
            ("herring-gull at=0,0 up=5 radius=0", "over 0"),
            ("herring-gull at=0 up=5 radius=9", "east,north"),
            ("herring-gull at=0,0 up=5 radius=9 speed=3", "speed"),
        ] {
            let refused = Bird::parse(line).unwrap_err();
            assert!(refused.contains(why), "`{line}`: {refused}");
        }
    }

    /// The moments a bird's visits are checked at: as it comes, circling, rolling out, flying on, half gone.
    fn moments(bird: &Bird, wind: [f64; 2]) -> Vec<(f64, flight::Flying)> {
        (0..20_000)
            .map(|tenth| f64::from(tenth) * 0.1 + 0.05)
            .filter_map(|seconds| Some((seconds, bird.returning().at(seconds, wind)?.0)))
            .collect()
    }

    /// The triangles of birds put there by hand, under an empty sky.
    fn by_hand(
        birds: &[Bird],
        seconds: f64,
        wind: [f64; 2],
    ) -> Vec<(Species, Arc<[ModelledVertex]>)> {
        flying(birds, &Sky::default(), seconds, wind)
    }

    /// How many times life size a gull put there by hand is drawn: the middle of its species' sizes.
    const DRAWN: f64 = 2.5;

    #[test]
    fn a_bird_in_sight_is_its_whole_model_where_its_flight_puts_it_at_the_size_it_is_drawn() {
        let bird = gull("herring-gull at=100,-50 up=30 radius=40");
        let rigged = rigged(Species::HerringGull);
        for wind in [STILL, [3.0, -2.0]] {
            let moments = moments(&bird, wind);
            assert!(moments.len() > 1500, "{}", moments.len());
            for (seconds, now) in moments.into_iter().step_by(37) {
                let flown = by_hand(&[bird], seconds, wind);
                assert_eq!(flown.len(), 1);
                let triangles = &flown[0].1;
                assert_eq!(triangles.len(), rigged.model.triangles.len() * 3);
                // every point within a wing's length of where the bird is: a gull's wingspan is 1.36 m, and
                // one put there by hand is drawn two and a half times life size
                let farthest = triangles
                    .iter()
                    .map(|vertex| {
                        (0..3)
                            .map(|axis| (f64::from(vertex.position[axis]) - now.at[axis]).powi(2))
                            .sum::<f64>()
                            .sqrt()
                    })
                    .fold(0.0, f64::max);
                assert!(
                    (0.55..0.8).contains(&(farthest / DRAWN)),
                    "{seconds}: {farthest}"
                );
                // and as much of it is seen as its flight says, every point alike
                let seen = (now.seen * 255.0).round() as u8;
                assert!(triangles.iter().all(|vertex| vertex.colour[3] == seen));
            }
        }
    }

    #[test]
    fn a_gull_is_in_sight_for_twenty_to_forty_five_seconds_and_flies_no_slower_than_a_gull_does() {
        // Pascal: "leave them like 20~45 sec"; round the circle a gull flies in the sky over the map
        let form = Species::HerringGull.form();
        let once = std::f64::consts::TAU * form.circles_round / form.manner.soars_at;
        let longest = form.manner.longest(form.circles_round);
        assert!((44.0..45.5).contains(&longest), "{longest}");
        let shortest = longest - (form.manner.turns[1] - form.manner.turns[0]) * once;
        assert!((19.5..21.0).contains(&shortest), "{shortest}");
        // and each visit is one of those lengths
        for number in 0..200 {
            let own = |salt: u64| flight::chance([0.0, 0.0], number, salt);
            let visit = flight::Visit::new(
                [0.0, 0.0],
                30.0,
                form.circles_round,
                &form.manner,
                [own(1), own(2), own(3)],
            );
            assert!(
                (shortest..=longest).contains(&visit.lasts()),
                "{}",
                visit.lasts()
            );
        }
        // a herring gull soars at 8 m/s or more and flaps along at 10 or more
        assert!(form.manner.soars_at >= 8.0 && form.manner.travels_at >= 10.0);
        assert!(form.manner.soars_at <= form.manner.travels_at);
    }

    #[test]
    fn out_of_sight_a_bird_draws_nothing() {
        let bird = gull("herring-gull at=100,-50 up=30 radius=40");
        let away = (0..4000)
            .map(|tenth| f64::from(tenth) * 0.1)
            .find(|seconds| bird.returning().at(*seconds, STILL).is_none())
            .expect("a bird is out of sight between two visits");
        assert!(by_hand(&[bird], away, STILL).is_empty());
        assert!(by_hand(&[], 3.0, STILL).is_empty());
    }

    #[test]
    fn its_bill_points_the_way_it_flies_and_its_inner_wing_is_the_lower() {
        let bird = gull("herring-gull at=0,0 up=30 radius=40");
        let (mut to_the_left, mut to_the_right) = (0, 0);
        for (seconds, now) in moments(&bird, STILL).into_iter().step_by(53) {
            let flown = by_hand(&[bird], seconds, STILL);
            let triangles = &flown[0].1;
            // along the way its bill points, and to its left, each point of it measured from its middle
            let (sin, cos) = now.heading.sin_cos();
            let measured: Vec<[f64; 3]> = triangles
                .iter()
                .map(|vertex| {
                    let from: [f64; 3] = std::array::from_fn(|axis| {
                        (f64::from(vertex.position[axis]) - now.at[axis]) / DRAWN
                    });
                    [
                        from[0] * cos + from[1] * sin,
                        from[1] * cos - from[0] * sin,
                        from[2],
                    ]
                })
                .collect();
            let most = |axis: usize, sign: f64| {
                measured
                    .iter()
                    .copied()
                    .reduce(|one, other| {
                        if sign * other[axis] > sign * one[axis] {
                            other
                        } else {
                            one
                        }
                    })
                    .unwrap()
            };
            // the model is 0.75 m long from bill to tail, and its bill is on its middle line
            let (bill, tail) = (most(0, 1.0), most(0, -1.0));
            assert!((bill[0] - tail[0] - 0.75).abs() < 0.05, "{seconds}");
            assert!(bill[1].abs() < 0.05, "{seconds}: {bill:?}");
            let (left_tip, right_tip) = (most(1, 1.0), most(1, -1.0));
            if now.flapping == 0.0 {
                // soaring: the wing on the side it turns to is the lower by a good part of its span
                if now.bank > 0.0 {
                    to_the_left += 1;
                    assert!(left_tip[2] < right_tip[2] - 0.2, "{seconds}");
                } else {
                    to_the_right += 1;
                    assert!(right_tip[2] < left_tip[2] - 0.2, "{seconds}");
                }
            }
        }
        assert!(
            to_the_left > 3 && to_the_right > 3,
            "{to_the_left} {to_the_right}"
        );
    }
}
