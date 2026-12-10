//! The bed of open water: it falls away from the shore at a slope until it is
//! as deep as it gets. The shore is the nearest chain of the water's ground that
//! land lies across, not the rim of the map (the water runs on beyond the map), and
//! not where a lake meets the sea (a mouth): that is no shore, water runs on across
//! it, so the bed of a river does not rise to nothing where it comes to the sea.
//!
//! A lake and the sea have beds of their own (the lake is shallower and steeper), so
//! across a mouth the two are joined. Within `JOIN` metres of the border, on either
//! side, the depth is a mix of the two beds, each measured from the same shore of
//! land: the share of the other kind's bed is 1/2 on the border and falls to nothing
//! at `JOIN` metres along a smoothstep, which has no slope at either end. So the
//! depth has no step at the border, and no corner either (the share is the same
//! from both sides and does not change as the border is crossed), and from `JOIN`
//! metres out it is the pure bed of its own kind. A map with no mouth is read as it
//! always was, to the last bit.

use crate::kinds::{rules, Bed, Role, TileKind};
use crate::layout::index::{Segment, SegmentIndex};
use crate::point::{smoothstep, Point};

use super::Surface;

/// How far from the border of a mouth the two beds are mixed, in metres, on each side.
const JOIN: f64 = 30.0;

/// The side of a bucket of the land's shores, in metres: they are asked about from as far as a
/// bed's reach, 175 m for the sea's.
const SHORE_BUCKET: f64 = 32.0;

/// The two beds a mouth joins.
#[derive(Debug)]
pub(super) struct Mouth {
    pub(super) lake: Bed,
    pub(super) sea: Bed,
    /// How far from land the deeper of the two beds is as deep as it gets, in metres.
    pub(super) reach: f64,
    /// The shores land lies across, and the borders between a lake and the sea: every sample
    /// of open water asks how far each is. (Asked of the index of every chain, with its small
    /// buckets, a sample in the open sea looked through nearly two thousand buckets to learn
    /// that no land is within reach; it was half of what the heights of a big map took.)
    pub(super) land_shores: SegmentIndex,
    pub(super) borders: SegmentIndex,
}

impl Mouth {
    /// The beds of the one lake and the one sea there are, on a map inside `bounds` whose
    /// shores of land are `land_shores` and whose chains between two waters are `borders`.
    pub(super) fn of_the_kinds(
        bounds: (Point, Point),
        land_shores: Vec<Segment>,
        borders: Vec<Segment>,
    ) -> Mouth {
        let beds: Vec<Bed> = TileKind::ALL
            .into_iter()
            .filter_map(|kind| match rules(kind).role {
                Role::OpenWater(bed) => Some(bed),
                _ => None,
            })
            .collect();
        let lake = *beds.iter().find(|bed| !bed.sea).expect("a lake");
        let sea = *beds.iter().find(|bed| bed.sea).expect("a sea");
        let reach = lake.reach().max(sea.reach());
        Mouth {
            lake,
            sea,
            reach,
            land_shores: SegmentIndex::with_buckets(bounds, land_shores, SHORE_BUCKET),
            borders: SegmentIndex::new(bounds, borders),
        }
    }

    /// The bed of the other kind of water than `bed`.
    fn partner(&self, bed: Bed) -> Bed {
        if bed.sea {
            self.lake
        } else {
            self.sea
        }
    }

    /// How much of the other bed there is at `point`: 0 from `JOIN` metres of the border on, 1/2 on it.
    fn share_of_partner(&self, point: Point) -> f64 {
        let from_border = self.borders.nearest(point, JOIN, |_| true);
        if from_border >= JOIN {
            return 0.0;
        }
        0.5 * (1.0 - smoothstep(0.0, JOIN, from_border))
    }
}

/// How deep a bed `from_shore` metres from the shore is.
fn profile(bed: Bed, from_shore: f64) -> f64 {
    bed.depth_at(from_shore)
}

/// How deep the water is at `point`, in metres, where the ground is open water with the bed `bed`.
fn depth_of(surface: &Surface, point: Point, ground: TileKind, bed: Bed) -> f64 {
    let Some(mouth) = &surface.chains.mouth else {
        let from_shore = surface.distance_to_shore_of(point, ground, bed.reach());
        return profile(bed, from_shore);
    };
    // The shores of land, whichever kind of water they are the shores of.
    let from_land = mouth.land_shores.nearest(point, mouth.reach, |_| true);
    let share = mouth.share_of_partner(point);
    let own = profile(bed, from_land);
    if share == 0.0 {
        return own;
    }
    (1.0 - share) * own + share * profile(mouth.partner(bed), from_land)
}

pub(super) fn height(surface: &Surface, point: Point, ground: TileKind, bed: Bed) -> f64 {
    -depth_of(surface, point, ground, bed)
}

/// The depth of the deepest bed at `point`: `bed.deepest`, mixed with the other bed's across a mouth.
pub(super) fn deepest(surface: &Surface, point: Point, bed: Bed) -> f64 {
    let Some(mouth) = &surface.chains.mouth else {
        return bed.deepest;
    };
    let share = mouth.share_of_partner(point);
    (1.0 - share) * bed.deepest + share * mouth.partner(bed).deepest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_beds_are_the_lakes_and_the_seas_and_each_is_the_others_partner() {
        let bounds = (Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        let mouth = Mouth::of_the_kinds(bounds, Vec::new(), Vec::new());
        assert!(mouth.sea.sea && !mouth.lake.sea);
        assert_eq!(mouth.partner(mouth.lake).deepest, mouth.sea.deepest);
        assert_eq!(mouth.partner(mouth.sea).deepest, mouth.lake.deepest);
        assert_eq!(mouth.reach, mouth.sea.reach());
    }

    #[test]
    fn the_lakes_bed_has_one_slope_to_its_deepest_and_the_seas_has_two() {
        let bounds = (Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        let mouth = Mouth::of_the_kinds(bounds, Vec::new(), Vec::new());
        let (lake, sea) = (mouth.lake, mouth.sea);
        assert_eq!(lake.depth_at(0.0), 0.0);
        assert!((lake.depth_at(5.0) - 5.0 * lake.slope).abs() < 1e-12);
        assert_eq!(lake.depth_at(1000.0), lake.deepest);
        assert_eq!(lake.reach(), lake.deepest / lake.slope);
        // 1 in 50 to 1.5 m, 75 m out, then 1 in 100 to 2.5 m, 175 m out.
        assert!((sea.depth_at(10.0) - 0.2).abs() < 1e-12);
        assert!((sea.depth_at(50.0) - 1.0).abs() < 1e-12);
        assert!((sea.depth_at(75.0) - 1.5).abs() < 1e-12);
        assert!((sea.depth_at(100.0) - 1.75).abs() < 1e-12);
        assert!((sea.depth_at(150.0) - 2.25).abs() < 1e-12);
        assert_eq!(sea.depth_at(200.0), 2.5);
        assert!((sea.reach() - 175.0).abs() < 1e-12);
    }
}
