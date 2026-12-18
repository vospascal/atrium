//! The current the waves drive along a sandy beach: solved, not drawn (Pascal, 2026-12-13: the white water
//! at a mui "should be part of the simulation"). Where the waves break they give up their momentum to the
//! water and push it shoreward; over the bar they break hard, in a mui, which is deeper, they break less.
//! So the water piles up behind the bar, higher than in front of the mui, and the only way back to sea is
//! along the trough to the mui and out through it: the rip, and its feeders, come out of the bed.
//!
//! The model is the steady, depth-averaged balance of the nearshore (Longuet-Higgins 1970; Bowen 1969
//! for rips over an uneven bed), with the wave's force taken from its breaking (Dingemans, Radder and De
//! Vriend 1987: the force is the dissipation over the wave's speed, along the way it goes), the bed's
//! friction linear in the current, and the water's own inertia left out:
//!
//! - the waves: a wave of `REFERENCE_HEIGHT` comes in square to the shore; its energy flux, g H^2 c / 8
//!   (shallow water, c = sqrt(g d)), is kept until the wave is as high as `BREAKER_INDEX` of the depth,
//!   then held at that (a saturated surf), and none crosses dry sand;
//! - the push, per mass of the water column: the flux lost per metre over sqrt(g d), shoreward;
//! - the bed: tau / rho = mu u, mu = (2 / pi) c_f u_m (Longuet-Higgins 1970), u_m the wave's orbital speed
//!   at the bed, H / 2 sqrt(g / d);
//! - the balance: g d grad(eta) + mu u = push, and no water is made or lost, div(d u) = 0. With
//!   u = (push - g d grad eta) / mu that is an equation for the set-up eta alone, solved by over-relaxation
//!   on a grid of `CELL` metres, eta 0 out at sea where the domain ends and no water through its sides.
//!
//! It is solved once a layout, at one tide and one sea (see the README's gaps): a layout knows no wind.

use std::sync::Arc;

use crate::point::Point;

use super::beach::Beach;
use super::relief::Samples;

/// The size of the grid's cells, in metres: a mui 20 m across is five of them.
const CELL: f64 = 4.0;

/// How far out from the high-water line the domain reaches, as a multiple of the way to the low-water
/// line: past the bar and the plume, where the set-up is held at nothing.
const DOMAIN: f64 = 2.6;

/// The tide the current is solved at, in metres below high water: the bar just covered (its crest lies
/// 0.4 m below high water on the start map), when the waves break on it hardest and the rips run.
pub(super) const REFERENCE_FALL: f64 = 0.2;

/// The root-mean-square height of the waves that come in, in metres: a significant height of a metre,
/// a round figure for the Dutch coast's sea on an ordinary day, over the square root of two (Rayleigh).
const REFERENCE_HEIGHT: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The least depth that carries a current, in metres: a thinner film on the sand is taken as dry.
const LEAST_DEPTH: f64 = 0.05;

/// How high a wave is at most for the depth under it (the same as the map app's `waves::BREAKER_INDEX`).
const BREAKER_INDEX: f64 = 0.78;

/// The bed's friction coefficient: Longuet-Higgins's (1970) 0.01, which goes with his linear friction
/// (Feddersen et al. 2000 found 0.003 for the quadratic form on a barred beach).
const FRICTION: f64 = 0.01;

/// The least the bed holds the current back, as an orbital speed in metres a second, where there are
/// hardly waves: the turbulence a current makes of itself. By eye.
const LEAST_STIRRING: f64 = 0.15;

const GRAVITY: f64 = 9.81;

/// The ages, in seconds, between which `Circulation::upstream` says how shallow the bed was that the
/// water went over: the foam a current carries lasts some 20 s (the map app's `RESIDUAL_FOAM_SECONDS`), and
/// the drawing follows the water back itself for the first 15 or so (as far as its field reaches).
pub const UPSTREAM_AGES: [f64; 3] = [15.0, 35.0, 60.0];

/// How far round a cell the set-up that drives its water is looked for, in metres: the trough the water
/// came along, behind a mui's bar.
const HEAD_REACH: f64 = 60.0;

