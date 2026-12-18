//! The sea's current along a sandy beach, put together for the tide and the sea of the moment. The
//! generator knows neither, so it solves the current in parts (`atrium_tiles::SeaCurrent`): for waves of
//! `CURRENT_WAVE_HEIGHT` square to the shore at three tides while the bar is covered, and at four tides down to
//! low water the current along the shore that waves at an angle drive, in two parts linear in the waves' way
//! (`CurrentTides`, which follow the bar the days since a storm leave). Here they
//! are added for the tide, the waves' way and their period, the bed's friction is made to go with the
//! current that comes out, and the whole is scaled for the waves' height.
//!
//! This is the rule as numbers, to test; the shader has it (`current_at` in `water.wgsl`) with the same
//! constants, written in front of it (`water_shader.rs`). The two are kept equal by reading, as
//! `waves::mark_velocity` is.

use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use atrium_tiles::{CurrentTides, SeaCurrent, CURRENT_LEAST_STIRRING, CURRENT_WAVE_HEIGHT};

use crate::waves::{BREAKER_INDEX, GRAVITY};

/// The sea at a place of a beach: its significant wave height there, in metres (the open sea's, less what
/// the land upwind shelters it from), the way its waves go (a unit length, east and north) and their
/// period in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sea {
    pub height: f64,
    pub way: [f64; 2],
    pub period: f64,
}

/// The current at a place whose current is made of `parts`, solved at `tides`, whose bed lies `bed` metres
/// below high water, with the tide `fall` metres below high water and the sea `sea`: east and north, in metres
/// a second.
///
/// - The current of the waves square to the shore at the tide: between the two of `tides.square` round it, as
///   the tide is between them; below the last it fades to nothing by `tides.gone`, where the bar's crest dries.
/// - It is driven by the waves breaking over the bar and not in the mui, so it goes with how many of them break
///   over the crest: the share of a Rayleigh sea that breaks in water of the crest's depth (`breaking_share`),
///   over that share for the sea it was solved for. Of a sea of 0.3 m, a seventh of the rip a sea of a metre's
///   would give at its root at high water over the usual crest, 0.42 m deep, and nine tenths at the lowest tide
///   solved (Pascal: a small sea that would not break over the bar at high water ran a rip as strong as the
///   solved one's, its root).
/// - The angled parts between the two of `tides.angled` round the tide, from high to low water.
/// - The waves' angle adds `(east * angled[0] + north * angled[1]) / c`, `(east, north)` their way and c
///   their speed in deep water, g T / 2 pi.
/// - The generator solved those parts with the bed's friction of the current square to the shore,
///   c_f sqrt((2 u_m / pi)^2 + u^2) (Longuet-Higgins 1970), u_m the waves' orbital speed at the bed. The
///   current along the shore is added to it, and a faster current is held back harder: at the same push,
///   u sqrt(a^2 + u^2) is what it was, a = 2 u_m / pi from the waves of the reference sea at the depth
///   (as high as `BREAKER_INDEX` of it at most, the generator's waves too), so
///   u^2 = (sqrt(a^4 + 4 K^2) - a^2) / 2, K = |linear| sqrt(a^2 + |square|^2). Waves square to the shore
///   keep the current the generator solved; at 45 degrees on the test beach of the generator the current
///   over the bar comes to 0.8 m/s from the 1.2 to 1.5 the friction of the square current lets.
/// - The waves' height scales it all by the square root of the height over `CURRENT_WAVE_HEIGHT`: on a
///   beach of one slope the current goes as the orbital speed where the waves break, which goes as the
///   square root of their height (Longuet-Higgins 1970). Where no waves come it is nothing.
pub fn current(
    parts: &SeaCurrent,
    tides: &CurrentTides,
    bed: f64,
    fall: f64,
    sea: Sea,
) -> [f64; 2] {
    let last = tides.square[tides.square.len() - 1];
    let left = 1.0 - ((fall - last) / (tides.gone - last)).clamp(0.0, 1.0);
    let solved = at_the_tide(&parts.square, &tides.square, fall).map(|part| part * left);
    let over_the_crest = tides.gone - fall;
    let breaking = breaking_share(sea.height, over_the_crest)
        / breaking_share(CURRENT_WAVE_HEIGHT, over_the_crest);
    let square = solved.map(|part| part * breaking);
    let deep_speed = GRAVITY * sea.period / TAU;
    let ways =
        [0, 1].map(|way| at_the_tide(&parts.angled.map(|tide| tide[way]), &tides.angled, fall));
    let angled = [0, 1].map(|component| {
        (sea.way[0] * ways[0][component] + sea.way[1] * ways[1][component]) / deep_speed
    });
    let linear = [square[0] + angled[0], square[1] + angled[1]];
    let linear_speed = linear[0].hypot(linear[1]);
    if linear_speed == 0.0 || sea.height <= 0.0 {
        return [0.0, 0.0];
    }
    // held back as the parts were, by the current square to the shore the reference sea drove
    let stirring = stirring_at(bed - fall);
    let push = linear_speed * stirring.hypot(solved[0].hypot(solved[1]));
    let speed = (((stirring.powi(4) + 4.0 * push * push).sqrt() - stirring * stirring) / 2.0)
        .max(0.0)
        .sqrt();
    let scale = speed / linear_speed * (sea.height / CURRENT_WAVE_HEIGHT).sqrt();
    [linear[0] * scale, linear[1] * scale]
}

