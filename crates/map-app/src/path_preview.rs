//! A path as it will be drawn, shown while it is drawn: a ribbon of the path's width lying on the
//! ground in the colour of its earth, or a track's two ruts, half see-through, red where the map would
//! refuse it. Pure
//! geometry, as `pin.rs` is; the frame draws it as see-through triangles over the world
//! (`Draw::Overlay`).

use atrium_tiles::WayKind;

use crate::pin::premultiplied;
use crate::terrain::WorldVertex;

/// How far over the ground the ribbon lies, in metres: clear of the small rises between the
/// ground's samples, and under a grass tuft's height. By eye.
const LIFT_METRES: f64 = 0.1;

/// The ribbon is cut across at least this often along the path, in metres, so that it follows a
/// slope and a bank as the ground's samples (a metre apart) do.
const MOST_METRES_BETWEEN_CUTS: f64 = 1.0;

/// A bend is mitred, its edge pushed out so the ribbon keeps its width; by no more than this times
/// the half width, so a hairpin does not make a spike.
const MOST_MITRE: f64 = 2.0;

type Point = (f64, f64);

/// A path to show: its line, what sort of path it is, and why the map would refuse it if it would.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// East and north in metres, from one end to the other.
    pub points: Vec<Point>,
    /// What sort of path it is: how wide, and whether it is a track's two ruts.
    pub kind: WayKind,
    /// The map's reason for refusing the path, as the tiles crate wrote it.
    pub refusal: Option<String>,
}

/// The triangles of the ribbon of `preview`: its line draped on the ground (`height_at` is the
/// ground's height at a point), in `earth` where the path can be drawn and `refused` where the map
/// would refuse it, `alpha` of 255 being opaque. A footpath is one ribbon of its width, a track two of
/// its ruts' width either side of its line, as the drawing will draw them.
pub fn ribbon(
    preview: &Preview,
    height_at: impl Fn(f64, f64) -> f64,
    earth: [u8; 3],
    refused: [u8; 3],
    alpha: u8,
) -> Vec<WorldVertex> {
    let colour = premultiplied(
        if preview.refusal.is_some() {
            refused
        } else {
            earth
        },
        alpha,
    );
    let line = cut(&preview.points);
    let acrosses: Vec<(f64, f64, f64)> =
        (0..line.len()).map(|index| across(&line, index)).collect();
    // each strip from one distance to the left of the line to another
    let strips: Vec<(f64, f64)> = match preview.kind.ruts() {
        Some(ruts) => {
            let (middle, half) = (ruts.apart / 2.0, ruts.width / 2.0);
            vec![
                (middle + half, middle - half),
                (-middle + half, -middle - half),
            ]
        }
        None => {
            let half = preview.kind.width() / 2.0;
            vec![(half, -half)]
        }
    };
    let vertex = |(east, north): Point| WorldVertex {
        position: [
            east as f32,
            north as f32,
            (height_at(east, north) + LIFT_METRES) as f32,
        ],
        colour,
    };
    let mut triangles = Vec::with_capacity(line.len().saturating_sub(1) * 6 * strips.len());
    for (left_of, right_of) in strips {
        let edges: Vec<(Point, Point)> = line
            .iter()
            .zip(&acrosses)
            .map(|(point, (across_east, across_north, reach))| {
                let at = |distance: f64| {
                    (
                        point.0 + across_east * distance * reach,
                        point.1 + across_north * distance * reach,
                    )
                };
                (at(left_of), at(right_of))
            })
            .collect();
        for pair in edges.windows(2) {
            let ((left, right), (next_left, next_right)) = (pair[0], pair[1]);
            for corner in [left, right, next_left, right, next_right, next_left] {
                triangles.push(vertex(corner));
            }
        }
    }
    triangles
}

/// `points` with more points between them where they are further apart than the ribbon is cut.
fn cut(points: &[Point]) -> Vec<Point> {
    let mut line = Vec::with_capacity(points.len());
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        let parts = (length / MOST_METRES_BETWEEN_CUTS).ceil().max(1.0) as usize;
        for part in 0..parts {
            let along = part as f64 / parts as f64;
            line.push((
                from.0 + (to.0 - from.0) * along,
                from.1 + (to.1 - from.1) * along,
            ));
        }
    }
    if let Some(last) = points.last() {
        line.push(*last);
    }
    line
}

