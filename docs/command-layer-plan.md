# Command layer, CLI and MCP: plan

Status: proposed 2026-11-29; phases 1 to 7 built (see "Phase 1, as built", "Phase 3 (Rust), as built", "Phase 3 (Kotlin), as built", "Phase 4, as built", "Phase 5 (Rust), as built", "Phase 5 (Kotlin), as built", "Phase 6, as built", "Phase 7, as built"). Goal (Pascal): faster development and feedback on
the current solution. Claude and Pascal can drive, test and hear the same engine from the app,
a terminal and an agent, so a change is tried and measured in minutes, not described in words.

Borrowed, with credit, from two permissively licensed Rust projects that solved this already:
storytold/soundcraft (a DAW; Apache-2.0/MIT) and tangency-labs/fieldcraft (Apache-2.0/MIT).
Their rule, which becomes ours: **every user action is a registered command; the app, the
CLI, the control channel and the MCP server all call the same commands, and an agent never
opens a dialog.** Their agents check their own work with a screenshot; ours will capture what
the engine plays and analyse it.

## Where we start (mapped 2026-11-29)

- `crates/ffi`'s `Engine` owns the whole live session: the scene document (`SceneConfig`),
  its description, the rings to the audio thread, the planner, the lab and the undo history.
  About 71 methods, called by the Compose app through UniFFI (almost all of them, mostly from
  `Session.kt`).
- Every edit is two halves: write the document (`set_x`), then make it heard (`play_x`: a
  realtime `Command`, a `SceneEdit`, a planner call, or a rebuild for `set_place`).
- Undo is whole snapshots (`undo::Version`) taken when the *caller* calls `remember(label)`.
  Labels, merging a drag into one step (`Steps.kt`, same key within 1 s), dirty state and
  re-muting after undo all live in Kotlin.
- No engine runs without a sound device: `Engine::start` always opens cpal, and every FFI test
  opens the default device. `render` builds the same scene through `pub(crate)` paths the FFI
  cannot reach, and cannot apply edits.
- Parameters are keyed by `slot: u16`, which can change after `set_place` or undo; stable
  entity names already exist in `atrium_world`.
- Legacy (deleted in phase 5): `src/main.rs` + `src/server` (WebSocket on 3333, raw `Command`s,
  no document, no undo) and `web/` (a React page speaking it). `SetSynthParam` has an audio-thread
  handler and no sender.

## Shape

```text
crates/core, crates/world, atrium (engine, config, offline)
        │
crates/session   the live session: its Engine object, the Command enum, undo,
        │        the control channel; also the cdylib/staticlib the app loads (UniFFI)
        │
   ┌────┴──────────────────────┐
the Compose app            crates/cli  NEW
(OxiKT bindings)           atrium-cli: commands, run, script,
                           render, analyse, mcp
```

`crates/session` is SoundCraft's `engine` crate and FieldCraft's `engine`: it owns state and
commands and knows nothing of Kotlin, terminals or MCP. Visibility does the enforcing
(AGENTS.md): the command modules are private; the public face is `Engine`, `Engine::execute`,
`Engine::query`, the `Command` and `Query` enums and the records they carry.

**It is the crate the app loads, not a crate behind an FFI wrapper** (decided at phase 2). The
`Command` enum and the records it carries must derive `uniffi::Enum` / `uniffi::Record` where
they are defined, so Kotlin gets them typed. A separate wrapper crate would need either mirror
types with conversions (the intermediate layer this plan exists to avoid) or UniFFI across
several crates, which the OxiKT generator is not known to handle. The derives cost the CLI
nothing; it uses the same crate as a Rust library. The object keeps the name `Engine`: the
Kotlin app already has a `Session` (its state holder, which holds the `Engine`).

## The command: one typed enum, for Kotlin and for JSON alike

SoundCraft and FieldCraft pass parameters as untyped JSON with a documentation string. We go
one step further, because Kotlin's type safety and the agents' JSON should come from the same
definition, with no wrapper layer between them:

```rust
/// Every action on a session. One variant per command, each carrying its own parameters.
#[derive(serde::Serialize, serde::Deserialize, uniffi::Enum)]
#[serde(tag = "command", content = "params")]
pub enum Command {
    #[serde(rename = "sound.level")]
    SoundLevel { sound: String, level_db: f32 },
    #[serde(rename = "layer.place")]
    LayerPlace { sound: String, layer: String, place: Option<Position> },
    // … one per action, ~70
}
```

- **Kotlin** sees a sealed class and calls one method, `engine.execute(Command.SoundLevel(…))`:
  checked by the compiler, no hand-written wrapper per command.
- **The CLI, the control channel and MCP** read the same enum from JSON:
  `{"command": "sound.level", "params": {"sound": "frog", "level_db": 50}}`.
- **The registry is the enum.** Each variant's metadata (label, documentation, undo kind,
  enabled check) comes from one `match` in a thin `dispatch.rs`, so a new command the
  dispatcher does not handle does not compile. The bodies live in one file per area under
  `crates/session/src/commands/` (transport, sounds, shape, layers, rhythm, place, kind,
  listener, weather, device, audition, lab), as today's FFI files already are.
