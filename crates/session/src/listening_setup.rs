//! A listening setup: how the listener wants scenes to sound, kept by the
//! app and used for every scene. A scene describes the scene; where the
//! speakers stand belongs to the room they stand in, so it is the
//! listener's, not the scene file's (whose `speakers` section is what
//! "Scene's own" plays, and the CLI's).
//!
//! A setup is an output mode (headphones, a speaker layout, or the scene's
//! own), a renderer, and for speakers a room: its size, the seat, and where
//! each speaker stands, kept for each layout, so switching a room from 5.1
//! to stereo finds the stereo pair where it was placed. It also keeps the
//! calibration and head tracker the app applies with it. Where the sound
//! goes (this computer or a receiver) is not part of it: that is chosen on
//! its own (`output.listen`'s `play_on`).
//!
//! Positions are in metres in the room: from its middle on the floor, x to
//! the right, y towards the front wall (where the screen is), z up. The
//! engine takes them relative to the seat, which the scene's listener is.

use atrium::config::SceneConfig;
use atrium_core::speaker::{ChannelMode as EngineChannelMode, RenderMode as EngineRenderMode};

use crate::head_tracking::HeadTracker;
use crate::output::{ChannelMode, RenderMode};

/// What the setup plays on: headphones, one of the speaker layouts, or the
/// scene file's own speakers.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Enum,
)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    /// Two ears, rendered binaurally; the room plays no part.
    Headphones,
    Stereo,
    /// A stereo pair and a subwoofer.
    Stereo21,
    Quad,
    Surround51,
    /// The speakers and renderer the scene file names.
    ScenesOwn,
}

impl OutputMode {
    /// The speaker layout it places in a room; none for headphones and the
    /// scene's own.
    pub fn speaker_layout(self) -> Option<ChannelMode> {
        match self {
            Self::Stereo => Some(ChannelMode::Stereo),
            Self::Stereo21 => Some(ChannelMode::Stereo21),
            Self::Quad => Some(ChannelMode::Quad),
            Self::Surround51 => Some(ChannelMode::Surround51),
            Self::Headphones | Self::ScenesOwn => None,
        }
    }
}

/// How the scene is drawn onto the output mode's speakers.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Enum,
)]
#[serde(rename_all = "snake_case")]
pub enum Renderer {
    /// The one that suits the output mode ([`automatic_renderer`]).
    Automatic,
    Binaural,
    Dbap,
    Vbap,
    WorldLocked,
    Ambisonic,
}

impl Renderer {
    /// Every renderer, in the order a listener is offered them.
    pub const ALL: [Renderer; 6] = [
        Renderer::Automatic,
        Renderer::Binaural,
        Renderer::Dbap,
        Renderer::Vbap,
        Renderer::WorldLocked,
        Renderer::Ambisonic,
    ];

    /// The engine's render mode; none for Automatic, which depends on the
    /// output mode.
    fn render_mode(self) -> Option<RenderMode> {
        match self {
            Self::Automatic => None,
            Self::Binaural => Some(RenderMode::Hrtf),
            Self::Dbap => Some(RenderMode::Dbap),
            Self::Vbap => Some(RenderMode::Vbap),
            Self::WorldLocked => Some(RenderMode::WorldLocked),
            Self::Ambisonic => Some(RenderMode::Ambisonics),
        }
    }
}

/// A point in the room (metres): from its middle on the floor, x to the
/// right, y towards the front wall, z up.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Record,
)]
pub struct RoomPoint {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// The room's inside (metres).
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Record,
)]
pub struct Room {
    /// Wall to wall, left to right.
    pub width: f32,
    /// Front wall to back wall.
    pub depth: f32,
    pub height: f32,
}

/// Which speaker it is: the engine's output channel follows from it.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Enum,
)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerChannel {
    Left,
    Right,
    Centre,
    Subwoofer,
    LeftSurround,
    RightSurround,
}

