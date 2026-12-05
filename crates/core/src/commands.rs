use crate::directivity::DirectivityPattern;
use crate::speaker::{ChannelMode, RenderMode};
use crate::types::Vec3;

/// Commands sent from the control thread to the audio thread via rtrb ring buffer.
/// All variants must be small and Copy — no heap allocations.
///
/// Source indices are `u16` to accommodate both real sources and virtual sources
/// (e.g. reflection images from ray-traced audio), which can multiply quickly.
#[derive(Clone, Copy, Debug)]
pub enum Command {
    /// Update the listener's position and orientation.
    SetListenerPose { position: Vec3, yaw: f32 },

    /// Set master output gain (0.0 to 1.0).
    SetMasterGain { gain: f32 },

    /// Raise (or lower) the whole output by `gain` for the listener's
    /// device, so the scene's calibrated levels are heard at their level
    /// from it; past full scale a limiter holds it. 1 is no calibration.
    SetDeviceGain { gain: f32 },

    /// Let only some parts of the render through, to listen to them alone.
    SetProbe { probe: crate::probe::Probe },

    /// Pause or resume the whole scene. Paused, the session's clock stops,
    /// so every sound, the plan and the weather hold where they are; the
    /// sound fades out and back in so nothing clicks.
    SetPaused { paused: bool },

    /// Mute or unmute a source by index.
    SetSourceMuted { index: u16, muted: bool },

    /// Reposition a source by index.
    SetSourcePosition { index: u16, position: Vec3 },

    /// Switch rendering mode (WorldLocked / Vbap / Hrtf).
    SetRenderMode { mode: RenderMode },

    /// Reposition a speaker by channel index.
    SetSpeakerPosition { channel: u8, position: Vec3 },

    /// Set MDAP spread for a source (0.0 = point, 1.0 = full hemisphere).
    SetSourceSpread { index: u16, spread: f32 },

    /// Set the arc of directions an ambient source arrives from, in degrees
    /// (360 all round). A point source ignores it.
    SetSourceArc { index: u16, degrees: f32 },

    /// Set a source's reference SPL (dB at 1 m). The audio thread recomputes the
    /// source's base amplitude in place, so loudness changes live without a
    /// scene rebuild.
    SetSourceSpl { index: u16, spl: f32 },

    /// Set a source's directivity emission pattern.
    SetSourceDirectivity {
        index: u16,
        pattern: DirectivityPattern,
    },

    /// Turn a source to face `yaw`: radians, 0 = facing +X, π/2 = facing +Y,
    /// like the listener's heading. It matters for a source that radiates
    /// more one way than another.
    SetSourceFacing { index: u16, yaw: f32 },

    /// Set orbit speed for a source (0 = paused).
    SetSourceOrbitSpeed { index: u16, speed: f32 },

    /// Set orbit radius for a source.
    SetSourceOrbitRadius { index: u16, radius: f32 },

    /// Set orbit angle for a source.
    SetSourceOrbitAngle { index: u16, angle: f32 },

    /// Set channel mode (stereo, quad, 5.1). Applies speaker mask.
    SetChannelMode { mode: ChannelMode },

    /// Set atmospheric conditions for ISO 9613-1 air absorption.
    SetAtmosphere {
        temperature_c: f32,
        humidity_pct: f32,
    },

    /// Set a procedural-synth parameter on a source live (no rebuild). Sources
    /// that don't model the parameter ignore it.
    SetSynthParam {
        index: u16,
        param: SynthParam,
        value: f32,
    },

    /// Set one layer of a source's sound: its level, solo and mute
    /// (`crate::layers`). A source of one layer ignores any but layer 0.
    SetSourceLayer {
        index: u16,
        layer: u8,
        setting: crate::layers::LayerSetting,
    },

    /// Give layer `layer` of source `index` a place of its own
    /// (`crate::layer_place`): heard from the scene's layer voice `voice`,
    /// `offset` metres from the sound's position. `voice`
    /// [`BACK_TO_THE_SOUND`](crate::layer_place::BACK_TO_THE_SOUND) takes it
    /// back to its sound; a voice the scene does not have is ignored. The
    /// layer cross-fades to its new voice, so placing it, moving it and
    /// taking it back never click. Make one with [`Command::layer_place`].
    SetSourceLayerPlace {
        index: u16,
        layer: u8,
        voice: u8,
        offset: Vec3,
    },