/// The unit vector across the line at point `index` (to its left), and how much longer than the
/// half width the edge is there so the ribbon stays that wide round a bend.
fn across(line: &[Point], index: usize) -> (f64, f64, f64) {
    let normal = |from: Point, to: Point| {
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        if length == 0.0 {
            (0.0, 0.0)
        } else {
            (-(to.1 - from.1) / length, (to.0 - from.0) / length)
        }
    };
    let before = index.checked_sub(1).map(|at| normal(line[at], line[index]));
    let after = line
        .get(index + 1)
        .map(|_| normal(line[index], line[index + 1]));
    match (before, after) {
        (Some(before), Some(after)) => {
            let sum = (before.0 + after.0, before.1 + after.1);
            let length = sum.0.hypot(sum.1);
            if length < 1e-9 {
                return (before.0, before.1, 1.0);
            }
            let mean = (sum.0 / length, sum.1 / length);
            let cosine = mean.0 * before.0 + mean.1 * before.1;
            (mean.0, mean.1, (1.0 / cosine).min(MOST_MITRE))
        }
        (Some(only), None) | (None, Some(only)) => (only.0, only.1, 1.0),
        (None, None) => (0.0, 0.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EARTH: [u8; 3] = [217, 201, 160];
    const RED: [u8; 3] = [217, 51, 46];

    fn preview(points: &[Point], kind: WayKind, refusal: Option<&str>) -> Preview {
        Preview {
            points: points.to_vec(),
            kind,
            refusal: refusal.map(str::to_owned),
        }
    }

    #[test]
    fn a_straight_path_is_a_ribbon_of_its_width_cut_every_metre() {
        let triangles = ribbon(
            &preview(&[(0.0, 0.0), (10.0, 0.0)], WayKind::Footpath, None),
            |_, _| 0.0,
            EARTH,
            RED,
            140,
        );
        // ten stretches of a metre, two triangles of three vertices each
        assert_eq!(triangles.len(), 10 * 6);
        for vertex in &triangles {
            let [east, north, _] = vertex.position;
            assert!((0.0..=10.0).contains(&east));
            assert!((north.abs() - 0.7).abs() < 1e-5, "{north}");
        }
    }

    #[test]
    fn the_ribbon_lies_on_the_ground_a_little_over_it() {
        let slope = |east: f64, _north: f64| east * 0.2;
        let triangles = ribbon(
            &preview(&[(0.0, 0.0), (6.0, 0.0)], WayKind::Track, None),
            slope,
            EARTH,
            RED,
            140,
        );
        for vertex in &triangles {
            let [east, north, height] = vertex.position.map(f64::from);
            assert!((height - (slope(east, north) + LIFT_METRES)).abs() < 1e-4);
        }
    }

    #[test]
    fn the_ribbon_is_the_earths_colour_half_see_through_and_red_where_it_is_refused() {
        let drawn = |refusal| {
            ribbon(
                &preview(&[(0.0, 0.0), (4.0, 0.0)], WayKind::Footpath, refusal),
                |_, _| 0.0,
                EARTH,
                RED,
                140,
            )
        };
        let fine = drawn(None);
        assert!(fine
            .iter()
            .all(|vertex| vertex.colour == premultiplied(EARTH, 140)));
        let refused = drawn(Some("into the lake"));
        assert!(refused
            .iter()
            .all(|vertex| vertex.colour == premultiplied(RED, 140)));
        assert_ne!(fine[0].colour, refused[0].colour);
        assert_eq!(fine.len(), refused.len());
    }

    #[test]
    fn a_right_angle_keeps_the_ribbons_width_and_a_hairpin_does_not_spike() {
        let width = WayKind::Footpath;
        let corner = ribbon(
            &preview(&[(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)], width, None),
            |_, _| 0.0,
            EARTH,
            RED,
            140,
        );
        // the outer edge's corner is pushed out to the mitre, half the width beyond the line each way
        let furthest_east = corner
            .iter()
            .map(|vertex| vertex.position[0])
            .fold(f32::MIN, f32::max);
        assert!((furthest_east - 5.7).abs() < 1e-4, "{furthest_east}");
        let hairpin = ribbon(
            &preview(&[(0.0, 0.0), (5.0, 0.0), (0.0, 0.1)], width, None),
            |_, _| 0.0,
            EARTH,
            RED,
            140,
        );
        for vertex in &hairpin {
            assert!(vertex.position[0] < 5.0 + 1.4 + 1e-3);
            assert!(vertex.position[1].abs() < 1.4 + 1e-3);
        }
    }

    #[test]
    fn a_track_is_its_two_ruts_and_nothing_between_them() {
        let triangles = ribbon(
            &preview(&[(0.0, 0.0), (10.0, 0.0)], WayKind::Track, None),
            |_, _| 0.0,
            EARTH,
            RED,
            140,
        );
        // two ribbons of ten stretches each
        assert_eq!(triangles.len(), 2 * 10 * 6);
        // each rut half a metre wide with its middle 0.8 m off the line: from 0.55 to 1.05 m either side
        for vertex in &triangles {
            let off = vertex.position[1].abs();
            assert!(
                (off - 0.55).abs() < 1e-5 || (off - 1.05).abs() < 1e-5,
                "{off}"
            );
        }
        assert!(triangles.iter().any(|vertex| vertex.position[1] > 0.0));
        assert!(triangles.iter().any(|vertex| vertex.position[1] < 0.0));
    }

    #[test]
    fn a_point_is_no_ribbon() {
        assert!(ribbon(
            &preview(&[(1.0, 1.0)], WayKind::Footpath, None),
            |_, _| 0.0,
            EARTH,
            RED,
            140
        )
        .is_empty());
        assert!(ribbon(
            &preview(&[], WayKind::Footpath, None),
            |_, _| 0.0,
            EARTH,
            RED,
            140
        )
        .is_empty());
    }
}
