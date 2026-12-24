//! What a surface holds near each part of the map, as one number a cell: when a map is laid out
//! again after an edit, the heights are sampled again only where the numbers differ.
//!
//! The grid of the samples is cut into cells of `CELL` metres. Everything the surface answers
//! with is noted in each cell it lies in or within `ROUND` metres of, in the order the surface
//! holds it: the edges the ground is found from, the segments of the chains and of the lines
//! with what their chain or line is, the ponds, the ends of lines in open water, the hills and
//! the sandbanks. A cell's number is made of all of that, so it is the same in two surfaces
//! only when they hold the same things there in the same order.
//!
//! The height, the ground and the depth at a point are made of what lies within `REACH` of it
//! and of nothing else, so a point whose cell and every cell within `REACH` has the same number
//! as before has the same height, to the bit. A few things are asked of the whole map and not
//! of a place (the seed, the bounds the buckets are laid over, whether there is a mouth); they
//! are one number for the whole surface, and when that differs every cell does.
//!
//! Things that look wrong and are right:
//!
//! - A segment says which chain it is of as the place of that chain among the chains of the
//!   cell, by first appearance, and not as the chain's number or its whole line. The height of
//!   land weighs each chain near it once (`land::height`), so it matters which segments are of
//!   one chain, and nothing else about which chain it is does. The chain's number moves when a
//!   chain is added anywhere, and its whole line would make a change at one end of a ditch a
//!   change all along it.
//! - What is noted in a cell reaches `ROUND` past it. A search hands over every segment of the
//!   buckets it visits, also one that is too far to count, and the order it meets the chains
//!   in is the order of a sum; a bucket that reaches into a cell lies within `ROUND` of it.
//! - The ground at the middle of every cell is part of its number. The ground at a point is
//!   found by a ray to the nearest edge east of it, however far that is; what it finds is the
//!   kind of the region the point is in, and when a whole region far from any of its edges
//!   were to change kind, the middle of the cell changes with it.

use std::fmt::Debug;
use std::ops::Range;

use crate::layout::index::SegmentIndex;
use crate::point::Point;

use super::bed::Mouth;
use super::contours::Grid;
use super::drainage::STEEPEST_SIDE;
use super::scour;
use super::{ChainField, LineField, Surface};

/// The side of a cell, in samples of the grid, which are a metre apart.
pub(crate) const CELL: usize = 64;

/// How far from a point what the surface holds can change the height, the ground or the depth
/// there, in metres, and more. The farthest is the bed of the sea, which is as deep as it is
/// far from land, up to 175 m; then the foredune (the sea's shore within 75 m, and 6 m along
/// it), the swales (80 m) and the depth into a patch (40 m).
pub(crate) const REACH: f64 = 192.0;

/// How far round a cell what is noted in it lies, in metres: no less than the widest bucket of
/// an index (32 m), and more than how far the height of land looks for chains (14 m) with a
/// bucket (8 m) past that.
const ROUND: f64 = 32.0;

/// One number for each cell of the grid and one for the whole surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prints {
    whole: u64,
    columns: usize,
    rows: usize,
    cells: Vec<u64>,
}

impl Prints {
    /// The prints of a surface that holds nothing yet: what it has while it is put together.
    pub(super) fn none() -> Prints {
        Prints {
            whole: 0,
            columns: 0,
            rows: 0,
            cells: Vec::new(),
        }
    }

