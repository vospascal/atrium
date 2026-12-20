//! The low-water channel of a creek of the sea sheltered from the open sea: the one narrow winding channel of
//! water a few metres wide that crosses a ria's mud at low water, with the mud banks dry beside it (the
//! photographs of the Helford's creeks at low water, `docs/coast-look-references.md`, section 10; the upper
//! Helford "runs dry ... except for a narrow channel", `docs/cornwall-coast-figures.md`, section 8). The sea's bed
//! is made for high water, as deep as it is far from land, so a creek a few tens of metres across is under the
//! tide's range everywhere and dried to flat mud with no water left in it.
//!
//! What runs: the water each cell of the creek's mud holds between high and low water (`Surface::sea_mud`), which
//! leaves on the ebb at its peak at pi times that prism over the tide's period, as a zwin's marsh's does
//! (`beach.rs`) and the sea's sand round a river's mouth does (`drainage.rs`); and each stream and marsh creek that
//! ends in the mud, its own discharge. Where it runs: down the bed to where the sea keeps water at low tide, flooded
//! back up from there (a priority flood, Barnes, Lehman and Mulla 2014), or to the map's rim, past which the sea goes
//! on. The bed is as deep as it is far from land, so that way is the creek's middle line between its two shores,
//! the honest path its channel winds about. How big: as `drainage.rs`, the ebb's peak at the speed at which a tidal
//! channel neither grows nor fills (`SCOURING_SPEED`; Friedrichs 1995 found the same about 1 m/s in channels
//! sheltered from waves, in mud as in sand), `WIDE_FOR_DEEP` times as wide as deep, its floor as deep below the mud
//! as its water and no deeper than that below low water. Where the mud lies so high that the floor is above low
//! water, a channel fed by a stream or a creek holds the stream's trickle (`tidal::TRICKLE`) at low tide; one fed by
//! the mud's own ebb alone drains dry, as Port Navas "dries entirely except for a pool at its entrance".
//!
//! How it winds: from side to side in bends `BEND_LONG` of its widths long (Leopold and Wolman's meander
//! wavelength, as a zwin's), swinging as far either way as their meander's amplitude says (`swing`), each bend a
//! little longer or shorter and swinging less or more than the last (`BEND_LENGTHS`, `BEND_SWINGS`), never so far
//! that its cut comes within `KEEP_OFF` of the shore, and starting and ending on the line at its head and where it
//! joins another channel.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f64::consts::PI;

use crate::kinds::{rules, LineFamily, Role, TIDE_RANGE_METRES};
use crate::layout::lines::{Flow, Line};
use crate::point::{smoothstep, Point};

use super::drainage::{
    carve, in_steps, Carved, Held, Stretch, DEEPEST, LEAST_FLOW, SHOALING, STEEPEST_SIDE,
    WIDE_FOR_DEEP,
};
use super::scour::{Grid, CELL, SCOURING_SPEED, TIDE_PERIOD_SECONDS};
use super::tidal::{takes_the_tide, MUD_REACH, STRAND_DOWN, TRICKLE};
use super::Surface;

/// How much of the sea's bed is to be mud (`Surface::sea_mud`) for its ebb to run down a creek's channel: more mud
/// than sand, a creek sheltered from the open sea.
const MUDDY: f64 = 0.5;

/// Every how many cells of the grid the share of the sea's bed that is mud is read, between them as the four round
/// have it: every 16 m, a half of the 30 m over which mud gives way to sand (`MUD_BLEND`).
const MUD_EVERY: usize = 4;

/// How long a bend is, in the channel's widths: a channel's usual 10 to 14 (Leopold and Wolman 1960, meander
/// wavelength 10.9 widths), as a zwin's (`beach.rs`).
const BEND_LONG: f64 = 12.0;

/// How far a bend swings either way from the creek's middle line: half the meander's amplitude from one side to
/// the other, 2.7 w^1.1 in feet (Leopold and Wolman 1960), 3.04 w^1.1 in metres, which is 3.4 widths for a channel
/// 3 m wide.
fn swing(wide: f64) -> f64 {
    0.5 * 3.04 * wide.powf(1.1)
}

