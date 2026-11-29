//! Roughness: P. Daniel and R. Weber, "Psychoacoustical roughness:
//! implementation of an optimized model", Acustica – Acta Acustica 83
//! (1997) 113–123, itself a revision of W. Aures, "Ein Berechnungsverfahren
//! der Rauhigkeit", Acustica 58 (1985) 268–281.
//!
//! Roughness is the buzzing, rattling quality of a sound whose envelope
//! moves at 15–300 Hz: an amplitude-modulated tone, two tones a few tens of
//! hertz apart. One asper is the roughness of a 1 kHz tone of 60 dB SPL,
//! 100 % amplitude-modulated at 70 Hz (Fastl and Zwicker, Psychoacoustics,
//! 3rd ed., §11.1).
//!
//! The method, per frame:
//!
//! 1. **Frames.** 200 ms (Daniel and Weber §2), Hann window, one every
//!    100 ms. At half a frame's step the Hann windows sum to a constant, so
//!    every instant weighs the same; a whole frame's step would leave the
//!    instants between frames almost unheard. The last partial frame is
//!    left out; a signal shorter than one frame has no frames. Bins are
//!    5 Hz apart at every sample rate (the frame is 0.2 s of samples).
//! 2. **Outer and middle ear.** Each bin is weighted by `a0` of Zwicker and
//!    Fastl, Fig. 8.18 (0 dB to 10 Bark, +7.4 dB at 16.5 Bark, −20 dB at
//!    23.5 Bark), as Daniel and Weber do.
//! 3. **Excitation.** Every bin is a component at critical-band rate z
//!    (Zwicker and Terhardt 1980: z = 13 atan(0.76 f/kHz) +
//!    3.5 atan((f/7.5 kHz)²)) and level L. It excites each of 47 channels
//!    1 Bark wide, centred 0.5 Bark apart from 0.5 to 23.5 Bark, fully when
//!    it lies inside the channel (within 0.5 Bark of its centre), and
//!    beyond that with Terhardt's (1979) slopes: 27 dB per Bark towards
//!    lower channels, 24 + 230 Hz/f − 0.2 L dB per Bark towards higher
//!    ones (never below 0). Each contribution keeps its bin's phase, so a
//!    channel's excitation is a complex spectrum and its time function
//!    keeps the beating between components. A bin is used only if a whole
//!    critical band of bins like it could be heard (its level over the
//!    threshold in quiet less 10 log10 of the critical bandwidth over 5 Hz;
//!    threshold in quiet after Terhardt 1979, critical bandwidth after
//!    Zwicker and Terhardt 1980), a contribution only if it passes the same
//!    floor at the channel, and a channel only if its whole excitation is
//!    over the threshold in quiet at its centre.
//! 4. **Envelope and modulation depth.** The channel's envelope is the
//!    magnitude of its excitation's analytic signal. Its spectrum is
//!    weighted by the channel's modulation filter `H_i` (Daniel and Weber
//!    Fig. 2: band-pass, peak 32 Hz at 1 Bark, 79 Hz at 8 Bark, 71 Hz at
//!    21 Bark, zero above 358 to 645 Hz), giving the band-passed envelope.
//!    The modulation depth is m* = rms(band-passed envelope) / mean
//!    (envelope), at most 1.
//! 5. **Correlation.** k_i is the correlation of the band-passed envelopes
//!    of channels i and i + 2 (1 Bark apart). Noise moves its channels'
//!    envelopes independently, a modulated sound moves them together; this
//!    is what keeps broadband noise from reading rough.
//! 6. **Roughness.** R = c · Σ_i g²(z_i) · (m*_i · k_{i−2} · k_i)² asper,
//!    with k_{i−2} or k_i taken as 1 where channel i has no neighbour 1 Bark
//!    below or above. g² is Aures' weighting over critical-band rate (0.15
//!    at 0 Bark, 0.98 at 9–10 Bark, 0.30 above 20 Bark). c = 0.3887 makes
//!    the reference read 1 asper (the uncalibrated sum is 2.5725 there).
//!    The specific roughness is c · g² (m* k k)² / 0.5 Bark, so that its
//!    integral over the 47 channels is R.
//!
//! The tables (`a0`, `g`, `H_2`, `H_16`, `H_42`) are as digitised in
//! MoSQITo's `roughness_dw` (Apache-2.0, `_ear_filter_coeff.py`,
//! `_gzi_weighting.py`, `_H_weighting.py`); the code here is written from
//! the paper, not translated. The other channels' `H_i` follow the paper's
//! rule: H1–H4 are H2; H5–H16 step in pairs linearly from H4 to H16;
//! H17–H20 are H16; H21–H42 step in pairs from H20 to H42; H43–H47 are H42.
//!
//! Decisions that look wrong and are right:
//!
//! - **The envelope is the analytic signal's magnitude, not the rectified
//!   excitation.** Rectifying a channel's time function, as Daniel and
//!   Weber's implementation (and MoSQITo) does, puts its carrier's second
//!   harmonic into the envelope; below a 320 Hz carrier that lands inside
//!   the modulation filters' 0–645 Hz pass band and reads as modulation.
//!   The pad this measure was built for sits at 100–400 Hz. The analytic
//!   magnitude has no carrier in it: a steady 100 Hz sine reads 0.0000.
//! - **The window's own shape is taken out.** The Hann window is the
//!   envelope of a steady sine within a frame, all of it in envelope bins 0
//!   and 1 (0 and 5 Hz); `H` is set to zero there, so a steady sine reads
//!   exactly 0, and the window's raising of rms over mean (1 / 0.8165) is
//!   divided out of m*, so m* is the signal's modulation depth.
//!   Modulations at 5 Hz are fluctuation, not roughness; `H` is small there
//!   anyway (0.09 to 0.24).
//! - **Aures' table weights the square.** Read as g and squared, the table
//!   gives an 8 kHz carrier 0.13 asper and a 4 kHz carrier 0.31 at their
//!   best modulation rates, far below the 0.4–0.8 published for them
//!   (Fastl and Zwicker Fig. 11.3); used as g² (as MoSQITo uses it) they
//!   read 0.39 and 0.69, and 125–500 Hz carriers 0.37–0.62.
//! - **Each channel's envelope is computed at its own rate.** A channel's
//!   excitation is shifted to baseband and sampled at twice its bandwidth
//!   (the smallest 2^a·3^b), not at the sample rate: the magnitude does not
//!   depend on the shift, and four times the bandwidth gave the same
//!   numbers to four decimals. The envelopes' rms and correlations are
//!   taken on their spectra (Parseval), on the same 5 Hz bins in every
//!   channel. Three minutes of pink noise take 1.4 s (release), not 4.
//!
//! What it gives, measured (tests below): the reference 1.000 asper at
//! 44.1, 48 and 96 kHz; at 1 kHz, 60 dB, m = 1 against 70 Hz: 10 Hz 0.05,
//! 20 Hz 0.18, 30 Hz 0.38, 50 Hz 0.82, 100 Hz 0.78, 150 Hz 0.41, 200 Hz
//! 0.14; m = 0.5 gives 0.39 of m = 1 (m^1.6 would be 0.33); a 250 Hz carrier
//! peaks at 40 Hz with 0.42 asper; two equal tones 70 Hz apart at 1 kHz
//! 0.40, 4 Hz apart 0.006; a steady sine 0; pink noise of 60 dB 0.018;
//! 100 Hz of noise round 1 kHz 0.27. The level dependence: 0.52 at 40 dB,
//! 1.24 at 80 dB.
//!
//! Known gaps: Daniel and Weber's model cannot hear the envelope's shape or
//! phase (Pressnitzer and McAdams 1999), and the paper's figure tables are
//! read from a digitisation, not the paper's own numbers; pink noise's
//! 0.018 asper is lower than the 0.13–0.27 the model gives noise bands of
//! 50 Hz to 3 kHz round 1 kHz, and the published roughness of unmodulated
//! broadband noise was not found to check it against.

