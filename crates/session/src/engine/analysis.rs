//! What is heard, measured while it plays: the audio thread's output tap
//! drained into the live analyser on the caller's thread.
//!
//! The app polls `analysis` every display frame, as it polls telemetry; the
//! work is done in that call, not on the audio thread.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use atrium::engine::tap::TapReader;
use atrium::plan::{Clock, Planner};
use atrium_analysis::{Column, Live};

mod recording;

use super::{lock, Engine};
use crate::api::{AnalysisColumn, AnalysisScale, EngineError};
use recording::Recording;

pub(crate) use recording::Recorded;

/// The spectrum's scale (dB SPL): 0 is the threshold of hearing; 90 is a
/// bird singing a metre away, above any band of a nature scene.
const SPECTRUM_FLOOR_DB: f64 = 0.0;
const SPECTRUM_TOP_DB: f64 = 90.0;

/// How much the tap holds before it drops blocks (s at the highest rate a
/// device is expected to open at). Its rate is not known until the stream
/// is open, after the scene has moved to the audio thread, so it is sized
/// for 96 kHz: 2 s there, 4 s at 48 kHz, ample for a caller that reads it
/// every display frame.
const TAP_SECONDS: f64 = 2.0;
const TAP_HIGHEST_RATE: f64 = 96_000.0;
/// Columns held for `analysis` when it is not called (30 s of them); older
/// ones are dropped. The lab reads the tap too, and the app may not be
/// drawing the analysis meanwhile.
const MOST_COLUMNS_WAITING: usize = 600;

#[uniffi::export]
impl Engine {
    /// The columns measured since the last call, oldest first. Each is 50 ms
    /// of what the output played; a column comes about 0.15 s after it
    /// sounded, once the measures that look ahead have their samples. Call
    /// it every display frame: what is not read within a few seconds is
    /// dropped, and the analysis starts again after the gap.
    pub fn analysis(&self) -> Vec<AnalysisColumn> {
        lock(&self.analysis).columns(&self.planner())
    }

    /// How to read `analysis`: the spectrum's dB range and rows, and the
    /// time a column covers.
    pub fn analysis_scale(&self) -> AnalysisScale {
        AnalysisScale {
            spectrum_floor_db: SPECTRUM_FLOOR_DB as f32,
            spectrum_top_db: SPECTRUM_TOP_DB as f32,
            row_edges_hertz: Live::row_edges_hertz()
                .into_iter()
                .map(|edge| edge as f32)
                .collect(),
            column_seconds: Live::COLUMN_SECONDS as f32,
        }
    }
}

/// The tap's reader and the analyser it feeds.
pub(crate) struct Analysis {
    reader: TapReader,
    /// The audio thread's clock, which the tap's blocks are stamped on.
    clock: Arc<Clock>,
    live: Live,
    sample_rate: u32,
    channels: usize,
    full_scale_db_spl: f64,
    block: Vec<f32>,
    /// Blocks that start before this clock sample were played before the
    /// last seek, and are not read.
    from_clock_sample: u64,
    /// Columns finished and not yet taken by `analysis`.
    waiting: Vec<Column>,
    /// A copy of each column for the lab while it matches levels.
    for_lab: Option<Vec<Column>>,
    /// Every block played since a capture began, if one is running.
    recording: Option<Recording>,
}

impl Analysis {
    /// Frames the tap holds per channel.
    pub(crate) fn tap_frames() -> usize {
        (TAP_SECONDS * TAP_HIGHEST_RATE) as usize
    }

    pub(crate) fn new(
        reader: TapReader,
        clock: Arc<Clock>,
        sample_rate: u32,
        channels: usize,
        full_scale_db_spl: f64,
    ) -> Self {
        Self {
            reader,
            clock,
            live: Live::new(sample_rate, channels, full_scale_db_spl),
            sample_rate,
            channels,
            full_scale_db_spl,
            block: Vec::new(),
            from_clock_sample: 0,
            waiting: Vec::new(),
            for_lab: None,
            recording: None,
        }
    }