/// How much longer or shorter each bend is than `BEND_LONG`, and how much of `swing` each swings, at the least and
/// the most: a train of bends is not even. By eye: no figure was found for a tidal creek's.
const BEND_LENGTHS: (f64, f64) = (0.7, 1.3);
const BEND_SWINGS: (f64, f64) = (0.5, 1.0);

/// How far from the shore a channel's cut keeps at the least, in metres: off the strand under a wood
/// (`tidal::STRAND_DOWN`), the mud's edge.
const KEEP_OFF: f64 = STRAND_DOWN;

/// How far apart the points of a channel's line are, in metres, as it is wound.
const STEP: f64 = 2.0;

/// How many cells up and down a channel the cells it runs through are averaged over for its middle line, so that it
/// follows the creek and not the cells' steps of 45 degrees.
const SMOOTHING: usize = 4;

/// A salt for the hash that picks which way a channel's first bend swings.
const SIDE_SALT: u64 = 0x6c6f_7777_6174;

/// One cell of the grid the water is run down.
#[derive(Clone, Copy, PartialEq)]
enum Cell {
    /// Off the map, past which the sea goes on.
    Off,
    /// Land, or water that is not the sea's.
    Dry,
    /// The sea, with its bed's height, whether its bed is a sheltered creek's mud and whether the sea keeps water
    /// on it at low tide: below low water, or in a pool it holds (a beach's trough up to the sill of its muis).
    Sea { height: f64, muddy: bool, wet: bool },
}

/// A channel's line: the cells it runs through from its head down, and where it ends.
struct Course {
    cells: Vec<usize>,
    /// Where it begins: the end of the line that feeds it, or the middle of its first cell.
    head: Point,
    /// The course whose cell it ends on, where it joins it; `None` where it runs into the sea.
    joins: Option<usize>,
}

/// A channel's line as it is laid: its points, and at each how much it carries, whether a line feeds it, and how
/// far it is down it to the sea.
struct Laid {
    points: Vec<Point>,
    flows: Vec<f64>,
    fed: Vec<bool>,
    to_the_sea: Vec<f64>,
    /// How deep the sea's bed is below high water where it comes out in the sea.
    sea_bed: f64,
}

