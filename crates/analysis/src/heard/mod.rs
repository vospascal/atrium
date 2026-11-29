//! What is heard, by published psychoacoustic models: loudness (ISO 532-1),
//! sharpness (DIN 45692) and roughness (Daniel and Weber 1997).
//!
//! The rest of the crate measures the sound: levels in dB, colour as third
//! octaves re the whole. Two sounds can match there and still be heard
//! differently, because hearing is not a level meter: a band masks the bands
//! above it, loudness grows with level by a power law and not in decibels,
//! a short sound is heard softer than a long one of the same level, and a
//! modulation near 70 Hz is heard as roughness however small its share of
//! the power. These three models are the standardised (loudness, sharpness)
//! and the widely used (roughness) answers to "what is heard", each tested
//! against the values its own standard or paper gives.
//!
//! - **Loudness**, ISO 532-1:2017, the method for time-varying sounds
//!   (Zwicker), free field: total loudness every 2 ms, its mean and the
//!   values exceeded 5 % and 50 % of the time (N5, N50; N5 is the standard's
//!   recommended single value for a time-varying sound), and the specific
//!   loudness on 240 steps of 0.1 Bark averaged over time. `loudness.rs`
//!   has the chain block for block. This is the one place the crate filters
//!   with a standard's own filters rather than a gain on one transform,
//!   because the standard's results are defined with them.
//! - **Sharpness**, DIN 45692:2009, acum, of each 2 ms specific loudness
//!   pattern, and its median over the steps loud enough to have one
//!   (`sharpness.rs`).
//! - **Roughness**, Daniel and Weber 1997, asper, of 200 ms frames, and its
//!   median, with the specific roughness averaged over the frames
//!   (`roughness.rs`).
//!
//! Each ear runs on its own thread, and roughness beside loudness: three
//! minutes of 48 kHz stereo take about 3 s in a release build (loudness
//! 1.3 s an ear, roughness the rest).
//!
//! All three depend on the absolute level, so they need the calibration:
//! pressure in pascals = sample × 20 µPa × 10^(full_scale_db_spl / 20).
//! Without it, [`heard`] gives nothing rather than a guess.
//!
//! **Two channels are two ears**, each measured alone and the ears' values
//! averaged (every number, and the specific patterns point by point). The
//! models are defined for one signal. Binaural loudness summation (a sound
//! at both ears is louder than at one; ISO 532-2's binaural inhibition model
//! is one account) is not modelled: the mean is the loudness of a typical
//! ear, the same as the one-channel value when the ears hear the same, and
//! the comparison of two renders through the same ears is fair either way.
//! Three or more channels are loudspeaker feeds, which nobody hears as they
//! are; they give nothing.
//!
//! **The ear signals are taken as the free-field level at the listener's
//! place**, which is what ISO 532-1 expects. A binaural render already holds
//! the head's own filtering (its HRTF), and the standard's ear transmission
//! (A0) counts much of that again, so near 2–5 kHz an HRTF render reads
//! louder and sharper than the free-field sound it stands for. Comparing two
//! renders through the same HRTF, the error is common to both.

mod loudness;
mod roughness;
mod sharpness;

#[cfg(test)]
mod tests;

use crate::signal::{Settings, Signal};

/// What is heard, by published psychoacoustic models.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Heard {
    /// ISO 532-1:2017 loudness, method for time-varying sounds (Zwicker),
    /// free field, sone: the mean of the 2 ms values over the whole signal.
    pub loudness_mean_sone: f64,
    /// The loudness exceeded 5 % of the time (N5), sone, by the reference
    /// program's percentile (the mean of the two sorted values around it).
    pub loudness_n5_sone: f64,
    /// The loudness exceeded half of the time (N50), sone.
    pub loudness_n50_sone: f64,
    /// Specific loudness averaged over time, sone per Bark, 240 values at
    /// 0.1 Bark steps from 0.1 to 24.0 Bark (Zwicker's critical-band rate,
    /// [`bark_to_hertz`]).
    pub specific_loudness: Vec<f64>,
    /// DIN 45692:2009 sharpness, acum: the median over the 2 ms steps whose
    /// specific loudness adds up to at least 0.1 sone (about 18 phon), so
    /// silence and sounds at the threshold do not count. 0 when no step is
    /// that loud.
    pub sharpness_median_acum: f64,
    /// Daniel & Weber 1997 roughness, asper: median over 200 ms frames.
    pub roughness_median_asper: f64,
    /// Specific roughness averaged over time, asper per Bark, 47 values from
    /// 0.5 to 23.5 Bark at 0.5 Bark steps.
    pub specific_roughness: Vec<f64>,
    /// How the channels were combined: "single" (one channel) or
    /// "ears_mean" (two: each ear measured alone, the ears' values averaged;
    /// binaural loudness summation is not modelled, see the module doc).
    pub combination: String,
}

/// What is heard in `signal`. None when the calibration is unknown
/// (`settings.full_scale_db_spl` is None: these models depend on the
/// absolute level), for no channel, or for three or more channels (speaker
/// feeds, not ears).
pub fn heard(signal: &Signal, settings: &Settings) -> Option<Heard> {
    let full_scale_db_spl = settings.full_scale_db_spl?;
    let combination = match signal.channels {
        1 => "single",
        2 => "ears_mean",
        _ => return None,
    };
    let pascal_per_unit = 20e-6 * 10f64.powf(full_scale_db_spl / 20.0);
    // The ears are independent, so each is measured on its own thread.
    let ears: Vec<Heard> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..signal.channels)
            .map(|channel| {
                scope.spawn(move || {
                    let pressure_pascal: Vec<f64> = signal
                        .channel(channel)
                        .iter()
                        .map(|sample| *sample as f64 * pascal_per_unit)
                        .collect();
                    one_ear(&pressure_pascal, signal.sample_rate, combination)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("an ear's measures do not panic"))
            .collect()
    });
    Some(mean_of(&ears))
}

