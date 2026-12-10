# Hex Map lessons 7: the editor's interface, input, menus and a stored path

Covers the Catlike Coding Hex Map project releases 4.0 (UI Toolkit), 4.1 (Better Dragging), 5.0 (New Input
System), 5.1 (New Map Menu), 5.2 (Save and Load Menu) and 5.3 (Storing the Found Path), read on 2026-12-10.

## The series

- **Licence.** The author's licence page splits it in two: the code and project files are MIT-0 (MIT without
  the attribution clause, so they can be used freely), and the tutorial text, pictures and PDFs are
  CC BY-NC-SA 4.0. Ideas and code shapes are ours to use; the prose is not ours to copy.
- **Repository.** Bitbucket, `catlikecoding-projects/hex-map-project`. Each release page links to the commit
  of that release (a `release/x.y.z` branch); `master` holds work not yet released.
- **What the index lists.** The original tutorial (parts 1 to 27, Unity 5 to 2017) and twenty releases,
  2.0 up to 5.8. Nothing beyond the list the eight readers cover. One fault on the index: the 5.8 entry
  ("Create Rivers Burst Job") links to `5-7/`; the 5.8 page itself is at `/unity/hex-map/5-8/`.
- The releases are fixed once published; each later release is a small, explained step on a living
  project. The index suggests 2.2.0 as a starting point.

## [4.0 UI Toolkit](https://catlikecoding.com/unity/hex-map/4-0-0/)

**What it changes.** The editor's two side panels (terrain, elevation, water, rivers, roads, brush size on
the left; urban, farm, plant, special, walls, save, load, new map, grid and edit mode on the right) are
rebuilt in Unity's newer interface system. That system is a retained tree of elements described in an XML
file and styled with a CSS-like style sheet, laid out by flexbox. The panels then talk to the editor through
callbacks registered in code, and the old setter methods that the old panels called are deleted.

**Ideas worth keeping**
- **The panel tree is data, the wiring is code.** The layout is a document (panels, labels, sliders, toggles,
  radio groups, buttons), each interactive element has a name, and the editor finds each element by type and
  name once at start and attaches a callback. Changing the look does not touch code; the code does not know
  where anything sits.
- **Listen one way.** The author rejects the toolkit's two-way data binding, because keeping widgets in step
  with object fields means the interface keeps checking the fields for changes. The panels only *tell* the
  editor; nothing tells the panels. That is cheap and clear while the editor is the only thing changing its
  own settings. Once something else changes them (a command from outside, an undo), one-way breaks: the
  widgets show a stale value. 5.1 hits exactly this.
- **A brush is a set of optional changes.** Each property has its own "apply" switch beside its value
  (elevation on and set to 3, water off), and the three-way properties (river, roads, walls) are a radio
  group of "leave it / yes / no", where the first choice means "do not touch". The terrain group likewise has
  a "no change" first option, stored as -1. One stroke can therefore set terrain and elevation and leave the
  rest of the cell alone.
- **Panels float over the world.** Both panels are absolutely positioned, a fixed width, semi-transparent,
  and the whole interface scales with the window against a reference resolution.
- **Buttons call the owner, not each other.** Save, load and new map no longer open their menus directly
  from the panel; they go through the editor, which holds references to the menus. One object owns the flow.
- Unity-only: the panel-settings asset, the UI Builder, the render-graph switch in the first section. The
  general lesson is the split above: a declarative tree with names, a style sheet, and callbacks.

**Traps the author hit**
- A slider's own built-in label is hard to put above the slider without breaking its internal layout, so
  a separate label element is used.
- Labels have a default minimum width wider than the narrow panel, which pushed the checkboxes out of the
  panel where they were clipped and invisible. Fixed by removing the minimum width for all labels.
- Making a radio group lay out in two rows means styling the toolkit's internal child elements by their
  internal class names, and their default margins misaligned the captions.
- The documents do not always redraw while being edited; leaving and entering play mode fixes it.

**For us.** `crates/map-app` has no interface toolkit (README, top). Its one panel is the palette: a strip
220 logical pixels wide down the left, drawn from an SVG (`palette_svg.rs`), with the rows' positions as pure
arithmetic that the drawing and the click share (`palette.rs`, `choice_at`). A click on a row sets one
`Choice`, a kind or one of four tools (raise, lower, level, erase). That is already the one-way pattern, and
it is correct for us because every change goes through the session and shows in the title. The map takes the
space right of the strip (`screen.rs`, `map_area`), unlike the tutorial's panels floating over the view.
- *Could use later:* the "optional change" brush. We have a single choice. The nearest thing we have is a rule
  in the tiles crate: a painted tile keeps its mark if the new kind can carry one (`crates/tiles/README.md`,
  "Changing a map by hand"). A brush of "kind, and raise if wanted" would be the tutorial's model; nobody has
  asked for it.
