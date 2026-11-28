//! Struck notes: tones that begin at once and ring out (a bell, a ping, a
//! plucked string), found also 20 dB under a sustained pad.
//!
//! The levels (dB) of Hann frames of 85 ms every 10 ms, bins from 150 Hz to
//! 6 kHz (or 0.45 of the rate), are searched for a *candidate*: a level that
//! is the largest over bins ±2 and frames ±0.15 s, and stands at least 8 dB
//! over its *history*, the largest level of bins ±1 from 1.0 s to 0.15 s
//! before. That one test rejects a pad's shimmer (detuned voices beating:
//! a bin fades and recovers by 10 dB within 0.1 s, but a recovery returns to
//! the previous second's maximum, not 8 dB above it), slow swells (0.15 s
//! before, the level is already close) and steady tones. Its prominence is
//! the peak over the history (over digital silence, a level floored at
//! −200 dB, that is some 240 dB).
//!
//! A candidate must also rise *alone*: its 8 dB are counted over the rise
//! of the bins around it (the median level of the bins 3 to 10 away on
//! either side at the peak, over the median of those bins through the
//! history; a fall counts as none). Noise that swells (a swoosh rising
//! 12 dB in a second) passes the first test in bin after bin, since each
//! bin of noise jumps about on its own and its history is 12 dB lower; but
//! its neighbours rise with it, so what is left is the chance of a bin of
//! steady noise, as in the white-noise test. A struck tone lifts only its
//! own bins, and what it spills into its neighbours (a Hann frame's side
//! lobes, the splatter of its attack) stays far under it: a candidate
//! standing 20 dB or more over its neighbours at the peak is a tone
//! whatever they did, as over silence, where that spill is all they hold.
//! On Astral Ambience "Calm" the first test alone found 43
//! "strikes" in its four swooshes, all between 1.8 and 6 kHz. (A tone that
//! must stand 12 dB over its neighbours at the peak was tried first: two
//! false strikes in three synthetic swooshes, and it would have hidden a
//! strike among a pad's neighbouring notes.)
//!
//! A candidate is also not overtaken by 6 dB in the half second after it.
//! A note fading in from silence rises 8 dB in 0.15 s too, at its very
//! start (dB grow fastest from nothing: a raised cosine's first quarter
//! second is 17 dB), and a chorus of voices beating gives that start a
//! local peak; but it goes on rising, 16 dB in the next half second of a
//! 1 s fade, where a strike falls away. (Found on our own render: a note of
//! five voices fading in over 1 s read as a strike 45 dB under the file,
//! off the beat every real one kept. Without the 6 dB of margin the rule
//! cost three of Calm's real tings, whose note the pad took up within the
//! half second.)
//!
//! A candidate is struck at the centre of its steepest rise in *amplitude*
//! (√power) in the 0.15 s before its peak, which for a Hann frame is when
//! the onset passes the frame's centre. (The steepest rise in dB, the
//! first idea, is at the first frame the onset touches when the bed is
//! quiet, since dB grow fastest from nothing: 32 to 43 ms early on this
//! file's tests, and earlier the quieter the bed.) Its frequency is the
//! parabola through the dB levels of its bin and the two beside. Its level
//! is the power of bins ±2 at the peak against the file's mean frame
//! power; candidates under −70 dB are dropped. Candidates struck within
//! 30 ms of each other are one strike: the strongest gives the strike, the
//! others (strongest first, at most 4, none more than 40 dB under it) are
//! its partials. (Lower than that lies the splatter of the strike itself: a
//! 3 ms attack leaves a hump some 600 Hz above the tone, 60 to 70 dB down.)
//!
//! The ring follows the largest level of bins ±1 from the peak until it
//! reaches the history's level + 3 dB, falls 30 dB, rises 3 dB over its own
//! running minimum (something else began), 8 s pass or the file ends; a
//! line fitted to it gives the time to fall 20 dB. The strikes keep a beat
//! when a Rayleigh test of their times finds one rate between 1/3 and 5 Hz
//! at p < 0.01 after all the rates tried.
//!
//! Only the last 9 s of frames are kept: each frame is decided once its 8 s
//! of ring are in, and the rest when the file ends.
//!
//! Known gaps: a note struck again within 1 s at no more than its earlier
//! level is not seen (its history holds the earlier strike); a strike on a
//! note the pad already holds at a higher level rises too little to be
//! seen; a strike in the file's first 0.3 s is not seen (it has too little
//! history).

use crate::report::{Spread, Strike, StrikeBeat, StrikePartial, Strikes};
use crate::short_time::for_each_frame;
use crate::statistics::{power_decibels, quantile};

