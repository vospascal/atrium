# UI lessons from the Craft apps

Read 2026-11-29 for the Compose app: storytold/soundcraft (a DAW in Rust/egui), storytold/photocraft
(its layers panel), tangency-labs/solidcraft (panel foundation, UI skill) and the shared
storytold/craft-contrib standards (accessibility, testing). All Apache-2.0/MIT, readable. What fits
Atrium, roughly by value for effort; ideas 2, 8 and 11 are built (marked done below). Pascal agreed with the eleven and
the rules (2026-11-29), and likes their look; the app stays Compose Multiplatform because it must
also run on iOS.

## Already done by the command layer (phase 3)

- Panels change the engine only through commands (`engine.execute`), and a drag is one undo step
  (`executeMerged` with a gesture name).
- The History panel shows the engine's own step names ("Sound level · Frogs").

## Worth adopting

1. **One token set per theme, contrast tested.** SoundCraft's `theme.rs` names every colour by role
   (`row_selected`, `playhead`, `meter_clip_off`) in one struct with a light and a dark instance, and
   a test computes the WCAG ratio of every text and control pair in both. Atrium has 19 colour
   literals in `ui/Paper.kt` plus strays (`ink/Ink.kt`, `NowPlaying.kt`, `Loudness.kt`): gather them
   into one `AtriumTokens` with a contrast test. Small–medium.
