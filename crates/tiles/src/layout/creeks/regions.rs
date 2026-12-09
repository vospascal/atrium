//! The regions of a kind: connected sets of hexes of one kind.

use std::collections::BTreeSet;

use crate::hex::Hex;
use crate::kinds::TileKind;
use crate::layout::ground::Grounds;

/// The connected sets of hexes of `kind`, in a fixed order.
pub(super) fn of_kind(grounds: &Grounds, kind: TileKind) -> Vec<BTreeSet<Hex>> {
    let mut seen: BTreeSet<Hex> = BTreeSet::new();
    let mut regions = Vec::new();
    for (start, found) in grounds.kinds() {
        if found != kind || !seen.insert(start) {
            continue;
        }
        let mut members = BTreeSet::from([start]);
        let mut frontier = vec![start];
        while let Some(hex) = frontier.pop() {
            for neighbour in hex.neighbours() {
                if grounds.kind(neighbour) == Some(kind) && members.insert(neighbour) {
                    seen.insert(neighbour);
                    frontier.push(neighbour);
                }
            }
        }
        regions.push(members);
    }
    regions
}
