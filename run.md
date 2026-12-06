# How to run things

Everything runs from the repository root. Stop any running engine with **Ctrl+C**.

## Listen on speakers

```sh
cargo run --release -p atrium-cli -- play             # scenes/default.yaml
cargo run --release -p atrium-cli -- play scenes/nature.yaml             # any scene file
cargo run --release -p atrium-cli -- play scenes/wisp.yaml               # one wisp flying through the room
cargo run --release -p atrium-cli -- play --ui scenes/nature.yaml        # with the terminal dashboard
```

## Listen on headphones

`--headphones` plays any scene binaurally on two channels, whatever speakers the scene
names. There is one file per scene, not a second one for headphones. In the app the same
choice is a listening setup with the Headphones output (Settings → Room setup, chosen in Settings → Now playing), and it is remembered.

Scenes are calibrated in dB SPL, so a quiet one plays 60–70 dB under full scale: with the
computer's volume at its top, say how loud the device plays full scale with `--full-scale`
(about 80 for a laptop's speakers, 100 for headphones) and each sound is heard at its real
level; what the device cannot play that loud is held under full scale. In the app it is
Settings → Room setup → the setup's Calibration, and it is remembered with the setup.

```sh
cargo run --release -p atrium-cli -- play --full-scale 80 scenes/meadow-birds.yaml   # on a laptop's speakers
cargo run --release -p atrium-cli -- play --headphones --full-scale 100 scenes/soft-wind-only.yaml
cargo run --release -p atrium-cli -- play --headphones scenes/nature.yaml  # the meadow, binaural
cargo run --release -p atrium-cli -- play --headphones scenes/wisp.yaml    # one wisp flying around your head
cargo run --release -p atrium-cli -- play --headphones scenes/near-field.yaml   # a wisp hovering 25-90 cm from your head, now and then out to 3 m
cargo run --release -p atrium-cli -- play scenes/frog.yaml                 # one frog, front-right; binaural by itself
```

## Receivers on the network

`atrium-cli receivers` lists the AirPlay and Google Cast receivers on the local network and the
channel layouts each can be sent: a music input (a receiver's or speaker's AirPlay, a Cast
speaker) takes 2.0, a video input (an Apple TV, a Cast device with a picture) any layout
Dolby Digital carries, mono to 5.1. `play --receiver <name>` plays a scene on an AirPlay music
input in stereo, and on an Apple TV in the scene's own speaker layout (5.1, quad as 4.0, stereo)
as live Dolby Digital, about six seconds behind. A receiver that asks for a PIN (an Apple TV,
some speakers: `receivers` says which) is paired once with `pair <name>` (type the PIN it shows,
or the one set in its own app); the pairing is kept in `~/Library/Application Support/Atrium/pairings`.
The encoder is optimised in every build, so the app streams too. `--json` gives one object per
receiver; `--at 192.168.1.3` asks one receiver directly, for a network where receivers are not
heard (`play --receiver 192.168.1.3` does the same), and the app's Play on has Add by address;
`crates/stream/README.md` has the plan.

In the app, Settings → Now playing has two choices. **Listening setup** is how it should sound:
headphones, or speakers in your room (stereo, 2.1, quad or 5.1, placed by hand) with a renderer
and a calibration. You make and edit setups in Settings → Room setup. **Play on** is where the sound goes:
this computer or a receiver. Every scene plays on them. A receiver that takes stereo only asks
before casting a larger setup as its front pair. A receiver that asks for a PIN (an Apple TV
shows it on its screen; a speaker has it in its own app) asks for it the first time you pick it. In a setup's editor, Test speaker plays a short bird call from that
speaker alone (a soft low pulse from the subwoofer).

```sh
cargo run --release -p atrium-cli -- receivers
cargo run --release -p atrium-cli -- play --receiver "Denon AVR-X2800H" scenes/meadow-birds.yaml
cargo run --release -p atrium-cli -- pair "Living Room"
cargo run --release -p atrium-cli -- play --receiver "Living Room" scenes/meadow-birds.yaml
```

## Drive a playing session

`--control <port>` lets a program on this machine drive the session while you listen: change
a level, ask what the scene is, record what is playing and have it measured. Off unless asked;
`127.0.0.1` only; `0` picks a free port and prints it.

```sh
cargo run --release -p atrium-cli -- play scenes/frog.yaml --headphones --control 0
# Control channel: 127.0.0.1:50123
export ATRIUM_CONTROL_PORT=50123       # in another terminal
cargo run --release -p atrium-cli -- send '{"method":"engine.query","params":{"query":{"query":"scene.describe"}}}'
cargo run --release -p atrium-cli -- send '{"method":"engine.execute","params":{"command":{"command":"sound.level","params":{"sound":"frogs","level_db":50}}}}'
cargo run --release -p atrium-cli -- send '{"method":"capture","params":{"seconds":3}}'
cargo run --release -p atrium-cli -- send '{"method":"engine.commands"}'    # every command and query
```

`capture` writes a WAV of exactly what the output played, with a JSON sidecar, to
`target/captures/`, and answers with each channel's level and the analyser's summary. A request
may read files inside the repository and write only inside `target/`; `--control-read-root <dir>`
and `--control-write-root <dir>` change that. `send --file requests.jsonl` sends several requests.
The app can switch the same channel on (`Engine.startControl`). The protocol is in
`crates/session/README.md`, "Control channel".

## Drive it from an agent (MCP)

`atrium-cli mcp` is the Model Context Protocol on standard input and output, headless or bridged to
a running session with `--connect <port>`; it refuses to start without both folders every file is
held to. `docs/mcp.md` has the tools and how to add it to Claude Code.

```sh
cargo build --release -p atrium-cli
claude mcp add atrium -- "$PWD/target/release/atrium-cli" mcp --automation-read-root "$PWD" --automation-write-root "$PWD/target"
```

## Head tracking

Your head turn steers the listener, so the world stays put when you turn.

```sh
# AirPods Pro / AirPods 3rd-4th gen / AirPods Max (macOS 14+) — the engine starts the AirPods bridge
cargo run --release -p atrium-cli -- play --head-tracking=airpods scenes/frog.yaml

# Sony WH/WF-1000XM5/XM6 — one command, the engine starts the Sony bridge too
cargo run --release -p atrium-cli -- play --head-tracking=sony scenes/frog.yaml
cargo run --release -p atrium-cli -- play --head-tracking=sony --headphones scenes/wisp.yaml

# Any other tracker that sends OpenTrack UDP to 127.0.0.1:4242 — start it yourself
cargo run --release -p atrium-cli -- play --head-tracking scenes/frog.yaml
```

Look straight ahead when it starts: that is "centre". Test: in the frog scene,
turn your head right and the frog moves to straight ahead.
The wisp scene is the harder test: it flies around and overhead, so turn your
head to follow it and it should stay where it is in the world.

The app in `examples/compose-scene` has the same choices under
Settings → Room setup → a headphones setup → Head tracking, and switches them while a scene plays.

### AirPods setup

Nothing to set up on the AirPods. They only need to be in your ears and
connected to the Mac. The first run builds `AirPodsBridge.app` into
`target/airpods-head-tracker/` from `scripts/airpods-head-tracker.swift`
(needs Xcode's command line tools), and macOS asks once to allow it motion
access. It reads Apple's own headphone motion API (CoreMotion), so there is
no pairing trick.

```sh
sh scripts/airpods-head-tracker.sh probe     # does motion arrive? expect "N samples in 5 s"
sh scripts/airpods-head-tracker.sh rebuild   # fresh build of the bridge
```

The bridge log is `$TMPDIR/atrium-airpods-bridge.log`. If the sound turns
twice as far as your head, or lags, set Spatial Audio to Off for the app
playing Atrium (Control Centre → Sound → AirPods): Apple's own head tracking
would be turning the sound as well.

### Sony setup (once, and after firmware or setting changes)

1. Sony Sound Connect app: **Bluetooth Connection Quality → Prioritize Stable
   Connection**. "Prioritize Sound Quality" (LDAC) switches the sensor off.
2. Mac: **forget the headphones and pair again** after changing that setting or
   updating firmware, otherwise macOS does not see the sensor.
3. First run builds the bridge into `target/sony-head-tracker/` (needs Xcode).
   Then enable **SonyBridge** under System Settings → Privacy & Security →
   Input Monitoring.

```sh
sh scripts/sony-head-tracker.sh probe     # is the sensor visible? expect "verified Android tracker=yes"
sh scripts/sony-head-tracker.sh rebuild   # fresh build of the bridge
sh scripts/sony-head-tracker.sh           # bridge on its own (rarely needed)
```

The bridge log is `$TMPDIR/atrium-sony-bridge.log`.

## Play a recipe

A recipe is a preset of chords, how they change, how long each holds and how it swells,
played by the engine's `recipe` voice (`docs/recipe-design.md`, `crates/recipe`). Calm, after
Astral Ambience, the same idea in F, and Calm 2, whose pings and swooshes follow the measured
original more closely (tings on a beat, each a strike with a lingering tail), and Calm 3,
Calm 2 with the clip's three parts in turn (D with Am7, D with C, then F with C, about every four minutes), and Travelling, a piece of our own from the same
moves (six places on a whole-tone ring, moving on every 3-6 minutes):

```sh
cargo run --release -p atrium-cli -- play scenes/recipe-calm.yaml --headphones
cargo run --release -p atrium-cli -- play scenes/recipe-calm-in-f.yaml --headphones
cargo run --release -p atrium-cli -- play scenes/recipe-calm-2.yaml --headphones
cargo run --release -p atrium-cli -- play scenes/recipe-calm-2-spread.yaml --headphones   # its colour, pings and swooshes placed apart
cargo run --release -p atrium-cli -- play scenes/recipe-calm-3.yaml --headphones   # Calm 2 in three sections: D with Am7, D with C, F with C
cargo run --release -p atrium-cli -- play scenes/recipe-travelling.yaml --headphones   # our own: six places on a whole-tone ring
cargo run --release -p atrium-cli -- play scenes/reference-calm-serene-meditative.yaml --headphones   # the original
cargo run --release -p atrium-cli -- play scenes/recipe-it-wasnt-always-empty.yaml --headphones   # a pedal on E2, one held chord, bells; a first version
cargo run --release -p atrium-cli -- play scenes/reference-it-wasnt-always-empty.yaml --headphones   # its original
```

The same seed plays the same piece; a scene's `seed:` pins it. To measure it against the
original: render it and `atrium-cli analyse --compare` the clip with the render.

## Drive a session from the command line

`atrium-cli` is one command line to a headless session: the same engine the app plays, with no
sound device, stepped by hand. What the app sends as commands, you send as JSON; what it reads
as queries, you read as JSON. It is how Pascal and an agent try, render and measure a change in
one line (`crates/cli/README.md` is its design record).

```sh
cargo run --release -p atrium-cli -- commands                  # every command and query, one line each
cargo run --release -p atrium-cli -- commands weather          # those that mention weather
cargo run --release -p atrium-cli -- describe sound.level      # its documentation, the JSON Schema of its parameters, an example
cargo run --release -p atrium-cli -- run scenes/frog.yaml \
    --cmd 'sound.level={"sound":"frogs","level_db":50}' --query scene.describe
```

`run` takes its steps in the order given: `--cmd 'id={json}'`, `--query 'id={json}'` and
`--script <file.jsonl>`, then `--seconds <n>` of time. It writes one JSON line to the standard
output for each command (what it did: whether it changed the scene, the undo step it made, the
sound it created) and each query (what it answered), and talks to a person on the standard
error. It stops at the first step that fails with exit code 1 and the line
`{"error": "...", "step": n}`; a step that is not understood, or any other usage error, exits 2
before anything is done. A script is one JSON object per line, and time moves only where the
script says so, so a change at 10 s is "advance 10, command, advance 20":

```json
{"advance": 10}
{"command": "sound.level", "params": {"sound": "frogs", "level_db": 50}}
{"query": "transport.planned", "params": {"seconds": 30}}
{"advance": 20}
```

```sh
cargo run --release -p atrium-cli -- run scenes/frog.yaml --script change-at-10.jsonl \
    --headphones --render                      # 30 s, written to target/renders/
cargo run --release -p atrium-cli -- run scenes/frog.yaml --seconds 20 --render --analyse --save target/frog-edited.yaml
```

## Render a scene to a file

`atrium-cli run <scene> --seconds <n> --render` plays a scene into a WAV file instead of the
speakers, through the real engine, about twenty times faster than real time. The same
arguments give the same file, bit for bit. Files go to `target/renders/` unless
`--render <path.wav>` says otherwise, each with a `.json` sidecar beside it: the scene and a
hash of it, the commit and whether the tree was dirty, the seed and every setting, the channels
in order, and each channel's peak and RMS. Everything the session advanced is in the file, so
commands and a script's time are rendered too.

```sh
cargo run --release -p atrium-cli -- run scenes/meadow-birds.yaml --headphones --seconds 20 --render
cargo run --release -p atrium-cli -- run scenes/passing-storm.yaml --seconds 20 --render     # the scene's 5.1, in VBAP
cargo run --release -p atrium-cli -- run scenes/passing-storm.yaml --mode dbap --weather-speed 60 --seconds 30 --render
cargo run --release -p atrium-cli -- run scenes/nature.yaml --start 120 --seconds 10 --render # from 2 minutes in
cargo run --release -p atrium-cli -- run scenes/frog.yaml --headphones --turn 45 --seconds 30 --render # the head turning left
cargo run --release -p atrium-cli -- run scenes/meadow-birds.yaml --headphones --seconds 30 \
    --probe direct,no-air-absorption --format s16 --render target/renders/dry-birds.wav
```

| Option | Default | |
|---|---|---|
| `--seconds <n>` | 0 | Time advanced after the last step; with a script, what it advanced is all there is. A render needs some |
| `--render[=<path>]` | | Write what was advanced as a WAV and its sidecar; `target/renders/<scene>-<output>-seed<seed>….wav` without a path |
| `--start <s>` | 0 | Start this far into the scene, as the editor's timeline seeks (a `transport.seek` before the first block; the time is held as a 32-bit number, as the command's) |
| `--sample-rate <hz>` | 48000 | |
| `--block <frames>` | 512 | Frames per engine call, as the audio callback's buffer (1 to 8192) |
| `--headphones` | | Binaural on two channels, as the engine's `--headphones` |
| `--mode <name>` | the scene's | `world_locked`, `vbap`, `hrtf`, `dbap` or `ambisonics` on the scene's speakers |
| `--seed <n>` | the scene's `seed:`, else 1 | The session seed |
| `--probe <list>` | everything | Parts alone and effects off; see below |
| `--turn <deg/s>` | 0 | The listener's head turning steadily, positive to the left: a `listener.head` command before every block |
| `--weather-speed <n>` | 1 | The weather this many times as fast, from the scene's beginning (a `scene.weather_speed` before the first block) |
| `--format <f32\|s16>` | `f32` | 32-bit float for analysis; 16-bit for listening, and it says how many samples clipped |
| `--normalise[=<dBFS>]` | off | One gain on every channel so the loudest sample peaks at −1 dBFS, or the level given (`--normalise=-6`); the sidecar's `gain_decibels` says how much |
| `--analyse` | | Analyse the render and print its summary (to the standard error), as `atrium-cli analyse` does |
| `--save <scene.yaml>` | | Save the scene as it is after the steps (`scene.save`) |

The channels are the layout's, in the order the app names them: L, R, C, LFE, Ls, Rs
on 5.1 and quad (quad's C and LFE are silent), L, R on headphones and stereo.

`--probe` takes a comma-separated list, as the microscope (see "Listening to one
part" in the README):

| Word | |
|---|---|
| `direct`, `reflections`, `reverb`, `ambient` | Only the parts named reach the file |
| `none` | No part at all: digital silence |
| `no-air-absorption`, `no-moving-air`, `no-ground-effect`, `no-wall-colour`, `no-near-field`, `no-headphone-equalisation` | That effect off |
| `channel=<L\|R\|C\|LFE\|Ls\|Rs\|index>` | One channel alone |

The probe holds from the first sample, so the four parts rendered alone add up to the
whole render.

Levels are the world's, not a mix's: the meadow's birds, a dozen metres off, peak
around −55 dBFS. The sidecar's `calibration.full_scale_db_spl` is the SPL of an RMS of
1.0 as the engine renders it (the scene's `spl_reference` − 20·log10(`target_rms`), 114 dB
SPL for the meadow), so `analyse` can read the file in dB SPL. That is one reason float is the default; a 16-bit file of a quiet
scene keeps few bits of it. To listen, add `--normalise`: the file is raised to peak
at −1 dBFS, one gain for all channels so nothing moves, and `-normalised` is added to
the default name. The levels in its sidecar are the file's; the engine's own are those
minus `gain_decibels`. Leave it off for files you will measure against each other.

## Sample a clip

To measure an example from YouTube (or any site `yt-dlp` reads), take only a
stretch of it: `scripts/clip.sh` fetches just that range, never the whole video, and
writes a WAV with the source's sample rate and both channels to `assets/clips/` (kept
out of git: other people's recordings), and its left and right channels as mono files in
`assets/clips/channels/`, which the reference scenes play (`scenes/reference-*.yaml`: each
piece's two channels from where stereo speakers stand, its link, minutes and description in
the presets in `sources/references/`). It prints the `analyse` line for the file. Needs
`brew install yt-dlp ffmpeg`.

```sh
sh scripts/clip.sh "https://www.youtube.com/watch?v=<id>" 1:30 2:30 bowl
#   → assets/clips/bowl-90-150.wav
```

Online audio is lossy (YouTube about 128–160 kbps): fine for envelopes, beat rates,
modulation and partials up to about 16 kHz, not for the top octave. A binaural beat
needs left and right to differ; check that per clip (the summary's width and ILD)
before reading a beat into it.

## Analyse a file

`atrium-cli analyse` measures recordings and renders the same way: level, colour, texture, events,
movement and, for two or more channels, space. Movement is how the tones and noise move:
each partial's width, level and pitch wander and, at the ears, its phase turning (a binaural
detune); binaural beats; how much each octave moves over seconds to minutes; the shape of
the swells; and a periodic pulse from 1 to 50 Hz (what each tells:
`docs/tone-and-noise-movement.md`); and what stands out over the bed, the foreground: notes
struck and ringing out with their beat if they keep one, swells of noise in a band, the clicks
of a crackle (rate by height, how random and steady, colour, ears, hiss) and the note that
leads in each octave; and, for a calibrated file of one or two channels, what is
heard: ISO 532-1 loudness (sone, mean and N5), DIN 45692 sharpness (acum) and Daniel & Weber
roughness (asper), with the loudness per critical band. For each file it writes a JSON report
(`target/analysis/<stem>.json`, `report_version` 6, for the comparison tool), prints a
one-screen summary, and with `--picture` draws a 1600 px PNG: spectrogram, LAF with L10,
L50 and L90, onsets, and for two channels width and ILD, on one time axis. A render's
sidecar beside it gives the channel names and the calibration, so levels are in dB SPL
(the gain `--normalise` applied is undone); a recording without one is in dBFS, where
an RMS of 1.0 is 0 dBFS.

```sh
cargo run --release -p atrium-cli -- analyse target/renders/meadow-birds-headphones-seed1.wav --picture
cargo run --release -p atrium-cli -- analyse assets/birds/merel/*.mp3 --summary target/analysis/merel.txt
cargo run --release -p atrium-cli -- analyse recording.wav --from 10 --to 40 --picture=target/rain.png
```

| Option | Default | |
|---|---|---|
| `<file>@<from>-<to>` | the whole file | Only this stretch of this file, in seconds: `take.mp3@30-60` |
| `--from <s>`, `--to <s>` | the whole file | Analyse only this stretch, for every file without its own `@` |
| `--output <path>` | `target/analysis/<stem>.json` | The report; one file only |
| `--picture[=<path>]` | off; `target/analysis/<stem>.png` | Draw the picture too |
| `--summary <path>` | printed only | Also write the summaries of every file given to this file |
| `--long-span` | off | Only how the file changes over long spans, for files an hour long (below) |

Several files in one call give their summaries one after another in the same layout, so
they line up row for row. The measures and their definitions are in
`crates/analysis/README.md`. About 1.6 s for a minute of stereo at 48 kHz, picture
included.

### An hour long: `--long-span`

A file of four minutes or more has a `long_span` section in its report: 30 s windows (notes,
tonal centre, tuning, level, brightness, layers, onsets), how alike windows are by how far
apart they lie (30 s to 30 min), and the change points where the piece turns into something
else, with the self-similarity matrix. The whole report on an hour of stereo takes 2.4 minutes
and 23 GB, so for an hour `--long-span` computes only this section (an hour: a couple of
seconds, the file's own size in memory), writes `target/analysis/<stem>-long-span.json`,
prints its summary, and with `--picture` draws the matrix:

```sh
cargo run --release -p atrium-cli -- analyse assets/clips/caAVbyTCptw-0-3600.wav --long-span --picture
cargo run --release -p atrium-cli -- analyse --compare --long-span ref-0-3600.wav ours-600.wav
```

With `--compare` the files are audio or such a JSON; it prints the likeness at each distance,
the change points and their turn time, and the tonal centre and tuning side by side, and
writes `<reference>-against-<others>-long-span.json`.

## Compare files

`atrium-cli analyse --compare` puts a reference and one or more other files side by side and says where
the others differ: level shape (and absolute level when both are calibrated), colour, what is
heard (when both are calibrated: loudness, sharpness, roughness, and the eight critical bands
whose loudness differs most), texture, events, space, movement, foreground (struck notes, noise
swells, crackle, leading notes), the distributions over time and, when both files are four minutes or more,
how they change over long spans. A report JSON of an older
`report_version` is refused: analyse the file again. Movement compares the partials as a
whole (medians of their voices, width and wander), one to one where both files have a partial
at the same pitch (within 3 %), and the slow movement, swells and pulse. The first file is
the reference; each file is audio (analysed as above, its sidecar read) or a report JSON
`analyse` wrote. It prints a one-screen comparison (the reference's value, each file's value
and its difference), writes a comparison JSON (`comparison_version` 6) and with `--picture` a
1600 px PNG of overlays, the reference black and thick, each other file in its colour, each
named in the legend. It reports differences; only listening judges which version is better.

```sh
cargo run --release -p atrium-cli -- analyse --compare "research papers/soft wind.mp3@0-28" \
    target/renders/wind-seed1.wav --picture --summary "target/analysis/soft wind-against-wind-seed1.txt"
cargo run --release -p atrium-cli -- analyse --compare target/renders/wind-seed1.wav target/renders/wind-seed2.wav --picture
cargo run --release -p atrium-cli -- analyse --compare target/renders/wind-seed1.wav target/analysis/wind-seed1-old.json
```

| Option | Default | |
|---|---|---|
| `<file>@<from>-<to>` | the whole file | A stretch of an audio file, so a part of a long field recording is compared with a render |
| `--output <path>` | `target/analysis/<reference>-against-<others>.json` | The comparison JSON |
| `--picture[=<path>]` | off; beside the JSON, `.png` | Draw the picture too |
| `--summary <path>` | printed only | Also write the comparison to this file |
| `--parts[=<dir>]` | off; `target/parts` | Split every file into parts, write them, and compare tones, transients and noise part by part |
| `--ab` | off | The reference and each file alternating every 10 s, as WAVs in the same folder |
| `--match-colour` | off | Each file filtered to the reference's colour, as a WAV in the same folder |

Three options write files to listen to, for when the comparison sees no difference and the ear
hears one ("the warmth is missing", "the hum misses a layer"). They need the audio of every
file, not a report JSON.

- `--parts` splits each file into its tones, its transients and its noise, and the tones and
  the noise each into low (under 300 Hz), middle and high (over 2.5 kHz): nine WAVs per file,
  32-bit float, full length, in `<dir>/<file stem>/` (`tones.wav`, `noise-low.wav`, …), each with
  the file's sidecar so it can be analysed again in dB SPL. It then compares the tones with the
  tones, the transients with the transients, the noise with the noise, and prints per part what
  is heard and the colour centroid (warmth follows the tones' upper partials and centroid more
  than the overall spectrum), the twelve largest heard band differences over the whole file and
  the parts, and per critical band the tone share (the tones' loudness over the three parts';
  loudness does not add, so this is an indication of whether a band is tone or noise, not of
  masking). The per-part comparisons go to `<comparison>-parts.json`. Listen to `tones-low.wav`
  of both for the hum and the pad's body, `tones-middle.wav` for warmth, `noise.wav` for the air.
- `--ab` writes `<dir>/<reference>-against-<file>/whole-ab.wav`: 10 s of the reference, then the
  same 10 s of the other file, and so on, joined by 50 ms equal-power cross-fades, as long as the
  shorter; with `--parts` also `<part>-ab.wav` for every part. Switching at the same moment hears
  the difference, not the music moving on. The files must share sample rate and channel count.
- `--match-colour` writes `<dir>/<file>-coloured-like-<reference>.wav`, the other file filtered to
  the reference's long-term colour (smoothed to 1/6 octave, so it carries colour and not notes),
  with its sidecar, and prints the gain per third octave; `!` marks a band at the ±30 dB clamp.
  With `--ab` also `coloured-ab.wav`. If the coloured file sounds right, the difference was
  colour; if it still sounds wrong, it is in movement, texture or the tones themselves.

```sh
cargo run --release -p atrium-cli -- analyse --compare target/renders/reference-it-wasnt-always-empty-headphones-seed1.wav@6-180 target/renders/recipe-it-wasnt-always-empty-headphones-seed1.wav@6-180 --parts --ab --match-colour
```

About 70 s for two files of three minutes of stereo (the comparison 21 s, each file's split
2 s and its three parts analysed 20 s, the rest a few seconds), at most about 3 GB of memory;
the files written take about 2 GB.

Reading the texture rows: each statistic class of McDermott and Simoncelli gets the paper's
SNR, the reference's statistics as the signal; the paper took 20 dB as converged. Two takes of
one sound do not reach 20 dB in every class by chance alone (envelope correlations near zero
scatter), so each class also shows, in brackets, the SNR two takes of the reference's sound
would reach, from its two halves analysed apart. `!` marks a class below 20 dB and below that
floor, a difference; `~` one below 20 dB but within it, chance. Why, and what else looks wrong
and is right, is in `crates/analysis/README.md`, "The comparison".

Two renders of the same scene, seed, start, weather speed and stretch line up in time (their
layout, mode or probe may differ); for those the comparison also gives where the LAF and the
width differ most and when. Anything else is compared by distribution only. About 3 s for a
28 s recording against a minute of stereo.

## Cut a recording

`cut` takes a long field recording and finds its takes: each call or song with its attack and
its decay, the rests between them, their types by shape and the runs of one type, all measured
from the recording. It writes only `target/cut/<kind>/`, and refuses a folder that is already
there:

- `take-01.wav` …, each take as 32-bit float at the recording's rate and channels, with 5 ms
  fades in and out;
- `cut.json` (`cut_version` 1): every decision with the values behind it, and where each take
  lies in the recording;
- `summary.txt`, the one-screen summary it also prints;
- `preset.yaml`, a draft source with the takes, the measured gap and bout;
- with `--picture`, `cut.png`: the spectrogram a strip a minute with the takes boxed, the band
  level under it with its bed and thresholds, the gaps with the fitted bout criterion, and the
  takes' similarity matrix.

```sh
cargo run --release --bin cut -- assets/frog.mp3 --name frog --picture
cargo run --release --bin cut -- recording.wav@120-300 --name robin --band 2000-8000
```

| Option | Default | |
|---|---|---|
| `<recording>@<from>-<to>` | the whole file | Only this stretch, in seconds, as `analyse` reads it |
| `--name <kind>` | the file's stem | The folder's name. If `sources/<kind>.yaml` exists, the draft takes its `name`, `group`, `width`, `vary.pitch` and `follows` |
| `--band <low>-<high>` | chosen | Find the events between these frequencies (Hz) instead of in the third octaves where they stand furthest above the bed |
| `--picture` | off | Draw `cut.png` too |

The draft does not load until its `reference_spl` is filled in, on purpose: a recording's
level in dBFS says nothing of the sound's level in the world. Listen to the takes, fill it in
from the literature, then copy the takes to `assets/` and the preset to `sources/` with the take
paths changed to match. Flagged takes (under 20 dB above their bed, whose bed will gate in and
out with them) are written but left out of the draft. The summary says why nothing was joined
when the gaps do not show two kinds. The rules and what looks wrong and is right are in
`docs/cutter-plan.md` and `crates/analysis/README.md`, "The cutter". About half a second for
the frog's 78 s.

## Analysis tools

```sh
cargo run --release --bin analyze_sample -- "<recording>" [segment_start_s segment_end_s]...
cargo run --release --bin analyze_rain -- "research papers/soft_rain.mp3"
cargo run --release --bin analyze_synth
cargo run --release --bin analyze_bubbles
cargo run --release --bin spectrogram -- "<recording>" <out_dir> [wind|rain]
```

## Profiling

```sh
cargo run --release -p atrium-cli --features profiler -- play scenes/default.yaml --profile fmt        # span timing in the terminal
cargo run --release -p atrium-cli --features profiler -- play scenes/default.yaml --profile perfetto   # → trace.pftrace
cargo run --release -p atrium-cli --features profiler -- play scenes/default.yaml --profile flame      # → tracing.folded
cargo run --release -p atrium-cli --features memprof -- play scenes/default.yaml                       # allocation tracking
```

## Check the goldens

`goldens/` holds one file for each sound that is protected: how a scene is rendered, the hash of
the samples and the analyser's key numbers. `atrium-cli goldens` renders them all again, headless,
the way `run --render` does, and says in heard terms what moved (about a minute in release).
Run it before committing anything that can change a sound: the engine, a preset, a recipe, a
scene, the analyser. `goldens/README.md` has the rest: what the four results mean, the
tolerances, the platform note and the first list.

```sh
cargo run --release -p atrium-cli -- goldens                      # every golden; exit 1 if one changed
cargo run --release -p atrium-cli -- goldens recipe-calm-2 frog   # those named
cargo run --release -p atrium-cli -- goldens --json               # as one JSON document
# the change was meant: record what it is now, and why
cargo run --release -p atrium-cli -- goldens --bless recipe-calm-2 --reason "Am7's colour 1 dB up"
cargo run --release -p atrium-cli -- goldens --bless all --reason "…"
cargo run --release -p atrium-cli -- goldens --add scenes/river-only.yaml --headphones --reason "…"
cargo run --release -p atrium-cli -- goldens --remove frog
```

A golden proves a sound unchanged, not right: listening judges. `--add` takes `--headphones`
(binaural, two channels), `--mode <name>` or neither (the scene's own speakers and mode),
`--seconds` (default 30), `--start`, `--weather-speed` and `--name`; `--add` and `--bless` need a
`--reason`. The engine's own messages go to the standard error: add `2>/dev/null` to see the
check alone.

## Checks

```sh
cargo nextest run --workspace             # every test, side by side: about 65 s
cargo test --workspace                    # the same plus the doc tests, one program at a time: about 2 min
cargo fmt --all --check
cargo clippy --workspace --all-targets
python3 scripts/dep-cycles.py             # module cycles in src/
cargo run --release -p atrium-cli -- goldens    # before committing a change to sound
```

`cargo nextest` is installed once with `brew install cargo-nextest`. It runs each test in a
process of its own, so a test cannot lean on another having run first in the same process (moving
to the repository root, say): each moves there itself. The app's tests are `./gradlew jvmTest` in
`examples/compose-scene` (about 30 s).

## Ports

| Port | What |
|---|---|
| UDP 4242 (127.0.0.1) | head tracking in (OpenTrack) |
| UDP 4243 (127.0.0.1) | Sony bridge JSON debug stream |
| TCP, as chosen (127.0.0.1) | the control channel, with `play --control <port>` |
