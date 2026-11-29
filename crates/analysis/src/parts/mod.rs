//! A recording split into parts that can be listened to: its tones, its
//! transients and its noise, and the tones and the noise each in a low, a
//! middle and a high register. Heard against the same parts of another file
//! they answer what a level table cannot: "is the original's hum alone the
//! same as ours?"
//!
//! The method is harmonic–percussive–residual separation as Driedger, Müller
//! and Disch extend it ("Extending harmonic-percussive separation of audio
//! signals", ISMIR 2014, 611–616), itself built on Fitzgerald's median
//! filtering ("Harmonic/percussive separation using median filtering",
//! DAFx-10, 2010): what is steady along time is tonal, what is flat along
//! frequency in one frame is a transient, the rest is residual (§2 their
//! separation factor β, §3.1 the residual, §3.3 two passes: the harmonic part
//! from a long frame, then the percussive part from a short frame of what is
//! left). Here, step by step:
//!
//! 1. **Tones** (`separate.rs`): a short-time transform of Hann frames of
//!    0.68 s (the power of two nearest: 32768 samples at 44.1 and 48 kHz,
//!    bins 1.46 Hz apart at 48 kHz), a quarter frame apart. The *steady
//!    spectrum* is each bin's power, median over the frames within 1.5 s,
//!    then averaged with its two neighbouring bins. A bin is tone as far as
//!    its steady power stands over its *floor*, the 25th percentile of the
//!    steady spectrum within ±25 Hz: no tone up to 4 times (6 dB), all tone
//!    from 8 times (9 dB), a raised cosine in log ratio between. Tones are the
//!    inverse transform of those gains on the frames (weighted overlap-add).
//! 2. **Transients**: on the input minus Tones, frames of 21 ms (1024 samples
//!    at 48 kHz). A bin is transient as far as the frame's median over ±500 Hz
//!    stands over the bin's median over the frames within 0.2 s: none up to 3
//!    times (4.8 dB), all from 6 times (7.8 dB). Driedger's filters are 200 ms
//!    and 500 Hz long.
//! 3. **Noise** is the input minus Tones minus Transients, so the three add up
//!    to the input exactly, to the rounding of f32 (3·10⁻⁸ on a peak of 0.33
//!    in the test).
//! 4. **Registers** (`registers.rs`): Low and High are zero-phase gains on
//!    one Fourier transform of the whole part (the crate's "every filter is a
//!    gain on one transform"), crossing over in cos² in log frequency over a
//!    third of an octave centred on each edge (300 Hz and 2.5 kHz by default);
//!    Middle is the part minus Low minus High, so the three add up to the
//!    part. High's gain never exceeds what Low leaves, so edges set close
//!    together do not give Middle a negative gain.
//!
//! Every channel is split on its own decisions: ears differ, and a sound in
//! one ear keeps its place (a sine in the left ear only leaves the right
//! ear's Tones 61 dB under the left's). Three minutes of stereo at 48 kHz
//! split in 2.0 s in release, the frames shared among threads; the memory is
//! two spectrograms in f32 per channel at once (70 MB each for three
//! minutes) besides the nine parts.
//!
//! ## Decisions that look wrong and are right
//!
//! The numbers for the rejected versions were measured on a prototype of
//! this module with the same test signals while it was designed.
//!
//! - **The tone frame is 0.68 s, not Driedger's 0.19 s.** A chord whose
//!   notes have three voices 14 cents apart (1.35 Hz at E3) and lie a
//!   semitone to a whole step apart fills a 0.34 s frame's bins (2.9 Hz, a
//!   main lobe 12 Hz wide) from 160 to 225 Hz: only 79 % of it read as tones.
//!   At 0.68 s, 98 %. The cost: a tone's start and end are smeared over a
//!   third of a second, and a glide must be slow to stay in one bin's
//!   neighbourhood (5 Hz/s: 99.9 % tone, 20 Hz/s: 98.5 %, 50 Hz/s: 23 %).
//! - **A bin is compared with the floor of the steady spectrum, not the
//!   steady part with the frame's frequency median as Fitzgerald and
//!   Driedger do.** Our hum is white noise band-passed 150–213 Hz, as wide as
//!   that chord. Their frequency median has to be wide to see past the
//!   chord's lines, and is then wide enough to see past the hum, which reads
//!   as tone; a narrow one reads the chord as noise. Both are smooth along
//!   time; what tells them apart at this resolution is that the chord's
//!   steady spectrum has peaks and gaps and the hum's is flat, which the
//!   floor of the steady spectrum sees. Comparing steady with steady also
//!   keeps a swell of noise out: against the frame, its quiet frames stood
//!   under the 1.5 s median and 3.6 % of it read as tone; against the floor
//!   0.1 %.
//! - **The floor is the 25th percentile, not the median.** Around a note of
//!   a close chord its own and its neighbours' lines fill more than half of
//!   ±25 Hz: with the median, semitone clusters at E3 and E4 read 39–64 %
//!   tone; with the 25th percentile 98 %. The cost is noise whose spectrum
//!   falls steeply within 25 Hz of where it is strong: a band with
//!   brick-wall edges reads partly as tone (150–213 Hz: 64 % noise; 20 Hz
//!   wide: none), and so does brown noise under a fourth-order high-pass at
//!   20 Hz (25 % tone; at 40 Hz 8 %; under a second-order one 1 %). The
//!   recipe's noise layers have fourth-order Butterworth skirts, and the hum
//!   reads 98 % noise. Taking the larger of two one-sided floors fixed the
//!   brick-wall edges and halved the E3 cluster (41 %); asking for a dip in
//!   the steady spectrum 6–9 Hz either side of a line broke the glides
//!   (20 Hz/s: 0.2 %). Both were dropped.
//! - **The steady spectrum is averaged over three bins before it is
//!   compared.** Frames overlapping by three quarters give a 1.5 s median
//!   about three independent looks at a bin of noise, so its steady power
//!   still scatters widely: the median of three exponential draws stands
//!   three times over their mean about one time in twenty-five. The average costs a tone under 3 dB of a ratio that is tens of
//!   dB; it took pink noise's share in Tones from 0.5 % to under 0.1 %.
//! - **The gains rise smoothly, and late: 6–9 dB for tones, 4.8–7.8 dB for
//!   transients.** Driedger's masks are binary; a bin of noise flickering
//!   across a binary threshold is heard as warbling, and these parts are for
//!   listening. A gain between 0 and 1 costs power, though: the bin's power
//!   in the two parts is g² + (1 − g)² of the input's. In the first version
//!   (Driedger's frame comparison), gains from 2 to 4 times (his β = 2) cost
//!   the noise of a sine in white noise up to 1.1 dB per third octave; now,
//!   from 4 to 8 times, it loses 0.07 dB.
//! - **Tones first, transients from what is left** (Driedger's order).
//!   Transients first, a strong sine's sidelobes in the 21 ms frames raised
//!   the frequency median of the bins near it, and the noise beside a 440 Hz
//!   sine lost up to 4 dB to Transients.
//! - **The transient frequency median spans 1 kHz, twice Driedger's.** Over
//!   11 bins of 47 Hz its scatter let 1.8 % of pink noise into Transients or
//!   half-way gains; over 23 bins 0.3 %.
//! - **The frames hanging over the file's ends take the decision of the
//!   nearest frame wholly inside it, and the time medians count only those
//!   frames.** The padding is silence: counted, it made the first and last
//!   half-second of a steady sine unsteady (an error only 12 dB under it in
//!   the first quarter second). Now an abruptly starting sine's error is
//!   26 dB under it there and 92 dB from 0.25 s on; the step itself is
//!   broadband and is not a tone. Mirroring the signal into the padding instead was worse: the
//!   mirrored sine beats with the real one in the frames across the end.
//! - **At DC and Nyquist the floor's window shrinks to stay centred.**
//!   Mirrored at DC, the window under a spectrum falling steeply from 0 Hz
//!   (brown noise) reads the falling side twice and the floor too low: 70 %
//!   of brown noise read as tone.
//!
//! ## Known gaps
//!
//! - Noise with a steep spectral edge, as above. Narrow bands of noise
//!   (under about 25 Hz) cannot be told from a cluster of tones in a few
//!   seconds at any frame length.
//! - A tone must hold for about 0.75 s (half the steady median) and glide
//!   under about 20 Hz/s; wide vibrato and quick melodies are not tones.
//! - Transients are what is broadband in 21 ms: a soft attack is not one.

