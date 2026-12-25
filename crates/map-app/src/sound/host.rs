//! The engine the map plays through, and what one tick tells it.
//!
//! On headphones the engine's listener stands where the map's does, at ear height, and faces the same way; on
//! speakers it stays on the seat and the map is put round it ([`Frame`]). A bed is an ambient sound placed
//! [`BED_METRES`] out on its bearing: its level does not fall with distance, so `sound.level` is what is heard.

use std::sync::Arc;

use atrium::config::SceneConfig;
use atrium::plan::conditions_of_weather;
use atrium_earshot::{Bed, BedKind, Earshot, Held, HeldVoices, Voice, VoiceKind};
use atrium_session::{Band, Command, Engine, EngineError, Position, SceneKind, Story, Weather};

use super::output::{Frame, Output};
use super::plan::{Change, Plan};
use super::voices::{Name, VoiceChange, VoicePlan};
use super::{Kind, Surroundings};
use crate::camera::EYE_HEIGHT_METRES;

/// How far out on its bearing a bed is placed: far enough that a step of the listener barely turns
/// it, and nothing else follows from it.
const BED_METRES: f64 = 100.0;
/// How far the listener walks before the beds are placed round the new spot (metres).
const MOVED_METRES: f64 = 1.0;
/// How far the listener walks before the engine is told (metres): a bird two metres off is passed smoothly.
const STEPPED_METRES: f64 = 0.25;
/// How far the engine lets a call fall by its law, in metres: past where the last of them is heard.
const FARTHEST_METRES: f32 = 2_000.0;
/// How much more full scale is than in the engine's own empty scene, in dB: the surf of a gale at the water's edge is over
/// 90 dB(A), and its bass reached the soft clip without it. Everything plays so much softer at the same volume.
const HEADROOM_DECIBELS: f32 = 6.0;
/// The smallest turn of the head that is sent (degrees).
const TURNED_DEGREES: f64 = 2.0;
/// The smallest changes of the wind's and the rain's conditions, 0 to 1, that are sent. The engine hands a
/// generator nothing of a hundredth or less, so rain that falls is never told as less than its step either: a
/// drizzle would be silent.
const WIND_STEP: f32 = 0.02;
const RAIN_STEP: f32 = 0.015;
const DAYLIGHT_STEP: f32 = 0.02;
/// The height of the sun, in degrees, at which the daylight's condition is 0, and at which it is 1: the end of nautical
/// dusk and the horizon, so that the birds are nearly at their full song in the dusk before sunrise, as they are, and
/// frogs and crickets at theirs at night. By choice.
const DARK_DEGREES: f64 = -12.0;
const LIGHT_DEGREES: f64 = 0.0;
/// Every move of the map's engine is one step of one gesture, so its undo history does not grow.
const GESTURE: &str = "map";
/// The rate and block of a stepped host.
pub(crate) const SAMPLE_RATE: u32 = 48_000;
const BLOCK_FRAMES: usize = 512;

/// The preset a bed plays and the table of its offsets. The winds are those of the open
/// field, the canopy and the stems with their own gusts taken out: the gusts are the weather's.
fn preset(kind: BedKind) -> (&'static str, &'static [(f32, f32)]) {
    match kind {
        BedKind::Surf => ("sources/water/synth-waves.yaml", &SURF_OFFSETS),
        BedKind::Wind => ("sources/weather/wind/even-wind.yaml", &WIND_OFFSETS),
        BedKind::Rain => ("sources/weather/synth-rain-v2.yaml", &RAIN_OFFSETS),
        BedKind::Wood => ("sources/weather/wind/even-canopy-wind.yaml", &WOOD_OFFSETS),
        // No reed sound: the wind over stems of grass is the nearest there is.
        BedKind::Reeds => ("sources/weather/wind/even-soft-wind.yaml", &REED_OFFSETS),
        BedKind::Stream => ("sources/water/stream.yaml", &STREAM_OFFSETS),
    }
}

/// The rests of a gull between its calls, in seconds, in place of its preset's 25 to 50, by choice. A sound opens with
/// a part of its longest rest, the same part each time it is added to a world, and a gull is over a place for 20 to
/// 45 s: with the preset's, more than half of the worlds would have gulls that never call.
const GULL_RESTS: (f32, f32) = (10.0, 15.0);

