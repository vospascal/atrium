//! A tree that stands: what a consumer needs to put a tree on the ground as a
//! thing with a height, and the one place that says how a tree is proportioned.
//!
//! From above a tree is its crown, a circle (`svg::tree`). Standing, it is a
//! crown on a trunk. The crown is a ball of the tree's radius flattened to
//! `FLATTENING` of it in height, with its top exactly at the tree's height; the
//! trunk goes from the foot to the middle of the crown. The 3D model
//! (`model::trees`) and a consumer of `Pieces::trees` both read the
//! proportions here, so a tree is the same shape in the file and on the screen.

use crate::layout::Tree;

/// How much of its radius half a crown is high.
const FLATTENING: f64 = 0.8;
/// How wide a trunk is, as a fraction of the crown's radius.
const TRUNK_RADIUS: f64 = 0.08;
/// The shortest a trunk is, in metres, for a tree whose crown reaches the
/// ground: it is still a cylinder with a height.
const SHORTEST_TRUNK: f64 = 0.05;

/// A tree that stands on the map: where its foot is, how large it is, and its
/// colours. Metres, at the real size.
///
/// The crown is an ellipsoid: `radius` wide in every direction along the
/// ground, `crown_half_height` up and down from its middle, which is
/// `crown_middle` above the foot. The trunk is a cylinder of `trunk_radius`
/// from the foot up `trunk_height`, into the crown. The foot stands on the
/// ground, whose height is the piece's (`Pieces::heights`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StandingTree {
    east: f64,
    north: f64,
    radius: f64,
    height: f64,
    crown: [u8; 3],
    outline: [u8; 3],
    trunk: [u8; 3],
}

impl StandingTree {
    /// `tree` with the colours the drawing gives it.
    pub(crate) fn new(
        tree: &Tree,
        crown: [u8; 3],
        outline: [u8; 3],
        trunk: [u8; 3],
    ) -> StandingTree {
        StandingTree {
            east: tree.point.x,
            north: tree.point.y,
            radius: tree.radius,
            height: tree.height,
            crown,
            outline,
            trunk,
        }
    }

    /// Where the foot is: metres east.
    pub fn east(&self) -> f64 {
        self.east
    }

    /// Where the foot is: metres north.
    pub fn north(&self) -> f64 {
        self.north
    }

    /// The radius of the crown as seen from above, in metres.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// How tall the tree stands above the ground at its foot: the top of its crown.
    pub fn height(&self) -> f64 {
        self.height
    }

    /// How far the crown reaches up and down from its middle.
    pub fn crown_half_height(&self) -> f64 {
        crown_half_height(self.radius)
    }

    /// How high the middle of the crown is above the foot.
    pub fn crown_middle(&self) -> f64 {
        crown_middle(self.height, self.radius)
    }

    /// The radius of the trunk.
    pub fn trunk_radius(&self) -> f64 {
        trunk_radius(self.radius)
    }

    /// How high the trunk goes from the foot: to the middle of the crown.
    pub fn trunk_height(&self) -> f64 {
        trunk_height(self.height, self.radius)
    }

    /// The colour of the crown, as red, green and blue.
    pub fn crown_colour(&self) -> [u8; 3] {
        self.crown
    }

    /// The colour of the line round the crown.
    pub fn outline_colour(&self) -> [u8; 3] {
        self.outline
    }

    /// The colour of the trunk.
    pub fn trunk_colour(&self) -> [u8; 3] {
        self.trunk
    }

    /// `hash` with this tree mixed in, for a piece's fingerprint.
    pub(crate) fn mixed_into(&self, hash: u64) -> u64 {
        let numbers = [self.east, self.north, self.radius, self.height]
            .into_iter()
            .map(f64::to_bits);
        let colours = [self.crown, self.outline, self.trunk]
            .into_iter()
            .map(|[red, green, blue]| u64::from(u32::from_be_bytes([0, red, green, blue])));
        numbers.chain(colours).fold(hash, |hash, bits| {
            (hash ^ bits).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }
}

/// How far a crown of `radius` reaches up and down from its middle.
pub(crate) fn crown_half_height(radius: f64) -> f64 {
    FLATTENING * radius
}

/// How high the middle of the crown of a tree is above its foot. It is under
/// the ground for a tree lower than its crown is high, whose crown then stands
/// in the ground: scrub is such a tree.
pub(crate) fn crown_middle(height: f64, radius: f64) -> f64 {
    height - crown_half_height(radius)
}

/// The radius of the trunk under a crown of `radius`.
pub(crate) fn trunk_radius(radius: f64) -> f64 {
    TRUNK_RADIUS * radius
}

/// How high the trunk of a tree goes from its foot.
pub(crate) fn trunk_height(height: f64, radius: f64) -> f64 {
    crown_middle(height, radius).max(SHORTEST_TRUNK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::TreeClass;
    use crate::point::Point;

    fn tree(radius: f64, height: f64) -> StandingTree {
        let tree = Tree {
            point: Point::new(12.0, -7.5),
            radius,
            height,
            class: TreeClass::Plain,
        };
        StandingTree::new(&tree, [95, 122, 58], [63, 85, 38], [74, 59, 42])
    }

    #[test]
    fn the_top_of_the_crown_is_the_height_of_the_tree_and_the_trunk_ends_in_its_middle() {
        let oak = tree(4.0, 14.0);
        assert_eq!((oak.east(), oak.north()), (12.0, -7.5));
        assert!((oak.crown_middle() + oak.crown_half_height() - oak.height()).abs() < 1e-12);
        assert_eq!(oak.crown_half_height(), 3.2);
        assert_eq!(oak.trunk_height(), oak.crown_middle());
        assert!((oak.trunk_radius() - 0.32).abs() < 1e-12);
        assert_eq!(oak.crown_colour(), [95, 122, 58]);
        assert_eq!(oak.outline_colour(), [63, 85, 38]);
        assert_eq!(oak.trunk_colour(), [74, 59, 42]);
    }

    #[test]
    fn a_tree_lower_than_its_crown_keeps_its_top_and_a_trunk_that_is_a_cylinder() {
        let scrub = tree(2.0, 1.2);
        assert!(scrub.crown_middle() < 0.0);
        assert!((scrub.crown_middle() + scrub.crown_half_height() - 1.2).abs() < 1e-12);
        assert_eq!(scrub.trunk_height(), 0.05);
    }

    #[test]
    fn trees_that_differ_give_another_fingerprint() {
        let (oak, taller) = (tree(4.0, 14.0), tree(4.0, 14.5));
        assert_ne!(oak.mixed_into(3), taller.mixed_into(3));
        assert_eq!(oak.mixed_into(3), tree(4.0, 14.0).mixed_into(3));
    }
}
