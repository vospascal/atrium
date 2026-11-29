//! The files `--compare` writes to listen to: each file split into parts,
//! the reference and each file alternating, and each file filtered to the
//! reference's colour.

use std::io::Write;
use std::path::Path;
use std::time::Instant;

use atrium::audio::decode::decode_channels;
use atrium::audio::wav::{write_wav, SampleFormat};
use atrium_analysis::{
    analyse, compare, match_colour, parts_summary, split, BandGain, Compared, Comparison, PartName,
    Report, Signal, SplitSettings,
};
use serde_json::Value;

use super::arguments::Arguments;
use super::{stem, write, Audio, Loaded};

/// The parts compared part by part: tones, transients and noise. The
/// registers (low, middle, high) are written for listening only.
const COMPARED_PARTS: [PartName; 3] = [PartName::Tones, PartName::Transients, PartName::Noise];

/// A/B files alternate every this many seconds...
const AB_SEGMENT_SECONDS: f64 = 10.0;
/// ...joined by equal-power cross-fades this long, centred on each switch.
const AB_CROSSFADE_SECONDS: f64 = 0.05;

/// The files to listen to: `--parts`, `--ab`, `--match-colour`. Returns the
/// parts' summary when the parts were compared.
pub(super) fn listen(
    arguments: &Arguments,
    loaded: &[Loaded],
    audio: &[&Audio],
    whole: &Comparison,
    output: &Path,
    out: &mut dyn Write,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let directory = &arguments.listening_directory;
    let (reference, others) = audio.split_first().expect("two or more files");
    if arguments.ab {
        for other in others {
            let (first, second) = (&reference.decoded, &other.decoded);
            if first.sample_rate != second.sample_rate || first.channels != second.channels {
                return Err(format!(
                    "--ab alternates files of one sample rate and channel count: {} is {} Hz, {} ch; {} is {} Hz, {} ch",
                    reference.name(),
                    first.sample_rate,
                    first.channels,
                    other.name(),
                    second.sample_rate,
                    second.channels
                )
                .into());
            }
        }
    }
    let stems: Vec<String> = audio.iter().map(|file| stem(&file.path)).collect();
    if arguments.parts {
        for (index, name) in stems.iter().enumerate() {
            if stems[..index].contains(name) {
                return Err(format!(
                    "--parts: two files are named {name}; their parts would land in one folder"
                )
                .into());
            }
        }
    }

    let mut parts_text = None;
    if arguments.parts {
        writeln!(out)?;
        // One file at a time: its parts written, the three compared ones
        // analysed, all of them dropped before the next file is split.
        let mut part_reports: Vec<Vec<Report>> = Vec::with_capacity(audio.len());
        for (file, file_stem) in audio.iter().zip(&stems) {
            part_reports.push(write_and_analyse_parts(
                file,
                &directory.join(file_stem),
                out,
            )?);
        }
        let started = Instant::now();
        let compared_parts: Vec<(PartName, Comparison)> = COMPARED_PARTS
            .iter()
            .enumerate()
            .map(|(part_index, name)| {
                let compared: Vec<Compared> = loaded
                    .iter()
                    .zip(&part_reports)
                    .map(|(file, reports)| Compared {
                        name: file.name.clone(),
                        heading: format!("{} of {}", name.file_stem(), file.heading),
                        report: &reports[part_index],
                        halves: None,
                        timeline: file.timeline.clone(),
                        signal: None,
                    })
                    .collect();
                let (first, rest) = compared.split_first().expect("two or more files");
                (*name, compare(first, rest))
            })
            .collect();
        let text = parts_summary(whole, &compared_parts);
        write!(out, "\n{text}")?;
        let parts_json = output.with_file_name(format!("{}-parts.json", stem(output)));
        let document: serde_json::Map<String, Value> = compared_parts
            .iter()
            .map(|(name, comparison)| {
                Ok((
                    name.file_stem().to_owned(),
                    serde_json::to_value(comparison)?,
                ))
            })
            .collect::<Result<_, serde_json::Error>>()?;
        write(
            &parts_json,
            (serde_json::to_string_pretty(&Value::Object(document))? + "\n").as_bytes(),
        )?;
        writeln!(
            out,
            "{:<12}{} (parts compared in {:.2} s)",
            "wrote",
            parts_json.display(),
            started.elapsed().as_secs_f64()
        )?;
        parts_text = Some(text);
    }

    for (other, other_stem) in others.iter().zip(&stems[1..]) {
        let pair_directory = directory.join(format!("{}-against-{other_stem}", stems[0]));
        if arguments.ab {
            writeln!(out)?;
            let started = Instant::now();
            let path = pair_directory.join("whole-ab.wav");
            let channels = reference.decoded.channels;
            let rate = reference.decoded.sample_rate;
            write_audio(
                &path,
                &alternate(
                    reference.cut().interleaved,
                    other.cut().interleaved,
                    channels,
                    rate,
                ),
                channels,
                rate,
            )?;
            writeln!(
                out,
                "{:<12}{} ({:.2} s)",
                "a/b",
                path.display(),
                started.elapsed().as_secs_f64()
            )?;
            if arguments.parts {
                let started = Instant::now();
                for name in PartName::ALL {
                    let part_file = |file_stem: &str| {
                        directory
                            .join(file_stem)
                            .join(format!("{}.wav", name.file_stem()))
                    };
                    let first = decode_channels(&part_file(&stems[0]))?;
                    let second = decode_channels(&part_file(other_stem))?;
                    let path = pair_directory.join(format!("{}-ab.wav", name.file_stem()));
                    write_audio(
                        &path,
                        &alternate(&first.interleaved, &second.interleaved, channels, rate),
                        channels,
                        rate,
                    )?;
                    writeln!(out, "{:<12}{}", "", path.display())?;
                }
                writeln!(
                    out,
                    "{:<12}{} parts alternated in {:.2} s",
                    "",
                    PartName::ALL.len(),
                    started.elapsed().as_secs_f64()
                )?;
            }
        }
        if arguments.match_colour {
            writeln!(out)?;
            let started = Instant::now();
            let coloured = match_colour(&reference.cut(), &other.cut());
            let path = directory.join(format!("{other_stem}-coloured-like-{}.wav", stems[0]));
            write_audio(
                &path,
                &coloured.interleaved,
                other.decoded.channels,
                other.decoded.sample_rate,
            )?;
            copy_sidecar(other, &path)?;
            write!(
                out,
                "{}",
                gains_table(&other.name(), &reference.name(), &coloured.gains)
            )?;
            writeln!(
                out,
                "{:<12}{} ({:.2} s)",
                "coloured",
                path.display(),
                started.elapsed().as_secs_f64()
            )?;
            if arguments.ab {
                let started = Instant::now();
                let path = pair_directory.join("coloured-ab.wav");
                let channels = reference.decoded.channels;
                let rate = reference.decoded.sample_rate;
                write_audio(
                    &path,
                    &alternate(
                        reference.cut().interleaved,
                        &coloured.interleaved,
                        channels,
                        rate,
                    ),
                    channels,
                    rate,
                )?;
                writeln!(
                    out,
                    "{:<12}{} ({:.2} s)",
                    "a/b",
                    path.display(),
                    started.elapsed().as_secs_f64()
                )?;
            }
        }
    }
    Ok(parts_text)
}