/// The preset a voice plays, and how much its A-weighted level is over its plain one, in dB, measured on its
/// recordings (the mean of them, over the stretches that sound): `sound.level` is the plain one.
fn voice_preset(kind: VoiceKind) -> (&'static str, f64) {
    match kind {
        VoiceKind::Gull => ("sources/creatures/seagull.yaml", 0.6),
        VoiceKind::Blackbird => ("sources/creatures/birds/blackbird.yaml", 1.2),
        VoiceKind::Robin => ("sources/creatures/birds/robin.yaml", 0.8),
        VoiceKind::BlueTit => ("sources/creatures/birds/blue-tit.yaml", 0.3),
        VoiceKind::Dunnock => ("sources/creatures/birds/dunnock.yaml", 0.5),
        VoiceKind::Frog => ("sources/creatures/frog.yaml", 1.0),
        VoiceKind::Cricket => ("sources/creatures/cricket.yaml", -1.4),
    }
}

/// What has to be added to a bed's dB(A) to get the `sound.level` that plays it at that level on
/// headphones when it is before the listener, by the wind's condition of 0 to 1 (the rain's by the rain's).
/// Measured on a stepped render of each preset (`measure_the_offsets` in the tests), since `sound.level` is
/// unweighted and a generator's own loudness follows the weather: the field wind grows with the square of its
/// speed, the waves crash more often. A preset whose sound changes has to be measured again: the level tests of
/// this module fail then.
const SURF_OFFSETS: [(f32, f32); 3] = [(0.0, 8.0), (0.4, 7.4), (1.0, 6.1)];
const WIND_OFFSETS: [(f32, f32); 9] = [
    (0.0, 3.0),
    (0.1, -4.2),
    (0.2, -9.5),
    (0.3, -13.7),
    (0.4, -17.1),
    (0.5, -20.1),
    (0.6, -22.8),
    (0.8, -27.4),
    (1.0, -31.2),
];
const RAIN_OFFSETS: [(f32, f32); 16] = [
    (0.015, 21.6),
    (0.03, 17.6),
    (0.05, 14.6),
    (0.07, 13.0),
    (0.1, 11.2),
    (0.15, 9.1),
    (0.2, 7.7),
    (0.25, 6.1),
    (0.3, 3.5),
    (0.4, 1.9),
    (0.5, 0.9),
    (0.6, 0.6),
    (0.7, 0.0),
    (0.8, 0.4),
    (0.9, 1.2),
    (1.0, 3.1),
];
const WOOD_OFFSETS: [(f32, f32); 9] = [
    (0.0, 2.4),
    (0.1, -2.2),
    (0.2, -5.7),
    (0.3, -8.3),
    (0.4, -10.6),
    (0.5, -12.4),
    (0.6, -14.1),
    (0.8, -16.6),
    (1.0, -18.6),
];
const REED_OFFSETS: [(f32, f32); 3] = [(0.0, 0.3), (0.4, -0.6), (1.0, -1.7)];
/// A recording: no weather moves it.
const STREAM_OFFSETS: [(f32, f32); 1] = [(0.0, -0.5)];

/// The value of `table` at `at`, straight between its points and level beyond them.
fn along(table: &[(f32, f32)], at: f32) -> f32 {
    let after = table.partition_point(|(point, _)| *point < at);
    match (
        after.checked_sub(1).map(|before| table[before]),
        table.get(after),
    ) {
        (Some((from, low)), Some(&(to, high))) => low + (high - low) * (at - from) / (to - from),
        (Some((_, last)), None) => last,
        (None, Some(&(_, first))) => first,
        (None, None) => 0.0,
    }
}

/// The offset of `kind` at a condition of 0 to 1: the rain's for the rain, the wind's for the rest.
pub(crate) fn offset(kind: BedKind, condition: f32) -> f32 {
    along(preset(kind).1, condition)
}

/// A bed as the engine holds it.
#[derive(Debug, Clone)]
struct Playing {
    kind: BedKind,
    sound: String,
    bearing: f64,
    /// The bed's level as last told, dB(A).
    level: f64,
    /// Not yet put at its bearing.
    unplaced: bool,
}

/// A voice as the engine holds it.
#[derive(Debug, Clone)]
struct Calling {
    name: Name,
    sound: String,
    /// Where it was last said to be: metres east, north and over the ground.
    place: [f64; 3],
}

/// What the engine was last told of the listener and the weather.
#[derive(Debug, Clone, Copy, Default)]
struct Told {
    stands: Option<(f64, f64)>,
    /// Where the listener was when the beds were last placed.
    beds_round: Option<(f64, f64)>,
    facing: Option<f64>,
    /// Wind, rain and daylight conditions, and the bearing the wind comes from, as the engine has it.
    weather: Option<(f32, f32, f32, f64)>,
}

