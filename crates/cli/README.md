# atrium-cli

One command line to an Atrium session: headless, so Pascal and an agent can drive, render and
measure the same engine the app plays in one line; or playing on the sound device, with the control
channel on, so an agent can drive and hear it while Pascal listens. It is the command layer's
consumer (`docs/command-layer-plan.md`, phases 4 and 5): it knows nothing of the engine's
insides, only `atrium-session`'s `Engine`, `Command`, `Query`, `Step` and the catalog, and the files
`atrium::offline` writes.

```sh
cargo run --release -p atrium-cli -- commands [filter] [--json]   # every command and query
cargo run --release -p atrium-cli -- describe <id> [--json]       # one in full: docs, JSON Schema, example
cargo run --release -p atrium-cli -- play [scene.yaml] [options]  # a scene on the sound device; --control <port> lets a program drive it
cargo run --release -p atrium-cli -- send [--port <p>] '<json>'   # a request to a playing session's control channel
cargo run --release -p atrium-cli -- run <scene.yaml> [options]   # a stepped session: steps, render, save, analyse
cargo run --release -p atrium-cli -- analyse <file>... [options]  # the analyser: reports, --compare, --parts, --ab
```

`run.md` has the options and examples ("Listen on speakers", "Drive a session from the command line",
"Drive a playing session", "Render a scene to a file", "Analyse a file"); `atrium-cli <command>
--help` has the same list.

## `play`, and `send` to it

`play` is the terminal player that replaced the engine binary (`src/main.rs`): a scene on the
default sound device through `Engine::on_device`, until Ctrl+C. Its options are the binary's:
`--headphones`, `--head-tracking[=sony|airpods]` (the command `listener.head_tracker`, so the engine
starts and stops the bridge), `--ui` (the terminal dashboard, `atrium-tui`, drawn from the session's
telemetry and `output.device`) and `--profile fmt|perfetto|flame` (the engine's render spans,
recorded by a subscriber in `src/play/profiler.rs`). It adds `--control <port>`, which starts the
control channel (`crates/session/README.md`, "Control channel"; 0 picks a free port) and prints
`Control channel: 127.0.0.1:<port>`, with `--control-read-root` and `--control-write-root` to widen
what a request may read and write.

`send` is a client: it connects to `127.0.0.1:<port>` (`--port`, else `ATRIUM_CONTROL_PORT`), sends
each request given as an argument and then each line of `--file`, and prints each reply as one JSON
line. It numbers a request that has no `id`, stops at the first reply that is an error (exit 1,
after printing it), and exits 2 for a usage error.

```sh
atrium-cli play scenes/frog.yaml --headphones --control 0       # prints the port
export ATRIUM_CONTROL_PORT=<it>
atrium-cli send '{"method":"engine.query","params":{"query":{"query":"scene.describe"}}}'
atrium-cli send '{"method":"capture","params":{"seconds":3}}'   # a WAV of what is playing, analysed
```

## The session a run steps

`run` builds the scene exactly as the render it replaced did (`RenderSettings::prepare_scene`:
headphones or a mode, then the seed), then hands it to `Engine::stepped`, which plays it with no
sound device and moves it on only when told to. The options that shape the session are applied
before the first block as commands, silently and unnumbered: `scene.weather_speed`,
`transport.seek` for `--start`, `output.probe` for `--probe`. Then the steps, in the order
they were given:

| Step | Written as |
|---|---|
| a command | `--cmd 'sound.level={"sound":"frogs","level_db":50}'`, or `--cmd lab.replay` for one with no parameters |
| a query | `--query scene.describe`, `--query 'transport.planned={"seconds":30}'` |
| a script | `--script file.jsonl`: its lines in place |
| time | `--seconds <n>` after the last step, and `{"advance": n}` lines in a script |

A script is JSON lines. Each line is one object:

```json
{"advance": 10}
{"command": "sound.level", "params": {"sound": "frogs", "level_db": 50}}
{"query": "scene.describe"}
{"command": "transport.pause", "params": {"paused": true}}
```

Time moves only at an `advance`, and an edit is heard from the next block, so a change at 10 s
is "advance 10, command, advance 20". `--seconds` adds time after the last step; a render has
exactly what was advanced, and a run that advanced nothing cannot render.

**Output.** Standard output is one JSON line for each command (its `Outcome`: `changed`, `step`,
`created`) and each query (its answer), in order, and nothing else; a person's words go to
standard error. A step that fails stops the run with exit code 1 and `{"error": "...", "step":
n}` (the step's place among all the steps, from 1, a script's lines and `--save` counted; no
`step` for a failure before the first, such as a scene that will not load). Everything is read
before anything runs, so a step that is not understood (not JSON, an id that is not one, a missing
parameter) is exit code 2 with the same line, and the scene has not been touched. Every other
usage error is 2 with the usage on standard error.

## Decisions that look wrong and are right

- **The render it replaced is the standard, and it is held to the hash.** Before `render` was
  deleted, eleven renders were made with it and again with `run … --render`: Calm and the
  passing storm on headphones and on their own output, the meadow with `--probe
  direct,no-air-absorption`, the nature scene `--headphones --start 120`, the frog `--turn 45`,
  the storm `--weather-speed 60`, and one `--format s16 --normalise`, plus three more with a
  head turning on scenes where a turn is heard. Every WAV is the same, byte for byte; the
  sidecars differ only in git's `dirty`, because the tree had changed. This is why a head
  turn, a seek and the weather's speed are commands that arrive where the options used to act,
  not something new.
