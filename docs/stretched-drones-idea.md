# Stretched drones: a bed made from a recording

Written 2026-12-05, after reading QScapes (github.com/robw-nl/QScapes, Rob Wijhenke). This is
an idea kept for later, not a plan: nothing is built, and it is generator work, so it waits
until Pascal says the tools are ready (`project_tools_before_generators`).

**Licence, before anything else.** QScapes is source-available, not open source: its code may
be read for learning but not copied, changed or used for derivative works. Nothing here comes
from its code. Everything below is a published technique, to be written from the original
sources listed at the end. Read those, not QScapes, when this is picked up.

## The idea

Today a recipe makes its chords from synth voices (`crates/recipe`, the engine's `recipe`
voice). A stretched drone makes the bed from a real sound instead: two seconds of a choir, a
singing bowl, one cello note or a guitar chord, stretched ten to a hundred times into a
smooth cloud that never ends and never loops.

What that gives us that a synth voice does not:

- **A recorded colour.** A stretched choir still sounds like voices in stone, which no
  oscillator stack does. That is the monastery in `docs/ui-design-plan.md` and the focus
  tones in `docs/focus-tones.md`, made from something real.
- **Any sound can become a bed.** A bell, a bird's phrase, the wind itself.
- **Never the same twice**, by construction: every window gets new random phases, so there
  is no loop to hear (`project_aliveness_priority`).

## How it works

Four pieces, each usable on its own.

### 1. The stretch (PaulStretch)

Paul Nasca's algorithm (2006). Take a large window of the recording, about 0.3 to 0.7 s
(16384 or 32768 samples at 48 kHz). FFT it, keep each bin's magnitude, replace every phase
with a random one, inverse-FFT, window again and overlap-add at half a window. Then move the
read position forward by much less than a hop: by hop ÷ stretch. A stretch of 50 reads the
recording 50 times slower.

What to know:

- Random phases are why it never repeats, and also why attacks vanish: a pluck becomes a
  swell. It suits sustained sounds and blurs everything else into a wash.
- A bigger window gives a smoother, more stationary cloud and a blurrier one. The window is a
  setting worth exposing.
- Stereo: randomise L and R phases separately for width, or the same for a centred image.
- Freezing is a stretch of infinity: hold the read position still and keep drawing new
  phases.
- The FFT work does not belong in the audio callback. Compute frames ahead on a worker
  thread into a ring, as the engine already does with rtrb.

### 2. Keeping it in tune (a spectral "sieve")

After the stretch, and before the inverse FFT, weight each bin by how close it lies to a note
of the wanted scale or chord: raise the bins on a note, lower the ones between. A recording
that was in no particular key then sits under a recipe's chord. With the recipe's chord as
the sieve, the bed can follow its chord changes (D, then C, then Am7) instead of clashing
with them; the change should cross-fade over a hop or two, never jump.

The same place in the chain can add harmonics cheaply: copy the magnitudes up an octave, up a
fifth (3:2) or down an octave and blend them in.

### 3. Finding a recording's key (chroma)

To shift a recording to a recipe's key, first find its root. Fold the spectrum of several
windows into twelve pitch classes (a chroma histogram) and take the strongest; with none clearly
strongest, call it atonal and leave it unshifted. Then shift it by the difference, either
by resampling before the stretch or by moving bins. Our analyser already reports a leading
note (`project_analyser_foreground`); this is the same question asked of a source file.

### 4. Accents that answer the harmony

A bell or a ping that strikes when the bed moves to its next chord, as well as on its own
timer. That is a small case of the events idea in `docs/entity-idea.md` ("Events: what one
entity hears of another"): "the chord changed" is an event a ping layer listens for.

## Where it would fit

- **A recipe voice.** `voice: { stretch: assets/choir-d.wav, by: 40, window: 0.7 s }` in
  place of the synth voice, with the chord as the sieve. Recipes stay the place where chords
  are decided.
- **An entity's voice.** A drone is an entity of the plainest sort: one "take" that never
  ends, placed and shaped like any other sound, which a large `size` would make wide.
- **The lab.** Stretch, window, sieve depth and the three harmonics as live settings, with
  the analyser to compare a stretched bed against a reference (`project_lab_mixes_ingredients`).

## How we would know it is right

- **No loop:** an hour rendered offline shows no repeating stretch in its autocorrelation at
  the length of the source.
- **In tune:** with the sieve on, the analyser's chroma of the output peaks on the chord's
  notes; with it off, on the source's own.
- **No clicks** at window joins or chord changes, measured on the render, not by ear.
- **Measured against a reference** stretched drone, the way the recipes were measured
  against the seven pieces.

## Open

- **Which sources?** We have bird takes and field recordings; a choir, a bowl and a bowed
  note would have to be found or recorded, under a licence we can use.
- **Mono into many speakers.** A stretched cloud wants width. Separate random phases per
  speaker might turn it into a diffuse bed for the 5.1 room without any reverb.
- **Cost.** Two 32768-point FFTs per hop per layer is cheap on the NUC; on a phone rendering
  a headphone listener it needs measuring.
- **Does the sieve colour too much?** Tuning hard enough to follow chords may take away the
  recorded colour that was the point. Measure where that line is.

## Sources to read when this is picked up

- Paul Nasca, PaulStretch (2006): the original description of the algorithm.
- Spectral phase randomisation and overlap-add: any STFT reference (window choice, hop = window ÷ 2,
  Hann window, constant overlap-add).
- Chroma features: Fujishima (1999), "Realtime chord recognition of musical sound"; Müller,
  *Fundamentals of Music Processing*, the chroma chapter.
