//! A sound's layers placed apart: each layer of a separable generator can be
//! heard from a voice of its own (`atrium_core::layer_place`).
//!
//! The node makes a whole block ahead, before any voice renders: the
//! generator's stems, each already at its level and after the generator's
//! own gains, times the node's amplitude and mute fade. Each layer's share
//! goes to its own voice and the rest to the node's own voice. A layer
//! moving between its sound and a voice of its own cross-fades over
//! [`CROSS_FADE_SECONDS`]; the shares of one layer always add up to 1, so the
//! voices together are the sound whole.
//!
//! Every buffer is made with the node, on the control thread, as long as the
//! largest block that renders without allocating
//! ([`LARGEST_EXPECTED_CALLBACK_FRAMES`]). A larger block is not made ahead:
//! the node's own voice plays the sound whole and the layer voices are silent
//! for that block, so nothing is read out of bounds and nothing allocates.

use atrium_core::directivity::DirectivityPattern;
use atrium_core::layer_place::LayerPlace;
use atrium_core::layers::MOST_LAYERS;
use atrium_core::source::SoundSource;
use atrium_core::types::Vec3;

use crate::pipeline::LARGEST_EXPECTED_CALLBACK_FRAMES;

/// How long a layer takes to move from its sound to a voice of its own, or
/// back (s): a straight cross-fade as long as the layer mix's glide, short
/// enough to be heard as a move, long enough not to click.
const CROSS_FADE_SECONDS: f32 = 0.010;

/// One voice's samples of one block, made ahead.
struct Block {
    samples: Box<[f32]>,
    frames: usize,
    cursor: usize,
}

impl Block {
    fn new() -> Self {
        Self {
            samples: vec![0.0; LARGEST_EXPECTED_CALLBACK_FRAMES].into_boxed_slice(),
            frames: 0,
            cursor: 0,
        }
    }

    /// Ready to hand over `frames` samples, from the first.
    fn start(&mut self, frames: usize) {
        self.frames = frames;
        self.cursor = 0;
    }

    /// The next sample of the block; silence once it is used up.
    fn next(&mut self) -> f32 {
        if self.cursor >= self.frames {
            return 0.0;
        }
        let sample = self.samples[self.cursor];
        self.cursor += 1;
        sample
    }
}

/// What a layer voice takes from its sound, copied whenever the sound
/// changes, so an edit of the sound reaches its placed layers.
#[derive(Clone, Copy, Debug)]
pub(super) struct SoundShape {
    /// The sound's position now: its anchor plus the generator's motion.
    pub(super) position: Vec3,
    pub(super) pattern: DirectivityPattern,
    pub(super) spread: f32,
    pub(super) ref_distance: f32,
    pub(super) orientation: Vec3,
    pub(super) muted: bool,
    pub(super) active: bool,
}

/// One layer heard from a place of its own: a point at its sound's position
/// plus its offset, playing the layer's share of the block its node made.
/// Always a point, also when its sound is ambient: a placed layer is a point
/// in space, which is the purpose of placing it.
pub(super) struct LayerVoice {
    block: Block,
    /// Where it is to be heard, or `None` once taken back to its sound.
    place: Option<LayerPlace>,
    /// Where it is heard from: the last place's offset, kept while it fades
    /// back into its sound.
    offset: Vec3,
    /// How much of the layer this voice carries now, 0 to 1, moving toward
    /// 1 while it has a place and toward 0 when it has none.
    share: f32,
    /// Whether it sounded when this block began: a layer taken back fades
    /// out within the block, and the block is still to be heard.
    heard: bool,
    shape: SoundShape,
}

impl LayerVoice {
    fn new(shape: SoundShape) -> Self {
        Self {
            block: Block::new(),
            place: None,
            offset: Vec3::ZERO,
            share: 0.0,
            heard: false,
            shape,
        }
    }

    /// Whether it sounds at all: placed, or fading out of its place.
    fn sounding(&self) -> bool {
        self.place.is_some() || self.share > 0.0
    }

