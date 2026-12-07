use crate::directivity::DirectivityPattern;
use crate::layer_place::LayerPlace;
use crate::layers::{LayerMix, LayerSetting, MOST_LAYERS};
use crate::listener::Listener;
use crate::telemetry::SourceSignal;
use crate::types::Vec3;

/// How a source occupies acoustic space.
///
/// This is deliberately separate from the signal generator. A bird sample and
/// a procedural aeolian whistle are both [`Object`](EmitterKind::Object)
/// emitters, while wind and steady rain beds are [`Field`](EmitterKind::Field)
/// emitters regardless of how their samples are produced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmitterKind {
    /// Localized radiator: distance, direction, propagation paths, reflections,
    /// and room reverb all apply.
    #[default]
    Object,
    /// Environmental sound field: level is independent of a single source
    /// position and the signal bypasses point-source propagation and room send.
    Field,
}

/// An ambient sound from all around: the arc of directions it arrives from
/// when nothing narrows it, in degrees.
pub const ALL_ROUND_DEGREES: f32 = 360.0;

/// The narrowest arc an ambient sound can arrive from, in degrees. Narrower
/// than this it is a point, and a point source says that better.
pub const NARROWEST_ARC_DEGREES: f32 = 10.0;

impl EmitterKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::Field => "field",
        }
    }
}

/// One take to utter at a set moment: what a plan asks of a voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Utterance {
    /// Which take, counted from 0.
    pub take: u8,
    /// When, in output samples on the session's clock. A moment already past
    /// is kept at once.
    pub at_sample: u64,
    /// How much louder or softer than the take itself (linear).
    pub gain: f32,
    /// How much faster or slower, and so higher or lower (1 is as recorded).
    pub rate: f32,
    /// How far into the take to start (s, as heard): 0 from its start. A
    /// scene moved to the middle of a take starts it in the middle.
    pub skip_seconds: f32,
}

/// Where `source` sounds from for `listener`: beside the head when it is
/// held there ([`SoundSource::beside_head`]), else its place in the world.
pub fn sounding_position(source: &dyn SoundSource, listener: &Listener) -> Vec3 {
    match source.beside_head() {
        Some(offset) => listener.point_beside_head(offset),
        None => source.position(),
    }
}

/// Trait for anything that generates audio samples and has a position.
/// Implementations must be Send (moved to audio thread) and must not allocate.
pub trait SoundSource: Send {
    /// Generate the next mono sample.
    fn next_sample(&mut self, sample_rate: f32) -> f32;

    /// How many layers it hands its sound over in: a generator made of
    /// distinct parts (a wind's bands, rain's hiss and drops) has one per
    /// part; anything that is one stream has one.
    fn layer_count(&self) -> usize {
        1
    }

    /// The next sample with its layers summed by `mix` instead of by the
    /// source itself: what [`Self::next_sample`] gives when every layer is at
    /// 0 dB. A source of one stream is layer 0.
    fn next_mixed(&mut self, sample_rate: f32, mix: &mut LayerMix) -> f32 {
        let sample = self.next_sample(sample_rate);
        mix.sum(0, &[sample])
    }

    /// Set layer `layer` of the sound as it plays in the scene: its level,
    /// solo and mute. Default: no-op, for sources the scene does not mix by
    /// layer.
    fn set_layer(&mut self, _layer: usize, _setting: LayerSetting) {}

    /// Latest short-time levels, if this source meters its rendered signal.
    fn signal(&self) -> Option<SourceSignal> {
        None
    }

    /// Which of its takes the source is uttering, counted from 0, or `None`
    /// while it rests between two. A source that never rests, such as a
    /// loop or a generator, is always on take 0.
    fn sounding_take(&self) -> Option<u8> {
        Some(0)
    }

    /// Current world-space position.
    fn position(&self) -> Vec3;

    /// Displacement from the source's anchor caused by its own motion.
    ///
    /// A generator that flies by itself (the wisp) reports where it currently is
    /// relative to where it was placed; the scene wrapper adds this to the
    /// anchor position. Stationary sources stay at zero.
    fn motion_offset(&self) -> Vec3 {
        Vec3::ZERO
    }

