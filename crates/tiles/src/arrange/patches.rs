//! Mixed land: each land kind is split into patches of three to five tiles,
//! and every patch is grown from a start of its own.
//!
//! A kind with fewer than three tiles is one patch of what it has. Otherwise
//! sizes are drawn from three to five, and a size is not drawn that would leave
//! one or two tiles over: they would be a patch of their own, so the draw is
//! among the sizes that leave none or three or more. (Seven tiles are three
//! and four, six are three and three.)

use crate::random::Random;

use super::grow::Growth;

/// The smallest and the largest patch of a kind that has tiles enough for it.
const SMALLEST: usize = 3;
const LARGEST: usize = 5;

/// The sizes of the patches a kind of `count` tiles is split into, which sum to `count`.
fn sizes(count: usize, random: &mut Random) -> Vec<usize> {
    let mut sizes = Vec::new();
    let mut left = count;
    while left > LARGEST {
        let allowed: Vec<usize> = (SMALLEST..=LARGEST)
            .filter(|size| !matches!(left - size, 1 | 2))
            .collect();
        let size = allowed[random.below(allowed.len())];
        sizes.push(size);
        left -= size;
    }
    if left > 0 {
        sizes.push(left);
    }
    sizes
}

/// Every kind of `kinds` split into patches: the patches of a kind one after
/// another, the kinds in the order given.
pub(super) fn split(kinds: Vec<Growth>, random: &mut Random) -> Vec<Growth> {
    kinds
        .into_iter()
        .flat_map(|kind| {
            sizes(kind.count, random)
                .into_iter()
                .map(|size| Growth::new(kind.kind, size, kind.clump))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sizes_sum_to_the_count_and_are_three_to_five_unless_there_are_fewer_than_three() {
        let mut random = Random::new(4);
        for count in 1..60 {
            for _ in 0..20 {
                let found = sizes(count, &mut random);
                assert_eq!(found.iter().sum::<usize>(), count);
                if count < SMALLEST {
                    assert_eq!(found, [count]);
                } else {
                    assert!(
                        found.iter().all(|size| (SMALLEST..=LARGEST).contains(size)),
                        "{count}: {found:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn six_tiles_are_two_patches_of_three_and_seven_are_three_and_four() {
        let mut random = Random::new(9);
        for _ in 0..20 {
            assert_eq!(sizes(6, &mut random), [3, 3]);
            let mut seven = sizes(7, &mut random);
            seven.sort();
            assert_eq!(seven, [3, 4]);
        }
    }
}
