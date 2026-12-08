//! Which ground a point is on, from the rings of the regions.
//!
//! A ring has its region on the left. Cast a ray east from the point: the
//! nearest edge it crosses decides. If that edge runs north the point is on
//! its left, so in its region; if it runs south the point is on the right of
//! it, and the point is in the region on the other side, whose ring has the
//! same edge running north at the same place, so that one is found instead.
//! Only a rim edge has no twin, and an edge that runs south on its own means
//! the point is outside the map. Each edge is stored from its lower end to its
//! upper end whichever way it runs, so that the two twins give the same
//! crossing to the last bit and the tie is exact.
//!
//! The edges are kept in rows a metre high, so a question looks at the few
//! edges that cross its row.

use crate::kinds::TileKind;
use crate::layout::regions::Region;
use crate::point::Point;

/// The height of a row of edges, in metres.
const ROW: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
struct Edge {
    low: Point,
    high: Point,
    ground: TileKind,
    /// Whether the ring runs from its low end to its high end: the region is to the west of it.
    north: bool,
}

#[derive(Debug)]
pub(super) struct Locator {
    /// Where the first row starts.
    bottom: f64,
    rows: Vec<Vec<Edge>>,
}

impl Locator {
    pub(super) fn new(regions: &[Region], bounds: (Point, Point)) -> Locator {
        let bottom = bounds.0.y.floor();
        let count = ((bounds.1.y - bottom) / ROW).ceil() as usize + 1;
        let mut rows = vec![Vec::new(); count];
        for region in regions {
            for ring in &region.rings {
                for (index, from) in ring.iter().enumerate() {
                    let to = ring[(index + 1) % ring.len()];
                    if to.y == from.y {
                        continue;
                    }
                    let north = to.y > from.y;
                    let (low, high) = if north { (*from, to) } else { (to, *from) };
                    let edge = Edge {
                        low,
                        high,
                        ground: region.ground,
                        north,
                    };
                    let first = (((low.y - bottom) / ROW).floor().max(0.0) as usize).min(count - 1);
                    let last = (((high.y - bottom) / ROW).floor().max(0.0) as usize).min(count - 1);
                    for row in &mut rows[first..=last] {
                        row.push(edge);
                    }
                }
            }
        }
        Locator { bottom, rows }
    }

    /// The ground `point` is on, or `None` outside the map.
    pub(super) fn ground(&self, point: Point) -> Option<TileKind> {
        let row = ((point.y - self.bottom) / ROW).floor();
        if row < 0.0 {
            return None;
        }
        let edges = self.rows.get(row as usize)?;
        // The nearest crossing to the east, and whether it is of an edge that
        // runs north (which wins a tie) and in which region.
        let mut nearest: Option<(f64, bool, TileKind)> = None;
        for edge in edges {
            // Half open, so that a ray through a vertex crosses one edge of it.
            if !(edge.low.y <= point.y && point.y < edge.high.y) {
                continue;
            }
            let across = edge.low.x
                + (point.y - edge.low.y) / (edge.high.y - edge.low.y) * (edge.high.x - edge.low.x);
            if across < point.x {
                continue;
            }
            let better = match nearest {
                None => true,
                Some((best, north, _)) => across < best || (across == best && edge.north && !north),
            };
            if better {
                nearest = Some((across, edge.north, edge.ground));
            }
        }
        nearest.and_then(|(_, north, ground)| north.then_some(ground))
    }
}
