//! The bed of open water: it falls away from the shore at a slope until it is
//! as deep as it gets. The shore is the nearest chain of the water's ground that
//! land lies across, not the rim of the map (the water runs on beyond the map), and
//! not where a lake meets the sea (a mouth): that is no shore, water runs on across
//! it, so the bed of a river does not rise to nothing where it comes to the sea.
//!
//! A lake and the sea have beds of their own (the lake is shallower and steeper), so
//! across a mouth the two are joined. Near the border, on either side, the depth is a
//! mix of the two beds, each measured from the same shore of land: the share of the
//! other kind's bed is 1/2 on the border and falls to nothing along a smoothstep, which
//! has no slope at either end, at `JOIN` metres out to sea and `RIVER_JOIN` metres up the
//! river. So the depth has no step at the border, and no corner either (the share is a
//! half on both sides and does not change as the border is crossed), and from there on it
//! is the pure bed of its own kind. A map with no mouth is read as it always was, to the
//! last bit.

use crate::kinds::{rules, Bed, Role, TileKind};
use crate::layout::index::{Segment, SegmentIndex};
use crate::point::{smoothstep, Point};

use super::drainage::{Carved, STEEPEST_SIDE};
use super::scour::Scour;
use super::Surface;

/// How far from the border of a mouth the two beds are mixed out to sea, in metres.
const JOIN: f64 = 30.0;

/// How far up the river the sea's bed is mixed into the river's, in metres. A river's bed is steep
/// at its banks and then flat (1 in 5 to 1.5 m), just deeper than the tide's range, so mixed over 30 m
/// the line the water stood at at low tide was the join itself, straight across the river parallel to
/// the border (Pascal, 2026-12-13). The banks of a river's mouth run out into flats that widen to
/// the sea, and over 150 m the sea's gentle bed does that: at low water the river's edge runs from
/// about 65 m off its banks on the border to a few metres off them 150 m up. By eye; no more than
/// `TIDE_REACH`, so the flats are where the tide falls.
const RIVER_JOIN: f64 = 150.0;

/// How far up a river from the border of its mouth the tide reaches, in metres: its fall is all of
/// the sea's on the border and none from here on. A river's tide runs kilometres inland where nothing
/// holds it back; on a map a few hundred metres across this is by eye, long enough that the river's
/// mouth falls with the sea as a whole (Pascal, 2026-12-13: at low water the river stood at high
/// water's level up to a straight line across the mouth) and short enough that the river inland is a
/// river and not a flat.
pub(crate) const TIDE_REACH: f64 = 250.0;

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
    /// The river's bed as the water has shaped it up to now (`scour.rs`): `None` before the first
    /// round, while the lakes' flow is found on the bed as it was made.
    pub(super) scour: Option<Scour>,
    /// The channels the water carved over the sea's sand (`drainage.rs`), once the river's bed is
    /// shaped.
    pub(super) carved: Option<Carved>,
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
            scour: None,
            carved: None,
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

    /// How much of the tide's fall reaches `point` in open water whose bed is the sea's (`sea`) or a
    /// lake's: all of it in the sea and on the border, and up the river less the farther from the
    /// border, along a smoothstep, to none `TIDE_REACH` metres up.
    pub(super) fn tide_share(&self, point: Point, sea: bool) -> f64 {
        if sea {
            return 1.0;
        }
        tide_share_up(self.borders.nearest(point, TIDE_REACH, |_| true))
    }

    /// How much of the other bed there is at `point` in water of the sea's bed (`sea`) or the river's:
    /// 1/2 on the border, nothing from `JOIN` metres of it on at sea and from `RIVER_JOIN` up the river.
    pub(super) fn share_of_partner(&self, point: Point, sea: bool) -> f64 {
        let join = if sea { JOIN } else { RIVER_JOIN };
        let from_border = self.borders.nearest(point, join, |_| true);
        if from_border >= join {
            return 0.0;
        }
        0.5 * (1.0 - smoothstep(0.0, join, from_border))
    }
}

/// How much of the tide's fall reaches a river `from_border` metres up from its border with the sea
/// (`Mouth::tide_share`).
pub(super) fn tide_share_up(from_border: f64) -> f64 {
    1.0 - smoothstep(0.0, TIDE_REACH, from_border)
}

/// How deep a bed `from_shore` metres from the shore is.
fn profile(bed: Bed, from_shore: f64) -> f64 {
    bed.depth_at(from_shore)
}

/// How deep the bed `bed` is at `point`, `from_shore` metres from the shore: the sea's is a wave-cut platform off
/// the shores that have one (`platform.rs`).
fn profile_at(surface: &Surface, point: Point, bed: Bed, from_shore: f64) -> f64 {
    let depth = profile(bed, from_shore);
    match &surface.platforms {
        Some(platforms) if bed.sea => platforms.depth(point, bed, from_shore, depth),
        _ => depth,
    }
}

/// How deep the water is at `point`, in metres, where the ground is open water with the bed `bed`.
fn depth_of(surface: &Surface, point: Point, ground: TileKind, bed: Bed) -> f64 {
    // the sea's bed along a sandy beach has its bar and trough, and the muis through the bar
    // and the mounds of the landmarks that stand in the water on it
    let with_beach = |depth: f64, from_shore: f64| match &surface.beach {
        Some(beach) if bed.sea => {
            surface.with_the_mounds(point, beach.depth(point, depth, from_shore))
        }
        _ => depth,
    };
    // a sheltered creek's channel down its mud (`low_water.rs`), never deeper near land than the steepest sand
    // stands, as the river's channels below
    let with_creek = |depth: f64, from_land: f64| match &surface.low_water {
        Some(carved) => depth.max(carved.depth_at(point).min(STEEPEST_SIDE * from_land)),
        None => depth,
    };
    let Some(mouth) = &surface.chains.mouth else {
        let from_shore = surface.distance_to_shore_of(point, ground, bed.reach());
        return with_creek(
            with_beach(profile_at(surface, point, bed, from_shore), from_shore),
            from_shore,
        );
    };
    // The shores of land, whichever kind of water they are the shores of.
    let from_land = mouth.land_shores.nearest(point, mouth.reach, |_| true);
    let share = mouth.share_of_partner(point, bed.sea);
    let own = profile_at(surface, point, bed, from_land);
    let mixed = with_beach(
        if share == 0.0 {
            own
        } else {
            (1.0 - share) * own + share * profile(mouth.partner(bed), from_land)
        },
        from_land,
    );
    // the river's bed as the water shaped it, up the river as far as the tide reaches and on a few
    // metres across the border
    let shaped = mouth
        .scour
        .as_ref()
        .map_or(mixed, |scour| (mixed + scour.change_at(point)).max(0.0));
    let carved = mouth
        .carved
        .as_ref()
        .map_or(0.0, |carved| carved.depth_at(point));
    // never deeper near land than the steepest sand stands: the shore stays at the water's edge
    with_creek(
        shaped.max(carved).min(mixed.max(STEEPEST_SIDE * from_land)),
        from_land,
    )
}

pub(super) fn height(surface: &Surface, point: Point, ground: TileKind, bed: Bed) -> f64 {
    -depth_of(surface, point, ground, bed)
}

/// The depth of the deepest bed at `point`: `bed.deepest`, mixed with the other bed's across a mouth.
pub(super) fn deepest(surface: &Surface, point: Point, bed: Bed) -> f64 {
    let Some(mouth) = &surface.chains.mouth else {
        return bed.deepest;
    };
    let share = mouth.share_of_partner(point, bed.sea);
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