impl SpeakerChannel {
    /// The engine's output channel: 5.1's order (L, R, C, LFE, Ls, Rs),
    /// which stereo, 2.1 and quad use the slots of.
    pub fn output_channel(self) -> u8 {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Centre => 2,
            Self::Subwoofer => 3,
            Self::LeftSurround => 4,
            Self::RightSurround => 5,
        }
    }

    /// What a listener calls it: "left surround".
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Centre => "centre",
            Self::Subwoofer => "subwoofer",
            Self::LeftSurround => "left surround",
            Self::RightSurround => "right surround",
        }
    }

    /// The speakers a layout has, in output order.
    pub fn of(layout: ChannelMode) -> &'static [SpeakerChannel] {
        use SpeakerChannel::*;
        match layout {
            ChannelMode::Stereo => &[Left, Right],
            ChannelMode::Stereo21 => &[Left, Right, Subwoofer],
            ChannelMode::Quad => &[Left, Right, LeftSurround, RightSurround],
            ChannelMode::Surround51 => {
                &[Left, Right, Centre, Subwoofer, LeftSurround, RightSurround]
            }
        }
    }

    /// Where the default puts it, in degrees from straight ahead, clockwise
    /// (to the right) positive: ITU-R BS.775 for 5.1, ±45°/±135° for quad,
    /// the stereo triangle's ±30°.
    fn default_bearing(self, layout: ChannelMode) -> f32 {
        let (front, surround) = match layout {
            ChannelMode::Quad => (45.0, 135.0),
            ChannelMode::Stereo | ChannelMode::Stereo21 | ChannelMode::Surround51 => (30.0, 110.0),
        };
        match self {
            Self::Left => -front,
            Self::Right => front,
            Self::Centre => 0.0,
            // Beside the left front, nearer the wall; where it stands is
            // barely heard.
            Self::Subwoofer => -front + 10.0,
            Self::LeftSurround => -surround,
            Self::RightSurround => surround,
        }
    }
}

/// One speaker where it stands.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Record,
)]
pub struct PlacedSpeaker {
    pub channel: SpeakerChannel,
    pub position: RoomPoint,
}

/// A layout's speakers as they were placed in the room.
#[derive(
    Debug,
    Clone,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Record,
)]
pub struct SpeakerPlacement {
    pub layout: ChannelMode,
    /// One for each of the layout's speakers.
    pub speakers: Vec<PlacedSpeaker>,
}

/// What a speaker is from the seat: the way a listener checks a setup
/// against a standard.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct SpeakerBearing {
    pub channel: SpeakerChannel,
    /// Degrees from straight ahead, clockwise (to the right) positive,
    /// −180 to 180.
    pub azimuth_degrees: f32,
    /// Degrees above the ears (below negative).
    pub elevation_degrees: f32,
    /// Metres from the ears.
    pub distance: f32,
}

/// How the listener wants scenes to sound.
#[derive(
    Debug,
    Clone,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    uniffi::Record,
)]
pub struct ListeningSetup {
    /// What the listener calls it ("Living room").
    pub name: String,
    pub output_mode: OutputMode,
    pub renderer: Renderer,
    /// The room, shared by every layout placed in it; unused by headphones
    /// and the scene's own.
    pub room: Room,
    /// Where the listener's ears are.
    pub seat: RoomPoint,
    /// The layouts placed by hand, at most one each; a layout without one
    /// stands where [`setup_default_speakers`] puts it.
    pub placements: Vec<SpeakerPlacement>,
    /// How loud the output plays full scale (dB SPL), which the app tells
    /// the engine (`output.calibration`); none plays the scene's own level.
    pub calibration: Option<f32>,
    /// The head tracker the app switches on with it; for headphones.
    pub head_tracker: Option<HeadTracker>,
}

/// The ears' height when seated (m).
const SEATED_EARS: f32 = 1.2;

/// The room a new setup starts in when none is given: a living room.
pub const LIVING_ROOM: Room = Room {
    width: 5.0,
    depth: 6.0,
    height: 2.6,
};

/// How far the default speakers stand from the seat at most (m), and how
/// close to a wall at least.
const DEFAULT_RADIUS: f32 = 2.5;
const WALL_CLEARANCE: f32 = 0.3;

/// The seat a room starts with: in the middle, a little towards the back.
fn default_seat(room: Room) -> RoomPoint {
    RoomPoint {
        x: 0.0,
        y: -0.1 * room.depth,
        z: SEATED_EARS.min(room.height),
    }
}

