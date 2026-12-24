//! Downs: what a kind that stands as downs (chalk and slate, `Land::downs`) does inland.
//!
//! Plain, it is its level and its slow wander: chalk's 16 m and a few metres over a long wavelength. Raised, it is
//! a down: each raised tile stands `rise_per_ring` metres over the level for each ring of raised tiles between
//! it and the edge of its raised area, at most `highest` (`layout/lifts.rs`), laid on with the hills' own
//! kernel and mean (`Hills::down`), so chalk's 12 m a ring over the 25.5 to 29.4 m from one ring of hexes to the next
//! is a slope of 0.41 to 0.47 between two tile centres, and a lone raised tile is a rise of 12 m and no
//! spike. The down is laid on the downs' own ground only: the land beside it is never lifted by it.
//!
//! So are the walls behind a sand beach (`back_wall.rs`). The sea's shore is left out of all of this: there the cliff cuts the down off at its full height (`cliff.rs`).
//!
//! Where it meets other land it comes down to it on its own ground, no steeper than `scarp_slope` (a scarp):
//! the height is capped by the other land's level plus `scarp_slope` times the distance to the border, and the
//! border stands at the other land's level (`land::edge_height`), so a pasture beside a down is not lifted, as
//! it would be by a border at the mean of a 16 m and a 0.5 m level, and its ditches stay at its level. The cap
//! is the slufter's edge's (`land::rounded_off`) with a rounded brow. It comes down to inland water the same
//! way, to the water's level of 0: a lake's shore, the edge of a stream or a ditch, a pond's outline. (Made
//! a hill's way, fading over `hills::WATER_FADE`, a plain down stood 16 m over a pond 2 m from its edge and a
//! raised one 100 m over 12 m: walls of 80 degrees, found by the step test once chalk was on the random maps.)
//! Where the down is higher than the scarp there, the cap is what stands, and a down of 100 m comes down
//! over some 250 m: further than anything else of the surface reaches (`prints::REACH`), so what it comes
//! down to has indexes of its own (`Scarps`) and is noted over all of that (`prints.rs`).

use crate::kinds::{rules, Downs, LineFamily, Role, TileKind};
use crate::layout::chains::Chain;
use crate::layout::index::{segments_of, Segment, SegmentIndex};
use crate::layout::lines::Line;
use crate::layout::regions::Region;
use crate::point::{smooth_min, Point};

use super::back_wall::BackWalls;
use super::{prints, Pond, Surface};

/// Over how many metres of height the brow of a scarp is rounded, where it meets the down: by eye, a rounding
/// of about 10 m across at 1 in 2.5.
pub(super) const SCARP_BROW: f64 = 4.0;

/// The height of the ground `ground`, which stands as `downs`, at `point`, from `base`: its level with its
/// wander and the pull of the borders that pull it, the down with the dry valleys cut into it (`cuts.rs`).
pub(super) fn height(
    surface: &Surface,
    point: Point,
    ground: TileKind,
    downs: Downs,
    base: f64,
) -> f64 {
    let down = surface.hills.down(point);
    let cut = surface
        .cuts
        .as_ref()
        .map_or(down, |cuts| cuts.cut(point, ground, down));
    scarped(surface, point, downs, base + cut)
}

/// The side of a bucket of the indexes of the scarps, in metres: a scarp is asked for from up to about 270 m,
/// and a map has few of them.
const SCARP_BUCKET: f64 = 64.0;

/// Where a down comes down: the borders of a down with other land, and the edges of inland water, each in an
/// index of wide buckets of its own.
#[derive(Debug)]
pub(super) struct Scarps {
    /// How far from what it comes down to a down may stand under its scarp, in metres (`scarp_reach`).
    reach: f64,
    /// The chains where a down meets other land (`is_scarp`); a segment's owner is its chain.
    land: Option<SegmentIndex>,
    /// The shores of lakes, the centre lines of water lines and the outlines of ponds; a segment's owner is
    /// an index into `halves`.
    water: Option<SegmentIndex>,
    /// How far the water's edge is from each owner's segments: a water line's half width, 0 for the others.
    halves: Vec<f64>,
    /// The widest of `halves`.
    widest_half: f64,
}