- Read-only queries are a second enum, `Query` (`scene.describe`, `sound.list`, `loudness`,
  `analysis.live`, `history`), with typed results.
- The parameter documentation for agents is generated from the same types (a JSON Schema per
  variant), so it cannot drift from the code.
- First step of phase 3, before anything else: prove one data-carrying enum through UniFFI 0.32
  and the OxiKT Kotlin generator into Compose. The codebase has no such enum yet; if OxiKT
  cannot carry one, the plan comes back to Pascal before any command is moved.

- `Session::execute(command)`: check `enabled`, keep the version before,
  run it under `catch_unwind` (a panic restores the document and reports an error), push an
  undo step labelled with the command's label **only when the document changed**.
- `Session::execute_merged(command, key)`: calls with the same key join one undo step, so a
  slider drag is one step. This replaces `Steps.kt`; undo labels, dirty state and re-muting move
  from Kotlin into the session.
- Parameters name sounds by their stable entity name, never by slot. Invalid input is an error
  that says what to fix, not today's silent `Ok(())`.
- Queries are commands too: `scene.describe`, `sound.list`, `loudness`, `analysis.live`,
  `history`.
- Every command gets a test, and one sweep sends hostile parameters to all of them (huge,
  negative, NaN, unknown names) and asserts no panic and an unchanged document on error
  (FieldCraft's `hostile_params_never_panic`).

## Phases

Each phase lands green on its own (tests, fmt, clippy, the app still runs), in its own commits.
Moving code and changing behaviour are separate phases (Craft standard rule 8).

1. **An engine without a device.** The session chooses its output: the sound device (cpal, as
   today), or *stepped*, where the caller advances time and receives the samples. The stepped
   output's consumers arrive with it: the FFI tests (no more opening the speakers in tests) and
   the CLI. What `render` needs from `pub(crate)` becomes reachable through the session, so
   offline renders and live sessions are one path and renders can apply edits.
2. **`crates/ffi` becomes `crates/session` (`atrium-session`).** A rename, not a move (see
   "Shape"): the folder, the package and library names, the workspace, the app's build
   (`packageDirectory`), the docs and test commands. Same code, same behaviour, same tests; the
   app is rebuilt and run to prove it still loads.
3. **The command enum.** The OxiKT check first. Then each FFI method's body becomes a command;
   the ~70 typed FFI methods are deleted and replaced by `execute(Command)`,
   `execute_merged(Command, key)`; the Kotlin app calls those; undo labels,
   merging and dirty state move from Kotlin into the session and `Steps.kt` goes. Entity names
   replace slots. The hostile sweep.
4. **`atrium-cli`.** `commands [filter]`, `describe <id>`, `run <scene> --cmd 'id={json}'…`
   `[--script file.jsonl] [--seconds N --render out.wav] [--save scene.yaml] [--analyse]`, and
   the analyser's `analyse` / `compare` / `parts` as subcommands. The `render` binary is
   replaced by `atrium-cli run … --render` (run.md updated), not kept beside it.
5. **The control channel into the running app.** JSON lines on `127.0.0.1:<port>` (off unless
   the app is started with a port; local only; input treated as hostile: size caps, timeouts):
   `engine.execute`, `engine.script`, `engine.commands`, `state`, and **`capture`**: record N
   seconds of what the app is playing to a WAV and analyse it. This is the feedback loop:
   Pascal listens and adjusts, Claude reads exactly what changed and measures what is heard.
6. **MCP.** `atrium-cli mcp [--connect PORT]`, headless (stepped output) or bridged to the
   running app. Like SoundCraft, it refuses to start without `--automation-read-root` and
   `--automation-write-root` and touches no file outside them. Tools: `list_commands`,
   `execute`, `batch`, `inspect_scene`, `render`, `capture`, `analyse`, `compare`, `undo`,
   `redo`. Added to Claude Code with one line (`claude mcp add atrium -- atrium-cli mcp …`).
7. **Sound goldens** (solidcore's goldens, FieldCraft's fixtures). For each scene and preset
   listed in `goldens/`, a 60 s headless render at seed 1, analysed; the report's key numbers are
   frozen in `goldens/<name>.json`. `atrium-cli goldens` fails when one moves;
   `--bless <name>` records a change on purpose, with the reason in its commit. A golden proves a
   sound unchanged, not right; listening still judges.

### Phase 1, as built

- One `Planner` (`src/plan/runner.rs`) with two drivers: `Planner::start` (its own thread, as
  before) and `Planner::stepped` + `Planner::hand_over(audio_seconds)` (no thread). `hand_over` on a
  threaded planner panics. `SteppedPlanner` is gone.
- `SceneConfig::build()` (threaded) and `SceneConfig::build_stepped()`; `build_unstarted` and
  `UnstartedBuild` are private to `config`.
- `AudioScene::prepare_for_output(sample_rate, channels)` is the one preparation (cpal and the
  stepped output both call it; it also tells the clock the rate, so a stepped planner can hand over
  before the first block).
- `atrium::audio::stepped_output::SteppedOutput` renders a block as the cpal callback does;
  `offline::Rendering` runs on it, so a render and a stepped session are the same loop.
- `atrium-session` (then `atrium-ffi`): `Engine::stepped(path, sample_rate)` and `Engine::advance(seconds)`, Rust only;
  the engine keeps how it is driven across `set_place`. The FFI tests open no device.
- Known limit: a stepped caller empties the edit ring (8) only by advancing, so a burst of more than
  8 sound edits between two advances is refused as `CommandQueueFull`; phase 2/3's session decides
  whether `execute` should advance a block itself.

### Phase 3 (Rust), as built

- `Command` (`crates/session/src/command.rs`): 54 variants, serde + `uniffi::Enum`, ids
  `<area>.<thing>`; `Document { Scene, Lab }`; `Outcome { changed, step, created }`. Sounds are
  named by id, takes by name. `Engine::execute`, `Engine::execute_merged(command, gesture)`,
  `Engine::history(document)`, `Engine::unsaved()` replace every exported `set_*`, `add_sound`,
  `remove_sound`, `duplicate_sound`, `seek`, `play_in_step`, `audition*`, `lab_*` mutation,
  `remember`, `undo`, `redo`, `save_scene`. Queries are as before, plus `lab_recording()` and
  `lab_run()`; `LabState` lost `can_undo_mix` and gained `session_file`.
- The bodies are in `src/commands/<area>.rs`, `dispatch.rs` is the one exhaustive match (label,
  kind, body), `execute.rs` runs a body: checks first (`validate.rs`), the version before, the body
  under `catch_unwind`, a step only when the document changed, a failed or panicked body put back
  through `restore`. `src/engine/` keeps the state, the `play_` helpers and the queries.
- Kinds: `Edit`, `LabEdit`, `Listener`, `File`, and a fifth, `Travel` (undo and redo, which move a
  document along its history and are not a step of it).
- One history mechanism per document: `History<undo::Version>` for the scene, `History<LayerMix>`
  for the lab's mixer; `MixHistory` is deleted from `src/lab/mix.rs`. A drag is merged by the
  gesture name the app gives (`History::remember_gesture`), not by time.
- The listener's mutes are kept by sound id in the engine, so undo, a rebuild and a new place keep
  them. `unsaved` is the scene differing from the version loaded or last saved (a new scene's
  is how it started). Undo labels name the sound and layer ("Sound level · Frogs").
- The edit ring holds 2 × 16 + 1 edits, from 8.
- A bug the hostile sweep found, fixed outside the session crate: a sound exactly at the listener
  made the binaural renderer's HRIR lookup answer NaN and the convolver panic.
- Left for phase 4, with their consumer (the CLI): a JSON `Query` index of the read-only queries
  and the JSON Schema of every command.

### Phase 3 (Kotlin), as built

- The Compose app changes the engine only through `execute` / `executeMerged`; `Steps.kt` and its
  1 s window, `Session.step`, local undo labels, the app's unsaved flags and the re-mute loops are
  deleted. The History panel reads `engine.history(Document.SCENE)`, the lab
  `history(Document.LAB)`; `Session.unsaved` mirrors `engine.unsaved()`.
- `session/Gestures.kt`: a drag (level and range sliders, the map, the lab's faders), an arrow key
  held down, or a multi-command action (`regroup`, `remove`, `duplicate`) is one gesture; inside
  one, `Session` sends `executeMerged` with `"<what>:<id>:<n>"`, outside it a plain `execute`.
- `EngineException.Refused` / `Internal` are shown in the top bar (`Session.refusal`).
- Session actions take sound ids; telemetry, `planned` and `loudness(only)` still spoke slots, so
  the app mapped id ↔ slot through `scene()` there (closed in phase 4: see below).
- JVM tests 209 → 220, iOS simulator 203, all green; the app starts.

### Phase 4, as built

`crates/cli`, package and binary `atrium-cli`; its design record is `crates/cli/README.md`.

- **Subcommands**: `commands [filter] [--json]`, `describe <id> [--json]`, `run <scene>`
  (`--cmd`, `--query`, `--script`, `--seconds`, `--render[=path]`, `--analyse`, `--save`, and every
  option of the `render` it replaces), and `analyse`, the old binary moved with its arguments,
  outputs and seven tests. The root crate's `render` and `analyse` binaries are deleted; run.md, the
  READMEs, the plans that named them and `scripts/clip.sh` point at `atrium-cli`.
- **Output**: one JSON line per command (`Outcome`, now `Serialize`) and query on standard
  output, human words on standard error; the first failed step is exit 1 and
  `{"error", "step"}`; a step that cannot be read is exit 2 before anything runs. For standard
  output to be only that, the engine's and loader's `println!` diagnostics became `eprintln!`.
- **Session crate**: `Query` (18 variants, Rust only, `Engine::query` a thin `match` over the
  typed methods, whose records derive `Serialize`): `scene.describe`, `scene.unsaved`,
  `edit.history`, `output.list`, `output.heard`, `telemetry.latest`, `transport.paused`,
  `transport.time`, `transport.planned`, `weather.describe`, `weather.conditions`,
  `weather.speed`, `loudness.map`, `analysis.columns`, `analysis.scale`, `lab.state`,
  `lab.recording`, `lab.run`. Three differ from the plan's names because a query id may not be a
  command's (`scene.weather`, `scene.weather_speed` and `output.probe` are commands):
  `weather.describe`, `weather.speed`, `output.heard`; and `history` is `edit.history`, beside
  `edit.undo`.
- **Schemas**: `schemars` 1.2.3 (2026-10-12) derives `JsonSchema` on `Command`, `Query` and the
  records they carry, beside serde and UniFFI; the OxiKT bindings still generate and the app builds.
  `list_commands()` and `list_queries()` read ids, documentation and parameters from the enum's
  schema, and label and kind from `dispatch.rs` asked about an example built from the schema
  (not run), so nothing is a table kept by hand. A test holds the list to the examples table
  (itself an exhaustive `match`), and another asks every query of an engine.
- **Sounds by id in queries**: `PlannedTake` and `SourceTelemetry` carry `sound` (telemetry's is
  none for a voice no scene sound plays from, the audition's), `loudness`'s `only` takes an id and
  refuses an unknown one. Kept, with the reason: `SourceTelemetry::slot`, because the tracks panel
  draws a lane per engine voice, the audition voice among them, and `SourceDescription::slot`,
  which the app keys its markers and drags by. The Kotlin lookups of telemetry, `planned` and
  `loudness` went by id (Ink, Layers, Inspector, the map, Tracks, `isHearing`); the app's jvm and
  iOS tests were adapted and are green.
- **Parity**: `Engine::stepped(document, sample_rate, block_frames)` from a prepared `SceneConfig`,
  `advance_frames`, `frame_channels`; `RenderSettings::prepare_scene` is the one place that applies
  headphones, a mode and the seed, and `Rendered::new` takes what a session advanced. A new
  command, `listener.head {yaw_degrees: f64}`, turns the head from the body's facing; `--turn`
  sends it before every block. `--start`, `--weather-speed` and `--probe` are `transport.seek`,
  `scene.weather_speed` and `output.probe` before the first block. `atrium::offline::Rendering`
  stays, for the engine crate's own tests.
- **Acceptance**: fourteen renders, each made with `render` before it was deleted and with
  `run … --render`, are the same file byte for byte (SHA-256); the sidecars differ only in git's
  `dirty`. A 30 s headphone render of Calm took 0.87 s before and 0.86 s after (the scene built
  in 0.48 s and 0.47 s, the 30 s advanced in 0.35 s both ways).
- **Left**: no MCP and no control channel (phases 5 and 6); a pause does not pause `--turn`; the
  sidecar lists options, not steps; `--start` is held to 32 bits; query answers have no schema.

### Phase 5 (Rust), as built

The Rust half: the control channel in `crates/session`, a terminal player and a client in
`crates/cli`, and the old path deleted. The Kotlin half (`ui.*` in the app) is the next agent's.
The protocol is documented where the code is, `crates/session/README.md` ("Control channel").

- **The server** is `crates/session/src/control/`. `Engine::start_control(port, read_root,
  write_root) -> port`, `stop_control()` and `set_ui_control(handler)` are exported to Kotlin;
  JSON lines over TCP on `127.0.0.1`, off until started. Methods: `engine.execute`,
  `engine.execute_merged`, `engine.script`, `engine.query`, `engine.commands`, `capture`, `ui.*`.
  Limits: a line 16 MiB (error reply, connection closed), the eighth line that is not JSON closes
  the connection, 16 connections, a request answered in 60 s or `timeout` (a capture gets its own
  length on top; each request runs on its own thread). Roots: a read root and a write root, by
  default the repository and its `target/`; every command that names a file, a capture's `path`
  and a `path` in a `ui.*` request are checked (links followed, whole folder names), through a
  `match` over `Command` with no catch-all.
- **Shared with the CLI:** `Step` (`step.rs`, exported) reads `{"command"…}`, `{"query"…}` and
  `{"advance": s}`; `--cmd`, `--query`, `--script` and `engine.script` are one reader now, and the
  CLI's copy of it is deleted. A new query, `output.device` (`OutputDevice`: name, rate, channels,
  stepped or not, channel labels, the stages after the render mode), which `play --ui` and an agent
  needing the rate both read. `Engine::on_device(document)` plays a prepared scene (headphones)
  on the device, as `Engine::stepped` does without one.
- **Capture** reads the output tap, the copy of each finished block that the live analysis reads;
  the audio thread is unchanged. `Analysis::drain`, the one place blocks are taken, feeds a
  `Recording` as well, so a capture on a stepped session (which advances itself, in pieces of whole
  blocks) and on the device are one path. It writes a float WAV and the render's sidecar with
  `"kind": "capture"` (`atrium::offline::write_capture_files`, `CaptureFacts`,
  `Provenance::of_session`, `Rendered::after_gain`), and answers with the path, each channel's peak
  and RMS and the analyser's `summary`, calibrated and corrected for the master volume.
- **Foreign trait:** `#[uniffi::export(with_foreign)] pub trait UiControl: Send + Sync { fn
  handle(&self, method: String, params_json: String) -> Result<String, EngineError>; }`
  generates and links with OxiKT 1.4: Kotlin gets `interface UiControl` (and `UiControlImpl`),
  `Engine.setUiControl(handler: UiControl?)`, `Engine.startControl(port: UShort, readRoot: String?,
  writeRoot: String?): UShort`. The trait's error is its own `UiError::Failed { reason }` (Kotlin
  `UiException.Failed(reason)`): `EngineError` is a flat error, which cannot be lifted back from
  Kotlin, and made Rust panic when a handler threw it (found by calling a Kotlin handler from
  the JVM, below).
- **`atrium-cli play`** replaces `src/main.rs`' player: `--headphones`, `--head-tracking[=…]`,
  `--ui`, `--profile fmt|perfetto|flame` (features `tui` on by default, `profiler`, `memprof`),
  and `--control <port>` with `--control-read-root` and `--control-write-root`. **`atrium-cli send`**
  is the client. `src/main.rs`, `src/server/`, `web/`, the scene JSON they sent
  (`config/scene_json.rs`, `BuildResult::scene_json`), `telemetry_to_json`, `AtriumConfig` and
  four `SourceMeta` fields only that JSON used, and the `tungstenite`, `atrium-tui`,
  `tracing-subscriber`, `tracing-perfetto` and `tracing-flame` dependencies of the root crate are
  deleted (the last four moved to the CLI); the docs say `cargo run --release -p atrium-cli --
  play …`.
- **What the Kotlin side answers (`ui.*`)**, proposed, for the next agent. `handle(method,
  paramsJson)` is called on a server thread: marshal to the UI thread and wait. `paramsJson` is
  the request's `params` object plus `read_root` and `write_root`; a `path` in it is already
  checked and absolute. Answer with JSON text; fail with `UiException.Failed(reason)` (a reason
  an agent can act on: name the candidates when a target is unknown or ambiguous). Rects are in
  dp from the window's top left. Run it with no audio (an engine from `Engine.newScene`, volume
  0) and a preferences folder override, as the Craft apps' screenshot runs do.
  - `ui.screenshot {path?, width?, height?, theme?}` renders the current screen offscreen
    (`ImageComposeScene`) to a PNG: `path` defaults to
    `<write_root>/screenshots/screenshot-<unix>-<n>.png`; `width` and `height` default to the
    window's; `theme` is `light` or `dark` and defaults to the app's. Replies `{"path", "width",
    "height", "scale", "theme"}`.
  - `ui.inspect {panel?}` is the accessibility tree as data, so a click needs no pixel
    guessing: `{"window": {"width", "height", "scale"}, "theme", "panel": "<id>"|null, "focus":
    "<node id>"|null, "nodes": [{"id": "layers.row.frogs", "role": "button|switch|slider|row|
    text|field|map|pin", "name": "Mute Frogs", "enabled": true, "state": {"selected": false,
    "muted": false, "value": 50.0}, "rect": {"x", "y", "width", "height"}, "actions": ["click",
    "focus", "drag"]}]}`. Names start with the visible label and are unique ("Mute Rain"); the
    map publishes each pin as a node with its sound's id in `id`; `panel` limits it to one panel
    (panels have ids, idea 10 of `ui-lessons-from-craft.md`).
  - `ui.click {target?, x?, y?, button?}` presses the node whose `id` or exact `name` is
    `target`, or the point `x`, `y`: `{"clicked": "<node id>"|null, "x", "y"}`. A target that
    is missing, ambiguous or disabled fails and says why.
  - `ui.key {key, modifiers?}` sends a key as the focused control receives it: `key` is a
    name (`Escape`, `Enter`, `Space`, `ArrowLeft`, `a`, `1`), `modifiers` a list from `meta`,
    `shift`, `alt`, `ctrl`: `{"key", "modifiers", "handled": true}`.
  - Worth adding with them, same conventions: `ui.type {text}` into the focused field,
    `ui.drag {from, to}` (a target or a point each), and `ui.scroll {target?, x?, y?, dx, dy}`.
