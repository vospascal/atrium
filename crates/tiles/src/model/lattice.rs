//! The lattice: one triangle mesh over every hex of the map, the same cut for
//! every hex so that neighbours share the vertices on their common edge.
//!
//! A hex is six corner triangles (its centre, corner `c`, corner `c + 1`), and
//! each is cut `DIVISIONS` times along its sides into `DIVISIONS^2` triangles.
//! A vertex is found by an integer key, the position on the corner lattice
//! times `DIVISIONS`, never by comparing floats: the vertex `(a, b)` of the
//! sector `c` of a hex is `(N - a - b) * centre + a * corner(c) + b * corner(c + 1)`
//! in those keys, so a point on an edge has the same key from either hex, and
//! so does a corner from all three. The point is made from the key
//! (`hex::fine_point`), so it has the same bits too.

use std::collections::{HashMap, HashSet};

use crate::hex::{fine_point, Hex};
use crate::point::Point;

/// How many times each side of a corner triangle is cut. A side of a corner
/// triangle is `RADIUS` (17 m) long, so this makes a lattice step of about
/// 0.53 m and every hex 6 x 32^2 = 6144 triangles and 3169 vertices. That is
/// what the ground costs: some 180 KB a hex, 18 MB for a hundred. Halving it
/// quarters the size, and the lattice then shows on anything sharper than a
/// slope: it already shows a little on the lip of a 2 m ditch at this size.
pub(crate) const DIVISIONS: usize = 32;

/// The triangles of a map and where their corners are.
#[derive(Debug)]
pub(crate) struct Lattice {
    /// The hexes it covers.
    hexes: HashSet<Hex>,
    /// The vertex at each key.
    index_of: HashMap<(i32, i32), u32>,
    /// Where each vertex is, in the plane.
    pub(crate) points: Vec<Point>,
    /// Triangles of vertex indices, counter-clockwise from above, the hexes
    /// in the order given and `TRIANGLES_PER_HEX` of each in a row.
    pub(crate) triangles: Vec<[u32; 3]>,
}

/// The triangles in one hex.
pub(crate) const TRIANGLES_PER_HEX: usize = 6 * DIVISIONS * DIVISIONS;

impl Lattice {
    pub(crate) fn new(hexes: &[Hex]) -> Lattice {
        let divisions = DIVISIONS as i32;
        let mut index_of: HashMap<(i32, i32), u32> = HashMap::new();
        let mut points = Vec::new();
        let mut triangles = Vec::with_capacity(hexes.len() * TRIANGLES_PER_HEX);
        for hex in hexes.iter().copied() {
            let (centre_x, centre_y) = hex.centre_key();
            for corner in 0..6 {
                let (first_x, first_y) = hex.corner_key(corner);
                let (second_x, second_y) = hex.corner_key(corner + 1);
                // The index of the vertex (a, b) of this sector, at `a * stride + b`.
                let stride = DIVISIONS + 1;
                let mut grid = vec![0u32; stride * stride];
                for a in 0..=DIVISIONS {
                    for b in 0..=DIVISIONS - a {
                        let (a_steps, b_steps) = (a as i32, b as i32);
                        let rest = divisions - a_steps - b_steps;
                        let key = (
                            rest * centre_x + a_steps * first_x + b_steps * second_x,
                            rest * centre_y + a_steps * first_y + b_steps * second_y,
                        );
                        grid[a * stride + b] = *index_of.entry(key).or_insert_with(|| {
                            points.push(fine_point(key, divisions));
                            (points.len() - 1) as u32
                        });
                    }
                }
                let at = |a: usize, b: usize| grid[a * stride + b];
                for a in 0..DIVISIONS {
                    for b in 0..DIVISIONS - a {
                        // The upward triangle, then the downward one beside it.
                        triangles.push([at(a, b), at(a + 1, b), at(a, b + 1)]);
                        if a + b + 1 < DIVISIONS {
                            triangles.push([at(a + 1, b), at(a + 1, b + 1), at(a, b + 1)]);
                        }
                    }
                }
            }
        }
        Lattice {
            hexes: hexes.iter().copied().collect(),
            index_of,
            points,
            triangles,
        }
    }

    /// The triangle of the lattice that `point` is in, as its three vertices and
    /// the weights that make the point from them (they add up to 1), or `None`
    /// outside the hexes. The way the lattice is cut says which: the hex, then
    /// its corner triangle, then the cell of the cut and which half of it.
    pub(crate) fn locate(&self, point: Point) -> Option<([u32; 3], [f64; 3])> {
        // The hex the point is in; for a point on the rim that rounds into a
        // hex that is not on the map, the hexes beside it that are.
        let hex = Hex::containing(point);
        std::iter::once(hex)
            .chain(hex.neighbours())
            .filter(|candidate| self.hexes.contains(candidate))
            .find_map(|candidate| self.locate_in(candidate, point))
    }

