//! The comparison: where other files differ from a reference, as the
//! comparison JSON holds it. Plain data with public fields;
//! `comparison_version` is raised when a field changes meaning or goes away.
//!
//! Every difference is the other file's value minus the reference's, so a
//! positive number means "more in the other file".

use serde::{Deserialize, Serialize};

use crate::report::{LevelUnit, OctaveLead, Pulse, StrikeBeat};

/// The layout of [`Comparison`] this crate writes. 2 added `movement`, 3
/// `foreground`, 4 `heard`, 5 `long_span`, 6 the foreground's `clicks`.
pub(crate) const COMPARISON_VERSION: u32 = 6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    pub comparison_version: u32,
    pub reference: FileFacts,
    /// One entry per other file, in the order given.
    pub others: Vec<Differences>,
}

/// What a compared file is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileFacts {
    /// Short: the summary's columns and the picture's legend.
    pub name: String,
    /// The file and how it was made, in one line.
    pub heading: String,
    pub channels: usize,
    pub sample_rate: u32,
    pub seconds: f64,
    /// dB SPL when the file's calibration is known, else dBFS.
    pub unit: LevelUnit,
}

/// A value of the reference, the other file's, and the other's minus the
/// reference's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Difference {
    pub reference: f64,
    pub other: f64,
    pub difference: f64,
}

impl Difference {
    pub(crate) fn of(reference: f64, other: f64) -> Self {
        Self {
            reference,
            other,
            difference: other - reference,
        }
    }

    /// A difference of two values either of which may be missing.
    pub(crate) fn of_both(reference: Option<f64>, other: Option<f64>) -> Option<Self> {
        Some(Self::of(reference?, other?))
    }
}

/// Where one other file differs from the reference.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Differences {
    pub file: FileFacts,
    /// Whether the two are on one timeline (renders of the same scene and
    /// seed, over the same stretch), so their series compare moment by
    /// moment.
    pub lines_up: bool,
    pub level: LevelDifferences,
    pub colour: ColourDifferences,
    pub texture: TextureDifferences,
    pub events: EventDifferences,
    /// Both files two channels only.
    pub space: Option<SpaceDifferences>,
    pub movement: MovementDifferences,
    pub foreground: ForegroundDifferences,
    pub over_time: OverTimeDifferences,
    /// None unless both reports have what is heard (both calibrated, one or
    /// two channels).
    pub heard: Option<HeardDifferences>,
    /// None unless both reports have a long span (both files four minutes
    /// or more).
    pub long_span: Option<LongSpanDifferences>,
}

/// How the two files change over long spans, side by side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LongSpanDifferences {
    /// The lags both files have pairs for, shortest first.
    pub lags: Vec<LagDifference>,
    pub change_points: Difference,
    pub change_points_per_hour: Difference,
    /// The median over the change points of how long the turn takes (s):
    /// None unless both files have a change point with a turn.
    pub turn_median_seconds: Option<Difference>,
    /// The commonest tonal centre of each file.
    pub reference_tonal_centre: String,
    pub other_tonal_centre: String,
    /// The share of windows with the commonest centre.
    pub tonal_centre_window_share: Difference,
    pub tonal_centre_changes_per_hour: Difference,
    /// The median of the windows' tuning (cents), None unless both have one.
    pub tuning_median_cents: Option<Difference>,
    /// The highest window's tuning less the lowest (cents).
    pub tuning_range_cents: Option<Difference>,
}

/// How alike windows `lag_seconds` apart are, in each file.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LagDifference {
    pub lag_seconds: f64,
    /// The cosine of the note profiles: the mean, and the value 10 % of the
    /// pairs fall below.
    pub notes_mean: Difference,
    pub notes_p10: Difference,
    /// The mean distance between the band balances (dB).
    pub layers_mean_decibels: Difference,
}