    /// Where it sounds from when it is held beside the listener's head
    /// instead of placed in the world: metres ahead of the head's centre, to
    /// its left and up (see [`Listener::point_beside_head`]). It turns and
    /// moves with the head, so head tracking leaves it where it is relative
    /// to the ears. `None`, the default, for a sound placed in the world: all
    /// but the two tones of a binaural beat.
    fn beside_head(&self) -> Option<Vec3> {
        None
    }

    /// A second voice that sounds at the same moment from another place,
    /// rendered as a point of its own: the right ear's tone of a binaural
    /// beat, whose left ear's tone is this source. Everything the scene sets
    /// on this source reaches it too. `None`, the default, for a source with
    /// one voice.
    fn second_voice(&mut self) -> Option<&mut dyn SoundSource> {
        None
    }

    /// Whether its layers can be told apart: whether [`Self::next_stems`]
    /// hands them over one by one, so each can be given a place of its own.
    /// False, the default, for a source whose layers meet in something that
    /// is not a gain (a filter over their sum), or that is one stream.
    fn layers_separable(&self) -> bool {
        false
    }

    /// The next sample's layers one by one instead of summed: each weighed
    /// by `mix` (`LayerMix::weigh`) and then by whatever the source does to
    /// its sum, so they add up to what [`Self::next_mixed`] gives. Layer `n`
    /// goes to `stems[n]`, for as many as [`Self::layer_count`]. Returns
    /// whether it did; false, the default, writes nothing: "my layers cannot
    /// be told apart".
    fn next_stems(
        &mut self,
        _sample_rate: f32,
        _mix: &mut LayerMix,
        _stems: &mut [f32; MOST_LAYERS],
    ) -> bool {
        false
    }

    /// Give layer `layer` a place of its own, or take it back to the sound
    /// with `None` (`crate::layer_place`). Default: no-op, for a source that
    /// sounds whole.
    fn set_layer_place(&mut self, _layer: usize, _place: Option<LayerPlace>) {}

    /// The place layer `layer` has been given, if any.
    fn layer_place(&self, _layer: usize) -> Option<LayerPlace> {
        None
    }

    /// The voice layer `layer` sounds from while it has a place of its own,
    /// and while it fades out of one: a point at the source's position plus
    /// the layer's offset, rendered by the scene's layer voice it was given.
    /// `None`, the default, while the layer sounds with the source.
    fn layer_voice(&mut self, _layer: usize) -> Option<&mut dyn SoundSource> {
        None
    }

    /// Called once per block, after [`Self::tick`] and before any voice is
    /// rendered: `frames` samples at `sample_rate` are about to be asked of
    /// each of its voices. A source whose layers sound from voices of their
    /// own makes the block's samples for all of them here. Default: no-op,
    /// for a source that makes each sample when it is asked.
    fn begin_block(&mut self, _frames: usize, _sample_rate: f32) {}
    /// Spatial interpretation of this source. Existing sources remain point-like
    /// objects unless they explicitly opt into field rendering.
    fn emitter_kind(&self) -> EmitterKind {
        EmitterKind::Object
    }

    /// Render this source as `kind` from now on, whatever it is by itself:
    /// a recording of rain as a field, a wind as a point. Default: no-op,
    /// for sources that are only ever what they are; ask `emitter_kind`
    /// afterwards to know whether it took.
    fn set_emitter_kind(&mut self, _kind: EmitterKind) {}

    /// Whether this source is still producing audio.
    fn is_active(&self) -> bool {
        true
    }

    /// Advance time-varying state (orbit, etc.). Called once per buffer.
    fn tick(&mut self, dt: f32);

    /// Unit vector of the source's forward/facing direction.
    /// Default: +X (irrelevant for omnidirectional sources).
    fn orientation(&self) -> Vec3 {
        Vec3::new(1.0, 0.0, 0.0)
    }

    /// The source's directivity emission pattern. Default: omnidirectional.
    fn directivity(&self) -> DirectivityPattern {
        DirectivityPattern::OMNI
    }

    /// Whether this source is muted (silent but still ticking).
    fn is_muted(&self) -> bool {
        false
    }

