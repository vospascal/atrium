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
//! A layout knows no wind and no time, so it is solved for a consumer to put together for its own (`SeaCurrent`):
//! for waves of `CURRENT_WAVE_HEIGHT` square to the shore at three tides while the bar is covered, and at four
//! tides down to low water the current along the shore of waves at an angle, in two parts linear in the waves'
//! way (`CurrentTides`).

use std::sync::Arc;

use crate::kinds::TIDE_RANGE_METRES;
use crate::point::Point;

use super::bar_state::BarState;
use super::beach::Beach;
use super::relief::Samples;

/// The size of the grid's cells, in metres: a mui 20 m across is five of them.
const CELL: f64 = 4.0;

/// How far out from the high-water line the domain reaches, as a multiple of the way to the low-water
/// line: past the bar and the plume, where the set-up is held at nothing, and past where waves of
/// `REFERENCE_HEIGHT` start to break at low water (about 2.2 of the way on the generator's beach).
const DOMAIN: f64 = 2.6;

/// How many tides the current along the shore of waves at an angle is solved at (`CurrentTides::angled`).
pub const ANGLED_TIDES: usize = 4;

/// The tides the current of a map is solved at, in metres below high water. They follow the bar's crest, which
/// the days since a storm move (`BarState::crest_fall`: 0.42 m below high water on the usual beach, 0.65 just
/// after a storm, 0.55 once the bar has welded), so a bar after a storm is solved while it is covered as the
/// usual one is. A consumer takes the current between them at its tide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurrentTides {
    /// The current square to the shore: at high water, and a half and three quarters of the way down to the
    /// crest's drying. On the generator's test beach the rip out through a mui runs 1.2 m/s at high water and
    /// 1.0 at the other two: a sea of a metre breaks over the bar all that time.
    pub square: [f64; 3],
    /// The tide the bar's crest dries at: below the last of `square` the square current fades to nothing by it.
    /// Solved with the crest dry, the current ran in through the mui and not out (1 m/s, at 0.4 and at 0.6 m on
    /// the usual beach): the solve carries no water over dry sand, and what feeds a rip when its bar is awash is
    /// the swash that runs over it (MacMahan, Thornton and Reniers 2006 find a rip strongest when its bar is
    /// shallowest). So the current of a bar that dries is left out, not run backwards.
    pub gone: f64,
    /// The current along the shore of waves at an angle: at high water, the last of `square`, a third of the
    /// way from the crest's drying to low water, and low water. It needs no water over the bar, as it runs where
    /// the waves break, on the bar while it is covered and on the beach's slope beyond it at low water.
    pub angled: [f64; ANGLED_TIDES],
}

impl Default for CurrentTides {
    /// The usual beach's, of a map that says nothing of the days since a storm.
    fn default() -> CurrentTides {
        CurrentTides::after(None)
    }
}

impl CurrentTides {
    /// The tides for a bar whose crest dries `crest` metres below high water.
    pub(super) fn with_crest(crest: f64) -> CurrentTides {
        let square = [0.0, 0.5 * crest, 0.75 * crest];
        CurrentTides {
            square,
            gone: crest,
            angled: [
                0.0,
                square[2],
                crest + (TIDE_RANGE_METRES - crest) / 3.0,
                TIDE_RANGE_METRES,
            ],
        }
    }

    /// The tides of a map `days_since_storm` after a storm (`TileMap::days_since_storm`), whether it has a beach
    /// of sand or not.
    pub(crate) fn after(days_since_storm: Option<u32>) -> CurrentTides {
        CurrentTides::with_crest(BarState::after(days_since_storm).crest_fall())
    }

    /// The tide of the current a single sample says (`Water::flow`, `Circulation::upstream`): the middle one.
    fn reference(&self) -> f64 {
        self.square[1]
    }
}

/// The significant height of the waves the current is solved for, in metres: a round figure for the Dutch
/// coast's sea on an ordinary day. A consumer with another sea scales it (`SeaCurrent`).
pub const CURRENT_WAVE_HEIGHT: f64 = 1.0;

