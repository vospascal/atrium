//! Borders: a grown border (a river bank, a coast, a wood edge) is smooth and a
//! laid-out one (a fence, a hedge, a verge) is straight, and neither crosses a
//! line, a pond or another border, or comes nearer to one than it did.
//!
//! The big checks run over the eighteen sketches and the three demo maps of
//! `art/map/tiles` and over the start maps of twelve seeds at 30 by 26, laid out
//! once and shared by the tests (the start maps with the start tests too, see
//! `fixtures::started_layouts`).

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use super::*;
use crate::api::hex_at;
use crate::fixtures::started_layouts;
use crate::kinds::{rules, Role};
use crate::layout::curve;
use crate::layout::path::CrossingKind;
use crate::layout::TreeClass;
use crate::meet::{is_laid_out, Border};
use crate::parallel::in_parallel;

/// A map of `columns` by `rows` hexes, each of the kind `kind_of` says for its (q, r).
pub(super) fn patch_of(columns: i32, rows: i32, kind_of: impl Fn(i32, i32) -> TileKind) -> TileMap {
    let mut tiles = BTreeMap::new();
    for row in 0..rows {
        for column in 0..columns {
            let hex = hex_at(row, column);
            tiles.insert(hex, Tile::plain(kind_of(hex.q, hex.r)));
        }
    }
    TileMap::from_tiles(tiles)
}

/// The one chain of a map of a lake and a pasture: the shore, with reeds.
fn the_shore(layout: &Layout) -> &Chain {
    let shores: Vec<&Chain> = layout
        .chains
        .iter()
        .filter(|chain| chain.border == Some(Border::Reeds))
        .collect();
    assert_eq!(shores.len(), 1, "{} shores", shores.len());
    shores[0]
}

/// How far the farthest point of `points` is from the straight line that fits
/// them best (least squares), leaving out the first and last 35 m of them, where a
/// chain is held to its end node.
fn farthest_off_the_fit(points: &[Point]) -> f64 {
    let mut kept = Vec::new();
    let mut walked = 0.0;
    let total: f64 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            walked += point.distance(points[index - 1]);
        }
        if walked >= 35.0 && walked <= total - 35.0 {
            kept.push(*point);
        }
    }
    let count = kept.len() as f64;
    let centre = kept
        .iter()
        .fold(Point::new(0.0, 0.0), |sum, point| sum + *point)
        * (1.0 / count);
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for point in &kept {
        let offset = *point - centre;
        (xx, yy, xy) = (
            xx + offset.x * offset.x,
            yy + offset.y * offset.y,
            xy + offset.x * offset.y,
        );
    }
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    kept.iter()
        .map(|point| {
            let offset = *point - centre;
            (offset.x * angle.sin() - offset.y * angle.cos()).abs()
        })
        .fold(0.0, f64::max)
}

/// The biggest turn, in degrees, between the stretch of `step` samples before
/// a sample and the stretch of `step` after it: at 1.5 m a sample the warp's
/// small octave turns a line by tens of degrees, and a corner is something
/// bigger than that.
fn biggest_turn(points: &[Point], step: usize) -> f64 {
    (step..points.len().saturating_sub(step))
        .map(|at| {
            let (before, after) = (
                points[at] - points[at - step],
                points[at + step] - points[at],
            );
            let cosine = (before.x * after.x + before.y * after.y)
                / (before.length() * after.length()).max(1e-12);
            cosine.clamp(-1.0, 1.0).acos().to_degrees()
        })
        .fold(0.0, f64::max)
}

/// What a grown chain was before it was smoothed: its spline through the
/// doors, warped.
fn as_it_was(map: &TileMap, seed: u64, chain: &Chain) -> Vec<Point> {
    let warp = warp_of(map, seed);
    curve::sample(&chain.control, chain.closed)
        .points
        .into_iter()
        .map(|point| warp.apply(point))
        .collect()
}