use realfft::num_complex::Complex;
use realfft::RealFftPlanner;
use rustfft::FftPlanner;

/// Length of one analysis frame (s), Daniel and Weber §2.
const FRAME_SECONDS: f64 = 0.2;
/// Step between frames (s): half a frame, so the Hann windows sum to a
/// constant and every instant of the signal weighs the same.
const HOP_SECONDS: f64 = 0.1;
/// Channels 0.5 Bark apart from 0.5 to 23.5 Bark, each 1 Bark wide.
const CHANNEL_COUNT: usize = 47;
const CHANNEL_SPACING_BARK: f64 = 0.5;
/// Half the width of a channel (Bark): a component this close to its
/// centre excites it unattenuated.
const CHANNEL_HALF_WIDTH_BARK: f64 = 0.5;
/// Slope of the excitation below a component (dB per Bark), Terhardt 1979.
const LOWER_SLOPE_DB_PER_BARK: f64 = 27.0;
/// The modulation weightings are zero above this envelope frequency (Hz).
const HIGHEST_MODULATION_HERTZ: f64 = 645.0;
/// Envelope bins below this index (0 and 5 Hz) are the Hann window's own
/// shape.
const FIRST_MODULATION_BIN: usize = 2;
/// A channel's analytic signal is sampled at this many times its bandwidth.
const ENVELOPE_OVERSAMPLING: usize = 2;
/// 20 µPa.
const REFERENCE_PRESSURE_PASCAL: f64 = 20e-6;
/// Asper per Σ g² (m* k k)²: one over the sum the reference (1 kHz, 60 dB
/// SPL, 100 % modulated at 70 Hz) gives, so it reads 1 asper.
const CALIBRATION: f64 = 1.0 / 2.572_485;

/// Aures' weighting of the specific roughness over critical-band rate,
/// `g²`: critical-band rate (Bark) and weight, as tabulated in MoSQITo
/// `_gzi_weighting.py` (Apache-2.0).
const BAND_WEIGHT_BARK: [f64; 25] = [
    0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
    17.0, 18.0, 19.0, 20.0, 21.0, 22.0, 23.0, 24.0,
];
const BAND_WEIGHT: [f64; 25] = [
    0.15, 0.26, 0.38, 0.47, 0.54, 0.65, 0.76, 0.83, 0.90, 0.98, 0.98, 0.90, 0.80, 0.70, 0.62, 0.54,
    0.49, 0.43, 0.39, 0.35, 0.30, 0.30, 0.30, 0.30, 0.30,
];