- **Left**: no MCP (phase 6); a capture is held in memory (600 s at most); the master volume is
  read when a capture ends; a paused scene cannot be captured; no authentication beyond
  `127.0.0.1` and the roots; (the app starts the channel since "Phase 5 (Kotlin)", below).

### Phase 5 (Kotlin), as built

The app answers `ui.*`; `examples/compose-scene/README.md` ("Control channel (desktop)") is the user-facing
description, this is what was decided and found. Desktop only; the iOS app has no switch and no `ui.*`
(`AgentControl` is null there).

- **Turning it on and keeping it attached**: `--control <port>`, `ATRIUM_CONTROL_PORT` or Settings →
  Agent control (`LaunchOptions`, `Main.kt`); it prints `Control channel: 127.0.0.1:<port>` to stderr.
  `ATRIUM_SILENT=1` (volume 0 right after each engine starts) and `ATRIUM_PREFERENCES_DIR` (settings in a
  file there) are for runs nobody listens to. The server is a field of an `Engine` and the app builds a new
  engine for every scene, so `ControlChannel` (`AgentControl`, called from `RunSession` where an engine
  starts and before it closes) stops the server on the engine that goes and starts it on the one that comes,
  on the port the first start bound. With no scene playing it serves from a **standby**: an empty listening
  session, silent because nothing is in it, closed when a scene starts. Chosen over leaving the server on
  the last engine because the player's pause closes the engine and the app could then not be reached to
  click back into a scene. Cost: an open sound device while idle, and `engine.*` is about the empty scene.
  Rebinding the same port straight after `stopControl` worked every time (a test and the running app).
