# Atrium app

A Compose Multiplatform app for macOS desktop and iOS. It runs the Atrium engine
**in its own process**: Kotlin calls Rust through bindings that
[OxiKT](https://github.com/UbiqueInnovation/oxikt) generates from `crates/session`. No server is
involved and no WebSocket is used.

It has two faces that share one running engine.

**The player** has three tabs: **Home**, **Scenes** and **Settings**. The Settings tab has its own pages: **Now
playing** (Play on, the listening setup, the volume), **Room setup**, **Appearance** and **Tools**. In a window
720 dp wide or more they are a sidebar beside the page open. In the narrow player window the two choices come
first and a list opens the other three, each with a way back.

- **Home** is the scene now playing. The ink shows it as ink in water: each sound is a spring at
  the edge where it lies, releasing ink in its scene color, and you are the rings at the centre.
  Louder sounds release more ink and push harder. A moving sound drags the water and stirs
  eddies; a still one flows laminar. **Zen 2** pairs a slower veil
  with a sharper layer. Ink drifts around and past the listener and fades throughout the canvas.
  Moving sources carry their momentum between telemetry updates. Fields with a bearing flow
  in from that side, and all-direction winds drift in broad currents from the edges.
  A directional object uses a narrower plume according to its built directivity.
  **Zen 3** turns the same flow into side-lit smoke. It follows the appearance and the ink
  setting exactly as Zen 2 does: each sound's color on paper or on near-black, or one tone.
  The source's short-time level controls density in both. Low frequencies drive the slow,
  broad layer and high frequencies bring out finer detail. The layers share the midrange.
  When a source falls silent or is muted, it stops releasing ink and the remaining ink fades.
  A sound with layers of its own (a recipe's chords, colour, pings and swoosh; a wind's bands)
  releases each layer as ink of its own, in the layer's colour and as dense as that layer is
  heard, so a ping flashes and a swoosh swells. A layer placed apart rises from its own place;
  the others rise from their sound's and mix there. A layer's share of the sound's power is
  p = (layer RMS ÷ sound RMS)², from the engine's measurement, and it is drawn at half its
  distance in dB from the whole: the sound's level + 5·log10 p through the sound's own formula, so
  a layer 30 dB under its sound is drawn 15 dB under. A sound whose one layer holds all of it
  looks as it did as one plume, and a muted or silent layer releases nothing. A layer placed apart
  releases its own ink in full; the layers rising from their sound's place share its ink by
  amplitude (√p over the sum of theirs), so together they release what the sound did. Those take
  turns at its inlets, so a wind drawn layer by layer costs the water what the wind did. Without a
  colour of its own, each layer of a sound is the sound's colour turned to a hue of its own (the
  engine decides it), so the four layers of a recipe are four hues a quarter turn apart.
  **3D Map** shows the sounds around the listener: each as a pin with a halo as strong as it is
  heard; a sound with layers has a halo for each layer at its pin, and a small pin, joined to its
  own, for each layer placed apart. It frames the farthest pin with a third of its distance and a
  metre to spare, at least 3 m, so a room-sized scene fills it. Prev, Play and Next move through
  the scenes. While a scene plays, the listening volume sits under them with the peak (yours, so not
  saved in the scene and not undone), since the scene's levels are calibrated dB SPL and only how loud
  you listen is yours to turn.
- **Scenes** lists every scene in `scenes/` by name and its sounds. A mini player sits above the tabs.
- **Settings → Now playing** (the top of the narrow Settings tab) has a line saying what plays ("5.1 surround ·
  Automatic", or "Stereo (cast) · DBAP" when the sound goes to a receiver that takes a pair), two dropdown cards,
  **Play on** and **Listening setup** (see **Listening setups** below), the setup in use's **Calibration**
  (Off, Laptop speakers, Headphones and the full-scale slider, kept with that setup and sent to the playing
  scene without building it again), and while a scene plays the volume and the loudest peak. The cards and the
  calibration are there with nothing playing, too.
- **Room setup** is the listening setups (below). **Appearance** has the theme (System, Light or Dark) and the
  scene ink (Color or Monochrome). **Tools** has **Open editor ↗** and, where the platform has a control
  channel, **Agent control** with "Listening on 127.0.0.1:port" while it is on. Head tracking and calibration
  belong to a listening setup and are chosen in its editor (the calibration of the setup in use also on Now
  playing, where it was before the redesign and where it is looked for): head tracking is for headphones (the listener
  turns with your head, so the place stays where it is). On macOS it offers Sony headphones (WH/WF-1000XM5
  or XM6, started by the app), AirPods and any tracker that sends OpenTrack UDP to port 4242. The setup in use brings its
  tracker with it, and the editor says whether head movement is arriving. The 3D map draws where you face as
  a wedge at the centre that turns with your head, with a line along its bottom edge giving the status and
  the compass bearing you face; on a headphone output that line also says when head tracking is off.
  While head movement arrives, **Centre head** (under the volume on Now Playing, and beside "Facing …" on
  Settings → Now playing) makes the way you face now straight ahead: a tracker counts from wherever it
  started, so a head turned when the headphones woke heard the room turned until then.
  The calibration says how loud the output plays full scale with the computer's volume at its top
  (Laptop speakers 80 dB SPL, Headphones 100, or a slider from 60 to 120): the scene's levels are
  calibrated dB SPL, so without it a laptop plays a quiet scene unheard. `run.md` has the headphone setup
  the Sony bridge needs.

The player is light or dark as chosen; Auto follows the system. Appearance and ink are remembered
between launches: in Java preferences (`atrium/app`) on desktop, in `NSUserDefaults` on iOS. The ink is one transparent layer with
the same paint in both. Only the surface, text, controls and listener rings change. Monochrome
draws every plume in the opposite of the surface, black on white or white on black. It gets its
depth from tone instead of hue.

**The editor** is opened from Tools, with or without a scene playing. Without one it lists the
scenes to open; Open… (⌘O) in its top bar switches to another scene at any time, and asks first
when the one open has changes that are not saved. Under the list, **New scene** asks only the
kind and starts an empty one: **Nature** starts in the meadow, **Listening session** in the dry
space, where nothing reflects or rings; the place is chosen afterwards in the World panel. It
counts as saved until something in it changes, and Save asks for its name. It is in the player's paper style,
and on desktop the window widens for it. It has three panels; in a narrow window they are tabs.

The editor works like other editors. The layers and library on the left, the inspector on the
right and the tracks underneath can each be resized by dragging their border and hidden with
the toggles at the top right; Tab hides or shows them all, leaving the map. The layout is kept
between launches. Lists scroll with a thin bar, have every other row shaded, light up under the
pointer, and mark the selected row with a bar on its left. These come from `Chrome.kt`, so a new
panel or list gets them by using it.

- **Layers** are the sounds of the scene in their folders, like a picture editor's layer list.
  A folder is a sound's group, read as a path: `group: Weather/Rain` puts the sound in Rain
  inside Weather (spaces round a name and empty pieces are dropped); a sound with no group is
  under Other. A folder stands where the first sound under it stands in the scene. The ear in
  front of a layer silences it and brings it back, like the eye in a picture editor; a folder's
  ear does it for everything under it, subfolders too. The line shows how strongly each layer
  reaches you. The triangle folds a folder, and a folded one says how many sounds it holds;
  which are folded is kept per scene until the app closes. A sound with layers of its own (a
  wind's bands, rain's hiss and drops) unfolds to them with its triangle, each with its own
  level and an ear that mutes it, as M does in the inspector, and its colour in front of its
  name; a small mark after the name, a dot joined to a ring, says the layer has a place of its
  own. A click on a layer selects it alone (Shift or ⌘ make no difference: a layer is placed and
  coloured by itself, as the listener is moved by itself), and a click on its sound selects the
  sound. Layers are not dragged between folders: they go where their sound goes. A click on a folder's name selects
  every sound under it (with Shift or ⌘, adds them), so dragging one of them on the map moves
  the folder; a click on a sound selects it alone. Drag a sound's row onto a folder, or onto any
  row in it, to put it there (with others selected, they go too); drag a folder's heading onto
  another to move it inside, with everything it holds, or onto Other or the strip that appears
  under the tree to make it a top folder. A folder cannot go into itself. A double click on a
  folder's name renames it for every sound under it: a name a folder beside it has puts them
  together, an empty name lets go of the folder (what it held goes up a level), and a name with
  "/" is refused. Each of these is one step to undo. The bar underneath has the actions: the
  folder makes a new folder (inside the folder last clicked, while its sounds are what is
  selected, else at the top), plus opens the library, and the bin deletes the selected layer.
- **Library** lists the presets in `sources/` in the folders they lie in there: Creatures,
  Weather, Water, Fire, Music and Tones on top, a sub-folder (Creatures › Birds, Tones ›
  Solfeggio) inside its folder. Each folder shows how many presets it holds, starts folded, and
  opens or folds with a press; which are open is kept between launches. Within a folder names
  go by number where they start with one, so 111 Hz comes before 1111 Hz. The search on top
  filters as you type, on name, Hz, group, folder or the words of a preset's note, and opens
  the folders holding a match without changing which stay open once it is cleared; Escape or
  Clear empties it. Preview plays a preset just ahead of you until you press it again, showing
  its note; the sound starts about half a second after the press. Add puts it in the scene
  there, as a new layer, or drag its name onto the map. The top folders' order (what lives
  before what is made) is the one thing written into `PresetTree.kt` rather than read from disk;
  a folder it does not name follows them alphabetically.