mod framing;
mod registers;
mod separate;
mod smoothing;

#[cfg(test)]
mod tests;

use crate::signal::Signal;

/// Where the registers part: low below `low_edge_hertz`, high above `high_edge_hertz`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitSettings {
    pub low_edge_hertz: f64,
    pub high_edge_hertz: f64,
}

impl Default for SplitSettings {
    /// 300 Hz and 2500 Hz.
    fn default() -> Self {
        Self {
            low_edge_hertz: 300.0,
            high_edge_hertz: 2500.0,
        }
    }
}

/// Which part a [`Part`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PartName {
    Tones,
    Transients,
    Noise,
    TonesLow,
    TonesMiddle,
    TonesHigh,
    NoiseLow,
    NoiseMiddle,
    NoiseHigh,
}

impl PartName {
    /// Every part, in the order [`split`] returns them.
    pub const ALL: [PartName; 9] = [
        PartName::Tones,
        PartName::Transients,
        PartName::Noise,
        PartName::TonesLow,
        PartName::TonesMiddle,
        PartName::TonesHigh,
        PartName::NoiseLow,
        PartName::NoiseMiddle,
        PartName::NoiseHigh,
    ];

    /// The part's name in a file name: "tones", "transients", "noise",
    /// "tones-low", "tones-middle", "tones-high", "noise-low", "noise-middle",
    /// "noise-high".
    pub fn file_stem(self) -> &'static str {
        match self {
            PartName::Tones => "tones",
            PartName::Transients => "transients",
            PartName::Noise => "noise",
            PartName::TonesLow => "tones-low",
            PartName::TonesMiddle => "tones-middle",
            PartName::TonesHigh => "tones-high",
            PartName::NoiseLow => "noise-low",
            PartName::NoiseMiddle => "noise-middle",
            PartName::NoiseHigh => "noise-high",
        }
    }
}