/// `file` split into its parts, each written to `folder` as
/// `<part>.wav` with the file's sidecar beside it; the compared parts
/// (`COMPARED_PARTS`, in that order) analysed at the file's calibration.
fn write_and_analyse_parts(
    file: &Audio,
    folder: &Path,
    out: &mut dyn Write,
) -> Result<Vec<Report>, Box<dyn std::error::Error>> {
    let signal = file.cut();
    let started = Instant::now();
    let parts = split(&signal, &SplitSettings::default());
    writeln!(
        out,
        "{:<12}{} in {:.2} s",
        "split",
        file.name(),
        started.elapsed().as_secs_f64()
    )?;
    let started = Instant::now();
    let mut kept = Vec::with_capacity(COMPARED_PARTS.len());
    for part in parts {
        let path = folder.join(format!("{}.wav", part.name.file_stem()));
        write_audio(
            &path,
            &part.interleaved,
            signal.channels,
            signal.sample_rate,
        )?;
        copy_sidecar(file, &path)?;
        writeln!(out, "{:<12}{}", "", path.display())?;
        // A register is for listening only: dropped once written.
        if COMPARED_PARTS.contains(&part.name) {
            kept.push(part);
        }
    }
    writeln!(
        out,
        "{:<12}{} parts written in {:.2} s",
        "",
        PartName::ALL.len(),
        started.elapsed().as_secs_f64()
    )?;
    let started = Instant::now();
    let settings = file.settings();
    let reports = COMPARED_PARTS
        .iter()
        .map(|name| {
            let index = kept
                .iter()
                .position(|part| part.name == *name)
                .expect("split gives every part");
            let part = kept.swap_remove(index);
            analyse(
                &Signal {
                    interleaved: &part.interleaved,
                    ..signal.clone()
                },
                &settings,
            )
        })
        .collect();
    writeln!(
        out,
        "{:<12}{} parts analysed in {:.2} s",
        "",
        COMPARED_PARTS.len(),
        started.elapsed().as_secs_f64()
    )?;
    Ok(reports)
}