/// Speakers for `output_mode` in `room`, called `name`: the seat a little
/// behind the middle, the speakers where the standard puts them, Automatic
/// rendering, no calibration.
#[uniffi::export]
pub fn setup_for_speakers(name: String, output_mode: OutputMode, room: Room) -> ListeningSetup {
    ListeningSetup {
        name,
        output_mode,
        renderer: Renderer::Automatic,
        room,
        seat: default_seat(room),
        placements: Vec::new(),
        calibration: None,
        head_tracker: None,
    }
}

/// Headphones called `name`, rendered binaurally.
#[uniffi::export]
pub fn setup_for_headphones(name: String) -> ListeningSetup {
    ListeningSetup {
        output_mode: OutputMode::Headphones,
        ..setup_for_speakers(name, OutputMode::Headphones, LIVING_ROOM)
    }
}

/// Where `layout`'s speakers stand in `setup`'s room by default: on a
/// circle round the seat at ear height, at the standard's angles, as large
/// as the room allows.
#[uniffi::export]
pub fn setup_default_speakers(setup: &ListeningSetup, layout: ChannelMode) -> Vec<PlacedSpeaker> {
    let ListeningSetup { room, seat, .. } = *setup;
    // The circle fits between the seat and the nearest wall.
    let room_radius = (0.5 * room.width - seat.x.abs())
        .min(0.5 * room.depth - seat.y)
        .min(0.5 * room.depth + seat.y)
        - WALL_CLEARANCE;
    let radius = DEFAULT_RADIUS.min(room_radius).max(0.5);
    SpeakerChannel::of(layout)
        .iter()
        .map(|&channel| {
            let bearing = channel.default_bearing(layout).to_radians();
            let low = channel == SpeakerChannel::Subwoofer;
            PlacedSpeaker {
                channel,
                position: RoomPoint {
                    x: seat.x + radius * bearing.sin(),
                    y: seat.y + radius * bearing.cos(),
                    z: if low { 0.3 } else { seat.z },
                },
            }
        })
        .collect()
}

/// Where `layout`'s speakers stand in `setup`: as placed, or by default.
#[uniffi::export]
pub fn setup_speakers(setup: &ListeningSetup, layout: ChannelMode) -> Vec<PlacedSpeaker> {
    setup.speakers(layout)
}

/// Where each of `speakers` is from `setup`'s seat.
#[uniffi::export]
pub fn setup_bearings(setup: &ListeningSetup, speakers: Vec<PlacedSpeaker>) -> Vec<SpeakerBearing> {
    speakers
        .iter()
        .map(|speaker| {
            let [x, y, z] = setup.seen_from_seat(speaker.position);
            let across = x.hypot(y);
            SpeakerBearing {
                channel: speaker.channel,
                azimuth_degrees: x.atan2(y).to_degrees(),
                elevation_degrees: z.atan2(across).to_degrees(),
                distance: across.hypot(z),
            }
        })
        .collect()
}

/// Why `setup` cannot be played, in the words `output.listen` would refuse
/// it with, or none when it can: for an editor to check any setup, not only
/// the one playing.
#[uniffi::export]
pub fn setup_check(setup: &ListeningSetup) -> Option<String> {
    setup.check().err()
}

/// Why `renderer` cannot draw `output_mode`, or none when it can: what a
/// greyed-out renderer says.
#[uniffi::export]
pub fn renderer_refusal(output_mode: OutputMode, renderer: Renderer) -> Option<String> {
    let render_mode = renderer.render_mode()?;
    let refusal = |reason: &str| Some(reason.to_owned());
    match (output_mode, render_mode) {
        (OutputMode::ScenesOwn, _) => refusal("the scene chooses its own renderer"),
        (OutputMode::Headphones, RenderMode::Hrtf) => None,
        (OutputMode::Headphones, _) => refusal("headphones are rendered binaurally"),
        (_, RenderMode::Hrtf) => refusal("binaural is for headphones"),
        (mode, render_mode) => {
            let layout = mode.speaker_layout().expect("a speaker layout");
            if EngineChannelMode::valid_for(render_mode.into()).contains(&layout.into()) {
                None
            } else {
                refusal("VBAP needs three or more speakers round the seat")
            }
        }
    }
}