/// The water's flow along a beach, on a grid.
#[derive(Debug)]
pub(crate) struct Circulation {
    origin: Point,
    columns: usize,
    rows: usize,
    /// East and north, in metres a second, at each cell's middle.
    velocity: Vec<[f64; 2]>,
    /// The depth of the water at the reference tide, in metres (0 where dry or outside).
    depth: Vec<f64>,
    /// How far each cell is from the land (infinite outside the domain) and which cells the sea beyond
    /// holds: with the grid and `depth`, all the current is solved from, and so what says whether a
    /// later map's current is this one (`solve`).
    from_land: Vec<f64>,
    open: Vec<bool>,
}

/// Whether two lists of numbers are the same to the bit.
fn same_bits(one: &[f64], other: &[f64]) -> bool {
    one.len() == other.len()
        && one
            .iter()
            .zip(other)
            .all(|(one, other)| one.to_bits() == other.to_bits())
}

impl Circulation {
    /// The current along the sandy beaches of `beach`, on the bed of `samples`. `None` on a map with no
    /// beach of sand. `earlier` is the current of the map before an edit: it is this map's too when the
    /// grid, the depths, the distances to the land and the open cells are the same to the bit, since
    /// the waves and the balance are solved from those alone, and then it is taken and nothing solved
    /// (most of the 290 ms the current of a 70x70 map takes, after any edit that leaves the beach and
    /// the sea's bed as they were).
    pub(super) fn solve(
        beach: &Beach,
        samples: &Samples,
        earlier: Option<&Arc<Circulation>>,
    ) -> Option<Arc<Circulation>> {
        let (low, high) = beach.sandy_box()?;
        let reach = DOMAIN * beach.low_water_out();
        let origin = Point::new(
            ((low.x - reach) / CELL).floor() * CELL,
            ((low.y - reach) / CELL).floor() * CELL,
        );
        let columns = ((high.x + reach - origin.x) / CELL).ceil() as usize + 1;
        let rows = ((high.y + reach - origin.y) / CELL).ceil() as usize + 1;
        let count = columns * rows;
        let centre = |index: usize| {
            Point::new(
                origin.x + ((index % columns) as f64 + 0.5) * CELL,
                origin.y + ((index / columns) as f64 + 0.5) * CELL,
            )
        };
        // the domain: water at the reference tide whose nearest shore is a beach of sand, out to `reach`
        let mut depth = vec![0.0; count];
        let mut from_land = vec![f64::INFINITY; count];
        let mut open = vec![false; count];
        // first on cells eight times as big, so that the cells far from any beach of sand ask nothing more
        const COARSE: usize = 8;
        let coarse_columns = columns.div_ceil(COARSE);
        let near_enough: Vec<bool> = (0..coarse_columns * rows.div_ceil(COARSE))
            .map(|coarse| {
                let (column, row) = (coarse % coarse_columns, coarse / coarse_columns);
                let half = COARSE as f64 * CELL / 2.0;
                let middle = Point::new(
                    origin.x + (column * COARSE) as f64 * CELL + half,
                    origin.y + (row * COARSE) as f64 * CELL + half,
                );
                let corner = half * std::f64::consts::SQRT_2;
                beach.distance_to_land(middle, reach + corner) < reach + corner
            })
            .collect();
        // the distance to the shore and whether the beach is sand, asked at every other cell each way and
        // taken between them for the rest: both change smoothly, and the asking is most of the cost
        let is_node = |place: usize, length: usize| place.is_multiple_of(2) || place + 1 == length;
        // (each cell's own question, so asked on every core, a row at a time)
        let asked: Vec<Option<(f64, f64)>> =
            crate::parallel::in_parallel(&crate::parallel::runs(count, columns), |run| {
                run.clone()
                    .map(|index| {
                        let (column, row) = (index % columns, index / columns);
                        if !is_node(column, columns)
                            || !is_node(row, rows)
                            || !near_enough[(row / COARSE) * coarse_columns + column / COARSE]
                        {
                            return None;
                        }
                        let point = centre(index);
                        let distance = beach.distance_to_land(point, reach + 2.0 * CELL);
                        let bar = if distance < reach + 2.0 * CELL {
                            beach.bar_at(point, distance, reach + 2.0 * CELL)
                        } else {
                            0.0
                        };
                        Some((distance, bar))
                    })
                    .collect::<Vec<_>>()
            })
            .into_iter()
            .flatten()
            .collect();
        for index in 0..count {
            let (column, row) = (index % columns, index / columns);
            let either = |place: usize, length: usize| {
                if is_node(place, length) {
                    [place, place]
                } else {
                    [place - 1, place + 1]
                }
            };
            let (mut sum, mut bar, mut nodes) = (0.0, 1.0_f64, 0.0);
            for along in either(column, columns) {
                for over in either(row, rows) {
                    match asked[over * columns + along] {
                        Some((distance, weight)) => {
                            sum += distance;
                            bar = bar.min(weight);
                            nodes += 1.0;
                        }
                        None => bar = 0.0,
                    }
                }
            }
            if nodes == 0.0 || bar == 0.0 {
                continue;
            }
            let distance = sum / nodes;
            if distance >= reach {
                continue;
            }
            let point = centre(index);
            let Some(height) = samples.height_at(point) else {
                continue;
            };
            from_land[index] = distance;
            let water = -height - REFERENCE_FALL;
            depth[index] = if water < LEAST_DEPTH { 0.0 } else { water };
        }
        // the sea beyond holds the set-up at nothing: water at the domain's edge, out at sea, at the map's
        // rim or by a shore that is no beach of sand, is open to it
        for index in 0..count {
            if depth[index] <= 0.0 {
                continue;
            }
            let (column, row) = (index % columns, index / columns);
            let neighbours = [
                (column + 1 < columns).then(|| index + 1),
                (column > 0).then(|| index - 1),
                (row + 1 < rows).then(|| index + columns),
                (row > 0).then(|| index - columns),
            ];
            open[index] = from_land[index] >= reach - CELL
                || neighbours
                    .iter()
                    .any(|neighbour| neighbour.is_none_or(|other| !from_land[other].is_finite()));
        }
        if let Some(earlier) = earlier.filter(|earlier| {
            earlier.origin.x.to_bits() == origin.x.to_bits()
                && earlier.origin.y.to_bits() == origin.y.to_bits()
                && earlier.columns == columns
                && earlier.rows == rows
                && earlier.open == open
                && same_bits(&earlier.depth, &depth)
                && same_bits(&earlier.from_land, &from_land)
        }) {
            return Some(Arc::clone(earlier));
        }
        // the way out to sea: the way the distance to the shore grows, from the distances of the cells
        // beside, or of the cell itself on a side where the next one is out of the domain
        let seaward: Vec<[f64; 2]> = (0..count)
            .map(|index| {
                if !from_land[index].is_finite() {
                    return [0.0, 0.0];
                }
                let (column, row) = (index % columns, index / columns);
                let distance = |neighbour: Option<usize>| {
                    neighbour
                        .map(|other| from_land[other])
                        .filter(|distance| distance.is_finite())
                        .unwrap_or(from_land[index])
                };
                let east = distance((column + 1 < columns).then(|| index + 1))
                    - distance((column > 0).then(|| index - 1));
                let north = distance((row + 1 < rows).then(|| index + columns))
                    - distance((row > 0).then(|| index - columns));
                let length = east.hypot(north).max(1e-9);
                [east / length, north / length]
            })
            .collect();
        // the waves, followed in from the sea to each cell: what they push with, and how high they are
        let flux_of_breaking =
            |water: f64| GRAVITY * (BREAKER_INDEX * water).powi(2) * (GRAVITY * water).sqrt() / 8.0;
        // The energy flux of the waves at each cell, from the sea in: the flux of the cell one step out to
        // sea (read between the cells there, all further out and so known already), or the wave as it
        // comes in where that is out of the domain; no more than a wave as high as the depth lets, and
        // nothing on dry sand. What is lost on the way into a cell is what it was pushed by.
        let mut order: Vec<usize> = (0..count)
            .filter(|index| from_land[*index].is_finite())
            .collect();
        order.sort_by(|first, second| from_land[*second].total_cmp(&from_land[*first]));
        let coming_in =
            |water: f64| GRAVITY * REFERENCE_HEIGHT.powi(2) * (GRAVITY * water).sqrt() / 8.0;
        let waves = |depth: &[f64]| {
            let mut flux = vec![f64::NAN; count];
            let mut push = vec![[0.0; 2]; count];
            let mut orbital = vec![LEAST_STIRRING; count];
            for &index in &order {
                let water = depth[index];
                if water <= 0.0 {
                    flux[index] = 0.0;
                    continue;
                }
                let point = centre(index);
                let [out_east, out_north] = seaward[index];
                let out = Point::new(point.x + out_east * CELL, point.y + out_north * CELL);
                // the flux one step out, from the known cells round that point
                let across = (out.x - origin.x) / CELL - 0.5;
                let up = (out.y - origin.y) / CELL - 0.5;
                let (column, row) = (across.floor(), up.floor());
                let (east, north) = (across - column, up - row);
                let (mut sum, mut weights) = (0.0, 0.0);
                for (along, over, weight) in [
                    (0, 0, (1.0 - east) * (1.0 - north)),
                    (1, 0, east * (1.0 - north)),
                    (0, 1, (1.0 - east) * north),
                    (1, 1, east * north),
                ] {
                    let (c, r) = (column as i64 + along, row as i64 + over);
                    if c < 0 || r < 0 || c as usize >= columns || r as usize >= rows {
                        continue;
                    }
                    let other = r as usize * columns + c as usize;
                    if other != index && flux[other].is_finite() && weight > 0.0 {
                        sum += weight * flux[other];
                        weights += weight;
                    }
                }
                let before = if weights > 0.25 {
                    sum / weights
                } else {
                    coming_in(water)
                };
                let here = before.min(flux_of_breaking(water));
                flux[index] = here;
                let speed = (GRAVITY * water).sqrt();
                let force = ((before - here).max(0.0) / CELL) / speed;
                push[index] = [-out_east * force, -out_north * force];
                let height = (8.0 * here / (GRAVITY * speed)).sqrt();
                orbital[index] = (height / 2.0 * (GRAVITY / water).sqrt()).max(LEAST_STIRRING);
            }
            (push, orbital)
        };
        // The current goes as one over the friction, and the friction as the current: solved again with
        // the friction of the last current, the answer would swing from too fast to too slow and back.
        // The speed the friction is taken at is the geometric mean of the one it was taken at and the one
        // that came out, which for a current as one over its friction lands on it at once.
        let mut velocity: Vec<[f64; 2]> = vec![[0.0; 2]; count];
        let mut setup = vec![0.0; count];
        let mut taken: Option<Vec<f64>> = None;
        for _ in 0..5 {
            // the water is as deep as the bed is under the sea and the set-up together: over a shallow
            // crest the set-up is a good part of the depth (Bowen et al. 1968 count it so)
            let total: Vec<f64> = (0..count)
                .map(|index| {
                    if depth[index] > 0.0 {
                        (depth[index] + setup[index]).max(LEAST_DEPTH)
                    } else {
                        0.0
                    }
                })
                .collect();
            let (push, orbital) = waves(&total);
            let stirring: Vec<f64> = (0..count)
                .map(|index| {
                    let current = taken.as_ref().map_or(0.0, |taken| taken[index]);
                    FRICTION * (orbital[index] * 2.0 / std::f64::consts::PI).hypot(current)
                })
                .collect();
            (velocity, setup) = balance(columns, rows, &total, &push, &stirring, &open, setup);
            let speeds = velocity.iter().map(|flow| flow[0].hypot(flow[1]));
            taken = Some(match taken {
                None => speeds.collect(),
                Some(taken) => taken
                    .iter()
                    .zip(speeds)
                    .map(|(was, came)| (was * came).sqrt())
                    .collect(),
            });
        }
        // The balance leaves out the water's inertia, which is what holds a narrow jet back: in a rip's neck
        // the current comes out faster than the water's fall from the set-up behind the bar could make it.
        // No water runs faster than that fall lets, sqrt(2 g (eta behind - eta here)) (Bernoulli), eta
        // behind the highest set-up within `HEAD_REACH`.
        let reach_cells = (HEAD_REACH / CELL).ceil() as usize;
        let mut along_rows = vec![f64::NEG_INFINITY; count];
        for row in 0..rows {
            for column in 0..columns {
                let from = column.saturating_sub(reach_cells);
                let to = (column + reach_cells).min(columns - 1);
                along_rows[row * columns + column] = (from..=to)
                    .map(|other| row * columns + other)
                    .filter(|other| depth[*other] > 0.0)
                    .map(|other| setup[other])
                    .fold(f64::NEG_INFINITY, f64::max);
            }
        }
        for index in 0..count {
            if depth[index] <= 0.0 {
                continue;
            }
            let (column, row) = (index % columns, index / columns);
            let from = row.saturating_sub(reach_cells);
            let to = (row + reach_cells).min(rows - 1);
            let behind = (from..=to)
                .map(|other| along_rows[other * columns + column])
                .fold(f64::NEG_INFINITY, f64::max);
            let most = (2.0 * GRAVITY * (behind - setup[index]).max(0.0)).sqrt();
            let speed = velocity[index][0].hypot(velocity[index][1]);
            if speed > most {
                let scale = most / speed;
                velocity[index] = [velocity[index][0] * scale, velocity[index][1] * scale];
            }
        }
        Some(Arc::new(Circulation {
            origin,
            columns,
            rows,
            velocity,
            depth,
            from_land,
            open,
        }))
    }

