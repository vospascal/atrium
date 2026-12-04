# Goldens

No sound in Atrium changes without someone noticing. Each file here is a golden: how one scene
is rendered, the hash of the samples that came out, and the analyser's key numbers. `atrium-cli
goldens` renders every one again, headless, and says in heard terms what moved. The list is the
files in this folder; the design record is `crates/cli/README.md` ("`goldens`").

The rule is the one in tangency-labs/solidcore's goldens and tangency-labs/fieldcraft's oracle
fixtures (both Apache-2.0/MIT): **a golden proves a result unchanged, not correct.** It says
nothing about whether the sound is good; listening judges that. A change that moves a golden is
recorded on purpose, with its reason, so the file's history reads as the history of how the
sound was changed.

## Check

```sh
cargo run --release -p atrium-cli -- goldens                    # all of them: about a minute
cargo run --release -p atrium-cli -- goldens frog meadow-birds  # those named
cargo run --release -p atrium-cli -- goldens --json             # the same, as one JSON document
```

This is the step before committing a change to sound: the engine, a preset, a recipe, a scene,
the analyser. `cargo test` guards the mechanism with the one short golden, `meadow-birds-5s`,
in every run.

Each golden ends as one of four things:

| | |
|---|---|
| `identical` | The samples hash to the recorded SHA-256, and no number moved: the sound is bit for bit the one recorded. |
| `same within tolerance` | The samples differ but every number is within its tolerance. This is rounding, not sound: another platform's maths library differs in the last bits (below). It says so, and which platform recorded it. |
| `changed` | A number moved beyond its tolerance, or the seed, the channel count or the length differ. Each number that moved is listed with the recorded value, the value now, the difference, its unit and its tolerance; what is heard comes first (loudness bands, sharpness, loudness, roughness), then levels, colour, space and events, and within each the change that matters most to the ear first. |
| `failed` | The golden or its scene could not be read or built (a scene that no longer loads, a file gone). A check that cannot be made is not a pass. |

The last line sums up. The exit code is 0 when nothing changed or failed, 1 when something did,
2 for a usage error. A check of no goldens at all is 1.

```text
recipe-calm-2         30 s headphones     changed                  1.9 s
    loudness band 6 from 510 Hz  0.1947 -> 0.1993 sone/Bark   +0.0046  (tolerance 0.002)
    loudness mean                2.491 -> 2.507 sone   +0.016  (tolerance 0.012455)
    third octave 500 Hz          32.45 -> 32.94 dB SPL   +0.49  (tolerance 0.05)
    and 34 more moved within their tolerance
```

A golden whose samples are identical but whose numbers moved is `changed` too, and says that the
analyser reads the samples differently: the sound did not move. Bless it as well; the numbers are
part of the golden.

## Add, bless, remove

```sh
# a new golden; the name is the scene's (headphones), <scene>-speakers, or <scene>-<mode>
cargo run --release -p atrium-cli -- goldens --add scenes/river-only.yaml --headphones --reason "the river, for the first time"
cargo run --release -p atrium-cli -- goldens --add scenes/recipe-calm-2.yaml --reason "Calm 2 on its own 5.1"   # scene's own speakers and mode
cargo run --release -p atrium-cli -- goldens --add scenes/meadow-birds.yaml --mode dbap --seconds 20 --name meadow-dbap-20 --reason "…"
cargo run --release -p atrium-cli -- goldens --add scenes/passing-storm.yaml --headphones --weather-speed 60 --reason "…"

# an intended change: record what it is now, replacing the numbers and the hash
cargo run --release -p atrium-cli -- goldens --bless recipe-calm-2 --reason "Am7's colour 1 dB up, by ear, as in the clip"
cargo run --release -p atrium-cli -- goldens --bless all --reason "the reverb's tail is 0.2 s shorter"