/// The share of the waves of a sea of significant height `height` that break in water `depth` deep: of a
/// Rayleigh sea, those higher than the depth bears, exp(-(gamma d / H_rms)^2), H_rms the significant height over
/// the root of two (the shader's `breaking_in`, which draws the surf, the same). All of them where the depth is
/// nothing, and none with no sea.
pub fn breaking_share(height: f64, depth: f64) -> f64 {
    if height <= 0.0 {
        return 0.0;
    }
    let ratio = BREAKER_INDEX * depth.max(0.0) / (height * FRAC_1_SQRT_2);
    (-ratio * ratio).exp()
}

/// A part of the current solved at each tide of `falls`, at the tide `fall` metres below high water: the last
/// tide's below it.
fn at_the_tide(at_each: &[[f32; 2]], falls: &[f64], fall: f64) -> [f64; 2] {
    let wide = |pair: [f32; 2]| [f64::from(pair[0]), f64::from(pair[1])];
    let last = falls.len() - 1;
    if fall <= falls[0] {
        return wide(at_each[0]);
    }
    if fall >= falls[last] {
        return wide(at_each[last]);
    }
    let after = falls
        .iter()
        .position(|tide| *tide > fall)
        .expect("a tide below this one");
    let share = (fall - falls[after - 1]) / (falls[after] - falls[after - 1]);
    let (before, after) = (wide(at_each[after - 1]), wide(at_each[after]));
    [
        before[0] + (after[0] - before[0]) * share,
        before[1] + (after[1] - before[1]) * share,
    ]
}

