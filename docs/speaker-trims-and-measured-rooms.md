# Speaker trims, measured rooms, WFS and BRS

Written 2026-12-05, after reading the SoundScape Renderer's manual (SSR, github.com/
SoundScapeRenderer/ssr; TU Berlin, Uni Rostock, Chalmers). Ideas kept for later; nothing
is built. SSR is GPLv3: nothing here comes from its code, and anything built from this is
written from the manual's description and the papers it cites.

## 1. A delay and level trim per speaker

**What is missing.** A speaker in Atrium is a position and a channel
(`Speaker` in `crates/core/src/speaker/layout.rs`). The renderers assume the sound from every
speaker reaches the listening spot at the same time and level. In a real living room it does
not: with the centre at 2.5 m and the surrounds at 1.5 m, the surrounds' sound arrives
1.0 m ÷ 343 m/s ≈ 2.9 ms early and, by 1/r, 20·log10(2.5/1.5) ≈ 4.4 dB louder. Precedence
pulls a phantom image towards the earlier speaker, so images lean to the near speakers and
the space around the listener tilts: what `project_3d_space_is_the_experience` cares about
most.

**What SSR does.** Every speaker in its setup file may carry a `delay` (seconds) and a
`weight` (linear gain). Its VBAP renderer applies them as given. Its Ambisonics renderer
works them out itself: every speaker nearer to the listening spot than the farthest is
delayed and lowered to match the farthest. AV receivers do the same as "speaker distance"
and "level" in their setup.

**What it would be here.** A pure function, testable without a device (the
`invalidation_since` model in `AGENTS.md`): given the speaker positions and the listening
spot, return each speaker's delay and gain.

- Delay: `(d_max − d_i) / c`, with `c` from the engine's speed of sound at the scene's
  temperature, so the trims and the propagation delays use one number.
- Gain: `d_i / d_max` (1/r), so every speaker arrives at the spot as loud as the farthest.
  Never a boost: the farthest stays at unity, so nothing can clip that did not before.