/// Samples of a smoothed chain that are 20 m of it: they are 1.5 m apart.
const TWENTY_METRES: usize = 13;

/// A shore that steps down one row every two tiles across: water to the
/// north of it and pasture to the south.
fn staircase_map() -> TileMap {
    let mut tiles = BTreeMap::new();
    for row in 0..18 {
        for column in 0..30 {
            let kind = if row < column / 2 + 1 {
                TileKind::Lake
            } else {
                TileKind::Pasture
            };
            tiles.insert(hex_at(row, column), Tile::plain(kind));
        }
    }
    TileMap::from_tiles(tiles)
}

#[test]
fn a_shore_that_steps_down_one_row_every_two_tiles_becomes_a_slope() {
    let map = staircase_map();
    for seed in 1..=4 {
        let layout = Layout::new(&map, seed);
        let shore = the_shore(&layout);
        assert!(!shore.closed);
        let was = as_it_was(&map, seed, shore);
        let before = farthest_off_the_fit(&was);
        let after = farthest_off_the_fit(&shore.line);
        assert!(before > 11.0, "seed {seed}: it was only {before} m off");
        assert!(after <= 8.0, "seed {seed}: {after} m off its best-fit line");
        // A slope: from 20 m of it to the next 20 m it turns by at most 45 degrees, the
        // warp's own wobble, where the steps turned it by 80, and by under 0.6 of what they did.
        // Not the 45 m at each end, where the chain is held to its node and
        // turns to meet it.
        let inside = |points: &[Point]| biggest_turn(&points[30..points.len() - 30], TWENTY_METRES);
        let (turn, turn_before) = (inside(&shore.line), inside(&was));
        assert!(turn <= 45.0, "seed {seed}: a corner of {turn} degrees");
        assert!(
            turn < turn_before * 0.6,
            "seed {seed}: {turn} degrees, it was {turn_before}"
        );
    }
}

/// How far along an axis of the hex grid a hex is: constant along that axis.
type Level = fn(i32, i32) -> i32;

#[test]
fn a_shore_along_each_of_the_three_hex_axes_stays_within_two_metres_of_where_it_was() {
    // Lines of constant r, of constant q and of constant q + r are the three axes.
    let axes: [(&str, Level); 3] = [
        ("along a row", |_, r| r),
        ("along constant q", |q, _| q),
        ("along constant q + r", |q, r| q + r),
    ];
    for (name, level) in axes {
        let map = patch_of(14, 14, |q, r| {
            if level(q, r) < level(5, 5) {
                TileKind::Lake
            } else {
                TileKind::Pasture
            }
        });
        for seed in 1..=3 {
            let layout = Layout::new(&map, seed);
            let shore = the_shore(&layout);
            let was = as_it_was(&map, seed, shore);
            let moved = shore
                .line
                .iter()
                .map(|point| point.distance_to_line(&was, false))
                .fold(0.0, f64::max);
            assert!(moved < 2.0, "{name}, seed {seed}: it moved {moved} m");
        }
    }
}

/// One map, laid out.
pub(super) struct Case {
    pub(super) name: String,
    pub(super) map: &'static TileMap,
    pub(super) seed: u64,
    pub(super) layout: &'static Layout,
}