/// Frame length (s): 11.8 Hz bins, so a semitone at 200 Hz is a bin apart.
const WINDOW_SECONDS: f64 = 0.085;
/// Frame step (s). The frame counts below are in these steps.
const HOP_SECONDS: f64 = 0.010;
/// The lowest bin searched (Hz).
const LOWEST_HERTZ: f64 = 150.0;
/// The highest bin searched (Hz), unless above [`HIGHEST_SHARE_OF_RATE`].
const HIGHEST_HERTZ: f64 = 6000.0;
const HIGHEST_SHARE_OF_RATE: f64 = 0.45;
/// A peak is the largest over this many bins each side, and its power is
/// summed over them (a Hann main lobe is two bins each side).
const PEAK_BINS: usize = 2;
/// A peak is the largest over this many frames each side (0.15 s).
const PEAK_FRAMES: usize = 15;
/// History and ring look at this many bins each side.
const HISTORY_BINS: usize = 1;
/// History begins this many frames before the peak (1 s); it ends
/// [`PEAK_FRAMES`] before.
const HISTORY_FRAMES: usize = 100;
/// A candidate is not overtaken in the frames up to this many on (0.5 s)
/// ...
const AFTER_FRAMES: usize = 50;
/// ... by more than this (dB): a strike falls away or is taken up by the
/// pad at about its level, where a note fading in goes on rising.
const OVERTAKEN_DECIBELS: f64 = 6.0;
/// At least this much history (frames, 0.3 s) before anything is found.
const MINIMUM_HISTORY_FRAMES: usize = 30;
/// A peak stands at least this far over its history (dB).
const PROMINENCE_DECIBELS: f64 = 8.0;
/// Candidates quieter than this against the file's mean frame power are
/// dropped (dB).
const QUIETEST_RELATIVE_DECIBELS: f64 = -70.0;
/// The bins around a candidate, whose rise is taken off its own: from this
/// many bins away, clear of a Hann tone's main lobe ...
const NEAREST_NEIGHBOUR_BINS: usize = 3;
/// ... to this many.
const FARTHEST_NEIGHBOUR_BINS: usize = 10;
/// A candidate this far over its neighbours at the peak (dB) is a tone
/// whatever they did: they hold its own spill. A bin of noise is never so
/// far over the median of its neighbours (69 times the mean power).
const CLEAR_TONE_DECIBELS: f64 = 20.0;
/// A partial this far under its strike's strongest is left out (dB).
const QUIETEST_PARTIAL_DECIBELS: f64 = -40.0;
/// Candidates struck within this of each other are one strike (s).
const SAME_STRIKE_SECONDS: f64 = 0.03;
/// Partials listed per strike.
const MOST_PARTIALS: usize = 4;
/// Strikes listed.
const MOST_LISTED: usize = 400;
/// The ring stops this close over the history's level (dB): the bed.
const BED_MARGIN_DECIBELS: f64 = 3.0;
/// The ring stops this far under its peak (dB).
const RING_DEPTH_DECIBELS: f64 = 30.0;
/// The ring stops when it rises this far over its running minimum (dB).
const RING_RECOVERY_DECIBELS: f64 = 3.0;
/// The ring is followed for at most this many frames (8 s).
const RING_FRAMES: usize = 800;
/// The ring is reported as the time to fall this far (dB).
const RING_FALL_DECIBELS: f64 = 20.0;
/// A ring needs at least this many frames.
const MINIMUM_RING_FRAMES: usize = 8;
/// A ring's fitted line falls at least this far over its frames (dB).
const MINIMUM_RING_DROP_DECIBELS: f64 = 6.0;
/// A beat needs at least this many strikes.
const MINIMUM_BEAT_STRIKES: usize = 8;
/// The slowest and fastest beat tried (Hz).
const SLOWEST_BEAT_HERTZ: f64 = 1.0 / 3.0;
const FASTEST_BEAT_HERTZ: f64 = 5.0;
/// Rates tried per 1/T Hz (T the file's length): four per independent rate.
const BEAT_OVERSAMPLING: f64 = 4.0;
/// A beat is reported when chance gives one this strong this rarely, after
/// all the independent rates tried.
const BEAT_SIGNIFICANCE: f64 = 0.01;
/// The beat reported is the slowest peak at least this share of the best.
/// One strike off a grid that fourteen keep leaves the grid's own rate at
/// 13/15 = 0.87 of the coherence of twice that rate, which the stray may
/// fit; the grid is still the beat.
const BEAT_SHARE: f64 = 0.8;

/// The struck notes of `samples` (one channel).
pub(crate) fn strikes(samples: &[f32], sample_rate: u32) -> Strikes {
    let file_seconds = samples.len() as f64 / sample_rate as f64;
    let found = match Grid::new(sample_rate) {
        Some(grid) => {
            let (candidates, mean_frame_power) = candidates(samples, &grid);
            group(candidates, mean_frame_power)
        }
        None => Vec::new(),
    };
    summarise(found, file_seconds)
}

/// The frames and the bins kept: those searched and [`PEAK_BINS`] beside
/// them on each side, so every searched bin has its neighbours.
struct Grid {
    sample_rate: f64,
    window: usize,
    hop: usize,
    /// The FFT bin of kept bin 0.
    first_kept: usize,
    /// How many bins are kept.
    kept: usize,
}

impl Grid {
    /// None when the rate leaves no bin between the lowest and the highest.
    fn new(sample_rate: u32) -> Option<Self> {
        let rate = sample_rate as f64;
        let window = 2 * (WINDOW_SECONDS * rate / 2.0).round() as usize;
        let hop = (HOP_SECONDS * rate).round() as usize;
        if window < 2 || hop == 0 {
            return None;
        }
        let bin_hertz = rate / window as f64;
        let lowest = (LOWEST_HERTZ / bin_hertz).ceil() as usize;
        let highest =
            (HIGHEST_HERTZ.min(HIGHEST_SHARE_OF_RATE * rate) / bin_hertz).floor() as usize;
        (lowest >= PEAK_BINS && highest >= lowest).then(|| Self {
            sample_rate: rate,
            window,
            hop,
            first_kept: lowest - PEAK_BINS,
            kept: highest - lowest + 1 + 2 * PEAK_BINS,
        })
    }

    /// The time (s) at the centre of `frame` (fractions allowed).
    fn centre_seconds(&self, frame: f64) -> f64 {
        (frame * self.hop as f64 + self.window as f64 / 2.0) / self.sample_rate
    }

    /// The frequency (Hz) of kept bin `bin` (fractions allowed).
    fn hertz(&self, bin: f64) -> f64 {
        (self.first_kept as f64 + bin) * self.sample_rate / self.window as f64
    }

