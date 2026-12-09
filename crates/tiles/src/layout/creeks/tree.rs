//! The creek hexes of a region: a forest with one tree for each mouth. Each hex
//! drains into one neighbour, its parent, and the tree of a mouth ends at the
//! door its mouth hex leaves the region by. The forest knows one rule about its
//! own shape: no two creeks may run side by side through three tiles, and no
//! creek may come back beside itself.

use std::collections::{BTreeMap, BTreeSet};

use crate::hex::{opposite, Hex};

/// How many pairs of neighbouring tiles that are not joined, one beside the
/// other along two chains, are a creek running beside another: the comb. Two
/// such pairs are allowed, three are not.
const SIDE_BY_SIDE: usize = 3;

#[derive(Debug, Clone)]
pub(super) struct Tree {
    /// For each mouth hex, the door (a direction) its creek leaves through.
    mouths: BTreeMap<Hex, usize>,
    /// The hex each hex that is not a mouth hex drains into.
    parent: BTreeMap<Hex, Hex>,
    children: BTreeMap<Hex, Vec<Hex>>,
    members: BTreeSet<Hex>,
}

impl Tree {
    /// A forest of mouth hexes and nothing else yet.
    pub(super) fn new(mouths: BTreeMap<Hex, usize>) -> Tree {
        Tree {
            members: mouths.keys().copied().collect(),
            mouths,
            parent: BTreeMap::new(),
            children: BTreeMap::new(),
        }
    }