/// What is heard, by the report's psychoacoustic models.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeardDifferences {
    /// ISO 532-1 loudness (sone): the mean over time, and the values
    /// exceeded 5 % (N5) and 50 % (N50) of the time.
    pub loudness_mean_sone: Difference,
    pub loudness_n5_sone: Difference,
    pub loudness_n50_sone: Difference,
    /// DIN 45692 sharpness, the median over time (acum).
    pub sharpness_median_acum: Difference,
    /// Daniel and Weber roughness, the median over 200 ms frames (asper).
    pub roughness_median_asper: Difference,
    /// The 24 critical bands of one Bark, 0–1 to 23–24 Bark, lowest first.
    pub bands: Vec<HeardBand>,
    /// The same bands, the largest difference of specific loudness (either
    /// sign) first: the biggest heard differences first.
    pub largest: Vec<HeardBand>,
}

/// One critical band of one Bark, as heard.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeardBand {
    /// The band's edges on Zwicker's critical-band rate (Bark) and in Hz
    /// (`bark_to_hertz`).
    pub low_bark: f64,
    pub high_bark: f64,
    pub low_hertz: f64,
    pub high_hertz: f64,
    /// The specific loudness over the band (sone per Bark): the mean of its
    /// ten 0.1 Bark values, so also the band's loudness in sone.
    pub specific_loudness: Difference,
    /// The specific roughness over the band (asper per Bark): the mean of
    /// the roughness channels' values across it, the channel centred in it
    /// fully and the two centred on its edges by half (a trapezoid over
    /// the 0.5 Bark steps), so the bands' values add up to the roughness.
    pub specific_roughness: Difference,
}