    fn hop_seconds(&self) -> f64 {
        self.hop as f64 / self.sample_rate
    }
}

/// The kept bins' levels (dB) of the most recent frames, oldest
/// overwritten.
struct RecentLevels {
    kept: usize,
    capacity: usize,
    decibels: Vec<f32>,
}

impl RecentLevels {
    fn new(kept: usize, capacity: usize) -> Self {
        Self {
            kept,
            capacity,
            decibels: vec![0.0; kept * capacity],
        }
    }

    fn keep(&mut self, frame: usize, power: &[f64]) {
        let start = (frame % self.capacity) * self.kept;
        for (slot, bin_power) in self.decibels[start..start + self.kept]
            .iter_mut()
            .zip(power)
        {
            *slot = power_decibels(*bin_power) as f32;
        }
    }

    /// The level of kept `bin` in `frame`, which must be among the last
    /// `capacity` frames kept.
    fn at(&self, frame: usize, bin: usize) -> f64 {
        self.decibels[(frame % self.capacity) * self.kept + bin] as f64
    }
}

/// One partial's peak, before its level against the file is known.
struct Candidate {
    time_seconds: f64,
    frequency_hertz: f64,
    /// The power of bins ±[`PEAK_BINS`] at the peak (the frames' scale).
    power: f64,
    prominence_decibels: f64,
    ring_seconds: Option<f64>,
}

/// Every candidate of the file, and the mean over all frames of a frame's
/// total power (all bins) to set their levels against.
fn candidates(samples: &[f32], grid: &Grid) -> (Vec<Candidate>, f64) {
    // A frame is decided once the frames of its ring are in; the history
    // before it reaches back HISTORY_FRAMES.
    let look_ahead = RING_FRAMES;
    let mut levels = RecentLevels::new(grid.kept, HISTORY_FRAMES + look_ahead + 1);
    let mut found = Vec::new();
    let mut total_power = 0.0;
    let mut frames = 0;
    for_each_frame(samples, grid.window, grid.hop, |frame, power| {
        total_power += power.iter().sum::<f64>();
        frames = frame + 1;
        levels.keep(frame, &power[grid.first_kept..grid.first_kept + grid.kept]);
        if frame >= look_ahead {
            examine(&levels, grid, frame - look_ahead, frame, &mut found);
        }
    });
    for frame in frames.saturating_sub(look_ahead)..frames {
        examine(&levels, grid, frame, frames - 1, &mut found);
    }
    let mean_frame_power = if frames == 0 {
        0.0
    } else {
        total_power / frames as f64
    };
    (found, mean_frame_power)
}

/// Add the candidates peaking in `frame` to `found`; `latest` is the last
/// frame kept.
fn examine(
    levels: &RecentLevels,
    grid: &Grid,
    frame: usize,
    latest: usize,
    found: &mut Vec<Candidate>,
) {
    if frame + 1 < PEAK_FRAMES + MINIMUM_HISTORY_FRAMES {
        return;
    }
    let history_frames = frame.saturating_sub(HISTORY_FRAMES)..=frame - PEAK_FRAMES;
    for bin in PEAK_BINS..grid.kept - PEAK_BINS {
        if !is_local_peak(levels, frame, bin, latest) {
            continue;
        }
        let peak = levels.at(frame, bin);
        let after = frame + PEAK_FRAMES + 1..=latest.min(frame + AFTER_FRAMES);
        if after
            .into_iter()
            .any(|later| widest_level(levels, later, bin) > peak + OVERTAKEN_DECIBELS)
        {
            continue;
        }
        let Some(history) = history_level(
            levels,
            history_frames.clone(),
            bin,
            peak - PROMINENCE_DECIBELS,
        ) else {
            continue;
        };
        let (around, rise_around) =
            neighbours(levels, history_frames.clone(), frame, bin, grid.kept);
        let rises_alone = peak - history - rise_around.max(0.0) >= PROMINENCE_DECIBELS;
        if !rises_alone && peak - around < CLEAR_TONE_DECIBELS {
            continue;
        }
        let below = levels.at(frame, bin - 1);
        let above = levels.at(frame, bin + 1);
        let curvature = below - 2.0 * peak + above;
        let offset = if curvature < 0.0 {
            0.5 * (below - above) / curvature
        } else {
            0.0
        };
        let power = (bin - PEAK_BINS..=bin + PEAK_BINS)
            .map(|other| 10f64.powf(levels.at(frame, other) / 10.0))
            .sum();
        let ring_end = latest.min(frame + RING_FRAMES - 1);
        let decay: Vec<f64> = (frame..=ring_end)
            .map(|later| widest_level(levels, later, bin))
            .collect();
        found.push(Candidate {
            time_seconds: grid.centre_seconds(steepest_rise(levels, frame, bin)),
            frequency_hertz: grid.hertz(bin as f64 + offset),
            power,
            prominence_decibels: peak - history,
            ring_seconds: ring_seconds(&decay, history, grid.hop_seconds()),
        });
    }
}

