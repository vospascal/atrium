//! How many tiles a closed chain encloses, to tell a lone field from a block of
//! them: a field of one or two tiles in another is a patch and not a polygon.
//!
//! The nodes of a free chain are corners and doors of the hexes, so the ring
//! they make follows hex edges exactly and its area is a whole number of tiles.

use crate::hex::SPACING;
use crate::layout::sixths::Node;

/// The fewest tiles a closed laid-out border may enclose. Fewer are grown
/// instead, smoothed like the edge of a wood: laid out, a lone tile is a
/// hexagon with the tile's exact shape and a pair of them an octagon, and
/// that shows the grid. Three tiles are a triangle of them, which is the
/// smallest block with a side longer than a tile.
pub(super) const SMALLEST_LAID_OUT_ISLAND: usize = 3;

/// The area of a hex, in square metres.
const HEX_AREA: f64 = SPACING * SPACING * 0.866_025_403_784_438_6;

/// How many tiles the ring of `nodes` encloses, `nodes` being the walk of a
/// closed chain with its first node repeated at the end.
pub(super) fn tiles_enclosed(nodes: &[Node]) -> usize {
    let ring = &nodes[..nodes.len().saturating_sub(1)];
    let twice_area: f64 = (0..ring.len())
        .map(|index| {
            let (from, to) = (ring[index].point(), ring[(index + 1) % ring.len()].point());
            from.x * to.y - to.x * from.y
        })
        .sum();
    (twice_area.abs() / 2.0 / HEX_AREA).round() as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::Hex;

    /// The walk round a set of hexes that has no hole: the corners of their
    /// boundary, found as the edges that only one of the hexes has.
    fn walk_round(hexes: &[Hex]) -> Vec<Node> {
        let mut edges: Vec<(Node, Node)> = Vec::new();
        for hex in hexes {
            for direction in 0..6 {
                if hexes.contains(&hex.neighbour(direction)) {
                    continue;
                }
                edges.push((
                    Node::Corner(hex.corner_key(direction)),
                    Node::Corner(hex.corner_key(direction + 1)),
                ));
            }
        }
        let mut nodes = vec![edges[0].0, edges[0].1];
        edges.remove(0);
        while let Some(next) = edges
            .iter()
            .position(|edge| edge.0 == *nodes.last().unwrap())
        {
            nodes.push(edges.remove(next).1);
        }
        nodes
    }

    #[test]
    fn a_ring_round_n_hexes_encloses_n_tiles() {
        let centre = Hex::new(4, 4);
        let mut block = vec![centre];
        for count in 1..=7 {
            let walk = walk_round(&block);
            assert_eq!(walk.first(), walk.last());
            assert_eq!(tiles_enclosed(&walk), count);
            if count < 7 {
                block.push(centre.neighbour(count - 1));
            }
        }
    }
}