/// The frequency, Hz, of critical-band rate `bark` on Zwicker's scale, the
/// one ISO 532-1's specific loudness uses, so the comparison can name a Bark
/// band's edges in Hz.
///
/// Zwicker's table of the critical bands (E. Zwicker, "Subdivision of the
/// audible frequency range into critical bands", J. Acoust. Soc. Am. 33,
/// 248, 1961; Zwicker and Fastl, Psychoacoustics, Table 6.1): the band edges
/// at whole Bark and the centres at half Bark, linear between them. 8.5 Bark
/// is 1000 Hz, 9 Bark 1080 Hz. ISO 532-1's approximated critical bands are
/// groups of third octaves whose upper edges sit within 0.2 Bark of this
/// table (ZUP 9.2 Bark at 1120 Hz, where the table has 9.25). Outside
/// 0–24 Bark the ends are held.
pub fn bark_to_hertz(bark: f64) -> f64 {
    let position = bark.clamp(0.0, 24.0) * 2.0;
    let below = (position.floor() as usize).min(CRITICAL_BAND_HERTZ.len() - 2);
    let share = position - below as f64;
    CRITICAL_BAND_HERTZ[below] * (1.0 - share) + CRITICAL_BAND_HERTZ[below + 1] * share
}

/// Zwicker's critical-band rate table at every half Bark, 0 to 24 Bark, Hz:
/// edges at whole Bark, centres between.
const CRITICAL_BAND_HERTZ: [f64; 49] = [
    0.0, 50.0, 100.0, 150.0, 200.0, 250.0, 300.0, 350.0, 400.0, 450.0, 510.0, 570.0, 630.0, 700.0,
    770.0, 840.0, 920.0, 1000.0, 1080.0, 1170.0, 1270.0, 1370.0, 1480.0, 1600.0, 1720.0, 1850.0,
    2000.0, 2150.0, 2320.0, 2500.0, 2700.0, 2900.0, 3150.0, 3400.0, 3700.0, 4000.0, 4400.0, 4800.0,
    5300.0, 5800.0, 6400.0, 7000.0, 7700.0, 8500.0, 9500.0, 10500.0, 12000.0, 13500.0, 15500.0,
];

/// Everything for one ear's pressure.
fn one_ear(pressure_pascal: &[f64], sample_rate: u32, combination: &str) -> Heard {
    // Roughness needs nothing from loudness: it runs alongside.
    let (loudness, sharpness_over_time, roughness) = std::thread::scope(|scope| {
        let roughness = scope.spawn(|| roughness::roughness(pressure_pascal, sample_rate));
        let mut sharpness_over_time = Vec::new();
        let loudness = loudness::loudness(pressure_pascal, sample_rate, |pattern| {
            if let Some(sharpness) = sharpness::sharpness_acum(pattern) {
                sharpness_over_time.push(sharpness);
            }
        });
        let roughness = roughness.join().expect("roughness does not panic");
        (loudness, sharpness_over_time, roughness)
    });
    let median = |values: &[f64]| crate::statistics::quantile(values, 0.5).unwrap_or(0.0);
    Heard {
        loudness_mean_sone: crate::statistics::mean(&loudness.over_time_sone),
        loudness_n5_sone: exceeded(&loudness.over_time_sone, 5.0),
        loudness_n50_sone: exceeded(&loudness.over_time_sone, 50.0),
        specific_loudness: loudness.specific_mean,
        sharpness_median_acum: median(&sharpness_over_time),
        roughness_median_asper: median(&roughness.over_time_asper),
        specific_roughness: roughness.specific_asper_per_bark,
        combination: combination.to_string(),
    }
}

/// The value exceeded `percent` % of the time, as ISO 532-1's reference
/// program takes it (`f_calc_percentile`): sorted ascending, the mean of the
/// two values either side of position (1 − percent/100)·count. 0 for none.
fn exceeded(values: &[f64], percent: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    if sorted.len() == 1 {
        return sorted[0];
    }
    let position = ((1.0 - percent / 100.0) * sorted.len() as f64) as usize;
    let above = position.clamp(1, sorted.len() - 1);
    (sorted[above - 1] + sorted[above]) / 2.0
}

/// The ears' values averaged, number by number and point by point.
fn mean_of(ears: &[Heard]) -> Heard {
    let count = ears.len() as f64;
    let mean = |value: fn(&Heard) -> f64| ears.iter().map(value).sum::<f64>() / count;
    let pointwise = |values: fn(&Heard) -> &Vec<f64>| {
        let length = ears.iter().map(|ear| values(ear).len()).min().unwrap_or(0);
        (0..length)
            .map(|index| ears.iter().map(|ear| values(ear)[index]).sum::<f64>() / count)
            .collect()
    };
    Heard {
        loudness_mean_sone: mean(|ear| ear.loudness_mean_sone),
        loudness_n5_sone: mean(|ear| ear.loudness_n5_sone),
        loudness_n50_sone: mean(|ear| ear.loudness_n50_sone),
        specific_loudness: pointwise(|ear| &ear.specific_loudness),
        sharpness_median_acum: mean(|ear| ear.sharpness_median_acum),
        roughness_median_asper: mean(|ear| ear.roughness_median_asper),
        specific_roughness: pointwise(|ear| &ear.specific_roughness),
        combination: ears[0].combination.clone(),
    }
}
