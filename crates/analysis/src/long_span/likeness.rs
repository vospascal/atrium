//! How alike windows are: the cosine of their note profiles, as a matrix and
//! by how far apart the windows lie, and the distance between their band
//! balances (the mean over the four bands of the absolute difference, dB), so
//! a change of layers shows where the notes stay.

use crate::report::{BandBalance, LagLikeness, LayerDistance, Likeness, LongSpanWindow};
use crate::statistics::{mean, quantile};

/// The lags, in windows: 30 s, 1, 2, 4, 8, 15 and 30 min of 30 s windows.
const LAGS: [usize; 7] = [1, 2, 4, 8, 16, 30, 60];

/// The cosine of every two windows' note profiles. A silent window has no
/// notes: two are alike (1), one against a sounding one is not (0).
pub(super) fn similarity_matrix(windows: &[LongSpanWindow]) -> Vec<Vec<f64>> {
    let silent = |window: &LongSpanWindow| window.note_profile.iter().all(|value| *value == 0.0);
    windows
        .iter()
        .map(|first| {
            windows
                .iter()
                .map(|second| match (silent(first), silent(second)) {
                    (true, true) => 1.0,
                    (false, false) => first
                        .note_profile
                        .iter()
                        .zip(&second.note_profile)
                        .map(|(a, b)| a * b)
                        .sum::<f64>()
                        .clamp(-1.0, 1.0),
                    _ => 0.0,
                })
                .collect()
        })
        .collect()
}

/// The likeness of the windows at each lag that has a pair.
pub(super) fn by_lag(
    windows: &[LongSpanWindow],
    similarity: &[Vec<f64>],
    window_seconds: f64,
) -> Vec<LagLikeness> {
    let balances: Vec<[f64; 4]> = windows
        .iter()
        .map(|window| BandBalance::as_array(&window.bands))
        .collect();
    LAGS.iter()
        .filter(|lag| **lag < windows.len())
        .map(|lag| {
            let pairs = windows.len() - lag;
            let notes: Vec<f64> = (0..pairs)
                .map(|first| similarity[first][first + lag])
                .collect();
            let layers: Vec<f64> = (0..pairs)
                .map(|first| {
                    balances[first]
                        .iter()
                        .zip(&balances[first + lag])
                        .map(|(a, b)| (a - b).abs())
                        .sum::<f64>()
                        / 4.0
                })
                .collect();
            LagLikeness {
                lag_seconds: *lag as f64 * window_seconds,
                pairs,
                notes: Likeness {
                    mean: mean(&notes),
                    minimum: notes.iter().copied().fold(f64::INFINITY, f64::min),
                    p10: quantile(&notes, 0.1).unwrap_or(0.0),
                },
                layers: LayerDistance {
                    mean_decibels: mean(&layers),
                    maximum_decibels: layers.iter().copied().fold(0.0, f64::max),
                    p90_decibels: quantile(&layers, 0.9).unwrap_or(0.0),
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(profile: &[f64], balance: f64) -> LongSpanWindow {
        LongSpanWindow {
            start_seconds: 0.0,
            tonal_centre: "C".into(),
            tonal_centre_share: 1.0,
            tuning_cents: None,
            loudest_octave: 4,
            laeq: 0.0,
            centroid_hertz: 0.0,
            bands: BandBalance {
                sub_decibels: balance,
                low_decibels: -balance,
                middle_decibels: 0.0,
                air_decibels: 0.0,
            },
            onsets_per_minute: 0.0,
            note_profile: profile.to_vec(),
        }
    }

    /// Unit profiles: the same is 1, disjoint 0, and the 45° between two
    /// notes' shared one is cos 45° = 0.707. Lag 1 pairs neighbours.
    #[test]
    fn cosines_and_lags() {
        let half = 0.5f64.sqrt();
        let windows = [
            window(&[1.0, 0.0], 0.0),
            window(&[1.0, 0.0], 4.0),
            window(&[half, half], 0.0),
            window(&[0.0, 1.0], 0.0),
        ];
        let matrix = similarity_matrix(&windows);
        assert!((matrix[0][1] - 1.0).abs() < 1e-12);
        assert!((matrix[1][2] - half).abs() < 1e-12);
        assert!(matrix[0][3].abs() < 1e-12);
        let lags = by_lag(&windows, &matrix, 30.0);
        // Of the lags 1, 2, 4 … only 1 and 2 have a pair among four windows.
        assert_eq!(lags.len(), 2);
        assert_eq!(lags[0].lag_seconds, 30.0);
        assert_eq!(lags[0].pairs, 3);
        assert!((lags[0].notes.mean - (1.0 + half + half) / 3.0).abs() < 1e-12);
        assert!((lags[0].notes.minimum - half).abs() < 1e-12);
        // Windows 0 and 1 differ by 4 dB in two of the four bands: mean
        // |difference| 2 dB; 1 and 2 the same; 2 and 3 none.
        assert!((lags[0].layers.maximum_decibels - 2.0).abs() < 1e-12);
        assert!((lags[0].layers.mean_decibels - 4.0 / 3.0).abs() < 1e-12);
    }
}
