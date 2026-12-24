//! The foredune: what sand does where it meets the sea.
//!
//! A coast has a beach that rises gently from the water, then *one* ridge
//! parallel to the shore, the foredune, and lower ground behind it. The height
//! is a function of the point's distance `d` from the sea shore and of the part
//! of the shore it is across from (the crest is higher and lower along the
//! shore), so its contours are lines along the shore. In metres above the water:
//!
//! ```text
//! beach      0 .. 12   rises 0.10 m per metre (1:10)         1.54 m at 15 m
//! foot ramp 12 .. 20   the slope grows from 0.10 to 0.36     3.04 m at 20 m: the dune foot
//! face      20 .. D    the seaward slope, 0.36 (about 1:3)   up to the crest
//! crest ramp  6 m      the slope falls to 0 at the crest, D from 28 to 42 m
//! lee      D .. D+30   an S-curve from the crest down to the sand's own level, 58 to 72 m
//! ```
//!
//! The crest stands `H` above the water, 7 to 10 m along most of the shore (value
//! noise of wavelength 45 m) and, where a second, slower noise is high, a *notch*
//! (a blowout) down to 4.8 m, smoothly: never below the dune foot and never a
//! step. `D` follows from `H` because the face keeps its slope, so a higher crest
//! stands farther from the water.
//!
//! What stands over the sand's level makes way for any water that is not the sea,
//! over the last 12 m as a hill does (`hills::WATER_FADE`): a pond is cut into the
//! ground with a 2 m bank and could not stand in a ridge.
//!
//! The profile replaces the sea's own pull on the sand (`land::height` leaves
//! that chain out) and leaves the other borders' pull alone, which is what cuts
//! it off where the strip of sand is narrower than the profile: a border pulls
//! the height to its own, over a reach that grows with how far the height is
//! from it. The profile ends at the sand's level with no slope, so it joins the
//! ordinary relief with no crease. The wander of the sand is damped over the
//! face and the crest, so the ridge is a ridge and not a row of bumps, and comes
//! back over the lee; over the beach it is damped to what the beach is high, so
//! it never takes the sand under the water.
//!
//! A short shore of sand held between two shoulders of higher ground (a cove) has
//! no foredune: its beach rises to a berm and stops (`pocket.rs`), and a bay
//! between a cove and a coast has some of each, by how much of a pocket it is. Nor has a beach under raised
//! rock (`back_wall.rs`).

use crate::kinds::TileKind;
use crate::point::{smoothstep, Point};
use crate::random::value_noise;

use super::{hills, pocket, shore, water, Surface};

/// The slope of the beach, in metres of height per metre: a pocket beach's too (`pocket.rs`).
pub(super) const BEACH_SLOPE: f64 = 0.10;
/// How far the beach keeps that slope, in metres from the water.
const BEACH_RUN: f64 = 12.0;
/// Over how many metres the slope grows from the beach's to the face's.
const FOOT_RAMP: f64 = 8.0;
/// The slope of the seaward face, about 1 in 3.
const FACE_SLOPE: f64 = 0.36;
/// Over how many metres the slope falls from the face's to nothing, under the crest.
const CREST_RAMP: f64 = 6.0;
/// How long the lee is, from the crest to the sand's level, in metres.
const LEE: f64 = 30.0;

/// The crest's height over most of the shore, and how far noise moves it either way, in metres.
const CREST_MEAN: f64 = 8.5;
const CREST_SWING: f64 = 1.5;
/// How far apart the highs of the crest are, and the notches, in metres.
const CREST_WAVELENGTH: f64 = 45.0;
const NOTCH_WAVELENGTH: f64 = 120.0;
/// The notch noise at which a notch begins and where it is whole.
const NOTCH_FROM: f64 = 0.45;
const NOTCH_WHOLE: f64 = 0.8;
/// The crest's height in the middle of a notch, in metres.
const NOTCH_CREST: f64 = 4.8;
/// How far the nearest part of the shore may be before the shore on the
/// other side of a bay counts, in metres (see `shore::across_from`).
const BLEND: f64 = 6.0;
/// How much of the sand's own wander is taken out over the face and the crest.
const RIDGE_CALM: f64 = 0.8;
/// Where the damping of the wander begins, from the water, in metres.
const CALM_FROM: f64 = 8.0;

/// How far from the sea the foredune reaches at the most, in metres.
pub(super) const REACH: f64 = 75.0;

const SALT_CREST: u64 = 0x666f_7265_0001;
const SALT_NOTCH: u64 = 0x666f_7265_0002;

