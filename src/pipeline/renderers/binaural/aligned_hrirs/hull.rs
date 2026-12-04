//! The triangles that tile a sphere between points on it.
//!
//! The convex hull of points on a sphere is their Delaunay triangulation on
//! it: no triangle's circumscribed cap holds another point, so no triangle is
//! needlessly thin, and every direction is in exactly one triangle (or on an
//! edge shared by two). Built by adding the points one at a time: the
//! triangles a new point can see are removed and the hole's rim is joined to
//! it. Quadrilaterals of four co-circular points, which a regular grid of
//! measurements is full of, have two equally good diagonals; the points are
//! moved a millionth of a radian (deterministically, for this construction
//! only) so that one is picked, once, and every lookup afterwards sees the
//! same tiling.

use std::collections::HashSet;

type Point = [f64; 3];

fn subtract(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A moved copy of `point` on the unit sphere. The shift is a hash of the
/// point's index: the same every time.
fn nudged(point: Point, index: usize) -> Point {
    let mut state = (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut component = |axis: usize| {
        state ^= state >> 29;
        state = state.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ axis as u64;
        (state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    let moved = [
        point[0] + 1e-6 * component(0),
        point[1] + 1e-6 * component(1),
        point[2] + 1e-6 * component(2),
    ];
    let length = dot(moved, moved).sqrt();
    [moved[0] / length, moved[1] / length, moved[2] / length]
}

struct Face {
    vertices: [usize; 3],
    normal: Point,
    offset: f64,
}

/// A face on `a`, `b`, `c`, wound so that its normal points away from
/// `inside`.
fn face(points: &[Point], inside: Point, a: usize, b: usize, c: usize) -> Face {
    let mut normal = cross(
        subtract(points[b], points[a]),
        subtract(points[c], points[a]),
    );
    let mut vertices = [a, b, c];
    if dot(normal, subtract(points[a], inside)) < 0.0 {
        vertices = [a, c, b];
        normal = [-normal[0], -normal[1], -normal[2]];
    }
    Face {
        vertices,
        offset: dot(normal, points[a]),
        normal,
    }
}

/// The triangles of the hull of `directions` (unit vectors, spread over the
/// whole sphere, none repeated), as indices into it; each is wound so that
/// it faces away from the sphere's centre. Panics if the points do not span
/// space.
pub(super) fn sphere_triangles(directions: &[[f32; 3]]) -> Vec<[usize; 3]> {
    let points: Vec<Point> = directions
        .iter()
        .enumerate()
        .map(|(index, direction)| {
            nudged(
                [
                    direction[0] as f64,
                    direction[1] as f64,
                    direction[2] as f64,
                ],
                index,
            )
        })
        .collect();
    assert!(points.len() >= 4, "a hull needs four points");

    // A first tetrahedron: far apart points, so it is not flat.
    let first = 0;
    let second = (1..points.len())
        .max_by(|&a, &b| {
            let distance = |index: usize| {
                dot(
                    subtract(points[index], points[first]),
                    subtract(points[index], points[first]),
                )
            };
            distance(a).total_cmp(&distance(b))
        })
        .unwrap();
    let edge = subtract(points[second], points[first]);
    let third = (0..points.len())
        .max_by(|&a, &b| {
            let area = |index: usize| {
                let sideways = cross(edge, subtract(points[index], points[first]));
                dot(sideways, sideways)
            };
            area(a).total_cmp(&area(b))
        })
        .unwrap();
    let base_normal = cross(edge, subtract(points[third], points[first]));
    let fourth = (0..points.len())
        .max_by(|&a, &b| {
            let height =
                |index: usize| dot(base_normal, subtract(points[index], points[first])).abs();
            height(a).total_cmp(&height(b))
        })
        .unwrap();
    let corners = [first, second, third, fourth];
    let inside = {
        let mut sum = [0.0; 3];
        for corner in corners {
            for axis in 0..3 {
                sum[axis] += points[corner][axis] / 4.0;
            }
        }
        sum
    };
    let mut faces: Vec<Face> = vec![
        face(&points, inside, first, second, third),
        face(&points, inside, first, second, fourth),
        face(&points, inside, first, third, fourth),
        face(&points, inside, second, third, fourth),
    ];

    for index in 0..points.len() {
        if corners.contains(&index) {
            continue;
        }
        let visible: Vec<bool> = faces
            .iter()
            .map(|face| dot(face.normal, points[index]) - face.offset > 1e-12)
            .collect();
        // A directed edge of a visible face is on the rim of the hole when
        // no visible face has it the other way round.
        let visible_edges: HashSet<(usize, usize)> = faces
            .iter()
            .zip(&visible)
            .filter(|(_, &seen)| seen)
            .flat_map(|(face, _)| {
                let [a, b, c] = face.vertices;
                [(a, b), (b, c), (c, a)]
            })
            .collect();
        let rim: Vec<(usize, usize)> = visible_edges
            .iter()
            .copied()
            .filter(|&(a, b)| !visible_edges.contains(&(b, a)))
            .collect();
        assert!(!rim.is_empty(), "point {index} sees no face of the hull");
        let mut rim = rim;
        rim.sort_unstable();
        let mut kept: Vec<Face> = faces
            .into_iter()
            .zip(visible)
            .filter(|(_, seen)| !seen)
            .map(|(face, _)| face)
            .collect();
        for (a, b) in rim {
            kept.push(face(&points, inside, a, b, index));
        }
        faces = kept;
    }
    faces.into_iter().map(|face| face.vertices).collect()
}
