//! The fields of bulbs and the beds they are planted in.
//!
//! A region of bulbs is one ground however many fields it holds, as a crop's is (`fields.rs`): a ditch, a
//! stream or a path through it is drawn over it and does not cut it. A grower's field ends at them and at the
//! foot of a dike, so the fields are found as a crop's are (`Grid`), and each is planted as bulbs are (Pascal
//! 2026-12-18, of tulips that ran across the ditches aslant, into the water and its reed and up a dike, and of
//! a sliver of a bed in a field's corner: "farmers plant these efficiently, that's not diagonal", "they're not
//! planted in the longest rows either", "if it can't fit a whole row width then might be better not to do
//! tulips", "the smaller pieces here as well", and his sketch of a bulb field: beds along the ditch, a strip of
//! bare soil, the grass of the bank, the water):
//!
//! - the beds run along the field's long way, and where a ditch, a dike or a path runs along the field that
//!   way, along it: a field's long way is how its cells spread, which the corners of its outline turn a few
//!   degrees off the ditch it lies by, and beds that lean off the ditch end in steps along it;
//! - round them is a headland of bare soil `HEADLAND` wide, where the planter turns and nothing is planted;
//! - only a whole bed is planted: where a bed's whole width does not lie inside the headland it is left out, so
//!   a bed ends square to its length and no part of one runs along a slanting edge;
//! - a field smaller than `SMALLEST_FIELD` is not planted at all: a corner left between ditches.
//!
//! What is told of a point is whether it is in a planted field (in none, a consumer grows the bank's grass),
//! which way across the beds the field's lie, and whether a bed is planted there (where not, it is the
//! headland's soil). The beds of every field are counted from the map's own corner along that way, so a point
//! and a direction say which bed a point is in and no place of a first bed has to be told: the strip left over
//! of a field's width, less than a bed, falls to its two sides as it comes.
//!
//! The widths of the bank and the headland and the smallest field are by eye; a bed's width and colours are the
//! kind's (`TileKind::beds`). The drawing draws each field as it is told here (`BulbFields::drawn`).

use crate::kinds::{LineFamily, TileKind};
use crate::layout::fields::{self, Grid};
use crate::layout::lines::Line;
use crate::layout::path::Path;
use crate::layout::regions::Region;
use crate::point::Point;

/// How wide the bank of grass between water and a field is, in metres (Pascal's sketch: grass on both sides of
/// the ditch, as wide as the ditch or wider).
const BANK: f64 = 3.0;
/// How wide the strip of bare soil round a field's beds is, in metres.
const HEADLAND: f64 = 3.0;
/// A field smaller than this many square metres is not planted: a whole tile is 750, so a tile of bulbs set
/// down alone is, and the part of one a ditch cuts off is not.
const SMALLEST_FIELD: f64 = 400.0;
/// A line a field ends at turns the beds along itself if it runs within this many degrees of the field's long way
/// and along at least this many metres of the field. By eye.
const ALONG_WITHIN: f64 = 30.0;
const ALONG_AT_LEAST: f64 = 20.0;
/// Stretches that run within this many degrees of each other are of one edge: a ditch's line bends a little
/// from point to point.
const ONE_EDGE: f64 = 5.0;
/// How far apart along a bed the drawing asks whether it is planted, in metres: where a bed ends lies between two
/// asks, and is drawn halfway.
const DRAWN_STEP: f64 = 0.5;
/// How many ways across the beds can lie: so many steps in a half turn, from east counter-clockwise. A field's
/// way is the nearest of them, 0.09 degrees off at most, which over a field 300 m long is under half a metre.
pub(crate) const DIRECTIONS: u16 = 1024;

/// The way across the beds that is `direction` steps of the half turn from east, of length 1.
pub(crate) fn across(direction: u16) -> Point {
    let angle = f64::from(direction) * std::f64::consts::PI / f64::from(DIRECTIONS);
    Point::new(angle.cos(), angle.sin())
}

/// The fields of every region of bulbs of a layout.
#[derive(Debug)]
pub(crate) struct BulbFields {
    areas: Vec<Area>,
    /// How wide a bed is, in metres.
    bed: f64,
}