/// Whether `bin` in `frame` is the largest over bins ±[`PEAK_BINS`] and
/// frames ±[`PEAK_FRAMES`] (those kept up to `latest`). Of equal levels the
/// earliest (by frame, then bin) wins, so a plateau gives one peak.
fn is_local_peak(levels: &RecentLevels, frame: usize, bin: usize, latest: usize) -> bool {
    let level = levels.at(frame, bin);
    let outranks = |other_frame: usize, other_bin: usize| {
        let other = levels.at(other_frame, other_bin);
        if (other_frame, other_bin) < (frame, bin) {
            level > other
        } else {
            level >= other
        }
    };
    let bins = bin - PEAK_BINS..=bin + PEAK_BINS;
    // The same frame first: most bins fail there, cheaply.
    if !bins
        .clone()
        .all(|other| other == bin || outranks(frame, other))
    {
        return false;
    }
    let first = frame.saturating_sub(PEAK_FRAMES);
    let last = latest.min(frame + PEAK_FRAMES);
    (first..=last)
        .filter(|other_frame| *other_frame != frame)
        .all(|other_frame| bins.clone().all(|other| outranks(other_frame, other)))
}

/// The largest level of bins ±[`HISTORY_BINS`] over `frames`; None as soon
/// as one exceeds `ceiling`.
fn history_level(
    levels: &RecentLevels,
    frames: std::ops::RangeInclusive<usize>,
    bin: usize,
    ceiling: f64,
) -> Option<f64> {
    let mut largest = f64::NEG_INFINITY;
    for frame in frames {
        let level = widest_level(levels, frame, bin);
        if level > ceiling {
            return None;
        }
        largest = largest.max(level);
    }
    Some(largest)
}

/// The bins around `bin` ([`NEAREST_NEIGHBOUR_BINS`] to
/// [`FARTHEST_NEIGHBOUR_BINS`] away on either side, as far as they are
/// kept): their median level in `frame`, and how far that is over their
/// median level through `history` (dB).
fn neighbours(
    levels: &RecentLevels,
    history: std::ops::RangeInclusive<usize>,
    frame: usize,
    bin: usize,
    kept: usize,
) -> (f64, f64) {
    let neighbours: Vec<usize> = (NEAREST_NEIGHBOUR_BINS..=FARTHEST_NEIGHBOUR_BINS)
        .flat_map(|distance| [bin.checked_sub(distance), Some(bin + distance)])
        .flatten()
        .filter(|other| *other < kept)
        .collect();
    let now: Vec<f64> = neighbours
        .iter()
        .map(|other| levels.at(frame, *other))
        .collect();
    let before: Vec<f64> = history
        .flat_map(|earlier| neighbours.iter().map(move |other| (earlier, *other)))
        .map(|(earlier, other)| levels.at(earlier, other))
        .collect();
    match (quantile(&now, 0.5), quantile(&before, 0.5)) {
        (Some(now), Some(before)) => (now, now - before),
        _ => (f64::NEG_INFINITY, 0.0),
    }
}

/// The largest level of bins ±[`HISTORY_BINS`] in `frame`.
fn widest_level(levels: &RecentLevels, frame: usize, bin: usize) -> f64 {
    (bin - HISTORY_BINS..=bin + HISTORY_BINS)
        .map(|other| levels.at(frame, other))
        .fold(f64::NEG_INFINITY, f64::max)
}

/// The frame (a half: between two frames) of the steepest rise in amplitude
/// of `bin` over the [`PEAK_FRAMES`] before `frame`. A Hann frame's
/// amplitude of a tone switched on grows at the rate of the window where
/// the onset falls, so fastest when the onset passes the frame's centre.
fn steepest_rise(levels: &RecentLevels, frame: usize, bin: usize) -> f64 {
    let amplitude = |at: usize| 10f64.powf(levels.at(at, bin) / 20.0);
    let mut steepest = (frame as f64, f64::NEG_INFINITY);
    for at in frame - PEAK_FRAMES + 1..=frame {
        let rise = amplitude(at) - amplitude(at - 1);
        if rise > steepest.1 {
            steepest = (at as f64 - 0.5, rise);
        }
    }
    steepest.0
}

/// The time to fall [`RING_FALL_DECIBELS`] (s) of a decay `levels` (dB,
/// `step_seconds` apart, from the peak on) over a bed at `bed` dB. The
/// decay is followed until it comes within [`BED_MARGIN_DECIBELS`] of the
/// bed, falls [`RING_DEPTH_DECIBELS`] under the peak or rises
/// [`RING_RECOVERY_DECIBELS`] over its running minimum; a least-squares
/// line through it gives the rate. None under [`MINIMUM_RING_FRAMES`]
/// frames or when the line falls less than [`MINIMUM_RING_DROP_DECIBELS`].
fn ring_seconds(levels: &[f64], bed: f64, step_seconds: f64) -> Option<f64> {
    let peak = *levels.first()?;
    let mut lowest = peak;
    let mut length = levels.len();
    for (index, level) in levels.iter().enumerate().skip(1) {
        if *level <= bed + BED_MARGIN_DECIBELS
            || *level <= peak - RING_DEPTH_DECIBELS
            || *level >= lowest + RING_RECOVERY_DECIBELS
        {
            length = index;
            break;
        }
        lowest = lowest.min(*level);
    }
    if length < MINIMUM_RING_FRAMES {
        return None;
    }
    let count = length as f64;
    let mean_index = (count - 1.0) / 2.0;
    let mean_level = levels[..length].iter().sum::<f64>() / count;
    let (mut covariance, mut variance) = (0.0, 0.0);
    for (index, level) in levels[..length].iter().enumerate() {
        let from_mean = index as f64 - mean_index;
        covariance += from_mean * (level - mean_level);
        variance += from_mean * from_mean;
    }
    let slope_per_frame = covariance / variance;
    if -slope_per_frame * (count - 1.0) < MINIMUM_RING_DROP_DECIBELS {
        return None;
    }
    Some(RING_FALL_DECIBELS / -slope_per_frame * step_seconds)
}

