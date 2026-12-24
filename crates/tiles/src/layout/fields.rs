//! The fields of a crop and the tramlines a farmer leaves in them.
//!
//! A region of crop is one ground however many fields it holds: a ditch, a stream or a path through it
//! is drawn over it and does not cut it. A farmer's field ends at them, so the fields are found here: the
//! region on a grid of `CELL` metres, less every cell within reach of water or a path, and what hangs
//! together of the rest is a field.
//!
//! A field has tramlines only if a farm track reaches it (Pascal 2026-12-15: "a field in the middle of nowhere is
//! not reachable by a tractor", "if there is no track someone makes one, the tracks get created"): a footpath does
//! not do, a tractor needs a track. The tractor comes in from the track where it passes nearest the field's middle,
//! straight across the margin to the headland, and turns onto it: that way in is a tramline too.
//!
//! In each field lie the tramlines: the unsown wheel tracks the sprayer drives on all season. How they lie
//! is how fields are farmed (Pascal 2026-12-15, a drawing of a field's tracks: round its edge, then back and
//! forth across it). The sprayer's boom is `BOOM` wide, so a tramline runs round the field half a boom in
//! from the crop's edge, the headland, where the boom just reaches the edge and the tractor turns; the field
//! inside it is driven in straight passes a boom apart, along the field's long way, so there are few turns,
//! the first a boom in from the headland of a long side. Where a pass meets the headland the tractor turned into it:
//! the two are joined in a curve as wide as a turn (`TURN`). The crop's edge is the field's less its margin,
//! the strip of grass and wild flowers a consumer grows along it (`MARGIN`).
//!
//! The numbers are the common ones: a Dutch arable sprayer has a boom of 24 m (some are cut to 21 m), the
//! headland tramline lies half a boom in, and passes run a boom apart (WUR, Horsch's tramline guide;
//! Noordoostpolder parcels are 300 m across between their ditches and 800 m long). The turn is by eye.

use crate::kinds::TileKind;
use crate::layout::lines::Line;
use crate::layout::path::Path;
use crate::layout::regions::Region;
use crate::point::Point;
use crate::random::cell_unit;
use crate::way::WayKind;

/// The side of a cell of the grid the fields are found on, in metres.
pub(super) const CELL: f64 = 2.0;
/// How far from water or a path a field ends, past its half width, in metres: the bank, or the verge.
pub(super) const CUT_PAST: f64 = 1.0;
/// A field smaller than this many square metres has no tramlines: a corner left between ditches.
const SMALLEST_FIELD: f64 = 2_000.0;
/// The share of the fields a track reaches that are harvested (Pascal 2026-12-15: some fields by the seed), and
/// the grid in metres a field's middle is looked up on for it.
const HARVESTED: f64 = 1.0 / 3.0;
const HARVEST_CELL: f64 = 10.0;
const SALT_HARVEST: u64 = 0x6861_7276_0001;
/// The round bales of a harvested field's straw. A combine lays the straw in a windrow as wide as its header,
/// about 9 m (a baler follows each). Dutch wheat yields 9 to 10 t of grain a hectare (CBS), with about 5 t of straw
/// over the stubble, which is some 20 round bales of 250 kg a hectare, 1.5 to a hex of 750 m² (Pascal 2026-12-15:
/// "I think there might be more", of 12): one every 55 m or so along a windrow, the spacing spread this share
/// either way; a bale is turned up to half
/// this either way from square to its windrow, and keeps this far clear of a tramline's middle and of the
/// margin. The yield and the bale from the usual figures; the spread, the turn and the clearance by eye.
const WINDROW: f64 = 9.0;
const BALE_SPACING: f64 = 55.0;
const BALE_SPREAD: f64 = 0.6;
const BALE_WOBBLE: f64 = 0.35;
const BALE_CLEAR: f64 = 2.5;
const SALT_BALE: u64 = 0x6261_6c65_0001;
/// How far past its half width and the bank a track may pass a field and still reach it, in metres.
const REACH: f64 = 3.0 * CELL;
/// How many cells each side the distance to a field's edge is averaged over, to round its corners.
const SMOOTHING: usize = 4;

/// How wide the sprayer's boom is, in metres: a tramline every this many metres.
const BOOM: f64 = 24.0;
/// How wide the margin along a field's edge is, in metres, where the crop does not grow (the consumer's own,
/// `MARGIN_WIDTH` in the map app, which is wider along water: by eye, one width for the headland).
const MARGIN: f64 = 3.0;
/// How far in from the field's edge the headland tramline runs, in metres: half a boom in from the crop.
const HEADLAND: f64 = MARGIN + BOOM / 2.0;
/// How wide the curve is where a pass turns into the headland, in metres.
const TURN: f64 = 8.0;
/// How square to the passes the edge must be for the field's end to be there and the passes to turn: the
/// cosine of the angle between the way into the field and the passes' way.
const END: f64 = 0.7;
/// How near the headland a pass may come, in metres, its middle from the headland's: nearer, the four wheel
/// tracks (1.9 m apart, 0.45 m wide) would run together.
const APART: f64 = 3.0;
/// How far from a tramline's middle a distance is told, in metres: past it, only that it is far.
pub(crate) const TOLD: f64 = 4.0;

/// How many steps a half turn is cut into for which way a field's drill rows run: under 3 degrees each.
pub(crate) const ROW_DIRECTIONS: u8 = 64;