/// Transmission of the outer and middle ear `a0` (dB) against critical-band
/// rate (Bark), Zwicker and Fastl, Psychoacoustics, Fig. 8.18, as tabulated
/// in MoSQITo `_ear_filter_coeff.py` (Apache-2.0).
const EAR_BARK: [f64; 21] = [
    0.0, 10.0, 12.0, 13.0, 14.0, 15.0, 16.0, 16.5, 17.0, 18.0, 18.5, 19.0, 20.0, 21.0, 21.5, 22.0,
    22.5, 23.0, 23.5, 24.0, 25.0,
];
const EAR_DB: [f64; 21] = [
    0.0, 0.0, 1.15, 2.31, 3.85, 5.62, 6.92, 7.38, 6.92, 4.23, 2.31, 0.0, -1.43, -2.59, -3.57,
    -5.19, -7.41, -11.3, -20.0, -40.0, -130.0,
];

/// The modulation weightings `H` of Daniel and Weber Fig. 2 for channels 2
/// (1 Bark), 16 (8 Bark) and 42 (21 Bark): envelope frequency (Hz) and
/// weight, as digitised in MoSQITo `_H_weighting.py` (Apache-2.0).
const WEIGHTING_2_HERTZ: [f64; 15] = [
    0.0, 17.0, 23.0, 25.0, 32.0, 37.0, 48.0, 67.0, 90.0, 114.0, 171.0, 206.0, 247.0, 294.0, 358.0,
];
const WEIGHTING_2: [f64; 15] = [
    0.0, 0.8, 0.95, 0.975, 1.0, 0.975, 0.9, 0.8, 0.7, 0.6, 0.4, 0.3, 0.2, 0.1, 0.0,
];
const WEIGHTING_16_HERTZ: [f64; 20] = [
    0.0, 23.5, 34.0, 47.0, 56.0, 63.0, 79.0, 100.0, 115.0, 135.0, 159.0, 172.0, 194.0, 215.0,
    244.0, 290.0, 348.0, 415.0, 500.0, 645.0,
];
const WEIGHTING_16: [f64; 20] = [
    0.0, 0.4, 0.6, 0.8, 0.9, 0.95, 1.0, 0.975, 0.95, 0.9, 0.85, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2,
    0.1, 0.0,
];
const WEIGHTING_42_HERTZ: [f64; 19] = [
    0.0, 15.0, 41.0, 49.0, 53.0, 64.0, 71.0, 88.0, 94.0, 106.0, 115.0, 137.0, 180.0, 238.0, 290.0,
    348.0, 415.0, 500.0, 645.0,
];
const WEIGHTING_42: [f64; 19] = [
    0.0, 0.4, 0.8, 0.9, 0.965, 0.99, 1.0, 0.95, 0.9, 0.85, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.1,
    0.0,
];

pub(crate) struct Roughness {
    /// Roughness of each 200 ms frame, asper.
    pub(crate) over_time_asper: Vec<f64>,
    /// Specific roughness averaged over the frames, asper per Bark, 47 values at 0.5 Bark
    /// steps from 0.5 to 23.5 Bark.
    pub(crate) specific_asper_per_bark: Vec<f64>,
}

/// Roughness of one channel of sound pressure, pascals.
pub(crate) fn roughness(pressure_pascal: &[f64], sample_rate: u32) -> Roughness {
    let frame_length = (FRAME_SECONDS * sample_rate as f64).round() as usize;
    if frame_length < 2 || pressure_pascal.len() < frame_length {
        return Roughness {
            over_time_asper: Vec::new(),
            specific_asper_per_bark: vec![0.0; CHANNEL_COUNT],
        };
    }
    let model = Model::new(sample_rate);
    let mut workspace = Workspace::new(&model);
    let hop = ((HOP_SECONDS * sample_rate as f64).round() as usize).max(1);
    let mut over_time_asper = Vec::new();
    let mut specific_sum = vec![0.0; CHANNEL_COUNT];
    for start in (0..=pressure_pascal.len() - frame_length).step_by(hop) {
        let specific = model.frame(
            &mut workspace,
            &pressure_pascal[start..start + frame_length],
        );
        over_time_asper.push(CALIBRATION * specific.iter().sum::<f64>());
        for (sum, value) in specific_sum.iter_mut().zip(&specific) {
            *sum += value;
        }
    }
    let frames = over_time_asper.len() as f64;
    Roughness {
        over_time_asper,
        // Per Bark: Σ specific · 0.5 Bark is the roughness.
        specific_asper_per_bark: specific_sum
            .iter()
            .map(|sum| CALIBRATION * sum / frames / CHANNEL_SPACING_BARK)
            .collect(),
    }
}