    /// Whether its voice is to be rendered: it sounds, or sounded when this
    /// block began.
    fn rendered(&self) -> bool {
        self.sounding() || self.heard
    }

    fn target_share(&self) -> f32 {
        if self.place.is_some() {
            1.0
        } else {
            0.0
        }
    }

    /// One sample's step of the cross-fade toward its target.
    #[inline]
    fn glide(&mut self, step: f32) {
        let target = self.target_share();
        if self.share < target {
            self.share = (self.share + step).min(target);
        } else if self.share > target {
            self.share = (self.share - step).max(target);
        }
    }
}

impl SoundSource for LayerVoice {
    fn next_sample(&mut self, _sample_rate: f32) -> f32 {
        self.block.next()
    }

    fn position(&self) -> Vec3 {
        self.shape.position + self.offset
    }

    fn is_active(&self) -> bool {
        self.shape.active && self.rendered()
    }

    fn is_muted(&self) -> bool {
        self.shape.muted
    }

    // Its node made its block ahead; nothing moves here.
    fn tick(&mut self, _dt: f32) {}

    fn orientation(&self) -> Vec3 {
        self.shape.orientation
    }

    fn directivity(&self) -> DirectivityPattern {
        self.shape.pattern
    }

    fn spread(&self) -> f32 {
        self.shape.spread
    }

    fn ref_distance(&self) -> f32 {
        self.shape.ref_distance
    }
}

/// The layers of one separable generator, each able to sound from a voice
/// of its own, and the node's own voice's share of the block.
pub(super) struct PlacedLayers {
    /// The block's samples of what sounds at the sound's own place.
    own: Block,
    /// One voice per layer, made with the node.
    voices: Vec<LayerVoice>,
    /// Whether this block was made ahead. When not, the node's own voice
    /// makes the sound whole as it is asked, as with nothing placed.
    made_ahead: bool,
}

impl PlacedLayers {
    /// Room for `layer_count` layers (at most [`MOST_LAYERS`]), none placed.
    pub(super) fn new(layer_count: usize, shape: SoundShape) -> Self {
        Self {
            own: Block::new(),
            voices: (0..layer_count.min(MOST_LAYERS))
                .map(|_| LayerVoice::new(shape))
                .collect(),
            made_ahead: false,
        }
    }

    pub(super) fn layer_count(&self) -> usize {
        self.voices.len()
    }

    /// Give layer `layer` the place `place`, or take it back with `None`;
    /// it cross-fades there from the next block. A layer it does not have
    /// is passed over.
    pub(super) fn set_place(&mut self, layer: usize, place: Option<LayerPlace>) {
        if let Some(voice) = self.voices.get_mut(layer) {
            voice.place = place;
            if let Some(place) = place {
                voice.offset = place.offset;
            }
        }
    }

    pub(super) fn place(&self, layer: usize) -> Option<LayerPlace> {
        self.voices.get(layer).and_then(|voice| voice.place)
    }

    /// Layer `layer`'s voice while it sounds from it, and through the
    /// block it fades out of it in.
    pub(super) fn voice(&mut self, layer: usize) -> Option<&mut LayerVoice> {
        self.voices.get_mut(layer).filter(|voice| voice.rendered())
    }

    /// Every layer at once where its place puts it, as for a sound built
    /// with its layers already placed: no cross-fade from its sound.
    pub(super) fn settle(&mut self) {
        for voice in &mut self.voices {
            voice.share = voice.target_share();
        }
    }

    /// Copy the sound's shape to every layer voice.
    pub(super) fn reshape(&mut self, shape: SoundShape) {
        for voice in &mut self.voices {
            voice.shape = shape;
        }
    }