    /// How shallow the bed is that the water at `point` went over, at its shallowest, between each two
    /// of `UPSTREAM_AGES` seconds ago: the current followed back, two seconds a step, and the depth at
    /// high water of each place on the way (as shallow as the reference tide's level where that is dry).
    /// `None` for a window the water did not come through the grid in. How much broke there, and so how
    /// much foam it carries, is the drawing's to say: it knows the tide and the sea.
    pub(crate) fn upstream(&self, point: Point) -> [Option<f64>; 2] {
        const STEP: f64 = 2.0;
        let mut shallowest = [None; 2];
        let mut place = point;
        let mut age = 0.0;
        while age < UPSTREAM_AGES[2] {
            let flow = self.flow(place);
            if flow[0].hypot(flow[1]) < 0.02 {
                break;
            }
            place = Point::new(place.x - flow[0] * STEP, place.y - flow[1] * STEP);
            age += STEP;
            let Some(window) = (0..2)
                .find(|window| age >= UPSTREAM_AGES[*window] && age < UPSTREAM_AGES[*window + 1])
            else {
                continue;
            };
            let Some(water) = self.depth_at(place) else {
                break;
            };
            let high_water = water + REFERENCE_FALL;
            shallowest[window] =
                Some(shallowest[window].map_or(high_water, |was: f64| was.min(high_water)));
        }
        shallowest
    }