    /// The hexes that carry a creek, in hex order.
    pub(super) fn hexes(&self) -> impl Iterator<Item = Hex> + '_ {
        self.members.iter().copied()
    }

    pub(super) fn len(&self) -> usize {
        self.members.len()
    }

    /// How many hexes have two children: where a creek forks.
    pub(super) fn forks(&self) -> usize {
        self.members
            .iter()
            .filter(|hex| self.children(**hex).len() > 1)
            .count()
    }

    pub(super) fn contains(&self, hex: Hex) -> bool {
        self.members.contains(&hex)
    }

    /// The door the creek of `hex` leaves the region by, if it is a mouth hex.
    pub(super) fn mouth_door(&self, hex: Hex) -> Option<usize> {
        self.mouths.get(&hex).copied()
    }

    pub(super) fn parent(&self, hex: Hex) -> Option<Hex> {
        self.parent.get(&hex).copied()
    }

    pub(super) fn children(&self, hex: Hex) -> &[Hex] {
        self.children.get(&hex).map_or(&[], Vec::as_slice)
    }

    /// The direction a creek runs in through `hex`, uphill: from its parent
    /// into it, or, at a mouth hex, away from the door.
    pub(super) fn arrival(&self, hex: Hex) -> usize {
        match (self.mouths.get(&hex), self.parent.get(&hex)) {
            (Some(door), _) => opposite(*door),
            (None, Some(parent)) => (0..6)
                .find(|direction| parent.neighbour(*direction) == hex)
                .expect("a parent is a neighbour"),
            (None, None) => unreachable!("a hex of the forest is a mouth hex or has a parent"),
        }
    }

    /// How many hexes lie between `hex` and its mouth hex, counting neither.
    pub(super) fn depth(&self, hex: Hex) -> usize {
        let mut depth = 0;
        let mut current = hex;
        while let Some(parent) = self.parent(current) {
            depth += 1;
            current = parent;
        }
        depth
    }

    /// Adds `hex`, draining into `parent`, a hex of the forest.
    pub(super) fn add(&mut self, hex: Hex, parent: Hex) {
        debug_assert!(self.contains(parent) && !self.contains(hex));
        self.members.insert(hex);
        self.parent.insert(hex, parent);
        self.children.entry(parent).or_default().push(hex);
    }

    /// Takes away a hex that nothing drains into.
    pub(super) fn remove_leaf(&mut self, hex: Hex) {
        debug_assert!(self.children(hex).is_empty() && !self.mouths.contains_key(&hex));
        self.members.remove(&hex);
        if let Some(parent) = self.parent.remove(&hex) {
            if let Some(siblings) = self.children.get_mut(&parent) {
                siblings.retain(|sibling| *sibling != hex);
            }
        }
    }

    /// Whether adding `hex`, draining into `parent`, a hex that already is in
    /// the forest, would crowd the creeks: bring a run of creeks beside each
    /// other through `SIDE_BY_SIDE` tiles, or bring the creek back beside
    /// itself, next to one of the hexes it drains through (a hairpin).
    pub(super) fn would_crowd(&mut self, hex: Hex, parent: Hex) -> bool {
        self.add(hex, parent);
        let crowds = self.longest_run_through(hex) >= SIDE_BY_SIDE || self.beside_its_own_way(hex);
        self.remove_leaf(hex);
        crowds
    }

    /// Whether `hex` is next to a hex it drains through, further on than its
    /// parent's parent: a creek may fork back at a sixty degree angle but not
    /// curl round.
    fn beside_its_own_way(&self, hex: Hex) -> bool {
        let mut current = self
            .parent(hex)
            .and_then(|parent| self.parent(parent))
            .and_then(|grandparent| self.parent(grandparent));
        while let Some(downhill) = current {
            if downhill.distance(hex) == 1 {
                return true;
            }
            current = self.parent(downhill);
        }
        false
    }

    /// Whether `first` and `second` are neighbouring hexes of the forest that
    /// do not drain into one another: two creeks side by side.
    fn side_by_side(&self, first: Hex, second: Hex) -> bool {
        first != second
            && first.distance(second) == 1
            && self.contains(first)
            && self.contains(second)
            && self.parent(first) != Some(second)
            && self.parent(second) != Some(first)
    }

    fn neighbours_in_forest(&self, hex: Hex) -> Vec<Hex> {
        self.parent(hex)
            .into_iter()
            .chain(self.children(hex).iter().copied())
            .collect()
    }

    /// The longest run of pairs of tiles side by side that `leaf`, a hex that
    /// was just added, ends: the pairs run along two chains of the forest, a
    /// step along each chain from one pair to the next. Counted up to
    /// `SIDE_BY_SIDE`.
    fn longest_run_through(&self, leaf: Hex) -> usize {
        leaf.neighbours()
            .into_iter()
            .filter(|beside| self.side_by_side(leaf, *beside))
            .map(|beside| self.run_from(leaf, beside, None, None, SIDE_BY_SIDE))
            .max()
            .unwrap_or(0)
    }

    /// The length of the longest run that starts with the pair (`first`,
    /// `second`), which are side by side, and goes on away from the hexes
    /// `behind_first` and `behind_second`; never more than `room`.
    fn run_from(
        &self,
        first: Hex,
        second: Hex,
        behind_first: Option<Hex>,
        behind_second: Option<Hex>,
        room: usize,
    ) -> usize {
        if room <= 1 {
            return 1;
        }
        let mut longest = 1;
        for next_first in self.neighbours_in_forest(first) {
            if Some(next_first) == behind_first {
                continue;
            }
            for next_second in self.neighbours_in_forest(second) {
                if Some(next_second) != behind_second && self.side_by_side(next_first, next_second)
                {
                    let run = 1 + self.run_from(
                        next_first,
                        next_second,
                        Some(first),
                        Some(second),
                        room - 1,
                    );
                    longest = longest.max(run);
                }
            }
        }
        longest
    }

    /// The longest run of creeks side by side anywhere in the forest, up to
    /// `SIDE_BY_SIDE`. Only the tests ask.
    #[cfg(test)]
    pub(super) fn longest_run(&self) -> usize {
        self.members
            .iter()
            .map(|hex| {
                hex.neighbours()
                    .into_iter()
                    .filter(|beside| self.side_by_side(*hex, *beside))
                    .map(|beside| self.run_from(*hex, beside, None, None, SIDE_BY_SIDE))
                    .max()
                    .unwrap_or(0)
            })
            .max()
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mouth hex at the origin leaving by door 3 (west) and a chain of hexes
    /// from it to the east.
    fn chain(from: Hex, direction: usize, length: usize, mouth_door: usize) -> Tree {
        let mut tree = Tree::new(BTreeMap::from([(from, mouth_door)]));
        let mut current = from;
        for _ in 0..length {
            let next = current.neighbour(direction);
            tree.add(next, current);
            current = next;
        }
        tree
    }

    #[test]
    fn the_arrival_of_a_hex_is_the_way_the_creek_runs_into_it_and_at_a_mouth_away_from_the_door() {
        let tree = chain(Hex::new(0, 0), 0, 2, 3);
        assert_eq!(tree.arrival(Hex::new(0, 0)), 0);
        assert_eq!(tree.arrival(Hex::new(1, 0)), 0);
        assert_eq!(tree.arrival(Hex::new(2, 0)), 0);
        assert_eq!(tree.depth(Hex::new(2, 0)), 2);
    }

    #[test]
    fn two_chains_of_three_tiles_beside_each_other_are_a_run_and_two_of_two_are_not() {
        // Two mouths in neighbouring rows, chains running east, side by side:
        // the mouth hexes are the first pair, each step along a pair more.
        let upper = Hex::new(0, 0);
        let lower = upper.neighbour(5);
        let mut tree = Tree::new(BTreeMap::from([(upper, 3), (lower, 3)]));
        assert_eq!(tree.longest_run(), 1);
        let (first_upper, first_lower) = (upper.neighbour(0), lower.neighbour(0));
        tree.add(first_upper, upper);
        assert!(!tree.would_crowd(first_lower, lower));
        tree.add(first_lower, lower);
        assert_eq!(tree.longest_run(), 2);
        let (second_upper, second_lower) = (first_upper.neighbour(0), first_lower.neighbour(0));
        tree.add(second_upper, first_upper);
        assert!(tree.would_crowd(second_lower, first_lower));
        // A third pair that bends away from the other chain is not beside it.
        assert!(!tree.would_crowd(first_lower.neighbour(5), first_lower));
    }

    #[test]
    fn a_hex_beside_the_creek_it_drains_into_is_not_a_creek_beside_it() {
        let tree = chain(Hex::new(0, 0), 0, 4, 3);
        assert_eq!(tree.longest_run(), 0);
    }

    #[test]
    fn taking_a_leaf_away_leaves_the_rest_as_it_was() {
        let mut tree = chain(Hex::new(0, 0), 0, 3, 3);
        let before: Vec<Hex> = tree.hexes().collect();
        tree.add(Hex::new(0, 1), Hex::new(0, 0));
        tree.remove_leaf(Hex::new(0, 1));
        assert_eq!(tree.hexes().collect::<Vec<_>>(), before);
        assert_eq!(tree.children(Hex::new(0, 0)), [Hex::new(1, 0)]);
    }
}
