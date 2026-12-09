//! Reaches: the tree cut at its forks into stretches, each of which becomes one
//! line with one width, because a `Line` has only one. A width says how much
//! drains through the stretch: a tip carries only the hexes beyond its own, the
//! trunk carries all of its mouth's basin, and what lies between two forks
//! carries a part of it. So along any way from a tip to its mouth the width
//! never goes down, and the trunk is the widest.

use super::tree::Tree;
use crate::hex::Hex;
use crate::kinds::CreekRules;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Width {
    /// From the mouth to the first fork, or to the tip if there is none.
    Trunk,
    /// Between two forks.
    Reach,
    /// From a fork to a tip.
    Tip,
}

impl Width {
    pub(super) fn metres(self, rules: &CreekRules) -> f64 {
        match self {
            Width::Trunk => rules.trunk_width,
            Width::Reach => rules.reach_width,
            Width::Tip => rules.tip_width,
        }
    }
}

/// A stretch of creek between two forks, a fork and a tip, or a mouth and
/// either, with the hexes it runs through.
#[derive(Debug)]
pub(super) struct Reach {
    /// The hexes it runs through, from its uphill end to its downhill end: a
    /// fork or tip first, a fork or mouth hex last.
    pub(super) hexes: Vec<Hex>,
    /// The door it leaves the region by, when it runs out through a mouth, and
    /// ends there; otherwise it ends at the centre of the fork it runs into.
    pub(super) mouth: Option<usize>,
    pub(super) width: Width,
}

/// The reaches of `tree`: one for every fork and every tip, running down to the
/// next fork or out of the mouth.
pub(super) fn cut(tree: &Tree) -> Vec<Reach> {
    let mut reaches = Vec::new();
    for top in tree.hexes() {
        let children = tree.children(top).len();
        if children == 1 {
            continue;
        }
        let mut hexes = vec![top];
        let mut current = top;
        let mouth = loop {
            if let Some(door) = tree.mouth_door(current) {
                break Some(door);
            }
            let parent = tree.parent(current).expect("a hex that is no mouth drains");
            hexes.push(parent);
            if tree.children(parent).len() > 1 {
                break None;
            }
            current = parent;
        };
        let width = if mouth.is_some() {
            Width::Trunk
        } else if children == 0 {
            Width::Tip
        } else {
            Width::Reach
        };
        reaches.push(Reach {
            hexes,
            mouth,
            width,
        });
    }
    reaches
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// A mouth hex at the origin, a trunk east to (2, 0), which forks into a
    /// tip to (3, -1) and a branch (2, 1) -> (1, 2) that forks again into
    /// (0, 3) and (1, 3).
    fn forked() -> Tree {
        let mut tree = Tree::new(BTreeMap::from([(Hex::new(0, 0), 3)]));
        for (hex, parent) in [
            (Hex::new(1, 0), Hex::new(0, 0)),
            (Hex::new(2, 0), Hex::new(1, 0)),
            (Hex::new(3, -1), Hex::new(2, 0)),
            (Hex::new(2, 1), Hex::new(2, 0)),
            (Hex::new(1, 2), Hex::new(2, 1)),
            (Hex::new(0, 3), Hex::new(1, 2)),
            (Hex::new(1, 3), Hex::new(1, 2)),
        ] {
            tree.add(hex, parent);
        }
        tree
    }

    #[test]
    fn a_tree_is_cut_at_its_forks_into_a_trunk_reaches_and_tips() {
        let reaches = cut(&forked());
        let by_top = |top: Hex| reaches.iter().find(|reach| reach.hexes[0] == top).unwrap();
        // The trunk, from the first fork out through the mouth.
        let trunk = by_top(Hex::new(2, 0));
        assert_eq!(trunk.width, Width::Trunk);
        assert_eq!(trunk.mouth, Some(3));
        assert_eq!(trunk.hexes.len(), 3);
        // Between the two forks.
        let between = by_top(Hex::new(1, 2));
        assert_eq!(between.width, Width::Reach);
        assert_eq!(
            between.hexes,
            [Hex::new(1, 2), Hex::new(2, 1), Hex::new(2, 0)]
        );
        assert_eq!(between.mouth, None);
        for tip in [Hex::new(3, -1), Hex::new(0, 3), Hex::new(1, 3)] {
            assert_eq!(by_top(tip).width, Width::Tip, "{tip:?}");
        }
        assert_eq!(reaches.len(), 5);
    }

    #[test]
    fn a_tree_without_a_fork_is_one_trunk() {
        let mut tree = Tree::new(BTreeMap::from([(Hex::new(0, 0), 3)]));
        tree.add(Hex::new(1, 0), Hex::new(0, 0));
        let reaches = cut(&tree);
        assert_eq!(reaches.len(), 1);
        assert_eq!(reaches[0].width, Width::Trunk);
        assert_eq!(reaches[0].hexes, [Hex::new(1, 0), Hex::new(0, 0)]);
    }
}
