//! Hills and hollows: raised and lowered tiles, as one more function of the
//! world.
//!
//! A hill is a bump round the centre of each raised tile. The kernel of one is
//! `k(d) = (1 - (d / R)^2)^2` for `d < R` and 0 beyond, with `R` the distance
//! from a centre to its neighbours' centres, so a hill ends exactly at the
//! centres of the tiles beside it. At a point `p` the hills sum to
//! `f(p) = sum k_i`, and the amplitude there is the mean of the hills' own
//! amplitudes weighted by their kernels, `sum k_i a_i / sum k_i`. The rise is
//!
//! ```text
//! rise(p) = amplitude(p) * s(f(p)),   s(f) = 1 - (1 - min(f, 1))^2
//! ```
//!
//! `s` leaves a lone hill's shape alone (it is 0 where `f` is 0 and rises with
//! it, flat at `f = 1`) and saturates where hills overlap: two neighbouring
//! tiles have `f >= 1` all along the line between their centres, so they make
//! one ridge, three make a plateau, and where the plateau begins the surface
//! has no crease because `s` is flat at 1. Nothing here knows the hex grid
//! except which tiles are near a point, so the grid does not show and the
//! rise has no step anywhere.
//!
//! A lowered tile is the same kernel and sum with no amplitude, and
//! `hollow(p) = s(f_lowered(p))`, between 0 and 1. Not every lowered tile is a hollow: one of a kind whose cliff can
//! slip that is connected to the sea is slipped ground, and takes no hollow (`ledges.rs`).
//!
//! The ground field puts them together (`shape`):
//!
//! ```text
//! keep   = smoothstep(0, WATER_FADE, distance from p to the nearest water)
//! height = (base + rise(p) * room(p) * keep) * (1 - HOLLOW * hollow(p))
//! ```
//!
//! A hill makes way for water, because all inland water stands at one level:
//! a hill that reached a ditch or a pond would leave it on a slope. `keep` is
//! a function of the point alone, so it cannot step where one land meets
//! another near a shore. Lowering multiplies, so land never goes under water
//! and a hollow fades by itself at a shore.
//!
//! A hill does not stack on a foredune (`room`). Sand by the sea already stands over
//! its level where the foredune is, `over` metres, and a high dune behind the beach
//! *is* the foredune there, grown higher, so the rise is multiplied by
//!
//! ```text
//! room(p) = 1 - smoothstep(0, amplitude(p), over(p))
//! ```
//!
//! with `amplitude(p)` the mean of the hills' own amplitudes there (the same weighted
//! mean `rise` uses). Where the foredune is at its level (`over` = 0: behind the lee,
//! on a beach, anywhere there is no foredune) the room is exactly 1 and the hill is
//! what it always was; where the dune already stands as high over its level as the
//! hill would, the hill adds nothing; between, a smoothstep, so there is no crease.
//! `over` is itself a function of the point alone (`land::height`: the foredune over
//! the sand's level, less what a border near the point takes away, so it is 0 on every
//! border and the ground on the other side, which has no foredune, is lifted by the
//! same hill). The hill's own top, `level + amplitude`, is therefore passed by little:
//! at the hill's centre the sum is `over + amplitude * (1 - smoothstep(over / amplitude))`
//! over the level, which exceeds `amplitude` by at most 0.11 of it (where `over` is 0.21 of
//! the amplitude), and the dune is never lowered.
//!
//! Only the hills in the hex a point is in and the six beside it can reach
//! it: a point is at most `RADIUS` from its own centre, and the next ring of
//! centres is more than `R + RADIUS` away.

use crate::hex::{Hex, SPACING};
use crate::point::{smoothstep, Point};

use super::{water, Surface};

/// How far a hill reaches from its centre, in metres.
const REACH: f64 = SPACING;
/// How far from water a hill is in full, in metres: from the water's edge it
/// grows over this distance.
pub(super) const WATER_FADE: f64 = 12.0;
/// How much of the ground a hollow takes away at its middle: a lowered tile
/// stands at 0.3 times what it would.
pub(super) const HOLLOW: f64 = 0.7;

/// A raised tile: where it is and how high its hill stands, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hill {
    pub(crate) hex: Hex,
    pub(crate) amplitude: f64,
}

