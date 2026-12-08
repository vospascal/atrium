//! Pointy-top hexagons in axial coordinates, in metres, x east and y north.
//!
//! Rows run south as `r` grows. Neighbour `i` shares edge `i`, counted
//! counter-clockwise from east, and edge `i` runs from corner `i` to corner
//! `i + 1`, so an edge walked that way has its hex on the left.
//!
//! A corner is shared by up to three hexes and a door (an edge's midpoint) by
//! two. Both get integer keys from the lattice every corner sits on, so the
//! layout compares them exactly and never compares floats to find out whether
//! two hexes meet at the same point.

use crate::point::Point;

/// Centre-to-centre spacing of neighbouring hexes, in metres.
pub(crate) const SPACING: f64 = 29.44;
/// Centre to corner: `SPACING / sqrt(3)`.
pub(crate) const RADIUS: f64 = SPACING * 0.577_350_269_189_625_8;

/// Every corner and every centre lies on a lattice of these two steps.
const UNIT_X: f64 = SPACING / 2.0;
const UNIT_Y: f64 = RADIUS / 2.0;

/// Neighbour offsets `(q, r)`: east, north-east, north-west, west, south-west, south-east.
const DIRECTIONS: [(i32, i32); 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];

/// Corner offsets from the centre on the lattice, at -30, 30, 90, 150, 210 and 270 degrees.
const CORNER_OFFSETS: [(i32, i32); 6] = [(1, -1), (1, 1), (0, 2), (-1, 1), (-1, -1), (0, -2)];

/// A corner's identity: its lattice position.
pub(crate) type CornerKey = (i32, i32);
/// A door's identity: the sum of its edge's two corner keys.
pub(crate) type DoorKey = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Hex {
    pub(crate) q: i32,
    pub(crate) r: i32,
}

impl Hex {
    pub(crate) const fn new(q: i32, r: i32) -> Self {
        Self { q, r }
    }

    pub(crate) fn neighbour(self, direction: usize) -> Hex {
        let (delta_q, delta_r) = DIRECTIONS[direction % 6];
        Hex::new(self.q + delta_q, self.r + delta_r)
    }

    pub(crate) fn neighbours(self) -> [Hex; 6] {
        std::array::from_fn(|direction| self.neighbour(direction))
    }

    /// The number of steps between two hexes.
    pub(crate) fn distance(self, other: Hex) -> i32 {
        let delta_q = self.q - other.q;
        let delta_r = self.r - other.r;
        (delta_q.abs() + delta_r.abs() + (delta_q + delta_r).abs()) / 2
    }

    /// The hex whose centre is nearest `point`: the hex the point is in.
    pub(crate) fn containing(point: Point) -> Hex {
        // The inverse of `centre`, rounded to the nearest hex in cube coordinates.
        let fraction_r = -point.y / (1.5 * RADIUS);
        let fraction_q = point.x / SPACING - fraction_r / 2.0;
        let fraction_s = -fraction_q - fraction_r;
        let (mut q, mut r, s) = (fraction_q.round(), fraction_r.round(), fraction_s.round());
        let (off_q, off_r, off_s) = (
            (q - fraction_q).abs(),
            (r - fraction_r).abs(),
            (s - fraction_s).abs(),
        );
        if off_q > off_r && off_q > off_s {
            q = -r - s;
        } else if off_r > off_s {
            r = -q - s;
        }
        Hex::new(q as i32, r as i32)
    }

    pub(crate) fn centre_key(self) -> (i32, i32) {
        (2 * self.q + self.r, -3 * self.r)
    }

    pub(crate) fn centre(self) -> Point {
        corner_point(self.centre_key())
    }

    pub(crate) fn corner_key(self, corner: usize) -> CornerKey {
        let centre = self.centre_key();
        let offset = CORNER_OFFSETS[corner % 6];
        (centre.0 + offset.0, centre.1 + offset.1)
    }

    pub(crate) fn corner_points(self) -> [Point; 6] {
        std::array::from_fn(|corner| corner_point(self.corner_key(corner)))
    }