/// The fields of every region of crop of a layout.
#[derive(Debug)]
pub(crate) struct Fields {
    areas: Vec<Area>,
    bales: Vec<(Point, f64)>,
}

/// One region of crop on the grid, and how each of its fields is driven.
#[derive(Debug)]
struct Area {
    grid: Grid,
    /// How each field is driven, by its number less one.
    plans: Vec<Option<Plan>>,
    /// Which way each field's drill rows run, by its number less one: along its long way, as the sprayer's passes
    /// do, in steps of `ROW_DIRECTIONS` in a half turn.
    rows_way: Vec<u8>,
}

/// One region of farmed ground on the grid: which field each cell is in, and how far it is from the field's
/// edge. A crop's fields and a bulb field's (`beds.rs`) are found the same way.
#[derive(Debug)]
pub(super) struct Grid {
    /// The south-west corner of the first cell, in metres.
    corner: Point,
    columns: usize,
    rows: usize,
    /// The field of each cell, from 1, row by row from the south; 0 for a cell in no field.
    field: Vec<u16>,
    /// How many fields there are.
    count: u16,
    /// How far each cell's middle is from its field's edge, in metres, with the field's corners rounded
    /// (`smoothed`): what a tractor's headland follows.
    edge: Vec<f32>,
    /// How far each cell's middle is from the middle of the nearest cell not in its field, in metres, as it is:
    /// half a cell more than to the field's edge.
    out_of_field: Vec<f32>,
}

impl Grid {
    /// The fields of `region`: its ground less every cell within reach of one of the `cuts` (their lines and how
    /// far from each a field ends), and what hangs together of the rest a field. `None` for a region of no rings.
    pub(super) fn of(region: &Region, cuts: &[(Vec<Point>, f64)]) -> Option<Grid> {
        let points = region.rings.iter().flatten();
        let (low, high) = points.fold(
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
        );
        if !low.x.is_finite() {
            return None;
        }
        // a cell of no field all round, so every field has an edge on the grid
        let corner = Point::new(low.x - CELL, low.y - CELL);
        let columns = ((high.x - corner.x) / CELL).ceil() as usize + 2;
        let rows = ((high.y - corner.y) / CELL).ceil() as usize + 2;
        let mut inside = inside_rings(&region.rings, corner, columns, rows);
        for (line, reach) in cuts {
            cut(&mut inside, line, *reach, corner, columns, rows);
        }
        let (field, count) = hanging_together(&inside, columns, rows);
        let out_of_field = distance_to_edge(&field, columns, rows);
        let edge = smoothed(&out_of_field, &field, columns, rows);
        Some(Grid {
            corner,
            columns,
            rows,
            field,
            count,
            edge,
            out_of_field,
        })
    }

    /// How many fields there are: they are numbered from 1.
    pub(super) fn count(&self) -> u16 {
        self.count
    }

    /// The middle of each cell of the field `number` and how far it is from the field's edge, row by row from
    /// the south.
    pub(super) fn cells(&self, number: u16) -> Vec<(Point, f32)> {
        (0..self.rows)
            .flat_map(|row| (0..self.columns).map(move |column| (column, row)))
            .filter(|(column, row)| self.field[row * self.columns + column] == number)
            .map(|(column, row)| {
                (
                    Point::new(
                        self.corner.x + (column as f64 + 0.5) * CELL,
                        self.corner.y + (row as f64 + 0.5) * CELL,
                    ),
                    self.edge[row * self.columns + column],
                )
            })
            .collect()
    }

    /// The number of the field `point`'s nearest cell is in, 0 for none; `None` off the grid.
    pub(super) fn field_at(&self, point: Point) -> Option<u16> {
        let column = ((point.x - self.corner.x) / CELL - 0.5).round();
        let row = ((point.y - self.corner.y) / CELL - 0.5).round();
        if column < 0.0 || row < 0.0 || column as usize >= self.columns || row as usize >= self.rows
        {
            return None;
        }
        Some(self.field[row as usize * self.columns + column as usize])
    }

    /// How far `point` is from the edge of its field as it is, corners and all, between the cells round it; 0 or
    /// less outside a field.
    pub(super) fn inside_by(&self, point: Point) -> Option<f64> {
        self.between(&self.out_of_field, point)
            .map(|out| out - CELL / 2.0)
    }

    /// How far `point` is from the edge of its field with its corners rounded, between the cells round it.
    pub(super) fn edge_at(&self, point: Point) -> Option<f64> {
        self.between(&self.edge, point)
    }

    /// What `values` (one a cell) are at `point`, between the cells round it.
    fn between(&self, values: &[f32], point: Point) -> Option<f64> {
        let column = (point.x - self.corner.x) / CELL - 0.5;
        let row = (point.y - self.corner.y) / CELL - 0.5;
        if column < 0.0 || row < 0.0 {
            return None;
        }
        let (first_column, first_row) = (column.floor() as usize, row.floor() as usize);
        if first_column + 1 >= self.columns || first_row + 1 >= self.rows {
            return None;
        }
        let (east, north) = (column.fract(), row.fract());
        let at = |column: usize, row: usize| f64::from(values[row * self.columns + column]);
        let south =
            at(first_column, first_row) * (1.0 - east) + at(first_column + 1, first_row) * east;
        let northern = at(first_column, first_row + 1) * (1.0 - east)
            + at(first_column + 1, first_row + 1) * east;
        Some(south * (1.0 - north) + northern * north)
    }
}