- *When a toolkit comes:* keep the tutorial's split (layout as data, elements found by name, one-way
  callbacks into commands), and make every widget a caller of the same command the keys and MCP use
  (`AGENTS.md`, "MCP first"). Then the 5.1 problem (stale widgets) is solved by redrawing widgets from state,
  not by binding.

## [4.1 Better Dragging](https://catlikecoding.com/unity/hex-map/4-1-0/)

**What it changes.** The editor and the game interface go back to holding a cell value instead of a cell
index. The real change is *sticky* cells: while dragging, the cell already selected stays selected until the
pointer is clearly away from it, so drawing a river along a zigzag cell border no longer flips back and forth.

**Ideas worth keeping**
- **How a drag is followed (from the 4.1 page and its released `HexMapEditor`, read in the repository).**
  Every frame with the left button held, the editor finds the cell under the pointer. If there is one, and a
  cell from the previous frame exists and differs, it checks the six neighbours of the previous cell. If one
  of them is the current cell, the move is a *drag* and the direction found is the *drag direction*;
  otherwise it is not a drag. Then the brush is applied around the current cell and the current cell becomes
  the previous one.
- **The drag direction draws the river and the road.** When a drag was found, each cell the brush edits
  looks up its neighbour in the opposite direction, and that neighbour gets an outgoing river (or a road)
  towards the drag direction. So a river is drawn one cell edge per crossed border, in the direction of the
  hand.
- **Skipped cells are not filled in.** If the pointer jumps two or more cells between two frames, the
  current cell is not a neighbour of the previous one, so no drag is found and no river or road segment is
  made for that frame; the painting brush lands only on the cells where frames happened to fall. The stroke
  carries on from the new cell. Neither the page nor the released code interpolates between frames.
- **Over the edge and over the panels the stroke is cut.** If the pointer's ray hits no map, the previous
  cell is cleared, so the next cell entered starts a fresh stroke. If the pointer is over the interface, or
  the button is up, the editor clears the previous cell and the hover highlight at the end of the frame.
  A stroke never joins two pieces across a gap.
- **Stickiness is hysteresis.** When the cell is looked up during a drag, the previous cell is passed in. If
  the pointer's horizontal distance from that cell's centre is below a *sticky radius*, the previous cell is
  returned without looking up the real cell. The radius is the cell's outer (corner) radius times 1.25. As a
  formula: keep the previous cell while `dx² + dz² < (1.25 · outer radius)²`.
- **Why 1.25 is safe (my derivation, not on the page).** A neighbour's centre is √3 ≈ 1.73 outer radii away,
  and the nearest point of any cell two steps away is exactly 2 outer radii away. So with any factor under 2,
  leaving the sticky circle by a small move always lands in a neighbour, and the drag direction is still
  found. Between 1 and 2, the factor only sets how far past a border the hand must go.
- Hover (button up) is not sticky: there is no previous cell then, so the highlight follows the real cell.

**Traps the author hit**
- Selection that changes the moment the pointer crosses a border makes rivers drawn near a zigzag border
  suddenly reverse or jump. A pointer is noisy, and a border between hexes is never straight.

**For us.** Our stroke is the better half and the worse half at once.
- *We already fill gaps, which the tutorial does not.* `crates/map-app/src/stroke.rs` walks the straight
  line between two pointer reports in steps of half a hex radius, so every tile the line passes is visited,
  and its test holds that each place is a neighbour of the one before. `session.rs` (`drag_to`, `touch`)
  visits a place once per stroke and makes the whole stroke one undo step (README, "Controls").
- *We could use stickiness now.* Our walk takes every tile the line touches, so a hand-drawn line near a row
  border picks up tiles on both sides. For the Line kinds (ditch, stream, canal, dike, willows), whose chains
  the generator joins, that makes a thick or ragged chain. A sticky radius applied to each walked sample would
  give a one-tile chain: keep the current place until a sample is more than 1.25 radii from its centre.
  Because our samples are half a radius apart, a sample that leaves the circle is at most 1.75 radii out,
  still in a neighbour, so the chain stays connected. Whether area painting should be sticky too is the open
  question in `docs/map-creation-plan.md` ("whether a drag should fill an area or only the tiles it passes"),
  and is a thing to try on the bench, not decide here.