    pub(crate) fn door_key(self, edge: usize) -> DoorKey {
        let first = self.corner_key(edge);
        let second = self.corner_key(edge + 1);
        (first.0 + second.0, first.1 + second.1)
    }
}

pub(crate) fn corner_point(key: CornerKey) -> Point {
    Point::new(f64::from(key.0) * UNIT_X, f64::from(key.1) * UNIT_Y)
}

/// The point at `key` of the corner lattice cut `divisions` times finer: the
/// key of a point is the integer position of a corner key times `divisions`,
/// so every point of a hex that is cut evenly has an exact key, and two hexes
/// that share an edge get the same key (and the same bits) for the points on it.
pub(crate) fn fine_point(key: (i32, i32), divisions: i32) -> Point {
    Point::new(
        f64::from(key.0) * UNIT_X / f64::from(divisions),
        f64::from(key.1) * UNIT_Y / f64::from(divisions),
    )
}

pub(crate) fn door_point(key: DoorKey) -> Point {
    Point::new(
        f64::from(key.0) * (UNIT_X / 2.0),
        f64::from(key.1) * (UNIT_Y / 2.0),
    )
}

/// The direction that faces back: the neighbour's edge that is this edge.
pub(crate) fn opposite(direction: usize) -> usize {
    (direction + 3) % 6
}

/// Of the `candidates`, the direction turned furthest from `toward`; the
/// first of equals. `None` when there are no candidates.
pub(crate) fn most_opposite(candidates: &[usize], toward: usize) -> Option<usize> {
    let turn = |direction: usize| {
        let difference = (direction + 6 - toward % 6) % 6;
        difference.min(6 - difference)
    };
    let mut best: Option<usize> = None;
    for &candidate in candidates {
        if best.is_none_or(|current| turn(candidate) > turn(current)) {
            best = Some(candidate);
        }
    }
    best
}

