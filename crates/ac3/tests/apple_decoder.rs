//! The independent check: Apple's own AC-3 decoder (`afconvert`, macOS)
//! decodes what we encode, and a tone put in each channel comes out in that
//! channel, at its level, with little else. Skipped where there is no
//! `afconvert`.

use std::path::{Path, PathBuf};
use std::process::Command;

use atrium_ac3::{Encoder, Layout, FRAME_SAMPLES, SAMPLE_RATE};

const SECONDS: usize = 3;
const AMPLITUDE: f64 = 0.5;

fn encode(layout: Layout, bit_rate: u32, tones: &[f64], path: &Path) {
    let width = tones.len();
    let mut encoder = Encoder::new(layout, bit_rate).unwrap();
    let mut bytes = Vec::new();
    for frame in 0..SECONDS * SAMPLE_RATE as usize / FRAME_SAMPLES {
        let samples: Vec<f32> = (0..FRAME_SAMPLES * width)
            .map(|index| {
                let time = (frame * FRAME_SAMPLES + index / width) as f64 / f64::from(SAMPLE_RATE);
                (AMPLITUDE * (std::f64::consts::TAU * tones[index % width] * time).sin()) as f32
            })
            .collect();
        bytes.extend(encoder.encode(&samples));
    }
    std::fs::write(path, bytes).unwrap();
}

/// The decoded file's channels, as floats.
fn read_wav(path: &Path) -> Vec<Vec<f64>> {
    let bytes = std::fs::read(path).unwrap();
    let mut at = 12;
    let (mut channels, mut data) = (0usize, None);
    while at + 8 <= bytes.len() {
        let length = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        match &bytes[at..at + 4] {
            b"fmt " => channels = usize::from(u16::from_le_bytes([bytes[at + 10], bytes[at + 11]])),
            b"data" => data = Some(&bytes[at + 8..(at + 8 + length).min(bytes.len())]),
            _ => {}
        }
        at += 8 + length + length % 2;
    }
    let data = data.expect("a data chunk");
    let mut out = vec![Vec::new(); channels];
    for (index, sample) in data.chunks_exact(4).enumerate() {
        out[index % channels].push(f64::from(f32::from_le_bytes(sample.try_into().unwrap())));
    }
    out
}

/// The amplitude of `frequency` in `samples`, and what is left once the
/// best-fitting sine at it is taken away, in dB below it.
fn tone_and_rest(samples: &[f64], frequency: f64) -> (f64, f64) {
    let omega = std::f64::consts::TAU * frequency / f64::from(SAMPLE_RATE);
    let (mut sine, mut cosine) = (0.0, 0.0);
    for (index, sample) in samples.iter().enumerate() {
        sine += sample * (omega * index as f64).sin();
        cosine += sample * (omega * index as f64).cos();
    }
    let count = samples.len() as f64;
    let (sine, cosine) = (2.0 * sine / count, 2.0 * cosine / count);
    let rest: f64 = samples
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let fitted =
                sine * (omega * index as f64).sin() + cosine * (omega * index as f64).cos();
            (sample - fitted).powi(2)
        })
        .sum::<f64>()
        / count;
    let amplitude = sine.hypot(cosine);
    (
        amplitude,
        10.0 * ((amplitude * amplitude / 2.0) / rest.max(1e-30)).log10(),
    )
}

/// Encode `layout`'s tones at `bit_rate` and decode them with `afconvert`:
/// the decoded channels in the decoder's order, or `None` without it.
fn decode(layout: Layout, bit_rate: u32, tones: &[f64]) -> Option<Vec<Vec<f64>>> {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let tones_name: Vec<String> = tones.iter().map(|tone| tone.to_string()).collect();
    let name = format!(
        "{}-{bit_rate}-{}",
        layout.to_string().replace('/', "-"),
        tones_name.join("-")
    );
    let (encoded, decoded) = (
        directory.join(format!("{name}.ac3")),
        directory.join(format!("{name}.wav")),
    );
    encode(layout, bit_rate, tones, &encoded);
    let status = Command::new("afconvert")
        .args(["-f", "WAVE", "-d", "LEF32"])
        .arg(&encoded)
        .arg(&decoded)
        .status();
    match status {
        Ok(status) => assert!(status.success(), "afconvert refused {}", encoded.display()),
        Err(_) => {
            eprintln!("no afconvert here; skipped");
            return None;
        }
    }
    Some(
        read_wav(&decoded)
            .into_iter()
            .map(|channel| channel[4096..].to_vec())
            .collect(),
    )
}

/// Each output channel holds its input's tone at `level` times its
/// amplitude, at least `clean` dB above everything else, and no other tone.
fn assert_tones(channels: &[Vec<f64>], tones: &[f64], expected: &[(usize, f64)], clean: f64) {
    assert_eq!(channels.len(), expected.len());
    for (output, &(input, level)) in expected.iter().enumerate() {
        let (amplitude, rest) = tone_and_rest(&channels[output], tones[input]);
        assert!(
            (amplitude - AMPLITUDE * level).abs() < 0.005,
            "out {output}: {amplitude}"
        );
        assert!(
            rest > clean,
            "out {output}: only {rest:.1} dB above the rest"
        );
        for (other, &frequency) in tones.iter().enumerate() {
            if other != input {
                let (leak, _) = tone_and_rest(&channels[output], frequency);
                assert!(
                    leak < 0.001,
                    "out {output}: {frequency} Hz leaks in at {leak}"
                );
            }
        }
    }
}

