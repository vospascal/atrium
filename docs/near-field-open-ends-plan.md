# Near-field open ends: a plan

2026-11-30. The feeling of space close to you ([[3d-space-is-the-experience]]): three open
ends found while building near-field binaural (2026-11-22), none fixed yet. A plan, not built.
Each one measured first, then fixed against its measurement, then heard by Pascal.

## 1. Near field is built but barely heard

The near-field correction (`src/pipeline/renderers/binaural/near_field.rs`) works inside
1.2 m. The wisp was meant to show it, but `scenes/wisp.yaml` is a 5.1 speaker scene, its
darts land anywhere within 6 m of the room centre, and its centre is 1.2 m under the ears.
It came within 1 m about 2 % of the time when measured. So nothing in the repository lets
you hear a sound close to your head.

Plan: a headphone listening scene where a small source spends real time within a metre:
something that hovers around the head at 0.2–1 m and sometimes moves away to 3 m, so near and
far can be compared. A creature that really does that (a fly or a bee) fits
[[world-real-no-exaggeration]] better than the wisp. Measure how many seconds it spends inside
1.2 m before Pascal listens. A small change: a scene, maybe a flight range on the wisp preset.

Built 2026-12-04: `scenes/near-field.yaml` with `sources/creatures/wisp-close.yaml`. The wisp
gained three flight settings, each changing nothing when left out (all goldens identical):
`inner_range` (a column round its anchor it keeps clear, so anchored at the listener's feet
it never flies through the head; it slides round the column's edge), `far_range` and
`far_chance` (one new spot in seven out to 3 m). Measured over 30 minutes of flight
(`a_close_wisp_stays_near_the_head_and_sometimes_leaves`): inside 1.2 m of the ears 82 % of
the time (the room wisp about 2 %), past 2 m 10 %, never nearer than 25 cm. Two minutes on
headphones: 59 dBA, and the ears' level difference moving by 3-4 dB (s.d.) even below 1 kHz,
where a far source barely differs between the ears. Its sound is still the wisp's whirr (noise
pulsed at 48-82 Hz, 700 Hz-1.8 kHz), not a fly's buzz; a fly or bee voice would be new
generator work, only if the whirr does not show the near field well enough.

## 2. Each ear's own direction to a very near source (acoustic parallax)

Now both ears' HRIRs are looked up for the direction from the head's centre. For a far source
that is right. For a near one each ear sees the source from a different angle: 23° apart at
20 cm to the side (computed 2026-11-22). The near-field gains already use each ear's own angle;
the HRIR lookup does not.

