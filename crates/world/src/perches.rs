//! Where a bird can sit on a feature: spots in the feature's own frame,
//! worked out from the feature and a seed alone.
//!
//! The same feature and seed always give the same spots, so every bird that
//! uses a tree sees the same branches, and a scene loaded twice has its birds
//! on the same twigs. Which spots a kind offers, and at what height:
//!
//! | kind | how many | where |
//! |---|---|---|
//! | tree | 4 | inside 0.8 × the crown radius, at 0.55–0.95 of its height |
//! | bush | 3 | the same, as a small tree |
//! | rock | 2 | on its top: inside 0.6 × its radius, at its height |
//! | hedge | one per 3 m of line, at least 2 | along the line, sideways within half its width, at 0.8–1.0 of its height |
//! | fence | one per 3 m of line, at least 2 | along the line, on top: exactly its height, no sideways offset |
//! | reeds | one per 20 m², from 2 to 8 | inside the area, at 0.6–1.0 of its height |
//! | wood | one per 100 m², from 3 to 12 | inside the area, at 0.55–0.95 of its height |
//!
//! Streams, ponds and fields offer none: they are drawn, not sat on.
//!
//! The counts are first values by eye (a tree with four spots is a bird's
//! choice of four branches), not measured.

use crate::features::{line_length, polygon_area};
use crate::{Feature, FeatureKind, Place};

/// How many spots a tree offers.
const TREE_SPOTS: usize = 4;
/// How many spots a bush offers.
const BUSH_SPOTS: usize = 3;
/// How many spots a rock offers.
const ROCK_SPOTS: usize = 2;
/// How much line gives a hedge or a fence one spot (m).
const METRES_OF_LINE_PER_SPOT: f32 = 3.0;
/// How much ground gives reeds one spot (m²), and the fewest and most.
const REEDS_SQUARE_METRES_PER_SPOT: f32 = 20.0;
const REEDS_SPOTS: (usize, usize) = (2, 8);
/// How much ground gives a wood one spot (m²), and the fewest and most.
const WOOD_SQUARE_METRES_PER_SPOT: f32 = 100.0;
const WOOD_SPOTS: (usize, usize) = (3, 12);

impl Feature {
    /// The spots a bird can sit on, in the frame the feature is written in
    /// (x east, y north, z up from the ground). Empty for a kind that
    /// offers none ([`FeatureKind::offers_perches`]); for every other kind
    /// there are at least two.
    pub fn perches(&self, seed: u64) -> Vec<Place> {
        let mut random = Random::new(seed);
        let height = self.height();
        let size = self.size();
        match self.kind() {
            FeatureKind::Tree => in_crown(self, TREE_SPOTS, 0.8, (0.55, 0.95), &mut random),
            FeatureKind::Bush => in_crown(self, BUSH_SPOTS, 0.8, (0.55, 0.95), &mut random),
            FeatureKind::Rock => {
                let top = self.points()[0];
                (0..ROCK_SPOTS)
                    .map(|_| {
                        let (x, y) = in_disc(top, 0.6 * size, &mut random);
                        Place { x, y, z: height }
                    })
                    .collect()
            }
            FeatureKind::Hedge => {
                let count = spots_along(self.points());
                (0..count)
                    .map(|index| {
                        let (point, normal) = along(self.points(), index, count, &mut random);
                        let sideways = (random.unit() * 2.0 - 1.0) * size / 2.0;
                        Place {
                            x: point[0] + normal[0] * sideways,
                            y: point[1] + normal[1] * sideways,
                            z: height * random.between(0.8, 1.0),
                        }
                    })
                    .collect()
            }
            FeatureKind::Fence => {
                let count = spots_along(self.points());
                (0..count)
                    .map(|index| {
                        let (point, _) = along(self.points(), index, count, &mut random);
                        Place {
                            x: point[0],
                            y: point[1],
                            z: height,
                        }
                    })
                    .collect()
            }
            FeatureKind::Reeds => in_area(
                self,
                REEDS_SQUARE_METRES_PER_SPOT,
                REEDS_SPOTS,
                (0.6, 1.0),
                &mut random,
            ),
            FeatureKind::Wood => in_area(
                self,
                WOOD_SQUARE_METRES_PER_SPOT,
                WOOD_SPOTS,
                (0.55, 0.95),
                &mut random,
            ),
            FeatureKind::Stream | FeatureKind::Path | FeatureKind::Pond | FeatureKind::Field => {
                Vec::new()
            }
        }
    }
}