/// Apple's decoder puts 5.1 out in AC-3's order: L C R Ls Rs LFE.
#[test]
fn five_one_comes_out_channel_for_channel() {
    let tones = [440.0, 660.0, 550.0, 60.0, 990.0, 1210.0];
    let Some(channels) = decode(Layout::FIVE_ONE, 448, &tones) else {
        return;
    };
    let expected = [(0, 1.0), (2, 1.0), (1, 1.0), (4, 1.0), (5, 1.0), (3, 1.0)];
    assert_tones(&channels, &tones, &expected, 60.0);
}

#[test]
fn stereo_comes_out_channel_for_channel() {
    let tones = [440.0, 660.0];
    let Some(channels) = decode(Layout::STEREO, 192, &tones) else {
        return;
    };
    assert_tones(&channels, &tones, &[(0, 1.0), (1, 1.0)], 60.0);
}

/// The same tone in both channels is rematrixed into the sum and comes
/// back in both.
#[test]
fn two_channel_mono_comes_back_in_both() {
    let tones = [440.0, 440.0];
    let Some(channels) = decode(Layout::STEREO, 192, &tones) else {
        return;
    };
    for channel in &channels {
        let (amplitude, rest) = tone_and_rest(channel, 440.0);
        assert!(
            (amplitude - AMPLITUDE).abs() < 0.005 && rest > 60.0,
            "{amplitude} {rest}"
        );
    }
}

/// Apple's decoder will not give 2/2 out discretely: whatever layout is
/// asked for, it writes a Pro Logic stereo downmix (fronts at 1/(2+√2),
/// both surrounds at 0.707 of that, the LFE left out) into outputs 0 and 2.
/// The ratios show each channel was decoded at its own level.
#[test]
fn four_one_decodes_into_apples_downmix() {
    let tones = [440.0, 660.0, 60.0, 990.0, 1210.0];
    let Some(channels) = decode(Layout::FOUR_ONE, 384, &tones) else {
        return;
    };
    let front = 1.0 / (2.0 + 2f64.sqrt());
    for (output, own) in [(0, 440.0), (2, 660.0)] {
        for (frequency, level) in [
            (own, front),
            (990.0, front * 0.707),
            (1210.0, front * 0.707),
            (60.0, 0.0),
        ] {
            let (amplitude, _) = tone_and_rest(&channels[output], frequency);
            assert!(
                (amplitude - AMPLITUDE * level).abs() < 0.003,
                "out {output}, {frequency} Hz: {amplitude}"
            );
        }
    }
}

/// Every layout Apple's decoder puts out whole comes out channel for
/// channel, in AC-3's order (L, C, R, the surrounds, the LFE last). The
/// rest (1.1, 3.1, 2/1, 2/1.1, 4.1, 3/1.1) Apple downmixes as it chooses;
/// FFmpeg, as a yardstick only, decodes those channel for channel too
/// (checked by hand, 2026-12-05).
#[test]
fn whole_layouts_come_out_channel_for_channel() {
    for name in ["1.0", "2.0", "2.1", "3.0", "4.0", "3/1", "5.0", "5.1"] {
        let layout: Layout = name.parse().unwrap();
        // A tone each, the LFE's low enough for its band.
        let order = ac3_order(layout);
        let mut tones = [440.0, 660.0, 550.0, 990.0, 1210.0, 770.0][..layout.channels()].to_vec();
        if layout.lfe {
            tones[*order.last().unwrap()] = 60.0;
        }
        let tones = &tones[..];
        let bit_rate = [96, 192, 256, 320, 384, 448][layout.channels() - 1];
        let Some(channels) = decode(layout, bit_rate, tones) else {
            return;
        };
        let expected: Vec<(usize, f64)> = order.into_iter().map(|input| (input, 1.0)).collect();
        assert_tones(&channels, tones, &expected, 50.0);
    }
}

/// The input channel of each output, in AC-3's order: L, C, R, the
/// surrounds, then the LFE. Inputs come L, R, C, LFE, surrounds.
fn ac3_order(layout: Layout) -> Vec<usize> {
    use atrium_ac3::{Front, Surround};
    let pair = layout.front != Front::Centre;
    let centre = layout.front != Front::Pair;
    let mut next = 0;
    let mut take = |present: bool| {
        present.then(|| {
            next += 1;
            next - 1
        })
    };
    let (left, right, centre, lfe) = (take(pair), take(pair), take(centre), take(layout.lfe));
    let surrounds = match layout.surround {
        Surround::None => 0,
        Surround::Single => 1,
        Surround::Pair => 2,
    };
    let surrounds: Vec<usize> = (0..surrounds).filter_map(|_| take(true)).collect();
    [left, centre, right]
        .into_iter()
        .flatten()
        .chain(surrounds)
        .chain(lfe)
        .collect()
}