pub(crate) struct Host {
    engine: Arc<Engine>,
    output: Output,
    /// Where the engine's listener is before it is moved: on speakers, always.
    seat: (f64, f64),
    /// What can be heard of the map at a revision.
    earshot: Option<(u64, Earshot)>,
    /// Which wood, reeds and water were heard at the last tick.
    held: Held,
    held_voices: HeldVoices,
    plan: Plan,
    playing: Vec<Playing>,
    voice_plan: VoicePlan,
    calling: Vec<Calling>,
    told: Told,
    beds: Vec<Bed>,
    voices: Vec<Voice>,
    /// The one kind that is played, to measure it alone; all of them without.
    only: Option<Kind>,
}

pub(super) fn scene(assets: &std::path::Path) -> SceneConfig {
    let mut scene = SceneConfig::empty(SceneKind::Nature.into()).with_assets(assets);
    scene.distance_model.max_distance = FARTHEST_METRES;
    scene.normalization.spl_reference += HEADROOM_DECIBELS;
    scene.listener.position[2] = EYE_HEIGHT_METRES as f32;
    scene
}

impl Host {
    /// On the sound device. The only place the map app opens one.
    pub(crate) fn on_device(assets: &std::path::Path, output: Output) -> Result<Host, String> {
        let host = Host::new(Engine::on_device(scene(assets)), output)?;
        let device = host.engine.output_device();
        if device.channels < output.channels() {
            return Err(format!(
                "no sound: {} plays {} channels, and {} needs {}",
                device.name,
                device.channels,
                output.name(),
                output.channels()
            ));
        }
        Ok(host)
    }

    /// With no device: time moves only as the engine is advanced. What the generators draw
    /// follows from `seed`, so a render can be made again.
    pub(crate) fn stepped(
        assets: &std::path::Path,
        output: Output,
        seed: u64,
    ) -> Result<Host, String> {
        let mut document = scene(assets);
        document.seed = Some(seed);
        Host::new(Engine::stepped(document, SAMPLE_RATE, BLOCK_FRAMES), output)
    }

    fn new(engine: Result<Arc<Engine>, EngineError>, output: Output) -> Result<Host, String> {
        let engine = engine.map_err(said)?;
        engine
            .execute(Command::OutputListen {
                setup: Some(output.setup()),
                play_on: None,
            })
            .map_err(said)?;
        let seat = engine.scene().listener;
        Ok(Host {
            engine,
            output,
            seat: (f64::from(seat.x), f64::from(seat.y)),
            earshot: None,
            held: Held::default(),
            held_voices: HeldVoices::default(),
            plan: Plan::default(),
            playing: Vec::new(),
            voice_plan: VoicePlan::default(),
            calling: Vec::new(),
            told: Told::default(),
            beds: Vec::new(),
            voices: Vec::new(),
            only: None,
        })
    }

    /// Play only that kind, or all.
    pub(crate) fn play_only(&mut self, only: Option<Kind>) {
        self.only = only;
    }

    /// The engine, to measure what it plays.
    pub(crate) fn engine(&self) -> &Arc<Engine> {
        &self.engine
    }

    /// The beds heard at the last tick, loudest first.
    pub(crate) fn beds(&self) -> &[Bed] {
        &self.beds
    }

    /// The voices heard at the last tick, loudest first.
    pub(crate) fn voices(&self) -> &[Voice] {
        &self.voices
    }

    /// Tell the engine what changed in `seconds`. A command it refuses is said and dropped.
    pub(crate) fn tick(&mut self, around: &Surroundings, seconds: f64) {
        if self
            .earshot
            .as_ref()
            .is_none_or(|(revision, _)| *revision != around.revision)
        {
            self.earshot = Some((around.revision, Earshot::new(&around.map)));
        }
        if let Some((_, earshot)) = &self.earshot {
            let (listener, air) = (around.listener(), around.air);
            self.beds = earshot.follow(listener, air, around.sea(), &mut self.held);
            self.voices = earshot.voices(
                listener,
                air,
                around.sun_degrees,
                &around.callers(),
                &self.beds,
                &mut self.held_voices,
            );
        }
        if let Some(only) = self.only {
            self.beds.retain(|bed| Kind::Bed(bed.kind) == only);
            self.voices
                .retain(|voice| Kind::Voice(voice.caller.kind) == only);
        }

        let beds_moved = self.tell_listener(around);
        let weather_changed = self.tell_weather(around);
        // A new sound is put at its bearing a tick after it is made: the audio thread takes a new
        // sound and a command apart, and a command sent with it could reach the voice before it.
        for index in 0..self.playing.len() {
            if beds_moved || self.playing[index].unplaced {
                self.playing[index].unplaced = false;
                self.place(index);
            }
        }
        for change in self.plan.step(&self.beds, seconds) {
            self.apply(change);
        }
        for change in self.voice_plan.step(&self.voices, seconds) {
            self.apply_to_a_voice(change);
        }
        // the generators' own loudness follows the weather, so their levels are set again
        if weather_changed {
            for index in 0..self.playing.len() {
                self.tell_level(index);
            }
        }
    }