    /// Mute or unmute this source.
    fn set_muted(&mut self, _muted: bool) {}

    /// Reposition this source. Interpretation depends on the source type
    /// (e.g. sets orbit center for orbiting sources, direct position for static).
    fn set_position(&mut self, _position: Vec3) {}

    /// Source spread for MDAP (0.0 = point source, 1.0 = full hemisphere).
    /// Controls how many phantom directions VBAP evaluates to widen the image.
    fn spread(&self) -> f32 {
        0.0
    }

    /// Set the source spread for MDAP.
    fn set_spread(&mut self, _spread: f32) {}

    /// How wide an arc of directions an ambient sound arrives from, in
    /// degrees, centred on the side its place lies on: from
    /// [`NARROWEST_ARC_DEGREES`] to [`ALL_ROUND_DEGREES`], all round. A
    /// shoreline or a tree line is heard from one side, the air of the place
    /// from all round. Only an ambient sound has one; a point ignores it.
    fn arc_degrees(&self) -> f32 {
        ALL_ROUND_DEGREES
    }

    /// Set the arc an ambient sound arrives from, in degrees. Default:
    /// no-op, for sources that are only ever heard all round.
    fn set_arc_degrees(&mut self, _degrees: f32) {}

    /// Set the source's reference SPL (dB at 1 m), recomputing its base
    /// amplitude in place, and return the new base amplitude. Lets loudness
    /// change live without a scene rebuild (the amplitude is `k · 10^(spl/20)`
    /// for a per-source constant `k`, so no audio re-decode is needed).
    /// Returns 0.0 for sources that don't model SPL.
    fn set_reference_spl(&mut self, _spl: f32) -> f32 {
        0.0
    }

    /// Set the source's directivity emission pattern.
    fn set_directivity(&mut self, _pattern: DirectivityPattern) {}

    /// Turn the source to face `yaw` (radians, 0 = +X, π/2 = +Y). Default:
    /// no-op, for sources that have no facing to turn.
    fn set_facing(&mut self, _yaw: f32) {}

    /// The session's clock at the start of the next block, in output
    /// samples since the scene started. Called before every block, so a
    /// source added later counts from the same moment as the others.
    /// Default: no-op, for sources that keep no appointments.
    fn set_clock(&mut self, _sample: u64) {}

    /// Utter a take when the clock reaches `utterance.at_sample`. A plan made
    /// on another thread decides what and when; the source only keeps the
    /// appointment. Default: no-op, for sources that have no takes.
    fn schedule(&mut self, _utterance: Utterance) {}

    /// Fly along `flight` when the clock reaches `flight.at_sample`: a bird
    /// hopping between perches. The plan decides where and when; the source
    /// only follows the arc. Default: no-op, for sources that stay where
    /// they are placed.
    fn schedule_flight(&mut self, _flight: crate::flight::Flight) {}

    /// Where a loop is in its recording, in seconds of the recording's own
    /// time, or `None` for a source that keeps no playhead of its own.
    /// Only a loop has one: a voice that rests between takes is timed by
    /// the plan, and a generator is made fresh as it plays.
    fn playhead_seconds(&self) -> Option<f64> {
        None
    }

    /// Move a loop's playhead to `seconds` into its recording, wrapped round
    /// its own length, so a shorter loop lands where it would be had it
    /// played from the same start. Default: no-op, for sources with no
    /// playhead.
    fn set_playhead_seconds(&mut self, _seconds: f64) {}

    /// Forget every appointment and stop what is uttered now: the scene was
    /// moved to another moment, and what was planned for this one no longer
    /// holds. Default: no-op, for sources that keep no appointments.
    fn cancel(&mut self) {}

    /// Set a procedural-synth parameter live. Sources that don't model the
    /// given parameter ignore it. Default: no-op (sample players etc.).
    fn set_synth_param(&mut self, _param: crate::commands::SynthParam, _value: f32) {}

    /// Set orbit speed (radians/sec). 0 = paused.
    fn set_orbit_speed(&mut self, _speed: f32) {}

    /// Set orbit radius (meters).
    fn set_orbit_radius(&mut self, _radius: f32) {}

