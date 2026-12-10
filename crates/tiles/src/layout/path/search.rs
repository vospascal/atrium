//! A* over the path's states, to the cheapest way between two hexes.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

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

/// A state nothing leads to yet.
const NOT_REACHED: u32 = u32::MAX;

/// The hexes of the cheapest way from `start` to `end`, two hexes of the map. The state is the
/// hex and the door it was entered by, because what a water line allows depends on the door.
/// What is known of a state is kept at its number in the terrain's table.
pub(super) fn cheapest(terrain: &Terrain, start: Hex, end: Hex) -> Option<Vec<Hex>> {
    let per_hex = Terrain::cheapest_step();
    let estimate = |hex: Hex| per_hex * f64::from(hex.distance(end));
    let first: State = (start, None);
    let mut cost = vec![f64::INFINITY; terrain.state_count()];
    cost[terrain.number_of(first)] = 0.0;
    let mut came_from = vec![NOT_REACHED; terrain.state_count()];
    let mut done = vec![false; terrain.state_count()];
    let mut queue = BinaryHeap::from([Entry {
        estimate: estimate(start),
        state: first,
    }]);
    while let Some(Entry { state, .. }) = queue.pop() {
        let number = terrain.number_of(state);
        if state.0 == end {
            let mut hexes = vec![state.0];
            let mut at = number;
            while came_from[at] != NOT_REACHED {
                at = came_from[at] as usize;
                hexes.push(terrain.state_of(at).0);
            }
            hexes.reverse();
            return Some(hexes);
        }
        if done[number] {
            continue;
        }
        done[number] = true;
        for (next, step_cost) in terrain.steps(state) {
            let through = cost[number] + step_cost;
            let next_number = terrain.number_of(next);
            if through < cost[next_number] {
                cost[next_number] = through;
                came_from[next_number] = number as u32;
                queue.push(Entry {
                    estimate: through + estimate(next.0),
                    state: next,
                });
            }
        }
    }
    None
}
