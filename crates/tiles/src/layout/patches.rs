//! Patches: the connected sets of sixths of one ground.
//!
//! Two sixths are connected across a segment that is not a border: the next
//! sixth of the same hex across a spoke, and a sixth of the neighbouring hex
//! across a half-edge, when their grounds are the same. So the two sides of a
//! line hex that have the same ground are one patch.
//!
//! The regions are these patches with their outlines (`regions`), and the
//! border chains ask how big the patch on either side of them is (`chains`):
//! a patch of one or two tiles is too small to be laid out as a polygon.

use std::collections::{BTreeMap, BTreeSet};

use crate::layout::ground::{Ground, Grounds};
use crate::layout::sixths::Sixth;

pub(crate) struct Patches {
    /// Every patch, in the order of its first sixth: its ground and its sixths.
    patches: Vec<(Ground, BTreeSet<Sixth>)>,
    /// Which patch every sixth is in.
    patch_of: BTreeMap<Sixth, usize>,
}

impl Patches {
    pub(crate) fn new(grounds: &Grounds) -> Patches {
        let sixths: Vec<(Sixth, Ground)> = grounds.sixths().collect();
        let index_of: BTreeMap<Sixth, usize> = sixths
            .iter()
            .enumerate()
            .map(|(index, (sixth, _))| (*sixth, index))
            .collect();
        let mut parent: Vec<usize> = (0..sixths.len()).collect();
        for (index, (sixth, ground)) in sixths.iter().enumerate() {
            for side in sixth.sides() {
                let joined = index_of
                    .get(&side.across)
                    .filter(|other| sixths[**other].1 == *ground);
                if let Some(other) = joined {
                    let (a, b) = (root(&mut parent, index), root(&mut parent, *other));
                    // The earlier sixth is the root, so a patch is found at its first sixth.
                    parent[a.max(b)] = a.min(b);
                }
            }
        }
        let mut members: BTreeMap<usize, BTreeSet<Sixth>> = BTreeMap::new();
        for (index, (sixth, _)) in sixths.iter().enumerate() {
            let first = root(&mut parent, index);
            members.entry(first).or_default().insert(*sixth);
        }
        let patches: Vec<(Ground, BTreeSet<Sixth>)> = members
            .into_iter()
            .map(|(first, sixths_of)| (sixths[first].1, sixths_of))
            .collect();
        let patch_of = patches
            .iter()
            .enumerate()
            .flat_map(|(patch, (_, sixths_of))| sixths_of.iter().map(move |sixth| (*sixth, patch)))
            .collect();
        Patches { patches, patch_of }
    }

    /// Every patch, in a fixed order: its ground and its sixths.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (Ground, &BTreeSet<Sixth>)> + '_ {
        self.patches
            .iter()
            .map(|(ground, sixths_of)| (*ground, sixths_of))
    }

    /// How many sixths the patch of `sixth` has; a tile is six of them. Nothing
    /// where there is no hex.
    pub(crate) fn sixth_count(&self, sixth: Sixth) -> usize {
        self.patch_of
            .get(&sixth)
            .map_or(0, |patch| self.patches[*patch].1.len())
    }
}

fn root(parent: &mut [usize], mut index: usize) -> usize {
    while parent[index] != index {
        parent[index] = parent[parent[index]];
        index = parent[index];
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::TileMap;
    use crate::kinds::TileKind;
    use crate::layout::links::Links;

    fn patches_of(text: &str) -> (TileMap, Patches) {
        let map = TileMap::parse(text).expect("the map reads");
        let links = Links::new(&map, 1);
        let grounds = Grounds::new(&map, &links);
        let patches = Patches::new(&grounds);
        (map, patches)
    }

    /// The sizes of the patches of `kind`, in sixths, smallest first.
    fn sizes(patches: &Patches, kind: TileKind) -> Vec<usize> {
        let mut sizes: Vec<usize> = patches
            .iter()
            .filter(|(ground, _)| *ground == kind)
            .map(|(_, sixths_of)| sixths_of.len())
            .collect();
        sizes.sort_unstable();
        sizes
    }

    #[test]
    fn a_patch_is_as_many_sixths_as_six_times_its_tiles() {
        let (map, patches) = patches_of(
            "pa  pa  pa  pa  pa\n  pa  cr  cr  pa  pa\npa  pa  pa  pa  cr\n  pa  pa  pa  pa  pa\n",
        );
        assert_eq!(sizes(&patches, TileKind::Crop), vec![6, 12]);
        assert_eq!(sizes(&patches, TileKind::Pasture), vec![17 * 6]);
        for (hex, kind) in map.hexes() {
            let expected = match kind {
                TileKind::Pasture => 17 * 6,
                _ => patches.sixth_count(Sixth::new(hex, 0)),
            };
            for corner in 0..6 {
                assert_eq!(patches.sixth_count(Sixth::new(hex, corner)), expected);
            }
        }
    }

    #[test]
    fn every_sixth_is_in_one_patch_and_a_sixth_off_the_map_in_none() {
        let (map, patches) = patches_of("pa  cr\n  cr  pa\n");
        let total: usize = patches.iter().map(|(_, sixths_of)| sixths_of.len()).sum();
        assert_eq!(total, map.hexes().count() * 6);
        let (inside, _) = map.hexes().next().expect("the map has a hex");
        let outside = (0..6)
            .map(|direction| inside.neighbour(direction))
            .find(|hex| map.hexes().all(|(other, _)| other != *hex))
            .expect("a hex of a small map has a neighbour off the map");
        assert_eq!(patches.sixth_count(Sixth::new(outside, 0)), 0);
    }
}
