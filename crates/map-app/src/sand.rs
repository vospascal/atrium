//! Ripples in sand, as their sizes: what the shaders draw on the beach the tide uncovers and on dry sand.
//!
//! Two kinds, by what made them:
//!
//! - **Wave ripples**, on the beach under the sea and left on it when the tide goes out: crests along the
//!   shore, the same both sides. Under a sea whose waves move the water back and forth farther than a ripple
//!   could follow (the beach's usual case), their length is set by the grain and not by the waves: about 535
//!   grains (Wiberg and Harris 1994, "anorbital" ripples). Their height is about a sixth of their length.
//! - **Wind ripples**, on dry sand: crests across the wind, a gentle slope facing the wind and a steep one in
//!   its lee. In dune sand they are 5 to 20 cm apart, about 10 at a common wind, and much flatter than wave
//!   ripples: their length is 10 to 70 times their height, about 18 times commonly (Sharp 1963, the ripple index).
//!
//! The grain is the Holland coast's: beach and dune sand of 0.2 to 0.3 mm (fine to medium sand).

/// The median grain of the beach's sand, in metres.
pub const GRAIN_METRES: f64 = 0.25e-3;

/// A ripple's size: how far apart its crests are and how high a crest stands over its trough, in metres,
/// and how much of its length the slope facing the flow takes (a half for the same both sides).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ripple {
    pub length: f64,
    pub height: f64,
    pub stoss: f64,
}

/// Wave ripples on the beach: 535 grains long (Wiberg and Harris 1994), a sixth as high, symmetric.
pub fn wave_ripple() -> Ripple {
    let length = 535.0 * GRAIN_METRES;
    Ripple {
        length,
        height: length / 6.0,
        stoss: 0.5,
    }
}

/// Wind ripples on dry sand: 10 cm apart, a ripple index of 18 (Sharp 1963), and the side facing the wind
/// two thirds of the length, its lee a third: about 8 and 16 degrees.
pub fn wind_ripple() -> Ripple {
    let length = 0.10;
    Ripple {
        length,
        height: length / 18.0,
        stoss: 2.0 / 3.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Ripple {
        /// The steepest the slope facing the flow and the lee are, in degrees, for a profile whose each side is
        /// half a sine (as the shaders draw it): the height over the side's length, times pi over two.
        fn steepest_degrees(&self) -> (f64, f64) {
            let side = |share: f64| {
                (self.height / (share * self.length) * std::f64::consts::FRAC_PI_2)
                    .atan()
                    .to_degrees()
            };
            (side(self.stoss), side(1.0 - self.stoss))
        }
    }

    #[test]
    fn wave_ripples_on_the_beach_are_about_13_cm_and_2_cm_high() {
        let ripple = wave_ripple();
        assert!((ripple.length - 0.134).abs() < 0.001, "{ripple:?}");
        assert!((0.02..0.025).contains(&ripple.height), "{ripple:?}");
        // the same both sides, and not steeper than sand stands under water (about 30 degrees)
        let (stoss, lee) = ripple.steepest_degrees();
        assert_eq!(stoss, lee);
        assert!(stoss < 30.0, "{stoss}");
    }

    #[test]
    fn wind_ripples_are_flatter_and_steeper_in_their_lee() {
        let wind = wind_ripple();
        let wave = wave_ripple();
        // within the measured 5 to 20 cm, and an index within Sharp's 10 to 70
        assert!((0.05..=0.20).contains(&wind.length));
        assert!((10.0..=70.0).contains(&(wind.length / wind.height)));
        assert!(wind.height / wind.length < wave.height / wave.length);
        let (stoss, lee) = wind.steepest_degrees();
        assert!(lee > stoss, "{stoss} {lee}");
        // a lee under the angle sand slides at (about 32 degrees)
        assert!(lee < 32.0 && stoss > 5.0, "{stoss} {lee}");
    }
}