/// The eighteen sketches and the three demo maps of `art/map/tiles`, and the start maps of twelve
/// seeds at 30 by 26.
pub(super) fn cases() -> &'static [Case] {
    static CASES: OnceLock<Vec<Case>> = OnceLock::new();
    CASES.get_or_init(|| {
        let folder = format!("{}/../../art/map/tiles", env!("CARGO_MANIFEST_DIR"));
        let mut names: Vec<String> = std::fs::read_dir(format!("{folder}/sketches"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "map"))
            .map(|path| format!("sketches/{}", path.file_stem().unwrap().to_string_lossy()))
            .collect();
        names.sort();
        assert_eq!(names.len(), 18, "{names:?}");
        names.extend(
            ["ditch-between-fields", "hills", "lake-wood-heath"]
                .into_iter()
                .map(str::to_owned),
        );
        // The maps live as long as the tests, which all read them: they are leaked, once.
        let mut cases: Vec<Case> = in_parallel(&names, |name| {
            let text = std::fs::read_to_string(format!("{folder}/{name}.map")).unwrap();
            let map: &'static TileMap = Box::leak(Box::new(TileMap::parse(&text).unwrap()));
            let layout: &'static Layout = Box::leak(Box::new(Layout::new(map, 3)));
            Case {
                name: name.clone(),
                map,
                seed: 3,
                layout,
            }
        });
        cases.extend(
            started_layouts()
                .iter()
                .filter(|laid| (laid.columns, laid.rows) == (30, 26))
                .map(|laid| Case {
                    name: format!("start map {}", laid.seed),
                    map: &laid.map,
                    seed: laid.seed,
                    layout: &laid.layout,
                }),
        );
        cases
    })
}

#[test]
fn the_end_nodes_of_every_free_chain_stay_where_the_warp_puts_them_and_chains_that_share_one_meet()
{
    for case in cases() {
        let warp = warp_of(case.map, case.seed);
        let mut ends: Vec<(usize, Point)> = Vec::new();
        for (index, chain) in case.layout.chains.iter().enumerate() {
            if chain.closed {
                continue;
            }
            let (first, last) = (chain.line[0], *chain.line.last().unwrap());
            if chain.border.is_some() {
                // A free chain starts and ends at its nodes, warped as they always were.
                for (end, node) in [
                    (first, chain.control[0]),
                    (last, *chain.control.last().unwrap()),
                ] {
                    let off = end.distance(warp.apply(node));
                    assert!(
                        off < 1e-6,
                        "{}: an end node of a {:?} chain is {off} m from its warped node",
                        case.name,
                        chain.border,
                    );
                }
            }
            ends.push((index, first));
            ends.push((index, last));
        }
        // Two ends within a metre of each other are the same node: they are the same point.
        for (number, (first_chain, first)) in ends.iter().enumerate() {
            for (second_chain, second) in &ends[number + 1..] {
                let apart = first.distance(*second);
                if first_chain != second_chain && apart < 1.0 {
                    assert!(
                        apart < 1e-6,
                        "{}: two chains end {apart} m apart",
                        case.name
                    );
                }
            }
        }
    }
}

/// Whether two segments cross where neither of them ends.
fn cross(first: (Point, Point), second: (Point, Point)) -> bool {
    let along_first = first.1 - first.0;
    let along_second = second.1 - second.0;
    let denominator = along_first.x * along_second.y - along_first.y * along_second.x;
    // Segments that run along one another (a border shared by two rings) do not cross.
    if denominator.abs() < 1e-9 * along_first.length() * along_second.length() {
        return false;
    }
    let between = second.0 - first.0;
    let on_first = (between.x * along_second.y - between.y * along_second.x) / denominator;
    let on_second = (between.x * along_first.y - between.y * along_first.x) / denominator;
    let inside = |value: f64| value > 1e-9 && value < 1.0 - 1e-9;
    inside(on_first) && inside(on_second)
}

/// The segments of a polyline, with the closing one when it is closed.
fn segments(points: &[Point], closed: bool) -> Vec<(Point, Point)> {
    let mut segments: Vec<(Point, Point)> =
        points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if closed && points.len() > 2 {
        segments.push((points[points.len() - 1], points[0]));
    }
    segments
}

/// The distance between two segments: nothing where they cross.
fn between(first: (Point, Point), second: (Point, Point)) -> f64 {
    if cross(first, second) {
        return 0.0;
    }
    [
        first.0.distance_to_segment(second.0, second.1),
        first.1.distance_to_segment(second.0, second.1),
        second.0.distance_to_segment(first.0, first.1),
        second.1.distance_to_segment(first.0, first.1),
    ]
    .into_iter()
    .fold(f64::INFINITY, f64::min)
}

