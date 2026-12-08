//! The two solids every tree is made of: a unit icosphere for the crown and a
//! unit cylinder for the trunk. Both face outwards, counter-clockwise.

use std::collections::HashMap;

use super::parts::Vertices;

/// An icosahedron's twenty faces over its twelve corners, counter-clockwise from outside.
const ICOSAHEDRON_FACES: [[u32; 3]; 20] = [
    [0, 11, 5],
    [0, 5, 1],
    [0, 1, 7],
    [0, 7, 10],
    [0, 10, 11],
    [1, 5, 9],
    [5, 11, 4],
    [11, 10, 2],
    [10, 7, 6],
    [7, 1, 8],
    [3, 9, 4],
    [3, 4, 2],
    [3, 2, 6],
    [3, 6, 8],
    [3, 8, 9],
    [4, 9, 5],
    [2, 4, 11],
    [6, 2, 10],
    [8, 6, 7],
    [9, 8, 1],
];

/// How many sides the trunk has.
const TRUNK_SIDES: usize = 6;

fn normalised(vector: [f64; 3]) -> [f64; 3] {
    let length = vector.iter().map(|part| part * part).sum::<f64>().sqrt();
    vector.map(|part| part / length)
}

/// A vertex of a unit sphere at `position`: its own normal, and the position
/// seen from above as its texture coordinate.
fn on_sphere(vertices: &mut Vertices, position: [f64; 3]) -> u32 {
    vertices.positions.push(position);
    vertices.normals.push(position);
    vertices
        .uvs
        .push([position[0] * 0.5 + 0.5, position[1] * 0.5 + 0.5]);
    (vertices.positions.len() - 1) as u32
}

/// A sphere of radius 1 round the origin: an icosahedron with every face cut
/// into four once, 42 vertices and 80 triangles.
pub(super) fn crown() -> (Vertices, Vec<u32>) {
    let golden = (1.0 + 5.0f64.sqrt()) / 2.0;
    let corners = [
        [-1.0, golden, 0.0],
        [1.0, golden, 0.0],
        [-1.0, -golden, 0.0],
        [1.0, -golden, 0.0],
        [0.0, -1.0, golden],
        [0.0, 1.0, golden],
        [0.0, -1.0, -golden],
        [0.0, 1.0, -golden],
        [golden, 0.0, -1.0],
        [golden, 0.0, 1.0],
        [-golden, 0.0, -1.0],
        [-golden, 0.0, 1.0],
    ];
    let mut vertices = Vertices::default();
    for corner in corners {
        on_sphere(&mut vertices, normalised(corner));
    }
    // The middle of an edge is made once, however many faces ask for it.
    let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
    let mut middle = |vertices: &mut Vertices, first: u32, second: u32| {
        *middles
            .entry((first.min(second), first.max(second)))
            .or_insert_with(|| {
                let (one, other) = (
                    vertices.positions[first as usize],
                    vertices.positions[second as usize],
                );
                on_sphere(
                    vertices,
                    normalised([one[0] + other[0], one[1] + other[1], one[2] + other[2]]),
                )
            })
    };
    let mut indices = Vec::new();
    for [first, second, third] in ICOSAHEDRON_FACES {
        let between_first_second = middle(&mut vertices, first, second);
        let between_second_third = middle(&mut vertices, second, third);
        let between_third_first = middle(&mut vertices, third, first);
        indices.extend_from_slice(&[
            first,
            between_first_second,
            between_third_first,
            second,
            between_second_third,
            between_first_second,
            third,
            between_third_first,
            between_second_third,
            between_first_second,
            between_second_third,
            between_third_first,
        ]);
    }
    (vertices, indices)
}

