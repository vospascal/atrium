//! The wave-cut platform: the sea's bed off a cliff whose kind has one (chalk) is a shelf of rock that falls at
//! its own gentle slope, and not the sandy coast's bed.
//!
//! Off chalk the bed is the platform the sea has cut as the cliff went back: at Dover about 200 m wide, running
//! below low tide; at Beachy Head and Hope Gap 250 to 350 m at 1 in 60 (GCR28, Hurst et al. 2016,
//! `docs/chalk-coast-figures.md` section 5). So the bed off such a shore falls at the kind's `platform` slope from
//! the shore down to the sea's deepest. Where shores with a platform and shores without one are both near, the
//! two beds are mixed by how much farther each is than the nearest (`ACROSS`), so the bed has no step where the
//! nearest shore changes from one to the other.
//!
//! What it reads: the sea's shores, in two indexes of wide buckets of its own (which the prints note), no farther
//! than the sea's bed reaches and `ACROSS` past it, under `REACH`.

use crate::kinds::{rules, Bed, Role, TileKind};
use crate::layout::chains::Chain;
use crate::layout::index::{segments_of, Segment, SegmentIndex};
use crate::point::Point;

/// How much farther than the nearest shore another shore may be and still count towards which bed the sea has,
/// in metres. The bed's reach (175 m) and this stay under what the prints answer for (`prints::REACH`, 192 m).
const ACROSS: f64 = 15.0;

/// The side of a bucket of the indexes, in metres: they are asked for the nearest from as far as the bed reaches.
const BUCKET: f64 = 32.0;

/// The kind of ground `kind` is's platform slope, metres down for each metre from the shore, if it has one.
fn slope_of(kind: TileKind) -> Option<f64> {
    match rules(kind).role {
        Role::Ground(land) => land.cliff.and_then(|cliff| cliff.platform),
        Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
    }
}

/// The shores of the sea of a map with a platform: those of a kind with one, with its slope, and all the others.
#[derive(Debug)]
pub(super) struct Platforms {
    /// The shores with a platform; a segment's owner is its chain.
    platform: SegmentIndex,
    /// The other shores of the sea that land lies across; a segment's owner is its chain.
    other: SegmentIndex,
    /// Each chain's platform slope, where it has one.
    slopes: Vec<Option<f64>>,
}

impl Platforms {
    /// The platforms of a map of `chains` inside `bounds`, or `None` when no shore of the sea has one.
    pub(super) fn new(chains: &[Chain], bounds: (Point, Point)) -> Option<Platforms> {
        let sea = |kind: TileKind| matches!(rules(kind).role, Role::OpenWater(bed) if bed.sea);
        let open = |kind: TileKind| matches!(rules(kind).role, Role::OpenWater(_));
        let slopes: Vec<Option<f64>> = chains
            .iter()
            .map(|chain| {
                let (first, second) = chain.grounds;
                if sea(first) {
                    slope_of(second)
                } else if sea(second) {
                    slope_of(first)
                } else {
                    None
                }
            })
            .collect();
        if slopes.iter().all(Option::is_none) {
            return None;
        }
        let (mut platform, mut other): (Vec<Segment>, Vec<Segment>) = (Vec::new(), Vec::new());
        for (owner, chain) in chains.iter().enumerate() {
            let (first, second) = chain.grounds;
            let land_shore = (sea(first) && !open(second)) || (sea(second) && !open(first));
            if !land_shore {
                continue;
            }
            let segments = segments_of(&chain.line, chain.closed, owner);
            if slopes[owner].is_some() {
                platform.extend(segments);
            } else {
                other.extend(segments);
            }
        }
        Some(Platforms {
            platform: SegmentIndex::with_buckets(bounds, platform, BUCKET),
            other: SegmentIndex::with_buckets(bounds, other, BUCKET),
            slopes,
        })
    }

    /// The two indexes, for the prints.
    pub(super) fn indexes(&self) -> [&SegmentIndex; 2] {
        [&self.platform, &self.other]
    }

    /// How deep the sea `bed` is at `point`, `from_shore` metres from the nearest shore, where the bed the sea would
    /// have there without a platform is `depth`: the platform's depth where the nearest shores have one, mixed
    /// with `depth` where both kinds of shore are near.
    pub(super) fn depth(&self, point: Point, bed: Bed, from_shore: f64, depth: f64) -> f64 {
        // farther than this the bed is as deep as it gets whatever the shore
        if from_shore >= bed.reach() {
            return depth;
        }
        let cap = from_shore + ACROSS;
        let mut slope = None;
        let to_platform = self.platform.nearest(point, cap, |_| true);
        if to_platform >= cap {
            return depth;
        }
        self.platform.within(point, to_platform, |segment| {
            if segment.distance(point) <= to_platform {
                slope = slope.or(self.slopes[segment.owner]);
            }
        });
        let Some(slope) = slope else {
            return depth;
        };
        let to_other = self.other.nearest(point, cap, |_| true);
        let weight = |distance: f64| {
            (1.0 - (distance - from_shore).max(0.0) / ACROSS)
                .max(0.0)
                .powi(2)
        };
        let (on_platform, on_other) = (weight(to_platform), weight(to_other));
        let share = on_platform / (on_platform + on_other);
        let platform = (slope * from_shore).min(bed.deepest);
        depth + share * (platform - depth)
    }
}