- **Edits over the channel reach the panels**: `engine.execute` changes the engine, not the panels, which
  read it only after their own edits. `Session.syncWithEngine` (history, unsaved, weather, description) runs
  four times a second from `RunSession`, not while a gesture is open, and before every `ui.*` read, so a
  screenshot after `sound.level` shows the new level. Not covered: the ears show `Session.mix`, the app's
  own mutes, so `sound.mute` over the channel is not drawn on them.
- **`ui.inspect`** reads the window's merged Compose semantics (`ComposeWindow.semanticsOwners`, a
  tooling API), plus semantics the app adds where a canvas draws (`ui/Accessibility.kt`: `Modifier.node`,
  `Modifier.panel`, kinds `map`, `pin`, `row`, `panel`, `screen`). The map's pins (sounds by id, placed
  layers, the listener) are zero-draw nodes laid over the canvas, so a click at a node's centre is
  hit-tested by the map as a person's is. Layer rows, folders, ears, fold triangles, the bar's icons, panel
  toggles, chips, tabs, sliders (`PaperLevel` now takes a required name and a range), colour swatches and
  history rows were given ids and names. Ids are test tags or role + name slug, made unique with a number;
  a name is a content description or the text. Names are not hidden when they clash: a test holds that
  no control of the editor is nameless and none shares a name inside its role. The one shared name is a
  sound's pin and its layers row (the brief names both after the sound), so `ui.click` takes a `role` or
  the id. Nodes drawn nowhere are not listed. `focus` is the focused node or the nearest listed ancestor,
  and is often null on a canvas.
