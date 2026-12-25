//! `capture`: record what the session plays, write it with its sidecar, and
//! measure it.
//!
//! What is recorded is what the output tap holds, the copy of every finished
//! block that the live analysis also reads (`Engine::start_recording`), so
//! the audio thread is untouched. On a session with a sound device the
//! capture waits for the audio to play; on a stepped session it advances the
//! engine itself, so a capture of two seconds is the two seconds `advance`
//! would have rendered, sample for sample.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use atrium::offline::{
    write_capture_files, CaptureFacts, Output, Provenance, RenderFacts, RenderSettings, Rendered,
};
use atrium_analysis::{analyse, summary, Report, Settings, Signal};
use atrium_core::speaker::RenderMode;
use serde_json::{json, Value};

use super::advance;
use super::dispatch::RequestFailure;
use super::roots::Roots;
use crate::engine::{lock, played_on, Engine};

/// The longest capture a request may ask for (s). It is held in memory: ten
/// minutes of 5.1 at 48 kHz is 690 MB.
pub(super) const MOST_SECONDS: f64 = 600.0;

/// How long a session on the sound device may play nothing new before the
/// capture gives up: the scene is paused, or the output has stopped.
const STALLED: Duration = Duration::from_secs(5);

/// How often a capture on the sound device looks at what has been played.
const POLL: Duration = Duration::from_millis(20);

/// `capture {seconds, path?}`.
pub(super) fn capture(
    engine: &Arc<Engine>,
    roots: &Roots,
    params: &Value,
    stopped: &AtomicBool,
) -> Result<Value, RequestFailure> {
    record(engine, roots, params, |id, frames| {
        if engine.is_stepped() {
            let piece = advance::piece_frames(engine);
            play_stepped(engine, id, frames, piece, stopped, &mut || {})
        } else {
            wait_for(engine, id, frames, stopped)
        }
    })
    .map(|(answer, _)| answer)
}

/// The same of a stepped session whose scene moves as it plays: `before` runs
/// before every `step_seconds` of it. The answer, and the frames captured.
pub(super) fn capture_in_steps(
    engine: &Arc<Engine>,
    roots: &Roots,
    params: &Value,
    step_seconds: f64,
    before: &mut dyn FnMut(),
) -> Result<(Value, Vec<f32>), RequestFailure> {
    if !engine.is_stepped() {
        return Err(RequestFailure::new(
            "only a stepped session is captured in steps: the device plays by itself",
        ));
    }
    let (sample_rate, _) = engine.output_format();
    let step =
        advance::frames_in(step_seconds, sample_rate)?.clamp(1, advance::piece_frames(engine));
    record(engine, roots, params, |id, frames| {
        play_stepped(engine, id, frames, step, &AtomicBool::new(false), before)
    })
}

/// Record what `play` plays, given the recording's id and its frames; write
/// it and measure it. The answer, and the frames recorded.
fn record(
    engine: &Arc<Engine>,
    roots: &Roots,
    params: &Value,
    play: impl FnOnce(u64, usize) -> Result<(), RequestFailure>,
) -> Result<(Value, Vec<f32>), RequestFailure> {
    let seconds = params
        .get("seconds")
        .and_then(Value::as_f64)
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0 && *seconds <= MOST_SECONDS)
        .ok_or_else(|| {
            RequestFailure::new(format!(
                "`seconds` is a number more than 0 and at most {MOST_SECONDS}"
            ))
        })?;
    let (sample_rate, channels) = engine.output_format();
    let frames = (seconds * f64::from(sample_rate)).round() as usize;
    if frames == 0 {
        return Err(RequestFailure::new("`seconds` is shorter than one frame"));
    }
    let wav = match params.get("path") {
        None | Some(Value::Null) => default_path(roots),
        Some(path) => {
            let path = path
                .as_str()
                .ok_or_else(|| RequestFailure::new("`path` is a file name"))?;
            roots.write_path(path)?
        }
    };
    if wav.extension().and_then(|extension| extension.to_str()) != Some("wav") {
        return Err(RequestFailure::new(format!(
            "the capture's path must end in .wav, not {}",
            wav.display()
        )));
    }

    let started_at_scene_seconds = f64::from(engine.scene_time());
    let id = engine.start_recording(frames)?;
    if let Err(failed) = play(id, frames) {
        engine.abandon_recording(id);
        return Err(failed);
    }
    let recorded = engine.finish_recording(id)?;
    let mut samples = recorded.samples;
    samples.truncate(frames * channels);

    let facts = facts_of(engine);
    let settings = RenderSettings {
        seconds,
        start: started_at_scene_seconds,
        sample_rate,
        block_frames: engine.stepped_block_frames().unwrap_or(0),
        output: Output::Scene,
        seed: Some(facts.seed),
        probe: facts.probe,
        turn_degrees_per_second: 0.0,
        weather_speed: f64::from(engine.weather_speed()),
    };
    let gain_decibels = if facts.master_volume > 0.0 {
        20.0 * f64::from(facts.master_volume).log10()
    } else {
        0.0
    };
    let rendered =
        Rendered::new(samples, recorded.channels, facts.render, settings).after_gain(gain_decibels);
    let capture_facts = CaptureFacts {
        device: engine.output_device().name,
        stepped: engine.is_stepped(),
        dropped_frames: recorded.dropped_frames,
        master_volume: facts.master_volume,
    };
    if let Some(folder) = wav.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| RequestFailure::new(format!("{}: {error}", folder.display())))?;
    }
    let written = write_capture_files(&rendered, &facts.provenance, &capture_facts, &wav)
        .map_err(|error| RequestFailure::new(format!("{}: {error}", wav.display())))?;

    // What the analyser reads is the file's calibration: the scene's reference
    // minus the gain the master volume applied.
    let full_scale_db_spl = rendered.full_scale_db_spl() - rendered.gain_decibels();
    let channel_names = rendered
        .channel_names()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let signal = Signal {
        interleaved: rendered.frames(),
        channels: rendered.channels(),
        sample_rate,
        channel_names,
    };
    let report = analyse(
        &signal,
        &Settings {
            full_scale_db_spl: Some(full_scale_db_spl),
        },
    );
    let heading = format!(
        "capture {} (live session, scene time {:.1} s on, master volume {:.2})",
        wav.file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        started_at_scene_seconds,
        facts.master_volume
    );

    let decibels = |level: f64| (level > 0.0).then(|| 20.0 * level.log10());
    let levels: Vec<Value> = rendered
        .channel_names()
        .iter()
        .zip(rendered.statistics())
        .zip(&report.level.channels)
        .map(|((name, statistics), measured)| {
            json!({
                "channel": name,
                "leq_db_spl": measured.leq,
                "laeq_db_spl": measured.laeq,
                "peak": statistics.peak,
                "rms": statistics.rms,
                "peak_dbfs": decibels(f64::from(statistics.peak)),
                "rms_dbfs": decibels(statistics.rms),
            })
        })
        .collect();
    let answer = json!({
        "path": written.wav,
        "sidecar": written.sidecar,
        "seconds": seconds,
        "frames": rendered.frames().len() / rendered.channels(),
        "sample_rate": sample_rate,
        "channels": rendered.channel_names(),
        "scene_seconds_at_start": started_at_scene_seconds,
        "master_volume": facts.master_volume,
        "full_scale_db_spl": full_scale_db_spl,
        "dropped_frames": recorded.dropped_frames,
        "levels": levels,
        "right_minus_left_db_by_octave": right_minus_left(&report),
        "summary": summary(&heading, &report),
    });
    Ok((answer, rendered.frames().to_vec()))
}