/// Their root-mean-square height, the significant height over the square root of two (Rayleigh).
const REFERENCE_HEIGHT: f64 = CURRENT_WAVE_HEIGHT * std::f64::consts::FRAC_1_SQRT_2;

/// The least depth that carries a current, in metres: a thinner film on the sand is taken as dry.
const LEAST_DEPTH: f64 = 0.05;

/// How high a wave is at most for the depth under it (the same as the map app's `waves::BREAKER_INDEX`).
const BREAKER_INDEX: f64 = 0.78;

/// The bed's friction coefficient: Longuet-Higgins's (1970) 0.01, which goes with his linear friction
/// (Feddersen et al. 2000 found 0.003 for the quadratic form on a barred beach).
const FRICTION: f64 = 0.01;

/// The least the bed holds the current back, as an orbital speed in metres a second, where there are
/// hardly waves: the turbulence a current makes of itself. By eye.
pub const CURRENT_LEAST_STIRRING: f64 = 0.15;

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
    /// East and north, in metres a second, at each cell's middle: the current of the waves square to the
    /// shore at each tide of `tides.square`.
    square: [Vec<[f64; 2]>; 3],
    /// The current along the shore of waves at an angle at each tide of `tides.angled`, for the waves' way
    /// east and for their way north (`SeaCurrent::angled`).
    angled: [[Vec<[f64; 2]>; 2]; ANGLED_TIDES],
    /// The tides they were solved at.
    tides: CurrentTides,
    /// The depth of the water at the reference tide, in metres (0 where dry or outside).
    depth: Vec<f64>,
    /// How deep the bed lies below high water at each cell of the domain (0 outside it), and how far each
    /// cell is from the land (infinite outside the domain): with the grid, all the current is solved from,
    /// and so what says whether a later map's current is this one (`solve`).
    bed: Vec<f64>,
    from_land: Vec<f64>,
}

/// The current of the waves square to the shore at one tide, and what it was solved with: the water's depth
/// with the set-up, the waves' push, the bed's friction and the cells the sea beyond holds.
struct Square {
    velocity: Vec<[f64; 2]>,
    total: Vec<f64>,
    push: Vec<[f64; 2]>,
    stirring: Vec<f64>,
    open: Vec<bool>,
}