/// Everything that depends only on the sample rate.
struct Model {
    frame_length: usize,
    window: Vec<f64>,
    /// Scales a windowed frame's bin so a sine of amplitude A reads A.
    amplitude_scale: f64,
    /// mean(w) / rms(w) of the window: an envelope read through the window
    /// has its rms raised against its mean by the inverse of this.
    window_depth_correction: f64,
    /// Per frame bin: critical-band rate (Bark).
    bark_of_bin: Vec<f64>,
    /// Per frame bin: frequency (Hz).
    hertz_of_bin: Vec<f64>,
    /// Per frame bin: `a0` as an amplitude gain.
    ear_gain_of_bin: Vec<f64>,
    /// Per frame bin: the squared amplitude at or below which a bin could
    /// not be heard even if a whole critical band were bins like it.
    floor_square_of_bin: Vec<f64>,
    /// Per channel: its centre (Bark).
    channel_bark: Vec<f64>,
    /// Per channel: threshold in quiet at its centre (dB SPL).
    channel_threshold_db: Vec<f64>,
    /// Per channel: the threshold less a critical band of bins (dB).
    channel_floor_db: Vec<f64>,
    /// Per channel: `g²`.
    channel_weight: Vec<f64>,
    /// Per channel, per envelope bin from 0 to 645 Hz: `H`.
    modulation_weight: Vec<Vec<f64>>,
}

/// Buffers reused from frame to frame.
struct Workspace {
    frame_transform: std::sync::Arc<dyn realfft::RealToComplex<f64>>,
    frame_input: Vec<f64>,
    frame_bins: Vec<Complex<f64>>,
    planner: FftPlanner<f64>,
    real_planner: RealFftPlanner<f64>,
    analytic: Vec<Complex<f64>>,
    envelope: Vec<f64>,
    envelope_bins: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    audible: Vec<Component>,
    contributions: Vec<(usize, Complex<f64>)>,
    /// Per channel: its band-passed envelope's bins from 0 to 645 Hz.
    band_passed: Vec<Vec<Complex<f64>>>,
    /// Per channel: m*.
    depth: Vec<f64>,
}

/// One audible bin of a frame, after the outer and middle ear.
struct Component {
    bin: usize,
    bark: f64,
    level_db: f64,
    value: Complex<f64>,
    upper_slope_db_per_bark: f64,
}

impl Model {
    fn new(sample_rate: u32) -> Self {
        let rate = sample_rate as f64;
        let frame_length = (FRAME_SECONDS * rate).round() as usize;
        let window: Vec<f64> = (0..frame_length)
            .map(|index| {
                0.5 - 0.5 * (std::f64::consts::TAU * index as f64 / frame_length as f64).cos()
            })
            .collect();
        let window_sum: f64 = window.iter().sum();
        let window_mean_square =
            window.iter().map(|weight| weight * weight).sum::<f64>() / frame_length as f64;
        let hertz_per_bin = rate / frame_length as f64;
        let hertz_of_bin: Vec<f64> = (0..frame_length / 2 + 1)
            .map(|bin| bin as f64 * hertz_per_bin)
            .collect();
        let bark_of_bin: Vec<f64> = hertz_of_bin.iter().map(|&hertz| bark(hertz)).collect();
        let ear_gain_of_bin = bark_of_bin
            .iter()
            .map(|&rate_bark| 10f64.powf(interpolate(&EAR_BARK, &EAR_DB, rate_bark) / 20.0))
            .collect();
        let floor_square_of_bin = hertz_of_bin
            .iter()
            .map(|&hertz| {
                if hertz <= 0.0 {
                    return f64::INFINITY;
                }
                let floor_db = threshold_in_quiet_db(hertz) - band_bins_db(hertz, hertz_per_bin);
                // The squared amplitude of a sine at that level.
                2.0 * (REFERENCE_PRESSURE_PASCAL * 10f64.powf(floor_db / 20.0)).powi(2)
            })
            .collect();
        let channel_bark: Vec<f64> = (1..=CHANNEL_COUNT)
            .map(|number| number as f64 * CHANNEL_SPACING_BARK)
            .collect();
        let channel_hertz: Vec<f64> = channel_bark.iter().map(|&rate| hertz(rate)).collect();
        let channel_threshold_db: Vec<f64> = channel_hertz
            .iter()
            .map(|&hertz| threshold_in_quiet_db(hertz))
            .collect();
        let channel_floor_db = channel_hertz
            .iter()
            .zip(&channel_threshold_db)
            .map(|(&hertz, threshold)| threshold - band_bins_db(hertz, hertz_per_bin))
            .collect();
        let channel_weight = channel_bark
            .iter()
            .map(|&rate| interpolate(&BAND_WEIGHT_BARK, &BAND_WEIGHT, rate))
            .collect();
        let last_modulation_bin = (HIGHEST_MODULATION_HERTZ / hertz_per_bin).floor() as usize;
        let modulation_weight = (1..=CHANNEL_COUNT)
            .map(|number| {
                (0..=last_modulation_bin)
                    .map(|bin| {
                        if bin < FIRST_MODULATION_BIN {
                            0.0
                        } else {
                            modulation_weight(number, bin as f64 * hertz_per_bin)
                        }
                    })
                    .collect()
            })
            .collect();
        Self {
            frame_length,
            window,
            amplitude_scale: 2.0 / window_sum,
            window_depth_correction: (window_sum / frame_length as f64) / window_mean_square.sqrt(),
            bark_of_bin,
            hertz_of_bin,
            ear_gain_of_bin,
            floor_square_of_bin,
            channel_bark,
            channel_threshold_db,
            channel_floor_db,
            channel_weight,
            modulation_weight,
        }
    }