/// How a field is driven: the way across its passes, and where along that way the first pass is.
#[derive(Debug, Clone, Copy)]
struct Plan {
    across: Point,
    first: f64,
    /// The way along the passes, and the middle of the field along it: which end of the field a point is
    /// nearer.
    long: Point,
    /// Whether the field is wide enough for passes: a field whose inside reaches no more than half a boom past
    /// its headland is sprayed from the headland alone.
    passes: bool,
    /// The way in from the track: from the track's middle to the headland.
    entry: (Point, Point),
    /// Whether the field is harvested: stubble, and round bales of its straw lying on it.
    harvested: bool,
}

impl Fields {
    /// The fields of the `regions` of crop, cut by the water of `lines` and by `paths`, with tramlines where a
    /// track of the `paths` reaches them.
    pub(crate) fn new(regions: &[Region], lines: &[Line], paths: &[Path], seed: u64) -> Fields {
        let tracks: Vec<(Vec<Point>, f64)> = paths
            .iter()
            .filter(|path| path.kind == WayKind::Track)
            .map(|path| (path.line.clone(), path.width() / 2.0))
            .collect();
        let cuts: Vec<(Vec<Point>, f64)> = lines
            .iter()
            .filter(|line| line.family.is_water())
            .map(|line| (line.points.clone(), line.width / 2.0 + CUT_PAST))
            .chain(
                paths
                    .iter()
                    .map(|path| (path.line.clone(), path.width() / 2.0 + CUT_PAST)),
            )
            .collect();
        let areas = regions
            .iter()
            .filter(|region| region.ground == TileKind::Crop)
            .filter_map(|region| Area::new(region, &cuts, &tracks, seed))
            .collect::<Vec<Area>>();
        let bales = areas.iter().flat_map(|area| area.bales(seed)).collect();
        Fields { areas, bales }
    }

    /// Whether `point` is in a harvested field.
    pub(crate) fn harvested(&self, point: Point) -> bool {
        self.areas
            .iter()
            .find_map(|area| area.plan_at(point))
            .is_some_and(|plan| plan.harvested)
    }

    /// Which way the drill rows of the field `point` is in run, in steps of `ROW_DIRECTIONS` in a half turn,
    /// counter-clockwise from east; `None` where it is in no field.
    pub(crate) fn rows_way(&self, point: Point) -> Option<u8> {
        self.areas.iter().find_map(|area| {
            let number = usize::from(area.grid.field_at(point)?);
            area.rows_way.get(number.checked_sub(1)?).copied()
        })
    }

    /// The round bales on the harvested fields: where each lies and which way its axis is, counter-clockwise
    /// from east in radians.
    pub(crate) fn bales(&self) -> &[(Point, f64)] {
        &self.bales
    }

    /// How far `point` is from the middle of the nearest tramline, in metres, signed (one side of the line is
    /// below 0, the other above) and up to `TOLD` either way; `None` where it is in no field. Signed, so it
    /// runs straight through the tramline's middle: a distance that only rises from it is a crease there,
    /// which a consumer that interpolates it between samples a metre apart rounds off, and a wheel track
    /// within a metre of the middle went with it.
    pub(crate) fn tramline(&self, point: Point) -> Option<f64> {
        self.areas.iter().find_map(|area| area.tramline(point))
    }
}

impl Area {
    fn new(
        region: &Region,
        cuts: &[(Vec<Point>, f64)],
        tracks: &[(Vec<Point>, f64)],
        seed: u64,
    ) -> Option<Area> {
        let grid = Grid::of(region, cuts)?;
        let rows_way = (1..=grid.count())
            .map(|number| {
                let cells: Vec<Point> = grid.cells(number).iter().map(|(cell, _)| *cell).collect();
                let steps = long_way(&cells) / std::f64::consts::PI * f64::from(ROW_DIRECTIONS);
                (steps.round() as i64).rem_euclid(i64::from(ROW_DIRECTIONS)) as u8
            })
            .collect();
        let plans = (1..=grid.count())
            .map(|number| {
                let cells = grid.cells(number);
                // harvested or not by the seed and where the field lies, so a field keeps its state when a
                // way drawn elsewhere renumbers the fields
                let count = cells.len() as f64;
                let middle = cells.iter().fold(Point::new(0.0, 0.0), |sum, (cell, _)| {
                    Point::new(sum.x + cell.x / count, sum.y + cell.y / count)
                });
                let harvested = cell_unit(
                    seed,
                    (middle.x / HARVEST_CELL).round() as i64,
                    (middle.y / HARVEST_CELL).round() as i64,
                    SALT_HARVEST,
                ) < HARVESTED;
                plan(&cells, tracks).map(|plan| Plan { harvested, ..plan })
            })
            .collect();
        Some(Area {
            grid,
            plans,
            rows_way,
        })
    }

    /// The plan of the field `point` is in, if it has one.
    fn plan_at(&self, point: Point) -> Option<&Plan> {
        let number = self.grid.field_at(point)?;
        self.plans
            .get(usize::from(number).checked_sub(1)?)?
            .as_ref()
    }