/// The third-octave gains of a colour match, in rows like the summary's
/// colour; a band at the ±30 dB clamp is marked `!`.
fn gains_table(other: &str, reference: &str, gains: &[BandGain]) -> String {
    use std::fmt::Write;
    // The clamp is ±30 dB; a band's mean over a third octave reaches it only
    // where the whole band is clamped.
    let clamped = |gain: &BandGain| gain.gain_db.abs() >= 29.95;
    let mut text = String::new();
    let _ = writeln!(
        text,
        "{:<12}{other} filtered to {reference}'s colour; the gain per third octave (dB):",
        "colour"
    );
    for row in gains.chunks(15) {
        let mut frequencies = format!("{:>12}", "Hz");
        let mut values = format!("{:>12}", "gain dB");
        for gain in row {
            let _ = write!(frequencies, "{:>7.0}", gain.centre_hertz);
            let mark = if clamped(gain) { "!" } else { "" };
            let _ = write!(values, "{:>7}", format!("{:+.1}{mark}", gain.gain_db));
        }
        let _ = writeln!(text, "{frequencies}\n{values}");
    }
    let at_clamp: Vec<String> = gains
        .iter()
        .filter(|gain| clamped(gain))
        .map(|gain| format!("{:.0}", gain.centre_hertz))
        .collect();
    if !at_clamp.is_empty() {
        let _ = writeln!(
            text,
            "{:<12}! at the +-30 dB clamp, the colour not matched there (one file nearly empty): {} Hz",
            "",
            at_clamp.join(", ")
        );
    }
    text
}