    /// Feed every block waiting in the tap to the analyser, and keep the
    /// columns it finished for `analysis` and, while it listens, the lab.
    fn drain(&mut self) {
        while let Some(block) = self.reader.next_block(&mut self.block) {
            if let Some(recording) = &mut self.recording {
                recording.push(block, &self.block);
            }
            // A block of another shape is not this stream's; the device's
            // channels are fixed while it plays, so none comes.
            if block.clock_sample >= self.from_clock_sample && block.channels == self.channels {
                self.live.push(&self.block, block.clock_sample);
            }
        }
        let finished = self.live.take_columns();
        if let Some(lab) = &mut self.for_lab {
            lab.extend(finished.iter().cloned());
        }
        self.waiting.extend(finished);
        let excess = self.waiting.len().saturating_sub(MOST_COLUMNS_WAITING);
        self.waiting.drain(..excess);
    }

    /// The columns finished since the last call, placed on the scene's time
    /// by `planner`.
    fn columns(&mut self, planner: &Planner) -> Vec<AnalysisColumn> {
        self.drain();
        std::mem::take(&mut self.waiting)
            .into_iter()
            .map(|column| {
                let scene_seconds = planner.scene_seconds_at(column.clock_sample);
                column_record(column, scene_seconds)
            })
            .collect()
    }

    /// Copy every column for the lab from now on, or stop.
    pub(crate) fn listen_for_lab(&mut self, listening: bool) {
        self.for_lab = listening.then(Vec::new);
    }

