//! Sound on the map: what `atrium-earshot` says is heard where the listener is, played by Atrium's
//! engine on headphones. Off unless it is asked for; only [`Sound::start`] opens a sound device.
//!
//! [`Sound`] is the window's: a thread of its own holds the engine, and a frame only hands it what
//! is around the listener. [`render`] is what an agent has instead of ears: the same host, stepped,
//! writing what it plays to a file.

mod host;
mod plan;
mod sky;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use atrium_analysis::{analyse, Settings, Signal};
use atrium_earshot::{Air, Bed, BedKind, Earshot};
use atrium_session::Roots;
use atrium_tiles::TileMap;
use serde_json::{json, Value};

use crate::daytime::clock_words;
use crate::requests::MapSource;
use crate::waves;
use crate::weather::{weather_at, Moment, Pins, Quantity, Running};
use crate::wind::Wind;
use host::Host;
pub(crate) use sky::Sky;

/// How often the engine is told what is heard.
pub(crate) const TICK: Duration = Duration::from_millis(100);
/// How long a render runs before it is recorded: the beds have faded in and settled.
const SETTLE_SECONDS: f64 = 3.0;
/// How long a render waits at each tick of settling, so that the thread which designs the arcs'
/// filters keeps up with a clock that runs faster than the room's.
const DESIGN_PAUSE: Duration = Duration::from_millis(30);
/// What a render's generators follow, so that the same render is the same file.
const RENDER_SEED: u64 = 1;
/// The longest render (seconds): a day of 24 hours with 25 seconds for each.
pub(crate) const MOST_RENDER_SECONDS: f64 = 600.0;
/// The most hours of the day that pass in a render.
pub(crate) const MOST_RENDER_HOURS: u32 = 48;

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
    /// The wind of the moment and the rain there.
    pub air: Air,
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
        sky: &Sky,
    ) -> Surroundings {
        let wave_height = wave_height(&map, sky.weather().now().wind());
        Surroundings {
            map,
            revision,
            east: at.0,
            north: at.1,
            facing_degrees,
            air: sky.air(at),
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

fn kind_name(kind: BedKind) -> &'static str {
    match kind {
        BedKind::Surf => "surf",
        BedKind::Wind => "wind",
        BedKind::Rain => "rain",
        BedKind::Wood => "wood",
        BedKind::Reeds => "reeds",
        BedKind::Stream => "stream",
    }
}

/// The kinds of bed by name, to play one alone.
pub(crate) const KIND_NAMES: [&str; 6] = ["surf", "wind", "rain", "wood", "reeds", "stream"];

pub(crate) fn kind_named(name: &str) -> Option<BedKind> {
    plan::KINDS
        .into_iter()
        .find(|kind| kind_name(*kind) == name)
}

/// The beds as the tools say them.
pub(crate) fn beds_said(beds: &[Bed]) -> Value {
    beds.iter()
        .map(|bed| {
            json!({
                "kind": kind_name(bed.kind),
                "bearing_degrees": rounded(bed.bearing_degrees),
                "width_degrees": rounded(bed.width_degrees),
                "distance_metres": rounded(bed.distance_metres),
                "level_db_a": rounded(bed.level_db_spl),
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
        around.air,
        atrium_earshot::Sea {
            significant_wave_height: around.wave_height,
        },
    )
}

/// The air as the tools say it.
pub(crate) fn air_said(air: Air) -> Value {
    json!({
        "wind_m_s": rounded(air.wind_speed),
        "wind_now_m_s": rounded(air.wind_now),
        "rain_mm_h": hundredths(air.rain),
    })
}

fn rounded(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn hundredths(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// What a render plays: where the listener is, for how long, and how much of the day goes by meanwhile.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RenderRequest {
    pub wav: PathBuf,
    pub seconds: f64,
    /// The hours of the day that go by in those seconds, evenly; with none the day stands still.
    pub hours: u32,
    /// Where the listener is, metres east and north, and the compass bearing they face.
    pub at: (f64, f64),
    pub facing_degrees: f64,
    /// The sea's wave height at the shore, in place of the wind's own.
    pub wave_height: Option<f64>,
    /// The one kind of bed to play, to measure it alone.
    pub only: Option<BedKind>,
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
    let sky = Sky::at_the_start(weather, map.days_since_storm());
    let answer = render(&map, sky, request)?;
    println!("{answer:#}");
    Ok(())
}

/// The listener of a render, for whom time goes by.
struct Standing<'a> {
    map: &'a Arc<TileMap>,
    sky: Sky,
    request: &'a RenderRequest,
}

impl Standing<'_> {
    fn around(&self) -> Surroundings {
        let mut around = Surroundings::new(
            Arc::clone(self.map),
            0,
            self.request.at,
            self.request.facing_degrees,
            &self.sky,
        );
        if let Some(height) = self.request.wave_height {
            around.wave_height = height;
        }
        around
    }

    /// The host is told what is heard now; then a tick goes by, and `hours` of the day.
    fn tick(&mut self, host: &mut Host, hours: f64) -> Surroundings {
        let around = self.around();
        let seconds = TICK.as_secs_f64();
        host.tick(&around, seconds);
        self.sky
            .pass(seconds, hours, self.request.at, self.map.days_since_storm());
        around
    }
}

/// Play what `request` asks of `map` under `sky` on headphones with no device, and write it to its file with a
/// sidecar. Returns the beds at the end, what the session's capture measured of the file, and where the day goes
/// by each hour of it beside the forecast's.
pub(crate) fn render(
    map: &Arc<TileMap>,
    sky: Sky,
    request: &RenderRequest,
) -> Result<Value, String> {
    let seconds = request.seconds;
    if !(seconds > 0.0 && seconds <= MOST_RENDER_SECONDS) {
        return Err(format!(
            "seconds is more than 0 and at most {MOST_RENDER_SECONDS}, not {seconds}"
        ));
    }
    if request.hours > MOST_RENDER_HOURS {
        return Err(format!(
            "at most {MOST_RENDER_HOURS} hours go by in a render, not {}",
            request.hours
        ));
    }
    let folder = request
        .wav
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    let folder = folder
        .canonicalize()
        .map_err(|why| format!("{}: {why}", folder.display()))?;
    let name = request
        .wav
        .file_name()
        .ok_or("the render needs a file name")?;
    let roots = Roots::new(
        Some(assets().to_string_lossy().into_owned()),
        Some(folder.to_string_lossy().into_owned()),
    )
    .map_err(|why| why.to_string())?;

    let mut host = Host::stepped(&assets(), RENDER_SEED)?;
    host.play_only(request.only);
    let from = sky.weather().clone();
    let mut standing = Standing { map, sky, request };
    for _ in 0..(SETTLE_SECONDS / TICK.as_secs_f64()).round() as usize {
        standing.tick(&mut host, 0.0);
        host.engine().advance(TICK.as_secs_f64());
        std::thread::sleep(DESIGN_PAUSE);
    }
    let engine = Arc::clone(host.engine());
    let hours_a_tick = f64::from(request.hours) * TICK.as_secs_f64() / seconds;
    let mut ticks: Vec<(Air, Vec<Bed>)> = Vec::new();
    let (capture, frames) = engine
        .capture_in_steps(
            &roots,
            &json!({"seconds": seconds, "path": folder.join(name)}),
            TICK.as_secs_f64(),
            &mut || {
                let around = standing.tick(&mut host, hours_a_tick);
                ticks.push((around.air, host.beds().to_vec()));
            },
        )
        .map_err(|failure| failure.message)?;
    let around = standing.around();
    let mut answer = json!({
        "beds": beds_said(host.beds()),
        "nearest": nearest_said(&around),
        "air": air_said(around.air),
        "facing_degrees": around.facing_degrees,
        "wave_height_metres": around.wave_height,
        "capture": capture,
    });
    if request.hours > 0 {
        let full_scale = answer["capture"]["full_scale_db_spl"].as_f64();
        answer["by_hour"] = by_hour(&from, &ticks, &frames, hours_a_tick, full_scale);
    }
    Ok(answer)
}

/// The mean of levels as the mean of their powers, in dB; none of nothing.
fn mean_level(powers: impl Iterator<Item = f64>, count: usize) -> Option<f64> {
    let sum: f64 = powers.sum();
    (sum > 0.0).then(|| rounded(10.0 * (sum / count as f64).log10()))
}

fn power(level: f64) -> f64 {
    10.0_f64.powf(level / 10.0)
}

/// What was heard about each hour of a render, from half an hour before it to half an hour after: the forecast's
/// wind, gusts and rain at the hour, the mean wind and rain where the listener stood, each bed's level as
/// `atrium-earshot` said it, all of them together, and the A-weighted level measured of the file.
fn by_hour(
    from: &Running,
    ticks: &[(Air, Vec<Bed>)],
    frames: &[f32],
    hours_a_tick: f64,
    full_scale_db_spl: Option<f64>,
) -> Value {
    const CHANNELS: usize = 2;
    let frames_a_tick = (TICK.as_secs_f64() * f64::from(host::SAMPLE_RATE)).round() as usize;
    let hour_of = |tick: usize| (tick as f64 * hours_a_tick).round() as usize;
    let mut hours = Vec::new();
    let mut first = 0;
    while first < ticks.len() {
        let hour = hour_of(first);
        let count = (first..ticks.len())
            .take_while(|tick| hour_of(*tick) == hour)
            .count();
        let heard = &ticks[first..first + count];
        let samples = |tick: usize| (tick * frames_a_tick * CHANNELS).min(frames.len());
        let played = &frames[samples(first)..samples(first + count)];
        first += count;

        let moment = from.moment().later(hour as f64);
        let forecast = weather_at(moment, from.pins());
        let mean =
            |of: fn(&Air) -> f64| heard.iter().map(|(air, _)| of(air)).sum::<f64>() / count as f64;
        let said: serde_json::Map<String, Value> = KIND_NAMES
            .iter()
            .filter_map(|name| {
                let powers = heard
                    .iter()
                    .flat_map(|(_, beds)| beds)
                    .filter(|bed| kind_name(bed.kind) == *name)
                    .map(|bed| power(bed.level_db_spl));
                Some(((*name).to_owned(), mean_level(powers, count)?.into()))
            })
            .collect();
        let all = heard.iter().flat_map(|(_, beds)| beds);
        let report = analyse(
            &Signal {
                interleaved: played,
                channels: CHANNELS,
                sample_rate: host::SAMPLE_RATE,
                channel_names: Vec::new(),
            },
            &Settings { full_scale_db_spl },
        );
        let ears = report.level.channels.iter().map(|ear| power(ear.laeq));
        hours.push(json!({
            "day": moment.day,
            "time": clock_words(moment.hour),
            "forecast": {
                "wind_m_s": rounded(forecast.wind().speed()),
                "gusts_m_s": rounded(forecast.wind().speed() * forecast.value(Quantity::Gustiness)),
                "rain_mm_h": hundredths(forecast.rain()),
            },
            "there": {
                "wind_m_s": rounded(mean(|air| air.wind_now)),
                "rain_mm_h": hundredths(mean(|air| air.rain)),
            },
            "said_db_a": said,
            "said_together_db_a": mean_level(all.map(|bed| power(bed.level_db_spl)), count),
            "measured_db_a": mean_level(ears, CHANNELS),
        }));
    }
    hours.into()
}
