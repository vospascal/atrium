//! Trees. From above a tree is its crown, a circle. In a view that shows
//! height it stands: a soft shadow on the ground, a trunk up from the foot, and
//! a crown that is a circle with its top at the tree's height, with a lighter
//! patch towards the light so that it reads as round. Trees are drawn from north
//! to south, so that a nearer one covers a farther one.

use crate::layout::{Tree, TreeClass};
use crate::point::Point;

use super::drawing::Drawing;
use super::format::number;
use super::outline::clip_attribute;
use super::palette::*;
use super::sheet::{Circle, Group, Paint, Part, PathShape, Placed, Shape};

/// The shadow lies this far, as a fraction of the crown's radius, to the
/// south-east, away from the light.
const SHADOW_OFFSET: f64 = 0.35;
/// The lit patch of a crown: its radius as a fraction of the crown's, and how
/// far towards the light from the middle.
const PATCH_SIZE: f64 = 0.55;
const PATCH_OFFSET: f64 = 0.3;

pub(super) fn trees(drawing: &Drawing) -> Option<Group> {
    let mut trees: Vec<&Tree> = drawing.layout.trees.iter().collect();
    if drawing.view.shows_height() {
        // The farthest first, north down the page.
        trees.sort_by(|first, second| {
            second
                .point
                .y
                .total_cmp(&first.point.y)
                .then(first.point.x.total_cmp(&second.point.x))
        });
    }
    let mut shapes = Vec::new();
    for tree in trees {
        if drawing.view.shows_height() {
            shapes.extend(standing(drawing, tree));
        } else {
            shapes.push(crown_from_above(drawing, tree));
        }
    }
    Group::bare(shapes)
}

/// The colours of a crown and its outline, by where the tree stands.
pub(crate) fn colours(class: TreeClass) -> (&'static str, &'static str) {
    match class {
        TreeClass::Core => (TREE_CORE_FILL, TREE_CORE_EDGE),
        TreeClass::Scrub | TreeClass::Plain => (TREE_FILL, TREE_EDGE),
        TreeClass::Row => (ROW_TREE_FILL, ROW_TREE_EDGE),
    }
}

fn crown_from_above(drawing: &Drawing, tree: &Tree) -> Shape {
    let (fill, edge) = colours(tree.class);
    Circle::shape(
        drawing.at(tree.point, 0.0),
        tree.radius,
        format!(
            "r=\"{}\" fill=\"{fill}\" fill-opacity=\"0.85\" stroke=\"{edge}\" stroke-width=\"0.25\"",
            number(tree.radius)
        ),
    )
}

/// Where a standing tree is on the page: its foot on the ground and the middle
/// of its crown, a sphere of the crown's radius whose top is at the tree's
/// height. The top of the crown on the page is a radius above the middle.
struct Standing {
    foot: Point,
    crown: Point,
}

fn place(drawing: &Drawing, tree: &Tree) -> Standing {
    let ground = drawing.ground_height(tree.point);
    let foot = drawing.at(tree.point, ground);
    let crown = drawing.at(tree.point, ground + tree.height - tree.radius);
    drawing.reach_to(crown.y + tree.radius);
    Standing { foot, crown }
}

/// What becomes of the shadow of a tree, from where its middle is: whether
/// that is inside the map and how far from the rim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shadow {
    /// Its middle is off the map: nothing is drawn on the background.
    Left,
    /// All of it is on the map.
    Whole,
    /// It crosses the rim and is cut off there.
    Clipped,
}

/// A shadow is a disc of `radius` metres round its middle, which is
/// `rim_distance` metres from the rim (`inside` says on which side).
fn shadow_fate(inside: bool, rim_distance: f64, radius: f64) -> Shadow {
    if !inside {
        Shadow::Left
    } else if rim_distance < radius {
        Shadow::Clipped
    } else {
        Shadow::Whole
    }
}

fn shadow(drawing: &Drawing, tree: &Tree) -> Option<Shape> {
    let radius = tree.radius;
    let middle = tree.point + Point::new(1.0, -1.0) * (SHADOW_OFFSET * radius);
    let clipped = match shadow_fate(
        drawing.layout.surface.ground(middle).is_some(),
        drawing.outline.distance_up_to(middle, radius),
        radius,
    ) {
        Shadow::Left => return None,
        Shadow::Whole => false,
        Shadow::Clipped => true,
    };
    // The shadow is the crown's disc on the ground, a little away from the light.
    let on_the_page = drawing.on_ground(middle);
    let text = format!(
        "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{SHADOW}\" fill-opacity=\"{}\"{}/>\n",
        number(on_the_page.x),
        number(on_the_page.y),
        number(radius),
        number(radius * drawing.view.foreshortening()),
        number(SHADOW_OPACITY),
        if clipped { clip_attribute() } else { String::new() }
    );
    Some(if clipped {
        Placed::clipped(on_the_page, radius, text)
    } else {
        Placed::shape(on_the_page, radius, text)
    })
}

fn standing(drawing: &Drawing, tree: &Tree) -> Vec<Shape> {
    let (fill, edge) = colours(tree.class);
    let place = place(drawing, tree);
    let radius = tree.radius;
    let trunk_width = 0.3 + 0.1 * radius;
    let towards_the_light = Point::new(-PATCH_OFFSET * radius, PATCH_OFFSET * radius);
    let mut shapes: Vec<Shape> = shadow(drawing, tree).into_iter().collect();
    shapes.push(PathShape::shape(
        format!(
            "fill=\"none\" stroke=\"{TRUNK}\" stroke-width=\"{}\"",
            number(trunk_width)
        ),
        Paint::Line,
        vec![Part::line(vec![place.foot, place.crown], false)],
    ));
    shapes.push(Circle::shape(
        place.crown,
        radius,
        format!(
            "r=\"{}\" fill=\"{fill}\" stroke=\"{edge}\" stroke-width=\"0.25\"",
            number(radius)
        ),
    ));
    shapes.push(Circle::shape(
        place.crown + towards_the_light,
        radius * PATCH_SIZE,
        format!(
            "r=\"{}\" fill=\"{CROWN_LIGHT}\" fill-opacity=\"{}\"",
            number(radius * PATCH_SIZE),
            number(CROWN_LIGHT_OPACITY)
        ),
    ));
    shapes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_whose_middle_is_off_the_map_is_not_drawn_and_one_that_crosses_the_rim_is_clipped() {
        assert_eq!(shadow_fate(false, 0.5, 3.0), Shadow::Left);
        // Off the map is off, however near the rim the distance says it is.
        assert_eq!(shadow_fate(false, 20.0, 3.0), Shadow::Left);
        assert_eq!(shadow_fate(true, 2.9, 3.0), Shadow::Clipped);
        assert_eq!(shadow_fate(true, 0.0, 3.0), Shadow::Clipped);
        assert_eq!(shadow_fate(true, 3.0, 3.0), Shadow::Whole);
        assert_eq!(shadow_fate(true, 40.0, 3.0), Shadow::Whole);
    }
}
