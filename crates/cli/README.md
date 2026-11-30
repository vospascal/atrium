# atrium-cli

One command line to an Atrium session: headless, so Pascal and an agent can drive, render and
measure the same engine the app plays in one line; or playing on the sound device, with the control
channel on, so an agent can drive and hear it while Pascal listens; or as an MCP server, so an agent
does both without a shell. It is the command layer's consumer (`docs/command-layer-plan.md`, phases
4 to 6): it knows nothing of the engine's insides, only `atrium-session`'s `Engine`, `Command`,
`Query`, `Step`, `Roots` and the catalog, and the files `atrium::offline` writes.

```sh
cargo run --release -p atrium-cli -- commands [filter] [--json]   # every command and query
cargo run --release -p atrium-cli -- describe <id> [--json]       # one in full: docs, JSON Schema, example
cargo run --release -p atrium-cli -- play [scene.yaml] [options]  # a scene on the sound device; --control <port> lets a program drive it
cargo run --release -p atrium-cli -- send [--port <p>] '<json>'   # a request to a playing session's control channel
cargo run --release -p atrium-cli -- run <scene.yaml> [options]   # a stepped session: steps, render, save, analyse
cargo run --release -p atrium-cli -- analyse <file>... [options]  # the analyser: reports, --compare, --parts, --ab, --long-span (an hour)
cargo run --release -p atrium-cli -- goldens [name...] [options]  # render the protected scenes again; what moved, in heard terms
cargo run --release -p atrium-cli -- mcp --automation-read-root <dir> --automation-write-root <dir> [--connect <port>]
                                                                  # the Model Context Protocol on stdio, for an agent
```

`run.md` has the options and examples ("Listen on speakers", "Drive a session from the command line",
"Drive a playing session", "Render a scene to a file", "Analyse a file", "Check the goldens");
`atrium-cli <command> --help` has the same list.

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

## `mcp`: the same, for an agent

`mcp` is the Model Context Protocol on standard input and output (`docs/mcp.md` is the user-facing
description: how to start it, add it to Claude Code, the tools, errors, limits and roots). It is
`src/mcp.rs` and `src/mcp/`: `protocol.rs` (JSON-RPC, written by hand, the limits), `lines.rs` (a
bounded line reader), `context.rs` (what a tool works on and answers with), `tools.rs` and
`tools/` (the tools: `dispatch.rs` the exhaustive `match`es, one file per area), `prompt.rs` (the
bundled `atrium-listening` skill, `skills/atrium-listening/SKILL.md`, `include_str!`ed), `base64.rs`
and `arguments.rs`. It has two ways to drive a session, behind one `Context::call(method, params)`
that takes the control channel's methods:

- **Headless** (the default): `open_scene` builds a stepped session as `run` does
  (`RenderSettings::prepare_scene`, `Engine::stepped`), and `call` is `Engine::request`, the
  channel's own dispatch with no socket.
- **Bridged** (`--connect <port>`): `call` is a request over TCP to a running app or `play`
  (`client::Connection`, which `send` uses too).

Both modes refuse to start without `--automation-read-root` and `--automation-write-root`.

## `goldens`: no sound changes without someone noticing

`goldens` is phase 7 of the command layer plan (`docs/command-layer-plan.md`, "Phase 7, as built";
`goldens/README.md` is the user-facing description: the files, the list, the tolerances, the
platform). A golden is a file in `goldens/` that holds how a scene is rendered (scene, output,
seed, seconds, rate, block, start, weather speed), the SHA-256 of the samples, the analyser's
key numbers and why it was blessed. `goldens` renders each again through `run::session::render`,
which is `run --render` with no step, and `compare` decides.

It is `src/goldens.rs` and `src/goldens/`: `arguments.rs`, `file.rs` (a golden on disk, the list
as the files present), `item.rs` (one render, hashed and analysed), `measure.rs` (the numbers kept
from the report, each with its decimals, tolerance and audible step), `compare.rs` (the decision:
no render and no file in it, so its tests use plain numbers), `output.rs` (the lines, the summary,
the JSON), `sha256.rs` and `date.rs` (a hash and a date, written here for the same reason
`base64.rs` is).

The check is the one to make before committing a change to sound: `cargo run --release -p
atrium-cli -- goldens`, about a minute for the 26 goldens that are there. `cargo test` holds the
mechanism with the short one, `meadow-birds-5s`.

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

- **A golden and a render are the same thing, because they are the same call.** `run` and
  `goldens` build a session with `run::session::open` (the output and seed, then the weather's
  speed, the start and the probe as commands) and step it with `Stepping`; `goldens` is `run`
  with no step. A test renders a scene with `run --render` and with a golden's code and holds the
  WAV's samples to the golden's hash. Before this the render's setup was the body of `execute`.
- **The check analyses when the samples are identical.** Only so can a change of the analyser
  show; it reads `changed` with "the sound did not move". It costs half the check's time.
- **`goldens` is not an MCP tool.** The `--json` result is for the server to use later; nothing
  asked for the tool, and an agent that can call `render` and `analyse` can run the check.

- **`play` is a session, not the old binary's pieces.** The engine binary built the scene itself,
  opened the device and kept a telemetry thread; `play` is `Engine::on_device` and what the session
  already answers. The dashboard lost two fields it never drew (`SourceStatus::distance` and
  `gain_db`), and gained its device name, rate, channels and stages from the query `output.device`;
  it is made when the first telemetry arrives, which says the render mode the session started in.
  A flag the old binary ignored when its feature was off (`--profile` without `profiler`, `--ui`
  without `tui`) is now an error that says how to build it; an option it did not know, an error.