- **Save** is in the bar at the top, next to the scene's name and file; a dot after the name
  means there are changes that are not saved. ⌘S saves and ⇧⌘S saves under a new name. A scene
  from the repository is written by hand and keeps its comments, so its first save asks for a
  name and writes a copy beside it. That copy is the editor's own, and later saves replace it.
  Mutes, volume, output and head tracking are yours and are not saved with the scene.
- **The command palette** is ⌘K (Ctrl+K off macOS) in a scene's editor: a search field with the keys
  and under it every action of the editor by name with its shortcut written beside it (Save ⌘S,
  Save as… ⇧⌘S, Open… ⌘O, Undo ⌘Z, Redo ⇧⌘Z, Duplicate ⌘D, Play/Pause Space, Show/hide panels
  Tab; then the three panel toggles, the bottom panel's four tabs, Hear the whole scene and Back to
  player, which have no key). Typing filters: each word typed must start a word of the label ("sav
  as" finds Save as…, "red" finds Redo), and when one does not, the letters typed in order anywhere
  in the label still match ("svs"); case does not matter, and what is left keeps the list's fixed
  order. Up and Down move the highlight (round at both ends), Enter or a click runs the highlighted
  row and closes, Escape or a click outside closes and gives the keys back to the editor. An action
  that cannot run now is drawn faint with its reason under it, the one the app already gives
  (Undo and Redo ask the engine; Duplicate says "Select a sound first"), and Enter on it does
  nothing. While it is open the editor's own keys are off (Space and Tab type into the field, ⌘S
  saves nothing), and the S that hears a selection alone is too. **One list**: `EditorActions.kt`
  (`editorActions`) is the list of actions with each one's label, shortcuts, `enabled` and `reason`
  and what it runs; the key handler in `Editor.kt` finds the action a key means through that list
  (`actionForKey`) and names no key itself but the S of hearing alone, so a shortcut and its row
  cannot disagree (`EditorActionsTest`, and `CommandPaletteTest` reads `Editor.kt` to hold it).
  The filter, the highlight and the order are pure and tested without a window. The palette is
  `CommandPalette.kt`.
- **The bottom panel** under the map has the timeline, the meters and the zoom on top, then the
  ruler, then four tabs: **Tracks** and **Analysis** on the ruler's time axis, the **Lab**
  on its own playhead, and the **Mixer**, which has no time axis and so no ruler. The tab chosen is
  kept between launches.
- **Tracks** are the engine's 16 voices, as in a multitrack editor. Each shows the
  sound in it, or Empty, and the last minutes as clips: where it sounded, which take, and how
  loud the take itself was. A sound that rests leaves gaps; one that loops is one long clip; a
  muted one is faint. Right of the "now" line are the takes the plan has already decided, drawn
  open. A sound with layers (a tone's lines, a binaural beat's two ears, a wind's bands, rain's
  hiss and drops) has a sub-lane under its track for each, with its name and its own level; the
  triangle in the track's header folds them away. Above the voices, in a nature scene, wind,
  rain, storm and daylight are lanes, the past and what the weather story will do next. Click a
  track to select its sound. It zooms to 30 s, 2 min or 10 min.
- **Analysis** is what the output sounded like, measured as it played by the same analyser as
  `analyse` (`crates/analysis`), so a live number and a report's agree: a column every 50 ms.
  The header gives LAeq, L90, L10, width and onsets a minute over the span shown. Under it the
  spectrum on a fixed dB SPL scale in the offline picture's colours (scale on the right), the
  A-weighted FAST level with L90 dashed, onsets, width (0 one source, 1 diffuse) and the ear
  (right minus left). Right of now stays empty: only what has sounded can be measured. Hover
  for the time and the values under the pointer. It keeps ten minutes, is read whichever tab
  shows, and starts again on a seek.
