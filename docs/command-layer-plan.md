# Command layer, CLI and MCP: plan

Status: proposed 2026-11-29; phases 1 to 4 built (see "Phase 1, as built", "Phase 3 (Rust), as built", "Phase 3 (Kotlin), as built", "Phase 4, as built"). Goal (Pascal): faster development and feedback on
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
- Legacy: `src/main.rs` + `src/server` (WebSocket on 3333, raw `Command`s, no document, no
  undo) and `web/` (a React page speaking it). `SetSynthParam` has an audio-thread handler and
  no sender.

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

Phases 1–3 are the foundation; 4 was useful the day it landed; 5 changes how we work most;
6 is thin once 5 exists; 7 needs only 1 and the analyser.

## Decisions (Pascal, 2026-11-29)

1. **The WebSocket server (`src/server`, the server part of `src/main.rs`) and `web/` are
   deleted in phase 5**, when the control channel replaces them. Agreed.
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

Screenshots of the Compose app (the Kotlin side would have to offer them; later), a plugin
interface, a skill prompt bundled with the MCP server, Photoshop-style adjustment layers and
linked recipe instances (ideas from PhotoCraft, for later), SoundCraft-style automation lanes
for the timeline mode (later).