/// One region of bulbs on the grid, and which way across the beds of each of its fields lie, by its number less
/// one: `None` for a field too small to plant.
#[derive(Debug)]
struct Area {
    grid: Grid,
    directions: Vec<Option<u16>>,
}

/// What a point of a planted field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BedsAt {
    /// Which way across the beds lie (`across`).
    pub(crate) direction: u16,
    /// Whether a bed is planted here; where not, it is the headland.
    pub(crate) planted: bool,
}

impl BulbFields {
    /// The fields of the `regions` of bulbs, cut by the water of `lines`, by `paths` and by the dikes.
    pub(crate) fn new(regions: &[Region], lines: &[Line], paths: &[Path]) -> BulbFields {
        // a field ends a bank's width from water, at the foot of a dike and at a path's verge
        let cuts: Vec<(Vec<Point>, f64)> = lines
            .iter()
            .filter_map(|line| match line.family {
                LineFamily::Water(_) => Some((line.points.clone(), line.width / 2.0 + BANK)),
                LineFamily::Raised(ridge) => Some((
                    line.points.clone(),
                    line.width / 2.0 + ridge.slope_width() + fields::CUT_PAST,
                )),
                LineFamily::Planted(_) => None,
            })
            .chain(
                paths
                    .iter()
                    .map(|path| (path.line.clone(), path.width() / 2.0 + fields::CUT_PAST)),
            )
            .collect();
        let bed = TileKind::Bulbs
            .beds()
            .expect("a bulb field lies in beds")
            .across;
        let areas = regions
            .iter()
            .filter(|region| region.ground == TileKind::Bulbs)
            .filter_map(|region| Area::new(region, &cuts, bed))
            .collect();
        BulbFields { areas, bed }
    }

    /// What `point` is of a planted field, or `None` where it is in none.
    pub(crate) fn at(&self, point: Point) -> Option<BedsAt> {
        self.areas.iter().find_map(|area| area.at(point, self.bed))
    }
}

/// A field of bulbs as the drawing draws it: the outline of all of it, which is bare soil, and its planted beds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DrawnField {
    /// The field's outline, in rings: the edges of the cells of its grid (`Grid`), so in steps of a cell along a
    /// side that slants to the grid.
    pub(crate) outline: Vec<Vec<Point>>,
    /// Each stretch of a bed that is planted: its four corners, and which bed it is, counted along the way across
    /// from the map's corner (the bed `n` has the colour `n` of `Beds::colours`, again and again).
    pub(crate) beds: Vec<([Point; 4], i64)>,
}

impl BulbFields {
    /// Every planted field, as the drawing draws it.
    pub(crate) fn drawn(&self) -> Vec<DrawnField> {
        self.areas
            .iter()
            .flat_map(|area| area.drawn(self.bed))
            .collect()
    }
}

impl Area {
    fn drawn(&self, bed: f64) -> Vec<DrawnField> {
        (1..=self.grid.count())
            .filter_map(|number| {
                let direction = (*self.directions.get(usize::from(number) - 1)?)?;
                let cells: Vec<Point> = self
                    .grid
                    .cells(number)
                    .into_iter()
                    .map(|(cell, _)| cell)
                    .collect();
                let across = across(direction);
                let along = Point::new(-across.y, across.x);
                let range = |way: Point| {
                    cells
                        .iter()
                        .fold((f64::MAX, f64::MIN), |(least, most), cell| {
                            let at = cell.x * way.x + cell.y * way.y;
                            (least.min(at - fields::CELL), most.max(at + fields::CELL))
                        })
                };
                let ((first, last), (start, end)) = (range(across), range(along));
                let mut beds = Vec::new();
                for count in (first / bed).floor() as i64..=(last / bed).floor() as i64 {
                    let middle = (count as f64 + 0.5) * bed;
                    let at = |along_by: f64| across * middle + along * along_by;
                    let corners = |from: f64, to: f64| {
                        let (near, far) = (count as f64 * bed, (count + 1) as f64 * bed);
                        [
                            across * near + along * from,
                            across * far + along * from,
                            across * far + along * to,
                            across * near + along * to,
                        ]
                    };
                    let steps = ((end - start) / DRAWN_STEP).ceil() as usize;
                    let mut from = None;
                    for step in 0..=steps {
                        let along_by = start + step as f64 * DRAWN_STEP;
                        let here = step < steps
                            && planted(&self.grid, number, direction, at(along_by), bed);
                        match (from, here) {
                            (None, true) => from = Some(along_by - DRAWN_STEP / 2.0),
                            (Some(began), false) => {
                                beds.push((corners(began, along_by - DRAWN_STEP / 2.0), count));
                                from = None;
                            }
                            _ => {}
                        }
                    }
                }
                Some(DrawnField {
                    outline: outline(&cells, fields::CELL),
                    beds,
                })
            })
            .collect()
    }

