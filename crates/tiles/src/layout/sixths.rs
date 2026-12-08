//! The sixths of a hex and the segments between them.
//!
//! A hex is six sixths. The sixth of corner `c` is the kite bounded by the
//! centre, door `c - 1`, corner `c` and door `c`; walked in that order it has
//! its inside on the left. Its four sides are two *spokes* (centre to a door,
//! shared with the neighbouring sixth of the same hex) and two *half-edges*
//! (a door to a corner, shared with a sixth of the neighbouring hex).
//!
//! This file is pure combinatorics, with exact integer keys: it knows nothing
//! of what a sixth's ground is. The border graph (`chains`) and the rings of
//! the regions (`regions`) are both made from it.

use crate::hex::{corner_point, door_point, CornerKey, DoorKey, Hex};
use crate::point::Point;

/// The sixth of one corner of one hex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Sixth {
    pub(crate) hex: Hex,
    pub(crate) corner: usize,
}

/// A point that segments run between. The order puts corners first, then
/// doors, then centres, so that walking the nodes in order is stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Node {
    Corner(CornerKey),
    Door(DoorKey),
    Centre(Hex),
}

impl Node {
    /// Where the node is, before any warp.
    pub(crate) fn point(self) -> Point {
        match self {
            Node::Corner(key) => corner_point(key),
            Node::Door(key) => door_point(key),
            Node::Centre(hex) => hex.centre(),
        }
    }
}

/// A line between two nodes that separates two sixths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Segment {
    /// Half of a hex edge: from its door to one of its corners. It lies
    /// between a sixth of one hex and a sixth of its neighbour.
    Half { door: DoorKey, corner: CornerKey },
    /// From the centre of a hex to one of its doors. It lies between two sixths
    /// of that hex.
    Spoke { hex: Hex, direction: usize },
}

/// One side of a sixth, walked with the sixth on the left. It runs from the
/// node it names to the node the next side of the sixth names.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Side {
    pub(crate) from: Node,
    pub(crate) segment: Segment,
    /// The sixth on the other side of the segment. For a half-edge it may be
    /// in a hex the map does not have.
    pub(crate) across: Sixth,
}

impl Sixth {
    pub(crate) fn new(hex: Hex, corner: usize) -> Sixth {
        Sixth {
            hex,
            corner: corner % 6,
        }
    }

    /// The four sides, counter-clockwise: the spoke out to door `corner - 1`,
    /// the half-edge from that door to the corner, the half-edge from the
    /// corner to door `corner`, and the spoke back in to the centre.
    pub(crate) fn sides(self) -> [Side; 4] {
        let (hex, corner) = (self.hex, self.corner);
        let before = (corner + 5) % 6;
        let corner_key = hex.corner_key(corner);
        let door_before = hex.door_key(before);
        let door_after = hex.door_key(corner);
        // Across the half-edge on edge `d`, next to this hex's corner `d` (end
        // 0), is the neighbour's sixth of corner `d + 4`; next to this hex's
        // corner `d + 1` (end 1), its sixth of corner `d + 3`.
        [
            Side {
                from: Node::Centre(hex),
                segment: Segment::Spoke {
                    hex,
                    direction: before,
                },
                across: Sixth::new(hex, before),
            },
            Side {
                from: Node::Door(door_before),
                segment: Segment::Half {
                    door: door_before,
                    corner: corner_key,
                },
                across: Sixth::new(hex.neighbour(before), before + 3),
            },
            Side {
                from: Node::Corner(corner_key),
                segment: Segment::Half {
                    door: door_after,
                    corner: corner_key,
                },
                across: Sixth::new(hex.neighbour(corner), corner + 4),
            },
            Side {
                from: Node::Door(door_after),
                segment: Segment::Spoke {
                    hex,
                    direction: corner,
                },
                across: Sixth::new(hex, corner + 1),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::RADIUS;

    fn every_sixth(hex: Hex) -> impl Iterator<Item = Sixth> {
        (0..6).map(move |corner| Sixth::new(hex, corner))
    }

    #[test]
    fn a_sixth_is_walked_counter_clockwise_and_has_the_area_of_a_sixth_of_a_hex() {
        let hex = Hex::new(2, -1);
        for sixth in every_sixth(hex) {
            let sides = sixth.sides();
            let corners: Vec<Point> = sides.iter().map(|side| side.from.point()).collect();
            let twice_area: f64 = (0..4)
                .map(|index| {
                    let next = (index + 1) % 4;
                    corners[index].x * corners[next].y - corners[next].x * corners[index].y
                })
                .sum();
            assert!(twice_area > 0.0, "sixth {}", sixth.corner);
            // A sixth of the hex: half the circumradius times the apothem.
            let apothem = RADIUS * 3f64.sqrt() / 2.0;
            assert!((twice_area / 2.0 - RADIUS * apothem / 2.0).abs() < 1e-6);
        }
    }

    #[test]
    fn the_sixth_across_a_segment_sees_the_same_segment_walked_back() {
        for hex in [Hex::new(0, 0), Hex::new(3, 2), Hex::new(-2, 5)] {
            for sixth in every_sixth(hex) {
                for side in sixth.sides() {
                    let sides = sixth.sides();
                    let index = sides
                        .iter()
                        .position(|other| other.segment == side.segment)
                        .unwrap();
                    let to = sides[(index + 1) % 4].from;
                    let across_sides = side.across.sides();
                    let found: Vec<usize> = (0..4)
                        .filter(|other| across_sides[*other].segment == side.segment)
                        .collect();
                    assert_eq!(found.len(), 1, "{sixth:?} {side:?}");
                    let walked_back = &across_sides[found[0]];
                    assert_eq!(walked_back.from, to);
                    assert_eq!(across_sides[(found[0] + 1) % 4].from, side.from);
                    assert_eq!(walked_back.across, sixth);
                }
            }
        }
    }

    #[test]
    fn a_half_edge_faces_the_neighbours_sixth_that_touches_the_same_corner() {
        let hex = Hex::new(1, 1);
        for sixth in every_sixth(hex) {
            for side in sixth.sides() {
                if let Segment::Half { corner, .. } = side.segment {
                    let across = side.across;
                    assert!(across.hex.distance(hex) == 1);
                    assert_eq!(across.hex.corner_key(across.corner), corner);
                }
            }
        }
    }

    #[test]
    fn a_door_and_a_corner_are_where_the_hexes_say() {
        let hex = Hex::new(0, 0);
        let sixth = Sixth::new(hex, 2);
        let sides = sixth.sides();
        assert_eq!(sides[1].from.point(), door_point(hex.door_key(1)));
        assert_eq!(sides[2].from.point(), hex.corner_points()[2]);
        assert_eq!(sides[0].from.point(), hex.centre());
    }
}
