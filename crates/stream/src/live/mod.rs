//! A live Dolby Digital stream on the local network, as HLS: whatever plays
//! HLS can fetch it (an Apple TV now; a Cast device later), so nothing here
//! knows about AirPlay.
//!
//! Three pieces with one job each: [`segments`] cuts AC-3 into packed-audio
//! segments and lists them (pure), [`server`] serves them, and the
//! [`Live`] writer here encodes, packs and holds the writer to real time.

mod segments;
mod server;

use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use segments::{Segments, SEGMENT_SECONDS};
use server::Server;

/// Segments ready before a player is pointed at the stream: a live player
/// starts about three segments from the newest.
pub(crate) const SEGMENTS_BEFORE_PLAYING: u64 = 6;

/// A live stream being written and served; served until dropped.
pub(crate) struct Live {
    encoder: atrium_ac3::Encoder,
    /// Samples waiting for a whole syncframe, interleaved.
    pending: Vec<f32>,
    segments: Arc<Mutex<Segments>>,
    server: Server,
    /// Frames encoded so far.
    frames: u64,
    /// When writing began; the stream is held to real time from it, ahead
    /// by the segments made before playing.
    started: Option<Instant>,
}

impl Live {
    /// Encode `layout` at `bit_rate` kbps and serve it on `local`, every
    /// segment saying it is `now_playing`.
    pub(crate) fn start(
        layout: atrium_ac3::Layout,
        bit_rate: u32,
        local: IpAddr,
        now_playing: &crate::api::NowPlaying,
    ) -> Result<Self, String> {
        let encoder =
            atrium_ac3::Encoder::new(layout, bit_rate).map_err(|error| error.to_string())?;
        let segments = Arc::new(Mutex::new(Segments::showing(now_playing)));
        let server = Server::start(local, segments.clone())?;
        Ok(Self {
            encoder,
            pending: Vec::with_capacity(atrium_ac3::FRAME_SAMPLES * layout.channels()),
            segments,
            server,
            frames: 0,
            started: None,
        })
    }

    /// Where a player fetches it.
    pub(crate) fn url(&self) -> String {
        self.server.url()
    }

    /// Segments finished so far.
    pub(crate) fn segments_finished(&self) -> u64 {
        self.segments
            .lock()
            .map_or(0, |segments| segments.finished())
    }

    /// Encode `interleaved` (the layout's channels, at 48 kHz); waits as
    /// real time asks, once the first segments are made.
    pub(crate) fn write(&mut self, interleaved: &[f32]) {
        let started = *self.started.get_or_insert_with(Instant::now);
        let frame_length = atrium_ac3::FRAME_SAMPLES * self.encoder.layout().channels();
        let mut rest = interleaved;
        while !rest.is_empty() {
            let taken = rest.len().min(frame_length - self.pending.len());
            self.pending.extend_from_slice(&rest[..taken]);
            rest = &rest[taken..];
            if self.pending.len() == frame_length {
                let frame = self.encoder.encode(&self.pending);
                self.pending.clear();
                if let Ok(mut segments) = self.segments.lock() {
                    segments.push(&frame);
                }
                self.frames += 1;
            }
        }
        let written = Duration::from_secs_f64(
            (self.frames * atrium_ac3::FRAME_SAMPLES as u64) as f64
                / f64::from(atrium_ac3::SAMPLE_RATE),
        );
        let ahead = Duration::from_secs_f64(SEGMENT_SECONDS * SEGMENTS_BEFORE_PLAYING as f64);
        if let Some(wait) = written.checked_sub(started.elapsed() + ahead) {
            std::thread::sleep(wait);
        }
    }
}
