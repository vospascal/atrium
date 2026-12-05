//! The bass the measured responses do not hold.
//!
//! What the shipped set holds below about 150 Hz is its measurement
//! loudspeaker, not the head: the responses fall 13 dB an octave from
//! 125 Hz down to 40 Hz and lie flat at the response's truncation below
//! that, and their phase there is the loudspeaker's, 10 to 15 ms late at
//! 40 to 50 Hz. The head itself does almost nothing at those wavelengths: a
//! rigid sphere of 8.75 cm changes the level by a few tenths of a decibel at
//! 150 Hz and less below, on either side (Duda and Martens 1998). So below
//! `PLATEAU_FROM_HZ` a power spectrum is held at its own mean level over
//! `PLATEAU_FROM_HZ` to `PLATEAU_TO_HZ`, and between those the held level
//! gives way to the measured one along a raised cosine in decibels. Realised
//! minimum phase, the bass then arrives with the rest of the response
//! instead of the loudspeaker's delay after it.
//!
//! The same extension goes into the responses of point sources and into the
//! diffuse-field power the headphone equaliser divides out, so that the
//! equaliser no longer lifts the bass to undo a loudspeaker that is no
//! longer in the responses.

/// Below this a power spectrum is held at its plateau.
pub(super) const PLATEAU_FROM_HZ: f64 = 150.0;

/// The plateau is the mean level from `PLATEAU_FROM_HZ` to this, and above
/// this the power is the measured one.
pub(super) const PLATEAU_TO_HZ: f64 = 300.0;

/// `power`, a power spectrum on a grid of `bin_hz` from 0 Hz, extended
/// below `PLATEAU_TO_HZ` as the module notes say.
pub(super) fn extend_bass(power: &mut [f64], bin_hz: f64) {
    let from = (PLATEAU_FROM_HZ / bin_hz).ceil() as usize;
    let to = ((PLATEAU_TO_HZ / bin_hz).floor() as usize).min(power.len() - 1);
    if from >= to {
        return;
    }
    let floor = power.iter().fold(0f64, |peak, &value| peak.max(value)) * 1e-20;
    let log = |value: f64| value.max(floor).ln();
    let plateau = power[from..=to]
        .iter()
        .map(|&value| log(value))
        .sum::<f64>()
        / (to - from + 1) as f64;
    for (bin, value) in power[..to].iter_mut().enumerate() {
        let measured_share = if bin <= from {
            0.0
        } else {
            let progress = (bin - from) as f64 / (to - from) as f64;
            0.5 * (1.0 - (std::f64::consts::PI * progress).cos())
        };
        *value = (plateau * (1.0 - measured_share) + log(*value) * measured_share).exp();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A spectrum falling 13 dB an octave below 125 Hz and flat above comes
    /// out flat at its level from 150 to 300 Hz all the way down, and is
    /// untouched from 300 Hz up.
    #[test]
    fn a_loudspeakers_fall_is_held_at_the_plateau() {
        let bin_hz = 5.0;
        let level = |hz: f64| {
            if hz >= 125.0 {
                1.0
            } else {
                10f64.powf(-1.3 * (125.0 / hz.max(1.0)).log2())
            }
        };
        let mut power: Vec<f64> = (0..2000).map(|bin| level(bin as f64 * bin_hz)).collect();
        let measured = power.clone();
        extend_bass(&mut power, bin_hz);
        let held = (PLATEAU_FROM_HZ / bin_hz) as usize;
        for (bin, value) in power[..=held].iter().enumerate() {
            assert!((10.0 * value.log10()).abs() < 1e-9, "bin {bin}: {value}");
        }
        for bin in (PLATEAU_TO_HZ / bin_hz) as usize..2000 {
            assert_eq!(power[bin], measured[bin]);
        }
    }

    /// Between the two edges the level moves smoothly from the plateau to
    /// the measured, never outside the two.
    #[test]
    fn the_crossover_lies_between_the_plateau_and_the_measured() {
        let bin_hz = 5.0;
        let mut power: Vec<f64> = (0..400)
            .map(|bin| {
                if (bin as f64) * bin_hz < 225.0 {
                    0.01
                } else {
                    1.0
                }
            })
            .collect();
        let measured = power.clone();
        extend_bass(&mut power, bin_hz);
        let plateau = power[0];
        let from = (PLATEAU_FROM_HZ / bin_hz) as usize;
        let to = (PLATEAU_TO_HZ / bin_hz) as usize;
        for bin in from..to {
            let (low, high) = if plateau < measured[bin] {
                (plateau, measured[bin])
            } else {
                (measured[bin], plateau)
            };
            assert!(
                power[bin] >= low * 0.999999 && power[bin] <= high * 1.000001,
                "bin {bin}"
            );
        }
    }
}