/// A segment cut into pieces of at most 4 m.
fn pieces(segment: (Point, Point)) -> Vec<(Point, Point)> {
    let count = (segment.0.distance(segment.1) / 4.0).ceil().max(1.0) as usize;
    let at = |number: usize| segment.0 + (segment.1 - segment.0) * (number as f64 / count as f64);
    (0..count).map(|piece| (at(piece), at(piece + 1))).collect()
}

/// Segments in a grid of 24 m cells, to find the ones near a segment.
struct Grid {
    cells: HashMap<(i64, i64), Vec<usize>>,
    segments: Vec<(Point, Point)>,
}

const CELL: f64 = 24.0;

impl Grid {
    fn new(segments: Vec<(Point, Point)>) -> Grid {
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (index, segment) in segments.iter().enumerate() {
            for cell in Grid::cells_of(*segment, 0.0) {
                cells.entry(cell).or_default().push(index);
            }
        }
        Grid { cells, segments }
    }

    fn cells_of(segment: (Point, Point), margin: f64) -> Vec<(i64, i64)> {
        let low = |first: f64, second: f64| ((first.min(second) - margin) / CELL).floor() as i64;
        let high = |first: f64, second: f64| ((first.max(second) + margin) / CELL).floor() as i64;
        let x_range = low(segment.0.x, segment.1.x)..=high(segment.0.x, segment.1.x);
        let y_range = low(segment.0.y, segment.1.y)..=high(segment.0.y, segment.1.y);
        x_range
            .flat_map(|x| y_range.clone().map(move |y| (x, y)))
            .collect()
    }