    /// The water's depth at the reference tide at `point`, from the cell it is in: `None` off the grid.
    fn depth_at(&self, point: Point) -> Option<f64> {
        let across = (point.x - self.origin.x) / CELL;
        let up = (point.y - self.origin.y) / CELL;
        if !(across >= 0.0 && up >= 0.0) {
            return None;
        }
        let (column, row) = (across as usize, up as usize);
        (column < self.columns && row < self.rows).then(|| self.depth[row * self.columns + column])
    }

    /// The current at `point`, east and north in metres a second: nothing off the grid or on dry sand.
    pub(crate) fn flow(&self, point: Point) -> [f64; 2] {
        let across = (point.x - self.origin.x) / CELL - 0.5;
        let up = (point.y - self.origin.y) / CELL - 0.5;
        if !(across >= 0.0 && up >= 0.0) {
            return [0.0, 0.0];
        }
        let (column, row) = (across.floor() as usize, up.floor() as usize);
        if column + 1 >= self.columns || row + 1 >= self.rows {
            return [0.0, 0.0];
        }
        let (east, north) = (across - column as f64, up - row as f64);
        let mut flow = [0.0; 2];
        for (c, r, weight) in [
            (column, row, (1.0 - east) * (1.0 - north)),
            (column + 1, row, east * (1.0 - north)),
            (column, row + 1, (1.0 - east) * north),
            (column + 1, row + 1, east * north),
        ] {
            let index = r * self.columns + c;
            if self.depth[index] > 0.0 {
                flow[0] += weight * self.velocity[index][0];
                flow[1] += weight * self.velocity[index][1];
            }
        }
        flow
    }
}