- **`ui.screenshot`**: no size, scale or other theme: the window itself (`SkiaLayer.screenshot()`, drawn
  again from the live layer, true to what is on screen). With a size, scale or theme: an
  `ImageComposeScene` of `AtriumScreens` over the same `Session` and a throwaway `Look`
  (`Look.pictured`), which has the engine state, layout, ink and mode but not the screens' own local
  state (player tab, selected sound, dialogs). The brief's "render the live window offscreen" is only
  possible for the first; Compose Desktop has no public way to render the window at another size.
- **`ui.click`, `ui.drag`, `ui.scroll`, `ui.key`, `ui.type`**: AWT events given to Skiko's heavyweight
  canvas (`HardwareLayer`) inside the window's `SkiaLayer`, not to the layer's Swing component: `SkiaLayer`
  forwards `addMouseListener` and the others to the canvas, so events given to the layer are never heard
  (found when the first click did nothing). So hit-testing, gestures and focus are exercised, and neither
  the real pointer nor window focus is needed. A drag moves in steps of at most 4 dp: a drag starts where
  the pointer crosses the touch slop, and one long first step grabbed the ground instead of the pin
  (found by the test). `handled` for a key is `isConsumed` on the pressed event (⌘Z answered `true` in the
  running app and undid the step). The window is made to draw three frames after any input.