    /// The indices of the segments that may be within `margin` of `segment`.
    fn near(&self, segment: (Point, Point), margin: f64) -> Vec<usize> {
        let mut found: Vec<usize> = Grid::cells_of(segment, margin)
            .into_iter()
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// The first two polylines (or one, twice) that cross where neither ends, as
/// their indices. Two segments that follow one another on one polyline do not count.
fn first_crossing(polylines: &[(Vec<Point>, bool)]) -> Option<(usize, usize)> {
    let mut flat: Vec<(Point, Point)> = Vec::new();
    let mut owner: Vec<(usize, usize, usize)> = Vec::new();
    for (index, (points, closed)) in polylines.iter().enumerate() {
        let own = segments(points, *closed);
        let count = own.len();
        for (number, segment) in own.into_iter().enumerate() {
            flat.push(segment);
            owner.push((index, number, count));
        }
    }
    let grid = Grid::new(flat.clone());
    for (index, segment) in flat.iter().enumerate() {
        for other in grid.near(*segment, 0.0) {
            if other <= index {
                continue;
            }
            let (first, number, count) = owner[index];
            let (second, other_number, _) = owner[other];
            let follows = first == second
                && (other_number - number == 1
                    || (polylines[first].1 && number == 0 && other_number + 1 == count));
            if !follows && cross(*segment, grid.segments[other]) {
                return Some((first, second));
            }
        }
    }
    None
}

#[test]
fn no_two_chains_cross_and_no_chain_crosses_itself() {
    for case in cases() {
        let polylines: Vec<(Vec<Point>, bool)> = case
            .layout
            .chains
            .iter()
            .map(|chain| (chain.line.clone(), chain.closed))
            .collect();
        if let Some((first, second)) = first_crossing(&polylines) {
            panic!(
                "{}: chain {first} ({:?}) crosses chain {second} ({:?})",
                case.name, case.layout.chains[first].border, case.layout.chains[second].border
            );
        }
    }
}

/// How far a free chain keeps from a line (beyond half its width) and from a pond.
const LINE_CLEARANCE: f64 = 2.0;
const POND_CLEARANCE: f64 = 2.0;
/// How near a point of the doors of a laid-out chain lies to a line or a pond for the chain to meet
/// it there (end on it, or cross it at a door), and the angle a fence leaves it at, in degrees: near
/// a meeting a fence may come to a piece of the obstacle as near as that angle puts it, which is the
/// distance along the obstacle times its sine (`chains/obstacles.rs`).
const MEETING: f64 = 2.0;
const LEAVES_AT: f64 = 20.0;

/// Whether every free chain of `case` keeps clear of lines and ponds by two metres or as near as it
/// was (see the test), or the first that does not.
fn free_chains_keep_clear(case: &Case) -> Result<(), String> {
    let layout = &case.layout;
    // What is in the way: pieces of lines and pond outlines, each with how far to keep and
    // which line or pond it is of.
    let mut in_the_way: Vec<((Point, Point), f64, usize)> = Vec::new();
    for (owner, line) in layout.lines.iter().enumerate() {
        for segment in segments(&line.points, line.closed) {
            for piece in pieces(segment) {
                in_the_way.push((piece, line.width / 2.0 + LINE_CLEARANCE, owner));
            }
        }
    }
    for (pond, owner) in layout.ponds.iter().zip(layout.lines.len()..) {
        for segment in segments(&pond.outline, true) {
            in_the_way.push((segment, POND_CLEARANCE, owner));
        }
    }
    let grid = Grid::new(in_the_way.iter().map(|(segment, _, _)| *segment).collect());
    for chain in layout.chains.iter().filter(|chain| chain.border.is_some()) {
        // Where it ran before: the doors' polyline of a laid-out chain, the
        // warped spline of a grown one. How it was drawn says which it is: a
        // fence round a patch of one or two tiles is grown.
        let laid_out = chain.drawn.is_some();
        let was: Vec<(Point, Point)> = if laid_out {
            segments(&chain.control, chain.closed)
        } else {
            segments(&as_it_was(case.map, case.seed, chain), chain.closed)
        };
        // The doors of a laid-out chain that lie on a line or a pond, and which.
        let mut meetings: Vec<(Point, usize)> = Vec::new();
        if laid_out {
            for door in &chain.control {
                for index in grid.near((*door, *door), MEETING) {
                    let (obstacle, _, owner) = in_the_way[index];
                    if door.distance_to_segment(obstacle.0, obstacle.1) <= MEETING
                        && !meetings.contains(&(*door, owner))
                    {
                        meetings.push((*door, owner));
                    }
                }
            }
        }
        let was_grid = Grid::new(was);
        for segment in segments(&chain.line, chain.closed) {
            for index in grid.near(segment, 4.0) {
                let (obstacle, clearance, owner) = in_the_way[index];
                let apart = between(segment, obstacle);
                if apart >= clearance - 0.05 {
                    continue;
                }
                // Nearer than it has to be kept: then no nearer than it was
                // to this piece (where a chain ends on a line, it was at the line),
                // and, for a laid-out chain, no nearer than a fence that leaves the
                // obstacle at `LEAVES_AT` from a meeting would be.
                let mut before = was_grid
                    .near(obstacle, clearance + 8.0)
                    .into_iter()
                    .map(|old| between(was_grid.segments[old], obstacle))
                    .fold(f64::INFINITY, f64::min);
                for (door, meeting_owner) in &meetings {
                    if *meeting_owner == owner {
                        let along = door.distance_to_segment(obstacle.0, obstacle.1);
                        before = before.min(along * LEAVES_AT.to_radians().sin());
                    }
                }
                if apart < before.min(clearance) - 0.05 {
                    return Err(format!(
                        "{}: a {:?} chain is {apart:.2} m from a piece of a line or pond that asks \
                         {clearance:.2} m, and it may be {:.2} m from it",
                        case.name,
                        chain.border,
                        before.min(clearance),
                    ));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn a_free_chain_keeps_clear_of_lines_and_ponds_by_two_metres_or_as_near_as_it_was() {
    // Every map is its own job.
    for checked in in_parallel(cases(), free_chains_keep_clear) {
        checked.unwrap_or_else(|failure| panic!("{failure}"));
    }
}

#[test]
fn the_rings_of_every_region_are_simple_and_cross_no_other_ring_and_go_the_right_way_round() {
    for case in cases() {
        let mut rings: Vec<(Vec<Point>, bool)> = Vec::new();
        for region in &case.layout.regions {
            for ring in &region.rings {
                rings.push((ring.clone(), true));
            }
        }
        if let Some((first, second)) = first_crossing(&rings) {
            let owners: Vec<(TileKind, usize)> = case
                .layout
                .regions
                .iter()
                .flat_map(|region| (0..region.rings.len()).map(move |ring| (region.ground, ring)))
                .collect();
            panic!(
                "{}: ring {first} of {:?} crosses ring {second} of {:?}",
                case.name, owners[first], owners[second]
            );
        }
        for region in &case.layout.regions {
            let outer: Vec<&Vec<Point>> = region
                .rings
                .iter()
                .filter(|ring| ring_area(ring) > 0.0)
                .collect();
            assert!(
                !outer.is_empty(),
                "{}: {:?} has no outer ring",
                case.name,
                region.ground
            );
            assert!(
                region_area(region) > 0.0,
                "{}: {:?}",
                case.name,
                region.ground
            );
            // A hole (clockwise) lies inside a ring that goes counter-clockwise.
            for hole in region.rings.iter().filter(|ring| ring_area(ring) < 0.0) {
                assert!(
                    outer
                        .iter()
                        .any(|ring| hole.iter().any(|point| point.inside(&[(*ring).clone()]))),
                    "{}: a hole of {:?} is outside every outer ring",
                    case.name,
                    region.ground
                );
            }
        }
    }
}

/// The regions a point is inside of.
fn regions_at(layout: &Layout, point: Point) -> Vec<&Region> {
    layout
        .regions
        .iter()
        .filter(|region| point.inside(&region.rings))
        .collect()
}

/// How many trees, pools and reed clumps of `case` stand in a region of the right ground, or the
/// first that does not.
fn things_stand_on_the_right_ground(case: &Case) -> Result<(usize, usize, usize), String> {
    let layout = &case.layout;
    for tree in &layout.trees {
        let regions = regions_at(layout, tree.point);
        if regions.is_empty() {
            return Err(format!("{}: a tree outside every region", case.name));
        }
        // The row of a lane stands where the lane is, on any land; the rest
        // grow in a kind that says it grows trees.
        let right = regions.iter().any(|region| match tree.class {
            TreeClass::Row => matches!(rules(region.ground).role, Role::Ground(_)),
            _ => rules(region.ground).trees.is_some(),
        });
        if !right {
            return Err(format!(
                "{}: a {:?} tree in {:?}",
                case.name,
                tree.class,
                regions
                    .iter()
                    .map(|region| region.ground)
                    .collect::<Vec<_>>()
            ));
        }
    }
    for pool in &layout.pools {
        if !regions_at(layout, pool.centre)
            .iter()
            .any(|region| region.ground == pool.source)
        {
            return Err(format!(
                "{}: a pool of {:?} outside its ground",
                case.name, pool.source
            ));
        }
    }
    for reed in &layout.reeds {
        let in_open_water = regions_at(layout, *reed)
            .iter()
            .any(|region| matches!(rules(region.ground).role, Role::OpenWater(_)));
        if in_open_water {
            return Err(format!("{}: reeds in open water at {reed:?}", case.name));
        }
    }
    Ok((layout.trees.len(), layout.pools.len(), layout.reeds.len()))
}

#[test]
fn every_tree_pool_and_reed_clump_is_in_a_region_of_the_right_ground() {
    let (mut trees, mut pools, mut reeds) = (0, 0, 0);
    // Every map is its own job.
    for checked in in_parallel(cases(), things_stand_on_the_right_ground) {
        let (map_trees, map_pools, map_reeds) =
            checked.unwrap_or_else(|failure| panic!("{failure}"));
        trees += map_trees;
        pools += map_pools;
        reeds += map_reeds;
    }
    assert!(
        trees > 500 && pools > 5 && reeds > 100,
        "{trees} trees, {pools} pools, {reeds} reeds"
    );
}

#[test]
fn a_fence_between_two_fields_in_a_mixed_parcel_row_is_one_straight_stretch_with_no_arrow_head() {
    // Pasture in the four columns to the west and hay in the four to the east:
    // each row of hexes is shifted half a hex from the one above, so the doors
    // between the two fields zigzag, and the fence between them does not.
    let map = patch_of(8, 12, |q, r| {
        if q + r / 2 < 4 {
            TileKind::Pasture
        } else {
            TileKind::Hay
        }
    });
    for seed in 1..=4 {
        let layout = Layout::new(&map, seed);
        let fences: Vec<&Chain> = layout
            .chains
            .iter()
            .filter(|chain| chain.border == Some(Border::Fence) && !chain.closed)
            .collect();
        assert_eq!(fences.len(), 1, "seed {seed}: {} fences", fences.len());
        let fence = fences[0];
        let zigzag = biggest_turn(&fence.control, 1);
        assert!(
            zigzag > 40.0,
            "seed {seed}: the doors turn only {zigzag} degrees"
        );
        // One stretch from node to node: two points, through the nodes.
        assert_eq!(fence.line.len(), 2, "seed {seed}: {:?}", fence.line);
        assert_eq!(fence.line[0], fence.control[0], "seed {seed}");
        assert_eq!(fence.line[1], *fence.control.last().unwrap(), "seed {seed}");
        for point in &fence.control {
            // Every door is within the width of the zigzag of doors (14.7 m) of the fence.
            let off = point.distance_to_line(&fence.line, false);
            assert!(off < 15.0, "seed {seed}: a door {off} m off");
        }
    }
}

#[test]
fn every_laid_out_border_runs_in_straight_stretches_and_has_no_more_corners_than_doors() {
    let mut laid_out = 0;
    for case in cases() {
        for chain in &case.layout.chains {
            // A chain along a line has no border of its own: the line is the border.
            // A lone field of one or two tiles is not laid out either, it is grown.
            if chain.border.is_none()
                || chain.drawn.is_none()
                || !is_laid_out(chain.grounds.0, chain.grounds.1)
            {
                continue;
            }
            laid_out += 1;
            assert!(
                chain.line.len() <= chain.control.len(),
                "{}: {} corners of {} doors",
                case.name,
                chain.line.len(),
                chain.control.len()
            );
            // A stretch is longer than a spline's sample is, or it is no stretch.
            for pair in chain.line.windows(2) {
                assert!(pair[0].distance(pair[1]) > 4.0, "{}", case.name);
            }
        }
    }
    assert!(laid_out > 50, "only {laid_out} laid-out chains");
}

#[test]
fn every_gate_is_on_the_fence_or_hedge_it_goes_through() {
    let mut gates = 0;
    for case in cases() {
        let Some(path) = case.layout.paths.first() else {
            continue;
        };
        for crossing in path
            .crossings
            .iter()
            .filter(|crossing| crossing.kind == CrossingKind::Gate)
        {
            gates += 1;
            let on_a_border = case.layout.chains.iter().any(|chain| {
                matches!(chain.border, Some(Border::Fence | Border::Hedge))
                    && crossing.point.distance_to_line(&chain.line, chain.closed) < 1e-6
            });
            assert!(
                on_a_border,
                "{}: a gate at {:?} is on no fence",
                case.name, crossing.point
            );
        }
    }
    assert!(gates > 10, "only {gates} gates");
}