2. **Each command says whether it can run now, and why not** (`enabled` with a reason, SoundCraft's
   `CommandSpec`), so the Inspector, Layers panel and shortcuts grey a control out with a tooltip
   instead of failing with `Refused`. **Done 2026-11-29**: `Engine::check(command)` answers
   `Availability {enabled, reason}` with no side effects, and `execute` runs the same check first, so
   the reason is the one `execute` refuses with (`crates/session/README.md`, "The command layer"); over
   the channel `engine.check` and the query `command.check`. The app's Undo, Redo, Add, Preview,
   Duplicate, Place apart, rests and the last take's *never* ask it and are disabled with the reason
   (`examples/compose-scene/README.md`, "How the app changes the engine"). Not done: a test that every
   command is reachable from some control (many commands have no control by design: the agents'
   own, the lab's).
3. **The app checkable by an agent:** through the control channel (phase 5), `ui.screenshot`
   (offscreen, `ImageComposeScene`), `ui.inspect` (the map's pins, the layer rows and the panels
   as rects, so a click needs no pixel guessing), `ui.click`, `ui.key`; a script runner rendering
   light and dark at two window sizes; a preferences folder override and no audio for such runs.
   SoundCraft `docs/control-protocol.md`, `examples/ui_shot.rs`; PhotoCraft renders 60 PNGs per
   change (themes × 800×480 / 1280×720 × 1×/1.5×/2×). Medium; pays back most for agent work.
4. **History panel details:** the next redo shown as a dimmed row; a row click undoes n−i−1 times
   (`panels/history.rs`, ~20 lines). Small.
5. **Accessibility, in small pieces as panels are touched** (craft-contrib `accessibility.md`):
   every control has a role, a name that starts with its visible label, and its state; a drawn
   surface (the map) publishes its pins as nodes (name, level, muted, selected, a click action);
   names are unique ("Mute Rain", not "ear"); colour is never the only signal; anything done by
   dragging can be done without (arrow keys move the selected pin); a change away from focus (a
   mute by shortcut, "Saved") is announced.
6. **Keyboard first:** ~~a command palette~~ DONE 2026-12-05: ⌘K opens it in the editor, over one
   list of the editor's actions (label, shortcut, enabled and reason, run) that the key handler
   reads too (`examples/compose-scene/.../editor/EditorActions.kt`, `CommandPalette.kt`); typing
   filters by word prefix, then by letters in order; arrows, Enter, a click and Esc; the editor's
   keys, S included, are off while it is open. It lists the top bar's actions and the bottom
   panel's tabs, not the engine's `Command` enum. Not done: holding ⌘Z undoes once (auto-repeat
   only for zoom-like commands); single-key shortcuts off while a text field has focus (done by flag
   for the library's search, Save as and the palette; other fields not audited); real focus on
   Layers and Library rows; Esc closes a popup and returns focus (done for the palette only, and it
   returns focus to the editor's keys, not to the field that had it before; Save as and Open have
   no Esc). Small each.
7. **Layers panel additions (PhotoCraft):** drag across several ears to mute many; a lock against
   accidental map drags per layer or folder; a colour label on a folder; a filter at the top, as the
   Library has; long names elided with a tooltip; a new sound lands in the selected open folder.
   Small each.
8. **Meters with stated conventions** (SoundCraft `dsp/src/meter.rs`, `widgets.rs`): instant
   attack, release 20 dB/s, peak hold 2 s, clip latch; scale −80..−40 dB in the bottom 10 %,
   −40..−20 in 20 %, −20..0 in 70 %; marks at 0, −5, −10, −15, −20, −30, −40, −60, dropped when
   closer than 9 pt; green to −12, yellow to −3, red above. Ballistics computed by the engine, not
   the app. For `ChannelMeters.kt` and the layer "reaches you" line. Small.
   **Done 2026-11-29 for the mixer's per-sound meter**: the conventions are all there (instant attack,
   release 20 dB/s, peak hold 2 s, the 10/20/70 % scale, marks dropped under 9 pt, zones as tokens), on
   dB SPL at the listener from 0 to 100 dB (breakpoints 30 and 50 dB, zones at 70 and 85 dB), and the
   ballistics are the engine's (`level_db`, `peak_held_db` in each source's telemetry). Not done: a clip
   latch (a level has no full scale to clip at), and `ChannelMeters.kt` (the output's peaks in dBFS) and the
   Layers panel's "reaches you" lines still use their own linear scales.
9. **For the timeline mode, later** (`edit_window/automation.rs`): a lane per condition with a fixed
   range, breakpoints as 3 px circles on a 1.5 px line, its default value visible, a colour per mode,
   playhead and "planned" in separate colours, named markers recalled by number.
10. **Layout as preference data:** the map is protected (never covered), panels have ids the control
    channel can drive, and the saved layout carries a version so a layout change falls back to the
    default without losing other settings. Not a docking system.

11. **A mixer of every sound, with a small panner per strip** (SoundCraft's Mix window and its
    immersive Renderer window, seen in a screenshot Pascal shared, 2026-11-29). Each strip is one
    track: inserts, sends, a square "puck" panner showing where it sits among the speakers, a fader
    with a meter, the name and its colour along the bottom; tracks are marked BED (fixed to the
    speaker layout) or OBJECT (a positioned source); a Renderer window draws the speaker ring
    (7.1.4) with each object as a named dot. For Atrium: a strip view of all sounds (level, mute,
    solo, meter, a mini map of where it is around the listener, its colour) beside the map, and
    the field/ambient sounds marked apart from the point sources, as their beds are. Medium.
    Under it their panner is pairwise constant power on the nearest speaker layer, spread by
    power-averaging sampled directions, height by a bed/height cross-fade, plus first-order
    ambisonics (`crates/dsp/src/pan.rs`): a mixing tool with no listener, room or distance, so
    nothing to take for Atrium's rendering; height layers (7.1.4, 9.1.6) are a reminder that
    Atrium's 5.1 could one day gain height speakers.
    **Done 2026-11-29 as the Mixer tab of the bottom panel** (`examples/compose-scene/README.md`): a strip
    for each sound in the Layers panel's order, with its colour, name, kind (Point or Ambient), a mini map
    of where it lies around the listener (facing up, turning with the head), a meter, a fader for its
    level, Mute and Solo. Not done: a speaker-ring view of the whole room (SoundCraft's Renderer window; the
    map is Atrium's), a Reset on Alt-click (the engine does not know a preset's own level) and the
    horizontal scroll bar (the strips scroll with a trackpad or Shift and the wheel).
    Heard 2026-11-30: Pascal says the fader's handle "is not feeling attached" and the slider "feels
    off somehow"; to look at with the other UI items (check the handle tracks the pointer exactly
    from where it was grabbed, no jump on press, and the fill meets the handle).

## Rules worth taking as they are

- Contrast: text ≥ 4.5:1, controls and focus ≥ 3:1, in light and dark (WCAG 1.4.3, 1.4.11).
- Targets ≥ 24 × 24 pt, or that much space around them (WCAG 2.5.8).
- Name starts with the visible label (2.5.3); no keyboard trap (2.1.2); single-key shortcuts can
  be turned off (2.1.4); focus visible and not hidden (2.4.7, 2.4.11).
- Follow the system's high contrast, text size and reduced motion.
- Tests (craft-contrib `testing.md`): a test stays when its invariant, a plausible change that
  breaks it, and that no other test catches it can be stated; assert relations, not values chosen.

## Not to copy

Parity with commercial products' menus and layouts (Pro Tools, Photoshop); egui-specific machinery
(global palettes, scroll workarounds, AccessKit calls); skeuomorphic DAW looks and twelve themes;
a full docking system; the multi-process sandboxing of their control channels beyond a loopback
endpoint with read/write folder limits.