/// The channels of the creeks of `surface` sheltered from the open sea, down their mud to where the sea keeps water
/// at low tide, from their own ebb and from those of `lines` that end in them; `None` on a map with no sheltered
/// shore of the sea, or none that carries enough to keep a channel. The map lies inside `bounds`.
pub(super) fn carved(surface: &Surface, lines: &[Line], bounds: (Point, Point)) -> Option<Carved> {
    let sheltered = surface.tidal.sheltered_shores.segments();
    if sheltered.is_empty() {
        return None;
    }
    // the box round the sheltered shores and as far out as their mud reaches, inside the map
    let (low, high) = sheltered.iter().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(low, high), segment| {
            (
                Point::new(
                    low.x.min(segment.start.x.min(segment.end.x)),
                    low.y.min(segment.start.y.min(segment.end.y)),
                ),
                Point::new(
                    high.x.max(segment.start.x.max(segment.end.x)),
                    high.y.max(segment.start.y.max(segment.end.y)),
                ),
            )
        },
    );
    let grid = Grid::round(
        Point::new(
            (low.x - MUD_REACH).max(bounds.0.x),
            (low.y - MUD_REACH).max(bounds.0.y),
        ),
        Point::new(
            (high.x + MUD_REACH).min(bounds.1.x),
            (high.y + MUD_REACH).min(bounds.1.y),
        ),
    )?;
    let (columns, rows) = (grid.columns, grid.rows);
    let centre = |index: usize| grid.centre(index);

    // the share of the sea's bed that is mud, read every `MUD_EVERY` cells and between them as the nearest four
    // have it: it changes over tens of metres (`MUD_BLEND`) and is the dearest of a cell's reads by far
    let node_columns = (columns - 1).div_ceil(MUD_EVERY) + 1;
    let node_rows = (rows - 1).div_ceil(MUD_EVERY) + 1;
    let node = |index: usize| {
        let (column, row) = (index % node_columns, index / node_columns);
        grid.origin
            + Point::new(
                ((column * MUD_EVERY) as f64 + 0.5) * CELL,
                ((row * MUD_EVERY) as f64 + 0.5) * CELL,
            )
    };
    let mud: Vec<f64> = crate::parallel::in_parallel(
        &crate::parallel::runs(node_columns * node_rows, 64),
        |run| {
            run.clone()
                .map(|index| surface.sea_mud(node(index)))
                .collect::<Vec<_>>()
        },
    )
    .into_iter()
    .flatten()
    .collect();
    let mud_at = |index: usize| {
        let (column, row) = (index % columns, index / columns);
        let (x, y) = (
            column as f64 / MUD_EVERY as f64,
            row as f64 / MUD_EVERY as f64,
        );
        let (left, top) = (
            (x.floor() as usize).min(node_columns - 2),
            (y.floor() as usize).min(node_rows - 2),
        );
        let (across, down) = (x - left as f64, y - top as f64);
        let at = |column: usize, row: usize| mud[row * node_columns + column];
        (at(left, top) * (1.0 - across) + at(left + 1, top) * across) * (1.0 - down)
            + (at(left, top + 1) * (1.0 - across) + at(left + 1, top + 1) * across) * down
    };
    // each cell's own, so read on every core, in runs kept in order
    let cell_at = |index: usize| {
        let point = centre(index);
        match surface.ground(point) {
            None => Cell::Off,
            Some(ground) => match rules(ground).role {
                Role::OpenWater(bed) if bed.sea => match surface.height(point) {
                    Some(height) if height < 0.0 => Cell::Sea {
                        height,
                        muddy: mud_at(index) >= MUDDY,
                        wet: -height - surface.fall_at_most(point, -height) >= TRICKLE,
                    },
                    _ => Cell::Dry,
                },
                _ => Cell::Dry,
            },
        }
    };
    let cells: Vec<Cell> =
        crate::parallel::in_parallel(&crate::parallel::runs(grid.count(), 256), |run| {
            run.clone().map(cell_at).collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
    if !cells
        .iter()
        .any(|cell| matches!(cell, Cell::Sea { muddy: true, .. }))
    {
        return None;
    }
    let sea = |index: usize| match cells[index] {
        Cell::Sea { height, .. } => Some(height),
        Cell::Off | Cell::Dry => None,
    };
    const AROUND: [(i64, i64); 8] = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let place = |index: usize| ((index % columns) as i64, (index / columns) as i64);
    let on_the_grid = |(column, row): (i64, i64)| {
        (column >= 0 && row >= 0 && column < columns as i64 && row < rows as i64)
            .then(|| row as usize * columns + column as usize)
    };
    let neighbours = |index: usize| {
        let (column, row) = place(index);
        AROUND
            .into_iter()
            .filter_map(move |(east, north)| on_the_grid((column + east, row + north)))
    };
    // a cell of the sea beside one off the map: the sea goes on past the rim
    let on_the_rim = |index: usize| {
        let (column, row) = place(index);
        AROUND.into_iter().any(
            |(east, north)| match on_the_grid((column + east, row + north)) {
                Some(next) => cells[next] == Cell::Off,
                None => {
                    let point = centre(index) + Point::new(east as f64, north as f64) * CELL;
                    surface.ground(point).is_none()
                }
            },
        )
    };

    // flooded up from the sea that keeps water at low tide and from the rim: the order the cells are reached in,
    // and where each drains to
    let key = |height: f64| (height * 1e4).round() as i64;
    let mut receiver: Vec<Option<usize>> = vec![None; cells.len()];
    let mut reached = vec![false; cells.len()];
    let mut order = Vec::new();
    let mut waiting = BinaryHeap::new();
    for index in 0..cells.len() {
        let Cell::Sea { height, wet, .. } = cells[index] else {
            continue;
        };
        if wet || on_the_rim(index) {
            reached[index] = true;
            waiting.push(Reverse((key(height), index)));
        }
    }
    while let Some(Reverse((level, index))) = waiting.pop() {
        order.push(index);
        for next in neighbours(index) {
            let Some(height) = sea(next) else { continue };
            if reached[next] {
                continue;
            }
            reached[next] = true;
            receiver[next] = Some(index);
            waiting.push(Reverse((key(height).max(level), next)));
        }
    }

    // what each cell brings: the mud's own ebb, and the lines that end in it
    let area = CELL * CELL;
    let mut flow: Vec<f64> = cells
        .iter()
        .map(|cell| match *cell {
            Cell::Sea {
                height,
                muddy: true,
                ..
            } => PI * area * TIDE_RANGE_METRES.min(-height) / TIDE_PERIOD_SECONDS,
            _ => 0.0,
        })
        .collect();
    let mut fed = vec![false; cells.len()];
    let mut line_ends: Vec<(usize, Point)> = Vec::new();
    for line in lines {
        let (LineFamily::Water(channel), Some(way), false) = (line.family, line.flow, line.closed)
        else {
            continue;
        };
        if !takes_the_tide(line) {
            continue;
        }
        let end = match way {
            Flow::Forward => line.points.last(),
            Flow::Backward => line.points.first(),
        };
        let Some(&end) = end else { continue };
        // the nearest cell of the creek's mud within three cells of its end
        let column = ((end.x - grid.origin.x) / CELL).floor() as i64;
        let row = ((end.y - grid.origin.y) / CELL).floor() as i64;
        let nearest = (-3..=3)
            .flat_map(|north| (-3..=3).map(move |east| (column + east, row + north)))
            .filter_map(on_the_grid)
            .filter(|index| {
                reached[*index] && matches!(cells[*index], Cell::Sea { muddy: true, .. })
            })
            .map(|index| (centre(index).distance(end), index))
            .filter(|(distance, _)| *distance <= 3.0 * CELL)
            .min_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)));
        if let Some((_, index)) = nearest {
            flow[index] += channel.speed * line.width * channel.depth;
            fed[index] = true;
            line_ends.push((index, end));
        }
    }

    // gathered down to the sea, the farthest first
    for index in order.iter().rev() {
        if let Some(down) = receiver[*index] {
            flow[down] += flow[*index];
            fed[down] |= fed[*index];
        }
    }
    // and how deep the sea's bed is where each comes out in it, the nearest first
    let mut sea_bed = vec![0.0; cells.len()];
    for index in order.iter().copied() {
        sea_bed[index] = match receiver[index] {
            Some(down) => sea_bed[down],
            None => sea(index).map_or(0.0, |height| -height),
        };
    }

    // the channels: the cells that carry enough or a line's water, each with the cell up it that brings the most
    let carries = |index: usize| reached[index] && (fed[index] || flow[index] >= LEAST_FLOW);
    let mut main_up: Vec<Option<usize>> = vec![None; cells.len()];
    for index in order.iter().copied().filter(|index| carries(*index)) {
        if let Some(down) = receiver[index].filter(|down| carries(*down)) {
            let better = main_up[down].is_none_or(|other| {
                flow[index] > flow[other] || (flow[index] == flow[other] && index < other)
            });
            if better {
                main_up[down] = Some(index);
            }
        }
    }

    // each channel from its head down the cells that are the main way up of the next, to the sea or to where it
    // joins another; the farthest heads first, so a channel is laid before those that join it
    let mut courses: Vec<Course> = Vec::new();
    let mut owner: Vec<Option<usize>> = vec![None; cells.len()];
    let heads: Vec<usize> = order
        .iter()
        .copied()
        .filter(|index| carries(*index) && main_up[*index].is_none())
        .collect();
    for head in heads {
        let mut walked = vec![head];
        let mut at = head;
        while let Some(down) = receiver[at] {
            walked.push(down);
            if main_up[down] != Some(at) {
                break;
            }
            at = down;
        }
        let ends_in_the_sea = receiver[at].is_none();
        let number = courses.len();
        let own = if ends_in_the_sea {
            walked.len()
        } else {
            walked.len() - 1
        };
        for index in &walked[..own] {
            owner[*index] = Some(number);
        }
        let head_point = line_ends
            .iter()
            .find(|(index, _)| *index == head)
            .map_or(centre(head), |(_, end)| *end);
        courses.push(Course {
            cells: walked,
            head: head_point,
            joins: None,
        });
    }
    for course in &mut courses {
        let last = *course.cells.last().expect("a course has a cell");
        course.joins = owner[last]
            .filter(|joined| course.cells.len() > 1 && owner[course.cells[0]] != Some(*joined));
    }
    // a line that ends beside a channel and not at its head comes down to it
    for (index, end) in &line_ends {
        let is_a_head = courses
            .iter()
            .any(|course| course.cells[0] == *index && course.head == *end);
        if let (false, Some(joined)) = (is_a_head, owner[*index]) {
            courses.push(Course {
                cells: vec![*index, *index],
                head: *end,
                joins: Some(joined),
            });
        }
    }
    // laid in the order that puts each after the one it joins
    let mut laid: Vec<Option<Laid>> = (0..courses.len()).map(|_| None).collect();
    let from_land = |point: Point| from_shore(surface, point);
    let seed = surface.seed;
    for _ in 0..courses.len() {
        let mut progressed = false;
        for (number, course) in courses.iter().enumerate() {
            if laid[number].is_some() {
                continue;
            }
            let parent = match course.joins {
                Some(joined) => match &laid[joined] {
                    Some(parent) => Some(parent),
                    None => continue,
                },
                None => None,
            };
            let comes_out = sea_bed[*course.cells.last().expect("a course has a cell")];
            laid[number] = Some(lay(
                course, parent, comes_out, &flow, &fed, &centre, &from_land, surface, seed,
            ));
            progressed = true;
        }
        if !progressed {
            break;
        }
    }

    // the stretches, from one point of each channel to the next
    let mut stretches = Vec::new();
    for laid in laid.iter().flatten() {
        let floors: Vec<f64> = floors(laid, surface);
        for place in 1..laid.points.len() {
            let (from, to) = (laid.points[place - 1], laid.points[place]);
            if from == to {
                continue;
            }
            let deep = (in_steps(laid.flows[place - 1]) / SCOURING_SPEED / WIDE_FOR_DEEP).sqrt();
            stretches.push(Stretch {
                from,
                to,
                floor: [floors[place - 1], floors[place]],
                half: 0.5 * WIDE_FOR_DEEP * deep,
                deep: if laid.fed[place - 1] { TRICKLE } else { 0.0 },
            });
        }
    }
    if stretches.is_empty() {
        return None;
    }
    // carved over the box round them, on whole metres of the world
    let (low, high) = stretches.iter().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(low, high), stretch| {
            let reach = stretch.half + stretch.floor[0].max(stretch.floor[1]) / STEEPEST_SIDE + 1.0;
            (
                Point::new(
                    low.x.min(stretch.from.x.min(stretch.to.x) - reach),
                    low.y.min(stretch.from.y.min(stretch.to.y) - reach),
                ),
                Point::new(
                    high.x.max(stretch.from.x.max(stretch.to.x) + reach),
                    high.y.max(stretch.from.y.max(stretch.to.y) + reach),
                ),
            )
        },
    );
    let low = Point::new(low.x.floor(), low.y.floor());
    let high = Point::new(high.x.ceil(), high.y.ceil());
    Some(carve(stretches, low, high - low, Held::OverTheCut))
}