    /// How the map lies in the engine now.
    fn frame(&self) -> Frame {
        match self.output {
            Output::Headphones => Frame::MAP,
            Output::Surround51 => Frame::round_a_seat(
                self.seat,
                self.told.stands.unwrap_or_default(),
                self.told.facing.unwrap_or_default(),
            ),
        }
    }

    /// Where the listener stands and faces: on headphones the engine's listener is told, on speakers the calls are
    /// put round the seat again. Whether the beds have to be placed again.
    fn tell_listener(&mut self, around: &Surroundings) -> bool {
        let from = |told: Option<(f64, f64)>| {
            told.map_or(f64::INFINITY, |(east, north)| {
                (around.east - east).hypot(around.north - north)
            })
        };
        let moved = from(self.told.beds_round) >= MOVED_METRES;
        if moved {
            self.told.beds_round = Some((around.east, around.north));
        }
        let stepped = moved || from(self.told.stands) >= STEPPED_METRES;
        if stepped {
            self.told.stands = Some((around.east, around.north));
        }
        let turned = self
            .told
            .facing
            .is_none_or(|facing| apart(facing, around.facing_degrees) >= TURNED_DEGREES);
        if turned {
            self.told.facing = Some(around.facing_degrees);
        }
        match self.output {
            Output::Headphones => {
                if stepped {
                    self.execute(Command::ListenerPosition {
                        position: point(around.east, around.north),
                    });
                }
                if turned {
                    let (sine, cosine) = around.facing_degrees.to_radians().sin_cos();
                    self.execute(Command::ListenerFacing {
                        facing: Position {
                            x: sine as f32,
                            y: cosine as f32,
                            z: 0.0,
                        },
                    });
                }
                moved
            }
            Output::Surround51 => {
                if stepped || turned {
                    for calling in &self.calling {
                        self.execute(Command::SoundPosition {
                            sound: calling.sound.clone(),
                            position: self.frame().place(calling.place),
                        });
                    }
                }
                // a bed is told by its bearing alone, which a step does not change
                turned
            }
        }
    }

