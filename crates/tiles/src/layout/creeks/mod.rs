//! Tidal creeks: a region of a kind that has creeks (marsh) grows its own
//! branching water lines, so nobody places them. One file for each step:
//!
//! 1. `regions`: the connected sets of hexes of the kind;
//! 2. `mouths`: where the region's creeks leave it, a few spread along its shore;
//! 3. `tree` and `grow`: the creek hexes, a tree from each mouth, grown inland
//!    one hex at a time (`tree` holds what is grown and the one rule about it);
//! 4. `prune`: the tips taken off again, so that not every hex has a creek;
//! 5. `reaches`: the tree cut at its forks into the stretches that are lines,
//!    each with its width;
//! 6. `course`: the control points of a stretch: joints off the hex centres,
//!    the doors crossed somewhere along them, a swing where it runs straight;
//! 7. `network`: the steps in order, for every region, as `Line`s.
//!
//! Everything up to `reaches` is about hexes and not about metres, so what the
//! creeks of a region *are* is testable without a map or a warp.

mod course;
mod grow;
mod mouths;
mod network;
mod prune;
mod reaches;
mod regions;
mod tree;

pub(super) use network::build;