    /// Set orbit angle (radians).
    fn set_orbit_angle(&mut self, _angle: f32) {}

    /// Orbit center position (for orbiting sources).
    fn orbit_center(&self) -> Vec3 {
        self.position()
    }

    /// Orbit radius (meters). 0 = stationary.
    fn orbit_radius(&self) -> f32 {
        0.0
    }

    /// Per-source reference distance (meters) at which gain = 1.0.
    /// Derived from SPL: louder sources project further.
    /// Default: 1.0 m (IEC 61672 standard measurement distance).
    fn ref_distance(&self) -> f32 {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StillSource;

    impl SoundSource for StillSource {
        fn next_sample(&mut self, _sample_rate: f32) -> f32 {
            0.0
        }
        fn position(&self) -> Vec3 {
            Vec3::new(1.0, 2.0, 0.5)
        }
        fn tick(&mut self, _dt: f32) {}
    }

    /// The defaults every source inherits are physically neutral: a point
    /// object with a unit-length facing, omni radiation (Q = 1), the 1 m
    /// IEC 61672 reference distance, no spread, heard all round when ambient,
    /// and no self-motion.
    #[test]
    fn default_source_is_neutral_point_object() {
        let source = StillSource;
        assert_eq!(source.emitter_kind(), EmitterKind::Object);
        assert!((source.orientation().length() - 1.0).abs() < 1e-6);
        assert_eq!(
            crate::directivity::directivity_factor(&source.directivity()),
            1.0
        );
        assert_eq!(source.ref_distance(), 1.0);
        assert_eq!(source.spread(), 0.0);
        assert_eq!(source.arc_degrees(), ALL_ROUND_DEGREES);
        assert_eq!(source.motion_offset().length(), 0.0);
        assert_eq!(source.beside_head(), None, "placed in the world");
        assert_eq!(
            source.playhead_seconds(),
            None,
            "only a loop has a playhead"
        );
        assert_eq!(source.orbit_center().distance_to(source.position()), 0.0);
        assert!(!source.layers_separable(), "one stream");
        assert_eq!(source.layer_place(0), None);
    }

    /// A source whose layers cannot be told apart hands over no stems,
    /// ignores a place, and has no voice for a layer.
    #[test]
    fn a_source_of_one_stream_cannot_place_a_layer() {
        let mut source = StillSource;
        let mut stems = [7.0; MOST_LAYERS];
        assert!(!source.next_stems(48_000.0, &mut LayerMix::untouched(), &mut stems));
        assert_eq!(stems, [7.0; MOST_LAYERS], "nothing written");
        source.set_layer_place(
            0,
            Some(LayerPlace {
                voice: 0,
                offset: Vec3::new(1.0, 0.0, 0.0),
            }),
        );
        assert_eq!(source.layer_place(0), None);
        assert!(source.layer_voice(0).is_none());
    }

    /// A source placed in the world sounds from its place wherever the
    /// listener turns; one held beside the head sounds from beside it, and
    /// has one voice unless it says otherwise.
    #[test]
    fn a_source_sounds_from_its_place_or_beside_the_head() {
        struct AtTheLeftEar;
        impl SoundSource for AtTheLeftEar {
            fn next_sample(&mut self, _sample_rate: f32) -> f32 {
                0.0
            }
            fn position(&self) -> Vec3 {
                Vec3::new(9.0, 9.0, 9.0)
            }
            fn beside_head(&self) -> Option<Vec3> {
                Some(Vec3::new(0.0, 1.0, 0.0))
            }
            fn tick(&mut self, _dt: f32) {}
        }
        let listener = Listener::new(Vec3::new(0.0, 0.0, 1.2), std::f32::consts::FRAC_PI_2);
        assert_eq!(
            sounding_position(&StillSource, &listener),
            Vec3::new(1.0, 2.0, 0.5)
        );
        let at_the_ear = sounding_position(&AtTheLeftEar, &listener);
        assert!((at_the_ear - Vec3::new(-1.0, 0.0, 1.2)).length() < 1e-5);
        assert!(StillSource.second_voice().is_none());
    }
}
