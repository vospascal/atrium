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
//! The edges are kept in cells a metre high and `COLUMN` wide. A question looks at the edges of
//! its own cell and then of the cells to the east, and stops at the first cell that holds the
//! nearest crossing found: an edge that crosses nearer is in that cell or one before it. (With the
//! edges of a whole row in one list, a question about a map of a hundred thousand tiles looked at
//! some five hundred edges, and the shading, which asks for every square metre, took 52 s.)

use crate::kinds::TileKind;
use crate::layout::index::SLACK;
use crate::layout::regions::Region;
use crate::point::Point;

/// The height of a row of cells, in metres.
const ROW: f64 = 1.0;
/// The width of a cell, in metres.
const COLUMN: f64 = 32.0;

#[derive(Clone, Copy, Debug)]
struct Edge {
    low: Point,
    high: Point,
    ground: TileKind,
    /// Which region's ring it is of, its place in the regions.
    region: u32,
    /// Whether the ring runs from its low end to its high end: the region is to the west of it.
    north: bool,
}

impl Edge {
    /// Where a ray east at the height of `point` crosses the edge, if it does at or east of it.
    fn crossing(&self, point: Point) -> Option<f64> {
        // Half open, so that a ray through a vertex crosses one edge of it.
        if !(self.low.y <= point.y && point.y < self.high.y) {
            return None;
        }
        let across = self.low.x
            + (point.y - self.low.y) / (self.high.y - self.low.y) * (self.high.x - self.low.x);
        (across >= point.x).then_some(across)
    }
}

#[derive(Debug)]
pub(super) struct Locator {
    /// Where the first row starts, and the first column.
    bottom: f64,
    left: f64,
    rows: usize,
    columns: usize,
    /// Every edge, in the order of the regions, their rings and the rings' points.
    edges: Vec<Edge>,
    /// The numbers of the edges of each cell, in order, cell after cell and row after row, and
    /// where each cell's begin: a place more than there are cells, so a cell's end at the next.
    held: Vec<u32>,
    starts: Vec<u32>,
}

impl Locator {
    pub(super) fn new(regions: &[Region], bounds: (Point, Point)) -> Locator {
        let bottom = bounds.0.y.floor();
        let left = bounds.0.x.floor();
        let mut locator = Locator {
            bottom,
            left,
            rows: ((bounds.1.y - bottom) / ROW).ceil() as usize + 1,
            columns: ((bounds.1.x - left) / COLUMN).ceil() as usize + 1,
            edges: Vec::new(),
            held: Vec::new(),
            starts: Vec::new(),
        };
        for (number, region) in regions.iter().enumerate() {
            for ring in &region.rings {
                for (index, from) in ring.iter().enumerate() {
                    let to = ring[(index + 1) % ring.len()];
                    if to.y == from.y {
                        continue;
                    }
                    let north = to.y > from.y;
                    let (low, high) = if north { (*from, to) } else { (to, *from) };
                    locator.edges.push(Edge {
                        low,
                        high,
                        ground: region.ground,
                        region: number as u32,
                        north,
                    });
                }
            }
        }
        // How many edges each cell holds, then where each cell's begin, then the edges themselves.
        let mut counts = vec![0u32; locator.rows * locator.columns];
        for edge in &locator.edges {
            for cell in locator.cells_of(edge) {
                counts[cell] += 1;
            }
        }
        let mut starts = Vec::with_capacity(counts.len() + 1);
        let mut total = 0u32;
        for count in &counts {
            starts.push(total);
            total += count;
        }
        starts.push(total);
        let mut held = vec![0u32; total as usize];
        let mut filled = starts.clone();
        for (number, edge) in locator.edges.iter().enumerate() {
            for cell in locator.cells_of(edge) {
                held[filled[cell] as usize] = number as u32;
                filled[cell] += 1;
            }
        }
        locator.held = held;
        locator.starts = starts;
        locator
    }

    /// Every edge, in the order they are held, as its low end, its high end, the ground of its
    /// region, the region (its place in the regions) and whether the region is to the west of it.
    pub(super) fn each_edge(&self, mut visit: impl FnMut(Point, Point, TileKind, usize, bool)) {
        for edge in &self.edges {
            visit(
                edge.low,
                edge.high,
                edge.ground,
                edge.region as usize,
                edge.north,
            );
        }
    }

    /// The row a height is in, the nearest one if it is off the grid.
    fn row_of(&self, y: f64) -> usize {
        (((y - self.bottom) / ROW).floor().max(0.0) as usize).min(self.rows - 1)
    }

    /// The column an east is in, the nearest one if it is off the grid.
    fn column_of(&self, x: f64) -> usize {
        (((x - self.left) / COLUMN).floor().max(0.0) as usize).min(self.columns - 1)
    }