- **`--turn` is a command before every block.** `listener.head {yaw_degrees}` turns the head from
  the body's facing, as a head tracker's packet does, so `--turn` sends one before each block with
  the angle reached at that moment of the scene's time (`degrees per second × (start + frames
  rendered / sample rate)`, in `f64`, like the render before it). That is why `run` steps block by
  block when a head turns, and in one call when it does not. A `transport.seek` among the steps
  moves the turn's zero to where the scene was moved to; a pause does not stop it (known gap).
- **`atrium::offline::Rendering` is still there, and `run` does not use it.** Twenty-five
  tests of the engine crate render scenes through it, and the engine crate cannot depend on the
  session crate. The two share what they must: `RenderSettings::prepare_scene` decides the output and the
  seed once, `Rendered` and `write_files` write the WAV and the sidecar, and both are driven by the
  same `SteppedOutput`. A test in the session crate holds an advanced engine to `Rendering` sample
  for sample.
- **Everything is on standard error except the answers.** The engine and the loader used to
  `println!` what they did ("Decoded assets/frog.mp3…", each sound as it is built, head
  tracking's state); those lines are `eprintln!` now, so standard output can be read as JSON lines
  by a program. `--analyse` prints its summary to standard error for the same reason
  (`atrium-cli analyse` itself prints to standard output, as it always did).
- **`--render` takes a path only as the next word when it is a `.wav`, or after `=`.** The
  repository's other tools take an optional value only after `=`, so a file after the flag is
  never taken for it; a scene is never a `.wav`, so both forms are safe, and
  `--render out.wav` reads as it looks.
- **A command that takes no parameters accepts `params` absent, `null` or `{}`.** serde reads a
  unit variant without `params`; an agent often writes `{}`. The step reader tries what was
  written and then without, so either is understood, and a command that does need parameters is
  still refused for lacking them.
- **Query ids differ from command ids** (`weather.describe`, `output.heard`): `describe <id>`
  names one thing. The session crate's README says why.
- **There is no argument-parser crate.** The repository's binaries read their arguments by hand
  with a `USAGE` text, and this one follows. `--flag value` and `--flag=value` both work, as in the
  tools it replaces.

- **`play` is a session, not the old binary's pieces.** The engine binary built the scene itself,
  opened the device and kept a telemetry thread; `play` is `Engine::on_device` and what the session
  already answers. The dashboard lost two fields it never drew (`SourceStatus::distance` and
  `gain_db`), and gained its device name, rate, channels and stages from the query `output.device`;
  it is made when the first telemetry arrives, which says the render mode the session started in.
  A flag the old binary ignored when its feature was off (`--profile` without `profiler`, `--ui`
  without `tui`) is now an error that says how to build it; an option it did not know, an error.
- **`--control`'s roots default to the repository and its `target/`.** See the session README.

## Where things are

```text
src/main.rs           the subcommands and their usage; the allocation counter of `--features memprof`
src/play.rs           play: the scene on the device, head tracking, the control channel
src/play/             its command line, the terminal dashboard (`tui`) and the profiler (`profiler`)
src/send.rs           send: a client for the control channel
src/reference.rs      commands, describe: read from the session crate's catalog
src/run.rs            run: read the steps, build the session, take them, write the render
src/run/arguments.rs  the command line of run
src/run/steps.rs      --cmd, --query and --script read into commands and queries
src/run/session.rs    time moving on in blocks, the head turning
src/run/probe.rs      --probe's words
src/run/files.rs      the render's default name, what is said of it
src/analyse.rs        analyse: decoding, reports, the comparison (moved from the binary of that name)
src/analyse/          its arguments, and the files --compare writes to listen to
tests/it/main.rs      the program: its output, exit codes and files
```

## Known gaps

- **A pause does not pause the head's turn.** The turn follows the CLI's own count of the scene's
  time, from `--start` and any `transport.seek`; `transport.pause` stops the scene's clock, not
  that count.
- **`--start` is held to 32 bits**, as `transport.seek`'s seconds are: exact for whole seconds,
  the nearest 0.24 ms an hour in.
- **The sidecar records the options, not the steps.** A render with commands in it says its seed,
  its settings and its commit, not which commands ran; a script file kept beside it is the record.
  `--probe` is in it, an `output.probe` command is not.
- **More than 33 sound edits between two advances are refused** (`CommandQueueFull`): a stepped
  engine empties its edit ring only by advancing. A script that edits many sounds at once advances
  a little (`{"advance": 0.01}`) between bursts.
- **Query answers have no schema,** and `telemetry.latest` and `analysis.columns` give what
  arrived since they were last asked, so they are meant for after an advance.
- **The MCP server is not here yet**: phase 6 of the plan. The control channel it will bridge to
  is (phase 5).
- **`analyse` is the old binary, moved.** Its `listen` and `run_comparison` are long for what the
  AGENTS.md layout asks; it was moved unchanged on purpose, not rewritten.
