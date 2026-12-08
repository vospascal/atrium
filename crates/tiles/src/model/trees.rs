//! The trees: placed copies of two shared solids, not geometry of their own.
//!
//! That is what lets the app or a script swap them for real trees later: a
//! tree is a node named `tree.<kind>.<class>` that says its kind, class, crown
//! radius and height, with a trunk and a crown placed relative to its foot.
//! The foot is the tree's point on the ground. The crown is the unit sphere
//! scaled to the tree's radius and flattened to `FLATTENING` of it in height,
//! with its centre `FLATTENING * radius` under the tree's top, so the top of
//! the crown is exactly the tree's height. The trunk is the unit cylinder, `TRUNK_RADIUS`
//! of the crown's radius wide, from the ground to the crown's centre.

use crate::layout::{Layout, Tree, TreeClass};
use crate::svg;

use super::materials::{matte, Materials};
use super::parts::{PlacedTree, Placing};

/// How much of its radius a crown is high.
const FLATTENING: f64 = 0.8;
/// How wide a trunk is, as a fraction of the crown's radius.
const TRUNK_RADIUS: f64 = 0.08;
/// The shortest a trunk is, in metres, for a tree whose crown reaches the
/// ground: it is still a cylinder with a height and a normal.
const SHORTEST_TRUNK: f64 = 0.05;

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
            let crown_centre = tree.height - FLATTENING * tree.radius;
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
                        TRUNK_RADIUS * tree.radius,
                        TRUNK_RADIUS * tree.radius,
                        crown_centre.max(SHORTEST_TRUNK),
                    ],
                },
                crown: Placing {
                    shared: crown,
                    material: crown_material,
                    translation: [0.0, 0.0, crown_centre],
                    scale: [tree.radius, tree.radius, FLATTENING * tree.radius],
                },
            }
        })
        .collect()
}