/// How much louder the right of a pair is than the left in each octave band
/// (dB); none for more than two channels or a silent band.
fn right_minus_left(report: &Report) -> Vec<Value> {
    let pair = report.space.as_ref().and_then(|space| space.pair.as_ref());
    pair.map_or_else(Vec::new, |pair| {
        pair.octave_bands
            .iter()
            .map(|band| json!({"hertz": band.centre_hertz, "db": band.ild_mean_decibels}))
            .collect()
    })
}

/// Advance a stepped session, `piece` frames at a time and `before` each, until
/// recording `id` holds `frames`. A scene
/// that is paused renders silence the tap does not carry, so a piece that adds
/// nothing is a pause, and the capture says so.
fn play_stepped(
    engine: &Engine,
    id: u64,
    frames: usize,
    piece: usize,
    stopped: &AtomicBool,
    before: &mut dyn FnMut(),
) -> Result<(), RequestFailure> {
    let mut recorded = 0;
    while recorded < frames {
        if stopped.load(Ordering::Relaxed) {
            return Err(RequestFailure::new(
                "the request ran out of time and was stopped",
            ));
        }
        before();
        engine.advance_frames((frames - recorded).min(piece));
        let now = engine.recorded_frames(id)?;
        if now == recorded {
            return Err(nothing_played());
        }
        recorded = now;
    }
    Ok(())
}

/// Wait, on a session that plays by itself, until recording `id` holds
/// `frames`.
fn wait_for(
    engine: &Engine,
    id: u64,
    frames: usize,
    stopped: &AtomicBool,
) -> Result<(), RequestFailure> {
    let mut recorded = 0;
    let mut progressed = Instant::now();
    while recorded < frames {
        if stopped.load(Ordering::Relaxed) {
            return Err(RequestFailure::new(
                "the request ran out of time and was stopped",
            ));
        }
        std::thread::sleep(POLL);
        let now = engine.recorded_frames(id)?;
        if now > recorded {
            progressed = Instant::now();
        } else if progressed.elapsed() > STALLED {
            return Err(nothing_played());
        }
        recorded = now;
    }
    Ok(())
}

fn nothing_played() -> RequestFailure {
    RequestFailure::new(
        "nothing was played: the scene is paused, or the output has stopped; \
         a paused scene's silence is not recorded",
    )
}

/// What the sidecar needs of the session as it is.
struct SessionFacts {
    seed: u64,
    render: RenderFacts,
    probe: atrium_core::probe::Probe,
    master_volume: f32,
    provenance: Provenance,
}

fn facts_of(engine: &Engine) -> SessionFacts {
    let seed = engine.planner().seed();
    let scene = lock(&engine.scene);
    // the listener's setup decides the speakers, not the scene file
    let document = &played_on(
        &scene.document,
        lock(&engine.setup).as_ref(),
        lock(&engine.receiver).as_ref(),
    );
    let render_mode = scene.output.map_or_else(
        || {
            RenderMode::ALL
                .into_iter()
                .find(|mode| mode.as_str() == document.speakers.render_mode)
                .unwrap_or(RenderMode::WorldLocked)
        },
        |output| output.render_mode.into(),
    );
    let text = scene.document.to_file_text().unwrap_or_default();
    SessionFacts {
        seed,
        render: RenderFacts {
            seed,
            render_mode,
            layout: document.speakers.layout.clone(),
            full_scale_db_spl: document.normalization.full_scale_db_spl(),
        },
        probe: scene.probe,
        master_volume: scene.volume.unwrap_or(document.master_gain),
        provenance: Provenance::of_session(&text),
    }
}

/// `captures/capture-<seconds since 1970>-<n>.wav` in the write root.
fn default_path(roots: &Roots) -> PathBuf {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    roots
        .write_root()
        .join("captures")
        .join(format!("capture-{now}-{made}.wav"))
}