    fn new(region: &Region, cuts: &[(Vec<Point>, f64)], bed: f64) -> Option<Area> {
        let grid = Grid::of(region, cuts)?;
        let alongside = alongside(&grid, cuts);
        let directions = (1..=grid.count())
            .map(|number| {
                let cells: Vec<Point> = grid
                    .cells(number)
                    .into_iter()
                    .map(|(cell, _)| cell)
                    .collect();
                if (cells.len() as f64) * fields::CELL * fields::CELL < SMALLEST_FIELD {
                    return None;
                }
                // and a field no whole bed fits in is no field: a strip along a ditch is grass, not bare soil
                let long_way = along_its_edge(
                    fields::long_way(&cells),
                    &alongside[usize::from(number) - 1],
                );
                let direction = direction_across(long_way);
                cells
                    .iter()
                    .any(|cell| planted(&grid, number, direction, *cell, bed))
                    .then_some(direction)
            })
            .collect();
        Some(Area { grid, directions })
    }

    fn at(&self, point: Point, bed: f64) -> Option<BedsAt> {
        let number = self.grid.field_at(point)?;
        let direction = (*self.directions.get(usize::from(number).checked_sub(1)?)?)?;
        // the field's edge between its cells, where the distance to it comes to nothing: a line that runs
        // smooth along a ditch aslant to the grid, where the cells' own edge goes in steps of two metres
        if self.grid.inside_by(point).is_none_or(|inside| inside < 0.0) {
            return None;
        }
        Some(BedsAt {
            direction,
            planted: planted(&self.grid, number, direction, point, bed),
        })
    }
}

/// Whether a bed `bed` metres wide is planted at `point` of the field `number`, whose beds lie `direction` across:
/// the bed the point is in, from one edge to the other at the point's place along it, lies all of it inside the
/// headland.
fn planted(grid: &Grid, number: u16, direction: u16, point: Point, bed: f64) -> bool {
    let across = across(direction);
    let beds = (point.x * across.x + point.y * across.y) / bed;
    (0..=4).all(|quarter| {
        let aside = (beds.floor() + f64::from(quarter) / 4.0 - beds) * bed;
        let there = Point::new(point.x + across.x * aside, point.y + across.y * aside);
        grid.field_at(there) == Some(number)
            && grid
                .inside_by(there)
                .is_some_and(|inside| inside >= HEADLAND)
    })
}

/// Which way each stretch of the `cuts` runs that a field of `grid` lies along, and how long it is, for each
/// field by its number less one: a stretch a field's cell lies just past the reach of, on either side.
fn alongside(grid: &Grid, cuts: &[(Vec<Point>, f64)]) -> Vec<Vec<(f64, f64)>> {
    let mut alongside = vec![Vec::new(); usize::from(grid.count())];
    for (line, reach) in cuts {
        for (from, to) in line.iter().zip(line.iter().skip(1)) {
            let (east, north) = (to.x - from.x, to.y - from.y);
            let length = east.hypot(north);
            if length < 1e-9 {
                continue;
            }
            let (along, aside) = (
                Point::new(east / length, north / length),
                reach + 1.5 * fields::CELL,
            );
            let steps = (length / fields::CELL).ceil().max(1.0) as usize;
            for step in 0..steps {
                let far = (step as f64 + 0.5) * length / steps as f64;
                for side in [-1.0, 1.0] {
                    let beside = Point::new(
                        from.x + along.x * far - along.y * aside * side,
                        from.y + along.y * far + along.x * aside * side,
                    );
                    if let Some(number) = grid.field_at(beside).filter(|number| *number > 0) {
                        alongside[usize::from(number) - 1]
                            .push((north.atan2(east), length / steps as f64));
                    }
                }
            }
        }
    }
    alongside
}