/// The first `count` hexes of the spiral from the origin: the origin, then
/// ring 1, ring 2 and so on, each ring walked from its south-west corner
/// round to the east. A prefix of it is always connected and compact.
pub(crate) fn spiral(count: usize) -> Vec<Hex> {
    let mut hexes = Vec::with_capacity(count);
    if count == 0 {
        return hexes;
    }
    hexes.push(Hex::new(0, 0));
    let mut ring = 1;
    while hexes.len() < count {
        let mut hex = Hex::new(-ring, ring);
        'ring: for side in 0..6 {
            for _ in 0..ring {
                if hexes.len() == count {
                    break 'ring;
                }
                hexes.push(hex);
                hex = hex.neighbour(side);
            }
        }
        ring += 1;
    }
    hexes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn neighbours_are_a_spacing_apart_and_face_back() {
        let hex = Hex::new(3, -2);
        for direction in 0..6 {
            let neighbour = hex.neighbour(direction);
            let apart = hex.centre().distance(neighbour.centre());
            assert!(
                (apart - SPACING).abs() < 1e-9,
                "direction {direction}: {apart}"
            );
            assert_eq!(neighbour.neighbour(opposite(direction)), hex);
            assert_eq!(hex.distance(neighbour), 1);
        }
    }

    #[test]
    fn corners_lie_on_the_circumradius_and_edge_i_runs_corner_i_to_corner_i_plus_one() {
        let hex = Hex::new(-1, 4);
        for corner in 0..6 {
            let distance = hex.centre().distance(corner_point(hex.corner_key(corner)));
            assert!((distance - RADIUS).abs() < 1e-9);
        }
        // Counter-clockwise: the signed area of the six corners is positive.
        let points = hex.corner_points();
        let twice_area: f64 = (0..6)
            .map(|index| {
                let next = (index + 1) % 6;
                points[index].x * points[next].y - points[next].x * points[index].y
            })
            .sum();
        assert!(twice_area > 0.0);
    }

    #[test]
    fn a_door_and_its_corners_are_the_same_for_both_hexes_that_share_them() {
        let hex = Hex::new(0, 0);
        for direction in 0..6 {
            let neighbour = hex.neighbour(direction);
            let back = opposite(direction);
            assert_eq!(hex.door_key(direction), neighbour.door_key(back));
            // The shared edge runs the other way round in the neighbour.
            assert_eq!(hex.corner_key(direction), neighbour.corner_key(back + 1));
            assert_eq!(hex.corner_key(direction + 1), neighbour.corner_key(back));
            let midpoint = (corner_point(hex.corner_key(direction))
                + corner_point(hex.corner_key(direction + 1)))
                * 0.5;
            assert!(midpoint.distance(door_point(hex.door_key(direction))) < 1e-9);
        }
    }

    #[test]
    fn a_corner_is_shared_by_three_hexes() {
        let hex = Hex::new(2, 2);
        let corner = hex.corner_key(1);
        let mut sharing = BTreeSet::new();
        for candidate in std::iter::once(hex).chain(hex.neighbours()) {
            if (0..6).any(|index| candidate.corner_key(index) == corner) {
                sharing.insert(candidate);
            }
        }
        assert_eq!(sharing.len(), 3);
    }

    #[test]
    fn the_hex_containing_a_point_is_the_one_with_the_nearest_centre() {
        let mut random = crate::random::Random::new(6);
        for _ in 0..2000 {
            let point = Point::new(random.unit() * 300.0 - 150.0, random.unit() * 300.0 - 150.0);
            let found = Hex::containing(point);
            let nearest = std::iter::once(found)
                .chain(found.neighbours())
                .min_by(|first, second| {
                    point
                        .distance(first.centre())
                        .total_cmp(&point.distance(second.centre()))
                })
                .unwrap();
            assert_eq!(found, nearest, "{point:?}");
            assert!(point.distance(found.centre()) <= RADIUS + 1e-9);
        }
        for hex in spiral(37) {
            assert_eq!(Hex::containing(hex.centre()), hex);
        }
    }

    #[test]
    fn rows_run_south_as_r_grows() {
        assert!(Hex::new(0, 1).centre().y < Hex::new(0, 0).centre().y);
        assert!(Hex::new(1, 0).centre().x > Hex::new(0, 0).centre().x);
    }

    #[test]
    fn the_spiral_walks_whole_rings_without_repeating() {
        let hexes = spiral(1 + 6 + 12 + 18);
        assert_eq!(hexes.len(), 37);
        assert_eq!(hexes.iter().collect::<BTreeSet<_>>().len(), 37);
        let origin = Hex::new(0, 0);
        let mut seen = 0;
        for (ring, size) in [(0, 1), (1, 6), (2, 12), (3, 18)] {
            for hex in &hexes[seen..seen + size] {
                assert_eq!(origin.distance(*hex), ring);
            }
            seen += size;
        }
        assert_eq!(spiral(20), hexes[..20]);
        assert!(spiral(0).is_empty());
    }

    #[test]
    fn every_prefix_of_the_spiral_is_connected() {
        let hexes = spiral(40);
        for count in 1..=hexes.len() {
            let wanted: BTreeSet<Hex> = hexes[..count].iter().copied().collect();
            let mut reached = BTreeSet::from([hexes[0]]);
            let mut frontier = vec![hexes[0]];
            while let Some(hex) = frontier.pop() {
                for neighbour in hex.neighbours() {
                    if wanted.contains(&neighbour) && reached.insert(neighbour) {
                        frontier.push(neighbour);
                    }
                }
            }
            assert_eq!(reached.len(), count, "prefix of {count}");
        }
    }

    #[test]
    fn the_most_opposite_direction_is_the_one_turned_furthest() {
        assert_eq!(most_opposite(&[0, 1, 2, 3, 4, 5], 0), Some(3));
        assert_eq!(most_opposite(&[1, 5], 0), Some(1));
        assert_eq!(most_opposite(&[2, 4], 0), Some(2));
        assert_eq!(most_opposite(&[], 0), None);
    }
}