    /// The prints of `surface`, over the grid its heights are sampled on inside `bounds`.
    pub(super) fn of(surface: &Surface, bounds: (Point, Point)) -> Prints {
        // Named one by one, so that a thing the surface comes to hold has to be noted here.
        let Surface {
            locator,
            chains,
            water_lines,
            raised_lines,
            ponds,
            arrivals,
            hills,
            scarps,
            walls,
            cuts,
            feet,
            platforms,
            bars,
            beach,
            in_the_water,
            seed,
            // the current's, not the ground's: no height of the surface reads them
            current_tides: _,
            days_since_storm: _,
            tidal,
            low_water,
            prints: _,
            // which kinds have rock at their foot: it lies by the shores' segments, noted with their chains, no
            // farther than `REACH`
            reefs: _,
        } = surface;
        let ChainField {
            index,
            grounds,
            embankments,
            embankment_reach,
            borders_water,
            borders_the_sea,
            between_open_water,
            mouth,
            shore_index,
            pocket,
        } = chains;
        let grid = Grid::new(bounds);
        let mut noted = Noted::over(&grid);

        // whether a region is a salt marsh is of its whole shore (`tidal.rs`), so it is noted along all its edges
        // and at the middle of every cell
        let salt = |region: Option<usize>| region.is_some_and(|region| tidal.salt[region]);
        locator.each_edge(|low, high, ground, region, north| {
            let made = text(&(ground, north, salt(Some(region))));
            noted.segment(EDGE, made, low, high);
        });

        // a pocket beach's shore (`pocket.rs`) says so; every other chain is made as it was before there were any
        let chain_makes: Vec<u64> = (0..grounds.len())
            .map(|chain| {
                let made = text(&(
                    grounds[chain],
                    embankments[chain],
                    borders_water[chain],
                    borders_the_sea[chain],
                    between_open_water[chain],
                    tidal.sheltered_prints[chain],
                ));
                match pocket.as_ref().map(|shares| shares[chain]) {
                    Some(share) if share > 0.0 => mixed(made, text(&share)),
                    _ => made,
                }
            })
            .collect();
        noted.chains(index, &chain_makes);
        // The other indexes of the chains are asked for the nearest, or for what is near a foot:
        // which chain a segment is of matters there only as what kind of chain it is.
        if let Some(shores) = shore_index {
            noted.index(SHORE, shores, &chain_makes);
        }
        let mouth_made = mouth.as_ref().map(|mouth| {
            let Mouth {
                lake,
                sea,
                reach,
                land_shores,
                borders,
                scour,
                carved,
            } = mouth;
            noted.index(LAND_SHORE, land_shores, &chain_makes);
            noted.index(BETWEEN_WATERS, borders, &chain_makes);
            // the water shapes the river's bed from the whole mouth, so it may change far from an
            // edit: each cell it changed is noted over the cells it is read between
            if let Some(scour) = scour {
                let (grid, half) = (scour.grid, scour::CELL);
                for (index, change) in scour.change.iter().enumerate() {
                    if *change != 0.0 {
                        let centre = grid.centre(index);
                        let reach = Point::new(2.0 * half, 2.0 * half);
                        noted.note(centre - reach, centre + reach, SCOUR, text(change));
                    }
                }
            }
            // and carves its channels over the sea's sand: each stretch is noted over all it reaches
            for stretch in carved.iter().flat_map(|carved| &carved.stretches) {
                let (from, to) = (stretch.from, stretch.to);
                let reach = stretch.half + stretch.floor[0].max(stretch.floor[1]) / STEEPEST_SIDE;
                let low = Point::new(from.x.min(to.x) - reach, from.y.min(to.y) - reach);
                let high = Point::new(from.x.max(to.x) + reach, from.y.max(to.y) + reach);
                noted.note(low, high, CHANNEL, text(stretch));
            }
            text(&(lake, sea, reach))
        });

        // a sheltered creek's channel is run down its whole creek, so it may change far from an edit: each stretch is
        // noted over all it reaches
        for stretch in low_water.iter().flat_map(|carved| &carved.stretches) {
            let (from, to) = (stretch.from, stretch.to);
            let reach = stretch.half + stretch.floor[0].max(stretch.floor[1]) / STEEPEST_SIDE;
            let low = Point::new(from.x.min(to.x) - reach, from.y.min(to.y) - reach);
            let high = Point::new(from.x.max(to.x) + reach, from.y.max(to.y) + reach);
            noted.note(low, high, CREEK_CHANNEL, text(stretch));
        }

        let line_makes = noted.lines(WATER_LINE, water_lines);
        let ridge_makes = noted.lines(RAISED_LINE, raised_lines);

        for pond in ponds {
            let reach = Point::new(pond.reach, pond.reach);
            noted.note(pond.centre - reach, pond.centre + reach, POND, text(pond));
        }
        for arrival in arrivals {
            let (low, high) = box_of(&arrival.tail);
            noted.note(low, high, ARRIVAL, text(arrival));
        }
        hills.each(|hex, made| {
            let centre = hex.centre();
            noted.note(centre, centre, HILL, text(&made));
        });
        hills.each_down(|hex, amplitude| {
            let centre = hex.centre();
            noted.note(centre, centre, DOWN, text(&amplitude));
        });
        // slipped ground carries its ledges out over the ground beside it as far as the down is high (`ledges.rs`):
        // each tile is noted over all of that
        let carried = Point::new(super::ledges::reach(), super::ledges::reach());
        hills.each_slipped(|centre| {
            noted.note(centre - carried, centre + carried, SLIPPED, text(&centre))
        });
        // a down comes down to other land and to inland water under its scarp from farther than `REACH`: each
        // border and each edge of water it comes down to is noted over all of its reach
        if let Some(scarps) = scarps {
            scarps.each_noted(&chain_makes, |low, high, made| {
                noted.note(low, high, SCARP, made);
            });
        }
        // a wall behind a beach cuts the down as far as its face and slope run, and holds the foredune off the
        // sand in front of it (`back_wall.rs`)
        if let Some(walls) = walls {
            let around = Point::new(WALL_REACH, WALL_REACH);
            for segment in walls.segments() {
                let low = Point::new(
                    segment.start.x.min(segment.end.x),
                    segment.start.y.min(segment.end.y),
                );
                let high = Point::new(
                    segment.start.x.max(segment.end.x),
                    segment.start.y.max(segment.end.y),
                );
                noted.note(
                    low - around,
                    high + around,
                    WALL,
                    text(&(segment.start, segment.end)),
                );
            }
        }
        // a dry valley is cut into the down as far as its gentler side rises to the highest down: each valley is noted
        // over all of that
        if let Some(cuts) = cuts {
            cuts.each(|low, high, valley| noted.note(low, high, VALLEY, text(valley)));
        }
        // a cliff's foot is as wide as the shore's plan makes it, which is read from the grounds round the shore:
        // each segment of a foot with its widths is noted over all it reaches
        if let Some(feet) = feet {
            feet.each(|segment, widths, reach| {
                let around = Point::new(reach, reach);
                let low = Point::new(
                    segment.start.x.min(segment.end.x),
                    segment.start.y.min(segment.end.y),
                );
                let high = Point::new(
                    segment.start.x.max(segment.end.x),
                    segment.start.y.max(segment.end.y),
                );
                noted.note(
                    low - around,
                    high + around,
                    FOOT,
                    text(&(widths, segment.start, segment.end)),
                );
            });
        }
        // the sea's bed off a shore with a wave-cut platform is the platform's, mixed with the other shores' near them
        if let Some(platforms) = platforms {
            for index in platforms.indexes() {
                noted.index(PLATFORM, index, &chain_makes);
            }
        }
        for bar in bars {
            let (low, high) = bar.bounds();
            noted.note(low, high, BAR, text(bar));
        }
        // a beach's bar is read from the sea's shores and the mouths near it, and its muis are placed
        // along a whole shore, so each is noted over all it reaches
        if let Some(beach) = beach {
            let (shores, mouths, zwins, muis, plains, groynes, reach, state) = beach.parts();
            // how the bar and the muis stand (the days since a storm) shapes the bed all along the shores
            let beach_makes: Vec<u64> = chain_makes
                .iter()
                .map(|made| mixed(*made, text(&state)))
                .collect();
            noted.index(BEACH_SHORE, shores, &beach_makes);
            noted.index(BEACH_MOUTH, mouths, &chain_makes);
            // a zwin's channel winds from where it comes out to past the low-water line, the slufter behind it
            // is its whole marsh, and the land round it is rounded off down to it as far as `ZWIN_DUNES`
            for zwin in zwins {
                let dunes = Point::new(super::land::ZWIN_DUNES, super::land::ZWIN_DUNES);
                let (mut low, mut high) = (zwin.basin.0 - dunes, zwin.basin.1 + dunes);
                for point in zwin.course.iter().chain([&zwin.basin.0, &zwin.basin.1]) {
                    let around = if zwin.course.contains(point) {
                        reach
                    } else {
                        0.0
                    };
                    low = Point::new(low.x.min(point.x - around), low.y.min(point.y - around));
                    high = Point::new(high.x.max(point.x + around), high.y.max(point.y + around));
                }
                noted.note(low, high, MUI, text(zwin));
            }
            for mui in muis {
                let around = Point::new(reach, reach);
                noted.note(mui.at - around, mui.at + around, MUI, text(mui));
            }
            for plain in plains {
                let around = Point::new(reach + plain.half, reach + plain.half);
                noted.note(plain.at - around, plain.at + around, MUI, text(plain));
            }
            for groyne in groynes {
                let (low, high) = groyne.bounds();
                noted.note(low, high, MUI, text(groyne));
            }
        }
        // a landmark's mound is in the sea's bed as far as it rises over the deepest bed
        for landmark in in_the_water {
            if let Some(mound) = landmark.kind().mound() {
                let at = Point::new(landmark.east(), landmark.north());
                let around = Point::new(mound.reach(10.0), mound.reach(10.0));
                noted.note(
                    at - around,
                    at + around,
                    MOUND,
                    text(&(landmark.kind(), at)),
                );
            }
        }
        for row in 0..noted.rows {
            for column in 0..noted.columns {
                let middle = grid.point(
                    (column * CELL + CELL / 2).min(grid.columns - 1),
                    (row * CELL + CELL / 2).min(grid.rows - 1),
                );
                let cell = row * noted.columns + column;
                noted.cells[cell] = mixed(
                    mixed(noted.cells[cell], MIDDLE),
                    text(&(locator.ground(middle), salt(locator.region(middle)))),
                );
            }
        }

        let whole = text(&(
            seed,
            (bounds.0.x.to_bits(), bounds.0.y.to_bits()),
            (bounds.1.x.to_bits(), bounds.1.y.to_bits()),
            embankment_reach.to_bits(),
            shore_index.is_some(),
            mouth_made,
            (water_lines.widest_half.to_bits(), line_makes),
            (raised_lines.widest_half.to_bits(), ridge_makes),
        ));
        Prints {
            whole,
            columns: noted.columns,
            rows: noted.rows,
            cells: noted.cells,
        }
    }