    /// The columns finished for the lab since it last asked.
    pub(crate) fn lab_columns(&mut self) -> Vec<Column> {
        self.drain();
        self.for_lab
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// The output's rate (Hz) and channels per frame.
    pub(crate) fn format(&self) -> (u32, usize) {
        (self.sample_rate, self.channels)
    }

    /// Begin keeping every block played from now on. What the tap holds now
    /// went before: it is read into the analysis first, without being kept.
    pub(crate) fn start_recording(&mut self, expected_frames: usize) -> Result<u64, EngineError> {
        if self.recording.is_some() {
            return Err(EngineError::Refused(
                "a capture is already running; wait for it to finish".into(),
            ));
        }
        self.drain();
        // Numbered across analyses: a new place makes a new one, and a
        // recording of the old must not be taken for one of the new.
        static BEGUN: AtomicU64 = AtomicU64::new(0);
        let id = BEGUN.fetch_add(1, Ordering::Relaxed) + 1;
        self.recording = Some(Recording::new(id, self.channels, expected_frames));
        Ok(id)
    }

    pub(crate) fn recorded_frames(&mut self, id: u64) -> Result<usize, EngineError> {
        self.drain();
        self.running(id).map(|recording| recording.frames())
    }

    pub(crate) fn finish_recording(&mut self, id: u64) -> Result<Recorded, EngineError> {
        self.drain();
        self.running(id)?;
        Ok(self
            .recording
            .take()
            .expect("running recording was just found")
            .finish())
    }

    /// The recording `id`, if it is the one that runs. A new place replaces
    /// the whole analysis, so a recording it began is gone.
    fn running(&self, id: u64) -> Result<&Recording, EngineError> {
        self.recording
            .as_ref()
            .filter(|recording| recording.id() == id)
            .ok_or_else(|| {
                EngineError::Refused(
                    "the capture stopped: the scene was built again (a new place) or the \
                     capture was ended"
                        .into(),
                )
            })
    }

    /// The scene has just moved: what was played before is not of the new
    /// time, and what the analyser holds of it (the columns still waiting
    /// for samples, FAST, the onsets' past second) is let go.
    pub(crate) fn seek(&mut self) {
        self.from_clock_sample = self.clock.samples();
        self.live = Live::new(self.sample_rate, self.channels, self.full_scale_db_spl);
    }
}

/// `column` for the app, at `scene_seconds`.
fn column_record(column: Column, scene_seconds: f64) -> AnalysisColumn {
    let as_f32 = |values: Vec<f64>| values.into_iter().map(|value| value as f32).collect();
    AnalysisColumn {
        scene_seconds,
        spectrum: column
            .spectrum_decibels
            .iter()
            .map(|level| spectrum_value(*level))
            .collect(),
        leq_db: as_f32(column.leq_decibels),
        laf_db: as_f32(column.laf_decibels),
        leq_overall_db: column.leq_overall_decibels as f32,
        laf_overall_db: column.laf_overall_decibels as f32,
        onset: column.onset,
        width: column.width.map(|width| width as f32),
        ild_db: column.ild_decibels.map(|ild| ild as f32),
    }
}

/// A band level (dB SPL) on the spectrum's 0–255 scale.
fn spectrum_value(level: f64) -> u8 {
    let fraction = (level - SPECTRUM_FLOOR_DB) / (SPECTRUM_TOP_DB - SPECTRUM_FLOOR_DB);
    (fraction * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{quiet, run, stepped};
    use super::*;
    use crate::Command;
    use atrium::audio::stepped_output::SteppedOutput;
    use atrium::config::SceneConfig;
    use atrium::engine::tap::output_tap;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    const RATE: u32 = 48_000;
    const BLOCK: usize = 512;

    /// A scene built and prepared as the output device prepares it, its tap
    /// read by an `Analysis`, its plan stepped with its blocks: everything but
    /// the device, and no engine around it.
    struct Playing {
        output: SteppedOutput,
        planner: Arc<Planner>,
        analysis: Analysis,
        channels: usize,
        block: Vec<f32>,
    }

    impl Playing {
        fn new(path: &str) -> Self {
            std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
                .expect("repository root");
            let document = SceneConfig::load(path).expect("scene loads");
            let full_scale = document.normalization.full_scale_db_spl();
            let mut built = document.build_stepped().expect("scene builds");
            let channels = built.scene.speaker_layout.total_channels();
            let (tap, reader) = output_tap(channels, Analysis::tap_frames());
            built.scene.output_tap = Some(tap);
            let clock = built.scene.clock.clone();
            let planner = Arc::new(built.planner);
            let (_commands, drained) = rtrb::RingBuffer::new(1);
            let output = SteppedOutput::new(built.scene, planner.clone(), drained, RATE);
            let analysis = Analysis::new(reader, clock, RATE, channels, full_scale);
            Self {
                output,
                planner,
                analysis,
                channels,
                block: vec![0.0; BLOCK * channels],
            }
        }

        /// Play `frames` more, as the audio callback does, at most a block
        /// at a time.
        fn play(&mut self, frames: usize) {
            let mut left = frames;
            while left > 0 {
                let now = left.min(BLOCK);
                self.output.render(&mut self.block[..now * self.channels]);
                left -= now;
            }
        }

        fn columns(&mut self) -> Vec<AnalysisColumn> {
            self.analysis.columns(&self.planner)
        }
    }

    /// Columns are 50 ms apart in scene seconds, the first at 0. After the
    /// scene is moved to 120 s, nothing played before reaches the new time,
    /// and the next column starts at 120 s plus what has played since (none
    /// here: the move falls between two blocks).
    #[test]
    fn columns_land_on_the_scene_time() {
        let mut playing = Playing::new("scenes/meadow-birds.yaml");
        let mut columns = Vec::new();
        // Read every 2 blocks, about a display frame.
        for _ in 0..(2 * RATE as usize) / (2 * BLOCK) {
            playing.play(2 * BLOCK);
            columns.extend(playing.columns());
        }
        assert!(columns.len() > 30, "{} columns", columns.len());
        assert!(columns[0].scene_seconds.abs() < 1e-9);
        for pair in columns.windows(2) {
            let step = pair[1].scene_seconds - pair[0].scene_seconds;
            assert!((step - 0.05).abs() < 1e-9, "{step}");
        }
        assert_eq!(columns[0].spectrum.len(), 96);
        assert_eq!(columns[0].leq_db.len(), playing.channels);

        // Some of what played before the move is still waiting in the
        // analyser and in the tap; none of it may come out after.
        playing.play(BLOCK);
        playing.planner.seek(120.0);
        playing.analysis.seek();
        playing.play(RATE as usize / 2);
        let after = playing.columns();
        let first = after.first().expect("columns after the move");
        assert!(
            (first.scene_seconds - 120.0).abs() < 0.1,
            "{}",
            first.scene_seconds
        );
        assert!(after.iter().all(|column| column.scene_seconds >= 120.0));
        for pair in after.windows(2) {
            assert!((pair[1].scene_seconds - pair[0].scene_seconds - 0.05).abs() < 1e-9);
        }
    }

    /// Through a stepped engine, at zero volume: columns come while the scene
    /// plays, 50 ms apart in its time and behind the playhead; after a seek
    /// to 120 s the next is within 0.1 s of 120 s plus what has played
    /// since.
    #[test]
    fn columns_while_playing() {
        let engine = stepped("scenes/meadow-birds.yaml");
        quiet(&engine);
        // Read every 1/60 s of the scene's time, as a display frame does.
        let poll = |seconds: f64| {
            let mut columns = Vec::new();
            for _ in 0..(seconds * 60.0).round() as usize {
                engine.advance(1.0 / 60.0);
                columns.extend(engine.analysis());
            }
            columns
        };
        let columns = poll(1.5);
        assert!(columns.len() > 15, "{} columns", columns.len());
        for pair in columns.windows(2) {
            assert!((pair[1].scene_seconds - pair[0].scene_seconds - 0.05).abs() < 1e-6);
        }
        let last = columns.last().expect("columns").scene_seconds;
        assert!(
            last < engine.scene_time() as f64,
            "a column ahead of the playhead"
        );

        run(&engine, Command::TransportSeek { seconds: 120.0 });
        let after = poll(1.0);
        let first = after.first().expect("columns after the seek");
        // Its first sample is the first played after the seek, within a
        // callback of it.
        println!("first column after the seek: {} s", first.scene_seconds);
        assert!(
            (120.0..120.1).contains(&first.scene_seconds),
            "{}",
            first.scene_seconds
        );
        assert!(after.iter().all(|column| column.scene_seconds >= 120.0));
    }

    /// The scale is the engine's: 96 rows between 97 edges from 20 Hz to
    /// 20 kHz, and a level maps onto 0–255 across it.
    #[test]
    fn the_scale_reads_the_spectrum() {
        assert_eq!(spectrum_value(SPECTRUM_FLOOR_DB - 10.0), 0);
        assert_eq!(spectrum_value(SPECTRUM_TOP_DB + 10.0), 255);
        assert_eq!(spectrum_value(45.0), 128); // 127.5 rounds up
        let edges = Live::row_edges_hertz();
        assert_eq!(edges.len(), 97);
        assert!((edges[0] - 20.0).abs() < 1e-9 && (edges[96] - 20_000.0).abs() < 1e-6);
    }

    /// `Engine::analysis` costs under 1 ms for 1/60 s of 5.1 at 48 kHz:
    /// the storm scene on its six speakers, read every 800 frames.
    /// `cargo test -p atrium-session --release -- --ignored analysis_costs`.
    #[test]
    #[ignore = "a timing; run alone, in release"]
    fn analysis_costs_under_a_millisecond_a_display_frame() {
        let mut playing = Playing::new("scenes/passing-storm.yaml");
        assert_eq!(playing.channels, 6);
        let display_frame = RATE as usize / 60;
        let mut times = Vec::new();
        let mut columns = 0;
        // Render as the device would, 800 frames between reads; time only
        // the reads, after the first second.
        for read in 0..600 {
            playing.play(display_frame);
            let started = Instant::now();
            columns += playing.columns().len();
            if read >= 60 {
                times.push(started.elapsed());
            }
        }
        times.sort();
        let mean = times.iter().sum::<Duration>() / times.len() as u32;
        let median = times[times.len() / 2];
        let worst = times[times.len() - 1];
        let p90 = times[times.len() * 9 / 10];
        let p99 = times[times.len() * 99 / 100];
        println!("analysis(): mean {mean:?}, median {median:?}, 90 % {p90:?}, 99 % {p99:?}, worst {worst:?}, {columns} columns");
        assert!(mean < Duration::from_millis(1), "mean {mean:?}");
    }
}