    /// Bring loops onto one playhead: every voice in `slots` (bit `n` is
    /// voice `n`) that has a playhead jumps to where the `anchor` voice's is,
    /// dipping out and back in so it does not click. All are moved in the
    /// same block, so they land in step to the sample. The anchor itself
    /// never moves, and a voice without a playhead is left as it is.
    PlayInStep { anchor: u16, slots: u16 },

    /// Play the test sound from output channel `channel` alone: a short
    /// bird call, or a soft low pulse from the subwoofer, the scene ducked
    /// meanwhile. Heard while paused too.
    TestSpeaker { channel: u8 },

    /// Reset the scene to its initial state (positions, orbits, gains, etc.).
    ResetScene,
}

impl Command {
    /// The command that gives layer `layer` of source `index` the place
    /// `place`, or takes it back to its sound with `None`.
    pub fn layer_place(
        index: u16,
        layer: u8,
        place: Option<crate::layer_place::LayerPlace>,
    ) -> Self {
        let (voice, offset) = match place {
            Some(place) => (place.voice, place.offset),
            None => (crate::layer_place::BACK_TO_THE_SOUND, Vec3::ZERO),
        };
        Command::SetSourceLayerPlace {
            index,
            layer,
            voice,
            offset,
        }
    }
}

/// A live-tunable procedural-synth parameter. A `SoundSource` interprets only
/// the controls it models and ignores the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SynthParam {
    FlowSpeedMin,
    FlowSpeedMax,
    RiverSplashRate,
    MinSpeed,
    MaxSpeed,
    ChangeTimeMin,
    ChangeTimeMax,
    GustDurationMin,
    GustDurationMax,
    TurbulenceTimeMin,
    TurbulenceTimeMax,
    GustStrength,
    RiseBias,
    GustBrightness,
    TurbulenceBrightness,
    LowGain,
    BodyGain,
    MidGain,
    PresenceGain,
    AirGain,
    TurbulenceDepth,
    FoliageDensity,
    LeafDryness,
    BranchLevel,
    DebrisLevel,
    StructureLevel,
    MasterGain,
    /// How hard it rains, 0 to 1.
    Intensity,
    /// Drops per second at full intensity.
    DropRate,
    /// Large drips per second at full intensity.
    DripRate,
    /// Seconds from one wave to the next.
    WavePeriod,
    /// How likely a wave breaks with a crash, 0 to 1.
    CrashChance,
    /// Shortest and longest a flying source hovers before it moves on (s).
    HoverTimeMin,
    HoverTimeMax,
    /// How long a wind stays steady between two moves of its repertoire, as
    /// a share of its preset's rest: 1 as written, 0.2 five times as often.
    MoveRest,
    /// How strong a wind's moves are, as a share of its preset's: 1 as
    /// written, 2 twice as strong.
    MoveStrength,
    /// The pitch of a tone, in Hz.
    Pitch,
    /// The lowest a tone's octave line may go, in Hz.
    Floor,
    /// How long a tone's emphasis takes to go once round its lines (s).
    RotationPeriod,
    /// How far each of a tone's lines swings in level, low to high (dB).
    RotationDepth,
    /// A binaural beat's rate (Hz): the right ear's tone is this much above
    /// the left's. For a session, the rate it starts at.
    Beat,
    /// The rate a binaural beat session moves to by its end (Hz). Set, it
    /// makes a fixed beat a session.
    EndBeat,
    /// How long a piece plays before it has faded out and stopped (s).
    Duration,
}

impl SynthParam {
    /// Every setting, in the order they are declared.
    pub const ALL: [SynthParam; 43] = [
        SynthParam::FlowSpeedMin,
        SynthParam::FlowSpeedMax,
        SynthParam::RiverSplashRate,
        SynthParam::MinSpeed,
        SynthParam::MaxSpeed,
        SynthParam::ChangeTimeMin,
        SynthParam::ChangeTimeMax,
        SynthParam::GustDurationMin,
        SynthParam::GustDurationMax,
        SynthParam::TurbulenceTimeMin,
        SynthParam::TurbulenceTimeMax,
        SynthParam::GustStrength,
        SynthParam::RiseBias,
        SynthParam::GustBrightness,
        SynthParam::TurbulenceBrightness,
        SynthParam::LowGain,
        SynthParam::BodyGain,
        SynthParam::MidGain,
        SynthParam::PresenceGain,
        SynthParam::AirGain,
        SynthParam::TurbulenceDepth,
        SynthParam::FoliageDensity,
        SynthParam::LeafDryness,
        SynthParam::BranchLevel,
        SynthParam::DebrisLevel,
        SynthParam::StructureLevel,
        SynthParam::MasterGain,
        SynthParam::Intensity,
        SynthParam::DropRate,
        SynthParam::DripRate,
        SynthParam::WavePeriod,
        SynthParam::CrashChance,
        SynthParam::HoverTimeMin,
        SynthParam::HoverTimeMax,
        SynthParam::MoveRest,
        SynthParam::MoveStrength,
        SynthParam::Pitch,
        SynthParam::Floor,
        SynthParam::RotationPeriod,
        SynthParam::RotationDepth,
        SynthParam::Beat,
        SynthParam::EndBeat,
        SynthParam::Duration,
    ];