/// How far `point` is from the nearest shore of land, as the sea's bed measures it.
fn from_shore(surface: &Surface, point: Point) -> f64 {
    const FAR: f64 = 200.0;
    match &surface.chains.mouth {
        Some(_) => surface
            .chains
            .shore_index()
            .nearest(point, FAR, |chain| surface.chains.is_land_shore(chain)),
        None => surface.ground(point).map_or(0.0, |ground| {
            surface.distance_to_shore_of(point, ground, FAR)
        }),
    }
}

/// `course` laid: its cells' middles averaged along it, from its head to where it ends, on the line of `parent`
/// where it joins that; then wound from side to side.
#[allow(clippy::too_many_arguments)]
fn lay(
    course: &Course,
    parent: Option<&Laid>,
    comes_out: f64,
    flow: &[f64],
    fed: &[bool],
    centre: &dyn Fn(usize) -> Point,
    from_land: &dyn Fn(Point) -> f64,
    surface: &Surface,
    seed: u64,
) -> Laid {
    // the cells' middles, the head first and the last on the line it joins
    let mut points: Vec<Point> = course.cells.iter().map(|index| centre(*index)).collect();
    points[0] = course.head;
    let mut joined_at = None;
    if let Some(parent) = parent {
        let last = *points.last().expect("a course has a cell");
        let (place, _) = parent
            .points
            .iter()
            .enumerate()
            .map(|(place, point)| (place, point.distance(last)))
            .min_by(|one, other| one.1.total_cmp(&other.1).then(one.0.cmp(&other.0)))
            .expect("a laid course has points");
        *points.last_mut().expect("a course has a cell") = parent.points[place];
        joined_at = Some(place);
    }
    let count = points.len();
    let smoothed: Vec<Point> = (0..count)
        .map(|place| {
            let reach = SMOOTHING.min(place).min(count - 1 - place);
            let sum = points[place - reach..=place + reach]
                .iter()
                .fold(Point::new(0.0, 0.0), |sum, point| sum + *point);
            sum * (1.0 / (2 * reach + 1) as f64)
        })
        .collect();
    // every `STEP` along it, each point with what the cell it is in carries
    let carried = |place: usize| {
        let index = course.cells[place.min(course.cells.len() - 1)];
        (flow[index], fed[index])
    };
    let mut points = vec![smoothed[0]];
    let (first_flow, first_fed) = carried(0);
    let mut flows = vec![first_flow];
    let mut fed_at = vec![first_fed];
    for place in 1..count {
        let (from, to) = (smoothed[place - 1], smoothed[place]);
        let length = from.distance(to);
        let steps = (length / STEP).ceil().max(1.0) as usize;
        let (flow, fed) = carried(place - 1);
        for step in 1..=steps {
            points.push(from + (to - from) * (step as f64 / steps as f64));
            flows.push(flow);
            fed_at.push(fed);
        }
    }
    // how far along it each point is from the head
    let mut along = vec![0.0; points.len()];
    for place in 1..points.len() {
        along[place] = along[place - 1] + points[place].distance(points[place - 1]);
    }
    let length = *along.last().expect("a course has a point");
    // wound: the phase of the bends goes on as each is as long as the channel is wide there
    let width =
        |flow: f64| WIDE_FOR_DEEP * (in_steps(flow) / SCOURING_SPEED / WIDE_FOR_DEEP).sqrt();
    let side = if crate::random::cell_unit(
        seed,
        course.head.x.round() as i64,
        course.head.y.round() as i64,
        SIDE_SALT,
    ) < 0.5
    {
        -1.0
    } else {
        1.0
    };
    // each half bend's length and swing from the seed and the head, so the same channel winds the same way
    let bend = |half_bend: f64, salt: u64, (least, most): (f64, f64)| {
        let unit = crate::random::cell_unit(
            seed,
            (course.head.x.round() as i64).wrapping_mul(1 << 20) ^ course.head.y.round() as i64,
            half_bend as i64,
            SIDE_SALT ^ salt,
        );
        least + (most - least) * unit
    };
    let mut phases = vec![0.0_f64; points.len()];
    for place in 1..points.len() {
        let wide = width(flows[place - 1]);
        let long = BEND_LONG * wide * bend((2.0 * phases[place - 1]).floor(), 1, BEND_LENGTHS);
        phases[place] = phases[place - 1] + (along[place] - along[place - 1]) / long;
    }
    let last_phase = *phases.last().expect("a course has a point");
    let mut wound = points.clone();
    for place in 1..points.len().saturating_sub(1) {
        let way = points[place + 1] - points[place - 1];
        if way.length() == 0.0 {
            continue;
        }
        let sideways = Point::new(-way.y, way.x) * (1.0 / way.length());
        let wide = width(flows[place]);
        let deep = wide / WIDE_FOR_DEEP;
        // it begins over the first half bend, and ends on the line it joins over the last
        let fade_in = smoothstep(0.0, 0.5, phases[place]);
        let fade_out = if parent.is_some() {
            smoothstep(0.0, 0.5, last_phase - phases[place])
        } else {
            1.0
        };
        let aside = side
            * swing(wide)
            * bend((2.0 * phases[place]).floor(), 2, BEND_SWINGS)
            * (2.0 * PI * phases[place]).sin()
            * fade_in
            * fade_out;
        // never so far that its cut comes within `KEEP_OFF` of the shore
        let bed = surface
            .height(points[place])
            .map_or(0.0, |height| (-height).max(0.0));
        let cut = 0.5 * wide + (bed.min(TIDE_RANGE_METRES) + deep) / STEEPEST_SIDE + KEEP_OFF;
        let room = (from_land(points[place]) - cut).max(0.0);
        let moved = points[place] + sideways * aside.clamp(-room, room);
        let in_the_sea = matches!(
            surface.ground(moved).map(|ground| rules(ground).role),
            Some(Role::OpenWater(bed)) if bed.sea
        );
        if in_the_sea {
            wound[place] = moved;
        }
    }
    // how far each point is down it to the sea: along it to its end, and on down the one it joins
    let beyond = match (parent, joined_at) {
        (Some(parent), Some(place)) => parent.to_the_sea[place],
        _ => 0.0,
    };
    let to_the_sea = along.iter().map(|along| length - along + beyond).collect();
    Laid {
        points: wound,
        flows,
        fed: fed_at,
        to_the_sea,
        sea_bed: parent.map_or(comes_out, |parent| parent.sea_bed),
    }
}

