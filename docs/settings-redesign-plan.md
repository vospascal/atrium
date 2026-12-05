# Settings redesign: listening setups, Play on, and a sidebar

Status: built 2026-12-05 inside the Settings tab (the main screens unchanged), awaiting a listening round. Written 2026-12-05 after the first listening round with the
output editor. Pascal said the output flow made no sense and the whole Settings page needed
a redesign, then sent two rounds of mockups. This plan follows the second round (Now
playing, Room setup list, setup editor, Appearance, Tools) for **structure and flow only**:
which pages there are, what is on each and in what order. It does not take their colours
or styling, since the app keeps its own look (paper, ink, its type and chips).

## What was wrong

- **The modes were gone.** The render mode was derived from the layout, so you couldn't
  choose one.
- **The order was backwards.** The receiver was a field inside a 5.1 setup's editor.
  Where the sound goes should be its own choice.
- **The page had no order:**
  - Appearance came first, and the output sat halfway down, after a developer switch.
  - Calibration was apart from the output it belongs to.
  - Calibration and head tracking were hidden when nothing played.
  - Navigation ("Open the editor") sat among the settings.

## The model: two choices you make while listening

| Choice | Means | Examples | Where |
|---|---|---|---|
| **Listening setup** | *How* it should sound: speakers in a room (or headphones), a layout, a renderer, a calibration | Living room, Desk, AirPods, Headphones | Now playing; made and edited in Room setup |
| **Play on** | *Where* the sound goes | This computer, Denon AVR-X2800H, Living Room (Apple TV) | Now playing |

The two never reach into each other:
- Pick Living room, then the Apple TV under Play on, and the setup supplies the 5.1 layout.
- If the receiver can't carry the setup's layout (the Denon only takes stereo), Atrium asks
  before casting in stereo. The setup stays as it is; only what is sent is narrowed.

A **listening setup** holds:

| Part | Values |
|---|---|
| Name | "Living room" |
| Output mode (layout) | Headphones (binaural), Stereo 2.0, 2.1 (stereo + sub), Quad 4.0, 5.1, Scene's own (follow the scene) |
| Renderer | Automatic, Binaural, DBAP, VBAP, World-locked, Ambisonic. Only those valid for the layout are enabled. Automatic = Binaural for headphones, DBAP for 2.0/2.1, VBAP for 4.0/5.1 |
| Room (speaker setups) | Walls and the listening seat, shared by every layout in the setup |
| Speaker positions | Kept **for each layout** (2.0, 2.1, 4.0, 5.1), so switching Living room from 5.1 to stereo uses the stereo positions already placed, not a fresh start |
| Calibration | Full scale in dB SPL, or off |
| Head tracking (headphone setups) | Off, AirPods, Sony, OpenTrack |

The room belongs to its setup: there is no separate list of rooms. (This settles the earlier
question of shared rooms. If two setups need the same room, duplicate the setup.)

## The screens

### App shell

A left sidebar: **Now playing**, a divider, then **Room setup**, **Appearance**, **Tools**.
There is no separate "Settings" or "Sound" item. On the phone the sidebar becomes a list
with the same four entries.

### Now playing

- The title, and under it what plays now: "5.1 surround · Automatic" (the setup's layout
  and renderer, narrowed if it was cast in stereo: "Stereo (cast) · DBAP").
- Two cards side by side:
  - **Play on**: This computer, then the receivers found on the network. An Apple TV that
    isn't paired yet asks for the PIN it shows when you pick it. That replaces the old
    Receivers section.
  - **Listening setup**: the saved setups.
- The player itself (the scene, volume, peak) below them, as today.

### Room setup: the list

- The heading "Listening setups", with **New setup** on the right.
- One row per setup:
  - its name;
  - a summary: "Room speakers · 5.1 · In use", "Headphones";
  - **Edit**;
  - a **⋯ button** (three dots) that opens a dropdown menu: Rename, Duplicate, Delete.
    Delete is disabled for the setup in use, with the reason.
- **New setup** asks headphones or room speakers and a name, then opens the editor.

### Room setup: editing a setup

- **← Back to setups**, then the setup's name.
- **Room** (speaker setups only): width, depth, height, seat from the left wall, seat from
  the front wall. The caption reads: "The walls and listening seat are shared by every
  layout in this room."
- **Speaker positions** (speaker setups only):
  - the plan: grid, labelled walls, the seat, the speakers. A speaker can be dragged. The
    selected one is filled and has a dashed line to the seat;
  - a side panel for the selected speaker: Bearing (°), Distance (m), **Test speaker**.
- **Sound**:
  - Output mode cards: Headphones · Stereo · 2.1 · Quad · 5.1 · Scene's own.
  - Renderer: Automatic · Binaural · DBAP · VBAP · World-locked · Ambisonic. Invalid ones
    are greyed out with the reason.
  - Head tracking (headphone setups).
  - **Calibration**: collapsed by default.
- **Footer**:
  - **Default setup**: standard positions for the current layout.
  - **Discard changes**.
  - **Save setup**: greyed until something changed. For the setup in use it applies at once.

