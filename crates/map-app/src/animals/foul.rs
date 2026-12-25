//! What foul weather does to the animals: how foul it is, and where a herd stands it out. Pure.

use super::flight::{apart, Point};
use super::habitat::{Habitat, TRUNK, WOOD};
use super::herds::Random;
use super::species::{Clip, Species};
use super::wary::Foul;

/// A gale, in metres a second (Beaufort 8 begins at 17.2), and the rain from which it is heavy, in mm an hour (the
/// Met Office's 4).
const GALE: f32 = 17.2;
const HEAVY_RAIN: f32 = 4.0;
/// The wind that with heavy rain is foul: ewes seek shelter from about 11 m/s (README).
const WET_WIND: f32 = 11.0;

/// The weather as the animals have it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Weather {
    /// Metres a second, and the way it blows, radians counter-clockwise from east.
    pub wind: f32,
    pub blows: f32,
    /// Millimetres an hour.
    pub rain: f32,
}

impl Weather {
    /// How foul it is: from 1 they shelter. A gale is by itself, and heavy rain in a strong wind.
    pub fn foulness(&self) -> f32 {
        let together =
            (self.rain / HEAVY_RAIN).min(1.5) * 0.5 + (self.wind / WET_WIND).min(1.5) * 0.5;
        (self.wind / GALE).max(if self.rain > 0.5 { together } else { 0.0 })
    }
}

/// Down to this foulness they go on sheltering.
pub const CLEARS_AT: f32 = 0.85;

/// How much of an animal that lies up in foul weather is still to be seen: a hare or a fox is gone as it gets foul.
pub fn out(species: &Species, foulness: f32) -> f32 {
    if species.wary.foul == Foul::GoesToGround {
        1.0 - ((foulness - 0.75) / 0.25).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// Where an animal stands the weather out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub at: Point,
    pub heading: f32,
    pub clip: Clip,
}

/// How near two of a bunched herd stand, in their lengths, and the most a herd draws together.
const NEAREST: f64 = 1.1;
const MOST_DRAWN: f64 = 0.45;
/// How far a herd goes for the lee of trees, in metres.
const GOES: f64 = 32.0;

/// Whether there are trees close upwind of a point: a crown keeps the rain and the wind off some metres behind it.
fn in_the_lee(habitat: &Habitat, at: Point, blows: f32) -> bool {
    let (east, north) = (f64::from(blows.cos()), f64::from(blows.sin()));
    (2..=8).any(|metres| {
        let far = f64::from(metres);
        habitat.at(at.0 - east * far, at.1 - north * far, TRUNK | WOOD)
    })
}

/// Where the animals of a herd at `places` stand the weather out, one place each, on `ground`. None where their kind
/// does not mind.
pub fn shelter(
    habitat: &Habitat,
    species: &Species,
    ground: u16,
    places: &[Point],
    weather: &Weather,
    afloat: impl Fn(Point) -> bool,
    random: &mut Random,
) -> Option<Vec<Slot>> {
    let mut jittered = |heading: f32| heading + (random.unit() as f32 - 0.5) * 0.5;
    match species.wary.foul {
        Foul::Unmoved | Foul::GoesToGround => None,
        Foul::FaceWind(clip) => Some(
            places
                .iter()
                .map(|&at| Slot {
                    at,
                    heading: jittered(weather.blows + std::f32::consts::PI),
                    // a water bird lies on the grass and sleeps on the water
                    clip: match clip {
                        Clip::Lie if afloat(at) => Clip::Sleep,
                        Clip::Sleep if !afloat(at) => Clip::Lie,
                        clip => clip,
                    },
                })
                .collect(),
        ),
        Foul::Bunch => {
            let count = places.len() as f64;
            let middle = (
                places.iter().map(|at| at.0).sum::<f64>() / count,
                places.iter().map(|at| at.1).sum::<f64>() / count,
            );
            let nearest = places
                .iter()
                .enumerate()
                .flat_map(|(index, &at)| {
                    places[index + 1..]
                        .iter()
                        .map(move |&other| apart(at, other))
                })
                .fold(f64::MAX, f64::min);
            let draws = (NEAREST * f64::from(species.length) / nearest).clamp(MOST_DRAWN, 1.0);
            let room = species.length * 0.45;
            let ends = |centre: Point, draws: f64| -> Option<Vec<Point>> {
                places
                    .iter()
                    .map(|at| {
                        (
                            centre.0 + (at.0 - middle.0) * draws,
                            centre.1 + (at.1 - middle.1) * draws,
                        )
                    })
                    .map(|end| habitat.clear(end.0, end.1, room, ground).then_some(end))
                    .collect()
            };
            // the nearest lee, or where they are
            let lee = (0..=4)
                .flat_map(|ring| {
                    let far = GOES * f64::from(ring) / 4.0;
                    (0..if ring == 0 { 1 } else { 12 }).map(move |turn| {
                        let way = f64::from(turn) * std::f64::consts::TAU / 12.0;
                        (middle.0 + way.cos() * far, middle.1 + way.sin() * far)
                    })
                })
                .filter(|&centre| in_the_lee(habitat, centre, weather.blows))
                .find_map(|centre| ends(centre, draws));
            let ends = lee
                .or_else(|| ends(middle, draws))
                .unwrap_or_else(|| places.to_vec());
            Some(
                ends.into_iter()
                    .enumerate()
                    .map(|(index, at)| Slot {
                        at,
                        heading: jittered(weather.blows),
                        clip: if index % 3 == 2 {
                            Clip::Lie
                        } else {
                            Clip::Stand
                        },
                    })
                    .collect(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::habitat::{Sample, GRAZE};
    use super::*;
    use crate::animals::species::ALL;

    fn weather(wind: f32, rain: f32) -> Weather {
        Weather {
            wind,
            rain,
            blows: 0.0,
        }
    }

    #[test]
    fn a_gale_is_foul_and_so_is_heavy_rain_in_a_strong_wind_and_neither_a_breeze_nor_a_shower() {
        for (wind, rain, foul) in [
            (4.0, 0.0, false),
            (12.0, 0.0, false),
            (18.0, 0.0, true),
            (11.0, 4.0, true),
            (4.0, 4.0, false),
            (6.0, 1.0, false),
            (14.0, 6.0, true),
        ] {
            assert_eq!(
                weather(wind, rain).foulness() >= 1.0,
                foul,
                "{wind} m/s, {rain} mm"
            );
        }
    }

    #[test]
    fn a_herd_bunches_in_the_lee_of_trees_with_its_backs_to_the_wind() {
        // a row of trees at column 60, the wind from the west
        let habitat = Habitat::new((0.0, 0.0), |column, _| Sample {
            graze: !(59..=61).contains(&column),
            wild: if column == 60 { TRUNK } else { 0 },
            ..Sample::default()
        });
        let places = [(75.0, -40.0), (80.0, -41.0), (76.0, -45.0), (81.0, -46.0)];
        let slots = shelter(
            &habitat,
            ALL[0],
            GRAZE,
            &places,
            &weather(18.0, 6.0),
            |_| false,
            &mut Random(1),
        )
        .unwrap();
        for slot in &slots {
            assert!(slot.heading.abs() < 0.3, "{slot:?} faces the wind");
            assert!(
                slot.at.0 > 61.0 && slot.at.0 < 72.0,
                "{slot:?} is not in the lee"
            );
        }
        assert!(apart(slots[0].at, slots[1].at) < 3.0);
    }
}
