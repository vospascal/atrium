//! What is heard: loudness, sharpness and roughness, and the specific
//! loudness and roughness per critical band of one Bark, the bands with the
//! largest difference of loudness first. Where the dB-per-third-octave
//! colour sees two files alike and they still sound different, this says
//! in which band the ear hears the difference, after masking and the power
//! law of loudness.

use super::comparison::{Difference, HeardBand, HeardDifferences};
use crate::heard::{bark_to_hertz, Heard};
use crate::report::Report;

/// Critical bands of one Bark, 0–1 to 23–24 Bark.
const BARK_BANDS: usize = 24;
/// Specific loudness values per Bark (0.1 Bark steps).
const LOUDNESS_STEPS_PER_BARK: usize = 10;
/// Specific roughness channels per Bark (0.5 Bark steps, the first at 0.5).
const ROUGHNESS_STEPS_PER_BARK: usize = 2;

pub(super) fn compare(reference: &Report, other: &Report) -> Option<HeardDifferences> {
    let (first, second) = (reference.heard.as_ref()?, other.heard.as_ref()?);
    let first_loudness = band_loudness(first);
    let second_loudness = band_loudness(second);
    let first_roughness = band_roughness(first);
    let second_roughness = band_roughness(second);
    let bands: Vec<HeardBand> = (0..BARK_BANDS)
        .map(|band| {
            let low_bark = band as f64;
            let high_bark = low_bark + 1.0;
            HeardBand {
                low_bark,
                high_bark,
                low_hertz: bark_to_hertz(low_bark),
                high_hertz: bark_to_hertz(high_bark),
                specific_loudness: Difference::of(first_loudness[band], second_loudness[band]),
                specific_roughness: Difference::of(first_roughness[band], second_roughness[band]),
            }
        })
        .collect();
    Some(HeardDifferences {
        loudness_mean_sone: Difference::of(first.loudness_mean_sone, second.loudness_mean_sone),
        loudness_n5_sone: Difference::of(first.loudness_n5_sone, second.loudness_n5_sone),
        loudness_n50_sone: Difference::of(first.loudness_n50_sone, second.loudness_n50_sone),
        sharpness_median_acum: Difference::of(
            first.sharpness_median_acum,
            second.sharpness_median_acum,
        ),
        roughness_median_asper: Difference::of(
            first.roughness_median_asper,
            second.roughness_median_asper,
        ),
        largest: largest_first(&bands),
        bands,
    })
}

/// The bands ordered by the size of their loudness difference, largest
/// first; equal ones in band order.
fn largest_first(bands: &[HeardBand]) -> Vec<HeardBand> {
    let mut ordered = bands.to_vec();
    ordered.sort_by(|one, two| {
        two.specific_loudness
            .difference
            .abs()
            .total_cmp(&one.specific_loudness.difference.abs())
    });
    ordered
}

/// The specific loudness per one-Bark band (sone/Bark): the mean of the
/// band's ten 0.1 Bark values, which stand for the steps ending at 0.1 …
/// 1.0 Bark into it (ISO 532-1's 240 values, 0.1 to 24.0 Bark).
pub(crate) fn band_loudness(heard: &Heard) -> Vec<f64> {
    (0..BARK_BANDS)
        .map(|band| {
            let values = heard
                .specific_loudness
                .iter()
                .skip(band * LOUDNESS_STEPS_PER_BARK)
                .take(LOUDNESS_STEPS_PER_BARK);
            values.sum::<f64>() / LOUDNESS_STEPS_PER_BARK as f64
        })
        .collect()
}

/// The specific roughness per one-Bark band (asper/Bark). The roughness
/// channels are one Bark wide, centred every 0.5 Bark from 0.5: the one
/// centred in the band spans it, the two centred on its edges half each.
/// So the band's value is a trapezoid, (½·r(b) + r(b + ½) + ½·r(b + 1)) / 2,
/// a channel missing at either end of the scale counting nothing; every
/// channel then counts half a Bark over the bands, as it does in the total.
fn band_roughness(heard: &Heard) -> Vec<f64> {
    // Channel `index` is centred at 0.5·(index + 1) Bark.
    let at = |bark_halves: usize| -> f64 {
        bark_halves
            .checked_sub(1)
            .and_then(|index| heard.specific_roughness.get(index))
            .copied()
            .unwrap_or(0.0)
    };
    (0..BARK_BANDS)
        .map(|band| {
            let low = band * ROUGHNESS_STEPS_PER_BARK;
            (0.5 * at(low) + at(low + 1) + 0.5 * at(low + 2)) / 2.0
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(specific_loudness: Vec<f64>, specific_roughness: Vec<f64>) -> Heard {
        Heard {
            loudness_mean_sone: 1.0,
            loudness_n5_sone: 1.5,
            loudness_n50_sone: 0.9,
            specific_loudness,
            sharpness_median_acum: 1.2,
            roughness_median_asper: 0.1,
            specific_roughness,
            combination: "single".to_owned(),
        }
    }

    /// A band's loudness is the mean of its ten 0.1 Bark values: values
    /// equal to their own step's Bark (0.1 … 24.0) give band b the mean of
    /// b + 0.1 … b + 1.0, which is b + 0.55.
    #[test]
    fn a_band_is_the_mean_of_its_ten_steps() {
        let rising: Vec<f64> = (1..=240).map(|step| step as f64 / 10.0).collect();
        let bands = band_loudness(&heard(rising, vec![0.0; 47]));
        assert_eq!(bands.len(), 24);
        for (band, value) in bands.iter().enumerate() {
            assert!(
                (value - (band as f64 + 0.55)).abs() < 1e-12,
                "{band}: {value}"
            );
        }
    }

    /// The bands' roughness adds up as the channels' does: Σ bands · 1 Bark
    /// = Σ channels · 0.5 Bark, the total. One channel alone at 8.5 Bark
    /// (index 16) lies wholly in band 8–9; one at 9.0 Bark (index 17) half
    /// in 8–9 and half in 9–10.
    #[test]
    fn roughness_bands_add_up_to_the_channels() {
        let channels: Vec<f64> = (0..47).map(|index| 1.0 + (index % 5) as f64).collect();
        let bands = band_roughness(&heard(vec![0.0; 240], channels.clone()));
        let total_channels: f64 = channels.iter().sum::<f64>() * 0.5;
        let total_bands: f64 = bands.iter().sum();
        assert!((total_bands - total_channels).abs() < 1e-9);

        let mut centred = vec![0.0; 47];
        centred[16] = 2.0;
        let bands = band_roughness(&heard(vec![0.0; 240], centred));
        assert!((bands[8] - 1.0).abs() < 1e-12);
        assert_eq!(bands.iter().filter(|value| **value != 0.0).count(), 1);
        let mut edge = vec![0.0; 47];
        edge[17] = 2.0;
        let bands = band_roughness(&heard(vec![0.0; 240], edge));
        assert!((bands[8] - 0.5).abs() < 1e-12 && (bands[9] - 0.5).abs() < 1e-12);
    }
}