/// What the sea's current at a point is made of: east and north, in metres a second, for waves of
/// `CURRENT_WAVE_HEIGHT` square to the shore at each tide of `CurrentTides::square`, and the current along the shore
/// for each metre a second of the waves' way east (the first) and north (the second) over their speed in
/// deep water at each tide of `CurrentTides::angled`. Waves of that height going the way (east, north), a unit length,
/// at c in deep water, drive the square current at the tide plus (east * angled[0] + north * angled[1]) / c,
/// the angled parts at the tide.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SeaCurrent {
    pub square: [[f32; 2]; 3],
    pub angled: [[[f32; 2]; 2]; ANGLED_TIDES],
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
        let tides = CurrentTides::with_crest(beach.crest_fall());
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
        // the domain: water at high water whose nearest shore is a beach of sand, out to `reach`
        let mut bed = vec![0.0; count];
        let mut from_land = vec![f64::INFINITY; count];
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
            bed[index] = -height;
        }
        if let Some(earlier) = earlier.filter(|earlier| {
            earlier.origin.x.to_bits() == origin.x.to_bits()
                && earlier.origin.y.to_bits() == origin.y.to_bits()
                && earlier.columns == columns
                && earlier.rows == rows
                && same_bits(&earlier.bed, &bed)
                && same_bits(&earlier.from_land, &from_land)
        }) {
            return Some(Arc::clone(earlier));
        }
        // the water at a tide `fall` metres below high water: none where thinner than `LEAST_DEPTH`
        let depth_at = |fall: f64| -> Vec<f64> {
            (0..count)
                .map(|index| {
                    let water = bed[index] - fall;
                    if from_land[index].is_finite() && water >= LEAST_DEPTH {
                        water
                    } else {
                        0.0
                    }
                })
                .collect()
        };
        // the sea beyond holds the set-up at nothing: water at the domain's edge, out at sea, at the map's
        // rim or by a shore that is no beach of sand, is open to it
        let open_at = |depth: &[f64]| -> Vec<bool> {
            (0..count)
                .map(|index| {
                    if depth[index] <= 0.0 {
                        return false;
                    }
                    let (column, row) = (index % columns, index / columns);
                    let neighbours = [
                        (column + 1 < columns).then(|| index + 1),
                        (column > 0).then(|| index - 1),
                        (row + 1 < rows).then(|| index + columns),
                        (row > 0).then(|| index - columns),
                    ];
                    from_land[index] >= reach - CELL
                        || neighbours.iter().any(|neighbour| {
                            neighbour.is_none_or(|other| !from_land[other].is_finite())
                        })
                })
                .collect()
        };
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
            let mut orbital = vec![CURRENT_LEAST_STIRRING; count];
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
                orbital[index] =
                    (height / 2.0 * (GRAVITY / water).sqrt()).max(CURRENT_LEAST_STIRRING);
            }
            (push, orbital)
        };
        // The current of the waves square to the shore at a tide `fall` below high water.
        //
        // It goes as one over the friction, and the friction as the current: solved again with the friction
        // of the last current, the answer would swing from too fast to too slow and back. The speed the
        // friction is taken at is the geometric mean of the one it was taken at and the one that came out,
        // which for a current as one over its friction lands on it at once.
        let square = |fall: &f64| -> Square {
            let depth = depth_at(*fall);
            let open = open_at(&depth);
            let mut velocity: Vec<[f64; 2]> = vec![[0.0; 2]; count];
            let mut setup = vec![0.0; count];
            let mut taken: Option<Vec<f64>> = None;
            let (mut total, mut push, mut stirring) = (Vec::new(), Vec::new(), Vec::new());
            for _ in 0..5 {
                // the water is as deep as the bed is under the sea and the set-up together: over a shallow
                // crest the set-up is a good part of the depth (Bowen et al. 1968 count it so)
                total = (0..count)
                    .map(|index| {
                        if depth[index] > 0.0 {
                            (depth[index] + setup[index]).max(LEAST_DEPTH)
                        } else {
                            0.0
                        }
                    })
                    .collect();
                let orbital;
                (push, orbital) = waves(&total);
                // below the bar's crest the square current is left out (`CurrentTides::gone`), so it holds
                // nothing back of the current along the shore either
                let kept = *fall < tides.gone;
                stirring = (0..count)
                    .map(|index| {
                        let current = taken
                            .as_ref()
                            .filter(|_| kept)
                            .map_or(0.0, |taken| taken[index]);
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
            held_to_the_fall(&mut velocity, &setup, &depth, columns, rows);
            Square {
                velocity,
                total,
                push,
                stirring,
                open,
            }
        };
        // the tides of both lists on a core each: each is as costly as the others
        let mut falls: Vec<f64> = tides.square.iter().chain(&tides.angled).copied().collect();
        falls.sort_by(f64::total_cmp);
        falls.dedup();
        let solved = crate::parallel::in_parallel(&falls, square);
        let at = |fall: f64| {
            &solved[falls
                .iter()
                .position(|solved| *solved == fall)
                .expect("each tide solved")]
        };
        // The current along the shore of waves at an angle, at each tide. A wave that comes in at an
        // angle pushes the water along its way as it breaks, so along the shore as well as up it: by its push
        // times the sine of its angle to the shore's square there, which as it shallows turns towards the
        // square, the sine going as its speed (Snell): sin(theta) = sin(theta_deep) sqrt(g d) / c_deep. The
        // sine in deep water is the waves' way (a unit length, east and north) along the shore, so
        // east s_along_east + north s_along_north: the current is the sum of the current of a push of
        // s_along_east and one of s_along_north, each times the waves' way that way (over c_deep, which the
        // consumer knows). The friction is held at the waves' square to the shore, so each is linear in its
        // push: those two currents are solved once and added in any proportion (Longuet-Higgins 1970 takes the
        // friction so). What the waves push up the shore is the square current's, as cos(theta) is near 1 where
        // they break. Each tide's with its own waves and friction: the jet along the bar moves out as the tide
        // falls, as the breakers do (on the test beach, 45 degrees, 55 m out 1.7, 1.2 and 1.0 m/s at the three
        // tides, 65 m out 0.5, 1.6 and 1.7: the middle tide's at every tide was a third off at high water).
        // Below the bar's crest it runs on the bar's seaward side and then on the slope beyond, as the
        // breakers go out with the tide.
        let jobs: Vec<(f64, usize)> = tides
            .angled
            .iter()
            .flat_map(|fall| [(*fall, 0), (*fall, 1)])
            .collect();
        let mut angled = crate::parallel::in_parallel(&jobs, |(fall, way)| {
            let waves = at(*fall);
            let push: Vec<[f64; 2]> = (0..count)
                .map(|index| {
                    let [push_east, push_north] = waves.push[index];
                    let force = push_east.hypot(push_north);
                    let water = waves.total[index];
                    if water <= 0.0 || force == 0.0 {
                        return [0.0, 0.0];
                    }
                    // along the shore: the way out to sea turned a quarter left
                    let [out_east, out_north] = seaward[index];
                    let along = [-out_north, out_east];
                    let size = force * (GRAVITY * water).sqrt() * along[*way];
                    [along[0] * size, along[1] * size]
                })
                .collect();
            let start = vec![0.0; count];
            balance(
                columns,
                rows,
                &waves.total,
                &push,
                &waves.stirring,
                &waves.open,
                start,
            )
            .0
        })
        .into_iter();
        let angled = [(); ANGLED_TIDES]
            .map(|_| [(); 2].map(|_| angled.next().expect("a current for each tide and way")));
        let square = tides.square.map(|fall| at(fall).velocity.clone());
        Some(Arc::new(Circulation {
            origin,
            columns,
            rows,
            square,
            angled,
            depth: depth_at(tides.reference()),
            tides,
            bed,
            from_land,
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
            let high_water = water + self.tides.reference();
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

    /// The current at `point` at the reference tide, east and north in metres a second: nothing off the grid
    /// or on dry sand.
    pub(crate) fn flow(&self, point: Point) -> [f64; 2] {
        self.between(&self.square[1], point)
    }

    /// What the current at `point` is made of: nothing off the grid or on dry sand.
    pub(crate) fn parts(&self, point: Point) -> SeaCurrent {
        let narrow = |field: &[[f64; 2]]| {
            let [east, north] = self.between(field, point);
            [east as f32, north as f32]
        };
        SeaCurrent {
            square: [
                narrow(&self.square[0]),
                narrow(&self.square[1]),
                narrow(&self.square[2]),
            ],
            angled: self
                .angled
                .each_ref()
                .map(|ways| ways.each_ref().map(|field| narrow(field))),
        }
    }

    /// `field` at `point`, from the four cells round it (a dry cell's current is nothing).
    fn between(&self, field: &[[f64; 2]], point: Point) -> [f64; 2] {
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
            flow[0] += weight * field[index][0];
            flow[1] += weight * field[index][1];
        }
        flow
    }
}

/// The balance leaves out the water's inertia, which is what holds a narrow jet back: in a rip's neck the
/// current comes out faster than the water's fall from the set-up behind the bar could make it. No water runs
/// faster than that fall lets, sqrt(2 g (eta behind - eta here)) (Bernoulli), eta behind the highest set-up
/// within `HEAD_REACH`: `velocity` held to it, on a grid `columns` wide of water `depth` deep with `setup`.
fn held_to_the_fall(
    velocity: &mut [[f64; 2]],
    setup: &[f64],
    depth: &[f64],
    columns: usize,
    rows: usize,
) {
    let count = columns * rows;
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
    fn the_tides_follow_the_bar_the_days_since_a_storm_leave() {
        // the usual beach's crest dries 0.42 m below high water, so its current is solved at 0, 0.21 and 0.31
        let usual = super::CurrentTides::after(None);
        assert!((usual.gone - 0.42).abs() < 0.01, "{usual:?}");
        assert!((usual.square[1] - 0.21).abs() < 0.01 && (usual.square[2] - 0.31).abs() < 0.01);
        assert_eq!(usual.angled[3], crate::kinds::TIDE_RANGE_METRES);
        // just after a storm the bar lies further out and lower, so it is covered longer; welded, between
        let storm = super::CurrentTides::after(Some(0));
        let welded = super::CurrentTides::after(Some(60));
        assert!((storm.gone - 0.65).abs() < 0.01, "{storm:?}");
        assert!((welded.gone - 0.55).abs() < 0.01, "{welded:?}");
        assert_eq!(super::CurrentTides::after(Some(10)), usual);
        // every list from high water down
        for tides in [usual, storm, welded] {
            assert!(tides.square.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(tides.angled.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(tides.square[2] < tides.gone);
        }
    }

    #[test]
    fn the_rip_runs_out_at_every_tide_it_is_solved_at_and_the_bar_dries_at_the_tide_it_fades_by() {
        let (layout, _, mui, side) = beach_with_a_groyne();
        let samples = &layout.relief().samples;
        let circulation = layout
            .surface
            .circulation(samples, None)
            .expect("the map has a beach of sand");
        // through the mui past the bar (measured 1.2, 1.0 and 1.0 m/s out to sea, west)
        let parts = circulation.parts(Point::new(mui.x - 55.0, mui.y));
        for [east, _] in parts.square {
            assert!(east < -0.6, "{parts:?}");
        }
        // the bar's crest away from the mui, its least depth across the beach, lies as deep below high water
        // as the tide the square current fades out by
        let crest = (30..80)
            .filter_map(|out| {
                samples.height_at(Point::new(mui.x - f64::from(out), mui.y + side * 120.0))
            })
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((-crest - circulation.tides.gone).abs() < 0.05, "{crest}");
    }

    #[test]
    fn waves_at_an_angle_drive_the_water_along_the_bar_their_way_and_hardly_out_at_sea() {
        let (layout, _, mui, side) = beach_with_a_groyne();
        let circulation = layout
            .surface
            .circulation(&layout.relief().samples, None)
            .expect("the map has a beach of sand");
        // waves of 6 s from the south west, going north east in to the beach, which faces west
        let deep_speed = super::GRAVITY * 6.0 / std::f64::consts::TAU;
        let way = [std::f64::consts::FRAC_1_SQRT_2; 2];
        let along_the_shore = |tide: usize, out: f64, along: f64| {
            let parts = circulation.parts(Point::new(mui.x - out, mui.y + side * along));
            let ways = parts.angled[tide];
            (way[0] * f64::from(ways[0][1]) + way[1] * f64::from(ways[1][1])) / deep_speed
        };
        // over the bar away from the mui, north, before the friction of that current holds it back (the map
        // app's `sea_current`); the jet moves out as the tide falls: at high water on the bar's landward side
        // (measured 1.8 m/s 55 m out, 0.4 at 65), with the bar just covered on its seaward side (1.0 and 1.7)
        for along in [60.0, 120.0] {
            assert!(along_the_shore(0, 55.0, along) > 1.2);
            assert!(along_the_shore(0, 65.0, along) < 0.6);
            assert!(along_the_shore(1, 55.0, along) > 0.8);
            assert!(along_the_shore(1, 65.0, along) > 1.4);
        }
        // the bar dry, on its seaward slope (measured 1.2 m/s 65 m out at 0.7 m below high water), and at low
        // water out on the beach's slope where the waves break then (0.2 to 0.3 from 105 to 160 m out), none on
        // the dry bar
        assert!(along_the_shore(2, 65.0, 120.0) > 0.8);
        assert!(along_the_shore(2, 55.0, 120.0).abs() < 0.01);
        assert!(along_the_shore(3, 65.0, 120.0).abs() < 0.01);
        for out in [105.0, 120.0, 140.0] {
            assert!(along_the_shore(3, out, 120.0) > 0.15, "{out}");
        }
        // out past the breakers almost nothing (0.03 to 0.05) while the bar is covered
        for tide in 0..2 {
            assert!(along_the_shore(tide, 100.0, 120.0).abs() < 0.1);
        }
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
        let fastest = circulation.square[1]
            .iter()
            .map(|flow| flow[0].hypot(flow[1]))
            .fold(0.0, f64::max);
        assert!(fastest > 1.0 && fastest < 2.2, "{fastest}");
    }
}