/// The rings round the squares `side` wide centred on `cells`, which lie on a grid of that side: every side of a
/// square with no square beyond it, joined end to end, each ring with its turns only. Read with the even-odd rule
/// they are the squares together, however they are joined where two squares meet at a corner alone.
fn outline(cells: &[Point], side: f64) -> Vec<Vec<Point>> {
    use std::collections::{BTreeMap, BTreeSet};
    let Some(origin) = cells.first().copied() else {
        return Vec::new();
    };
    // squares by whole steps from the first, and their corners in half steps
    let squares: BTreeSet<(i64, i64)> = cells
        .iter()
        .map(|cell| {
            (
                ((cell.x - origin.x) / side).round() as i64,
                ((cell.y - origin.y) / side).round() as i64,
            )
        })
        .collect();
    let mut sides: BTreeMap<(i64, i64), Vec<(i64, i64)>> = BTreeMap::new();
    for &(column, row) in &squares {
        let (west, east, south, north) = (2 * column - 1, 2 * column + 1, 2 * row - 1, 2 * row + 1);
        for (beyond, from, to) in [
            ((column, row - 1), (west, south), (east, south)),
            ((column + 1, row), (east, south), (east, north)),
            ((column, row + 1), (east, north), (west, north)),
            ((column - 1, row), (west, north), (west, south)),
        ] {
            if !squares.contains(&beyond) {
                sides.entry(from).or_default().push(to);
            }
        }
    }
    let mut rings = Vec::new();
    while let Some((&start, _)) = sides.iter().next() {
        let mut ring = vec![start];
        let mut at = start;
        loop {
            let next = {
                let ends = sides
                    .get_mut(&at)
                    .expect("every corner a side reaches has a side on");
                let next = ends
                    .pop()
                    .expect("as many sides leave a corner as reach it");
                if ends.is_empty() {
                    sides.remove(&at);
                }
                next
            };
            if next == start {
                break;
            }
            ring.push(next);
            at = next;
        }
        // its turns only
        let count = ring.len();
        let turns: Vec<Point> = (0..count)
            .filter(|&index| {
                let (before, here, after) = (
                    ring[(index + count - 1) % count],
                    ring[index],
                    ring[(index + 1) % count],
                );
                (here.0 - before.0) * (after.1 - here.1) != (here.1 - before.1) * (after.0 - here.0)
            })
            .map(|index| {
                let (x, y) = ring[index];
                Point::new(
                    origin.x + x as f64 * side / 2.0,
                    origin.y + y as f64 * side / 2.0,
                )
            })
            .collect();
        rings.push(turns);
    }
    rings
}

/// The way a field's beds run: its `long_way`, or the way of the edge it lies along most. That is the way of one
/// of the stretches `alongside` it within `ALONG_WITHIN` of the long way, the one that has the most metres of
/// stretches within `ONE_EDGE` of it, where those are `ALONG_AT_LEAST` metres; the beds take the mean way of
/// those. Never the mean of two edges: a field along a ditch and cut aslant by a dike had its beds at an angle
/// between the two, along neither (Pascal 2026-12-18: "this is weird there still on a angle"). Ways are the same
/// a half turn on, so they are averaged at twice their angle.
fn along_its_edge(long_way: f64, alongside: &[(f64, f64)]) -> f64 {
    let off = |way: f64, from: f64| {
        let off = (way - from).rem_euclid(std::f64::consts::PI);
        off.min(std::f64::consts::PI - off)
    };
    let of_one_edge = |edge: f64| {
        let (mut east, mut north, mut metres) = (0.0, 0.0, 0.0);
        for (way, length) in alongside {
            if off(*way, edge) <= ONE_EDGE.to_radians() {
                east += length * (2.0 * way).cos();
                north += length * (2.0 * way).sin();
                metres += length;
            }
        }
        (metres, 0.5 * f64::atan2(north, east))
    };
    alongside
        .iter()
        .filter(|(way, _)| off(*way, long_way) <= ALONG_WITHIN.to_radians())
        .map(|(way, _)| of_one_edge(*way))
        .filter(|(metres, _)| *metres >= ALONG_AT_LEAST)
        .max_by(|(first, _), (second, _)| first.total_cmp(second))
        .map_or(long_way, |(_, way)| way)
}