- The LFE has no position and gets no trim, or the trim of the speaker it is set with.
- Per-speaker overrides on top, for a speaker that is quieter than its distance says
  (SSR's `weight`, and taper for an unequal setup).

**Where it belongs.** Speakers and the listening spot are the user's output device, not the
scene's (`project_output_belongs_to_the_app`), so the trims belong with the app's speaker
settings and are applied after rendering, per output channel, as a delay line and a gain.

**When it applies.** Only when Atrium drives the speakers itself (the NUC, a USB
interface). Through the Denon or another receiver, its own distance setup probably already
does it, and doing it twice would be wrong: the settings should say which one is in charge.

**How we would know it is right.**

- Unit tests: a speaker 1 m nearer is delayed 2.9 ms at 20 °C and lowered by 1/r, one at the
  same distance gets nothing, and the farthest always gets zero delay and unity gain.
- An offline render of one click through every speaker, measured at the listening spot's
  position: all arrivals line up within a sample, at one level.
- Then a measurement in the real room with a microphone at the listening spot. Not test
  tones: the gentle beep, or birds (`feedback_no_test_tones_on_speakers`).

## 2. Measured rooms as a reference for our room sound

**The idea.** SSR's Binaural Room Synthesis renderer plays each source through a binaural
room impulse response (BRIR) measured in a real room at the ears of a dummy head, one per
head angle, instead of simulating the room. We would not build that renderer. The useful
part is the data: real rooms measured at the ears are a ground truth our room model (FDN,
reflections, near field, HRTF) can be measured against, as the recipes were measured against
their seven pieces (`project_tools_before_generators`, `feedback_no_guessing_loops`).

**How it would go.**

1. Pick a measured room close to one we render: a meeting room, a hall.
2. Build the same room in Atrium: size, materials, the source's place, the listener's place
   and facing.
3. Render a short dry source both ways: convolved with the measured BRIR, and through
   Atrium.
4. `analyse --compare` the two (`docs/compare-plan.md`): the reverb tail per octave
   (RT60, EDT), early-to-late energy (C50/C80), the left/right difference, and the spectrum.

The gap is then a measured list, not "it sounds a bit off".

**Data SSR points to** (not fetched; each would need Pascal's OK, with its licence and size
named first):

- TU Berlin's "Sputnik" meeting room, FABIAN dummy head, 8 source positions
  (github.com/ssr-scenes/tu-berlin/tree/master/sputnik).
- The list of BRIR and HRIR collections at soundfieldsynthesis.org ("other resources").

**One related check.** SSR's default HRTFs are headphone-compensated: headphones are not
flat, and binaural playback needs them transparent. Whether our `assets/hrtf/default.sofa`
path does any headphone equalisation is worth checking at the same time. A measured BRIR
comparison would show it as a spectral tilt.

## 3. Wave Field Synthesis: the full version of "the speakers are microphones"

Added 2026-12-05, same source (SSR's `ssr-wfs` renderer and the papers its manual cites).
Pascal found it interesting; parked, nothing built.

**Why it matters to Atrium.** The goal (`project_atrium_goal_definition`) says the speakers
sit at the edge of an open block and emit what arrives there: "the speakers are kind of that
microphone". WFS is that idea done physically properly. By Huygens' principle, if a
closely spaced line or ring of speakers each plays the virtual sound field as it is at that
speaker's place (the right delay, the right level, and one shared spectral correction),
their waves add up to the real wavefront inside the ring. Our `WorldLocked` mode already
works this way in its sparse form: a delay and a level per speaker from the source's path to
that speaker.

**What it gives.**

- **No sweet spot.** Everyone in the room hears the source in the same place, wherever they
  stand. That is the listener-independent, many-listener room of
  `project_distributed_listener_rendering`, without per-listener rendering on the speakers.
- **Real distance.** A near source has a curved wavefront and a far one a flat one. Walking
  through the room, a near source changes direction quickly and a far one barely does
  (motion parallax), which no panning method gives.
- **Plane waves.** A source at infinity (the sea's horizon, a far thunder) can be a plane
  wave: the same direction from every place in the room, and no distance loss across it.
  SSR treats plane waves as their own source type.
- **Focused sources.** A source can be made to sound inside the ring, in front of the
  speakers, between the listeners: the wave converges to a point and spreads from there.
  It needs a pre-delay, because the speakers must play before the virtual source "sounds".
  Its known limit: it only works for listeners on the far side of the focus point.

**How it works, in short** (Spors, Rabenstein & Ahrens 2008, "The theory of Wave Field
Synthesis revisited", AES 124th Convention, the driving function SSR implements).

- Each speaker gets a delay of (distance from the virtual source to that speaker) ÷ c, and a
  gain from that distance and the angle between the speaker's facing and the wave's
  direction.
- Only speakers the wave reaches from behind take part (a selection by the speaker's facing).
  A source on the left drives the left part of the ring.
- One spectral correction for all speakers, applied once on the source's signal: a +3 dB
  per octave rise between a lower limit (about 100 Hz, below which the subwoofer takes over
  untouched) and the aliasing frequency. Without it the bass is boosted. SSR loads it as an
  impulse response made by a MATLAB script; here it would be designed in code.
- **Tapering:** where the array does not enclose the listening area, the speakers at its ends
  are faded down, so the open ends cause fewer artefacts (SSR uses the per-speaker
  `weight`).
- **2.5D:** a horizontal ring rebuilds the horizontal plane only, and its distance loss is
  correct at one reference distance, not everywhere. SSR handles distance loss centrally as
  1/r^exp for all renderers.
- **Delay carries distance.** WFS delays a far source by its whole travel time. SSR notes
  this makes a scene translate badly between renderers and planned a per-source switch. Our
  propagation delay already makes travel time a property of the path, so this is consistent
  here.

**The cost: speaker spacing.** WFS only rebuilds the wavefront below the spatial aliasing
frequency, roughly c ÷ (2 × spacing):

| Spacing | Wavefront rebuilt up to |
|---|---|
| 10 cm | ~1.7 kHz |
| 17 cm | ~1 kHz |
| 1.5–3 m (5.1 on a 3 m circle) | ~60–110 Hz |

Above it the field breaks into separate arrivals. Real installations rely on the ear
following the low-frequency wavefront and on precedence for the rest, and that works better
than the number suggests (Spors 2006 on aliasing for linear and circular arrays, cited in
SSR's manual). Research systems use dozens to hundreds of speakers, usually one horizontal
ring.

**What it would take here.**

- **Hardware first.** On the NUC's 5.1 it cannot work. A dense ring around the atrium (for
  example 32 to 64 small speakers on multichannel interfaces, with a subwoofer) would. That
  is Pascal's decision, and it comes before any code.
- **A `Wfs` render mode** beside WorldLocked, VBAP, DBAP and Ambisonics, in its own file per
  the crate layout in `AGENTS.md`: the driving function, the speaker selection, tapering,
  the correction filter and the pre-delay for focused sources.
- **Many outputs.** cpal and the output path would have to handle 32+ channels; the
  per-speaker delay lines grow with the ring's size (a 10 m ring is about 29 ms of delay).
- **Moving sources.** SSR's own note: its frame-wise cross-fade does not reproduce moving
  sources correctly; the physically correct way (Ahrens & Spors 2008, AES 124th and 125th
  Conventions) costs far more. A bird flying past is the case to test.
- **The room the speakers are in.** WFS assumes a free field; the atrium's own reflections
  add to the rebuilt field. How much that matters in a glass hall is a measurement, not a
  guess.

**How we would know it is right.** An offline render of the field on a grid of points
inside the ring (the engine can compute what each speaker emits and sum it at any point):
below the aliasing frequency the summed field should match a real point source's field in
direction and curvature at every grid point; above it, measure how far it departs. Then
listening in the real ring from several places.

## 4. Binaural Room Synthesis, and its modern form

Added 2026-12-05, same source (SSR's `ssr-brs` renderer). Pascal found it interesting;
parked, nothing built. Section 2 uses measured rooms only as a reference; this is about
playing them.

**What BRS is.** Each source is played through binaural room impulse responses (BRIRs)
measured in a real room at a dummy head's ears, one pair for every head angle (SSR: 1°
steps, 360 pairs, stored as a 720-channel file per source). Head tracking picks the pair for
the current angle. The source's position and distance are not computed at all: they are in
the measurement. It is the most convincing room on headphones there is, because it is the
room.

**Its limits for Atrium.**

- **Fixed positions.** One measured set per source position, and one listening spot. Only
  turning the head works, not moving sources or walking. Atrium's entities move.
- **Worlds that cannot be measured.** A church can be measured; a meadow, the sea, a forest
  cannot, and those are the focus (`project_atrium_goal_definition`). For outdoor worlds our
  own model stays the only way.
- **Size.** 360 angles × 2 ears × the response length, per source position.
- **Headphones only.** BRIRs are ear signals; they cannot feed the room's speakers.

**The modern form fits us better: a measured spatial room impulse response (SRIR).** Measure
the room once per source position with an Ambisonics microphone (or a small array, analysed
with the Spatial Decomposition Method, Tervo et al. 2013) instead of 360 binaural pairs.

- One measurement plays on **both** outputs: decoded to the speakers, or rendered binaurally
  through our HRTF.
- **Head rotation is a rotation of the sound field**, which Atrium's Ambisonics path and head
  tracking already allow. No per-angle responses.
- Libraries of measured Ambisonics responses of real churches and halls exist (OpenAIR, the
  University of York's library, among others); each has its own licence, to be checked and
  asked about before any download.

**The hybrid that keeps moving sources.**

- **Direct sound** from our own renderer: the HRTF or panning, distance, air absorption, the
  near field. Entities keep moving and keep their direction.
- **The room's reverb** from the measured response, convolved, in place of (or beside) the
  FDN for an enclosed world.
- The join needs care: the measured response contains its own direct sound and early
  reflections for one source position. Either cut the direct sound out of the measurement
  and keep only what follows, or keep its early part only for sources near the measured
  position. Which works is a measurement.

**Where it would help most.** The enclosed worlds where realism is hardest to model: the
monastery and cathedral (`environments/cathedral.yaml`, `docs/ui-design-plan.md`), a stone
hall, perhaps the glass atrium itself if one can be measured. The birds outside stay ours.

**What it would take here.**

- A partitioned convolver for long responses (a cathedral tail is several seconds: 4 s at
  48 kHz is 192 000 taps per channel). Our overlap-add convolver (`src/audio/convolver.rs`)
  is built for short HRIRs; a long tail needs uniformly or non-uniformly partitioned
  convolution to stay real-time.
- Ambisonics convolution: a first-order response is 4 channels, a higher-order one many
  more, each convolved.
- A loader for the formats these libraries use (B-format WAV, SOFA for SRIRs).
- A rule for when a scene uses a measured room instead of the FDN, and how the two meet at a
  door between an indoor and an outdoor world.

**How we would know it is right.** The same comparison as section 2, the other way round:
render a source through the measured room in Atrium and compare it with the measurement
itself (RT60 and EDT per octave, C50/C80, left/right difference). Then check that moving a
source away from the measured position degrades gracefully, not suddenly.

## Open

- **Which listening spot?** The trims are for one spot. With several people in the room
  (`project_distributed_listener_rendering`), the centre of the seating, or the main seat.
- **Is 1/r right for the gain?** In a room the reverberant field fills in, so a near
  speaker is less than 1/r louder at the spot. A microphone measurement decides; the delay
  is exact either way.
- **Does an AirPlay or Apple TV stream need it?** The receiver may or may not apply its own
  distance setup to a multichannel stream. Check per receiver.