- **Found on the way**: the timeline overview crashed when drawn narrower than its hour labels (a window
  900 dp wide with all three panels); fixed with a clamp, test `theEditorIsDrawnAtTheNarrowestWideLayout`.
  At that width the editor's centre column is cramped (the Loudness button and the zoom buttons overlap
  in `offscreen-light.png`); not changed.
- **Tests**: JVM 220 → 245, iOS simulator 203 (unchanged, compiles and passes). `AppControlTest` drives a
  scene drawn without a window (`SceneSurface`, a `UiSurface` over `ImageComposeScene`; the same
  semantics, pointer and key paths minus the AWT hop) over a recording engine: pins by id, rows and ears,
  names, panels, theme, a click on an ear sending `SoundMute`, a click on a pin selecting its row, a drag
  as one gesture, ⌘Z sending `EditUndo`, screenshots at the window's size and at another size and theme,
  default path. `ControlChannelTest` puts a real engine's server (an empty listening session, silent) on a
  real socket with the handler behind it, and moves it to a second engine on the same port. `PlainTest`:
  targets, ids, JSON, keys, launch options. The AWT hop to the real window is covered only by the
  end-to-end run below.
- **End to end** (`ATRIUM_CONTROL_PORT=0 ATRIUM_SILENT=1 ATRIUM_PREFERENCES_DIR=<scratch> ./gradlew run`,
  `atrium-cli send` from another shell): `ui.inspect` of the player (14 nodes), `ui.screenshot` of
  the window (dark, 440 × 872 dp at scale 2), Scenes → scroll → click `scene.frog`, `engine.query
  scene.describe` on the new engine (same port), Settings → Open the editor → click pin `frogs`,
  `engine.execute sound.level 50` and a screenshot with the inspector at 50 dB, `ui.key` ⌘Z
  (`handled: true`, `edit.history` undoable `["Sound level · Frogs"]` → redoable), `capture` of 2 s
  (master volume 0, RMS 0 on both channels), `ui.drag` (one step "Move sound · Frogs"), a click on
  "Mute Frogs".