/// `reference` and `other` (interleaved, `channels` each) alternating every
/// `AB_SEGMENT_SECONDS`, starting with the reference, each from the same
/// moment as the other (the 10 s of the other that follow are the 10 s
/// that follow in it), joined by equal-power cross-fades of
/// `AB_CROSSFADE_SECONDS` centred on each switch; as long as the shorter.
/// Equal power, cos and sin, keeps the level through a switch for two
/// sounds that are not one waveform, as two pieces are not.
fn alternate(reference: &[f32], other: &[f32], channels: usize, sample_rate: u32) -> Vec<f32> {
    let frames = reference.len().min(other.len()) / channels;
    let segment = ((AB_SEGMENT_SECONDS * sample_rate as f64).round() as usize).max(1);
    let fade = ((AB_CROSSFADE_SECONDS * sample_rate as f64).round() as usize).clamp(1, segment);
    let half_fade = fade / 2;
    // The other's share as an angle: 0 in the reference's segments, π/2 in
    // the other's.
    let angle_of = |segment_index: usize| {
        if segment_index.is_multiple_of(2) {
            0.0
        } else {
            std::f64::consts::FRAC_PI_2
        }
    };
    let mut alternated = Vec::with_capacity(frames * channels);
    for frame in 0..frames {
        let shifted = frame + half_fade;
        let entering = shifted / segment;
        let into = shifted % segment;
        let angle = if entering >= 1 && into < fade {
            // Within the fade into segment `entering`, from the one before.
            let progress = (into as f64 + 0.5) / fade as f64;
            let (from, to) = (angle_of(entering - 1), angle_of(entering));
            from + (to - from) * progress
        } else {
            angle_of(frame / segment)
        };
        let (other_gain, reference_gain) = angle.sin_cos();
        let start = frame * channels;
        for channel in 0..channels {
            alternated.push(
                (reference_gain * reference[start + channel] as f64
                    + other_gain * other[start + channel] as f64) as f32,
            );
        }
    }
    alternated
}

/// Samples as a 32-bit float WAV, the folder made if need be.
fn write_audio(
    path: &Path,
    interleaved: &[f32],
    channels: usize,
    sample_rate: u32,
) -> std::io::Result<()> {
    if let Some(directory) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(directory)?;
    }
    let channels = u16::try_from(channels)
        .map_err(|_| std::io::Error::other("too many channels for a WAV file"))?;
    write_wav(
        path,
        interleaved,
        channels,
        sample_rate,
        SampleFormat::Float32,
    )?;
    Ok(())
}

/// The file's render sidecar beside `wav`, so the file written there is
/// read with the same channel names and calibration. Nothing for a
/// recording, which has none.
fn copy_sidecar(file: &Audio, wav: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(sidecar) = &file.sidecar {
        write(
            &wav.with_extension("json"),
            (serde_json::to_string_pretty(sidecar)? + "\n").as_bytes(),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten seconds of the reference, ten of the other from the same moment,
    /// and so on, as long as the shorter; at each switch an equal-power
    /// cross-fade of 50 ms, the two gains' squares adding to 1 throughout.
    #[test]
    fn a_b_alternates_every_ten_seconds() {
        let rate = 1000;
        let channels = 2;
        // The reference all +1, the other all -1 at frame f: sample = f.
        let reference: Vec<f32> = (0..35 * rate * channels).map(|_| 1.0).collect();
        let other: Vec<f32> = (0..30 * rate * channels).map(|_| -1.0).collect();
        let alternated = alternate(&reference, &other, channels, rate as u32);
        assert_eq!(alternated.len(), other.len());
        let at = |seconds: f64| alternated[(seconds * rate as f64) as usize * channels];
        assert_eq!(at(5.0), 1.0);
        assert_eq!(at(15.0), -1.0);
        assert_eq!(at(25.0), 1.0);
        // Outside the 50 ms around a switch: one file alone.
        assert_eq!(at(9.97), 1.0);
        assert_eq!(at(10.03), -1.0);
        // At the switch, both at about 1/sqrt(2): their sum near 0.
        assert!(at(10.0).abs() < 0.05, "{}", at(10.0));
        // Equal power: with the same signal in both, the level never dips.
        let same: Vec<f32> = vec![1.0; 30 * rate];
        let level: Vec<f32> = alternate(&same, &same, 1, rate as u32);
        assert!(level.iter().all(|sample| (*sample as f64) >= 1.0 - 1e-6));
        let peak = level.iter().fold(0.0f32, |peak, sample| peak.max(*sample));
        assert!((peak as f64 - 2f64.sqrt()).abs() < 0.01, "{peak}");
    }
}
