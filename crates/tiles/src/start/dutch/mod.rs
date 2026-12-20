//! The Dutch start map: a river that winds from the sand country into the sea, every
//! Dutch landscape only a few tiles wide. One file per landscape rule, asked in a
//! fixed order by `plan`. See "Start maps" in `README.md`.

mod belts;
mod canal;
mod coast;
mod dikes;
mod ditches;
mod dunes;
mod marsh;
mod places;
mod plan;
mod polder;
mod river;
mod sand_country;
mod stream;
#[cfg(test)]
mod tests;

use crate::api::TileMap;

use super::entry::Start;

/// The version of this coast's start rules: what a size and a seed make of it. A share code of
/// this coast holds it, and a code made by another version is refused, because the same size and
/// seed would no longer make the map the code was made from. Whoever changes what `started`
/// makes for any size and seed must raise it (the snapshots of the start tests say when).
pub(super) const VERSION: u64 = 5;

/// The Dutch start map of that size and seed.
pub(super) fn started(start: &Start, seed: u64) -> TileMap {
    plan::build(start, seed).map
}
