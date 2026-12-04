use super::*;

/// The head at the origin facing +x: forward is +x, left is +y, up is +z,
/// and SOFA coordinates are the same three numbers.
fn listener() -> Listener {
    Listener::new(Vec3::ZERO, 0.0)
}

fn directions(position: Vec3) -> Option<EarDirections> {
    parallax_directions(position, &listener())
}

/// Azimuth in degrees, positive to the left, of a SOFA direction.
fn azimuth(direction: [f32; 3]) -> f32 {
    direction[1].atan2(direction[0]).to_degrees()
}

fn angle_between(first: [f32; 3], second: [f32; 3]) -> f32 {
    // Twice the arc sine of half the chord: the arc cosine of the dot
    // product loses a hundredth of a degree to f32 near zero.
    let chord = [
        first[0] - second[0],
        first[1] - second[1],
        first[2] - second[2],
    ];
    (2.0 * (dot(chord, chord).sqrt() / 2.0).asin()).to_degrees()
}

fn vec3(vector: [f32; 3]) -> Vec3 {
    Vec3::new(vector[0], vector[1], vector[2])
}

/// A unit direction at `azimuth` and `elevation` degrees.
fn at(azimuth: f32, elevation: f32) -> [f32; 3] {
    let (azimuth, elevation) = (azimuth.to_radians(), elevation.to_radians());
    [
        elevation.cos() * azimuth.cos(),
        elevation.cos() * azimuth.sin(),
        elevation.sin(),
    ]
}

/// Worked by hand, head radius a = 0.0875 m, ears at ±100° so the left ear
/// is at (a·cos 100°, a·sin 100°) = (−0.01519, 0.08618) and the right at
/// (−0.01519, −0.08618), the measured sphere R = 1.4 m.
///
/// A source 20 cm to the left, (0, 0.2):
///   left ear: toward the source (0.01519, 0.11382), length 0.11483, so
///     u = (0.13232, 0.99121); ear·u = 0.08341; the line leaves the sphere
///     at t = −0.08341 + √(0.08341² − a² + R²) = 1.31634, at
///     (0.15898, 1.39094): 6.52° ahead of the left-hand axis, azimuth 83.48°.
///   right ear: toward (0.01519, 0.28618), u = (0.05302, 0.99857);
///     ear·u = −0.08686, t = 1.48682 (the far ear's line is the longer),
///     at (0.06364, 1.39852): azimuth 87.40°.
/// So the ears look 3.9° apart, both a little ahead of the centre's 90°.
///
/// That is not "23°": 23.6° is atan(a / 0.2), the angle each ear sees a
/// source 20 cm straight *ahead* off the centre's direction, for ears at
/// ±90° (47.3° between them). To the side the lines of sight from the two
/// ears are nearly parallel, 4.6° apart even directly ear to source (82.40°
/// and 86.96°, the ears being set back 10°), and the projection onto the
/// sphere, a point 1.4 m out, narrows that to 3.9°.
#[test]
fn a_source_beside_the_head_is_looked_up_at_each_ear_from_nearly_the_same_side() {
    let left_side = directions(Vec3::new(0.0, 0.2, 0.0)).expect("near");
    assert!((azimuth(left_side.left) - 83.48).abs() < 0.01);
    assert!((azimuth(left_side.right) - 87.40).abs() < 0.01);
    let apart = azimuth(left_side.right) - azimuth(left_side.left);
    assert!((apart - 3.915).abs() < 0.01, "{apart}° apart");

    // To the right it is the mirror image, ears exchanged.
    let right_side = directions(Vec3::new(0.0, -0.2, 0.0)).expect("near");
    for axis in 0..3 {
        let mirrored = |direction: [f32; 3]| [direction[0], -direction[1], direction[2]][axis];
        assert!((right_side.left[axis] - mirrored(left_side.right)).abs() < 1e-6);
        assert!((right_side.right[axis] - mirrored(left_side.left)).abs() < 1e-6);
    }
    assert!((azimuth(right_side.left) + 87.40).abs() < 0.01);
    assert!((azimuth(right_side.right) + 83.48).abs() < 0.01);
}