- **Left**: the player's 3D map has no nodes (its pins carry no sound id); some canvases are nameless
  buttons (take chance steps, two-handle ranges, timeline and track lanes); no MCP (phase 6).

### Phase 6, as built

`atrium-cli mcp`; user-facing description `docs/mcp.md`, design record `crates/cli/README.md` ("`mcp`").
Hand-written JSON-RPC over stdio, no SDK, as SoundCraft's and FieldCraft's servers are; protocol
revisions 2025-06-18, 2025-03-26 and 2024-11-05.

- **Two modes behind one call.** `Context::call(method, params)` takes the control channel's methods.
  Headless (the default) it is `Engine::request`, new in the session crate: the channel's own dispatch,
  roots checks, request thread, panic catch and time limit (`control/request.rs`, shared with
  `connection.rs`) with no socket, so a tool means the same in both modes and the headless tests
  exercise the bridged protocol. Bridged (`--connect <port>`) it is a TCP request to a running
  app or `play` (`crates/cli/src/client.rs`, which `send` uses too); a port that cannot be reached
  is said on standard error and the server serves a headless session. A closed connection is noticed before
  a request is sent (the app closes them whenever it opens a scene) and made again.
- **Roots.** Both `--automation-read-root` and `--automation-write-root` are required (exit 2
  without them). `atrium_session::Roots` (`new`, `read_path`, `write_path`, `check(&Command)`,
  the two folders) is exported for it and `RequestFailure` with it; the checks are those the control
  channel makes (links followed, whole folder names). The server holds every file to them (`open_scene`,
  commands that name files in `execute` and `batch`, `render`/`capture`/`screenshot` paths, the
  analyser's files and outputs) and a bridged session holds them again by its own roots. Files the
  server names itself are always in its own write root. `analyse` and `compare` may also read the
  write root. A scene's own files are not checked.
- **Tools** (19), each a thin translation, arguments a struct read by serde with the JSON Schema
  `schemars` derives from it in `tools/list`: `list_commands` (the catalog), `open_scene`
  (headless), `execute` (`engine.execute`/`engine.execute_merged`), `batch` (`engine.script`, at
  most 10 000 steps, `advance` headless only), `query`, `inspect_scene`, `undo`, `redo`, `render`
  (headless) and `capture` (the channel's `capture`, both modes), `analyse`, `compare` (the
  analyser, now writing into a buffer), and bridged `screenshot` (an image content block),
  `ui_inspect`, `ui_click`, `ui_drag`, `ui_key`, `ui_type` and `ui_scroll` (not in the plan: the
  app's scene list needs it). Headless, the app tools say they need `--connect`.
- **Errors and limits.** An unknown tool or arguments that do not match: `-32602`; an engine
  refusal or failure: a result with `isError` and its message (a failed `batch`: `{error, step,
  results}`). A line at most 16 MiB (`request too large`, and the server goes on), a batch at most
  100 messages, a `batch` tool call at most 10 000 steps, nesting past 128 a parse error, picture
  sides clamped 16 to 4096.
- **Prompt.** `atrium-listening`, and its text as a resource, are `skills/atrium-listening/SKILL.md`
  `include_str!`ed.
- **Tests.** `crates/cli/tests/it/mcp.rs` runs the real binary: initialize and both revisions,
  `tools/list` with schemas, a command and a query (50 dB read back), undo and redo, a refused
  command, a batch stopping at its step, a render inside the write root and one outside refused,
  analyse and compare, the roots, `-32602` cases, the 20 MB line and the rest of the hostile
  input, the prompt, no roots; and bridged against a stepped session behind a real channel with a
  stand-in for `ui.*` (a screenshot decoded from its image block, a connection closed and made
  again, the session's own roots). One session test for `Engine::request`.
- **Not done.** One request at a time and no cancellation; the server cannot change a headless
  session's rate or block; no MCP configuration is added anywhere (documented only).

### Phase 7, as built

`atrium-cli goldens`; the files and their rules are `goldens/README.md`, the design record
`crates/cli/README.md` ("`goldens`"). Modelled on tangency-labs/solidcore's goldens and
fieldcraft's oracle fixtures, with their rule: a golden proves a result unchanged, not correct.

- **A golden is a file** in `goldens/`, one JSON per item, the list being the files present: how
  it is made (scene, output, seed, seconds, rate, block, start, weather speed), the SHA-256 of the
  samples (f32 little-endian, interleaved: the data of the float WAV `run --render` writes), 71
  numbers from the analyser's report (48 for 5.1: no loudness, sharpness or roughness for speaker
  feeds), each with its unit, and when, at which commit, on which platform and why it was
  blessed. `--add`, `--bless <name|all>` and `--remove` change the list; `--add` and `--bless` need
  `--reason`; `--bless` renders everything it names before writing any file.
- **The check** renders each golden through `run::session::render`, which is `run --render` with no
  step and shares `run::session::open` with it (the setup that was the body of `execute`), and
  compares. `identical`, `same within tolerance` (the samples differ and every number is within its
  tolerance, said with the platform that recorded it), `changed` (each number beyond its tolerance:
  recorded, now, difference, unit, tolerance; what is heard first, then by size in steps a
  listener hears) or `failed`. Exit 1 on any change or failure; a summary line; `--json`.
- **Numbers kept**: per critical band loudness (24, sone/Bark), loudness mean and N5, sharpness,
  roughness; LAeq, Leq, LCeq, LAFmax, peak and each channel's LAeq; the 31 third octaves and the
  centroid; width and, on 5.1, front minus surround; onsets and struck notes per minute, noise
  and level swells and a binaural beat's rate. Tolerances (0.05 dB; 0.5 % with a small floor for
  loudness; 0.005 acum; 0.5 % for rates; exact for counts) are in `measure.rs` and the README's table, each with
  its reason: rounding, not sound.
- **Deviations from this plan's sketch** (the sketch said "a 60 s headless render at seed 1"):
  30 s, because 26 renders of 60 s are two minutes and the longest thing the goldens need to hear
  (a recipe's chord change at 12 s and about 25 s, a take, a thunder clap) fits; the seed is the
  scene's own, recorded, so an edited `seed:` is noticed; the passing storm's golden is at weather
  speed 60 (a field in the golden), because at real speed its first 30 s are a fair day.
- **The first list** (26): the five recipes, four winds, the river, `synth-test`, a pink-noise
  reference, `frog`, `meadow-birds`, `nature`, `wisp`, `default`, the two binaural beats and
  the focus tones, the storm at 60 times, all on headphones; the scene's own 5.1 for Calm 2, the
  storm and the wisp (VBAP, VBAP, world-locked) and `--mode dbap` for the meadow birds; and
  `meadow-birds-5s`, the one the test suite checks. Rendered, analysed and compared in 56 s in
  release on the development Mac, all `identical`.
- **Tests.** Unit tests of the comparison (identical, within tolerance, changed and its order,
  numbers that appear or go, another seed, an analyser that changed), of the file (the list is the
  files present, a missing file, another version), the SHA-256 against FIPS 180-4's vectors, the
  command line, and a scene that no longer builds; a test that a golden's samples are the samples
  `run --render` writes; and in `tests/it/goldens.rs` the real program: the short golden in the
  repository is still the sound, and a golden's life in a directory of its own (add, check,
  changed, bless, remove, exit codes).
- **Caught on purpose**: raising the first chord's colour level of `sources/recipes/calm-2.yaml` by
  1 dB made exactly the three goldens that play it `changed` (`recipe-calm-2`,
  `recipe-calm-2-spread`, `recipe-calm-2-speakers`) and the other 23 stay `identical`; reverted
  exactly, all 26 were `identical` again.
- **Not done**: not measured on Linux, the NUC (the hashes will likely differ there: the check
  then reads `same within tolerance`, and a counted number may flip); no per-platform hash; no
  golden with commands, a head turn or a probe; no `reference-*` scene (gitignored clips); no MCP
  tool (the `--json` result is there for one).

Phases 1–3 are the foundation; 4 was useful the day it landed; 5 changes how we work most;
6 is thin once 5 exists; 7 needs only 1 and the analyser.

## Decisions (Pascal, 2026-11-29)

1. **The WebSocket server (`src/server`, the server part of `src/main.rs`) and `web/` are
   deleted in phase 5**, when the control channel replaces them. Agreed; done.
2. **No intermediate layer: one typed `Command` enum** for Kotlin and JSON alike (above),
   instead of ~70 typed wrappers over a JSON registry. Pascal: "no intermediate solutions, I
   want to architect it good from the get go."
3. **One history per document, on one mechanism.** The scene and a lab session are two
   documents (the lab saves its own `session.json`), so each keeps its own undo stack, as two
   open files in any editor do. The lab's hand-written `MixHistory` (`src/lab/mix.rs`) is
   replaced by the same `History<T>` the scene uses, through the same `execute` path, so there
   is one undo mechanism, not two.
4. **Builders:** Fable plans and reviews; agents on Sonnet, effort high, build.

## Not in this plan

A plugin
interface, Photoshop-style adjustment layers and
linked recipe instances (ideas from PhotoCraft, for later), SoundCraft-style automation lanes
for the timeline mode (later).
