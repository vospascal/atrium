# atrium-world

The sounds of a scene as entities. An entity is one sound: an id, and the parts that say
what it is (`Sound`, with its `Layer`s), how it fills the air (`Shape`), where it is (`Place`), when it sounds
(`When`), what it follows (`Follow`) and whether it travels (`Moves`). `Entities` is the set a scene holds, and is what the `sounds:` section
of a scene file reads into and writes from.

```yaml
sounds:
  frogs:
    name: Frogs
    color: "#6db33f"
    group: Creatures
    sound: { preset: sources/creatures/frog.yaml, level: 68 }
    shape: { width: 180, behind: -12, size: 0.2, facing: 225, ambient: false }
  shore:
    sound: { audio: assets/running_water.ogg }
    shape: { ambient: true, arc: 120 }
    place: [0.0, -20.0, 0.0]
    place: [10.1, 10.1, 0.0]
    when: { gap: [20, 45], bout: [2, 4], chance: { "Call 2": 3 } }
    moves:
      orbit: { radius: 1.5, speed: 1.0 }
```

`shape.arc` is for an ambient sound: the arc of directions it arrives from, in degrees, centred
on the side its `place` lies on, from 10 to 360 (all round, the same as leaving it out). A
shoreline is `{ ambient: true, arc: 120 }` with its place out on the water; a point ignores it.

`sound.layers` mixes a generator's layers, by the layer's key: `layers: { right: { mute: true },
presence: { level: -6 } }`, each with a `level` in dB against the layer as made, `solo` and
`mute`, and only what differs from as made is written. Which keys a sound has is the engine's
to say (`docs/sessions-and-layers-plan.md`); a change of layers alone is `Change::Layers`, played
without building the sound again.

A layer may also have a `place` and a `color`: `layers: { pings: { place: [-2.0, -0.5, 0.0],
color: "#4fc3f7" } }`. The place is an offset in metres from its sound's `place`, along the same
axes (x east, y north, z up), so moving the sound moves it; left out, the layer sounds where its
sound is. The colour is `#rrggbb`; left out, the engine draws the layer in its sound's colour turned to
a hue of its own (`atrium::config::turned_layer_color`). A change of places alone is `Change::LayerPlaces` and of colours alone
`Change::LayerColors`, each played without building the sound again; `Change::Layers` now means
the mix (level, solo, mute) alone.

Only `sound` and `place` are required. A part left out is the plain case: the preset's own
level and shape, standing still, and the id shown as the name.

A scene also has **features**: the trees, hedges, ponds and fields that sounds can find. They
are written in an optional `features:` section, a mapping from id to feature in file order like
`sounds:`, and read into `Features`. A bird can hop between their perches (below).

```yaml
features:
  oak:
    name: Oak
    kind: tree          # tree, bush, rock, hedge, fence, stream, path, pond, reeds, field or wood
    at: [9.0, 11.0]     # x east, y north, metres, in the frame a sound's `place` is in
    crown: 5.0
    height: 12.0
  west-hedge:
    kind: hedge
    line: [[-14.0, -4.0], [-11.0, 4.0], [-7.0, 9.0]]
    width: 1.5
    height: 2.5
  pond:
    kind: pond
    area: [[3.0, -12.0], [8.0, -12.0], [8.0, -8.0]]
sounds:
  blackbird:
    sound: { preset: sources/creatures/birds/blackbird.yaml }
    place: [9.0, 11.0, 7.0]
    moves: { perches: { among: [oak, west-hedge], stay: [20, 60], speed: 8 } }
```

Each kind has one shape key (`at` for a point, `line` for a line of two or more points, `area` for an
outline of three or more) and its own measures, each refused outside its range, naming the
feature and the field (`features.rs` has the table). `stay` and `speed` may be left out: 20 to 60
seconds on a perch, 8 m/s in the air.

The crate describes and does not play. It opens no file, decodes no audio and knows nothing
about voices or speakers. The engine (`src/config/`) resolves the preset and builds the
playing sound.

This is version 1, the foundation. It changes nothing you hear. The design it follows is in
`docs/ui-design-plan.md` ("The sound model") and the research behind it in
`docs/sound-entities-research.md`.

## Decisions that look wrong and are right

- **It is shaped like an Entity Component System and uses none.** The id is the entity, the
  parts are components, and the engine code that carries a behaviour out is a system. A
  scene has at most 16 voices and a closed set of parts, so plain structs do the job. The
  authors of a small Rust ECS say themselves that one "may be overkill" without batch
  processing of many entities. An earlier attempt in this repository used all of Bevy for
  two behaviours and was removed with it.