/// What some of the hexes of a map have, in a table with a place for every hex of the box they
/// fit in: a point of the map asks about seven hexes, and a map has millions of points.
#[derive(Debug)]
struct ByHex<T> {
    /// The lowest `q` and `r` that have something, and how many of each the box has.
    low: (i32, i32),
    columns: usize,
    rows: usize,
    held: Vec<Option<T>>,
    is_empty: bool,
}

impl<T: Copy> ByHex<T> {
    fn new(hexes: impl Iterator<Item = (Hex, T)> + Clone) -> ByHex<T> {
        // the box round the hexes; none (a map with no hills) is an empty box at the origin, not
        // one from i32::MAX to i32::MIN, whose size and places overflow
        let corners = hexes.clone().fold(
            None,
            |corners: Option<((i32, i32), (i32, i32))>, (hex, _)| {
                let ((low_q, low_r), (high_q, high_r)) =
                    corners.unwrap_or(((hex.q, hex.r), (hex.q, hex.r)));
                Some((
                    (low_q.min(hex.q), low_r.min(hex.r)),
                    (high_q.max(hex.q), high_r.max(hex.r)),
                ))
            },
        );
        let (low, columns, rows) = match corners {
            Some((low, high)) => (
                low,
                usize::try_from(high.0 - low.0 + 1).unwrap_or(0),
                usize::try_from(high.1 - low.1 + 1).unwrap_or(0),
            ),
            None => ((0, 0), 0, 0),
        };
        let mut by_hex = ByHex {
            low,
            columns,
            rows,
            held: vec![None; columns * rows],
            is_empty: true,
        };
        for (hex, value) in hexes {
            let place = by_hex.place(hex).expect("the box holds every hex");
            by_hex.held[place] = Some(value);
            by_hex.is_empty = false;
        }
        by_hex
    }

    fn place(&self, hex: Hex) -> Option<usize> {
        let column = usize::try_from(hex.q - self.low.0).ok()?;
        let row = usize::try_from(hex.r - self.low.1).ok()?;
        (column < self.columns && row < self.rows).then(|| row * self.columns + column)
    }

    fn get(&self, hex: Hex) -> Option<T> {
        self.place(hex).and_then(|place| self.held[place])
    }

    /// Every hex that has something, row after row of the table, with what it has.
    fn each(&self, mut visit: impl FnMut(Hex, T)) {
        for (place, held) in self.held.iter().enumerate() {
            if let Some(value) = held {
                let (column, row) = (place % self.columns, place / self.columns);
                visit(
                    Hex::new(self.low.0 + column as i32, self.low.1 + row as i32),
                    *value,
                );
            }
        }
    }
}

/// The raised and lowered tiles of a map, to be asked what they do at a point.
#[derive(Debug)]
pub(crate) struct Hills {
    raised: ByHex<f64>,
    lowered: ByHex<()>,
    /// The raised tiles of a kind that stands as downs, and the sea and the places off the map beside them,
    /// with how high the down stands there (`layout/lifts.rs`): laid on the downs' own ground only
    /// (`downs.rs`), and not on any other.
    downs: ByHex<f64>,
    /// The centres of the lowered tiles of a kind whose cliff can slip that are connected to the sea: no
    /// hollow, but ground that has slipped (`ledges.rs`).
    slipped: Vec<Point>,
}

impl Hills {
    pub(crate) fn new(raised: &[Hill], lowered: &[Hex], downs: &[Hill]) -> Hills {
        Hills {
            raised: ByHex::new(raised.iter().map(|hill| (hill.hex, hill.amplitude))),
            lowered: ByHex::new(lowered.iter().map(|hex| (*hex, ()))),
            downs: ByHex::new(downs.iter().map(|hill| (hill.hex, hill.amplitude))),
            slipped: Vec::new(),
        }
    }

    /// The same with `slipped` the tiles of slipped ground, which are not among the lowered tiles `new` was given:
    /// they take no hollow.
    pub(crate) fn with_slipped(self, slipped: &[Hex]) -> Hills {
        Hills {
            slipped: slipped.iter().map(|hex| hex.centre()).collect(),
            ..self
        }
    }

    /// The centres of the tiles of slipped ground.
    pub(super) fn slipped(&self) -> &[Point] {
        &self.slipped
    }