impl Scarps {
    /// The scarps of a map of `regions`, or `None` when no ground of it stands as downs.
    pub(super) fn new(
        regions: &[Region],
        chains: &[Chain],
        lines: &[Line],
        ponds: &[Pond],
        walls: Option<&BackWalls>,
        bounds: (Point, Point),
    ) -> Option<Scarps> {
        let reach = regions
            .iter()
            .filter_map(|region| match rules(region.ground).role {
                Role::Ground(land) => land
                    .downs
                    .map(|downs| scarp_reach(downs, land.level, land.roughness)),
                Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
            })
            .reduce(f64::max)?;
        let land: Vec<Segment> = chains
            .iter()
            .enumerate()
            .filter(|(_, chain)| is_scarp(chain.grounds.0, chain.grounds.1))
            .flat_map(|(owner, chain)| segments_of(&chain.line, chain.closed, owner))
            // a wall behind a beach is a cliff and no scarp (`back_wall.rs`)
            .filter(|segment| !walls.is_some_and(|walls| walls.holds(segment)))
            .collect();
        let (mut water, mut halves) = (Vec::new(), Vec::new());
        let inland =
            |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(bed) if !bed.sea);
        for chain in chains
            .iter()
            .filter(|chain| inland(chain.grounds.0) != inland(chain.grounds.1))
        {
            water.extend(segments_of(&chain.line, chain.closed, halves.len()));
            halves.push(0.0);
        }
        for line in lines {
            if let LineFamily::Water(_) = line.family {
                water.extend(segments_of(&line.points, line.closed, halves.len()));
                halves.push(line.width / 2.0);
            }
        }
        for pond in ponds {
            water.extend(segments_of(&pond.outline, true, halves.len()));
            halves.push(0.0);
        }
        let indexed = |segments: Vec<Segment>| {
            (!segments.is_empty())
                .then(|| SegmentIndex::with_buckets(bounds, segments, SCARP_BUCKET))
        };
        Some(Scarps {
            reach,
            land: indexed(land),
            water: indexed(water),
            widest_half: halves.iter().copied().fold(0.0, f64::max),
            halves,
        })
    }

    /// Each segment a down comes down to, as the box it may hold a down under its scarp in and what it is made
    /// of: a border with other land as what kind of chain it is (`chain_makes`), and where it is to the bit.
    pub(super) fn each_noted(&self, chain_makes: &[u64], mut note: impl FnMut(Point, Point, u64)) {
        let around = Point::new(self.reach, self.reach);
        let mut each = |segment: &Segment, made: u64| {
            let low = Point::new(
                segment.start.x.min(segment.end.x),
                segment.start.y.min(segment.end.y),
            );
            let high = Point::new(
                segment.start.x.max(segment.end.x),
                segment.start.y.max(segment.end.y),
            );
            note(low - around, high + around, made);
        };
        for segment in self.land.iter().flat_map(SegmentIndex::segments) {
            each(
                segment,
                prints::text(&(chain_makes[segment.owner], segment.start, segment.end)),
            );
        }
        for segment in self.water.iter().flat_map(SegmentIndex::segments) {
            each(
                segment,
                prints::text(&(self.halves[segment.owner], segment.start, segment.end)),
            );
        }
    }

    /// How far `point` is from the edge of the nearest inland water, or `cap` if none is nearer.
    fn distance_to_water(&self, point: Point, cap: f64) -> f64 {
        let Some(water) = self.water.as_ref() else {
            return cap;
        };
        // the nearest centre line is no more than the widest half farther than the nearest edge
        let nearest = water.nearest(point, cap + self.widest_half, |_| true);
        if nearest >= cap + self.widest_half {
            return cap;
        }
        let mut from_edge = cap;
        water.within(point, nearest + self.widest_half, |segment| {
            from_edge =
                from_edge.min((segment.distance(point) - self.halves[segment.owner]).max(0.0));
        });
        from_edge
    }
}

/// Whether a border between a ground of `first` and one of `second` is where a down comes down to other land.
pub(super) fn is_scarp(first: TileKind, second: TileKind) -> bool {
    let downs = |kind: TileKind| match rules(kind).role {
        Role::Ground(land) => Some(land.downs.is_some()),
        Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
    };
    matches!(
        (downs(first), downs(second)),
        (Some(true), Some(false)) | (Some(false), Some(true))
    )
}

