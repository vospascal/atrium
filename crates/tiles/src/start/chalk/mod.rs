//! The chalk start map: downs cut off at the sea by a white cliff, as between Seaford and
//! Eastbourne and at Dover. Along the coast, from one end to the other: a head of chalk, a haven
//! (a river's valley through the downs, a tidal creek in a salt marsh at its mouth), the long
//! cliff with a bay and dry valleys that hang over it, and a stretch that has slipped into ledges.
//! Behind the downs lies low farmland. One file per rule, asked in a fixed order by `plan`.

mod downs;
mod haven;
mod plan;
mod shore;
mod slip;
mod stretches;
mod valleys;
mod weald;

use crate::api::TileMap;

use super::entry::Start;

/// The version of this coast's start rules: what a size and a seed make of it. A share code of
/// this coast holds it, and a code made by another version is refused, because the same size and
/// seed would no longer make the map the code was made from. Whoever changes what `started`
/// makes for any size and seed must raise it (the snapshots of the start tests say when).
pub(super) const VERSION: u64 = 1;

/// The chalk start map of that size and seed.
pub(super) fn started(start: &Start, seed: u64) -> TileMap {
    plan::build(start, seed)
}