/// How deep below high water the floor of `laid` lies at each of its points: as deep below the mud as its water is
/// deep and no deeper than that below low water; rising to the sea's own bed where it comes out, as a channel shoals
/// onto what it brings out (`drainage.rs`), and from the bed at its head, so it ends in no step either way; and
/// never above the bed as it is.
fn floors(laid: &Laid, surface: &Surface) -> Vec<f64> {
    let bed = |point: Point| {
        surface
            .height(point)
            .map_or(0.0, |height| (-height).max(0.0))
    };
    let head = bed(laid.points[0]);
    let mut along = 0.0;
    laid.points
        .iter()
        .enumerate()
        .map(|(place, point)| {
            if place > 0 {
                along += point.distance(laid.points[place - 1]);
            }
            let deep = (in_steps(laid.flows[place]) / SCOURING_SPEED / WIDE_FOR_DEEP).sqrt();
            let shoaling = laid.sea_bed + SHOALING * laid.to_the_sea[place];
            let from_the_head = head + SHOALING * along;
            // and never above the bed as it is, where a line's own channel comes out deeper at its head or the
            // sea is deeper than the channel where it comes out
            let here = bed(*point);
            (TIDE_RANGE_METRES + deep)
                .min(here + deep)
                .min(shoaling)
                .min(from_the_head)
                .min(DEEPEST)
                .max(here)
        })
        .collect()
}