    /// The cells an edge is kept in: every row it reaches, and in each every column from its
    /// west end to its east end. A crossing is worked out with rounding, so it may fall a hair
    /// outside the ends; `SLACK` is far more than that.
    fn cells_of(&self, edge: &Edge) -> impl Iterator<Item = usize> {
        let rows = self.row_of(edge.low.y)..=self.row_of(edge.high.y);
        let first = self.column_of(edge.low.x.min(edge.high.x) - SLACK);
        let last = self.column_of(edge.low.x.max(edge.high.x) + SLACK);
        let columns = self.columns;
        rows.flat_map(move |row| (first..=last).map(move |column| row * columns + column))
    }

    /// The ground `point` is on, or `None` outside the map.
    pub(super) fn ground(&self, point: Point) -> Option<TileKind> {
        self.edge_of(point).map(|edge| edge.ground)
    }

    /// Which region `point` is in, its place in the regions, or `None` outside the map.
    pub(super) fn region(&self, point: Point) -> Option<usize> {
        self.edge_of(point).map(|edge| edge.region as usize)
    }

    /// The edge of the ring round the region `point` is in that a ray east from it crosses first, or
    /// `None` outside the map.
    fn edge_of(&self, point: Point) -> Option<&Edge> {
        let row = ((point.y - self.bottom) / ROW).floor();
        if row < 0.0 || row as usize >= self.rows {
            return None;
        }
        let row_start = row as usize * self.columns;
        let row_end = row_start + self.columns;
        // The nearest crossing to the east: where, whether it is of an edge that runs north
        // (which wins a tie, and then the first edge does) and which edge.
        let mut nearest: Option<(f64, bool, u32)> = None;
        let mut cell = row_start + self.column_of(point.x);
        loop {
            for number in &self.held[self.starts[cell] as usize..self.starts[cell + 1] as usize] {
                let edge = &self.edges[*number as usize];
                let Some(across) = edge.crossing(point) else {
                    continue;
                };
                let better = match nearest {
                    None => true,
                    Some((best, north, first)) => {
                        across < best
                            || (across == best
                                && ((edge.north && !north)
                                    || (edge.north == north && *number < first)))
                    }
                };
                if better {
                    nearest = Some((across, edge.north, *number));
                }
            }
            // An edge that crosses at or before the nearest found is in the cell of that crossing.
            if nearest.is_some_and(|(across, _, _)| row_start + self.column_of(across) <= cell) {
                break;
            }
            // On to the next cell of the row that holds an edge.
            let held_so_far = self.starts[cell + 1];
            let further = &self.starts[cell + 2..=row_end];
            let skipped = further.partition_point(|start| *start <= held_so_far);
            if skipped == further.len() {
                break;
            }
            cell += 1 + skipped;
        }
        nearest.and_then(|(_, north, number)| north.then(|| &self.edges[number as usize]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::laid_out;

    /// The ground at `point` as asking every edge of the map finds it: the nearest crossing to
    /// the east, a north edge before a south one where two cross at one place, the first of them.
    fn asking_every_edge(locator: &Locator, point: Point) -> Option<TileKind> {
        let row = ((point.y - locator.bottom) / ROW).floor();
        if row < 0.0 || row as usize >= locator.rows {
            return None;
        }
        let mut nearest: Option<(f64, bool, TileKind)> = None;
        for edge in &locator.edges {
            let Some(across) = edge.crossing(point) else {
                continue;
            };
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

    #[test]
    fn the_cells_say_what_asking_every_edge_says() {
        // Maps wider than a cell, with water, lines and holes, asked on a grid that is not the
        // cells' own, past every side of the map, and at the very points of the rings.
        for (text, seed) in [
            (
                "pa wo la la pa he\n pa wo la bo pa he\n me me st st me sa\n",
                3,
            ),
            (
                "la la la la la la la\n la pa pa wo wo la la\n la la la la la la la\n",
                5,
            ),
            ("wo\n", 1),
        ] {
            let layout = laid_out(text, seed);
            let locator = Locator::new(&layout.regions, layout.bounds);
            let (low, high) = layout.bounds;
            let mut on_the_map = 0;
            let mut ask = |point: Point| {
                let found = locator.ground(point);
                assert_eq!(found, asking_every_edge(&locator, point), "{point:?}");
                on_the_map += usize::from(found.is_some());
            };
            let mut y = low.y - 3.3;
            while y < high.y + 3.3 {
                let mut x = low.x - 40.7;
                while x < high.x + 40.7 {
                    ask(Point::new(x, y));
                    x += 1.9;
                }
                y += 0.7;
            }
            for point in layout
                .regions
                .iter()
                .flat_map(|region| region.rings.iter().flatten())
            {
                ask(*point);
                ask(Point::new(point.x - 0.25, point.y));
            }
            assert!(on_the_map > 500, "{on_the_map}");
        }
    }
}