cargo run --release -p atrium-cli -- goldens --remove frog
```

`--add` takes the scene from the repository root, and `--seconds` (default 30, at least 1),
`--start`, `--weather-speed`. `--reason` is required for `--add` and `--bless`: it goes into the
file with the date, the commit and whether the tree was dirty. `--bless` renders every golden it
names before it writes any, keeps how each is made, and rewrites only those files. Look at the
check's output before blessing: the moved numbers are what you are accepting.

A golden's scene must build from tracked files: no `reference-*` scenes (they play clips that
are gitignored), no untracked scene or recording. A golden nobody else can render guards
nothing.

## What a golden file holds

```json
{
  "golden_version": 1,
  "made": {
    "scene": "scenes/recipe-calm-2.yaml",
    "output": "headphones",
    "seed": 1,
    "seconds": 30.0,
    "sample_rate": 48000,
    "block_frames": 512,
    "start_seconds": 0.0,
    "weather_speed": 1.0
  },
  "samples": {
    "channels": 2,
    "frames": 1440000,
    "sha256": "c72d38da17378975af388e221bed5c95c4124d151603b8db8a3e1d0825b6d4e3"
  },
  "blessed": {
    "date": "2026-11-29",
    "commit": "d35491171a41d4dab48d8594775e2064d244e41f",
    "dirty": true,
    "platform": "macos-aarch64",
    "reason": "first goldens, phase 7"
  },
  "numbers": [
    {"name": "loudness band 2 from 100 Hz", "value": 0.5597, "unit": "sone/Bark"},
    {"name": "loudness mean", "value": 2.491, "unit": "sone"},
    {"name": "LAeq", "value": 43.07, "unit": "dB SPL"},
    {"name": "third octave 100 Hz", "value": 49.69, "unit": "dB SPL"},
    {"name": "onsets per minute", "value": 2.0, "unit": "/min"}
  ]
}
```

- `made.output` is `headphones` (binaural, two channels), `scene` (the scene's own speakers and
  mode) or a mode on the scene's speakers (`dbap`). Everything not listed is the default of
  `atrium-cli run`: no probe, no head turn, no commands.
- `samples.sha256` is the SHA-256 of the render's samples as 32-bit floats, little-endian,
  interleaved, which is the data of the float WAV `atrium-cli run … --render` writes. A test holds
  the two to each other.
- `numbers` are the analyser's, a few dozen, one per line so a blessing's diff reads as what moved:
  - **heard** (two channels only; five-channel speaker feeds are not ears): the specific loudness of
    each of the 24 critical bands (sone/Bark, the band's mean over its Bark, named by the band's
    lower edge), the loudness mean and N5 (ISO 532-1, sone), sharpness (DIN 45692, acum) and
    roughness (Daniel and Weber, asper);
  - **level**: LAeq, Leq, LCeq, LAFmax and the peak, and the LAeq of each channel (dB SPL);
  - **colour**: the 25 Hz to 20 kHz third octaves (dB SPL) and the centroid (Hz);
  - **space**: the width (1 − IACC) and, for 5.1, front against surround (dB);
  - **events**: onsets and struck notes per minute, noise swells, level swells and, where the
    analyser hears one, a binaural beat's rate (Hz).

  Values are kept to the decimals of their kind (2 for dB, 4 for loudness bands, and so on) and a
  fresh measurement is rounded the same way before it is compared, so a number that did not move
  is exactly equal.

## Tolerances: rounding, not sound

A rendered sound is the same on every run, bit for bit. A number therefore moves for a reason, or
because another platform's maths library gives a last bit differently (a `sin`, an `exp`, the
FFT's vector code: a relative 1e-7 or less). Each tolerance clears that by two or three orders of
magnitude and is a small part of a step a listener hears (`audible step`, which only orders the
list of what moved). The tolerance is in the code (`crates/cli/src/goldens/measure.rs`), not in
the file, so one rule judges every golden; a number may move by the larger of the absolute amount
and the relative share of the recorded value.

| Number | Tolerance | Audible step | Why |
|---|---|---|---|
| Levels and third octaves (dB SPL), front minus surround (dB) | 0.05 dB | 1 dB | A twentieth of the step in level a listener hears; a hundred times what the last bits make |
| Loudness of a critical band (sone/Bark) | 0.002 or 0.5 % | 0.05 | 0.5 % is 0.07 dB of level; under 0.002 a band is far under the 0.5 or so of a loud one, and a 0.002 move is not heard |
| Loudness mean, N5 (sone) | 0.01 or 0.5 % | 0.2 | As above, on the total (about 8 % is a step) |
| Sharpness (acum) | 0.005 | 0.05 | A tenth of a step on a median over 2 ms frames |
| Roughness (asper) | 0.001 or 1 % | 0.005 | Values are a few hundredths of an asper; the median over 200 ms frames is steady |
| Width (1 − IACC) | 0.005 | 0.05 | A tenth of a step |
| Centroid (Hz) | 0.5 Hz or 0.5 % | 1 Hz or 5 % | A twentieth of a step |
| Onsets, struck notes per minute | 0.5 % | 1 or 10 % | One event in 30 s is 2 a minute; any event that appears or goes is a change |
| Swells (count) | none: exact | 1 | A swell more or less is heard |
| Binaural beat (Hz) | 0.05 Hz | 0.1 Hz | One bin of the 16 s spectra the partials are read from |

A number that is in the golden and no longer measured (loudness for a render that became 5.1), or
newly measured, is a change.

## The platform

The hashes and numbers here were recorded on macOS, aarch64 (`blessed.platform`). The check was
not run on Linux, the target NUC, when this was written. Expect there, and say so plainly:

- the hash will probably differ: rustfft and realfft choose their vector code by CPU, and the
  maths libraries differ. Items then read `same within tolerance`, with the platform that recorded them;
- the discrete numbers (onsets, struck notes and swells are counted where a detector's threshold
  is crossed) can flip by one when a number is within the last bits of the threshold. That reads
  as `changed`: it is rare, and the honest answer. Bless it on the platform that matters (the
  NUC) and check the macOS side again; if two platforms disagree about a threshold, a golden
  needs a platform of its own, which this does not do yet.

A debug build and a release build give the same bits on one machine.

## The first list

Recorded on 2026-11-29 with `--reason "first goldens, phase 7"`; the whole check takes under a
minute in release on the development Mac. Everything is 48 kHz, 512-frame blocks, seed 1 (no scene
sets one), from the start of the scene, 30 s unless said.

| Golden | Scene | What it guards |
|---|---|---|
| `recipe-calm`, `recipe-calm-2`, `recipe-calm-2-spread`, `recipe-calm-in-f`, `recipe-it-wasnt-always-empty` | `scenes/recipe-*.yaml`, headphones | the recipes: chords (30 s holds two changes, at 12 s and about 25 s), struck notes, swooshes, the colour; the spread one is the same piece with its layers placed apart |
| `recipe-calm-3`, `recipe-calm-3-join` | `scenes/recipe-calm-3.yaml`, headphones; the second **200 s** | Calm 2 in three sections, D with Am7, D with C, F with C: the first 30 s are the first section's opening; the 200 s reach the join into D with C and the second section's turns (re-blessed 2026-11-30 when the D section was split in two) (added 2026-11-30, after the first list) |
| `recipe-travelling` | `scenes/recipe-travelling.yaml`, headphones | Travelling's first place, around D (D and C rocking); its first move comes after 3-6 minutes, past any golden's length (added 2026-11-30) |
| `near-field` | `scenes/near-field.yaml`, headphones | the wisp hovering 25-90 cm round the head (inside the 1.2 m where the near-field correction works), now and then out to 3 m (added 2026-12-04) |
| `soft-wind-only`, `field-wind-only`, `canopy-wind-only`, `storm-wind-only` | headphones | the wind generators, one kind each |
| `river-only` | headphones | the river |
| `synth-test` | headphones | waves, rain (both versions) and field wind together |
| `noise-colours-test` | headphones | pink noise at 50 dB(A): the reference level and the plain engine path |
| `frog` | headphones | a recording with takes and rests |
| `meadow-birds` | headphones | four birds over wind: takes, rests, reverb in the meadow |
| `nature` | headphones | gull, frog, stream, cicadas, campfire, crickets: many recordings and generators at once |
| `wisp` | headphones | a moving source: Doppler and arrival delays |
| `default` | headphones | the default atrium: djembe, campfire, purring, the atmosphere |
| `binaural-beat-test`, `binaural-beat-golden-ratio-delta`, `focus-tone-test` | headphones | the tones: a 10 Hz beat, the golden-ratio delta, the focus tones |
| `passing-storm` | headphones, **weather speed 60** | the weather: wind, rain, thunder and the birds' silence, which at real speed come minutes in; 30 s at 60 times is half an hour of it |
| `recipe-calm-2-speakers` | the scene's own 5.1, VBAP | the speaker path, the placed layers |
| `meadow-birds-dbap` | 5.1, `--mode dbap` | DBAP |
| `passing-storm-speakers` | the scene's own 5.1, weather speed 60 | the storm on speakers |
| `wisp-speakers` | the scene's own 5.1, world-locked | speakers as microphones |
| `meadow-birds-5s` | headphones, 5 s | the one `cargo test` checks in every run |

No golden is longer than 30 s: a chord change (12 s), a swell, a take and a thunder clap all fit,
and 26 renders of 60 s would be two minutes. Speaker feeds (5.1) have no loudness, sharpness or
roughness (the models are for ears), so those goldens hold levels, per-channel levels, colour,
width, front against surround and events.

## Decisions that look wrong and are right

- **The check analyses even when the samples are identical.** It costs about half the time, and it
  is the only way a change of the analyser (a changed band edge, a fixed bug) is seen at all:
  the numbers would otherwise be stale and nobody would know. It reads `changed`, with a line
  that says the sound did not move.
- **The seed is the scene's, not the golden's.** A golden renders with the seed the scene gives
  (its `seed:`, else 1) and records it; if someone edits the scene's seed the sound they hear
  changes, and the check says `changed: seed 1 when recorded, the scene now gives 7`.
- **The hash alone does not decide.** A hash says that something moved, not what; the numbers
  say what, in heard terms, and on another platform they say that nothing that matters did.
  Both are kept.
- **The golden is the render.** `atrium-cli goldens` calls the one function that builds a stepped
  session (`run/session.rs: open`) that `run --render` calls; the equality of a golden's hash with
  the samples of `run --render`'s WAV is a test. It does not use the control channel or the
  planner's thread: the stepped planner is what makes a render the same on every run.
- **Weather speed 60 in the storm.** At speed 1 the first 30 s of the passing storm are a fair
  day, which another golden already holds; a golden that does not hear the storm guards nothing
  about it.
- **The names say the output.** `recipe-calm-2` is headphones, `recipe-calm-2-speakers` is the
  scene's own 5.1. Without `--name`, `--add` names them so.
- **A golden's engine messages go to the standard error.** The engine prints what it builds
  ("Calm 2 → SPL=55 dB…") as it always has; `2>/dev/null` shows the check alone.

## Known gaps

- Not measured on Linux (above), and one hash per golden: no per-platform record.
- Only what a stepped render of a scene says: no head turn, no probe, no commands, no lab. A
  render with commands (`--script`) is not a golden yet.
- No golden of the `reference-*` scenes: their clips are gitignored.
- Thunder is only in the storm goldens, and thunder is parked as not right yet: those goldens
  will be blessed when it is changed.