/// A source straight ahead at 20 cm: each ear's line of sight is
/// atan(0.08618 / 0.21519) = 21.82° off straight ahead (ears at ±90°: 23.6°),
/// the projection, which looks from the ear's side of the centre, 18.78°;
/// the ears look 37.6° apart and the left ear, nearer the left, sees it to
/// its right. At 50 cm it is 6.12° each way (the same working with
/// u = (0.98628, −0.16497): t = 1.42677, the point (1.39221, −0.14919)),
/// and the ears' directions are mirror images.
#[test]
fn a_source_ahead_is_seen_from_each_side_in_mirror_image() {
    let near = directions(Vec3::new(0.2, 0.0, 0.0)).expect("near");
    assert!((azimuth(near.left) + 18.78).abs() < 0.01, "{:?}", near.left);
    assert!((azimuth(near.right) - 18.78).abs() < 0.01);

    let ahead = directions(Vec3::new(0.5, 0.0, 0.0)).expect("near");
    assert!(
        (azimuth(ahead.left) + 6.12).abs() < 0.01,
        "{:?}",
        ahead.left
    );
    assert!((azimuth(ahead.right) - 6.12).abs() < 0.01);
    assert_eq!(ahead.left[0], ahead.right[0]);
    assert_eq!(ahead.left[1], -ahead.right[1]);
    assert_eq!(ahead.left[2], ahead.right[2]);
}

/// The same holds at any height: a source anywhere in the median plane is
/// seen by the two ears in mirror image, however the head is turned (the
/// rotation leaves it a few nanometres off the plane in f32).
#[test]
fn the_median_plane_gives_mirror_images() {
    for yaw in [0.0f32, 0.7, 2.0, -2.9] {
        let listener = Listener::new(Vec3::new(1.0, -2.0, 1.2), yaw);
        let forward = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
        let up = Vec3::new(0.0, 0.0, 1.0);
        for degrees in [0.0f32, 30.0, 90.0, 135.0, 180.0, 250.0] {
            let direction = forward * degrees.to_radians().cos() + up * degrees.to_radians().sin();
            for distance in [0.05f32, 0.12, 0.2, 0.5, 1.0, 1.19] {
                let ears = parallax_directions(listener.position + direction * distance, &listener)
                    .expect("inside the switch-out distance");
                let mirrored = [ears.right[0], -ears.right[1], ears.right[2]];
                assert!(
                    angle_between(ears.left, mirrored) < 1e-3,
                    "{degrees}° at {distance} m, yaw {yaw}: {:?} and {:?}",
                    ears.left,
                    ears.right
                );
            }
        }
    }
}

/// The head's turn only turns the answer: a source 50 cm along the facing
/// direction is looked up as one straight ahead of a head facing +x.
#[test]
fn the_directions_are_the_heads_not_the_rooms() {
    let turned = Listener::new(Vec3::new(1.0, 2.0, 1.2), std::f32::consts::FRAC_PI_2);
    let ears = parallax_directions(Vec3::new(1.0, 2.5, 1.2), &turned).expect("near");
    assert!((azimuth(ears.left) + 6.12).abs() < 0.01, "{:?}", ears.left);
    assert!((azimuth(ears.right) - 6.12).abs() < 0.01);
}

/// From the switch-out distance on there are no directions to decide: the
/// renderer looks the centre's direction up for both ears, exactly as it did
/// before parallax. Just inside, the two are the centre's to within a
/// hundredth of a degree.
#[test]
fn from_the_switch_out_distance_both_ears_take_the_centres() {
    for direction in [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, -1.0, 0.0),
        Vec3::new(-0.6, 0.8, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
    ] {
        for distance in [
            SWITCH_OUT_DISTANCE_METRES,
            1.3,
            MEASURED_DISTANCE_METRES,
            5.0,
            300.0,
        ] {
            assert_eq!(directions(direction * distance), None, "at {distance} m");
        }
        let centre = [direction.x, direction.y, direction.z];
        let inside = directions(direction * (SWITCH_OUT_DISTANCE_METRES - 1e-3)).expect("inside");
        for ear in [inside.left, inside.right] {
            let off = angle_between(ear, centre);
            assert!(off < 0.01, "{off}° from the centre's just inside");
        }
    }
}

