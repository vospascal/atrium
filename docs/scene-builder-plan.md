# Scene builder: places that life finds

Written 2026-12-06 with Pascal. A plan, not built. It ties together the editor design in
`ui-design-plan.md` (the map, the Path tool, perches, territories), the entity idea in
`entity-idea.md` (an entity has a cause, events), the parked density and wandering idea in
`scene-density-groups-and-wandering-idea.md`, and the Boodler research (folders that move as a
whole, events that travel within a group).

## What Pascal decided

- **Two ways to build a scene, side by side.**
  - **Placing**, as now: a sound put somewhere stays exactly there.
  - **Dynamic**: you place *features* (a pond, trees, a hedge, a field) and life finds them.
    Water brings frogs, a field crickets, trees birds that land, sing and fly on.
  Both live in one scene. A placed sound can use features too (a placed blackbird hopping
  between the trees you drew).
- **2D first.** The editor is a top view in 2D; how it is drawn (vector shapes, pictures,
  icons) is open, Pascal: "doesn't have to be vector, just top view 2D". The world underneath is already 3D (every
  place has a height), so the step to a 3D view later is smaller than it looks: the data does
  not change, only how it is drawn and dragged.
- **More recordings come later, from Pascal.** Repetition is fixed by more takes, so this plan
  is about how a scene is built, not about material. Assume more takes exist.
- **Walking stays possible.** The world and the listener stay separate, so the listener can
  later move through the place: "Listen from here", then a walk along a path, then real
  walking with tracking hardware.

## Why it should help, and what it costs

It gets easier: a scene is a pond, three trees and a field instead of fifteen creatures each
tuned by hand; nothing ends up somewhere it could not be (no frog in a field, no blackbird
singing in the dark); every morning differs without tuning; walking makes sense because
everything is somewhere.

It gets harder: less direct control, "why is there no frog?" is harder to answer, more must be
built before anything is heard, and tuning moves from the scene to the rules ("how much do
frogs like water?"). The answers below are built in from the start:

- **Placing never goes away**, and anything the dynamic side decided can be **pinned** to keep it.
- **What was decided is always visible**, with its reason: "frog: at the pond's edge, dusk, warm"
  or "no frog: too cold".
- **Grow into it.** The first step is perches only; nothing appears by itself until step 3.

## The model

### Features: what you place

A feature is a shape on the ground (a point, a line or an area) with a height, a kind and an optional sound of its own.

| Shape | Examples | What it offers |
|---|---|---|
| Point | tree, bush, rock, post | perches at heights (a tree from 2 to 8 m) |
| Line | hedge, stream, fence, forest edge | perches along it, a route to travel |
| Area | pond, field, wood, reeds | a territory to live and wander in, an edge |

- Some features sound themselves: a stream (the river generator along its line), a tree in
  the wind, a field's grass (the soft wind's rustle). That is an ordinary sound the feature
  carries, placed by the feature.
