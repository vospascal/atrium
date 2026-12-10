//! The outline of the map: its rim edges, how far a point is from them, and
//! the path that clips a drawing to the map.
//!
//! The rim is every hex edge with no hex on its other side. A number on a
//! contour line keeps clear of it, and a tree's shadow that falls over it is
//! cut off at it.

use std::collections::BTreeSet;

use crate::hex::Hex;
use crate::layout::{Layout, Segment, SegmentIndex};
use crate::point::Point;

use super::drawing::Drawing;
use super::format::path_data;

/// The identity of the clip path in the document.
pub(super) const CLIP_ID: &str = "map-outline";

/// The rim edges of a layout, each a pair of corners, in a grid of buckets: a point is asked
/// about the edges near it.
#[derive(Debug)]
pub(super) struct Outline {
    edges: SegmentIndex,
}

impl Outline {
    pub(super) fn new(layout: &Layout) -> Outline {
        let present: BTreeSet<Hex> = layout.hexes.iter().map(|(hex, _)| *hex).collect();
        let mut edges = Vec::new();
        for (hex, _) in &layout.hexes {
            let corners = hex.corner_points();
            for direction in 0..6 {
                if !present.contains(&hex.neighbour(direction)) {
                    edges.push(Segment {
                        start: corners[direction],
                        end: corners[(direction + 1) % 6],
                        owner: 0,
                    });
                }
            }
        }
        Outline {
            edges: SegmentIndex::new(layout.bounds, edges),
        }
    }

    /// Whether `point` is at least `margin` metres from the rim.
    pub(super) fn clear_by(&self, point: Point, margin: f64) -> bool {
        self.edges.clear_by(point, margin)
    }

    /// How far `point` is from the rim, in metres, or `most` if it is farther than that: the
    /// edges within `most` of the point are all that is looked at.
    pub(super) fn distance_up_to(&self, point: Point, most: f64) -> f64 {
        self.edges.nearest(point, most, |_| true)
    }

    /// How far `point` is from the rim, in metres; infinite when the map has none.
    #[cfg(test)]
    pub(super) fn distance(&self, point: Point) -> f64 {
        self.distance_up_to(point, f64::INFINITY)
    }
}

/// The attribute that clips an element to the map.
pub(super) fn clip_attribute() -> String {
    format!(" clip-path=\"url(#{CLIP_ID})\"")
}

/// The map's outline on the page, a ring for every hex, with the rim edges
/// following the ground.
pub(super) fn clip_rings(drawing: &Drawing) -> Vec<Vec<Point>> {
    let layout = drawing.layout;
    let present: BTreeSet<Hex> = layout.hexes.iter().map(|(hex, _)| *hex).collect();
    let mut rings = Vec::new();
    for (hex, _) in &layout.hexes {
        let corners = hex.corner_points();
        let mut ring = Vec::new();
        for direction in 0..6 {
            let (from, to) = (corners[direction], corners[(direction + 1) % 6]);
            if present.contains(&hex.neighbour(direction)) {
                ring.push(drawing.on_ground(from));
            } else {
                let edge = drawing.line_on_ground(&[from, to], false, 0.0);
                ring.extend(&edge[..edge.len() - 1]);
            }
        }
        rings.push(ring);
    }
    rings
}

/// The definition of the clip path, to go in the document's definitions: the
/// map's outline (`clip_rings`) as one path so that the hexes are one shape and
/// no seam shows between them.
pub(super) fn clip_definition(rings: &[Vec<Point>]) -> String {
    let data: Vec<String> = rings.iter().map(|ring| path_data(ring, true)).collect();
    format!(
        "<clipPath id=\"{CLIP_ID}\"><path d=\"{}\"/></clipPath>\n",
        data.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layout, TileMap};

    #[test]
    fn the_distance_to_the_rim_is_zero_on_it_and_grows_inwards_to_the_middle_of_a_hex() {
        let layout = Layout::new(&TileMap::parse("pa\n").unwrap(), 1);
        let outline = Outline::new(&layout);
        let (hex, _) = layout.hexes[0];
        let corners = hex.corner_points();
        assert_eq!(outline.edges.count(), 6);
        assert!(outline.distance(corners[0]) < 1e-9);
        assert!(outline.distance((corners[0] + corners[1]) * 0.5) < 1e-9);
        // From the middle of a hex to the middle of an edge is 14.72 m.
        assert!((outline.distance(hex.centre()) - 14.72).abs() < 1e-9);
        // Two hexes side by side have no rim between them: ten edges, not twelve.
        let two = Layout::new(&TileMap::parse("pa pa\n").unwrap(), 1);
        let outline = Outline::new(&two);
        assert_eq!(outline.edges.count(), 10);
        let shared = (two.hexes[0].0.centre() + two.hexes[1].0.centre()) * 0.5;
        // The middle of the shared edge is half an edge from the rim corners at its ends.
        assert!((outline.distance(shared) - crate::hex::RADIUS / 2.0).abs() < 1e-9);
    }
}