/// Without the blend, how far from the centre's direction an ear's
/// projection is, at the worst direction over the whole sphere. To first
/// order it is a·(1/d − 1/R) radians (a line of sight shifted sideways by
/// the ear's offset a, seen from the centre at d, against the same shift
/// seen at R): at 1.2 m 0.0875 · (0.8333 − 0.7143) = 0.0104 rad = 0.60°, at
/// 1 m 1.43°, at 50 cm 6.5°; at 20 cm the first order is short (21.5°
/// against the exact 22.4°). It is why the lookup moves over the last 20 cm
/// to the centre's, and why 0.6° there is small enough to need no more.
#[test]
fn the_projection_is_off_the_centre_by_under_a_degree_at_the_switch_out() {
    let ear = ear_axis(1.0).map(|axis| axis * HEAD_RADIUS_METRES);
    let worst = |distance: f32| {
        let mut worst = 0.0f32;
        for azimuth_degrees in (0..360).step_by(3) {
            for elevation_degrees in (-90..=90).step_by(10) {
                let centre = at(azimuth_degrees as f32, elevation_degrees as f32);
                let source = centre.map(|axis| axis * distance);
                let projected = projected_direction(ear, source, MEASURED_DISTANCE_METRES);
                worst = worst.max(angle_between(projected, centre));
            }
        }
        worst
    };
    let at_switch_out = worst(SWITCH_OUT_DISTANCE_METRES);
    assert!(
        (0.55..0.65).contains(&at_switch_out),
        "{at_switch_out}° at the switch-out"
    );
    for (distance, expected) in [(1.0, 1.44), (0.5, 6.5), (0.2, 22.4)] {
        let measured = worst(distance);
        assert!(
            (measured - expected).abs() < 0.1,
            "{measured}° at {distance} m, worked {expected}°"
        );
    }
}

/// A source on the measured sphere is already where the HRIRs were
/// measured: every ear projects it to its own direction, and the line of
/// sight changes nothing.
#[test]
fn a_source_on_the_measured_sphere_projects_to_itself() {
    for side in [1.0f32, -1.0] {
        let ear = ear_axis(side).map(|axis| axis * HEAD_RADIUS_METRES);
        for (azimuth_degrees, elevation_degrees) in [(0.0, 0.0), (90.0, 0.0), (-135.0, 30.0)] {
            let centre = at(azimuth_degrees, elevation_degrees);
            let source = centre.map(|axis| axis * MEASURED_DISTANCE_METRES);
            let projected = projected_direction(ear, source, MEASURED_DISTANCE_METRES);
            assert!(angle_between(projected, centre) < 1e-3);
        }
    }
}

/// Between 1.0 m and the switch-out the directions move from the full
/// projection to the centre's without a step: nowhere does half a
/// centimetre of travel change a lookup by more than a tenth of a degree, and both
/// ends are met exactly.
#[test]
fn the_lookup_moves_continuously_from_the_projection_to_the_centre() {
    let ear = ear_axis(1.0).map(|axis| axis * HEAD_RADIUS_METRES);
    for (azimuth_degrees, elevation_degrees) in [(90.0f32, 0.0f32), (0.0, 0.0), (45.0, 20.0)] {
        let centre = at(azimuth_degrees, elevation_degrees);
        let lookup = |distance: f32| {
            parallax_directions(vec3(centre) * distance, &listener())
                .expect("near")
                .left
        };
        // Inside 1 m, the full projection.
        let full = projected_direction(
            ear,
            centre.map(|axis| axis * 0.99),
            MEASURED_DISTANCE_METRES,
        );
        assert!(angle_between(lookup(0.99), full) < 1e-3);
        // Under a tenth of a degree per half centimetre (the projection
        // itself moves 0.025° there, the blend 0.036°), across 1.0 m too.
        let mut previous = lookup(0.97);
        let mut distance = 0.97;
        while distance < SWITCH_OUT_DISTANCE_METRES - 0.005 {
            distance += 0.005;
            let next = lookup(distance);
            let step = angle_between(previous, next);
            assert!(
                step < 0.1,
                "{step}° from {} to {distance} m",
                distance - 0.005
            );
            previous = next;
        }
        // Half way through the blend, 1.1 m, the lookup has moved half
        // way from the centre's direction to the full projection there.
        let full_there =
            projected_direction(ear, centre.map(|axis| axis * 1.1), MEASURED_DISTANCE_METRES);
        let whole = angle_between(full_there, centre);
        let moved = angle_between(lookup(1.1), centre);
        assert!(
            (moved - whole / 2.0).abs() < 0.01,
            "moved {moved}° of {whole}°"
        );
    }
}