/// The 2 u_m / pi of the bed's friction in water `depth` deep under the generator's reference sea: the
/// waves' orbital speed at the bed, H / 2 sqrt(g / d), H their root-mean-square height and no more than
/// `BREAKER_INDEX` of the depth, and no less than `CURRENT_LEAST_STIRRING`.
fn stirring_at(depth: f64) -> f64 {
    let depth = depth.max(0.05);
    let height = (CURRENT_WAVE_HEIGHT * FRAC_1_SQRT_2).min(BREAKER_INDEX * depth);
    let orbital = (height / 2.0 * (GRAVITY / depth).sqrt()).max(CURRENT_LEAST_STIRRING);
    2.0 * orbital / PI
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tides of the usual beach, rounded.
    const TIDES: CurrentTides = CurrentTides {
        square: [0.0, 0.2, 0.3],
        gone: 0.4,
        angled: [0.0, 0.3, 0.7, 1.4],
    };

    /// The parts of a place over a bar facing west, measured on the generator's test beach: square to the
    /// shore shoreward (east) and a little along it, the angled parts along the shore.
    fn over_the_bar() -> SeaCurrent {
        SeaCurrent {
            square: [[0.25, -0.19], [0.29, -0.20], [0.31, -0.20]],
            angled: [[[0.0, 0.0], [0.0, 14.3]]; atrium_tiles::ANGLED_TIDES],
        }
    }

    fn sea(height: f64, from_degrees_off_square: f64) -> Sea {
        // the waves go east, in to a beach facing west, turned towards the north by the angle
        let angle = from_degrees_off_square.to_radians();
        Sea {
            height,
            way: [angle.cos(), angle.sin()],
            period: 6.0,
        }
    }

    #[test]
    fn waves_of_the_reference_square_to_the_shore_keep_the_current_the_generator_solved() {
        let parts = over_the_bar();
        let [east, north] = current(&parts, &TIDES, 0.8, 0.2, sea(CURRENT_WAVE_HEIGHT, 0.0));
        assert!(
            (east - 0.29).abs() < 1e-6 && (north + 0.20).abs() < 1e-6,
            "{east} {north}"
        );
        // and between two tides it is between their currents
        let [east, _] = current(&parts, &TIDES, 0.8, 0.1, sea(CURRENT_WAVE_HEIGHT, 0.0));
        assert!((east - 0.27).abs() < 1e-6, "{east}");
        // below the last tide it is the last one's, fading to nothing as the bar's crest dries
        let last = current(&parts, &TIDES, 0.8, 0.3, sea(CURRENT_WAVE_HEIGHT, 0.0));
        let fading = current(&parts, &TIDES, 0.8, 0.35, sea(CURRENT_WAVE_HEIGHT, 0.0));
        assert!(
            (fading[0] - last[0] / 2.0).abs() < 1e-6,
            "{last:?} {fading:?}"
        );
        assert_eq!(
            current(&parts, &TIDES, 1.6, 1.0, sea(CURRENT_WAVE_HEIGHT, 0.0)),
            [0.0, 0.0]
        );
        // while waves at an angle drive a current along the shore at every tide, down to low water
        let [_, north] = current(&parts, &TIDES, 1.6, 1.0, sea(CURRENT_WAVE_HEIGHT, 45.0));
        assert!(north > 0.3, "{north}");
    }

    #[test]
    fn waves_at_an_angle_drive_a_current_along_the_shore_their_way_held_back_by_its_own_friction() {
        let parts = over_the_bar();
        let [_, north] = current(&parts, &TIDES, 0.8, 0.2, sea(CURRENT_WAVE_HEIGHT, 45.0));
        // the parts alone would give 14.3 sin 45 / 9.37 - 0.2, 0.88 m/s; held back by the friction of that
        // current, less: along the bar of the Dutch coast at Egmond the current runs up to about 1 m/s in a
        // storm (Ruessink et al. 2001), and a sea of a metre drives less
        assert!((0.4..0.8).contains(&north), "{north}");
        // waves the other way drive it the other way
        let [_, south] = current(&parts, &TIDES, 0.8, 0.2, sea(CURRENT_WAVE_HEIGHT, -45.0));
        assert!(south < -0.6, "{south}");
    }

    #[test]
    fn a_sea_too_small_to_break_over_the_crest_runs_no_rip_until_the_tide_has_fallen() {
        let parts = over_the_bar();
        let small = sea(0.3, 0.0);
        // at high water a sea of 0.3 m hardly breaks over the crest 0.4 m down: a seventh of the rip that a
        // root of its height would give
        let rooted = 0.3_f64.sqrt() * 0.29;
        let [east, _] = current(&parts, &TIDES, 0.8, 0.0, small);
        assert!(east > 0.0 && east < 0.15 * rooted, "{east}");
        // at the lowest tide solved, 0.1 m over the crest, most of it breaks there
        let [east, _] = current(&parts, &TIDES, 0.8, 0.3, small);
        assert!(east > 0.85 * 0.3_f64.sqrt() * 0.31, "{east}");
    }

    #[test]
    fn the_share_of_breaking_waves_is_of_a_rayleigh_sea_higher_than_the_depth_bears() {
        // one in e where the root-mean-square height is what the depth bears
        let depth = FRAC_1_SQRT_2 / BREAKER_INDEX;
        assert!((breaking_share(1.0, depth) - (-1.0_f64).exp()).abs() < 1e-12);
        assert_eq!(breaking_share(1.0, 0.0), 1.0);
        assert_eq!(breaking_share(0.0, 1.0), 0.0);
    }

    #[test]
    fn the_current_goes_as_the_square_root_of_the_waves_height_and_is_nothing_with_no_waves() {
        let parts = over_the_bar();
        let reference = current(&parts, &TIDES, 0.8, 0.2, sea(CURRENT_WAVE_HEIGHT, 0.0));
        let higher = current(
            &parts,
            &TIDES,
            0.8,
            0.2,
            sea(4.0 * CURRENT_WAVE_HEIGHT, 0.0),
        );
        // twice the current at its root, and a little more for more of the higher sea breaking over the crest
        // 0.2 m down (held back by the bed as it grows, so less than in proportion)
        let more_breaking = breaking_share(4.0 * CURRENT_WAVE_HEIGHT, 0.2)
            / breaking_share(CURRENT_WAVE_HEIGHT, 0.2);
        let times = higher[0] / reference[0];
        assert!(
            times > 2.0 && times < 2.0 * more_breaking,
            "{times} {more_breaking}"
        );
        assert_eq!(
            current(&parts, &TIDES, 0.8, 0.2, sea(0.0, 30.0)),
            [0.0, 0.0]
        );
    }
}
