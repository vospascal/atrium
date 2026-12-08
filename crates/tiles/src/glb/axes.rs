//! The change of axes, written once. The model has x east, y north and z up;
//! glTF has y up and looks down -z, so a point `(x, y, z)` of the map is at
//! `(x, z, -y)`: east stays east, up is up, north is -z. It is a rotation, not a
//! mirror, so a triangle that winds counter-clockwise seen from above (from +z)
//! winds counter-clockwise seen from +y, and no index is reordered.

/// A point or a normal of the map in glTF's axes, as the `f32`s the format holds.
/// A zero is always positive zero, so that `-0` is never written.
pub(super) fn vector(map: [f64; 3]) -> [f32; 3] {
    // `+ 0.0` turns a negative zero into a positive one and changes nothing else.
    [
        (map[0] + 0.0) as f32,
        (map[2] + 0.0) as f32,
        (0.0 - map[1]) as f32,
    ]
}

/// The scale along the map's x, y and z as glTF's x, y and z: the axes swap, and a
/// length has no sign.
pub(super) fn scale(map: [f64; 3]) -> [f32; 3] {
    [map[0] as f32, map[2] as f32, map[1] as f32]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_of_the_map_is_at_x_z_minus_y_and_a_scale_swaps_its_axes() {
        assert_eq!(vector([1.0, 2.0, 3.0]), [1.0, 3.0, -2.0]);
        assert_eq!(vector([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
        assert!(vector([0.0, -0.0, 0.0])[2].is_sign_positive());
        assert!(vector([0.0, 0.0, 0.0])[2].is_sign_positive());
        assert_eq!(scale([1.0, 2.0, 3.0]), [1.0, 3.0, 2.0]);
    }

    #[test]
    fn north_is_away_from_the_viewer_and_up_is_up() {
        // North, the map's +y, is glTF's -z; the map's z is glTF's y.
        let north = vector([0.0, 1.0, 0.0]);
        assert_eq!(north, [0.0, 0.0, -1.0]);
        let up = vector([0.0, 0.0, 1.0]);
        assert_eq!(up, [0.0, 1.0, 0.0]);
        // A triangle counter-clockwise from above stays so seen from +y: the
        // cross product of two edges points up in both.
        let triangle = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].map(vector);
        let edge =
            |from: [f32; 3], to: [f32; 3]| [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let (first, second) = (
            edge(triangle[0], triangle[1]),
            edge(triangle[0], triangle[2]),
        );
        let cross_y = first[2] * second[0] - first[0] * second[2];
        assert!(cross_y > 0.0);
    }
}