    /// How many bytes the numbers hold.
    pub(super) fn held_bytes(&self) -> usize {
        std::mem::size_of_val(self.cells.as_slice())
    }

    /// How many cells there are across the grid and up it.
    pub(super) fn across(&self) -> (usize, usize) {
        (self.columns, self.rows)
    }

    /// Where this surface may answer otherwise than the surface of `before` did; `bounds` are
    /// the map's, which the grid of the samples is laid inside.
    pub(crate) fn changed_since(&self, before: &Prints, bounds: (Point, Point)) -> Changed {
        let grid = Grid::new(bounds);
        Changed::new(self.sampled_again(before), grid.point(0, 0), grid.columns)
    }

    /// For each cell, row after row, whether a point in it may have another height than it had
    /// under the surface of `before`: every cell within `REACH` of a cell whose number differs,
    /// and every cell there is when the two are not of the same grid or differ as a whole.
    pub(super) fn sampled_again(&self, before: &Prints) -> Vec<bool> {
        if (self.whole, self.columns, self.rows) != (before.whole, before.columns, before.rows) {
            return vec![true; self.cells.len()];
        }
        let reach = (REACH / CELL as f64).ceil() as usize;
        let mut again = vec![false; self.cells.len()];
        for row in 0..self.rows {
            for column in 0..self.columns {
                if self.cells[row * self.columns + column]
                    == before.cells[row * self.columns + column]
                {
                    continue;
                }
                for near_row in row.saturating_sub(reach)..(row + reach + 1).min(self.rows) {
                    for near_column in
                        column.saturating_sub(reach)..(column + reach + 1).min(self.columns)
                    {
                        again[near_row * self.columns + near_column] = true;
                    }
                }
            }
        }
        again
    }
}