    /// Every raised tile with how high its hill stands, then every lowered one with nothing.
    pub(super) fn each(&self, mut visit: impl FnMut(Hex, Option<f64>)) {
        self.raised
            .each(|hex, amplitude| visit(hex, Some(amplitude)));
        self.lowered.each(|hex, ()| visit(hex, None));
    }

    /// Every tile of slipped ground.
    pub(super) fn each_slipped(&self, visit: impl FnMut(Point)) {
        self.slipped.iter().copied().for_each(visit);
    }

    /// Every place of the downs with how high the down stands there.
    pub(super) fn each_down(&self, visit: impl FnMut(Hex, f64)) {
        self.downs.each(visit);
    }

    /// The sum of the kernels of the raised tiles at `point` and the sum of
    /// each kernel times its tile's amplitude.
    fn raised_at(&self, point: Point) -> (f64, f64) {
        summed(&self.raised, point)
    }

    /// What the raised tiles add at `point`, before the water makes way, in metres.
    pub(super) fn rise(&self, point: Point) -> f64 {
        risen(&self.raised, point)
    }

    /// What the downs add at `point` on the ground of a kind that stands as downs, before it comes down to water,
    /// in metres: the same kernels, sum and mean as a hill's (`rise`), of the downs' own amplitudes.
    pub(super) fn down(&self, point: Point) -> f64 {
        risen(&self.downs, point)
    }

    /// How much of the rise is left where the ground already stands `over`
    /// metres over its own level (a foredune): 1 where it does not, falling to
    /// 0 as `over` reaches the amplitude of the hills there (see `shape`).
    pub(super) fn room(&self, point: Point, over: f64) -> f64 {
        if over <= 0.0 {
            return 1.0;
        }
        let (total, weighted) = self.raised_at(point);
        if total == 0.0 {
            return 1.0;
        }
        1.0 - smoothstep(0.0, weighted / total, over)
    }

    /// How much of a hollow there is at `point`: 0 outside, 1 at its middle.
    pub(super) fn hollow(&self, point: Point) -> f64 {
        if self.lowered.is_empty {
            return 0.0;
        }
        let total: f64 = near(point)
            .into_iter()
            .filter(|hex| self.lowered.get(*hex).is_some())
            .map(|hex| kernel(point, hex))
            .sum();
        saturate(total)
    }
}

/// The sum of the kernels of the hexes of `table` at `point` and the sum of each kernel times its amplitude.
fn summed(table: &ByHex<f64>, point: Point) -> (f64, f64) {
    let (mut total, mut weighted) = (0.0, 0.0);
    for hex in near(point) {
        if let Some(amplitude) = table.get(hex) {
            let kernel = kernel(point, hex);
            total += kernel;
            weighted += kernel * amplitude;
        }
    }
    (total, weighted)
}

/// The rise of the hexes of `table` at `point`: the mean of their amplitudes weighted by their kernels,
/// saturated where the kernels add up to 1 or more.
fn risen(table: &ByHex<f64>, point: Point) -> f64 {
    if table.is_empty {
        return 0.0;
    }
    let (total, weighted) = summed(table, point);
    if total == 0.0 {
        return 0.0;
    }
    weighted / total * saturate(total)
}

/// The hex `point` is in and the six beside it, in a fixed order: every tile
/// whose hill can reach the point.
fn near(point: Point) -> [Hex; 7] {
    let home = Hex::containing(point);
    let beside = home.neighbours();
    [
        home, beside[0], beside[1], beside[2], beside[3], beside[4], beside[5],
    ]
}

/// The kernel of the hill of `hex` at `point`: 1 at its centre, 0 from `REACH` on.
fn kernel(point: Point, hex: Hex) -> f64 {
    let along = point - hex.centre();
    let fraction = (along.x * along.x + along.y * along.y) / (REACH * REACH);
    if fraction >= 1.0 {
        0.0
    } else {
        let left = 1.0 - fraction;
        left * left
    }
}

/// `1 - (1 - min(f, 1))^2`: where hills add up to 1 or more they are at full height.
fn saturate(total: f64) -> f64 {
    let short = 1.0 - total.min(1.0);
    1.0 - short * short
}