    /// `locate` in one hex of the lattice: `None` if the point is not in it.
    fn locate_in(&self, hex: Hex, point: Point) -> Option<([u32; 3], [f64; 3])> {
        let centre = hex.centre();
        let corners = hex.corner_points();
        let divisions = DIVISIONS as i32;
        // The sector whose two corner vectors make the point with weights `across` and `up`, both
        // positive and adding up to 1 at most; on a spoke the first of two will do.
        let relative = point - centre;
        let (corner, across, up) = (0..6).find_map(|corner| {
            let first = corners[corner] - centre;
            let second = corners[(corner + 1) % 6] - centre;
            let determinant = first.x * second.y - first.y * second.x;
            let across = (relative.x * second.y - relative.y * second.x) / determinant;
            let up = (first.x * relative.y - first.y * relative.x) / determinant;
            let slack = 1e-9;
            (across >= -slack && up >= -slack && across + up <= 1.0 + slack)
                .then(|| (corner, across.max(0.0), up.max(0.0)))
        })?;
        let (across, up) = (across * DIVISIONS as f64, up * DIVISIONS as f64);
        let a = (across.floor() as i32).clamp(0, divisions - 1);
        let b = (up.floor() as i32).clamp(0, divisions - 1 - a);
        let (fraction_a, fraction_b) = (across - f64::from(a), up - f64::from(b));
        let (centre_key, first_key, second_key) = (
            hex.centre_key(),
            hex.corner_key(corner),
            hex.corner_key(corner + 1),
        );
        let vertex = |a: i32, b: i32| {
            let rest = divisions - a - b;
            self.index_of[&(
                rest * centre_key.0 + a * first_key.0 + b * second_key.0,
                rest * centre_key.1 + a * first_key.1 + b * second_key.1,
            )]
        };
        Some(
            if fraction_a + fraction_b <= 1.0 || a + b + 1 >= divisions {
                let (rest, a_weight, b_weight) =
                    (1.0 - fraction_a - fraction_b, fraction_a, fraction_b);
                (
                    [vertex(a, b), vertex(a + 1, b), vertex(a, b + 1)],
                    [rest, a_weight, b_weight],
                )
            } else {
                (
                    [vertex(a + 1, b), vertex(a + 1, b + 1), vertex(a, b + 1)],
                    [
                        1.0 - fraction_b,
                        fraction_a + fraction_b - 1.0,
                        1.0 - fraction_a,
                    ],
                )
            },
        )
    }

    /// The value at `point` of the surface the lattice makes of `values`, one for
    /// each vertex: linear inside each triangle, which is what a renderer draws.
    pub(crate) fn interpolate(&self, values: &[f64], point: Point) -> Option<f64> {
        let (corners, weights) = self.locate(point)?;
        Some(
            (0..3)
                .map(|corner| values[corners[corner] as usize] * weights[corner])
                .sum(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hexes() -> Vec<Hex> {
        vec![Hex::new(0, 0), Hex::new(1, 0), Hex::new(0, 1)]
    }

    #[test]
    fn a_surface_that_is_flat_in_the_plane_is_read_back_exactly_anywhere_in_the_hexes() {
        let lattice = Lattice::new(&hexes());
        // A plane through the vertices is linear in every triangle, so any point reads it exactly.
        let plane = |point: Point| 0.3 * point.x - 0.7 * point.y + 5.0;
        let values: Vec<f64> = lattice.points.iter().map(|point| plane(*point)).collect();
        let mut random = crate::random::Random::new(11);
        let mut found = 0;
        for _ in 0..4000 {
            let point = Point::new(random.unit() * 90.0 - 20.0, random.unit() * 90.0 - 70.0);
            match lattice.interpolate(&values, point) {
                Some(value) => {
                    found += 1;
                    assert!((value - plane(point)).abs() < 1e-9, "{point:?}");
                    assert!(hexes().contains(&Hex::containing(point)));
                }
                None => assert!(!hexes().contains(&Hex::containing(point))),
            }
        }
        assert!(found > 500, "{found}");
    }

    #[test]
    fn a_point_is_in_the_triangle_it_is_located_in_and_a_vertex_is_found_by_its_own_weight() {
        let lattice = Lattice::new(&hexes());
        let mut random = crate::random::Random::new(5);
        for _ in 0..2000 {
            let point = Point::new(random.unit() * 60.0 - 5.0, random.unit() * 40.0 - 30.0);
            let Some((corners, weights)) = lattice.locate(point) else {
                continue;
            };
            assert!((weights.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            assert!(weights.iter().all(|weight| *weight > -1e-9));
            let made = (0..3).fold(Point::default(), |sum, corner| {
                sum + lattice.points[corners[corner] as usize] * weights[corner]
            });
            assert!(made.distance(point) < 1e-9, "{point:?} made {made:?}");
            // It is a triangle of the lattice.
            assert!(lattice.triangles.iter().any(|triangle| {
                let mut found = *triangle;
                let mut wanted = corners;
                found.sort_unstable();
                wanted.sort_unstable();
                found == wanted
            }));
        }
        for index in (0..lattice.points.len()).step_by(211) {
            let point = lattice.points[index];
            let (corners, weights) = lattice.locate(point).unwrap_or_else(|| panic!("{point:?}"));
            let weight_of_vertex: f64 = (0..3)
                .filter(|corner| corners[*corner] as usize == index)
                .map(|corner| weights[corner])
                .sum();
            // On a rim edge the point may be outside the hexes by a rounding; inside, its own weight is 1.
            assert!(
                (weight_of_vertex - 1.0).abs() < 1e-9,
                "{point:?} {weights:?}"
            );
        }
    }
}