- **A sound is known by its id, not by its place in the list.** The engine still gives out
  its voices in file order, and a voice number changes when sounds are added or removed.
  An editor's selection, an undo step and later a timed event all need something that does
  not. Ids are 1 to 40 characters of `a-z`, `0-9` and `-`, so they are written bare as keys
  and never need quoting.
- **The file is a mapping keyed by id, and its order still matters.** A mapping makes two
  sounds with one id impossible to write by accident. The order is kept, because it decides
  which voice and which default colour and seed a sound gets. `Entities` reads the mapping
  in file order with its own visitor, so no ordered-map crate is needed.
- **A shape is a width and a level behind, not a named pattern.** Omni, cardioid and
  supercardioid were three points on one range, and most real sounds fall between them. A width
  of 180 with nothing behind is exactly the old cardioid, and 360 is omni, so nothing was lost.
  The names live on in the editor as starting points. `behind` is in dB because that is how
  an ear and a mixer think of "duller and softer from behind".
- **`when:` is not about birds.** It holds the rest between takes and each take's chance,
  which a bell, lines of a story or a tone have as much as a bird. A gap of `[0, 0]` is "all
  the time", so there is no separate switch for it, and a recording that loops can be given a
  gap to make it come and go. Chances are keyed by take name, not position, so a kind that
  gains a take does not shift what a scene said about the others. `bout` holds on to one take
  for a few utterances before choosing another, the way a great tit keeps one song a while.
- **`follows:` is names, not types.** A link says `condition: rain, setting: activity`. The
  crate does not know which conditions or settings exist; the engine checks the names when it
  builds the sound, against what the sound is (a recording has activity and level, a generator
  its own settings). New conditions or settings then need no change here. `follows:` on an
  entity replaces its preset's links; an empty list cuts them all. `over: [low, high]` limits a link to
  part of its condition, because nature is rarely a straight line: birds stop as soon as it
  really rains, not halfway through a downpour. Several links on one setting multiply, so a frog
  can like light rain and still stop in a downpour or a gale.
- **`moves:` is a struct with one optional key per way of moving, not a tagged enum.**
  serde_yaml writes an enum variant as a YAML tag (`!orbit`). A hand-written scene file
  should not need tags, and the crate should not depend on one YAML library's behaviour.
  `Moves` is an enum in Rust and converts through a private struct. A new way of moving is
  one more optional key there. Two keys at once are refused (`orbit` and `perches`), not
  resolved by letting one win: that is the case the struct form makes possible and a tagged
  enum would have made impossible, so the conversion checks it.
- **`Moves` is not `Copy`.** `Perches` holds the list of feature ids it hops among, so the
  enum lost `Copy` when it arrived and callers clone or borrow. A fixed-size array of ids
  would have kept `Copy` and capped a bird at as many features as the array holds.
- **A feature is valid or it does not exist.** `Feature` has private fields and no
  constructor: only reading a scene file makes one, through the checks in `features.rs`, so a
  tree with a crown of 200 m, or a pond with two corners, cannot be held. The file form is a
  flat struct of optional keys (`FeatureInFile`) because one YAML shape serves eleven kinds; the
  checked form is the same four things for every kind (points, size, height, kind), which is
  what a map draws and a perch generator reads. The cost: a key that does not belong to the
  kind (`crown` on a hedge) is refused rather than ignored, which a typo needs and a
  convenient file does not.
- **A fence's width is optional and is not written back at its default.** 0.1 m is a
  convention (a rail is thin), not a decision of a scene, so a scene saved by an editor stays
  as short as the one it opened. The same holds for `stay` and `speed` of `perches`.
- **A bird's perch spots are decided from the feature's id, not from the bird.** Every bird
  that uses the oak sees the same four branches (`EntityId::stable_seed`), as a real tree has
  the same branches whoever sits on them; and the app draws the same tree from the same seed.
  A seed per bird would have put each bird on branches of its own and no two birds ever on one
  tree's real twigs.
- **`perches()` is in the feature's own frame and knows nothing of the world.** The engine adds
  the scene's spawn point; this crate does not know the listener's place in the world, so it
  cannot mix the two frames up.
- **A feature is not checked against the sounds here.** Whether a bird's `among` names a feature the
  scene has, and one that offers perches, is the engine's to say, naming the sound
  (`src/config/perches.rs`): it is a fact about two sections of a file, and the engine
  already checks every other fact that crosses `sounds:` and a file it opens. This crate checks
  each section on its own.
