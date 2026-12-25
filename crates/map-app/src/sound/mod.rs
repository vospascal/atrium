//! Sound on the map: what `atrium-earshot` says is heard where the listener is, played by Atrium's
//! engine on headphones. Off unless it is asked for; only [`Sound::start`] opens a sound device.
//!
//! [`Sound`] is the window's: a thread of its own holds the engine, and a frame only hands it what
//! is around the listener. [`render`] is what an agent has instead of ears: the same host, stepped,
//! writing what it plays to a file.

mod host;
mod plan;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use atrium_earshot::{Bed, BedKind, Earshot};
use atrium_session::Roots;
use atrium_tiles::TileMap;
use serde_json::{json, Value};

use crate::requests::MapSource;
use crate::waves;
use crate::weather::{Moment, Pins, Running};
use crate::wind::Wind;
use host::Host;

/// How often the engine is told what is heard.
const TICK: Duration = Duration::from_millis(100);
/// How long a render runs before it is recorded: the beds have faded in and settled.
const SETTLE_SECONDS: f64 = 3.0;
/// How long a render waits at each tick of settling, so that the thread which designs the arcs'
/// filters keeps up with a clock that runs faster than the room's.
const DESIGN_PAUSE: Duration = Duration::from_millis(30);
/// What a render's generators follow, so that the same render is the same file.
const RENDER_SEED: u64 = 1;
/// The longest render (seconds).
pub(crate) const MOST_RENDER_SECONDS: f64 = 120.0;

/// Where the engine's presets and HRTF file are: the repository the app was built from.
fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The significant height of the sea at the shore of `map` under `wind`, in metres: the drawing's
/// own sea, the wind's waves with the swell of the map's last storm.
pub(crate) fn wave_height(map: &TileMap, wind: Wind) -> f64 {
    waves::with_swell(
        waves::sea_state(wind.speed(), waves::sea_fetch(wind.bearing_degrees())),
        waves::storm_swell(map.days_since_storm()),
    )
    .height
}

/// What the listener is in: all a tick of the sound needs.
#[derive(Debug, Clone)]
pub(crate) struct Surroundings {
    /// The map and its revision.
    pub map: Arc<TileMap>,
    pub revision: u64,
    /// Where the listener is, metres east and north, and the compass bearing they face.
    pub east: f64,
    pub north: f64,
    pub facing_degrees: f64,
    pub wind_speed: f64,
    pub wind_from_degrees: f64,
    /// Rain, mm an hour.
    pub rain: f64,
    /// The sea's significant wave height at the shore, metres.
    pub wave_height: f64,
}

impl Surroundings {
    /// A listener at `at`, metres east and north, facing `facing_degrees`: the walker, or in the
    /// map view the point the camera looks at, facing as the camera looks.
    pub(crate) fn new(
        map: Arc<TileMap>,
        revision: u64,
        at: (f64, f64),
        facing_degrees: f64,
        wind: Wind,
        rain: f64,
    ) -> Surroundings {
        let wave_height = wave_height(&map, wind);
        Surroundings {
            map,
            revision,
            east: at.0,
            north: at.1,
            facing_degrees,
            wind_speed: wind.speed(),
            wind_from_degrees: wind.bearing_degrees(),
            rain,
            wave_height,
        }
    }
}

/// The sound of the window, playing for as long as it lives.
pub(crate) struct Sound {
    sender: Option<SyncSender<Surroundings>>,
    thread: Option<JoinHandle<()>>,
}