/// `count` spots inside `reach` × the crown radius around the feature's
/// point, at `heights` (fractions of its height).
fn in_crown(
    feature: &Feature,
    count: usize,
    reach: f32,
    heights: (f32, f32),
    random: &mut Random,
) -> Vec<Place> {
    (0..count)
        .map(|_| {
            let (x, y) = in_disc(feature.points()[0], reach * feature.size(), random);
            Place {
                x,
                y,
                z: feature.height() * random.between(heights.0, heights.1),
            }
        })
        .collect()
}

/// `count` spots inside the feature's outline, one per `square_metres` of
/// ground between the limits, at `heights` (fractions of its height).
fn in_area(
    feature: &Feature,
    square_metres: f32,
    limits: (usize, usize),
    heights: (f32, f32),
    random: &mut Random,
) -> Vec<Place> {
    let count = ((polygon_area(feature.points()) / square_metres).round() as usize)
        .clamp(limits.0, limits.1);
    (0..count)
        .map(|_| {
            let (x, y) = in_polygon(feature.points(), random);
            Place {
                x,
                y,
                z: feature.height() * random.between(heights.0, heights.1),
            }
        })
        .collect()
}

/// How many spots a line offers: one per 3 m, and never fewer than two.
fn spots_along(line: &[[f32; 2]]) -> usize {
    ((line_length(line) / METRES_OF_LINE_PER_SPOT).round() as usize).max(2)
}

/// The point for spot `index` of `count` along `line`, and the unit normal
/// (left of the way it runs) there. The line is cut into `count` equal
/// stretches and a spot is drawn within each, so spots spread along it and
/// do not bunch.
fn along(
    line: &[[f32; 2]],
    index: usize,
    count: usize,
    random: &mut Random,
) -> ([f32; 2], [f32; 2]) {
    let wanted = (index as f32 + random.unit()) / count as f32 * line_length(line);
    let mut walked = 0.0;
    let mut last = (line[0], [0.0, 1.0]);
    for pair in line.windows(2) {
        let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        let length = dx.hypot(dy);
        if length <= f32::EPSILON {
            continue;
        }
        let normal = [-dy / length, dx / length];
        if walked + length >= wanted {
            let fraction = (wanted - walked) / length;
            return (
                [pair[0][0] + dx * fraction, pair[0][1] + dy * fraction],
                normal,
            );
        }
        walked += length;
        last = (pair[1], normal);
    }
    last
}

/// A point inside the disc of `radius` around `centre`, evenly spread over
/// its area.
fn in_disc(centre: [f32; 2], radius: f32, random: &mut Random) -> (f32, f32) {
    let distance = radius * random.unit().sqrt();
    let angle = std::f32::consts::TAU * random.unit();
    (
        centre[0] + distance * angle.cos(),
        centre[1] + distance * angle.sin(),
    )
}

/// A point inside the outline: drawn in its bounding box until one falls in.
/// An outline that is a sliver may need many draws, so after a fixed number
/// the average of its corners stands in.
fn in_polygon(outline: &[[f32; 2]], random: &mut Random) -> (f32, f32) {
    const DRAWS: usize = 400;
    let low = outline.iter().fold([f32::MAX; 2], |low, point| {
        [low[0].min(point[0]), low[1].min(point[1])]
    });
    let high = outline.iter().fold([f32::MIN; 2], |high, point| {
        [high[0].max(point[0]), high[1].max(point[1])]
    });
    for _ in 0..DRAWS {
        let point = [
            random.between(low[0], high[0]),
            random.between(low[1], high[1]),
        ];
        if contains(outline, point) {
            return (point[0], point[1]);
        }
    }
    let corners = outline.len() as f32;
    (
        outline.iter().map(|point| point[0]).sum::<f32>() / corners,
        outline.iter().map(|point| point[1]).sum::<f32>() / corners,
    )
}

/// Whether `point` lies inside `outline` (even-odd rule).
pub(crate) fn contains(outline: &[[f32; 2]], point: [f32; 2]) -> bool {
    let mut inside = false;
    for (from, to) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let crosses = (from[1] > point[1]) != (to[1] > point[1]);
        if crosses {
            let at = from[0] + (point[1] - from[1]) / (to[1] - from[1]) * (to[0] - from[0]);
            if point[0] < at {
                inside = !inside;
            }
        }
    }
    inside
}