- **`--control`'s roots default to the repository and its `target/`.** See the session README.

- **The MCP server asks the session what the channel would, not a copy of it.** A headless
  server could have called `Engine::execute` and `advance` itself. It calls `Engine::request`
  instead, the control channel's methods (`engine.script`, `capture`, …) with the channel's
  checks, limits and answers but no socket, so that a tool means the same headless and bridged and
  the headless tests exercise the bridged protocol. A server that opened a loopback port to talk to
  itself was the other way: it would have left an engine on a port any program of the user's could
  reach. The cost: a request is answered within 60 s plus a capture's length, as on the channel,
  so a headless `batch` that advances more than a minute of wall clock is `timeout`.
- **Roots are held twice, and the second is the session's own.** `execute`, `batch`, `open_scene`,
  the analyser's files and every path the server names are checked by `atrium_session::Roots`
  here; the session checks again what it is sent (headless: the same roots; bridged: the app's or
  player's, which may be narrower). A bridged file therefore has to lie inside both write roots,
  and the server always names its own capture and screenshot files, because a file the app named
  itself would be inside the app's root, which may not be the server's.
- **`analyse` and `compare` may read the write root.** Otherwise an agent could not analyse what it
  rendered unless the read root held the write root. Commands that read a file (`sound.add`,
  `scene.place`) still read only the read root.
- **The analyser prints into a buffer for the tools.** `analyse` and `run_comparison` wrote with
  `println!`; they take a `&mut dyn Write` now (the command line passes stdout), because a stray
  line on standard output is a corrupt protocol message. `Arguments::check` holds the command
  line's and the tools' arguments to the same rules.
- **Arguments are types.** Each tool's arguments are a struct with `deny_unknown_fields`, read by
  serde, and its `inputSchema` is the JSON Schema `schemars` derives from it (the same crate and
  version the session uses for commands), so a field cannot be accepted and not listed. What serde
  cannot say (a range, a target or a point) is `Arguments::check`. Both are `-32602`; the
  session's own refusals are `isError` results.
- **No MCP SDK, no argument parser.** The protocol is a dozen methods, written by hand as
  SoundCraft's and FieldCraft's are. `serde_json`'s recursion limit is the 128 levels of
  nesting. `base64` is twenty lines tested against the RFC's vectors, because one function did
  not earn a dependency.
- **A connection that was closed is noticed before a request is sent.** The app moves its channel
  to a new engine with every scene it opens, closing the connections. A closed connection takes a
  request without complaint and fails when the reply is read, and a request must not be sent twice
  (a command may have run), so `Connection::is_closed` peeks first and a fresh connection is made.
  A connection that dies mid-request is an error that says so, and the next call makes a new one.
- **`render` and `capture` are one call on a stepped session.** `render` exists for the headless
  case and refuses a bridged one; both are the channel's `capture`, which advances a stepped
  session itself and writes the same file `run --render` would (a capture's sidecar says
  `"kind": "capture"`). `ui_scroll` is a tool the plan did not list: the app's scene list cannot be
  reached without it.

## Where things are

```text
src/main.rs           the subcommands and their usage; the allocation counter of `--features memprof`
src/play.rs           play: the scene on the device, head tracking, the control channel
src/play/             its command line, the terminal dashboard (`tui`) and the profiler (`profiler`)
src/send.rs           send: a client for the control channel
src/client.rs         the connection `send` and `mcp --connect` share
src/mcp.rs            mcp: start-up, the two modes (src/mcp/ as above)
src/reference.rs      commands, describe: read from the session crate's catalog
src/run.rs            run: read the steps, build the session, take them, write the render
src/run/arguments.rs  the command line of run
src/run/steps.rs      --cmd, --query and --script read into commands and queries
src/run/session.rs    the session made ready (`open`, `render`), time moving on in blocks, the head turning
src/run/probe.rs      --probe's words
src/run/files.rs      the render's default name, what is said of it
src/analyse.rs        analyse: decoding, reports, the comparison (moved from the binary of that name)
src/analyse/          its arguments, the files --compare writes to listen to, and long_span.rs (`--long-span`: only that section, its own JSON)
src/goldens.rs        goldens: check, add, bless, remove
src/goldens/          its command line, a golden's file, one render measured, the numbers kept and
                      their tolerances, the comparison, the output, sha256, date
tests/it/main.rs      the program: its output, exit codes and files (mcp.rs, goldens.rs beside it)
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
- **The MCP server answers one request at a time**, and has no way to cancel one (`notifications/
  cancelled` is read and ignored). A long `render` holds it.
- **Headless `open_scene` is 48 kHz, 512-frame blocks, the scene's own output or headphones.** No
  `--mode`, `--probe`, `--start`, `--turn` or `--weather-speed` option: commands do the first
  four (`output.probe`, `transport.seek`, `listener.head`, `scene.weather_speed`).
- **A scene's own files are not held to the roots.** The recordings and environments it names are
  read when it is built.
- **Goldens hold a stepped render of a scene and nothing else**: no head turn, probe, commands or
  lab; one hash per golden, recorded on macOS aarch64 and not yet run on Linux
  (`goldens/README.md`, "The platform").
- **`analyse` is the old binary, moved.** Its `listen` and `run_comparison` are long for what the
  AGENTS.md layout asks; it was moved unchanged on purpose, not rewritten.
