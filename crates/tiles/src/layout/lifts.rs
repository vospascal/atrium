//! The raised and lowered tiles of a map as hills: where each is and how high.
//!
//! A raised tile's amplitude is the mean of the `rise` of the grounds of its
//! six sixths (`ground`): for a plain land tile that is its own kind's rise;
//! for a dike or willow tile it is that of the land beside it, a mix where the
//! two sides differ. It is multiplied by a factor between 0.75 and 1.25 that
//! depends only on the seed and the hex, so a ridge of several tiles is not
//! level, and the same tile is as high whatever the map round it.

use crate::api::TileMap;
use crate::kinds::{rules, Role};
use crate::layout::ground::Grounds;
use crate::layout::height::{Hill, Hills};
use crate::lift::Lift;
use crate::random::cell_unit;

/// Tells the factor of a hill apart from every other use of the seed.
const SALT_HILL: u64 = 0x6869_6c6c_0000_0001;
/// The smallest and the largest factor a hill's amplitude is multiplied by.
const LOWEST_FACTOR: f64 = 0.75;
const HIGHEST_FACTOR: f64 = 1.25;

/// The hills and hollows of `map`.
pub(super) fn build(map: &TileMap, grounds: &Grounds, seed: u64) -> Hills {
    let lowered: Vec<_> = map
        .lifted()
        .filter(|(_, lift)| *lift == Lift::Lowered)
        .map(|(hex, _)| hex)
        .collect();
    Hills::new(&raised(map, grounds, seed), &lowered)
}

/// The raised tiles of `map` and the amplitude of each.
pub(super) fn raised(map: &TileMap, grounds: &Grounds, seed: u64) -> Vec<Hill> {
    map.lifted()
        .filter(|(_, lift)| *lift == Lift::Raised)
        .map(|(hex, _)| {
            let rises: Vec<f64> = (0..6)
                .filter_map(|corner| grounds.ground(hex, corner))
                .map(|ground| match rules(ground).role {
                    Role::Ground(land) => land.rise,
                    // The ground of a sixth is land or open water, and a hex that is not
                    // water has land in every sixth.
                    Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => 0.0,
                })
                .collect();
            let mean = rises.iter().sum::<f64>() / rises.len() as f64;
            let unit = cell_unit(seed, i64::from(hex.q), i64::from(hex.r), SALT_HILL);
            Hill {
                hex,
                amplitude: mean * (LOWEST_FACTOR + (HIGHEST_FACTOR - LOWEST_FACTOR) * unit),
            }
        })
        .collect()
}
