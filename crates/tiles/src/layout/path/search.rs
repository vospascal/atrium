//! A* over the path's states, to the cheapest way between two hexes.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use crate::hex::Hex;

use super::terrain::{State, Terrain};

/// A queue entry: the cheapest first, then by state so that equal costs are
/// settled the same way every time.
struct Entry {
    estimate: f64,
    state: State,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Entry {}
impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .estimate
            .total_cmp(&self.estimate)
            .then_with(|| other.state.cmp(&self.state))
    }
}

/// The hexes of the cheapest way from `start` to `end`. The state is the hex
/// and the door it was entered by, because what a water line allows depends on
/// the door.
pub(super) fn cheapest(terrain: &Terrain, start: Hex, end: Hex) -> Option<Vec<Hex>> {
    let per_hex = Terrain::cheapest_step();
    let estimate = |hex: Hex| per_hex * f64::from(hex.distance(end));
    let first: State = (start, None);
    let mut cost: BTreeMap<State, f64> = BTreeMap::from([(first, 0.0)]);
    let mut came_from: BTreeMap<State, State> = BTreeMap::new();
    let mut done: BTreeSet<State> = BTreeSet::new();
    let mut queue = BinaryHeap::from([Entry {
        estimate: estimate(start),
        state: first,
    }]);
    while let Some(Entry { state, .. }) = queue.pop() {
        if state.0 == end {
            let mut hexes = vec![state.0];
            let mut at = state;
            while let Some(before) = came_from.get(&at) {
                hexes.push(before.0);
                at = *before;
            }
            hexes.reverse();
            return Some(hexes);
        }
        if !done.insert(state) {
            continue;
        }
        for (_, next, step_cost) in terrain.steps(state) {
            let through = cost[&state] + step_cost;
            if cost.get(&next).is_none_or(|known| through < *known) {
                cost.insert(next, through);
                came_from.insert(next, state);
                queue.push(Entry {
                    estimate: through + estimate(next.0),
                    state: next,
                });
            }
        }
    }
    None
}