/// How far from a border with other land the ground of `ground`, standing as `downs` at a level `level` with
/// a wander of `roughness`, may be held under its scarp, in metres: past it the scarp stands over its highest.
pub(super) fn scarp_reach(downs: Downs, level: f64, roughness: f64) -> f64 {
    (level + roughness + downs.highest + SCARP_BROW) / downs.scarp_slope
}

/// `height`, no higher than the scarp up from the nearest border of downs with other land, the level of the
/// borders there (`edge`) plus `scarp_slope` times the distance to the nearest, or from the nearest inland
/// water, its level 0 plus `scarp_slope` times the distance to its edge. The border of any kind of downs and
/// not only of the kind at `point`, so that where two kinds of downs meet, both come down to the same land at
/// its level and the two can be blended (`land::DOWNS_BLENDED`).
fn scarped(surface: &Surface, point: Point, downs: Downs, height: f64) -> f64 {
    let Some(scarps) = surface.scarps.as_ref() else {
        return height;
    };
    let slope = downs.scarp_slope;
    // farther than this the scarp stands over the down and its brow, every border's level being over 0
    let reach = (height + SCARP_BROW) / slope;
    let water = slope * scarps.distance_to_water(point, reach);
    let mut scarp = water;
    if let Some(land) = scarps.land.as_ref() {
        // what level the other land across a chain has: every chain of the index is a border of downs with
        // other land (`is_scarp`)
        let level_across = |chain: usize| -> Option<f64> {
            let (first, second) = surface.chains.grounds[chain];
            [first, second]
                .into_iter()
                .find_map(|kind| match rules(kind).role {
                    Role::Ground(beside) if beside.downs.is_none() => Some(beside.level),
                    Role::Ground(_) | Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
                })
        };
        let distance = land.nearest(point, reach, |chain| level_across(chain).is_some());
        if distance < reach {
            let level = edge(land, point, distance, &level_across);
            // Near a border with other land the water's scarp is held up to the land's: on the border the
            // down is at the other land's level however near water is, as the other land is (where a heath,
            // a down and a lake meet, the down stood under the heath's level along their border, a step).
            let held_up = (level - slope * distance).max(0.0);
            scarp = (water + held_up).min(level + slope * distance);
        }
    }
    // The rounding is no wider than the down stands over the water, so it never takes the ground under the
    // scarp: on a border the scarp is that border's level and the down stands far over it (its level is 16 m
    // and its wander is calmed there), and it leaves the border at exactly that level.
    smooth_min(height, scarp, SCARP_BROW.min(height.max(0.0)))
}

/// How far past the nearest border with other land the others count towards the level a scarp rises from, in
/// metres: by eye, wide enough that the level does not turn sharply between two borders of different lands.
const EDGE_BLEND: f64 = 20.0;

/// The level a scarp rises from at `point`, `distance` metres from the nearest border with other land: the
/// mean of the levels of the borders no more than `EDGE_BLEND` farther, weighted so that one just inside
/// counts for nothing, and over a border only that border's (the blend narrows to the distance there). It is
/// exactly a border's level on that border, so the down meets each land at that land's own height, and it does
/// not jump where the nearest border changes. (The least of each border's level plus the slope times its
/// distance did: within a few metres of where a heath and a marsh meet a down, the marsh's scarp stood under
/// the heath's level on the heath's border, a step of 0.7 m.)
fn edge(
    scarps: &SegmentIndex,
    point: Point,
    distance: f64,
    level_across: &dyn Fn(usize) -> Option<f64>,
) -> f64 {
    let blend = EDGE_BLEND.min(distance).max(1e-9);
    // each border's own nearest distance, and its level
    let mut near: Vec<(usize, f64, f64)> = Vec::new();
    scarps.within(point, distance + blend, |segment| {
        let Some(level) = level_across(segment.owner) else {
            return;
        };
        let from = segment.distance(point);
        match near.iter_mut().find(|(owner, ..)| *owner == segment.owner) {
            Some((_, nearest, _)) => *nearest = nearest.min(from),
            None => near.push((segment.owner, from, level)),
        }
    });
    let (mut weighted, mut weights) = (0.0, 0.0);
    for (_, from, level) in near {
        let farther = from - distance;
        if farther < blend {
            let weight = (1.0 - farther / blend).powi(2);
            weighted += weight * level;
            weights += weight;
        }
    }
    weighted / weights
}