/// Where a surface may answer otherwise than the surface of an earlier layout did, cell by cell
/// (`Prints::sampled_again`), asked by place. Outside those cells the height, the ground, the
/// depth, the distance to a shore and the water lines within `REACH` of a point are what they
/// were, to the bit, so anything made of those alone can be taken from what was made then: the
/// heights sampled (`Relief::take`), the shading's rows (`svg/shading.rs`), the drifts of plants
/// (`scatter/drifts.rs`). A step that is to be taken so must read nothing of the surface past
/// `REACH` of where it stands, and nothing that is not the surface's.
#[derive(Debug, Clone)]
pub(crate) struct Changed {
    /// For each cell, row after row, whether a point in it may differ.
    again: Vec<bool>,
    /// The corner the cells are counted from, in metres, and how many there are each way.
    left: f64,
    bottom: f64,
    columns: usize,
    rows: usize,
}

impl Changed {
    /// The cells `again`, of a grid of samples that starts at `origin` and is `columns` samples wide.
    pub(super) fn new(again: Vec<bool>, origin: Point, columns: usize) -> Changed {
        let across = columns.div_ceil(CELL);
        Changed {
            rows: if across == 0 { 0 } else { again.len() / across },
            again,
            left: origin.x,
            bottom: origin.y,
            columns: across,
        }
    }

