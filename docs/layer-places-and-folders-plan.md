# Layers with a place of their own, folders, and colours: a plan

Asked by Pascal on 2026-11-28: "the layers are there right of the generator .. i would like if we
could move the layers separately in the design so we should probably introduce folders so you can
group them like photoshop so move them if you move the group and allow them to move on their own.
also the sounds should have their own colors on the player."

Built on 2026-11-28 and 29, uncommitted when this was written: parts 1 to 3, layers seen in
the player, folders inside folders, and stems for nine generators besides the recipe (not the
river and rain v2). Not checked by hand: real pointer drags and typing in the running app, the
ink views live, and where a placed layer is heard on speakers (headphones were measured). Pascal
tried the player on 2026-11-29: at first only the chords' colour was seen and no directions (pale
default shades, and ink by share of power); after the fix, "Yes, I see them". "What
exists" below is the state before, mapped from the code on 2026-11-28.

## What exists

- **A layer has no place.** A generator computes its layers and sums them (`LayerMix::sum`) into
  one mono signal, which the engine then places in space. A layer has a level, solo and mute, in
  the scene file (`sound.layers`), the engine (`Command::SetSourceLayer`), the FFI
  (`set_source_layer`) and the app (the inspector's faders, the Tracks sub-lanes). Nowhere a
  position.
- **One sound can already be two voices in space**: the binaural beat, through
  `SoundSource::second_voice` and `voice_count = 2 × sources` in the pipeline. It is two separate
  generators kept in step, at one anchor; one extra voice at most.
- **A group is a label.** `group:` on a sound is a string. The Layers panel uses it for a heading
  and a group mute. It has no position, does not fold, does not nest, and the map ignores it.
- **Dragging several sounds together exists**: a multi-selection moves as one, keeping each sound's
  offset, as one undo step.
- **A sound has a colour**: `color:` in the scene file, ten swatches in the inspector, by default
  one of ten by voice slot. The player's ink and 3D map draw with it. The editor's map draws every
  sound black or white unless it is selected. A layer has no colour. The Monochrome look replaces
  every colour.
- **16 voices a scene**, the last kept for auditions.

## The idea

**A sound is the folder of its layers.** A layer may be given a place of its own, written as an
offset from its sound. Then:

- move the sound, and its layers move with it (the offsets stay);
- move a layer, and only its offset changes;
- a layer without a place sounds where its sound is, as today.

**A folder is a group of sounds**, the `group:` label made into something you can fold, select and
drag. Selecting a folder selects its sounds, and the drag that already moves a selection moves
them together; each sound can still be moved alone. A folder holds no position of its own, as a
Photoshop group holds none: nothing new in the scene file, and nothing to keep in step.

So the tree in the Layers panel reads folder → sound → layer, and "move the group, or move one"
works the same way at both levels.

## Part 1: a layer with a place (engine)

The engine renders a placed layer as a voice of its own, from the one generator.

- **Stems.** A generator hands over its layers one by one instead of only their sum: a new
  `SoundSource` method beside `next_mixed`, which fills one sample per layer, each already at its
  level and after the generator's own gains. `LayerMix` gains the weighing without the summing.
  A generator whose layers meet in something that is not a gain (the river's output filters,
  rain_v2's low-pass) keeps one stem until its filters are split per layer; its layers cannot be
  placed apart yet, and the app says so. The recipe goes first (its layers end in gains), then the
  winds, waves, rain, wisp and focus tone, which do too.
- **Voices.** `SynthNode` renders a block of stems once a block, before the pipeline runs, into
  buffers made when it is built. Its own voice plays the layers without a place; each placed layer
  is an extra voice reading its stem, at the sound's place plus the layer's offset. This replaces
  nothing of the binaural beat's second voice, which stays as it is; `second_voice` is generalised
  to "the extra voices of a source" so the pipeline has one loop.
- **How many.** A sound may place any of its layers. The scene has 16 extra voices for placed
  layers, shared by all its sounds, beside its 16 sounds (Pascal, 2026-11-28: no limit per sound).
  The renderers keep state for 16 + 16 + 16 voices instead of 16 + 16: half as much again of the
  per-voice state (the HRTF convolvers most); silent voices cost no CPU. A seventeenth placed
  layer is refused with a message, not cut silently. A folder has no limit of its own.
- **Level.** Unchanged: a sound is calibrated as a whole, and a layer is heard against that, placed
  or not. Layers placed apart no longer add up at one point, so the whole measures differently at
  the listener; that is the point of placing them.
- **Live.** `Command::SetSourceLayerPlace { index, layer, offset: Option<[f32; 3]> }` (within the
  20 bytes a command may be). Giving a layer a place or taking it away is a move, not a rebuild.
- **Telemetry** already carries each layer's level (`layer_rms`); a placed layer's position is the
  description's, since only the app moves it.

Tests: stems add up to `next_mixed` bit for bit at 0 dB for every generator that hands them over;
a placed layer is heard from its place (left ear against right, as the binaural beat's test does);
moving the sound moves its layers; no allocation on the audio thread with a scene that places
layers; undo and redo of a layer's place.

## Part 2: the scene file, the FFI, the app's model

- **Scene file** (`crates/world`): `Layer` gains `place: [x, y, z]`, an offset from its sound,
  optional. Saved and read back; a change is a `Moved`-like change for undo, not a rebuild.
- **FFI**: `SoundLayer` gains `offset: Option<Position>` and `separable: bool`;
  `set_source_layer_place(slot, key, offset: Option<Position>)`.
- **No new call for folders.** `set_source_identity` already sets a sound's group.

## Part 3: the app

- **Layers panel as a tree**: folders fold; a sound with layers unfolds to them. Click a folder to
  select its sounds. Drag a sound onto a folder to move it there; a new-folder button; rename a
  folder (renames the group of its sounds). The folder's ear stays.
- **Map**: a placed layer is a small marker of its own, joined to its sound by a thin line, with
  its name. Drag it to move it alone; drag the sound to move all. In the inspector a layer has
  "place apart" and "back to the sound".
- **A layer is seen.** Pascal, 2026-11-28: the gap is that a generated sound's layers are not
  visualised. Each layer has a colour (its own if the scene gives one, else its sound's turned to a hue of its own, so the layers are told apart)
  and is drawn on its own in the player's ink and 3D map and on the editor's map, at its place (its
  sound's place when it has none), as strong as its own level (`layer_rms`, which the telemetry
  already carries): a ping flashes, a swoosh swells.

## Order of work

1. Engine: stems and extra voices, for the recipe; the command; tests. (The long part.)
2. Scene file, FFI, undo.
3. App: the tree and folders (needs nothing of 1 and 2, so it runs beside them).
4. App: placed layers on the map and in the inspector.
5. Stems for the other gain-only generators.
6. Layers seen: a colour a layer, drawn in the player and the editor.

Fable plans and reviews; Opus agents build, one area each.

## Decided with Pascal, 2026-11-28

- A folder has no position, as in Photoshop, and no limit on what it holds.
- No limit of placed layers per sound; 16 in a scene.
- Colour: the layers of a generated sound are to be seen, each in its own colour.
- Folders inside folders: yes. The `group` text becomes a path, `group: Weather/Rain`; the scene
  file and the engine do not change. Selecting, muting, moving and renaming a folder reach
  everything under it.