/// A cell of the set-up's equation: its diagonal, and the four places its neighbours are at in the list
/// of the unknown cells with the conductance of the face to each.
struct Row {
    diagonal: f64,
    conductances: [f64; 4],
    others: [u32; 4],
}

/// The current that balances the waves' `push` against the set-up and the bed's friction (`stirring`, mu
/// in m/s, at each cell), on a grid `columns` wide, where `depth` is wet and the `open` cells hold the
/// set-up at nothing: div((d push - g d^2 grad eta) / mu) = 0 for eta, then u from eta.
fn balance(
    columns: usize,
    rows: usize,
    depth: &[f64],
    push: &[[f64; 2]],
    stirring: &[f64],
    open: &[bool],
    start: Vec<f64>,
) -> (Vec<[f64; 2]>, Vec<f64>) {
    let count = columns * rows;
    let wet = |index: usize| depth[index] > 0.0;
    let conductance: Vec<f64> = (0..count)
        .map(|index| {
            if wet(index) {
                GRAVITY * depth[index].powi(2) / stirring[index]
            } else {
                0.0
            }
        })
        .collect();
    let driven: Vec<[f64; 2]> = (0..count)
        .map(|index| {
            if wet(index) {
                let scale = depth[index] / stirring[index];
                [push[index][0] * scale, push[index][1] * scale]
            } else {
                [0.0, 0.0]
            }
        })
        .collect();
    // the four faces of a cell: the neighbour, and the outward normal's east and north
    let faces = |index: usize| {
        let (column, row) = (index % columns, index / columns);
        [
            (column + 1 < columns).then(|| (index + 1, [1.0, 0.0])),
            (column > 0).then(|| (index - 1, [-1.0, 0.0])),
            (row + 1 < rows).then(|| (index + columns, [0.0, 1.0])),
            (row > 0).then(|| (index - columns, [0.0, -1.0])),
        ]
    };
    // a face's flux, out of `index`: (the driven part along the normal) minus the conductance times
    // the set-up's rise over the face; nothing through a face with a dry side
    let face_terms = |index: usize, other: usize, normal: [f64; 2]| -> Option<(f64, f64)> {
        if !wet(index) || !wet(other) {
            return None;
        }
        let conductance_face = 0.5 * (conductance[index] + conductance[other]);
        let driven_face = 0.5
            * ((driven[index][0] + driven[other][0]) * normal[0]
                + (driven[index][1] + driven[other][1]) * normal[1]);
        Some((conductance_face, driven_face))
    };
    // sum over the faces of K (eta_i - eta_j) = -CELL sum of (driven . n): symmetric and positive, solved
    // by conjugate gradients with the diagonal as the preconditioner; the open cells hold eta at 0
    let unknown = |index: usize| wet(index) && !open[index];
    let cells: Vec<usize> = (0..count).filter(|index| unknown(*index)).collect();
    let mut diagonal = vec![0.0; count];
    let mut right = vec![0.0; count];
    for &index in &cells {
        for (other, normal) in faces(index).into_iter().flatten() {
            if let Some((conductance_face, driven_face)) = face_terms(index, other, normal) {
                diagonal[index] += conductance_face;
                right[index] -= CELL * driven_face;
            }
        }
        // a pool the sea does not reach has its level up to a constant: this holds it
        diagonal[index] *= 1.0 + 1e-9;
    }
    // a cell with no wet neighbour has no set-up of its own
    let cells: Vec<usize> = cells
        .into_iter()
        .filter(|&index| diagonal[index] > 0.0)
        .collect();
    // The solve runs on the unknown cells alone, numbered in grid order, so that what a cell reads is
    // close by. Each has its diagonal, and its up to four unknown neighbours (in the order east, west,
    // north, south) with the faces' conductance, found once. A missing neighbour points at the slot after
    // the last cell, which holds 0 for ever, with a conductance of 0: it takes exactly nothing from the
    // sum (x - 0 * 0 is x to the bit), and the loop needs no test.
    let mut number = vec![usize::MAX; count];
    for (place, &index) in cells.iter().enumerate() {
        number[index] = place;
    }
    let missing = cells.len();
    let rows: Vec<Row> = cells
        .iter()
        .map(|&index| {
            let mut row = Row {
                diagonal: diagonal[index],
                conductances: [0.0; 4],
                others: [missing as u32; 4],
            };
            let linked = faces(index)
                .into_iter()
                .flatten()
                .filter(|(other, _)| unknown(*other))
                .filter_map(|(other, normal)| {
                    face_terms(index, other, normal)
                        .map(|(conductance_face, _)| (other, conductance_face))
                });
            for (slot, (other, conductance_face)) in linked.enumerate() {
                // An unknown cell with a wet neighbour has that face's conductance in its diagonal, so
                // it is above 0 and the cell is numbered; one that is not (a face that carries
                // nothing) keeps the slot that takes nothing.
                if number[other] != usize::MAX {
                    row.conductances[slot] = conductance_face;
                    row.others[slot] = number[other] as u32;
                }
            }
            row
        })
        .collect();
    let apply_row = |place: usize, values: &[f64]| -> f64 {
        let row = &rows[place];
        let mut sum = row.diagonal * values[place];
        for slot in 0..4 {
            sum -= row.conductances[slot] * values[row.others[slot] as usize];
        }
        sum
    };
    let sum_of_products = |first: &[f64], second: &[f64]| -> f64 {
        (0..missing).fold(-0.0, |sum, place| sum + first[place] * second[place])
    };
    let right: Vec<f64> = cells
        .iter()
        .map(|&index| right[index])
        .chain([0.0])
        .collect();
    let mut setup_cells: Vec<f64> = cells
        .iter()
        .map(|&index| start[index])
        .chain([0.0])
        .collect();
    // the residual of the start: right - A setup
    let mut residual: Vec<f64> = (0..missing)
        .map(|place| right[place] - apply_row(place, &setup_cells))
        .chain([0.0])
        .collect();
    let mut preconditioned: Vec<f64> = (0..missing)
        .map(|place| residual[place] / rows[place].diagonal)
        .chain([0.0])
        .collect();
    let mut direction = preconditioned.clone();
    let mut applied = vec![0.0; missing + 1];
    let mut product = sum_of_products(&residual, &preconditioned);
    let target = 1e-14 * sum_of_products(&right, &right).max(1e-30);
    // Three passes over the cells an iteration, each adding its sums in the order of the cells: the
    // product with the matrix and the curvature, then the step, the residual, its square sum and the
    // preconditioned residual with its product, then the new direction.
    for _ in 0..missing {
        let mut curvature = -0.0;
        for ((row, own), applied) in rows.iter().zip(&direction).zip(applied.iter_mut()) {
            let mut sum = row.diagonal * own;
            for slot in 0..4 {
                sum -= row.conductances[slot] * direction[row.others[slot] as usize];
            }
            *applied = sum;
            curvature += own * sum;
        }
        if curvature <= 0.0 {
            break;
        }
        let step = product / curvature;
        let (mut residual_squared, mut next) = (-0.0, -0.0);
        for ((((setup, residual), preconditioned), (direction, applied)), row) in setup_cells
            .iter_mut()
            .zip(residual.iter_mut())
            .zip(preconditioned.iter_mut())
            .zip(direction.iter().zip(&applied))
            .zip(&rows)
        {
            *setup += step * direction;
            *residual -= step * applied;
            residual_squared += *residual * *residual;
            *preconditioned = *residual / row.diagonal;
            next += *residual * *preconditioned;
        }
        if residual_squared < target {
            break;
        }
        let keep = next / product;
        product = next;
        for (direction, preconditioned) in direction.iter_mut().zip(&preconditioned).take(missing) {
            *direction = preconditioned + keep * *direction;
        }
    }
    let mut setup = start;
    for (place, &index) in cells.iter().enumerate() {
        setup[index] = setup_cells[place];
    }
    // the current at each cell: the mean of the fluxes through its faces, over its depth
    let velocity = (0..count)
        .map(|index| {
            if !wet(index) {
                return [0.0, 0.0];
            }
            let mut sum = [0.0; 2];
            for (other, normal) in faces(index).into_iter().flatten() {
                if let Some((conductance_face, driven_face)) = face_terms(index, other, normal) {
                    let flux =
                        driven_face - conductance_face * (setup[other] - setup[index]) / CELL;
                    sum[0] += 0.5 * flux * normal[0];
                    sum[1] += 0.5 * flux * normal[1];
                }
            }
            [sum[0] / depth[index], sum[1] / depth[index]]
        })
        .collect();
    (velocity, setup)
}