    /// The 47 specific roughnesses of one frame, g² (m* k k)², before the
    /// calibration.
    fn frame(&self, workspace: &mut Workspace, samples: &[f64]) -> Vec<f64> {
        for ((input, sample), weight) in workspace
            .frame_input
            .iter_mut()
            .zip(samples)
            .zip(&self.window)
        {
            *input = sample * weight;
        }
        workspace
            .frame_transform
            .process(&mut workspace.frame_input, &mut workspace.frame_bins)
            .expect("frame lengths match");

        workspace.audible.clear();
        let nyquist_bin = workspace.frame_bins.len() - 1;
        for bin in 1..nyquist_bin {
            let value =
                workspace.frame_bins[bin] * (self.amplitude_scale * self.ear_gain_of_bin[bin]);
            let amplitude_square = value.norm_sqr();
            if amplitude_square <= self.floor_square_of_bin[bin] {
                continue;
            }
            let level_db = 10.0
                * (amplitude_square
                    / (2.0 * REFERENCE_PRESSURE_PASCAL * REFERENCE_PRESSURE_PASCAL))
                    .log10();
            workspace.audible.push(Component {
                bin,
                bark: self.bark_of_bin[bin],
                level_db,
                value,
                upper_slope_db_per_bark: (24.0 + 230.0 / self.hertz_of_bin[bin] - 0.2 * level_db)
                    .max(0.0),
            });
        }

        for channel in 0..CHANNEL_COUNT {
            workspace.depth[channel] = self.channel(workspace, channel);
        }

        // Each channel's band-passed envelope against the one 1 Bark above.
        let mut correlation = vec![0.0; CHANNEL_COUNT];
        for (channel, value) in correlation.iter_mut().enumerate().take(CHANNEL_COUNT - 2) {
            *value = correlate(
                &workspace.band_passed[channel],
                &workspace.band_passed[channel + 2],
            );
        }
        (0..CHANNEL_COUNT)
            .map(|channel| {
                let below = if channel >= 2 {
                    correlation[channel - 2]
                } else {
                    1.0
                };
                let above = if channel + 2 < CHANNEL_COUNT {
                    correlation[channel]
                } else {
                    1.0
                };
                self.channel_weight[channel] * (workspace.depth[channel] * below * above).powi(2)
            })
            .collect()
    }

    /// One channel's excitation, envelope and band-passed envelope (left in
    /// the workspace); returns its modulation depth m*.
    fn channel(&self, workspace: &mut Workspace, channel: usize) -> f64 {
        for value in workspace.band_passed[channel].iter_mut() {
            *value = Complex::new(0.0, 0.0);
        }
        let centre = self.channel_bark[channel];
        let floor_db = self.channel_floor_db[channel];

        // Only components whose slope can reach the floor here: the lower
        // slope is fixed, the upper one is shallowest for the loudest bins.
        let loudest_db = workspace
            .audible
            .iter()
            .map(|component| component.level_db)
            .fold(f64::NEG_INFINITY, f64::max);
        if loudest_db < floor_db {
            return 0.0;
        }
        let shallowest_upper_slope = workspace
            .audible
            .iter()
            .map(|component| component.upper_slope_db_per_bark)
            .fold(f64::INFINITY, f64::min);
        let reach_db = loudest_db - floor_db;
        let highest_bark = centre + CHANNEL_HALF_WIDTH_BARK + reach_db / LOWER_SLOPE_DB_PER_BARK;
        let lowest_bark = if shallowest_upper_slope > 0.0 {
            centre - CHANNEL_HALF_WIDTH_BARK - reach_db / shallowest_upper_slope
        } else {
            f64::NEG_INFINITY
        };
        let first = workspace
            .audible
            .partition_point(|component| component.bark < lowest_bark);
        let end = workspace
            .audible
            .partition_point(|component| component.bark <= highest_bark);

        workspace.contributions.clear();
        let mut power = 0.0;
        for component in &workspace.audible[first..end] {
            let distance = centre - component.bark;
            let attenuation_db = if distance > CHANNEL_HALF_WIDTH_BARK {
                component.upper_slope_db_per_bark * (distance - CHANNEL_HALF_WIDTH_BARK)
            } else if distance < -CHANNEL_HALF_WIDTH_BARK {
                LOWER_SLOPE_DB_PER_BARK * (-distance - CHANNEL_HALF_WIDTH_BARK)
            } else {
                0.0
            };
            if component.level_db - attenuation_db < floor_db {
                continue;
            }
            let value = component.value * 10f64.powf(-attenuation_db / 20.0);
            power += value.norm_sqr() / 2.0;
            workspace.contributions.push((component.bin, value));
        }
        if workspace.contributions.is_empty()
            || 10.0 * (power / (REFERENCE_PRESSURE_PASCAL * REFERENCE_PRESSURE_PASCAL)).log10()
                < self.channel_threshold_db[channel]
        {
            return 0.0;
        }

        // The analytic signal at baseband, sampled at twice its bandwidth.
        let lowest_bin = workspace.contributions[0].0;
        let highest_bin = workspace.contributions[workspace.contributions.len() - 1].0;
        let modulation_bins = workspace.band_passed[channel].len();
        let size = smooth_size(
            (ENVELOPE_OVERSAMPLING * (highest_bin - lowest_bin + 1)).max(2 * modulation_bins),
        );
        workspace.analytic.clear();
        workspace.analytic.resize(size, Complex::new(0.0, 0.0));
        for (bin, value) in &workspace.contributions {
            workspace.analytic[bin - lowest_bin] = *value;
        }
        let inverse = workspace.planner.plan_fft_inverse(size);
        let forward = workspace.real_planner.plan_fft_forward(size);
        let scratch_length = inverse
            .get_inplace_scratch_len()
            .max(forward.get_scratch_len());
        if workspace.scratch.len() < scratch_length {
            workspace
                .scratch
                .resize(scratch_length, Complex::new(0.0, 0.0));
        }
        inverse.process_with_scratch(&mut workspace.analytic, &mut workspace.scratch);
        workspace.envelope.clear();
        workspace
            .envelope
            .extend(workspace.analytic.iter().map(|sample| sample.norm()));
        workspace
            .envelope_bins
            .resize(size / 2 + 1, Complex::new(0.0, 0.0));
        forward
            .process_with_scratch(
                &mut workspace.envelope,
                &mut workspace.envelope_bins,
                &mut workspace.scratch,
            )
            .expect("envelope lengths match");

        // Bin 0 is the envelope's sum; the band-passed envelope's mean
        // square is twice the sum of its positive bins' squares (Parseval),
        // on the same scale.
        let mean = workspace.envelope_bins[0].re;
        if mean <= 0.0 {
            return 0.0;
        }
        let mut band_power = 0.0;
        for ((passed, bin), weight) in workspace.band_passed[channel]
            .iter_mut()
            .zip(&workspace.envelope_bins)
            .zip(&self.modulation_weight[channel])
        {
            *passed = bin * weight;
            band_power += 2.0 * passed.norm_sqr();
        }
        (band_power.sqrt() / mean * self.window_depth_correction).min(1.0)
    }
}

