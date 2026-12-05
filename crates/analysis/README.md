# atrium-analysis

One report for a recording or a render: level, colour, texture, events, movement and space,
each from a published definition. The same measures for a field recording and for what the engine
renders, so the two can be compared. Measurements report differences; only listening judges.

```rust
let report = atrium_analysis::analyse(&Signal { interleaved, channels, sample_rate, channel_names }, &Settings { full_scale_db_spl });
let text = atrium_analysis::summary("heading", &report);      // one screen, every number with its unit
let png = atrium_analysis::picture("heading", &signal, &report); // 1600 px, panels on one time axis
```

And reports side by side, where other files differ from a reference:

```rust
let comparison = atrium_analysis::compare(&reference, &others);   // each a Compared: report, name, halves, timeline
let text = atrium_analysis::comparison_summary(&comparison);      // one screen: reference, each file, each difference
let png = atrium_analysis::comparison_picture(&reference, &others); // 1600 px of overlays, the reference black
```

And a long recording cut into its takes, the rests between them, their types and bouts:

```rust
let cut = atrium_analysis::cut(&signal, &CutSettings { band: None });  // every decision with its values
let text = atrium_analysis::cut_summary("heading", &cut);              // one screen: band, criterion, takes, gaps, types
let png = atrium_analysis::cut_picture("heading", &signal, &cut);      // takes boxed on the spectrogram, gaps, similarity
let audio = cut.takes[0].samples(&signal);                             // a take's samples, faded in and out
```

And the same measures on a stream, for the app's Analysis lanes while a scene plays:

```rust
let mut live = atrium_analysis::Live::new(sample_rate, channels, full_scale_db_spl);
live.push(&block, clock_sample);       // what the output played, from that clock sample on
let columns = live.take_columns();     // 50 ms each: spectrum, LAeq and LAF, onset, width, ILD
```

And how much a piece changes over tens of minutes, for a file of four minutes or more (also on its own, for an hour):

```rust
let span = atrium_analysis::long_span(&signal, &settings);   // None under 4 min: 30 s windows, likeness by distance, change points
let text = atrium_analysis::long_span_summary("heading", &span.unwrap());
let png = atrium_analysis::long_span_picture("heading", &span);       // the self-similarity matrix as a grey square, the novelty under it
let difference = atrium_analysis::compare_long_span(&reference, &other);  // lags, change points, tonal centre, tuning side by side
let text = atrium_analysis::long_span_comparison_summary("reference", &[("other".into(), difference)]);
```

And three tools for hearing where two files differ, where the dB tables see none:

```rust
let parts = atrium_analysis::split(&signal, &SplitSettings::default()); // tones, transients, noise; tones and noise low/middle/high
let coloured = atrium_analysis::match_colour(&reference, &other);       // other filtered to reference's long-term colour, gains per third octave
let heard = atrium_analysis::heard(&signal, &settings);                 // ISO 532-1 loudness, DIN 45692 sharpness, roughness; None uncalibrated
let text = atrium_analysis::parts_summary(&whole, &part_comparisons);   // part by part: heard, centroid, largest heard bands, tone share
```

`heard` is in every calibrated report of one or two channels (`Report::heard`), and the
comparison compares it (`Differences::heard`). `band_loudness` gives its 24 critical-band loudnesses (the summary's table, and what
`atrium-cli goldens` keeps).