/// The candidates at least [`QUIETEST_RELATIVE_DECIBELS`] loud, gathered
/// into strikes in order of time.
fn group(mut candidates: Vec<Candidate>, mean_frame_power: f64) -> Vec<Strike> {
    candidates.retain(|candidate| {
        relative_decibels(candidate.power, mean_frame_power) >= QUIETEST_RELATIVE_DECIBELS
    });
    candidates.sort_by(|first, second| first.time_seconds.total_cmp(&second.time_seconds));
    let mut found = Vec::new();
    let mut start = 0;
    while start < candidates.len() {
        let first_time = candidates[start].time_seconds;
        let end = candidates[start..]
            .iter()
            .position(|candidate| candidate.time_seconds - first_time > SAME_STRIKE_SECONDS)
            .map_or(candidates.len(), |offset| start + offset);
        let mut together: Vec<&Candidate> = candidates[start..end].iter().collect();
        together.sort_by(|first, second| second.power.total_cmp(&first.power));
        let strongest = together[0];
        found.push(Strike {
            time_seconds: strongest.time_seconds,
            frequency_hertz: strongest.frequency_hertz,
            relative_decibels: relative_decibels(strongest.power, mean_frame_power),
            prominence_decibels: strongest.prominence_decibels,
            ring_seconds: strongest.ring_seconds,
            partials: together[1..]
                .iter()
                .map(|partial| StrikePartial {
                    frequency_hertz: partial.frequency_hertz,
                    relative_decibels: relative_decibels(partial.power, strongest.power),
                })
                .filter(|partial| partial.relative_decibels >= QUIETEST_PARTIAL_DECIBELS)
                .take(MOST_PARTIALS)
                .collect(),
        });
        start = end;
    }
    found.sort_by(|first, second| first.time_seconds.total_cmp(&second.time_seconds));
    found
}

fn relative_decibels(power: f64, reference: f64) -> f64 {
    power_decibels(power) - power_decibels(reference)
}

/// The statistics of the strikes `found` (in order of time) in a file of
/// `file_seconds`.
fn summarise(mut found: Vec<Strike>, file_seconds: f64) -> Strikes {
    let times: Vec<f64> = found.iter().map(|strike| strike.time_seconds).collect();
    let gaps: Vec<f64> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let rings: Vec<f64> = found
        .iter()
        .filter_map(|strike| strike.ring_seconds)
        .collect();
    let prominences: Vec<f64> = found
        .iter()
        .map(|strike| strike.prominence_decibels)
        .collect();
    let frequencies: Vec<f64> = found.iter().map(|strike| strike.frequency_hertz).collect();
    let count = found.len();
    let beat = beat(&times, file_seconds);
    found.truncate(MOST_LISTED);
    Strikes {
        count,
        per_minute: if file_seconds > 0.0 {
            count as f64 / (file_seconds / 60.0)
        } else {
            0.0
        },
        strikes: found,
        gap_seconds: spread(&gaps),
        ring_seconds: spread(&rings),
        prominence_decibels: spread(&prominences),
        frequency_hertz: spread(&frequencies),
        beat,
    }
}

fn spread(values: &[f64]) -> Option<Spread> {
    Some(Spread {
        median: quantile(values, 0.5)?,
        p10: quantile(values, 0.1)?,
        p90: quantile(values, 0.9)?,
    })
}

/// The steady beat of strikes at `times` (s) in a file of `file_seconds`,
/// by a Rayleigh test: R(f) = |mean of exp(2πi·f·t)| over rates f from
/// [`SLOWEST_BEAT_HERTZ`] to [`FASTEST_BEAT_HERTZ`] in steps of 1/(4T).
/// For random times n·R² is exponentially distributed, so the best of
/// about (5 − 1/3)·T independent rates exceeds ln(that / 0.01) with
/// probability 0.01. When the best passes, the beat is the slowest local
/// peak of R at least [`BEAT_SHARE`] of the best: strikes every 0.5 s
/// cohere at 2 Hz and at 4 Hz alike, and the beat is 0.5 s.
fn beat(times: &[f64], file_seconds: f64) -> Option<StrikeBeat> {
    if times.len() < MINIMUM_BEAT_STRIKES || file_seconds <= 0.0 {
        return None;
    }
    let step = 1.0 / (BEAT_OVERSAMPLING * file_seconds);
    let steps = ((FASTEST_BEAT_HERTZ - SLOWEST_BEAT_HERTZ) / step).floor() as usize;
    let rates: Vec<f64> = (0..=steps)
        .map(|index| SLOWEST_BEAT_HERTZ + index as f64 * step)
        .collect();
    let coherences: Vec<f64> = rates.iter().map(|rate| coherence(times, *rate)).collect();
    let best = coherences.iter().copied().fold(0.0, f64::max);
    let independent_rates = (FASTEST_BEAT_HERTZ - SLOWEST_BEAT_HERTZ) * file_seconds;
    if (times.len() as f64) * best * best < (independent_rates / BEAT_SIGNIFICANCE).ln() {
        return None;
    }
    let is_peak = |index: usize| {
        let here = coherences[index];
        (index == 0 || coherences[index - 1] <= here)
            && (index + 1 == coherences.len() || coherences[index + 1] <= here)
    };
    let slowest = (0..coherences.len())
        .find(|index| coherences[*index] >= BEAT_SHARE * best && is_peak(*index))?;
    Some(StrikeBeat {
        period_seconds: 1.0 / rates[slowest],
        coherence: coherences[slowest],
    })
}