impl Sound {
    /// Open the sound device. Nothing is heard before the first [`Sound::hear`].
    pub(crate) fn start() -> Result<Sound, String> {
        let (sender, receiver) = sync_channel::<Surroundings>(1);
        let (started, start) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("atrium-map-sound".into())
            .spawn(move || {
                let mut host = match Host::on_device(&assets()) {
                    Ok(host) => host,
                    Err(why) => {
                        let _ = started.send(Err(why));
                        return;
                    }
                };
                let _ = started.send(Ok(()));
                let mut around = None;
                let mut ticked = Instant::now();
                loop {
                    match receiver.recv_timeout(TICK.saturating_sub(ticked.elapsed())) {
                        Ok(next) => around = Some(next),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    if ticked.elapsed() >= TICK {
                        if let Some(around) = &around {
                            host.tick(around, ticked.elapsed().as_secs_f64());
                        }
                        ticked = Instant::now();
                    }
                }
            })
            .map_err(|why| format!("no sound thread: {why}"))?;
        start
            .recv()
            .map_err(|_| "the sound thread stopped".to_string())??;
        Ok(Sound {
            sender: Some(sender),
            thread: Some(thread),
        })
    }

    /// Say what is around the listener now. It never waits: what the thread has not taken yet is
    /// kept and this is dropped. Whether it was taken.
    pub(crate) fn hear(&self, around: Surroundings) -> bool {
        self.sender
            .as_ref()
            .is_some_and(|sender| sender.try_send(around).is_ok())
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.sender = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn settle(host: &mut Host, around: &Surroundings, pause: Duration) {
    let seconds = TICK.as_secs_f64();
    for _ in 0..(SETTLE_SECONDS / seconds).round() as usize {
        host.tick(around, seconds);
        host.engine().advance(seconds);
        std::thread::sleep(pause);
    }
}

fn kind_name(kind: BedKind) -> &'static str {
    match kind {
        BedKind::Surf => "surf",
        BedKind::Wind => "wind",
        BedKind::Wood => "wood",
        BedKind::Reeds => "reeds",
        BedKind::Stream => "stream",
    }
}

/// The beds as the tools say them.
pub(crate) fn beds_said(beds: &[Bed]) -> Value {
    beds.iter()
        .map(|bed| {
            let said = |value: f64| (value * 10.0).round() / 10.0;
            json!({
                "kind": kind_name(bed.kind),
                "bearing_degrees": said(bed.bearing_degrees),
                "width_degrees": said(bed.width_degrees),
                "distance_metres": said(bed.distance_metres),
                "level_db_a": said(bed.level_db_spl),
            })
        })
        .collect()
}

/// Where the nearest wood, reed bed and running water are, heard or not, as the tools say them.
pub(crate) fn nearest_said(around: &Surroundings) -> Value {
    Earshot::new(&around.map)
        .nearest(around.east, around.north)
        .iter()
        .map(|near| {
            json!({
                "kind": kind_name(near.kind),
                "bearing_degrees": near.bearing_degrees.round(),
                "distance_metres": near.distance_metres.round(),
            })
        })
        .collect()
}

/// What is heard at `around` now, with no engine.
pub(crate) fn heard(around: &Surroundings) -> Vec<Bed> {
    Earshot::new(&around.map).heard(
        atrium_earshot::Listener {
            east: around.east,
            north: around.north,
            height: crate::camera::EYE_HEIGHT_METRES,
        },
        atrium_earshot::Air {
            wind_speed: around.wind_speed,
            wind_from_degrees: around.wind_from_degrees,
        },
        atrium_earshot::Sea {
            significant_wave_height: around.wave_height,
        },
    )
}

/// What `--sound-render` asks: a render of what is heard at a point of a map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RenderRequest {
    pub wav: PathBuf,
    pub seconds: f64,
    /// Where the listener is, metres east and north, and the compass bearing they face.
    pub at: (f64, f64),
    pub facing_degrees: f64,
    /// The sea's wave height at the shore, in place of the wind's own.
    pub wave_height: Option<f64>,
}

/// `--sound-render`: the map of `source` under its weather, rendered at a point, and what was
/// heard and measured printed as JSON.
pub(crate) fn render_command(
    source: &MapSource,
    pins: &Pins,
    weather_at: Option<Moment>,
    request: &RenderRequest,
) -> Result<(), String> {
    let map = Arc::new(crate::map_file::load(source)?);
    let weather = Running::from(weather_at.unwrap_or(Moment::start_of(source.seed)), *pins);
    let mut around = Surroundings::new(
        map,
        0,
        request.at,
        request.facing_degrees,
        weather.now().wind(),
        weather.now().rain(),
    );
    if let Some(height) = request.wave_height {
        around.wave_height = height;
    }
    let answer = render(&around, request.seconds, &request.wav)?;
    println!("{answer:#}");
    Ok(())
}

/// Play `seconds` of what is heard at `around` on headphones with no device, and write it to `wav`
/// with its sidecar. Returns the beds and what the session's capture measured of the file.
pub(crate) fn render(around: &Surroundings, seconds: f64, wav: &Path) -> Result<Value, String> {
    if !(seconds > 0.0 && seconds <= MOST_RENDER_SECONDS) {
        return Err(format!(
            "seconds is more than 0 and at most {MOST_RENDER_SECONDS}, not {seconds}"
        ));
    }
    let folder = wav
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    let folder = folder
        .canonicalize()
        .map_err(|why| format!("{}: {why}", folder.display()))?;
    let name = wav.file_name().ok_or("the render needs a file name")?;
    let roots = Roots::new(
        Some(assets().to_string_lossy().into_owned()),
        Some(folder.to_string_lossy().into_owned()),
    )
    .map_err(|why| why.to_string())?;
    let mut host = Host::stepped(&assets(), RENDER_SEED)?;
    settle(&mut host, around, DESIGN_PAUSE);
    let capture = host
        .engine()
        .request(
            &roots,
            "capture",
            json!({"seconds": seconds, "path": folder.join(name)}),
        )
        .map_err(|failure| failure.message)?;
    Ok(json!({
        "beds": beds_said(host.beds()),
        "nearest": nearest_said(around),
        "facing_degrees": around.facing_degrees,
        "wave_height_metres": around.wave_height,
        "capture": capture,
    }))
}