/// What the foredune makes of the sand at a point.
#[derive(Debug, Clone, Copy)]
pub(super) struct Dune {
    /// The height the sand stands at here before its own wander, in metres: the
    /// sand's level where the foredune does not reach.
    pub(super) level: f64,
    /// What the wander of the sand is multiplied by: 1 outside the ridge.
    pub(super) calm: f64,
}

/// The rise over the first `BEACH_RUN` metres and the foot ramp: where the
/// slope of the face begins to be the whole of it.
fn foot_height() -> f64 {
    BEACH_SLOPE * BEACH_RUN + (BEACH_SLOPE + FACE_SLOPE) / 2.0 * FOOT_RAMP
}

/// The distance from the water of the crest of height `crest`: the face keeps its slope.
fn crest_distance(crest: f64) -> f64 {
    let face_rise = crest - foot_height() - FACE_SLOPE * CREST_RAMP / 2.0;
    BEACH_RUN + FOOT_RAMP + face_rise / FACE_SLOPE + CREST_RAMP
}

/// The integral of a smoothstep ramp over `0..=fraction` of its length, in
/// units of that length: `u^3 - u^4 / 2`.
fn ramp_area(fraction: f64) -> f64 {
    fraction.powi(3) - fraction.powi(4) / 2.0
}

/// The height of the profile at `distance` from the water, in metres: a crest
/// of height `crest`, running down to `level` behind it.
fn profile(distance: f64, crest: f64, level: f64) -> f64 {
    let foot_start = BEACH_RUN;
    let foot_end = foot_start + FOOT_RAMP;
    let crest_at = crest_distance(crest);
    let ramp_start = crest_at - CREST_RAMP;
    if distance <= foot_start {
        BEACH_SLOPE * distance
    } else if distance <= foot_end {
        let along = distance - foot_start;
        BEACH_SLOPE * foot_start
            + BEACH_SLOPE * along
            + (FACE_SLOPE - BEACH_SLOPE) * FOOT_RAMP * ramp_area(along / FOOT_RAMP)
    } else if distance <= ramp_start {
        foot_height() + FACE_SLOPE * (distance - foot_end)
    } else if distance <= crest_at {
        let along = distance - ramp_start;
        foot_height() + FACE_SLOPE * (ramp_start - foot_end) + FACE_SLOPE * along
            - FACE_SLOPE * CREST_RAMP * ramp_area(along / CREST_RAMP)
    } else if distance < crest_at + LEE {
        level + (crest - level) * (1.0 - smoothstep(crest_at, crest_at + LEE, distance))
    } else {
        level
    }
}

/// The crest's height from the two noises, at a part of the shore.
fn crest_height([high, notch]: [f64; 2]) -> f64 {
    let crest = CREST_MEAN + CREST_SWING * high;
    let notched = smoothstep(NOTCH_FROM, NOTCH_WHOLE, notch);
    crest - (crest - NOTCH_CREST) * notched
}