/// |mean of exp(2πi·rate·t)| over `times`.
fn coherence(times: &[f64], rate: f64) -> f64 {
    let (mut real, mut imaginary) = (0.0, 0.0);
    for time in times {
        let phase = std::f64::consts::TAU * rate * time;
        real += phase.cos();
        imaginary += phase.sin();
    }
    real.hypot(imaginary) / times.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_signals::{sine, Noise, RATE};

    /// Add to `signal` a ping at `frequency` Hz of peak `amplitude` from
    /// `start` s, falling 20 dB in `ring` s, with a 3 ms raised-cosine
    /// attack, until the signal ends.
    fn add_ping(signal: &mut [f32], frequency: f64, amplitude: f64, start: f64, ring: f64) {
        let rate = RATE as f64;
        let attack = 0.003;
        let first = (start * rate).round() as usize;
        for (index, sample) in signal.iter_mut().enumerate().skip(first) {
            let since = (index - first) as f64 / rate;
            let envelope = if since < attack {
                0.5 - 0.5 * (std::f64::consts::PI * since / attack).cos()
            } else {
                1.0
            };
            let decay = 10f64.powf(-since / ring);
            *sample +=
                (amplitude * envelope * decay * (std::f64::consts::TAU * frequency * since).sin())
                    as f32;
        }
    }

    fn mix(parts: &[Vec<f32>]) -> Vec<f32> {
        let mut sum = vec![0.0f32; parts[0].len()];
        for part in parts {
            for (total, sample) in sum.iter_mut().zip(part) {
                *total += sample;
            }
        }
        sum
    }

    /// A uniform number in [0, 1) from the seeded noise: the angle of two
    /// independent Gaussians is uniform.
    fn uniform(noise: &mut Noise) -> f64 {
        let angle = noise.gaussian().atan2(noise.gaussian());
        (angle + std::f64::consts::PI) / std::f64::consts::TAU
    }

    /// A pad of 220 and 330 Hz (0.2 each) for 14 s and pings at 587.33 Hz
    /// (0.02, 20 dB under each pad tone, ringing 20 dB in 1.0 s) at 2.0, 5.0
    /// and 9.5 s: three strikes there, at 587 Hz, ringing 1.0 s, far over
    /// the pad's leakage at 587 Hz. The gaps are 3.0 and 4.5 s, and the
    /// median of two values is their mean (the interpolated quantile):
    /// 3.75 s. Three strikes are no beat.
    #[test]
    fn three_pings_under_a_pad() {
        let mut signal = mix(&[sine(220.0, 0.2, 14.0), sine(330.0, 0.2, 14.0)]);
        for start in [2.0, 5.0, 9.5] {
            add_ping(&mut signal, 587.33, 0.02, start, 1.0);
        }
        let found = strikes(&signal, RATE);
        assert_eq!(found.count, 3, "{found:#?}");
        for (strike, start) in found.strikes.iter().zip([2.0, 5.0, 9.5]) {
            assert!((strike.time_seconds - start).abs() <= 0.03, "{strike:?}");
            assert!((strike.frequency_hertz - 587.33).abs() <= 2.0, "{strike:?}");
            let ring = strike.ring_seconds.expect("a ring");
            assert!((ring - 1.0).abs() <= 0.15, "{strike:?}");
            assert!(strike.prominence_decibels > 20.0, "{strike:?}");
        }
        let gap = found.gap_seconds.expect("two gaps");
        assert!((gap.median - 3.75).abs() <= 0.03, "{gap:?}");
        assert!(found.beat.is_none());
    }

    /// 440 and 441.5 Hz at equal amplitude beat at 1.5 Hz with deep nulls,
    /// but every recovery returns to the level of the beat 0.67 s before,
    /// inside the history: nothing struck.
    #[test]
    fn a_beating_pair_strikes_nothing() {
        let signal = mix(&[sine(440.0, 0.1, 20.0), sine(441.5, 0.1, 20.0)]);
        let found = strikes(&signal, RATE);
        assert_eq!(found.count, 0, "{found:#?}");
    }

    /// A note fading in is not struck: five voices ±27 cents around 587 Hz
    /// begin at 2 s from silence and rise over 1 s (a raised cosine), then
    /// hold. Its first quarter second rises 17 dB and the voices' beating
    /// gives it local peaks, but each is overtaken by more than 6 dB within
    /// half a second.
    #[test]
    fn a_note_fading_in_strikes_nothing() {
        let mut noise = Noise::new(8);
        let rate = RATE as f64;
        let voices: Vec<(f64, f64)> = [-27.0, -13.5, 0.0, 13.5, 27.0]
            .iter()
            .map(|cents: &f64| {
                let frequency = 587.33 * 2f64.powf(cents / 1200.0);
                (frequency, std::f64::consts::TAU * uniform(&mut noise))
            })
            .collect();
        let signal: Vec<f32> = (0..8 * RATE as usize)
            .map(|index| {
                let time = index as f64 / rate;
                let since = time - 2.0;
                let gain = if since < 0.0 {
                    0.0
                } else if since < 1.0 {
                    0.5 - 0.5 * (std::f64::consts::PI * since).cos()
                } else {
                    1.0
                };
                voices
                    .iter()
                    .map(|(frequency, phase)| {
                        0.05 * gain * (std::f64::consts::TAU * frequency * time + phase).sin()
                    })
                    .sum::<f64>() as f32
            })
            .collect();
        let found = strikes(&signal, RATE);
        assert_eq!(found.count, 0, "{found:#?}");
    }

    /// Five voices ±27 cents around 300 Hz (a 9.4 Hz spread) shimmer with a
    /// pattern that repeats about every 0.43 s and drifts only over tens of
    /// seconds, so no peak stands 8 dB over the second before.
    #[test]
    fn a_shimmering_chorus_strikes_nothing() {
        let mut noise = Noise::new(5);
        let rate = RATE as f64;
        let length = 20 * RATE as usize;
        let voices: Vec<(f64, f64)> = [-27.0, -13.5, 0.0, 13.5, 27.0]
            .iter()
            .map(|cents: &f64| {
                let frequency = 300.0 * 2f64.powf(cents / 1200.0);
                (frequency, std::f64::consts::TAU * uniform(&mut noise))
            })
            .collect();
        let signal: Vec<f32> = (0..length)
            .map(|index| {
                let time = index as f64 / rate;
                voices
                    .iter()
                    .map(|(frequency, phase)| {
                        0.05 * (std::f64::consts::TAU * frequency * time + phase).sin()
                    })
                    .sum::<f64>() as f32
            })
            .collect();
        let found = strikes(&signal, RATE);
        assert_eq!(found.count, 0, "{found:#?}");
    }

    /// A 500 Hz tone swelling in over 3 s and out over 3 s (raised cosine),
    /// three times: its only peaks are the swells' tops, where 0.15 s
    /// before the level is 0.05 dB lower. Nothing struck.
    #[test]
    fn slow_swells_strike_nothing() {
        let tone = sine(500.0, 0.2, 18.0);
        let rate = RATE as f64;
        let signal: Vec<f32> = tone
            .iter()
            .enumerate()
            .map(|(index, sample)| {
                let phase = (index as f64 / rate) % 6.0;
                let envelope = 0.5 - 0.5 * (std::f64::consts::PI * phase / 3.0).cos();
                sample * envelope as f32
            })
            .collect();
        let found = strikes(&signal, RATE);
        assert_eq!(found.count, 0, "{found:#?}");
    }

    /// A bell of 500 Hz (0.1) and 1380 Hz (9 dB lower) struck together at
    /// 3.0 s over silence, both ringing 1.5 s: one strike at 500 Hz whose
    /// only partial is 1380 Hz at −9 dB. (Over true silence anything rises
    /// out of −200 dB, and the 3 ms attack's own spectrum, its first side
    /// lobe about 620 Hz above a tone and 71 dB under it, would be listed
    /// too; partials more than 40 dB under are left out.)
    #[test]
    fn a_bell_is_one_strike_with_its_partial() {
        let mut signal = vec![0.0f32; 6 * RATE as usize];
        add_ping(&mut signal, 500.0, 0.1, 3.0, 1.5);
        add_ping(&mut signal, 1380.0, 0.1 * 10f64.powf(-9.0 / 20.0), 3.0, 1.5);
        let found = strikes(&signal, RATE);
        assert_eq!(found.count, 1, "{found:#?}");
        let bell = &found.strikes[0];
        assert!((bell.time_seconds - 3.0).abs() <= 0.03, "{bell:?}");
        assert!((bell.frequency_hertz - 500.0).abs() <= 2.0, "{bell:?}");
        assert_eq!(bell.partials.len(), 1, "{bell:?}");
        let partial = bell.partials[0];
        assert!((partial.frequency_hertz - 1380.0).abs() <= 5.0, "{bell:?}");
        assert!((partial.relative_decibels + 9.0).abs() <= 1.5, "{bell:?}");
    }

    /// 24 pings `gaps` apart from 1 s, cycling through four notes so the
    /// same note returns no sooner than 1.6 s (after its history), each
    /// ringing 0.3 s over a quiet pad.
    fn ping_train(gaps: &[f64]) -> Vec<f32> {
        let notes = [523.25, 659.26, 783.99, 987.77];
        let mut starts = vec![1.0];
        for gap in gaps {
            starts.push(starts.last().expect("one") + gap);
        }
        let seconds = starts.last().expect("one") + 2.0;
        let mut signal = sine(220.0, 0.05, seconds);
        for (index, start) in starts.iter().enumerate() {
            add_ping(&mut signal, notes[index % notes.len()], 0.05, *start, 0.3);
        }
        signal
    }

    /// 24 pings 0.5 s apart keep a beat of 0.5 s: their phases at 2 Hz all
    /// agree (coherence 1 at the exact rate; at most 1/(8T) Hz off on the
    /// grid it is still sinc(π·Δf·11.5 s) ≥ 0.98), and the slower rates
    /// (1 Hz, 2/3 Hz) cancel.
    #[test]
    fn a_regular_train_keeps_a_beat() {
        let found = strikes(&ping_train(&[0.5; 23]), RATE);
        assert_eq!(found.count, 24, "{found:#?}");
        let beat = found.beat.expect("a beat");
        assert!((beat.period_seconds - 0.5).abs() <= 0.01, "{beat:?}");
        assert!(beat.coherence > 0.95, "{beat:?}");
    }

    /// The same 24 pings at seeded random gaps of 0.4 to 1.7 s keep no
    /// beat.
    #[test]
    fn an_irregular_train_keeps_none() {
        let mut noise = Noise::new(9);
        let gaps: Vec<f64> = (0..23).map(|_| 0.4 + 1.3 * uniform(&mut noise)).collect();
        let found = strikes(&ping_train(&gaps), RATE);
        assert_eq!(found.count, 24, "{found:#?}");
        assert!(found.beat.is_none(), "{:?}", found.beat);
    }

    /// White noise: a bin over 8 dB above the largest of the ~260 levels
    /// around it in the second before is about 21 times its mean power,
    /// e^−21 likely. At most one strike in 30 s.
    #[test]
    fn white_noise_strikes_at_most_once() {
        let signal = Noise::new(3).white(0.1, 30.0);
        let found = strikes(&signal, RATE);
        assert!(found.count <= 1, "{found:#?}");
    }

    /// Noise that swells is not struck: over a bed of white noise (rms
    /// 0.01), three swooshes of white noise 12 dB over it (rms 0.04), each
    /// rising over 1 s and falling over 2 s. Bin after bin rises 8 dB over
    /// its last second, but so do the bins around it: none rises 8 dB more
    /// than its neighbours.
    #[test]
    fn swelling_noise_strikes_nothing() {
        let mut noise = Noise::new(11);
        let mut signal = noise.white(0.01, 16.0);
        let swoosh = noise.white(0.04, 16.0);
        for (index, (sample, loud)) in signal.iter_mut().zip(&swoosh).enumerate() {
            let time = index as f64 / RATE as f64;
            let gain: f64 = [2.0, 7.0, 12.0]
                .iter()
                .map(|start| {
                    let since = time - start;
                    if (0.0..1.0).contains(&since) {
                        0.5 - 0.5 * (std::f64::consts::PI * since).cos()
                    } else if (1.0..3.0).contains(&since) {
                        0.5 + 0.5 * (std::f64::consts::PI * (since - 1.0) / 2.0).cos()
                    } else {
                        0.0
                    }
                })
                .sum();
            *sample += (gain * *loud as f64) as f32;
        }
        let found = strikes(&signal, RATE);
        assert_eq!(found.count, 0, "{found:#?}");
    }

    /// A decay of 2 dB per 0.01 s frame falls 20 dB in 0.1 s; followed
    /// until 30 dB under the peak, fifteen frames. The same decay over a bed
    /// 10 dB under the peak keeps four frames (the fifth, −8 dB, is within
    /// 3 dB of the bed): too few. A decay of 1 dB per frame that jumps 5 dB
    /// up after 10 frames is fitted over those 10 alone, 0.2 s. A level
    /// falling 0.05 dB per frame drops 4.95 dB over 100 frames, under the
    /// 6 dB needed: no ring.
    #[test]
    fn ring_fit_of_a_line() {
        let decay: Vec<f64> = (0..40).map(|index| -2.0 * index as f64).collect();
        let ring = ring_seconds(&decay, -200.0, 0.01).expect("a ring");
        assert!((ring - 0.1).abs() < 1e-9, "{ring}");
        assert_eq!(ring_seconds(&decay, -10.0, 0.01), None);

        let mut turning: Vec<f64> = (0..10).map(|index| -(index as f64)).collect();
        turning.extend([-4.0; 10]);
        let ring = ring_seconds(&turning, -200.0, 0.01).expect("a ring");
        assert!((ring - 0.2).abs() < 1e-9, "{ring}");

        let flat: Vec<f64> = (0..100).map(|index| -0.05 * index as f64).collect();
        assert_eq!(ring_seconds(&flat, -200.0, 0.01), None);
    }

    /// Times every 0.25 s cohere fully at 4 Hz and cancel at 2 Hz (phases
    /// alternate 0 and π); half the times shifted by an eighth of a cycle at
    /// 4 Hz give |1 + e^{iπ/4}|/2 = cos(π/8).
    #[test]
    fn coherence_of_hand_made_times() {
        let times: Vec<f64> = (0..16).map(|index| index as f64 * 0.25).collect();
        assert!((coherence(&times, 4.0) - 1.0).abs() < 1e-12);
        assert!(coherence(&times, 2.0) < 1e-12);
        let shifted: Vec<f64> = times
            .iter()
            .enumerate()
            .map(|(index, time)| time + if index % 2 == 1 { 1.0 / 32.0 } else { 0.0 })
            .collect();
        let expected = (std::f64::consts::PI / 8.0).cos();
        assert!((coherence(&shifted, 4.0) - expected).abs() < 1e-12);
    }

    /// Times every 0.8 s over 20 s cohere at 1.25 Hz and its multiples; the
    /// beat reported is the slowest, 0.8 s. Seven times are too few. Two
    /// strikes a second at random have no beat.
    #[test]
    fn rayleigh_beat_of_hand_made_times() {
        let times: Vec<f64> = (0..24).map(|index| 0.5 + index as f64 * 0.8).collect();
        let found = beat(&times, 20.0).expect("a beat");
        assert!((found.period_seconds - 0.8).abs() < 0.01, "{found:?}");
        assert!(found.coherence > 0.95, "{found:?}");
        assert!(beat(&times[..7], 20.0).is_none());

        let mut noise = Noise::new(4);
        let random: Vec<f64> = (0..40).map(|_| 20.0 * uniform(&mut noise)).collect();
        assert!(beat(&random, 20.0).is_none());
    }

    /// One stray among fifteen does not double the beat: fourteen strikes on
    /// a grid of 0.857 s and one 0.45 of a beat off it. At the grid's rate
    /// the coherence is |14 + e^(2πi·0.45)|/15 = 0.871; at twice the rate
    /// the stray is 0.9 of a beat off, |14 + e^(2πi·0.9)|/15 = 0.988. The
    /// grid is reported.
    #[test]
    fn one_stray_strike_does_not_double_the_beat() {
        let beats = [13, 16, 21, 25, 44, 46, 48, 75, 82, 105, 112, 116, 134, 138];
        let mut times: Vec<f64> = beats.iter().map(|beat| *beat as f64 * 0.857).collect();
        times.push(1.45 * 0.857);
        let found = beat(&times, 120.0).expect("a beat");
        assert!((found.period_seconds - 0.857).abs() < 0.005, "{found:?}");
        assert!((found.coherence - 0.871).abs() < 0.01, "{found:?}");
    }
}