    /// The round bales of this area's harvested fields: along windrows `WINDROW` apart down the field's long
    /// way, one every `BALE_SPACING` or so along each, from a place the seed picks; none in the margin or near
    /// the field's edge, none on a tramline. Each lies with its flat ends across the windrow, as a baler
    /// drops it, turned a little either way.
    fn bales(&self, seed: u64) -> Vec<(Point, f64)> {
        let mut bales = Vec::new();
        for (index, plan) in self.plans.iter().enumerate() {
            let Some(plan) = plan.as_ref().filter(|plan| plan.harvested) else {
                continue;
            };
            let number = (index + 1) as u16;
            let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for row in 0..self.grid.rows {
                for column in 0..self.grid.columns {
                    if self.grid.field[row * self.grid.columns + column] != number {
                        continue;
                    }
                    let middle = Point::new(
                        self.grid.corner.x + (column as f64 + 0.5) * CELL,
                        self.grid.corner.y + (row as f64 + 0.5) * CELL,
                    );
                    let place = [
                        middle.x * plan.across.x + middle.y * plan.across.y,
                        middle.x * plan.long.x + middle.y * plan.long.y,
                    ];
                    for axis in 0..2 {
                        low[axis] = low[axis].min(place[axis]);
                        high[axis] = high[axis].max(place[axis]);
                    }
                }
            }
            let long_way = plan.long.y.atan2(plan.long.x);
            let windrows = ((high[0] - low[0]) / WINDROW).floor() as i64;
            for windrow in 0..=windrows {
                let across = low[0] + WINDROW * (windrow as f64 + 0.5);
                let salt = |kind: u64| SALT_BALE + kind;
                let key = (across.round() as i64, (low[1] / 10.0).round() as i64);
                let mut along = low[1] + BALE_SPACING * cell_unit(seed, key.0, key.1, salt(0));
                let mut step = 0_i64;
                while along < high[1] {
                    let point = Point::new(
                        plan.across.x * across + plan.long.x * along,
                        plan.across.y * across + plan.long.y * along,
                    );
                    let clear = self.grid.field_at(point) == Some(number)
                        && self
                            .grid
                            .edge_at(point)
                            .is_some_and(|edge| edge > MARGIN + BALE_CLEAR)
                        && self
                            .tramline(point)
                            .is_some_and(|distance| distance.abs() > BALE_CLEAR);
                    if clear {
                        let wobble = cell_unit(seed, key.0, step, salt(1)) - 0.5;
                        let square = long_way + std::f64::consts::FRAC_PI_2;
                        bales.push((point, square + BALE_WOBBLE * wobble));
                    }
                    let spread = cell_unit(seed, key.0, step, salt(2)) - 0.5;
                    along += BALE_SPACING * (1.0 + BALE_SPREAD * spread);
                    step += 1;
                }
            }
        }
        bales
    }

    fn tramline(&self, point: Point) -> Option<f64> {
        let column = (point.x - self.grid.corner.x) / CELL - 0.5;
        let row = (point.y - self.grid.corner.y) / CELL - 0.5;
        if column < 0.0 || row < 0.0 {
            return None;
        }
        let (first_column, first_row) = (column.floor() as usize, row.floor() as usize);
        if first_column + 1 >= self.grid.columns || first_row + 1 >= self.grid.rows {
            return None;
        }
        let nearest = (column.round() as usize, row.round() as usize);
        let number = self.grid.field[nearest.1 * self.grid.columns + nearest.0];
        let plan = self
            .plans
            .get(usize::from(number).checked_sub(1)?)?
            .as_ref()?;
        // the distance to the edge between the four cells round the point, those of no field at 0
        let (east, north) = (column.fract(), row.fract());
        let at =
            |column: usize, row: usize| f64::from(self.grid.edge[row * self.grid.columns + column]);
        let south =
            at(first_column, first_row) * (1.0 - east) + at(first_column + 1, first_row) * east;
        let northern = at(first_column, first_row + 1) * (1.0 - east)
            + at(first_column + 1, first_row + 1) * east;
        let edge = south * (1.0 - north) + northern * north;
        let headland = edge - HEADLAND;
        let pass = if edge > HEADLAND && plan.passes {
            // which way the edge is, from how the distance to it rises: inward
            let rise = Point::new(
                (at(first_column + 1, first_row) - at(first_column, first_row)) * (1.0 - north)
                    + (at(first_column + 1, first_row + 1) - at(first_column, first_row + 1))
                        * north,
                (at(first_column, first_row + 1) - at(first_column, first_row)) * (1.0 - east)
                    + (at(first_column + 1, first_row + 1) - at(first_column + 1, first_row))
                        * east,
            );
            let length = rise.x.hypot(rise.y);
            let into = if length > 1e-9 {
                (rise.x * plan.long.x + rise.y * plan.long.y) / length
            } else {
                0.0
            };
            let across = (point.x * plan.across.x + point.y * plan.across.y - plan.first) / BOOM;
            let depth = edge - HEADLAND;
            if into.abs() > END && depth < BOOM / 2.0 {
                // at an end of the passes: each pass turns into its neighbour in a half circle a boom
                // across, its top on the headland, at one end with the next pass and at the other with the
                // one before, so the passes are one line back and forth
                let at_the_far_end = into < 0.0;
                let middle = if at_the_far_end {
                    2.0 * (across / 2.0).floor() + 0.5
                } else {
                    2.0 * ((across - 1.0) / 2.0).floor() + 1.5
                };
                let radius = BOOM / 2.0;
                ((across - middle) * BOOM).hypot(radius - depth) - radius
            } else if depth < APART {
                // along a side, where a pass comes nearer the headland than this (a field's side slanting to
                // the passes): its wheel tracks would run into the headland's, one wide bare strip that reads
                // as a path, so it gives way to the headland there
                f64::INFINITY
            } else {
                // the passes inside the headland, a boom apart
                (across - across.round()) * BOOM
            }
        } else {
            f64::INFINITY
        };
        // as far as the nearer line, rounded where they meet, on that line's side; and the way in from the track,
        // which turns onto the headland in a curve as well
        let side = if headland.abs() <= pass.abs() {
            headland.signum()
        } else {
            pass.signum()
        };
        let worked = smooth_least(headland.abs(), pass.abs(), TURN).max(0.0);
        let entry = signed_from_segment(plan.entry.0, plan.entry.1, point);
        let side = if entry.abs() < worked {
            entry.signum()
        } else {
            side
        };
        Some(side * smooth_least(worked, entry.abs(), TURN).clamp(0.0, TOLD))
    }
}