/// The way across the beds of a field that is long the way `long_way` (radians counter-clockwise from east), in
/// steps of the half turn: square to its length.
fn direction_across(long_way: f64) -> u16 {
    let half_turn = std::f64::consts::PI;
    let angle = (long_way + half_turn / 2.0).rem_euclid(half_turn);
    ((angle / half_turn * f64::from(DIRECTIONS)).round() as u16) % DIRECTIONS
}

#[cfg(test)]
mod tests {
    use super::*;

    const BED: f64 = 4.0;

    fn bulbs(ring: Vec<Point>) -> Region {
        Region {
            ground: TileKind::Bulbs,
            sixth_count: 0,
            rings: vec![ring],
        }
    }

    /// A field 120 m by 48 m, its long way east.
    fn oblong() -> Region {
        bulbs(vec![
            Point::new(0.0, 0.0),
            Point::new(120.0, 0.0),
            Point::new(120.0, 48.0),
            Point::new(0.0, 48.0),
        ])
    }

    #[test]
    fn the_beds_run_along_the_fields_long_way_inside_a_headland_of_soil() {
        let area = Area::new(&oblong(), &[], BED).expect("a field");
        // long to the east, so across is north: a quarter turn, half of the steps
        let middle = area.at(Point::new(60.0, 24.0), BED).expect("in the field");
        assert_eq!(middle.direction, DIRECTIONS / 2);
        assert!(middle.planted);
        let north = across(middle.direction);
        assert!(north.x.abs() < 1e-9 && (north.y - 1.0).abs() < 1e-9);
        // round the beds a headland: in the field and not planted, at both ends and along both sides
        for (east, north) in [(2.0, 24.0), (118.0, 24.0), (60.0, 1.5), (60.0, 46.5)] {
            let at = area.at(Point::new(east, north), BED).expect("in the field");
            assert!(!at.planted, "{east} {north}");
        }
        // and outside the field is no field
        assert_eq!(area.at(Point::new(60.0, -6.0), BED), None);
    }

    #[test]
    fn a_bed_is_planted_whole_or_not_at_all_and_ends_square_to_its_length() {
        // a field whose one end slants: a bed's end is at one place along it, across its whole width
        let area = Area::new(
            &bulbs(vec![
                Point::new(0.0, 0.0),
                Point::new(160.0, 0.0),
                Point::new(110.0, 50.0),
                Point::new(0.0, 50.0),
            ]),
            &[],
            BED,
        )
        .expect("a field");
        let direction = area
            .at(Point::new(40.0, 25.0), BED)
            .expect("in the field")
            .direction;
        let (across, mut ends) = (across(direction), 0);
        let along = Point::new(across.y, -across.x);
        let at = |beds: f64, far: f64| {
            let point = Point::new(
                across.x * beds * BED + along.x * far,
                across.y * beds * BED + along.y * far,
            );
            area.at(point, BED).is_some_and(|at| at.planted)
        };
        for bed in -40..40 {
            for step in 0..400 {
                let far = f64::from(step) - 200.0;
                let planted: Vec<bool> = [0.05, 0.3, 0.5, 0.7, 0.95]
                    .iter()
                    .map(|share| at(f64::from(bed) + share, far))
                    .collect();
                assert!(
                    planted.iter().all(|here| *here == planted[0]),
                    "bed {bed} at {far}: {planted:?}"
                );
                ends += usize::from(planted[0] != at(f64::from(bed) + 0.5, far + 1.0));
            }
        }
        // each planted bed has two ends, and there are beds
        assert!(ends >= 10 && ends % 2 == 0, "{ends} ends");
    }

