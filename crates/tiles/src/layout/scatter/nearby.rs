//! What a pool, a tree or a clump of reeds keeps clear of, in grids of buckets: the paths, the
//! lines, the ponds and the regions. A place is asked about what is near it, and each answer is
//! the one that asking every line, pond and region of the map gives: a line is measured segment by
//! segment with the same arithmetic, and only what cannot be near is left out.
//!
//! (Asking every tree's place about every line and every pool made the scatter of a map of a
//! hundred thousand tiles take 74 s; a map of 780 does it in 55 ms either way.)

use crate::kinds::TileKind;
use crate::layout::index::{measured_segments, Discs, PathIndex, SegmentIndex, SLACK};
use crate::layout::lines::Line;
use crate::layout::regions::Region;
use crate::point::Point;

use super::World;

pub(super) struct Nearby<'a> {
    lines: &'a [Line],
    paths: PathIndex,
    /// The segments of every line, each owned by its line's place in `lines`.
    line_segments: SegmentIndex,
    widest_half: f64,
    /// The ponds, by their middles and radii.
    pub(super) ponds: Discs,
    pub(super) patches: Patches<'a>,
}

impl<'a> Nearby<'a> {
    pub(super) fn new(world: &'a World) -> Nearby<'a> {
        let line_segments = world
            .lines
            .iter()
            .enumerate()
            .flat_map(|(owner, line)| measured_segments(&line.points, line.closed, owner))
            .collect();
        Nearby {
            lines: world.lines,
            paths: PathIndex::new(
                world.bounds,
                world
                    .paths
                    .iter()
                    .map(|path| (path.line.as_slice(), path.width())),
            ),
            line_segments: SegmentIndex::new(world.bounds, line_segments),
            widest_half: world
                .lines
                .iter()
                .map(|line| line.width / 2.0)
                .fold(0.0, f64::max),
            ponds: Discs::new(
                world.bounds,
                world.ponds.iter().map(|pond| (pond.centre, pond.radius)),
            ),
            patches: Patches::new(world.regions),
        }
    }

    /// Whether a path comes within `reach` of `point`, `reach` itself included: `reach` is what
    /// is kept from the edge of a footpath, and a wider path's edge is nearer its line by the
    /// difference. A map with no path has none near.
    pub(super) fn path_within(&self, point: Point, reach: f64) -> bool {
        self.paths.reaches(point, reach)
    }

    /// Whether every path is at least `reach` from `point`, measured as `path_within` does. A map
    /// with no path is clear everywhere.
    pub(super) fn path_clear_by(&self, point: Point, reach: f64) -> bool {
        self.paths.clear_by(point, reach)
    }

    /// Calls `visit` with a line and the distance from `point` to one of its segments, for every
    /// segment that is within half the line's width and `extra` of the point, and for some that
    /// are farther. The nearest of a line's segments is how far the line is.
    pub(super) fn lines_near(&self, point: Point, extra: f64, mut visit: impl FnMut(&Line, f64)) {
        self.line_segments
            .within(point, self.widest_half + extra, |segment| {
                visit(&self.lines[segment.owner], segment.distance(point));
            });
    }
}

/// The height of a row of a region's edges, in metres.
const ROW: f64 = 4.0;

/// The regions, each with the box its rings fit in and its edges in rows `ROW` high. A point
/// outside a region's box is not in the region, and a point in the box is asked about the edges
/// of its own row: `Point::inside` counts the edges a ray to the east crosses, and only an edge
/// that reaches the point's height can be one. (The sea of a big map is one region whose box is
/// the whole map and whose ring has every shore in it; asked edge by edge for every place a pool
/// or a clump of reeds might be, it was most of what the pools and the reeds took.)
pub(super) struct Patches<'a> {
    regions: &'a [Region],
    patches: Vec<Patch>,
}

struct Patch {
    /// The lowest and the highest corner of the region's rings.
    low: Point,
    high: Point,
    /// The edges that reach each row, from the lowest: a ring's number and the number of the
    /// point the edge starts at.
    rows: Vec<Vec<(u32, u32)>>,
}

impl Patch {
    fn of(region: &Region) -> Patch {
        let mut low = Point::new(f64::INFINITY, f64::INFINITY);
        let mut high = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for point in region.rings.iter().flatten() {
            low = Point::new(low.x.min(point.x), low.y.min(point.y));
            high = Point::new(high.x.max(point.x), high.y.max(point.y));
        }
        let row_of = |y: f64| ((y - low.y) / ROW).floor() as usize;
        let count = if low.y <= high.y {
            row_of(high.y) + 1
        } else {
            0
        };
        let mut rows = vec![Vec::new(); count];
        for (ring_number, ring) in region.rings.iter().enumerate() {
            for (index, from) in ring.iter().enumerate() {
                let to = ring[(index + 1) % ring.len()];
                for row in &mut rows[row_of(from.y.min(to.y))..=row_of(from.y.max(to.y))] {
                    row.push((ring_number as u32, index as u32));
                }
            }
        }
        Patch { low, high, rows }
    }

