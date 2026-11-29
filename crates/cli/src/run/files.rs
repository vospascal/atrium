//! What a run writes: the render's file names, and what is said of it.

use std::path::{Path, PathBuf};

use atrium::audio::wav::SampleFormat;
use atrium::offline::{write_files, Provenance, RenderSettings, Rendered};

/// `target/renders/<scene>-<output>-seed<seed>`, with the start, the probe
/// and the turn when they are not the defaults, so different renders of one
/// scene do not overwrite each other.
pub(super) fn default_output(
    scene: &str,
    output_name: &str,
    seed: u64,
    settings: &RenderSettings,
    probe_text: Option<&str>,
    normalised: bool,
) -> PathBuf {
    let stem = Path::new(scene)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "scene".to_owned());
    let mut name = format!("{stem}-{output_name}-seed{seed}");
    if settings.start > 0.0 {
        name += &format!("-from{}s", settings.start);
    }
    if let Some(probe) = probe_text {
        name += &format!("-{}", probe.replace([',', '='], "-"));
    }
    if settings.turn_degrees_per_second != 0.0 {
        name += &format!("-turn{}", settings.turn_degrees_per_second);
    }
    if normalised {
        name += "-normalised";
    }
    Path::new("target/renders").join(format!("{name}.wav"))
}

/// Write the render and say so on the standard error, with each channel's
/// level.
pub(super) fn write_and_report(
    rendered: &Rendered,
    provenance: &Provenance,
    wav: &Path,
    format: SampleFormat,
    normalised: bool,
) -> std::io::Result<()> {
    let written = write_files(rendered, provenance, wav, format)?;
    eprintln!("Wrote {}", written.wav.display());
    eprintln!("      {}", written.sidecar.display());
    if format == SampleFormat::Pcm16 {
        eprintln!("{} samples clipped", written.clipped);
    }
    if normalised {
        eprintln!(
            "Normalised: raised {:+.1} dB; the engine's level is the file's minus that",
            rendered.gain_decibels()
        );
    }
    let decibels = |level: f64| {
        if level > 0.0 {
            format!("{:7.1} dBFS", 20.0 * level.log10())
        } else {
            "silent".to_owned()
        }
    };
    for (name, statistics) in rendered.channel_names().iter().zip(rendered.statistics()) {
        eprintln!(
            "  {name:>3}  peak {}  rms {}",
            decibels(statistics.peak as f64),
            decibels(statistics.rms)
        );
    }
    Ok(())
}