    /// Get ready for a block of `frames`; returns whether it is to be made
    /// ahead. Not while no layer sounds from a voice of its own (the node
    /// then plays exactly as an unplaced one), and not for a block larger
    /// than the buffers, which the own voice plays whole while the layer
    /// voices are silent.
    pub(super) fn begin(&mut self, frames: usize) -> bool {
        let fits = frames <= self.own.samples.len();
        let mut any_sounding = false;
        for voice in &mut self.voices {
            voice.heard = voice.sounding();
            any_sounding |= voice.heard;
        }
        self.made_ahead = fits && any_sounding;
        let frames = if self.made_ahead { frames } else { 0 };
        self.own.start(frames);
        for voice in &mut self.voices {
            voice.block.start(frames);
        }
        self.made_ahead
    }

    /// Share frame `frame`'s `stems` (each as heard, one per layer) between
    /// the layer voices and the own voice, `step` further into any
    /// cross-fade, and return the sound whole.
    #[inline]
    pub(super) fn share(&mut self, frame: usize, stems: &[f32], step: f32) -> f32 {
        let mut own = 0.0;
        let mut whole = 0.0;
        for (voice, &stem) in self.voices.iter_mut().zip(stems) {
            voice.glide(step);
            let placed = stem * voice.share;
            voice.block.samples[frame] = placed;
            own += stem - placed;
            whole += stem;
        }
        self.own.samples[frame] = own;
        whole
    }

    /// The own voice's next sample of a block made ahead, or `None` when
    /// the block was not made ahead and the own voice makes it itself.
    #[inline]
    pub(super) fn next_own(&mut self) -> Option<f32> {
        self.made_ahead.then(|| self.own.next())
    }
}

/// The step a cross-fade takes per sample at `sample_rate`.
pub(super) fn cross_fade_step(sample_rate: f32) -> f32 {
    1.0 / (CROSS_FADE_SECONDS * sample_rate.max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape() -> SoundShape {
        SoundShape {
            position: Vec3::new(1.0, 2.0, 0.0),
            pattern: DirectivityPattern::OMNI,
            spread: 0.0,
            ref_distance: 1.0,
            orientation: Vec3::new(1.0, 0.0, 0.0),
            muted: false,
            active: true,
        }
    }

    /// Placed, a layer moves to its voice in a straight line over 10 ms, 480
    /// samples at 48 kHz: at sample k its voice carries (k + 1)/480 of it and
    /// the own voice the rest, and from sample 479 on all of it. Taken back,
    /// the same the other way. A layer not placed stays wholly with the
    /// sound, and the whole is always the sum of the stems.
    #[test]
    fn a_layer_cross_fades_to_its_voice_and_back_in_ten_milliseconds() {
        let mut layers = PlacedLayers::new(2, shape());
        let step = cross_fade_step(48_000.0);
        layers.set_place(
            1,
            Some(LayerPlace {
                voice: 0,
                offset: Vec3::ZERO,
            }),
        );
        assert!(layers.begin(600));
        for frame in 0..600 {
            assert_eq!(layers.share(frame, &[0.5, 1.0], step), 1.5);
        }
        for frame in 0..600 {
            let carried = ((frame + 1) as f32 / 480.0).min(1.0);
            let voice = layers.voice(1).unwrap().next_sample(48_000.0);
            assert!((voice - carried).abs() < 1e-5, "{frame}: {voice}");
            let own = layers.next_own().unwrap();
            assert!((own - (0.5 + 1.0 - carried)).abs() < 1e-5, "{frame}: {own}");
        }
        assert!(layers.voice(0).is_none(), "layer 0 is not placed");

        layers.set_place(1, None);
        assert!(layers.begin(600), "made ahead while it fades out");
        for frame in 0..600 {
            layers.share(frame, &[0.5, 1.0], step);
        }
        for frame in 0..600 {
            let carried = (1.0 - (frame + 1) as f32 / 480.0).max(0.0);
            let voice = layers.voice(1).unwrap().next_sample(48_000.0);
            assert!((voice - carried).abs() < 1e-5, "{frame}: {voice}");
        }
        assert!(!layers.begin(600), "faded out: nothing made ahead");
        assert!(layers.voice(1).is_none());
        assert_eq!(layers.next_own(), None);
    }
}