    /// Nothing changed: the same surface, of a grid of `columns` by `rows` samples.
    pub(super) fn nowhere(origin: Point, columns: usize, rows: usize) -> Changed {
        let cells = columns.div_ceil(CELL) * rows.div_ceil(CELL);
        Changed::new(vec![false; cells], origin, columns)
    }

    /// For each cell, row after row, whether a point in it may differ.
    pub(super) fn cells(&self) -> &[bool] {
        &self.again
    }

    /// Whether the surface may differ at a point of the rows `rows` of the samples' grid, anywhere
    /// across the map.
    pub(super) fn in_rows(&self, rows: Range<usize>) -> bool {
        if self.columns == 0 {
            return true;
        }
        let cells = rows.start / CELL..rows.end.div_ceil(CELL).min(self.rows);
        self.again[cells.start * self.columns..cells.end * self.columns]
            .iter()
            .any(|again| *again)
    }

    /// Whether the surface may differ at a point of the box from `low` to `high`, in metres. What
    /// of the box is off the grid is asked of the cells at its side.
    pub(crate) fn in_box(&self, low: Point, high: Point) -> bool {
        if self.again.is_empty() {
            return true;
        }
        let cell = |at: f64, origin: f64, count: usize| {
            (((at - origin) / CELL as f64).floor().max(0.0) as usize).min(count - 1)
        };
        let across = cell(low.x, self.left, self.columns)..=cell(high.x, self.left, self.columns);
        (cell(low.y, self.bottom, self.rows)..=cell(high.y, self.bottom, self.rows)).any(|row| {
            self.again[row * self.columns + *across.start()..=row * self.columns + *across.end()]
                .iter()
                .any(|again| *again)
        })
    }
}

/// What tells the things of one kind from those of another in a cell's number.
const EDGE: u64 = 1;
const CHAIN: u64 = 2;
const SHORE: u64 = 3;
const LAND_SHORE: u64 = 4;
const BETWEEN_WATERS: u64 = 5;
const WATER_LINE: u64 = 6;
const RAISED_LINE: u64 = 7;
const POND: u64 = 8;
const ARRIVAL: u64 = 9;
const HILL: u64 = 10;
const BAR: u64 = 11;
const MIDDLE: u64 = 12;
const CHANNEL: u64 = 13;
const SCOUR: u64 = 14;
const BEACH_SHORE: u64 = 15;
const BEACH_MOUTH: u64 = 16;
const MUI: u64 = 17;
const MOUND: u64 = 18;
const DOWN: u64 = 19;
const SCARP: u64 = 20;
const CREEK_CHANNEL: u64 = 21;
const FOOT: u64 = 22;
const PLATFORM: u64 = 23;
const VALLEY: u64 = 24;
const SLIPPED: u64 = 25;
const WALL: u64 = 26;

/// How far a wall behind a beach reaches, in metres: a slate wall and its slope of head up to 100 m over the
/// sand, past the foredune it holds off (`back_wall.rs`).
const WALL_REACH: f64 = 120.0;

/// The numbers of the cells as they are being made.
struct Noted {
    left: f64,
    bottom: f64,
    columns: usize,
    rows: usize,
    cells: Vec<u64>,
}

