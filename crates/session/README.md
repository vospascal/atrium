# atrium-session

The live Atrium session: one `Engine` object that holds the scene document, the rings to the
audio thread, the planner, the lab and the undo history. The Kotlin Multiplatform app in
`examples/compose-scene` loads this crate (cdylib on the desktop JVM, staticlib on iOS, bound
by OxiKT); the coming CLI and agents use it as a Rust library. It was `atrium-ffi` until
2026-11-29: it is the session, not a wrapper around one, because the types Kotlin sees must
derive UniFFI where they are defined (`docs/command-layer-plan.md`, "Shape"). Everything
Kotlin can reach is declared here:

- `list_scenes(directory)`: the scene files a player can pick from. Each comes with its title and,
  for each sound, its name, color and direction from the listener. They are read from the YAML
  alone, with no audio decoded.
- `list_presets(directory)`: the presets a sound can be made from, in the directory and the
  folders inside it, with a name, a group, a note when the preset has one (`about`) and
  whether each is a recording or a generator.
- `head_trackers()`: the head trackers that can work on this platform.
- `network_receivers(listening_seconds)`: the AirPlay and Google Cast receivers on the local
  network and the layouts each can be sent (`atrium_stream`). It blocks while it listens, so the
  app calls it off the UI thread; it needs no engine, and nothing is sent to them yet.
- `list_places(directory)`: the places a scene can play in, Dry first and then each environment
  file, with its size and whether the sky is open (`PlaceChoice`).
- `Engine`: load a scene and play it, or start an empty one of a kind (`Engine::new_scene`). It
  has two kinds of method. The **queries** only read: `scene()`, `outputs()`, `probe()`,
  `weather()`, `weather_speed()`, `conditions()`, `planned()`, `paused()`, `scene_time()`,
  `loudness()`, `latest_telemetry()`, `analysis()`, `analysis_scale()`, `history(document)`,
  `unsaved()`, and the lab's `lab_state()`, `lab_recording()` and `lab_run()`. And one **does**:
  `execute(command)`, with `execute_merged(command, gesture)` for a drag. Every action on a
  session is a `Command`, below. `check(command)` is the one more that only asks: whether
  `execute` would run it, and if not why (`Availability`). Rust only (not UniFFI; the app calls the typed methods):
  `Engine::query(Query)` answers any query as JSON, `list_commands()` and `list_queries()` list
  every command and query with the JSON Schema of its parameters, `Engine::on_device` plays a
  prepared scene on the sound device, `Engine::stepped`, `advance` and `advance_frames` run a
  session with no sound device (below), `Step` reads a command, a query or an advance from
  JSON as the command line and the control channel both do, and `Engine::request(roots, method,
  params)` answers a control-channel request with no socket (`atrium-cli mcp` is its consumer).
- The **control channel**: `start_control(port, read_root, write_root)`, `stop_control()` and
  `set_ui_control(handler)`, with the `UiControl` trait the app implements. They are exported to
  Kotlin. The protocol is under "Control channel" below. `Roots` and `RequestFailure` are the
  channel's folders and its failure, Rust only, for a program that answers requests itself.
- The `Command` enum and what it answers with, `Outcome`; the records it carries and returns:
  `Position`, `SceneDescription`, `SceneFile` (which says whether the
  editor wrote it), `Output`, `Telemetry`, `AnalysisColumn`, `AnalysisScale`, and the lab's
  `Lab…` records. Telemetry
  includes where the listener faces and whether a head tracker is sending; an analysis column
  is 50 ms of what the output played, measured by `crates/analysis` (`docs/live-analysis-plan.md`).
  Each source's telemetry carries `level_db` and `peak_held_db`: how loudly that sound reaches the
  listener, as a meter reads it (below, "Decisions").
- `EngineError`, which adds `Refused` (a command's parameters or target were wrong, and nothing
  changed) and `Internal` (a command panicked, and was put back).

## The command layer

Every action on a session is one `Command`: an enum, one variant per action, each with named
fields (`command.rs`). The app gets it as a sealed class, the command line and agents as JSON,
`{"command": "sound.level", "params": {"sound": "frog", "level_db": 50.0}}`, from one definition.
`Engine::execute` does what it asks and answers with an `Outcome`: whether the document changed,
the undo step the command was recorded in, and the id of a sound it created.

```text
src/command.rs        Command, Document, Outcome: the public contract
src/query.rs          Query: the JSON index of the read-only methods, and Engine::query
src/catalog.rs        list_commands, list_queries: ids, docs and parameters' JSON Schema
src/commands/         private; what a command means
  execute.rs          around a body: checks, history, a panic put back, the outcome
  dispatch.rs         the exhaustive matches: name in an undo list, kind, body; and `can_run`,
                      the check of every command
  validate.rs         the parameter checks the checks share
  <area>.rs           the bodies of one area: transport, scene, sounds, shape, layers,
                      rhythm, listener, output, audition, lab, edit
src/engine/           state, building and playing (`play_` helpers), the queries
```

A command has a **kind**, which decides where `execute` keeps it:

| kind | what it is | in a history |
|---|---|---|
| `Edit` | changes the scene document: sounds, place, weather, air, the listener's place | the scene's, when it changed something |
| `LabEdit` | changes the lab's mixer | the lab's own, when it changed something |
| `Listener` | what this listener hears or how it is driven: pausing, a mute, the volume, the output, a probe, a head tracker, an audition, the lab's playback and the rest of its session | never |
| `File` | reads or writes a file: `scene.save`, `lab.save`, `lab.reopen` | never; saving makes the scene saved |
| `Travel` | `edit.undo`, `edit.redo`: moves a document along its history | not a step of it |