/// The least of `first` and `second`, rounded over `width` where they are near each other: where a pass
/// meets the headland the distance to either dips into a curve, and a curve is how a tractor turns. Where the two
/// lie on each other it dips below either (a caller keeps it from going below 0).
fn smooth_least(first: f64, second: f64, width: f64) -> f64 {
    if !second.is_finite() {
        return first;
    }
    let share = (0.5 + 0.5 * (second - first) / width).clamp(0.0, 1.0);
    second + (first - second) * share - width * share * (1.0 - share)
}

/// How a field of these cells' middles and their distances to its edge is driven, or `None` for one too small
/// for tramlines or that none of the `tracks` (their lines and half widths) reaches: its long way is the way its
/// cells spread most (the main axis of their spread), the passes run along it, and the first is a boom in from
/// the headland of the side furthest one way across, so it does not run beside the headland.
fn plan(cells_and_edges: &[(Point, f32)], tracks: &[(Vec<Point>, f64)]) -> Option<Plan> {
    let cells: Vec<Point> = cells_and_edges.iter().map(|(cell, _)| *cell).collect();
    if (cells.len() as f64) * CELL * CELL < SMALLEST_FIELD {
        return None;
    }
    let entry = entry(&cells, tracks)?;
    let passes = cells_and_edges
        .iter()
        .any(|(_, edge)| f64::from(*edge) > HEADLAND + BOOM / 2.0);
    let long_way = long_way(&cells);
    let across = Point::new(-long_way.sin(), long_way.cos());
    let least = cells
        .iter()
        .map(|cell| cell.x * across.x + cell.y * across.y)
        .fold(f64::INFINITY, f64::min);
    Some(Plan {
        across,
        first: least - CELL / 2.0 + HEADLAND + BOOM,
        long: Point::new(long_way.cos(), long_way.sin()),
        passes,
        entry,
        harvested: false,
    })
}

/// Which way a field of these cells' middles is long, counter-clockwise from east in radians: the way its cells
/// spread most (the main axis of their spread).
pub(super) fn long_way(cells: &[Point]) -> f64 {
    let count = cells.len() as f64;
    let mean = cells.iter().fold(Point::new(0.0, 0.0), |sum, cell| {
        Point::new(sum.x + cell.x / count, sum.y + cell.y / count)
    });
    let (mut east_east, mut east_north, mut north_north) = (0.0, 0.0, 0.0);
    for cell in cells {
        let (east, north) = (cell.x - mean.x, cell.y - mean.y);
        east_east += east * east;
        east_north += east * north;
        north_north += north * north;
    }
    0.5 * (2.0 * east_north).atan2(east_east - north_north)
}

/// The way in to a field of these cells' middles from the nearest of the `tracks`, or `None` where none comes
/// within `REACH` past its half width of the field: from the point of the track nearest the field's middle (or,
/// where that is not by the field, the point of a track nearest the field), square off the track into the field
/// and on to the headland.
fn entry(cells: &[Point], tracks: &[(Vec<Point>, f64)]) -> Option<(Point, Point)> {
    let count = cells.len() as f64;
    let mean = cells.iter().fold(Point::new(0.0, 0.0), |sum, cell| {
        Point::new(sum.x + cell.x / count, sum.y + cell.y / count)
    });
    let nearest_cell = |point: Point| {
        cells
            .iter()
            .map(|cell| (*cell, (cell.x - point.x).hypot(cell.y - point.y)))
            .min_by(|first, second| first.1.total_cmp(&second.1))
    };
    let mut best: Option<(Point, Point, Point, f64)> = None;
    for (line, half_width) in tracks {
        let reach = half_width + CUT_PAST + REACH;
        // the point of the track nearest the field's middle, then every few metres along it
        // each with the way the track runs there
        let way = |pair: &[Point]| {
            let (east, north) = (pair[1].x - pair[0].x, pair[1].y - pair[0].y);
            let length = east.hypot(north).max(1e-9);
            Point::new(east / length, north / length)
        };
        let nearest_the_middle = line
            .windows(2)
            .map(|pair| (nearest_on(pair[0], pair[1], mean), way(pair)))
            .min_by(|first, second| {
                let distance = |point: &Point| (point.x - mean.x).hypot(point.y - mean.y);
                distance(&first.0).total_cmp(&distance(&second.0))
            });
        let along = line.windows(2).flat_map(|pair| {
            let length = (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y);
            let steps = (length / CELL).ceil().max(1.0) as usize;
            let running = way(pair);
            let (start, end) = (pair[0], pair[1]);
            (0..=steps).map(move |step| {
                let share = step as f64 / steps as f64;
                (
                    Point::new(
                        start.x + (end.x - start.x) * share,
                        start.y + (end.y - start.y) * share,
                    ),
                    running,
                )
            })
        });
        for (rank, (point, running)) in nearest_the_middle.into_iter().chain(along).enumerate() {
            let Some((cell, distance)) = nearest_cell(point) else {
                continue;
            };
            if distance > reach {
                continue;
            }
            // the point nearest the middle is taken whenever it is by the field
            let score = if rank == 0 { -1.0 } else { distance };
            if best.is_none_or(|(_, _, _, least)| score < least) {
                best = Some((point, cell, running, score));
            }
        }
    }
    let (from, cell, running, _) = best?;
    // square off the track, on the field's side of it, as far as the field's nearest cell and the headland past it
    let mut square = Point::new(-running.y, running.x);
    let toward = (cell.x - from.x) * square.x + (cell.y - from.y) * square.y;
    if toward < 0.0 {
        square = Point::new(-square.x, -square.y);
    }
    let length = toward.abs() + HEADLAND;
    Some((
        from,
        Point::new(from.x + square.x * length, from.y + square.y * length),
    ))
}