#[cfg(test)]
mod tests {
    use crate::point::Point;

    /// A straight beach a kilometre long facing west, the sand east of the sea, and of the seeds that lay it
    /// out the first with a groyne well away from the map's ends and from any mound, and its open mui beside
    /// it: the groyne itself, the mui, and which way along the shore (north or south, 1 or -1) from the groyne
    /// the mui is. Where the groynes are is the shore's (`beach.rs`), so the test looks for one rather than
    /// pinning a map that has one.
    fn beach_with_a_groyne() -> (crate::layout::Layout, Point, Point, f64) {
        let row: Vec<&str> = (0..14)
            .map(|column| if column < 7 { "se" } else { "sa" })
            .collect();
        let map =
            crate::TileMap::parse(&vec![row.join(" "); 40].join("\n")).expect("a map that reads");
        (1..60)
            .find_map(|seed| {
                let layout = crate::layout::Layout::new(&map, seed);
                // and with no landmark's mound of the bed near it, which the waves break on too
                let mounds: Vec<Point> = layout
                    .surface
                    .landmarks(&layout.relief().samples)
                    .iter()
                    .filter(|landmark| landmark.kind().mound().is_some())
                    .map(|landmark| Point::new(landmark.east(), landmark.north()))
                    .collect();
                let muis = layout.surface.beach_muis();
                let (groyne, mui) =
                    layout
                        .surface
                        .beach_groynes()
                        .into_iter()
                        .find_map(|groyne| {
                            let mui = *muis.iter().find(|mui| mui.distance(groyne) < 30.0)?;
                            ((-800.0..=-200.0).contains(&groyne.y)
                                && mounds.iter().all(|mound| mound.distance(groyne) > 400.0))
                            .then_some((groyne, mui))
                        })?;
                Some((layout, groyne, mui, (mui.y - groyne.y).signum()))
            })
            .expect("a seed with a groyne on the straight")
    }