- **A feature is also a group.** It is the folder of whatever lives in it (Boodler's "folders
  that move as a whole"): move the hedge and its birds move with it. And it is the first reach
  of an event: the birds in one hedge hear each other first.

### Kinds: who comes

A kind (blackbird, frog, cricket, skylark) already has takes, a rhythm and conditions it
follows (`sources/creatures/`). Dynamic placing adds where it lives:

- **frog:** the edge of water; dusk and night; warm
- **cricket:** inside a field; warm evenings
- **blackbird:** high perches in trees; by day; flies between trees
- **dunnock:** low in hedges
- **skylark:** above an open field, singing as it climbs to 30–100 m

Written once per kind, as data next to the preset, with the published behaviour it comes from
(as the levels already cite Brumm et al.), not a guess.

### Visitors: what the dynamic side decides

Given the features, the kinds the scene allows, the time, the weather and a seed:

- **who is present** and how many, drifting slowly between limits (the density idea's noise
  walk), within a limit per kind and within the engine's **16 voices**;
- **where each one is**: which perch, which stretch of edge, where in the field;
- **when it moves on**: rests, flies to another feature (the route between two perches is
  worked out, not drawn), or leaves.

**The decision is pure.** A small crate with no audio answers "who is where, doing what, from
when", as `crates/recipe` answers "which chord, from when". It is tested without a device: the
same seed gives the same morning; no frog is ever away from water; at most 16 voices; a
blackbird never perches higher than its tree. The engine plays what it decides, as it plays a
placed sound today, so the dynamic side adds no second way of making sound.

## The editor

Built on the existing map (`examples/compose-scene/.../editor/EditorMap.kt`, `MapDrawing.kt`,
`MapGestures.kt`), which already drags sounds, shows the block and the listener.

- **Feature tools**: Point (click), Line (click points, double-click ends), Area (click
  points, closes on the first). Drag a point to move it, drag a vertex to reshape.
- **Height** is a number in the inspector (a tree's top, a perch range), and a small label on
  the map. A tilted 3D view comes later.
- **A ground picture** under the map is optional: a drawn plan or a photo, scaled by clicking
  two points and typing the real distance.
- **What the dynamic side decided** is drawn too, in a lighter style: each visitor where it is,
  its route when it flies, and its reason on hover. Pinning one turns it into a placed sound.
- Everything stays a command (`crates/session`), so agents and the CLI can build a scene the
  same way, and undo works.

### The look (decided 2026-12-06)

Pascal wants it to look good, and chose from reference sheets of landscape-architect top-view
trees: **painterly, watercolour top views**: crowns built of layered leaf clumps, a lit side and a
shade side, a soft cast shadow, autumn colours. The references themselves are stock pictures
(watermarked) and are a style guide only, never assets.

- **Drawn in code, procedurally**, in the app's Compose/Skia drawing, not painted pictures and not
  Blender renders. A prototype in the conversation (clumps lit from the top left, offset shadow,
  season and wind sliders) convinced him. Code is the only way that stays alive with the sound:
  every tree unique from its seed, swaying with the scene's wind, turning with the season, its
  shadow following the sun.
- **To build:** a watercolour texture (paper grain, soft bleeding edges, pigment pooled at rims)
  as a small Skia runtime shader; leaf clumps per kind (round lime, feathery birch, spiky pine,
  flowering hedge), each with its palette; shadows long in the morning, short at noon, gone at
  dusk, from the scene's daylight; water with layered washes; a field as stipple.
- **Movement is part of the look:** crowns sway with the wind condition, a ring goes out when
  something calls, birds fly between features, the map darkens towards dusk.
- Painted pictures may still come for what code draws badly (a house, a bench), with a clear
  licence.
- Blender stays out: it pays only with a 3D scene, and a 3D renderer is how the project drifted
  into the voxel engine before (2026-11-17 reset).

### A filled site, not things on paper (Pascal 2026-12-06)

With the first assets done (trees, pond with edges, brook, rock), the map still read as small
things floating on empty paper. Pascal: "its about the positioning and how to draw it .. should be
like looking at the drawings i send you they dont have white background spaces or fields that are
smaller then .... so positioning and perspective ... very important". His references were garden
and park plans (a playground park, a hand-coloured courtyard, two dense watercolour gardens with a
winding stepping-stone path). Drawing each asset better did not fix it; what those plans share is
how the ground is used:

- **No bare ground.** A scene is a site with a boundary, and every square metre inside it is a
  surface: lawn, meadow, path, planting bed, paving, water. Ground nobody placed anything on is
  drawn as the site's default surface (lawn or meadow), never as paper. Outside the boundary the
  map is muted.
- **Dense and touching.** Planting fills everything up to the paths and lawn edges: round shrubs,
  conifers, flowering perennials and grasses in many sizes, packed so they touch. Trees stand at the
  edges and corners at their real 8–12 m, overlapping each other and the surfaces.
- **A backbone.** A path (stepping stones, gravel, paving) leads through the site and to its places
  (the pond, a bench); beds line it; lawn or meadow fills the open part.
- **One view, one scale.** Straight down, everything at its real size beside everything else, one
  light from the top left with short shadows. His cave-map reference (Watabou's generator, a style
  reference only) shows the scale: a vegetation mass is hundreds of small crowns of about one grid
  cell each, overlapping, with a dark halo at its foot; water runs under the crowns at its edge; a
  faint grid tells the metres. The site fills the frame, so every unit is small beside the whole. Far off, detail drops without changing what a thing
  looks like (the pond at map zoom is the pond close up, not a plainer one).

Sketched before building, outside the app (Pascal: "sketch it"): `docs/sketches/meadow-map-filled.png`
is the meadow scene at real positions, zoomed to about 40 m across, fields and hedgerows filling
the land and the approved water ("Yea that looks better"); `docs/sketches/field-kinds.png` is crop,
cut hay, wildflower meadow and damp pasture at 20 × 20 m ("Looks good for now"). The `.html` beside
each is the canvas script that drew it. The water's drawing was right all along; what was wrong
was its scale and placement.

To build, one asset at a time with a picture each, as the first assets were:

1. **Site and default ground**: the scene's boundary and default surface in the world crate; the
   map fills the site and mutes outside it.
2. **Surfaces** as feature kinds: meadow (the field, grown to fill large areas), lawn with a crisp
   edge, path (stepping stones, gravel), planting bed (soil packed with plants), paving.
3. **Scale and overlap**: trees and bushes at real size, free to overlap surfaces and each other.
4. **Recompose the meadow scene** as a garden plan: a framing edge of trees and hedges, the pond
   with a path to it, beds and meadow filling the rest; birds keep perching where they do.

Pascal then approved two more sketches, `docs/sketches/edges.png` (hedgerow, wood edge, post and
wire with a gate, dry stone wall, field path with a stile, split rails: "Yes like an fence or
something can help as well make it feel nature open and nice") and
`docs/sketches/meadow-map-with-edges-wide.png`, the meadow laid out with them. **Built
(2026-12-06), one asset at a time with a picture each, all approved:**

- **Field covers.** A field says `cover:` meadow (the default), crop, hay, pasture or damp, each
  drawn in its own `Cover*.kt`. Big fields draw only their visible cells and fewer marks zoomed
  out (`CellGrid.kt`). Sides stay straight; corners round only 0.4 m, since rounder corners left
  paper showing where three fields meet.
- **Hedgerows** swell, thin and wander, with a tree standing in them every 20-odd metres.
- **Fences** say `style:` wire (the default), rails or wall, and `gates: [metres along]`.
- **Wood edges**: shrubs a few metres out from the canopy over a verge of rank grass.
- **Paths**: a new `path` kind (a line, 1.2 m wide unless it says). Where one crosses a hedge or
  a fence the map leaves a stile, unless it goes through a gate there.
- **The meadow** (`scenes/meadow-birds.yaml`) is laid out as the wide sketch: 25 features, fields
  running past what is heard (±45 m) so the map is land to its edges. The birds and their perches
  are the ones they had; the meadow goldens came out identical.

Then, from Pascal's Dutch reference maps (heath, floodplain, creek valley: "i like the grass like
texture"), **built 2026-12-06/07:**

- **Rough and heath covers.** Rough is tussocky grass with sand showing; heath is rough ground
  with drifts of heather in clumps and a pink haze that thickens zoomed out.
- **Every cover textured.** All covers share one ground texture (`GroundTexture.kt`): soft
  blots of darker and lighter ground plus fine grass strands, which run along the rows in a crop.
  Each cover keeps its own marks on top (flowers, tufts, windrows and bales, rush tussocks and
  puddles). Every cover's palette list starts the same way (ground, two mottle tones, strand
  colours), so the texture reads them all alike.
- **A dirt track**, not a drawn line: a path wanders a little either side of where it is laid,
  sandy with a darker worn edge, footprints and grass leaning in from both sides.
- **Water like the reference river**: the old net of ripples read as tiles, and wave marks along
  the current read as rain. A stream now has a few short curved marks lying across the current,
  and wide water (6 m or more) is a deeper teal all over. Where a path crosses a stream the map
  lays a ford of stepping stones.

- **A heath at the forest edge** (`scenes/heath-edge.yaml`), from Pascal's reference
  `docs/sketches/bos-heide-map.png`: heath round the listener, a forest across the north-east
  with a track along it, lone pines and birches, gorse, an erratic stone and a heath pool. A wood
  too big for its 150 crowns now gets fewer, larger ones, so it reaches its far side.
- **Tree forms**: a tree says `form:` broadleaf (the default), pine (dark blue-green tufts at the
  ends of bare limbs) or birch (a light, airy crown of small pale leaves with fine twigs).

The windy software frame is now about 193 ms, so the next asset that costs drawing time has to
pay for itself.

Cost learnt on the way: the wood grew from a 10 m copse to a corner of 30 × 35 m and took a
software frame from about 65 ms to 220 ms. Crowns off the canvas are now skipped, and the
undergrowth and shadows of crowns deep in a wood are not drawn, since both fall under the
neighbouring crowns. Crowns deep in a wood also get fewer clumps. A frame is back to about 145 ms
(calm) and 185 ms (windy) in software, under the test's 200 ms but not by much.

## Order

Each step is something you can hear.

1. **Features on the map, and perches.** Point, line and area features with heights, saved in
   the scene file, drawn and edited on the map. The four meadow birds you already placed hop
   between the perches of three trees and a hedge: sing on one, fly, sing on another. **The
   test:** does "place things and life uses them" sound more alive than four fixed points? If
   not, we stop here and still have perches.

   **Built, engine half (2026-12-06, step 1a).** Not yet heard by Pascal; the map drawing is the app half below.
   - **Features in the scene file.** An optional `features:` section of ten kinds (tree, bush,
     rock, hedge, fence, stream, pond, reeds, field, wood), checked on reading with errors that
     name the feature and the field, saved back unchanged (`crates/world/src/features.rs`, the
     table of ranges is there). Coordinates are in the frame a sound's `place` is in.
   - **Perches.** Each kind that can be sat on offers spots worked out from the feature's id
     alone (`crates/world/src/perches.rs`): a tree's inside 0.8 of its crown at 0.55–0.95 of its
     height, a fence's on top, and so on; streams, ponds and fields offer none.
   - **A bird that hops.** `moves: { perches: { among: [...], stay: [20, 60], speed: 8 } }` on a
     voice that rests between takes. It starts on the spot nearest its `place`. The plan decides,
     ahead, from a generator of its own: a stay, a take-off after the utterance it is in ends
     (plus 0.5–2 s), a spot of another feature weighted 1/distance or, a quarter of the time,
     another spot of the same one, and a flight along a shallow arc at `speed` (`src/plan/perching.rs`).
     It never utters in the air: the next utterance comes 0.5–1.5 s after landing. Same seed,
     same flights; moving the scene to another moment puts the bird where the plan says it is
     then. The audio thread's voice eases along the arc and lands exactly on the spot
     (`crates/core/src/flight.rs`, `src/audio/voice_node.rs`); telemetry carries its position.
   - **For the app.** `SceneDescription.features` (id, name, kind, points, size, height, and a
     seed from the id for drawing each tree differently) in the frame the sources are in.
   - **`scenes/meadow-birds.yaml`** now has three trees, two hedges, two bushes, a rock, a
     fence, a pond, a brook, reeds, a patch of field and a small wood; its four birds perch among
     the ones that suit them. The three meadow-birds goldens were blessed (the birds start on
     their nearest spot).
   - **Left for the map and the next steps:** drawing and editing features (no commands add or
     move one yet), a bird's `place` being only where it starts, the numbers (stay 20–60 s, speed
     8 m/s, spots per feature) being first values by ear, not measured.
   **Built, app half (2026-12-06, step 1b).** Drawing only; not yet seen by Pascal in the running app.
   - **Every feature is drawn on the editor's map** in the decided look (`examples/compose-scene`,
     `atrium.app.features`, `editor/FeatureLayer.kt`): crowns of 30 to 70 layered leaf clumps lit from the top left,
     faint cast shadows, ponds in four washes, a stream band, reeds and fields as strokes and stipple, rocks,
     fences, hedges as rows of crowns, woods as many crowns over a wash. One file per kind; all randomness from the
     feature's seed. Details and the decisions that look wrong in the app README, "Features on the map".
   - **A Skia runtime shader was possible** from `commonMain` on desktop and iOS (as the ink does it), so the paper has a
     warm mottling and a grain; painted once as a tile, since per frame it cost 90 ms of a 95 ms software frame.
   - **Wind and daylight are readable** (`conditionsAround`), so crowns sway with the wind (4 % of a radius, 12 % per
     clump, with the square root of the wind so a breeze shows) and shadows shorten and fade as daylight falls. The sway
     clock runs only while there is wind and the scene is not paused.
   - **Each feature is a node** `map.feature.<id>` with its name. The first framing of the map now takes the features
     into account, so a far wood is on it.
   - **The player's 3D map draws no features**: it is an isometric view, and the crowns are drawn from above.
   - **Ponds and brooks have an edge** (2026-12-06, after Pascal's reference pictures): `edge: [boulders, grass, reeds, beach]`
     in the scene file, boulders when left out; the shore is cut into stretches of 2.5–6 m that take the choices in
     turn, each fading into the next. Teal water, a soft off-centre deep, a Voronoi net of light. Each kind is also
     drawn alone (`asset-<kind>.png`), to be judged one at a time before they meet on the map.
   - **Not done:** selecting, dragging and adding features, labels and heights on the map, the loudness layer lying under the
     features, a look at the GPU frame time and at iOS.

2. **Feature sounds.** A stream line that runs water along itself; trees and grass that sound
   in the wind.
3. **Kinds that come.** Each kind says where it lives; visitors arrive at the right features,
   drift in number and leave, within 16 voices. Frogs at a pond is the example.
4. **Events.** Neighbours in one feature answer each other; a fright (thunder) silences a
   feature and they come back one by one. Reach by feature first, then by distance.
5. **The listener on a path.** "Listen from here", then a walk along a drawn path. Drawn paths
   also carry things that are not alive (a cart on the lane).

## Open

- Is a feature's kind a closed list (tree, hedge, pond, field…) or data, so a user can make
  "reeds"? Data is likelier, with a closed set of shapes.
- How do kinds and features meet: the kind says what it likes ("water edge"), or the feature
  says who it invites ("pond: frogs, ducks")? The kind saying it keeps features plain.
- 16 voices: when the scene wants more visitors than voices, who gives way? The nearest wins,
  or the loudest at the listener?
- Distance for events: does a bird answer only what it could hear at its own place? Truer and
  more work; feature-first is the start.
- Is the listener an entity, so frogs fall silent when you walk close? (Already open in
  `entity-idea.md`.)
- Speaker mode: features far outside the block are heard through the open block's edge, as
  every sound is. Nothing new, but worth hearing on 5.1.