- *A gap the tutorial avoids and we do not:* a stroke is not cut over the palette. `app.rs` line 479 to 483
  turns every pointer move of a stroke into ground metres with `metres_at` and never asks `region_at`; the ray
  of a pixel left of the map area is still a valid ray (`camera.rs`, `ray`), so a Shift-drag that strays onto
  the palette keeps painting ground out of sight to the left of the map area. The hover spot does check the
  region (`app.rs` line 627). Read in the code, not run. The fix is one check: no ground point over the
  palette, and the next point on the map starts a new segment instead of being joined to the last one.
- *Direction:* we need none today. Our lines are tile kinds, not cell edges, and the generator decides which
  way water flows (every line runs to the sea, `docs/map-creation-plan.md`, step 4). The order of a stroke is
  known (`places_along` is first to last) if a drawn direction is ever wanted.
- At the map's edge we do not cut either: off the map the ray lands on the paper (README, "Known gaps"), and
  `tool.rs` refuses a kind on a place that is not a spot, so the note in the title says why.
- *Missing by our own rule:* a stroke is reachable only by Shift-drag. The `paint` tool of the control surface
  takes one place per call (`control/commands/paint.rs`), and `app/world.rs` makes each call its own press and
  release, so its own undo step. A `stroke` command (a list of points or two ends, walked by `places_along`,
  one undo step) would let an agent make and test what the hand makes, stickiness included.

## [5.0 New Input System](https://catlikecoding.com/unity/hex-map/5-0-0/)

**What it changes.** Direct questions to the mouse and keyboard ("is button 0 down", "was U pressed") are
replaced by *named actions* defined in an input-action asset: Move, Rotate, Zoom for the camera; Interact,
Position, CreateUnit, DestroyUnit for the editor; Interact, Command, Position for the game. Code looks each
action up once by name and then reads it.

**Ideas worth keeping**
- **An action map.** Actions are named and grouped; each has a type (a button, a value) and a value shape
  (a float axis, a 2D vector, a delta); bindings to keys, buttons and the pointer live in data beside it. Code
  asks three kinds of question: what is the value now (move, position, zoom), is it held (painting), and was it
  triggered this frame (create unit, select).
- **Composites.** A one-dimensional axis can be bound to a negative and a positive key (Q and E, also `,` and
  `.`) so the rotate code reads one number. A binding with one modifier (Shift + U) is its own action.
- **Scroll is two-dimensional.** Zoom reads a 2D delta and keeps its vertical part, because trackpads and some
  mice scroll sideways.
- Unity-only: active-input-handling settings, the UI input module, the package. The general lesson: the
  editor's logic should ask for *what the person means*, and a table says which hardware means it.

