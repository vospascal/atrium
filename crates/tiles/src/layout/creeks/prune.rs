//! Pruning: the grown forest takes in every hex it can, and a marsh is not all
//! creek. Tips are taken off, one at a time, until the share of the region's
//! hexes that carry a creek is what the seed asked for.
//!
//! Only a tip is taken: a hex nothing drains into, that is not a mouth hex and
//! has a fork between it and its mouth, so the trunk (the way from a mouth to
//! its first fork) stays, and a creek is never cut off from its mouth. Short
//! twigs go first, and a region that has only a trunk keeps all of it, so a
//! region of one or two hexes keeps its one creek.
//!
//! Short twigs going first would take every fork's last branch and leave
//! trunks, so a branch is not pruned away altogether (which ends a fork) while
//! there are no more forks than one for every `HEXES_PER_FORK` hexes kept.

use super::tree::Tree;
use crate::hex::Hex;
use crate::random::Random;

/// About how many hexes are kept for every fork that is kept.
const HEXES_PER_FORK: usize = 5;

/// A hex that may be taken off, and how many hexes of its twig go with it if
/// the twig is pruned back to its fork.
struct Twig {
    tip: Hex,
    length: usize,
}

/// The tips that may be taken off: the hexes with a fork above them, and the
/// length of the twig from the tip down to the fork.
fn twigs(tree: &Tree) -> Vec<Twig> {
    tree.hexes()
        .filter(|hex| tree.children(*hex).is_empty() && tree.mouth_door(*hex).is_none())
        .filter_map(|tip| {
            let mut length = 1;
            let mut current = tip;
            while let Some(parent) = tree.parent(current) {
                if tree.children(parent).len() > 1 {
                    return Some(Twig { tip, length });
                }
                length += 1;
                current = parent;
            }
            None
        })
        .collect()
}

/// Takes tips off `tree` until `keep` hexes are left, or none may be taken.
pub(super) fn prune(tree: &mut Tree, keep: usize, random: &mut Random) {
    let forks_kept = (keep + 1) / HEXES_PER_FORK;
    while tree.len() > keep {
        let mut found = twigs(tree);
        if tree.forks() <= forks_kept {
            found.retain(|twig| twig.length > 1);
        }
        // The shorter the twig, the likelier it goes: a branch is taken off
        // from its end, a bit at a time, and short ones first.
        let weights: Vec<f64> = found
            .iter()
            .map(|twig| 1.0 / (twig.length * twig.length) as f64)
            .collect();
        let total: f64 = weights.iter().sum();
        if found.is_empty() {
            return;
        }
        let mut pick = random.unit() * total;
        let index = weights
            .iter()
            .position(|weight| {
                pick -= weight;
                pick < 0.0
            })
            .unwrap_or(found.len() - 1);
        tree.remove_leaf(found[index].tip);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// A mouth hex at the origin with a trunk of two more hexes east and a fork
    /// at the end: a hex to the north-east and one to the south-east.
    fn forked() -> Tree {
        let mouth = Hex::new(0, 0);
        let mut tree = Tree::new(BTreeMap::from([(mouth, 3)]));
        tree.add(Hex::new(1, 0), mouth);
        tree.add(Hex::new(2, 0), Hex::new(1, 0));
        tree.add(Hex::new(3, -1), Hex::new(2, 0));
        tree.add(Hex::new(2, 1), Hex::new(2, 0));
        tree
    }

    #[test]
    fn the_tips_beyond_a_fork_go_and_the_trunk_stays() {
        let mut tree = forked();
        let mut random = Random::new(1);
        prune(&mut tree, 1, &mut random);
        // One tip goes; the other is then at the end of the trunk, which stays.
        assert_eq!(tree.len(), 4);
        assert!(tree.contains(Hex::new(0, 0)));
        assert!(tree.contains(Hex::new(1, 0)));
        assert!(tree.contains(Hex::new(2, 0)));
    }

    #[test]
    fn a_tree_that_is_only_a_trunk_is_never_pruned() {
        let mut random = Random::new(2);
        let mut chain = Tree::new(BTreeMap::from([(Hex::new(0, 0), 3)]));
        chain.add(Hex::new(1, 0), Hex::new(0, 0));
        prune(&mut chain, 1, &mut random);
        assert_eq!(chain.len(), 2);
    }

    #[test]
    fn a_fork_is_kept_while_there_are_few_forks_for_the_hexes_kept_and_a_longer_branch_is_cut_short(
    ) {
        let mut tree = forked();
        tree.add(Hex::new(1, 2), Hex::new(2, 1));
        let mut random = Random::new(2);
        // Six hexes, one fork: the long branch loses its tip and no more.
        prune(&mut tree, 5, &mut random);
        assert_eq!(tree.len(), 5);
        assert!(!tree.contains(Hex::new(1, 2)));
        prune(&mut tree, 4, &mut random);
        assert_eq!(
            tree.len(),
            5,
            "the fork's two branches are one hex each: they stay"
        );
        // Every hex still drains to the mouth.
        for hex in tree.hexes() {
            let mut current = hex;
            while let Some(parent) = tree.parent(current) {
                assert!(tree.contains(parent));
                current = parent;
            }
            assert_eq!(tree.mouth_door(current), Some(3));
        }
    }
}