- **An unknown key is an error.** A misspelt `colour:` or an outdated `position:` would
  otherwise be read as "not set" and the scene would silently play differently. Every part
  refuses keys it does not know.
- **An override is `None` when the scene does not set it.** "68 dB because the preset says
  so" and "68 dB because this scene says so" are different facts: the first follows the
  preset when it changes. Writing a scene back therefore adds nothing that was not in it,
  and a test checks that.
- **The crate does not read the preset.** Whether `audio:` may replace a preset's sound
  depends on what is inside the preset file, so that check stays with the engine, which
  opens it. The crate only refuses a sound that names neither a preset nor a recording.
- **A layer's place is an offset from its sound, not a place in the scene.** Pascal's model is
  Photoshop's: a sound is the folder of its layers, so dragging the sound drags its layers, and
  dragging a layer moves only it. An absolute place would have made every move of a sound a
  write to each of its layers, and undo would have had to keep them in step. The engine does the
  same sum (`atrium_core::layer_place`), so the file and what is heard agree by construction.
- **`Change::Layers` is the mix alone; places and colours are changes of their own.** Before
  layers had places, any difference in `sound.layers` was a `Layers` change and re-sent every
  layer's level. Folded in, a dragged layer would have re-sent the mix, and a new colour, which is
  heard nowhere, would have gone to the audio thread. Kept apart, each change does only its own
  work, as `Moved` and `Identity` already did for a sound.
- **The crate does not check that a layer can be placed.** Whether a generator's layers can be
  told apart is the engine's to know (rain v2's cannot: they meet in its output filter), so
  the engine refuses a place it cannot play, naming the sound and the layer, as it refuses an
  unknown layer key.
- **There is no reader for the layout before entities.** The 13 scenes in the repository
  were converted in the same change, and an engine test
  (`every_repository_scene_reads_and_names_its_sounds`) fails by name if one is left behind.

## Layout

A small crate that opts out of the default layout: it has no runtime state, no backend and
one domain, so there is no `state.rs`, `gpu.rs` or domain directory yet.

| File | Holds |
|---|---|
| `lib.rs` | The public names and `WorldError` |
| `api.rs` | `Entity` and its parts, as plain data |
| `id.rs` | `EntityId`, what makes an id usable, and a free id for a new sound |
| `entities.rs` | `Entities`: unique ids in file order, and the mapping it reads and writes |
| `changes.rs` | What differs between two versions of a scene's sounds, as the smallest changes |
| `features.rs` | `Features`, `Feature`, `FeatureKind`: the checked features of a scene, and the mapping a file reads and writes |
| `perches.rs` | Where a bird can sit on a feature: spots from the feature and a seed alone |

When the behaviours arrive (when a sound plays, how it wanders), each gets its own file in
a private directory and the planning gets a `state.rs`.

## Known gaps

- **Changes are by id, one at a time.** `Entities` can add one at the end, change one in place
  and take one out. Reordering is not offered, because nothing needs it yet: the order decides
  voices only when a scene is loaded.
- **Telemetry still speaks in voice numbers.** The scene description carries each sound's id
  and group, and the app's layer list is drawn from them.
- **Wander is not here.** They are the
  components this version makes room for.
- **Features are drawn and perched on, and nothing else.** A stream, a path, a pond and a field offer no
  perch and have no sound; what they bring (water brings frogs, a field crickets) is the
  scene builder's later steps (`docs/scene-builder-plan.md`, steps 2 and 3).
- **A feature's shape is not checked against its neighbours.** Two trees may overlap, a bush may
  stand in a pond, a fence may cross a hedge. An outline that crosses itself is taken as
  drawn (its area is counted by the shoelace formula, which a bow-tie would cancel; only an
  outline that encloses less than 0.01 m² is refused).
- **There are no commands to add or move a feature.** `Features` can be read and written, and
  nothing changes one while a scene plays: the editor step (3 of the plan's editor) adds them.
- **Perch counts are by eye.** Four spots a tree, three a bush, two a rock, one per 3 m of
  hedge or fence, one per 20 m² of reeds and per 100 m² of wood, between the limits in
  `perches.rs`. They are first values, not measured from where birds sit.
- **A generator cannot orbit.** The engine refuses `moves: orbit` on a generator preset, as
  it did before entities.
- **`size`, `level` and `facing` are not range-checked.** The engine uses them as given; nor
  is a layer's `place`, which may put a layer outside the room.
- **`facing` is a compass bearing, the engine's heading is not.** A scene file says 0 for north
  and 90 for east, as its comments always have. The engine counts radians the other way round
  from east, and converts when it builds the sound.