**Traps the author hit**
- The default "player" group of actions is not enabled at start (the interface's group is), so the camera did
  not move until the group was enabled by hand.
- The predefined Interact action carried an interaction (a press-and-hold rule) that does not work for a held
  drag; it had to be bound plainly to the left button.
- Shift + U triggers both the modified action and plain U. Checking the destroy action first and returning
  avoids the double; the input system's option to let the modified binding consume the key was not used.
- The editor of the action asset sometimes starts throwing errors after edits until the program restarts.

**For us.** We have the decision layer and not the table.
- Already: `gesture.rs` decides what a press is from the button and the keys held *at the press* (stroke,
  pick, click-or-turn, grab), pure and tested, with a 4-pixel slop before a click turns into a turn. A wheel
  line-delta and a trackpad pixel-delta are told apart (README, "Controls"), which covers the 2D-scroll point.
  `shortcut.rs` matches Cmd+Z and Shift+Cmd+Z as separate cases, and the single-letter keys in `app.rs`
  (lines 334 to 370) each require Cmd not held, so the Shift+U double cannot happen with today's keys.
  `control/keys.rs` makes each key call the same state change as the `world` tool: the action-is-a-command
  idea, as `AGENTS.md` asks.
- *Could use now, cheaply:* the bindings are a chain of `if` tests in `app.rs`, so there is no one list of
  which key does what, and nothing finds a clash. A table from key to command (the commands already exist)
  would be one place to read, print as help, and test for clashes. It would replace the chain, not sit beside
  it.

## [5.1 New Map Menu](https://catlikecoding.com/unity/hex-map/5-1-0/)

**What it changes.** The New Map dialog moves to the new interface system: a full-window dark overlay with a
small centred panel holding a title, two toggles (generate, wrapping), three size buttons (20x15, 40x30,
80x60) and Cancel. The side panels' style sheet becomes a shared style sheet for all interface documents.

**Ideas worth keeping**
- **A modal dialog is an overlay that eats the pointer.** A semi-transparent black element fills the whole
  window and centres the panel. Because it covers everything, the editor's "pointer over interface" test is
  true everywhere, so the map cannot be painted behind the dialog; the camera is locked while it is open, and
  the dialog is drawn above the side panels by a sort order.
- **Presets instead of free numbers.** Three size buttons mean there is no size to validate.
- **The dialog is built anew each time it opens.** Its tree exists only while the dialog is active, so the
  callbacks are attached in the open method every time; the author finds that cheap for a rarely opened
  dialog.
- **Push state into the widgets on open.** Since the tree is fresh, the toggles showed their defaults, not the
  settings, until the open method first writes the current settings into the toggles and only then listens.

**Traps the author hit**
- The toggles reset on every open and did not match the stored settings: the stale-widget problem of one-way
  listening, fixed by writing state into the widgets at open.
- Renaming the style sheet broke the document's reference to it.
- Attaching callbacks on every open is only right because the tree is rebuilt; with a tree that persists it
  would attach the same callback again each time (my reading, not stated on the page).

**For us.** There is no new-start dialog or command: the map app's README ("Known gaps") says so, and the
plan lists "New start: a size and a seed" (`docs/map-creation-plan.md`, "What placing is"). The start is chosen
with `--start`, `--blank`, `--seed` on the command line.
- *Could use now:* by our rule the dialog comes second. First a command `new` (size and seed, or blank with a
  kind) on the control surface, then a key, then perhaps a dialog. `Start::new` already refuses an impossible
  size in plain words (`crates/tiles/README.md`, "Start maps"); presets such as 20x16, 30x26 and 44x36 (the
  sizes the plan measures) would make most refusals impossible, as the tutorial's buttons do.
- *Later:* when there is a dialog, the overlay-eats-the-pointer rule and "write the state into the widgets on
  every open" carry over to any toolkit.

## [5.2 Save and Load Menu](https://catlikecoding.com/unity/hex-map/5-2-0/)

**What it changes.** The save/load dialog moves to the new system. One dialog serves both modes: its title
and its action button say Save or Load. It has a list of saved maps, a name field with placeholder text, and
Action, Delete and Cancel buttons. The old per-item prefab list is replaced by a virtual list.

**Ideas worth keeping**
- **One dialog, two modes.** A flag set at open picks the title, the button's caption and what the action does.
- **The list is the folder.** On open, the dialog reads every `*.map` file in the save folder, strips the
  folder and extension, sorts the names, and shows them. Picking a name fills the name field; the field is
  what the action uses. Delete removes the file, empties the field and rereads the folder.
- **A virtual list.** Every row has the same fixed height; the list makes only as many row elements as fit and
  reuses them, filling each from the name at its index when it scrolls into view. A maximum height (ten rows
  here) makes it scroll beyond that.
- **What it validates, read in the released code.** Only an empty name: then nothing happens. A load of a file
  that is not there, or of a newer format version, writes a line to the log. That is all.

**Traps the author hit**
- The selection event hands over a sequence of indices (lists may allow several), so the code reads the single
  selected index instead. The page shows two versions of that line (one through the index, one through the
  selected item); the released code uses the index.
- The old interface package cannot be removed, since the render pipeline depends on it.

**Traps the page does not mention (my reading of the released code, not run)**
- Save overwrites an existing map without asking, and Delete asks nothing either.
- The name is joined to the folder as typed, so a name with path separators can write outside the folder.
- The action closes the dialog even when a load failed, and the reason is only in the log.
- Rereading the folder after a delete replaces the list's items; if that clears the selection, the handler
  indexes the names with "no selection". Whether the toolkit fires the event then was not checked.

**For us.** `map_file.rs` loads the `--file` path if it exists, refuses a file that does not read (rather
than painting on the start map and saving over the person's file, README "Decisions"), and Cmd+S writes the
map's text to that same path. There is no save-as, no open and no list (README, "Known gaps"); refusals show
only in the title.
- *Could use now:* a list of maps from one folder, and save/open by name, as commands first (MCP and the
  command line), then keys. Our notes in the title already beat the tutorial's log lines.
- *Do better than the tutorial:* ask before overwriting a different file, refuse names with separators, and
  write atomically. `map_file::save` is `std::fs::write` straight onto the file (`map_file.rs` line 34 to 36),
  so a crash mid-write leaves a cut-off map. Writing a sibling file and renaming it over is the usual cure.
- *Later:* the palette is 700 logical pixels tall and a short window cuts its last rows (README, "Known
  gaps"). The virtual list with a maximum height and a scroll is the answer when the kinds outgrow it.
- *Versions:* the tutorial writes a format number at the head of each binary map and refuses newer ones. Our
  text form has no version line (`crates/tiles/README.md`, "The text form"), while the share code carries
  two. Not a gap yet: the text form reads back as itself and the project keeps no compatibility layer.

## [5.3 Storing the Found Path](https://catlikecoding.com/unity/hex-map/5-3-0/)

**What it changes.** Two small things in pathfinding for units. A new search starts only when the cell under
the pointer becomes a different valid destination, not every frame. And the found path is copied into its own
list the moment it is found, instead of being read back later from the search's working data.

**Ideas worth keeping**
- **Recompute on change, not on every frame.** Looking up the cell under the pointer returns "changed" only
  when it differs from the current one. A still pointer costs nothing. This holds only while the map cannot
  change without the person's input, which the author states.
- **Copy the result out of the scratch.** The search keeps per-cell working data (distance, the cell it was
  reached from, a phase number). The path used to live only as those back-links, so any other search
  (visibility searches run while units move) could overwrite the path before the unit used it. Now, when the
  search succeeds, the path is walked back from the goal once, written into a list, reversed into start-to-goal
  order, and the labels and highlights are set in the same walk. "Is there a path" becomes "is there a list".
  Handing the path to a unit gives a copy taken from a pool of lists; clearing walks the stored list to remove
  labels and highlights, then returns the list to the pool.
- **Then the scratch is free.** The visibility search no longer has to carry the old back-links forward, and
  several searches could later run at once.
- The turn shown on a path cell is `(distance - 1) / speed`, rounded down.

**Traps the author hit**
- A result kept as references into shared working data is corrupted by the next search that uses that data.
- Garbage: looping over a list directly is fine in modern C#; turning numbers into label text allocates, and
  is accepted for now.

**For us.** The app has no pathfinding. The principle is already ours in another form: `TileMap::painted`
and its siblings return a new map and leave the old one untouched (`crates/tiles/README.md`, "Changing a map
by hand"), the stroke keeps the map from before it began (`session.rs`), and the history stores whole maps,
not inverse changes (`history.rs`, README "Decisions"). Nothing reads a result out of a buffer someone else
reuses.
- *Later:* step 6 of the plan, "stand and listen", picks a spot and builds the scene from what is in earshot.
  Rebuild it only when the spot changes (the tutorial's first idea), and hand the engine a finished copy of
  the scene, not a view into the app's working data (its second).
- *Now, small:* the README notes that a `probe` lays the piece out again on every call, with no cache. Keying
  the laid-out piece by (map revision, piece) is the same "work only when the input changed" rule.

## Top picks from these pages

- **Sticky selection for strokes (4.1).** A 1.25-radius hysteresis on our walked samples gives one-tile
  chains for line kinds, and stays connected because our samples are half a radius apart.
- **Cut a stroke where the pointer leaves the map area (4.1).** Ours paints out of sight over the palette
  (`app.rs` line 479 to 483); one region check fixes it.
- **A stroke command on the control surface (our rule, sharpened by 4.1).** `paint` takes one place per call,
  so an agent cannot make what Shift-drag makes: one gesture, many tiles, one undo step.
- **New, open and save-as as commands first, with presets and plain refusals (5.1, 5.2).** The README lists
  them as missing; the tutorial shows the minimum and, by what it lacks, what to add: overwrite question,
  name check, atomic write.
- **A key-to-command table instead of the `if` chain (5.0).** One place lists every binding, can be printed as
  help, and can be tested for clashes.
- **Write state into widgets whenever a panel is shown (4.0, 5.1).** One-way listening is right only if the
  panel is redrawn from state, because our state also changes by undo and MCP.
