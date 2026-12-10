//! When a mouth has sandbanks, and how many.
//!
//! The rule is the bar-mode predictor of Crosato and Mosselman (2009, "Simple physics-based
//! predictor for the number of river bars and the transition between meandering and braiding",
//! Water Resources Research 45, W03424, equation 18, read in the paper's own text):
//!
//! ```text
//! m = (B / h) / pi * sqrt((b - 3) * f(theta) * Cf)
//! f(theta) = 1.7 * sqrt(theta)        (their equation 19 after E = 0.5)
//! Cf = g / C^2                        the friction factor
//! theta = u^2 / (C^2 * Delta * D50)   the Shields stress
//! ```
//!
//! `m` is the bar mode: 1 is alternate bars, 2 is central bars, 3 is two bars across, and the
//! number of bars across the channel is half a bar for each step of the mode (their table 1:
//! mode 1 is 1 bar, 2 is 1 to 2, 3 is 2, 4 is 2 to 3, 5 is 3). A river with a mode of 1.5 or less
//! meanders and has bars at its bends only; braiding starts at about 2.5, and their data put it
//! at a width-to-depth ratio of about 50. A mouth with a mode below 1.5 has no bar across it.
//!
//! What the paper gives and what it does not: `b = 4` is its value for a sand-bed river. The
//! Chezy coefficient, the grain size and the slope it does not give for a mouth: they are the ones
//! of a lowland sand-bed river, chosen here and not measured: a Chezy coefficient of 40 m^0.5/s
//! (in the middle of the 20 to 70 of the paper's table 2), a grain of 0.25 mm (a medium sand), and
//! a slope of 1 in 10 000 (the paper's lowest slopes are 1.1 and 2.4 in 10 000, for the Savannah and
//! the Minnesota; a river at its mouth is flatter still, so this errs towards fewer bars). With the
//! Chezy equation the speed is `C * sqrt(h * i)` and the Shields stress comes to `h * i / (Delta *
//! D50)`, so the mode depends on the width and the depth only, as `B / h^0.75`. The game's own flow
//! speed is not used: it is a scaled-down picture of a river, not a bankfull one. The predictor is
//! good up to a width-to-depth ratio of about 100 and worse above it, because it is linear; the
//! count is cut off at three across for that reason and for the room a mouth has.

use std::f64::consts::PI;

/// The most bars across a mouth.
pub(super) const MOST_ACROSS: usize = 3;

/// The lowest bar mode that has bars across the channel: below it a river meanders (their
/// criterion for meandering is a mode of at most 1.5).
const FIRST_MODE_WITH_BARS: f64 = 1.5;

/// The slope of the river's bed, metres of fall for each metre along.
const SLOPE: f64 = 1.0e-4;
/// The degree of nonlinearity of sediment transport for a sand-bed river.
const NONLINEARITY: f64 = 4.0;
/// The Chezy coefficient, in m^0.5/s.
const CHEZY: f64 = 40.0;
/// The median grain size of the sand, in metres.
const GRAIN: f64 = 0.00025;
/// The sand's density under water relative to the water's.
const RELATIVE_DENSITY: f64 = 1.65;
const GRAVITY: f64 = 9.81;

/// The bar mode of a channel `width` wide and `depth` deep, both in metres.
pub(super) fn bar_mode(width: f64, depth: f64) -> f64 {
    let shields = depth * SLOPE / (RELATIVE_DENSITY * GRAIN);
    let transport = 1.7 * shields.sqrt();
    let friction = GRAVITY / (CHEZY * CHEZY);
    width / depth / PI * ((NONLINEARITY - 3.0) * transport * friction).sqrt()
}

/// How many bars lie across a channel whose bar mode is `mode`: none below 1.5, then half a bar
/// for each step of the mode, rounded, and no more than `MOST_ACROSS`.
pub(super) fn bars_across(mode: f64) -> usize {
    if mode < FIRST_MODE_WITH_BARS {
        return 0;
    }
    (((mode + 1.0) / 2.0 + 0.5).floor() as usize).min(MOST_ACROSS)
}

/// How many bars a mouth has, from its width and its mean depth, in metres.
pub(super) fn bars_for(width: f64, depth: f64) -> usize {
    if width <= 0.0 || depth <= 0.0 {
        return 0;
    }
    bars_across(bar_mode(width, depth))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mode_of_a_sand_bed_river_is_a_fortieth_of_its_width_to_depth_ratio_at_1_5_metres() {
        // theta = 0.364, f = 1.025, Cf = 0.00613: the mode is B/h / 39.6 at 1.5 m deep.
        let mode = bar_mode(150.0, 1.5);
        assert!((mode - 150.0 / 1.5 / 39.6).abs() < 0.05, "{mode}");
        // The width at which the mode is 1, 1.5 and 2.5, the paper's alternate bars, meandering
        // limit and braiding: a ratio near 40, 59 and 99 (its data put braiding at about 50).
        assert!((bar_mode(59.4, 1.5) - 1.0).abs() < 0.03);
        assert!((bar_mode(89.1, 1.5) - 1.5).abs() < 0.03);
        assert!((bar_mode(148.5, 1.5) - 2.5).abs() < 0.03);
        // Deeper water has a higher Shields stress and fewer bars: the mode goes as width over
        // depth to the three quarters.
        let shallow = bar_mode(100.0, 1.0);
        let deep = bar_mode(100.0, 4.0);
        assert!((shallow / deep - 4.0_f64.powf(0.75)).abs() < 1e-9);
    }

    #[test]
    fn bars_none_one_two_and_three_by_width_and_depth() {
        // A narrow mouth, 40 m wide and 2 m deep: none.
        assert_eq!(bars_for(40.0, 2.0), 0);
        // Just below the meandering limit at 1.5 m (89 m wide): none; just above: one.
        assert_eq!(bars_for(85.0, 1.5), 0);
        assert_eq!(bars_for(95.0, 1.5), 1);
        // A mouth as wide as the start map's, 130 m with 1.4 m of depth: two (a mode of 2.0).
        assert_eq!(bars_for(130.0, 1.4), 2);
        // Wider still: three, and no more however wide.
        assert_eq!(bars_for(240.0, 1.5), 3);
        assert_eq!(bars_for(900.0, 1.5), MOST_ACROSS);
        // A deeper mouth of the same width has fewer.
        assert!(bars_for(130.0, 3.0) < bars_for(130.0, 1.4));
        // Nothing for no width or no depth.
        assert_eq!(bars_for(0.0, 1.0), 0);
        assert_eq!(bars_for(100.0, 0.0), 0);
    }

    #[test]
    fn the_count_goes_up_by_one_for_two_steps_of_the_mode() {
        let counts: Vec<usize> = [0.5, 1.4, 1.5, 2.0, 2.9, 3.0, 4.0, 5.0, 9.0]
            .into_iter()
            .map(bars_across)
            .collect();
        assert_eq!(counts, [0, 0, 1, 2, 2, 2, 3, 3, 3]);
    }
}
