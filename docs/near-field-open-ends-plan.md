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

## Order and checks

1, then 3, then 2: the scene first, so the other two can be heard where they matter; the treble
because it affects every headphone sound, not only near ones. Each: unit tests of the pure
decision, a physics check (a value computed from the published model, as the near-field work
did), `cargo fmt`/`clippy`, tests, goldens, then Pascal listens.