/// A small seeded generator (splitmix64): what the spots are drawn from.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// A number from 0 up to, not including, 1.
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        (mixed >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A number from `low` up to `high`.
    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + self.unit() * (high - low)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EntityId, Features};

    fn feature(yaml: &str) -> Feature {
        let features: Features =
            serde_yaml::from_str(&format!("only: {{ {yaml} }}")).expect("a feature");
        let id = EntityId::new("only").expect("id");
        features.get(&id).expect("it is there").clone()
    }

    const SEEDS: std::ops::Range<u64> = 0..200;

    fn horizontal(spot: &Place, centre: [f32; 2]) -> f32 {
        (spot.x - centre[0]).hypot(spot.y - centre[1])
    }

    #[test]
    fn a_tree_offers_four_spots_inside_its_crown_at_branch_heights() {
        let oak = feature("kind: tree, at: [9.0, 11.0], crown: 5.0, height: 12.0");
        for seed in SEEDS {
            let spots = oak.perches(seed);
            assert_eq!(spots.len(), 4);
            for spot in &spots {
                assert!(
                    horizontal(spot, [9.0, 11.0]) <= 0.8 * 5.0 + 1e-4,
                    "{spot:?}"
                );
                assert!(
                    (0.55 * 12.0 - 1e-4..=0.95 * 12.0 + 1e-4).contains(&spot.z),
                    "{spot:?}"
                );
            }
        }
    }

    #[test]
    fn a_bush_is_a_small_tree_and_a_rock_is_sat_on_top() {
        let bush = feature("kind: bush, at: [1.0, 2.0], crown: 1.5, height: 2.0");
        let rock = feature("kind: rock, at: [-4.0, 0.5], size: 1.0, height: 0.8");
        for seed in SEEDS {
            for spot in bush.perches(seed) {
                assert!(horizontal(&spot, [1.0, 2.0]) <= 0.8 * 1.5 + 1e-4);
                assert!((0.55 * 2.0 - 1e-4..=0.95 * 2.0 + 1e-4).contains(&spot.z));
            }
            let spots = rock.perches(seed);
            assert_eq!(spots.len(), 2);
            for spot in spots {
                assert!(horizontal(&spot, [-4.0, 0.5]) <= 0.6 * 1.0 + 1e-4);
                assert_eq!(spot.z, 0.8, "on its top");
            }
        }
    }

    #[test]
    fn a_hedge_offers_spots_along_its_line_within_half_its_width() {
        let hedge =
            feature("kind: hedge, line: [[0.0, 0.0], [30.0, 0.0]], width: 2.0, height: 2.5");
        for seed in SEEDS {
            let spots = hedge.perches(seed);
            assert_eq!(spots.len(), 10, "one per 3 m of 30 m");
            for (index, spot) in spots.iter().enumerate() {
                assert!(
                    spot.y.abs() <= 1.0 + 1e-4,
                    "within half the width: {spot:?}"
                );
                assert!((2.0 - 1e-4..=2.5 + 1e-4).contains(&spot.z));
                assert!(
                    (index as f32 * 3.0 - 1e-3..=(index as f32 + 1.0) * 3.0 + 1e-3)
                        .contains(&spot.x),
                    "spot {index} lies in its own 3 m: {spot:?}"
                );
            }
        }
        let short = feature("kind: hedge, line: [[0.0, 0.0], [2.0, 0.0]], width: 1.0, height: 1.5");
        assert_eq!(short.perches(1).len(), 2, "never fewer than two");
    }

    /// A hedge that bends is followed round its bend, and the sideways offset
    /// is across the way it runs there.
    #[test]
    fn a_bent_hedge_is_followed_round_its_bend() {
        let hedge = feature(
            "kind: hedge, line: [[0.0, 0.0], [0.0, 12.0], [12.0, 12.0]], width: 1.0, height: 2.0",
        );
        for seed in SEEDS {
            for spot in hedge.perches(seed) {
                let from_first = spot.x.abs();
                let from_second = (spot.y - 12.0).abs();
                assert!(
                    from_first <= 0.5 + 1e-4 || from_second <= 0.5 + 1e-4,
                    "{spot:?} is off both stretches"
                );
            }
        }
    }

    #[test]
    fn a_fence_is_sat_on_top_with_no_sideways_offset() {
        let fence = feature("kind: fence, line: [[0.0, 5.0], [12.0, 5.0]], height: 1.2");
        for seed in SEEDS {
            let spots = fence.perches(seed);
            assert_eq!(spots.len(), 4);
            for spot in spots {
                assert_eq!(spot.y, 5.0, "exactly on its line");
                assert_eq!(spot.z, 1.2, "exactly its height");
                assert!((0.0..=12.0).contains(&spot.x));
            }
        }
    }

    #[test]
    fn reeds_and_a_wood_offer_spots_inside_their_area() {
        let reeds = feature(
            "kind: reeds, area: [[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]], height: 2.0",
        );
        let outline = [[20.0, 20.0], [40.0, 20.0], [40.0, 50.0], [25.0, 50.0]];
        let wood = feature(
            "kind: wood, area: [[20.0, 20.0], [40.0, 20.0], [40.0, 50.0], [25.0, 50.0]], height: 20.0",
        );
        for seed in SEEDS {
            let spots = reeds.perches(seed);
            assert_eq!(spots.len(), 3, "60 m² at one per 20 m²");
            for spot in spots {
                assert!((0.0..=10.0).contains(&spot.x) && (0.0..=6.0).contains(&spot.y));
                assert!((0.6 * 2.0 - 1e-4..=2.0 + 1e-4).contains(&spot.z));
            }
            let spots = wood.perches(seed);
            assert_eq!(spots.len(), 5, "525 m² at one per 100 m²");
            for spot in spots {
                assert!(contains(&outline, [spot.x, spot.y]), "{spot:?} is outside");
                assert!((0.55 * 20.0 - 1e-3..=0.95 * 20.0 + 1e-3).contains(&spot.z));
            }
        }
    }

    #[test]
    fn a_wood_offers_between_three_and_twelve_spots() {
        let small = feature(
            "kind: wood, area: [[0.0, 0.0], [5.0, 0.0], [5.0, 5.0], [0.0, 5.0]], height: 10.0",
        );
        let huge = feature(
            "kind: wood, area: [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]], height: 10.0",
        );
        assert_eq!(small.perches(3).len(), 3);
        assert_eq!(huge.perches(3).len(), 12);
    }

    #[test]
    fn water_and_open_ground_offer_none() {
        for yaml in [
            "kind: stream, line: [[0.0, 0.0], [9.0, 0.0]], width: 2.0",
            "kind: pond, area: [[0.0, 0.0], [5.0, 0.0], [5.0, 5.0]]",
            "kind: field, area: [[0.0, 0.0], [5.0, 0.0], [5.0, 5.0]]",
        ] {
            let feature = feature(yaml);
            assert!(!feature.kind().offers_perches());
            assert!(feature.perches(1).is_empty(), "{yaml}");
        }
    }

    /// Every kind that offers perches offers at least two, so a bird can
    /// always hop from one to another on the same feature.
    #[test]
    fn a_feature_that_offers_perches_offers_at_least_two() {
        for yaml in [
            "kind: tree, at: [0.0, 0.0], crown: 0.5, height: 0.5",
            "kind: bush, at: [0.0, 0.0], crown: 0.3, height: 0.3",
            "kind: rock, at: [0.0, 0.0], size: 0.2, height: 0.1",
            "kind: hedge, line: [[0.0, 0.0], [0.5, 0.0]], width: 0.3, height: 0.5",
            "kind: fence, line: [[0.0, 0.0], [0.5, 0.0]], height: 0.5",
            "kind: reeds, area: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], height: 0.5",
            "kind: wood, area: [[0.0, 0.0], [3.0, 0.0], [3.0, 3.0]], height: 5.0",
        ] {
            assert!(feature(yaml).perches(9).len() >= 2, "{yaml}");
        }
    }

    #[test]
    fn the_same_feature_and_seed_give_the_same_spots_and_another_seed_others() {
        let oak = feature("kind: tree, at: [9.0, 11.0], crown: 5.0, height: 12.0");
        assert_eq!(oak.perches(7), oak.perches(7));
        assert_ne!(oak.perches(7), oak.perches(8));
    }
}