    /// Whether the weather was told.
    fn tell_weather(&mut self, around: &Surroundings) -> bool {
        let (wind, rain) =
            conditions_of_weather(around.air.wind_speed as f32, around.air.rain as f32);
        let rain = if rain > 0.0 { rain.max(RAIN_STEP) } else { 0.0 };
        let from = self.frame().bearing(around.air.wind_from_degrees);
        let daylight = ((around.sun_degrees - DARK_DEGREES) / (LIGHT_DEGREES - DARK_DEGREES))
            .clamp(0.0, 1.0) as f32;
        let changed =
            self.told
                .weather
                .is_none_or(|(told_wind, told_rain, told_daylight, told)| {
                    (wind - told_wind).abs() >= WIND_STEP
                        || (rain - told_rain).abs() >= RAIN_STEP
                        || (daylight - told_daylight).abs() >= DAYLIGHT_STEP
                        || apart(told, from) >= TURNED_DEGREES
                });
        if !changed {
            return false;
        }
        self.told.weather = Some((wind, rain, daylight, from));
        let held = |value: f32| Band {
            low: value,
            high: value,
        };
        self.execute(Command::SceneWeather {
            weather: Weather {
                story: Story::Held,
                wind: held(wind),
                rain: held(rain),
                storm: held(0.0),
                daylight: held(daylight),
                wind_from: from as f32,
            },
        });
        true
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Add {
                kind,
                level,
                bearing,
                width,
            } => self.add(kind, level, bearing, width),
            Change::Remove(kind) => {
                if let Some(index) = self.index_of(kind) {
                    let sound = self.playing.remove(index).sound;
                    self.execute(Command::SoundRemove { sound });
                }
            }
            Change::Level(kind, level) => {
                if let Some(index) = self.index_of(kind) {
                    self.playing[index].level = level;
                    self.tell_level(index);
                }
            }
            Change::Bearing(kind, bearing) => {
                if let Some(index) = self.index_of(kind) {
                    self.playing[index].bearing = bearing;
                    self.place(index);
                }
            }
            Change::Width(kind, width) => {
                if let Some(index) = self.index_of(kind) {
                    self.execute(Command::SoundArc {
                        sound: self.playing[index].sound.clone(),
                        degrees: width as f32,
                    });
                }
            }
        }
    }

    fn apply_to_a_voice(&mut self, change: VoiceChange) {
        match change {
            VoiceChange::Add { name, level, place } => {
                let added = self.execute(Command::SoundAdd {
                    preset: voice_preset(name.0).0.into(),
                    position: Some(self.frame().place(place)),
                });
                if let Some(sound) = added {
                    if name.0 == VoiceKind::Gull {
                        self.execute(Command::SoundGap {
                            sound: sound.clone(),
                            shortest: GULL_RESTS.0,
                            longest: GULL_RESTS.1,
                        });
                    }
                    self.calling.push(Calling { name, sound, place });
                    self.tell_voice_level(name, level);
                }
            }
            VoiceChange::Remove(name) => {
                if let Some(index) = self.calling.iter().position(|one| one.name == name) {
                    let sound = self.calling.swap_remove(index).sound;
                    self.execute(Command::SoundRemove { sound });
                }
            }
            VoiceChange::Level(name, level) => self.tell_voice_level(name, level),
            VoiceChange::Move(name, place) => {
                let position = self.frame().place(place);
                if let Some(calling) = self.calling.iter_mut().find(|one| one.name == name) {
                    calling.place = place;
                    let sound = calling.sound.clone();
                    self.execute(Command::SoundPosition { sound, position });
                }
            }
        }
    }

    /// The level of a voice at 1 m, given in dB(A).
    fn tell_voice_level(&self, name: Name, level: f64) {
        if let Some(calling) = self.calling.iter().find(|one| one.name == name) {
            self.execute(Command::SoundLevel {
                sound: calling.sound.clone(),
                level_db: (level - voice_preset(name.0).1) as f32,
            });
        }
    }

    fn index_of(&self, kind: BedKind) -> Option<usize> {
        self.playing.iter().position(|playing| playing.kind == kind)
    }

    fn tell_level(&self, index: usize) {
        let playing = &self.playing[index];
        self.execute(Command::SoundLevel {
            sound: playing.sound.clone(),
            level_db: self.sound_level(playing.kind, playing.level),
        });
    }

    /// The `sound.level` that plays a bed of `kind` at `level` dB(A) in the weather last told.
    fn sound_level(&self, kind: BedKind, level: f64) -> f32 {
        let (wind, rain, ..) = self.told.weather.unwrap_or_default();
        let condition = if kind == BedKind::Rain { rain } else { wind };
        level as f32 + offset(kind, condition)
    }

    /// A new ambient sound of the bed's preset. Its level and width are set before it is made
    /// ambient, which builds it again with them.
    fn add(&mut self, kind: BedKind, level: f64, bearing: f64, width: f64) {
        // always added at the same spot, so the generator's preview is made once
        let added = self.execute(Command::SoundAdd {
            preset: preset(kind).0.into(),
            position: Some(point(0.0, 0.0)),
        });
        let Some(sound) = added else {
            return;
        };
        self.execute(Command::SoundLevel {
            sound: sound.clone(),
            level_db: self.sound_level(kind, level),
        });
        self.execute(Command::SoundArc {
            sound: sound.clone(),
            degrees: width as f32,
        });
        self.execute(Command::SoundAmbient {
            sound: sound.clone(),
            ambient: true,
        });
        self.playing.push(Playing {
            kind,
            sound,
            bearing,
            level,
            unplaced: true,
        });
    }

    fn place(&mut self, index: usize) {
        let Some((east, north)) = self.told.stands else {
            return;
        };
        let playing = &self.playing[index];
        let (sine, cosine) = playing.bearing.to_radians().sin_cos();
        let command = Command::SoundPosition {
            sound: playing.sound.clone(),
            position: self.frame().place([
                east + BED_METRES * sine,
                north + BED_METRES * cosine,
                EYE_HEIGHT_METRES,
            ]),
        };
        self.execute(command);
    }

    /// The id of what `command` made, if it made something.
    fn execute(&self, command: Command) -> Option<String> {
        match self.engine.execute_merged(command, GESTURE.into()) {
            Ok(outcome) => outcome.created,
            Err(error) => {
                eprintln!("atrium-map: sound: {error}");
                None
            }
        }
    }
}

/// The degrees between two compass bearings, 0 to 180.
fn apart(one: f64, other: f64) -> f64 {
    ((other - one + 180.0).rem_euclid(360.0) - 180.0).abs()
}

/// A point of the map as the engine takes it: metres east and north, at ear height.
fn point(east: f64, north: f64) -> Position {
    Frame::MAP.place([east, north, EYE_HEIGHT_METRES])
}

fn said(error: EngineError) -> String {
    format!("no sound: {error}")
}
