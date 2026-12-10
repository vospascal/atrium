//! The rim of the map, as the edges of its hexes that have no hex beyond them, each
//! with the way it faces. A river crosses the rim at the speed of a lowland river and
//! straight across, not into each of the slanted edges it may be made of: where the
//! lake reaches a pointed end of the map, three edges that face three ways, the water
//! comes in along the way the stretch as a whole faces, and does not funnel in at a
//! speed from each of them. This gives the way each edge faces; `basin` averages them
//! for a stretch.

use std::collections::HashSet;

use crate::hex::Hex;
use crate::point::Point;

/// An edge of the map's outline and the unit vector pointing out of the map from it.
#[derive(Debug)]
struct Edge {
    from: Point,
    to: Point,
    outward: Point,
}

/// The outline of a map.
#[derive(Debug)]
pub(super) struct Rim {
    edges: Vec<Edge>,
}

impl Rim {
    /// The rim of the map made of `hexes`.
    pub(super) fn new(hexes: &[Hex]) -> Rim {
        let present: HashSet<Hex> = hexes.iter().copied().collect();
        let mut edges = Vec::new();
        for hex in hexes {
            let corners = hex.corner_points();
            for side in 0..6 {
                if present.contains(&hex.neighbour(side)) {
                    continue;
                }
                let (from, to) = (corners[side], corners[(side + 1) % 6]);
                let middle = (from + to) * 0.5;
                let outward = middle - hex.centre();
                edges.push(Edge {
                    from,
                    to,
                    outward: outward * (1.0 / outward.length()),
                });
            }
        }
        Rim { edges }
    }

    /// The unit vector pointing out of the map from the edge nearest to `point`, which is on or near
    /// the rim. Zero when the map has no edge.
    pub(super) fn outward(&self, point: Point) -> Point {
        let nearest = self.edges.iter().min_by(|one, other| {
            point
                .distance_to_segment(one.from, one.to)
                .total_cmp(&point.distance_to_segment(other.from, other.to))
        });
        nearest.map_or(Point::new(0.0, 0.0), |edge| edge.outward)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_hex_has_six_edges_each_facing_away_from_its_middle() {
        let hex = Hex::new(0, 0);
        let rim = Rim::new(&[hex]);
        assert_eq!(rim.edges.len(), 6);
        for edge in &rim.edges {
            let middle = (edge.from + edge.to) * 0.5;
            assert!((edge.outward.length() - 1.0).abs() < 1e-9);
            let away = middle - hex.centre();
            assert!(away.x * edge.outward.x + away.y * edge.outward.y > 0.0);
            // And the nearest edge to a point at its middle is that edge.
            assert_eq!(rim.outward(middle), edge.outward);
        }
    }

    #[test]
    fn two_hexes_side_by_side_have_ten_edges_and_the_shared_one_is_not_among_them() {
        let (one, other) = (Hex::new(0, 0), Hex::new(1, 0));
        let rim = Rim::new(&[one, other]);
        assert_eq!(rim.edges.len(), 10);
        let shared = (one.centre() + other.centre()) * 0.5;
        // Nothing in the rim lies on the edge the hexes share.
        assert!(rim
            .edges
            .iter()
            .all(|edge| shared.distance_to_segment(edge.from, edge.to) > 1.0));
    }
}