impl Workspace {
    fn new(model: &Model) -> Self {
        let mut real_planner = RealFftPlanner::<f64>::new();
        let frame_transform = real_planner.plan_fft_forward(model.frame_length);
        let frame_input = frame_transform.make_input_vec();
        let frame_bins = frame_transform.make_output_vec();
        let modulation_bins = model.modulation_weight[0].len();
        Self {
            frame_transform,
            frame_input,
            frame_bins,
            planner: FftPlanner::new(),
            real_planner,
            analytic: Vec::new(),
            envelope: Vec::new(),
            envelope_bins: Vec::new(),
            scratch: Vec::new(),
            audible: Vec::new(),
            contributions: Vec::new(),
            band_passed: vec![vec![Complex::new(0.0, 0.0); modulation_bins]; CHANNEL_COUNT],
            depth: vec![0.0; CHANNEL_COUNT],
        }
    }
}

/// The smallest 2^a·3^b at least `length`, a size rustfft is fast at.
fn smooth_size(length: usize) -> usize {
    let mut best = length.next_power_of_two();
    let mut threes = 1;
    while threes < best {
        best = best.min(threes * length.div_ceil(threes).next_power_of_two());
        threes *= 3;
    }
    best
}

/// Pearson correlation of two zero-mean real signals given by their
/// positive-frequency bins (Parseval); 0 when either is silent.
fn correlate(first: &[Complex<f64>], second: &[Complex<f64>]) -> f64 {
    let mut cross = 0.0;
    let mut first_power = 0.0;
    let mut second_power = 0.0;
    for (first_bin, second_bin) in first.iter().zip(second) {
        cross += (first_bin * second_bin.conj()).re;
        first_power += first_bin.norm_sqr();
        second_power += second_bin.norm_sqr();
    }
    if first_power <= 0.0 || second_power <= 0.0 {
        return 0.0;
    }
    cross / (first_power * second_power).sqrt()
}

/// `H` of channel `number` (1 to 47) at an envelope frequency (Hz), by
/// Daniel and Weber's rule: H1–H4 are H2; H5–H16 step in pairs linearly
/// from H4 to H16; H17–H20 are H16; H21–H42 step in pairs from H20 to H42;
/// H43–H47 are H42.
fn modulation_weight(number: usize, frequency: f64) -> f64 {
    let low = interpolate(&WEIGHTING_2_HERTZ, &WEIGHTING_2, frequency);
    let middle = interpolate(&WEIGHTING_16_HERTZ, &WEIGHTING_16, frequency);
    let high = interpolate(&WEIGHTING_42_HERTZ, &WEIGHTING_42, frequency);
    // The pairs (5, 6), (7, 8), … share the even one's weighting.
    let even = number + number % 2;
    match number {
        1..=4 => low,
        5..=16 => low + (middle - low) * (even - 4) as f64 / 12.0,
        17..=20 => middle,
        21..=42 => middle + (high - middle) * (even - 20) as f64 / 22.0,
        _ => high,
    }
}

/// Linear interpolation in a table, held at its ends.
fn interpolate(abscissae: &[f64], ordinates: &[f64], at: f64) -> f64 {
    let last = abscissae.len() - 1;
    if at <= abscissae[0] {
        return ordinates[0];
    }
    if at >= abscissae[last] {
        return ordinates[last];
    }
    let upper = abscissae.partition_point(|&abscissa| abscissa <= at);
    let lower = upper - 1;
    let fraction = (at - abscissae[lower]) / (abscissae[upper] - abscissae[lower]);
    ordinates[lower] + (ordinates[upper] - ordinates[lower]) * fraction
}

