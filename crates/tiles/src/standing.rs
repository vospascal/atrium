//! A tree that stands: what a consumer needs to put a tree on the ground as a
//! thing with a height, and the one place that says how a tree is proportioned.
//!
//! From above a tree is its crown, a circle (`svg::tree`). Standing, it is a
//! crown on a trunk. The crown is a ball of the tree's radius flattened to
//! `FLATTENING` of it in height, with its top exactly at the tree's height; the
//! trunk goes from the foot to the middle of the crown. The 3D model
//! (`model::trees`) and a consumer of `Pieces::trees` both read the
//! proportions here, so a tree is the same shape in the file and on the screen.

use crate::kinds::TileKind;
use crate::layout::{Tree, TreeClass};
use crate::species::Species;

/// How much of its radius half a crown is high.
const FLATTENING: f64 = 0.8;
/// How wide a trunk is, as a fraction of the crown's radius.
const TRUNK_RADIUS: f64 = 0.08;
/// The shortest a trunk is, in metres, for a tree whose crown reaches the
/// ground: it is still a cylinder with a height.
const SHORTEST_TRUNK: f64 = 0.05;

/// How a tree grows, which is how it is drawn seen near: a crown of clumps of leaves on branches; a pine, a tall bare trunk with a few flat clumps of
/// needles at its top, as the sketches' heath pines are; or an apple tree, a crown on a short thick
/// trunk with apples on it, as the sketches' orchard is; or a birch, a slim white trunk to its top
/// with small clumps of leaves along it, as the sketches' bog birches are; or an alder, a straight
/// trunk on spreading roots forking into a few upright limbs with clumps along them, as the
/// sketches' carr is; or a tree of Pascal's reference sheets (`Species`), each drawn by its own row of
/// numbers, of which a wood is a mix. The willows of a lane are of those: weeping willows
/// (`Species::WeepingWillow`; Pascal 2026-12-18, of the plain willow they were: "current tree model is more
/// the distance version", "we need slightly more details").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Growth {
    Crown,
    Pine,
    Apple,
    Birch,
    Alder,
    Species(Species),
}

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
    growth: Growth,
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
            // the only trees in a row are the weeping willows of a lane; a heath's trees are pines, an
            // orchard's apple trees, a bog's birches, a carr's alders; a wood's are a mix of its
            // trees but for the scrub at its edge, which keeps the plain crown
            growth: match (tree.class, tree.kind) {
                (TreeClass::Row, _) => Growth::Species(Species::WeepingWillow),
                (_, TileKind::Heath) => Growth::Pine,
                (_, TileKind::Orchard) => Growth::Apple,
                (_, TileKind::Bog) => Growth::Birch,
                (_, TileKind::Carr) => Growth::Alder,
                // by a sheltered shore of the sea a wood is the low oak wood of a creek's banks (`scatter/trees.rs`)
                (TreeClass::Plain | TreeClass::Core, TileKind::Wood) => Growth::Species(
                    Species::of_a_wood_by_the_tide((tree.point.x, tree.point.y), tree.by_the_tide),
                ),
                _ => Growth::Crown,
            },
        }
    }

    /// A tree placed by hand, not by a layout: its foot, the radius of its crown, how tall it
    /// stands, its colours and how it grows. The map app's shader bench stands one alone, to judge its look.
    pub fn placed(
        (east, north): (f64, f64),
        radius: f64,
        height: f64,
        [crown, outline, trunk]: [[u8; 3]; 3],
        growth: Growth,
    ) -> StandingTree {
        StandingTree {
            east,
            north,
            radius,
            height,
            crown,
            outline,
            trunk,
            growth,
        }
    }

    /// How it grows: a crown, a willow, a pine, an apple tree, a birch, an alder or a species of the
    /// reference sheets.
    pub fn growth(&self) -> Growth {
        self.growth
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
        let growth = std::iter::once(match self.growth {
            Growth::Crown => 0,
            Growth::Pine => 1,
            Growth::Apple => 2,
            Growth::Birch => 3,
            Growth::Alder => 4,
            Growth::Species(species) => 5 + species.index() as u64,
        });
        numbers
            .chain(colours)
            .chain(growth)
            .fold(hash, |hash, bits| {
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
            kind: TileKind::Wood,
            by_the_tide: 0.0,
        };
        StandingTree::new(&tree, [95, 122, 58], [63, 85, 38], [74, 59, 42])
    }

    #[test]
    fn each_kind_of_land_grows_its_own_tree_and_a_wood_a_mix_of_species() {
        for (class, kind, growth) in [
            (
                TreeClass::Row,
                TileKind::Willows,
                Growth::Species(Species::WeepingWillow),
            ),
            (TreeClass::Plain, TileKind::Heath, Growth::Pine),
            (TreeClass::Scrub, TileKind::Wood, Growth::Crown),
            (TreeClass::Plain, TileKind::Orchard, Growth::Apple),
            (TreeClass::Plain, TileKind::Carr, Growth::Alder),
            (TreeClass::Scrub, TileKind::Carr, Growth::Alder),
            (TreeClass::Plain, TileKind::Bog, Growth::Birch),
        ] {
            let tree = Tree {
                point: Point::new(0.0, 0.0),
                radius: 1.8,
                height: 4.0,
                class,
                kind,
                by_the_tide: 0.0,
            };
            let standing = StandingTree::new(&tree, [0; 3], [0; 3], [0; 3]);
            assert_eq!(standing.growth(), growth, "{class:?} in {kind:?}");
        }
        // the trees of a wood but its scrub are its species
        for class in [TreeClass::Plain, TreeClass::Core] {
            let tree = Tree {
                point: Point::new(31.0, -12.5),
                radius: 3.0,
                height: 14.0,
                class,
                kind: TileKind::Wood,
                by_the_tide: 0.0,
            };
            let standing = StandingTree::new(&tree, [0; 3], [0; 3], [0; 3]);
            let species = Species::of_a_wood((31.0, -12.5));
            assert_eq!(standing.growth(), Growth::Species(species));
        }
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
