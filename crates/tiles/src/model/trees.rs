//! The trees: placed copies of two shared solids, not geometry of their own.
//!
//! That is what lets the app or a script swap them for real trees later: a
//! tree is a node named `tree.<kind>.<class>` that says its kind, class, crown
//! radius and height, with a trunk and a crown placed relative to its foot.
//! The foot is the tree's point on the ground. The crown is the unit sphere
//! scaled to the tree's radius and flattened in height, with its top exactly
//! at the tree's height; the trunk is the unit cylinder from the ground to the
//! crown's centre. How a tree is proportioned is said in `standing`, which a
//! consumer that draws trees itself reads too.

use crate::layout::{Layout, Tree, TreeClass};
use crate::standing::{crown_half_height, crown_middle, trunk_height, trunk_radius};
use crate::svg;

use super::materials::{matte, Materials};
use super::parts::{PlacedTree, Placing};

/// What a class is called in a name and in the numbers a tree carries.
fn class_name(class: TreeClass) -> &'static str {
    match class {
        TreeClass::Scrub => "scrub",
        TreeClass::Plain => "plain",
        TreeClass::Core => "core",
        TreeClass::Row => "row",
    }
}

/// The kind a tree is of: the ground it stands on, or for a tree of a planted
/// row the kind of the line it stands along (the nearest one).
fn kind_name(layout: &Layout, tree: &Tree) -> &'static str {
    if tree.class == TreeClass::Row {
        return layout
            .lines
            .iter()
            .filter(|line| line.family.row().is_some())
            .min_by(|first, second| {
                let distance = |line: &crate::layout::Line| {
                    tree.point.distance_to_line(&line.points, line.closed)
                };
                distance(first).total_cmp(&distance(second))
            })
            .map_or("unknown", |line| line.kind.name());
    }
    layout
        .surface
        .ground(tree.point)
        .map_or("unknown", |kind| kind.name())
}

/// One placed tree for every tree of the layout, in the layout's order, of
/// copies of the shared solids `crown` and `trunk`.
pub(super) fn place(
    layout: &Layout,
    materials: &mut Materials,
    crown: usize,
    trunk: usize,
) -> Vec<PlacedTree> {
    let trunk_material = materials.id(matte("tree.trunk", svg::TRUNK, 1.0));
    layout
        .trees
        .iter()
        .map(|tree| {
            let class = class_name(tree.class);
            let kind = kind_name(layout, tree);
            let ground = layout.surface.height_near(tree.point);
            let crown_centre = crown_middle(tree.height, tree.radius);
            let (fill, _) = svg::tree_colours(tree.class);
            let crown_material = materials.id(matte(format!("tree.crown.{class}"), fill, 1.0));
            PlacedTree {
                name: format!("tree.{kind}.{class}"),
                kind,
                class,
                radius: tree.radius,
                height: tree.height,
                foot: [tree.point.x, tree.point.y, ground],
                trunk: Placing {
                    shared: trunk,
                    material: trunk_material,
                    translation: [0.0, 0.0, 0.0],
                    scale: [
                        trunk_radius(tree.radius),
                        trunk_radius(tree.radius),
                        trunk_height(tree.height, tree.radius),
                    ],
                },
                crown: Placing {
                    shared: crown,
                    material: crown_material,
                    translation: [0.0, 0.0, crown_centre],
                    scale: [tree.radius, tree.radius, crown_half_height(tree.radius)],
                },
            }
        })
        .collect()
}