/// Level as shapes (dB differences of differences, the same in dBFS and in
/// dB SPL), and absolute level when both files are calibrated.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelDifferences {
    /// L10 − L90 (dB): how eventful.
    pub l10_minus_l90: Difference,
    /// LAFmax over the level while sounding (dB): how far the loudest
    /// moment stands out.
    pub lafmax_over_while_sounding: Difference,
    /// Peak over Leq (dB).
    pub crest_decibels: Difference,
    /// LCeq − LAeq (dB): the low end.
    pub lc_minus_la: Difference,
    /// None unless both files carry a calibration: a recording's dBFS says
    /// nothing of its sound pressure.
    pub absolute: Option<AbsoluteLevels>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AbsoluteLevels {
    /// In dB SPL.
    pub laeq: Difference,
    pub leq: Difference,
    /// Whether the difference is beyond 1 dB, the just-noticeable
    /// difference ISO 3382-1 gives for level.
    pub laeq_noticeable: bool,
    pub leq_noticeable: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColourDifferences {
    /// The third octaves both files have, each relative to its own file's
    /// Leq (dB), floored at −100 dB.
    pub bands: Vec<BandDifference>,
    /// The RMS of the band differences from 50 Hz to 16 kHz (dB).
    pub rms_difference_decibels: f64,
    /// The slope of a line fitted to each file's band levels over log
    /// frequency, 100 Hz to 10 kHz (dB per octave): white noise +3, pink 0.
    pub tilt_decibels_per_octave: Difference,
    pub centroid_hertz: Ratio,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BandDifference {
    /// The nominal centre (Hz).
    pub centre_hertz: f64,
    pub decibels: Difference,
}

/// Two values and the other's over the reference's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ratio {
    pub reference: f64,
    pub other: f64,
    /// None when the reference is zero.
    pub ratio: Option<f64>,
}

impl Ratio {
    pub(crate) fn of(reference: f64, other: f64) -> Self {
        Self {
            reference,
            other,
            ratio: (reference != 0.0).then(|| other / reference),
        }
    }
}

/// McDermott and Simoncelli's (2011) statistic classes, each compared by the
/// paper's own measure of how far one set of statistics is from another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureDifferences {
    /// In the paper's order: M1, M2, M3, M4, C, modulation power, C1.
    pub classes: Vec<ClassDifference>,
    /// The overall level difference (dB, other minus reference, unweighted
    /// Leq in full-scale terms) taken out of the other file's envelope means
    /// before M1 is compared: the means follow the level, the colour
    /// comparison is relative to Leq, and so is this.
    pub level_removed_decibels: f64,
    /// Modulation power per filter, mean over the sounding subbands, as a
    /// fraction of the envelope's variance.
    pub modulation_spectrum: Vec<RateDifference>,
    /// C, the mean over every pair of subbands this far apart.
    pub correlation_by_offset: Vec<OffsetDifference>,
    /// C1 per octave modulation band, the mean over neighbouring subbands.
    pub modulation_correlation_by_band: Vec<RateDifference>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClassDifference {
    pub class: TextureClass,
    /// How many statistics the class holds.
    pub statistics: usize,
    /// 10·log10(Σ s² / Σ (s − s′)²) over the class's statistics, s the
    /// reference's (dB). None when the statistics are identical: no error.
    pub snr_decibels: Option<f64>,
    /// At or above 20 dB, or identical: what the paper took as converged.
    pub converged: bool,
    /// The SNR two takes of the reference's sound reach by chance, estimated
    /// from its first half against its second (dB; see the crate README).
    /// Statistics near zero (C, C1, M3 of wide subbands) scatter, and two
    /// takes of one noise reach only 5 to 20 dB in them. None when the
    /// reference's halves were not analysed (a report read from its JSON).
    pub scatter_floor_decibels: Option<f64>,
    /// Whether the SNR is at or above the scatter floor, less 3 dB for the
    /// floor's own uncertainty: the files differ no more than two stretches
    /// of the same sound would.
    pub within_scatter: bool,
    /// Where the error is largest, largest first, at most three.
    pub largest: Vec<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureClass {
    /// M1, the envelope mean, after the level difference is removed.
    EnvelopeMean,
    /// M2, variance over the squared mean.
    Variance,
    /// M3.
    Skewness,
    /// M4.
    Kurtosis,
    /// C, the correlation of subband envelopes.
    Correlation,
    /// Modulation power per subband and filter.
    ModulationPower,
    /// C1, the correlation of neighbouring subbands' modulation bands.
    ModulationCorrelation,
}

impl TextureClass {
    pub(crate) const ALL: [Self; 7] = [
        Self::EnvelopeMean,
        Self::Variance,
        Self::Skewness,
        Self::Kurtosis,
        Self::Correlation,
        Self::ModulationPower,
        Self::ModulationCorrelation,
    ];

    /// Its name as the paper writes it.
    pub(crate) fn symbol(self) -> &'static str {
        match self {
            Self::EnvelopeMean => "M1",
            Self::Variance => "M2",
            Self::Skewness => "M3",
            Self::Kurtosis => "M4",
            Self::Correlation => "C",
            Self::ModulationPower => "mod. power",
            Self::ModulationCorrelation => "C1",
        }
    }
}

/// One place a class's error lies: a subband, a pair of subbands or a
/// modulation rate.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// The subband's centre (Hz) for M1 to M4; the lower subband of the pair
    /// for C; the modulation rate for modulation power and C1.
    pub hertz: f64,
    /// For C: the upper subband's centre.
    pub partner_hertz: Option<f64>,
    /// The statistic, or for a modulation rate its mean over the subbands
    /// (modulation power) or over the pairs (C1).
    pub values: Difference,
    /// This place's part of the class's summed squared error, 0 to 1.
    pub share_of_error: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RateDifference {
    pub modulation_hertz: f64,
    pub values: Difference,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OffsetDifference {
    /// k − j.
    pub offset: usize,
    pub values: Difference,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EventDifferences {
    pub onsets_per_minute: Difference,
    /// The other's rate over the reference's; None when the reference has
    /// no onsets.
    pub onsets_ratio: Option<f64>,
    /// The intervals between onsets (s); None unless both have two or more
    /// onsets.
    pub interval_median_seconds: Option<Difference>,
    pub interval_p10_seconds: Option<Difference>,
    pub interval_p90_seconds: Option<Difference>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceDifferences {
    /// The octave bands both files have.
    pub octave_bands: Vec<OctaveDifference>,
    /// 1 − IACC over 500 Hz, 1 and 2 kHz.
    pub width: Option<Difference>,
    /// Whether the width difference is beyond 0.075, the just-noticeable
    /// difference of IACC (Cox, Davies and Lam 1993).
    pub width_noticeable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OctaveDifference {
    pub centre_hertz: f64,
    pub iacc: Option<Difference>,
    pub envelope_coherence: Option<Difference>,
    /// The ILD's standard deviation over 100 ms frames (dB).
    pub ild_spread_decibels: Option<Difference>,
}

/// The series over time, compared as distributions (two recordings do not
/// line up), and moment by moment when the two files line up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverTimeDifferences {
    /// Whether the LAF values are each relative to its own file's L50 (dB),
    /// as they are unless both files are calibrated (dB SPL then).
    pub laf_relative_to_l50: bool,
    /// LN, the LAF exceeded N % of the time, N from 95 down to 5, from the
    /// report's 25 ms LAF series.
    pub laf_exceeded: Vec<PercentileDifference>,
    /// The width per 100 ms frame exceeded 90, 50 and 10 % of the time;
    /// empty unless both files have a pair.
    pub width_exceeded: Vec<PercentileDifference>,
    /// When the two line up: where the LAF differs most, and the width.
    pub largest_laf: Option<Moment>,
    pub largest_width: Option<Moment>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PercentileDifference {
    /// N: the value is exceeded N % of the time.
    pub exceeded_percent: f64,
    pub values: Difference,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    /// The start of the step or frame (s).
    pub seconds: f64,
    pub values: Difference,
}

/// How the tones and noise move, compared. Two files' partials seldom sit
/// at the same frequencies, so they are compared as a whole (medians over
/// each file's partials) and, where both have a partial at the same pitch,
/// one to one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MovementDifferences {
    /// The share of the power in the partials, 0 to 1.
    pub tonal_share: Difference,
    pub partials: PartialsDifferences,
    /// Partials within 3 % of each other's frequency, nearest first, lowest
    /// reference frequency first.
    pub matched_partials: Vec<PartialDifference>,
    /// Each file's binaural beats (Hz, right minus left).
    pub binaural_beats: BeatLists,
    pub slow: SlowDifferences,
    pub swells: SwellDifferences,
    pub pulse: PulseDifferences,
}

/// Medians over each file's partials. None when either file has none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartialsDifferences {
    pub count: Difference,
    pub lines_median: Option<Difference>,
    /// The −20 dB width (Hz).
    pub width_median_hertz: Option<Difference>,
    pub level_p10_p90_median_decibels: Option<Difference>,
    pub pitch_standard_deviation_median_cents: Option<Difference>,
    /// How many partials are detuned between the ears: the phase between
    /// them turns at 0.3 Hz or more, varying by less than half that from one
    /// 10 s stretch to the next. None unless both files have an ear pair.
    pub detuned: Option<Difference>,
}

/// One partial in both files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartialDifference {
    pub frequency_hertz: Difference,
    /// Its power relative to its own file's (dB).
    pub relative_decibels: Difference,
    pub width_hertz: Difference,
    pub level_p10_p90_decibels: Option<Difference>,
    pub pitch_standard_deviation_cents: Option<Difference>,
    /// Left minus right (Hz), when both files have an ear pair.
    pub rotation_hertz: Option<Difference>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeatLists {
    pub reference: Vec<f64>,
    pub other: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlowDifferences {
    /// The octaves both files have.
    pub octave_bands: Vec<SlowBandDifference>,
    pub broadband_standard_deviation_decibels: Difference,
    pub broadband_modulation_slope: Option<Difference>,
    pub neighbour_correlation: Option<Difference>,
    pub all_pairs_correlation: Option<Difference>,
    pub centroid_standard_deviation_octaves: Difference,
    pub centroid_level_correlation: Option<Difference>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlowBandDifference {
    pub centre_hertz: f64,
    pub standard_deviation_decibels: Difference,
    pub modulation_slope: Option<Difference>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwellDifferences {
    /// Swells a minute: files of different lengths compare.
    pub per_minute: Difference,
    pub rise_median_seconds: Option<Difference>,
    pub decay_median_seconds: Option<Difference>,
    pub rate_of_change_skewness: Option<Difference>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PulseDifferences {
    pub reference: Option<Pulse>,
    pub other: Option<Pulse>,
    /// None unless both files pulse.
    pub rate_hertz: Option<Difference>,
    pub depth: Option<Difference>,
    pub rise_seconds: Option<Difference>,
    pub decay_seconds: Option<Difference>,
}

/// What stands out over the bed, compared: struck notes and swells of noise
/// as medians over each file's (a minute for their rates, so files of
/// different lengths compare), and the leading notes octave by octave.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForegroundDifferences {
    pub strikes: StrikeDifferences,
    pub noise_swells: NoiseSwellDifferences,
    pub clicks: ClickDifferences,
    /// Every octave either file reports, lowest first.
    pub leading_notes: Vec<OctaveLeadDifference>,
}

/// Medians over each file's strikes. None unless both files have them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrikeDifferences {
    pub per_minute: Difference,
    /// From one strike to the next (s).
    pub gap_median_seconds: Option<Difference>,
    /// The time to fall 20 dB (s).
    pub ring_median_seconds: Option<Difference>,
    /// How far they rise over what sounded at their pitch the second
    /// before (dB).
    pub prominence_median_decibels: Option<Difference>,
    /// Their strongest partials' frequency (Hz).
    pub frequency_median_hertz: Option<Ratio>,
    pub reference_beat: Option<StrikeBeat>,
    pub other_beat: Option<StrikeBeat>,
    /// None unless both keep a beat.
    pub beat_period_seconds: Option<Difference>,
}

/// Medians over each file's swells of noise. None unless both files have
/// them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoiseSwellDifferences {
    pub per_minute: Difference,
    /// The edges of the third octaves a swell fills (Hz).
    pub low_median_hertz: Option<Ratio>,
    pub high_median_hertz: Option<Ratio>,
    pub rise_median_seconds: Option<Difference>,
    pub fall_median_seconds: Option<Difference>,
    /// Over the band's level around it (dB).
    pub height_median_decibels: Option<Difference>,
}

/// The crackle of each file, number by number. Each is None unless both
/// files have it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClickDifferences {
    /// Clicks a second at each rise both files count, lowest first.
    pub rates: Vec<ClickRateDifference>,
    /// The variation of the gaps between clicks of 10 dB or more.
    pub gap_variation: Option<Difference>,
    /// The least and the most clicks of 10 dB or more per 10 s window.
    pub min_per_ten_seconds: Option<Difference>,
    pub max_per_ten_seconds: Option<Difference>,
    /// The octaves above 2 kHz both files report, against 1-2 kHz (dB).
    pub colour: Vec<ClickBandDifference>,
    /// The median correlation of the ears around strong clicks.
    pub ear_correlation: Option<Difference>,
    /// The median level difference of the ears around strong clicks (dB).
    pub ear_level_difference_decibels: Option<Difference>,
    /// The hiss above 3 kHz under the whole file (dB).
    pub hiss_decibels_under: Option<Difference>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClickRateDifference {
    pub rise_decibels: f64,
    pub per_second: Difference,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClickBandDifference {
    pub low_hertz: f64,
    pub high_hertz: f64,
    pub relative_decibels: Difference,
}

/// One octave in either file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OctaveLeadDifference {
    /// In scientific pitch: 4 is C4 to B4.
    pub octave: i32,
    /// Each file's leading notes in the octave; None where the file does not
    /// report it (it holds no tones there).
    pub reference: Option<OctaveLead>,
    pub other: Option<OctaveLead>,
    /// The octave's median level against its own file (dB). None unless
    /// both report the octave.
    pub relative_decibels_median: Option<Difference>,
}