/// The point of the segment from `from` to `to` nearest `point`.
fn nearest_on(from: Point, to: Point, point: Point) -> Point {
    let (along_x, along_y) = (to.x - from.x, to.y - from.y);
    let length_squared = (along_x * along_x + along_y * along_y).max(1e-12);
    let share = (((point.x - from.x) * along_x + (point.y - from.y) * along_y) / length_squared)
        .clamp(0.0, 1.0);
    Point::new(from.x + along_x * share, from.y + along_y * share)
}

/// How far `point` is from the segment from `from` to `to`, signed by the side of it the point is on.
fn signed_from_segment(from: Point, to: Point, point: Point) -> f64 {
    let nearest = nearest_on(from, to, point);
    let distance = (point.x - nearest.x).hypot(point.y - nearest.y);
    let side = (to.x - from.x) * (point.y - from.y) - (to.y - from.y) * (point.x - from.x);
    if side < 0.0 {
        -distance
    } else {
        distance
    }
}

/// Which cells' middles are inside `rings` (even-odd, so the rings round holes leave them out).
fn inside_rings(rings: &[Vec<Point>], corner: Point, columns: usize, rows: usize) -> Vec<bool> {
    let mut inside = vec![false; columns * rows];
    for row in 0..rows {
        let height = corner.y + (row as f64 + 0.5) * CELL;
        let mut crossings: Vec<f64> = rings
            .iter()
            .flat_map(|ring| {
                ring.iter()
                    .zip(ring.iter().cycle().skip(1))
                    .filter_map(move |(from, to)| {
                        let (low, high) = if from.y <= to.y {
                            (from, to)
                        } else {
                            (to, from)
                        };
                        (low.y <= height && height < high.y)
                            .then(|| low.x + (height - low.y) / (high.y - low.y) * (high.x - low.x))
                    })
            })
            .collect();
        crossings.sort_by(f64::total_cmp);
        for span in crossings.chunks_exact(2) {
            let first = ((span[0] - corner.x) / CELL - 0.5).ceil().max(0.0) as usize;
            let last = ((span[1] - corner.x) / CELL - 0.5).floor();
            if last < 0.0 {
                continue;
            }
            for column in first..=(last as usize).min(columns - 1) {
                inside[row * columns + column] = true;
            }
        }
    }
    inside
}

/// Takes out of `inside` every cell whose middle is within `reach` of `line`.
fn cut(
    inside: &mut [bool],
    line: &[Point],
    reach: f64,
    corner: Point,
    columns: usize,
    rows: usize,
) {
    for pair in line.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let cell_of = |value: f64, start: f64| ((value - start) / CELL - 0.5).max(0.0);
        let first_column = cell_of(from.x.min(to.x) - reach, corner.x).floor() as usize;
        let last_column =
            (cell_of(from.x.max(to.x) + reach, corner.x).ceil() as usize).min(columns - 1);
        let first_row = cell_of(from.y.min(to.y) - reach, corner.y).floor() as usize;
        let last_row = (cell_of(from.y.max(to.y) + reach, corner.y).ceil() as usize).min(rows - 1);
        if first_column > last_column || first_row > last_row {
            continue;
        }
        let (along_x, along_y) = (to.x - from.x, to.y - from.y);
        let length_squared = (along_x * along_x + along_y * along_y).max(1e-12);
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                let middle = Point::new(
                    corner.x + (column as f64 + 0.5) * CELL,
                    corner.y + (row as f64 + 0.5) * CELL,
                );
                let share = (((middle.x - from.x) * along_x + (middle.y - from.y) * along_y)
                    / length_squared)
                    .clamp(0.0, 1.0);
                let (east, north) = (
                    middle.x - (from.x + along_x * share),
                    middle.y - (from.y + along_y * share),
                );
                if east * east + north * north <= reach * reach {
                    inside[row * columns + column] = false;
                }
            }
        }
    }
}

/// The cells that hang together, across their sides, numbered from 1 in the order of their first cell, and
/// how many there are.
fn hanging_together(inside: &[bool], columns: usize, rows: usize) -> (Vec<u16>, u16) {
    let mut field = vec![0_u16; columns * rows];
    let mut count = 0_u16;
    let mut waiting = Vec::new();
    for start in 0..columns * rows {
        if !inside[start] || field[start] != 0 {
            continue;
        }
        count = count.saturating_add(1);
        field[start] = count;
        waiting.push(start);
        while let Some(cell) = waiting.pop() {
            let (column, row) = (cell % columns, cell / columns);
            let neighbours = [
                (column > 0).then(|| cell - 1),
                (column + 1 < columns).then(|| cell + 1),
                (row > 0).then(|| cell - columns),
                (row + 1 < rows).then(|| cell + columns),
            ];
            for next in neighbours.into_iter().flatten() {
                if inside[next] && field[next] == 0 {
                    field[next] = count;
                    waiting.push(next);
                }
            }
        }
    }
    (field, count)
}

