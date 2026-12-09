//! Swales: the long shallow troughs, with low ridges between, that a river
//! foreland has parallel to the water (the scars of the river's old courses).
//!
//! A kind says it has them (`Land::swales`); the height is the ground's level
//! plus a wave of the distance `d` to the nearest open-water shore:
//!
//! ```text
//! relief(p) = a(p) * strength(d) * cos(2 pi (d / spacing + wobble(p)))
//! ```
//!
//! so the troughs and ridges are lines of equal distance, parallel to the
//! shore wherever it goes, `spacing` apart on average. `wobble` is slow noise
//! (wavelength 80 m, up to 0.15 of a cycle), which makes the spacing about 18 to
//! 22 m and not 20 (and keeps a line parallel to the shore, which crosses the
//! wobble slowly, far flatter than a line across it), and `a` varies the depth
//! from 0.75 to 1 of `relief`. `strength` is
//! 0 at the shore, 1 from 12 m, and falls to 0 again over the outer 0.4 of the
//! reach. A function of the point alone: the ground under it only says whether
//! the kind has swales, and the relief it makes dies away on every border with
//! the rest of the ground's wander (`land::height`).
//!
//! The scatter asks where the nearest trough is (`trough_near`) to lay pools in
//! it, long and along it.

use crate::kinds::Swales;
use crate::point::{smoothstep, Point};
use crate::random::value_noise;

use super::shore;
use super::Surface;

/// From how far from the shore the swales are at full depth, in metres.
const FADE_IN: f64 = 12.0;
/// How much of the reach, from the shore, the swales keep their depth over.
const FULL_UNTIL: f64 = 0.6;
/// The wobble of the spacing: wavelength in metres, and how far it moves the phase in cycles.
const WOBBLE_WAVELENGTH: f64 = 80.0;
const WOBBLE_SWING: f64 = 0.15;
/// The depth's variation: wavelength in metres, and the fraction of the depth it takes away at most.
const DEPTH_WAVELENGTH: f64 = 70.0;
const DEPTH_SWING: f64 = 0.25;
/// How many times `trough_near` steps towards the middle of the trough.
const STEPS: usize = 6;
/// How far either side of a trough's middle the direction of the trough is taken from, in metres.
const CHORD: f64 = 6.0;
/// How far from the middle of a trough, in cycles, a point still counts as being in it.
const SETTLED: f64 = 0.01;

const SALT_WOBBLE: u64 = 0x7377_616c_0001;
const SALT_DEPTH: u64 = 0x7377_616c_0002;

/// The middle of a trough and the way it runs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Trough {
    /// A point on the line along the bottom of the trough.
    pub(crate) middle: Point,
    /// The unit vector along the trough: parallel to the shore there.
    pub(crate) along: Point,
    /// The unit vector at right angles to the way to the nearest shore, at the middle
    /// itself: which way the trough runs there, as against the chord of the stretch
    /// round it. They differ where the nearest shore changes (a bay's middle, a spit's tip).
    pub(crate) tangent: Point,
}

fn is_shore(surface: &Surface) -> impl Fn(usize) -> bool + '_ {
    |chain| surface.chains.borders_open_water(chain)
}

/// How many cycles of the wave `point` is from the shore: `distance` over the
/// spacing, and the wobble. A trough is at a half cycle.
fn phase(surface: &Surface, point: Point, distance: f64, swales: Swales) -> f64 {
    let wobble = value_noise(
        surface.seed,
        point.x / WOBBLE_WAVELENGTH,
        point.y / WOBBLE_WAVELENGTH,
        SALT_WOBBLE,
    );
    distance / swales.spacing + WOBBLE_SWING * wobble
}

/// How much of its depth the wave has at `distance` from the shore.
fn strength(distance: f64, swales: Swales) -> f64 {
    smoothstep(0.0, FADE_IN, distance)
        * (1.0 - smoothstep(FULL_UNTIL * swales.reach, swales.reach, distance))
}

/// Whether an open-water shore is within the reach of the swales of `swales` of `point`.
pub(super) fn reaches(surface: &Surface, point: Point, swales: Swales) -> bool {
    surface
        .chains
        .index
        .nearest(point, swales.reach, is_shore(surface))
        < swales.reach
}

/// What the swales add to the ground at `point`, in metres: negative in a trough.
pub(super) fn relief(surface: &Surface, point: Point, swales: Swales) -> f64 {
    let Some(shore) = shore::nearest(surface, point, swales.reach, is_shore(surface)) else {
        return 0.0;
    };
    let depth = value_noise(
        surface.seed,
        point.x / DEPTH_WAVELENGTH,
        point.y / DEPTH_WAVELENGTH,
        SALT_DEPTH,
    );
    let wave = (std::f64::consts::TAU * phase(surface, point, shore.distance, swales)).cos();
    swales.relief
        * (1.0 - DEPTH_SWING * (0.5 + 0.5 * depth))
        * strength(shore.distance, swales)
        * wave
}

/// The point of the trough nearest to `point`, found by stepping across the
/// swales (away from or towards the shore) to where the wave is at its lowest,
/// with the direction the shore has there. `None` where no shore is within reach,
/// or the steps do not settle.
fn settle(surface: &Surface, point: Point, swales: Swales) -> Option<Trough> {
    let mut middle = point;
    for step in 0..=STEPS {
        let shore = shore::nearest(surface, middle, swales.reach, is_shore(surface))?;
        let cycles = phase(surface, middle, shore.distance, swales);
        // A trough is at an odd number of half cycles.
        let wanted = (cycles - 0.5).round() + 0.5;
        if (wanted - cycles).abs() < SETTLED {
            let along = Point::new(-shore.away.y, shore.away.x);
            return Some(Trough {
                middle,
                along,
                tangent: along,
            });
        }
        if step == STEPS {
            return None;
        }
        middle = middle + shore.away * ((wanted - cycles) * swales.spacing);
    }
    None
}

/// The nearest trough to `point`, and the way it runs: the chord of the trough
/// from `CHORD` metres either side of its middle, so that a pool laid along it
/// follows the trough over its own length and not the wiggle of the shore at one point.
pub(super) fn trough_near(surface: &Surface, point: Point, swales: Swales) -> Option<Trough> {
    let here = settle(surface, point, swales)?;
    let ahead = settle(surface, here.middle + here.along * CHORD, swales);
    let behind = settle(surface, here.middle - here.along * CHORD, swales);
    let along = match (ahead, behind) {
        (Some(ahead), Some(behind)) => {
            let chord = ahead.middle - behind.middle;
            if chord.length() > 1e-6 {
                chord * (1.0 / chord.length())
            } else {
                here.along
            }
        }
        _ => here.along,
    };
    Some(Trough {
        middle: here.middle,
        along,
        tangent: here.tangent,
    })
}