/// The height of the ground at `point` with the hills and hollows laid on `base`,
/// where `over` is how many metres of `base` already stand over the ground's own
/// level because of a foredune (0 on ground that has none).
pub(super) fn shape(surface: &Surface, point: Point, base: f64, over: f64) -> f64 {
    let hills = &surface.hills;
    let rise = hills.rise(point) * hills.room(point, over);
    let raised = if rise > 0.0 {
        let keep = smoothstep(
            0.0,
            WATER_FADE,
            water::distance(surface, point, WATER_FADE, true),
        );
        base + rise * keep
    } else {
        base
    };
    raised * (1.0 - HOLLOW * hills.hollow(point))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::spiral;
    use crate::random::Random;

    /// The sum of the kernels of `hexes` at `point`, looking at every one of them.
    fn brute_force(point: Point, hexes: &[(Hex, f64)]) -> (f64, f64) {
        let (mut total, mut weighted) = (0.0, 0.0);
        for (hex, amplitude) in hexes {
            let distance = point.distance(hex.centre());
            if distance < REACH {
                let kernel = (1.0 - (distance / REACH).powi(2)).powi(2);
                total += kernel;
                weighted += kernel * amplitude;
            }
        }
        (total, weighted)
    }

    #[test]
    fn a_map_with_no_hills_has_an_empty_table_that_finds_nothing_anywhere() {
        // no hexes made a box from i32::MAX to i32::MIN, whose size overflowed in a debug build
        let none = ByHex::<f64>::new(std::iter::empty());
        assert!(none.is_empty);
        for hex in [
            Hex::new(0, 0),
            Hex::new(-7, 12),
            Hex::new(i32::MAX, i32::MIN),
        ] {
            assert_eq!(none.get(hex), None);
        }
        let mut visited = 0;
        none.each(|_, _| visited += 1);
        assert_eq!(visited, 0);
        // one hex far from the origin is a box of one
        let one = ByHex::new(std::iter::once((Hex::new(-40, 25), 2.5)));
        assert_eq!(one.get(Hex::new(-40, 25)), Some(2.5));
        assert_eq!(one.get(Hex::new(-39, 25)), None);
    }

    #[test]
    fn looking_only_at_the_hex_of_a_point_and_its_neighbours_finds_every_hill_that_reaches_it() {
        let mut random = Random::new(12);
        let tiles = spiral(61);
        let raised: Vec<(Hex, f64)> = tiles
            .iter()
            .filter_map(|hex| {
                let amplitude = 1.0 + random.unit() * 9.0;
                (random.unit() < 0.5).then_some((*hex, amplitude))
            })
            .collect();
        let lowered: Vec<Hex> = tiles
            .iter()
            .copied()
            .filter(|hex| raised.iter().all(|(taken, _)| taken != hex) && random.unit() < 0.5)
            .collect();
        let hills = Hills::new(
            &raised
                .iter()
                .map(|(hex, amplitude)| Hill {
                    hex: *hex,
                    amplitude: *amplitude,
                })
                .collect::<Vec<_>>(),
            &lowered,
            &[],
        );
        let lowered_amplitudes: Vec<(Hex, f64)> = lowered.iter().map(|hex| (*hex, 0.0)).collect();
        for _ in 0..20_000 {
            let point = Point::new(random.unit() * 300.0 - 150.0, random.unit() * 300.0 - 130.0);
            let (total, weighted) = brute_force(point, &raised);
            let wanted = if total == 0.0 {
                0.0
            } else {
                weighted / total * saturate(total)
            };
            assert!((hills.rise(point) - wanted).abs() < 1e-12, "{point:?}");
            let (low_total, _) = brute_force(point, &lowered_amplitudes);
            assert!(
                (hills.hollow(point) - saturate(low_total)).abs() < 1e-12,
                "{point:?}"
            );
        }
    }

    #[test]
    fn a_lone_hill_is_its_amplitude_at_its_centre_and_nothing_from_a_spacing_out() {
        let hex = Hex::new(2, 1);
        let hills = Hills::new(
            &[Hill {
                hex,
                amplitude: 4.0,
            }],
            &[],
            &[],
        );
        assert!((hills.rise(hex.centre()) - 4.0).abs() < 1e-12);
        for direction in 0..6 {
            assert!(hills.rise(hex.neighbour(direction).centre()) < 1e-12);
        }
        assert_eq!(hills.rise(hex.centre() + Point::new(REACH, 0.0)), 0.0);
        assert_eq!(hills.rise(hex.centre() + Point::new(40.0, 0.0)), 0.0);
        // No other hill to average with: the rise is the amplitude times 1 - (1 - k)^2.
        let halfway = hex.centre() + Point::new(REACH / 2.0, 0.0);
        let kernel: f64 = (1.0_f64 - 0.25).powi(2);
        assert!((hills.rise(halfway) - 4.0 * (1.0 - (1.0 - kernel).powi(2))).abs() < 1e-12);
        assert_eq!(hills.hollow(hex.centre()), 0.0);
    }

    #[test]
    fn two_neighbours_are_at_full_height_all_along_the_line_between_their_centres() {
        let (first, second) = (Hex::new(0, 0), Hex::new(1, 0));
        let hills = Hills::new(
            &[
                Hill {
                    hex: first,
                    amplitude: 3.0,
                },
                Hill {
                    hex: second,
                    amplitude: 5.0,
                },
            ],
            &[],
            &[],
        );
        let (from, to) = (first.centre(), second.centre());
        for step in 0..=100 {
            let point = from + (to - from) * (f64::from(step) / 100.0);
            let rise = hills.rise(point);
            assert!((3.0 - 1e-9..=5.0 + 1e-9).contains(&rise), "{step}: {rise}");
        }
        // Nothing past the two centres has the full height: it falls away.
        assert!(hills.rise(from - Point::new(15.0, 0.0)) < 3.0 - 0.1);
    }

    #[test]
    fn a_hollow_is_one_at_the_middle_of_a_lowered_tile_and_nothing_at_its_neighbours() {
        let hex = Hex::new(3, 3);
        let hills = Hills::new(&[], &[hex], &[]);
        assert_eq!(hills.hollow(hex.centre()), 1.0);
        for direction in 0..6 {
            assert!(hills.hollow(hex.neighbour(direction).centre()) < 1e-12);
        }
        assert_eq!(hills.rise(hex.centre()), 0.0);
    }

    #[test]
    fn a_hill_has_all_its_room_where_the_ground_stands_at_its_level_none_where_the_dune_is_as_high_as_the_hill_and_a_smoothstep_between(
    ) {
        let hex = Hex::new(1, 1);
        let hills = Hills::new(
            &[Hill {
                hex,
                amplitude: 8.0,
            }],
            &[],
            &[],
        );
        let middle = hex.centre();
        // No foredune (or none here): the rise is what it always was, exactly.
        assert_eq!(hills.room(middle, 0.0), 1.0);
        assert_eq!(hills.room(middle, -2.0), 1.0);
        // A dune as high over the sand's level as the hill: no room; higher: none either.
        assert_eq!(hills.room(middle, 8.0), 0.0);
        assert_eq!(hills.room(middle, 12.0), 0.0);
        // Half way up the hill's height: half the room, falling smoothly and never rising.
        assert!((hills.room(middle, 4.0) - 0.5).abs() < 1e-12);
        let mut before = 1.0;
        for step in 0..=160 {
            let room = hills.room(middle, f64::from(step) * 0.05);
            assert!(room <= before + 1e-12);
            // No crease: the room changes by little from step to step (the steepest is 1.5 per amplitude).
            assert!((before - room).abs() < 1.5 * 0.05 / 8.0 + 1e-9);
            before = room;
        }
        // Where no hill reaches there is nothing to make room for.
        assert_eq!(hills.room(middle + Point::new(60.0, 0.0), 5.0), 1.0);
    }

    #[test]
    fn a_hill_on_a_dune_stands_no_higher_over_the_sands_level_than_the_hill_alone_by_more_than_a_ninth_of_it_and_never_lower_than_the_dune(
    ) {
        let hex = Hex::new(1, 1);
        let amplitude = 8.0;
        let hills = Hills::new(&[Hill { hex, amplitude }], &[], &[]);
        let middle = hex.centre();
        for step in 0..=70 {
            let over = f64::from(step) * 0.1;
            // At the hill's centre: the dune plus what is left of the hill's rise.
            let height = over + hills.rise(middle) * hills.room(middle, over);
            assert!(height >= over - 1e-12);
            assert!(height <= amplitude * (1.0 + 1.0 / 9.0), "{over}: {height}");
        }
    }
}