/// One part: the input's channel count and length, interleaved, at the input's level.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: PartName,
    pub interleaved: Vec<f32>,
}

/// Every part of `signal`, in `PartName::ALL` order.
pub fn split(signal: &Signal, settings: &SplitSettings) -> Vec<Part> {
    let channels = signal.channels;
    if channels == 0 {
        return PartName::ALL
            .iter()
            .map(|name| Part {
                name: *name,
                interleaved: Vec::new(),
            })
            .collect();
    }
    let per_channel: Vec<[Vec<f32>; 9]> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..channels)
            .map(|index| {
                scope.spawn(move || {
                    split_channel(&signal.channel(index), signal.sample_rate, settings)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("a channel's split does not panic"))
            .collect()
    });
    let frames = signal.frames();
    PartName::ALL
        .iter()
        .enumerate()
        .map(|(part_index, name)| {
            let mut interleaved = Vec::with_capacity(frames * channels);
            for frame in 0..frames {
                interleaved.extend(per_channel.iter().map(|parts| parts[part_index][frame]));
            }
            Part {
                name: *name,
                interleaved,
            }
        })
        .collect()
}

/// How many threads one channel's passes share their frames among.
fn worker_count() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// One channel's nine parts, in `PartName::ALL` order.
fn split_channel(samples: &[f32], sample_rate: u32, settings: &SplitSettings) -> [Vec<f32>; 9] {
    if samples.is_empty() {
        return Default::default();
    }
    let input: Vec<f64> = samples.iter().map(|sample| *sample as f64).collect();
    let tones = separate::tones(&input, sample_rate);
    let rest: Vec<f64> = input
        .iter()
        .zip(&tones)
        .map(|(whole, tone)| whole - tone)
        .collect();
    let transients = separate::transients(&rest, sample_rate);
    let narrow =
        |values: &[f64]| -> Vec<f32> { values.iter().map(|value| *value as f32).collect() };
    let noise: Vec<f32> = rest
        .iter()
        .zip(&transients)
        .map(|(rest, transient)| (rest - transient) as f32)
        .collect();
    let tones = narrow(&tones);
    let [tones_low, tones_middle, tones_high] = registers::registers(
        &tones,
        sample_rate,
        settings.low_edge_hertz,
        settings.high_edge_hertz,
    );
    let [noise_low, noise_middle, noise_high] = registers::registers(
        &noise,
        sample_rate,
        settings.low_edge_hertz,
        settings.high_edge_hertz,
    );
    [
        tones,
        narrow(&transients),
        noise,
        tones_low,
        tones_middle,
        tones_high,
        noise_low,
        noise_middle,
        noise_high,
    ]
}