/// Critical-band rate (Bark) of a frequency (Hz), Zwicker and Terhardt 1980.
fn bark(hertz: f64) -> f64 {
    let kilohertz = hertz / 1000.0;
    13.0 * (0.76 * kilohertz).atan() + 3.5 * (kilohertz / 7.5).powi(2).atan()
}

/// The frequency (Hz) of a critical-band rate (Bark), by bisection.
fn hertz(rate_bark: f64) -> f64 {
    let mut low = 0.0;
    let mut high = 30_000.0;
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if bark(middle) < rate_bark {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// Threshold in quiet (dB SPL), Terhardt 1979.
fn threshold_in_quiet_db(hertz: f64) -> f64 {
    let kilohertz = hertz / 1000.0;
    3.64 * kilohertz.powf(-0.8) - 6.5 * (-0.6 * (kilohertz - 3.3).powi(2)).exp()
        + 1e-3 * kilohertz.powi(4)
}

/// How many decibels a critical band of bins holds over one bin: 10 log10
/// of the critical bandwidth (Zwicker and Terhardt 1980) over the bin width.
fn band_bins_db(hertz: f64, hertz_per_bin: f64) -> f64 {
    let kilohertz = hertz / 1000.0;
    let bandwidth = 25.0 + 75.0 * (1.0 + 1.4 * kilohertz * kilohertz).powf(0.69);
    10.0 * (bandwidth / hertz_per_bin).max(1.0).log10()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_signals::Noise;

    /// Long enough for five frames.
    const SECONDS: f64 = 0.6;

    /// A sum of equal sines, scaled to `level_db` dB SPL overall.
    fn tones(sample_rate: u32, frequencies: &[f64], level_db: f64) -> Vec<f64> {
        let length = (SECONDS * sample_rate as f64).round() as usize;
        at_level(
            (0..length)
                .map(|index| {
                    let time = index as f64 / sample_rate as f64;
                    frequencies
                        .iter()
                        .map(|frequency| (std::f64::consts::TAU * frequency * time).sin())
                        .sum()
                })
                .collect(),
            level_db,
        )
    }

    /// A carrier amplitude-modulated to `depth` at `modulation` Hz, scaled
    /// to `level_db` dB SPL overall.
    fn modulated(
        sample_rate: u32,
        carrier: f64,
        modulation: f64,
        depth: f64,
        level_db: f64,
    ) -> Vec<f64> {
        let length = (SECONDS * sample_rate as f64).round() as usize;
        at_level(
            (0..length)
                .map(|index| {
                    let time = index as f64 / sample_rate as f64;
                    (1.0 + depth * (std::f64::consts::TAU * modulation * time).sin())
                        * (std::f64::consts::TAU * carrier * time).sin()
                })
                .collect(),
            level_db,
        )
    }

    fn at_level(samples: Vec<f64>, level_db: f64) -> Vec<f64> {
        let rms = (samples.iter().map(|sample| sample * sample).sum::<f64>()
            / samples.len() as f64)
            .sqrt();
        let target = REFERENCE_PRESSURE_PASCAL * 10f64.powf(level_db / 20.0);
        samples
            .into_iter()
            .map(|sample| sample * target / rms)
            .collect()
    }

    /// The mean over the frames, asper.
    fn asper(pressure: &[f64], sample_rate: u32) -> f64 {
        let result = roughness(pressure, sample_rate);
        result.over_time_asper.iter().sum::<f64>() / result.over_time_asper.len() as f64
    }

    fn at_1_khz(modulation: f64, depth: f64) -> f64 {
        asper(&modulated(48_000, 1000.0, modulation, depth, 60.0), 48_000)
    }

    /// 1 kHz, 60 dB SPL, 100 % at 70 Hz is 1 asper by definition (±10 %):
    /// measured 1.000 at 44.1, 48 and 96 kHz.
    #[test]
    fn reference_reads_one_asper_at_every_sample_rate() {
        for sample_rate in [44_100, 48_000, 96_000] {
            let value = asper(
                &modulated(sample_rate, 1000.0, 70.0, 1.0, 60.0),
                sample_rate,
            );
            assert!((value - 1.0).abs() < 0.1, "{sample_rate} Hz: {value} asper");
        }
    }

    /// At 1 kHz, 60 dB, m = 1 the roughness peaks at 70 Hz (Fastl and
    /// Zwicker Fig. 11.2). Measured against 70 Hz: 20 Hz 0.18, 30 Hz 0.38,
    /// 50 Hz 0.82, 100 Hz 0.78, 150 Hz 0.41, 200 Hz 0.14.
    #[test]
    fn roughness_peaks_at_70_hz_modulation() {
        let peak = at_1_khz(70.0, 1.0);
        let relative = |modulation| at_1_khz(modulation, 1.0) / peak;
        let curve: Vec<(f64, f64)> = [20.0, 30.0, 50.0, 100.0, 150.0, 200.0]
            .into_iter()
            .map(|modulation| (modulation, relative(modulation)))
            .collect();
        for (modulation, value) in &curve {
            assert!(*value < 1.0, "{modulation} Hz: {value}");
        }
        let at = |wanted: f64| {
            curve
                .iter()
                .find(|(modulation, _)| *modulation == wanted)
                .unwrap()
                .1
        };
        assert!((0.1..0.3).contains(&at(20.0)), "20 Hz: {}", at(20.0));
        assert!((0.7..0.95).contains(&at(50.0)), "50 Hz: {}", at(50.0));
        assert!((0.65..0.95).contains(&at(100.0)), "100 Hz: {}", at(100.0));
        assert!((0.25..0.55).contains(&at(150.0)), "150 Hz: {}", at(150.0));
        assert!(at(200.0) < at(150.0) && at(20.0) < at(30.0));
    }

    /// Roughness grows as m^1.6 (Fastl and Zwicker §11.2): m = 0.5 gives
    /// 0.5^1.6 = 0.33 of m = 1 (±30 %); measured 0.39. m = 0 is 0.
    #[test]
    fn roughness_grows_as_depth_to_the_1_6() {
        let full = at_1_khz(70.0, 1.0);
        let half = at_1_khz(70.0, 0.5) / full;
        assert!((half - 0.33).abs() < 0.3 * 0.33, "m = 0.5: {half}");
        assert!(at_1_khz(70.0, 0.0) < 1e-6);
    }

    /// A steady sine has no envelope to move: measured 0.0000 at 100 Hz,
    /// 250 Hz and 1 kHz. Pink noise of 60 dB: measured 0.018 asper, its
    /// channels' envelopes moving but barely together (k 0.1–0.4).
    #[test]
    fn steady_sounds_are_smooth() {
        for frequency in [100.0, 250.0, 1000.0] {
            let value = asper(&tones(48_000, &[frequency], 60.0), 48_000);
            assert!(value < 0.001, "{frequency} Hz sine: {value}");
        }
        let pink: Vec<f64> = Noise::new(7)
            .pink(1.0, SECONDS)
            .into_iter()
            .map(f64::from)
            .collect();
        let value = asper(&at_level(pink, 60.0), 48_000);
        assert!(value < 0.05, "pink noise: {value}");
    }

    /// Two equal tones 70 Hz apart round 1 kHz beat at 70 Hz: measured 0.40
    /// asper (an envelope |cos| moves less than a 100 % AM one). 4 Hz apart
    /// they fluctuate, below roughness: measured 0.006.
    #[test]
    fn beating_at_70_hz_is_rough_and_at_4_hz_is_not() {
        let rough = asper(&tones(48_000, &[965.0, 1035.0], 60.0), 48_000);
        assert!(rough > 0.25, "70 Hz apart: {rough}");
        let slow = asper(&tones(48_000, &[998.0, 1002.0], 60.0), 48_000);
        assert!(slow < 0.03, "4 Hz apart: {slow}");
    }

    /// A 250 Hz carrier, 60 dB, m = 1 at 40 Hz: rough but less than the
    /// reference, and its best rate is below 1 kHz's 70 Hz (Fastl and
    /// Zwicker §11.2). Measured 0.42 asper at 40 Hz, 0.30 at 70 Hz.
    #[test]
    fn a_low_carrier_is_less_rough_and_peaks_at_a_lower_rate() {
        let at_250_hz =
            |modulation| asper(&modulated(48_000, 250.0, modulation, 1.0, 60.0), 48_000);
        let at_40 = at_250_hz(40.0);
        assert!((0.2..0.7).contains(&at_40), "250 Hz at 40 Hz: {at_40}");
        assert!(at_40 > at_250_hz(70.0));
    }

    /// The specific roughness integrates over 0.5 Bark steps to the
    /// roughness, and lies round the carrier: 1 kHz is 8.5 Bark.
    #[test]
    fn specific_roughness_integrates_to_the_total() {
        let result = roughness(&modulated(48_000, 1000.0, 70.0, 1.0, 60.0), 48_000);
        let mean = result.over_time_asper.iter().sum::<f64>() / result.over_time_asper.len() as f64;
        let integral: f64 = result.specific_asper_per_bark.iter().sum::<f64>() * 0.5;
        assert_eq!(result.specific_asper_per_bark.len(), 47);
        assert!((integral - mean).abs() < 1e-9, "{integral} against {mean}");
        let loudest = result
            .specific_asper_per_bark
            .iter()
            .enumerate()
            .fold(
                (0, 0.0),
                |best, (index, &value)| if value > best.1 { (index, value) } else { best },
            )
            .0;
        let loudest_bark = (loudest + 1) as f64 * 0.5;
        assert!((7.0..=10.0).contains(&loudest_bark), "{loudest_bark} Bark");
    }

    /// Silence is 0 with no NaN; a signal shorter than one 200 ms frame has
    /// no frames.
    #[test]
    fn silence_and_short_signals() {
        // 0.5 s: frames at 0, 0.1, 0.2 and 0.3 s.
        let silence = roughness(&vec![0.0; 24_000], 48_000);
        assert_eq!(silence.over_time_asper.len(), 4);
        assert!(silence.over_time_asper.iter().all(|value| *value == 0.0));
        assert!(silence
            .specific_asper_per_bark
            .iter()
            .all(|value| *value == 0.0));
        let short = roughness(&vec![0.1; 4_800], 48_000);
        assert!(short.over_time_asper.is_empty());
        assert!(short
            .specific_asper_per_bark
            .iter()
            .all(|value| *value == 0.0));
        assert!(roughness(&[], 48_000).over_time_asper.is_empty());
    }
}