/// The renderer Automatic stands for on `output_mode`: binaural on
/// headphones, panning by distance for a pair (panning between the nearest
/// two cannot place anything between two speakers that is not on the line
/// joining them), panning between the nearest pair round the listener for
/// three or more. None for the scene's own, which names its own.
#[uniffi::export]
pub fn automatic_renderer(output_mode: OutputMode) -> Option<RenderMode> {
    match output_mode {
        OutputMode::Headphones => Some(RenderMode::Hrtf),
        OutputMode::Stereo | OutputMode::Stereo21 => Some(RenderMode::Dbap),
        OutputMode::Quad | OutputMode::Surround51 => Some(RenderMode::Vbap),
        OutputMode::ScenesOwn => None,
    }
}

impl ListeningSetup {
    /// Where `layout`'s speakers stand: as placed, or by default.
    pub fn speakers(&self, layout: ChannelMode) -> Vec<PlacedSpeaker> {
        self.placements
            .iter()
            .find(|placement| placement.layout == layout)
            .map_or_else(
                || setup_default_speakers(self, layout),
                |placement| placement.speakers.clone(),
            )
    }

    /// The speakers `layout` plays from. Narrowed to stereo from a larger
    /// layout with no stereo pair placed, the pair is that layout's left
    /// and right: the same two speakers in the room.
    fn played_speakers(&self, layout: ChannelMode) -> Vec<PlacedSpeaker> {
        let placed = |layout| {
            self.placements
                .iter()
                .any(|placement| placement.layout == layout)
        };
        match self.output_mode.speaker_layout() {
            Some(chosen)
                if layout == ChannelMode::Stereo && chosen != layout && !placed(layout) =>
            {
                self.speakers(chosen)
                    .into_iter()
                    .filter(|speaker| {
                        matches!(
                            speaker.channel,
                            SpeakerChannel::Left | SpeakerChannel::Right
                        )
                    })
                    .collect()
            }
            _ => self.speakers(layout),
        }
    }

    /// The render mode it plays with: the chosen one, or Automatic's.
    pub fn render_mode(&self) -> Option<RenderMode> {
        self.renderer
            .render_mode()
            .or_else(|| automatic_renderer(self.output_mode))
    }

    /// `point` from the seat, as the engine places speakers: x right, y
    /// forward, z up.
    fn seen_from_seat(&self, point: RoomPoint) -> [f32; 3] {
        [
            point.x - self.seat.x,
            point.y - self.seat.y,
            point.z - self.seat.z,
        ]
    }

