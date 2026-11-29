//! A render on disk: the WAV, and beside it a JSON sidecar with everything
//! needed to make the file again and to read it: the scene and the commit,
//! the seed and every setting, the channels in order, and each channel's
//! level.

use std::path::{Path, PathBuf};

use atrium_core::probe::Probe;
use serde_json::{json, Value};

use super::provenance::Provenance;
use super::rendering::Rendered;
use crate::audio::wav::{write_wav, SampleFormat};

/// What was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub wav: PathBuf,
    /// `<name>.json` beside the WAV.
    pub sidecar: PathBuf,
    /// Samples beyond full scale, clipped in a 16-bit file; 0 in a float one.
    pub clipped: usize,
}

/// What a capture of a live session says of itself, beside what a render's
/// sidecar says of both.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureFacts {
    /// The sound device's name, or the stepped session's stand-in for one.
    pub device: String,
    /// Whether the caller moved time on (`Engine::stepped`), so no device
    /// played.
    pub stepped: bool,
    /// Frames the output tap dropped because nothing read it in time; 0 when
    /// the capture is whole.
    pub dropped_frames: u64,
    /// The master volume at the end of the capture, 0 to 1. The file is the
    /// output as played, so the volume is in it.
    pub master_volume: f32,
}

/// Write `rendered` to `wav` as `format`, and its sidecar beside it.
pub fn write_files(
    rendered: &Rendered,
    provenance: &Provenance,
    wav: &Path,
    format: SampleFormat,
) -> std::io::Result<Written> {
    write(rendered, provenance, wav, format, None)
}

/// Write what a live session's output played, `rendered`, to `wav` as 32-bit
/// float, and its sidecar beside it. The sidecar is a render's, with
/// `"kind": "capture"` and `capture`'s facts.
pub fn write_capture_files(
    rendered: &Rendered,
    provenance: &Provenance,
    capture: &CaptureFacts,
    wav: &Path,
) -> std::io::Result<Written> {
    write(
        rendered,
        provenance,
        wav,
        SampleFormat::Float32,
        Some(capture),
    )
}

fn write(
    rendered: &Rendered,
    provenance: &Provenance,
    wav: &Path,
    format: SampleFormat,
    capture: Option<&CaptureFacts>,
) -> std::io::Result<Written> {
    if let Some(directory) = wav.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(directory)?;
    }
    let clipped = write_wav(
        wav,
        rendered.frames(),
        rendered.channels() as u16,
        rendered.sample_rate(),
        format,
    )?;
    let sidecar = wav.with_extension("json");
    let text = serde_json::to_string_pretty(&sidecar_json(
        rendered, provenance, format, clipped, capture,
    ))
    .map_err(std::io::Error::other)?;
    std::fs::write(&sidecar, text + "\n")?;
    Ok(Written {
        wav: wav.to_path_buf(),
        sidecar,
        clipped,
    })
}

fn sidecar_json(
    rendered: &Rendered,
    provenance: &Provenance,
    format: SampleFormat,
    clipped: usize,
    capture: Option<&CaptureFacts>,
) -> Value {
    let settings = rendered.settings();
    let names = rendered.channel_names();
    let mut sidecar = json!({
        "kind": if capture.is_some() { "capture" } else { "render" },
        "scene": {
            "path": provenance.scene_path,
            "fnv1a_64": provenance.scene_hash,
        },
        "git": {
            "commit": provenance.commit,
            "dirty": provenance.dirty,
        },
        "seed": rendered.seed(),
        "layout": rendered.layout(),
        "mode": rendered.render_mode().as_str(),
        "channels": names,
        "sample_rate": rendered.sample_rate(),
        "block_frames": settings.block_frames,
        "start_seconds": settings.start,
        "seconds": settings.seconds,
        "frames": rendered.frames().len() / rendered.channels(),
        "probe": probe_json(&settings.probe),
        "turn_degrees_per_second": settings.turn_degrees_per_second,
        "weather_speed": settings.weather_speed,
        "format": match format {
            SampleFormat::Float32 => "f32",
            SampleFormat::Pcm16 => "s16",
        },
        "clipped_samples": clipped,
        // What the frames were raised by after rendering; the levels below
        // are the file's, the engine's own are these minus this gain.
        "gain_decibels": rendered.gain_decibels(),
        // dB SPL of an RMS of 1.0 as the engine rendered it, before the
        // gain: a level in the file is dBFS + this − gain_decibels.
        "calibration": {
            "full_scale_db_spl": rendered.full_scale_db_spl(),
        },
        "levels": names
            .iter()
            .zip(rendered.statistics())
            .map(|(name, statistics)| json!({
                "channel": name,
                "peak": statistics.peak,
                "rms": statistics.rms,
            }))
            .collect::<Vec<_>>(),
    });
    if let Some(capture) = capture {
        sidecar["capture"] = json!({
            "device": capture.device,
            "stepped": capture.stepped,
            "dropped_frames": capture.dropped_frames,
            "master_volume": capture.master_volume,
        });
    }
    sidecar
}

/// Every switch of the probe by its name in `Probe`; `only_channel` is a
/// channel index into `channels`, or null.
fn probe_json(probe: &Probe) -> Value {
    json!({
        "direct": probe.direct,
        "reflections": probe.reflections,
        "reverb": probe.reverb,
        "ambient": probe.ambient,
        "air_absorption": probe.air_absorption,
        "moving_air": probe.moving_air,
        "ground_effect": probe.ground_effect,
        "wall_colouring": probe.wall_colouring,
        "near_field": probe.near_field,
        "headphone_equalisation": probe.headphone_equalisation,
        "only_channel": probe.only_channel,
    })
}