`report` serialises to JSON (`report_version: 6`; 2 added `movement`, 3 `foreground`, 4 `heard`, 5 `long_span`, 6 the foreground's `clicks`), which the comparison reads back as it is;
a report JSON of another version is refused, not defaulted (`analyse --compare` names the version it reads), so a field read back always means what it says;
`Comparison` serialises to JSON too (`comparison_version: 6`; 2 added `movement`, 3 `foreground`, 4 `heard`, 5 `long_span`, 6 the foreground's `clicks`), and `Cut` (`cut_version: 1`). The
`atrium-cli analyse` (`crates/cli/src/analyse.rs`) decodes files, reads a render's sidecar and writes all three;
see run.md, "Analyse a file". The cutter's is `src/bin/cut.rs` ("Cut a recording"), and the
draft preset it writes is the engine's (`atrium::config::draft_preset`): this crate knows no
preset. `power_while_sounding` is the gated level the engine calibrates
presets with; it lives here so there is one.

Pure functions on samples: no engine type, no file, no I/O. The measures cannot depend on the
engine they measure, and every one is tested against a signal whose answer is known by hand.

## The measures

| Group | Measure | Definition |
|---|---|---|
| Level | Leq, LAeq, LCeq | IEC 61672-1 A and C weightings |
| | Level while it sounds | ITU-R BS.1770-4 gating, no K-weighting |
| | LAFmax, L10, L50, L90 | FAST (125 ms) time weighting; percentiles of LAF (ISO 1996-1) |
| | Peak, crest | Sample peak, peak over Leq |
| Colour | Third octaves 25 Hz–20 kHz, centroid | IEC 61260-1 base-ten bands |
| Texture | M1–M4, C, modulation power, C1 | McDermott and Simoncelli 2011, Experimental Procedures |
| Events | Onsets, their rate and intervals | librosa 0.10 `onset_detect` defaults |
| Space | IACC per octave, long-term and per 100 ms | ISO 3382-1 |
| | Width | 1 − IACC over 500 Hz, 1 and 2 kHz (Hidaka et al. 1995) |
| | Envelope coherence per octave | Correlation of the two ears' Hilbert band envelopes |
| | ILD per octave, ITD 88 Hz–1.4 kHz | Level difference; lag of the correlation peak |
| | 5.1 front against surround | L C R against Ls Rs |
| Movement | Partials: frequency, lines, width, level and pitch movement | Ours (see below), from 16 s spectra and each partial's band at baseband |
| | Partials at the ears: ILD, rotation of the interaural phase and its spread per 10 s; binaural beats | Ours: a binaural detune turns the phase at the frequency difference |
| | Each octave's level movement, its slope over 0.01–0.5 Hz, co-movement, centroid against level | 1 s frames; the slope as in Voss and Clarke 1975 |
| | Swells: rise, decay, skew of the level's change | Ours: topographic prominence ≥ 3 dB on a 2 s smoothed level |
| | Pulse 1–50 Hz: rate, depth, 10–90 % rise, 90–10 % decay | Ours: the power envelope's strongest rate, folded into its average cycle |
| Foreground | Struck notes: when, frequency, partials, prominence, ring; gaps; a steady beat | Ours: 85 ms frames, 150 Hz–6 kHz; a peak 8 dB over the largest level of its bins 1.0 to 0.15 s before, rising 8 dB over its neighbours' rise; the ring to −20 dB from a fitted line; the beat by a Rayleigh test, 1/3–5 Hz, p < 0.01 |
| | Noise swells: band, rise, fall, height over the bed, flatness; gaps | Ours: per third octave 500 Hz–16 kHz, the 1 s smoothed level over its 30 s median, a run over 1.5 dB reaching 6 dB for 1 s; adjacent bands joined; kept when the band's flatness says noise |
| | Crackle, per channel: clicks a second rising 6, 10, 15, 20, 25 dB; the variation of the gaps between 10 dB clicks; 10 dB clicks per 10 s (least, most); the strong clicks' colour re 1-2 kHz; the ears' correlation and level difference at them; the hiss under the whole | Ours, from the sketch in `docs/living-recipes-plan.md`: the 0.5 ms envelope of the channel above 3 kHz over its 50 ms running median, peaks within 2 ms merged (see `foreground/clicks.rs`) |
| | Leading notes per octave C2–B7: the notes loudest most often, how often that changes, the octave's level | Ours: 4 s Hann frames every 2 s, notes ±50 cents against A4 = 440 Hz; an octave reported when its loudest note holds on average a quarter of its power |
| Heard | Loudness (sone): mean, N5, N50; specific loudness on 240 steps of 0.1 Bark | ISO 532-1:2017, the method for time-varying sounds (Zwicker), free field, every 2 ms; N5 and N50 by the reference program's percentile. Needs the calibration; two channels are two ears, averaged |
| | Sharpness (acum): median over time | DIN 45692:2009 on each 2 ms specific loudness pattern loud enough (≥ 0.1 sone, about 18 phon) |
| | Roughness (asper): median over 200 ms frames; specific roughness on 47 channels, 0.5–23.5 Bark | Daniel and Weber 1997 (after Aures 1985): per channel modulation depth × correlation with the channels 1 Bark away, weighted; 1 asper = 1 kHz, 60 dB, 100 % AM at 70 Hz |
| Long span | Per 30 s window: note profile (power per semitone, 40 Hz–4 kHz), tonal centre and its share, loudest octave C1–C7, tuning in cents, LAeq, centroid, sub / low / middle / air balance, onsets a minute | Ours, from a Hann-frame mean power spectrum (frames 2^15 at 48 kHz); the tuning from the strongest peaks' offsets from A4 = 440 Hz equal temperament, power-weighted median (see `long_span/mod.rs`) |
| | Likeness by distance (30 s to 30 min): mean, minimum and 10th percentile of the cosine of note profiles; the band balances' mean absolute distance in dB; the whole self-similarity matrix | Ours; the cosine as in the sketch of `docs/living-recipes-plan.md` |
| | Change points: time, likeness drop, how long the turn takes | Foote 2000, "Automatic audio segmentation using a measure of audio novelty" (ICME): a Gaussian-tapered checkerboard kernel of four windows each side on the self-similarity matrix; threshold, drop and turn ours (see `long_span/change_points.rs`) |
| Tools | Parts: tones, transients, noise; tones and noise each low (< 300 Hz), middle, high (> 2.5 kHz), every part full length, the file's channels; the three add up to the file | Harmonic–percussive–residual separation (Driedger, Müller & Disch, ISMIR 2014; Fitzgerald, DAFx-10), tones from 0.68 s frames against the floor of the steady spectrum, transients from 21 ms frames; see `parts/mod.rs` |
| | Colour match: one file filtered to another's long-term colour, the gain per third octave | Welch spectra (0.68 s Hann frames), smoothed in log frequency (1/6 octave half-power exponential window, Hatziantoniou & Mourjopoulos 2000), √ of their ratio, ±30 dB, applied as one zero-phase gain |

## Layout

```text
src/
  lib.rs           facade: reexports only
  analyse.rs       the orchestration: each channel transformed once, the measures, the report
  report.rs        the Report types (serde), versioned
  signal.rs        Signal, Settings; how channels combine; the calibration
  spectrum.rs      the whole-file transform every filter works on
  envelope.rs      a band's Hilbert envelope at 400 Hz
  weighting.rs     A, C, FAST
  level.rs         Leq, the BS.1770 gate (power_while_sounding), percentiles
  bands.rs         third octaves and octaves
  texture/         McDermott and Simoncelli: filters.rs (cochlear and modulation banks), statistics.rs
  onsets.rs        spectral flux and librosa's peak picker
  space.rs         IACC, width, envelope coherence, ILD, ITD
  movement/        how tones and noise move: mod.rs (MovementBuilder: samples first, then each
                   channel's spectrum, then the report), one file per measure: lines.rs (lines,
                   clusters, widths), baseband.rs (a band at 400 Hz, complex), partials.rs (level,
                   pitch, interaural), beats.rs, slow.rs, swells.rs, pulse.rs
  foreground/      what stands out over the bed, on the channels' mean (the clicks per channel):
                   mod.rs, one file per measure: strikes.rs, noise_swells.rs, clicks.rs, leading.rs
  heard/           what is heard: mod.rs (Heard, heard, bark_to_hertz; the ears on threads),
                   loudness.rs (ISO 532-1, block for block), sharpness.rs (DIN 45692),
                   roughness.rs (Daniel and Weber), tests.rs
  parts/           the split: mod.rs (split, Part, PartName), separate.rs (tones, transients),
                   framing.rs, smoothing.rs (the frames and medians), registers.rs (low, middle,
                   high), tests.rs
  long_span/       how the piece changes over tens of minutes: mod.rs (long_span, the windows on
                   threads), window.rs (one window's measures from its mean power spectrum),
                   tuning.rs, likeness.rs (cosines, lags, the matrix), change_points.rs (novelty,
                   peaks, drop, turn), drift.rs, summary.rs, tests.rs
  colour_match.rs  one file filtered to another's colour
  notes.rs         note names (C4, A#4) for the summaries
  short_time.rs    power spectra of Hann frames, one at a time
  over_time.rs     the series the strip and the picture draw
  summary.rs       the one-screen text
  compare/         the comparison: mod.rs (Compared, compare), comparison.rs (the serde types),
                   one file per group (level, colour, texture, events, space, movement,
                   foreground, over_time, heard, long_span),
                   summary.rs (its one-screen text), parts.rs (the parts compared part by part:
                   parts_summary, the largest heard bands across parts, the tone share),
                   tests.rs (the acceptance checks)
  cut/             the cutter: mod.rs (cut, the steps in order), record.rs (the serde types),
                   one file per step: band.rs, bed.rs, events.rs, criterion.rs, edges.rs,
                   drops.rs, measures.rs, types.rs, bouts.rs; summary.rs, tests.rs
  picture/         mod.rs (layout), spectrogram.rs, curves.rs, canvas.rs, font.rs;
                   comparison.rs (the comparison's picture) on axes.rs (overlay panels);
                   cut.rs (the cut's picture), long_span.rs (the matrix and the novelty)
  frequency_rows.rs  the spectrogram's axis (20 Hz to 20 kHz, log) and window, picture and live
  live/            the stream: mod.rs (Live, Column), a_weighting.rs, spectrum.rs, onsets.rs
  statistics.rs    decibels, quantiles, correlation
  test_signals.rs  noise, pink noise, sines (tests only)
```

## Decisions that look wrong and are right

- **Every filter is a gain on one Fourier transform of the whole file, not an IIR filter.** The
  bilinear-transform A-weighting every audio library uses is 1 dB low at 10 kHz at 48 kHz (it
  maps 11.7 kHz to 10 kHz, and its two extra poles become zeros at Nyquist); IEC 61672-1's
  tolerance there is generous, the acceptance check (±0.2 dB) is not. On the spectrum the
  analytic curve holds to the hundredth of a decibel and the filter is zero-phase. The blackbird
  levels were set with A-weighting done the same way, and the analyser reproduces their LAFmax
  over the gated level (7.6, 6.3, 6.6 dB against 7.6, 6.3, 6.7). The cost is memory: a few
  copies of each channel at once.
- **The transform is not a power of two.** Its length is a multiple of
  `sample_rate / gcd(sample_rate, 400)` (120 at 48 kHz, 441 at 44.1 kHz) times a power of two,
  so 400 Hz is a whole number of bins and every envelope comes out at exactly 400 Hz from an
  inverse transform, with no interpolation. rustfft handles the factors 3, 5 and 7 efficiently.
- **0 dBFS is an RMS of 1.0, so a full-scale sine reads −3.01 dBFS**, not 0 as AES17 has it.
  The engine is calibrated in RMS (`target_rms` at `spl_reference`), and the sidecar's
  `full_scale_db_spl` is the SPL of RMS 1.0; with the sine convention every level would carry a
  3 dB offset to explain.
- **Two channels are averaged, three or more summed.** Two channels are ears: a source in front
  reaches each ear at its full level, and the level a person hears is that, not twice it. Speaker
  channels add at the listener, and a source panned with power-preserving gains then reads its
  own level. A stereo music file is read as ears too.
- **The level while sounding gates at 0 dB SPL when the calibration is known, not at −70 dBFS.**
  BS.1770's absolute gate is for broadcast levels. A render at the engine's own level puts the
  meadow's 42 dB SPL wind at −72 dBFS: the −70 dBFS gate called the whole file silence, and a
  `--normalise`d copy of the same render read 42 dB. In dB SPL the gate is the same at any gain.
  `power_while_sounding`, for takes, keeps −70 dBFS: takes are recordings at a recording's level.
- **The onset spectrogram is in dB relative to its loudest cell, not to 1 as librosa's.** The
  flux is a difference of decibels, so a constant reference changes nothing, except where
  librosa's 10⁻¹⁰ power floor bites, which it does at the engine's quiet level. Relative to the
  loudest cell, a render and its normalised copy give the same onsets.
- **An onset must also rise 0.75 dB above the median rise of the second around it**, beyond
  librosa's method. librosa scales the flux to 0–1, so steady noise is picked at its own
  wobble: the meadow's wind alone gave 67 onsets a minute. Measured in dB, 99.9 % of that
  wind's frames rise at most 0.5 dB above the median rise, while a bird's syllable starting
  stands 2–8 dB above it (blackbird, robin, dunnock, blue tit takes). With the threshold the
  wind gives none and the meadow mix about 50 a minute, its syllables starting through the wind.
- **Texture is measured per channel and the statistics averaged, weighted by power; the
  channels are not mixed down first.** At the ears a diffuse wind is decorrelated above
  500 Hz; summing the ears would partly cancel and partly add the two envelopes and make the
  wind's statistics more Gaussian than either ear's. The weights make a silent channel (quad's
  C and LFE) count for nothing.
- **Width in the strip and the picture (frame mean) is lower than the long-term width.** The
  wind alone reads 0.94 over the whole file and 0.87 per 100 ms frame. A correlation over
  100 ms of a band 700 Hz wide has a positive bias of the order of 1/√(B·T) ≈ 0.1 for
  uncorrelated signals, and IACC takes its absolute value; over 60 s that bias is gone. Both
  are reported, each named for what it is.
- **Envelope coherence uses the texture's envelope, lowpassed at 200 Hz.** Hand-derived, the
  coherence of two independent noises sharing one 2 Hz swing of depth 1 is 0.55 with the full
  Hilbert envelope and about 0.82 at 2 kHz with the lowpass, because the lowpass removes most of
  each ear's own Rayleigh fluctuation. Hearing smooths envelopes too; the number is what the
  acceptance check (above 0.8) asks of it, with little margin at 2 kHz.
- **ITD is the lag of the largest positive correlation, IACC of the largest absolute one.**
  ISO 3382-1 defines IACC on |IACF|; a timing difference read from a negative peak would be a
  polarity inversion, not a delay.
- **FAST starts from the mean power of the first 125 ms, not from silence.** From silence a
  file opens with a quarter second of rising level that pulls L90 down.
- **The LAF series keeps the largest value in each 25 ms**, not a sample: a 2 ms event's peak
  is then in the series however coarsely it is drawn.
- **Kurtosis is not excess kurtosis** (a Gaussian's is 3), as the paper writes M4.
- **C2 is left out.** It needs analytic modulation bands and phase doubling for every
  subband; it separates crackling from noise more than it describes wind or rain. Add it when
  a comparison needs it.
- **The picture draws text with a 5×7 bitmap font in the crate**, not a font crate or file: no
  dependency, the same pixels everywhere, and readable at twice its size in a 1600 px image.

### Decisions that look wrong and are right, movement

What each movement measure tells, and the literature it answers to, is in
docs/tone-and-noise-movement.md; the definitions are in each file's header.

- **A line counts only if the spectrum dips 6 dB before any higher point within 2 Hz.**
  Without it, ambient pads read as clusters of 25 to 77 voices 0.25–0.36 Hz apart: the ripple
  on one partial whose pitch wanders, smeared into a hump by the 16 s frames (a mean of 14
  frames scatters about 1.2 dB, four to six bins apart). A throwaway script without the rule
  reported "every partial a cluster 0.45–0.8 Hz apart" for seven pieces; with it most are one
  wandering partial 2–9 Hz wide.
- **Lines more than 20 dB under their cluster's strongest are not voices.** A pure 82.41 Hz pedal
  tone read as six lines from its −28 dB sidebands, and chains of faint lines joined separate
  partials into one.
- **A partial's band is its −20 dB width, 0.75 to 2 Hz past its outer lines.** With a fixed
  ±0.75 Hz a wandering partial's shoulders fell outside its band: pitch wander read 2–4 cents
  where the whole hump gives 6–15.
- **The band's edges roll off over 0.5 Hz, and the partial measures leave out 2 s at each end.**
  A hard-edged band rings as 1/t: a steady sine wandered by 1 % in level two seconds into the
  file. The roll-off takes about 1/0.5 Hz = 2 s to settle where the file starts and stops (0.75 %
  off 1.5 s from the end, under 0.08 % from 2.5 s).
- **The interaural reading is a rotation rate and its spread per 10 s, not a coherence over the
  whole file.** A real 0.46 Hz detune (one ear's voice steadily higher) drifts a little over
  four minutes; a whole-file coherence piled those drifts into radians and read 0.01, the same as
  unrelated voices. Local coherence within 10 s did not separate them either, because voices
  beating inside the band break the phase up. What a detune keeps is its rate from stretch to
  stretch.
- **Binaural beats are pairs of one-ear partials, besides the rotation.** A beat over 2 Hz puts
  its two tones in different clusters, each mostly in one ear, so a rotation within one band
  never sees it.
- **A partial more than 60 dB under the whole file is dropped.** A clean render has no noise
  floor: a 100 Hz sine's rounding products at 1.5–7.3 kHz, 140 dB down, stood 10 dB over their
  surroundings and filled ten of the twelve partials.
- **The pulse's rate is found on the power envelope; the amplitude is used only for the
  cycle.** The square root that turns power into amplitude makes harmonics that fold back at
  400 Hz: a harmonic tone on 39 Hz showed a 49 Hz "pulse" (351 Hz folded). A boxcar envelope
  would alias the squared carrier instead (a steady 210 Hz tone pulsing at 20 Hz), so the power
  is lowpassed at 200 Hz on the whole file's transform.
- **A pulse needs an absolute depth as well as 20 dB over the median rate.** A clean render has
  no noise floor, so the median says nothing: a pure harmonic tone passed at 21 Hz, 75 dB over a
  median of rounding error. The rate's line must modulate the power by 0.06 (an amplitude depth
  of 0.03, half the smallest heard on noise) and the folded cycle be at least 0.03 deep.
- **Rates within 5 % of a partial are its pitch, not a pulse.** A harmonic tone repeats at its
  fundamental: a 38.9 Hz drone read as a 38.65 Hz pulse, and at 2 % its detuned second voices
  still gave 37.87 Hz (116.20 − 78.25).
- **The swells' 2 s smoothing shifts their corners, and the tests say by how much.** A swell
  rising in 2 s and falling in 8 reads 3.2 s and 6.8 s: the smoothed trough lands 0.4 s late, the
  peak 1.6 s late. Still plainly quick up and slow down; the skew of the change says the same
  without the shift.
- **Movement runs on every analysis, not behind a flag.** It adds about 20 % (6.3 s for three
  minutes of stereo at 48 kHz, from 5.2 s); the engine's own tests call `analyse` on short
  renders, where it costs less.
- **The foreground measures replace hand scans that were wrong twice.** While Astral Ambience
  "Calm" was rebuilt as a recipe, its tings and swooshes were measured with throwaway scripts: a
  band's level over its running median, an event where it rose 6 dB. That scan split one ringing
  ting into several and counted the pad's shimmer, so it reported runs of one to six pings
  0.1–0.7 s apart and "no steady beat" (a phase coherence of 0.34 against 0.15 by chance), and a
  spectrum taken after minus before said the tings held "nothing above 700 Hz". The recipe was
  built on that and heard as wrong. Measured properly, the same clip has 22 tings in two minutes,
  every one on a grid of 0.857 s (70 a minute, coherence 0.92 to 0.99), most with an octave above
  them 15–25 dB under. Each rule below exists because the simpler one failed on that clip.
- **A strike is judged against the loudest its bin was in the second before, not its median or
  its level just before.** A pad of detuned voices beats: a bin fades and comes back by 10 dB
  within 0.1 s, several times a second. Coming back reaches the previous second's maximum; a
  strike goes 8 dB over it. The cost: a note struck again within a second, no louder, is not
  seen.
- **A strike must rise alone: its 8 dB are counted over the rise of the bins around it.** A
  swoosh lifts every bin of its band 12 dB in a second, and each bin of noise jumps about on its
  own, so the first rule alone found 43 "strikes" in Calm's four swooshes. Requiring a tone
  12 dB over its neighbours was tried first and still let 2 through in three synthetic swooshes;
  it would also hide a strike among a pad's neighbouring notes. Two doubtful strikes of 22 remain
  on Calm, 48 and 60 dB under the file, at a swoosh's start.
- **A strike is not overtaken by 6 dB in the half second after it.** A note fading in from
  silence also rises 8 dB in 0.15 s, at its very start, since dB grow fastest from nothing; five
  beating voices give that start a local peak. Our own render read one as a strike 45 dB under
  the file, the only one off the beat. "Not overtaken at all" was tried first and cost three of
  Calm's real tings, whose note the pad takes up within the half second.
- **A candidate 20 dB over its neighbours is a tone whatever they did.** Over silence the only
  thing in a strike's neighbouring bins is its own spill, which "rises" 140 dB out of nothing;
  without this, every ping in the tests over silence was refused.
- **A strike's time is its steepest rise in amplitude, not in dB.** In dB the steepest rise is
  the first frame the onset touches, half a window early, and earlier the quieter the bed:
  32–43 ms in the tests. A Hann frame's amplitude grows fastest when the onset passes its centre:
  2.5 ms.
- **The ring is the strike's own decay, not its tail.** The fitted line stops 30 dB under the
  peak or 3 dB over what sounded before. Calm's tings fall 20 dB in 0.23–0.77 s and are heard to
  "echo out": the echo is a reverb tail under that, which this does not measure.
- **The beat is a Rayleigh test over every rate from 1/3 to 5 Hz, and the lowest peak within
  20 % of the best is reported.** Strikes every 0.5 s cohere at 2 Hz and at 4 Hz alike; and the
  grid point just under 2 Hz still reads 0.93 of the peak, so "the lowest rate" without "peak"
  gave 0.5045 s. It was 10 % until one stray strike among fifteen on a grid of 0.857 s halved
  the beat reported: the grid's own rate reads 13/15 = 0.87 of twice that rate, which the stray
  happened to fit.
- **A swell of noise reads a flatness of 0.56, not 1, and it is taken per third octave.** One
  frame's bins of noise are exponentially distributed, whose geometric mean lies exp(−γ) under
  the arithmetic. Over a swell's whole band as one, noise with a tilted spectrum read 0.25–0.29
  (Calm's swooshes, 1.8–17.8 kHz), hard on the gate; the median of its third octaves reads
  0.46–0.54. The gate is 0.3; a band of the pad's harmonics swelling read 0.24.
- **An octave has a leading note only when that note holds a quarter of its power.** Noise has a
  "loudest note" too, and in white noise it is the top one, whose band is 1.89 times as wide in
  hertz as the bottom one's; its share of the octave is 0.09–0.14.
- **The foreground is measured on the channels' mean, except the clicks.** What stands out in
  one ear stands out in the mean, at most 6 dB lower, and every measure here is relative. Per ear
  would double the cost and give two lists to reconcile. A crackle's ears are independent (the
  original's two ears correlate 0.15–0.34 around a strong click): the mean would halve the height
  of every click and say nothing of the ears.

### Decisions that look wrong and are right, clicks

The definition is in the header of `foreground/clicks.rs`; it is the sketch's, kept, because the
sketch's numbers (the plan, "A fourth reference") are what a crackle generator is set from.

- **The clicks are found per channel and the numbers combined as the crate combines ears: the
  rates and the 10 s counts are means of the channels', the gaps pooled.** A pair is the ears
  or L and R of a speaker layout (`pair_of`); one channel is itself; any other layout reads its
  first channel (a 5.1 file's LFE and surrounds would dilute the rate). `Clicks::channels` says
  which.
- **The rate at 6 dB is mostly the hiss's own statistics on real material; 10 dB and up are
  clicks.** A 0.5 ms window of noise above 3 kHz holds as few as 5 independent values when the
  recording's high end is band-limited, and its envelope then crosses 6 dB over its median by
  chance: Astral Ambience "Calm" (`gP3BBaoU0_E-1200-1380`, no crackle) reads 8.6 a second at 6
  dB, 0.02 at 10 and none above. White noise to 24 kHz reads none at 6 dB (the tests). The 6 dB
  row is the sketch's "hiss" and is kept for comparing like with like; a crackle's claim rests on
  the 10 dB row and the gap variation.
- **Hiss is the RMS outside ±2 ms of every click, not the median envelope.** The median of a
  24-sample RMS of noise reads 0.12 dB under the noise's power, and the test of a known hiss
  under a loud tone wants the power. Faint ticks under 6 dB stay in the hiss, as in the sketch.
- **The height is over the median, with the median floored at 10⁻⁶.** A clean render has no
  noise floor: its rounding noise at −140 dBFS would be a hiss for a click to "rise" 100 dB over.
  The floor is −120 dBFS, below any hiss that is heard.
- **Peaks within 2 ms merge by suppression, not by chaining.** Chaining joins click after click
  of a dense crackle into one; suppression keeps the largest of each 2 ms and then the next
  largest beyond it. The cost: in a Poisson train at 14 a second about 4 % of clicks fall within
  2 ms of a larger one and are not counted (the rate test allows for it).
- **The high-pass is a fourth-order Butterworth gain on the whole-file transform, zero-phase**,
  like every filter here. A brick wall at 3 kHz rings before each click and spreads it over
  2 ms; this one is −24 dB an octave under the corner and does not smear the click's start. How far
  it keeps a pad out of the detection is the plan's figure (45 dB and more under the whole above
  3 kHz), not measured here.
- **The colour sums power over the clicks before taking the octaves' ratio.** One click's 5 ms
  window is a single periodogram, whose bins scatter by 5.6 dB by chance; summed over dozens of
  clicks it is a Welch average. The loudest clicks count most. It is read from the channel
  unfiltered (so 1-2 kHz exists), which means music under a click is in it too: a piece whose
  pad is loud at 1-2 kHz reads its clicks duller than they are.
- **Ears are the correlation, signed, in ±2.5 ms of the click, of the high-passed channels, and
  the median over the strong clicks of either ear.** Independent clicks read 0 (the test: under
  0.15), an inverted copy −1. The window holds 240 samples, so the same click over each ear's own
  hiss reads under 1: 0.99 at 30 dB over the hiss (tested), about 0.84 at 17 dB (by the same
  energy count, not tested). The original's 0.15–0.34 is the plan's figure, not reproduced here.
- **The tests build clicks as 12-sample bursts, not single samples.** A single sample's
  energy falls across two 0.5 ms windows by luck of alignment and read 6.0 to 9.4 dB for one
  amplitude; a burst of 0.25 ms lies wholly in one window wherever it falls, and reads its built
  height within 2 dB (0.7 on the mean). The tests state the height in dB over the hiss from the
  burst's energy, the Butterworth's passed share (0.878) and the median of a chi-squared mean
  square (0.972).
- **A file under a second has no clicks measured**, and a silent file reads none: rates 0, no
  hiss. One under 10 s has no steadiness; under ten gaps no variation; under five strong clicks
  no colour or ears. Each is a None, never a default.

### Decisions that look wrong and are right, heard

Each model is tested against the values its own standard or paper gives; the chains are in
the headers of `heard/loudness.rs`, `heard/sharpness.rs` and `heard/roughness.rs`.

- **Loudness filters with the standard's own third-octave filters, not a gain on one
  transform.** The one exception to the crate's rule: ISO 532-1's reference values (Annex B)
  are defined with these filters and their time behaviour, and the loudness of a tone pulse
  depends on them.
- **Other sample rates are resampled to 48 kHz, not the filters moved.** The filters are only
  defined at 48 kHz and are not a textbook design that could be redone (a third-order
  Butterworth band-pass with third-octave edges misses Table A.2 in the second digit); moving
  them by a frequency transformation keeps one frequency per band in place, not both edges:
  tried, the 12.5 kHz band's upper edge moved 6 % at 96 kHz and pink noise read 1.1 % louder.
- **Two channels are two ears, each measured alone and averaged.** The models are defined for
  one signal. Binaural loudness summation is not modelled: the mean is the loudness of a
  typical ear, the one-channel value when the ears hear the same, and two renders through the
  same ears compare fairly either way. Three or more channels are speaker feeds, which nobody
  hears as they are: nothing is given.
- **Nothing without a calibration.** All three depend on the absolute level; without it
  `heard` gives nothing rather than a guess.
- **Sharpness divides by the pattern's own integral, not ISO 532-1's temporally weighted
  total.** The sharpness is then the weighted centre of the pattern it comes from even while a
  sound starts or stops; for a steady sound the two are the same. A pattern under 0.1 sone
  (about 18 phon) has none: near the threshold its centre is the threshold's shape, not the
  sound's, and wanders.
- **The roughness envelope is the analytic signal's magnitude, not the rectified excitation.**
  Rectifying, as Daniel and Weber's implementation (and MoSQITo) does, puts the carrier's second
  harmonic into the envelope; below a 320 Hz carrier that lands inside the modulation filters'
  pass band and reads as modulation. The pad this was built for sits at 100–400 Hz. The
  analytic magnitude has no carrier in it: a steady 100 Hz sine reads 0.0000.
- **The Hann window's own shape is taken out of roughness.** It is a steady sine's envelope
  within a frame, all in envelope bins 0 and 1 (0 and 5 Hz); `H` is zero there, so a steady sine
  reads exactly 0, and the window's raising of rms over mean (1 / 0.8165) is divided out of m*.
- **Aures' table weights the square.** Read as g and squared, an 8 kHz carrier reads 0.13
  asper and a 4 kHz one 0.31 at their best rates, far below the 0.4–0.8 published (Fastl and
  Zwicker Fig. 11.3); used as g² (as MoSQITo uses it) 0.39 and 0.69, and 125–500 Hz carriers
  0.37–0.62.
- **Each roughness channel's envelope is computed at its own rate**, shifted to baseband and
  sampled at twice its bandwidth: four times gave the same numbers to four decimals, and three
  minutes of pink noise take 1.4 s (release), not 4.
- **The ear signals are taken as the free-field level at the listener's place**, which is what
  ISO 532-1 expects. A binaural render already holds the head's filtering, and the standard's
  ear transmission (A0) counts much of it again: near 2–5 kHz an HRTF render reads louder and
  sharper than the free-field sound it stands for. Through the same HRTF the error is common to
  both files.

### Decisions that look wrong and are right, parts

The numbers for the rejected versions were measured on a prototype with the same test signals
while it was designed (`parts/mod.rs`).

- **The tone frame is 0.68 s, not Driedger's 0.19 s.** A chord of notes with three voices 14
  cents apart, a semitone to a whole step apart, fills a 0.34 s frame's bins from 160 to 225 Hz:
  only 79 % of it read as tones; at 0.68 s, 98 %. The cost: a tone's start and end are smeared
  over a third of a second, and a glide must be slow (5 Hz/s: 99.9 % tone, 20 Hz/s: 98.5 %,
  50 Hz/s: 23 %).
- **A bin is compared with the floor of the steady spectrum, not the steady part with the
  frame's frequency median as Fitzgerald and Driedger do.** Our hum is white noise band-passed
  150–213 Hz, as wide as that chord: their frequency median wide enough to see past the chord
  sees past the hum too, which then reads as tone; a narrow one reads the chord as noise. What
  tells them apart is that the chord's steady spectrum has peaks and gaps and the hum's is flat.
  It also keeps a swell of noise out: against the frame 3.6 % of it read as tone, against the
  floor 0.1 %.
- **The floor is the 25th percentile, not the median.** Around a note of a close chord its own
  and its neighbours' lines fill more than half of ±25 Hz: with the median, semitone clusters at
  E3 and E4 read 39–64 % tone; with the 25th percentile 98 %. The cost is noise whose spectrum
  falls steeply within 25 Hz (a brick-wall band reads partly as tone; brown noise under a
  fourth-order 20 Hz high-pass 25 %). The recipe's noise layers have fourth-order Butterworth
  skirts, and the hum reads 98 % noise. Two one-sided floors, and asking for a dip either side
  of a line, were tried and dropped (the second broke the glides: 20 Hz/s, 0.2 %).
- **The steady spectrum is averaged over three bins before it is compared.** A 1.5 s median of
  overlapping frames is about three independent looks at a bin of noise, whose median stands
  three times over the mean about one time in twenty-five. The average costs a tone under 3 dB of
  a ratio of tens of dB, and took pink noise's share in Tones from 0.5 % to under 0.1 %.
- **The gains rise smoothly, and late: 6–9 dB for tones, 4.8–7.8 dB for transients.**
  Driedger's masks are binary; a bin of noise flickering across a binary threshold is heard as
  warbling, and these parts are for listening. A gain between 0 and 1 costs power
  (g² + (1 − g)² of the input's in the two parts): with gains from 2 to 4 times (his β = 2) the
  noise beside a sine lost up to 1.1 dB per third octave; from 4 to 8 times, 0.07 dB.
- **Tones first, transients from what is left** (Driedger's order). Transients first, a strong
  sine's sidelobes in the 21 ms frames raised the frequency median near it, and the noise beside
  a 440 Hz sine lost up to 4 dB to Transients.
- **The transient frequency median spans 1 kHz, twice Driedger's.** Over 11 bins its scatter let
  1.8 % of pink noise into Transients; over 23 bins 0.3 %.
- **Frames hanging over the file's ends take the decision of the nearest frame wholly inside,
  and the time medians count only those.** Counting the silent padding made the first and last
  half-second of a steady sine unsteady (an error 12 dB under it); now 26 dB under it in the
  first quarter second and 92 dB from 0.25 s. Mirroring into the padding was worse: the mirrored
  sine beats with the real one.
- **At DC and Nyquist the floor's window shrinks to stay centred.** Mirrored at DC, a spectrum
  falling steeply from 0 Hz (brown noise) is read twice on its falling side and the floor too
  low: 70 % of brown noise read as tone.
- **Noise is the input minus tones minus transients**, so the three parts add up to the file to
  the rounding of f32, and the registers to their part: nothing is lost or invented between
  them, which is what listening to one part alone needs.

### Decisions that look wrong and are right, colour match

- **Both spectra are smoothed before their ratio is taken, so the match carries colour and not
  notes.** The point is a listening test: if ours, filtered to the original's colour, sounds
  right, the difference was colour; if not, it is movement, texture or tones. Unsmoothed, the
  ratio would carry the original's lines over as a comb filter.
- **The smoothing window is a two-sided exponential in log frequency, half power 1/6 octave
  apart, not a Gaussian or rectangle.** Its equivalent rectangular width, 0.24 octave, is about
  the ear's critical band where most of a piece sits (ERB 0.23 octave at 500 Hz), so colour is
  resolved as finely as it is heard; and because w(x + Δ) ≥ w(x)·e^(−Δ/b) the smoothed spectrum
  changes by at most 3.01 dB per 1/12 octave however strong a line. A rectangle has no such
  bound: a strong line enters it in one step.
- **The Welch frame is 0.68 s**, so the lowest bands are resolved finer than the smoothing (an
  8192 frame's main lobe is half an octave wide at 31.5 Hz); a three-minute file still has over
  five hundred frames per channel.
- **The gain stops at the lower of 16 kHz and 0.9 × the lower Nyquist**, held beyond: above it a
  file's anti-alias rolloff is not its colour. It is clamped to ±30 dB; where the clamp bites,
  one file is nearly empty in that band and its colour cannot be matched, and the binary marks it.
- **The channels' spectra combine as the crate's levels do** (ears averaged, speakers summed),
  and one curve is applied to every channel, so the overall level as the crate reads it matches
  too and the stereo image is kept.

### Decisions that look wrong and are right, long span

What it is for: `docs/living-recipes-plan.md`. A recipe that never repeats must also develop
over tens of minutes as the references do, and the only way to say whether it does is the same
numbers for both. The definitions are in the header of `long_span/mod.rs` and, for the change
points, `long_span/change_points.rs`.

- **The full report does not run on an hour; `analyse --long-span` does.** Measured on one
  machine (14 cores, 96 GB): the whole report of 10 minutes of stereo at 48 kHz takes 19 s and
  3.7 GB; of an hour (`empty-600` looped six times) 144 s and 22.9 GB, because every channel is
  held as samples, as a whole-file spectrum and as filtered copies. Time is fine, memory is not
  (the spec's line was a few GB). The long-span section alone, on the same hour: 2.0 s and
  1.55 GB, of which the decoded file is 1.38 GB (f32, interleaved); it holds one window of each
  channel per thread and nothing else. So the section is in every report of four minutes or
  more *and* `--long-span` computes it alone from a file of any length, writing its own JSON
  that `--compare --long-span` reads back.
- **The channels' power spectra are combined as the report combines levels; they are not
  mixed down first.** Two ears are averaged, speakers summed. A mono mix cancels what is
  in antiphase (a test puts a tone in antiphase between the ears and still reads it) and its
  level would not be the report's LAeq. The cost is one transform per channel.
- **The note profile is power, not amplitude or decibels, and its cosine is the likeness.**
  That is what the sketch in the plan did and the numbers reproduce it: Calm 2 (ours, 10 min)
  0.77 at 30 s and 0.77 at 8 min (sketch 0.77 and 0.78), "it wasn't always empty" 0.99 at
  every distance, a three-minute clip looped to six 1.00. Power makes the strongest notes
  decide; a pad's quiet colour notes count for little, which is why the layers (band balances)
  are a second distance.
- **The lowest notes are smeared over their neighbours.** A semitone at 41 Hz is 2.4 Hz wide;
  the frame resolves 1.46 Hz bins and a Hann lobe is four bins wide. The profile is right to
  within a semitone down there, and the tuning (peak positions, interpolated) is not
  affected: a 55 Hz partial reads to a few cents.
- **Tuning is the median of the strongest peaks' offsets, weighted by power, from peaks 10 dB
  over their surroundings.** A mean offset is dragged by one stray partial; an unweighted median
  by the many faint ones. A broad partial 2–9 Hz wide still has a peak. It is None when no peak
  stands clear (a noise window) and wraps at ±50 cents: a piece tuned 50 cents off reads as
  either side.
- **A band's level is floored at −90 dB re the window.** A clean render has no noise floor, so
  its air band is at −140 dB where a recording's is at −60; without the floor the distance
  between layers would be dominated by a hundred decibels of nothing.
- **Onsets are counted per window with the report's detector, not once over the file.** The
  detector's spectrogram would be 345 MB twice over for an hour; per window it is 3 MB. A
  window's count is an integer in 30 s (2 a minute per onset) and the detector loses about one
  onset in a window at its ends, so the number is for comparing means over many windows, not
  windows.
- **Whole windows only.** The part of a file after its last whole 30 s is not measured; a
  file under four minutes (eight windows, the least that fits one kernel) has no long span.
- **Lags are counted in windows (1, 2, 4, 8, 16, 30, 60), so a lag is a distance in the
  file's own windows.** The mean, minimum and 10th percentile are of the cosine; the band
  balances' distance is the mirror (mean, maximum, 90th percentile): the lowest likeness is the
  largest distance.
- **A change point needs a novelty of 0.10.** Novelty is in likeness units: the windows
  around a change are 0.10 more alike to their own side than to the other. Steady material
  scatters well under that: ours at 10 minutes peaks at 0.040 (Calm 2, whose windows are only
  0.77 alike) and 0.016 ("it wasn't always empty"); a hard switch between two chords is
  1.00 and a cross-fade of two minutes 0.45. The threshold is 2.5 times the busiest
  steady piece measured; the references of an hour are in the paragraph below. It is ours, not
  from a publication. A change within two minutes of the file's start or end is invisible: the
  kernel needs four windows each side.
- **A turn's time is the span from 90 % to 10 % of the likeness's drop, so a two-minute
  cross-fade reads 70–80 s, not 120.** Hand-derived and tested: with power fading linearly
  the likeness to the first chord is (1−u)/√((1−u)²+u²), which is 90 % of its drop at u = 0.326
  and 10 % at 0.909. A change inside one window cannot read under 0.8 of a window (24 s). The
  point is that a reference and a render are read the same way, not that the number is the
  fade's length.
- **The matrix is kept whole in the JSON** (120 × 120 for an hour: 270 kB), as are the windows'
  profiles, so a later tool can compare windows of two files directly.
- **The picture is the matrix on its own (`long_span_picture`), not a panel of the
  analyser's.** That picture is built on a time axis in seconds up to a few minutes; the
  matrix is square and wants its own scale. `analyse --long-span --picture` draws it.

## The comparison

`compare` takes a reference and any number of other files, each a `Compared`: its report, a
short name, how it was made, its two halves analysed apart (read for the reference), what fixes
its timing (a render's scene, seed and stretch) and, for the picture, its samples. Every
difference is the other's value minus the reference's. It reports where files differ; only
listening says which is better.

| Group | Compared | As |
|---|---|---|
| Level shape | L10 − L90, LAFmax over the level while sounding, crest, LCeq − LAeq | Differences (dB) |
| Absolute level | LAeq, Leq, only when both files carry a calibration | Differences; marked beyond 1 dB, the JND ISO 3382-1 gives |
| Colour | Third octaves relative to each file's own Leq | The difference per band; its RMS over 50 Hz–16 kHz; the tilt (a least-squares line over octaves, 100 Hz–10 kHz) of each; the centroid ratio |
| Texture | M1, M2, M3, M4, C, modulation power, C1 | Per class the paper's SNR, 10·log10(Σ s² / Σ (s − s′)²), s the reference's; whether ≥ 20 dB (the paper's "converged"); a scatter floor (below); the three places (subbands, pairs, modulation rates) holding most of the error |
| Events | Onsets per minute, interval median, 10 % and 90 % | Differences and the rate's ratio |
| Space | Two two-channel files: IACC, envelope coherence, ILD spread per octave; width | Differences; width marked beyond 0.075, the JND of IACC (Cox, Davies & Lam 1993) |
| Movement | Partials as a whole: count, and medians of lines, width, level and pitch wander; partials detuned between the ears; partials at the same pitch one to one; binaural beats; each octave's movement and slope; swells a minute, their rise and decay; the pulse | Differences; the medians and the one-to-one pairs explained below |
| Foreground | Struck notes a minute and the medians of their gaps, ring and prominence; their median frequency; each file's beat; noise swells a minute, the medians of their band's edges, rise, fall and height; per octave either file reports, each file's leading notes and the octave's median level | Differences; frequencies as ratios (the strikes' as semitones in the summary), as two pieces seldom strike the same notes |
| Over time | The 25 ms LAF series and the width per 100 ms frame | Distributions (L95 … L5; width exceeded 90, 50, 10 %), and for two files on one timeline the largest difference and when |
| Heard | Both files with what is heard: loudness mean, N5, N50; sharpness; roughness; per critical band of one Bark (0–1 … 23–24 Bark, edges in Hz from Zwicker's table) the specific loudness and roughness | Differences; the bands listed again largest loudness difference first, the summary showing eight with the difference as a share of the reference's |

The picture overlays, on one set of axes per panel: the third-octave colour and the difference
from the reference; the modulation spectrum; the LAF distribution; the texture SNR per class
with its scatter floor; M2 and M4 per subband and C between neighbours; IACC and envelope
coherence per octave; and each file's spectrogram as a strip.

### Decisions that look wrong and are right, comparing

- **Each texture class carries a scatter floor, beyond the paper's 20 dB.** McDermott and
  Simoncelli imposed statistics on a synthetic sound until they matched; their SNR measured
  the imposing, not chance. Two independent takes of one sound differ by chance, and in
  statistics near zero that chance is most of Σ s²: two 30 s takes of the same white noise
  reach C 7.8 dB and C1 4.3 dB, M3 17.1 (the other classes 27 to 53 dB). By the paper's 20 dB
  alone every pair of noise recordings "differs in comodulation". The floor is the SNR two takes
  of the reference's sound would reach: the reference's halves are analysed apart, their squared
  error is 4c/T for a statistic whose estimate scatters with variance c/T, and two whole takes
  of T and T′ seconds would differ by c/T + c/T′, the halves' error times (1 + T/T′)/4. Between
  those two noise takes every class's SNR lay from 1.2 dB below its floor to 3.4 above, so a
  class counts as within the floor down to 3 dB below it. A class below 20 dB and below its
  floor is marked as a difference (`!`); below 20 dB and within it, as chance (`~`).
- **The floor comes from the reference's halves only.** The other file is taken to scatter as
  the reference does. The reference says what the sound is; and a file read from its report
  JSON has no halves, so needing the other's would make a report compare differently from the
  render it was written from (checked: through `analyse`, the same comparison to the bit, apart
  from the file's name).
- **M1 is compared after the overall level difference is taken out.** The envelope means follow
  the level: a gain g scales every compressed envelope, and so its mean, by g^0.3. The other's
  means are multiplied by 10^(−0.3·ΔL/20), ΔL the difference of the unweighted Leq in dBFS
  (the samples' level, whatever the calibration), as the colour is compared relative to Leq. The
  same noise 10 dB louder then has every class beyond 60 dB. What remains of M1 is the spectrum
  across subbands, so white against pink noise is 10.8 dB in M1 while their M2 and M4 converge.
- **The tilt is fitted on the bands' exact centres, 1000·10^(n/10) Hz, not the nominal ones.**
  White noise's third octaves rise 3.01 dB per octave only on the exact centres; on the
  nominal ones (125 for 125.9) the fit is off by a few hundredths.
- **A band more than 100 dB below its file's Leq counts as −100 dB.** An empty band (an MP3
  above its lowpass, a silent channel's) would otherwise put a hundred-odd dB into the RMS. No
  difference below that is one of colour.
- **The LAF distribution is relative to each file's L50 unless both are calibrated**, as all
  level is compared as shapes when either is not: a recording's dBFS says nothing of its SPL.
  It is taken from the report's 25 ms LAF series (the largest in each step), so its L10 can
  stand a tenth of a decibel above the report's own.
- **Two files line up only when both say so, alike.** The binary gives a render's timeline as its
  scene, seed, start, weather speed and the stretch cut from it; layout, mode, probe and a head
  turn change what is heard, not when. A recording has none and lines up with nothing, not even
  itself in another file. Only then is the over-time difference sample by sample.
- **Space is compared only between two two-channel files.** A 5.1 file's L/R pair is two
  loudspeakers, not two ears; its IACC against a pair of ears compares different things.
- **The spectrogram strips share one time scale, the longest file spanning the width, and each is
  relative to its own loudest cell.** A 3 s blackbird take is then a short strip beside a minute
  of wind, which is what they are; and an uncalibrated recording's cells have no level to share.

- **Movement compares partials as a whole and one to one, not in order.** Two files' strongest
  partials are seldom the same tones: a focus tone at 528 Hz against a pad on C. The whole is
  the median over each file's partials (lines, width, level and pitch wander); the one-to-one
  pairs are partials within 3 % of each other's frequency, nearest first, which is what a
  generator against a recording of the same note needs.
- **A partial counts as detuned between the ears at 0.3 Hz or more, its rate varying by less
  than half of it from one 10 s stretch to the next.** It is the line that separated the Cryo
  Chamber piece's 58.9 Hz detune (0.37 ± 0.15 Hz) from partials whose ears merely wander
  (turning at 0.0–0.1 Hz, ± about as much); set on those seven pieces, not on a published
  threshold.
- **Swells are compared a minute**, not as a count: the clips are two to four minutes long.
- **The heard bands are ranked by the difference of specific loudness in sone per Bark, not
  as a share of the reference.** A share ranks a band at the threshold, 0.001 against 0.003 sone
  per Bark, as a 200 % difference over the hum's 0.57 against 0.28; sone are what is heard, and
  the summary gives the share beside it. A band neither file reaches 0.001 sone per Bark in is
  not listed: the transients of a pad piece are silent, and eight rows of zeros said nothing.
- **A band's roughness is a trapezoid over the roughness channels**, the channel centred in the
  band whole and the two centred on its edges by half. The channels are one Bark wide every half
  Bark, so two of them would sit half a Bark off the band; this way every channel counts half a
  Bark over the bands, as in the total, and the bands add up to the roughness.
- **Parts are compared as tones, transients and noise only.** The registers are for listening:
  each is a third of a part, and its heard bands are already that part's bands. Each part is
  analysed as a file at the file's calibration, with no halves (no scatter floor for its
  texture): analysing the halves of three parts of two files would double the time for a floor
  the parts' purpose does not need.
- **The tone share is the tones' specific loudness over the three parts' added.** Loudness does
  not add: a part masked by another is heard less than its own loudness says, so the share says
  roughly how much of a band is tone, not whether the tone is heard over the noise. The summary
  says so where it prints it.

## The cutter

`cut` takes a long field recording and finds its takes: the calls or songs, each with its
attack and its decay, the rests between them, their types by shape and the runs of one type.
Every rule is a step of its own (docs/cutter-plan.md has the table and its sources); `Cut`
records each decision with the values behind it.

| Step | Rule | From |
|---|---|---|
| Band | The third octaves whose L1 − L90 lies within 6 dB of the largest; or `--band` | Raven's band-limited energy detector |
| Level | The channels' mean in the band, a reading every 1 ms over a frame of B·T = 5 | Ten degrees of freedom: noise never reaches the start threshold |
| Bed | 10th percentile over the 10 s behind and the 10 s ahead; the one the level around reaches | Raven's block percentile; the frog's 11 dB step |
| Events | Start 15 dB over the bed, end under 6 dB over it | Measured on the frog, not published |
| Takes | Events joined across gaps shorter than the bout criterion: two Poisson processes fitted to the gaps by maximum likelihood, if they fit better by BIC and give two peaks in log gap | Sibly, Nott & Fletcher 1990; Langton, Collett & Sibly 1995 |
| Edges | Back down the attack while above bed + 3 dB (0.3 s at most), on through the decay to bed + 3 dB (2 s at most); 5 ms raised-cosine fades outside | The plan; clicks tested |
| Dropped | Under 50 ms; cut off by the recording's ends; three samples running at full scale | |
| Measures | Duration, `power_while_sounding` of the channels' mean, re the loudest, SNR in the band, centroid; flagged under 20 dB SNR | |
| Types | Largest normalised cross-correlation of log-mel spectrograms over a shift, average linkage at 0.40 (provisional) | Raven, warbleR `cross_correlation` |

### Decisions that look wrong and are right, cutting

- **The band is picked by L1 − L90, not L10 − L90.** L10 is the level exceeded a tenth of the
  time: a bird calling for 150 ms every 4 s sounds 4 % of the time, and its band's L10 is the bed.
  By L10 every band was equally eventful, and the whole spectrum was detected in.
- **A reading averages B·T = 5, so its frame is longer in a narrower band** (2 ms wide, 22 ms in
  one third octave at 1 kHz). Readings of one length let the narrow low bands scatter most by
  chance, and noise alone looked eventful there. At ten degrees of freedom noise reaches the
  start threshold with a chance under 10⁻¹⁰ a reading.
- **The bed is not a window centred on the moment.** A centred 10th percentile drops as soon as
  a tenth of its window lies past a step down: 4 s of the loud side were measured against the
  quiet bed, 11 dB too low, and noise became a take. The bed behind and the bed ahead are both
  taken; where the level around the moment stands above the larger, the larger is the bed, else
  the smaller. That is the right side of a step whichever way it goes.
- **The edges use bed + 3 dB, which a reading of the bed alone exceeds nearly half the time**
  (the bed is its 10th percentile, 3 dB under its mean). Walking back to the first reading under
  it wandered into the bed, so the start walks back only while the level is falling: down the
  attack and no further. The end moves on through the decay's wobble to bed + 3 dB: a take ends
  a little late rather than cut its reverb.
- **An edge is the outer end of its reading's frame**, not the reading's centre: the sound
  started somewhere inside that frame, so the take starts at its beginning. In a narrow band the
  attack is kept with up to a frame of bed before it (25 ms for a burst at 1 kHz).
- **The fades lie outside the edges**, so the 5 ms fade in and out is over the bed, not the
  attack or the decay.
- **Two processes need two peaks, not only a better fit.** A mixture of two exponentials fits
  any gaps that are not exponential better than one does; rests spread evenly over 1–4 s are
  one kind, and the information criterion alone split them and joined calls across the short
  ones.
- **A take is not split where the level dips inside an event.** Splitting where it falls 15 dB
  and rises 15 dB again was tried for the frog chorus, whose calls follow within 0.1 s with
  their reverb between: it split every pulse of every call (about 30 a second), and the
  criterion joined the same takes back. One frog take holds four chorus calls.
- **Short takes are dropped before the gaps are measured; cut-off and clipping ones after.** A
  click is not the animal and must not split a rest; a clipped call is, and the animal rested
  around it.
- **A take's level is of its channels' mean**, as the engine mixes a recording to one channel and
  calibrates a kind's takes together; the draft leaves `level_spread` out for that reason.
- **The similarity covers the detection band only**, so the bed outside it does not make two
  takes look alike or apart.

## Live

`Live` measures what the engine plays, a column every 50 ms, from the same pieces as the
report, so a live number and an `analyse` number of the same sound cannot disagree beyond what
a stream cannot know. `src/offline/tests/live_analysis.rs` (in the engine) renders the meadow and
reads it both ways: every 100 ms width and ILD identical, every 3 s LAeq identical to 0.0001 dB,
43 onsets live against 44 whole in the minute; the wind alone 40.82 dB SPL live against 40.82.

| Lane | Per column | Shared with the report |
|---|---|---|
| Spectrum | Band level (dB SPL), 96 rows a tenth of an octave, 20 Hz to 20 kHz | The picture's window and axis (`frequency_rows`) |
| Level | A-weighted, per channel and overall (as the report's overall level): LAeq over the column, the largest LAF in it | `a_weighting`, `Fast`, `Combination` |
| Onsets | Whether one fell in the column | `MelFrames`, `rise`, `is_peak`, `stands_clear` |
| Width, ILD | Over the 100 ms that end with the column | `PairFrames::width_and_ild` |

### Decisions that look wrong and are right, live

- **The A-weighting is a 4101-tap FIR, not an IIR filter.** The curve's own zero-phase impulse
  response, cut at ±43 ms, applied by overlap-save and read 43 ms late so it is zero-phase again.
  A bilinear IIR is a decibel low at 10 kHz (above); the FIR holds the analytic curve within
  0.05 dB from 31.5 Hz to 10 kHz, and a column's LAeq is the whole-file weighting's to 0.0001 dB.
  The cost is the delay: a column waits 43 ms for the samples after it.
- **Width and ILD are read by the report's own frame code**, split so live reads only the
  three width bands and the broadband ILD (three correlations of the eight per frame). Every
  other column ends where a report frame ends, and there they agree exactly. The same frame
  bias as the report's frames applies: the wind reads about 0.87, not the long-term 0.94.
- **The onset median is of the past second, not of the second around the frame.** A stream has
  no future second. The peak picker's moving mean does look 100 ms ahead, as librosa's; the
  detector waits for it. Two more things are "so far": decibels relative to the loudest mel cell
  heard so far, and the 0.07 of the flux scaled to the largest flux so far. On the meadow's
  minute this costs one onset in 44.
- **A spectrum row is the power of the bins it overlaps, in proportion to the overlap**, not the
  picture's mean of the bins whose centres it holds. The picture's cells are relative to the
  loudest; as absolute band levels the mean would be off by the row's width over its whole bins,
  3 dB where rows are one or two bins wide and up to 0.7 dB for a sine at 1 kHz. Shared by
  overlap, the rows add up to the power from 20 Hz to 20 kHz, and a sine's lobe to its level.
- **Spectrum rows combine channels as the overall level does** (ears averaged, speakers summed),
  not as a plain mean of the channels, so a row and a level of the same sound agree on 5.1 too.
- **FAST starts from the first column's level.** The report starts from the first 125 ms; a
  stream would have to hold its first column back for it.
- **A column is finished only when everything in it is**, about 0.15 s after it sounded (the
  onset picker's 100 ms ahead and its frame), so a column never changes once taken.
- **A push that does not follow on from the last starts afresh.** The tap drops whole blocks
  when nobody reads it; the gap shows on the clock, and joining across it would put silence or a
  splice into FAST and the flux. The columns still waiting are lost with it.

## Known gaps

- **Movement has no just-noticeable differences.** Its differences are plain numbers, none
  marked: no published JND for a partial's wander, a band's modulation slope or a swell's rise
  was found. Pairs of takes of one sound, as the texture's scatter floor uses, would say how
  far two stretches of one piece differ by chance.
- **Movement's thresholds were set on seven pieces of ambient music** (the 6 dB dip, the 20 dB
  voice and width limits, the 5 % pitch tolerance) and on signals with known answers. Field
  recordings of bowls, choirs or wind may need them revisited.
- **Lines need 16 s frames to separate voices a few tenths of a hertz apart**; a file under 40 s
  gets shorter frames (four of them) and coarser lines.
- **The pulse covers 1–50 Hz.** Slower movement is the swells'; faster is roughness and pitch.
- **The foreground's thresholds were set on one piece** (Astral Ambience "Calm") and on signals
  with known answers: 8 dB over the last second, 20 dB over the neighbours, 6 dB and 1 s for a
  swell, a flatness of 0.3, a dominance of 0.25. Bells, plucked strings, waves and gusts in other
  recordings may need them revisited.
- **Struck notes miss** a note struck again within a second no louder than before, a strike on a
  note the pad holds louder, and a strike in the file's first 0.3 s. A strike's tail is not
  measured, and the one ring time says little for a decay in two stages (a quick fall, then a
  long tail): Calm's and our rebuild's read 0.27 and 0.55 s while their levels after the strike,
  taken every 0.2 s by hand, lie within 3 dB of each other for 4 s. A measure of the level one
  and three seconds after the strike would say it.
- **A noise swell needs the 30 s around it to be mostly bed**: its baseline is a median. Bands
  under 500 Hz are left out.
- **Leading notes are read against A4 = 440 Hz**: a piece tuned more than 50 cents off reads as
  the neighbouring notes.
- **The foreground has no picture panel and is not in the live stream.**
- **The clicks are not yet checked against the original they were sketched from**: the
  crackle numbers in the plan (3–4 clicks a second at 10 dB, a gap variation of 1.02–1.04, 50 dB
  of hiss) came from a throwaway script, and the definition here is that script's as written, not
  run on the same two minutes. The 3 kHz corner's slope, the 5 ms colour window and the 15 dB
  "strong" line are the sketch's and untuned. A crackle thinner than 6 dB is not seen at all.

- **Heard: binaural loudness summation is not modelled**, the ears are averaged; and an HRTF
  render's head filtering is counted again by ISO 532-1's ear transmission, so near 2–5 kHz it
  reads louder and sharper than the free-field sound it stands for (common to two renders
  through the same HRTF).
- **Roughness cannot hear the envelope's shape or phase** (Pressnitzer and McAdams 1999), and
  the paper's figure tables are read from a digitisation (MoSQITo's), not the paper's own
  numbers. Pink noise reads 0.018 asper, lower than the 0.13–0.27 the model gives noise bands
  of 50 Hz to 3 kHz round 1 kHz; a published roughness of unmodulated broadband noise to check
  it against was not found.
- **Heard is not in the picture or the live stream**, and 3+ channel layouts give none.
- **Parts: noise with a steep spectral edge reads partly as tone**, and narrow bands of noise
  (under about 25 Hz) cannot be told from a cluster of tones in a few seconds at any frame
  length. A tone must hold for about 0.75 s and glide under about 20 Hz/s: wide vibrato and quick
  melodies are not tones. Transients are what is broadband in 21 ms: a soft attack is not one.
- **The parts flow holds about twice the nine parts at once while splitting.** Three minutes of
  stereo, compared with `--parts --ab --match-colour`, peak at 3.1 GB resident against 1.8 GB for
  the comparison alone: `split` keeps every channel's nine parts and the interleaved nine
  together before it returns.
- **The colour match is of the long-term spectrum only**: colour that changes over the file is
  matched on average, and a band one file leaves empty stops at the ±30 dB clamp.

- **The scatter floor's margin was set on one pair of white-noise takes** (SNR within 1.2 dB
  below to 3.4 dB above the floor, so 3 dB of margin). Takes of a recorded wind or rain whose
  statistics drift over the file scatter more than halves of a stationary noise show; a floor from
  halves then reads too high, and a real difference too often. More pairs of real takes would
  set it properly.
- **The floor assumes the other file scatters as the reference does.** Against a sound of
  another kind (a blackbird against wind) the floor is the wind's; that comparison is far below
  any floor anyway.
- **The comparison's texture compares subbands by index**, which is right for any two sample
  rates of 20 kHz and above (the cochlear bank is the same up to 10 kHz; only the highpass's top
  differs).

- **The cutter's type threshold (0.40) is provisional**, set from two synthetic song shapes
  (one shape at least 0.68 alike, two at most 0.12). The plan sets it on a field recording with
  every call's start and end marked by ear, which needs a download not yet made.
- **The cutter's event thresholds (15 and 6 dB over the bed) were set on one recording**, the
  frog, by the count of its calls on its A-weighted FAST level.
- **Timing cannot split a chorus whose calls follow within 0.1 s**: their reverb fills the gaps,
  the gaps left are as short as the drops inside a call, and the bout criterion joins them. The
  frog has one such 4.3 s take of four calls.
- **A cut take carries its bed while it sounds and nothing between**: a scene playing the takes
  is silent where the recording had its bed (the frog's round trip: its level distribution
  below L50 is one level). A bed under them is the scene's, or a separation's residual.

- **The onset threshold is ours, set from four bird takes and one wind.** 0.75 dB above the
  local median rise keeps no onset in the meadow's wind and keeps the birds' syllables. Labelled
  reference recordings (onsets marked by ear) would set it properly; until then the rate
  compares files of a kind, and it may miss soft events in a loud bed.
- **5.1 is tested only on synthetic noise.** The front/surround split and the L/R pair have
  hand-derived tests; no 5.1 render has been analysed yet.
- **A recording's level is in dBFS.** Its calibration is unknown; comparisons use shapes and
  differences.
- **The whole file is in memory**, several copies per channel. Minutes are fine; hours are not.
- **Below 20 kHz sample rate** the cochlear bank's top bands lie above Nyquist and read as
  zeros.
- **Live onsets in the first seconds of a stream** are held to a lower bar (the largest flux
  so far is small) and have no full second of median behind them.
- **Live 5.1 is tested on synthetic noise only**, as the report's is.
- **The spectrogram's window is 85 ms**: an edge is smeared by ±43 ms, and the lowest octaves'
  rows interpolate between 12 Hz bins.