    #[test]
    fn the_waves_drive_the_trough_to_the_mui_beside_a_groyne_and_out_along_it() {
        let (layout, groyne, mui, side) = beach_with_a_groyne();
        let circulation = layout
            .surface
            .circulation(&layout.relief().samples, None)
            .expect("the map has a beach of sand");
        // the trough lies 32 m out from the high-water line, the bar's crest 52 m, and the sea is to the
        // west; `along` is metres along the shore from the mui, away from the groyne
        let flow =
            |out: f64, along: f64| circulation.flow(Point::new(mui.x - out, mui.y + side * along));
        // in the trough on its open side the water runs along the shore to the mui (measured 0.26 m/s 30 m off;
        // between the mui and the groyne the groyne's sand fills the trough)
        let [_, north] = flow(32.0, 30.0);
        assert!(north * -side > 0.2, "{north}");
        // through the mui and past the bar it runs out to sea as a rip (measured 0.87 m/s in its middle, and 0.99
        // m/s against the groyne's side, which stands to just under high water)
        let [east, _] = flow(60.0, 0.0);
        assert!(east < -0.6, "{east}");
        // over the bar away from it the waves carry the water shoreward
        let [east, _] = flow(55.0, 60.0);
        assert!(east > 0.1, "{east}");
        assert!(groyne.distance(mui) < 30.0);
        // and none of it runs faster than the fall from the set-up behind the bar lets: strong rips
        // run 1 to 2 m/s
        let fastest = circulation
            .velocity
            .iter()
            .map(|flow| flow[0].hypot(flow[1]))
            .fold(0.0, f64::max);
        assert!(fastest > 1.0 && fastest < 2.2, "{fastest}");
    }
}