impl Noted {
    fn over(grid: &Grid) -> Noted {
        let origin = grid.point(0, 0);
        let (columns, rows) = (grid.columns.div_ceil(CELL), grid.rows.div_ceil(CELL));
        Noted {
            left: origin.x,
            bottom: origin.y,
            columns,
            rows,
            cells: vec![0; columns * rows],
        }
    }

    /// The cells that a box from `low` to `high` lies in or within `ROUND` of, as their columns
    /// and their rows; what is off the grid is noted in the cells at its side.
    fn cells_of(&self, low: Point, high: Point) -> (Range<usize>, Range<usize>) {
        let along = |low: f64, high: f64, origin: f64, count: usize| {
            let cell =
                |at: f64| (((at - origin) / CELL as f64).floor().max(0.0) as usize).min(count - 1);
            cell(low - ROUND)..cell(high + ROUND) + 1
        };
        (
            along(low.x, high.x, self.left, self.columns),
            along(low.y, high.y, self.bottom, self.rows),
        )
    }

    /// Notes a thing of `kind` that is `made` so, in every cell its box is in or near.
    fn note(&mut self, low: Point, high: Point, kind: u64, made: u64) {
        if self.cells.is_empty() {
            return;
        }
        let (columns, rows) = self.cells_of(low, high);
        for row in rows {
            for column in columns.clone() {
                let cell = &mut self.cells[row * self.columns + column];
                *cell = mixed(mixed(*cell, kind), made);
            }
        }
    }

    /// Notes a segment of `kind` from `start` to `end`, of something that is `made` so.
    fn segment(&mut self, kind: u64, made: u64, start: Point, end: Point) {
        let low = Point::new(start.x.min(end.x), start.y.min(end.y));
        let high = Point::new(start.x.max(end.x), start.y.max(end.y));
        self.note(low, high, kind, mixed(made, bits_of(start, end)));
    }

    /// Notes every segment of `index` with what its owner is, from `makes`.
    fn index(&mut self, kind: u64, index: &SegmentIndex, makes: &[u64]) {
        for segment in index.segments() {
            self.segment(kind, makes[segment.owner], segment.start, segment.end);
        }
    }

    /// Notes every segment of the lines of `lines`, and gives the distinct makes of line there
    /// are: how far the lines reach from a point is the farthest of those.
    fn lines<Section: Debug>(&mut self, kind: u64, lines: &LineField<Section>) -> Vec<u64> {
        let LineField {
            index,
            sections,
            widest_half: _,
            distinct,
        } = lines;
        let makes: Vec<u64> = sections.iter().map(text).collect();
        self.index(kind, index, &makes);
        distinct.iter().map(text).collect()
    }

    /// Notes every segment of the chains with what its chain is and which of the cell's chains
    /// it is of: the first chain a cell has a segment of is its chain 0, the next 1.
    fn chains(&mut self, index: &SegmentIndex, makes: &[u64]) {
        if self.cells.is_empty() {
            return;
        }
        let segments = index.segments();
        let mut held: Vec<Vec<u32>> = vec![Vec::new(); self.cells.len()];
        for (number, segment) in segments.iter().enumerate() {
            let low = Point::new(
                segment.start.x.min(segment.end.x),
                segment.start.y.min(segment.end.y),
            );
            let high = Point::new(
                segment.start.x.max(segment.end.x),
                segment.start.y.max(segment.end.y),
            );
            let (columns, rows) = self.cells_of(low, high);
            for row in rows {
                for column in columns.clone() {
                    held[row * self.columns + column].push(number as u32);
                }
            }
        }
        let mut owners: Vec<usize> = Vec::new();
        for (cell, numbers) in self.cells.iter_mut().zip(&held) {
            owners.clear();
            for number in numbers {
                let segment = &segments[*number as usize];
                let place = owners
                    .iter()
                    .position(|owner| *owner == segment.owner)
                    .unwrap_or_else(|| {
                        owners.push(segment.owner);
                        owners.len() - 1
                    });
                let made = mixed(makes[segment.owner], place as u64);
                *cell = mixed(
                    mixed(*cell, CHAIN),
                    mixed(made, bits_of(segment.start, segment.end)),
                );
            }
        }
    }
}

/// The lowest and the highest corner of the box round `points`.
fn box_of(points: &[Point]) -> (Point, Point) {
    points.iter().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(low, high), point| {
            (
                Point::new(low.x.min(point.x), low.y.min(point.y)),
                Point::new(high.x.max(point.x), high.y.max(point.y)),
            )
        },
    )
}