Two changes to the mockup, proposed:

1. **One layout choice, not two.** The mockup has both the layout tabs above the plan
   (Stereo (2.0) · 2.1 · Quad (4.0) · 5.1) and the Output mode cards under Sound, both on 5.1.
   They would disagree as soon as one is changed. Plan: the Output mode cards choose the
   layout, and the plan shows that layout's speakers. The tabs go.
2. **Sound first.** Put Sound above Room and Speaker positions. The output mode decides
   whether there is a room at all: Headphones hides both, and so does Scene's own.

### Appearance

- Theme: System · Light · Dark.
- Scene ink: Color · Monochrome.

### Tools

- Scene editor: **Open editor ↗**.
- Agent control: a checkbox, and below it, once on, "Listening on 127.0.0.1:port".

## Rules

- **Everything can be set with nothing playing.** It is stored, and the next scene starts
  on it. While a scene plays, a change to the setup in use applies on Save (a rebuild: a
  short gap, about 6 s on the Apple TV).
- **Never grey a control without saying why.**
- **Ask before narrowing.** When Play on can't carry the setup's layout: "Denon AVR-X2800H
  plays stereo only. Cast Living room in stereo?" with Cast in stereo / Cancel. The setup
  is not changed.
- **A receiver that doesn't answer** → the app says so and keeps playing on this computer.
  Today the scene fails to start.
- **First start**: the setups Headphones (binaural) and Desk (stereo, a small desk room),
  playing on This computer.

## Engine and session changes

1. **Pure decision first** (AGENTS.md: keep the decision pure). In `crates/session`:
   - Types:
     - `ListeningSetup { name, layout, renderer, room: Option<Room>, calibration, head_tracking }`
     - `Room { width, depth, height, seat, positions_per_layout }`
     - `PlayOn { ThisComputer | Receiver(name) }`
   - Pure functions:
     - `renderers_for(layout)`
     - `automatic_renderer(layout)`
     - `carries(receiver, layout)`
     - `narrowed(layout, receiver)`
     - `check(setup)` with reasons
   - Unit tests for every row.
2. **2.1 as a layout.** `ChannelMode` has Stereo, Quad and Surround51 only:
   - add 2.1 (L, R, LFE) in `atrium-core`;
   - map it in `receivers::engine_channels` and `surround_layout`;
   - check that the AC-3 encoder takes 2/0 + LFE.
3. **Commands.** `output.setup` is replaced by `output.listen { setup, play_on }`, one
   command so a change rebuilds once. `output.test_speaker` stays. The current
   `OutputSetup` is split into the types above, and `receiver` leaves the setup.
4. **"Scene's own"** = the scene's own speakers, as `None` is today.
5. **Calibration and head tracking** come from the setup. The engine already takes both
   as commands.
6. **Fallback** to this computer when a receiver doesn't answer, with the reason.

## App changes

1. **Shell**: the sidebar (Now playing | Room setup, Appearance, Tools), and the list on the
   phone.
2. **Now playing**:
   - the subtitle and the two cards;
   - the PIN prompt for an unpaired Apple TV;
   - the ask before casting in stereo.
3. **`OutputSettings`** holds the setups, the selected setup and Play on. It is stored
   under new keys; the old "output.setups" is dropped (no compatibility layer).
4. **Room setup list**: New setup, Edit, and a ⋯ button with a dropdown (Rename, Duplicate, Delete).
5. **Setup editor**: the existing room editor rebuilt to the mockup:
   - Sound first;
   - per-layout positions;
   - calibration and head tracking;
   - Default, Discard and Save.
6. **Appearance and Tools pages**: the existing controls moved there. The old Settings
   page, its Output and Receivers sections, and the old editor's "Plays on" are deleted.
7. **Tests**:
   - the pure tables;
   - setups kept across starts;
   - per-layout positions survive a layout switch;
   - the stereo ask;
   - the fallback;
   - control-channel tests updated to the new labels;
   - the app README.

## Order of work

1. Rust: the pure model and tables, with tests.
2. Rust: 2.1 in core, receivers and the AC-3 path.
3. Rust: `output.listen`, the fallback, and calibration and head tracking from the setup.
4. App: the shell and Now playing.
5. App: the Room setup list.
6. App: the setup editor.
7. App: Appearance and Tools. Delete the old Settings page.
8. Docs: session README decisions, app README, `run.md`.
9. Listening round, birds only:
   - Headphones on this computer;
   - Desk;
   - Living room on the Apple TV, 5.1 then 2.1;
   - Living room on the Denon (the stereo ask);
   - switching renderers;
   - Test speaker on each speaker.

## Open questions for Pascal

1. The two proposed changes to the setup editor: one layout choice (drop the tabs above the
   plan) and Sound first. Agreed?
2. **Volume**: on Now playing, below the two cards?
3. **Binaural to a receiver**: should a headphone setup be castable to the Apple TV (for
   someone with headphones on the TV)? Plan: yes, it is sent as stereo.