    /// Whether the setup can be played: a name, a renderer that can draw its
    /// output mode, and for speakers a room of some size with the seat and
    /// every placed speaker inside it, each layout placed with exactly its
    /// speakers, none on the seat.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("name the setup".into());
        }
        if let Some(reason) = renderer_refusal(self.output_mode, self.renderer) {
            return Err(reason);
        }
        if let Some(level) = self.calibration {
            let (quietest, loudest) = crate::commands::DEVICE_FULL_SCALE_RANGE;
            if !(quietest..=loudest).contains(&level) {
                return Err(format!(
                    "the calibration must be {quietest} to {loudest} dB SPL, not {level}"
                ));
            }
        }
        if self.output_mode.speaker_layout().is_none() {
            return Ok(());
        }
        let Room {
            width,
            depth,
            height,
        } = self.room;
        for (what, size) in [("width", width), ("depth", depth), ("height", height)] {
            if !(0.5..=100.0).contains(&size) {
                return Err(format!(
                    "the room's {what} must be 0.5 to 100 m, not {size}"
                ));
            }
        }
        if !self.inside(self.seat) {
            return Err("the seat is outside the room".into());
        }
        for (index, placement) in self.placements.iter().enumerate() {
            if self.placements[..index]
                .iter()
                .any(|earlier| earlier.layout == placement.layout)
            {
                return Err(format!(
                    "the {} speakers are placed twice",
                    layout_name(placement.layout)
                ));
            }
            self.check_placement(placement.layout, &placement.speakers)?;
        }
        Ok(())
    }

    /// Whether `point` is inside the room.
    fn inside(&self, point: RoomPoint) -> bool {
        let Room {
            width,
            depth,
            height,
        } = self.room;
        point.x.abs() <= 0.5 * width + 1e-3
            && point.y.abs() <= 0.5 * depth + 1e-3
            && (-1e-3..=height + 1e-3).contains(&point.z)
    }

    /// Whether `speakers` are `layout`'s, each once, inside the room and off
    /// the seat.
    fn check_placement(
        &self,
        layout: ChannelMode,
        speakers: &[PlacedSpeaker],
    ) -> Result<(), String> {
        let name = layout_name(layout);
        let wanted = SpeakerChannel::of(layout);
        for channel in wanted {
            let count = speakers
                .iter()
                .filter(|speaker| speaker.channel == *channel)
                .count();
            if count != 1 {
                return Err(format!(
                    "{name} has one {} speaker, not {count}",
                    channel.label()
                ));
            }
        }
        if let Some(stray) = speakers
            .iter()
            .find(|speaker| !wanted.contains(&speaker.channel))
        {
            return Err(format!("{name} has no {} speaker", stray.channel.label()));
        }
        if let Some(outside) = speakers
            .iter()
            .find(|speaker| !self.inside(speaker.position))
        {
            return Err(format!(
                "the {} speaker is outside the room",
                outside.channel.label()
            ));
        }
        for speaker in speakers {
            let [x, y, _] = self.seen_from_seat(speaker.position);
            if speaker.channel != SpeakerChannel::Subwoofer && x.hypot(y) < 0.2 {
                return Err(format!(
                    "the {} speaker is on the seat",
                    speaker.channel.label()
                ));
            }
        }
        Ok(())
    }

    /// `config` set to play on this setup: headphones binaurally; speakers
    /// in their layout, each where it stands from the seat, by its renderer;
    /// the scene's own as the file has it. With `only_stereo` (a receiver
    /// that takes two channels) a speaker layout plays as its room's stereo
    /// pair, by its renderer if that can draw a pair, else by Automatic's.
    pub fn apply_to(&self, config: &mut SceneConfig, only_stereo: bool) {
        let output_mode = match self.output_mode {
            OutputMode::ScenesOwn => return,
            OutputMode::Headphones => {
                config.speakers.layout = "stereo".into();
                config.speakers.render_mode = "hrtf".into();
                return;
            }
            _ if only_stereo => OutputMode::Stereo,
            mode => mode,
        };
        let layout = output_mode.speaker_layout().expect("a speaker layout");
        let render_mode = match renderer_refusal(output_mode, self.renderer) {
            None => self.renderer.render_mode(),
            Some(_) => None,
        }
        .or_else(|| automatic_renderer(output_mode))
        .expect("a speaker layout has an automatic renderer");
        let speakers = &mut config.speakers;
        speakers.layout = EngineChannelMode::from(layout).as_str().into();
        speakers.render_mode = EngineRenderMode::from(render_mode).as_str().into();
        speakers.positions = Default::default();
        let positions = &mut speakers.positions;
        let pair = matches!(layout, ChannelMode::Stereo | ChannelMode::Stereo21);
        for speaker in self.played_speakers(layout) {
            let at = Some(self.seen_from_seat(speaker.position));
            match (pair, speaker.channel) {
                (true, SpeakerChannel::Left) => positions.l = at,
                (true, SpeakerChannel::Right) => positions.r = at,
                (false, SpeakerChannel::Left) => positions.fl = at,
                (false, SpeakerChannel::Right) => positions.fr = at,
                (_, SpeakerChannel::Centre) => positions.c = at,
                (_, SpeakerChannel::LeftSurround) => positions.rl = at,
                (_, SpeakerChannel::RightSurround) => positions.rr = at,
                // The engine routes the low end to the subwoofer's channel;
                // where it stands is not rendered.
                (_, SpeakerChannel::Subwoofer) => {}
            }
        }
    }
}

/// What a listener calls `layout`: "5.1".
fn layout_name(layout: ChannelMode) -> &'static str {
    match layout {
        ChannelMode::Stereo => "stereo",
        ChannelMode::Stereo21 => "2.1",
        ChannelMode::Quad => "quad",
        ChannelMode::Surround51 => "5.1",
    }
}

#[cfg(test)]
mod tests;