    /// The name a file uses for this setting, in snake case.
    pub fn name(self) -> &'static str {
        match self {
            SynthParam::FlowSpeedMin => "flow_speed_min",
            SynthParam::FlowSpeedMax => "flow_speed_max",
            SynthParam::RiverSplashRate => "river_splash_rate",
            SynthParam::MinSpeed => "min_speed",
            SynthParam::MaxSpeed => "max_speed",
            SynthParam::ChangeTimeMin => "change_time_min",
            SynthParam::ChangeTimeMax => "change_time_max",
            SynthParam::GustDurationMin => "gust_duration_min",
            SynthParam::GustDurationMax => "gust_duration_max",
            SynthParam::TurbulenceTimeMin => "turbulence_time_min",
            SynthParam::TurbulenceTimeMax => "turbulence_time_max",
            SynthParam::GustStrength => "gust_strength",
            SynthParam::RiseBias => "rise_bias",
            SynthParam::GustBrightness => "gust_brightness",
            SynthParam::TurbulenceBrightness => "turbulence_brightness",
            SynthParam::LowGain => "low_gain",
            SynthParam::BodyGain => "body_gain",
            SynthParam::MidGain => "mid_gain",
            SynthParam::PresenceGain => "presence_gain",
            SynthParam::AirGain => "air_gain",
            SynthParam::TurbulenceDepth => "turbulence_depth",
            SynthParam::FoliageDensity => "foliage_density",
            SynthParam::LeafDryness => "leaf_dryness",
            SynthParam::BranchLevel => "branch_level",
            SynthParam::DebrisLevel => "debris_level",
            SynthParam::StructureLevel => "structure_level",
            SynthParam::MasterGain => "master_gain",
            SynthParam::Intensity => "intensity",
            SynthParam::DropRate => "drop_rate",
            SynthParam::DripRate => "drip_rate",
            SynthParam::WavePeriod => "wave_period",
            SynthParam::CrashChance => "crash_chance",
            SynthParam::HoverTimeMin => "hover_time_min",
            SynthParam::HoverTimeMax => "hover_time_max",
            SynthParam::MoveRest => "move_rest",
            SynthParam::MoveStrength => "move_strength",
            SynthParam::Pitch => "pitch",
            SynthParam::Floor => "floor",
            SynthParam::RotationPeriod => "rotation_period",
            SynthParam::RotationDepth => "rotation_depth",
            SynthParam::Beat => "beat",
            SynthParam::EndBeat => "end_beat",
            SynthParam::Duration => "duration",
        }
    }

    /// The setting a file names, if there is one.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|param| param.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command is copied through a ring the audio thread reads, so it
    /// stays as small as the listener's pose, its largest: 4 floats and a
    /// tag. A command that grew past it would make every slot of the ring
    /// bigger.
    #[test]
    fn a_command_stays_as_small_as_a_pose() {
        assert_eq!(std::mem::size_of::<Command>(), 20);
    }

    /// A place goes into a command and comes back out as asked; `None` is
    /// the sentinel voice, read back as "back to the sound".
    #[test]
    fn a_layer_place_survives_its_command() {
        use crate::layer_place::LayerPlace;
        let place = LayerPlace {
            voice: 3,
            offset: Vec3::new(-4.0, 1.0, 0.0),
        };
        for asked in [Some(place), None] {
            let Command::SetSourceLayerPlace {
                index,
                layer,
                voice,
                offset,
            } = Command::layer_place(7, 2, asked)
            else {
                panic!("a layer place command");
            };
            assert_eq!((index, layer), (7, 2));
            assert_eq!(LayerPlace::requested(voice, offset), Some(asked));
        }
    }
}