/// A projection from an ear through a point inside the head, or touching
/// it, has no meaning, so from 2 head radii (17.5 cm) in each ear's direction
/// moves to the centre's: at the near-field table's nearest distance (1.15
/// head radii) and inside it both ears take the centre's direction exactly;
/// at the centre, with no direction, straight ahead. The values just outside
/// 17.5 cm are the full projection, as asserted for 20 cm above.
#[test]
fn inside_the_head_both_ears_take_the_centres_direction() {
    let nearest = NEAREST_NORMALISED_DISTANCE * HEAD_RADIUS_METRES;
    for centre in [
        at(100.0, 0.0),
        at(-100.0, 0.0),
        at(30.0, 40.0),
        at(0.0, 0.0),
    ] {
        for distance in [0.001, 0.04, 0.08, nearest] {
            let ears = directions(vec3(centre.map(|axis| axis * distance))).expect("near");
            assert!(angle_between(ears.left, centre) < 1e-3, "{distance} m");
            assert!(angle_between(ears.right, centre) < 1e-3, "{distance} m");
        }
        // Past 17.5 cm it is the full projection.
        let source = centre.map(|axis| axis * 0.18);
        let ear = ear_axis(1.0).map(|axis| axis * HEAD_RADIUS_METRES);
        let full = projected_direction(ear, source, MEASURED_DISTANCE_METRES);
        assert!(angle_between(directions(vec3(source)).unwrap().left, full) < 1e-3);
    }
    let at_centre = directions(Vec3::ZERO).expect("near");
    assert_eq!(at_centre.left, [1.0, 0.0, 0.0]);
    assert_eq!(at_centre.right, [1.0, 0.0, 0.0]);
}

/// From the nearest distance out to 2 head radii the lookup moves from the
/// centre's direction to the full projection without a step: 2.5 mm
/// of travel changes it by under 1.5° (the whole move is some 25° over 7 cm), and half way (13.8 cm) it
/// has moved half way.
#[test]
fn the_lookup_leaves_the_centre_continuously_from_the_nearest_distance() {
    let nearest = NEAREST_NORMALISED_DISTANCE * HEAD_RADIUS_METRES;
    let full = FULL_PARALLAX_HEAD_RADII * HEAD_RADIUS_METRES;
    let ear = ear_axis(1.0).map(|axis| axis * HEAD_RADIUS_METRES);
    for (azimuth_degrees, elevation_degrees) in [(100.0f32, 0.0f32), (0.0, 0.0), (45.0, 20.0)] {
        let centre = at(azimuth_degrees, elevation_degrees);
        let lookup = |distance: f32| {
            directions(vec3(centre.map(|axis| axis * distance)))
                .expect("near")
                .left
        };
        let mut previous = lookup(nearest - 0.005);
        let mut distance = nearest - 0.005;
        while distance < full + 0.02 {
            distance += 0.0025;
            let next = lookup(distance);
            let step = angle_between(previous, next);
            assert!(step < 1.5, "{step}° at {distance} m");
            previous = next;
        }
        let middle = (nearest + full) / 2.0;
        let whole = angle_between(
            projected_direction(
                ear,
                centre.map(|axis| axis * middle),
                MEASURED_DISTANCE_METRES,
            ),
            centre,
        );
        let moved = angle_between(lookup(middle), centre);
        assert!(
            (moved - whole / 2.0).abs() < 0.02 * whole.max(1.0),
            "moved {moved}° of {whole}°"
        );
    }
}