/// `value` taken into `print`: the order things are taken in is part of the number.
fn mixed(print: u64, value: u64) -> u64 {
    (print.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95)
}

/// Two points as one number, to the bit.
fn bits_of(start: Point, end: Point) -> u64 {
    [start.x, start.y, end.x, end.y]
        .into_iter()
        .fold(0, |print, value| mixed(print, value.to_bits()))
}

/// What `value` is, as one number: of what it prints as, which names every part of it and tells
/// two numbers apart when their bits differ.
pub(super) fn text(value: &impl Debug) -> u64 {
    format!("{value:?}")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |print, byte| {
            (print ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prints(whole: u64, columns: usize, rows: usize, differing: &[usize]) -> Prints {
        let mut cells = vec![7; columns * rows];
        for cell in differing {
            cells[*cell] = 8;
        }
        Prints {
            whole,
            columns,
            rows,
            cells,
        }
    }

    #[test]
    fn a_cell_is_sampled_again_when_one_within_reach_differs_and_all_are_when_the_whole_does() {
        let before = prints(1, 12, 9, &[]);
        assert!(before.sampled_again(&before).iter().all(|again| !again));
        // The cell at column 5, row 4 differs: every cell within three of it, and no other.
        let after = prints(1, 12, 9, &[4 * 12 + 5]);
        let again = after.sampled_again(&before);
        for row in 0..9usize {
            for column in 0..12usize {
                let near = row.abs_diff(4) <= 3 && column.abs_diff(5) <= 3;
                assert_eq!(again[row * 12 + column], near, "column {column}, row {row}");
            }
        }
        assert_eq!((REACH / CELL as f64).ceil() as usize, 3);
        // A cell in a corner: what is within reach of it stops at the sides.
        let corner = prints(1, 12, 9, &[0]).sampled_again(&before);
        assert_eq!(corner.iter().filter(|again| **again).count(), 16);
        // Another seed, another grid: everything.
        assert!(prints(2, 12, 9, &[])
            .sampled_again(&before)
            .iter()
            .all(|again| *again));
        assert!(prints(1, 9, 12, &[])
            .sampled_again(&before)
            .iter()
            .all(|again| *again));
    }

    #[test]
    fn what_is_noted_lies_in_its_cell_and_within_the_round_of_it_and_the_order_counts() {
        let grid = Grid::new((Point::new(0.0, 0.0), Point::new(300.0, 200.0)));
        let noted = |things: &[(Point, u64)]| {
            let mut noted = Noted::over(&grid);
            for (point, made) in things {
                noted.note(*point, *point, POND, *made);
            }
            noted.cells
        };
        let empty = noted(&[]);
        assert_eq!(empty.len(), 5 * 4);
        let changed = |cells: &[u64]| -> Vec<usize> {
            (0..cells.len())
                .filter(|cell| cells[*cell] != empty[*cell])
                .collect()
        };
        // A cell is 64 m and the round of it 32 m, so a point is noted in the cell it is in and
        // in the nearer neighbour each way: 16 m from the low sides of the cell at column 1,
        // row 1, that is the four cells down to column 0, row 0.
        assert_eq!(
            changed(&noted(&[(Point::new(80.0, 80.0), 3)])),
            vec![0, 1, 5, 5 + 1]
        );
        // 10 m from the high sides of the same cell: the four up to column 2, row 2.
        assert_eq!(
            changed(&noted(&[(Point::new(118.0, 118.0), 3)])),
            vec![5 + 1, 5 + 2, 10 + 1, 10 + 2]
        );
        // Off the grid: the cells at its side.
        assert_eq!(changed(&noted(&[(Point::new(-500.0, 10.0), 3)])), vec![0]);
        // Two things in another order are another number, and another make is.
        let (first, second) = (Point::new(90.0, 90.0), Point::new(100.0, 100.0));
        assert_ne!(
            noted(&[(first, 3), (second, 4)]),
            noted(&[(second, 4), (first, 3)])
        );
        assert_ne!(noted(&[(first, 3)]), noted(&[(first, 4)]));
    }
}