/// A cylinder of radius 1 from z = 0 to z = 1 with six sides, smooth along the
/// side and flat on the two caps.
pub(super) fn trunk() -> (Vertices, Vec<u32>) {
    let angle = |side: usize| std::f64::consts::TAU * side as f64 / TRUNK_SIDES as f64;
    let mut vertices = Vertices::default();
    let mut push = |position: [f64; 3], normal: [f64; 3]| {
        vertices.positions.push(position);
        vertices.normals.push(normal);
        vertices.uvs.push([position[0] * 0.5 + 0.5, position[2]]);
        (vertices.positions.len() - 1) as u32
    };
    // The side: a ring at the bottom and one at the top, radial normals.
    let mut bottom = Vec::new();
    let mut top = Vec::new();
    for side in 0..TRUNK_SIDES {
        let (x, y) = (angle(side).cos(), angle(side).sin());
        bottom.push(push([x, y, 0.0], [x, y, 0.0]));
        top.push(push([x, y, 1.0], [x, y, 0.0]));
    }
    let mut indices = Vec::new();
    for side in 0..TRUNK_SIDES {
        let next = (side + 1) % TRUNK_SIDES;
        indices.extend_from_slice(&[
            bottom[side],
            bottom[next],
            top[next],
            bottom[side],
            top[next],
            top[side],
        ]);
    }
    // The caps: a centre and a ring of their own, a flat normal.
    for (height, normal) in [(1.0, 1.0), (0.0, -1.0)] {
        let centre = push([0.0, 0.0, height], [0.0, 0.0, normal]);
        let ring: Vec<u32> = (0..TRUNK_SIDES)
            .map(|side| {
                push(
                    [angle(side).cos(), angle(side).sin(), height],
                    [0.0, 0.0, normal],
                )
            })
            .collect();
        for side in 0..TRUNK_SIDES {
            let next = (side + 1) % TRUNK_SIDES;
            if normal > 0.0 {
                indices.extend_from_slice(&[centre, ring[side], ring[next]]);
            } else {
                indices.extend_from_slice(&[centre, ring[next], ring[side]]);
            }
        }
    }
    (vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The volume a mesh encloses, from the signed volumes of the tetrahedra
    /// its triangles make with the origin: positive when every face winds
    /// counter-clockwise seen from outside.
    fn signed_volume(vertices: &Vertices, indices: &[u32]) -> f64 {
        indices
            .chunks(3)
            .map(|triangle| {
                let [a, b, c] =
                    [0, 1, 2].map(|corner| vertices.positions[triangle[corner] as usize]);
                let cross = [
                    b[1] * c[2] - b[2] * c[1],
                    b[2] * c[0] - b[0] * c[2],
                    b[0] * c[1] - b[1] * c[0],
                ];
                (a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2]) / 6.0
            })
            .sum()
    }

    #[test]
    fn the_crown_is_a_unit_sphere_of_forty_two_vertices_and_eighty_faces_facing_out() {
        let (vertices, indices) = crown();
        assert_eq!(vertices.positions.len(), 42);
        assert_eq!(indices.len(), 80 * 3);
        for (position, normal) in vertices.positions.iter().zip(&vertices.normals) {
            let radius = position.iter().map(|part| part * part).sum::<f64>().sqrt();
            assert!((radius - 1.0).abs() < 1e-12);
            assert_eq!(position, normal);
        }
        assert!(indices.iter().all(|index| (*index as usize) < 42));
        // An icosphere of 80 faces holds 3.0 of the sphere's 4.19; not inside out, not a sliver.
        let volume = signed_volume(&vertices, &indices);
        assert!((3.0..4.19).contains(&volume), "{volume}");
        // Every face is a triangle with an area, and winds outward.
        for triangle in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|corner| vertices.positions[triangle[corner] as usize]);
            let edge =
                |from: [f64; 3], to: [f64; 3]| [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
            let (first, second) = (edge(a, b), edge(a, c));
            let cross = [
                first[1] * second[2] - first[2] * second[1],
                first[2] * second[0] - first[0] * second[2],
                first[0] * second[1] - first[1] * second[0],
            ];
            let middle = [a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]];
            let outward: f64 = (0..3).map(|axis| cross[axis] * middle[axis]).sum();
            assert!(outward > 1e-6, "{outward}");
        }
    }

    #[test]
    fn the_trunk_is_a_unit_six_sided_cylinder_from_the_ground_up_facing_out() {
        let (vertices, indices) = trunk();
        let heights: Vec<f64> = vertices
            .positions
            .iter()
            .map(|position| position[2])
            .collect();
        assert!(heights
            .iter()
            .all(|height| *height == 0.0 || *height == 1.0));
        for position in &vertices.positions {
            let radius = position[0].hypot(position[1]);
            assert!(radius < 1e-12 || (radius - 1.0).abs() < 1e-12);
        }
        // A hexagon of radius 1 has an area of 3 sqrt(3) / 2, so the prism is that tall 1.
        let volume = signed_volume(&vertices, &indices);
        assert!(
            (volume - 3.0 * 3.0f64.sqrt() / 2.0).abs() < 1e-9,
            "{volume}"
        );
        assert_eq!(indices.len(), (12 + 12) * 3);
        for normal in &vertices.normals {
            let length = normal.iter().map(|part| part * part).sum::<f64>().sqrt();
            assert!((length - 1.0).abs() < 1e-12);
        }
    }
}