/// The distance to the edge averaged over `SMOOTHING` cells round each cell of the same field, twice: a field's
/// edge has corners (the map's edge runs round its hexes), and a tractor does not drive into each but rounds
/// it, so the headland is a smooth line however the edge goes.
fn smoothed(edge: &[f32], field: &[u16], columns: usize, rows: usize) -> Vec<f32> {
    let mut edge = edge.to_vec();
    for _ in 0..2 {
        for (step, count) in [(1, columns), (columns, rows)] {
            let mut next = edge.clone();
            for cell in 0..columns * rows {
                if field[cell] == 0 {
                    continue;
                }
                let place = if step == 1 {
                    cell % columns
                } else {
                    cell / columns
                };
                let (mut sum, mut weight) = (0.0, 0.0);
                for offset in place.saturating_sub(SMOOTHING)..(place + SMOOTHING + 1).min(count) {
                    let other = cell + offset * step - place * step;
                    if field[other] == field[cell] {
                        sum += edge[other];
                        weight += 1.0;
                    }
                }
                next[cell] = sum / weight;
            }
            edge = next;
        }
    }
    edge
}

/// How far each cell's middle is from the nearest cell not in its field, in metres: two sweeps over the grid,
/// each step across a side one cell and across a corner the square root of two of them, which is within a
/// few hundredths of the true distance.
fn distance_to_edge(field: &[u16], columns: usize, rows: usize) -> Vec<f32> {
    let side = CELL as f32;
    let corner = side * std::f32::consts::SQRT_2;
    let mut edge: Vec<f32> = field
        .iter()
        .map(|number| if *number == 0 { 0.0 } else { f32::INFINITY })
        .collect();
    let relax = |edge: &mut Vec<f32>, cell: usize, other: usize, step: f32| {
        if field[other] != field[cell] {
            edge[cell] = edge[cell].min(step / 2.0);
        } else {
            edge[cell] = edge[cell].min(edge[other] + step);
        }
    };
    for row in 0..rows {
        for column in 0..columns {
            let cell = row * columns + column;
            if field[cell] == 0 {
                continue;
            }
            if column > 0 {
                relax(&mut edge, cell, cell - 1, side);
            }
            if row > 0 {
                relax(&mut edge, cell, cell - columns, side);
                if column > 0 {
                    relax(&mut edge, cell, cell - columns - 1, corner);
                }
                if column + 1 < columns {
                    relax(&mut edge, cell, cell - columns + 1, corner);
                }
            }
        }
    }
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            let cell = row * columns + column;
            if field[cell] == 0 {
                continue;
            }
            if column + 1 < columns {
                relax(&mut edge, cell, cell + 1, side);
            }
            if row + 1 < rows {
                relax(&mut edge, cell, cell + columns, side);
                if column + 1 < columns {
                    relax(&mut edge, cell, cell + columns + 1, corner);
                }
                if column > 0 {
                    relax(&mut edge, cell, cell + columns - 1, corner);
                }
            }
        }
    }
    edge
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A farm track 3 m wide along the south side of the fields of these tests, 3 m off it.
    fn track_along_the_south() -> (Vec<Point>, f64) {
        (vec![Point::new(-20.0, -3.0), Point::new(220.0, -3.0)], 1.5)
    }

    #[test]
    fn a_field_no_track_reaches_has_no_tramlines_and_one_a_track_passes_has_a_way_in_from_it() {
        let ring = vec![
            Point::new(0.0, 0.0),
            Point::new(200.0, 0.0),
            Point::new(200.0, 100.0),
            Point::new(0.0, 100.0),
        ];
        let region = Region {
            ground: TileKind::Crop,
            sixth_count: 0,
            rings: vec![ring],
        };
        let alone = Area::new(&region, &[], &[], 1).expect("a field");
        assert_eq!(alone.tramline(Point::new(100.0, HEADLAND)), None);
        let far = (
            vec![Point::new(-20.0, -40.0), Point::new(220.0, -40.0)],
            1.5,
        );
        let far_off = Area::new(&region, &[], &[far], 1).expect("a field");
        assert_eq!(far_off.tramline(Point::new(100.0, HEADLAND)), None);
        let reached = Area::new(&region, &[], &[track_along_the_south()], 1).expect("a field");
        // the way in comes from the track where it passes nearest the field's middle, straight north to the
        // headland: between the edge and the headland, the wheat there is a tramline's
        let on_the_way_in = reached
            .tramline(Point::new(100.0, 6.0))
            .expect("in the field");
        assert!(on_the_way_in.abs() < 0.3, "{on_the_way_in}");
        let beside_it = reached
            .tramline(Point::new(110.0, 6.0))
            .expect("in the field");
        assert!(beside_it.abs() >= TOLD - 1e-9, "{beside_it}");
    }

    /// A field 200 m by 100 m, its long way east, on its own grid.
    fn oblong() -> Area {
        let ring = vec![
            Point::new(0.0, 0.0),
            Point::new(200.0, 0.0),
            Point::new(200.0, 100.0),
            Point::new(0.0, 100.0),
        ];
        let region = Region {
            ground: TileKind::Crop,
            sixth_count: 0,
            rings: vec![ring],
        };
        Area::new(&region, &[], &[track_along_the_south()], 1).expect("a field")
    }

    #[test]
    fn the_headland_runs_half_a_boom_in_from_the_crop_and_the_passes_along_the_long_way_a_boom_apart(
    ) {
        let area = oblong();
        let at = |east: f64, north: f64| {
            area.tramline(Point::new(east, north))
                .expect("in the field")
                .abs()
        };
        // the headland, 15 m in from the edge, round all four sides
        assert!(at(100.0, HEADLAND) < 0.3, "{}", at(100.0, HEADLAND));
        assert!(at(HEADLAND, 50.0) < 0.3);
        assert!(at(200.0 - HEADLAND, 50.0) < 0.3);
        // the passes run east, the first a boom in from the headland of the south side, the next a boom north
        assert!(
            at(100.0, HEADLAND + BOOM) < 0.3,
            "{}",
            at(100.0, HEADLAND + BOOM)
        );
        assert!(at(100.0, HEADLAND + 2.0 * BOOM) < 0.3);
        // half a boom from any of them is far
        assert!(at(100.0, HEADLAND + BOOM / 2.0) >= TOLD - 1e-9);
        // nothing between the headland and the edge
        assert!(at(60.0, HEADLAND / 2.0) >= TOLD - 1e-9);
    }

    #[test]
    fn a_pass_turns_into_the_headland_in_a_curve() {
        let area = oblong();
        let at = |east: f64, north: f64| {
            area.tramline(Point::new(east, north))
                .expect("in the field")
                .abs()
        };
        // where the pass at 39 m north meets the headland at 15 m east, the corner inside is nearer a
        // tramline than either line alone puts it
        let (east, north) = (HEADLAND + 2.0, HEADLAND + BOOM + 2.0);
        let alone = (east - HEADLAND).min(north - HEADLAND - BOOM);
        assert!(at(east, north) < alone, "{} {}", at(east, north), alone);
    }

    #[test]
    fn a_ditch_across_a_field_cuts_it_in_two_each_with_its_own_headland() {
        let ring = vec![
            Point::new(0.0, 0.0),
            Point::new(200.0, 0.0),
            Point::new(200.0, 100.0),
            Point::new(0.0, 100.0),
        ];
        let region = Region {
            ground: TileKind::Crop,
            sixth_count: 0,
            rings: vec![ring],
        };
        let ditch = (
            vec![Point::new(100.0, -10.0), Point::new(100.0, 110.0)],
            2.0,
        );
        let area = Area::new(&region, &[ditch], &[track_along_the_south()], 1).expect("fields");
        assert_eq!(area.plans.len(), 2);
        // a headland on either side of the ditch, 15 m from where the field ends beside it
        let end = 100.0 - 2.0;
        assert!(
            area.tramline(Point::new(end - HEADLAND, 50.0))
                .unwrap()
                .abs()
                < 0.5
        );
        assert!(
            area.tramline(Point::new(200.0 - end + HEADLAND, 50.0))
                .unwrap()
                .abs()
                < 0.5
        );
        // on the ditch itself, no field
        assert_eq!(area.tramline(Point::new(100.0, 50.0)), None);
    }

    #[test]
    fn a_corner_too_small_has_no_tramlines() {
        let ring = vec![
            Point::new(0.0, 0.0),
            Point::new(30.0, 0.0),
            Point::new(30.0, 30.0),
            Point::new(0.0, 30.0),
        ];
        let region = Region {
            ground: TileKind::Crop,
            sixth_count: 0,
            rings: vec![ring],
        };
        let area = Area::new(&region, &[], &[track_along_the_south()], 1).expect("a corner");
        assert_eq!(area.tramline(Point::new(15.0, 15.0)), None);
    }

    #[test]
    fn a_harvested_field_has_bales_clear_of_its_tramlines_and_edge_and_a_standing_one_none() {
        let close = "cr cr di pa pa\n cr cr di pa pa\ncr cr di pa pa\n cr cr di pa pa\nway track 59.5,14 59.5,-92\n";
        // at seed 1 its one field is harvested, at seed 2 it stands (as the bench's scenarios have them)
        let standing = crate::fixtures::laid_out(close, 2).fields();
        assert!(!standing.harvested(Point::new(30.0, -40.0)));
        assert!(standing.bales().is_empty());
        let harvested = crate::fixtures::laid_out(close, 1).fields();
        assert!(harvested.harvested(Point::new(30.0, -40.0)));
        // a field of some 0.7 ha inside its margin: about 20 bales a hectare
        assert!(
            (6..=20).contains(&harvested.bales().len()),
            "{}",
            harvested.bales().len()
        );
        for (at, axis) in harvested.bales() {
            let area = harvested
                .areas
                .iter()
                .find(|area| area.plan_at(*at).is_some())
                .expect("in a field");
            assert!(
                area.tramline(*at)
                    .is_some_and(|distance| distance.abs() > BALE_CLEAR),
                "{at:?}"
            );
            assert!(
                area.grid
                    .edge_at(*at)
                    .is_some_and(|edge| edge > MARGIN + BALE_CLEAR),
                "{at:?}"
            );
            // its axis square to the passes, give or take its wobble
            let plan = area.plan_at(*at).expect("in a field");
            let along = (axis.cos() * plan.long.x + axis.sin() * plan.long.y).abs();
            assert!(along < (BALE_WOBBLE / 2.0).sin() + 1e-9, "{along}");
        }
    }
}