`execute` checks the command first (the sound it names, numbers that are numbers and in range,
texts that are not empty or endless, and what the session's state allows) and refuses with a reason
that says what to fix. That check is `can_run` in `dispatch.rs`, and `Engine::check(&command)` is the
same call without the rest: it answers `Availability { enabled, reason }` and changes nothing, so
a control can ask first and draw itself disabled with the reason the engine would refuse with. For an
edit, `execute` asks it again inside the lock that keeps the command and its history step together,
so nothing can come between the answer and the body. It keeps the
document's version before an `Edit` or a `LabEdit`, runs the body under `catch_unwind`, and records
a step named for the command only if the document differs afterwards. A body that fails half way,
or panics, is taken back through the same `restore` an undo uses, so what is heard follows.

Ids, by area: `transport.pause`, `transport.seek`, `transport.play_in_step`; `scene.kind`,
`scene.place`, `scene.weather`, `scene.weather_speed`, `scene.atmosphere`, `scene.save`;
`sound.add`, `sound.duplicate`, `sound.identity`, `sound.remove`, `sound.mute`, `sound.level`,
`sound.position`, `sound.beam`, `sound.size`, `sound.arc`, `sound.ambient`, `sound.facing`,
`sound.gap`, `sound.bout`, `take.chance`; `layer.mix`, `layer.place`, `layer.color`;
`listener.position`, `listener.facing`, `listener.head_tracker`, `listener.head`, `listener.head_centre`; `output.select`,
`output.volume`, `output.calibration`, `output.probe`, `output.listen`, `output.test_speaker`; `audition.preset`, `audition.take`; the lab's `lab.open_recording`,
`lab.generator_run`, `lab.mark_passage`, `lab.play`, `lab.looping`, `lab.replay`, `lab.hear`,
`lab.fader`, `lab.setting`, `lab.run_freely`, `lab.match_levels`, `lab.hold_level_match`,
`lab.pin_note`, `lab.question`, `lab.verdict`, `lab.save`, `lab.reopen`; and `edit.undo`,
`edit.redo` with a `Document` (`scene` or `lab`).

What a command used to return is read afterwards: the id a sound was given is
`Outcome::created` (its voice is in `scene()`); whether an undo went anywhere is
`Outcome::changed`; the lab's recording and run are `lab_recording()` and `lab_run()`; where a lab
session is saved is `LabState::session_file`.

[UniFFI](https://github.com/mozilla/uniffi-rs) proc-macros describe the surface.
[OxiKT](https://github.com/UbiqueInnovation/oxikt) turns that surface into Kotlin for desktop
JVM (a `cdylib` loaded by JNA) and iOS (a `staticlib` linked through cinterop). The Gradle build
runs Cargo itself. There is nothing to build here by hand.

## Decisions that look wrong and are right

- **The output is the listener's, not the scene's (`output.listen`, `listening_setup.rs`).** A
  scene file's `speakers` section says where its author's speakers stood; the listener's stand
  elsewhere. A `ListeningSetup` is applied to every scene built. It holds:
  - an output mode: headphones, stereo, 2.1, quad, 5.1, or the scene's own;
  - a renderer: Automatic or one chosen;
  - for speakers, a room with the seat and each speaker's position;
  - the calibration and head tracker the app applies with it.
  The scene file is not changed and saves without it. `Engine::new` and `new_scene` take the
  setup and where it plays, so a scene starts on them with no second build (and nothing plays
  from the computer first when a receiver is chosen). The subwoofer's place is kept for the
  drawing but not rendered: the engine routes the low end to its channel wherever it stands.
- **How it sounds and where it goes are two choices, not one.** A first version put the
  receiver inside the setup and derived the renderer from the layout. To cast you had to edit a
  setup, and you could not pick a renderer. Pascal's first listening round threw that out
  (2026-12-05). Now `output.listen` takes `setup` and `play_on` side by side. The pure rules
  between them are `renderer_refusal` (which renderer can draw which mode, and why not),
  `automatic_renderer` and `receiver_carries`. When a music input cannot carry the setup's layout,
  the app asks first, and the engine plays the room's front pair: the layout's own left and
  right speakers, unless a stereo pair was placed. The setup itself never changes.
- **Speaker positions are kept per layout, in one room.** Switching Living room from 5.1 to
  stereo finds the stereo pair where it was placed, not a fresh default. A layout never placed
  by hand stands where `setup_default_speakers` puts it (the standard's angles on the largest
  circle the room allows), so a new setup needs no placement at all.
- **2.1 is a masked 5.1, like quad.** Six channels with only L, R and the LFE on, so the
  subwoofer keeps its 5.1 slot on the device and in AC-3, and bass management feeds it as in 5.1.
  Building `active_channel_mode` from the channel count would have called quad and 2.1 "5.1"
  (all three have six), so it now comes from the layout's name.
- **A receiver that does not answer at the start gives way to this computer.** A scene that will
  not start because the television is off is worse than one on the laptop.
  `Engine::receiver_failure` says why, for the app to show. Chosen while playing, the same
  failure is refused instead, and what played plays on.

- **A change of setup or receiver builds the scene again, as a new place does, instead of redirecting the sound.** A
  receiver's music input takes two channels at 44.1 kHz, so the scene is built for that
  (a setup narrows to its front pair; the scene's own goes through `fit_to_stereo`); a paired video input (an Apple TV)
  takes the setup's own layout as live Dolby Digital at 48 kHz (`SurroundStream`). Either is
  rendered by its own thread, a block at a time, which the stream holds to real time: there is no
  sound device to pace it. Everything the listener chose carries over as for a new place; an
  output chosen by hand (`output.select`, kept for comparing renderers from the CLI and MCP)
  gives way to the setup's. A stepped session refuses a receiver (it plays on no device).
  Receivers are found by the last search, by address or by part of the name; with none found
  yet, it searches for three seconds first, and an address nobody announced is asked directly
  (`GET /info`). `receiver_at_address` adds such a receiver for the app; every later search
  lists it too. If the stream stops by itself (the receiver goes
  away), the thread says so on stderr and the scene goes quiet; nothing tells the app yet. A
  receiver that asks for a PIN (an Apple TV always; a speaker when its flags say so,
  `NetworkReceiver::pairs_with_pin`) is paired once with it (`pair_receiver_start`,
  `pair_receiver_finish`) and the pairing kept by `atrium_stream::Pairings`, owner-only.

- **The speaker test is mixed after the device's gain, and not captured.** Clicking a speaker
  (`output.test_speaker`) plays a short blackbird call from it alone, or a soft 55 Hz pulse
  from the subwoofer, peaking at −20 dBFS, the scene ducked by 14 dB meanwhile; it plays while
  paused too. After the device's gain, so a calibration that raises a quiet scene by 30 dB does
  not raise the test with it; after the output tap, so analysis and captures measure the scene,
  not the click. The call is decoded and cut once per process (from
  `assets/birds/merel/merel-zang_1.mp3`, relative to the working directory like every sound)
  and handed to each scene built, so the audio thread only reads it. Birds and a soft low
  pulse, never a sweep or noise: the speakers it is for are in a home with cats.

- **`output.calibration` takes the device's full scale, not a gain, and its gain comes after
  the output tap.** A scene is calibrated against its own full scale (114 dB SPL for most, 100
  for the default normalisation), so the same device needs a different gain per scene: told the
  device's full scale, the engine works the gain out from the scene it plays (a laptop's 80 on a
  114 scene is +34 dB). It is applied last, after the tap, so live analysis and captures keep
  the scene's own calibration whatever the device; telemetry's peaks are what the device is
  sent. It cost this: the scenes played 57 to 73 dB under full scale, and a laptop at its top
  volume played a meadow at about 10 dB SPL, unheard. A limiter (1.5 ms look-ahead, held at −1
  dBFS) holds a scene the device cannot play at its level; at a gain of 1 the stage is skipped,
  so offline renders and goldens are untouched.

- **The engine can run with no sound device, and that is how its tests and `atrium-cli` run.**
  `Engine::stepped(document, sample_rate, block_frames)` takes a scene file already read and
  prepared by the caller (headphones, a mode, a seed: `atrium::offline::RenderSettings::prepare_scene`
  is the one place that does it), and `Engine::advance(seconds)` and `advance_frames(frames)` are
  Rust only (a plain `impl`, not exported: nothing in the app asks for samples). The block is the
  caller's, 1 to 8192 frames, as `render --block` was. A stepped engine is built with `build_stepped`, so its
  plan has no thread, and played by `atrium::audio::stepped_output::SteppedOutput`, which
  renders a block as the cpal callback does (plan handed over, commands drained, scene
  rendered). It has the scene layout's channels, and what it renders is what
  `atrium::offline::Rendering` renders for the same scene and seed, bit for bit (a test holds
  it to that, and `atrium-cli run --render` writes the same file `render` did, hash for hash:
  `crates/cli/README.md`). How the output is driven (`Driving`) is chosen once and kept when a new place
  builds the scene again. Time stands still between `advance` calls, so a test moves it on
  instead of sleeping, and a stepped engine renders at the speed the machine allows. Two
  consequences: only `advance` empties the edit ring, so the ring is sized for the worst one
  command (see "The edit ring" below) and the tests advance a block between commands, as a
  person's are apart. And a test that waits on something
  outside the engine (head tracking's UDP packet) still needs the device and the wall clock,
  so those stay `#[ignore]`d. Only the device path reaches `CpalOutput`.

- **The generator lab plays its three candidates from one voice, the audition voice.** The
  reference recording and the two soft winds advance together in `atrium::lab::LabVoice`, so a
  switch is a fade inside one voice and the match goes through one render path; the lab mutes
  the rest of the scene while it plays and gives the listener's mutes back after. Building the
  voice runs the winds from their seed to the cue, so it happens before the edit ring is
  locked: `lab_state()` asks that ring every frame. A level match moves along in `lab_state()`,
  which reads the analysis's columns; `analysis()` keeps its own copy of each, so the two never
  take columns from each other (`docs/generator-lab-plan.md`, "As built").

- **A typed `Command` enum, not JSON with a wrapper for each command.** SoundCraft and FieldCraft
  pass parameters as untyped JSON with a documentation string. Here Kotlin's type safety and the
  agents' JSON come from one definition: the enum derives serde and UniFFI where it is declared,
  so Kotlin sees a sealed class and calls `execute`, with no hand-written layer between the two
  to drift. The cost is the derives on every record a command carries (`Position`, `Weather`,
  `Probe`, `Output`, the lab's fader and passage), and variants named so that Kotlin's sealed
  class does not shadow a type its own fields use (`SceneKindSet`, `LabFaderSet`, `LabSettingSet`).
- **Commands name a sound by its id, never by its voice.** A voice (`slot`) changes when a new
  place builds the scene again, when an undo brings a sound back, and when a sound is removed
  and another added; the id is the scene file's key and stays. The queries name a sound by id
  too: `loudness`'s `only` takes one (and refuses one the scene does not have), `planned`'s
  takes carry `sound`, and telemetry's sources carry `sound`, with none for a voice that is not
  one of the scene's, the audition's. Telemetry keeps `slot` beside it for the one thing that is
  about voices and not sounds: the app's tracks panel draws a lane for each of the engine's 16
  voices, the audition voice among them. Takes are named too (`take.chance`, `audition.take`),
  since a take's name is the key the scene file keeps its chance under.
- **`check` and `execute` are one function, so the reason cannot differ.** The checks that sat at
  the top of the bodies (parameters, the sound or layer or take a command names) and the state
  conditions that sat in the middle of them moved into per-command `check_…` functions beside
  each body, and `dispatch::can_run` is the one exhaustive `match` over them: a command added
  without a check does not compile. Each says what a body no longer asks:
  - `edit.undo` and `edit.redo`: there is a step to go to (`there is nothing to undo`; in the lab
    `…in the lab's mixer`). It used to answer `changed: false` with no step. It is refused now, since
    the check says it, and a step that changed nothing is passed over by `can_undo` as `undo` passes it.
  - `sound.add`, `sound.duplicate`: a voice is free (`Live::free_voice`, which `play_added` uses too);
    `sound.duplicate`: and so are as many layer voices as the sound's placed layers need
    (`LayerVoices::places_for`, the rule the builder applies, asked without building).
  - `layer.place`: the sound's layers can be placed apart, and a layer voice is free or the layer holds
    one. `sound.gap`: the sound has takes. `sound.bout`: the sound rests between takes.
    `take.chance`: the sound has the take, and 0 does not leave it with none that can be chosen.
  - `scene.weather`, `scene.atmosphere`: the scene is not a listening session.
  - `audition.preset`, `audition.take`, `lab.mark_passage`, `lab.play`, `lab.replay`,
    `lab.match_levels`: the audition voice is free (`all 16 voices are in use`), and the lab: a
    recording is open, the passage is a quarter second, a passage is marked, the setting is one the
    lab changes.
  - `transport.play_in_step`: the anchor loops. `output.select`: the output is one of `outputs()`.
    `listener.head_tracker`: the tracker runs on this platform. `listener.head_centre`: a tracker runs
    and has sent a head turn to centre on.
  - Every command: its numbers, texts, colours and points (`validate.rs`), and the sound it names.
  The body still looks the sound up (it needs the voice), and the lookups' refusals are the same
  functions, so a check and a body that disagree is a bug the compiler cannot find but the
  hostile sweep does: it asks `check` of every hostile command first, holds that it changes
  nothing, and holds that whenever `check` says disabled `execute` refuses with the same words.
  **What `check` does not foresee:** what only running finds: a preset or recording that does not
  decode, an environment that does not build, a command ring that is full, a hand-written file
  at a path `scene.save` is asked to replace, a rest an orbiting sound cannot take, and a
  second voice for a copy when two are asked for one after the other. `execute` refuses those as
  before.
- **The audition voice is checked twice.** Audition and the lab take no execution lock, so a sound
  added between `check` and the body could take the last voice. The body asks
  `require_audition_voice` again under the edit ring's lock, where adding also allocates; the
  same function gives the same words.
- **A voice that is not free reads "all 16 voices are in use".** It was "every voice is taken";
  the number is the engine's (`MAX_SOURCES`), so a tooltip needs no rewording.
- **The scene description says which sounds are muted, and the engine is the only owner of a
  mute.** `SourceDescription::muted` is filled in by `Engine::scene()` from `Live::muted`, the
  listener's mutes by id, which already outlived undo, a rebuild and a new place. Before, a mute
  made by a client other than the app (`sound.mute` over the control channel) changed what was heard
  and no screen could tell; the app kept its own copy for its ears. `muted` is not in the scene
  file or its history, and a lab that silences the rest of the scene for its voice does not set it.
- **A refusal is an error that says what to fix, not a quiet `Ok`.** Before, a level that was not
  a number, a colour that was not `#rrggbb` or a sound that was not there did nothing and
  said so to nobody; an agent cannot tell that from success. Where a range is documented and
  deliberately clamped (a beam's width, the volume, the air's temperature, a layer's level) it
  is still clamped: only what is not a number, or has no sensible range, is refused. The
  bounds that are not a physical range are in `commands/validate.rs` (points within 10 km, times
  within about eleven days, texts within 20 000 characters), and exist so that no value reaches
  the audio thread that its maths cannot take.
- **The hostile sweep found a panic on the audio thread.** A sound exactly where the listener
  stands has no direction, and the binaural renderer's HRIR lookup answered with NaN, which the
  convolver rejects with a panic. Before commands could say it, only dragging the listener onto
  a sound to the centimetre could. The renderer now takes straight ahead for it, as the near field
  already did (`pipeline/renderers/binaural/renderer.rs`), and
  `a_sound_where_the_listener_stands_plays_on` holds it.
- **Undo labels, merging, unsaved and the listener's mutes are the engine's.** They lived in
  Kotlin (`Steps.kt`, `Session.kt`), which meant every client had to repeat them. The label is
  the command's name with the sound's and the layer's as the scene shows them ("Sound level ·
  Frogs", "Layer place · Calm 2 · pings"), so an undo list can tell steps apart as the app's
  did. Every command that changes a sound names it in a field called `sound` (a layer in
  `layer`), so `execute` reads them from the command's JSON form instead of a second match
  over every variant.
  An undo restores the scene's whole version, and `Live::muted` holds the listener's mutes by
  id (`scene()` says them in each sound's `muted`), so a sound an undo builds again, a rebuild (`sound.ambient`, a change of rests) and a
  new place all keep it silent without the app mutating again. `sound.remove` forgets the mute;
  an undo of that removal brings the sound back audible.
- **A drag merges by name, not by time.** `execute_merged(command, gesture)` joins the newest
  step when it was made by the same gesture and nothing that can be undone, no undo and no redo,
  came between. Kotlin's `Steps` joined edits of one key within a second; a time window makes
  a test depend on the clock and a slow drag, or two quick separate edits, step wrongly. The
  rule is `History::remember_gesture` and is unit-tested without an engine. A command that is
  in no history ignores the gesture, so a mute in the middle of a drag does not end it.
- **Two documents, two histories, one mechanism.** The scene and the lab's mixer are separate
  documents, so each has its own `History<T>` (`edit.undo {document}`), as two open files in an
  editor do. The lab's own `MixHistory` is gone. The lab's version is only its mixer, as undo
  covered before: a setting, a passage, a note are not in it, and the lab's other commands are
  kinds that no history keeps. A fader drag was one step because the same layer's level moved
  again straight after; it is now one step because the app names the drag.
- **`unsaved` is the scene differing from the version saved, not "something was done".** The
  engine keeps the version loaded or last written, so a change undone back to it reads saved
  again, and a refused or no-op command makes nothing unsaved. A scene started with
  `Engine::new_scene` is saved until something in it changes, as the app had it: there is
  nothing to lose yet, and closing an untouched new scene should not ask to save it.
- **An edit that fails is taken back.** If the body wrote the document and then could not play it
  (a full command ring, a build that failed), `execute` restores the version before through the
  undo path, so the document and what is heard do not part. A command refused up front never
  touched anything.
- **`execute` takes one lock for every command that can change a document.** The command and
  its history step are then one thing, and no other can come between the version before and the
  version after. Commands that no history keeps (a mute, the volume, a probe) do not take it,
  so a drag is not held up by them. A command that builds a sound holds it for the 0.3 to 0.6 s
  it takes, as it held the scene's lock before.
- **The edit ring is sized from the voices.** An undo that takes every voice's sound out and
  puts another in its place is two edits a voice, and the audition voice one more: 2 × 16 + 1.
  It was 8, which a person's single edits never reach but one undo does, on the device whenever
  its thread was behind and always on a stepped engine, which only advances when told to.
  `undoing_a_change_to_every_sound_fits_the_edit_ring_without_advancing` undoes thirty sounds
  changing hands without advancing, and fails with the eight.
- **`scene()` is the scene as it is now, kept by this object.** The audio thread reports where a
  sound is and whether it is muted, but not its level, and it knows nothing of names, ids or
  groups. So every command that changes a sound (level, position, facing, width, add, remove)
  records it in
  the description this object holds, and the app reads `scene()` again after each. The position
  kept there is where a sound was placed; telemetry has where it is, which differs for one
  that moves by itself.
- **The same commands also change the scene file this object keeps, and `scene.save` writes it.**
  The description and the file are held under one lock, so they cannot disagree. Only what
  belongs to the place is recorded: a mute, the volume, the output and head tracking belong to
  the listener and are never saved. Places are kept to the centimetre, facings to the degree
  and levels to a tenth of a dB, so a saved file stays readable.
- **`sound.gap` sometimes builds the sound again.** Within one way of playing, a new gap
  or chance is a command and is heard at once; a rest longer than the new longest is cut short.
  Between looping and resting the sound is a different kind of voice, so it is built again in
  its slot, which takes as long as adding one. The engine remembers which sounds the listener
  muted, so a sound built again stays silent. The last take that can still be chosen cannot be
  given chance 0, so a sound never ends up with nothing to say.
- **Undo keeps whole versions, not a list of reversible commands.** `execute` copies the
  scene's sounds, weather and listener before each command that changes it (`engine/undo.rs`, with the generic
  stacks in `history.rs`). Going back asks the world crate what differs (`atrium_world::changes`)
  and plays only that, through the same `play_` helpers the edits use, so a moved sound is
  moved, not built again, and nothing stops. Commands that each knew their own inverse would
  have meant a second implementation of every edit, and one forgotten inverse would corrupt the
  scene silently; a version cannot be inverted wrongly. A step that changed nothing is passed
  over, so a drag let go where it began never needs an undo of its own. The engine decides what a
  step is (a command; a drag by the gesture the app names), so no control has to know undo
  exists.
- **Ambient or point is a new build, not an audio-thread command.** `sound.ambient` writes
  `shape.ambient` and builds the sound again in its voice, as a change of gap between looping
  and resting does. The two kinds go through different renderers that each keep state per
  voice (gain ramps, delay lines, decorrelation filters); switching a playing voice from one to
  the other would leave the old one's state to click or ring on. A new build costs a restart of
  the recording, once, on a choice that is made rarely.
- **An arc is an audio-thread command, not a new build, and returns at once.** `sound.arc` sends the
  width to the audio thread like a size. On headphones each width needs its own filters, some
  tenths of a second of transforms; the headphone renderer designs them on a thread of its own
  and keeps playing the old width (or all round) until they arrive, so a dragged slider never
  waits on the call and the audio thread never on the design. Widths are whole degrees, and
  all round is left out of the file.
- **A scene's air is a file or its own values.** `atmosphere:` in a scene names a file shared
  between scenes, or holds the values. `scene.atmosphere` writes the values, so an edited scene
  stops following the file; it never writes into `atmospheres/`, which other scenes read.
- **The loudness map is worked out here, on the calling thread.** It is a pure function in the
  engine crate (`atrium::audio::loudness`) over what `scene()` already reports, so it needs no
  command, no telemetry and no audio thread, and its physics are unit-tested without a device.
- **A probe is kept beside the mutes, not in the scene.** `output.probe` lets parts of the render
  through to listen to them alone (the engine's README, "Listening to one part"). It is the
  listener's: `Live` holds it next to the muted sounds, the scene file never sees it, and undo
  leaves it as it is.
- **A new place rebuilds the playing half inside the same `Engine`.** An environment is built
  into the audio thread's scene (its pipelines, loudspeakers, where sounds stand), so
  `scene.place` builds the scene file again with the new `environment:` and swaps the output
  stream, the rings, the plan and the sound builder; those are the fields behind their own locks.
  Making a new `Engine` instead would have left undo with a step it cannot take back, and the
  app with the listener's state to carry by hand. The rebuild uses the playing session's seed (on a
  copy: the file keeps its own), `Planner::carry_on_from` puts the moment and the weather clock
  where they stood, and the listener's mutes (by id; voices are handed out again in file order),
  probe, volume, output and pause go to the new stream before it renders, which is why `Live`
  now keeps the volume and output too. The new stream starts before the old one is dropped, so a
  failure leaves the old place playing. Cost to learn: a paused scene restarted with a `SetPaused`
  command ran its clock 35 ms through the fade; it is now built already faded out.
- **Every edit is two halves: what is heard and what the file records.** A command body writes
  the scene file and calls a `play_` helper; undo writes the whole earlier file at once and calls
  the same helpers. Undoing a sound that was removed builds it again in the lowest free voice,
  which may differ from the one it had, so the app finds sounds by id after an undo.
- **The listener's placement is shared with head tracking.** Tracking adds the head's turn to a
  placement it reads at every packet (`atrium::head_tracking::Placement`), so moving or turning
  the listener in the editor while tracking runs keeps the head's turn on top of the new pose.
  Before, tracking held the pose it started with, and a moved listener would have jumped back
  at the next packet.
- **`conditions` takes a stretch of time, past included.** The weather is a pure function of the
  session's clock and seed, so the conditions an hour ago and an hour ahead are computed, not
  recorded. A screen draws them as lanes without keeping any history.
- **`scene.save` refuses to replace a hand-written scene.** A saved file is rewritten from
  values and loses its comments. A file the editor wrote starts with its mark, and only such a
  file is replaced. The rule is in the engine, not only in the app, so no screen can break it.
- **Each sound in `scene()` carries the voice it plays from.** The list is the scene's sounds,
  not the engine's 16 voices. Once a sound is removed and another added, the third entry is no
  longer in the third voice, so the app matches telemetry by `sound` (the id) and never by place
  in the list. `sound.add` takes the lowest free voice, which is why a removed sound's voice and id
  are reused.
- **A sound keeps the facing it was turned to.** Before 2026-11-20 a still sound always faced
  east and an orbiting one faced its centre; nothing could turn either. `SetSourceFacing` sets
  a heading that then wins over both. A sound that was never turned behaves as before.
- **`sound.facing` takes a direction, not an angle.** The app has the vector from the sound
  to the pointer and should not need to know which way the engine counts angles.
- **A kind can rest between takes.** A preset with `takes` and a `rests` rule utters one take, rests for a gap
  from a range, and utters another, never the same twice running. `scene()` gives each sound's
  take names and telemetry says which one it is uttering, or nothing while it rests. The
  choices are the session's plan (`atrium::plan`), made ahead on its own thread from the
  scene's seed and the sound's id. `sound.gap`, `sound.bout` and `take.chance`
  change the plan, not the audio thread, and are heard within half a second. A sound added or
  built again joins the plan from now.
- **A layer's place is an offset from its sound, and holds one of the scene's 16 layer voices.**
  `layer.place` writes the layer's `place` in the scene file and sends
  `Command::layer_place`; `SoundLayer::offset` reports it, `None` while the layer sounds where its
  sound is. The voices are shared by all the scene's sounds, so which one a layer holds is kept in
  one table on `Live` (`atrium::config::LayerVoices`), under the description's lock, and every
  call that places a layer, builds a sound again (`sound.ambient`, a gap that changes the way
  of playing, undo's `Rebuilt`), adds, copies or removes one changes it there. The voice is not in
  `SoundLayer`: the app never needs it, and a second copy of it would be a second idea of what is
  free. A layer being moved keeps its voice (a new voice switches at once, without the 10 ms
  cross-fade), a sound built again keeps its layers' voices, and a voice given back is chosen last
  within the same call, because it is still fading out of its old layer. Undo takes back every
  layer a version gives back, across all its sounds, before it places any, so a version that fit
  in 16 always fits again. A copy that finds too few voices free fails whole with
  `NoFreeLayerVoice`, adding nothing.
- **A layer's colour is resolved here, never empty.** `SoundLayer::color` is the layer's own
  `color` or its sound's turned to a hue of its own (`atrium::config::turned_layer_color`: the
  first layer the sound's colour, layer i of n turned by 360° · i / n keeping saturation and
  lightness, a grey's lightness turned instead), so the app draws what it is given and never
  derives a colour itself. A new colour for the sound turns every layer without its own from it.
- **There is no solo.** The engine only knows muted or not, and the app's first layer list had
  an `S` that muted every other layer. Tried on 2026-11-20, that read as the opposite of what
  it did, so each layer now has one ear that silences that layer and nothing else.
- **A sound added while playing goes through the same builder as the scene's own.**
  `SoundBuilder` is kept from the scene build with its loudness calibration and distance model,
  so an added frog is exactly the frog a reloaded scene would have.
- **An audition plays from the last voice and is not in `scene()`.** A scene's sounds fill the
  voices from the first, so the last is the one they reach last. A scene that uses all 16 cannot
  audition, and both calls say so with `NoFreeVoice`.
- **`audition.preset`, `audition.take` and `sound.add` block while the sound is built.** A recording is decoded and a
  generator is measured for a few seconds of output: 0.3 to 0.6 s per sound, measured
  2026-11-20 in the unoptimised build the app runs. The app calls them one at a time from a
  background thread, so a stop never overtakes its start. For the same reason the library has
  a play/stop button and not press-and-hold: with a hold, an ordinary short press started the
  sound and stopped it in the same instant, and nothing was ever heard.
- **A sound the audio thread takes out is dropped on the calling thread.** Freeing memory is
  not safe on the audio thread, so it sends the box back, and the next edit collects it.
- **Head tracking belongs to the engine object, so it stops and starts with every scene.** The
  tracker steers one engine's listener through that engine's command ring. The app keeps the
  choice and gives it to each engine as it starts. The cost is that the Sony bridge restarts on a
  scene change. Keeping one tracker alive across engines would need a listener that can be pointed
  at a new ring, which `atrium::head_tracking` does not have.
- **`listener.head_tracker` with `None` has let go of the port when it returns, and so has a dropped
  engine.** Every tracker listens on OpenTrack's port 4242, and the next scene binds it at once. A
  listener left running would refuse it. The engine's listener thread polls a stop flag every
  100 ms, so a stop blocks for at most that long.
- **Stopping the Sony bridge also terminates the script's children.** The bridge script ends in
  `tail -f … | grep …`, and a shell runs a TERM trap only after its foreground command ends.
  `tail -f` never does. Before 2026-11-20 the engine sent TERM to the script alone. That was
  never noticed because the engine binary only stops at exit, usually by Ctrl+C, which signals
  the whole group. From an app that keeps running, the stop hung forever and left the bridge app
  running. `src/head_tracking/bridge.rs` records the measurement and a test with a script of the same shape guards it. The AirPods bridge script has the same shape and is stopped the same way.
- **Switching head tracking off turns the listener back to the scene's heading.** Otherwise the
  place would stay turned the way the head last pointed until the scene was restarted. The engine
  does this when its tracker is dropped, so the binding has nothing to remember.
- **Telemetry says whether a tracker is sending, and where the listener faces.** "Switched on"
  and "working" are different things: the port binds and the bridge starts whether or not the
  headphones offer their sensor. On 2026-11-20 the first try in the app did nothing, with no
  hint why. macOS listed the headphones with audio services only, so no head turn could arrive.
  `Telemetry.head_tracking` is now `Off`, `Waiting` or `Receiving`, and `listener_facing` is the
  heading the audio thread renders with. The app draws both on its 3D map.
- **`head_tracking` is filled in by `latest_telemetry()`, not by the frame conversion.** A frame
  comes from the audio thread, which knows the listener's heading but not whether a tracker
  exists. The engine object knows that. `Telemetry::from(&frame)` therefore always says `Off`.
- **Each sound's meter is computed here, not in the app (`engine/level_meters.rs`).** Telemetry's
  `level_db` is the sound's level at the listener in dB SPL: its level at the reference distance
  (`SourceDescription.spl`) plus `gain_db` plus 20·log10 of its short-time `relative_rms`, so a
  gust or a pause between a loop's phrases shows. It is the direct sound with no reverb, ground or
  air, and it is **not** the output: the master volume does not enter it, so a silent run (volume
  0) still reads what each sound would deliver. The ballistics are SoundCraft's: instant attack,
  release 20 dB a second, and `peak_held_db` holds the highest level for 2 s and then falls at the
  same rate to meet the level. 0 dB SPL (the threshold of hearing) is the floor and what a sound
  silenced, resting between takes, paused or taken out reads. `latest_telemetry()` does it when
  it reads a frame, on the control thread, with the audio-clock time since the frame read last, so the audio
  thread did no extra work and the CLI, the agents and the app read one meter. A frame
  alone (`Telemetry::of`) leaves both at 0, as it leaves `head_tracking` at `Off`. Cost of
  learning: the first design put the release in Kotlin, where the app's poll is every display
  frame and the CLI's is not; two clients would have shown two meters of one sound. The release
  and the hold run on the audio clock, not on the time between calls: see "Telemetry is the newest
  value, not a queue", below.
- **`head_trackers()` is decided in Rust, like `outputs()`.** The Sony bridge is a macOS program.
  On iOS nothing is offered, because the listener accepts packets from the same device only and no
  tracker on an iPhone sends them. `listener.head_tracker` refuses a tracker that is not in the list.
- **Centring takes the tracker's last yaw as straight ahead, in the engine, not in the bridge.**
  A tracker counts its yaw from wherever it started, so a head that was turned when the headphones
  woke hears the room turned by as much for good. `listener.head_centre` makes the way the head faces
  now the way the scene faces the listener, at once, without waiting for the next packet. It lives
  with the listener thread (`atrium::head_tracking`), so it works for every tracker the same, and it
  is forgotten when tracking stops: a new tracker starts from its own zero.
- **`outputs()` is decided in Rust and fixed when the engine starts.** A channel mode is offered
  only when every channel it uses exists in the scene's layout and on the opened device. Quad uses
  channels 0, 1, 4 and 5, so a 4-channel device cannot play it. Without this rule the UI would offer
  a speaker set that renders into speakers nobody hears. `output.select` refuses anything not in the
  list. The rule is pure (`output.rs`) and unit-tested per device size.
- **`output.select` sends the channel mode and the render mode under one lock, and checks for two free
  slots first.** The audio thread then applies both in the same callback. It never renders a buffer
  with a render mode that does not support the active speaker set.
- **The UI pulls telemetry; the engine never calls Kotlin.** `latest_telemetry()` returns the audio
  thread's newest frame, once per drawn frame. A push callback would cross into Kotlin from
  an engine thread. On Kotlin/Native that thread would have to attach, and UI state would be
  written off the main thread. Pulling avoids both, and the frame rate already bounds how often
  the UI can use a frame.
- **Telemetry is the newest value, not a queue (`atrium::engine::newest_value`).** The audio thread
  overwrites one slot, a triple buffer: wait-free, allocation-free, and the reader takes whatever is
  newest whenever it asks, however long since it last did. Asked twice with nothing rendered between,
  it gives the same frame. It was an rtrb ring of four frames, and a ring that nobody drains fills
  after four frames (a quarter of a second) and drops every newer one, so `latest_telemetry()` then
  returned a frame from the very start. A headless session (the command line's `run`, the agent
  server), a `play --control` session no one watches and the first reading after any idle stretch
  all read the fourth frame, from the sound's fade-in: pink noise read 45.0 dB after 0.3 s, 1 s, 6 s
  or any other advance, where it is 54 dB. It had been written down as "a steady generator reads
  about 8 dB under its nominal level, not explained". Levels and the meter's formula were
  right (a render measures Leq 54.0 dB SPL at the ears for the preset's 54); the transport was
  wrong. Cost of learning: a full ring silently froze every unread meter at its fourth frame, and
  the symptom looked like a calibration error in the sound. A triple buffer and not a seqlock,
  because a seqlock's torn read of a `Copy` frame this size is undefined behaviour in Rust; and no
  crate, because the one that does this is MPL-2.0. It is the engine's only `unsafe` besides the
  device's raw buffers.
- **A frame carries the audio clock's time, and the meter releases on that.** Each frame holds
  `clock_samples`, the clock's count at the end of its block (`TelemetryFrame`), and
  `Telemetry.scene_seconds` is that moment on the scene's timeline, as `transport.time` counts it.
  `LevelMeters` releases and holds for the audio-clock time between the frame read now and the frame
  read last, never the wall clock: a reader that comes back after a 6 s advance finds a meter that
  has had 6 s to fall (a peak of 70 dB is at 10 dB with its hold expired and a held peak at 50),
  and one that polls every display frame reads the meter it always did. A hold that ends inside a
  step falls for the rest of the step, so the same time gives the same meter however it is split
  into readings. A clock that is behind the last frame's (a new place starts its own) counts as no
  time. A consequence to remember: reading a meter is sampling it, so a reader that comes rarely
  sees the level of that instant (a noise's short-time level wanders by about 1 dB), not the
  highest it was between readings.
- **Frequency balance travels with each source.** Fixed-size meters read the emitted mono audio
  before spatialization so each source can drive its own ink. Two broad crossovers and smoothed
  RMS windows keep the audio callback allocation-free and let the Kotlin player weight a broad
  and a fine layer independently. The level is relative to the source's build-time calibration.
- **`analysis()` measures on the calling thread, from a copy of the output.** The audio thread
  only copies each finished block into the output tap (`atrium::engine::tap`), wait-free and
  allocation-free; the app's poll drains it into `atrium_analysis::Live`, as it pulls telemetry.
  The measures are the offline analyser's own, so a live number and an `analyse` number of the
  same sound cannot disagree (`src/offline/tests/live_analysis.rs` checks a render both ways).
  A poll of 1/60 s of 5.1 costs 0.2 ms on average and under 0.7 ms at the 99th percentile
  (`analysis_costs_under_a_millisecond_a_display_frame`, release, 2026-11-22).
- **Columns are stamped by the planner, at the time they sounded.** A block carries the audio
  clock's sample at its start; `Planner::scene_seconds_at` adds the seek offset, so a column
  lands under the playhead that played it. Each column carries its overall level too
  (`leq_overall_db`, `laf_overall_db`), combined as the report's overall level, so the app
  copies no rule for adding channels. A column comes about 0.15 s after it sounded: the
  A-weighting and the onset picker look ahead. On a seek, blocks played before it are dropped
  unread and the analyser starts afresh, so nothing heard before the seek is drawn at the new
  time; FAST and the onsets' past second begin again there.
- **The tap is sized for 96 kHz.** The device's rate is known only once the stream is open, by
  which time the scene, and the tap's writing end with it, is on the audio thread. 2 s at 96 kHz
  of the layout's channels (the device opens with as many or fewer) is 4 s at 48 kHz, and about
  4.6 MB for 5.1. A tap that fills, because nothing polled, drops whole blocks; the analyser sees
  the gap on the clock and starts again after it.
- **The spectrum is bytes on a fixed dB SPL scale, 0 to 90.** A colour then means the same level
  all session, and 96 rows a column at 20 columns a second stay small. `analysis_scale()` gives
  the range, the row edges and the column's length, so the app labels its axes from the engine.
- **A thread exists only to hold the audio stream.** `cpal::Stream` is not `Send` on Apple
  platforms. A UniFFI object must be `Send + Sync`, so the engine cannot hold the stream. The
  stream is created, kept and dropped on `atrium-output`, which waits until the engine is
  dropped. Start failures are sent back over a channel, so the constructor still fails
  synchronously with `EngineError::Audio`.
- **`uniffi = "=0.32.0"`, pinned exactly.** The generated Kotlin depends on the FFI layout of one
  UniFFI release, and OxiKT 1.4 generates for 0.32.0 only. Upgrade both together.
- **Records mirror engine types instead of deriving UniFFI on them.** `atrium` and `atrium-core`
  do not depend on UniFFI, and no engine type appears in a public signature here. Conversions live
  in `api.rs`, so a change to an engine type stops at that file.
- **The built source reports whether it is an object or a field.** The editor uses that
  classification to show ambient sound without a point-source falloff, even when a field has
  an anchor for its visual direction. Beam width comes from the built node's radiation
  pattern, and telemetry carries its current facing so the editor can show moving lobes.
- **This must stay the only Rust library linked into the iOS app.** Every Rust `staticlib` bundles
  its own copy of std. Two in one app give duplicate symbols. New bindings go into this crate.

- **A scene's sounds can be listed before it plays.** The listing is read from YAML only. Its
  colors and directions come from the same rules as the built scene (`source_color`, and
  positions relative to the listener, since every position shares the spawn offset). An engine
  test (`summary_agrees_with_the_built_scene`) checks that both agree, so a cover never points a
  sound somewhere other than where it plays.

## Known gaps

- **`atrium-cli run --render` does not take the volume or the calibration out of its sidecar.**
  A render made after `output.volume` or `output.calibration` is louder or quieter than its
  sidecar's full scale says. Captures do take the volume out; renders are made for measuring,
  where neither is sent.

- **The lab's undo covers only the mixer.** A setting, a passage, a note, the question and the
  verdict are not in it (they never were). The lab's other commands are `Listener` kind, and a
  fuller lab version would need each setting's effect (a rebuilt voice) replayed on undo.
- **`SourceTelemetry` and `SourceDescription` still carry the voice (`slot`).** The app keys its
  map markers, drag state and track lanes by it, and no command or query takes one any more.
  Keying those by id is a Kotlin refactor with no engine consumer; once it is done the field can
  go.
- **An undo or an edit whose restore fails half way leaves the scene between versions.** A full
  command ring in the middle of a restore is the cause; the ring is large enough that a person
  cannot reach it, but the history has moved when it happens. The error is returned.
- **The hostile sweep is one value at a time, on two scenes.** It sends each command with one
  parameter made hostile (not a number, enormous, negative, empty or endless text, an unknown
  sound) to the frog scene (binaural) and Calm 2 (layers), not every combination and not every
  render mode. It found the coincident-source panic; a combination might find another.
- **The queries' answers have no JSON Schema.** `list_queries()` describes what a query takes;
  what it answers is the record's own serde form (`Engine::query`), which has no schema yet.
- **Scene paths resolve against the working directory**, as they do for the engine binary. What a
  document itself names (presets, environments, recordings, the HRTF set) resolves against its
  `SceneConfig::assets` instead, which an app that runs from anywhere sets (the map app does). The
  desktop Gradle `run` task sets the working directory to the repository root. An iOS host app
  would have to bundle `scenes/`, `environments/`, `sources/`, `assets/` and the HRTF set, and
  start in that directory. No host app exists yet.
- **Gradle builds Rust with Cargo's `dev` profile.** Dependencies get `opt-level = 3` from the
  workspace profile, but `atrium` and `atrium-core` are not optimised. The frog scene starts and
  plays without stream errors. Heavier scenes have not been tried in a debug build. Run Gradle with
  `-PreleaseBuild=true` for an optimised build. That flag also builds the other desktop
  platforms, which needs their cross toolchains.
- **A placed layer is heard as a point, even of an ambient sound.** A recipe is ambient as made;
  its chords stay all round while a placed layer sounds from its offset as a point (the engine's
  layer voices have no ambient kind). Whether that is what Pascal wants of an ambient sound's
  layers has not been asked.
- **Five tests are ignored by default.** Run them with
  `cargo test -p atrium-session -- --ignored --test-threads=1`. One at a time, because two of them
  bind the tracker's port, and two open the output device.
  `output_and_volume_change_while_playing` needs an output device and plays under a second of
  sound. On 2026-11-19 it passed on a 2-channel headphone device.
  `head_tracking_holds_its_port_only_while_it_is_on` and
  `telemetry_shows_whether_a_tracker_is_sending_and_where_the_head_points` bind port 4242, so no
  other tracker may be running; the second also opens the device at zero volume, because its
  packet crosses a real socket on the wall clock. Both passed on 2026-11-20, before the commands
  replaced the methods they call; they have been converted and not run since.
  `the_lab_tunes_the_soft_wind_on_a_playing_scene` needs `research papers/soft wind.mp3`, which
  is not in git. `analysis_costs_under_a_millisecond_a_display_frame` is a timing with no
  device, run alone in release:
  `cargo test -p atrium-session --release -- --ignored analysis_costs --nocapture`.
- **The Sony path works in the app, checked by hand only.** On 2026-11-20, after the headphones
  were paired again and listed their sensor service, the wedge on the 3D map turned with the
  head in the running app. Before that, a one-off test drove the Settings screen with a running
  engine and a simulated click on the Sony chip: the status went from waiting to receiving and
  closing the engine stopped the bridge after 298 samples. Whether the sound itself stays put
  has not been reported. The automated tests use a stand-in tracker over loopback.
- **The headphones' sensor service comes and goes.** It was there on 2026-11-19, gone the next
  evening, and back after forgetting and pairing the headphones again. The cause is not known.
  `system_profiler SPBluetoothDataType` must list `HID` among the headphones' services.
- **`Waiting` does not say why.** Headphones that are off, a missing Input Monitoring grant and a
  sensor the headphones do not offer all look the same: nothing arrives. The app shows the Sony
  setup step that has been the cause so far. The bridge's own log is in
  `$TMPDIR/atrium-sony-bridge.log` (AirPods: `$TMPDIR/atrium-airpods-bridge.log`).
- **The first Sony start on a machine builds the bridge.** The script clones a pinned commit from
  GitHub and compiles it into `target/sony-head-tracker/`. The script's path is fixed when the
  engine is compiled, so a build moved away from this repository cannot find it.
- **Size is heard through loudspeakers and in the reverb, hardly on headphones.** `sound.size`
  sets the engine's spread. VBAP spreads a wider sound over more loudspeakers, and every output
  feeds less of the room's reverb the wider a sound is, none from 0.75. The binaural, DBAP and
  world-locked renderers do not widen the direct sound, so there only the reverb changes.
- **An ambient sound keeps its level, so it jumps in loudness.** A point 10 m off is heard 20 dB
  below its level; made ambient it is heard at its level. `sound.ambient` does not lower the
  level to make up for it, because which distance to make up for is the user's to say.
- **The loudness map is direct sound only.** No reflections, reverb, ground effect or air
  absorption, and a sound is taken where the scene places it, not where it has flown to. It uses
  the level `scene()` reports, so a level that follows the weather is not in it.
- **Undo does not keep which voice a sound had.** Mutes belong to the listener and are kept by
  id, so they follow the sound. A sound brought back by undo, and one its slot colour is taken
  from, may change colour when it lands in another voice, unless the scene gives it one.
- **Speakers are shown, not moved.** `SceneDescription::speakers` is where the scene file puts
  them; there is no call to move one, because the room's speakers are physical.
- **A killed app leaves its Sony bridge running.** The bridge is stopped when the engine is
  closed. A process that is killed outright never closes it, and whether closing the app's
  window always does has not been checked. A bridge left behind keeps sending to a port nobody
  listens on, and the next start adds a second one. `pkill -f SonyBridge` stops them.
- **A capture is held in memory until it is written.** Ten minutes of 5.1 at 48 kHz is 690 MB,
  and at 96 kHz twice that; the WAV writer also builds the whole file in memory. A capture is
  limited to 600 s for that reason, and streaming it to the file as it is recorded is the way past
  the limit.
- **`Engine::capture_in_steps` is for Rust only.** A host that moves the scene while it plays (the map app, whose
  weather goes by) runs between the steps of a stepped capture. It is not a method of the control channel: a client
  there steps the engine itself, and the time a request may take does not hold for it.
- **The master volume is read when a capture ends.** A volume changed during a capture is
  calibrated by its last value.
- **A capture of a paused scene is refused**, because render does not tap the silence of a paused
  scene (`AudioScene::render` returns before the tap). Recording that silence would need the clock
  to run through a pause.
- **Control requests are not authenticated.** The channel is local (`127.0.0.1`) and off until
  started; any program of the same user on the machine can use it within the roots.
- **The head turns, the listener's position does not.** A tracker sends the scene's own listener
  position with every heading. Once the app can move the listener, the two have to be combined.

## Control channel

A running session, driven from outside: from a terminal player (`atrium-cli play scene.yaml
--control 0`) or the app, by an agent that wants to change something, hear what the session plays
as numbers, and see the app, while the person listens. It is the SoundCraft control protocol
(storytold/soundcraft, `docs/control-protocol.md`, Apache-2.0/MIT) in a form that fits this engine.

**Off until started.** `Engine::start_control(port, read_root, write_root)` binds `127.0.0.1` only
(0 picks a free port) and returns the port; `stop_control()` closes it and its connections. It can
be started once at a time. The code is `src/control/`: `mod.rs` the server, `connection.rs` one
connection and its limits, `dispatch.rs` the one `match` from a method to the call it makes,
`request.rs` one request answered on its own thread within its time, `capture.rs`, `roots.rs`; the `UiControl` trait is `src/ui_control.rs`, outside `control/`
because the session names it and `control/` depends on the session, not the other way
(`Engine::control` holds the running server as a `Box<dyn Send>` for the same reason).

**Lines.** One request per line, one reply per request, in order:

```json
{"id": 1, "method": "engine.query", "params": {"query": {"query": "scene.describe"}}}
{"id": 1, "ok": true, "result": { ... }}
{"id": 1, "ok": false, "error": "there is no sound `nobody` in the scene; its sounds are frogs"}
```

`id` is echoed as sent (any JSON value, `null` if there was none); `params` may be left out.
`atrium-cli send` is a client.

**Methods.**

| method | params | result |
|---|---|---|
| `engine.execute` | `command`: a command as JSON, `{"command": "sound.level", "params": {"sound": "frogs", "level_db": 50}}` | its `Outcome`: `changed`, `step`, `created` |
| `engine.execute_merged` | `command` and `gesture`, a name: calls with the same gesture are one undo step | its `Outcome` |
| `engine.check` | `command`: as for `engine.execute` | `{"enabled": true}`, or `{"enabled": false, "reason": …}` with the words `engine.execute` of it would refuse with (a file outside the roots too). Nothing is run |
| `engine.script` | `steps`: a list of steps, `{"command": …, "params": …}`, `{"query": …}` or `{"advance": seconds}` | a list with each step's result: a command's `Outcome`, a query's answer, `{"advanced_seconds", "frames"}` |
| `engine.query` | `query`: `{"query": "scene.describe"}` or with `params` | the query's answer, the record's own field names |
| `engine.commands` | none | `{"commands": […], "queries": […]}`: every id, its kind, documentation and the JSON Schema of its parameters |
| `capture` | `seconds` (0 up to 600), `path` (optional, ends in `.wav`) | see "Capture" |
| `ui.*` | whatever the app takes | whatever the app answers; `no UI is attached` if it has set no handler |

`engine.script` reads every step before it takes one, so a step that cannot be read (a misspelled
id, a missing parameter, a file outside the roots, an `advance` on a session with a sound device,
which plays by itself and cannot be advanced) stops it with nothing done. A step that is refused
when taken stops it there. Either way the error reply carries `step`, from 1, and a failed run
carries `results`, the answers of the steps already taken (their effects stay). An `advance` is at
most an hour. A stepped session empties its edit ring only when advanced, so a script that edits
many sounds advances a little between them (the CLI README says more).

**Capture.** `capture {seconds, path?}` records the next `seconds` of what the session plays,
exactly what the output played: every channel, at the output's rate, after the master volume, the
probe and the pause's fade. It writes a float WAV and beside it a JSON sidecar, the one a render
gets (`atrium::offline::write_capture_files`: the scene's hash and the commit, the seed, layout
and mode, the channels in order, `calibration.full_scale_db_spl`, each channel's peak and RMS),
with `"kind": "capture"` and a `capture` object (device, whether stepped, dropped frames, master
volume). Without `path` it is `captures/capture-<seconds since 1970>-<n>.wav` under the write
root. The reply:

```json
{"path": "/…/target/captures/capture-….wav", "sidecar": "/…/capture-….json", "seconds": 3.0,
 "frames": 132300, "sample_rate": 44100, "channels": ["L", "R"],
 "scene_seconds_at_start": 26.9, "master_volume": 0.05, "full_scale_db_spl": 140.0,
 "dropped_frames": 0,
 "levels": [{"channel": "L", "peak": 1.2e-05, "rms": 5.4e-07, "peak_dbfs": -98.2, "rms_dbfs": -125.3,
             "leq_db_spl": 14.1, "laeq_db_spl": 9.8}, …],
 "right_minus_left_db_by_octave": [{"hertz": 1000.0, "db": -0.2}, …],
 "summary": "== capture … ==\nfile 2 ch (L R), 44100 Hz, 3.0 s; levels in dB SPL …"}
```

`summary` is `atrium_analysis::summary` of `atrium_analysis::analyse` of the capture, calibrated:
levels are dB SPL as the engine models them, so `full_scale_db_spl` is the scene's reference
corrected by the master volume (a volume of 0.25 raises it by 12 dB, and the sidecar says it in
`gain_decibels`). A session with a sound device waits for the audio to play, so a capture takes its
`seconds` and the analysis; a stepped session advances itself and is as fast as the machine, and
its capture is what `advance` renders, sample for sample (a test holds it to that). A scene that is
paused plays nothing the tap carries, so a capture of it says `nothing was played` after a few
seconds (device) or at once (stepped), and does not write a file. Only one capture runs at a time.

**Limits.** Input is hostile (`Limits::STANDARD`, `control/mod.rs`):

- A line is at most 16 MiB. A longer one is answered with an error and the connection is closed
  (it reads and drops what the client is still sending for up to 2 s, so the client can read the
  reason instead of a reset).
- The eighth line that is not JSON is answered and closes the connection (the earlier seven are
  answered `not JSON: …` and the connection stays). A JSON line that is not a request is answered
  and does not count.
- At most 16 connections at once. The 17th is answered `too many connections` and closed.
- A request is answered within 60 s or with `timeout` (and the connection goes on with the next
  line). A capture is allowed its `seconds` on top. Each request runs on a thread of its own, so a
  handler that hangs cannot hold the connection; a call that cannot be interrupted finishes on
  its own and its answer is dropped, a capture or an advance stops at its next look.
- A started line must complete within 60 s, and a connection that sends nothing for 10 minutes is
  closed.

**Roots.** A file a request names must lie inside the read root (to read it) or the write root (to
write it): `start_control` takes each as a folder that exists, or by default the repository for
reading (scenes, presets, environments and recordings are in it) and its `target/` for writing
(captures and scratch scenes; made if missing). The check follows links and compares whole folder
names (`target-other` is not inside `target`); a relative path means relative to the working
directory; a `..` through a place that does not exist is refused. It covers every command that
names a file (`scene.save`, `sound.add`, `audition.preset`, `scene.place`, `lab.open_recording`,
and `lab.save` and `lab.reopen`, whose file is `lab/soft-wind/session.json`), in `engine.execute`,
`engine.execute_merged` and `engine.script`; the match that lists them has no catch-all, so a command
added without a decision does not compile. It covers a capture's `path` and a `path` in a `ui.*`
request. It does not cover a file a scene or preset names inside itself, nor the Sony and AirPods
bridge scripts `listener.head_tracker` starts: they are the repository's own. The default write
root means `lab.save` is refused over the channel until a write root that holds `lab/` is given
(`--control-write-root .`). The app and the command line call `Engine::execute` directly and are
not held to roots.

**Without a socket.** `Engine::request(&roots, method, params)` answers one request exactly as a
connection does (`control/request.rs`: a worker thread, a panic caught, the time limit, `timeout`),
with `Roots` built by the caller (`Roots::new`, `read_path`, `write_path`, `check`). `atrium-cli mcp`
drives a headless session through it, so its tools are the channel's methods in both of its modes,
without a port that any program of the user's could reach. A failure is a `RequestFailure`: the
message and the fields a reply carries beside it (`step`, `results`).

**`ui.*` and the app.** A request whose method starts with `ui.` is handed to the `UiControl` the
app set with `Engine::set_ui_control`: `handle(method, params_json) -> result_json`, on a thread of
the server, not the UI's. A `path` in its params is replaced by the checked absolute path, and
`read_root` and `write_root` are added to the params so the app can choose a default file inside
them; whatever else the request sent is passed on as it came. The app answers errors with
`UiException.Failed(reason)` (its own error type, not `EngineException`: see below), which
becomes the reply's `error`; any other exception it throws becomes one with its message. The methods the app should
answer are in `docs/command-layer-plan.md`, "Phase 5 (Rust), as built".

Decisions that look wrong and are right:

- **The capture reads the output tap, and the tap has one reader.** The audio thread was not
  changed: it writes the tap as it always did, which `tests/audio_thread_allocations.rs`
  (`a_capture_in_progress_never_makes_the_audio_thread_touch_the_heap`) holds, with a thread
  reading every block while commands arrive, and holding that what the capture has is what the
  callbacks rendered. A second tap would have put a second copy of every block on the audio
  thread. The recording is fed from `Analysis::drain`, the one place blocks are taken, so every
  block goes to it whether or not the live analysis wants it, and a capture on a stepped session
  goes through the same path as one on the device, which is why a test of the first tests the
  second.
- **A stepped capture advances in whole blocks.** Rendering is not independent of where blocks
  end (the plan is handed over and commands are taken per block), so a capture advances in pieces
  of whole blocks, about a second each, and only the last block of all may be partial, as one
  `advance` would have it. The pieces are also what keep the tap, which holds two seconds at
  96 kHz, from filling.
- **The roots are not rewritten into the commands.** A `scene.place` that names
  `environments/cathedral.yaml` is saved in the scene file as that, not as an absolute path, so the
  check only decides and the engine gets the request as it was sent.
- **`UiControl` fails with `UiError`, not `EngineError`.** `EngineError` is a flat error, which
  UniFFI lowers to Kotlin as its message and cannot lift back, so a Kotlin handler that threw
  `EngineException.Refused` made Rust panic (the request was answered `the request failed inside
  the session`, from the `catch_unwind` around each request). A trait whose errors come from
  Kotlin needs an error with fields; `UiError::Failed { reason }` is it.
- **The server holds the session weakly.** The session owns the server (it is a field of
  `Engine`), so a strong reference from the server's threads would keep the session alive after
  Kotlin closed it. Connections upgrade per request; a request in flight keeps the session alive
  until it is answered.
- **Replies have sorted keys.** `serde_json` without `preserve_order`; a reader looks keys up.

## Queries and the catalog

`Query` (`query.rs`) is the JSON index of the read-only methods: one variant per method, ids
dotted like the commands (`scene.describe`, `transport.planned`, `weather.conditions`,
`loudness.map`, `analysis.columns`, `command.check`, `lab.state`), `Engine::query(query)` a thin exhaustive
`match` that calls the typed method and gives its record as JSON. It is Rust only: Kotlin keeps
calling the typed methods, and the records those return derive `serde::Serialize` for it.

`list_commands()` and `list_queries()` (`catalog.rs`) say what each takes. Nothing in them is a
table kept by hand: ids, documentation and parameters are read from the JSON Schema `schemars`
derives from `Command` and `Query`, the same types serde reads and `execute` matches on, so
a variant added is listed the moment it compiles; the label and the kind of a command come from
`dispatch.rs`, asked about an example of the command built from its own schema and not run.
Tests hold it: every command the examples table lists (itself checked by an exhaustive `match`)
is listed and nothing else, every id is a command's or a query's once, every example reads back
as its own command, and every query is answered by an engine.

Decisions that look wrong and are right:

- **A query is never named for a command's id.** `scene.weather` is the command that sets the
  weather, so the query that reads it is `weather.describe`; `scene.weather_speed` and
  `weather.speed`, `output.probe` and `output.heard`. `atrium-cli describe <id>` must name one
  thing, and a test holds the ids apart.
- **`listener.head` takes degrees as an `f64`.** A steady turn of 45° a second reaches 27 000°
  after ten minutes, and the render that `--turn` replaced added the turn to the heading in
  `f64` and rounded once to `f32`. A command that carried `f32` degrees would round twice and
  not give the same file. It is positive to the left, as the listener's heading grows; a
  tracker's own report has a left turn negative.
- **`transport.seek` is still `f32` seconds.** The app's playhead is; `--start 3600.1` is
  therefore held to the nearest 0.24 ms, where the `render` it replaced held it exactly. Whole
  seconds, and anything a few minutes in, are exact.
- **A unit command takes `{}` for no parameters in the JSON of an agent only because the
  command line forgives it.** serde reads a unit variant with `params` absent or `null`, not `{}`;
  `atrium-cli` retries without an empty `params`, so the form an agent is likely to write works
  where it can.
