//! The warp: a smooth displacement that takes the hex grid out of every line
//! inside the map, and leaves the map's outer rim, and every straight line,
//! exactly where they are.
//!
//! The displacement is multiplied by one weight: a smoothstep of the distance
//! to the nearest still segment, a rim edge or a segment of a straight line. So
//! it is exactly zero on all of them and grows to full strength over `RIM_FADE`
//! metres. A straight line is held still because it must stay straight, and
//! holding the warp still along it, instead of adjusting the ends it meets,
//! means that whatever joins it (a pond's centre, the door a stream ends at)
//! is not moved there either.

use crate::api::TileMap;
use crate::hex::corner_point;
use crate::layout::index::{Segment, SegmentIndex};
use crate::point::{smoothstep, Point};
use crate::random::value_noise;

/// Wavelength and amplitude of the two octaves, in metres.
const OCTAVES: [(f64, f64); 2] = [(12.0, 3.0), (5.0, 0.8)];

/// Over this far from the rim, and from a straight line, the full displacement applies.
const RIM_FADE: f64 = 6.0;

#[derive(Debug)]
pub(crate) struct Warp {
    seed: u64,
    /// The segments the warp is held still along: the rim, then the straight
    /// lines and the laid-out borders.
    still: SegmentIndex,
}

impl Warp {
    /// The warp of `map` for `seed`, held still along its rim and along the
    /// raw segments `held`: the straight lines and the laid-out borders.
    pub(crate) fn new(map: &TileMap, seed: u64, held: &[(Point, Point)]) -> Warp {
        let mut still = Vec::new();
        let mut corners = Vec::new();
        for (hex, _) in map.hexes() {
            corners.extend(hex.corner_points());
            for direction in 0..6 {
                if map.kind_at(hex.neighbour(direction)).is_none() {
                    still.push((
                        corner_point(hex.corner_key(direction)),
                        corner_point(hex.corner_key(direction + 1)),
                    ));
                }
            }
        }
        still.extend_from_slice(held);
        let low = Point::new(
            corners
                .iter()
                .map(|corner| corner.x)
                .fold(f64::INFINITY, f64::min),
            corners
                .iter()
                .map(|corner| corner.y)
                .fold(f64::INFINITY, f64::min),
        );
        let high = Point::new(
            corners
                .iter()
                .map(|corner| corner.x)
                .fold(f64::NEG_INFINITY, f64::max),
            corners
                .iter()
                .map(|corner| corner.y)
                .fold(f64::NEG_INFINITY, f64::max),
        );
        let segments = still
            .into_iter()
            .map(|(start, end)| Segment {
                start,
                end,
                owner: 0,
            })
            .collect();
        Warp {
            seed,
            still: SegmentIndex::new((low, high), segments),
        }
    }

    /// `point` moved by the noise, less the nearer it is to the rim or a
    /// straight line, not at all on them.
    pub(crate) fn apply(&self, point: Point) -> Point {
        let nearest = self.still.nearest(point, RIM_FADE, |_| true);
        let weight = smoothstep(0.0, RIM_FADE, nearest);
        if weight == 0.0 {
            return point;
        }
        let mut displacement = Point::new(0.0, 0.0);
        for (octave, (wavelength, amplitude)) in OCTAVES.into_iter().enumerate() {
            let salt = octave as u64 * 2;
            displacement.x += amplitude
                * value_noise(
                    self.seed,
                    point.x / wavelength,
                    point.y / wavelength,
                    salt + 1,
                );
            displacement.y += amplitude
                * value_noise(
                    self.seed,
                    point.x / wavelength,
                    point.y / wavelength,
                    salt + 2,
                );
        }
        point + displacement * weight
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::Hex;

    fn warp(seed: u64) -> (TileMap, Warp) {
        let map = TileMap::parse("pa pa pa\n pa pa pa\npa pa pa\n").unwrap();
        let warp = Warp::new(&map, seed, &[]);
        (map, warp)
    }

    #[test]
    fn the_rim_is_never_moved() {
        let (map, warp) = warp(3);
        for (hex, _) in map.hexes() {
            for direction in 0..6 {
                if map.kind_at(hex.neighbour(direction)).is_some() {
                    continue;
                }
                let start = corner_point(hex.corner_key(direction));
                let end = corner_point(hex.corner_key(direction + 1));
                for step in 0..=10 {
                    let point = start + (end - start) * (f64::from(step) / 10.0);
                    let moved = warp.apply(point);
                    assert!(moved.distance(point) < 1e-9, "{point:?} moved to {moved:?}");
                }
            }
        }
    }

    #[test]
    fn the_inside_moves_by_at_most_the_two_amplitudes_and_follows_the_seed() {
        let (_, warp) = warp(3);
        let centre = Hex::new(1, 1).centre();
        let moved = warp.apply(centre);
        let displacement = moved.distance(centre);
        assert!(displacement > 0.0);
        assert!(displacement < (3.0f64 + 0.8) * std::f64::consts::SQRT_2 + 1e-9);
        assert_eq!(moved, warp.apply(centre));
        let (_, other) = self::warp(4);
        assert_ne!(moved, other.apply(centre));
    }

    #[test]
    fn it_is_not_moved_on_a_held_segment_and_is_at_full_strength_six_metres_from_it() {
        let map = TileMap::parse("pa pa pa\n pa pa pa\npa pa pa\n").unwrap();
        let held = [(Hex::new(1, 1).centre(), Hex::new(2, 1).centre())];
        let warp = Warp::new(&map, 3, &held);
        let free = Warp::new(&map, 3, &[]);
        let middle = (held[0].0 + held[0].1) * 0.5;
        assert_eq!(warp.apply(held[0].0), held[0].0);
        assert_eq!(warp.apply(held[0].1), held[0].1);
        assert!(warp.apply(middle).distance(middle) < 1e-9);
        let beyond = middle + Point::new(0.0, 6.0);
        assert!((warp.apply(beyond) - free.apply(beyond)).length() < 1e-9);
        // Half way, the smoothstep is a half.
        let half = middle + Point::new(0.0, 3.0);
        let wanted = (free.apply(half) - half) * 0.5;
        assert!((warp.apply(half) - half - wanted).length() < 1e-9);
    }

    #[test]
    fn it_is_smooth() {
        let (_, warp) = warp(8);
        let start = Hex::new(1, 1).centre();
        let mut previous = warp.apply(start) - start;
        for step in 1..200 {
            let point = start + Point::new(f64::from(step) * 0.05, 0.0);
            let displacement = warp.apply(point) - point;
            assert!(displacement.distance(previous) < 0.2, "step {step}");
            previous = displacement;
        }
    }
}
