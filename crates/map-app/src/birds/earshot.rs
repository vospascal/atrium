//! Which birds are near enough to a place to be heard, if they had a voice.

use super::{Bird, Sky};
use crate::creature::Creature;

/// The birds in the air `seconds` into the living water's time that are within `reach` metres of `at` (east, north and
/// the height of the ground there), each where it is drawn: those put there by hand and those of the sky. A bird that
/// comes back to its place is another one each time.
pub fn within_earshot(
    birds: &[Bird],
    sky: &Sky,
    seconds: f64,
    wind: [f64; 2],
    at: [f64; 3],
    reach: f64,
) -> Vec<Creature> {
    // the moment it came is its own: nothing else of a flight stays the same
    let came = |into: f64| ((seconds - into) * 10.0).round() as i64 as u64;
    let by_hand = birds.iter().enumerate().filter_map(|(index, bird)| {
        let (flying, into) = bird.at(seconds, wind)?;
        let name = came(into) ^ (index as u64 + 1) << 48;
        Some((bird.species, name, flying.at))
    });
    let of_the_sky = sky
        .flying(seconds)
        .into_iter()
        .map(|bird| (bird.species, came(bird.into), bird.flying.at));
    by_hand
        .chain(of_the_sky)
        .filter(|(_, _, place)| {
            let [east, north, up] = [0, 1, 2].map(|axis| place[axis] - at[axis]);
            east.hypot(north).hypot(up) <= reach
        })
        .map(|(species, name, [east, north, up])| Creature {
            species: species.name(),
            name,
            east,
            north,
            height: up - at[2],
        })
        .collect()
}