    #[test]
    fn a_ditch_and_a_dike_end_a_field_and_a_corner_too_small_is_not_planted() {
        // a ditch along the oblong 10 m from its south side: the strip south of it is 5 m wide inside its reach
        let ditch = (vec![Point::new(-10.0, 10.0), Point::new(130.0, 10.0)], 2.0);
        let area = Area::new(&oblong(), &[ditch], BED).expect("a field");
        assert_eq!(area.at(Point::new(60.0, 4.0), BED), None, "the strip");
        assert_eq!(area.at(Point::new(60.0, 10.0), BED), None, "the ditch");
        // the field north of it has its headland along the ditch, and beds past it
        let by_the_ditch = area.at(Point::new(60.0, 14.0), BED).expect("in the field");
        assert!(!by_the_ditch.planted);
        assert!(area.at(Point::new(60.0, 30.0), BED).unwrap().planted);
        // no tulip stands nearer the ditch's middle than its bank and the headland
        for tenth in 0..480 {
            let north = f64::from(tenth) / 10.0;
            let planted = area
                .at(Point::new(60.0, north), BED)
                .is_some_and(|at| at.planted);
            assert!(
                !planted || north - 10.0 >= 2.0 + HEADLAND,
                "planted {north} m north"
            );
        }
    }

    #[test]
    fn the_beds_of_a_field_whose_outline_leans_run_along_the_ditch_it_lies_by() {
        // a field 150 m by 40 m along a ditch that runs east, its ends cut aslant so that its cells spread a
        // few degrees off the ditch's way
        let leaning = bulbs(vec![
            Point::new(0.0, 0.0),
            Point::new(150.0, 0.0),
            Point::new(190.0, 40.0),
            Point::new(40.0, 40.0),
        ]);
        let alone = Area::new(&leaning, &[], BED).expect("a field");
        let ditch = (vec![Point::new(-20.0, -3.0), Point::new(220.0, -3.0)], 2.0);
        let by_a_ditch = Area::new(&leaning, &[ditch], BED).expect("a field");
        let direction = |area: &Area| {
            area.at(Point::new(95.0, 20.0), BED)
                .expect("in the field")
                .direction
        };
        assert_ne!(direction(&alone), DIRECTIONS / 2, "it leans by itself");
        assert_eq!(direction(&by_a_ditch), DIRECTIONS / 2, "along the ditch");
        // a dike that cuts it aslant as well does not turn the beds off the ditch, which is the longer
        let dike = (vec![Point::new(120.0, -40.0), Point::new(220.0, 60.0)], 2.0);
        let ditch = (vec![Point::new(-20.0, -3.0), Point::new(220.0, -3.0)], 2.0);
        let by_both = Area::new(&leaning, &[ditch, dike], BED).expect("a field");
        assert_eq!(direction(&by_both), DIRECTIONS / 2, "not between the two");
        // a ditch across its end does not turn the beds across the field
        let across = (vec![Point::new(-3.0, -20.0), Point::new(-3.0, 60.0)], 2.0);
        let by_its_end = Area::new(&leaning, &[across], BED).expect("a field");
        assert_eq!(direction(&by_its_end), direction(&alone));
    }

    #[test]
    fn a_way_across_is_square_to_the_long_way_whichever_end_it_is_told_from() {
        assert_eq!(direction_across(0.0), DIRECTIONS / 2);
        assert_eq!(direction_across(std::f64::consts::PI), DIRECTIONS / 2);
        assert_eq!(direction_across(std::f64::consts::FRAC_PI_2), 0);
        assert_eq!(direction_across(-std::f64::consts::FRAC_PI_2), 0);
        let step = std::f64::consts::PI / f64::from(DIRECTIONS);
        assert_eq!(direction_across(-0.4 * step), DIRECTIONS / 2);
        assert_eq!(
            direction_across(std::f64::consts::FRAC_PI_2 - 0.4 * step),
            0
        );
    }
}