Plan: look up each ear's HRIR for the direction from that ear to the source (the usual way, as
in the 3D Tune-In toolkit's near-field model; to be checked against its paper before building),
inside the switch-out distance only, so far sources render bit for bit as now (goldens).
Decision kept pure: a function from source position and head pose to the two lookup directions,
unit-tested (a source at 20 cm to the side gives ear directions about 23° apart; at 1.2 m and
beyond both equal the centre's). Cost: one more filter fetch per near source per update, at the
existing update interval.

Built 2026-12-05: `src/pipeline/renderers/binaural/parallax.rs`, after the paper (Cuevas-
Rodriguez et al., PLoS ONE 14(3): e0211899, 2019, "Anechoic path: HRIR selection and
interpolation"). What it says differs from the plan in three ways, all followed: the lookup
is not the direction from the ear to the source but the point where that line meets the
HRTF sphere (here the 1.4 m sphere round the head's centre), as a direction from the centre
("the projection of the vector from the ear to the source on the HRTF sphere", Romblom and
Cook); only the responses are per ear, the ITD stays that of the source's own direction
("without taking into account the acoustic parallax effect"); and the paper does it at every
distance, here it stays inside 1.2 m so far sources are bit for bit as before. The plan's
"23° at 20 cm to the side" was wrong: 23.6° is what each ear sees of a source 20 cm straight
ahead off the centre's direction; to the side the ears' lookups are 3.9° apart (83.5° and
87.4°; directly ear to source 4.6°), straight ahead at 20 cm 37.6° apart (±18.8°; directly
43.6°). At 1.2 m the projection is 0.60° off the centre's direction at worst (1.44° at 1 m,
6.5° at 50 cm), so each ear's lookup moves from the centre's to its projection over 1.2 m to
1.0 m, linearly in distance. Cost: two more lookups per near source per filter update (the
centre's stays, for the onsets). Measured on `scenes/near-field.yaml`, two minutes on
headphones, before and after (100 ms frames): the ears' level difference changes by 0.05 /
0.07 / 0.20 / 0.26 / 0.33 / 0.43 / 0.61 dB on average in the octaves 125 Hz to 8 kHz (nearest
tenth of the frames: 0.12 / 0.15 / 0.46 / 0.61 / 0.71 / 0.85 / 1.05 dB; 90th percentile up to
2.3 dB at 8 kHz); the spread of the ILD over the render 3.0 -> 3.0, 5.4 -> 5.2, 7.8 -> 7.7,
9.7 -> 9.8, 11.0 -> 11.3, 16.6 -> 16.8 dB in the octaves 125 Hz, 500 Hz, 1, 2, 4, 8 kHz; the
ITD, from the cross-correlation of 500 Hz to 2 kHz, mean -0.114 -> -0.115 ms, s.d. 0.415 ->
0.417 ms, the median frame unchanged and the 90th percentile of the change 0.021 ms, one
sample. Taking each ear's onset from its own lookup instead (the plan's first idea) moves the
same ITD by 0.042 ms at the 90th percentile: no difference worth the departure from the
paper. A small effect: it needs listening. Near the head each ear's lookup fades back to the
centre's direction, from 2 head radii (17.5 cm) in to 1.15 (10 cm) and inside: a projection
through a point inside the head means nothing. Without that the wisp scene's golden, which
flies through the head once, lost 2 dB of LAeq (6 dB off both ears inside 10 cm); with it
LAFmax moves 0.07 dB. Goldens blessed: near-field, wisp, binaural-beat-test and
binaural-beat-golden-ratio-delta (their tone sits 12 cm out, all of it inside 1.2 m).

## 3. The HRIR lookup dulls treble

Point sources come out about 1.8 dB quieter at 8 kHz than the measured HRIR, from how the SOFA
reader (`sofar` 0.2) blends neighbouring measurements. Two HRIRs whose onsets differ by a
fraction of a sample, added, cancel the highest frequencies a little.

Plan: measure first, across directions: the interpolated response against the nearest measured
one, per third octave, for the 710 KEMAR directions and between them. Then choose:

- **nearest measured direction** where the set is dense enough that the step between neighbours
  is under what anyone hears (KEMAR's 5° spacing near the horizon, coarser above), with the
  existing update crossfade hiding the switch; or
- **align, then blend**: remove each HRIR's onset delay before blending and add the blended
  delay back (the ITD line already carries a delay), so nothing cancels.

The measurement decides; the second is the textbook fix if the first's steps are heard. Goldens
change for every headphone scene: blessed with the measured reason.

Measured 2026-12-04: `sofar`'s `filter` (blended) against `filter_nointerp` (nearest
measured) at 48 kHz, every 1° of azimuth at seven elevations (2,520 directions, both ears;
a throwaway program, not kept). The mean of blended over nearest, per third octave:

| Elevation | 2 kHz | 4 kHz | 6.3 kHz | 8 kHz | 12.5 kHz | 16 kHz | Worst at 8 kHz |
|---|---|---|---|---|---|---|---|
| −30° | −0.1 | −0.4 | −0.9 | −1.2 | −2.4 | −3.0 | −7.1 |
| −15° | −0.2 | −0.4 | −1.7 | −2.7 | −1.6 | −4.0 | −7.2 |
| 0° | 0.0 | −0.2 | −0.4 | −0.6 | −1.8 | −2.5 | −3.4 |
| 15° | −0.2 | −1.2 | −2.8 | −4.0 | −7.0 | −7.1 | −14.5 |
| 30° | −0.3 | −0.8 | −1.7 | −1.8 | −2.1 | −2.8 | −6.0 |
| 45° | −3.0 | −7.7 | −4.1 | −2.7 | −3.6 | −6.0 | −6.8 (−18 at 4 kHz) |
| 60° | −0.6 | −1.0 | −0.7 | −1.1 | −1.8 | −2.3 | −4.2 |

A different direction alone would differ up and down and average near 0; these are all
losses, growing with frequency: cancellation. The file's delays are all 0, so the onsets are
inside the responses, as assumed. It is worse than the 1.8 dB noted: on the horizon small, a
few dB in the top octave; above and below, 1–4 dB at 8 kHz, and at 45° (where the measured
directions are furthest apart) 3–8 dB from 2 kHz up, which takes the elevation cues
themselves.

What it means for the choice: the crossfade between filter updates is one block, so
switching to the nearest measured direction would step 5° (on the horizon; 7–10° higher up)
in a few milliseconds, at an angle larger than the 1–2° anyone can hear in front. A moving
source, like the close wisp, would step. So: **align, then blend**, as the textbook fix
(time-aligned interpolation, Wenzel and Foster 1993): the measured responses each moved to a
common onset once at load, blended between the nearest measured directions, and the blended
onset given back through the ITD delay line the renderer already has (today it carries the
file's zero delays).

**Built 2026-12-04: align, then blend**, in `src/pipeline/renderers/binaural/aligned_hrirs.rs`
(design record: the README's "Between the measured directions"). At load each of the 710
measured responses has its onset found per ear (the envelope's first reach of a tenth of its
peak, between samples) and is moved to a common onset; a lookup blends the aligned responses of
the triangle of measured directions around the source, and its onsets with the same weights, and
the ITD delay line puts each ear's blended onset back. The same measurement as above, the new
lookup against the nearest measured response (2,520 directions, both ears, mean in dB per
third octave; the unit test `the_blend_keeps_the_treble_of_the_nearest_measured_response`
prints it, and `the_measurement_sees_the_loss_of_the_readers_own_blend` reproduces the old
table to the digit, so the two are the same measurement):

| Elevation | 2 kHz | 4 kHz | 6.3 kHz | 8 kHz | 12.5 kHz | 16 kHz | Worst at 8 kHz |
|---|---|---|---|---|---|---|---|
| −30° | 0.0 | 0.0 | −0.1 | −0.1 | −0.2 | −0.2 | −5.0 |
| −15° | −0.1 | −0.4 | −1.0 | −1.7 | +1.0 | −1.0 | −6.5 |
| 0° | 0.0 | −0.1 | −0.1 | −0.2 | −0.2 | −0.3 | −4.3 |
| 15° | 0.0 | −0.4 | −0.8 | −1.5 | +0.3 | −0.3 | −10.8 |
| 30° | 0.0 | 0.0 | 0.0 | 0.0 | −0.3 | −0.2 | −1.0 |
| 45° | 0.0 | 0.0 | 0.0 | 0.0 | −0.3 | −0.2 | −1.5 |
| 60° | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | −0.5 |

Against the table above: the horizon's −0.6 dB at 8 kHz and −2.5 at 16 kHz are −0.2 and −0.3;
at 45° the 3–8 dB from 2 kHz up is 0.0 to −0.3; at ±30° and 60° everything is within 0.3 dB. The
rows ±15° keep −1 to −2 dB at 8 kHz and are not loss: they are exactly halfway between two rows
of measurements, "nearest" there is always the same one of the two, and those rows differ from
each other by 2.2 dB at 8 kHz on average (+10° against +20°, left ear, measured); the blend sits
0.6 dB above the lower row, which is where a blend of two different directions goes (0.5 dB short of
the middle, the pinna's reflections having moved). The worst single direction is the genuine
difference between the blend and the nearest, not a loss, and did not all improve (0° row −3.4
to −4.3, the others −14.5 to −10.8, −7.1 to −5.0, −7.2 to −6.5, −6.0 to −1.0, −6.9 to −1.5,
−4.2 to −0.5).

Things the plan did not foresee, and the build had to answer:

- **The ITD line's linear interpolation was itself a treble loss.** It was never exercised (the
  file's delays are zero). With real, fractional onsets it takes |cos(ω/2)| at a half-sample
  delay: 1.25 dB at 8 kHz and 6 dB at 16 kHz at 48 kHz, which is the loss this section
  removes. It now reads by a 16-tap Kaiser (β = 5) windowed sinc, flat within 0.02 dB to 16 kHz
  at any fraction (a test), and its ring is 128 samples (delays of 7 to 119) so that the
  onsets fit at 96 kHz.
- **The measured positions had to be read from the file.** `sofar` does not expose them, and
  recovering them by sampling gives each cell's centroid, which for the lowest row (whose cell
  reaches the south pole) is many degrees off. `aligned_hrirs/measured.rs` reads
  `SourcePosition` with libmysofa directly (`libmysofa-sys`, the library `sofar` wraps): 710
  directions on rows −40° to 90°, a test.
- **The shipped set stops at −40°.** The triangulation needs a closed sphere, so the pole below
  is given the mean of the lowest ring, aligned.
- **Straight ahead has the same latency as before.** The common onset sits 7 samples (the
  least the line can delay) before the earliest measured onset, so every delay asked of the line
  is one it can give, and onset = common onset + delay exactly. At a measured direction the
  rendered impulse response is the measured HRIR within 0.1 % of its energy and without a lag
  (a test over eight measured directions).

### Afterwards (2026-12-05): minimum phase, and the notches between rows

The notches left open above were measured properly by leaving a row of the set out and
answering for it from the rows either side, 20° apart, against what was measured there (RMS dB,
2–16 kHz, 1/24 octave). The aligned measured waveforms: 2.24 on average, 7.98 at worst.
Blending log magnitudes: 2.2, about 6. Warping the spectra to move the notches: 2.1, about 6.
Minimum-phase versions of the responses, blended as before: 2.07 and 6.26. So the gain was
never in moving notches: summing measured waveforms digs notches of its own, and minimum-phase
responses do not. The set is now loaded as minimum-phase responses with a delay each, the
delay from their cross-correlation with the measured response (Nam, Abel and Smith 2008); the
worst 8 kHz third octave against the nearest went from −10.8 dB to −5.4. The README's
headphone section has the decisions.

### Afterwards (2026-12-05): parallax at every distance

The 1.2 m limit is gone: each ear's response is looked up at its own projection at every
distance, as the paper does. At 1.4 m that is the centre's direction; at 3 m each ear looks
1.9° past it, and from far off 3.6°. It no longer belongs to the probe's near-field switch,
which is now the distance variation function alone. Cost on the nature scene within noise
(474 against 477 µs a callback); eight headphone goldens blessed, the largest move 0.27 dB of
one ear's LAeq.

## Order and checks

1, then 3, then 2: the scene first, so the other two can be heard where they matter; the treble
because it affects every headphone sound, not only near ones. Each: unit tests of the pure
decision, a physics check (a value computed from the published model, as the near-field work
did), `cargo fmt`/`clippy`, tests, goldens, then Pascal listens.