    /// Whether `point` is inside the `region` this was made of: what `Point::inside` says of
    /// its rings.
    fn holds(&self, region: &Region, point: Point) -> bool {
        // Below the box or level with its top no edge is level with the point; east of the box
        // none is to the east; west of it the ray crosses each closed ring an even number of times.
        let level = self.low.y <= point.y && point.y < self.high.y;
        let beside = self.low.x - SLACK <= point.x && point.x <= self.high.x + SLACK;
        if !(level && beside) {
            return false;
        }
        let row = ((point.y - self.low.y) / ROW).floor() as usize;
        let mut crossings = 0;
        for (ring, index) in &self.rows[row] {
            let ring = &region.rings[*ring as usize];
            let from = ring[*index as usize];
            let to = ring[(*index as usize + 1) % ring.len()];
            if (from.y > point.y) != (to.y > point.y) {
                let across = from.x + (point.y - from.y) / (to.y - from.y) * (to.x - from.x);
                if across > point.x {
                    crossings += 1;
                }
            }
        }
        crossings % 2 == 1
    }
}

/// A region that holds a point, and whether it holds another.
pub(super) struct Held<'a> {
    pub(super) region: &'a Region,
    patch: &'a Patch,
}

impl Held<'_> {
    pub(super) fn holds(&self, point: Point) -> bool {
        self.patch.holds(self.region, point)
    }
}

impl<'a> Patches<'a> {
    fn new(regions: &'a [Region]) -> Patches<'a> {
        Patches {
            regions,
            patches: regions.iter().map(Patch::of).collect(),
        }
    }

    /// The regions of `ground` that `point` is inside, in their order: `holding` with the other
    /// grounds left out before their boxes are looked at.
    pub(super) fn holding_of(
        &self,
        ground: TileKind,
        point: Point,
    ) -> impl Iterator<Item = Held<'_>> + '_ {
        self.regions
            .iter()
            .zip(&self.patches)
            .filter(move |(region, patch)| region.ground == ground && patch.holds(region, point))
            .map(|(region, patch)| Held { region, patch })
    }

    /// The regions `point` is inside, in their order.
    pub(super) fn holding(&self, point: Point) -> impl Iterator<Item = Held<'_>> + '_ {
        self.regions
            .iter()
            .zip(&self.patches)
            .filter(move |(region, patch)| patch.holds(region, point))
            .map(|(region, patch)| Held { region, patch })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(low: f64, high: f64) -> Vec<Point> {
        vec![
            Point::new(low, low),
            Point::new(high, low),
            Point::new(high, high),
            Point::new(low, high),
        ]
    }

    #[test]
    fn the_regions_that_hold_a_point_are_the_ones_it_is_inside() {
        // A ring with a hole, and a second region in the hole: every place of a grid over and
        // round them, the sides and the corners among them, is asked both ways.
        let outer = square(0.0, 10.0);
        let hole: Vec<Point> = square(4.0, 6.0).into_iter().rev().collect();
        let regions = vec![
            Region {
                ground: TileKind::Meadow,
                sixth_count: 0,
                rings: vec![outer, hole],
            },
            Region {
                ground: TileKind::Wood,
                sixth_count: 0,
                rings: vec![square(4.0, 6.0)],
            },
        ];
        let patches = Patches::new(&regions);
        let mut inside_some = 0;
        for across in -4..=24 {
            for up in -4..=24 {
                let point = Point::new(f64::from(across) * 0.5, f64::from(up) * 0.5);
                let held: Vec<TileKind> = patches
                    .holding(point)
                    .map(|held| held.region.ground)
                    .collect();
                for held in patches.holding(point) {
                    assert!(held.holds(point));
                    assert_eq!(
                        held.holds(Point::new(point.x + 0.3, point.y + 0.2)),
                        Point::new(point.x + 0.3, point.y + 0.2).inside(&held.region.rings)
                    );
                }
                let asked_of_all: Vec<TileKind> = regions
                    .iter()
                    .filter(|region| point.inside(&region.rings))
                    .map(|region| region.ground)
                    .collect();
                assert_eq!(held, asked_of_all, "{point:?}");
                inside_some += held.len();
            }
        }
        assert!(inside_some > 300, "{inside_some}");
    }
}