- **Mixer** has one vertical strip for each sound of the scene, side by side in the Layers panel's
  order (its folders in turn, and in each its sounds; scroll along when they do not fit, up and down
  when the panel is short). A strip is what SoundCraft's mix window has for a track (idea 11 of
  `docs/ui-lessons-from-craft.md`), without inserts, sends or outputs. From the top: a band in the
  sound's colour; its name (cut short with a tooltip when long) and its kind, **Point** or **Ambient**
  (a field: the BED and OBJECT of other mixers, in Atrium's words); a **mini map**, a disc with the
  listener in the middle facing up and the sound a dot where it lies (its direction from the listener,
  and its distance compressed: each doubling moves it the same step out, the rim being 64 m; rings at
  5 m and 20 m). An ambient sound draws its arc along the rim instead, centred on the side its place
  lies on, the whole rim when it comes from all round. The disc turns with the listener's facing, so a
  head turn swings the dot the other way (the editor's map keeps north up and turns the listener);
  then a **meter** and a **fader** side by side, the values as text under them, and **Mute** and **Solo**.
  The selected strip is shaded and barred like a selected row; a click on a strip selects its sound,
  with Shift or ⌘ adding, the same selection as the map and the Layers panel.
  - **The meter** shows how loudly the sound reaches the listener now, in dB SPL, **from 0 dB (the
    threshold of hearing) to 100 dB**. The scale is SoundCraft's `meter_pos`, with its shares of the
    bar and Atrium's breakpoints: the bottom 10 % holds 0 to 30 dB, the next 20 % holds 30 to 50 dB,
    and the top 70 % holds 50 to 100 dB, so a bird at 50 to 70 dB, where a nature scene lives, has
    room. **Zones** are tokens: calm (green) below **70 dB**, loud (amber) from 70, too loud (red)
    from **85 dB**; the lit part is the zone's colour and the unlit part the same colour at 20 %.
    **Marks** at 100, 85, 70, 60, 50, 40 and 30 dB are ruled across the bar and numbered beside it; a
    mark closer than 9 pt to the one above is dropped, so a short bar rules fewer, and the two zone
    edges are marks so a change of colour always has its number. A line holds the peak. Instant attack,
    release of 20 dB a second and a peak held for 2 s are **computed by the engine**, not here
    (`crates/session/README.md`, "Each sound's meter"): the strip draws telemetry's `level_db` and
    `peak_held_db` and so the command line and the agents read the same meter. It is a measure of the
    scene and not of the output: **the master volume does not enter it**, so a run with the volume at 0
    (`ATRIUM_SILENT`) shows what each sound would deliver. It reads 0 for a sound that is silenced,
    resting between takes, or paused. Under it the strip says it in words ("Heard 52") and a screen
    reader gets "Frogs reaches you at 52 dB SPL", with ", loud" or ", too loud" where it is, so colour is
    never the only signal.
  - **The fader** sets the sound's own level, dB SPL at 1 m (everywhere, for an ambient sound), from 20 to
    100 dB as the inspector's Level slider does, evenly spaced, with the same `Session.level`, so a drag
    is **one undo step** ("Sound level · Frogs") through the same gesture the inspector's slider uses.
    Only a press that moves sets anything. The cap stays under the pointer: each level is measured from
    where the press began (`FaderDrag`), not added up from the pointer's steps; added up, each step
    rounded to 0.05 dB on its own made a slow drag lag or run ahead, and the touch slop was lost, which
    is what "the handle doesn't feel attached" was (Pascal, 2026-11-30). An arrow key moves it half a dB, ten times that with Shift;
    ⌘ or Ctrl while dragging moves it a tenth as far; the value is written under it ("At 1 m 65.0"). A
    Alt or Option click does *not* reset it: the engine does not know the level a preset came with
    (`SourceDescription.spl` is the scene's), so there is nothing to reset to.
  - **Mute** is `sound.mute`, the engine's, and shows on the Layers panel's ear and the map. **Solo**
    is hearing alone as holding S does it (`Session.hearAlone`): the other sounds are muted through the
    engine and given back, as they were, when the solos are taken off; several solos join. Letting go of S
    ends every solo, strips' included. Both are disabled, with the engine's reason as tooltip and state
    description, when `engine.check` refuses `sound.mute`.
  - Accessibility: each strip is a group (`strip`, id `mixer.strip.<id>`) named after the sound, with a
    click action that selects it; the fader is a slider "Level Frogs" with its value in dB SPL; "Mute
    Frogs" and "Solo Frogs" are buttons that say whether they are down; the meter ("Meter Frogs",
    `mixer.meter.<id>`) carries the sentence above as its state. "Mute Frogs" is also the name of the
    Layers panel's ear (a switch), so name the id or the role to `ui.click` one of them.
- **Lab** tunes the soft wind against a real recording (`docs/generator-lab-plan.md`, stage 1).
  **Open recording…** draws the recording; drag its two markers round a gust with some lead-in
  and tail. Under it is a seeded five-minute run of the wind, with a tick where each of its
  gusts, swells and lulls begins; drag the run's passage onto one (it snaps), name the passage
  and **Mark passage**. **Reference**, **Previous** (the wind as it was) and **Working** (with
  this round's changes) play in step, one heard at a time, switched with a 10 ms fade; the bar
  says which is heard. **Play/Pause**, **Loop** and **Replay gust** have their own playhead, apart
  from the ruler; while the Lab plays, every other sound is muted. **Match levels** measures each
  alone at the output for 10 s of sound and trims the two winds to the recording; with **Hold
  level match** on, an edit keeps the trims and marks them "rematch needed". Under them, scrolling:
  the working wind's five layers (low, body, mid, presence, air), each with a level where 0 dB is
  the wind as it was, solo and mute, and **Undo mix**; **Behaviour**, closed at first, with gust
  brightness and **Run freely**; notes pinned to the moment heard, the verdict, and **Save
  session** (`lab/soft-wind/session.json`), which **Reopen last session** brings back. With the
  Lab focused, space plays and pauses it and R, P and W switch.
- **The timeline** is the top of the bottom panel: three hours of the scene with its weather drawn
  in. Press or drag anywhere on it to move the whole scene there: every sound and the weather are
  as they would be at that moment, a take under way starts partway, and it plays on from there.
  Dragging the ruler above the tracks scrubs more finely. 1×, 10× and 60× run the weather faster
  while the sounds keep their own pace. **Pause** in the top bar, or the space bar, stops the
  scene's clock: sounds, plan and weather hold where they are.
- **Air** is under Weather: the temperature and humidity, which decide how fast sound travels
  and how much treble the air takes from a distant sound. A point also has a **Size**, from a
  point to all around, drawn as a soft disc on the map.
- **Channel meters** sit on the timeline's line, before the zoom: one per output channel, named as the room
  names its loudspeakers, bold when a channel clips.
- **Listen** is in the inspector when nothing is selected. *Hear only* plays one part of the
  scene alone: the direct sound, the reflections, the late reverb or the ambient sounds. *With*
  switches single effects off and on: air absorption, moving air, the ground, wall colour, and
  the near field (on headphones, the near ear's extra level for a sound inside about a metre; the
  engine's README, "A sound beside the ear"), and the headphone EQ (on headphones, the dummy
  head's own loudspeaker and ear canal taken out of what reaches the ears; off, they are heard as
  measured; the engine's README, "Two ear canals").
  *From* plays one loudspeaker or one ear alone. While anything is hidden the top bar says
  what is heard, and pressing that brings the whole scene back. It is yours, like a mute: not
  saved, not undone.
- **Wind from** is under the wind's band in Weather: the compass bearing the wind comes from. An
  arrow in the map's top-left corner points where it blows. It decides how fast far sounds waver
  in the moving air (the engine's README, "Moving air").
- **Weather** is in the inspector when nothing is selected: the story (Held, Drifting or Passing
  storm) and the band each condition keeps to, with where it is now. A selected sound's
  **Follows** says how it answers them, such as "Activity 100 % → 0 % as rain rises".
- **The map** shows every sound from above, north up, with you in the middle and rings at 5, 10
  and 20 m, over the scene's features drawn as a watercolour plan (see "Features on the map"). Sounds are black and white, and the selected one is in its own colour. A sound's
  circle is how far its level carries, so a louder sound is larger; a focused sound has a wedge
  as wide as its beam instead. A ring travels outward from every sound that is heard. A wind is
  drawn as bands arriving from the side its anchor lies on, and as rings all round when the
  anchor is at you. Click a sound to select it, drag it to move it, click the ground to select
  nothing. Shift or ⌘ with a click adds a sound to the selection or takes it out; dragging one
  of several moves them all as one step, and the arrow keys nudge them. Hold Alt while dragging
  and the sounds stay put while copies land where you let go. Hold **S** to hear only what is
  selected, for as long as the key is down. **Loudness**, bottom left, colours the ground by how
  loud the place is there: everything that is heard, or the one selected sound alone. Each band
  is 6 dB, a doubling of distance, and it shows direct sound only. A wind is grabbed near its anchor. An ambient sound from all round is drawn as whole rings
  round the listener; one from an arc as bands as wide as its arc, on the side its anchor lies
  on, and moving the anchor moves the arc, which is heard as well as drawn. The selected sound shows its
  distance and bearing on a dashed line, and a focused one has a handle at the end of its facing
  line: drag it to turn the sound. A layer placed apart from its sound is a smaller dot of its own
  at its sound's place plus its offset, joined to its sound by a thin line, with its name on the
  side away from its sound (and its height when it is not at its sound's). It is black and white
  like a sound, and in its own colour while it or its sound is selected; selecting one of a
  sound's layers draws the sound in its colour too, and a layer with no place has no dot, so
  selecting it rings its sound. Click a layer's dot to select it, drag it to move it alone (it
  keeps its height above or below its sound), nudge it with the arrow keys; drag its sound and
  it goes along, drawn from where the sound is as it moves. A layer straight above or below its
  sound, which a map from above cannot show apart, is drawn just above its sound's dot (below
  for one beneath it), so each can be seen and picked. Map labels are edged in the paper colour,
  so a line passing under one does not cross it out.
- **The inspector** shows the selected sound in a fixed order: its level, which can be set; its
  shape, first whether it is a **Point** or **Ambient** (heard everywhere at its level, with no
  distance or echo; any sound can be either, and switching starts it over), then for an ambient
  sound an **Arc** slider from a narrow arc to all round (a shore or a tree line is heard from
  one side; on headphones a new width is heard a moment after it is set), and for
  a point a width from a narrow beam to all round and how much is heard behind it, with Omni,
  Focused and Narrow as starting points and a drawing of the beam turned the way it faces; then its place, when it plays and whether it
  moves. **When** is All the time or Now and then; Now and then has a range with two handles for
  the shortest and longest rest. Anything with takes lists them, with the one sounding now lit
  and "Resting" between two, and each take's chance as steps from never to four times as often.
  The play button in front of a take plays that take once on its own, just ahead of you. A
  sound with several takes that comes and goes can hold on to one for a bout: a second range
  sets how many times running it is uttered before another is chosen. With nothing selected it shows the scene.

A scene can set `title:`. Without it, the player makes one from the file name.

**A scene's kind** decides what the editor shows of it. A nature scene has weather, daylight and
air; a listening session (`kind: listening`, for tones and binaural beats) runs no weather and
keeps standard air, and shows none of what only means something with them: no weather, air or
condition lanes, no weather on the timeline or weather speed, no wind on the map and no
Follows. The kind is at the top of the World panel, and switching it keeps the weather and the
air in the file, so switching back brings them back. What each kind shows is listed in one
place, `editor/SceneParts.kt`; a part not listed there is not shown, so a new part stays out of
listening sessions until a kind lists it.

**The place** is chosen in the World panel of either kind, under **Place**: Dry, then every
file in `environments/` by name (atrium, cathedral, meadow, riverside, small atrium), the current
one marked. The line under it says what it is: Dry "No room: direct sound only", an environment
its size and whether the sky is open ("60 × 60 × 30 m, open sky", "14 × 10 × 9 m, enclosed").
Choosing another builds the scene again there: the sound stops for a moment and comes back with
every sound, its settings and layer mixes, the weather and the clock where they were, and your
mutes, Listen choice, volume, output and head tracking. The tracks start again, since a sound may
play from another voice. The place is saved in the scene file (`environment:`, no line for Dry)
and undone like any edit.

**A sound's layers** are in the inspector under its level, as faders from −60 to +12 dB with
**S** (solo) and **M** (mute) each, each with its colour in front of its name. 0 dB is the layer
as its generator makes it, so a sound with every fader at 0 sounds as before. Under each fader,
for a sound whose layers can be told apart (a recipe, the winds, waves, rain, wisp, focus tone,
orange noise), **Place apart** gives the layer a place of its own, a metre east of its sound (or
north, west or south, the first where none of its layers stands), drawn on the map at once to be
dragged from there; a placed layer says where it is in a few words ("2.1 m W · 0.6 m up") and has
**Back to the sound**. A sound whose layers cannot be placed apart (rain v2, a
recording) says so in one line, and its Place apart is disabled with the engine's reason (hover
it); so is every Place apart while all 16 layer voices are in use. A layer selected on its own, in the layers list or on the
map, has an inspector of its own: its level, its place (where it is from its sound and how far
above or below it, with Place apart or Back to the sound) and its colour, the same ten swatches
as a sound's and **Its default colour**, which goes back to the colour the engine gives it (a
swatch shows as chosen only for a colour the layer has as its own, `SoundLayer.ownColor`, since a
default can equal a swatch: a sound's first layer is drawn in its sound's colour): its
sound's colour turned round the colour wheel by 360° · i / n for layer i of n, so each layer of a
sound has a hue of its own. Its
height is shown and not set, as a sound's is. Each of these is one step to undo (the engine names
it: "Layer place · pings", "Layer colour · pings"; a whole drag of a layer is one step) and is saved
with the scene. When the engine refuses a place (all 16 of the scene's layer voices are in use, or
the sound's layers cannot be told apart) the inspector says so in plain words and nothing changes.

## Listening setups

A scene says what is heard; how it is heard is yours, and the same for every scene. So the app keeps
**listening setups**, by name, and two choices apart from them. The engine owns the rules (which renderer can
draw which output mode, what a receiver carries, what makes a setup valid: `rendererRefusal`, `receiverCarries`,
`setupCheck`, `automaticRenderer`); the app words them and never decides them.

- **A setup** is the engine's `ListeningSetup`: a name, an **output mode** (Headphones, Stereo, 2.1, Quad, 5.1 or
  Scene's own), a **renderer** (Automatic by default), the **room** and **seat** (shared by every layout in it), a
  **placement** of the speakers for each layout that was placed by hand, a **calibration** and a **head tracker**. A
  first start has **Headphones** and **Desk** (a stereo pair in a 2.5 × 2 × 2.4 m room).
- **Play on** is where the sound goes: **This computer**, or a receiver found on the network (opening the card
  looks for them). It is chosen apart from the setup, and neither reaches into the other. A receiver that asks for
  a PIN and is not paired (an Apple TV, or a speaker whose flags ask, `pairsWithPin`) asks for it there, in a dialog
  (`pairReceiverStart`, `pairReceiverFinish`) that says where a speaker's PIN is (set in its own app), and is
  chosen once it is paired. A receiver that plays stereo only (an AirPlay music input), for a setup with more than two
  channels, asks first: "Denon plays stereo only. Cast Living room in stereo?" with **Cast in stereo** and **Cancel**.
  The setup is never changed: it is sent whole and the engine casts its front pair, which the line under the
  title says ("Stereo (cast) · DBAP"). Choosing a larger setup while such a receiver is chosen asks the same.
- **Choosing** while a scene plays sends `Command.OutputListen(setup, playOn)` off the UI thread (it builds the
  scene again, and on a receiver it pairs and opens a stream: seconds), the cards say "Switching…", and a
  refusal is written under them in the engine's words. With nothing playing, a choice is only kept, for the next scene.
  Afterwards the app tells the engine the setup's calibration again (a new scene has its own full scale) and the session
  follows the setup's head tracker.
- **Room setup** lists the setups: name, what it is ("Room speakers · 5.1 · In use"), **Edit**, and a ⋯ menu with
  **Rename**, **Duplicate** and **Delete**. Delete is not offered for the setup in use and the menu says why in words
  ("Desk is in use: choose another setup first."). **New setup** asks headphones or room speakers and a name, then opens
  the editor. Nothing is kept until Save.
- **The editor** has, in order: **← Back to setups** and the name; **Sound** (the output mode as cards, the renderer as chips
  with the ones that cannot draw this mode greyed and the engine's reason written under the chips, head tracking
  for headphones only, and **Calibration**, folded away); **Room** (width, depth, height, seat from the left wall,
  seat from the front wall) for speakers; **Speaker positions** (a floor plan with the speakers and the seat to
  drag, and a panel for the one pressed with **Bearing (°)**, **Distance (m)** and **Test speaker**). There are no
  layout tabs: the output mode chooses the layout, and moving a speaker writes that layout's placement alone.
  The footer is **Default setup** (this layout's speakers at the standard's places), **Discard changes** and
  **Save setup**, which is not offered until something changed. For the setup in use Save plays it at once.
- **Where it is kept.** The setups are one string in the settings store (`listening.setups`), the chosen one's name
  another (`listening.setup`), and the receiver's address and name (`listening.playon`, `listening.playon.name`). The
  text format is our own (`SetupCodec.kt`, header `atrium listening setups 1`) and not the engine's record, so that a
  newer engine with another field cannot make the saved ones unreadable. Text that is not ours gives the defaults, a
  block that makes no sense is left out and the others stay. The keys of the first version (`output.*`) are not read and
  are left in the preferences.
- **A scene starts on the chosen setup.** `Session.startEngine` hands the setup and the receiver to the engine's
  constructor (`Engine(scenePath, setup, playOn)`, `Engine.newScene(kind, setup, playOn)`), so the scene is built once.
  A test gives the session an `EngineMaker` to see what was asked for. A receiver that did not answer is played on this
  computer by the engine; `engine.receiverFailure()` says why, the app shows it and keeps the choice.

**Decisions that look wrong and are right.**

- *Save of the setup in use plays it first.* The setup that plays is sent to the engine before it is kept, and the
  engine's refusal (a speaker outside the room, on the seat) is shown in the editor and nothing is kept. Any other
  setup is judged in Kotlin only (`setupRefusal`: a name no other setup has, then the engine's own `setupCheck`), because
  asking the engine would rebuild a scene that is not on it.
- *The test sound waits for Save and for the setup in use.* A speaker moved and not saved cannot be heard where it is
  drawn, because the engine plays what it was given, and only the setup that plays has its speakers to play from. The
  button says which: "Choose this setup in Settings → Now playing to hear each speaker", "Save to hear the speakers where you put them".
- *Positions are per layout, the room is not.* Switching 5.1 to stereo and back finds each layout's speakers where they were
  put; a layout never placed stands at the standard's places and writes nothing until a speaker moves. Moving the room's walls
  or the seat holds every layout's speakers inside the room.
- *A room size on its way to a number does not move anything.* "" and "0" are typed on the way to 0.8; only a size in
  0.5 to 100 m takes the speakers in to the walls.
- *A name is the identity.* Save replaces the setup it was opened from, so renaming one does not leave the old name; two
  setups cannot share a name; the one in use is remembered by name and keeps being the one in use when it is renamed.
- *A renderer that cannot draw the mode stays in the list, greyed.* The reason is also written under the chips so a person
  without a pointer reads it; changing the mode to one that cannot draw the renderer falls back to Automatic.
- *Cast in stereo changes what is sent, not the setup.* The app does not make a stereo copy of a 5.1 setup: the engine narrows it.
- *The test sound runs on the UI thread, a switch does not.* The test is a queued command; choosing rebuilds the scene.

## How the app changes the engine

There is one way: `engine.execute(Command.X(…))`, or `engine.executeMerged(Command.X(…), gesture)`
for what a drag does, which answers with an `Outcome` (`changed`, the `step` it was kept in, the id
it `created`). The commands are the engine's (`crates/session/src/command.rs`); there is no per-edit
method over them in Kotlin. `Session` keeps what a panel does (`level`, `move`, `layer`, `place`,
`undo`…) and each action sends its command; the few private helpers in it (`edit`, `tell`,
`refresh`) are generic over any command and know none of them.

- **Sounds are named by their id** (`SourceDescription.id`), never by slot, which changes when a
  place is set or an edit undone. Telemetry, `planned` and the loudness map's `only` still speak
  in slots, and the UI maps them through the scene's description.
- **A drag is one undo step.** The controls say when a gesture begins and ends (`Gestures`): a
  press on a slider, a map drag from its start to its end, an arrow key from its first press to
  its release (the repeats while held join it). `Session` names every edit made meanwhile
  `<what>:<number>` (`level:frogs:7`, a number new at each press), so the engine joins them into
  one step and a second drag of the same slider is another. A click on a chip is outside any
  gesture and is a step of its own; what one action edits in several places (a folder moved,
  several sounds removed, duplicated or moved by a key press) is joined by a name of its own. The
  engine decides what joins, by the name alone, never by time.
- **Undo, the history and "unsaved" are the engine's.** The History panel and the top bar show
  `engine.history(Document.SCENE)` (the lab's mixer has its own, `Document.LAB`), steps named by the
  engine ("Sound level · Frogs"); `Session` reads them, and `engine.unsaved()`, after every edit.
  A new scene starts saved; a change undone to where it was is saved again.
- **Mutes are the engine's.** The engine keeps what the listener silenced, by sound id, through
  undo, a new place and a rebuilt sound, and says it in the scene's description
  (`SourceDescription.muted`). The ears, the map, the meters and the loudness map read it from there
  and the app keeps no mute of its own, so one made over the control channel (`sound.mute`) shows on
  the ear within a quarter second, when the app next takes over what the engine says
  (`Session.syncWithEngine`). An ear sends `Command.SoundMute` and reads the description again; a
  folder's ear mutes everything under it, or lets it all sound when all are muted. The one thing
  the app still remembers is **hearing alone** (hold S): the engine has one switch for a sound, so
  hearing a selection alone borrows it (the others are muted through the engine, and even a muted
  sound in the selection is let sound), and `Session` keeps which sounds were muted before it began
  so letting go gives them back. A mute made over the channel while S is held is overwritten when
  S is let go.
- **Controls ask the engine whether they can work.** `Session.can(command)` is `engine.check(command)`,
  kept until the scene's description, its steps or the engine change (an equal description is not a
  change), so a control may ask as it is drawn. A control that cannot work is drawn in the disabled
  colours (`textDisabled`) and says why: the engine's reason is the node's state description (what
  `ui.inspect` reports as `state.detail`, and what a screen reader reads) and, on the desktop, a
  tooltip when the pointer rests on it (`Hint`, `TooltipArea`). On iOS there is no tooltip and no
  long press yet: the reason is the state description only, which VoiceOver reads. The controls
  that ask: **Undo** and **Redo** (enabled they say the step: "Undo Sound level · Frogs"; disabled,
  "there is nothing to undo"), **Add** and **Preview** in the library and **Duplicate** in the layers
  bar ("all 16 voices are in use"), **Place apart** of each layer ("the scene's 16 placed layers are
  all in use", "the layers of Rain cannot be placed apart yet"), **All the time** and **Now and then**
  of a sound with no takes ("Pink noise has no takes, so it has no rests between them"), and the
  *never* ring of a take's chance when it is the last that can be chosen. The weather and the air
  are not drawn in a listening session at all (`SceneParts`), so they are never disabled there; the
  engine's check answers for them to an agent (`a listening session has no weather`). There is no
  rule for Save: saving a scene with nothing unsaved is allowed (to a new name, say), so it stays
  enabled.
- **Errors:** `EngineException.Refused` (a command that was wrong, nothing changed) and `Internal`
  (a bug, the scene put back) are kept in `Session.refusal` and shown in the top bar; a control
  does not send what the engine's check refuses, so what reaches `refusal` is what a check could not
  foresee (a preset file that will not decode, a scene that will not build in a new place, a
  race). A full queue
  (`CommandQueueFull`) is dropped, as the next command catches up. Adding, duplicating, ambient,
  placing and auditioning say theirs where they always did (`libraryFailure`, `placeFailure`,
  `layerFailure`). Commands that build a sound (add, duplicate, ambient, a new place, undo and redo
  of them) run on one thread off the UI's, in turn.

## Tokens

Every colour, type size, corner radius and repeated spacing is named by its role in one file,
`ui/AtriumTokens.kt`, and read from there: `AtriumTokens.current.surface`, `AtriumType.Body`,
`AtriumShape.Control`, `AtriumSpace.PanelGutter`, `AtriumSize.TrackRow`. `AtriumTokens` has a
`Light` and a `Dark` instance, `AtriumTheme(appearance)` provides the one the setting asks for
(Auto follows the system), and a panel never writes a grey. A sound's own colour is data from the
scene, not a token: `#rrggbb` text, `parseColor`, and the ten swatches in `Identity.kt`. Text drawn
on a sound's colour takes `onSoundColor`, black or white, whichever reads better.

**The contrast rule.** `AtriumTokensContrastTest` (common, so it runs on the simulator too)
computes the WCAG ratio of every pair of colours that are drawn one on the other, in both themes,
blending a colour with an alpha over what lies under it. Text is held to 4.5 : 1 (WCAG 1.4.3),
anything that says a control is there, has the keyboard or is selected to 3 : 1 (1.4.11). Three
weaker tiers are stated in the test and say why: 1.4 for a second cue beside a stronger one (a
scroll bar at rest, an outline of a hidden panel, the map's rings), 1.2 for what is decorative or
disabled and must still be seen (hairlines, a slider's empty rail, disabled text; WCAG exempts
disabled text from 4.5), 1.03 for a tint that only has to differ (zebra, hover, selected rows).
`TokenSourceTest` (desktop) reads the source and fails on a colour literal, a `#rrggbb` string
(but the swatches), a size written as `13.sp` or a radius written as `RoundedCornerShape(6.dp)`
anywhere but the tokens file, and on a colour of `AtriumTokens` that no contrast pair names.
`ControlSizeTest` fails on a pressed control under 24 dp (WCAG 2.5.8) that is not on its list,
each entry with its reason.

**To add a colour:** give it a role name and a value in both `Light` and `Dark`, add it to
`TokenColourNames` and `colour()` in the contrast test, and add the pair it is drawn in (what it is
on, which tier). The tests tell you if the pair is too faint. To add a size, put it in the object
for its kind; do not write a number where a token exists.

**Decisions that look wrong and are right.**

- Unchosen chips, text fields and the library's search have an outline of 3.16 : 1 (light) and
  3.06 : 1 (dark), noticeably darker than the hairlines the app had (1.25 and 1.37). The outline is
  what says "this can be pressed", and 1.4.11 asks 3 : 1 of it. `divider` and `rail` stay faint on
  purpose: they are decoration.
- `textMuted` on paper is `#68696C`, not the earlier `#7A7C7F` (4.05 : 1, and 3.5 on a selected
  row); the error line on paper is `#BF513A`, not `#D0583F` (3.94 : 1). Slightly darker, no hue
  change.
- The keyboard ring, the splitter and scroll bar under the pointer are 3 : 1 now (alpha .47 in
  light, .37 in dark for the ring; .47 for the other two in light) where they were .35 and .45.
- `divider`, `rail` and `textDisabled` share a value today and are three roles, so a disabled
  label can be changed without touching a hairline.
- Shades of ink inside a chart or on the map (a curve at .6, a clip at .45, the muted ear at .35)
  are alphas computed from `text` or from a sound's colour, not tokens: they show data, and what
  they are drawn on varies with it. The loudness ramp and the unknown-sound grey are data and live
  in the tokens file only so that no colour is written elsewhere; the spectrum's inferno stops are
  a copy of the offline picture's map and are numbers in `Spectrum.kt`.

**Known gaps.** The dp sizes of one-off gaps and paddings (about 600 literals) are not tokens:
only what repeats by role is. Controls under 24 dp, kept on purpose and listed in
`ControlSizeTest`: the editor's back link (19 dp tall), the layers' ear (22) and fold arrow (14),
the timeline's speed and zoom tabs (18), the bottom panel's tabs (23.5; the Mixer's among them), a voice's row in the
tracks (17, 13 and 14 for a layer's and a lane's), colour swatches (20), the group field (16.5) and
library search (22.5), a take's play button (19 tall) and a layer's solo, mute and place-apart
chips (20 tall). Not in the tree and so not in that test: the splitter's 7 dp grip and the scroll
bar's 10 dp track, both drag-only.

## Features on the map

The scene's features (trees, hedges, ponds…, `SceneDescription.features`, `crates/world/README.md`) are drawn
on the editor's map as a **watercolour plan sheet**, the look decided on 2026-12-06 in
`docs/scene-builder-plan.md`: painterly top views like a landscape architect's, procedural, never from
image files. The code is `atrium.app.features` (one file per kind, `FeatureDispatch.kt` the one `when` that
names them all, `Crown.kt` the clumps every crown is made of) and `editor/FeatureLayer.kt` (the layer, the sky
and the nodes). Sounds, the listener and the block are drawn on top as before.

- **A crown** (tree, bush, and the crowns of a hedge or a wood) is 70 (tree), 36 (bush), 16 (hedge) or 30
  (wood) *clumps* placed inside its radius, denser toward the middle (`0.82 R · random^0.6`), each 0.10 to 0.27 R
  and made of five overlapping round blobs drawn at half strength, so overlaps build up like layers of
  wash. Each clump's tone is how much it faces the light, from the top left, through a four-step green ramp
  from deep shade to a pale highlight; the brightest get a small dab. A third of trees (by seed) are
  *sparse*: fewer clumps and dark branches showing through. Every crown has a faint shadow made of its clumps'
  circles moved away from the light (+0.32 R, +0.38 R) and joined into one shape each, so it is an even tone with a soft
  edge. All the randomness is the feature's `seed` (the engine's FNV-1a of its id), so every tree differs and
  looks the same every time; the layout is made once per feature and kept while the feature is equal
  (`FeatureShapes`).
- **Wood**: crowns jittered from a grid inside the outline over a soft green wash. **Hedge**: a row of crowns
  along its line, as wide as the hedge. **Fence**: a thin dark line with a post every 2 m. **Rock**: a
  grey-brown blob, light at its top left, shaded bottom right, with a shadow. **Pond**: its outline, rounded
  and roughened, in four washes shrinking inward and deepening, with a pooled rim and pale ripple lines.
  **Stream**: a blue band at its width with a wider faint bank and a pale broken line down the middle. **Reeds**:
  hundreds of short green-ochre strokes over a feathered wash. **Field**: an ochre stipple of short marks
  over a faint wash. Water and grass lie on the ground, under every shadow; what stands is drawn over them,
  low kinds first.
- **Paper**: the app's own paper, plus a warm mottling and a fine grain made by a Skia runtime shader
  (`PaperGrain.kt`, `RuntimeEffect`, the same API the ink uses, from `commonMain` on desktop and iOS). The
  shader paints one 432 dp tile once; the layer repeats it.
- **Themes**: the palette is `PlanPalette` in `AtriumTokens.kt` (the one file with colour literals), a
  light one and a darker, less saturated dark one. It is drawing data and not a role of the interface, so no
  contrast pair names it.
- **Movement from the weather.** The wind and daylight are read from the engine (`Session.conditionsAround(0, 0, 1)`,
  four times a second while the scene has features and a weather, as the Weather panel reads them) and rounded to a fiftieth. A crown sways along the
  wind (and a little across it) by 4 % of its radius, each clump by 12 % of its size with a phase of its own,
  and reeds bend at the tip. The shadow is longest and darkest in full daylight, shortens to a third and fades to
  nothing as daylight falls (none below 2 %). A listening session has no weather, so nothing sways and the
  light is full.
- **The layer is a canvas of its own under the map's.** The map's rings and bands redraw every frame while
  a scene plays, and the features would be redrawn with them. In their own layer they are redrawn
  only when the view, a feature or the sky changes, or while the sway clock runs. That clock counts only while the
  wind is above 1 % and the scene is not paused, at most 30 times a second; a calm or paused map has no clock and
  draws nothing by itself (`FeaturePictureTest.theLeavesSwayOnlyWhileTheWindBlows`).
- **Tests.** `CrownLayoutTest` (common, so it runs on the simulator too): the layout is the same for a seed and
  differs between seeds, clumps stay inside the crown, denser toward the middle, shade to light, the light
  from the upper left, every kind has a shape, water is drawn under what stands. `FeaturePictureTest` (desktop):
  the meadow's 14 features as nodes, the pictures in `build/screenshots/features-*.png` (light, dark, noon,
  dusk, night, close-ups of each kind), the sway, and the cost of a frame.

**Decisions that look wrong and are right.**

- *The sway is drawn with the square root of the wind.* The meadow's breeze is 0.05 to 0.35; at the wind's own
  strength a crown moved a third of a pixel. √wind makes a breeze visible and a gale still only 4 % of a radius.
- *The map's first framing includes the features,* not only the sounds (`reachFor` is given both). The meadow's
  copse is 40 m out while its birds are within 13 m, so a map sized by the birds alone opened with a fence and a wood
  off its edge. The sounds are smaller on it; Fit and the zoom are as before.
- *The loudness colouring lies over the features,* not under them. They are in a layer below the map's own canvas, which is
  what keeps a calm map from redrawing them every frame; the loudness is a translucent wash (60 %), so the ground
  under it still reads.
- *The paper grain is a tile, not a shader run at every frame.* Run per frame, the grain was 90 ms of a 95 ms frame in
  software; a tile painted once is one blit (5 ms for the whole map).
- *No names are written on the features.* They are nodes (so agents and the tests find them) but a drawn label on
  each tree would crowd the sounds' own; a name on hover or selection comes with selecting features, which is not here
  yet (step 1 of `docs/scene-builder-plan.md`).
- *The shadow is the union of the clumps' circles,* not each circle at alpha 0.06 as in the prototype. Heaped faint
  discs showed their edges as grey blotches on the real map; one shape per crown, in two washes (a wide faint one and
  a core), is an even tone with a soft rim.
- *Every kind's colours are drawn from `seed` and the feature alone,* never from the time, so a picture of a scene
  is the same picture; only the sway and the shadow follow the sky.

**Not drawn, and why.** The player's **3D Map** (Home, `player/SceneMap.kt`) is an isometric view of a square of
ground, with pins raised to their height; it draws no features. Crowns painted from above do not fit that
projection (they would need a tilted, layered drawing of their own), and the player's map is about where sounds
are around you, not the garden. Features are drawn on the editor's top-down map only.

## Layout

| Source set   | Holds                                                                           |
| ------------ | ------------------------------------------------------------------------------- |
| `commonMain` | Everything: player tabs, ink, map, editor, engine session, telemetry            |
| `jvmMain`    | `main()`: a desktop window, and `control/`: the control channel's `ui.*` side   |
| `iosMain`    | `MainViewController(sceneDirectory)` for an iOS host app                        |
| `commonTest` | Runs on JVM and the iOS simulator, including one real call into the Rust engine; `Session` is tested against an engine that records commands |

The generated bindings are in the package `atrium.engine` and appear under `build/uniffi/`.

## Run on macOS

You need rustup, Xcode for iOS, and a JDK that Gradle can provision. The first build installs the
OxiKT binding generator with `cargo install`, so it is slow once.

```sh
cd examples/compose-scene
./gradlew run
```

The player lists `scenes/` from the repository root. To list another directory, pass it as the
program argument.

On macOS, the menu-bar icon opens a menu with **Open Atrium** and **Quit Atrium**. The app uses
the Open Summit artwork in the Dock. To build the local `Atrium.app` bundle with the same icon,
run `./gradlew createDistributable`.

```sh
./gradlew jvmTest iosSimulatorArm64Test
```

`jvmTest` takes about 30 s. It leaves out `LayersSeenPictureTest`, which draws every moment of a recipe in
every ink view to `build/screenshots/layers-seen/` for looking at (about a minute); `-Ppictures` runs it.

**Why the tests are quick (a decision that looks wrong and is right).** The test window (`SceneSurface`)
settles a press or an inspect with three frames that are composed and laid out but not drawn, reaching into
`ImageComposeScene` for its frame clock and scene because it offers a frame only with its drawing. The tree a
test reads comes from layout. Drawing a 1240 × 2600 page in software three times per step made a setup editor
test take 11 s and the suite about ten minutes (2026-12-06); without it the suite takes 30 s. A screenshot
(`picture`) still draws.

## Control channel (desktop)

An agent can drive, hear and see the running app through the engine's control channel
(`crates/session/README.md`, "Control channel"): JSON lines over TCP on `127.0.0.1`. The engine
answers `engine.*` and `capture`; this app answers `ui.*`. It is off until switched on, and it is
desktop only (the iOS app has no switch and no `ui.*`). An agent reaches it through the MCP server,
`atrium-cli mcp --connect <port>` (`docs/mcp.md`), whose `screenshot` and `ui_*` tools are these methods.

**Turning it on.** Any of these, the first that is given:

- `--control <port>` as a program argument (`./gradlew run --args="--control 0"`), or
- `ATRIUM_CONTROL_PORT=<port>` in the environment, or
- Tools → **Agent control**, which shows the port while it is on.

`0` picks a free port. The app prints `Control channel: 127.0.0.1:<port>` to standard error, and
`cargo run --release -p atrium-cli -- send --port <port> '{"method":"ui.inspect"}'` is a client.
Two more variables are for runs nobody listens to or looks after: `ATRIUM_SILENT=1` sets every engine
to volume 0 as soon as it starts (it is set a moment after the engine starts, not before it), and
`ATRIUM_PREFERENCES_DIR=<folder>` keeps the app's settings in `settings.properties` there instead of
in Java preferences, so such a run reads and leaves none of the person's own.

**Which engine serves it.** The server belongs to an engine and ends with it, and the app builds a new
engine for every scene it opens. So the app stops the channel on the engine that goes and starts it on the
one that comes, **on the port it first bound**: a client that lost its connection finds the same
address. With no scene playing (before the first, and after the player stops one) the channel is held by a
**standby**, an empty listening session with nothing to play, so `ui.*` and the scene list can still be
reached and a scene can be opened by clicking. While the standby serves, `engine.*` is about that empty
scene, not the player's. The standby is closed the moment a scene starts. `ControlChannel` is the class
(`jvmMain/.../control/ControlChannel.kt`); `RunSession` tells it about each engine through `AgentControl`.
An edit made over the channel (`engine.execute`) changes the engine and not the panels, so the app reads
the engine's steps, unsaved state, weather and sounds again a few times a second (not while a hand is
dragging, `Session.syncWithEngine`) and before it answers any `ui.*` request.

**What `ui.*` answers.** `handle` runs on a server thread; each step that touches the window runs on
Swing's event thread and the thread waits (30 s at most) between steps for the frames that apply what the
input changed. A failure is `UiException.Failed` with a reason that says what there is instead.

| method | params | answer |
|---|---|---|
| `ui.inspect` | `panel?`: an id from the list below | `{window: {width, height, scale}, theme, screen: "player" or "editor", panel, focus, nodes: [{id, role, name, enabled, state: {selected?, muted?, checked?, value?, detail?}, rect: {x, y, width, height}, actions: [...]}]}`, rects in dp from the window's top left |
| `ui.screenshot` | `path?`, `width?`, `height?` (dp), `scale?`, `theme?` (`light`/`dark`) | `{path, width, height, scale, theme}`: a PNG of `width × scale` by `height × scale` pixels; `path` defaults to `<write root>/screenshots/screenshot-<unix>-<n>.png` |
| `ui.click` | `target` (an id or an exact name), `role?` to tell two nodes of one name apart, or `x`, `y` (dp); `button?` | `{clicked: an id or null, x, y}` |
| `ui.key` | `key` (`z`, `1`, `Escape`, `Tab`, `Enter`, `Space`, `Backspace`, `Delete`, `Arrow…`, `F1`…), `modifiers?` (`meta`, `shift`, `alt`, `ctrl`) | `{key, modifiers, handled}` |
| `ui.type` | `text` | `{typed}`: key-typed events into whatever has the keyboard |
| `ui.drag` | `from`, `to`: each a node (id or name) or `{x, y}`; `role?` for `from` | `{from, to, x, y}`: press, small moves, release |
| `ui.scroll` | `target` or `x`, `y`; `dx`, `dy` in wheel notches (positive `dy` scrolls down) | `{scrolled, x, y}` |

**The tree.** `ui.inspect` reads the window's Compose semantics (the merged tree a screen reader gets),
so everything with a role, a click or slider action, a test tag or a kind is there, and so is every text.
A node's `id` is its test tag, else its role and name as a slug (`button.undo`), with a number after it
where two would be alike; its `name` is its content description, else its text. A node that is drawn
nowhere (scrolled out of a list, clipped away, off the map) is not listed. Where a canvas draws things,
the app says them as nodes too, over the pixels and taking no press (`MapNodes` in `EditorMap.kt`):

- **The map**: `map` (role `map`), each sound as a pin with **the sound's id** as its id and its name as
  its name (`frogs`, "Frogs"), each placed layer (`rain/hiss`, "hiss of Rain"), and `Listener`, each centred
  where it is drawn, with `click` and `drag` actions. A click at a pin's centre goes through the map's own
  hit test, as a person's does.
- **The map's features**: each of the scene's features (`SceneDescription.features`) as a node of role `feature`
  with id `map.feature.<feature id>` (`map.feature.oak`) and the feature's name ("Oak"), laid over the box it
  covers (a crown or width grown a little, at least as big as a pin's node), under the pins. They take no
  press; a click on a tree is a click on the ground, and the pin of a sound over a tree is the innermost node
  there (`FeatureNodes` in `FeatureLayer.kt`).
- **Centre head**: `player.centre-head` on Now Playing, `output.head` ("Facing west") and `output.centre-head`
  on Settings → Now playing; each sends `listener.head_centre`.
- **The player's 3D map**: each pin it draws as `player.pin.<n>` with the sound's name ("Robin"), a placed
  layer's as "pings of Calm 2", and "Listener", centred where each is drawn (`pinNodes` in
  `player/SceneMap.kt`). They have no actions: the player's map selects nothing.
- **Layers**: each folder (`layers.folder.<path>`, "Weather folder"), sound (`layers.row.<id>`, "Rain")
  and layer (`layers.row.<id>/<key>`, "hiss of Rain") is a `row` that says whether it is `selected` and
  `muted`; its ear is a switch ("Mute Rain", `layers.ear.<id>`) and its triangle a button ("Fold Rain").
- **The Settings tab's pages**: `settings.listening|room-setup|appearance|tools` (in a wide window the sidebar's tabs,
  `selected`; in the narrow one the list's rows, without `listening`, whose choices are the list's top), and
  `page.back` is "← Settings". Appearance:
  `appearance.theme.auto|light|dark`, `appearance.ink.color|monochrome`. Tools: `tools.editor`, `tools.agent`, `tools.agent.port`.
- **Settings → Now playing's choices**: `output.line` (what plays), `output.playon` and `output.setup` (the cards, named
  "Play on: This computer"), their menu rows `output.playon.here`, `output.playon.<address>`, `output.playon.look`,
  `output.playon.address` (Add by address…, its dialog `output.address.field|add|cancel|failure`), `output.playon.note`, `output.setup.<name>`, `output.note` (a refusal), the stereo question `output.ask.question|confirm|cancel`,
  the pairing dialog `output.pair.pin|finish|again|cancel|failure`, and the calibration
  `output.calibration.setup` ("Kept with Living room.") and `output.calibration.<off|laptop|headphones>`.
- **Room setup**: `setups.new`, and for each setup `setups.row.<name>` (`selected` is in use), `setups.summary.<name>`,
  `setups.edit.<name>`, `setups.more.<name>` and in its menu `setups.rename|duplicate|delete.<name>` (a disabled one carries
  its reason as `detail`); dialogs `setups.new.*`, `setups.rename.*` and `setups.delete-ask.*`. The editor is `setup.editor`
  with `.back`, `.name`, `.mode.<mode>`, `.renderer.<renderer>` (a greyed one carries its reason as `detail`), `.tracker.*`,
  `.calibration` and `.calibration.<off|laptop|headphones>`, `.room.width|depth|height|seat-left|seat-front` (fields; their text
  is `detail`), `.speaker.<channel>` and `.seat` (pins: a click presses, a drag moves), `.bearing`, `.distance`, `.readout`,
  `.test`, `.test-note`, `.default`, `.discard`, `.save` and `.failure`.
- **Parts of the window** with ids `ui.inspect` can be limited to: `panel.topbar`, `panel.layers`,
  `panel.library`, `panel.history`, `panel.inspector`, `panel.bottom`, `map` in the editor, and `panel.palette`
  while the command palette is open (its field `palette.field`, "Command", and each action a button
  `palette.action.<id>`, named by its label and shortcut, "Save (⌘S)", so no name is a top bar button's;
  the highlighted row is `selected`, and a disabled one carries its reason as `detail`);
  `panel.home`, `panel.scenes`, `panel.room-setup`, `panel.appearance`, `panel.tools` (and `panel.settings` for a phone's list) in the player. Every screen is `screen.player` or
  `screen.editor`.
- Inspector sliders are `slider` nodes named after their label ("Level", "Wind from") whose `value`
  is in the numbers the label shows, with a set-progress action; chips say whether they are `selected`.

A sound's pin and its layers row are both called after the sound, so a click that names "Frogs" fails
and lists `frogs` (pin) and `layers.row.frogs` (row): name the id, or add `role`. `Modifier.node`
and `Modifier.panel` (`ui/Accessibility.kt`) are how a control says its id and name; a test
(`AppControlTest`) holds that no control of the editor is nameless and none shares a name inside its role.

**How a screenshot is made, and how true it is.** With no `width`, `height`, `scale` or `theme` (or
with the theme the window has), the picture is **the window itself**: Skiko's `SkiaLayer.screenshot()` draws
the window's layer again into a bitmap, at the window's size and scale. It is what is on screen at that
moment, tab, selection, open dialog and animation as they are. With a size, a scale or the other
theme, the app is drawn **offscreen** by an `ImageComposeScene` over the same engine session
(`control/Picture.kt`) without touching the window. That picture has the engine's state, the layout,
the ink setting and the mode (player or editor) of the window, in the theme asked for; it does **not**
have what a screen keeps for itself: the player's tab, the editor's selected sound and left-panel tab, an
open dialog; these start at their defaults (a screenshot of Room setup at 900 × 600 shows Now playing).

**How a click or a key is sent.** As **AWT events given to Skiko's heavyweight canvas inside the window's
layer**, which is where Compose Desktop's own mouse and key listeners are (Skiko forwards
`addMouseListener` to it; events given to the layer's Swing component are never heard). So a click is a
move, press, release and click at the node's centre (hit-testing, gestures, hover and focus all happen),
a key is pressed, typed (if it types) and released; the real pointer does not move and the window need not
have focus. Nothing uses a node's semantic click action, since that skips the hit test. `handled` for a key
is whether Compose consumed it. After any input the handler draws three frames before it answers.

## Known gaps

- **The features' look is checked in pictures drawn in software, not in the running window.** The frame times in
  `FeaturePictureTest` are Skia's CPU rasteriser (5 to 11 ms for the whole meadow map at 900 × 700); the window's GPU
  was not timed, and Pascal has not seen it on a screen or on an iOS device. A feature cannot be selected, dragged, edited or
  named on the map yet, no commands add or move one, heights are not drawn (the plan's small label), and the
  clump counts, the sway and the shadow are first values chosen by eye, not measured. The loudness colouring lies over
  the features (above). Only the editor's map draws them.

- **The setup editor is built against fakes only.** Its tests drive the floor plan with synthetic pointer events
  over a recording engine; nothing was played on a speaker or a receiver, and no Apple TV was paired from
  it. The test sound, choosing a receiver and the pairing flow are untried against the real engine and hardware, and
  the dropdown menus were exercised only in a scene drawn without a window. A speaker's and the seat's height are kept
  from the standard and not editable. The editor has no undo; Discard changes is the way back. The saved setups live in
  this device's preferences and are not shared between devices. Google Cast receivers are listed and greyed: sending to
  them is not built.

- **The Mixer's gaps.** No Alt-click reset on the fader (the engine does not know the level a preset
  came with). No horizontal scroll bar under many strips (a trackpad or Shift and the wheel scrolls
  them). The meter is the direct sound only (no reverb, ground or air), so it can read a few dB under
  what the analysis tab measures at the output. The mini map does not show a
  sound's height. A strip's fader has no keyboard route to the next strip but Tab; selecting a strip is
  by pointer only (as the Layers panel's rows are). It was checked in the running app on 2026-11-29
  through the control channel, not by hand; no one has listened to it with a screen reader.
- **Layers placed apart are verified by tests and rendered pictures, not by hand.** The map's
  drag of a layer is tested with synthetic pointer events over the drawn map and an engine that
  records the commands; Pascal dragged layers and folders in the running app on 2026-11-29 and all of
  it worked.
  A layer placed apart of an ambient sound is heard, and drawn, as a point at its place, not all
  round. Rain v2's layers cannot be placed apart (its layers meet in a filter,
  not gains), and a recording has none. A layer's height above its sound
  is kept from the scene file and by drags; the app does not set it.
- **A quiet layer is drawn louder than it is heard, on purpose.** Drawn at its share of the
  sound's power, a layer took 10·log10 p off its sound's level and released p of its ink: in
  Calm 2 the colour notes (10 to 20 dB under the chords), the pings (5 dB under at a strike) and
  the swoosh (24 dB under at its peak) released 1/20 to 1/1000 of the chords' ink, and in the
  player only the chords' orange was seen (2026-11-29, `LayersSeenPictureTest` and a replay of a
  real render's telemetry). Halving the dB distance and giving a placed layer its ink in full made
  every layer seen at its place. Alone that drew a layer 35 to 40 dB under its sound, which is not
  heard, at about a third of the sound's density: the pings' blue and the colour's green ran on
  while only the chords sounded. So a layer fades from sight between 24 and 36 dB under its sound
  (`seenShare`): Calm 2's swoosh, 24 dB under at its peak, is drawn in full, and what is not heard
  is not seen.
- **A sound drawn layer by layer costs the ink a spring a layer.** Measured by `InkCostTest`
  (a Zen 2 step, both layers, at a 1200 dp window, on this desktop): the recipe spread 3.9 ms with
  each sound one plume and 4.2 ms layer by layer (a placed layer releasing its ink in full costs no
  more than one releasing a share: the springs are the same); eight point sounds of five layers each 4.7 ms
  and 8.5 ms; four winds of five layers 7.0 ms and 7.3 ms, as their layers share the winds' inlets.
  Not measured on a device.

- **The control channel's gaps.** The player's 3D map is not published as nodes (it is a drawing, and
  its pins carry no sound id yet); some canvases are still nameless buttons (the chance steps of a take,
  the two-handle ranges, the timeline and the tracks' lanes). `ATRIUM_SILENT` sets the volume just after an engine starts, so a scene with sound
  can be heard for a few milliseconds first (the standby has no sound). A hidden or fully covered window
  may not draw frames by itself; the handler draws its own, and a screenshot of the window is still
  drawn. The channel opens the default sound device for the standby (silence). No authentication beyond
  `127.0.0.1` and the roots.

- **Folders are a convention on a sound's `group` text, not a structure in the scene file.**
  Nesting is "/" in that text, so a folder has no place, order, level or colour of its own, and
  a folder with no sounds has nowhere to be kept: one made with New folder lives only in the app
  (it says so) until a sound is dragged into it, and is gone when the app closes. Moving a sound
  into a folder writes its colour into the scene file as well, as the inspector's group field
  does, because the engine sets name, colour and group together. Which folders are folded is
  kept per scene file while the app runs, not between launches; a scene saved under a new name
  starts with every folder open again.

- **A new place is a gap in the sound.** A place cannot change while a scene plays (its room's
  pipelines are built with it), so the scene is built again, which takes as long as opening it.
  Loops start from their beginning and a take under way starts again, as after moving the
  playhead.
- **No iOS host app yet.** The framework (`AtriumApp`, static) builds and its tests run on the
  simulator. An Xcode app still has to bundle the scene files and start in their directory.
  See `crates/session/README.md`.
- **The ink is a Navier–Stokes simulation (`InkFluid.kt`).** It is Stam's "Stable Fluids" with
  vorticity confinement. Zen 2 and Zen 3 use separate 68- and
  104-cell grids so the slower wash and nearer ribbons can drift at different speeds. The dye
  grids start at twice the water resolution. On larger canvases Zen 2 and Zen 3 increase that to
  at most three times for the veil and six times for the sharper layer. The dye
  moves by MacCormack advection, so its edges stay sharp like ink instead of blurring like smoke.
  Zen 2 and Zen 3 have not been profiled on a device. A Skia shader
  (`InkShader.kt`) upscales the dye, keeps thin veils clear, deepens dense ink and draws dark
  lines where sheets fold. The fluid parameters were tuned by eye from rendered stills, not
  watched live. A slight stair-step can still show along folds that cross the water grid. The
  SkSL compiles at runtime. `InkShaderTest` renders it and checks the pixels at ink folds and in clear water.
- **Not from the Shadertoy fluid shaders.** "Multiscale MIP Fluid", its forks and "Chimera's
  Breath" are CC BY-NC-SA 3.0 (non-commercial, share-alike), so none of their code is used here. The solver is
  written from the published methods.
- **Ink strength maps 20–65 dB SPL at the listener to faint–dense.** The numbers were chosen by
  eye, not from a perceptual model.
- **A sound's circle on the map is distance alone.** It is where the sound's level has fallen
  to 60 dB, losing 6 dB for every doubling of distance. Air, ground and direction are left
  out, so it compares sounds and does not say what you hear. That is computed in Kotlin, not
  by the engine.
