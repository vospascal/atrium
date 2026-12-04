//! Which measured directions surround a direction, and how much each counts.
//!
//! The decision of the lookup, kept apart from the responses so it is
//! tested without them: given where the measurements are (`hull` tiles the
//! sphere with triangles between them), a direction is in a triangle, and
//! the three corners count by the barycentric weights of the direction in it,
//! `q = w₁a + w₂b + w₃c` with the weights then scaled to sum to one.
//!
//! This is the textbook choice for blending HRIRs (Wenzel and Foster 1993
//! blend the surrounding measurements by their position between them), and
//! the one with the properties the render needs. At a measured direction its
//! own weight is one and the others' none; halfway between two neighbours both
//! count a half; moving across an edge, the two triangles that share it
//! agree on the weights (the third corner's is zero there), so the blend
//! changes continuously with direction and a moving source never steps. And
//! only three responses are blended, the fewest that cover the sphere: every
//! further response added would smear the notches that tell elevation.

use super::hull::sphere_triangles;

/// A triangle of measured directions: indices into the set, with what a
/// lookup needs to ask quickly whether a direction is inside it.
struct Triangle {
    corners: [usize; 3],
    /// The inverse of the matrix whose columns are the three corners, so the
    /// weights of a direction are `inverse · direction`.
    inverse: [[f32; 3]; 3],
    /// The direction in the middle of the triangle, and the least
    /// cosine any corner makes with it: a direction further from the middle
    /// than that is outside, without solving for its weights.
    middle: [f32; 3],
    cosine_of_reach: f32,
}

/// The corners a direction is blended from, and their weights, which sum to
/// one and are never negative.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Blend {
    pub(super) corners: [usize; 3],
    pub(super) weights: [f32; 3],
}

pub(super) struct Triangulation {
    triangles: Vec<Triangle>,
}

fn inverse_of_columns(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [[f64; 3]; 3] {
    // Rows of the inverse are the cross products of the other two columns,
    // over the determinant.
    let cross = |u: [f64; 3], v: [f64; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let rows = [cross(b, c), cross(c, a), cross(a, b)];
    let determinant = a[0] * rows[0][0] + a[1] * rows[0][1] + a[2] * rows[0][2];
    rows.map(|row| row.map(|value| value / determinant))
}

impl Triangulation {
    /// The tiling of the sphere between `directions` (unit vectors).
    pub(super) fn of(directions: &[[f32; 3]]) -> Self {
        let triangles = sphere_triangles(directions)
            .into_iter()
            .map(|corners| {
                let [a, b, c] = corners.map(|corner| directions[corner].map(f64::from));
                let inverse = inverse_of_columns(a, b, c).map(|row| row.map(|value| value as f32));
                let sum = [a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]];
                let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
                let middle = sum.map(|value| value / length);
                let cosine_of_reach = [a, b, c]
                    .iter()
                    .map(|corner| {
                        corner[0] * middle[0] + corner[1] * middle[1] + corner[2] * middle[2]
                    })
                    .fold(1.0, f64::min);
                Triangle {
                    corners,
                    inverse,
                    middle: middle.map(|value| value as f32),
                    cosine_of_reach: cosine_of_reach as f32,
                }
            })
            .collect();
        Self { triangles }
    }

    /// The blend for `direction` (any length but zero). Allocates nothing:
    /// it runs on the audio thread.
    pub(super) fn blend(&self, direction: [f32; 3]) -> Blend {
        let length = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt();
        let direction = direction.map(|value| value / length);
        let mut best: Option<(f32, &Triangle, [f32; 3])> = None;
        // The first pass asks only the triangles whose cap reaches the
        // direction; the second, which only rounding can need, all of them.
        for use_caps in [true, false] {
            for triangle in &self.triangles {
                let alignment = triangle.middle[0] * direction[0]
                    + triangle.middle[1] * direction[1]
                    + triangle.middle[2] * direction[2];
                // A slack for rounding, in the cosine and in the weights.
                if use_caps && alignment < triangle.cosine_of_reach - 1e-5 {
                    continue;
                }
                let weights = triangle.inverse.map(|row| {
                    row[0] * direction[0] + row[1] * direction[1] + row[2] * direction[2]
                });
                let least = weights[0].min(weights[1]).min(weights[2]);
                if least >= -1e-5 {
                    return Self::blend_in(triangle, weights);
                }
                if best
                    .as_ref()
                    .is_none_or(|(best_least, _, _)| least > *best_least)
                {
                    best = Some((least, triangle, weights));
                }
            }
            // Rounding put the direction just outside every triangle:
            // take the one it is least outside of.
            if let Some((_, triangle, weights)) = best {
                return Self::blend_in(triangle, weights);
            }
        }
        unreachable!("a triangulation has triangles")
    }

    fn blend_in(triangle: &Triangle, weights: [f32; 3]) -> Blend {
        let weights = weights.map(|weight| weight.max(0.0));
        let sum = weights[0] + weights[1] + weights[2];
        Blend {
            corners: triangle.corners,
            weights: weights.map(|weight| weight / sum),
        }
    }
}
