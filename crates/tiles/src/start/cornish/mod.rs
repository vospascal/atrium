//! The Cornish start map: a coast of slate, as the north coast of Cornwall and West Penwith.
//! Along the coast: a wooded tidal creek (a ria, the sea in a drowned valley), and on the open
//! cliff a narrow headland and coves, each with a pocket beach where a stream comes down a steep
//! valley. Behind the cliff lies heath, and behind that small fields and woods. One file per
//! rule, asked in a fixed order by `plan`.

mod cliffs;
mod coves;
mod creek;
mod farmland;
mod plan;
mod shore;
mod stretches;

use crate::api::TileMap;

use super::entry::Start;

/// The version of this coast's start rules: what a size and a seed make of it. A share code of
/// this coast holds it, and a code made by another version is refused, because the same size and
/// seed would no longer make the map the code was made from. Whoever changes what `started`
/// makes for any size and seed must raise it (the snapshots of the start tests say when).
pub(super) const VERSION: u64 = 1;

/// The Cornish start map of that size and seed.
pub(super) fn started(start: &Start, seed: u64) -> TileMap {
    plan::build(start, seed)
}