/// What the foredune makes of the ground at `point`, for sand whose level is
/// `level`; `None` where the sea it meets is more than `REACH` metres off.
pub(super) fn at(surface: &Surface, point: Point, ground: TileKind, level: f64) -> Option<Dune> {
    // The sea this sand meets: sand that is cut off from the sea by another ground has no foredune.
    let sea =
        |chain: usize| surface.chains.borders_sea(chain) && surface.chains.separates(chain, ground);
    let shore = shore::nearest(surface, point, REACH, sea)?;
    let seed = surface.seed;
    let noises = shore::across_from(surface, point, shore.distance, BLEND, sea, |foot| {
        [
            value_noise(
                seed,
                foot.x / CREST_WAVELENGTH,
                foot.y / CREST_WAVELENGTH,
                SALT_CREST,
            ),
            value_noise(
                seed,
                foot.x / NOTCH_WAVELENGTH,
                foot.y / NOTCH_WAVELENGTH,
                SALT_NOTCH,
            ),
        ]
    });
    let pocket = surface.chains.pocket.as_ref().map_or(0.0, |shares| {
        pocket::across_from(surface, point, shore.distance, shares, sea)
    });
    // under a wall behind the beach there is no foredune either (`back_wall.rs`)
    let pocket = surface
        .walls
        .as_ref()
        .map_or(pocket, |walls| pocket.max(walls.beach(point)));
    let crest = crest_height(noises);
    let crest_at = crest_distance(crest);
    let ridge = smoothstep(CALM_FROM, BEACH_RUN + FOOT_RAMP, shore.distance)
        * (1.0 - smoothstep(crest_at, crest_at + LEE, shore.distance));
    let mut standing = profile(shore.distance, crest, level);
    // a pocket beach has a berm and no foredune (`pocket.rs`); a bay between a cove and a coast some of each
    if pocket > 0.0 {
        standing += pocket * (pocket::profile(shore.distance, level) - standing);
    }
    if standing > level {
        // What stands over the sand's level makes way for the water that is not the
        // sea (a pond, a ditch, a lake), as a hill does: the ground cuts into it.
        let keep = smoothstep(
            0.0,
            hills::WATER_FADE,
            water::distance(surface, point, hills::WATER_FADE, false),
        );
        standing = level + (standing - level) * keep;
    }
    // The wander is also kept under the height of the beach, so that it never
    // takes the sand under the water: over the beach it is the sand's own wander
    // times the square of how much of its level the beach has reached. A pocket
    // beach's is its own: none on the beach and the berm.
    let beach = (standing / level).clamp(0.0, 1.0).powi(2);
    let mut calm = (1.0 - RIDGE_CALM * ridge) * beach;
    if pocket > 0.0 {
        calm += pocket * (pocket::calm(shore.distance) - calm);
    }
    Some(Dune {
        level: standing,
        calm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The crest's highest, in metres.
    const HIGHEST_CREST: f64 = CREST_MEAN + CREST_SWING;

    #[test]
    fn the_beach_is_a_tenth_and_the_dune_foot_is_three_metres_at_twenty() {
        assert_eq!(profile(0.0, 8.0, 3.0), 0.0);
        assert!((profile(10.0, 8.0, 3.0) - 1.0).abs() < 1e-12);
        let at_fifteen = profile(15.0, 8.0, 3.0);
        assert!((1.4..1.7).contains(&at_fifteen), "{at_fifteen}");
        assert!((profile(20.0, 8.0, 3.0) - 3.04).abs() < 0.01);
    }

    #[test]
    fn the_crest_is_where_the_face_says_and_as_high_as_asked() {
        for crest in [4.8, 6.0, 7.0, 8.5, 10.0] {
            let at = crest_distance(crest);
            assert!((profile(at, crest, 3.0) - crest).abs() < 1e-9, "{crest}");
            assert!(profile(at - 1.0, crest, 3.0) < crest);
            assert!(profile(at + 1.0, crest, 3.0) < crest);
        }
        // From a 7 m crest to a 10 m one the crest moves from 34 to 42 m.
        assert!((crest_distance(7.0) - 34.0).abs() < 0.5);
        assert!((crest_distance(HIGHEST_CREST) - 42.3).abs() < 0.5);
    }

    #[test]
    fn the_profile_is_the_sands_level_from_the_end_of_the_lee_and_never_steps() {
        for crest in [4.8, 7.0, 10.0] {
            let end = crest_distance(crest) + LEE;
            assert!(end <= REACH);
            assert_eq!(profile(end, crest, 3.0), 3.0);
            assert_eq!(profile(REACH, crest, 3.0), 3.0);
            let mut previous = profile(0.0, crest, 3.0);
            let mut steepest = 0.0_f64;
            let mut slope_before = BEACH_SLOPE;
            for step in 1..=1600 {
                let distance = f64::from(step) * 0.05;
                let height = profile(distance, crest, 3.0);
                let slope = (height - previous) / 0.05;
                // No corner: the slope changes by little between steps.
                assert!(
                    (slope - slope_before).abs() < 0.02,
                    "{crest} at {distance}: {slope_before} to {slope}"
                );
                steepest = steepest.max(slope.abs());
                slope_before = slope;
                previous = height;
            }
            assert!(steepest <= FACE_SLOPE + 1e-6 || steepest <= 1.5 * (crest - 3.0) / LEE + 1e-6);
        }
    }

    #[test]
    fn the_lee_is_gentler_than_the_face_on_a_crest_of_ordinary_height() {
        let crest = 8.5;
        let end = crest_distance(crest);
        let steepest_lee = (0..600)
            .map(|step| {
                let distance = end + f64::from(step) * 0.05;
                (profile(distance, crest, 3.0) - profile(distance + 0.05, crest, 3.0)) / 0.05
            })
            .fold(0.0_f64, f64::max);
        assert!(steepest_lee < FACE_SLOPE * 0.85, "{steepest_lee}");
    }

    #[test]
    fn a_notch_never_takes_the_crest_below_the_dune_foot() {
        for step in 0..=40 {
            let notch = -1.0 + f64::from(step) * 0.05;
            for high in [-1.0, 0.0, 1.0] {
                let crest = crest_height([high, notch]);
                assert!((NOTCH_CREST - 1e-9..=HIGHEST_CREST + 1e-9).contains(&crest));
                assert!(crest > foot_height() + 1.0);
            }
        }
        assert_eq!(crest_height([0.0, 0.0]), CREST_MEAN);
        assert!((crest_height([0.0, 1.0]) - NOTCH_CREST).abs() < 1e-12);
    }
}
