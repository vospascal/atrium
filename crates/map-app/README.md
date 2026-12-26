# atrium-map

A desktop app (macOS first) that shows the hex-tile landscape of `atrium-tiles` in a window, seen at an
angle with real perspective over ground that really rises (the generator's heights, in metres, no
exaggeration) and trees that stand on it, and lets a person lay tiles on it by hand, starting from one tile if they like. It is the first two steps of `docs/map-creation-plan.md`: the blueprint in a window, and placing by
hand. Sound is off unless asked for ("Sound"). No game engine, no UI toolkit: winit for the window, wgpu for the
drawing, resvg to turn the generator's SVG into a picture. ("Blueprint" is the page's picture of the map,
the generator's drawing as the window shows it; the session and the worker still say so.)

```text
atrium-map [--start <columns>x<rows> | --blank [<kind>]] [--coast dutch|chalk|cornish] [--seed <n>] [--file <path.map>]
           [--timings] [--threads <n>]
atrium-map --picture <out.png> [--size <w>x<h>] [--scale <f>] [--view <east>,<north>,<metres across>]
           [--tilt <degrees>] [--turn <degrees>] [--pointer <east>,<north>]
           [--paint <row>,<column>=<kind or tool>]... [--choose <kind or tool>]
           [--no-generated-path] [--way <kind>=<east>,<north>:<east>,<north>[:...]]...
           [--unrefreshed | --patched] [--seams]
```

`--picture` draws one frame offscreen with the window's own drawing code and writes a PNG. It is how the
app is looked at without a screen, and how a close view, a retina scale (`--scale 2`) or a painted state is
checked. It does not go through winit, so input is not covered by it. `--patched` draws only the pieces
whose fingerprint the `--paint`s changed, then draws every chunk again from its piece and says how the page
differs from that (it must not: 0 of 255 in 0 pixels); with a `--view` it also has the detail rest
before the edit and draws it again after, as the window's thread does. `--seams` (top view, `--tilt 0`)
draws the frame twice, once from the chunks and once from the generator's whole drawing in one piece, and
says how far they differ (the chunks' pixels, their gutters, the frame, and at a close view the detail),
overall and within 2 px of a border. It draws no trees and takes the crowns out of the whole drawing (see
"Trees that stand"). `--way footpath=12.3,-30.5:18.2,-34.0` draws a path after the paints (kinds `footpath`, 1.4 m,
and `track`, 3 m; any number, in order) and `--no-generated-path` erases the path the generator makes first: the
same as the `way` and `erase_way` tools ("Drawn paths"). `--view` is the point looked at and the metres of ground across the
map area at that point; the window starts tilted 50 degrees, north up, with the whole map in view.

`--coast` says which coast the start map is, for the window, a picture, `mcp` and `call` alike: `dutch` (the
default), `chalk` (downs, a white cliff with a bay and ledges, a haven) or `cornish` (slate cliffs, a headland,
coves, a wooded creek). The rules are the generator's (tiles README, "Start maps"); the `P` key's command names
the coast when it is not the Dutch one. The size, coast and seed are the app's to start with; the `start` tool and
the `M` and `C` keys make another start map in a running window ("Another start map", below).

### Controls

Pascal's own choice (2026-12-10), not the first design (which had a right-drag turn and zoom about the
pointer). **None of it has been tried by hand**: the logic is tested (`gesture.rs`, `camera.rs`,
`screen.rs`), the window was only started.

- Left drag turns (sideways) and tilts (up and down) the camera round the point looked at, which stays
  in the middle of the map area. Middle and right drag move along the ground: the ground that was under the
  pointer at the press stays under it, at any tilt and turn; above the horizon, where the ray meets no
  ground, the point looked at moves by the pointer's distance at its own scale.
- The wheel zooms and so does a pinch, about the point looked at and not about the pointer.
- On a trackpad two fingers move along the ground, with Option they turn and tilt, and turning the fingers
  turns the view; `T` is between looking straight down and the tilted view.
- **The bench's window has the same controls** (`camera_input.rs`, one implementation for both windows,
  2026-12-13). It had its own and they drifted: a trackpad's two fingers zoomed in the bench, and it could
  not move along the ground at all (Pascal). The bench paints nothing, so its left button is only a turn.
  The walk is in both too (2026-12-25, Pascal): `E` and the arrows as in the map's window. Looking at the
  map the bench's arrows are its clock's (step the time, slower and faster); walking they walk, and the
  clock is then moved with the space bar only. The bench has no person's button: it draws no panels.
- **A click on the chosen row of the palette chooses none** (`Session::row_clicked`, 2026-12-17, Pascal: "can
  you also allow deselecting the option"). The session's choice is an `Option`: with none, a click or a stroke
  on the map changes nothing, no tile lights up under the pointer and no place past the rim is offered, so the
  map can be looked at without a kind in hand; the title says "nothing chosen". A click on any row chooses
  again, and Alt + left still takes the kind under the pointer. `choose {"choice": "none"}` is the same from
  a tool. `paint` and `--paint` take a row as before: what to paint with is never none.
- **The scale is in the bottom right corner of the map** (`scale_bar.rs`, 2026-12-11): a line with the
  metres of ground it stands for, and a `+` over a `-` that step the zoom, half or twice the ground across
  for a click. The line is always 120 logical pixels long and its number says how many metres of
  ground that is (114 m, 23 m, 4.7 m), so the number alone says how far in the map is seen from: it was the
  longest round number of metres that fitted, its length and its number both changing, and Pascal could not
  say how far he was zoomed in ("keep the bar this size but change the meters zoom", 2026-12-17). Over that
  number the panel says **how far over the ground the eye is** ("above ground 225 m"; Pascal the same day:
  "can we in the zoom meter thing also show distance to ground?"): the camera's height over the ground at
  the point it looks at (`Screen::eye_above_ground`), which looking straight down is the distance to that
  ground and tilted is less than it; it is the height the birds' level is a share of. Walking the panel says
  the eye's height instead. `view` answers it as `scale.eye_above_ground`. The panel's picture is drawn again
  when either number's text changes, 0.5 ms (measured, at twice the pixels). The line's is the scale **at the point looked at, across the screen**: a tilted view has no one
  scale, and the ground nearer than that point is larger than the line says. The same thing as a tool:
  Over the + and the - is a button of its own that shows the whole map again (the map app's stack, Pascal
  2026-12-13): the page fitted from the tilt and the turn the camera has, the way back after a walk across it;
  the `0` key does the same, as it does in the bench.
- **Walking** (Pascal 2026-12-13, from Google Maps' Street View): the camera can be a person standing on the
  map, the eyes 1.9 m over the ground there (`Camera::walking`), looking level (tilt 90) or up to 30 degrees
  over it, and seeing 3 km. It is the same camera with the eye put at the standing point instead of a distance
  back from it, so everything that draws from a camera draws it; the depth of field is off, as it is a
  model's on a table. Set from `view {"walk": true}` (a walk starts 5 degrees below level, a view from it
  comes back at the lowest tilt), `screenshot {"camera": {..., "walk": true}}` and `--walk <east>,<north>`.
  In the window the person is the top button of the stack (Pascal, 2026-12-13: dropped like a map app's pin). Pressed,
  it goes dark and a small circle follows the pointer over the ground (`pin.rs`, a pin's 18 logical pixels whatever
  the zoom, drawn over the grass); a click on the map, or letting the button go there after dragging it off, stands
  the person on that spot; Escape or the button again does not. `--placing` with `--pointer` draws the circle in a
  picture. The `E` key stands them under the pointer at once. The button again, `E` or `T` is the map round where
  they stand. Walking, the arrows walk at 6 m/s, about
  four times a person's pace (1.4 m/s, Bohannon 1997), which was far too slow across the map (Pascal), and turn at 60 degrees a second, with Shift three times as fast (`walk.rs`,
  moved every frame by the time since the last); a drag looks round with the world held under the pointer, the
  wheel, a pinch and two fingers walk; the eyes follow the ground. The panel says the eye height in place of a
  scale, which from eye height there is none of. Over the horizon is a drawn sky (`sky.rs`): bands of window
  triangles behind the world, from a pale haze at the horizon to a soft blue from 45 degrees up, by the elevation of
  the camera's ray through each band (`frame.look`'s `sky_horizon` and `sky_zenith`, live with `world {"look"}`).
  Below the horizon, past the edge of the land, the haze goes on. Only walking: from above the map lies on its paper.
  The sky follows the hour (Pascal, 2026-12-13): four pairs of colours in `frame.look`, the day's, the low sun's,
  the dusk's and the night's, mixed by the sun's elevation, with the night from the end of nautical twilight (-12
  degrees, as the light's) and the others by eye inside civil twilight and the golden hour. The light's tint, which
  darkens the land as the eye adapts, is taken off the sky in the passes' compose (where nothing was drawn): a
  sunset's sky is far brighter than the land under it, and tinted it came out grey. The far land fades into the
  horizon's colour with its distance, and past the map's edge the land and the sea go on ("Land past the map's edge, and
  the haze of a walk"). While walking the spare hexagons a tile could be
  painted on are not drawn: from eye height they were white wedges where the land goes on.
  `view` takes `zoom: "in" | "out" | "whole"` and its answer has `scale` (`says`, `metres`, `pixels`). The buttons
  and the panel with the number are one picture, drawn again only when the number changes (a millisecond,
  on the window's thread); the line is three rectangles of the frame. Both are drawn **over the finished
  frame** (`Draw::Over`), after the depth of field and the occlusion: drawn with the rest, a close view
  blurred the buttons, since the passes take everything in the map area for ground. The panel with the
  number is the map's for a press (a stroke may begin on it); only the three buttons take a click. The bench
  has no scale, as it has no palette. The `+` and `-` **keys** are still the wind's.
- The left button also uses the tool. **A press that moves no more than 4 logical pixels is a click and
  applies the tool once, where the pointer is when the button comes up; past 4 it is a turn and applies
  nothing, and stays a turn if the pointer comes back.** The tool cannot be applied at the press, because
  nothing yet says whether it is a click or the start of a turn; painting a tile on a press that then
  turned the map is the worse mistake, and a hundredth of a second later on a click is not noticed. 4 is
  more than the shake of a hand pressing a button and less than a deliberate drag; it is in
  `gesture::CLICK_SLOP_LOGICAL_PIXELS` and measured in logical pixels (times the scale factor on a retina
  screen). Shift with left drag paints a stroke (once per tile, along the line between pointer reports),
  so many tiles are still one gesture and one step of undo; Alt with left picks the kind under the pointer.
  The decision is `gesture::Gesture`, pure.
- A wheel (`LineDelta`) zooms. A trackpad's two-finger scroll (`PixelDelta`) moves along the ground; with
  Option it turns and tilts; a rotate gesture turns; a pinch zooms. `T` goes between the top view and 50
  degrees looking at the same point. `L` goes between things drawn by their size on the screen and everything in
  full ("Drawn by size on the screen"), and `Q` steps the quality, low, medium, high ("Quality"). `R` steps the share of the pixels the world is drawn
  at ("The world at fewer pixels"), and `U` turns vsync off and on. The **Layers** button in the bottom left corner of the map opens a panel of
  what the map shows, as a map app's layers are (Pascal, 2026-12-13): the look (everything), the ground (the look's painted
  ground without what grows and stands on it), the drawing (the generator's SVG as it is) and each debug view ("Three layers of the same
  map", below). A layer is
  the switches the keys and the `world` tool have, not a mode of its own: choosing one sets them (`Layer::change`), and
  the button shows what they read back as (`Layer::of`), so `G` turning the grass off is seen in it too. The same from
  the tool (`world {"layer": "drawing"}`, whose answer says the layer) and with `--picture` (`--layer flow`). `G` turns the grass and its flowers on and off ("Grass and flowers"),
  with shift the painting of the ground (`world {"ground_paint": false}`, `--no-ground-paint`),
  `H` moves the day's clock to the next whole hour, the sun and the tide together, from noon, and shift-`H`
  gives the drawing's own light back; `T` runs or stands the clock and shift-`T` steps its speed ("The day's
  clock", below). `Y` turns the sound of the map on and off, with shift it goes from headphones to the 5.1 and back ("Sound", below), `J` turns the timber on and off, the fences, gates, stiles and bridges ("Timber", below), `W` turns the living water (below) on and off, `D` goes to the next debug view of the water ("Debug views", below), `F` steps the depth of field and `O` turns the occlusion on and off ("Passes over the frame"). The wind
  of the world (below) has four keys: `+` (or `=`) and `-` step its speed along the Beaufort scale, to the
  middle of the next force up or down (0, 0.9, 2.45, 4.45, 6.65, 9.35, 12.25, 15.45, 18.95 m/s for force 0 to
  8), and `,` and `.` turn the direction it comes from by 22.5 degrees anticlockwise and clockwise. Shift is
  not asked. The title says the wind while the water lives. `K` steps the cloud cover, clear, few (2 oktas),
  scattered (4), broken (6) and overcast (8), and shift-`K` goes back ("Weather and clouds"). What a key sets of
  the wind and the weather is held at that; `X` lets go of all of it ("The weather over time"). `Z` holds a
  thunderstorm over the map and lets it go again ("The thunderstorm"); with Cmd it is undo, as ever.
- **The title says how fast the window draws** (2026-12-13, `frame_rate.rs`): frames a second, the mean time
  from one frame to the next and the worst of them, over each half second of frames, as `84 fps (11.9 ms a
  frame, worst 25.6)`. The window draws only when something changes, or every frame while living water is in
  sight, so a gap of more than a quarter of a second is the window resting and starts a new count; presenting
  waits for the display, so the count is at most its rate (120 here). The `world` tool says the same reading
  as `frames` (left out headless).
- No spot is shown under the pointer while a drag is turning or moving.

### Three layers of the same map (2026-12-26)

Pascal: "we still need the old one as well so just introduce that back as a separate data layer". The `drawing` layer had
become the look's ground: the shader that lays the drawing on the relief is the one that paints fields, heath and rock over
it, so every ground that got a look took its contour lines out of the layer that was there to show them.

- **`drawing`** is the generator's drawing on the relief and nothing else: flat colours, its own shade of the slope, contour
  lines and heights. It is one switch, `Screen::set_ground_paint(false)`, and a pipeline of its own (`drawing_main` in
  `shader.wgsl`) that reads the picture and returns it. Not a branch in `water.wgsl`: what the look grows next cannot get
  into a shader it is not in.
- **`ground`** is the painted ground without living water, plants, trees, timber, birds, animals or occlusion. The
  landmarks stay in it: they have no switch.
- **The painting has its numbers whether the water lives or not** (`Draw::GroundPaint`). They came with the living water
  before, so with that off from the start every colour of `water.look` was 0 and a wood's floor was black.
- **`drawing` has its own light, on a clear dry day**, whatever the hour and the weather are set to: an evening's
  colour, a cloud's shadow or wet ground is painted over the drawing as much as a field is. The controls keep what they
  were set to, for the look. It has no landmarks: a landmark stands on a painted footing.
- **No drawn trees in it.** The generator draws the crowns only in its whole-map SVG; the pieces the app draws leave
  them out, since they stand. A wood is its flat colour and its edge.
- **How near the lines are read** (a window 1440 wide, from above): everything at 300 m across, the index lines and their
  numbers to about 600 m, hardly any of it with a whole start map in sight. On slate the brown of the lines is faint and
  the numbers carry it.
- **The check finds the class** (`the_drawing_layer_is_the_generators_drawing`): three seeds of each coast from straight
  above, at an evening hour in a shower, each pixel's ground looked up in resvg's own picture of the generator's SVG. It
  fails on a shade of 3 per cent over one field of 75 m, and tries that itself.
- **What it costs**: `clouds-over-mixed-land-tiles` at 2560x1720 is 1.3 ms a frame in `drawing` (0.4 on the GPU), 3.7 in `ground`
  (2.7) and 9.8 in the look (8.5). A chunk shown only in `drawing` needs its picture and its mesh (place and picture
  coordinate); not the water's fields and cover, the plants' field, the trees' stand, the timber or
  the mesh's marks for the painting. All of them are still held: letting them go for far land is in `docs/work-queue.md`.

## How it is built

Decisions are pure and tested without a window or a GPU; the window and the GPU do what they decide.

| file | decides |
|---|---|
| `camera.rs` | the camera: perspective projection of the ground, the ray of a pixel, pan, zoom, turn, tilt, limits |
| `sight.rs` | the part of the ground the screen sees, as a convex polygon (the hull of the screen's corners on the paper and on the highest ground); which chunks it touches |
| `terrain.rs` | the ground: a mesh for each chunk from its `Ground`, the height at a point (the same triangles), the ray against the ground |
| `even_ground.rs` | the few large triangles a chunk is drawn with where its ground is level and the same all over (a sea) |
| `far_ground.rs` | a far chunk's ground as few triangles: which samples are its points at a level, the triangles, and which of them lie at a side beside each neighbour |
| `grounds_gpu.rs` | the chunks' ground on the GPU: the one mesh each chunk holds, at the level it is drawn at, made on worker threads when that changes |
| `trees.rs` | the trees: an instance for each, the shadows, the shapes every tree is an instance of, the light |
| `trees.wgsl`, `trees_shader.rs` | how a tree is drawn: its trunk, its crown as a ball in three flat tones, and seen near as the sketches' trees are, clumps of leaf rosettes on a branching trunk, as a pine, flat pads high on a bare trunk, as an apple tree, a crown with apples on a thick trunk, as a birch, small clumps along a slim white trunk, as an alder, clumps along upright limbs on a trunk with spreading roots, or as one of the 27 trees of Pascal's reference sheets and pictures, the general tree drawn from its species' row (`tree_species.rs`: a leader or limbs, the crown's outline, clump size, how ragged, how dark inside, tiers for a conifer, leaves hanging in strands for a weeping willow, bark); every trunk one smooth curve flaring at its foot, in three tones with bark lines (`docs/plant-and-tree-shaders.md`); the constants written in front of it |
| `ground.rs` | a chunk's heights as the app holds them (`Ground`), made from the generator's `Heights` or from a function, so that a scene written by hand has a ground too |
| `land.rs` | what comes with a chunk: its ground, its trees and its water field |
| `sound/` | the map heard: the air where one stands (`sky.rs`, pure), what to tell the engine (`plan.rs`, pure) and the engine told it (`host.rs`); "Sound" |
| `gusts.rs` | how hard the wind blows round a place at a moment, in the gusts that are drawn (pure); "Sound" |
| `waves.rs` | the water's physics, pure: wavelength, speed and shoaling of a swell over a beach, where it breaks, how long it takes to reach the shore, ripples |
| `water_field.rs` | a chunk's depth, flow and kind as a texture, gaps filled; where water is in it |
| `water_picture.rs` | where the shader paints: the generator's water drawing with what is over it taken out |
| `shaders.rs` | **the list of shaders** (`LIST`): each one's files, the one place that joins them into the text the GPU gets, and the check that naga accepts it |
| `water_shader.rs`, `water.wgsl` | the water's constants written from `waves.rs`, and the water's own WGSL |
| `bench/` | the shader bench: scenarios, faked scenes, the window with live reload, the approved pictures, the sheet and the profile of a frame (see "Shaders and the bench" and "What a frame costs") |
| `looks.rs` | which looks a chunk's ground and tufts have, and the few versions of the two shaders (pure) |
| `look_pipelines.rs` | those versions' pipelines, built on a thread of their own as chunks in view need them |
| `tufts_gpu.rs` | the frame's tufts, made and listed in a compute pass before they are drawn: the jobs and runs (pure) and the buffers |
| `pass_timer.rs` | the GPU's own time for each render pass of a frame, while profiling only (see "What a frame costs") |
| `rim.rs` | which sides of which tiles are the map's rim: the one rule the walls are made from |
| `walls.rs` | the soil walls along the rim: triangles from the rim and the terrain |
| `gesture.rs` | what a press is: a click, a turn, a stroke, a pick or a grab |
| `frame_rate.rs` | how fast the window draws, counted over half a second of the frames it presents, for its title and the `world` tool |
| `camera_input.rs` | the camera's share of a window's input (drags, wheel, trackpad, `T`), one implementation for the map's window and the bench's |
| `spots.rs` | the empty places that touch the map: the one rule shared by the pale hexagons and the tool |
| `screen.rs` | what a scroll, pinch, wheel or grab means; which chunks, detail and palette are current |
| `chunks.rs` | the page as chunks, one for each of the generator's `Piece`s: their ground, which touch a rectangle, the order to draw them, and where a piece's drawing goes in a picture of a region (`transform`, here and not in `piece_draw.rs` so that the water's picture can use it without the two modules needing each other) |
| `plan.rs` | from two lists of fingerprints, which pieces to draw and which chunks to drop |
| `shown_page.rs` | which chunks of the window are in, whatever order they arrive in |
| `extent.rs` | the ground the page covers, from the map's tiles |
| `scene.rs` | the frame as an ordered list of draws: the ground, the walls, the pending hexagons draped on the ground and the spots in the world, the palette in pixels |
| `session.rs`, `tool.rs`, `stroke.rs`, `history.rs` | what a gesture changes, the refresh bookkeeping, undo |
| `detail.rs` | which chunks get a sharper picture and how sharp, the memory budget, what to ask for and what to drop |
| `palette.rs`, `palette_svg.rs` | the rows and the SVG they are drawn from |
| `by_size.rs`, `tree_forms.rs` | what is drawn of a thing by its size on the screen: whether, its thin parts, which form; and the trees, the first kind: their forms, their sizes largest first, what is drawn of a chunk's |
| `scale_bar.rs`, `scale_bar_svg.rs` | the scale in the corner: the metres its line stands for, where its buttons are, a step of the zoom; and its picture |
| `layers.rs`, `layers_svg.rs` | the layers' button in the bottom left corner: the layers (the look, the ground, the drawing, each debug view), what choosing one changes, where each button is; and its picture |
| `command_line.rs`, `shortcut.rs`, `page_frame.rs` | argument parsing, key shortcuts, the frame of the whole drawing (`--seams` only) |
| `renderer.rs`, `gpu.rs`, `offscreen.rs`, `app.rs`, `workers.rs`, `pipeline.rs`, `piece_draw.rs`, `parallel.rs`, `rasterise.rs`, `seams.rs` | carry it out |

## Decisions that look wrong and are right

- **The camera is in metres, and the page's extent is worked out from the map's tiles.** The page grows
  when a tile is added at an edge; the map must not jump. Only the first page fits the view. A piece
  says nothing of the map it came from (that is its point), and the union of the pieces is up to 127 m
  too big on every side, so the view could not be fitted to it. `extent.rs` reads the tiles from the
  text form of the map (`at <row> <column>`, then a line per row, `..` for no hex; the one stable way out
  of `TileMap` that says where every tile is), takes the corners of every hex and adds the 6 m margin the
  generator draws. A test holds it to the generator's own frame (`map_svg`'s `viewBox`) to a centimetre.
- **Pictures and the target are not sRGB formats.** Colours are bytes in the sRGB encoding all the way,
  so nothing converts and `TileKind::colour` comes out as that colour. An sRGB target would brighten
  every flat hexagon against the blueprint beside it.
- **A chunk is a `Piece`, one to one, and the generator says which ones changed.** The page is the
  generator's 128 m squares fixed to the world, each drawn at a fixed 1 px/m (128 px) for every chunk of
  the map and sharper for the ones the camera is nearer to (`detail.rs`, below); `chunks::ground`
  is tested against `Piece::corner`. After an edit the map is laid out, cut into pieces
  (`Layout::pieces_timed_after`, with what the pipeline kept of the layout before, so the heights are
  sampled only where the edit reaches), and the fingerprint of every piece is compared with the fingerprint of the chunk
  already shown (`plan.rs`): pieces that are new or differ are drawn, on-screen ones first, on all cores,
  and each goes to the window as it lands; chunks whose piece is no longer in the drawing are dropped; the
  rest are left alone, and that is exact by construction, not by a tolerance: `--patched` draws every
  chunk again from its piece after an edit and the page differs in 0 pixels. This replaced a rule that
  guessed what an edit reached (the changed hexes grown by four tiles, a settling pass for the rest after
  a pause, the SVG's frame moved onto a grid and its paper cut out of the text); all of it is gone, and
  with it the half-second after a pause when half the cores drew chunks nobody asked for. 4 px/m: 6 px/m
  (what the generator writes for the whole drawing) made 1.8 times the pixels for a map that is shown at
  one to three px/m, and the per-chunk detail draws anything closer than that.
- **Each chunk's picture has a gutter of 16 px (4 m) of its neighbours' ground, and the quad shows only
  the inside.** Without it the GPU's smoothing at a chunk's border repeats the chunk's own last row
  instead of reading the neighbour's, a visible line when zoomed in. The piece draws everything within
  6 m of its square (the generator's margin: half the widest stroke, 8 m, and a metre), so the gutter
  has real ground in it and not a cut edge; the picture is drawn through a transform that shows 4 m more
  on every side. The gutter is 16 so that it is still a whole pixel at the fifth level (16, 8, 4, 2, 1),
  so a chunk has five levels and not the full chain (`image.rs` tests that the levels of a chunk are the
  levels of the same pixels in one piece, as far down as the gutter reaches).
- **What resvg does at the edge of a picture shows in the outer 6 px of the gutter, and nowhere else.**
  A blur has nothing beyond the edge of the picture to blur with and a round shape just outside it leaks a
  row; the gutters of 30 chunks differ from the whole drawing by up to 109 of 255 within 6 px of the
  picture's edge (1 461 pixels) and by at most 17 of 255 further in (350 pixels over 4 of a million). The
  inside of the picture, which is what is shown, is not affected (measured when a chunk was 512 px). `seams.rs` counts the band apart (`EDGE_BAND`),
  so that a stroke along a cut edge would show up as a difference further in; none does. Pieces are not
  drawn with a margin beyond the gutter: a margin of 16 to 128 px more made no difference in the earlier
  design either.
- **Each piece is read again every time it is drawn; the parsed tree is not kept.** Reading a piece
  is 1 ms (56 pieces: 52 to 63 ms of thread time), drawing it 26 ms, so a cache of trees would save 4
  percent of the drawing and hold every piece's tree in memory. The jobs are therefore independent
  (`parallel.rs` hands each piece's picture back in the order they finish), and nothing is shared
  between threads but the fonts.
- **The fonts are read once, by drawing one letter, beside the first layout** (`rasterise::load_fonts`).
  The resolver reads the system's fonts when text first needs one, not when it is made, so the first
  version's "read the fonts at start" did nothing (2 µs), and the first piece with a height number made all
  twelve threads wait for the one that read them: reading 56 pieces cost 1.6 s of thread time (28 ms each)
  where it costs 60 ms. Read on a thread of its own at start it is 125 to 165 ms here (2.6 s was measured
  once, cold) and overlaps the layout, so the first load never waits for it unless the layout is
  quicker. The palette's labels wait for it too, once.
- **The page is drawn from the pieces only; the generator's whole drawing is read for `--seams` and
  nowhere else** (`seams.rs`, `WholePage`). It is the reference the chunks and the detail are
  measured against, not a path of the app.
- **A chunk arrives if its piece is on the page, in any order** (`shown_page.rs`). The refresh runs one at
  a time on one thread, so the events of one edit come in order; what is out of order is the chunks of a
  refresh, which land as they finish. There is no revision per chunk any more: the old rule (an older
  revision never replaces a newer) was for two threads drawing the same chunks.
- **Perspective is the GPU's, through the clip-space `w`, in two ways** (`camera.rs`, `shader.wgsl`,
  `scene.rs`). Things in window pixels (the palette, and the page in one piece for `--seams`) have their
  clip position made on the CPU: a ground corner turned into window pixels and multiplied by its depth in
  front of the camera, so the GPU interpolates a picture's coordinates perspective-correctly; every corner
  is worked out once per ground corner, so two squares that share an edge share it to the bit and there is
  no crack. Things in the world (the ground's meshes, walls, hexagons, spots and trees) go through the
  camera's three rows (`Camera::view_rows`) in the vertex shader and a depth buffer (see "The ground rises").
  A world triangle that crosses the near plane (0.5 m in front of the camera) is cut by the hardware's own
  clip; a window-pixel square is clipped on the CPU first, because a corner behind the camera has no pixel.
- **The field of view is 35 degrees, vertical, fixed.** Zoom is the distance (`focal / pixels per metre at
  the point looked at`), so the scale there is the old top view's scale and tilt 0, turn 0 is that view
  at the same metres across. 35 is narrow enough that a tilt of 70 degrees, the most, still puts the top of
  the screen on the ground (it meets it 7.8 distances away) so the sight never meets the horizon within the
  limits; the far clip, at 10 distances, is there for code that goes outside them and is never active.
  A wider field would put the horizon on screen at the most tilt (a 60 degree field does at 70); a narrower
  one flattens the perspective that was asked for. Tilt is 0 to 70; the scale at the target stays within the top view's
  limits (from half the fit of the whole map to 48 px/m); the target stays on the page.
- **Anisotropic filtering 16 and mipmaps, and 4 samples a pixel.** Tilted, the ground at the top of the
  screen is a few pixels to the metre and a texel is long and thin there; plain trilinear blurs it and
  nearest shimmers. Looked at at tilt 60 in `--picture` frames (a close view of the trees, the contours and
  the labels) the far ground is smooth, not blurred beyond what the distance asks. The 4 samples are for
  the polygon edges, which a flat hexagon or a chunk's edge makes a staircase of once the camera is turned.
- **Spots are a function of the map and one function is the rule for both** (`spots.rs`: an empty place that
  touches a tile, found from `Place::corners`). The pale hexagons, the hexagon under the pointer and
  `tool.rs`'s "paint only on or next to a tile" ask `spots::is_spot`, and a test holds the tool to it for
  every spot and every place that is not one. They are computed once per revision and kept. One tile has six,
  a hole in the map is a spot, a place two away is not. They are lighter than the paper and 88 percent
  of a tile across, and not drawn for raise, lower, level and erase, which work on tiles.
- **Detail is one picture per chunk at the sharpest level the view needs** (`detail.rs`), and it replaced the
  close picture, a screen-aligned overlay that could only exist for the top view (it was a picture of the
  screen; a tilted screen has no one scale). Base is the 128 px chunk, 1 px/m, which every chunk of the map
  holds; the detail levels are 256, 512, 1024, 2048 and 4096 px for the same 128 m (2 to 32 px/m), with the
  same 4 m gutter in proportion (a level/32 px gutter, with mips down to a 1 px one: 4 to 8 levels). The level
  is chosen from the scale at the nearest ground of the chunk (the camera's own `nearest_depth`), with a
  tolerance of 1.2 so that a view that is a hair over 4 px/m does not ask for 1024: how sharp a chunk is held
  follows how far the camera is from it. The levels up to 512 (`detail::AT_ONCE`) are asked for at once, also
  while the camera moves: one is drawn in a few milliseconds, and without them a camera that pans would show
  a chunk at 1 px/m. For the sharper ones it waits for a rest (250 ms without a move). It asks for all that
  are missing, nearest first, on all cores on a thread of its own (so an edit never waits for a 4096
  picture), and keeps
  each by (fingerprint, level). The budget is **1 GiB of GPU memory, mips included** (a 4096 picture is
  101 MB, a 2048 25 MB, a 1024 6 MB); past it the pictures longest unwanted go first, and a request is cut to
  what fits. An edit's fingerprint changes drop the pictures of the chunks it changes, and asks in flight for
  them are forgotten; a result drawn from an older revision of the map is refused. The drawing threads hold
  at most 640 MB of pictures at once. Mip chains are made with an exact halving of even sizes
  (`Image::halved_evenly`, 7 times faster than the general mean, tested equal to it).
- **A chunk is drawn from the sight, not from a rectangle.** The ground the screen shows is a quadrilateral
  once the camera is tilted; `chunks::nearest_first` orders by it and the detail asks for the chunks it
  touches and nothing more.
- **A chunk out of sight has no mesh drawn** (`scene::draw_list`, `Camera::ground_sight`). The ground and its water
  are one draw for each chunk, and every chunk the page held was drawn, so the frame followed the chunks held (14 to
  16 microseconds each, 75 m Texel's 1894 chunks 25 ms at a 300 m view of 12) and not the chunks seen. Now a chunk
  the screen cannot show is not drawn: that view is 3.0 ms, a tilted one of 421 chunks 7.0 ms, walking 534 chunks
  10.9 ms, and 13 pictures are byte-identical to before. Looks wrong and is right: `Camera::sight` is not the
  test, it ends at a far clip (3 km walking, 10 distances above) and ground past it still shows as the rows of
  pixels at the horizon (the first cut lost 588 pixels of them); `ground_sight` goes on to the horizon, where a
  straight screen edge ends where the edge crosses it, not where the corner above it points (a corner's azimuth left a
  pixel of ground out at the left edge). The mesh stride of a chunk still comes from `sight`. Known gap: a
  view that holds the whole map, or walks to a flat horizon, still draws a chunk each (75 m Texel whole: 30 ms);
  that is for a far level of merged chunks (work queue, "What grows with map size").
- **Six threads of worker, not one.** The layout, the pieces and their chunks, the detail (on a thread of
  its own), the fonts, the palette. Each takes only the newest request. A refresh in progress is not abandoned
  for a newer edit, and a map never laid out loses nothing, since the pieces drawn are compared with those
  of each map that is.
- **The layout of the next edit is made while the pieces of the last are cut and drawn** (`pipeline::Layouts`,
  `workers.rs`, 2026-12-17; Pascal: "when i press on it before its completely rendered i feel does take a
  longer time"). It was one thread and one refresh at a time, so a press during a refresh waited for all of
  it. Now the layout thread hands each layout to the thread that cuts and draws and waits until that one takes
  it: one layout ahead, no more, and the session asks for a changed map at once. Measured on 70x70: a tile
  alone 0.39 s as before; a second pressed 0.1 s after it 0.85 to 0.65 s; of tiles pressed 0.15 s apart every
  one now gets a result of its own, one about every 0.17 s where it was a batch every 0.41 s, each 0.4 to 0.65 s
  after its press. Looks wrong and is right: the layout made beside the pieces is slower than alone (165 to
  about 250 ms, they share the cores), and the gain is what is left of the overlap. A map that differs only
  in its ways is laid out by the cutting thread as before (`Laying::Here`), since its layout is the kept
  ground. The frames stay at 120 a second through all of it (worst 9.6 ms), measured with `stats`.
- **A step of the history is the map to go back to, not the inverse of each change.** Restoring a tile's
  kind, mark and absence one by one is where undo bugs live; a map is some hundreds of tiles.
- **The flat hexagon of a change goes when a blueprint of that revision or a later one arrives**, not
  when "a refresh finishes": an edit made during a refresh is still shown flat after it.
- **A flat hexagon of a tile that is of another kind now has no trees on it** (`FlatHex::cleared`, 2026-12-17).
  The hexagon lies on the ground, so a tile painted over a wood lay unseen under the wood's crowns until its
  blueprint came: the one place where a press showed nothing at once, and it was found only by a picture of it
  (`--paint 53,56=pasture --unrefreshed` on the 70x70 start map). The session keeps, with each change not shown
  yet, the kind each place was of before, so the blueprint's kind of a place is that of its oldest such change;
  a tile only raised, lowered or undone back to what is shown keeps its trees, which are still right. The frame
  leaves those trees out of what it draws and of what casts a shadow (`scene::standing_in_sight`), asked only
  while a change waits. The small plants of the old kind still stand on the hexagon until the blueprint comes:
  they are drawn by blocks of 16 m, which a hexagon does not follow. Why it matters: a press made while a
  refresh runs waits for that one to end (one alone 0.4 s; a second 0.1 s after it 0.85 s; the last of four
  0.15 s apart 1.1 s, 70x70, before the layout was made ahead), and the flat hexagon is all that is seen of it
  in that time.
- **The tile under the pointer lights up while a kind is chosen** (`Session::hover`, `hover.rs`,
  2026-12-17; Pascal: "when you want to build something on a existing tile i think it should visualy light
  up", and of six pictures of a tile in a box of light: "bit less strong but styel like this would work"). A
  thin light line round the tile, a glow fading inward from it, a veil standing on the line that fades upward
  and a few thin rays in the veil; the numbers are `hover_*` of `frame.look`, set live with
  `world {"look": {...}}`. What was tried and why it is as it is:
  - A filled hexagon, in white and in the chosen kind's colour: white was a patch and not a light, and the
    kind's colour is the colour of the ground as often as not (wood over pasture was hardly seen).
  - The colour is white, a little warmer for the glow, the veil and the rays than for the line. A
    blue-green that no ground has was seen best everywhere and a yellow of pollen well on sand, and neither
    was wanted ("i would like more yellow/white lines not blue", then "white is better"). White is at its
    weakest on a dune's sand, where it is seen by its line.
  - A wood's crowns hid all of it, and a weak copy drawn through everything was "hardly visible". So the veil
    is at least `hover_veil_over_trees` times as high as the tallest tree on the tile (`Screen::hover_light`),
    a box of light round the trees, and where something stands before the light it is drawn at
    `hover_through` of its strength (`Draw::Through`, a pipeline that draws only where the depth says hidden,
    so the light in the open is not made stronger by it).
  - A tile of the chosen kind was left dark at first, to say that a press there does nothing. With sand
    chosen the dunes, which are sand, did not light up and it looked broken ("bij de duinen werkt het
    niet"), so every tile lights up.
  Nothing for a tool. The rays stand still and are the same on every tile. That the veil is higher over trees is
  judged on a picture of a wood only: no test has a tile with trees under the pointer.
- **Painting where there is no tile is refused unless it touches one** (`tool.rs`, from `spots::is_spot`). The
  neighbours are found from `Place::corners`, so the app has no hex arithmetic of its own.
- **A drag walks the line between two pointer reports** (`stroke.rs`), or a quick drag skips tiles.
- **A map file that exists and does not read is an error**, not a quiet fall back to the start map, or
  Cmd+S would overwrite the person's file with something they never saw.

### The ground rises (2026-12-10)

- **The heights are metres, and nothing multiplies them.** A sample of `Heights` is a height above the
  paper and goes to the GPU as it is: no exaggeration factor exists, not as a setting either. What looks
  steep is the generator's 14 to 20 m hills seen low.
- **One set of triangles is the ground, three times.** A chunk's mesh is all 128x128 cells of its
  129x129 samples, each cell two triangles split from its north-west to its south-east corner. The index
  buffer of those is made once and shared by every chunk with all of its samples (`terrain::complete_indices`);
  a chunk with a sample missing (the generator gives none outside the map) has its own indices without
  the cells that touch the gap, so there is paper there (height 0) and no sheet pulled down to a hole. A chunk
  that is mostly level, even ground (a sea) has its own too, of far fewer triangles (`even_ground.rs`; "What a
  pixel of water costs").
  `Terrain::height` (every lookup: pointing, walls, draped hexagons, the camera's idea of the highest
  ground) and the ray's hit use the same rule on the same triangles, so what is pointed at is what is
  drawn; `terrain.rs` tests the lookup against the mesh's own vertices by barycentric coordinates, which does not
  go through the lookup. A far chunk's mesh is coarser ("Far ground, far grass and far trees drawn as far as they
  are"), and only the drawing knows it: the lookup, the ray, the ground's shadow and the water read the `Ground`.
- **The ground picture is not drawn over the mesh's gutter.** The mesh's uv runs over the chunk's inside
  (`INNER_UV`), as the flat chunks did, so a seam is two chunks sharing the same edge vertices.
- **Ground fragments are alpha-to-coverage, not blended and not cut off.** The generator's picture is
  transparent outside the map's outline and the pictures hold colour multiplied by alpha. A cutoff left a
  staircase rim; blending needs sorting and would write depth for the transparent rim. Un-multiplying
  the colour and letting alpha pick how many of the 4 samples are covered gives a smooth rim that writes
  depth only where there is paper. Looked at closely at the north rim, turned 180: clean. A scan of
  the pictures for a line of background one or two pixels wide with land on both sides (a crack) found 3, 53
  and 45 pixels in `--view 215,-70,160 --tilt 70` at turns 0, 60 and 180, 98 in the whole map at tilt 50,
  and 0 in three more views; the ones looked at were the map's own thin gaps (the outline of a hexagon
  seen edge-on at a low tilt, the ends of a fence), not a seam between chunks.
  A hexagon's outline at tilt 0 is now smoothed by the samples, which the old build drew as a staircase.
- **Depth is reversed-Z in Depth32Float** (clear 0, compare Greater): z/w = near/depth, so the far paper
  keeps its precision. The near cut is the hardware's
  clip against w (`NEAR_METRES`, 0.5).
- **The rim is a wall of soil, from the surface down to 1.5 m under the sea, round the sea too** (`walls::SLAB`, by eye;
  2026-12-24, the seven of the ten sketches Pascal named that show a cut edge have it thick). It went down to 0, and flat land stands so
  little over the sea that it was a thin dark line; the bench did not draw it at all, so nobody saw that there. The wall's sides are what `rim::of` says: a tile's sides whose neighbour has no tile,
  worked out from `spots::neighbours`, so the rule that makes a spot a spot makes a wall. One tile has 6, two
  tiles 10, and a hole in the map counts its sides too; all tested. The top follows `Terrain::height`
  at every point along a side where the surface bends (where the side crosses a whole metre east or
  north or a cell's diagonal), so it is the surface exactly and not a chord of it; a 14 m dune's crest
  was 1.6 cm over a chord every metre, which showed as a hair of background. It stands 2 mm over
  the surface to cover rounding.
- **The colour of the soil is a copy** (`walls::SOIL`, `#917a57`) of `SOIL` in
  `crates/tiles/src/svg/palette.rs`, which `atrium-tiles` does not export and I did not edit. A test pins
  the value here; if the generator's changes, so must this. A known gap.
- **There is no lighting.** The picture already holds the generator's hill shading; shading the mesh
  again would shade twice. Slopes read by the picture's own shading, and by the walls and the horizon.
- **Pointing is a ray against the ground, not against the paper.** `Terrain::hit` steps a pixel's ray at
  most half a metre (horizontal or vertical) at a time, looks for the first step that is under the surface,
  and halves the bracket 40 times; past the map it is the plane at 0, so a click over the edge, or on
  the sea, lands on the paper. Painting, strokes, the hover spot and the grab all go through it. A hill in
  front of a place hides it as it does on screen. The pixel of a ground point on a hill, pointed at again,
  gives the point back to within 5 cm (tests: hill tops from four sides, slopes, points behind a hill
  give what hides them, a ray that only grazes a crest). The grab keeps a 3D point: it takes the ray's
  hit and keeps the plane at that height under the pointer, so a grab of a hilltop moves with the pointer
  and not with the paper under it.
- **The point looked at is at height 0, wherever the ground rises under it.** The camera model stays
  a target on the paper at a distance; heights are metres on top of it. Zoom and the middle of the screen
  therefore centre on the paper, and a hill in the middle of the screen is seen from the side rather than
  centred on. It is the simpler model and the controls were already tried on it ("Feels good"); a camera
  that follows the ground is a change to the controls and would be asked for.
- **The sight sees the ground, not the paper.** What a screen sees is the hull of its corners' rays
  on the paper (height 0) and on the highest ground loaded (`Camera::with_relief`): which chunks are in view
  and which are far enough for the detail. On the paper alone, a 20 m hill at the near edge of a low
  tilt-70 view was missed by the sight (its near foot is about 26 m nearer than the paper's edge at the
  bottom of the screen, whatever the zoom); the relief hull catches it (`camera.rs` test of that case).
  Which level of detail a chunk gets (`nearest_depth`) and the detail's chunk choice still take the
  ground to be at 0; the tolerance of 1.2 in the level absorbs the difference (a 20 m hill at
  a 160 m view is 12 percent nearer), and it was not worth a second pass over every chunk.
- **Pending hexagons and spots lie on the ground.** A spot is at 0 on the paper (spots are where the
  map is not, and its heights end at the map). A pending hexagon is cut into 6 sectors of 10x10 cells and
  each vertex takes `Terrain::height` (0 where there is none) plus 5 cm, depth-tested but not
  depth-writing, so it follows a hill and neither sinks into it nor floats over it.
- **`--seams` is flat on purpose.** It compares the chunks with the generator's whole drawing, which is
  the paper seen from above, so it draws flat ground (`Renderer::set_flat_ground`), no rim and no spots.
  The frame it checks is the one that was checked before the ground rose.
- **A tilt-0 picture is the old picture plus parallax, plus smooth edges.** Compared with the build
  before this task (HEAD `d97bcb6`) at tilt 0: a map with no hills (`--blank sea`) differs in 0.27 percent
  of its pixels, all of them the hexagon's outline, which was a staircase and is now sampled 4 times.
  The wave pattern inside is identical. With hills the pixels move by what height does to a top view
  (a point h metres up, d metres from the camera, is scaled by d/(d-h) about the middle of the
  screen), and that is all it is: it is not an error.

### Chalk: downs and a cliff (2026-12-19)

Round 1 of the chalk coast (the four sketches `docs/sketches/chalk-ledges-wide.png`, `chalk-cove-wide.png`,
`dover-south-foreland-wide.png`, `dover-langdon-bay-wide.png`). The heights are the generator's (`crates/tiles`
README, "Chalk stands as downs"): plain chalk a down of 16 m, raised chalk 12 m a ring up to about 100 m, a face of
75 degrees at the sea. What the app adds:

- **Chalk is a row of the palette and of the plants**, both from `TileKind::ALL` and `plants::ROWS`: its ground the
  drawing's khaki olive `#a8a15c` (the hue of downland turf on photographs at the map's own lightness, tiles README), its turf a
  form of its own (`Form::Downland`, below). No trees.
- **The scenarios** `chalk-bluff-tiles` (plain chalk at a shore that is not straight, pasture behind) and
  `chalk-cliff-tiles` (a raised headland nine rings deep, the sea to the west and the south).
  Round 2 of the shape (tiles README, "A chalk cliff's foot follows the shore's plan" and the two after it) added
  `chalk-bay-tiles`, `chalk-bay-at-low-tide-tiles` and `chalk-bay-from-above-tiles` (a bay between two raised
  points: the foot 15 m at its head and none at the tips, the platform dry at low water), `chalk-cliff-end-tiles`
  (raised chalk between heath and pasture with its dike), `chalk-cove-tiles` (the cove sketch's layout: a dry
  valley down to the head of a bay between two headlands, hanging), and `chalk-hanging-valleys-tiles` with
  `chalk-hanging-valleys-from-the-sea-tiles` (a coast painted as one is, level, climbing, falling, with four valleys
  that differ, the second seen low along the coast as the Seven Sisters are photographed), none approved. The app draws shingle on a rock's ground under 1.6 m
  within 17 samples of the sea (`rock::FOOT_UNDER`, `FOOT_SEA_REACH`), which covers the bay's foot, 15 m wide and
  rising to 1.5 m.

#### The turf and the sketches' tones (2026-12-24)

The turf is `Form::Downland`: the pasture's way with its own patches (`downland_place`, `downland_tint` in `shader.wgsl`):
an 8 cm sward, rank tufts of 25 cm, thyme mats and white flowers. On the ground it replaces the drawing's khaki, contours
and tile lines where the sample is chalk (`CHALK_ROCK`); paths are blue enough to stay. The drawing's contours and height
labels are painted out first (`rock_unmarked`, slate's too), from far as well; the path is told by the mesh
(`Ground::earth_path`), as a label is as pale as it. Turf hangs over
the brow in tongues (`chalk_overhang`, none on a scar under 8 m, or it ate the ledges' risers). The face, soil, splash
band and shingle are warmer and paler than the photographs' figures, towards the sketches' (`water.look`).

- **The plants of a down are asked by its sward's height, not its tufts'.** Asked by 25 cm the far view listed twice the
  tufts, for a speckle the ground's patches already give.
- **Three noises for the ground's patches and no more.** Six cost 3 ms at 2560x1720 on a down; this costs about 1.
- **Not done:** the sketches' hawthorn bushes (chalk grows no trees), the fallen blocks' colour (in the model, whiter
  than the sketches' cream), and a brow of loose tufts that stand out past the edge.

#### The face (2026-12-19)

The chunk's picture is a top view at a pixel a metre; on a face of 75 degrees a metre of mesh rises 3.7 m, so a face
drawn from it was a smear with the blueprint's contours, their numbers and the hex edges stretched down it. Now the
ground's shader paints a rock's bare ground itself, from the world's position and height (`rock_ground` in
`water.wgsl`, the table in `rock.rs`), and reads nothing of the picture there.

- **What the shader is given.** Each vertex of the ground carries a fifth attribute, `rock` (four bytes, `Unorm8x4`,
  4 bytes more a vertex in every world mesh): the rock's number (`rock::rock_of`, 0 for none) in two bits and the
  height of the face the sample is on in the other six (2 m a step, `rock::rock_byte`: the ground walked up and down
  its fall line until it is less steep than 1), whether it is a cliff's foot, and the ground's gradient east and north
  as a byte each (±4, `rock::gradient_byte`): its steepness by central differences over the samples a metre apart,
  and on a rock its way summed over the seven by seven samples round it (`rock::FACE_WAY_REACH`), the neighbours'
  heights read past the chunk's side so a sample two chunks share has one slope (`Ground::with_rock`). The plants read the slope back from the same bytes, so where the shader paints
  bare the plants grow nothing, to the byte. In front of the shader `rock::constants` writes each rock's beds (dip,
  bands, nodules, seams, joints, brow slopes, splash height) and its bands' heights; its colours are `water.look`
  keys under its name (`chalk_face`, ...), read by `rock_palette`.
- **Bare** from the kind's `bare_from` (1, 45 degrees) with a crisp edge, softened over a pixel and frayed ±0.1 in
  tufts of 0.4 m. **The brow**: from the turf's edge down to a slope of 2.1 the soil cap (`chalk_soil`), about 1.5 m of
  downwash at Dover (GCR28; measured on the generator's brow by
  `the_chalk_cliffs_soil_spans_about_a_metre_and_a_half_and_it_has_a_foot`), and the soil's wash stains the rounding
  under it to a slope of 3.3. On a face lower than 16 m (`rock_soil_whole_face`, by eye) the soil ends at a slope as
  much nearer the turf's as the face is lower, down to a fifth: a scar of 5 to 8 m on slipped ground (the tiles'
  ledges) is three or four samples across and was all soil by the slope alone, where the sketch has white risers
  under a line of soil. **The face**: `chalk_face` greying to `chalk_lower` over its lowest 30 m; buttresses as soft folds with rills; the splash zone's algae over its lowest 5 m. **The foot**: flint shingle with light chalk cobbles, on the samples under 1.6 m within 17 m of the sea,
  and on the shore's samples two past them.
- **No flint bands.** They were drawn (2026-12-19: rows of nodules in groups 2 m or 3.7 m apart, GCR23, a band 3 to
  5 per cent darker than the face from 300 m, as on the photographs) and taken out on 2026-12-20: from close a band
  read as a row of grey specks across the face (Pascal, on `chalk-blocks-close-tiles`: "remove the bands"). A rock's
  bands are optional (`Rock::bands`); slate keeps its beds.
- **Buttresses** are cells of 28 m over the foot of the fall line (the photographs: 0.3 to 0.6 times the cliff's
  height apart, gullies 0.15 to 0.3), each a fold like a curtain's: the face's turn about the upright is a smooth wave
  across it, nothing at its middle and at the crack, up to 45 degrees between (`rock_panel_turn`), so there is no
  edge anywhere; scored with rills. How much of it a face has goes with the face's height, none under 25 m and all
  of it from 70 m (`RELIEF_FROM`, `RELIEF_WHOLE`, by eye between the bluff of 16 m with no gullies and Dover's 100 m
  with its buttresses); the rills are on every face. Over the splash zone the folds fade out over 3 m: the sea grinds
  the foot, and nothing of them runs through the algae into the shingle.
- **The light** in the app's drawn manner, three steps for the face as a whole: lit, middle, and a cool shade
  (`rock_lit_from`, `rock_shade_below`, `rock_middle`, `rock_shade`), each step's edge 0.1 of the cosine wide either
  side (`rock_step_soft`), the lit step warmed by the sun's colour. A fold of it is lighter or darker by how much more
  or less it faces the sun (the cosine), by at most a quarter of the range from shade to lit (`rock_facet_most`): the
  darkest of a lit face is a soft grey a little under it, never the shade's tone, which is a whole face turned from
  the sun. The lit face is 1.7 times as light as the face turned from a low sun at 9 and at 19 (the photographs:
  about 2), the shade #5e5d61 against their #5c5d5e to #626468.
- **The rock debug view** (`--debug rock`, the 17th): grey no rock, green turf, orange the foot, brown the soil,
  white the face, blue the bands (slate's beds), red the re-entrants (as much of them as the face's height gives).

Which choices came from the photographs (`docs/coast-look-references.md`, sections 1 to 4) and which from the
figures (`docs/chalk-coast-figures.md`) is said at each key of `water.look` (P or F) and each field of `rock::CHALK`.
From the photographs: the face's warm off-white and its greyer lower part, the stain and the soil's colours, the
buttresses' spacing and their weight, the rills, the splash zone's height and
colour, the shingle, the shade at low sun and the evening's warmth, the turf's colour. From the figures: the dip, the soil's
depth. By eye: the dip's direction, the soil's stain below 2.1.

Decisions that look wrong and are right:

- **The brow is a band of slope, not of height.** The shader knows a sample's slope and height, not how far under the
  turf's edge it is. On the generator's brow the slope runs from 1 at the turf's edge to the face's 3.7 in a fixed
  profile, so a slope band is a depth band: 1 to 2.1 is 1.4 m (the test measures it on the generated cliff). The
  face's toe passes the same slopes, so the soil and its stain are kept to over the splash zone plus 2 m.
- **Patterns are made at the foot of the fall line**, the point the face stands over when followed straight down
  (`fall_line_foot`), so the buttresses run straight down whichever way the face looks; over the brow's rounding the
  slope is held at the face's (3.3), or a metre of brow would throw its point tens of metres out and draw the
  pattern across it (it did, as diagonal smears from above). A buttress's edge is measured along the face, or an edge
  running nearly with the face made a re-entrant as long as the two ran together.
- **The drawing's bare cream begins over the bare slope** (1.3 to 1.6 times it, tiles README), not under it: the
  shader's edge is the bare slope, and the picture's cream under it showed through the app's turf.
- **The foot reaches past its own samples onto the shore's.** Without it a row of triangles between the foot's last
  sample and the water took the picture's colour in teeth a metre long.
- **No dark verticals: Pascal circled three dark slabs on the bluff (2026-12-19): "the chalk cliffs don't have these
  wood poles or any poles or any of that".** They were three things at once, each to be read before changing
  anything (`--debug rock` showed the slabs on the joints): a flank's turn that jumped from one way to the other at
  the crack and at a buttress's middle, so a flank turned from the sun met one turned to it at a hard straight line;
  that flank lit by the three steps alone, so it dropped from lit to the shade's blue-grey across a few pixels; and
  the re-entrant darkened by a fifth on top (`rock_gully`, removed). On the 100 m cliff the dark strips left after
  those three were the mesh's own: a face at a slant to the samples is a staircase of them, each sample's slope turned
  up to 45 degrees to one of the grid's ways, the same at every height, so the light drew strips straight down the
  face (a turn of 0 left them all there). Summing the way over seven samples takes out the staircase; the steepness
  is still the sample's own, so where the face is bare and where the soil lies is unchanged. Do not take the summing
  out to "sharpen" the face, and do not give the folds the steps back: the check
  `a_face_of_rock_has_no_posts_or_planks_standing_in_it_at_any_hour` finds a strip of a face darker or lighter than the
  face either side of it most of the way down, on both chalk and both slate scenarios from their own view, close and
  from above at 9, 14 and 19. Calibrated on the pictures before the change (found at five of six, the bluff's slabs at
  14 among them) and after it (none). Each side is judged by its own tone and must be the same face as the other, as
  the corner of a lit face and a shaded one (the chalk cliff from above at 9:00) is no post; and the faces are drawn
  in their own colour throughout, with no colours by height, as the slate's black at the water is a level band that a
  wall turning away from the eye shows upright (both found when the slate was added). With the way unsmoothed and the
  light in hard steps again it finds strips on all four scenarios.
- **The class check draws a face twice**, once with the pictures as they are and once with them magenta, and the face
  must be the same in both (`nothing_of_the_drawing_shows_on_a_bare_face`, on both chalk maps, near, far and from
  straight above). It fails on a 3 per cent bleed of the picture. A test of the contours alone would find the contours
  and miss the next thing the drawing grows.

Measured (release, this Mac, `--bench-profile`, 1440x900, the binary before and after run in turn): the GPU's frame
on `chalk-cliff-tiles`, where the 100 m face fills a third of the picture, 1.70 ms before and 2.50 after; on
`chalk-bluff-tiles` 1.43 and 1.78. The face costs per pixel of face: a 3 by 3 search of buttress middles and a 3 by
3 of their edges round the nearest, a halving search of the bands, a nodule's hash and a few noises; turf of a rock
pays for its slope and its fray only, and only the foot pays for the shingle. On the cliff the walk through every band
cost 0.1 ms more than the halving, and the shingle on all turf with edges searched 5 by 5 0.4 ms more.

Known gaps: the lower face's plants and scrub, which reach half the height at
Dover (P), are not drawn; the brow's bare fringe of 0 to 2 m and its scallops in plan (P) are the generator's shape
and not drawn; the brow's depth is read from slope, so a brow of another shape would need its own band; the
buttress spacing is fixed at 28 m (right for 100 m; a lower face has less of its relief and none under 25 m, but the
folds it has are as far apart); facets meeting in sharp upright edges, bedding as many thin level lines, the foot's
dark undercut line, a white wash at it and debris fans on the shingle, and green spilling over the brow are not
built (round 3's points B and C); where the 100 m cliff comes down to the valley at its east end, the lower and less
steep face turned from the morning's sun is in its own shade step in soft rounded patches;
in sun the lit face is 1.5 to 1.8 times as light as the turf, where the photographs measure 2 to 3 (the face is held
under the foam's white); the birds fly at least 25 m over the ground under the middle of the window, so over the sea
under a 100 m cliff a gull may fly into it (not looked at); the walking path comes down the face of
`chalk-cliff-tiles` at the corner of the map (the generator's path knows no height).

### Slate: the Cornish hard-rock coast (2026-12-19)

Round 1 of the Cornish coast (the sketches `docs/sketches/cornwall-tin-coast-wide.png`, `cornwall-headland-wide.png`,
`cornwall-cove-wide.png`, `cornwall-tidal-creek-wide.png`). The heights are the generator's (`crates/tiles` README,
"Slate stands as downs"): plain slate 24 m, raised slate 10 m a ring up to 100 m, at the sea a wall of 12 m with a
slope of 45 degrees over it. The app needed one row and nothing else:

- **Slate is a row of the palette and of the plants**, the palette from `TileKind::ALL`, its ground the duller
  olive-brown `#716d48` of photographs of the cliff tops. Its turf, crags and slabs are "The sketches' slate" below.
  Its bare rock (`#6f5f52`) and where nothing grows come as chalk's do, from the kind's `Bare` (`TileKind::bare_from`,
  1.25 for slate).
- **The scenarios** `slate-bluff-tiles` (plain slate at a ragged shore, pasture and heath behind) and
  `slate-headland-tiles` (a ridge three tiles wide raised from plain slate at its neck, forking at its tip) are new.
  No approved picture of another scenario changed.

#### The wall (2026-12-19, round 3)

Slate is the second rock (`rock::SLATE`, number 2 on the mesh, its colours the `slate_*` keys of `water.look`, its
case of `rock_palette`), so its wall is painted as chalk's face is and not drawn as the picture's flat brown with
contours on it. What is its own, from the photographs (`docs/coast-look-references.md` section 7, P) and the figures
(`docs/cornwall-coast-figures.md`, F):

- **Three colours by height.** Black at the water, the rock's own dark with the black lichen *Verrucaria* (#2e2c29 to
  #3a3939 in sun, P), then the orange lichen over it in patches of 1.5 m over 45 per cent of the band, the dark rock
  between (#6f5b3d to #7a633e, P: from above, orange flecks on dark rock), up to 2 m (`splash_height`, by eye; "The
  rock at the foot" says why it is not the 9 m it was). Over it the rock's own dark brown-grey (`slate_lower`) going
  over to the pale grey-buff of the crags with their crusts of lichen (`slate_face`, the median of four measured,
  #a59784) by 25 m: the 12 m wall is brown-grey at its top, the Rumps' #6f5f52 half way; the pale grey is the slope's
  crags, which the generator does not make bare.
- **Steep beds.** Beds of harder sandstone and siltstone, paler (`slate_bed`, "pale buff-weathering slates", F), 0.1 to
  0.4 m thick every 0.8 to 3 m (by eye: no source gives them), lenses 6 m long, dipping 55 degrees to the west (P: ribs
  "tilted at 40 to 70 degrees" on Pentire and the Rumps; F: Tintagel's beds "dip generally west"). Dipping that
  steeply their heights run over the whole map, so they repeat every 47.3 m of the beds (`Rock::bands_repeat`, the
  shader's `rock_bands` taking the height within a repeat), not a list of thousands.
- **No foot.** The kind's cliff has none (`kinds/slate.rs`), so the shingle that chalk's foot is is not drawn
  (`Rock::foot`, read where `land.rs` marks the foot): the sea stands against the wall, and its white water is the
  water shader's. The slope of 45 degrees keeps its turf; the rock is bare from 1.25, the kind's `bare_from`.
- **The brow** of the wall's top: the slope's thin soil down to a slope of 1.6 and the head's earth washed over it to
  3 (`slate_soil`, `slate_stain`), by eye on the debug view. The wall of 12 m has no buttresses (none under 25 m), only
  the rills.

Measured (release, this Mac, `--bench-profile --frames 60`, 1440x900, the binary before and after run in turn twice,
the whole frame): `slate-bluff-tiles` 3.2 to 3.3 ms before, 3.6 after; `slate-headland-tiles` 4.4 to 4.6 and 4.7;
`chalk-cliff-tiles` 3.5 to 3.7 and 3.6 to 3.7. A slate wall costs what a chalk face does; chalk does not pay for the
lichen's patches.

Not built: zawns and high stacks; the orange lichen keyed to ledge tops rather than to height.

**The wall's toe is the wall** (2026-12-20). Where the sea meets the wall the edge was teeth as high as the wall: a
triangle of the mesh is one rock, its first corner's, and the sea's samples beside a wall with no foot had none, so
every triangle from one of them up the wall was the drawing's sea. Now the sea's samples within two of a rock with no
foot are that rock's (`land.rs`, as the shore beside chalk's foot already was), and the wall's lowest samples and
those take the steepest slope beside them (`Ground::with_rock`), so the wall is bare down into the water and its edge
is the water's. And the sea's water is painted on a rock's bare ground only up to 0.3 m over the sea's level at
this tide (`rock_over_the_sea` in `water.wgsl`; by eye, the swash of a small sea): the water's cover is looked up by
the place on the map, and on a wall a place is metres of height, so the water's edge ran up and down the wall with
the mesh's triangles. The rock debug view shows the face the sea covers at high tide in slate blue, apart from the
white of the face above it. Left: the brow's edge of the bare rock under the turf steps with the samples, and a
bigger sea's swash does not climb the wall.

#### The sketches' slate (2026-12-24)

After `docs/sketches/cornwall-*-wide.png` and their measured colours (turf 123 to 149, 121 to 141, 72 to 92; rock
median about 124, 116, 100 with crevices about 75 and faces about 170):

- **The turf is its own form** (`plants::Form::CliffTurf`): short blades, red fescue and flowers in cushions
  (`CUSHION_*`), drifts of thrift, sea campion and heather, gorse about 1 m high (`plants::GORSE_HEIGHT`). The drifts,
  bushes and crags are functions of the world's metres in `shader.wgsl` (`cliff_place`, `cliff_gorse`, `slate_crag`)
  that the ground and the plants both ask, as pasture's are, so a bush's colour is under its shoots and nothing grows on
  a crag. They show from as far as a tuft is too small as the ground's colour (`cliff_tint`).
- **The ground's colour is chosen by hue, not by a mark on the mesh.** The varyings are near their limit, and the rock
  byte already says slate; the drawing's fill and its shades keep their hue, a path's earth does not.
- **Crags** through the turf and on the slope, more the steeper, are painted as the wall is, lit on one edge and shaded
  on the other. **Slabs** (`slate_slabs`, colours in `water.look`, the rest constants by eye) break the face into tilted
  blocks with crevices and orange lichen.
- All of it is by eye against the sketches but the heights. Chalk and every other kind are untouched.
- Scenario: `slate-turf-close-tiles`.
- **The drawing's contour lines and heights are not on the turf** (`slate_unmarked`): its ground is slate's fill in the
  drawing's own shade of the slope, worked out again from the slope. Told by colour alone a contour is a path's earth,
  so a path over slate is given as a path (`Ground::earth_path`) and stays as drawn.
- Left: the sea's foam rings and the creek's mud are the water's, the sketches' rounded knolls are the generator's
  heights.

#### The rock at the foot (2026-12-24)

The apron, ribs, islets, shoulders and boulders of the tiles (`Grounds::foot_rock`) are painted as slate's wall is.
Their samples carry the face-height code `FOOT_ROCK_STEPS` (all six bits): bare whatever the slope, no soil, no bands,
no buttresses. It is a code in the byte and not a forced steep slope: forced slopes that faced apart cancelled to flat
ground between two samples and showed the drawing's blue sea in stairs, and drew dark strips on a face.

- **Slate's stone is outlined blocks** (`slate_slabs`; references in `docs/coast-look-references.md` section 7):
  many-sided cells long down the dip, each a solid with its face sloping its own way, its upper edges lit and its lower
  ones shaded, and a crack round it that is strong where slabs meet and faint mid-face; finer cracks end inside a
  block, a few long gaps open between slabs, ochre lichen and grass lie on upper edges, and slate's turf hangs further
  over the brow than chalk's (`SLATE_HANG`). It takes no ruled bands and no buttress shading.
  - **Ruled beds were tried twice and read as wood grain** (even dark wavy lines, then straight beds each with a lit
    top): anything that runs on at one spacing does. Small blocks read as rubble.
  - **The facet's contrast and the turf's hang are held down by `a_face_of_rock_has_no_posts_or_planks_standing_in_it`**:
    on side walls seen nearly edge on, long turf tongues and strong facets stand as upright stripes.
- **Lighter and lower than measured.** The black wet zone reaches about 1 m (`splash_height` 2 m, was 9) in
  `slate_splash_dark` 0.42 (measured 0.23): the measured black made the low rocks black blobs (Pascal: "try to keep
  with the theme, don't make it too dark"). `slate_lower` is lighter for the same reason.
- **Slate the field has no water on takes none**, or the drawing's blue lay on the ribs' sides. Where that leaves the
  drawing's own water showing (a stream's mouth on the sand beside the rock) it is painted wet sand:
  `no_flat_drawn_water_on_a_slate_coast` looks for that blue over twelve seeds. `rock_unmarked` reads the drawing
  again, so a fix before the rock's paint is undone by it.
- **Broken white water** lies in patches over the shallows within 11 m of a steep shore (`rock_surf`, by eye). Only on a
  map with slate, which the water's uniform is told (`WaterWorld::coast`): a shader built with every look has the code
  on a chalk or Dutch map too, and their pictures changed.
- **Cost** (release, this Mac, `--bench-profile`, 2560x1720, least of five rounds taken in turn), before the rock and
  with it: `slate-headland-tiles` 10.0 to 11.1 ms a frame, of which about 0.8 is rock shaded where open water was and
  0.3 water and foam; `slate-bluff-tiles` 8.9 to 9.8, about half of each. The aim was 0.5 ms; the rest is the rock's
  area on the screen, so only less rock would give it.
- The blocks cost little more than the lines did: two lattices of cells a pixel, as before.
- **Seen near the blocks are drawn another way than from above** (2026-12-25; `slate_near`: whole at 0.04 m a pixel,
  gone at 0.08, so a walk and a close look). Nothing was open: the wall is one mesh, and what looked like gaps and
  slivers at a walker's height was paint, five faults of it:
  - *Holes of sea colour in the low rock, and wedges of sand at the waterline.* The cells between the sea's samples and
    the rock's carried no code of bare rock, so the turf's pockets were painted there in the drawing's sea.
    `Ground::with_rock_to_the_sea` marks them.
  - *Black slivers over the stone.* The deep gaps lie along the slabs, a second lattice, so a ribbon up to a metre wide
    ran across the blocks. From above that reads as shade between slabs and stays; near, a share of the joints between
    the blocks are deep instead, and every width is measured along the face (`slate_crossing`).
  - *Pieces of a block with no edge, like holes.* `slate_cell` looked at eight cells and the nearest middle is at times
    in a ninth; near it looks at those too, only where one could be nearer.
  - *A patch of smaller stone in the wall.* A crag is broken smaller than the wall and grew into it; near it ends in
    turf first (`slate_crag_off_the_wall`).
  - *Rock half see-through over the sand.* A soft edge by slope is metres wide on a bank that hardly steepens; it is as
    wide as a pixel's slope now.

  From above the old form is right and is kept: its pictures are approved, and joints alone leave a wall flat there.
  Checks: `slate_stone.rs` holds the lattices' numbers, written to the shader, with a twin of them in its tests (the
  GPU is asked whether the twin is the shader's), and `toe_tests` meshes forty Cornish start maps of each of four sizes.
  Cost (release, this Mac, `--bench-profile`, 2560x1720, least of five rounds in turn, load 35 to 140 by other
  sessions): `slate-headland-tiles` 9.2 ms a frame before and after, `slate-foot-in-a-walk-tiles` 6.9 ms with the near
  form off and 7.0 with it. The ground's triangles are the same (972,699 and 972,691 on a 30x26 start map).
- Known gap: the sketches' long diagonal bundles with turf along their ledges. A tone by bundle hardly showed; they
  are the wall's shape, which this stone does not change.
- Known gap: the wall's outline against sea and turf is stair-stepped. The heights are sampled every metre and a 12 m
  wall of 75 degrees is about three samples across, so the waterline and the turf's edge follow the mesh's triangles;
  only a finer mesh along walls would end it.

### The orchard's ground (2026-12-24)

"Polderboomgaard" of `docs/sketches/dutch-3d-layouts-dijk-and-heath.png`: a pasture's sward in a cooler olive
(`orchard_ground` in `shader.wgsl`; the sketch's grass measured 150, 152, 90), many small white and yellow flowers,
little lilac, no worn patches, the ground worn and darker under the trees and fallen apples there. It is built on the
pasture (`Form::Pasture`, `orchard_place`, `pasture_tint`), painted over the drawing's fill and lines, and a path
through it is earth.

- **The trunks are known to the ground, not guessed.** `plants::trunk_closeness` takes the apple trees of the piece
  and the eight round it (a tree past the side counts, or a seam shows) and marks each metre: the mesh carries it in
  the alpha of the vertex's `field` (0 is no orchard), the plants in their field's share of flowers. So the worn ground
  and the apples lie under the trees that stand, whatever the generator does with them.
- **Apples are 7 cm and stay 7 cm**: discs on the ground, red and a few yellow, seen near only (`detail_seen`), never
  drawn larger from further. They lie flat, so tufts stand in front of them.
- **Cost** at 2560x1720, best of 30 rounds: 0.4 ms in `orchard-rows-close-tiles`, 0.6 ms in
  `crowns-wood-and-orchard-close-tiles`, nearly all of it the ground's fragment shader (the noise of the patches and
  drifts). 0.1 ms over what was asked; taking the pasture's 15 m broad tone out of the orchard would give it back and
  needs `pasture_tint` split.

Gaps: the sketch's flowers show as speckle from the wide view, here a drift is a faint blush from there; the tufts are
larger and more regular than the sketch's; the apples have no shape from the side; the sketch's ditches between the
rows are the generator's, not this.

### A short sward seen near (2026-12-25)

A blade of a pasture or a salt meadow is one solid strip some 3.5 cm wide. Where it is no taller than four of its
widths (grazed grass, 10 cm) it looked, from a walk, like a field of small cones; on the slufter's salt meadow by the
lighthouse Pascal saw them. Such a blade is now marked when it is made (`CLUMP` in `plants.wgsl`), and where it is 4
pixels wide or more its strip draws three fine blades from one foot with the same nine points. No approved picture
changed. The far one-triangle form is as it was.

### Trees that stand (2026-12-10)

The pieces' drawing no longer has the crowns; `Pieces::trees` says them. The app stands them on the ground.

- **A tree is an instance of two shared shapes, and every proportion is the generator's.** (Since 2026-12-16 a
  crown not seen near is a quad turned to the camera with the same ellipsoid worked out in its pixels, and a near
  one its clumps of leaves; the ball below is gone.) One unit ball
  (20 segments by 12 rings, 440 triangles) was every crown, scaled in the vertex shader to `radius` along
  the ground and `crown_half_height` up and down, its middle `crown_middle` over the foot; one 6-sided
  cylinder is every trunk, `trunk_radius` wide and `trunk_height` high. The app has no proportion of its
  own: `TreeInstance::of` copies the methods of `StandingTree`, and a test holds the top of a crown to
  `height()`. A chunk has one instance buffer (48 bytes a tree), made when the chunk arrives (the
  fingerprint covers the trees, so a changed chunk comes again with new ones) and dropped with the chunk.
  Opaque, depth-tested and depth-writing, 4 samples like the ground. 20x12 was chosen by looking at a close
  picture: 12x7 showed its facets on a near crown, 16x10 still a little, and 24x14 cost 20 percent more frame
  time than 16x10 at the whole-map view (10 against 8 ms) for nothing more that I could see.
- **The foot is on the drawn ground.** Its height is `Terrain::height` at the foot, the same triangles as
  the mesh and the pointer (0 where there are none). A trunk is a flat-based cylinder, so on a slope its downhill
  edge would hang over the ground by `trunk_radius x slope`; the trunk goes down under the foot by exactly
  that (`trunk_sink`, the ground's slope from the heights half a metre either side; the steepest tree on
  the 30x26 map stands on a slope of about 0.8). That is the one thing here that is not copied from a method of the tree,
  and it is the ground's, not a proportion.
- **The look is the drawing's, made to stand.** Flat colour with at most three tones with hard edges: the
  crown's colour; that mixed with 16 percent white on the side towards the light; that darkened to 0.7 on
  the underside (normal below -0.15 high, my own threshold: the drawing has none). The light is where the
  drawing's lit patch is (0.3 of a radius to the north-west, which on a ball is a normal leaning 25 degrees
  towards the north-west, and a patch 0.55 of a radius wide, a cap 33 degrees across), so from above a
  crown is a disc with a lighter patch up-left, as the tilted drawing had. The line round it is the same
  ball pushed out 0.25 m along its normals and drawn with its inside showing (front faces culled), so only
  its rim shows round the crown, which hides the rest; it is the generator's 0.25 m stroke width, wholly
  outside the crown where the stroke was half in. The pieces' own top view drew crowns 85 percent opaque;
  these are opaque, because a crown that does not hide what is behind it cannot stand.
  The uniform carries the light, the cosines and the width, from `trees.rs`, so there is one place for them.
- **The shadow is cheap and kept.** A disc of the crown's radius, 0.35 of it to the south-east, in the
  generator's shadow colour at its 0.25 opacity, 48 triangles, each vertex 8 cm over `Terrain::height`
  there (the foot's height where there is none, so a shadow over a chunk that has not arrived yet is level
  rather than at 0). It is built once with the chunk, drawn see-through after all the ground and before all
  the trees. It follows the dune slopes without poking through in the pictures (checked on a slope turned to
  the camera and on the wood by the dunes). Overlapping shadows add, as the drawing's did. It is nearly
  all the trees hold: 144 corners of 44 bytes a tree, 6.3 kB, each with what the wind needs to move it.
- **Whose trees are drawn is decided by the sight, and the sight knows how tall the trees are.** The ground
  of every chunk is always drawn (the GPU cuts what is off the screen); a tree is 900 triangles, so a chunk
  draws its trees only if the camera's sight, grown by the widest crown of the chunk, touches the chunk
  (`scene::standing_in_sight`). `Camera::with_relief` is now given `Terrain::tallest` (ground or the top
  of a crown, whichever is higher), because the sight is the hull of the screen on the paper and on that
  height. A test puts every tree of the start map in 72 views (three zooms, two tilts, twelve turns) at sixteen
  targets each and holds that every tree with a crown point on the screen is drawn; with the ground's relief alone
  (before this) 17 of 381 000 shown (tree, view) pairs were missed, so the test has teeth. `Terrain::hit` still
  starts from `highest()`, the ground's: pointing ignores trees.
- **Pointing ignores trees.** A click through a crown lands on the ground behind it, because a tile is
  picked by its ground and a wood is its tile (a test projects the top of the tallest tree and points at it).
  A tree is not a thing to click.
- **The top view is the same trees seen from above**, with the same perspective: a wood at tilt 0 reads as
  discs with a line round them, larger than the drawing's because a 15 m crown is nearer the camera than the
  paper (d/(d-h)), and it hides the ground under it, the spot heights and labels included. `T` goes between
  the two as before.
- **`--seams` stays, and compares without the trees.** The generator offers no whole drawing without them, so
  `seams.rs` takes the crowns out of the whole drawing's text (`<circle>` with `fill-opacity="0.85"` and
  `stroke-width="0.25"`, which nothing else has) and refuses to run if it did not take out exactly as many
  as the pieces have trees (checked at run time and by a test). The chunked frame of `--seams` is drawn
  without trees too. The residual numbers are in "Measured".

### The trees' colours and shadows toward the sketches (2026-12-24)

- **Leaves are not drawn in the generator's crown colour.** It is a cool, strong green with a near-black core;
  the sketches' trees are olive to yellow-green. The shader moves each crown colour (`leaves_of`: red part of the
  way to green, dark ones lifted; `trees_shader::LEAF_YELLOW` and after), near and far alike, and the tones sit
  closer: shade 0.74, inside 0.68, rim 0.9, lit towards a pale olive. A grey leaf stays grey because the shift is
  of red towards its own green. Measured on the wood of `pond-map.png` (4a532b, 6d7836, 8b933f): ours 4b5626,
  6a7936, 909c43 (before 2e411d, 506c31, 99af4f). Far crowns are kept `FAR_KEEPS` darker, which puts them
  within a few levels of the near ones on the whole map (106,112,56 and 106,114,62).
- **In the drawing's light a tree's shadow is soft and lobed**, no longer the drawing's hard disc: the same 48
  triangles, full to 0.7 of the radius, gone at 1.16, its outline 8 percent in and out (`trees.rs`).
- **Trunks and branches are a dark olive brown**, the generator's warm brown times `BARK_GRADE` (the willow's
  trunk in `pond-map.png`: 4b4a2b, 555330, 5f5c33). A bark with its own colour, as the birch's, stays.
- **Each crown is lighter on top than below** (`CROWN_TOP`, 14 percent either way, by the leaf's height in its
  crown, near and far), which parts the crowns of a wood that the three tones alone ran together.
- Not done: the shadow by the sun (`passes.wgsl`) is still the smooth ellipsoid's, which landmarks share.

### Landmarks: the beach posts, the lighthouses and the groynes (2026-12-14)

What the generator says stands on the map (`Pieces::landmarks`) is drawn from Pascal's own models, made light
in Blender, each with its own picture (`landmarks/`: the placing and lighting in `mod.rs`, each kind's model and
size in a file of its own).

- *The beach post* (strandpaal, `beach_post.rs`): 2.2 m over the sand and 0.25 m wide, going 0.15 m into it. A
  real one is 4 to 5 m long and 20 to 25 cm square and stands 1 to 2.5 m out of the sand, which shifts round it
  (Pascal); the height within that is near the model's own proportion (1.90 to 0.22), stretched a little to it.
  A light copy of `docs/sketches/strandpaal.glb` (`art/map/models/strandpaal.glb`, 446 KB from 14 MB): 600
  triangles from 210 000, its own picture scaled to 512 pixels. Its red head has no number (Pascal 2026-12-18:
  "They dont need numbers"): the model's four "31"s were painted over in its picture with the red round them,
  a light pixel among mostly red ones and two pixels round it taking the mean of the red within 9 pixels.
- *The lighthouse* (`lighthouse.rs`): the Eierland lighthouse, 34.7 m high (Wikipedia, "Eierland Lighthouse"),
  as wide as the model is for that, about 8 m, 0.5 m into the dune. A light copy of
  `docs/sketches/eierland-lighthouse.glb` (`art/map/models/eierland-lighthouse.glb`, 1.4 MB from 30 MB): Pascal's
  own light version of it (`docs/sketches/eierland-lighthouse-fast-preview.glb`, 24 000 triangles, clean railings
  and panels) with the scan painted and baked onto it on a picture of 2048 (`bake paint 34.7 onto ...`, as the
  offshore one below; its roof, a blue-grey the sorting counts as glass, painted all in that). Before it, a
  decimated copy of 15 000 triangles; at 2000 the antenna on its top was a
  crumpled sheet and the lantern's glass had the frame's white smeared over it: the bake's reach (cage 1 % of the
  model, rays 3 %) picked colour off the thin parts beside a point, now 0.2 % and 0.6 %. Its normals are smoothed
  over their neighbours twenty times (`optimize-model.py`): the full model's own are bumpy at a scale its density
  hides, and the light copy, with its own normals or with the full one's taken over, had streaks of light and
  shade down the tower.
- *The round bale* (`round_bale.rs`): 1.45 m high, as long as the model is for that, lying on a harvested field
  with its axis where the generator turns it (`Landmark::turn`). Pascal's scan (`docs/sketches/round-hay-bale.glb`)
  is 1.2 million triangles, most of them loose straws: decimated to 500 it came out as scattered shreds, so its
  colour is baked onto a clean bevelled cylinder of its size (`bake onto`, 288 triangles, 116 KB; the cylinder's
  numbers in `round_bale.rs`). The bake missed most of the cylinder at the short reach, as it lies among the
  straws, so a model given with `onto` is baked again at longer reaches where it missed. It lies on a patch of
  flattened straw and shade (`Form::shaded`, `shade_under`): a dark rounded oblong of its own size just over the
  ground, part of its mesh, with the stubble standing over it. Without it the bales looked as if they floated
  (Pascal), and the occlusion pass gave only a broad halo.

*Fallen blocks* (2026-12-19; tiles README, "Fallen blocks lie at the foot of a chalk cliff") are a landmark
(`chalk_blocks.rs`) made in Blender by `scripts/chalk-blocks.py`: one fall's debris some years old, 18 blocks of 0.5 to
3 m in a fan 12 m across and 8 m out, the big ones at the outer edge, broken slabs with corners well out of square, two
to four of them knocked off and a few lumps standing out of their faces, flat shaded, tilted, some sunk up to 0.4 m,
532 triangles. Colours measured on photographs (`docs/coast-look-references.md`): tops white #f2f0ec, the foot dark
weed #444f46 and yellow-green algae #c0b48a for half a metre over it, the side over that the chalk (#e6e3db, by eye),
the picture's rows being heights so the weed's edge is level along a block. The first model was boxes with one or two
corners cut and the algae's colour over the whole side: it read as cream crates, not rock (2026-12-20). The model's cliff side is its `-x`; it
stands on the generator's bed (`Stands::AlongTheGround`, `Landmark::bed`), in the water at high tide at the sea's edge.
Each block casts its own shadow as an upright cylinder (`Casts::EachPiece`): one ellipsoid of the fan would shade the
ground between them. On `chalk-blocks-close-tiles` a 3 m block under a 100 m face is small, as it is.

*The groynes* (2026-12-18; tiles README, "Groynes, of stone or of poles"). *A groyne of stone* is in the sea's
bed, so the water does much of it: shallow over it, the waves break on it, the current goes round it. On its crest,
just under high water, lies a heap of boulders, a landmark (`groyne_stones.rs`): ten metres of 44 boulders of 1.0
to 2.0 m over a crest 4 m across, thinning out to its sides so the outline is ragged, rough spheres pushed out of
shape and halved to 1760 triangles, flat shaded, made in Blender by `scripts/groyne-stones.py`, pale and dark grey,
beige and brown, darker where the sea wets them and green with weed up to a height each, some all over (Pascal's
photographs of groynes of rubble; dark grey ones before them read as too uniform, a heap 8 m wide as a road). The
heap, and a groyne of poles, starts 20 m up the dry beach. Their tops stand out of the sea at every tide, the surf breaking round them. The dam's sides under
the sheet are painted on the bed where the tide uncovers them (`water.wgsl`, `groyne_stones`): the same boulders
seen from above, each rounded, darker to its rim and in the gaps, wet, green with weed where only the lowest tides
uncover them (the share each sample is stones is in the red of the ground's kind, up to a half, as the wood's floor
is all of it). First the whole groyne was painted, set blocks with thin lines: Pascal, "Looks like paving",
"Should be 3D". *A groyne of wooden poles* is a landmark (`groyne_poles.rs`): ten metres of two rows of poles 1.6 m
apart, set touching, 1.4 to 2.0 m out of the sand and 0.4 m into it, made in Blender by `scripts/groyne-poles.py`
out of 90 copies of Pascal's timber post (`docs/sketches/timber-post.glb`), by eye from his photographs of the
Zeeland coast. The scan's light copy has its colour baked onto 27 triangles (`optimize-model.py … bake`;
decimated as it was, the scan tore apart at its picture's seams), and each copy is cut at the height the sea wets
it, its wet part on a dark half of the picture, about 4500 triangles a stretch. Its colour is weathered half way to
grey, as the photographs' poles are, and each pole turned a quarter or more, so the marks the scan has on one face
do not stand in a line along the row. Five-sided poles of a painted picture came before it. Each pole stands on the generator's bed under it (`Stands::AlongTheGround`, from
`Landmark::bed`; the boulders too): a stretch at one level went down in steps of ten metres, and on the drawn ground, which in the
sea is the high-water sheet, the poles stood on the water. The poles fill their stretch from end to end, so the
stretches join with no gap. Scenarios `stone-groyne-at-low-tide-tiles` and `pole-groyne-at-low-tide-tiles`.

*How a model is made light* (`scripts/optimize-model.py`, Blender headless): the mesh decimated to a number of
triangles, its colour picture made one PNG of a given size, its metal-roughness and normal pictures dropped (the
map's flat look reads neither). A simple shape keeps its texture coordinates and its picture is scaled (the
post). A shape with many seams is baked (`bake`): its points joined first, decimated, given texture coordinates
of its own, and the full model's colour baked onto them in Cycles. Decimating the lighthouse as the post was left
lines across its tower: its points are split along the picture's seams and the decimation pulled the pieces
apart. Each light copy was checked beside its original in Blender, and looks the same.

*How it is read and drawn.* The app reads a model with its own small reader of binary glTF (`model.rs`: the first
mesh's positions, normals, texture coordinates and PNG colour picture; no crate for it) and holds it in the
program (`include_bytes!`), so a build without the file does not build. A kind is drawn with its picture by
its own pipeline, `modelled_main` in `shader.wgsl`: the picture's colour, lit as the map lights a thing that
stands, the crowns' tones, a sixth whiter towards the drawing's light and 0.7 of it away, worked out per point
from the model's normals on the CPU and carried in the vertex colour. The drawing's light is nearly overhead,
so how far a side faces it is measured against the light's lean and changes over half of that: a quarter of
the way round a tower. A change over a narrow turn showed every wobble of the lighthouse's decimated wall as a
streak. A landmark's foot is at the lowest of the
drawn ground at its middle and round its rim, so no side hangs over a slope. Its triangles are built each frame
in the world, as the map's walls are (1800 vertices a post, a post every 250 m, 45 000 the lighthouse); the
pictures go to the GPU once (the renderer's `held` lists them). The app reads PNG only (its pictures all are),
so the script writes PNG: the post's first light copy as JPEG was 73 KB, as PNG 460 KB, and no JPEG decoder was
worth adding.

*The lighthouse's dune is grown over with grass* (Pascal: "normally it's standing not on direct sand but more
of a dune with grass and things"): the meadow's grass grows round its foot, all of it within 15 m and less and
less of it to none at 22.5 m (half of the first 30 and 45, Pascal), a sample's chance a hash of where it is so the edge is ragged and the same whichever
chunk asks (`lighthouse::GRASS`, by eye; `landmarks::grass_round_the_lighthouse`, read by `Land::of` with the
lighthouses of the chunk and of those round it). The sand under it is not bare there, so the wind does not
ripple it. The drawn ground under it is greened towards the drawing's meadow colour by as much as is grown
over, at most 0.8 so a little sand shows through (by eye). At its foot is a ring of concrete 1.5 m past its wall
(`lighthouse::FOOTING`, `landmarks::FOOTING_COLOUR`, both by eye), as a lighthouse on land stands on (Pascal).
The mesh carries both to the ground's shader in its vertices' colour (green the grass, blue the concrete), as it
does whether the sand is bare (red); `Ground::with_grass` and `with_footing`.

*The offshore lighthouse stands on its stones, in the water* (Pascal's model after the Roter Sand,
`docs/sketches/offshore-lighthouse.glb`; `art/map/models/offshore-lighthouse.glb`, 4.6 MB from 50 MB: Pascal's own light version,
`docs/sketches/offshore-lighthouse-fast-preview.glb`, 48 600 triangles, and 8000 of stones, with the scan's own
photograph baked on, on a picture of 2048: `optimize-model.py ... bake stones 31 onto <preview>`; Pascal liked
the photograph's real look more than the flat paint, `paint 31`, which the Eierland one has). Made from a clean
light model its railings, panels and ribs are crisp, where every decimation of the scan, at 15 000, 25 000 or
35 000 triangles, left them lumpy, and so did AutoRemesher's quad remeshing at up to 75 000 (it follows the
scan's wobbly railings). Its gallery and railings had black specks: the light version has thousands of small
triangles there, each baked to a small piece of the picture from one spot of the photograph, and on a rivet, a
shadow or a gap between the railing's bars that spot is dark. Pascal's light version is no longer on disk, so
the model was not baked again: `scripts/repaint-model-top.py` paints over the dark of each triangle from the
tower's top to the lantern's glass in the flat paint of the scan's face it looks at (`model_paint.py`, the
paints `paint` sorts the scan into), keeping the photograph's red and white, the glass, the lantern and the
tower as they were, and fills the picture's empty space between its pieces so it cannot run into them as the
picture is made smaller (2026-12-18, Pascal: "solve any issues you see"). Painting each triangle over whole
put red tongues on the white under the corbels, where the scan's photograph has red run into it, and made the
lantern's glass a checker. What follows is how the decimated one got as far as it did. At 1024, unwrapped as the
Eierland one was, the tower was blurred (Pascal: "texture very low quality"): the light mesh's thousands of small
pieces, each with its margin round it, left the tower 19 % of the picture, and the stones took a third. Now the
pieces are joined at up to 80 degrees and packed tight (57 %), the stones have a strip of 12 % of their own, and
the picture is 2048. Pascal's own unwrap cannot be kept: the mesh is welded before it is decimated, or it cracks
along the seams, and welded the decimation drags the picture across them (the red band smeared over the white).
Three more things Pascal saw close up: a dark line down a seam of the tower, which was the empty picture's
black run into a piece as the picture is made smaller (the space round each piece is now filled with its edge
colour, 16 pixels out, `filled`); dark creases down the shaded side, the light mesh's lumpy wall (its normals
are smoothed 40 times, from 20); and black strokes along the galleries' railings, which are in the scanned
model's own picture, flecks of what was seen between the bars, so no bake can take them out. Painting the
railings' band white over the bake gave a white wall with holes and a sawtooth edge on the red (Pascal: "this
not acceptable"). So the lighthouse is painted (`paint 31`; Pascal: "optimize model and paint it your self"):
the scan's colours are sorted into five paints, each its median colour (red, white, black, glass, and dirt
counted as white), the shaft painted in bands by height from a strip of the picture so their edges are level
and sharp, the part above it from the full mesh's faces, anything dark under the roof white (it was seen
between the bars) and the roof dark all over; the decimation keeps most triangles for the gallery, railings and
lantern (`PAINT_KEEP_TOP`), where an even one made the railings a lumpy wall; triangles too small to bake take
their paint from the strip. Painting each light triangle flat instead gave a sawtooth wherever one straddled
red and white. Its foot is at the foot of
the mound the generator raised the sea's bed to (`Stands::OnItsMound`, `atrium_tiles::Mound`), not on the drawn
ground: low water, 1.4 m under the sheet of the sea. The model's stones lie on the mound's apron, made in Blender
with the same numbers (`optimize-model.py ... bake stones 31 paint 31`: rough icosahedra, granite grey, dark and weedy
where high water wets them). The water does the rest, as the mound is in its bed: a ring of breakers round it,
the waves cut behind it, at low water its top dry. *Only the stones on the apron are modelled*: the sea is a sheet
at high water's level with the bed painted on it, and what of a model is under the sheet is hidden at every
tide, so the mound's sloping side has none, and the mound's top is just under high water so its stones show.

*The lighthouses shine by night* (2026-12-18; Pascal: "The lighthouse light at night"; `landmarks/lamp.rs`, the
light in `passes.wgsl`'s `lamp_light`, its numbers in `frame.look`). Each has the character of a real light. The
Eierland light is a group of two white flashes every 10 s, Fl(2) W 10s, seen 29 nautical miles (Wikipedia,
"Eierland Lighthouse"; Lighthouse Digest): two beams a turn apart by 1.5 s of the 10, turning clockwise. The Roter
Sand has been dark since 1986 and is a day mark now (Wikipedia, "Roter Sand Lighthouse"), so the offshore one shines
as its successor on the same bank, the Alte Weser, does: a fixed light, white, red and green by sector (F WRG;
Wikipedia, "Alte Weser Lighthouse"). The lamps come on as the sun sets, from 1° over the horizon to whole at 6°
under it, the end of civil twilight (`sun::Light::lamps`, by eye). The four lamps nearest the eye are told to the
frame each frame (`lamp::told`); the pass that adds them runs only then.
- *The light is added over the frame, along each pixel's ray, not cast.* The lantern is a glow round the ray's
  nearest point to the lamp, in front of what the pixel shows; a beam is a cone, bright where the ray passes close
  to its line, and flashes the lantern when it points at the eye. The sky is light too: walking, the frame's sky has a branch of
  its own, which returned before the lamps were added, so from the beach a lantern had no glow and no beam
  (Pascal: "from close by the lighthouse not working"). The glow shows on the lantern's glass, which the model
  has in front of the lamp (`LANTERN_GLASS`).
- *A fixed light's haze falls off exponentially, in a thin slab at the lamp's height.* Over a dark night in
  linear colour a hundredth of the light shows: a fall as the distance, then as its square, lit the sea out to the
  map's edge 500 m away, as a fan of coloured searchlights. The slab and `sector_metres` keep it round the tower.
- *The light falls on what faces it, by the light's real brightness* (`lamps_falling` in `passes.wgsl`; Pascal
  2026-12-18 chose "lights on the ground"). Each light's intensity is its nominal range by IALA's rule from
  Allard's law (`lamp::intensity`): the Eierland's 29 miles is 3.6 million candela, the Alte Weser's white 23 miles
  370 000 (its list gives 424 000), red 19 and green 17 miles a fifth and a tenth of that. A point takes the
  intensity towards it over the square of its distance, times how much it faces the lamp: its way from the depth
  of the pixel and its neighbours, and a level surface's faces turned every way by the waves' slope, Cox and Munk's
  sea of the wind (`waves::sea_slope`; 0.15 at 4 m/s), so the waves' faces towards the lamp take it. The beam is
  aimed level, its light falling off below it as to its sides (`beam_spread`, 2°), and the lit colour is the
  drawn one times one more than the lux over the night's (`lamp_night_lux`, 0.1, a moonlit night, by eye).
  Measured, it lights nothing on the start map: from a lamp 50 m up, the beam reaches the ground about a
  kilometre out, past the edge of a map 1.35 km across, and at 600 m it has under a hundredth of its light left
  below it. A night ten times darker changed no pixel; a beam five times deeper (10°, a test only) floods the land
  north east of the tower. As at a real lighthouse: near the tower the beams sweep overhead and the ground stays
  dark. Cost: four depth reads and a loop over the lamps a pixel, at night only.
- *By day the lighthouses cost nothing* (2026-12-26). They did, 0.2 to 0.3 ms in every frame that has a compose pass, on maps
  with no lighthouse too: the pass had come to do more than lamps, so it ran by day, and each pixel worked out its surface's way
  and its ray before it asked whether a lamp was lit. The first lamp told is out where all are, so both functions ask for that
  one first, as one number of the uniform (a loop over the four gave half of it back); a test keeps it first.
- By eye: the lamp's height in each model (`lamp_at`), the sectors' bearings (they turn with the tower, which faces
  out to sea), every number of `frame.look`'s lamp lines.

- *Their shadows by the sun* (2026-12-18, Pascal: "things should have shadow default"): a landmark casts its
  shadow in the trees' pass (`passes.wgsl`, `fs_shadow`; `landmarks::casters_on`, `Casts`), given as a tree is: a
  post and a lighthouse as an upright cylinder of its height with a rounded top, as wide as its model reaches
  round the middle half of its height (the middle of its points' reaches, so the gallery, the lantern and the
  footing do not widen it; a square post's points are its corners, so it casts as wide as seen corner on), a bale
  as an ellipsoid of its size. The pass already keeps a tower out of its own shadow. They are found with the
  landmarks when a chunk comes or goes, and all of them are asked for when the sun casts: there are few, and
  each one's box is clipped to the screen. A groyne's stretch of poles casts each pole as an upright of its own
  (`Casts::EachPiece`), standing on the bed under it as high as it stands out of it and as wide as it is: the
  poles are the model's pieces, its points joined by its triangles and by being at the same place (the
  model's points are split where its picture is, so a pole came out as twelve pieces), less each pole's flat
  cap under its foot; 90 a stretch of ten metres, the few broken off short among them. Lit poles touching in a
  row shade the sand as a fence does, and between the two rows. The trees' pass took 0.02 to 0.12 ms a frame on
  the start map with them. A groyne's stones cast none: they are the bed's.

- *Which way they face* (2026-12-18): a post is set square to the shore, its faces up and down the beach and out
  to sea; the offshore lighthouse faces out to sea from the beach it stands off, so its white sector shines out
  along the way in and it is dark towards the land (it faced east on every map, which on the sea-bay scenario was
  the beach). A bale lies as the generator turns it; the Eierland lighthouse has its door to the land, the way from the
  beach post it was found behind (`lighthouse` in the generator's `height/mod.rs`; the model's door, its porch
  and steps at the foot, is to its south), its beams turning.

Known gaps: no outline; no light leaks from the lantern below its beams (a real lens spills some, for which I found
no figure), so at the map's scale the light on the ground is not seen; seen from a map's width a post is under a pixel,
as a real one is.

### Timber: fences, gates, stiles and bridges (2026-12-25)

The generator says where each stands (`atrium_tiles::Prop`, the tiles README, "Timber props"); `src/props/` says how
it looks. The models are made by `scripts/timber-props.py` from Pascal's scans in `docs/sketches/` (their sizes
measured, their colours the scans' tones on one 1024 picture, `art/map/models/timber-atlas.png`): a post 40
triangles, a rail bay 112, a wire bay 64, a handrail bay 88, a bridge's post 40, a narrow gate 192, a wide gate
272, a stile 256, a deck module 142, a deck's end 60, a pile 38; the scans have 61,000 to 1,340,000 each.
A bay is stretched to reach from post to post and leans with the ground; posts stand upright, square to the fence.
A bridge is deck modules of 1.2 m stretched to its length with an end board on each bank, handrails and their posts
on a bridge, piles under a plank. Each piece and tone varies a little by its place.

Every piece of a chunk is one instance (`props.wgsl`); a chunk's instances are remade when it or a neighbour
changes and drawn only when the chunk is in view. A part fades out by `detail_seen` of its thinnest timber
(a post 0.15 m, a rail 0.08 m, a wire 0.03 m), so a wire goes first, then the rails, the posts last; decks and
piles stay. A frame at 2560x1720 costs 0.0 to 0.1 ms more with them than without (`--bench-profile timber-…`).

Seen and set three ways: `J` in the window, `world {"timber": false}`, `--no-timber` with `--picture`. `map` lists
the fences as runs, the gates, stiles, bridges and lone posts with their places; `probe` names the prop under a
point. Bench: the `timber-*-tiles` scenarios.

By the sun each part throws the shadow of its own shape (`props/bars.rs`: its posts, rails and boards as bars; "The
trees' shadows by the sun"), as strong as the part is drawn from there, so a shadow goes with its rail. By the
drawing's own light timber throws none, as a landmark does not.

Decisions that look wrong and are right:

- **A wire throws no shadow.** A real one is 3 mm thick and its shadow is washed out by the sun's own width a third of
  a metre behind it; the 3 cm it is drawn at would lay dark lines on the grass that are not there.
- **A wire is drawn 3 cm thick**, ten times a real one: the real one would never be a pixel.
- **The models are built, not decimated.** A scan of thin parts decimates to shreds, and its colour carries the
  dirt and shadow of one spot, which repeats along a fence.
- **Fences are gone from a wide view** (a post is under 1.25 pixels beyond about 200 m across at 1600 pixels);
  the field borders' lines of the drawing stay.

Known gaps: a rail's sag and a pile's tip are not in their shadows; a walker on a bridge follows the ground under it, not the deck; a path
through a hedge has no gate, as no hedge is drawn; the reed screen is not placed.

### Birds (the herring gull 2026-12-17; the buzzard, the carrion crow and the white stork 2026-12-25)

A bird that flies over the map is drawn from Pascal's model of it, as a landmark is, but its model moves
(`birds/`: the placing in `mod.rs`, a gull's visit in `flight.rs`, a course of legs in `course.rs`, how each
species flies in `habit.rs`, which comes over what in `choice.rs`, which birds are in the window in `sky.rs`,
the skeleton and clips in `skeleton.rs`, each species' model and numbers in a file of its own). Pascal: "the goal is to dont have them detailed in view just
from above .. so we can see them when where looking top down flying around and doing animations on them".

**The three, each as it is known from its flight alone:**

| | buzzard | carrion crow | white stork |
|---|---|---|---|
| wingspan | 1.24 m | 0.91 m | 1.91 m |
| flies | circles on spread wings, climbing, then glides off | straight across, beating all the way | circles, wider and slower, then glides with a few deep beats |
| circles / glides or passes at | 8 / 11 m/s | 11 m/s | 9.5 / 13 m/s |
| circle | 15 m, 2 to 3 times round | none | 21.7 m, 1.5 to 2.5 times |
| wingbeats a second | 3.4 | 3.4 | 2.9 |
| level | the gulls' | three quarters of it | the gulls' |

- **The sources.** Wingspans and cruising speeds (buzzard 11.6, sd 2.7; crow 13.5, sd 2.6; stork 16.0 m/s) are
  from Alerstam and others, "Flight speeds among bird species", PLoS Biology 5 (2007) e197, Protocol S1, read.
  The stork's circle of 21.7 m is from GPS tracks (Ákos and others, PNAS 2008, as given in arXiv 1012.0434,
  read), and its 9.5 m/s circling from a search result's summary of the same work. The crow's 3.4 beats is the
  rook's, its twin in size (Ling and others, J. R. Soc. Interface 15, 2018, 20180653, as a search result
  summarised it). The buzzard's 3.4 and the stork's 2.9 are worked out with Pennycuick's equation (J. exp.
  Biol. 150, 1990, as quoted) from Alerstam's mass, span and wing area. The crow's and the stork's speeds are
  the slow end of what they do, as the gull's is, so a bird can be followed. By eye: the buzzard's circle (the
  rule that a circle goes with the wing loading would give 11 m from the stork's), its circling speed, the
  climb of 1 m/s (a steppe buzzard's mean in a thermal is 1.9, from a search result) and sink of 0.8 m/s, the
  turns, when the beats come, the crow's changes of course and how crows follow one another.
- **A course is legs** (`course::Course`): each a turn, a speed, a climb and a wing posture, which pass into one
  another over one or two seconds, and bursts of wingbeats that are taken up and let go in a quarter of a
  second. The way is worked out once, and the bank is the angle that turn and speed ask, so the two cannot
  disagree. A soarer flies two half circles of slightly different radius and then a glide; a crow legs of
  2 to 4.5 s that stray at most 17 degrees from the way it came.
- **The models** are made by the same two scripts (`800 512` triangles and pixels for the three). `rig-bird.py`
  has each species' joints, wing postures and stroke: the buzzard two more bones, a half of the tail each,
  to fan it; a soarer a third clip, `Soar`; the tip lags the shoulder in a beat, and the body rides against the
  wings. A scan that came out belly up or nose down is turned and levelled there. The buzzard's and crow's
  pictures are tinted (the scans' grey-brown read mauve and grey in the map's light), and colours are rounded
  to tones, which also brought the buzzard from 600 KB under the budget: 402, 213 and 292 KB.
- **Which comes is by what is under the window** (`choice.rs`: the share of each kind of tile at 48 points,
  each kind a weight per species): gulls over sea and beach, buzzards over wood and open ground, crows over
  fields and pasture, storks over wet meadow and polder at a tenth of their weight (over wet ground about one
  arrival in eight). Crows come alone, in twos or in threes, 1 to 2.4 s apart, holding one course. A scenario's
  `birds: buzzard` has only that one. A change of the map takes a table of its tiles' kinds again
  (`birds::Underfoot`); the window over it is looked at when a bird comes, not every frame.
- **A soaring bird drifts with the wind, slowly** (`habit::DRIFT_MOST`, 1.2 m/s): the circle is begun upwind
  by half the drift of the circling. The gulls and crows fly in still air as before.
- **A soarer begins at most 6 m under its level** and climbs on past it: from the whole climb (up to 18 m) one
  put by hand at 12 m began under the ground.

- **The model** is made in two steps in Blender, both scripts: `scripts/optimize-model.py <scan> <light> 600 512
  bake` makes it light, and `scripts/rig-bird.py <light> <output> herring-gull` lays it flat at the living
  bird's wingspan (1.36 m), gives it five bones (the body, a shoulder and a wrist to each wing) and two clips,
  each a loop: `Glide` and `Flap`, one wingbeat. `art/map/birds/zeemeeuw-overhead.glb`: 600 triangles and a
  picture of 512 pixels, 0.4 MB, where the scan has 466,404 and the rigged model before it had 8,243 and 11 MB.
- **The flight** is a gull's over land, as a visit (`flight::Visit`): the bird comes into sight circling, to
  the left or to the right, soars on still wings, banked into its turn by the angle a level turn of that speed
  and radius asks (its tangent is the speed squared over the radius times the pull of the earth: 8 m/s round
  18 m is 20 degrees), then rolls level, flies straight on flapping at 10 m/s, and goes out of sight: 1 to
  2.75 times round and six seconds flying on, 20 to 45 seconds in all (it was 12 to 19; Pascal in the game:
  "they are gone to fast leave them like 20~45 sec"). Each visit has its own way round, heading to come on
  and number of turns, so its own heading to leave on. A gull put in a scenario by hand flies through the
  air and the air moves: its circle drifts with the map's wind, and flying on the wind is added to where its
  bill points. The gulls of the sky fly in still air (below).
- **The birds belong to the view, not to the map** (`birds::Sky`). While the window has room for a gull's
  circle and a half (54 m of the level the gulls fly at: the map seen from afar), a bird comes into sight
  every twenty-four seconds or so, somewhere inside the window: one or two in sight most of the
  time (a flock of crows three at once), never more than seven. The level they fly at rises with the eye (`sky::View::of`): as high under it as
  leaves the window 1.6 circles, which is 91 m under an eye that looks straight down, no lower than 25 m over
  the ground the camera looks at, and no higher than half the eye's height over it. From 150 m the gulls are
  58 m up at life-size flight. From an eye over 183 m up they are at half its height, and there the window
  shows more of their level than their room, so they are flown and drawn as many times larger
  (`View::larger`, `Visit::flown_larger`): the circle so many times as wide, the speeds so many times as
  fast, the bird so many times as large, the bank and the time the same. A gull is so as large and as fast
  in the window from wherever the map is looked at; with a map of 70 by 70 tiles whole in the window the eye
  is 2.08 km over the ground and a gull is 1.04 km up, its circle some 400 m across and the bird 23 to 54 m. They are of the view, not of the map. One that is out of the window is gone, and is not kept or brought back. When the person comes
  nearer than afar, the gulls in sight roll out of their circles and fly on out of the window, and none
  come. Key `B`, `world {"birds": false}`, `--no-birds` on a `--picture` (one asked for with `spawn` comes all the same); the map's window, the headless
  world and a `--picture` start with them, the drawing's layer is without them.
- **How it came to this.** The first flight was one circle flown flapping for four seconds and gliding for
  three by the clock; Pascal asked whether that is how gulls fly, and it is not: a gull circles when it soars
  and flaps when it goes somewhere. The second soared over two places and flew between them, always turning
  left, and flew back up the wind to end where it began; Pascal: "It can go either way", and "the bird it
  self can fade in and out and pop up", which takes away the need to end where it began. The third came again
  and again to a place of the map for 30 to 40 seconds; Pascal: "Like fly for 15 sec or so only from a far if
  moving out of screen it's gone and if zooming it flys out of screen".
- **Every frame** the pose of that moment is worked out and the model's points moved by it on the processor
  (`Rigged::skinned`), turned to the heading and bank, lit as a landmark is (`landmarks::lit`) and written into
  the buffer the species has (`Renderer::keep_modelled`). How much of a bird is seen is its colour's alpha; a
  bird out of sight has no triangles.
- **In the bench** a scenario has the sky's birds with `birds: on` (`gulls-from-afar-tiles`; key `B` in its
  window), and may put a bird over a place by hand with a `bird:` line, to see one close
  (`gull-soaring-close-tiles`, `gull-flying-on-tiles`, `gull-coming-into-sight-tiles`): that one comes again
  to its place, visit after visit (`flight::Returning`).

Decisions that look wrong and are right:

- **The points are moved on the processor, not in a shader.** A gull is 619 points that follow at most two
  bones; a hundred gulls are 62,000 matrix products a frame. On an M3 Max posing, moving and lighting
  one is 0.010 ms a frame for a gull and 0.014 to 0.016 for the three (800 triangles), five in sight 0.07 ms,
  and keeping the sky under 0.0001 ms (2026-12-25, best of 40 rounds). It reuses the landmarks' pipeline and vertex
  whole. A shader's skinning needs a vertex of its own with joints and weights, and a buffer of bone matrices
  for each bird: worth it at thousands of birds, not before.
- **There is no clip for a bank, and none for a flight with travel.** The model before this one had six clips
  (two banks, a single beat, a pass 36.5 m long). A bank is a roll of the whole bird that follows from the turn
  it flies, and where it goes is the path's: both are worked out, so the model has only what its wings do.
- **The two clips do not share a pose at their ends.** A wingbeat that starts and ends in the glide's pose
  makes steady flapping pause at every beat. `Flap` is one beat of steady flapping, and the app mixes the two
  poses at a change (`Pose::mixed`).
- **A gull is drawn one and a half to three and a half times life size, each its own** (`DRAWN_AT`, one range for all, so a stork stays as much larger than a crow as it is),
  the one thing here that is not at its real size.
  It is 1.36 m across and its circle 36 m: a window with room for the circle shows a life-size gull 21 pixels
  wide, at any zoom, so long as the gull can be that near the eye, and nearer the eye it crosses the window
  too fast. At 25 m up it was 16 pixels from 150 m; Pascal: "i think it needs to fly higher", and the level
  now follows the eye. In the game he then saw none ("i dont see any"): two were
  there, 18 pixels wide over a meadow. Called in one at a time at life size, three and five times
  (`spawn`), he found life size "to small", three times "better", then "between live size and 3x", and then: "1.5x and
  3.5x or something is fine as well just change sizes up bit once a while they dont all are at same height
  right". So each gull has a size of its own between the two, even over the range, and all still fly at the
  one level: a larger gull stands for one that flies higher, nearer the eye; it does not fly higher (it
  would leave the window sooner) or faster across the screen. A gull put in a scenario by hand has its
  height said and is drawn at the middle, two and a half times. The level had a ceiling of 300 m at first,
  so that past an eye about 390 m up the gulls got smaller again; on a map of 70 by 70 tiles seen whole they
  were one to three pixels and he saw none a second time, and the ceiling went.
- **The gulls of the sky do not go with the wind.** The window shows 58 m of their level (or that many times
  larger a flight), and a circle that drifted with the map's 4 m/s was out of it in ten seconds and the gull
  gone: much of "they are gone to fast" was this, not the visit's length. A real soaring gull does drift;
  these hold their place over the ground.
- **Half the eye's height, and larger, is Pascal's** ("i think they should fly halve the height", of gulls
  91 m under an eye 1.3 km up, which swept across the window when the map was moved). Nearer the ground they
  move with the map more than with the camera. Flying them larger is what keeps them the same in the window;
  without it they would be a few pixels again. A gull that came for one view flies on when the view gets one
  and a half times nearer or further (`OTHER_VIEW`, by eye), since it is flown and drawn for the view it came
  into, and new ones come for the new view.
- **Something can be asked to come: the `spawn` tool and the `N` key** (`control/commands/spawn.rs`,
  `Sky::call`). `spawn {"what": "herring-gull", "at": [east, north], "size": 3}` brings one into sight now,
  round the place or the middle of the view, at a size if one is said, whether or not gulls come by
  themselves; after that it is a bird of the sky as the others are (a crow comes across the view and is over
  the place six seconds later). It was built to judge the size in the game, one gull at a time. The tool takes a name and not a bird on purpose (Pascal: "try to think not just
  a gull but any other thing later as well"): what lives in the world later (another bird, an animal on the
  ground) adds its name to the same list, and `N` calls each in turn. Today the list is the birds' species,
  and `World::spawn` takes a species; the first thing that is not a bird is what gives it a wider type.
- **The gull flies at the slow end of what a herring gull does**, 8 m/s soaring and 10 m/s flapping along,
  where it had 10 and 12. Flying high under the eye made it cross the window's height in under five seconds;
  Pascal: "it goes to fast i think". Slower than this a gull does not fly, so the next step, if it is still
  too fast, is not the speed: it is how near the eye it flies.
- **A bird comes from nowhere and goes nowhere.** It fades in over its place and fades out flying on, a
  second and a half each. A flight that never leaves sight has to end where it began, which made the gull fly
  back up the wind after every circle and turn the same way every time; seen from above for a moment, a gull
  that is there, circles and is gone is what a person sees of one.
- **What is in the sky is worked out from the clock, and only where a bird came is kept.** The clock is cut
  into slots of twelve seconds, and whether a bird comes in a slot, when, where in the window and how it flies
  are numbers that belong to the slot (`sky::arrival`). So a picture of a moment has the birds a window left
  open with a still camera has, and the bench's pictures of them can be approved. A bird's place is kept from
  the moment it came, as the window may have moved since; that is the one thing a picture cannot know, and a
  picture takes the window as having stood still.
- **"From afar" is the room the window has, not a height.** The first rule was the eye 35 m over the gulls:
  the window then shows 22 m of their level and a circle is 36 m across, so every gull was out of the window
  in a moment and the sky was empty. It cost a picture with no gulls in it to see.
- **The sky is kept inside the frame's own draw list** (`Screen::draws`, behind a lock), though that only
  reads the screen otherwise: the birds need the frame's camera and clock together, and the three things that
  draw a screen (the window, the headless world, the bench) would each have to remember to step them.
- **A bird put there by hand takes the same time from one coming to the next** (`Returning::period`), though a
  visit circles for a part of a turn of its own: the one that circles less is out of sight the longer. So
  which visit a moment is in is a division.
- **A bird seen in part is a grain, not see-through paint** (`modelled_main` in `shader.wgsl`): it covers
  that share of each pixel's four samples, moved by half a step from pixel to pixel. Blending would need the
  birds drawn after everything under them, and the plants are drawn last so that the passes over the frame
  read the depth before them; a share of the samples needs no order, and the grass under a fading bird is drawn
  in the samples it leaves. The landmarks share the pipeline and are all seen, which is left exactly as it was.
- **The bird's bill does not point the way it goes over the ground.** It points the way it flies through the
  air, and the wind is added: across the wind a real bird crabs, and from above that is what shows the wind.

- **A bird's shadow is as large as the bird is drawn, not as it is in life** (`placed`, the plates of `Rigged::plates`,
  which follow the wingbeat). A real gull 25 m up throws a shadow that is hardly there: its wing is 0.2 m deep and the
  sun's own width makes the edge 0.27 m soft at noon. Drawn so, it cannot be seen from any view the birds are seen in.
  At the size the bird is drawn (1.5 to 3.5 times) it is a soft, faint bird on the grass, and it is what says how high
  the bird flies. Past those sizes it fades out, and is gone at twice them: from high over the map a bird is flown at
  half the eye's height and drawn many times larger, and its shadow would be a smudge as large as a tree among the
  trees, far from its bird. It often lies outside the window: at 15:00 it is about as far from the bird as the bird is
  high.

Known gaps: the herring gull has one way of flying at one height, and in the last second of its circle its
bank eases off while it still turns at the full rate, then the turn stops and the speed jumps from 8 to
10 m/s (the three later birds do not; the gull is left as its approved pictures have it). No bird goes
anywhere in particular (a real one to the shore, a ploughed field, its nest), though which species comes
follows the ground; a buzzard does not sit, crows do not land, and the storks of the sky are not those of the meadows
(which fly too: "A stork takes wing"). A soarer's climb does
not stop at a cloud and there are no thermals to see; two buzzards together do not happen. No bird comes while
the horizon is in the window; in a strong wind a gull is blown far along; a change of wind moves a hand-put
bird at once; ground higher than the bird flies is flown through; birds do not take
the hour's light beyond what a landmark takes. A crow's deep upstroke, seen with the camera tilted, hides the
near wing for a frame or two, as geometry has it. The models are light scans: the stork's neck and the crow's
feathering are thin close to. The gull's wingbeat rate is from a search result's summary of a note in The
Condor (1948), its speeds remembered from Alerstam and others (2007), and its numbers otherwise by eye. The
gull's body is 0.75 m long at its wingspan, where a herring gull is about 0.57 m: the scan's own proportions.

### Animals: sheep, cows, mallards, swans and geese (2026-12-25)

Sheep and cows graze the pastures, mallards and a pair of mute swans live on the waters, geese graze beside water
and swim on it (`animals/`: which live where in `herds.rs`, on what ground in `habitat.rs`, what each does in
`behaviour.rs`, the baked poses in `pose.rs`, what a frame draws in `view.rs` and `gpu.rs`, the shader in
`animals.wgsl`; a species is one file of numbers plus its two models). Pascal made the models and asked for the
animals to be in the game, moving so that they look natural, with everything still smooth.

- **The models** are made from his scans in Blender, by script: `scripts/optimize-model.py` makes a scan light
  (the sheep's and goose's wool and feathers come out as shreds, so `scripts/animal-shape.py` gives them a clean
  shape to bake onto), `scripts/rig-animal.py` turns each to face forward at its real size
  (`scripts/animal_align.py`), gives it bones and its loops (Stand, Walk, Graze, GrazeWalk, Look, LieDown, Lie;
  birds also Swim, Float, Dabble, Preen, Sleep) and writes `art/map/animals/<species>.glb` (500 triangles) and
  `<species>-far.glb` (120), each with a picture of 512 pixels (1024 for cow, sheep and seal). The model says how far its own steps carry it and
  how deep it floats.
- **To see what the making of a model lost**, `scripts/compare-to-scan.py` lays each animal beside its scan from the
  map's own camera, from the side and from above: both in one light, the pictures' colour alone, the two outlines and
  what the app draws, one sheet a kind and one of all, and prints what it measures (its docstring says what). The
  scans are not in git; `<scans>` is the folder that has `fox.glb` and the rest:
  `/Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/compare-to-scan.py -- <scans> <folder> [<kind> ...]
  [--app target/release/atrium-map] [--trial <model.glb>]`. **After making or painting an animal** run it with
  `-- <scans> --check [<kind> ...]`: it fails if too much of a near or far model has a colour the scan has nowhere near
  that place (`foreign`). The hare has the most left, 0.7 %, low on its thin legs; the far models' (hare 3.4 %, stork
  2.0 %) is the picture sliding over 120 triangles, two pixels at the size they are drawn.
- **An animal's rays start 2 % of its size over the light skin and reach 4 %** (`optimize-model.py ... bake [onto
  <shape>] animal`). They started at 0.2 %, as a landmark's do, but a skin of 500 triangles lies up to 2 % inside or
  outside the scan's: they began inside the scan and brought back the far side of an ear, a leg or the belly, the brown,
  white and black spots on nearly every animal. More triangles or pixels would not have helped. The scan's facets, which
  500 triangles have not, are painted in as light and dark at a strength of 0.2. `into <near.glb> <far.glb>`
  puts a new picture in models already rigged (then, for the cow, `black-coat.py` on both, the near one with
  `cow-brown.png` after it).
- **The animals belong to the map**, not to the view (the birds do): which live where follows from the ground and
  the seed, and what each does from that and the clock, so a bench picture of them can be approved. A field or a
  water that runs over several chunks is one (`herds::join`); painting a tile remakes the herds only of the
  chunks whose ground, fields or waters changed.
- **What each does** is a function of herd, animal and time (`behaviour::state`), with no memory: time is cut
  into rounds of 90 to 300 s, and each round is worked out from where the last one ended and where this one
  ends. So a herd can be asked about at any moment without stepping up to it, and a herd out of view costs
  nothing. A grazer grazes (short walks of a few centimetres a second with the head down, standing between, a look
  up now and then) or lies down to ruminate, a sixth of the rounds, most of the flock together with stragglers.
  A water bird floats, dabbles, preens or sleeps, and between those its pair or group paddles off a few metres
  together, up to three legs a round, and back. A walking step is as long as the model's own (no planted foot
  slides more than 4 cm, `animals/pose.rs`), turns are limited.
- **Sheep and cows drift over their field**: the herd has a chain of up to nine places, 3 to 5 m apart, and goes a
  place a round along them and back, grazing on the way (not in the round in six it rests). Measured over ten
  maps: in a herd of 7 two are walking on average, and the herd is some 25 m from where it was at some time in an
  hour (median). Grazing stock cover 4 to 14 km a day on open range (a search summary of pedometer and GPS
  studies, not the papers); on a map's field the drift and the grazing step rate are by eye.
- **A paddling bird has its own course** round the group's: a bow of up to 0.6 m, the same side for all, and each
  strays a little to either side and along it in its own time, sets off up to 0.8 s after the first and goes a little
  faster or slower, so a pair is now abreast, now one behind.
- **Mallards and swans walk ashore** and graze there, some of them, some of the time, as the geese go to the water and back. Their home
  stays the water. Each group has at most one place ashore, the nearest within 35 s where a bank lets all of it up:
  shallow water beside dry pasture or damp grass, gently sloping, with no reed, path, fence, tall growth or quay on
  the way, and nobody else's. It is chosen after every animal of the chunk is placed, so no other moved for it. Six
  times in ten that it leaves its spot it goes there, for two rounds, and in half of the second ones it lies down. A walker sends it back to the water.
- **No water bird is on the sea's water or within 50 m of it** (`animals/brackish.rs`; Pascal: "ducks never be near river
  in to sea"): the sea, a creek, a slufter, and a river, canal, ditch or stream as far up as the tide reaches, 250 m. It
  is the ground's own flag (`SWIM`, `WATERSIDE`, `SHORE`), so none is put there, paddles there or flees there. What each
  may be on: **mallard and mute swan** fresh water away from the sea's, and the low bank beside it at their place ashore;
  **goose** pasture, also by the sea, and that same fresh water; **heron** the shallows of water the
  tide does not reach, up to 0.3 m deep, and 3 m of its bank; **grey seal** sandbanks and beaches, the one animal of the
  sea; **stork, hare, fox, roe deer, sheep and cow** dry ground only.
- **Feet are on the ground or on the bed, never on the water** (Pascal: "heron is standing on the water"). What is drawn over
  water is its surface, so an animal in it is let down by the water's depth, and one that swims no further than it floats
  (`view::sunk`): a goose wades until it is afloat. The heron stands no deeper than 0.3 m: its model's hip is at 37 cm and
  its belly at 34. The others flee over nothing deeper than 5 cm.
- **An animal looks before it turns**: in a turn on the spot the head goes first (a mammal's in one glide, a
  bird's in two quick steps), then the shoulders, then the hindquarters. It is not a loop of the rig: the shader
  bends the points ahead of the shoulders and behind the hips, by weights worked out from the standing pose
  (`pose.rs`, `behaviour::bends`).
- **Shadows are the trees' rule.** With a sun an animal is drawn into the trees' shadow mask (`passes.wgsl`,
  `vs_animal_shadow`): a body over its feet, the ground from under it to where the sun puts its middle, so it is
  as dark as a tree's shadow, a cloud takes it away and a point in two shadows is in one. Only what is near the
  height of its feet, and of that nothing of an animal: their pixels are taken out of the mask again
  (`animals.wgsl`, `animal_unshaded`), before the trees' and the ground's shadows go in. What it cost to learn: a body
  near the ground is not ground. By height alone every animal was partly in its own shadow, a lying seal up to a hard
  line half way up, which was taken for a step in its picture (`animals/shadow_tests.rs`: 46 % of the seals' pixels, 8 %
  of a stork's; the pass is 0.19 ms with 590 animals, 0.18 before). Birds in the air are taken out too, for a stork that
  runs or lands has this shadow. Timber's and the birds' own are asked by the way to the sun and have no such line.
  In the drawing's own light the trees' drawn shadow is multiplied over the ground instead.
- **The light shades a coat by a gain**, 0.6 where it faces away to 1.1 where it faces the light, and mixes no white in as
  the landmarks and the birds of the air still do (`landmarks::lit`): the white took a tenth of the fox's red, and with a
  light nearly overhead all skin that faces up at all was equally light, so no back was round.
- **Cows are black-and-white or, 16 in 100, brown-and-white** (`Species::other_coat`): the share of red among the Holstein
  cows kept for breeding in the Netherlands (161,058 of 990,090, Wageningen's list of breeds, 2026). Each cow is one of the
  two for good, by its own seed. The brown is the scan's (`cow-brown.png`); `scripts/black-coat.py` keeps it and paints the
  model's picture black from it. One model, two pictures: 1.2 MB in the program, 5.6 MB on the GPU, no time in a frame.
- **A species is a `static`, not a `const`**: as a `const` its two models were in the program fourteen times (204 MB,
  now 86).
- **Drawn instanced.** Every loop is baked at load to a few poses (312 in all), a texture of half floats with a
  place and a normal for every point of every pose; an instance carries place, heading, two pairs of poses and how
  far between them, size and coat, and the vertex shader blends. Nothing is skinned on the processor, unlike the
  birds.
- **Keys and tools:** `A` in the window and the bench, `world {"animals": false}`, `--no-animals` on a
  `--picture`; the window, the headless world and a `--picture` have them, the drawing's layer does not. In a
  scenario `animals: on`, and one put down by hand with `animal: <species> at=east,north [heading=degrees]
  [doing=loop]` (a compass heading). `probe` says which animal is under a point and what it does, `map` how many
  of each species there are.

Numbers, and where they are from:

| | stocking | size | speed: walking, grazing, swimming (m/s) |
|---|---|---|---|
| sheep | 8 to 12 a hectare of pasture (lowland ewes 9.0 on permanent pasture, 10.6 temporary, up to 14: [CAS](https://ageconsearch.umn.edu/record/337661/files/cas-con-0095.pdf); [SRUC](https://ww1.sruc.ac.uk/media/4y3hc0fv/knowledge-exchange-handbook-forage-first-sheep-systems.pdf) 10) | 1.15 m long ([Texel](https://en.wikipedia.org/wiki/Texel_sheep), about 68 cm at the shoulder) | 0.9, 0.08 |
| cow | 6 to 8 a hectare ([IPLO](https://iplo.nl/thema/toepassing-regels-praktijk/veehouderijen/beweiden/)) | 2.4 m long (Holstein, 145 to 165 cm at the shoulder, Wikipedia) | 1.0, 0.09 |
| mallard | groups of 2 to 6, drake and duck in turn, a group to 1500 m² of water | 57 and 54 cm (50 to 65) | swims 0.45, grazes 0.08 |
| mute swan | a pair on 7 in 10 waters from 1200 m², a further pair each 4 ha (a territory is 1.6 to 4 ha: Connecticut DEEP) | 1.2 m long (125 to 170 cm bill to tail) | swims 0.6, grazes 0.1 |
| greylag goose | on 35 in 100 fields of 0.15 ha or more beside 1500 m² of water, 12 to 18 a hectare | 76 cm (74 to 91) | 0.55, 0.1, swims 0.45 |

By eye: the walking and swimming speeds, the mallards' and geese's densities, how often a field has geese, how
often a herd lies (a ewe grazes 8.6 of 14 daylight hours, ruminates 1.4 and idles 3.2:
[Czech J. Anim. Sci. 2013](https://cjas.agriculturejournals.cz/pdfs/cjs/2013/05/03.pdf); here a sixth of the
rounds are spent lying), spacing and how far each strays, turn rates, every angle of every loop, the sizes from
which the near form (45 px) and the shadow (5 px) are drawn, and that sizes differ by a few percent.

Decisions that look wrong and are right:

- **A heron needs room for its feet, not for its body.** Asked for the clear disk of the other animals, 1 of 391 found a
  place in the shallows, which are mostly a strip a metre wide. How deep it is there is looked at between the samples too:
  at a sample of 0.3 m the ground beside it was 0.4 m under. It looks for a place in the water first, and takes only one
  with four ways of sixteen to walk off by (without, a walker cornered 32 of 101).
- **What is the sea's water is asked of the tide, not of the shader's share of the sea.** That share is 0 from 32 m up a river's
  mouth on: the mallards off the sandbank that Pascal saw, 70 m up, had none, and swam where the tide falls. The 50 m is
  past where that blend reaches (45 m on the diagonal), so no bird's water has any of the sea's look, and it takes the ditch
  behind a sea dike too. A chunk looks 50 m into those beside it, and like their trees and fences it does not notice when
  only they are painted.
- **A field's small slivers keep no animals of their own.** A part of a field under 3500 m² (where it runs over a
  chunk's side) hands its share to the field's largest part; without it a lone sheep stood 30 m from its flock.
- **A clear disk is measured with the whole half diagonal of a sample** (0.71 m). With less, one mallard in a few
  thousand floated on the bank.
- **A goose may be on grass or water, at any depth of it**: afloat against a steep bank its nearest sample can
  be grass. A sheep has one ground only; a mallard and a swan have the water, and the bank only at their place ashore.
- **A bird is afloat by five points under its body, not by its middle**: on a bank with a ledge the middle alone turned it
  from walking to swimming and back in 0.2 s.
- **A group on the water paddles one route for all of it,** each bird keeping its own place in it: with a route
  each, two of a pair ran into each other. How far it may go is half of what parts it from everywhere the next
  group gets to, ways between spots too (a duck swam through another on 1 map in 160 when only spots counted).
- **A closed gate and an open one stop an animal alike:** none walks through a gate yet. Fences, gates and
  stiles take the pasture within 0.75 m of their line, and a bridge takes the water under it, so no duck swims
  through a deck. The generator's fences run along field edges almost everywhere, so the checks over many maps
  seldom meet one: that a line at any slant parts a pasture is its own test (`animals/habitat.rs`).
- **The flocks are thrown down at random with a least distance**, not set on a lattice: nine cows on a lattice
  stood in a diamond.
- **The heads of grazing sheep and cows are not brought down by the neck alone.** The body tips forward a little,
  the neck blends over a wide band, and a cow's neck also stretches: turning the neck as far as the scans ask
  folds it into the chest.

Checked (`animals/tests.rs`, ignored, four sizes and forty seeds, the three coasts in turn): every animal on its
own ground at eight times, none inside another, one kind to a field, the stocking within the published range,
and over twenty minutes of four maps no jump, spin or sliding step, the same map and time the same animals. Away from
the sea (`animals/fresh_tests.rs`, 160 maps, ten minutes of each bird's life and every sample it could flee over): none;
before, 2355 of 9495 mallards and swans were put on the sea's water, 447 within 50 m of it, and 18 got there later. Feet
(`animals/feet_tests.rs`, the same maps and minutes, and `reaction_tests.rs` for every animal that flees a walker): each stands
on the ground or the bed, in water no deeper than its kind goes into; before, 264 of 344 herons stood on the water, and 53
mallards and a swan for a moment as they came ashore. 98 of 303 herons now wade. Ashore
(`animals/shore_tests.rs`, 160 maps): 148 of 2160 groups of mallards and 17 of 273 pairs of swans have a place there
(reeds, paths, steep banks and tall growth take the rest, and that a group goes as one shape). All but one of the
mallards went within 1600 s, a group with a place is ashore 29 % of the time and 214 s at the longest; no bird walked a bank steeper than 0.6 m
a metre. Every one got back to its water, and each of the 138 groups a walker met ashore did too, and was back in its life in
278 s at most.

**What it costs** (2026-12-25, M-series Mac, 2560x1720, `animals-across-a-wide-land-tiles`, 590 animals
drawn): 0.08 ms a frame on the processor and 0.03 ms or less on the graphics card, which is the noise of the
measurement. The program of each animal's round is worked out once and kept: without that the same frame spent
0.44 ms on behaviour alone. With no animal in view the frame's list takes 0.005 ms longer at most. A chunk's ground for animals is read where the chunk is made, 0.2 to 0.5 ms each; after a
paint a 100x100 map (1700 animals) joins its fields and waters in 1 ms and remakes a chunk's herds in 0.03 ms.
The models take about 30 MB of graphics memory, nearly three quarters of it poses, and only those of species
that have been seen. With their shadows in the trees' mask and their own courses on the water (2026-12-25, best of
five, load 99 to 136): 7.9 ms a frame with the 590 animals and 7.7 without, 0.2 ms.

**No step of a life is shorter than the half second one loop takes to go over into another** (`Program::push`): the next one
goes over from the whole of it, so a shorter one jumped. A wait shorter than that is spent in the step before, and a dabble
that is done holds its last pose for it: begun again, it was a dip broken off, which moves no faster than any dip and only
showed in a plot. Checked (`animals/smooth_tests.rs`, 160 maps, 2411 animals, 900 s each at 30 frames a second): no pose moves
more in a frame than the fastest loop and the going over account for. Before, 1205 jumps, not only of birds afloat: mallards 399,
swans 236, hares 208, storks 140 (up to 0.9 m, as a herd set off), seals 101, deer 96 (0.8 m), foxes 21, herons 4.

Not there yet: no herd leaves the chunk it lives in.

### Animals seldom seen: heron, stork, hare, fox, roe deer and grey seal (2026-12-25)

The other six of Pascal's animals. Each is a species file as above, with a home of its own,
`Home::Territory`: which ground it needs (a flag of `habitat.rs` each), how rare it is, what it does and how
often. Of each `span` by `span` pieces one, picked by where the pieces are, may hold a group of a species, if it
has enough of its ground; a piece looks only at itself, so painting changes only its own.

| | ground (metres by eye) | how rare | what it does |
|---|---|---|---|
| heron | fresh water up to 0.3 m deep that no tide reaches, and the bank 3 m round it | alone, 1 of 3 by 3 pieces in 6 of 10 | stands, draws its neck in, watches, a few slow steps, a stab |
| white stork | pasture, meadow, hay and damp ground | one or two, 1 of 4 by 4 in 6 of 10 | walks slowly with its head down, stops, looks up |
| brown hare | pasture, crops and the dunes' grass (tall meadow grass hides it) | one or two, 1 piece in 5 | sits low and feeds, sits up, hops, seldom runs |
| red fox | open land within 14 m of a wood, fence, dike or dune | alone, 1 of 5 by 5 in 8 of 10 | trots along the edge, stops to look into the open, sits |
| roe deer | open land within 25 m of a wood or carr | one to three, 1 of 3 by 3 in 8 of 10 | grazes, looks up, steps, sometimes lies |
| grey seal | a sandbank the tide uncovers, or a beach within 30 m of the sea | two to four, 1 piece in 4 | lies, lifts its head, shuffles |

- **The fox keeps to its edge** (`route.rs`): a way 3 m out from the wood, fence, dike or dune is followed both
  ways from its home by the lines of equal distance, once for its herd, and smoothed, which is what rounds its
  corners off. Where it is on it is a length along it, so it is still a function of the time. Where no such way of
  12 m is found it strays about its place as the others do.
- **Seen or not.** A seal on a bank is gone while the tide covers it (`behaviour::presence`, from the depth of its
  place and the tide's fall). Two of three foxes and three of ten roe deer are not to be seen at noon; all are
  from 20:00 to 6:00 (by eye). The drawn light (no hour) shows all.
- **The models** are made from the scans by `scripts/optimize-model.py` onto `animal-shape.py`'s shape (all but
  the seal; a plain decimation baked black patches) and rigged by `scripts/rig-wild.py`: 500 triangles close and
  120 far, from 228 to 920 thousand in the scans. `Strike` is the one new loop. The light models are not kept: both
  rig scripts take a model they made themselves and give it its skeleton and loops anew (the far form from the near
  one), then `run-gait.py` its run.
- **Figures** (read on Wikipedia): heron 84 to 102 cm long, stork 100 to 115 cm, hare head and body 55 to 65 cm,
  fox 70 to 90 cm with a tail of 70 %, roe 63 to 67 cm at the shoulder, grey seal 1.6 to 2.3 m. The fox's trot
  and the roe's walk are Froude numbers 1 and 0.25 of their legs (Alexander's dynamic similarity, recalled and not read again); every other speed, rate, angle and
  density is by eye, the hare set rare against 5 to 9 on 100 ha in Polish fields.
- **The stork flies when a walker comes too near** ("A stork takes wing"), as the stork of `birds/white_stork.rs`.
- **A seal plants no foot**, so the check that walking feet do not slide leaves it out; it heaves along on its
  belly.

Checked with the rest (`animals/tests.rs`): every animal on its ground, the heron never in water over 0.3 m,
none inside another or a fence, and the most of each on a map (one fox on a 30 by 26 map, at most eight on 70 by
70).

- **The legs.** A foot in swing leaves and meets the ground at the ground's own speed, or it scuffed forward as
  it came down. The fox sits on its haunches with the forelegs straight and the brush round its feet; the hare's
  hop is a slow half-bound: both hind feet together, the forefeet one after the other ("The hare's back", below).
- **The neck's base blends over the mesh** (`smoothed_at_base` in both rig scripts): a neck whose points stopped
  all at once showed a notch as it reached down.

**Cost** (2026-12-25, M-series Mac, 2560x1720, best of five, load 4 to 7): within the noise, 0.0 to 0.1 ms a
frame on `animals-across-a-wide-land-tiles` and 0.0 to 0.3 ms over the whole start map at 560 m, all animals
against none (`--bench-profile`). Their poses take graphics memory only once a species has been seen.

### The skin and the legs seen close (2026-12-25)

What a walker sees of an animal two metres off, and what each of these cost to learn:

- **A leg of the hare, fox and roe deer has four bones**: hip, stifle or elbow, hock or wrist, ball, toes
  (`Upper`, `Lower`, `Cannon`, `Foot`). With two bones and a foot the thigh and shank were one straight bone and the
  wrist, where the mesh does have a ring of points to bend at, had no joint. The joints are set for each leg by hand, since a
  scan lifts a paw or stands with one foot before the other. A leg is solved from the ground up: where the ball of the
  foot is, how the long bone over it tilts, then the two bones above. The hare has a bone more, `Rump`: its haunch and hindquarters
  are one block in the scan, so the loin bends and not only the hip.
- **The hare's back does the running, and is keyed from film** (`"spine"` in `run-gait.py`, `spine` in `rig-wild.py`:
  how the chest is turned, how the loin is bent and how high the shoulder is, over the stride). Hop and run were first
  written from what a half-bound is said to be, with the rump never above the shoulders, and read as a sitting hare being
  slid along. On film: the hind feet land under the shoulder with the back humped; they push, the rump is at its lowest and
  the back flat; the hind feet trail only a moment, then hang from the hocks under a rump that is the **highest** point of
  the hare while the forefeet are down; then the back humps and the hind feet swing in, past the forefeet.
- **A running hare's ears stay up.** They look wrong and are right: upright, a little back, in all three films of brown hares.
- **Skin that hangs on two shanks shares their pull** (`hung_on_shanks`): rump, tail and heels are one skin in the scan, and
  with the hind feet under the shoulder one edge took all of it, 0.61 of the hare's length. Spread over the points under the
  rump it is 0.37, inside the limit it had. The tail counts for 0.6 of a point: more or less than that and it is worse.
- **The hare's forelegs are drawn out thicker** (`girth`, by eye): in the scan they are sticks beside the body.
- **A hock and a wrist have limits** (`scripts/leg_joints.py`), and the tilt nearest to the one asked for that keeps
  them is searched for, not stepped towards: steps settled on the wrong side of a folded leg.
- **Which way a knee bends is said, not read off the resting leg**: a cow's stands so straight that its run bent the
  front knees backwards.
- **A leg's skin is what hangs together with the leg**, not what is as low as one: the bellies of sheep and cow hung on their
  legs and were drawn out into a dark web at each step, and the tuft of the cow's tail went with a hind leg.
- **The skin is closed first** (`scripts/closed_skin.py`). The heron's slit was no fault of its weights: the scan has two
  tunnels between neck and shoulder. A tunnel is found by counting (points less edges plus triangles is 2 for a closed
  skin, and each tunnel takes 2 off), cut round its narrowest ring and capped, and as many triangles as the caps add
  are collapsed away. The hare's forepaws, one piece in the scan, are parted the same way.
- **A far form is thinned from points joined along the picture's seams.** Thinned with the seams apart every one was cracked
  along them, which showed as dark specks on the sheep.
- **The checks** (`animals/skin_tests.rs`) go over every pose of both forms of all species: the skin is closed, no
  seam opens, no edge of it is drawn out more than a share of the animal's length, every hock, wrist, elbow and
  stifle folds its own way. The planted-foot check takes a foot from the bone its sole follows: by where they stand, a
  fox's hind toes counted as its forefoot.

Not there yet: no seal swims, the heron's strike does not splash. A few parts that touch in a scan are still one
skin and are drawn out between them, hidden under the body: the hare's hind feet and its rump, the stork's thighs and its
tail (their own, wider limits in `most_drawn_out`). On the hare it shows from the side, near: a pale web of the tail's skin
under the rump while it is gathered. Its right hind leg is longer than the left, as in the scan, and the forelegs are still slim.
**What a new hare would need** to be without that: the tail, and each hind foot with its heel, parted from the rump, and the
rump closed underneath; two or three edge loops round hock, stifle and hip, wrist and elbow, and across the loin;
modelled standing or stretched, not sitting on its heels, both sides alike.

**Lying and sitting, nothing is in the ground** (`scripts/on_ground.py`, used by both rig scripts; `animals/ground_tests.rs`: Stand,
Look, Lie, and every frame of LieDown, both forms of every species). At most 2 cm of a part is under it, a lying body is at most
3 cm over it, and nothing snaps on the way down. Before: cows 52 cm in the ground, sheep 26, the seal's hind flippers 10 (they
were turned the wrong way), the fox's brush 9 halfway through sitting down, the hare's tail 2.4; the deer hovered 10 to 12 cm.

- **It is the skin that is put on the ground, not the bones**: a tail or a leg is turned only as far as takes its lowest point out.
- **Wild animals' hind legs, and the deer's forelegs, fold by the angles of their joints, not by where the foot goes.** Solved from
  the foot, a leg flipped to its other solution on the way down: the fox's by 107 degrees in one frame, unseen till this check.

Not there yet: a lying cow's tail is one bone, so it slopes to the ground behind it, straight; a grazing cow's muzzle is 13 cm in
the ground (a sheep's 1 to 2.5) and the trailing foot of a walking water bird dips (swan 9 cm, goose 5, heron and stork 4,
mallards 3), as does a moving seal's chest (5).

### What an animal does when somebody comes, and in foul weather (2026-12-25)

An animal that has a walker come near lifts its head and stands still, walks off a little if its kind does, runs or
goes to the water, or takes wing if it is a stork, looks back, and after a while goes home to what it was doing. Only a person walking on the ground
counts: seen from above, the map has nobody on it.

- **Life stays a function of the time; only what reacts is remembered** (`reactions.rs`). An animal is taken out of its
  life where it is, stepped ten times a second, and put back into it where its life is by then: it looks ahead for a
  moment its life stays in one place for 4 s, walks there and takes up its loop. So nothing else changed: no picture
  approved before has a walker in it, and none moved.
- **The steps run a tick ahead of the picture**, which shows what lies between the last two. That is why there is no
  jump and no delay at 10 steps a second.
- **What it does next is pure** (`wary.rs`: mood, time in it, walker, distances), and so are where it goes
  (`flight.rs`), how it moves (`body.rs`: speed, turning and lean within what its kind can, steps as long as the ground
  covered, one loop after another by the half second the life has) and what the weather is to it (`foul.rs`).
- **A walker is feared by how they come.** One who comes straight on is given the whole distance, one who passes 0.7 of
  it, one who stands half. The published distance is never exceeded.
- **A herd is as wild as its field**: its distance is drawn once for all of it, and each animal has its own quickness.
  Sheep, geese, ducks, swans, storks, roe deer and seals go as one, in the same direction, those in front first; cows,
  hares, foxes and herons each by itself. Where no way is free for all, each finds its own to where the first went.
- **It goes away from the walker, over ground it may be on**: no fence, no water it does not swim, no other animal.
  Cover draws it (hare: rough ground; fox and roe deer: wood; geese: the water, through the reeds they do not graze;
  seal: the sea). With nowhere to go it stays on its guard. Back it goes straight, or round what is between by the
  metre grid.
- **Foul weather** is a gale (17.2 m/s), or heavy rain (4 mm/h) in a strong wind (11 m/s), mixed between. Sheep, cows
  and roe deer draw together to half their spacing, tails to the wind, in the lee of trees within 32 m if there are
  any; birds sit where they are, bill to the wind; hares and foxes are not out; seals do not mind. Each herd goes and
  comes back up to 25 s after the weather turns. A herd first seen when the weather has long been foul is there already,
  and standing it costs nothing.
- **The run** is a loop of its own for hare, fox, roe deer, sheep and cow, added to the rigged models by
  `scripts/run-gait.py` (run it after a rig script: it changes nothing else in the file). Each leg is solved for the
  points of its own sole, not for its ankle: solved for the ankle, a hoof turned down in its swing went 2 cm into the
  ground and dragged there. A sole that is down slides less than the one pose it lands in (`pose.rs`).
  Only the hare's is taken from film: a European hare running ([Pond5 61799740](https://www.pond5.com/stock-footage/item/61799740),
  from the side; SuperStock 4070-V20272883, from behind) and cantering
  ([Zoological Museum Netherlands](https://www.zoologicalmuseum.nl/en/european-hare/)), read by eye frame by frame. What is
  down when agrees with [Bertram & Gutmann 2008](https://pmc.ncbi.nlm.nih.gov/articles/PMC2696142) (fig. 6, a jackrabbit), and when
  the back is most bent with [Schilling & Hackert 2006](https://journals.biologists.com/jeb/article/209/19/3925/16373) (abstract;
  small mammals, no hare). The angles are by eye.

| | flees from (m) | lifts its head | goes, m/s | from |
|---|---|---|---|---|
| sheep | 5.7 to 11.4 | 2.5 times as far | 4.5 | Merinos in a 2 m and a 4 m lane, [Hutson 1982](https://www.cambridge.org/core/journals/animal-science/article/abs/flight-distance-in-merino-sheep/797D9337104EBD2CC304029B0E0E0901) (abstract) |
| cow | 1.5 to 7.6 | 2 | 3.2 | feedlot cattle, Grandin 1980, through [Wikipedia](https://en.wikipedia.org/wiki/Flight_zone); 30 m on ranges |
| greylag goose | 20 to 77 | 1.5 | 1.2 | on foot, 12 m in Norwegian towns to 180 m on Danish farmland, by [NatureScot 1283](https://www.nature.scot/doc/naturescot-research-report-1283-disturbance-distances-review-updated-literature-review-disturbance); the range between by eye |
| mallard | 32 to 92 | 1.3 | 0.7 | 92 ± 60 m, **from a motorboat**, [Mayer 2019](https://pmc.ncbi.nlm.nih.gov/articles/PMC6634859/) |
| mute swan | 23 to 60 | 1.5 | 1.0 | 119 ± 96 m from a motorboat (the same); less on foot by eye |
| heron | 30 to 60 | 1.5 | 0.9 | 193 ± 58 m from a motorboat (the same); less by eye |
| hare | 22 to 70 | 1.3 | 10 | 22 m in towns, 70 m on farmland, Mayer, "New to town" (search summary, not read) |
| roe deer | 42 to 65 | 1.5 | 9 | 42 m upwind, 65 m downwind, de Boer 2004 (search summary) |
| grey seal | 100 to 165 | 1.5 | 0.9 | harbour seals, 165 m and more on foot, Andersen 2012; keep 100 m off, Sea Watch (search summaries) |
| fox, stork | 40 to 60, 30 to 60 | 1.5 | 8, 1.4 | by eye |

By eye besides: how far off every head goes up, every speed in the table (hare and fox reach 20 m/s and roe deer 17 at
their fastest: Garland 1983), how far each goes at a time, how long it looks before it goes and after, how much less
one who stands or passes is feared, and that a crown shelters to 8 m behind it. That ewes seek shelter from 11 m/s is
a Welsh study's (search summary).

Looks wrong and is right:

- **A walker in the app sends off more than one on a real walk would**: they walk at 6 m/s. The distances are kept.
- **A few ducks stay put**, one in six that a walker comes right up to: they are in a ditch with the walker at one end of
  it, and there is no model of them flying.
- **An animal turns before it runs**: it goes no faster than its way is straight ahead, or it swung out through a fence.

Checked (`animals/reaction_tests.rs`; the last on 160 maps of the three coasts, a walker through each of 2575 herds):
none flees beyond its alert distance, each inside its flight distance goes within its reaction time and 3 s, none is off
its ground or through a fence, no loop, speed, heading or step snaps, every one comes back, and the groups keep
together (one in thirty is parted, mostly ducks). The same through a storm that comes and clears.

**Cost** (2026-12-25, release, load 28 on 14 cores): the steps take 0.001 ms a frame on average with a walker crossing
a start map of 174 animals, less in a storm, nothing when nobody walks and the weather is fair; the one worst frame of
6000 took 2.3 ms, when ways were looked for (at most two searches for a way back a step). Drawing is as it was. The check over the
160 maps takes 110 s, and ten minutes on a machine that three other suites run on.

Not there yet: only the stork takes wing, so geese, ducks, swans and herons walk and paddle off (the models it needs are listed
under "A stork takes wing"); no animal flees out of its chunk on the ground; the
seal slips under and does not swim; a hare is gone in foul weather by fading out; roe deer do not mind the wind a
walker is in; nothing hears a thunderclap.

### A stork takes wing, and what the other birds would need (2026-12-25)

A stork a walker comes too near to lifts its head, runs a few steps into the wind, beats its wings, lifts off, climbs in
circles, and when the walker has gone comes down into the wind on its own meadow and is the standing stork again
(`animals/wing.rs`: when and where; `birds/outing.rs`: the flight, planned whole before it starts; `birds/course.rs`
flies its legs). Only a species with `flies` set does this, and today that is the stork.

- **It stays in its herd and its chunk while it is away.** A bird in the air is the same member of the same herd, whose
  reaction says it is flying; only where it is drawn, heard and pointed at moves. So nothing is handed over, it is one
  bird to `within_earshot` in either state, and its place on the ground is never outside its chunk. The storks of the sky
  (`birds/sky.rs`) are others, and belong to the view.
- **How the join between the two models is hidden.** The flying model can stand: `scripts/bird-afoot.py` gives it legs, a neck
  that bends and wings that fold, and the clips `Fold`, `Reach` and `Run`. The change is made in the run, while the wings
  are still shut: the flying one comes in over the standing one in 0.2 s, both are there for 0.1 s, then the standing one
  goes in 0.2 s, so there is never less than a whole bird. Both are at the same place, heading, size and head height, with
  the same shade of coat, and the flying one's white is brought down to 0.96, which is what the standing model's measured
  before animals were lit by a gain (now the white goes 2 % lighter over the change, where it went 1 % darker).
  Without the last two the eye saw a flash. On landing the same, backwards.
- **The whole flight is planned before it runs**, and it goes only if there is one: every leg is held against the height of
  the land and of what stands on it (`Habitat::tops`), and against the others in the air. If there is none it walks off
  as before. It comes down within 20 m of the middle of its herd's ground, on meadow with 1.5 m free round it, over 5 m from another, from where
  it can walk back into its life. While the walker is near it goes round once more on still wings and asks again.
- **It does not take off in foul weather**; one that is up when it turns foul comes down unless the walker is within 15 m
  of the place.
- **It points the way it flies through the air** (`Outing::turned_upwind`): off its way over the ground, into the wind, by the angle
  whose sine is the wind across its way over its speed through the air; 47 degrees at 11 m/s in 8 m/s straight across. It comes
  to that in the 2 s after it lifts off and leaves it in the 2 s before it touches down, for on its feet it faces the way it runs. In
  still air nothing changed. Checked in twelve winds at 0, 4 and 8 m/s (`birds/tests.rs`).

| | | from |
|---|---|---|
| runs before it lifts off | about 3 m in 1.3 to 1.5 s, to 4.5 m/s at most | that a stork must run, beating its wings: search summaries; the length worked out from the next line |
| air speed when it lifts off | 8.0 m/s | worked out: 3.4 kg, 0.54 m², a lift coefficient of 1.5 to 1.6 (a Canada goose's running take-off has 1.38, Usherwood 2003 as quoted in arXiv 2512.20894) |
| climbs away and comes in | 11 m/s | the slow end, as the stork of the sky; beating over land 13.6 to 13.9 measured, [Blas and others 2020](https://doi.org/10.1038/s41598-020-77273-x), fig. 2 |
| circles | 9.5 m/s, 21.7 m | as the stork of the sky ("Birds") |
| climbs | 0.9 m/s lifting off, 2.0 beating, 1.3 in a circle | by eye; soaring storks gain 1.9 (search summary) |
| comes down | 2.2 m/s at most, touching down at 7.5 | by eye |
| into the wind | lifts off within 45 degrees of it 7 times in 10, never lands with it from behind (measured in the check below) | landing: a steppe eagle, [Jiménez & Smith 2015](https://doi.org/10.1017/S0001924000010484) |

Checked (`animals/wing_tests.rs`, ignored, 160 maps, every one of 445 storks walked up to in still air, 4 and 9 m/s): of
1335, 95 went off on foot first and 22 (1.6 %) never flew, hemmed in by trees and hedges. All 1319 landings were on
their own meadow, within 21 m of its middle; none passed through a tree, a roof, a cliff or another stork (the
nearest two were 3.3 m apart); 83 in 100 were within 45 degrees of the wind and the rest within 90, where of the take-offs
4 in 100 went off with it, between trees; the highest was at 47 m, the longest flight took 118 s, and every one was back in its life within 159 s
of the walker's going (240 allowed).

**Cost** (2026-12-25, release, a walker through the storks of 35 start maps of 34 to 215 animals): reacting takes 0.0001 to 0.005 ms a frame, at the
median 0.0003, so no more than before. A stork in the air is posed on the processor as the birds of the sky are, 0.018 ms a frame each. Planning
a flight takes about 1 ms, once, in the frame it takes wing; the worst frame of any map took 7 ms.

Gaps: it keeps its circle over the ground at one speed, where the wind would make it faster down it than up it; two storks
use the same circle at different heights; its shadow goes at 3 m up; nothing says that it is flushed at 30 to 60 m but
the eye (Kasprzykowski and Golawski 2024 measured it and could not be read).

**The flying models that are missing.** These walk or swim away because there is none. With one, a heron, or a goose on the
grass, flies by numbers alone; from the water the planner has something to learn (below):

| | wingspan | loops beside `Glide` | bones |
|---|---|---|---|
| grey heron | 1.55 to 1.75 m | `Flap` | five of the wings and body; its neck is drawn in as it flies |
| greylag goose | 1.47 to 1.80 m | `Flap` | the five |
| mallard, drake | 0.81 to 0.98 m | `Flap` | the five |
| mallard, duck | 0.81 to 0.98 m | `Flap`, as the drake | the five |
| mute swan | 2.0 to 2.4 m | `Flap` | the five |

Each: a scan with its wings spread, seen from above as the other four; 600 to 800 triangles and a picture of 512 pixels
(`scripts/optimize-model.py`); the bones `Body`, `Shoulder.L/R` and `Wrist.L/R` with its loops at its own wingbeat rate
(`scripts/rig-bird.py`; the stork's `Soar` is for one that circles on still wings, which none of these does); its size
and coat those of the standing model; then its own numbers in `scripts/bird-afoot.py` for legs, neck and folded wings
(the legs of ducks, geese and swans are short: they may do without `Ankle`), and in the app a species file with its speeds. Ducks, geese and swans
also leave from the water and come down on it, which the planner does not do. The wingspans are recalled, not looked up.

## Living water (2026-12-10)

Water the shaders paint over the generator's drawing, a look for each kind. The drawing stays underneath
as the blueprint, as the standing rule says: the ground shows `mix(picture, living water, weight)` where
`weight` is the water's cover of the pixel times what is *not* covered by what lies over the water (rim,
borders, reeds, path, bridges, labels). `W` hides it; `--no-water` starts without it; `--time <seconds>`
sets the clock of a `--picture`. Nothing is drawn by the shader that the drawing does not say is water.

How it is made, in the order the data goes:

- **Where it paints** (`water_picture.rs`): per chunk, `Water::svg()` and `over_svg()` are drawn by resvg with
  the same transform as the chunk's picture; the weight is the first times (255 - the second's alpha)/255.
  It is a picture of its own at **half the pixels a metre** of the picture it goes with (64 px for the 128
  chunk, 128 to 2048 for the details), so it costs a quarter of the memory (`detail::cost`). The shore
  line is the drawing's own, crisp; the weight under it is softer by 1 to 3 px, which reads as a wet edge.
- **What the water is** (`water_field.rs`): a 161x161 `Rgba16Float` texture a chunk, one sample a metre: the
  chunk's own 129x129 and a margin of 16 m of its neighbours' water round it (`MARGIN_METRES`), so that what
  the shader measures round a point (the bed's slope, the smoothed depth) is not cut short at the chunk's side.
  The channels are depth, flow east, flow north and a *wetness* that is 0 on dry ground and 1 + the sea's share on
  water (see the mouth, below). The generator leaves gaps (ditches narrower than a sample, pools with
  no depth); a dry sample within 3 m of a wet one takes its flow and sea share, not its depth. The fill is
  made on the piece and the margin round it, so two chunks that share a side fill the same gap the same
  way: every sample two chunks both hold, the side and each one's margin in the other, is the same in every
  channel (`two_chunks_that_share_a_side_agree_on_every_metre_both_hold`, 420 thousand samples of the start
  map). **The map's rim is no shore**: where water reaches the rim of the map it is carried on past it for the
  margin, with the depth going on at the bed's own slope (`carried_past_the_rim`; the generator says which
  samples are off the map, `Water::is_outside`). Nothing of the water's *kind* is in the field: what a water looks like
  is made from its depth, its flow, its size and the wind, so the look changes smoothly from one to another.
- **The patterns are in world metres**, never in a chunk's own, so they run on over a chunk border. Marks are
  on a lattice of cells carried by the water's velocity, two lattices half a life apart with fades that add
  up to 1, so nothing pops and nothing stays still; a mark never leaves its cell, so a pixel reads one cell.
  Far off, where a pixel is many cells, the mark fades to its average (a mean-preserving fade), not noise: the
  rule of every shader's detail ("A shader's detail goes by the same rule").
- **The look follows the water, not its name** (rewritten 2026-12-10 for the flow and the wind):
  - *Moving water*: wherever the field has a flow, of any kind, marks are carried by it at its real speed,
    longer and denser as it grows (from 0.02 m/s, all of them from 0.4 m/s). A river through a lake is
    lake samples with a flow; a closed lake has none, and the sea has none.
  - *Ripples* come from the wind over the water's **fetch**: the shader marches from the pixel up the wind
    through the field to the first bank (16 strides growing by a quarter, to 128 m), and reads the
    ripples' height, wavelength, group speed and cover from a table made for the wind. A pond or a ditch
    has a fetch of metres and is covered by a fraction of what a lake is in the same wind; a ditch shows
    nothing at 12 m/s. Below 1 m/s the water is glassy.
  - *The sea* has the swell of the wind's sea (below), weighted by the sea share of the sample.
- **The wind is a state of the world** (`wind.rs`, held by `Screen` with the clock): a speed in m/s at 10 m and
  the direction it comes from, one value for the whole map. Default 4 m/s from 225 degrees (the
  prevailing Dutch wind, KNMI climatology; a choice, not a measurement). `--wind 8,225` works for the
  window and for `--picture`. It reaches the shader as one uniform block of 70 vec4 (`water_shader::world`:
  the wind, the sea, and four tables the physics makes for it), written with `write_buffer` when it changes.
  **A wind change rebuilds no pipeline and no texture**: 1120 bytes are written.
- **The sea from the wind** (`waves.rs`, `sea_state`): the fetch-limited wind-sea relation of the Shore
  Protection Manual (1984, eqs. 3-33 and 3-34, which I read in the NPTEL coastal engineering notes and in the
  SPM's own text), gH/U_A^2 = 0.0016 (gF/U_A^2)^(1/2) and gT/U_A = 0.2857 (gF/U_A^2)^(1/3), with the wind
  stress factor U_A = 0.71 U10^1.23, and capped at fully developed (gH/U_A^2 = 0.2433, gT/U_A = 8.134; the
  relations cross at gF/U_A^2 of about 23,100). The test reproduces the manual's worked example (U_A 34.5 m/s,
  10 km: 1.75 m and 4.4 s; 100 km: T 9.4 s). CEM II-2 has a newer friction-velocity form; I took the SPM's
  because it is the one I could check against its worked numbers.
- **A storm's swell** (`waves.rs`, `storm_swell`, `with_swell`; Pascal 2026-12-18 chose "storm raises the sea"):
  a map that says the days since a storm has the storm's swell on top of the wind's sea, 1.5 m and 8 s the day it
  passes, its height halving each day and gone from a week (0.75 m a day on, 0.38 two days on). The two add by
  their energy, the heights as the root of the sum of their squares and the period of each weighed by its energy,
  and the drawing has one sea, which goes the wind's way. Every number of it is by eye, kept between what I could
  find: in the North Sea the height falls over about 12 hours as the storm's low moves away (Bell et al. 2017,
  JGR Oceans), and over the open ocean swell keeps its energy for days (Ardhuin et al. 2009, GRL); I found no
  decay measured on the Dutch coast. It reaches the shader's sea (`water_shader::world`, written again when the
  wind or the days change), so the surf, the current's breaking over the bar and the foam all have it. Known
  gaps: the swell comes the wind's way and not the storm's (north-west); the drawing does not know a swell from a
  wind sea, so a calm day after a storm shows a calm's ripples on a storm's breakers.
- **The fetch** is a number per compass point of the wind (`COMPASS_FETCH_METRES`, interpolated in the
  logarithm between points): N 600 km, NE 300 km, E 300 m, SE 300 m, S 100 km, SW 150 km, W 190 km, NW 450 km.
  This is my reading of the geography for a Dutch coast facing west (the North Sea to the west and north,
  the Channel to the south-west, land inland to the east), not a measured fetch from a chart or a source.
  Its effect is large: a wind from the east gives 0.08 m at 8 m/s, which is what a few hundred metres
  of fetch gives.
- **The swell** goes the way the wind goes and turns to the shore as the depth takes over. How much of its
  height gets to a place is the shelter map's (`shelter.rs`): all of it on a coast open to the wind, less
  behind a headland, none where the wind comes off the land, which is shown flat, with ripples.
- **The mouth.** Pascal's example is `docs/sketches/river-mouth-tiles.png` (left): no line where the river
  becomes the sea, a dark channel down the middle, surf only on the shores that face the open sea. Here the
  sea share of a sample (0 for a river, 1 for the sea) is the sea's tent-weighted share of the sea and lake
  samples within 32 m, computed on the CPU with the neighbouring pieces' water in the margin, so that it is
  smooth, 0 to 1 over the mouth, and two chunks agree on a side. Small waters (pond, canal, ditch,
  stream) are neither counted nor diluted. The swell is weighted by it, so it dies away in the river by
  distance, and where the shore a wave is heading to is a *bar with water behind it* (the shader looks
  3 m beyond where the depth would be nothing: water, not land) it breaks 80% less, has no run-up, and
  meets no less than 0.5 m of depth. The flow marks of the river are not weighted, so they run out over the
  sea share. The generator's bed runs on through the mouth (the border between a lake and the sea is no shore:
  `crates/tiles/README.md`, "A river's bed runs on through its mouth"), so there is no pale band across it; a
  dark channel with sandbanks beside it is a matter for the generator.
- **Time** is one uniform. The window draws again and again while the water is on and some is in sight
  (`Screen::animating`, which is pure and tested), and not otherwise: with the key off or the camera over
  dry land the window is as idle as before.
- **One source for the numbers**: the physics is `waves.rs` (pure, tested to textbook values), and
  `water_shader::constants()` writes the shader's constants and its two 65-entry tables (travel time to
  the shore and wavelength, even in the square root of depth) from it. A test assembles the shader and
  validates it with naga without a GPU.

### The sea, the surf, the wet sand and the salt marsh by the sketches (2026-12-24)

Against "Zeeduin", "Kwelder", `de-slufter-wide.png` and the river mouth. Only drawn shapes and colours: where
and when a wave breaks is as before.

- **The sea's colour is the shader's** (`sea_colour`, `sea_amount`), over everything salt: not fresh water
  (`fresh_shares`) and where the tide or the sea's share reaches. A marsh's creek far from both keeps the drawing's
  colour (`still_shallow_colour`), or a reed marsh inland turned sea grey. Small waves are two-tone streaks
  (`sea_chop`); the swell's broad tones are at about half.
- **Foam is a ragged front and a torn net behind it** (`crest_foam`, `foam_net`), strong along some stretches of a
  crest and nearly gone along others (`foam_break_size`, `foam_broken_share`), which is what makes two or three of
  the many breaking rows read as the lines. The first net had a noise for every wall and cost 5 to 8 ms a frame at
  2560x1720; its bends are two sines and its torn walls the cell's own random number.
- **Wet sand is a colour of its own** (`wet_sand_colour`, a greyer tan), not the dry sand darkened.
- **A salt marsh's floor** is clumps of grass with bare mud between, the sea lavender's drifts flecked
  (`salt_floor`). The ground is told it in the place of a cliff's foot (`Ground::with_salt_marsh`), which only
  ground of a rock has, so no vertex attribute or varying was added.
- **The drawing's beach line** (`#f3ead0`, `crates/tiles` `border.rs`) is painted over with the beach's sand (`dry_sand`),
  told by its colour with water beside it: the mesh's last sample of sand ends a metre short of it, in teeth.
- **Not yet:** the lines of surf run along the shore, not slantwise; a thin line of
  the drawing's blue stays at the water's last edge.

### What a pixel of water costs (2026-12-25)

Where the sea fills the view its shader was nearly the whole frame. Three things made it dear that no eye sees, and
leaving them out changes no approved picture (at most a few pixels at a foam edge, by rounding):

- **The ground under open water was painted and then covered.** Where the picture's water covers its ground whole, only the
  water is worked out (`WATER_WHOLE`). The living water is called in one place, after that branch: called once in an early
  return and once at the end, the open sea was faster and all land beside water 0.3 to 0.9 ms slower, since the shader
  held it twice. Measure a change to the water on a land scenario too (`pasture-round-a-pond-tiles`).
- **The carried foam's trace back up the current ran for every pixel**, twelve steps, though a strand of its lace lies on
  few. It goes last now: only where the lace has a strand here whiter than the foam already lying there, and no farther
  back than it can still change it.
- **Every pixel was shaded nearly twice.** The GPU shades blocks of two by two pixels for each triangle that touches them,
  and a cell of a metre is two triangles. A level square whose points are all the same ground is drawn as a few large
  triangles, up to 16 m (`even_ground.rs`); a side keeps every point its neighbour has, so no crack opens. A near chunk holds its own
  triangles only when they are at most half of the full mesh (0.1 MB for the start map).

ms a frame at 2560x1720 (release, M3 Max, `--bench-profile`, before and after in turn, least of five rounds):

| scenario | before | after |
|---|---|---|
| `clouds-over-the-sea-tiles` (the sea from afar) | 18.8 | 7.6 |
| `sea-bay-tiles-8ms` | 17.0 | 8.8 |
| `storm-estuary-tiles` | 15.9 | 8.3 |
| `storm-beach-faked` | 10.4 | 5.5 |
| `clouds-over-mixed-land-tiles` | 13.2 | 10.3 |
| `pasture-round-a-pond-tiles` | 5.5 | 5.3 |

(The tufts' list, "Only the tufts that are seen are drawn", is in the second number: 0.3 of the bay, 0.8 of the estuary.)

**There is no separate branch for far water, and it is not worth one.** `detail_seen` already fades each detail by its size on
the screen and skips it when it is gone. Tried on top, each as an upper bound: the fetch a constant 0.3 to 0.6 ms, the
smoothed depth without its ring 0.2 to 0.4, the ripples always their mean 0.2 to 0.4, one crest height for two 0 to 0.2;
all change the picture. Crest heights from only the patches that weigh, by a loop with branches, was slower (12.9 against 12.0).

### Constants and where each came from

| constant | value | source |
|---|---|---|
| wind | 4 m/s from 225 degrees (south-west) by default, 0 to 30 m/s | the Dutch coast's prevailing wind and mean speed, KNMI climatology; not measured here |
| sea height and period | SPM 1984 fetch-limited relation, fully developed at most | Shore Protection Manual 1984, eqs. 3-33, 3-34 (tested on its worked example) |
| fetch per direction | 8 points, 300 m (east) to 600 km (north) | my reading of the coast's geography; no source |
| sea floor depth | 2.5 m | measured from the generator (a test reads it back) |
| bed | 1 in 50 down to 1.5 m (75 m out), then 1 in 100 to 2.5 m (175 m out) | the generator's Dutch sea bed; a test reads both slopes back from the layout (`water_field.rs`) |
| breaking | wave height 0.78 of the depth | McCowan 1894, the textbook breaker index (tested) |
| wavelength in finite depth | Eckart's formula, within 6% of the exact one | tested against a solved dispersion relation |
| ripples | 0.5 m and 2 m; capillary-gravity phase speed, least speed 0.23 m/s at 1.7 cm | textbook, tested |
| wind drift of the surface | 3% of the wind speed | the textbook wind-current fraction |
| ripple onset | 1 m/s, widening to full by 2 m/s | Kahma and Donelan 1988 (about 1.3 m/s from theory), a shear-flow instability (about 0.93 m/s), and Beaufort force 1 "ripples" from 0.3 m/s: I take 1.0; the choice is in `waves::ONSET_METRES_PER_SECOND` |
| ripple full cover | wind sea 5 cm | chosen: a lower sea has a proportional share of the cover |
| marks follow a current | wind may not push them upstream from 0.1 m/s of current | chosen for readability (below) |
| mouth reach | 32 m | chosen: a few times the beach's own scale |
| foam life | 3.0 s | Callaghan et al. 2012 (JGR), 552 breaking waves: 1.4 to 4.8 s; 1.3 s was my own guess and made the foam too thin |

## Decisions that look wrong and are right: living water

- **The sea's surf zone is several lines, from the real depth, and the foam does not reach the next crest.** A
  wave breaks where its height is `BREAKER_INDEX` (0.78, McCowan) of the depth, and from there it is a bore:
  its height is held at that share of the local depth and every crest inside the surf zone carries foam. The
  number of lines is the time the wave needs from where it breaks to the shore over its period, which on a beach
  of slope m is about 0.35 / m whatever the wind (`waves::surf_crests`). On a beach of 1 in 50 open to the sea: 7.2 lines at 4 m/s
  (breaks at 0.53 m, 26 m out), 7.2 at 6 m/s (1.44 m, 72 m), 7.3 at 8 m/s (2.52 m, 126 m), 7.8 at 12 m/s (4.03 m,
  201 m), none at 0 m/s. On the generator's two-slope bed (below): 7.2 at 4 m/s and at 6 m/s (both break on the face,
  so the count is the 1 in 50's), 8.9 at 8 m/s and 7.6 at 12 m/s (at both the whole shelf breaks, from 175 m out:
  the wave of 8 m/s would break in 2.52 m and the floor is 2.5 m). The 0.35 / m rule is for one slope: the 1 in 100
  stretch adds a line or two, fewer for the long 8 s waves of 12 m/s. Behind a headland less of the height gets in
  and the wave breaks nearer the shore (half the height at 8 m/s: 71 m out). Each foam patch
  lasts `foam_full_by` to `foam_gone_by` of a wavelength behind its crest (0.07 to 0.24 now: thin lines): longer and
  the rows merge into one white field. The old test broke the wave against the shader's `SEA_FLOOR` and not against the
  depth, so a deep sea drew bars of foam; the floor now enters only the tint.
- **Irregular from published figures, deterministic in world metres and time.** Each crest has its own height,
  drawn from the Rayleigh distribution of a wind sea (Longuet-Higgins 1952: H / Hs = sqrt(-ln(u) / 2), capped at
  1.86, the highest of a thousand waves), so crests break at their own depth. Along the crest the height changes
  every `crest_stretch` metres: the crest's coherence length 2 L0 / (2 pi sigma) with sigma = sqrt(2 / s) = 25.6
  degrees, from the directional spread cos^2s(theta / 2) with s = 10 (Mitsuyasu et al. 1975, recommended by
  Goda 2010; I could not confirm the original paper's number, only Goda's). That is about 53 m at 8 m/s and
  11 m at 4 m/s, the deep-water length whatever the depth (Snell's law keeps it). The hash of crest number and
  stretch has no time in it, so a crest breaks the same way every period and nothing pops.
- **The 1 in 50 beach is drawn head-on and straight, so the rows are straighter than the sketch's.** The
  sketch's lines run slantwise and trail lace; ours are parallel to the shore and broken into stretches. Not
  as close as the model's figures: see the honest comparison under "Measured".
- **The surf's phase is a function of the depth alone, from a table of the generator's own bed** (2026-12-10, the
  surf on the real beach). Until then a wave's phase was the time to the shore over a *slope found by walking
  shoreward* in the field, up to 120 m and no further than the chunk (128 m) the shader can see, with a `has a shore
  that way` test of the same walk. The generator's bed is 175 m wide, so the walk ended in open water on one side of a
  chunk edge and on the beach on the other: slope, beach share and the "bar with water behind it" flag all changed
  there, and the rows came out in blocks cut along chunk edges and creases. (The debug views of that day, a
  shoreward hue, `slope`, `phase` and `near`, showed it: the shoreward hue was fine, the slope the phase was made
  with was not, and `near` was red where the walk landed in water.) Now `Beach::travel_time` (`waves.rs`: the integral of dd over the speed
  and the slope, on the two slopes of the generator's bed) is a 65-entry table of depth and the phase is
  `(time + travel(depth)) / period`. The crests are the lines of equal depth, so they follow the shore round a
  corner and need no direction. Beyond the floor the table is flat (a flat bed has no way to the shore in it).
  **The row count is a property of the bed**: the time from the break to the shore over the period, about 0.35 / slope
  on a face.
- **The depth that makes the phase is the mean over a ring of `surf_smooth` metres (8)**, because the depth has a
  crease where two coasts meet (the nearest shore changes) and a phase made from it has a chevron in every row there.
  The ring reads the field's margin at a chunk's side, so the mean is the same from both chunks, and it is never wider
  than the margin (16 m). The rows still bend sharply on the crease of a corner: it is the depth's.
- **How high the surf is comes from a shelter map of the whole map, not from the shore's direction**
  (`shelter.rs`, 2026-12-10). Until then the height took `sqrt(cos)` of the angle between the wind and the way to
  the nearest shore, read from the depth's slope at the pixel. That direction is none on a bank that faces away from
  the wind (no surf at all on one bank of a river mouth), changes fastest where the wave runs along the shore (the
  rows came out in blocks), and jumps where the nearest shore changes (the rows of one bank stopped dead on the
  mouth's centre line). It cost a morning of Pascal's screenshots and three wrong suspects to see that the *question*
  was wrong: what matters is not which way the shore faces but whether the open sea can get here. The shelter map
  answers that: one grid of 256 by 256 cells over the whole map (8 m a cell on the start map), in which each
  direction of the sea's spread round the wind (cos^2s with s = 10, a direction every 4 degrees to 78 either side)
  is carried downwind from outside the map and stopped by land; the share of the height is the root of the energy
  that arrives. It is smooth by its making (a shadow's edge is as soft as the spread), knows nothing of chunks, is
  made again when the wind turns or a chunk changes and not when the wind's speed does (a fraction of a millisecond),
  and is one `R8Unorm` texture of 64 kB. Fresh water passes waves on but takes none from outside the map: a river
  that leaves the map is not an open sea. The debug view `shelter` shows it.
- **A bed steeper than 1 in 20 is a bank, not a beach** (`BANK_FROM`): the cut of a creek in the sea is 1 in 5, and a
  phase made from its depth would crowd the rows ten times too close. `near_share` is a beach by slope (from 1 in 330:
  the generator's outer stretch is 1 in 100), a bank by steeper than 1 in 20, and a floor by depth.
- **Refraction is approximated by one train giving way to another.** Offshore the wave is a plane wave in the wind's
  direction at the floor's wavelength; over the last `surf_floor_blend` metres of depth before the floor (0.4) the
  rows of the beach are laid over it, each as much as it holds. So the wave turns from the wind's way to the shore's
  over a few tens of metres by crossfade, and not by a crest that bends smoothly (Snell's law is not solved). The
  height a wave loses by turning (`sqrt(cos)` of its angle to the shore, 16 per cent at 45 degrees) is not taken off:
  it needs the shore's direction, which is what broke the surf at the mouth (the shelter map, above).
- **Crest heights are noise of the world's metres, not of a distance along the crest.** `crest_height` takes the crest's
  number and the point, in patches `crest_stretch` metres across, blended over their edges: nothing depends on a
  direction found on the way, so nothing steps at a crease.
- **In a strong wind the whole 2.5 m shelf breaks, and that is true on this bed** (12 m/s: 3.0 m waves against a 2.5 m
  floor, breaking from 175 m out). It reads as water with rows because each foam line is thin (a fraction of the
  wavelength behind the crest) and the troughs between are clear: at 12 m/s about 7 lines each a few metres wide with
  tens of metres of water between, never a sheet.
- **The check of the class**: `headless::tests::gpu::the_phase_of_the_surf_has_no_jump_along_the_shore_across_it_or_over_a_crease`
  walks every pixel pair of two 360 m windows of the start map's west coast in the `phase` view (0.4 m a pixel; the
  straight coast, and the creek's mouth with the headland) and counts a step of more than a fifth of a cycle (counted
  round the cycle, and leaving out the pixels on a crest's fall, which is resampled and a mix of its sides). On the start
  map: no step over 0.35 and 100 pixels over 0.2, all round the creek's mouth, where the groove its water runs down the
  beach in and the pool at its foot (the generator's `height/drainage.rs`) have rims (24 in a patch 11 m by 3 m while the
  creek's cut was the only one); a seam is hundreds of pixels. It was **not** run against the old shader to see it fail (the old code
  is not built any more), so that it finds a seam of the old kind is argued, not shown. The tables: `waves::tests` (the
  phase table is the integral on the two slopes; the foam lines per wind on the two beaches, with the by-hand figures)
  and `water_field::tests` (the generator's two slopes read back from the layout).
- **At a mouth the base colour is averaged along the sea share's gradient.** The generator's fills differ by
  design (river paler and greener, sea darker blue); the shader samples the drawing's colour along the way the
  share changes, over `MOUTH_BLEND` (32 m) each side of the middle, so one tone goes over into the other and the
  eye finds no line. See "Measured" for whether 32 m is enough.
- **The water's picture is at half resolution** and the ground's at full. The drawing's own edge is the crisp
  one; the weight beneath it is a soft quarter-memory fringe. Switch `detail::WATER_COARSER` to 1 if the
  fringe is ever seen as wrong; it costs four times the memory.
- **The shader runs in a second ground pipeline**, used only when the frame has a `Draw::Water` and the chunk
  has water. The old pipeline is untouched so that `W` off is the build before this task by pixels, which is
  checked (below), not argued.
- **Marks on moving water: the wind may not push them against the current** (`waves::mark_velocity`, mirrored
  in WGSL). The velocity is flow + drift, where the drift is the ripples' group speed along the wind plus 3%
  of the wind. Where the current is at least 0.1 m/s, the part of the drift that points against the current
  is taken out (smoothly from 0, so there is no jump); the cross-current part stays. Still water has the
  exact physical sum. This is chosen for what reads right, not strict physics: a 0.15 m/s ripple
  group speed against a 0.2 m/s river is a real standstill, which reads as a bug. The two copies of the
  rule (Rust and WGSL) are kept equal by reading, not by a test.
- **The swell comes from the wind's side, but is only defined by the depth near a beach.** On the far side
  of a map the swell is a plane wave along the wind; how much of it gets to a place is the shelter map's.
- **The ripple fetch is capped at the chunk's field** (128 m and the margin of 16 m) and at its edge the field's
  last texel goes on, so beyond it the water counts as open. A lake wider than a chunk is not any more exposed for it;
  only a pond that touches a chunk edge is slightly too exposed.
- **The river's shore corners** reach 1.33 m/s in the field (the ideal flow's artefact, not clamped); the
  marks there are carried that fast and show as some longer streaks at the corners. Not hidden.
- **Lattice marks, not a texture of waves**: the first version drew line segments and swam where the
  footprint was larger than the mark; the second draws a leaf-shaped mark inside its cell, which cannot.
  Foam's lace is 3D noise (two metres and the distance behind the crest), because 2D noise made the lace the
  same behind every crest and read as a stripe.
- **Pixel check at the whole map is not deterministic even in the build before**: two runs of the old binary
  differ in 17 pixels (the order the sharper pictures arrive in); the compared pair within one run was identical.

### Checked and measured (release, this Mac)

- **`--no-water` against the build before the task (a9b01ae)**, same arguments, byte for byte: identical
  in four views (the sea, the canal, the lake, the top view at 260 m). At the whole map and tilt 50 the old
  binary is not repeatable (17 pixels between two runs of itself); `--no-water` against the old binary
  of the same moment: 0 pixels differ.
- **Drawing time** of the water pictures and fields, thread time of the chunk drawing, upload not included:

| | water pictures + fields held | thread time of the water | of all the chunk drawing |
|---|---|---|---|
| 30x26 (56 chunks) | 25.3 MB | 145 to 163 ms | 1.4 to 1.8 s |
| 44x36 (108 chunks) | 41.6 MB | 210 ms | 3.0 s |

  Of 13 threads this is about 12 ms of the 137 ms the 56 chunks took. Detail: 4 pictures (2 at 2048, 2 at
  4096) held 301 MB of the 1024 MB budget with the water's pictures 60 MB of it; `detail::cost` counts the
  water's picture with the chunk's, so the budget holds by construction.
- **Edit to screen for one tile** (`--patched --paint 3,1=wood`, 2 chunks): 33 ms of chunk work against 30 ms
  before; the water's 4 ms of thread time.
- **Edit to screen for a drawn way** (2026-12-13, the window with `--timings`, ways drawn by `drag` over the control
  channel at 120 m across; "since the edit" in the log): 184 to 202 ms from release to screen for five ways (a short and
  a long footpath, a track, one joined to another, one at 30 m across), against 321 to 431 ms for painting one tile
  (`paint` row 3, column 4, three times). Of a way's: the layout 87 to 90 ms (the water chains 41 to 42, the pools 18,
  the lakes 9), the pieces 75 to 81 ms, the chunk work 17 ms for one chunk and 33 ms for three, the upload 1 to 2 ms.
  The layout and the pieces were done again whole though a way changes none of the water. Since then (the same
  drags, same day) the layout of a map that differs only in its ways is made from the last one's ground
  (`Layout::timed_after`, tiles README, "After a drawn way only the paths ..."): the layout 9 to 11 ms, a way on
  screen in 105 to 129 ms; then only the pieces a way reaches are written, the shading and the notes of the heights
  taken again (`Layout::pieces_timed_after` with the pieces before): the pieces 18 to 22 ms, a way on screen in 55
  to 71 ms, of which redrawing the chunk it reaches is 17 ms a chunk. The sharper picture of the close view comes after, 415 ms of one
  thread at 2048 pixels, as after any edit.
- **Frame time** (one frame again, drawn and read back, ms; the readback is in all of them). `on` = living
  water, `off` = `--no-water`, `before` = a9b01ae. Whole map at 500 m across and the sea at 60 m:

| size, tilt, view | on | off | before |
|---|---|---|---|
| 1440x900, 0, whole | 7.1 | 5.3 | 5.5 |
| 1440x900, 60, whole | 5.8 | 5.8 | 6.1 |
| 1440x900, 0, sea | 2.7 | 2.4 | 2.9 |
| 1440x900, 60, sea | 2.7 | 2.4 | 3.1 |
| 2880x1800, 0, whole | 7.3 | 6.3 | 6.6 |
| 2880x1800, 60, whole | 7.6 | 6.8 | 7.7 |
| 2880x1800, 0, sea | 5.0 | 5.4 | 4.0 |
| 2880x1800, 60, sea | 5.0 | 3.8 | 4.6 |

  One run each, so differences of 1 ms are noise (off and before disagree by that much). Water costs at
  most about 1.8 ms at 1440x900 and about 1.2 ms at 2880x1800 on top of 5 to 7.

### The wind and the flow (2026-12-10), measured and looked at

The sea on the generator's beach (1 in 50 to 1.5 m, then 1 in 100 to 2.5 m) for each wind from the south-west
(fetch 150 km), printed by `cargo test the_foam_lines_of_a_beach -- --nocapture`:

| wind | height | period | breaks in | from the shore | rows of surf |
|---|---|---|---|---|---|
| 0 m/s | 0 | - | - | - | 0 |
| 4 m/s | 0.38 m | 3.2 s | 0.53 m | 26 m | 7.2 |
| 6 m/s | 1.03 m | 5.3 s | 1.44 m | 72 m | 7.2 |
| 8 m/s | 1.81 m | 6.9 s | 2.50 m (the floor) | 175 m (the whole shelf) | 8.9 |
| 12 m/s | 2.99 m | 8.2 s | 2.50 m (the floor) | 175 m (the whole shelf) | 7.6 |

(4 m/s matches the rough figures asked for, a few decimetres and about 3 s. The picture shows fewer rows than
the count, 3 to 4 at 4 m/s and 5 to 6 at 8 m/s on the bay scenario: the rows nearest the shore are too close
together to tell apart.)

- **The flow in the field** (`water_field.rs`, printed by its test): 43,737 lake samples move, fastest
  1.33 m/s; 17,507 filled gap samples carry a flow; the half floats hold it within 0.002 m/s. The marks on
  the river were checked by correlating two pictures 0.4 s apart at the wide stretch: the pattern moves west,
  9 to 10 px in 100 px a metre, 0.23 m/s, which is the river's 0.25 minus part of the wind's drift.
- **Frame time** (release, same frame again, drawn and read back, ms; three runs each) with the shader on and
  off at the sea, 110 m across:

| size, tilt | on | off |
|---|---|---|
| 1440x900, 0 | 4.6 to 5.4 | 2.8 |
| 1440x900, 60 | 4.7 to 4.9 | 2.8 to 2.9 |
| 2880x1800, 0 | 5.3 to 6.8 | 4.1 to 4.9 |
| 2880x1800, 60 | 6.8 to 12.1 | 4.8 to 6.1 |

  The fetch march (16 reads of the field a pixel) costs about 2 ms at 1440x900 over the water. A wind change is
  one `write_buffer` of 1120 bytes; I did not time it in a window.
- **`--no-water` against the a9b01ae binary**: identical in 0 of 1,296,000 pixels at the sea and at the lake, and
  111 pixels at the whole map at 1100 m, where the old binary differs from itself by 28 (the order sharper
  pictures arrive in), so it is the same case as before.

### Against `docs/sketches/river-mouth-tiles.png` (the left picture), looked at

Looked at from above, 160 m across, the river from the right. Close: one body of water from the river into
the sea with no line at the contact, the swell dying away into the river, surf only on the shores that face
the sea (the marsh edge) and none in the mouth, fine ripples in the river. Not close: the sketch has a dark
channel down the middle and pale shallows along both banks, continuing out to sea; ours has one even bed.
When this was first looked at the generator's depth was a bar (about 0 at the contact) and the picture had a
pale band across the mouth; the generator's bed has run on through the mouth since (a probe along north -430
of the 30x26 start map, seed 1, finds 1.5 m in the river, never less than 0.9 m through the mouth, and 2.4 m
at the map's rim). The sketch's ripple texture is also finer and denser. I made no side-by-side composite (there is
no image tool here): the two pictures are looked at one after the other.

### Against the sketch (`docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png`), looked at side by side

- **Sea (Zeeduin)**: close in the colour order is right (deep teal, a lighter shelf, pale wash, sand), the foam
  runs along the shore in a white band with a lace edge, and the swell rows bend towards the beach. Not close:
  the sketch has three or four separate white surf lines running slantwise across the shallows; since the real
  beach (2026-12-10) ours has several thin broken lines parallel to the shore (3 to 4 at 4 m/s, 6 to 8 at 8 m/s)
  and a pale run-up. The sketch's water is also greener-grey and finely textured; ours is flatter with sparse marks.
- **Canal (Poldermolen)**: close in the dark teal and in marks that run with the water, a pale edge at the
  banks; the bridge, reeds and path stay intact over it. Not close: the sketch's surface has a fine, dense
  ripple texture and reflections of the bank; ours is lighter, smoother and much sparser, and shows no reflection.
- **Broad water (Veenplassen)** is the lake look: dark, with sparse short ripples and soft gust streaks. The
  sketch's is darker and plainer, so the lake is nearer it than the canal.

### Passes over the frame: depth of field and ambient occlusion (2026-12-10)

Written to Pascal's brief (queue steps 11 and 12). The numbers are in `src/frame.look`, tuned by me in two rounds
each at most. His verdict the same day: "depth of field mild is nice occlusion also nice", and then "depth of field
mild should be default and ambient occlusion on". That held for a day. On 2026-12-11, with grass on the fields, his
word was "ambient occlusion brakes it a lot i think .. and the depth also .. not very nice at the moment might want it
off for now", and both were off from the start for a day. What was broken was put right on 2026-12-12 (below, "The
plants are not in the depth a pass reads"), and his word on seeing it: "Occlusion on again". So **the app starts with
the ambient occlusion and no depth of field** (`Passes::START`), in a window, in a `--picture` and for the tools, and
each is a key or an option away. **The bench starts with neither** (`Passes::NONE`): a look is judged as its approved
picture is drawn, and a scenario that wants a pass says so. The depth of field stays off from the start because of
what its blur does to grass (below); the tilt mode he has not judged. The `P` snapshot's command says both passes
whatever they are, so a picture drawn again has what the window had.
**A debug view of the water has neither** either: it shows what the shader is given, and a
blur or a shade over false colours would be a lie (`passes::plan`).

**Keys and commands.** `F` steps the depth of field (off, mild, tilt, off) and `O` turns the occlusion on and off, in the
window and in the bench; `--dof off|mild|tilt` and `--ao on|off` on `--picture` and `--bench-picture`;
`world {"dof": "tilt", "ao": true}` over MCP (the answer has both, and every key of both looks);
a bench scenario says `passes: dof=tilt ao=on`; the `P` snapshot's redraw command carries them. `D` has two more views:
`circle` (the circle of confusion, black sharp, orange in front of the focus, blue behind, full colour at the mode's widest
blur; it shows the mild mode's when the mode is off) and `occlusion` (the term alone, white open to black closed in).
`world {"look": {"ao_strength": 0.5}}` sets keys of `frame.look` like those of `water.look` (one call may mix them; a key
in neither is refused with all the keys); the bench window polls `frame.look` like `water.look` (`R` reads both again).

**The frame.** With both off the frame is drawn exactly as before: the 4x MSAA colour resolves straight to the target and the
depth is discarded (`Draw::Passes` is not in the list, and the renderer then makes nothing). With one on (`passes_gpu.rs`,
shader `passes.wgsl`): the colour resolves into a texture of its own, the MSAA depth is **stored** (it has `TEXTURE_BINDING`
always; the store is only when a pass runs), then full-screen passes: depth to metres (R32Float, the nearest of the four
samples), occlusion at half resolution (Rg32Float: the term and the depth it is for), its depth-aware blur at half
resolution, across and then down, the blurred term brought to each pixel and laid over the colour, depth of field to the
target.
**The plants are not in the depth a pass reads (2026-12-12).** With grass on the fields the occlusion made a meadow
dark olive: its term was about 0.3 over the whole open field, because every tuft was a thing in the depth, shading
its neighbours (seen with `--debug occlusion` on `meadow-hay-and-pasture-tiles`). So the plants are the last of the
world in the draw list (`scene::draw_list`; being solid they look the same there, the picture without passes is the
same bytes), and with a pass on the frame is drawn in two parts: the world, then the depth is read to metres, then
the plants (and the tint and the palette) over the same samples (`Renderer::draw`, `PassGpu::read_depth`). To the
occlusion and to the depth of field a field of tufts is its ground: the open meadow is open, the grass at the feet of
a tree is darkened as its ground is, and a tuft has the blur of the ground behind it. What a tuft shades of itself is
its own tone at the foot (`plants.wgsl`). The second part stores and loads the samples once more: with both passes on
a close pasture is 8.9 ms a frame with the plants and 4.8 without, against 6.2 and 2.1 with no pass, so the passes
cost the same 2.7 ms either way and the split is within the noise. Checked by
`no_plant_is_in_the_depth_a_pass_reads` (the passes' own views are the same bytes with the plants and without, on
any scenario) and the scenario `grass-at-a-wood-under-the-passes-tiles`. Not put right, because it is a look and not
a fault: **the mild depth of field blurs the near and the far third of a close, tilted view by its full 3.5 pixels,
and a blade of grass is one or two pixels wide**, so the grass there is a smooth green. Before the grass there was
nothing that fine in a close view. The knobs are `dof_mild_blur`, `dof_mild_band` and `dof_mild_full_at`.

**What it costs**, 1440x900 on this Mac, release, the start map at `--view 334,-345,130 --tilt 55`, median of 30 frames
drawn *and read back* (the read back is a constant; `--timings` prints it, best of 5 runs): HEAD 2.26 ms, passes off 2.25 ms
(the same), depth of field mild 2.61 and tilt 2.66, occlusion 4.42, both 4.89. **Memory** while a pass is on:
scene colour, shaded colour and the distances, 5.2 MB each, and the half-resolution occlusion 0.3 MB: 16 MB, made the first
time a pass is asked for and again when the size changes; off, none exists.

**The rule for depth of field** (`passes::dof_strength`, pure, tested without a device): strength = tilt share times zoom
share, and the mode's widest blur is multiplied by it.
- tilt share: 0 up to 8 degrees from straight down, 1 from 45, a smooth step between;
- zoom share: 1 up to 180 m across the map area, 0 from 700 m, a smooth step between (**the whole start map, 1000 m, is 0**);
- so straight above it is nothing at any zoom, zoomed out it is nothing at any tilt, and it is whole at 45 degrees or more
  with 180 m or less across. There is no step: the tests walk both axes.
- The modes (`frame.look`): `mild` 3.5 px at most, `tilt` 9 px at most, in pixels of a screen 900 high (scaled by the height).
- The focus is the distance to the point the camera looks at, on the ground. A pixel's blur is its relative defocus
  `|z - focus| / z` (the thin lens's shape, bounded by 1): none inside the mode's band (0.06 and 0.03), the full blur from
  `full_at` (0.5 and 0.35), a smooth step between, no band visible.

**Blur method.** A variable-radius gather of 32 golden-angle taps in the disc of the pixel's own circle. **A sample nearer
than the pixel counts only as much as it is itself blurred** (`dof_keep_edges`), so a sharp thing in front does not bleed
into a blurred thing behind it. A sharp pixel gathers nothing, so a blurred thing in front of a sharp one does not spread
over it either: the near field is never bleeding (a stated limit: a real lens does that, and a miniature does not). Every
tap stays inside the map area, so the palette's strip is copied unchanged and stays sharp. One pass, no downsample: 0.4 ms.

**Occlusion method.** Horizon-based (Bavoil, Sainz and Dimitrov 2008), simplified: 8 directions rotated by a per-pixel
noise, 6 steps each out to `ao_radius` (4 m, in the world, so it is the same at any zoom) in screen space; from each
direction the highest the ground rises above the surface's own tangent plane (less `ao_bias`), weaker towards the radius;
the normal is from the depths' differences on the nearer side, so an edge is not a slope. At half resolution, the texel
stands for the nearest pixel of its four, then a 7x7 depth-aware blur (`ao_blur`, `ao_edge`), in two passes of 7 at half
resolution, and each full-resolution pixel takes the four texels round it as much as they are near and of its surface. `ao_gain` multiplies the horizon, because a dike or a bank rises only a few degrees and would shade
nothing; a thing that stands saturates, which `ao_strength` then limits. A pixel with a neighbour farther by `ao_rim` is the
rim of a thing and is not shaded (its foot is). Flat water, flat fields and the sea are exactly 1.

**The occlusion comes in over its radius's pixels, not at one (2026-12-20).** It was none where the 4 m radius is under
2 pixels and in full above, so from 2.4 km up (Texel, 3850 m across, tilt 35) the terrain's noise at 2 to 3 pixels, taken
with six samples, was darker and blurred in the near half of the view and flat beyond it: a hard band across the whole
frame, in a straight line because depth is constant along a row. It looked like the grass (the work queue said so) and
was not: the picture is byte for byte the same with `--no-plants`, and the timings say 0 tufts; `--ao off` is what takes the
band away. It now comes in with `smoothstep(2, 4, radius_pixels)` (`RADIUS_PIXELS_NONE`, `RADIUS_PIXELS_FULL`). 4 and not 8,
since a close view of the start map has a radius of about 6 pixels and 8 would have weakened what Pascal approved.

**What I looked at.** `target/map-app/mcp/passes/` (the pictures of the report) and the two approved scenarios
`ao-trees-on-a-dike-tiles` (a wood, pasture, a dike and a canal: the ground at the trees' feet, along the dike and at the
canal's banks is a little darker; the open pasture and the water are not) and `dof-close-and-tilted-tiles` (the tilt-shift:
sharp round the middle, the far field and the near ground soft). On the start map the relief is low and the occlusion is
faint at a dike and a bank and plain only at trees.

**Decisions that look wrong and are right.**
- **The tall crowns of a wood stay sharp while the ground behind them blurs.** The focus is a distance, and a crown 10 m
  above the ground is nearly as near as the ground looked at, so it stays in focus. A miniature that blurred by the
  screen's height would blur the crowns too; Pascal asked for the distance, and it is not yet seen by him.
- **A scenario's `passes:` are its own.** A bench scenario that sets them shows them while it is shown and leaves
  them to no other scenario (a first version leaked them into the next one and changed 22 approved pictures; the GPU
  test loads one after the other). What the person sets with `F`, `O` or `--dof` stays across scenarios as the water's
  settings do.
- **The occlusion's term is shown whether the occlusion is on or not**, and `circle` shows a blur even with the mode off:
  a view that showed nothing when its switch was off would show nothing to the person who is looking for why.
- **The rim guard (`ao_rim`)** was added because the first picture had a dark outline round every tree crown and
  trunk. With `ao_bias` high enough to clean that, a dike's foot was gone too, so the bias stays low and the gain is up.
  The crowns still have a faint grey rim in `occlusion`; in the picture it reads as the crown's own shading.
- **Depth is read with `textureLoad` on the multisampled depth, not resolved**: wgpu cannot resolve depth in a pass. The
  nearest of the four samples is taken, which keeps the edge of a thing in front.

**Not checked by hand.** The keys `F` and `O` and the title in the window (only the logic and the bench window's
build); the look at other zooms and tilts than the pictures; the occlusion's cost on a far larger map; the depth of field
with the palette on in a real window (the picture is sharp there, as the headless picture shows).
**With a third round**: the near field's blur (a sharp thing in front of the focus does not blur into what is behind it, a
lens does), and the strength of the occlusion at the dikes. (The separable occlusion blur is done: "What a frame costs".)

Tests of the passes: `passes::tests` (the zoom and tilt rule walked on both axes, the modes and the key, no plan with both
off, the blur as the mode's width by the rule and the screen's height, the shader valid in naga with its entry points),
`debug_view::tests`, `look::tests` (the frame look's parse and refusal, a change goes to the look that has the key),
`scene::tests` (`Draw::Passes` is in the list only when a pass is on, and nothing else in it changes),
`control::snapshot::tests` (the redraw command carries both), and three GPU tests in `passes_gpu.rs`: off draws the same
bytes after a pass was on and a scenario's passes do not leak into the next; the focus keeps its contrast (95 % or more)
and the far field loses it (a quarter or more); the open pasture is unchanged within 2 grey steps and the wood's feet are
darker. `--bench-check` shows the 22 approved pictures before them unchanged to the pixel.

### What is not checked by hand

Motion in a real window (the redraw loop of `about_to_wait`, the `W` key and the four wind keys were written and the pure
decisions tested, not watched by eye); how the marks look swimming over many frames (only the pictures at
times 0 to 2 s were looked at, and the direction of the river's marks by correlation, once); the wind keys in
a real window and the title text; whether the river's shore-corner streaks (1.33 m/s) are seen; the water at
whole-map distance at 12 m/s was not looked at closely; the lakes at 4 and 12 m/s differ little at 150 m; the
fetch per direction (no source); whether the sea at the dunes is close enough to the sketch to
satisfy Pascal's eye; `--seams` does not draw the living water (it compares the chunks with the drawing, whose
water is its own). Pools with no wet bounds do not trigger the animation.

## The look file: the numbers that are choices of the eye (2026-12-10)

`src/water.look` is plain `key = value` lines, a comment above each saying what it does and a `# range: a to b`
line for what it makes sense in (a colour is three numbers). **It is the only place these numbers are written**:
the compiled-in defaults are the file itself (`include_str!` in `look.rs`), the keys, their widths and their ranges
are read from it, and a text read later (the bench's saved file, a `world` call) is checked against the compiled-in
schema, so an edit cannot widen a range or add a key. A line out of range, a key that is not there, a key twice or
a key left out is refused with the line (`water.look line 24: ...`) and the last good look stays.

- **How it reaches the shader**: a `look` array of `vec4`s at the end of the `WaterWorld` uniform, one for each key in the
  file's order, and a WGSL function for each (`look_shallow_amount()`, `look_foam_colour()`), written in front of the
  shader from the schema (`look::wgsl`, in `water_shader::constants`). A changed look is a write of a few hundred bytes
  (`Renderer::draw` writes it after the wind's tables, when the look is another `Arc<Look>`): no pipeline and no shader
  is made again.
- **Who reads it**: the app and the headless world use the compiled-in file. The bench window polls `water.look` in the
  source folder like the shader (`bench/reload.rs`, `LookWatch`) and uses a saved change in the next frame; a refused
  one is in the title and on stderr and changes nothing. `world {"look": {"shallow_amount": 0.3}}` sets keys in a
  running window, bench or headless world without touching the file (all or nothing, checked first; the clock and the
  wind of the same call are not changed if a key is refused) and `world {}` answers every key with its value. **Nothing
  writes the file back**, by design: a number found by eye is put in the file by a person or an agent who has seen it.
  A scenario change keeps the look, the wind and the debug view the person set.
- **What stayed a constant, and why**: the physics (`waves.rs`: the breaking index, the dispersion, the tables); the beach
  and the bed (`BEACH_FROM`, `BANK_FROM`, `MOUTH_BLEND`), which are
  geometry of the data the shader reads, not tastes; the shapes of the smoothsteps that decide *where* a thing is
  (where the mouth blend starts, the swash's depths, the foam's front); the gusts' lattice
  (12 and 3.6 wavelengths); and the `JOIN_*` numbers of the join blend, which are baked into the water pictures (below).
  A number is in the file when a person could want it otherwise without a reason from physics.
- **`src/frame.look`** is the same thing for the passes over the frame (`look::FRAME`, `frame_*()` in `passes.wgsl`, a
  uniform of its own in the passes' shader): one parser and one set of refusal rules (`look::Sheet`), a bench window
  watch of its own, and `world {"look": {...}}` takes keys of both files in one call ("Passes over the frame").
- Tests: `look::tests` (parse, refusal with the line, the file is the defaults, a range cannot be widened, order of
  keys that must keep an order), `bench::reload::tests::gpu` (a changed file changes the picture, a refused one keeps the
  last good look, the fixed file is used again, with no new pipeline), `headless::tests::gpu` (a look set by name changes
  the picture, a refused one changes nothing), `control::tests` (the tool).

## One water across a join (2026-12-10)

The drawing gives each kind of water a tint, with the generator's depth tint in it, and a hard line where two kinds
meet (a canal into a lake, a stream into a pond, a ditch into a canal). The living water paints in that tint, so the
line showed in it: "it is not like a cut in the water, it flows through continuously". The sea share of a mouth was
averaged along its own gradient; the general form is that **the base colour is a function of the water around it
over a short reach**.

- **Where it is done: on the CPU, in the chunk's water picture** (`water_picture::blend_joins`), not in the shader.
  Finding a step in the tint needs the pixels next to each other, and a shader pixel sees only those it asks for. Three
  attempts in the shader failed, and each is worth knowing: a blur of the tint everywhere flattened the generator's depth
  tint (a pond is darker in its middle, 19 levels, and turned flat: five bench pictures changed by up to 19 levels);
  a blur used only where 24 taps found a difference between the picture and its coarse level found the join by chance,
  not reliably (the footprint of the coarse level is under a metre at this detail); a blur with 12 taps in two rings
  gave a staircase of its own (5, 8, 6 levels for reaches of 10, 16, 24 m: not monotone).
- **How**: a pixel is on a join where the tint of two pixels half a metre apart differs by 6 levels or more (the depth
  tint changes by a level or two over that); the distance to the nearest such pixel is a chamfer transform; within the
  reach the tint is the mean tint of the water of a window round the pixel (a summed-area table, so the cost does not
  grow with the reach; the weight of the picture is untouched), fading over the last 40% of the reach. A step becomes a
  ramp over twice the reach, and a pixel farther than the reach from any step is as it was, the pond's bowl with it.
- **The reach is 3.5 m, a constant and not a key of `water.look`**: it has to be less than the gutter (4 m) so that a
  pixel has its whole window in its own chunk's picture and the neighbour, which has the same ground in its gutter,
  comes to the same colour (a longer reach would be cut short at the border and show the border as a line), and a change
  of it is the water pictures made again, which a live key cannot do. It is also short for a reason of width: a canal is
  4 m across and a reach of the sea's width would colour it with the lake.
- **Checked**: `water_picture::tests` (a step between two tints is a ramp as wide as two reaches with no step of more than
  two levels between pixels and the ends untouched; a smooth tint and a bank are not joins), three bench scenarios
  with real tiles (`canal-into-lake-tiles`, `stream-into-pond-tiles`, `ditch-into-canal-tiles`), and
  `headless::tests::gpu::no_line_shows_across_any_join_of_waters_on_the_start_map`: for every join the `map` tool finds
  on the start map (mouth, line into open water, line into a pond, line into a line) it takes a straight line of 20 m
  through the join, in water a metre from any bank and with two kinds on it, draws the map from above with the look
  bare (no marks, foam, tones, or shading by depth: what is left is the base colour) and asserts that the mean colour of
  a metre of the line differs from the next metre's by no more than **6 levels of 255**. Before the blend the worst, a
  canal into a lake, stepped by 22; now the worst is 5. Seven of the ten joins have such a line; three (a creek into the
  sea and two streams into ponds) are too shallow or too narrow to have 20 m of water a metre from a bank, and are
  looked at in the bench instead. A bank's outline and a drawn asset are not water-coloured (not bluer than red) and a
  metre with one in it is not judged.
- **Not done, and why**: the dark patch at a mouth is the depth, not a colour line: the canal's bed (2.0 m) runs on
  into the lake and the shader darkens by depth; the generator's, and real. A stream into a lake at (642, -267) has a
  bar 0.19 m deep across its mouth between 0.4 m on each side (a depth contour of the generator's bed, found by the
  walk with the depth shading on): it shows as a faint pale band and is a generator matter, not a colour step.

**Fresh water has its own colour, told once a chunk and not in the shader** (2026-12-24, `fresh_shares` in
`water_field.rs`): a pond, ditch, canal, stream or lake that no tide reaches is the sketch's grey slate, darker under its
bank, with a faint skin of swells. Two simpler rules were wrong. "No tide here" in the shader drew a line where a canal
without a tide meets an estuary's lake with one (the join test found it, no bench picture did). "Not the sea" turned a
slufter's salt creeks nearly black. So it is the mean over 8 m round each metre, in the second channel of the steep
shore's texture.

**A fresh water's bank is a crisp edge with bare mud along it** (2026-12-24, `BANK_*` in `water.wgsl`), as the sketches draw
it; the drawing's own edge is soft over two metres and was a dark blur. Where the edge is cut back, the mud covers all the
drawing had there: its own pale water showed as blue flecks along the canals.

## Shaders and the bench (2026-12-10)

A shader is built and judged on a small scene, not on the whole map: the whole-map round took 25 to 45
minutes, a bench scene takes a second. `atrium-map --bench` opens a scenario in a window with the shader
read from the source folder and loaded again when it is saved; the same scenarios are drawn headless
for the approved pictures and for the sheet.

### Commands

```sh
atrium-map --bench [scenario]                      # a window; ] and [ change scenario; saving a .wgsl reloads it
atrium-map --bench-sheet out.png [scenario...]     # every scenario at its first time, one picture (or out-1.png ...) + timings
atrium-map --bench-picture scenario out.png [--time s] [--size WxH] [--wind speed,from] [--debug view] [--hour h] [--quality low|medium|high] [--camera "view=e,n,m tilt=t turn=r"]
atrium-map --bench-check [scenario...] [--from-source]   # draw each scenario at each of its times, compare with bench/approved
atrium-map --bench-profile [scenario...] [--size WxH] [--frames n] [--hour h] [--quality low|medium|high] [--function name,...] [--from-source]   # what a frame costs, and each part of it (below)
atrium-map --bench-approve <scenario|all> --reason "why it is right"
cargo test -p atrium-map -- --ignored gpu::        # the same check inside the tests (the GPU tests; the shader list's naga test is in the everyday run)
```

Window keys: `]` next scenario, `[` previous, space pause, left/right step the water's clock a quarter of a
second (and pause), up/down halve/double its speed (an eighth to four times), `+ - , .` the wind (as in the
app), `W` the living water, `D` the next debug view (below), `0` the scenario's camera again, `R` read the shader again, Esc quits; the
camera's controls are the map window's ("Controls" above: drags, wheel, trackpad, `T`). The title says: the scenario, the wind, the clock and what the last
reload said. A shader naga refuses does not stop anything: the last good one stays on the screen and the
error (`water.wgsl:464: expected identifier ...`) is in the title and on stderr.

### What a shader is given, and what it must not do (the contract)

A shader is **one WGSL file** and an entry in **one list** (`shaders::LIST`), joined as
`shader.wgsl` (shared: the vertex types, the `View` uniform, the projection) + the constants its Rust
module writes (`water_shader::constants`) + its own file, by one function (`Shader::parts`, `joined`) that
the window (text compiled in with `include_str!`) and the bench (the same files read from disk) both
call. The constants and the order cannot drift because there is one function and the reader is the only
difference; a test says the compiled-in files are the ones on disk.

It is given:

- **Frame uniforms**, `View` at `@group(1) @binding(0)`: the camera (`position`, the three rows of the
  projection, `light`), `water.x`, the clock in seconds, `detail`, the two numbers of `detail_seen`
  (below, and "Drawn by size on the screen"), `wind` (its speed in m/s and the way it goes, east and north,
  for what it moves on land; nothing while the world stands still), `carried` (how far the wind has carried what
  goes with it, `carried.rs`), `weather` and `air` (`air.wgsl`: what fog and dew need, read by nothing yet), `plants` (the three numbers of
  `plants::words`) and `sun` (the colour of the direct light, white for the drawing's own, and in `w` whether
  anything is lit: "Day and night"). The wind and what it makes of the water (the sea, the
  tables) are the water's own uniform at `@group(1) @binding(1)`, written by `water_shader::world`.
- **Per chunk, in world metres**: the vertex's `world` position (east, north in metres from the origin)
  from `vertex_ground`, and the chunk's textures at `@group(2)`: the cover (premultiplied colour and the
  weight, half a pixel a metre) and the data (depth in m, flow east, flow north in m/s, wetness; 129 by 129,
  one a metre). Chunks are 128 m (`Piece::SIDE`); a chunk's textures reach a gutter past its sides.
- **The colour of the picture** it is painting over (`@group(0)`), because a shader in this app *changes
  the colour* of the generator's drawing; it does not replace it.
- **For the plants' shader**, at its own `@group(2)`: the chunk's field (`plants::PlantField`, 129 by 129, a
  sample a metre, read with `textureLoad` in the vertex stage: the ground's height, the height of what grows,
  the share of flowers, and which row of the kinds that grow something) and the chunk's north-west corner.

It must **put every detail through `detail_seen(metres, footprint)`** (`shader.wgsl`): `metres` is the
real size of the detail (the spacing of a pattern's marks, a hole of a lace, a blade), `footprint` the
metres a pixel is across there (the larger of the lengths of `dpdx` and `dpdy` of the world position,
taken once at the entry, before any branch). The answer is how much of the detail to draw, from 1 to 0,
and at 0 the shader draws the detail's **average** and does not make the detail at all. No shader has a
distance or a pixel size of its own at which something fades: the two steps are the frame's, the same
for every shader, and each detail brings only its size.

It must not:

- read any state but these (no globals written by Rust that are not in `constants()` or a uniform: the
  bench could not draw it the same);
- depend on the chunk's pixel position or on which chunk it is in: everything is in world metres, so
  two chunks join and the bench's one-tile scene is the same as the map;
- write depth (the water is a colour change; the depth is stored only for the passes over the frame, "Passes over the frame");
- use anything the scenario files cannot say: if a shader needs a new input, the input goes in the
  contract, in `Show`, in `faked.rs` and in a shape, in the same change.

### How to add a shader

1. Write `src/<name>.wgsl`. Read it with `include_str!` in `src/shaders.rs`: one `File` and one `Shader`
   entry in `LIST`, and one `ShaderId` variant (the compiler then makes you handle it in
   `ShaderId::shader` and in the `match` of `Renderer::replace_shader`, the one thin dispatch).
2. If it takes numbers from Rust, write them in a `<name>_shader.rs` as `constants()` and give
   `Shader::constants` that function. One place for each number: `waves.rs` style.
3. Build its pipeline from `renderer::Spec` (`build_pipeline`), which is what the water's is made from.
4. Give each detail its size in metres and its average, and ask `detail_seen` how much of it to draw
   (the contract, above); `--debug detail` shows what size is drawn in full where.
5. A look for one kind of land in `water.wgsl` or `plants.wgsl` goes behind its bit ("A chunk pays for its own looks").
6. Write scenarios (below) for it. The list's test (`every_shader_of_the_list_is_valid_wgsl...`) checks
   it with naga from the first run, and the bench reloads it from the first save.

### How to add a scenario

Add one file, `bench/scenarios/<name>.scenario`; nothing else. The name is the file's name. Then
`atrium-map --bench-sheet /tmp/sheet.png <name>`, look, and
`atrium-map --bench-approve <name> --reason "..."`. The test then checks it. The format is `key: value`
lines (`#` comments), parsed by `bench/scenario.rs`, which names the file and line of a mistake:

```
shows:  The sea on a faked beach of 1 in 50 to 6 m deep, wind 8 m/s from the south west
scene:  faked
area:   -384,-128,128,128
shape:  beach shore=0 land=20 shore=0 land=20
camera: view=-70,0,220 tilt=50 turn=90
wind:   8,225
times:  0
sketch: docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png crop=0.52,0.53,0.95,0.66
```

and, for the other kind of scene, a few real tiles:

```
shows:  A canal across pasture with the path crossing it on a bridge
scene:  tiles
seed:   1
map:
  pa pa cn pa pa
   pa pa cn pa pa
  pa pa cn pa pa
   pa pa cn pa pa
camera: view=54,-20,70 tilt=50 turn=0
wind:   4,225
times:  0
```

A faked scene may stand trees on its ground, one line each, `tree: at=east,north radius=metres height=metres
colour=5f7a3a growth=crown` (the line round the crown is its colour at two thirds, the trunk the drawing's;
`growth=pine`, `growth=apple`, `growth=birch`, `growth=alder`, or a species by its name,
`growth=oak`, `growth=copper-beech`, ...: `atrium_tiles::Species::name`); with trees
and no `shape:` the ground is a plain grey floor, so a shader of what stands is seen alone
(`crowns-alone-on-a-grey-floor`).

A scene of either kind may have the birds of the sky, `birds: on`, as the map's window has them (its camera
must see the map from afar: `birds::Sky`), and birds put over a place by hand, one line each, `bird:
herring-gull at=east,north up=metres radius=metres` (`birds::Bird::parse`): that bird comes to soar in circles
of that radius over the place at that height, drifts with the scenario's `wind`, flies on and comes again; the
`times` say where in its flight it is, and it first comes into sight at time 0.

A scene of tiles has the map's animals with `animals: on` (none otherwise), and either kind may have one put
down by hand, `animal: <species> at=east,north [heading=degrees] [doing=loop]` ("Animals"). `walker: from=east,north
to=east,north [speed=1.4] [at=0]` sends a person, not drawn, over the ground for the animals to notice, setting out at
`at` seconds. With one the animals are followed from 0 seconds, when the weather breaks too, so a picture at a time
shows what both brought about.

`times` are the clock's seconds; every one gets an approved picture. `weather` (optional) is the cloud cover and
rain, as `weather: 0.45`; without it the sky is clear. `pins` (optional)
holds other values of the weather, as `pins: temperature=9,humidity=1`. `weather-at: seed,day,hour` (optional) works the
weather and the wind out for that time instead, but for what the other lines hold, and lights the scene by its hour
("The weather over time"). `hour` (optional) lights the scene by
the sun at that hour of the day ("Day and night"); without it the light is the drawing's own. `layer` (optional) shows
a layer of the map instead of the look, as `layer: drawing`. `sketch` (optional) is a path from
the repository's root and the part of it (left, top, right, bottom as fractions) shown beside the
picture on the sheet. `camera` is `view=east,north,metres across` (north is up on the page and the
generator's page does not begin at 0: print `Staged::extent`, or use the numbers of a scenario that is
near), with `tilt` (0 looks straight down) and `turn` (0 looks north, 90 east). `walk=east,north` in place of
`view=` stands a walker there, looking along `turn`.

### The two kinds of scene, and the seam between them

*A few real tiles*: the scenario's map text goes through `TileMap::parse` and the app's own
`Pipeline::rebuild`, as `--picture` does, so it is the generator's ground, water, trees and drawing.
*Faked surroundings*: no generator. `bench/shape.rs` says, from numbers, the depth, flow and kind of
the water and the height of the ground at any point (`beach slope floor shore land`, `channel width depth
speed centre kind`, `pond radius depth east north kind`, `mouth ...`, `rock east north radius top side`; several
lines are the deepest of them, and a rock stands out of all of them), and `bench/faked.rs` makes, from that, a chunk's picture (flat colours in the drawing's own palette
and tints) and the water field.

The seam is where the renderer is given a chunk: `set_chunk(piece, levels)`, `set_ground(piece, &Ground)`,
`set_water(piece, Some((&WaterField, covers)))`. `pipeline::Drawn` is what a generated chunk is, and a
faked chunk is the same `Drawn` (`bench/staged.rs` gives either to `Screen` and `Renderer` by the one path
that the app's pipeline uses). Two things were opened to make it narrow and no wider: `WaterGrid`
(`water_field.rs`: what `WaterField::from_grid` reads, a depth, flow and kind at a grid point, implemented by
the generator's pieces and by a shape; the halo, the mouth blend, the gap fill and the half floats are
one code path for both), and `Ground` (a chunk's heights without the generator's `Heights` type, which cannot be
made by hand). **The shader file is byte for byte the one the app uses**: a faked scene differs only in
what the renderer is given.

*Why a faked scene at all*: a beach wide enough for the whole bed (175 m) and a river 60 m wide at 0.5 m/s are
made by the generator only a long way from anywhere, and a faked beach can be steeper or flatter than the
generator's. A beach shape takes `slope`, `knee`, `outer` (1 in that many) and `floor` and by default is the
generator's own bed (`waves::GENERATORS_BEACH`), so a scenario with no numbers is the real profile.

### The approved pictures

Each scenario is drawn headless at each of its times at **480 by 300** and kept in `bench/approved/<scenario>@<time>.png`
with the reason in `bench/approved/LOG.md`. The twenty-three scenarios have twenty-five pictures (the two rivers are drawn at 0 and 8 s), about 1.1 MB together (about 55 kB each).
They are compared in the tests (`every_scenario_is_drawn_as_its_approved_picture`) and by `--bench-check`.

- **Tolerance**: a pixel is the same if no channel is off by more than **6 of 255**, and the picture is the
  same if no more than **0.1 %** of its pixels (144 of 144,000) are not. On this Mac the same scenario drawn
  twice is identical to the bit (measured: worst 0 over three runs of all sixteen pictures), so the tolerance is not
  for noise on this machine; it is for another GPU's rounding and for the edge of a resolved sample, and it
  is a judgement, not a measurement, of that. A look that changed moves a share of the picture: changing
  the wind of the 8 m/s scenario by 1 m/s moved 22 % of it (worst 157). If it ever fails on another
  machine for rounding, loosen it by measuring, not to silence one failure.
- **A failure writes beside the approved picture** `<name>.new.png` (what was drawn) and `<name>.diff.png`
  (the new picture dimmed, the pixels that are off in red; both ignored by `bench/approved/.gitignore`) and
  prints the command to approve it. **Approving is a decision, with a reason**:
  `--bench-approve <scenario|all> --reason "..."`; it keeps the new pictures and adds a dated line to
  `LOG.md`. As with the sound goldens (`goldens/README.md`), an approved picture proves a look unchanged, not right.
- **No GPU adapter is a loud failure** (the test panics and says so), not a silent pass; only
  `ATRIUM_BENCH_NO_GPU=skip` skips the drawing tests, and then they print a banner on stderr.
- A test says every approved picture belongs to a scenario and time that exist.

### The sheet

`--bench-sheet out.png` draws every scenario at its first time at 640 by 400 and composes one SVG: the
name, the one line of what it shows, the wind (with its Beaufort force), the time, the kind of scene, the chunk count
and the milliseconds a frame in a label above each picture, the picture, and where the scenario names a
sketch, the named part of it beside it. resvg (which the app already has) draws the text and scales the
pictures; the images are embedded as data URIs, so there is no image library beyond `png` and resvg.
Four scenarios make a page (`out-1.png`, `out-2.png`, ...). It prints, for each scenario, what it took
(made, given to the renderer, first frame, next frame); no time passes or fails.

### The second shader, and what it took (2026-12-11)

The plants (`plants.wgsl`, "Grass and flowers") are the first shader that is not the water. It took what
this section used to list as not built: its own pipeline from `Spec` (`build_plants_pipeline`), its own
`@group(2)`, a line in the contract, scenarios, and **a watch for every shader of the list** (`bench/window.rs`,
`watches()`): saving `plants.wgsl` reloads the plants' pipeline, saving `water.wgsl` the water's, and saving
`shader.wgsl`, which both begin with, reloads both. The pipelines of the shared file alone (the ground as
drawn, the trees, the walls) are still made once and do not reload. Depth of field and ambient
occlusion are not a shader of a chunk but a pass over the frame (built: "Passes over the frame"): `passes.wgsl`
is compiled in and does not reload live, its numbers are in `frame.look` and do.

### Decisions that look wrong and are right: the bench

- **The bench draws through the renderer's own `draw`, not a copy of it.** A bench with its own frame would
  drift; `Show` is `Screen` plus `Renderer` with the palette's strip taken away, which is all that differs.
- **A scenario with real tiles has no sharper detail pictures** (the app asks workers for them when
  you zoom in). The bench judges shaders, not pictures, and the async arrival is what made the
  whole-map pixel check unrepeatable (the baseline differs from itself by tens of pixels there); with none,
  every scenario is repeatable to the bit.
- **The faked colours are mine.** They imitate the drawing's tints (sand, pasture, the water by depth) and are not the
  generator's; the shader's own look is on top. A faked scene shows the shader, not the drawing.
- **The reload rebuilds only the water pipeline from a module made inside a validation error scope.** naga
  is run first (`shaders::check`) for the file and line, then the GPU's own validation is asked, so what
  naga accepts and wgpu refuses (a binding that does not match) is also kept out, with the old pipeline.
- **The poll is 250 ms, by modification time and length.** No watcher crate: one more dependency for a
  quarter of a second.
- **`SEA_FLOOR` (2.5 m) is now only the tint's floor.** The waves use the real depth to `TABLE_DEPTH` (12 m);
  deeper than that a plane wave with the 12 m wavelength is used. Not hidden: on the generator's own 2.5 m shelf
  a 3 m wave still breaks everywhere, because 2.5 m is its bed.

### Measured and looked at (release, this Mac)

| | |
|---|---|
| all nineteen scenarios (twenty-one pictures), drawn and compared (`--bench-check`) | 1.3 s before the bay scenarios (twenty-three scenarios now, not timed again) |
| the same in `cargo test` (debug build, the generator is slow there) | 9.5 s |
| the sheet (`--bench-sheet`, 14 scenarios, 4 pages) | 1.3 s |
| the generator for a few tiles / the shapes for a faked area, to a staged scene | 20 to 46 ms / 42 to 51 ms |
| given to the renderer | 1.5 to 4 ms |
| a frame drawn and read back at 640 by 400 | 1 to 4 ms |
| from a file saved to the build of the new shader (window, polled) | 5 to 16 ms, plus the poll's 250 ms at most |
| from the shader's text changed to a new picture (headless test, includes drawing it) | 122 ms |

The normal app's pictures are unchanged by this work: the whole map, a close view of the sea, the river and
a lake, at `--time 0`, against the build before (`target/map-app-base2`) and the older one: the close views are identical to the
bit; the whole map differs by 7 to 42 pixels, which is what two runs of the same binary differ by there (sharper pictures
arrive in a different order).

**The surf zone, model against the picture (`cargo test the_foam_lines_of_a_beach -- --nocapture`), on the generator's bed:**

| wind | breaks in | out | foam lines in the model | seen in the bench picture |
|---|---|---|---|---|
| 0 m/s | no waves | | 0 | none |
| 4 m/s | 0.53 m | 26 m | 7.2 | 3 to 4 thin broken lines on the face (`sea-bay-tiles-4ms`) |
| 6 m/s | 1.44 m | 72 m | 7.2 | not drawn |
| 8 m/s | 2.50 m (the floor) | 175 m | 8.9 | 5 to 6 thin lines with gaps, clear water between (`sea-bay-tiles-8ms`) |
| 12 m/s | 2.50 m (the floor) | 175 m | 7.6 | lines on the whole shelf, still rows and not a sheet (looked at, not approved) |

Frame time on the sea scenarios (sheet, next frame) was measured before the surf was rewritten on the depth alone
(2.5 to 2.8 ms on the faked 1 in 50 beach); it was not measured again, but the shader's marching (up to 40 field
reads for the slope and the shore) is gone and the ring of 8 reads for the smoothed depth is the only new read.

**How close the sea is to the sketch: closer, not close.** The wave's depth and the number of lines are now the
physics's (the sketch's three or four). What is not the sketch's: the lines are parallel to the shore where the
sketch's are oblique, only some stretches of each row carry foam at a time, and the camera foreshortens the
surf zone (the whole 110 m at 8 m/s is a hand's width on screen), so the picture reads as two or three
rows with lace, not as three or four continuous white lines. The trailing lace is shorter than the
sketch's. Unverified by hand: how it looks moving (only stills were judged); the generator beach at other
angles; the mouth at other times than 0 s.

**The mouth, one body of water.** At `river-mouth-faked`, `lake-meets-sea-tiles` and on the full map at
`--view 260,-440,220 --tilt 55` the tone edge along the border is no longer a line: the tones go over into each
other over the 64 m of the sea share (32 m each side); on the full map I looked at the join once and found no
line. A narrower blend was not tried, so what width is the least that hides it at that scale is not known;
the pale streaks left in the sea on the full map (left of the middle) were not traced to a cause.

## What a frame costs: the profile (2026-12-13)

`--bench-profile` (and the MCP `bench` tool's `profile` action, `bench/profile.rs`) draws each scenario at its
first time many times (15 by default), waits for the GPU after each, and takes the median; then again with
one part left out of the draw list at a time: the ground, the plants, the trees, their shadows on the ground,
the water, the landmarks, the passes over the frame (the ground and the landmarks since 2026-12-16; the water is
painted on the ground's meshes, so it is a share of the ground's cost, not beside it). **A part's cost is what leaving it out saves.** Nothing is read back, and the size
is chosen: the map window draws at its physical pixels, so a Retina window is `--size 2880x1800`, four
samples each. It also says how many chunks, tufts and trees a frame draws, and how long its draw list takes
to make (under 0.05 ms; the first one of a scenario takes about 5, once). Pascal asked for it on 2026-12-13
("fps is going down a lot") instead of a guess at what was slow.

**It draws at the scenario's quality, which is high unless the scenario says otherwise, and a window starts at low.**
`--quality low` measures what a window shows at first. The wide heath is 4.3 ms at high and 2.5 at low.

**Inside a shader** (2026-12-25): `--function carried_foam,swell` draws the frame again with each named WGSL function
returning nothing (`shaders::empty_function`), and says what that saves, in the frame and in each pass it is seen in, from
the least of three rounds. The functions of the passes (`passes.wgsl`, `dew.wgsl`, `fog.wgsl`) can be named too. `--from-source` takes the shaders from
`src/*.wgsl` as they are on disk, so a changed shader is measured, and checked with `--bench-check --from-source`, without
a build. Two traps: the first scenario of a run reads up to 2.7 ms too dear while the GPU's clock comes up, so compare
the least of several runs; and what an emptied function saves is its cost only if nothing else is skipped with it.

What it found at once: **the trees seen near were nearly the whole frame** (16 of 17 ms in a wood with an
orchard, 26 of 31 in the close tilted view), and the same at a quarter of the pixels and at four times, so the
time was in the vertex shader, not the pixels. The species' rows of `tree_species.rs` were written as a
`var<private>` array: a private variable is every invocation's own, so each of a near tree's 3,510 vertices
copied the whole table before it began. As a `const` they are not copied: 16.4 ms became 1.6 and 26 became
0.6, every approved picture the same to the pixel. `shaders::tests::no_shader_holds_a_table_in_a_private_variable`
now refuses a table in a private variable in every shader. After it (1440x900 / 2880x1800, ms a frame):

| scenario | frame | plants | trees | tree shadows | passes over the frame |
|---|---|---|---|---|---|
| `ao-trees-on-a-dike-tiles` | 6.8 / 17.9 | 2.9 / 6.7 | 0.5 at 2880 | 0.1 | 3.7 / 9.7 |
| `grass-at-a-wood-under-the-passes-tiles` | 6.3 / 16.5 | 2.3 / 3.0 | 1.3 at 2880 | 0.1 | 4.4 / 11.5 |
| `dof-close-and-tilted-tiles` | 5.0 / 10.6 | 2.3 / 5.2 | 0.7 at 2880 | 0.3 at 2880 | 0.4 / 1.2 |
| `evening-sun-on-a-wood-and-a-meadow-tiles` | 5.0 / 11.0 | 2.4 / 3.1 | 0.4 / 0.7 | 1.2 / 6.1 | 1.2 / 6.1 |

What was left grew with the pixels: at a Retina size the passes over the frame, then the plants. Two more
changes, both with every approved picture the same to the pixel and the GPU picture tests passing:

- **A tuft is drawn as a triangle strip of 9 points, not a list of 21** (`TUFT_VERTICES`). The vertex shader
  works a tuft out from its number alone, all of it (its place, mound, band, tussock, colour), for each vertex
  it is run for; in a list each inner point was run two or three times. The plants of the close view below went
  from 12.0 to 7.5 ms.
- **The occlusion texture holds, beside each half-resolution texel's term, the depth of the pixel of its block
  it stands for** (`Rg32Float`, `occlusion_texel` in `passes.wgsl`; the term is still rounded to eight bits as the
  `R8Unorm` it was). The blur in the compose pass looks at 7 by 7 texels round every full-resolution pixel
  (`ao_blur = 3`) and found, for each, the nearest of its block of four again: about 245 reads a pixel at five
  million pixels. Now 49. The passes of the close view went from 8.9 to 3.1 ms.
- **The occlusion is blurred at half resolution, across and then down** (`fs_occlusion_across`,
  `fs_occlusion_down`), 7 texels each, and a full-resolution pixel reads only the four texels round it, as much as
  they are near and of its own surface (`blurred_occlusion`). The 49 reads a pixel were half the passes' time: with
  `ao_blur = 1` (9) the passes cost 2.0 ms against 3.6. Now on the whole start map at 2880x1800 (views
  `700,-150,150`, `260,-440,220`, `600,-300,150`, tilt 55) the passes cost 1.8, 1.5 and 1.5 ms where they cost 3.6,
  3.7 and 3.3, the frame 7.2, 8.4 and 6.9 ms where it was 9.8, 11.1 and 8.7. The pictures are 55 to 64 dB from
  the 7x7's, the same to the eye; one approved picture changed, 0.25 % of its pixels at the crowns' leaves.

The line of a scenario also says how many of the tufts asked for were seen, and so drawn: the GPU's own count, read back
once after the timing.

**Where a frame's GPU time goes, pass by pass.** The profiles also list the GPU's own time for each render pass
(`pass_timer.rs`: a timestamp at the start and the end of each, while profiling only; the device asks for
`TIMESTAMP_QUERY` where the adapter has it). The profile resolves them when the frame is done (`PassTimer::read`):
asked for in the frame's own commands, the last passes read 0, and the compose pass was "not timed" until 2026-12-25. The
GPU overlaps passes, so a pass's time may hold some of the next's. But a pass's least time repeats to a few hundredths
of a millisecond while other programs use the GPU, where the whole frame's time moves by whole ones: compare two builds,
or a scenario and its twin without the thing, by the passes.

(The next lines are of 2026-12-13, when a tuft's points were most of its cost. Since they are not, the `discard` is what
counts: "A tuft's colours are worked out once", under "Grass and flowers".)
What was tried and not kept, measured on the plants (`ao-trees-on-a-dike` and `dof-close-and-tilted` at 2880x1800,
4.5 and 4.3 ms): the `discard` in their fragment shader taken out (it turns off the GPU's hidden-surface removal),
no gain; the mounds' noise left out, 0.7 to 0.9 ms less; the bands', 0.5 to 0.6; the whole fragment shader a flat
colour, 1.2. The rest, about 3 ms, is drawing ten million thin triangles four samples each; the number of tufts
follows the physical pixels, so a Retina window draws twice the tufts of the same window at scale 1 (a choice of
look, not changed).

**The whole map.** `--picture out.png --timings` profiles the frame it draws the same way (the start map, 30 by
26 tiles, 56 chunks, as the window draws it: the same `Screen` and `Renderer`). At 2880x1800 and scale 2,
tilted 55°, ms a frame:

| view (`--view`) | tufts / trees in full | before | the trees' table | and the strip and the occlusion's depth | plants | trees | passes over the frame |
|---|---|---|---|---|---|---|---|
| the window's opening view | 0.54 M / 144 | not measured | 11.0 | 8.1 | 2.3 | 0.5 | 1.6 |
| `600,-300,150` | 1.25 M / 574 | 58.2 | 23.4 | 13.4 | 7.0 | 0.3 | 3.3 |
| `700,-150,150` | 0.80 M / 1182 | 94.7 | 19.3 | 11.8 | 4.2 | 2.4 | 3.5 |
| `260,-440,220` | 1.01 M / 730 | 67.4 | 22.1 | 14.2 | 5.3 | 1.1 | 3.3 |
| `450,-150,150` | 1.16 M / 644 | not measured | 20.6 | 11.8 | 6.1 | 0.5 | 3.5 |
| `500,-450,120` | 1.05 M / 121 | not measured | 21.3 | 11.9 | 6.2 | 0.0 | 3.4 |

**A far tuft as one triangle** (the step `plant`, 24 pixels tall; see "Plants"), measured on the same views
(full strip, then 12 pixels, then 24; the plants' cost in brackets): `600,-300,150` 13.3 (7.1), 10.6 (4.5), 8.7
(2.7); `700,-150,150` 11.6 (4.2), 10.0 (2.5), 9.2 (1.8); `260,-440,220` 14.1 (5.3), 11.6 (2.8), 10.3 (1.5);
`450,-150,150` 11.5 (5.9), 8.9 (3.3), 7.8 (2.2). What it took to learn:

- **The triangles are not instances.** Drawn as an instance of three points a tuft, as the strip is, every tuft a
  triangle made the frame slower, 17.2 ms against 13.4: the GPU runs the vertices of one instance together, and
  three leave most of its lanes empty. Drawn as one list of three points a tuft (`vertex_far_tuft`, the tuft is
  the point's number over three), the same triangles cost a quarter of the strips.
- **The strip stays an instance.** The full tuft as such a list, 21 points a tuft, was slower than the instanced
  strip of 9 (plants 5 to 10 ms against 4 to 7): there the points worked out twice cost more than the lanes.

Every view is now under 16.7 ms (60 a second) at a Retina size. **In the window itself** (its frame counter,
read with the `world` tool after `view` moved it, living water in sight): the opening view 120 fps, the
display's own rate (8.3 ms, worst 9.9); the five close views 84 to 100 fps (10.0 to 11.9 ms a frame), their
worst frame 17 to 26 ms in the seconds after the move, while the sharper pictures of the new view arrive.

## Far ground, far grass and far trees drawn as far as they are (2026-12-16)

Pascal, from the stats panel: "far ground first", on the 70 by 70 start map seen whole from above, where a frame
took 18 to 22 ms.

**A far chunk's ground has a cell every 2, 4 or 8 metres** (`terrain::mesh_stride`): the coarsest whose cells are at
most `GROUND_CELL_PIXELS` (6) where the chunk is nearest; with everything in full (`L`) the full mesh. From 2026-12-16
that was a coarser index list over the chunk's full points; since 2026-12-25 it is a mesh of its own with only the points
it uses (`far_ground.rs`), and the chunk holds no other. The chunk is cut in four again and again until a square may be
one: a cell of its level always; a larger one where all its ground is the same and lies within a quarter pixel of the
square (`Steps::curve`). At the map's rim, where cells are left out, only the second holds, and the outline keeps every metre.

- **No crack:** a side's points follow from the samples on that side alone, which both its chunks hold, and from a level:
  a point every cell, and every metre where the side bends or its ground changes (a cliff, a dike, a shore). A mesh has
  each side's triangles for every level that may lie beside it, and draws the finer's of the two. An ignored test holds it
  over a whole map, for chunks at the same level and at two.
- **One mesh a chunk** (`grounds_gpu.rs`), made by four worker threads when the level it is drawn at changes. The old one
  is drawn until the new one is there. Chunks out of sight are asked for too, sooner than they need it, so a turn of the
  head finds them. With no worker (pictures, the bench) each is made on the spot, at exactly its level.

From map height on a 100x100 start map (524 chunks, all at 8 m; release, M3 Max, 2560x1720, before and after in turn, the
least of eight rounds, the machine's load 23 to 369 from other work):

| | before | after |
|---|---|---|
| the GPU's time for the frame's pass | 10.4 ms | 8.0 |
| a frame, each waited for | 18.0 ms | 15.5 |
| of it the ground | 11.3 ms | 9.0 |
| the ground's meshes | 357 MB | 36 |
| the same, walking (a window, all 524 held) | 357 MB | 73 |
| `pasture-round-a-pond-tiles`, a frame | 5.4 ms | 5.4 |
| `slate-headland-tiles` | 9.2 ms | 9.0 |
| `sea-bay-tiles-8ms` | 8.6 ms | 8.6 |

The map drawn from there differs from before by more than 6 of 255 in 0.05 % of its pixels: dots of foam, and the edges of
ditches and tulip fields.
**What is left is pixels, not triangles**: with two triangles a chunk the ground still takes about 7.5 ms, so a coarser level
for a larger map would save memory, not time.

**A far crown is one quad turned to the camera** (`vertex_far_crown`, `far_crown_main` in `trees.wgsl`): its
fragment shader works out the crown's ellipsoid, its normal for the three tones, the line round it and the depth
of its front, so crowns that overlap in a wood still meet as balls do. A crown of a few pixels was two balls of
80 or 168 triangles (the crown and its line); now 2. From above on the 70 by 70 map the trees went from 1.9 to 1.4
ms; the pictures are the same but for the edge pixels of crowns.

**What only a chunk or an edit changes is made once, not every frame.** The landmarks (a quarter of a million
vertices, the offshore lighthouse 170,000 of them) were placed on the ground and written to the GPU for every
frame, 1.5 ms of the processor and about 10 MB written; now `Screen` places them when a chunk comes or goes
(`landmarks::placed_on`) and the renderer keeps a buffer for each kind while its triangles are the same
(`Renderer::keep_modelled`). The walls of the rim and, walking, the land and sea past it are kept the same way
(`screen::Kept`, made again when the rim, the colours or a chunk change). From above the landmarks went from 1.6
ms to nothing measurable.

**The processor's list asks each block of grass two cheap questions** (2026-12-16): whether it is in sight by
separating axes (`Sight::sees`, no polygon clipped or held), and how near it is by its nearest corner
(`Camera::nearest_corner_depth`, depth being linear over the paper), where each of some seventeen thousand blocks
was clipped to the sight twice a frame. A tree in sight is judged with the camera's sines, cosines and tangent
worked out once a frame (`Camera::eye`, `Eye`). On the 70 by 70 map the draw list went from 2,319 samples of the
profile to 612, and the window from 81 fps from above to 120, the display's.

**Each tree is judged where it stands** (`tree_forms::by_screen`, `scene::standing_in_sight`): out of the view it is
left out (`Eye::depth_of_ball`), and its form is picked by its own crown's size on the screen. Judged by its
chunk's nearest point, every tree of a chunk one walks in was drawn in full, the far ones too: in a walk 1,956 near
trees became 1,073 and the triangles 2.09 M 1.30 M. The trees drawn are taken from the chunk's into one buffer a
frame in the order they are drawn (`Renderer::frame_trees`); the chunk's own instances are kept on the CPU.

**A far tuft of grass is at least three pixels wide at low quality** (`Steps::tuft`, two at medium, one at high):
from further away a third as many tufts, each three times wider, cover the same ground. Walking on the 70 by 70
map at 2880x1800 the tufts went from 3.9 M to 1.5 M and the plants from 9.3 ms to 4.1 to 5.2; from above they were
already cheap (0.6 ms). Pascal: "tufts/grass all that should probably have a way lower version of it".

### Decisions that look wrong and are right

- **A block of grass across the screen's side asks for tufts by its nearest corner, which may be out of sight.**
  That is nearer than what is seen of it, so a few more tufts are asked than drawn (the shader keeps each by its
  own depth); never fewer. A test holds the corner to the clipped depth for every block wholly in sight.
- **A bog was slow for its ground's shader, not its plants** (Pascal: "analyse why bog is slow"; a field of bog
  against the same field of pasture, tilted at 120 m across: the ground 9.0 ms against 1.7). The moss's two layers
  of lobes looked at 5 by 5 cells each, where a lobe's middle is in its own cell and its radius at most one
  (`LOBE_LARGEST`), so 16 of the 25 never reached the point: 3 by 3 draws the same picture to the bit and the
  ground was 5.6 ms (a wood's floor, the same moss, likewise). The lobes are still most of what is left (3.3 ms
  without them): a cell's middle and size now come from one hash, cut in three, where three hashes were (5.5 to
  5.1 ms). The lobes lie elsewhere for it, the same moss (Pascal: "all of it").
- **Fewer leaves do not make a wood across a field cheaper; what is hidden does.** Pascal's walk with a wood of
  4,780 trees seen near across the field: 3 rosettes a clump in place of 8 took the trees from about 4.5 to 3.9 ms,
  and every tree drawn far took them to 1.3. Far from 60 pixels in place of 21 gave 1.9 ms with the wood that is
  seen unchanged: the cost is the trees behind its front row, which the eye never sees. A far crown is smooth, so
  the young trees in front showed as green balls; raising the step needs a far crown with lumps in its outline
  first, or a test of what is hidden.
- **The water's fetch is not precomputed, though it reads 16 texels a pixel**: left out, the water cost the same
  from above, and 0.3 to 0.6 ms less where it fills a 2560x1720 view ("What a pixel of water costs").
- **The far grass's cost was tufts a pixel wide, not their form.** They were already one triangle each; a million
  triangles of a pixel are each shaded as a block of four. Wider and fewer, the field's grain is the same at 3
  pixels; at 4 the grass at 50 m got coarser, so 3. In the small low-quality bench picture the meadow reads a
  little lighter, as more of the drawing shows between the tufts.
- **The cost of the ground from above was the GPU shading each pixel many times, not the water's details.**
  Raising the step under which a shader's detail is averaged changed nothing (7.5 to 6.8 to 7.3 ms); a cell of a
  metre is under a pixel there, and the GPU shades blocks of two by two pixels, so each tiny triangle ran the
  ground's and the water's shaders for pixels it did not cover. Coarser cells halved both.
- **Two chunks do not have quite the same marks on the side they share** (of 20,253 samples a rock's or a dike's edge at 12,
  a bulb field's at 286, a slope at 130; the heights never differ), so their sides' points could differ and open a crack.
  Each mesh says which points it has, and where the two do not say the same, both draw every metre (`Runs::beside`). An
  edit that one of them has and the other has not yet is caught by the same.
- **A cell of the level is one square whatever is in it, though cutting it at a cliff's edge would be truer.** Tried: it
  costs little, but the approved chalk and slate pictures have the blunter edge, and their cliffs change.
- **A larger square's ground must have the same slope to the byte, not nearly.** Two bytes of slope let through saved
  10 MB of 36 and 0.4 ms, and moved the wet edge of a beach by a few pixels (`chalk-cliff-end-tiles`).
- **A triangle's first corner is chosen**, not whichever comes first: the shader takes a rock's kind and a bed's direction
  from it unmixed, so a fan begun elsewhere puts another rock on the cliff.
- **The marks a mesh carries blur on a far chunk** (moss, tramlines, bare sand are a vertex each metre): at 6 pixels
  a cell they are under what the eye takes apart; the far tramlines of `harvested-fields-wide` are a little fainter.
- **A tree's size on the screen is its crown's, its being in view its whole ball's.** The whole tree's ball (trunk
  too) put the crown too near and drew trees in full that were not.
- **Small trees at a wood's edge are now the plain ball when they are small** (15 to 20 pixels): that is the rule,
  which the chunk's nearest point had hidden; Pascal approved the pictures ("approve them").

## A chunk pays for its own looks (2026-12-24)

The ground's shader and the tufts' hold the look of every kind of land, and a branch that is not taken still costs a
pixel. Both take a number, `LOOKS`; what is behind `has(LOOK_X)` (ground) or `is_a(form, X)` (tufts) is left out by the
GPU's compiler when its bit is not set. A chunk's bits come from its mesh's vertices and its plant field.

**A new look adds** its bit and name to `GROUND` in `looks.rs`, the rule in `of_ground` that finds it (true wherever the
shader could draw any of it), `has(...)` round its code, and a place in the mixes if it is common. A form of tufts needs
only `is_a`. `a_chunk_drawn_by_its_looks_is_drawn_as_with_the_whole_shaders` draws every scenario both ways and fails
when a look goes missing.

Whole frame, 2560x1720, best of three in turn with the version before (ms): pasture close 3.1 to 2.7, pasture round a
pond 5.8 to 4.8, heath 7.1 to 6.3, slate headland 11.3 to 9.9, slate turf 7.2 to 6.2, dunes 6.2 to 5.6, wheat 7.3 to
6.3, hay 2.4 to 1.9, wood and orchard 5.0 to 4.7, swatches of every kind 7.4 to 7.3, reed marsh 3.2 to 3.2.

### Decisions that look wrong and are right

- **Eight versions of each shader, not one for each mix.** A version for each mix was built first: 37 to 128 of them on
  a map at about 0.35 s each, half a minute for one picture. Six looks more than a chunk needs cost it 0.1 ms. The eight
  are those that leave the least in over nine start maps; a chunk that fits none has the whole shader (a reed marsh, a
  chunk of every kind), and is as fast as before.
- **A picture is drawn with the whole shaders, the window and the profile with the versions.** The compiler rounds a sum
  otherwise in another program, which moves a tuft's edge by a pixel here and there (0.5 in 1000 pixels at most), and a
  picture must not hang on which version was built in time.
- **The tramline's sum is not behind the crop's bit**: from very far it tints ground without a crop by a hair, so leaving
  it out would change the picture.

## The world at fewer pixels (2026-12-16)

A retina screen has two pixels a point each way, four a point in all: Pascal's walk fullscreen at 3456 by 1960 was
55 fps ("54 fps way to slow"). The world is drawn at a share of the window's pixels each way (`world_scale`,
`Draw::WorldScale`) into a texture of its own and stretched over the window; the palette and the panels are drawn
after it, at every pixel. The window starts at 1.5 pixels a point on a screen of two (0.75), every pixel on a
screen of one (`keys::starting_world_scale`); `R` steps 1, 0.75, 0.5; `world {"world_scale": …}`; `--world-scale`
with `--picture`, which `P`'s command carries. The bench draws at 1, so no approved picture changed.

The world is drawn **and judged** at its own pixels: the screen gives the frame a camera of the fewer pixels
(`Camera::scaled`), so the size steps, the grass's least tuft and the passes all count the pixels the world has.
Judged at the window's pixels it drew as many tufts and leafy trees into fewer pixels: at 0.75 the walk went from
19.1 to only 16.2 ms. Judged at its own, the same walk (release, 3456x1960, the CLI's median of 15):

| world scale | frame | ground | plants | trees | passes |
|---|---|---|---|---|---|
| 1 | 19.3 ms | 5.3 | 4.3 | 4.8 | 1.8 |
| 0.75 | 13.6 ms | 3.2 | 2.4 | 2.9 | 0.2 |
| 0.5 | 9.6 ms | 1.5 | 1.9 | 1.6 | 0.2 |

At 0.75 a 1:1 crop of the wood and the near grass is hard to tell from every pixel's.

### Decisions that look wrong and are right

- **The palette is drawn over the finished frame now, not in it**: it was the last of the frame's runs, and drawn
  into the world's fewer pixels it would have been stretched blurred. Every frame has `Draw::Over` before the
  palette's strip.
- **The pointer is not scaled**: the screen keeps its camera at the window's pixels for what is under the pointer
  and gives the scaled one only to what is drawn.

## What is not seen is not drawn (2026-12-16)

Pascal: "do we draw the wood stems and the shadow of the trees on the ground if we cant see it", "i would still
love to not render them", "same as the floor ... why render that if we dont see it". Two things, both measured
on the 70x70 map at 3456x1960, world scale 0.75 (the CLI's median of 15):

- **The trees come before the ground** (`draw_list`): solid, they leave in the depth what they hide, and the GPU
  never shades the ground behind them. Over a wood (127 m, tilt 70) the ground went from 3.5 to 1.3 ms: the
  wood's floor of moss under the crowns was being painted and then covered. The shadows stay after the ground.
- **A tree that nearer crowns hide is left out** (`hidden.rs`, on the CPU, pure): a grid of 512 cells across the
  view, each holding how deep what covers all of it reaches. The trees are judged nearest first; a tree whose
  box is covered is left out, one whose crown's box is covered is drawn as its trunk alone (it may show under
  the front row's crowns, between their trunks), and one drawn covers the cells wholly inside its outline at
  `SOLID_CROWN` (85%) of it, as deep as its far side. By a sun a hidden tree still casts its shadow.

| view | near trees | trees | frame |
|---|---|---|---|
| over the wood, before | 4,815 | 6.6 ms | 14.8 ms |
| over the wood, hidden left out | 2,640 | 4.3 ms | 12.6 ms |
| walk, before | 3,384 | 3.6 ms | 14.4 ms |
| walk, hidden left out | 2,415 | 2.5 ms | 13.3 ms |

The picture of the walk was the same to the pixel, and over the wood 12 pixels of 6.8 million differed: what is
left out was behind what is drawn. The stats panel counts the hidden trees.

### Decisions that look wrong and are right

- **The rule is on the CPU, not the GPU's hi-Z**: the frame already lists every tree it draws, nearest first by
  depth, with its size; a grid of 512 cells costs well under a millisecond and keeps the decision testable without
  a device.
- **A crown's box hidden is not the tree hidden**: testing the whole tree hid none from a walk, since under the
  front row's crowns the floor and the trunks really show (each tree's box was half covered). The trunk is a
  dozen triangles where the tree seen near is hundreds.
- **A crown covers its outline, not a cube in its middle**: a cube of half its radius left gaps between the front
  crowns that no tree behind was ever wholly behind (none hidden from the walk, 660 over the wood); the outline at
  85% hid 970 and 2,175.
- **Only a tree drawn seen near is tested, and only a crown two cells across covers** (2026-12-17): the test
  took the frame's list from 1.1 to 2.65 ms on the walk, most of it spent on far crowns, which are two triangles,
  cheaper than the test. A box's corners are its middle plus a step along each axis, not eight projections,
  and what is hidden is a flat list, not a hash map. The list went to 2.16 ms, with the same trees hidden and the
  pictures the same to the pixel.
- **Vsync can be turned off** (`U`, `world {"vsync": false}`), and off the window draws one frame after the
  last however still it stands, so the panel's frames a second are what a frame costs and not the screen's
  120 (Pascal: "we see locked to 8ms 120fps now can we see the actual non vsync fps?"). Headless refuses it:
  there is no screen to wait for.
- **The pass times in the stats panel are what each adds to the frame** (`pass_timer::frame_times`): timed from
  start to end, each pass after the trees held the wait for them and read nearly the whole frame (Pascal:
  "occlusion is high now", 8.5 ms where turning the occlusion off saved 1.3).

## The stats panel: what a frame costs, in the window (2026-12-16)

Pascal asked for "a more detailed debug stat" before choosing what to make faster. `I` shows a panel in the map
area's top right corner, under the day's panel (`stats.rs`, `stats_svg.rs`); the `stats` tool says the same
(`{"panel": true}` shows it, `{"parts": true}` measures the parts first; `says` is the panel's lines):

- the frames a second, the mean and the worst frame of the last half second (the title's counter);
- the processor's time for a frame: making the draw list (`list`) and recording and submitting it (`record`);
- the GPU's time for the frame and for each pass, from its timestamps, read **live** while the panel is shown
  (`PassTimer::new_live`): a frame's timestamps are copied and read when the GPU has them, a frame or two later,
  and the frames between are not read, so nothing waits for the GPU. The frame's time is from the first pass's
  start to the last one's end;
- the tufts, the trees in each form with their triangles and shadows, and the GPU memory held, the two largest;
- with shift-`I`, what each part costs: the profile's way, the window's own draw list drawn 15 times without each
  part at the window's size (about a second and a half), and "the rest", what no part holds (the sky, the panels,
  a frame's own cost).

The panel is a picture like the other panels, drawn again only when its lines change, twice a second.

### Decisions that look wrong and are right

- **The passes' times add up to more than the frame.** On this Mac the GPU overlaps passes (the plants' pass
  starts while the frame's is still running), so a pass's time holds some of its neighbour's; the frame's time is
  its own span. The surer number for "what to make faster" is a part's cost (shift-`I`).
- **A pass the GPU drew into the window's own picture reads 0 and is left out** (`over the frame`): Metal does
  not time it.
- **The renderer's image slots are a `match`, not a list** (`slot_index`): the list once missed the stats panel's
  slot, and the window panicked when it was shown; a match refuses a new slot until it has a place.

## Measured (release, this Mac, 14 cores, 13 draw threads unless said)

**The land of a chunk is made on the thread that draws it (2026-12-17).** A chunk needs its picture and its land
(`Land::of`: the ground, the plants' and the water's fields, the moss round it). The picture was drawn on 13
threads and the land made by the one thread the chunks are handed to, one chunk after the other: at 70x70 the
land was 2.33 s of the 2.34 s that 270 chunks took, and 349 of the 352 ms of an edit that changed 32
(Pascal: "i cant think that actualy rendering the trees or field would make it that much shower"; it was not
the drawing, it was this). `draw_chunks` now takes what else to make of a piece on the worker (`also`), and
`--timings` says the land's thread time beside the drawing's. Every chunk is the same (`--patched`: 0 pixels).

| 70x70 | before | after |
|---|---|---|
| first load, 270 chunks read and drawn | 2434 ms | 386 ms |
| an edit that changes 32 chunks | 360 ms | 57 ms |
| an edit that changes 4 chunks | 50 ms | 18 ms |
| first load in the window, layout + pieces + chunks + upload | 4.5 s | 2.45 s |
| a painted tile in the window, from the edit to the screen | | 1.62 to 1.69 s, all but 25 ms of it the generator (1.12 s since the generator keeps its solves, 0.67 s since its steps stopped doing things many times over, 0.44 to 0.49 s since a piece is taken after any edit: tiles README; a drawn path 0.10 s) |

The land is now the most a chunk costs: 11 ms of thread time a chunk (3.0 s for 270), the drawing 6 ms.

30x26 start (780 tiles): a page of 56 pieces. 44x36: 108 pieces. From an edit to the changed chunks being
in the window, split (`--patched --timings`, which does what the window's thread does without the event loop):

| | 30x26 | 44x36 |
|---|---|---|
| first load: layout, pieces, read and draw (wall), upload | 0.11, 0.31, 0.13, 0.01 s = 0.57 s | 0.26, 0.65, 0.23, 0.02 s = 1.17 s |
| first load, 1 thread | 0.12, 0.32, 1.29, 0.01 = 1.7 s | 0.26, 0.68, 2.42, 0.03 = 3.4 s |
| first load, 4 threads | 0.12, 0.31, 0.32, 0.01 = 0.75 s | 0.26, 0.69, 0.61, 0.02 = 1.6 s |
| a tile inside the map | 6 of 56: 0.11, 0.31, 0.03, 0.002 = 0.45 s | 5 of 108: 0.28, 0.65, 0.04, 0.001 = 0.97 s |
| a tile added at the north edge | 1: 0.11, 0.30, 0.007, 0.0004 = 0.42 s | 3: 0.27, 0.64, 0.03, 0.001 = 0.95 s |
| a tile added at the west edge | 2: 0.11, 0.32, 0.03, 0.001 = 0.46 s | 4: 0.26, 0.68, 0.02, 0.001 = 0.96 s |
| the largest change seen (a tile at row 18, column 22) | | 38: 0.23, 0.66, 0.12, 0.008 = 1.0 s |
| a tile inside, 1 thread / 4 threads | 0.19 s / 0.07 s drawing | 0.16 s / 0.06 s drawing |

`--timings` also names every step of the layout and of the cutting with its time (two lines, `layout steps:` and
`pieces steps:`, from the generator's `Layout::timed` and `Layout::pieces_timed`); how those steps grow with the
map, up to a hundred thousand tiles, is in `crates/tiles/README.md`, "How long it takes as the map grows".

Before the pieces the same edits took 0.62 to 0.69 s on 30x26 and 1.15 to 1.27 s on 44x36, the first
load 1.42 s and 2.9 s; the settling after a pause took another 1 to 4 s. What is left is the
generator's: layout and cutting are 0.42 s of 0.45 on 30x26 and 0.92 s of 0.97 on 44x36. Reading a piece
is 1 ms and drawing one 26 ms on one thread on average.

Fingerprints: one tile changes 6 of 56 pieces inside, 1 at the north edge, 2 at the west edge on 30x26
and 5, 3 and 4 of 108 on 44x36; a tile that reaches farther (row 18, column 22) changed 38. `--patched`
then compares every chunk with its piece drawn again: 0 of 255 in 0 pixels, every time.

### With the ground (release, 2026-12-10)

| | before (`d97bcb6`) | with heights |
|---|---|---|
| mesh upload, 30x26 (56 chunks) | none | 6.5 ms of the 19.6 ms upload; 23.5 MB held |
| mesh upload, 44x36 (108 chunks) | none | 11.5 ms of the 39.9 ms upload; 43.7 MB held |
| one edit's meshes (4 chunks) | none | 0.4 ms |
| frame, 1440x900, tilt 0, drawn and read back / again | 19.6 / 1.9 ms | 22.2 / 3.4 ms |
| frame, 1440x900, tilt 70 | 23.0 / 3.0 ms | 25.6 / 3.1 ms |
| frame, 2880x1800 (scale 2), tilt 0 | 27.9 / 5.0 ms | 32.6 / 5.5 ms |
| frame, 2880x1800 (scale 2), tilt 70 | 65.4 / 5.9 ms | 51.1 / 5.4 ms |
| a tile inside the map, edit to screen (4 of 56 chunks drawn) | layout 0.114, pieces 0.320, read and draw 0.042, upload 0.0012 = 0.48 s | 0.109, 0.308, 0.041, 0.0016 = 0.46 s |

"Drawn and read back" is the whole of one frame including the copy to the CPU; the second figure is the same
frame again, which is the cost of a frame in the window without the copy of the first (the first
includes shader compilation and the first look at the pictures). Whole-resolution meshes cost about 0.4 MB a
chunk (129x129 vertices) and were held next to the 1 MB of each chunk's 512x512 picture of that time; the
frame costs at most 1.5 ms more than flat in these measurements. The edit is unchanged: it is the generator's.

### Drawn by size on the screen (2026-12-11)

Pascal's rule: what you cannot see at a distance is not drawn, a large thing is seen from further than a small
one, and the same holds for detail. It is one mechanism for every kind of thing that will stand on the map
(other trees, a bike, a seal, a lighthouse), not something of the trees: `by_size.rs`, pure; what a kind
brings is in a file like `tree_forms.rs`. **The trees are
its first kind and look as they did**; nothing of the asset changed.

A thing has a real size in metres; the screen has so many pixels to the metre where it stands (what the scale
in the corner reads at the point looked at); their product is its size on the screen. Three numbers of pixels
(`by_size::Steps`) decide the rest, the same for every kind:

| step | usual | what it decides | for a tree |
|---|---|---|---|
| `thing` | 1 | a thing is drawn from this many pixels across | the crown's width: crown, the line round it and the shadow |
| `line` | 0.25 | a thin part that stands apart, from this many pixels wide | the trunk |
| `curve` | 0.25 | a simpler form while its outline is no further than this from the full one's | a crown is seen near from 21 pixels across (where a ball of 12 sides would show its corners); smaller it is a quad of 2 triangles |
| `plant` | 24 | a small plant is one triangle under this many pixels tall (a quality's step, below) | |
| `leaves` | 128 | a tree seen near has fewer, larger leaves under this many pixels across its crown (a quality's step) | the near form's rosettes, 8 a clump instead of 30 |
| `detail_from` | 1.25 | a shader's detail under this many pixels across is not drawn: its average is | (the water: below) |
| `detail_full` | 3.33 | a shader's detail is drawn in full from this many pixels across | |

- **Largest first is what makes it free.** A chunk's trees are in their buffer with the widest crowns first
  (`Stand::of`), so "every tree at least this large" is the first so many, found by halving a sorted list
  (`Sizes::at_least`), and a form's trees are a run of instances. Nothing is copied or drawn twice for a form:
  a form is a shared shape and a range. A new kind brings its sizes and its forms and gets the same counting.
- **The scale is the chunk's, where it is nearest**, less the height of the tallest thing: no tree of the chunk
  is larger on the screen than that, so the count never leaves out one that is large enough. A chunk whose
  scale is not known is drawn in full.
- **A far crown is worked out in its pixels, not made of triangles** (2026-12-16): until then it was a ball of 12
  or 8 sides, a little larger than the sphere so its outline had the circle's area (inscribed, a wood of them was
  a tenth thinner, which cost a look at the numbers to see). The quad's ellipsoid has the true outline.
- **The line round a crown is drawn with every crown, however thin** (`tree_forms::Drawn`). It looks like the first
  thing to drop, and it is not: a quarter of a metre round a crown of three is a sixth of what the crown
  covers at every distance, so a wood without it is a lighter wood. Dropped under a quarter of a pixel, the
  whole 70x70 map was 43.6 dB from the full picture; with it, 46.4.
- **Seen and set three ways**: `L` in the window goes between the rule and everything in full; `--by-size
  on|off|thing,line,curve` (or five numbers, with the shaders' two) with `--picture`; `world {"sizes": {...}}`, and `view` answers with `drawn.trees`
  (standing, full, middle, simple, trunks, shadows, triangles).

### Quality

Two of the steps are a person's to pick, by name (`by_size::Quality`): `plant` and `leaves`, the two far
forms that cost less and look the same only at a size the eye can argue about. The others are where a thing
stops being seen at all, and are the same in every quality. Decided by Pascal on 2026-12-13: a setting with
names, low as the app starts.

| quality | `plant` | `leaves` | |
|---|---|---|---|
| low | 24 | 128 | as the app starts |
| medium | 12 | 64 | |
| high | 0 | 0 | every tuft its full strip, every tree every leaf |

- **Set three ways**: `Q` in the window steps low, medium, high; `--quality` with `--picture`; `world
  {"quality": "high"}`, whose answer says which quality the steps are (`null` when set by hand with
  `sizes`, which go on top of a quality given with them). A snapshot's command says the quality by name.
- **The bench draws at high** unless a scenario says `quality:`. Its pictures are so small that at low every
  tree in them has the far form's leaves, and a look is judged in full. `a-wood-and-a-meadow-at-low-quality`
  is the one picture of the far forms.
- **Fewer leaves save little.** The far tree keeps the near form with 8 rosettes a clump, each larger by the
  root of 30 over 8 so the clump stays covered. On the wooded view `700,-150,150` at 2880x1800 the trees
  cost 2.5 ms with every leaf, 2.2 at 128 (711 of 1182 trees), 1.9 at 256 (all of them, where a near
  tree's leaves are plainly larger blobs). The rest is pixels: the same trees cost 1.3 ms at 1440x900 and
  2.2 at twice that, since the rosettes overlap and a crown's pixels are painted several times, as many
  with fewer, larger rosettes. The ball instead of the near form costs 0.6 ms, and the eye takes it for
  another tree.

Measured at 70x70 (26 330 trees), 1440x900, against everything in full:

| view | scale reads | full / middle / simple | triangles | in full | frame, median | in full | picture |
|---|---|---|---|---|---|---|---|
| whole map | 200 m | 0 / 0 / 26 112 | 5.6 M | 24.7 M | 11.3 ms | 12.6 ms | 45.9 dB |
| 2000 m across, tilt 65 | 100 m | 0 / 76 / 22 776 | 5.0 M | | 11.4 ms | 12.2 ms | 45.6 dB |
| 600 m across | 50 m | 54 / 618 / 575 | 0.42 M | | 8.3 ms | 7.7 ms | 48.4 dB |
| 150 m across | 10 m | 19 / 0 / 0 | 0.02 M | | 7.2 ms | 7.8 ms | 90 dB |

Two runs of one picture are 85 to 87 dB apart, so 90 is the same picture. **The frame is a tenth shorter with
the whole map in view and no more: the trees were not what a frame costs at this size.** What the rule buys
is the triangles (a quarter of what they were) for the maps that are to come, and the mechanism.

Known and left: the picture is 46 dB from the full one with the whole map in view, which I could not see in
enlarged crops side by side and Pascal, in the window the same day, found to look the same; most of it is the 8-sided ball at 3 pixels (its lit
patch and underside are cut from fewer normals), since `curve` at 0.1 gives 46.8. A form changes at 9 and 21
pixels with no blend between the two; under a quarter of a pixel of difference that should not show, and it
is not looked at in motion. Shadows are still a mesh of 48 triangles a tree at every size. The steps are
numbers in the program, set while it runs through the tool, not a file that is read again.

#### A shader's detail goes by the same rule (2026-12-11)

A ripple, a hole in the foam's lace, later a blade of grass: a detail has a size in metres, the pixel has
one where it is drawn, and one function says how much of the detail to draw (`detail_seen` in `shader.wgsl`,
one line over two numbers of the view's uniform, which `Steps::detail_words` makes and tests). In full
from `detail_full` pixels across, none under `detail_from`, and between the two it goes over into its
**average**, so that what is too small to see is the tone it has from afar and not a shimmer. At none the
detail is not made (the marks' two lattices of nine cells, the lace's noise).

The water had this already, written three times with numbers of its own (the marks went from a pixel of
0.3 to 0.8 of their cell, the foam's lace and the wash on the beach from 0.4 to 1.2 m). Those are now
sizes, and the steps are the marks' old ones said in pixels:

| detail of the water | its size | where |
|---|---|---|
| the wind's ripples, the gusts, a current's marks | the spacing of the marks (their cell) | `marks` |
| the lace of the foam behind a crest | 0.64 of the lace's lattice (`foam_lace_size` in `water.look`, 2.2 m: 1.4 m) | `LACE_HOLE`, by eye |
| the wash of the last wave on the beach | 1.4 m | `SWASH_HOLE`, by eye |

- **Every case of the steps is settled in Rust, not in the shader.** No steps (everything in full), two
  equal steps (a hard one) and a step of nothing are numbers the one line can take (a pixel that is never
  reached, two edges a ten-thousandth apart); the first version had the cases as branches in WGSL and the
  same arithmetic written again in Rust to be tested, which tests a copy.
- **The two by-eye sizes are what keeps the look**: a hole of value noise is not its lattice, and with the
  wash's own lattice (1.8 m) as its size the wash on the beach went smooth in five approved pictures.
- **Seen and set the same three ways** as the other steps: `L`, `--by-size` (five numbers), `world
  {"sizes": {"detail_from", "detail_full"}}`; `view` answers `drawn.detail` (the size in metres drawn in
  full, and under which nothing is, at the point looked at) and the debug view `detail` shows it over the
  whole picture.

Measured (1440x900): six views (the whole 70x70 and 30x26 maps, 2000 m at tilt 65, and the river mouth of
30x26 from 120 m, 400 m and 900 m at tilt 65) are 72 to 88 dB from what they were before the rule and one
is the same to the bit (two runs of one picture are 85 to 87 dB apart; the 72 is the lace, whose steps
moved from 0.40 and 1.20 m to 0.42 and 1.13), and the 25 approved pictures of the bench pass unchanged. **A
frame is not shorter** (10.4 to 11.2 ms where it was 11.0 with the whole 70x70 map in view, which is what
two runs differ by): the water faded its details before, and not making them where none is drawn is
within the noise. With every detail drawn (`--by-size 1,0.25,0.25,0,0`) the far sea is speckled and the
picture is 53 dB from the rule's.

Known and left: the footprint is the larger of the two ways a pixel goes over the ground, so at a low
tilt a detail goes over into its average when it is too small the long way, though across it is still
several pixels (the safe side: no shimmer, a little less detail); the lit ground has no shader of its own
yet, so the water is the only one that asks. Pascal in the window saw no difference between the rule
and everything in full, and measured there is next to none on the 30x26 map (about 1000 of 1.3 million
pixels, the wash along the beach; the water flickers as much with the rule as without): the water's marks
soften their own edges by the pixel, so for the water this is a tidy-up. **The steps' numbers are an open
question** (Pascal: "these look like arbitrary numbers"): only 1 pixel for a thing has a reason, 1.25 is
under the 2 pixels to the repeat a pattern needs to be shown at all, and what is proposed in their place
is in `docs/work-queue.md`.

### With the trees (release, 2026-12-10)

3 120 trees on 30x26 (56 chunks), 5 892 on 44x36 (108). 892 triangles a tree (crown 440 twice, trunk 12) and 48 of
shadow; 2.8 million triangles for every tree of 30x26, which only the whole-map view draws.

| | before (`6b62f1e`, crowns in the pictures) | with trees |
|---|---|---|
| trees made and uploaded, first load, 30x26 / 44x36 | none | 9.3 ms / 18.8 ms |
| memory held | none | 10.9 MB / 20.6 MB (shadows are 10.8 of the 10.9) |
| one edit's trees (4 chunks) | none | 0.7 ms |
| frame 1440x900, whole map, tilt 50 (first / again) | 21.6 / 5.6 ms | 27.2 / 8.1 ms |
| frame 1440x900, tilt 0 | 24.1 / 6.3 ms | 27.3 / 8.8 ms |
| frame 1440x900, tilt 68, 140 m across at the wood | 20.9 / 2.9 ms | 23.8 / 3.8 ms |
| frame 2880x1800, whole map, tilt 50 | 28.9 / 7.9 ms | 32.0 / 10.7 ms |
| frame 2880x1800, tilt 0 | 32.5 / 7.1 ms | 37.0 / 11.4 ms |
| frame 2880x1800, tilt 68 at the wood | 33.8 / 3.8 ms | 35.9 / 5.5 ms |
| a tile inside the map, edit to screen | 0.114 + 0.294 + 0.040 + 0.0014 = 0.45 s | 0.113 + 0.295 + 0.040 + 0.0021 + 0.0007 = 0.45 s |

The worst frame is the whole map, where every chunk's trees are in sight; a view that fills the screen with
a few chunks draws a few chunks' trees. A level of detail by distance (a smaller ball for far chunks) was not
needed at these figures and is not built; 44x36 is twice the trees and not measured by frame.

`--seams` at 30x26, 1440x900, the frame of chunks against the whole drawing with the crowns taken out
(largest difference of any channel, over the frame, then within 2 px of a chunk border), now, and with the
generator of `6b62f1e` (crowns in both):

| view | now | `6b62f1e` |
|---|---|---|
| the whole map | 73, 63 | 188, 151 |
| 1500 m across | 72, 59 | 185, 159 |
| 700 m across | 82, 40 | 192, 41 |
| 300 m across | 93, 24 | 93, 24 |
| 40 m across at a chunk corner | 11, 1 | 11, 2 |

**The table of `--seams` just below this one is older than the ground that rises**: at `6b62f1e`, built and run
today, the same commands read what is in the right column, not the 5 of 255 below. The residual at the whole-map
views is not the trees (it is there with none, `--blank sea` reads 17 of 255 in both builds at the same pixel,
and the 300 m view has the same figures in both) and is probably the ground's edge, which is now sampled by
the depth buffer's 4 samples, against the whole drawing's anti-aliasing; I did not chase it. What `--seams` is
good for now is the interior: chunk borders and gutters (the 300 m and 40 m views).

`--seams`, the frame drawn from chunks against the frame of the whole drawing in one piece, largest
difference of any channel over the whole frame and within 2 px of a chunk border (30x26, 1440x900):

| view | whole frame | at the borders |
|---|---|---|
| the whole map | 5 of 255, 1 pixel over 4 | 2 |
| 1500 m across | 2 | 2 |
| 700 m across, ~1.4 px/m | 4 | 3 |
| 300 m across | 12 (225 pixels over 4) | 4 |
| 40 m across at a chunk corner (`256,-256,40`) | 11 (233 over 4) | 2 |
| 12 m across at a chunk corner (`256,-256,12`) | 11 (591 over 4) | 2 |

The detail, per chunk, against the whole drawing at the same scale (top view, 1024 px, `--seams --tilt 0
--view 250,-100,152.5`): at most 23 to 35 of 255 and 488 to 1 566 pixels of 1.18 million by more than 4,
within 12 px of a picture's edge at most 13 apart from one chunk (99). The chunks' own pixels against the
whole drawing: at most 27 of 255, with 5 290 of 9.95 million on-page pixels over 4 (182 within 4 px of a chunk
border, 5 108 further in: noise, not a seam, since the border is 3 percent of the area and holds 3 percent
of the differences). Those are the rasteriser anti-aliasing cut shapes and a whole path differently; the
whole drawing has nothing beyond its page, so pixels off it are left out.

Top view against the app before the camera (`--tilt 0` against the previous commit, same size and metres
across, no spots): the whole map 1440x900: at most 1 of 255, 42 302 of 1.3 million pixels differ by 1 (rounding
of the mip filter), none by more than 1; a close view (152.5 m across) 1440x900: 2 191 pixels differ (0.17
percent), 595 by more than 4, at most 62 (the old close picture drew each piece at the exact scale, the
detail is a 1024 px chunk filtered down, so the thin strokes and labels move by a fraction of a pixel); at
2880x1800, 305 m across: 4 757 pixels (0.09 percent), 1 012 by more than 4, at most 83.

Frame time with `--picture --timings`, debug build with optimised dependencies, offscreen, drawn and read
back (the second is the same frame again, now the median of 30, after the pipelines are made, which is what each frame of the window
costs; the first is dominated by the setup):

| tilt | size | first frame | same frame again |
|---|---|---|---|
| 50, whole map | 1440x900 | 15 ms | 2.2 ms |
| 60, 70 m close, detail rested | 1440x900 | 27 ms | 1.9 ms |
| 50, whole map | 2880x1800 | 18 ms | 4.6 ms |
| 60, 70 m close, detail rested | 2880x1800 | 36 ms | 4.1 ms |

Detail, a 70 m close view at tilt 60: 1440x900 4 chunks (2 at 2048, 2 at 4096) in 2.9 s wall on 13 threads (6.8
s of thread time), 240 MB held; 2880x1800 4 chunks at 4096 in 2.9 s (10.8 s of thread time, so the four
chunks are four cores of thirteen), 385 MB held of the 1 GiB. A one-tile start: 2 at 1024 and 2 at 2048 in 0.12
s, 60 MB. These are debug builds of this crate (the workspace optimises the dependencies, not the crate), so
resvg is optimised and the crate's own loops are not; the picture is drawn on a core a chunk, and a chunk of
4096 is 0.5 s of one thread when nothing else is going on in the window.

- One edit including the share code: under 1 ms.

### What the app holds in memory (2026-12-11)

**Since the same day a chunk holds a picture by its distance** (`chunks.rs`, `detail.rs`): 128 px for every
chunk and a sharper one where the camera needs it, where every chunk held 512 px. Seed 1 at 70x70, a picture
of 1440 by 900, before and after:

| | before | after |
|---|---|---|
| the whole map in view: the system has | 2850 MB | 1774 MB |
| of it graphics | 1324 | 736 |
| of it the program's own | 786 | 301 |
| the chunks' pictures, counted | 426 | 26 |
| the water's fields and pictures, counted | 115 | 44 |
| drawing the 270 chunks, thread time | 8.4 s | 1.4 s |
| 600 m across, tilted: the system has | 2259 MB | 1273 MB (48 sharper pictures, 36 MB, in 78 ms) |
| 150 m across, tilted: the system has | 2526 MB | 1476 MB (the same 8 sharper pictures in both) |

The frames are the same: to the bit at 150 m across and wherever the old picture was drawn at its own
scale, and 49 to 53 dB (a level of 255 in places) where the whole map is in view, where a picture drawn at
1 px/m stands in for one drawn at 4 and made smaller. The wall time of a first load is as it was (1.8 s):
the pictures are no longer what it waits for, and what it is was not looked for. The measurements below
this paragraph are of before.

Known and left: a chunk the camera comes to for the first time is at 1 px/m until its picture arrives (some
6 ms of a thread for one of 512, 78 ms for the 48 of a view), and so is a chunk an edit changed; not seen in
the window yet, which is Pascal's to judge. The sharper pictures a camera has passed stay held up to the
budget (1 GiB), by design. The sizes are not yet powers of two with their gutters (below).

`--timings` says it, for a picture and for the window: `memory held, MB:` names every holder the app made
itself and knows the size of, the largest first (`held.rs`, `Renderer::held`, `Pipeline::held`), and beside
it what the system has for the program, with its largest kinds (the `footprint` tool of a Mac; nothing where
there is none). What the two differ by is what the system charges over what was asked for (see below), the
driver's own, and what a load passed through. A picture
says the system's after thirty frames, when the uploads are over; the window says it after every refresh,
from a thread, so that the window does not wait for the tool.

Seed 1, a picture of 800 by 600:

| | one tile | 30x26 | 70x70 | the window at 70x70 |
|---|---|---|---|---|
| chunks | 1 | 56 | 270 | 270 |
| the chunks' pictures (five levels) | 6 | 88 | 426 | 426 |
| the water's fields and pictures | | 29 | 115 | 115 |
| the meshes | 2 | 24 | 114 | 114 |
| the trees | | 11 | 92 | 92 |
| the frame's samples and the passes' pictures | 21 | 21 | 21 | 195 |
| **the renderer holds, in all** | 55 | 174 | 773 | 948 |
| the system: graphics | 384 | 547 | 1287 | 1453 |
| the system: owned, not mapped, not graphics | 3 | 108 | 409 | 1357 |
| the generator's pieces, and kept for the next layout | 0 | 33 | 160 | 130 |
| the pictures a picture keeps to compare | 5 | 66 | 320 | |
| the system: the program's own (malloc) | 40 | 225 | 770 | 620 |
| **the system has, in all** | 448 | 900 | 2494 | 3532 |

(One tile also has 25 MB of sharper pictures. The window was read once, after its first refresh and before
the sharper pictures near the camera, which may take a gigabyte more: `detail::BUDGET_BYTES`.)

What it says:

- **A chunk costs 6 MB, a third of a megabyte a tile.** From 56 to 270 chunks the system's graphics grow 3.5 MB a
  chunk, where the renderer counts 2.8 (1.6 of it the chunk's picture); what is owned and not mapped grows
  1.4 MB a chunk and the program's own 2.5 (1.2 of it the pictures a picture keeps to compare, which the
  window does not keep). A map of a hundred thousand tiles (4736 chunks) would want 28 GB: every chunk is held
  whatever the camera sees.
- **The system charges a texture for more than its pixels when its side is not a power of two.** Measured
  with 100 to 400 textures of one size on a device with nothing else made, in MB each:

  | five levels of four bytes a pixel | 512 | 513, 544, 576 | 592 to 640 | 768 | 1024 | 1056 |
  |---|---|---|---|---|---|---|
  | counted | 1.33 | 1.34 to 1.69 | 1.78 to 2.08 | 3.0 | 5.3 | 5.7 |
  | the system has | 1.36 | 2.0 | 2.26 | 3.1 | 5.4 | 6.7 |

  One level of eight bytes a pixel: 128 costs 0.14, 130 to 160 cost 0.25, 192 costs 0.30. So a chunk's picture
  (544: 512 and a gutter of 16 on each side) costs 2.0 MB where 1.5 is counted, half as much again as one of
  512 would; a sharper picture with its gutter likewise (1056 costs a quarter more than 1024); the water's
  field (161) costs 0.25 to 0.30 where 0.2 is counted. Leaving one kind out of a load at 70x70 says the same:
  the graphics fall by 550 MB without the chunks' pictures (426 counted), by 192 without the water (115
  counted), by 117 without the meshes (114) and by 87 without the trees (92). A buffer costs what it holds; a
  texture that is not a power of two does not.
- **258 MB of graphics is the driver's own, whatever the map.** 129 MB is there after the first submit on a
  device with nothing made, and 129 more after the first render pass, with nothing drawn in it. With those,
  the textures as the system charges them and the frame, 1246 of the 1287 MB of graphics at 70x70 is
  accounted for.
- **The frame costs about 100 bytes a pixel** (the first frame with nothing drawn adds 210, 255 and 399 MB at
  400x300, 800x600 and 1600x1200), where its samples and the passes' pictures count 44 and a picture's own
  target and what it is read back into 8 more. The rest was not looked for: it is 24 MB at 800x600.
- **What is "owned, not mapped" is the copies the uploads pass through, and the system takes it back.** While
  a load is written they are mapped (459 MB of `IOAccelerator (graphics)` after a picture's first frame);
  when the app is done with them the driver keeps them (408 MB "owned, not mapped" thirty frames on). In the
  window at 70x70 it was 1328 MB after 8 s, 1014 with 318 marked as the system's to take after 18 s, and all
  1426 marked so after 53 s, when the footprint had gone from 3.5 to 2.4 GB. So it is the most a load has,
  not what the app holds. Submitting after every chunk, or waiting for the GPU after every chunk, leaves it
  the same. While living water is in sight the window adds about three such pieces of 128 kB a frame;
  writing the frame's own vertices only when they changed did not change that, so it was not kept.

Open: in two of three runs the window's process went to 100 % of a core some ten seconds after opening and
its numbers stopped moving; the runs were on a screen nobody could see, so whether that is a window that is
not shown being drawn without waiting for the display was not checked.

## Grass and flowers (2026-12-11)

**The plants stop by the eye's height over the ground, and thin out before they do (2026-12-20).** Pascal's rule: full
detail under about 250 m, the grass a ground texture from 250 to 500 m, past 500 m only the generator's picture.
`plants::NONE_FROM_METRES` (500, the one number to tune; he said it may be low) is where none are drawn, and from half of it
the share of each block's tufts falls with a smoothstep (`plants::share_at_height`, pure and tested), so the cloud thins and
has no edge. The height is the eye's over the ground at the point looked at (`Screen::eye_above_ground`),
a walking eye's 1.9 m is always full. At share 0 `draw_list` asks no
`Draw::Plants` at all, so no chunk's plants are asked of the GPU. Before this the cut was per chunk, by `plants::asked` (a chunk whose
tallest plant is under `Steps::thing` pixels at its nearest corner asks none), which is still there and is the cut by size
at a given height. The tone beyond the cut is the chunk picture's own, which the plants' shader mixes to as a tuft gets
small (`afar = drawing`, `detail_seen`), so there is no new pass for it; looked at on Texel at 560 and 700 m across tilt 50 (eye 349 and
436 m) there is no step in the tone.

**A hay meadow is cut: stubble, windrows and round bales (2026-12-24),** as "Hay meadow, cut" of
`docs/sketches/field-kinds-v2.png` has it (it stood 0.6 m high and the drawing's yellow-green before). The ground
is painted olive with a fine grain, and straw-gold windrows about a metre wide run east and west,
`HAY_WINDROW_SPACING` (3.2 m, the tiles') apart, each waving by its own phase. **Where a windrow is, is one function
of world metres** (`hay_windrow` in `shader.wgsl`) that the ground and the plants both ask, so rows run on across
chunks: the plants lay straw along the row and stand sparse stubble and little clumps between (`Form::Hay`). The
mesh says which ground is hay (`Ground::hay`, the vertex's `field`), not the drawing's colour, which is close to
sand's and crop's. The tiles lay a bale by a row about every 500 m² (`crates/tiles/src/hay.rs`). A crop field's
margin was the hay's row and is now its own (`plants::crop_margin`), unchanged. Measured: stubble 172 166 89 (sketch
173 167 89), straw 201 176 97 (204 179 96). Missing: the bales are the straw bale's model, browner than the sketch's
gold, and a windrow runs east and west whatever way its field lies.
A row thinner than a pixel is the share of the pixel it covers, and the rows run into the field's mean only when the
space between two is lost (`HAY_ROWS_SEEN`); told by the row's own width they stopped at a line across the field.
No contour or height of the drawing is on it (`hay-on-a-hill-tiles`); only in the last metre of the field does the
drawing's dark line stay, as the field's side.

**The crop as the sketches have it (2026-12-24).** A crop's samples are marked in the ground's mesh
(`Ground::with_crop`, in the beds' number) and painted by the shader and not the drawing: gold where the wheat stands,
paler when cut (`CROP_GROUND`, `STUBBLE_GROUND` in `shader.wgsl`, measured against "Crop field" in
`docs/sketches/field-kinds-v2.png`), so no stripes and no lines between tiles. Drill rows and streaks run along each
field's long way (`Grounds::crop_rows`, the way its sprayer passes); the stems stand in those rows, with single
poppies, and the margin and ditch bank are a grass verge. The generator's drawing keeps its brighter yellow (its
demo pictures are pinned byte for byte). Missing: the bales are the scan's cylinder, seen side-on they read as
blocks, and stubble has no windrow lines.

The grasslands have their grass: tufts that stand on the ground, with flowers among them, in a shader of
their own (`plants.rs` for the rule and the numbers, `plants.wgsl`, `plants_shader.rs` for the constants).
The idea is from a standalone preview Pascal made in another session (`foliage-preview`: grass made each
frame on the GPU, clumps, thinning by distance, flowers as a share of the blades); the code is this app's own.
It is built as **the mechanism for what grows on a kind of ground**, with grass as its first use, so that a
heath, a marsh and a bog can follow as rows.

- **A kind of ground is a row** (`plants::ROWS`): how tall what grows there stands and the share of its tufts
  that are flowers. Pasture 10 cm (its flowers are the shader's, below), a flower meadow 50 cm and 11.5 % (below), a cut hay field 7 cm of stubble, damp
  grassland 13 cm and 0.5 % between its rushes, a dike 20 cm and 1.5 %. The heights are the real ones (a grazed pasture is kept at
  a hand's width, hay stands knee to thigh high before it is cut); the shares of flowers are by eye. A kind
  with no row grows nothing here.
- **A bulb field is tulips in flower, in beds** (`Form::Tulip`, 2026-12-17; Pascal: "Tulip Fields are next"): 54 cm,
  clumps of a few flowers, each a stem with a broad leaf from its foot and an egg-shaped flower in its bed's colour.
  The beds' width and colours are the tiles' (`TileKind::beds`), as the drawing draws them, with a narrow
  line along each edge between two (`plants::BED_PATH`). What it took: one tulip on every tuft's
  place over the whole field was "packed to tight", single plants on soil were "just stalks with a flower", and
  what reads as his pictures of fields is close clumps with big leaves, dark green under them, deep colours, a
  shadow on the path.
- **The bulb field's colours are the sketch "Bollenland"'s** (2026-12-24, `docs/sketches/dutch-landscape-tiles.png`,
  measured): dusty pink, pale yellow and warm red heads (the lilac, which the sketch has not, as soft), olive
  leaves, and seen from above a bed is its heads broken by leaves (`BED_LEAVES_SHOW`, clumps of `BED_HEADS_ACROSS`),
  a third darker than the heads as the sketch's bands are. **The lines between beds are green, 0.7 m, as the
  sketch has them; they were a metre of bare soil, asked from photographs** ("mostly normaly dirt in between them
  there on brown soil"): `BED_LINE` in `water.wgsl` is the one place to turn back. The headland keeps the soil, paler,
  with furrows along the beds (`FURROW_APART`).
- **A bulb field is a farmed field: beds along its ditch, bare soil round them, grass on the bank** (2026-12-18;
  Pascal, of tulips standing in a ditch's reed, up a dike's slope, in slivers of a bed and in stripes that ran one
  way over every field: "a 2 meter dirt perimeter or something fading in to grass in to reeds not tulips in the
  reeds", "if it cant fit a whole row width then might be better not to do tulips", "farmers plant these efficently
  thats not diagonal", and his sketch: beds, a strip of soil, the bank's grass, the ditch). The tiles say what every
  sample of bulbs' ground is (`Grounds::beds`: in no field, a field's headland, or a planted bed, and which way across
  the field's beds lie; the rules are in the tiles' README), and `Land::of` hands it on as `ground::BulbGround`:
  the bank grows a pasture's short grass on a pasture's ground (so does the ground under the bank's reed and a
  metre round it): a bulb field lies among pasture most often, and a meadow's lighter ground and taller grass on the
  bank met the pasture beside it in a line along the tile's edge ("there is a strange edge there"), the headland grows nothing on bare soil, and a bed grows tulips.
  - *The ground* carries how far into a field it is as one number a vertex (`Ground::bulbs`: the mean over a sample
    and its eight neighbours of 0, a third, two thirds and 1 for other ground, bank, headland and bed), and the shader
    draws the grass over a sixth, the soil over a half and the beds over five sixths: each edge a straight line midway
    between two samples, a pixel soft. One number and three thresholds, where three shares would be three attributes;
    it holds because the parts lie in that order, bank outside headland outside beds. The soil's edge to the grass is
    frayed by a noise 0.7 m across and reaches 0.9 m under the bank's last grass, whose tufts thin out there: a clean
    line showed the grass's own flat ground past them as a rim, a metre wide at 0.4 m.
  - *The beds' way* is the field's, one of 1024 steps, in two free bytes of the vertex (`Ground::bed_direction`),
    carried two samples out of each field so every corner of a triangle a bed is painted on has it, and taken flat,
    not mixed between corners. Two fields with different ways closer than four metres would show the wrong way on the
    strip between them; a bank and two headlands lie between any two, 6 m at the least.
  - *The tulips* are told the way in the plant field's share of flowers, which a tulip has no use for (a whole number
    to 1023 is exact in a half float), read from the nearest sample, never mixed.
  - Both shaders ask `bed_across` in `shader.wgsl` with that way, and the tiles count beds the same way from the map's
    corner (`Grounds::bed_across`), so a tulip stands in the bed the ground paints and both stop where the tiles say
    the bed does.
  - The beds are straight. They bent in two slow waves for a day ("little less straight", said of stripes that ran one
    way over the map); a bed that bends does not lie along a straight ditch.
  - From as far as a bed is not seen the shader paints a planted field the mean of the beds' colours (`BED_MEAN`);
    the drawing under it, where it shows, has the field's own beds (the tiles' `BulbFields::drawn`).
- **Under the tulips the ground is leaf green only near and when the view looks between the stems.** From straight
  above the flowers stand edge on and are not drawn, and from far a bed is a band of colour, so there the ground
  is the bed's colour; `LEAVES_SEEN_BELOW`, `LEAVES_HIDDEN_ABOVE` and `LEAVES_GAP` in `water.wgsl` say where the
  one turns into the other. Painted green from every angle and distance the field was a green field from afar.
- **A bed's shadow on its path is worked out, not cast.** A bed is taken as a block as tall as its tulips, so its
  shadow reaches that height over the sun's height across the path, in the shade colour the trees' shadows have
  (`sun::Light::shade`, in the frame's `ground` words). None under the drawing's own light, as the trees have none.
- **A bulb field's edge is a half of a smoothed share, not a yes or no at each sample.** A yes or no at the mesh's
  samples, a metre apart, is mixed over its triangles: the beds' colours smeared a metre out past the tulips in a
  zigzag, brown where they mixed with the grass (Pascal: "this looks bit off", "at the lines"). `Ground::bulbs` is
  the share of a sample and its eight neighbours in the field, and the shader's edge is where that is a half, a
  straight line along a straight edge. That line lies up to half a metre from the drawing's, so a verge of grass
  0.7 m wide (`FIELD_VERGE`) covers the sliver of the drawing's field between
  (`tulip-field-edge-by-pasture-tiles`). A wood's floor and a bog's moss still have the yes or no.
- **The drawing is asked, not trusted.** When the beds were a pattern in the drawing, the paths lay across its
  colours until a picture from above showed that the pattern turned the other way than its text read (the ground is
  in a group turned upside down). `the_drawing_has_the_beds_and_the_headland_the_tiles_tell_of` asks the drawn
  pieces themselves that a bed is its colour and the headland soil where the tiles say.
- **A dike is a pasture that rises** (2026-12-24, `plants::Form::Dike`, after `dijk-en-wiel-map.png`): its ground and
  grass are the pasture's, patches, tufts and flowers, over the drawing's stripes and contour lines, and only the slope
  turns them deeper green (`DIKE_SLOPE_TONE`), with fewer tufts and longer, slimmer blades lying down it. The look
  fades over 7 m into the grass beside it, ragged (`dike.rs`; over a crop only across its margin). The slope is
  smoothed over a few metres and broken up by noise: the mesh's own slope and three tones by it made a dike three flat
  ribbons with hard edges, which is what the first try looked like. It is told to the shader in the rock's bytes
  (`ground::DIKE_MARK`), which ground of no rock does not use. A path on a dike is trodden earth; none is laid for the
  look. Cost: a dike's ground is a pasture's to shade, about 1 ms a frame more on a screen full of it.
  Scenario: `dike-beside-water-tiles`.
- **A dike is grass from foot to foot** (the tiles' `Grounds::on_a_dike`, 2026-12-18): its slopes' ground is the
  field's beside it, and the wheat grew up them. On a dike `Land::of` grows the dike's grass, greens the ground of a
  field that is not grass as the dune's grass does (`Ground::with_grass`), and keeps the wheat's margin and wheel
  tracks off it, so the margin of flowers lies at the dike's foot (`wheat-by-a-dike-tiles`).
- **A bed shades itself as its path is shaded, as a block** (2026-12-18; `bed_sunlit` and `in_the_bed_shade` in
  `shader.wgsl`). The sun's ray from a point in a bed goes through the block of leaves up to its top or out at its
  side on the sun's side, whichever is shorter, and half the light is caught each 18 cm of it (by eye). A point
  that keeps less than about a third is in the shade colour a tree's shadow has, in a hard step: the flowers on
  top and the bed's edge on the sun's side are in the sun, the leaves under them and the ground between the stems
  in shade. Each tulip is told it at each point of its strip, so it costs no more than a varying.
- **A tulip's cup is drawn as it is seen from the eye, not as a card.** Every other tuft is an upright card turned
  to the camera, which from straight above is edge on, a sliver: the flowers vanished into their bed's colour. The
  cup is an egg about its stem, as long as the cup seen from the side and a round as wide as it seen down the stem.
- Known gaps of the bulb field: every field's beds are 4 m wide in the same four colours; the paths are a metre
  wide where a real field's are half that.
- **The generator says the kind of ground at every metre** (`atrium_tiles::Grounds`, `Pieces::grounds`,
  from `Surface::ground`), on the samples of the heights, and it is in a piece's fingerprint: a hex painted
  from pasture to meadow redraws its chunks' fields. Nothing grows where the generator has water.
- **What is drawn is a tuft, not a blade.** A blade of grass is 5 mm wide and a square metre has thousands;
  a tuft is 3.5 cm wide and a square metre has 48 (both by eye: one every 14 cm, a fifth of the ground
  covered seen from above, the rest of the green is the drawing's). A tuft is seven triangles, a strip from
  its foot to its tip that turns its width to the camera; a flower is the same strip with a thin stem and a
  head. A far one is one triangle (below).
- **Nothing is held for a tuft.** The vertex shader makes tuft `n` from its number: its place from a
  sequence of which any first so many are spread evenly (the plastic number's, `plants::spot`, tested), its
  height, lean and shade from a hash, and what grows there from the chunk's field, a texture of 129 by 129
  (133 kB a chunk, 17 MB for the chunks of the 70x70 start map that grow something, about 128 of its 270). The pipeline has
  no vertex buffer.
- **By its size on the screen, by the rule of `by_size.rs`**: where a tuft would be narrower than a thing is
  drawn (`Steps::thing`, 1 pixel), fewer are drawn and each is as much wider, so the ground they cover is
  the same (`plants::kept`); a tuft shorter than that many pixels is not drawn; and its tones go through
  `detail_seen` with its height as its size, so a field from afar is the drawing's own colour, which is its
  average. With the whole 70x70 map in view no tuft is drawn.
- **A far tuft is one triangle** (`Steps::plant`, 24 pixels tall at low quality, by eye; `plants::as_triangles`, pure): a
  block whose tallest plant is under that where it is nearest draws each tuft as its two feet and its tip, of
  the strip's own area (a flower's triangle stands on its point, as wide as its head at its top), so a field
  keeps as much green and as many flowers. Its bend and taper are gone, which at that size the eye does not
  see: the whole map's pictures beside the full strip's are the same to the eye, and the plants cost half.
  The idea is the far blades of Bittner's grass series (hexaquo.at, part 4); the ideas only, no code.
- **A chunk's tufts are in blocks of 16 m**, 64 a chunk, each with its own run of numbers, so a block out of
  sight, one nothing grows in and one too far draw nothing, and a far block of a chunk draws fewer than a
  near one (`scene::plants_in_sight`, pure; `plants::asked`). Without the blocks a chunk with a corner in
  view worked out all 786 432 of its tufts in the vertex shader: a meadow from 40 m was 20 ms a frame,
  with the blocks 10.
- **Its colour is its kind of ground's in the drawing** (`TileKind::colour`, written into the shader as
  `ROW_COLOURS`), with a darker foot, a lighter tip, and a shade of its own and of its patch. The first
  version took the colour of the drawing at the tuft's foot, and a tuft on one of the drawing's own flower
  marks was white.
- **It is lit as its mound faces, not as its strip does** (2026-12-13, learned from an anime grass scene
  Pascal pointed to, whose blades take the normal of a bumpy ground). Grass grows in soft mounds, the slope
  of a smooth noise about 2 m across and of a smaller one turned across it (`mound_at`), and the light on
  a tuft's mound picks one of three hard tones, as a crown's leaves do: warm and light, its own,
  a cool blue-green shade. So light falls on a field in round shapes, and a low sun shades more of it.
  Under the drawing's light, which is high, the two thresholds give a third of a field each tone, measured
  over the mounds.
- **A mound leans with the ground**, from the field's four heights round the tuft, and **the grass is drier
  in patches**, where a slow noise about 3 m across is high, its colour mixed a third of the way to straw
  (by eye).
- **Bands of taller and shorter grass**: a slow noise about 9 m across cut into four flat levels with hard
  edges (`band_at`) sets a tuft's height, from 0.65 to 1.25 of its kind's, and its tone, shorter lighter and
  yellower, taller deeper, as a field's patches are in the sketches. All numbers by eye.
- **A patch leans one way**, a tuft a little its own way, and the wind lays all of it over: a share of its
  height that grows with the wind's speed up to half at 25 m/s, in gusts 14 m long that go with the wind at
  its speed. All of these are by eye and are constants of `plants.wgsl`.
- **A tuft is worked out once a frame, in a compute pass** (2026-12-24, `make_tufts` in `plants.wgsl`, `tufts_gpu.rs`).
  Everything about a tuft (its place, size, lean, colour, light) was worked out again at each of its strip's nine points.
  Now 64 bytes a tuft are written to one buffer before the frame's first pass and the points only shape them. The pictures
  are the same but for some 0.03 % of the pixels. At 2560x1720, before and after with the sketch's look in it: pond scene
  10.2 to 4.7 ms, wide wheat 12.4 to 6.1, lake in pasture 7.9 to 4.6, meadow 3.5 to 2.3, reed marsh 3.6 to 2.8, heath 2.8
  to 2.1. The pass itself is 0.3 ms for half a million tufts, 33 MB. A block the device's largest buffer has no room for is left
  out (`Asked`).
- **Only the tufts that are seen are drawn** (2026-12-25, `add_up` and `list_tufts` in `plants.wgsl`). What a block is asked for
  goes by its nearest corner and its tallest plant, so many of its tufts are nothing: 30 to 75 % of them, where nothing grows, too
  many for the scale farther back, a gap in the form (a dune's bare sand), or past the screen's side. Each still ran its
  nine points. The compute pass marks those that are seen (`on_the_screen` is the test of the sides), lists them in the
  order they were asked for, and each chunk draws its list indirectly. Same order, so the same picture, byte for byte.

  | 2560x1720 | asked | seen | plants, ms | frame, ms |
  |---|---|---|---|---|
  | `dof-close-and-tilted-tiles` | 820,000 | 359,000 | 3.2 to 2.6 | 9.1 to 8.4 |
  | `storm-estuary-tiles` | 632,000 | 196,000 | 2.7 to 1.9 | |
  | `heath-wide-tiles` | 895,000 | 633,000 | 5.9 to 5.3 | 7.8 to 7.2 |
  | `pasture-close-tiles` | 98,000 | 41,000 | 0.4 to 0.3 | 2.9 to 2.9 |
  | `meadow-close-tiles` | 98,000 | 28,000 | 0.3 to 0.3 | 1.6 to 1.6 |

  **A form with a point farther from its foot than `on_the_screen` reckons** (1.15 of its height, 2.6 of its widths to a side)
  must raise that reach, or it pops at the screen's side. Tried and not kept: nearest blocks first (0 to 0.1 ms), the test
  of the sides before a tuft's size is known (under 0.1), wgpu's check of indirect draws off (0 to 0.1). The points of tufts
  wholly hidden behind others are still run; how many there are was not counted.
- **A tuft's colours are worked out once, and each pixel of a field paints one tuft** (2026-12-25, `painted` and `tuft_main`
  in `plants.wgsl`). Of the wide heath's 5.3 ms of plants at high, about 3 were pixels: painted one flat colour, the frame
  went from 7.2 to 4.2 ms. A tuft of a few pixels is shaded in blocks of two by two, every tuft of a pixel was painted and
  not only the nearest, because a `discard` in the shader turns off the GPU's removal of what is hidden (1.1 ms), and each
  pixel read the chunk's picture at the same spot, the tuft's foot (0.3), and mixed the same tones again. Now `make_tufts`
  reads the picture, leaves out a tuft that has none under it, and packs the ground's share, its own and its head's colour;
  a pixel picks among them by how far up the tuft it is, and reads them from the tufts' buffer. No approved picture changed.

  | 2560x1720, high | before, ms | after, ms |
  |---|---|---|
  | `heath-wide-tiles` | 7.2 (plants 5.3) | 4.2 (plants 2.4) |
  | `wheat-fields-wide-tiles` | 7.5 | 4.7 |
  | `bog-with-pools-by-heath-wide-tiles` | 6.4 | 5.5 |
  | `pasture-round-a-pond-tiles` | 5.3 | 4.1 |
  | `dof-close-and-tilted-tiles` | 8.6 | 7.7 |
  | `thunderstorm-at-dusk-walk-tiles` | 17.5 | 16.4 |
  | `clouds-over-mixed-land-tiles` | 10.5 | 10.3 |
  | `sea-bay-tiles-8ms` | 8.7 | 8.5 |
  | `slate-headland-tiles` | 9.1 | 9.2 |
  | `pasture-close-tiles` | 3.1 | 2.8 |
  | `meadow-close-tiles` | 1.5 | 1.5 |

  (Release, M3 Max, in turn, least of seven rounds or more, load 12 to 27 from other work; 0.1 ms is noise.) At low quality
  the wide heath went from 3.0 to 2.5 ms, wide wheat from 3.4 to 2.9.
  - **Tufts seen near keep a `discard` that never fires** (`near_tuft_main`, `plants::Drawn::Near`: blocks where every tuft
    is drawn at its own width). Without it a close pasture and a close meadow were 0.2 ms dearer: the GPU then paints the
    ground, whose shader costs more than the grass's, in the slivers between the blades instead of whole and first.
  - **Colours are packed in ten bits from 0 to 2, not in bytes**: a white flower is lighter than 1 until the wet darkens it,
    and cut off at 1 it came out too dark in the rain.
  - Tried and not kept: a tuft in 48 bytes instead of 64, its size and lean as half floats: 0.2 ms dearer, and 1.5 % of the
    pixels moved.
  - What is left at high is the points (nine for a tuft two or three pixels tall) and 0.8 ms of making them. Fewer points
    is what low quality does. Two checks hold the saving: no `discard` and no picture in `tuft_main` (`shaders::tests`),
    and at most 0.16 tufts a pixel at high and 0.055 at low in the widest fields (`bench::profile`, needs a GPU).
- **A pasture is grazed: short grass, tufts, drifts of flowers and worn ground** (2026-12-24, `plants::Form::Pasture`;
  Pascal: "tufts, flowers and worn patches", after the ground of `docs/sketches/eendenkooi-swans-tile.png`). At its true
  10 cm the grass was specks on flat green from any height the map is looked at from. Making it taller would be wrong;
  what stands up in a real pasture is what cattle leave: tufts to 45 cm, buttercups, daisies and cuckoo flowers.
  - The patches (lush, worn, a drift and its flower) are functions of the world's metres in `shader.wgsl`
    (`pasture_place`, `pasture_tint`) that the ground's shader and the plants' both ask, so the grass is thin where the
    ground is worn and a drift's tint lies under its flowers. The mesh says where pasture is (`Ground::pasture`).
  - A tuft works its place out once and hands it on (`PasturePlace`): asked again for its colour, the plants cost 11.3 ms.
  - From where the tufts are too small to see, a third of the patches' strength is left: in full, whole fields were
    camouflage from 250 m up. A drift's tint on the ground is weaker where its flowers are seen, or it is a smudge.
  - A block's tallest plant is the tuft and not the field's 10 cm (`tallest_of`), or the tufts go out too near.
  - Its colours are measured off the sketch, not picked: grass 161 157 88, path 184 161 121, still water 115 124 121. Ours
    were greener and lighter by up to 40 of 255, which no tuft or flower made up for (`PASTURE_TONE`, `PATH_EARTH`,
    `fresh_colour` in `water.look`).
  - A blade of it (and of reed) goes evenly from a dark foot to a light tip (`EVEN_BLADE`): the hard tones of the other
    grasses were dark blocks and blue specks in so short a grass. Blades differ by a fifth in lightness, which is what
    makes it grass and not a green sheet.
  - The drawing's lines between two pastures are not drawn where the tufts are seen; the land's own edge is.
  - From farther off the contours and the heights' boxes are painted out of a slope (`pasture_marked`), told by their
    colour. By the slope alone a ditch's bank and a wood's hedge lost their lines too. A heath's low heights still
    leave a thin cream ring: it is the colour of the beach line beside a heath, which must stay.
  - A path through grass is trodden earth with a ragged edge (`Ground::earth_path`): the picture is looked up a little off
    its place, and its fill and line, the only things there redder than green, take the earth's colour.
  - An orchard keeps the plain low grass. All numbers but the heights are by eye.
- **A flower meadow is loose grass with its flowers mixed all through** (2026-12-24, `plants::Form::Wildflower`, after
  the "Wildflower meadow" of `docs/sketches/field-kinds-v2.png`; grass there 152 147 72, ours from 220 m 154 148 76): blades
  wider than a sward's, each its own way and each its own green or straw, with cream umbels, buttercups, red clover,
  lilac spikes and straw seed heads, each kind thicker here and thinner there.
  - The drawing has no flower marks for a meadow any more: its 7 m pattern of four dots showed as a lattice.
  - Heads are at the wide end of the real plants (an umbel 18 cm, a buttercup spray 11 cm), and the flowers stand
    over the grass; smaller and lower ones were lost in it. A head's colour fades into its stem's by its width
    as it is drawn (`detail_seen`): from far one tuft stands for many, its head as wide as theirs together. By the
    width of a single head the colour was gone while the head was still drawn, and a meadow from 80 m had no flowers.
  - Its ground is painted whole (`meadow_ground`): between the stems darker than a blade's foot, from where no tuft
    is seen the meadow's mean, so the drawing's flat green showed in pale gaps no longer and nothing jumps while
    zooming. Patches 4 m across go to straw or deep green, one function (`meadow_patches`) asked by the ground and
    the blades. The mesh marks it with 8 where a rock's number is (`Ground::with_meadow`; the shader reads a rock
    as that number's low two bits, so a mark with no rock is a multiple of 4), its edge from a share that is mixed
    between samples, ragged by a noise.
  - `plants::plain_grass` is the meadow grass other ground borrows (a dune's, a ditch's bank beside wheat).
  - Missing: the sketch's path is narrow and grassy, ours is the one bare footpath of every ground. The grass stops
    at a path in the metre steps of the field.
- **A marsh grows reed** (2026-12-13), a row of its own form (`plants::Form::Reed`): stiff upright stems
  that lean a third as much as grass but go with the wind as far, the year's green shoots, some half way to straw since 2026-12-24 as the
  pond sketch has them, about 1.5 m on 1 June, and one in eight last year's dead stems, 1.45 times taller, the drawing's marsh buff, under an
  old plume that nods over its own way. Each plume is its own shade between pale grey-buff and a darker
  brown, lit in the mound's three tones as its stem is and darker at its foot: one colour for all of
  them made the bed's top look still (Pascal). From afar the drawing's buff marsh is what is left. The
  colours, the share and how far a plume nods are by eye; the heights are the usual ones of common reed.
  A marsh round a pond seen from beside it costs 5.5 ms a frame in the bench, the meadow 3.8.
  - **It stands in sheaves** (2026-12-24, after ten of Pascal's sketches): broad shoots fanning out from one foot, a deep
    green below and gold at the tip, one sheaf in each cell of a lattice 1.2 m across (`REED_*`). Single stems, evenly
    spread, read as a grey haze round a pond. Colours and sizes by eye.
- **The other grasses are toned to the sketches** (2026-12-24, `grass_tone` in `shader.wgsl`): the drawing's light greens,
  and nothing else of it, times (0.90, 0.86, 0.87), on the ground and in the tufts alike, so a meadow, a dike and an orchard lie
  beside a pasture as one land. Before, a meadow measured 185 191 99 against the sketch's 150 144 70, lime beside olive.
- **Damp grassland is a grazed sward with clumps of rush and shallow puddles** (2026-12-13; 2026-12-24 after
  the damp pasture of `docs/sketches/field-kinds-v2.png`; `plants::Form::Rushy`, `tussock_at`, `damp_tint`,
  `puddled` in `water.wgsl`).
  - A rush reads as a clump only when its stems are drawn in to one foot and fan out, dark there and light at the
    tips, with short dark leaves round the foot and a few brown heads. Clumps are one in 8 m² on average, up to
    1.9 m across, in loose groups with open ground between: even and alike, they read as planted. A block's
    tallest plant is told as the rush (`tallest_of`, `RUSH_HEIGHT`).
  - The grass between is built as a pasture's: a sward of 13 cm with small tufts to 22 cm, leaning. A blade 10 cm
    high, 1.8 times as wide and darker than the ground read as pebbles on a sheet: what makes it grass is slender
    blades close to the ground's own colour (`DAMP_FOOT` and `DAMP_TIP` take out `EVEN_BLADE`'s contrast).
  - The mesh says where damp ground is (`Ground::damp`), so that the ground and the blades take the same paler
    and deeper patches and the drawing's flecks and tile lines go. It is half a byte in `WorldGpuVertex::shore`'s
    pasture channel (`DAMP_CODE`), -1 to the fragment: there was no varying left.
  - A puddle is the drawing's water with no field, as a bog's pool is, and is told apart from it by the moss and
    by the drawing's colour of it (`PUDDLE_DRAWN`, the tiles' `damp.rs`: change both together).
  - Still not the sketch: its puddles are smaller and longer than the generator's round pools.
- **A heath grows ling as bushes of plumes, in drifts** (2026-12-15, `plants::Form::Heather`, approved
  by Pascal the same day). It follows Pascal's `docs/sketches/open-heide-tile.png` and his pictures of single plants: a bush is
  many thin shoots fanning out from one foot, the outer ones arching out. Each shoot is a leafy green lower
  part and a long flower spike, often with a green tip.
  - **Drifts:** the generator lays them (`Pieces::drifts`, tiles README, "A heath's heather is laid by the
    generator"), and the drawing paints them as soft mauve patches, so the drawing and the bushes agree.
    `plants::in_the_drifts` says per sample how far in one it is, and the field carries that in a heath's
    row in place of a share of flowers. A drift thins out over the outer 30 % of its reach into single
    bushes (`DRIFT_EDGE`).
  - **Bushes:** in a drift a bush stands in each cell of a lattice 0.7 m across, up to 1.3 m wide, so
    neighbours grow into each other. The nine cells round a point are looked at (`bush_at`).
  - **Shoots:** a tuft in a bush is one shoot, a strip shaped as a thin stem, then the spike from 0.38 of
    its height, to a fine tip. It is 2.4 times a grass tuft's width, since it stands for several shoots.
    The middle shoots stand tallest and the outer ones lean out and lower. A shoot is lit by its bush's dome,
    not its own strip, so a bush shades as one mass.
  - **Flowering:** three bushes in four are in flower, 60 to 100 % of their shoots; the rest are mostly
    green, as Pascal's pictures show (by age and season). The spike is mauve between a pale and a deep tone,
    with a green tip. Ling flowers from August, so on 1 June it would be green; it is drawn in flower by
    choice, as the sketches have it.
  - **Between the drifts:** dry olive hair-grass, 0.3 m, with a rare bare patch.
  - **Tried and dropped:** round cushions of wide tufts read as blocks (Pascal: "not it": shape, colour
    and approach). Slim shoots read right one by one but left the bushes thin. Pascal chose the fuller
    ones, "keep fuller".
  - **Numbers:** all by eye (`HEATH_*`, `BUSH_*`, `SHOOT_*`, `HEATHER_*`, `SPIKE_FROM` in `plants.wgsl`).
  - **Scenarios:** `heather-on-a-heath-close-tiles`, `heather-bushes-very-close-tiles`.
  - **Gaps:** a bush has only as many shoots as the same patch of grass, so ground shows between them; there
    the drawing's mauve patch shows, which reads as the bush's inside.
- **Dunes grow marram in tussocks, in drifts** (2026-12-15, `plants::Form::Marram`, approved by Pascal the same
  day). After the "Zeeduin" of `docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png` and Pascal's photographs
  of single tussocks: a mound of long fine blades arching out from one foot, the outer ones nearly to the sand,
  some dead straw blades among the green, and now and then a pale seed spike on a stiff stem over the leaves.
  - **Drifts:** the generator's, on sand at least 2 m over high water (tiles README, "Heather and marram are one
    list of drifts"); the field carries how far in one a sample is in the sand's row. The sand between the
    tussocks has only the short grass of the sand, and under marram the sand is not wind-rippled (`land.rs`, `MARRAM_HOLDS`).
  - **Tussocks:** in a drift one stands in 95 % of the cells of a lattice 1.6 m across, up to 1.6 m wide
    (`bush_at`, as heather's bushes). A tussock is far denser than grass: the tufts' places out to 1.8 times
    its reach are drawn in to it (`TUFT_GATHER`), on the ground as it slopes there, so it has about three
    times the blades. A blade is 1.5 times a grass tuft's width; lit by its tussock's dome.
  - **Colour:** a fresh green; a tussock keeps from none to a quarter of its blades dead, straw.
  - **Spikes:** in about half the tussocks one blade in eight is a flowering stem 1.3 times the blades'
    height, its spike pale straw to light buff (marram flowers June to August, 7 to 22 cm spikes).
  - **Tried and dropped:** blades twice as wide, fewer to a tussock, greyer and with more dead blades (Pascal:
    "bit finer", "bit greener", "fuller tussocks", "bit more dense").
  - **Numbers:** all by eye (`TUFT_*`, `BLADE_*`, `MARRAM_*`, `SPIKE*` in `plants.wgsl`). Plants 1.2 ms of
    a 2.1 ms frame on the scenario.
  - **Scenario:** `marram-on-a-dune-close-tiles`.
  - **Behind the foredune** the generator's marram drifts grow rarer and its drifts of grey dune grass take over
    (tiles README, "Marram is thickest on the foredune"): in the same row, short grey-green grass 0.25 m
    (`plants::GREY_DUNE_HEIGHT`) where they are, with bare patches; the shader tells it from marram by the row's
    height (`GREY_DUNE_BELOW`). It holds the sand from rippling as marram does. Seen far, only the drawing's grey
    patch shows: grass that short is under the size a tuft is drawn at, as a pasture's is.
  - **Scenarios:** also `dunes-from-the-sea-inland-wide-tiles`, the whole strip from the sea inland. Plants 1.4 ms
    of a 3.0 ms frame there.
- **Dry sand, toward the sketches' sea dune and drift sand** (2026-12-24; `dune_sand` in `water.wgsl`, `dunes.rs`):
  - **The sand is painted whole** where the mesh says sand, as the sketches have it: warm (their 214 190 149 and
    220 197 145), shaded by the ground's own slope, with faint wavy streaks across the wind. The drawing's contour
    lines, heights, hexes and dots are not on it. Toning the drawing's colour instead left all of those showing.
    Water and the pale rim along the sea are left as drawn, and so is a bridge's deck, told by its colour within
    2 m of the drawing's water: the samples under a bridge are the sand's, and it was painted as sand. A tree's shadow
    is its own mesh over the ground (`trees.rs`) and stays.
  - **The path over sand is told by how far off it a sample is** (`plants::from_the_path`, `Ground::earth_path`), not
    yes or no: a yes or no a metre apart was a staircase.
  - **Close by the grass is blades, not paint.** Short tufts (`SWARD_*`) grow where the grey dune grass, the creeping
    grass and the gaps of a marram drift are; under them the sand has only a soft olive cast. Painted flecks of one
    colour with hard edges read as camouflage; they stand in only from where the blades are too small to see. A tuft
    of the sand fades to its own colour far off, not to the drawing's under it.
  - **From afar the grass is tussocks in clumps** (`DUNE_TUSSOCK_ACROSS`, `DUNE_CLUMP_ACROSS`), each darker on its side
    away from the light, with sand between. With only the 0.45 m flecks, which are too small to see from there, a
    drift was one flat patch with an edge.
  - Marram gathers where the sand stands over the ground 8 m round it and thins into the hollows; a sharp crest has
    some where no drift lies. Grass creeps 10 m out over sand from pasture, meadow, hay, damp ground, dike and heath.
  - Scenario: `drift-sand-inland-tiles`. All numbers by eye but the sketches' colours.
  - Not done: the sketches' dune relief is steeper than the generator's, and their fence is not placed.
- **A crop grows ripe wheat, with a margin of wild flowers and the farmer's tramlines** (`Form::Wheat`,
  2026-12-15, Pascal: "wheat in rows, with poppies at the edges", then his photographs of ripe wheat, of veldzomen
  and of a field seen from above, a drawing of how its tracks lie, and Fendt's pages on guidance lines).
  - **Wheat:** close straw stems 0.85 m, each a leafy lower part, a bare stem and an ear between pale and deep gold,
    stiff in the wind as reed is, the top lit level with no mounds. Ripe by choice: on 1 June it is still green,
    but Pascal's photographs and the sketch are gold.
  - **The margin (veldzoom):** the 3 m of the field along its edge (`plants::MARGIN_WIDTH`, `near_the_edge`) are not
    wheat but hay-high grass with far more flowers (`MARGIN_FLOWERS`), in the colours of his photographs: poppy,
    chamomile and yarrow white, cornflower, corn marigold, phacelia (`margin_colour`). Along water the margin
    reaches 5 m from it (`WATER_MARGIN_WIDTH`), and its first 2 m, and 2 m round the bank's reed, are plain grass
    (`BANK_GRASS_WIDTH`), so no poppy stands in the reed. Pascal: "the water itself should have bigger margin",
    "veldzoom is not directly on the reeds", "no keep reed".
  - **Tramlines:** the sprayer's two wheel tracks, 1.9 m apart, each 0.45 m wide (`plants::TRAMLINE_TRACKS`,
    `TRACK_WIDTH`), grow nothing, the stems beside them are shaded, and the ground's shader paints them bare soil in
    the footpath's earth colour (`plants::SOIL_COLOUR`, carried in the ground mesh's vertex alpha; Pascal: "bare
    soil", then of a darker brown "bit too dark, probably more like the foot tracks").
    *The distance is signed, which looks needless and is not:* a distance that only rises from the tramline's
    middle is a crease there, and the mesh's triangles and the plant field's texels, a metre apart, round it off,
    which broke one track of each pair into dashes. Where the nearer line changes, the signed distance jumps from
    far one way to far the other; the ground's shader draws no track where it changes faster than 3 m a metre,
    the plants' where its four samples spread more than 3 m. Where they run is the
    generator's (tiles README, "A crop's fields and their tramlines"): round each field's headland and back and
    forth across it in U-turns, in from the farm track that reaches the field (none without one), given as the
    wheat row's share of flowers, the metres to a tramline's middle. Where the way in crosses the margin the soil
    is painted but the margin's plants still stand on it.
    The drawing's own crop stripes keep their one angle (Pascal: "drawing stripes is fine as is").
  - **Numbers:** by eye but for the boom and the wheels (`WHEAT_*`, `EAR_*`, `TRAMLINE_*`, `TRACK_*` in
    `plants.wgsl`). Plants 3.2 ms of a 3.8 ms frame on `wheat-fields-wide-tiles`, the screen all wheat.
  - **Scenarios:** `wheat-by-a-ditch-close-tiles` (with the sketch), `wheat-fields-wide-tiles`, each with a farm
    track drawn along the ditch, at seeds 3 and 2, where the field stands.
  - **A harvested field** (`Grounds::harvested`, 2026-12-15) is stubble: the same row at `plants::STUBBLE_HEIGHT`,
    0.15 m (a combine cuts 10 to 20 cm up), which the shader tells from standing wheat by its height
    (`STUBBLE_BELOW`): thin cut stems of pale straw, no ears, on 60 % of the places so the ground shows, hardly
    leaning. Same tramlines, same margin; its round bales are landmarks. Scenarios
    `harvested-field-with-bales-close-tiles` and `harvested-fields-wide-tiles` (seed 1).
- **A raised bog is a carpet of sphagnum in cushions, with moor grass tussocks, cotton grass, reed at its pools
  and its peat water** (`Form::Bog`, 2026-12-15, Pascal: "moss carpet is the biggest flaw", "moss not 3D", his
  references of stylised moss and of a ven in the Peel; Groote Peel as the model).
  - **The moss is the ground's paint, lit as relief** (`moss_colour` in `water.wgsl`): the ground's red channel says
    moss (`Ground::with_moss`, every bog sample that is not water, a pool or a path); on it hummocks, round
    overlapping lobes in two sizes with a deeper green in their creases, and a fine speckle of heads, all lit from
    the light's way leaned `MOSS_LIGHT_LEAN` from straight up so the relief reads under the near-overhead drawing
    light. Broad rust and olive patches carry the colour at map distance, with smaller variations following the relief.
  - **The moss follows a continuous ground mesh** (`Ground::with_moss`). Moss samples have shallow folds
    in world coordinates, so both sides of a chunk edge get the same height. Tussocks and tree shadows use
    that mesh. Pool and path samples keep their original height, and the folds fade out over the last 4 m before
    a pool, a path or the bog's edge (`MossAround` in `land.rs`, which looks across the chunk's sides; Pascal
    2026-12-16: "blocky edge"), so no step of up to 55 cm stands at the moss's edge. The folds are lit from their
    own formula's slope (`moss_folds` in `water.wgsl`), not from the mesh's metre facets ("bit smoother bumps"),
    and the fine lobes are bells, with no steep feet to draw dark arcs.
  - **A wood's floor is the same texture in its own colours** (`floor_*` in `water.look`, copies of the bog's
    `moss_*` for now; Pascal 2026-12-16: "perfect as base in a forest", "duplicate them for now"): a ground
    vertex's `kind` attribute says a wood's floor, apart from the colour's codes so it never blends into them.
    Wood only: a carr is wet alder wood on peat and has a floor of its own (below, "The carr").
  - **Tussocks and cotton grass grow in groups** (`BOG_GROUP`): thick where a slow 7 m noise is high, open moss
    between, the lone cotton stems only in and round the groups; none within 2 m of a pool
    (`plants::POOL_RIM_CLEAR`), whose edge the shader frays.
  - **Reed stands thin, in small scattered stands round a bog's pools** (`plants::round_the_pools`): within 2 m of
    the water, a third of the bank, half the samples of a stand ("less reed", "more scattered", "a bit thinner").
  - **A pool is peat water with a frayed edge**: the generator lobes its outline (tiles README), and the shader moves
    its crisp edge in and out with a 1.4 m noise (`POOL_FRAY`), only on the drawing's own soft edge of a pool, with a
    ring of wet moss outside it.
  - **The camera may come to 160 pixels a metre** (`camera::MOST_PIXELS_PER_METRE`, was 48; "I think we need to get
    a bit closer"), about 9 m across the screen: every scenario closer than 30 m across is now drawn as asked.
  - **Colours are the "Hoogveen" sketch's** (2026-12-24, `moss_*`): sienna and olive about 0.85 as light as its
    meadow, so from whole-map height the bog sits beside grass instead of glowing orange. A bog has its own small
    patches (`BOG_PATCH_*`) and frayed mat (`bog_mat`): the wood floor's, shared before, showed rectangles near.
    A pool is painted in the sketch's warm brown (`bog_pool_colour`), known by the drawing's peat water, and is
    never taken for a strip of beach beside a pond.
  - **Numbers:** all by eye but the sizes Pascal gave and the sketch's colours. **Scenarios:**
    `bog-moss-very-close-tiles`, `birches-on-a-bog-close-tiles`, `bog-with-pools-by-heath-wide-tiles`.
- **Reed grows along the water where the generator puts its clumps of reeds** (`Pieces::reeds`, 2026-12-13):
  every sample within `plants::REED_CLUMP_RADIUS`, 1.2 m by eye, of a clump grows the marsh's reed over what
  its ground grows (`plants::round_the_reeds`, pure). So a ditch, a canal and a pond have reed in clumps
  with gaps between, as the pond sketch has, where the drawing has its dots, and none at a bridge or the
  path. No new form or shader: a clump is the marsh's row on those samples. A clump is a little square, the
  row being the nearest sample's. It costs nothing measured (a ditch and a canal 2 ms a frame either way).
- **Every path is bare** (`Pieces::paths`, Pascal 2026-12-13: the grass covered it): nothing grows on a sample
  within half a footpath's width and its drawn edge (`plants::PATH_EDGE_WIDTH`, the generator's 0.35 m outline) of
  its line, so the drawing's dry earth shows where it draws the path (`plants::on_the_path`, pure). The grass's
  edge along it is the samples' metre steps, as a clump of reed is a little square. Trees and reeds keep off by
  the layout.
- **A track is two ruts with grass between them** (`WayKind::ruts`, Pascal 2026-12-13): the drawing draws two
  ruts of bare earth 0.5 m wide with a 0.12 m edge, their middles 1.6 m apart (a tractor's wheels), and not a band
  of the track's 3 m; the ground between them and along them is the field's, drawn. The grass keeps off to the
  outer edge of the ruts, 1.17 m from the line, and off the strip between them too: half a metre is too narrow for
  the plant field's sample a metre, so the middle is the field's drawn ground, read as short grass, with tall
  tufts up to the ruts' outer edges either side. The preview while a track is drawn is its two ruts. The 3 m is the
  width trees and reeds keep off and the bridges are made for.
- **An orchard grows a pasture's low grass** (`ROWS`, Pascal 2026-12-16: "orchard mostly have just low grass as
  base").
- **A flower's head** is one of four colours, of flowers a Dutch meadow has: the yellow of a buttercup, the
  white of a daisy, the pink of red clover, the lilac of the cuckoo flower (the colours by eye).
- **Seen and set three ways**: `G` in the window and in the bench, `--no-plants` with `--picture`,
  `world {"plants": false}`; `view` answers `drawn.plants` (the chunks and blocks that draw any and the tufts
  asked of the GPU). A snapshot's command carries `--no-plants`.

### Decisions that look wrong and are right

- **A tuft's form is read from the const table, never from a copy of it** (`no_shader_copies_a_const_table_into_a_variable`).
  With an eleventh row (the orchard's) a `var forms = ROW_FORMS;` copy came out wrong on Metal for the far tufts
  only: a heath far off drew a meadow's flowers as coloured noise, a bog showed rectangles of the near blocks, and
  both flickered as blocks changed form while moving (2026-12-16). Ten rows had been right, and the pictures'
  tests passed, as their scenarios hold no heath far off at low quality.
- **The plants' fragment shader samples the drawing before any branch.** A sample's level comes from its
  neighbours' places, which are undefined in a branch some of them skip (WGSL's uniformity rule); the moss shoots
  return early, so the sample comes first.
- **The red sphagnum dots are taken out of the drawing's colour, not hidden by a sharper moss edge.** The
  drawing's `#c2603f` dots blur into the soft edge where the moss mixes in, and showed as red specks; a sharper
  edge removed them but made the path's edge a metre staircase. Their share of red is subtracted instead.
- **The moss's light has a floor** (`MOSS_SHADE_FLOOR`). Under the drawing's light the sky's share is 0, so a steep
  back of a moss lobe turned from the light came out pure black (`pow(0, …)`, undefined in WGSL besides).
- **A pool's fray is gated by the drawing's cover**, not only by moss. Ungated, the noise pushed the edge test over
  its middle anywhere on a bog and made specks of peat water that read as black holes in the moss.
- **The bog's relief belongs to the terrain.** Separate dome meshes still read as stones when seen from low down,
  even after lowering their tops and softening their profile. Shallow folds in the terrain and painted moss tips
  give the mat surface detail with one ground draw.
- **Mounds 2 m across, not the size of a tuft.** At 0.8 m a 40 cm meadow tuft reached over the next mound
  and the tones mixed into speckle; the shapes show only when a mound is several tufts across.
- **Mounds from a smooth noise, not one in each cell.** A dome in each cell of a lattice, each tuft taking
  the nearest, drew a seam where two domes met, from one's shade to the next one's light, and Pascal saw
  the net of seams as hexagons at once (2026-12-13). A noise has no seams and no cells to find.
- **A tuft's foot is darker, not in shade.** Its foot in the cool shade tone made every tuft a dark dash
  seen from above, and the field speckled; the mounds were lost.
- **A tuft's place is off the sequence** by up to half the room it has when it is the last one drawn. On
  the sequence itself the tufts stood in rows the eye found at once. Rust's `spot` is the sequence without
  that, so the test says the spread and not the exact place.
- **The kind of ground of a tuft is the nearest sample's, its height is mixed from four.** A kind is not a
  number to mix; a height is, and mixing it lets a hay field's edge come down to the pasture's over a metre.
- **The ground's height under a tuft is worked out from the mesh's own two triangles of the cell**, not
  mixed from four samples, so a foot is on the ground on a slope.
- **Three existing approved pictures changed** (a ditch into a canal, a pond, a stream into a pond): their
  pasture has grass now, seen as specks on 0.11 to 0.15 % of the pixels. They were approved again with that
  reason; the other 22 are within their tolerance.

**The heath by the sketches (2026-12-24)** (`open-heide-tile.png`, "Stuifzand"; scenarios `heather-*`,
`pines-on-a-heath-close-tiles`, `heath-wide-tiles`). The heather is a dusty mauve, not pink. **The ground is painted**
(`heath_colour` in `shader.wgsl`): olive, straw and rust running into each other over a few metres, a dark foot under
the heather near by and speckled mauve from far up, lit by the ground's slope. The hair grass takes its colour from the
same function (`heath_grass_colour`), and a tuft too small to see goes to the ground's colour, not the drawing's. Where
the drifts are is read from the drawing (its mauve is bluer than the buff fill), so the drawing is unchanged. The mesh
marks heath and the metre round it with `HEATH_MARK` (12 in the rock bytes, no rock in it); where the paint ends is
read from the drawing's colour, ragged by noise, and it paints over the drawing's tile lines, contours and height
labels. **It stops where the mesh has bare sand**: a shaded sand slope is by its colour a heath, and was painted as one
in saw teeth. A path on a heath is trodden earth (`Ground::earth_path`), in the pasture's `PATH_EARTH`, browner than the
sketches' pale sand, with metre steps. Missing: the sketches' small shrubs and pines.

### Measured (release, this Mac, 1440x900, 2026-12-11)

| view | tufts asked | a frame without | with |
|---|---|---|---|
| a meadow, 25 m across, tilt 62 | 764 thousand in 118 blocks of 8 chunks | 5.4 ms | 8.3 ms |
| the same place, 60 m across | 336 thousand in 38 blocks of 4 chunks | 5.2 ms | 7.7 ms |
| the whole 70x70 map | none | 10.2 ms | 10.5 ms (the same within the noise) |

The generator's step that writes the pieces, now with the kind of ground at every metre, is 91 ms of the
718 ms of pieces at 70x70. What that step took before is not measured, so what the grounds add is not
known, only that it is under 91 ms.

### Sound (2026-12-25)

The map is heard through Atrium's engine, in this process, on headphones or on 5.1 speakers: the sea from the shore's side, the wind in
the grass and the rain all round, and the wind in the nearest wood or reed bed and the nearest stream from where they
are, as `atrium-earshot` says they are heard where the listener is; and over them the gulls, the songbirds, the frogs and the
crickets (`docs/map-sound-plan.md`, steps 1 to 4 and 6). It is **off
unless asked for**: `--sound`, the `Y` key, or `world {"sound": true}`. Only the window opens a sound device; a
picture, the bench and a headless world never do (a test names the files that can).

Without ears: `atrium-map --sound-render out.wav --at <east>,<north> [--facing <bearing>] [--waves <metres>]
[--seconds <n>] [--hours <n>] [--only <a bed or a voice>] [--sound-on headphones|5.1] [--weather-at <seed>,<day>,<hour>]
[--bird '<species> at=<east>,<north> up=<metres> radius=<metres>']...`, and the MCP tool `sound` (the beds and the `voices`
where one stands, `silent`: the birds and animals within 300 m that have no recording, `nearest`: the bearing and distance of the nearest wood, reed bed and running
water, heard or not, and with `seconds` or `path` a render, `on` headphones or the 5.1, with each channel's level and `level_db_a`, the level where the
listener is). Both run the window's own host on a
stepped engine, ticked as the window ticks it. With `--hours` that many hours of weather go by in the render, and the
answer has a row an hour: the forecast, the air at the listener, the level that was said and the level measured.

What is decided, in `src/sound/`:

- **What it is heard on is the app's choice** (`output.rs`; `--sound-on`, `Shift+Y`, `world {"sound_on": "5.1"}`): headphones
  unless said. See "On the speakers" below.
- **The listener** is the walker, or in the map view the point the camera looks at, at eye height, facing as the camera
  looks. The air is the running weather's (`sky.rs`); the sea is the wave height the map draws at its shore.
- **A bed is one ambient sound** of one preset (`synth-waves` for surf, `even-wind` for the wind, `synth-rain-v2` for the
  rain, `even-canopy-wind` for a wood, `stream` for a stream), put on its bearing with its width. The map never changes
  how a preset sounds.
- **The reeds play `even-soft-wind`**, wind over grass with grains of brushing stems: the nearest there is, and not a
  reed's dry rattle. A reed sound is a missing voice. The `river` preset is not used: no water of the map breaks like one.
- **`plan.rs` is pure**: levels and bearings approach over half a second, a bed fades over about a second, and nothing is
  sent for less than 0.5 dB or 2 degrees. All commands of a walk are one undo step of the engine.
- **A preset's level is measured, not assumed** (`host.rs`, the `_OFFSETS` tables): `sound.level` is an unweighted level
  of a generator that follows the wind itself, earshot's is dB(A). A changed preset has to be measured again
  (`cargo test --release -p atrium-map measure_the_offsets -- --ignored --nocapture` prints all tables but the surf's);
  the level tests fail until it is.
- **A gust is heard as it is drawn** (`gusts.rs`): the same field in the same place at the same moment as the grass bows
  to, copied from `wind.wgsl` and held to it by a test on the GPU (off by at most 0.00001). What is heard is the wind on
  the plants from 2 to 100 m round, so a gust comes and goes over seconds and never as sharply as on one stalk. The
  sound has no gusts of its own: `field-wind` makes some from noise, so `even-wind` is that preset with them taken out,
  and `even-canopy-wind` and `even-soft-wind` are the wood's and the reeds': one gust is heard in all of them at once.
- **Heard gusts follow the weather's gustiness, drawn ones do not yet.** The heart of a gust is the mean wind times the
  gustiness; a lull is 0.55 of the mean at the gustiness that is drawn (1.5) and `0.55^((g - 1) / 0.5)` at another. The
  power 2.5 that joins the places and the shape of the lull are by choice.
- **The rain's own rate at the listener is heard, not the hour's**: on a showery day a shower passes over the listener
  and stops, and its cold air raises the wind before the rain comes.
- **The engine is not told of less than a hundredth** (its `SETTING_STEP`), so rain that falls is told as at least 0.15 mm
  an hour; the offset is taken at what was told, so the level is still that of the rain that falls.
- **A new sound is placed a tick after it is made**: a command sent with it could reach the audio thread before the voice.
- **The window's sound has its own thread** (adding a sound renders the generator once); the frame only hands it what is
  around the listener and never waits.

A tick costs 0.05 to 0.2 ms on a 100x100 map (`Earshot::follow`, release; most of it the woods within a kilometre), on the
sound's own thread; with sound off nothing is made and nothing runs.

**The proof, without ears.** The dutch 30x26 map of seed 1, on the heath at 735,-610, 540 m from the sea, in the
weather of seed 3. An hour is what goes by from half an hour before it to half an hour after; `there` is the mean of the
wind heard round the listener and of the rain on them. An hour holds 20 seconds of gusts (54 on the second day), as the
clock runs ahead and gusts do not, so its wind there is not quite the forecast's.

Day 3, a depression passes, warm front and cold front (`--weather-at 3,3,0 --hours 23 --seconds 460`; the hours between
are alike):

| hour | rain, mm/h: forecast / there | rain alone, dB(A): said / measured | wind, m/s: forecast, gusts / there | wind said | surf said | wood said | all, dB(A): said / measured |
|---|---|---|---|---|---|---|---|
| 00:00 | 0.0 / 0.0 | - / - | 3.2, 4 / 3.7 | 38.3 | - | 41.5 | 43.2 / 43.0 |
| 03:00 | 0.0 / 0.0 | - / - | 7.5, 10 / 7.9 | 45.9 | 40.2 | 51.4 | 52.7 / 52.6 |
| 05:00 | 0.0 / 0.0 | 11.3 / - | 7.1, 10 / 8.2 | 46.2 | 40.1 | 51.7 | 53.0 / 53.0 |
| 06:00 | 1.6 / 1.4 | 34.8 / 34.6 | 6.4, 9 / 6.7 | 44.2 | 38.9 | 49.1 | 50.8 / 50.9 |
| 07:00 | 2.6 / 2.6 | 38.0 / 37.4 | 7.1, 10 / 7.4 | 45.2 | 41.5 | 50.4 | 52.1 / 52.2 |
| 08:00 | 3.3 / 3.1 | 39.0 / 38.7 | 7.9, 11 / 7.8 | 45.7 | 44.4 | 51.1 | 53.0 / 52.9 |
| 09:00 | 1.1 / 1.2 | 33.9 / 35.4 | 9.0, 12 / 8.9 | 47.0 | 46.7 | 52.9 | 54.7 / 54.8 |
| 12:00 | 0.7 / 0.7 | 30.5 / 31.0 | 8.8, 12 / 10.5 | 48.6 | 46.6 | 55.0 | 56.4 / 56.6 |
| 15:00 | 0.7 / 0.7 | 30.5 / 31.3 | 10.0, 14 / 10.8 | 48.9 | 48.3 | 55.3 | 56.9 / 57.0 |
| 17:00 | 0.7 / 0.7 | 30.5 / 30.6 | 9.4, 14 / 10.0 | 48.3 | 47.9 | 54.6 | 56.2 / 56.4 |
| 18:00 | 3.1 / 4.1 | 41.0 / 40.7 | 10.3, 17 / 12.9 | 50.8 | 49.5 | 58.1 | 59.4 / 59.2 |
| 19:00 | 11.4 / 14.2 | 48.3 / 47.4 | 12.6, 24 / 15.5 | 52.5 | 53.6 | 60.4 | 62.0 / 61.9 |
| 20:00 | 0.0 / 0.0 | - / - | 10.8, 19 / 12.2 | 50.4 | 53.3 | 57.9 | 59.7 / 59.9 |
| 23:00 | 0.0 / 0.0 | - / - | 7.5, 12 / 9.7 | 47.9 | 46.9 | 54.3 | 55.8 / 55.7 |

Day 4, a showery westerly (`--weather-at 3,4,8 --hours 11 --seconds 600`):

| hour | rain, mm/h: forecast / there | rain alone, dB(A): said / measured | wind, m/s: forecast, gusts / there | wind said | surf said | wood said | all, dB(A): said / measured |
|---|---|---|---|---|---|---|---|
| 08:00 | 0.0 / 0.0 | - / - | 4.8, 8 / 4.3 | 40.0 | 38.0 | 43.8 | 46.1 / 46.0 |
| 09:00 | 6.2 / 0.7 | 33.7 / 31.3 | 5.9, 12 / 7.9 | 46.1 | 39.1 | 52.0 | 53.2 / 53.1 |
| 10:00 | 0.0 / 0.0 | - / - | 5.3, 8 / 6.7 | 44.3 | 38.2 | 49.6 | 51.0 / 50.9 |
| 11:00 | 0.0 / 0.0 | - / - | 6.2, 10 / 7.0 | 44.8 | 39.4 | 50.2 | 51.6 / 51.5 |
| 12:00 | 0.0 / 0.0 | - / - | 6.4, 11 / 6.9 | 44.7 | 41.9 | 50.2 | 51.7 / 51.7 |
| 13:00 | 2.9 / 1.6 | 37.2 / 36.2 | 7.5, 15 / 8.7 | 47.0 | 44.2 | 53.3 | 54.7 / 54.7 |
| 14:00 | 0.0 / 0.0 | - / - | 5.4, 9 / 6.8 | 44.4 | 38.4 | 49.8 | 51.1 / 51.2 |
| 15:00 | 0.0 / 0.0 | - / - | 5.4, 9 / 6.0 | 43.1 | 38.9 | 48.0 | 49.6 / 49.8 |
| 16:00 | 2.5 / 0.4 | 30.7 / 28.7 | 7.6, 15 / 8.7 | 47.1 | 44.8 | 53.4 | 54.8 / 54.9 |
| 17:00 | 0.0 / 0.0 | - / - | 6.1, 10 / 8.0 | 46.0 | 40.7 | 51.9 | 53.2 / 53.0 |
| 18:00 | 7.2 / 6.3 | 44.5 / 43.6 | 7.4, 15 / 8.4 | 46.7 | 43.8 | 52.8 | 54.6 / 54.8 |
| 19:00 | 0.0 / 0.0 | - / - | 4.9, 8 / 4.5 | 40.4 | 39.1 | 44.5 | 46.7 / 47.1 |

All together, the wood beside the heath with its gusts too, the measured level is within 0.4 dB of what was said at
every hour of both days, and no hour without rain
has any. The rain alone is within 1.5 dB on the front's day and 1 to 2.5 dB low in the showers: at 65 times the clock a
shower is over in one to four seconds, and the bed's fade of a second takes the first of them. On open ground the rain
mostly lies under the wind, and here under the wood.

- **A showery day has to be rendered at 60 times the clock or little faster.** The drawn clouds never go faster than 60
  seconds a second, so at 180 times the shower that was forecast is over before its cell has come (three of the four
  showers of day 4 were missed).

**The proof of step 3** (`round_one_wood_...`, `round_one_reed_bed_...`, `a_stream_is_heard_...` in `sound/tests.rs`; 6 m/s
of wind, 30 s on headphones; a wood or a reed bed of 5 by 5 tiles in silent sand, 130 m from its middle, facing
north; a stream 10 m to the south, the head turned):

| Place | Bearing expected, said | Width | Left, right dB(A) | Law, played dB(A) |
|---|---|---|---|---|
| Wood, south of it (before one) | 0, 1 | 81 | 52.2, 52.2 | 52.5, 52.2 |
| Wood, north of it (behind one) | 180, 179 | 81 | 50.2, 50.2 | 52.6, 50.2 |
| Wood, east of it | 270, 270 | 86 | 55.8, 46.3 | 53.0, 53.3 |
| Wood, west of it | 90, 90 | 74 | 46.1, 55.7 | 52.8, 53.2 |
| Reeds, south of it | 0, 356 | 77 | 31.5, 30.4 | 31.5, 31.0 |
| Reeds, north of it | 180, 180 | 76 | 30.7, 30.7 | 34.0, 30.7 |
| Reeds, east of it | 270, 270 | 81 | 37.3, 24.9 | 34.6, 34.5 |
| Reeds, west of it | 90, 93 | 74 | 22.8, 35.1 | 32.5, 32.3 |
| Stream, facing it | 180, 183 | 151 | 38.8, 39.2 | 38.7, 39.0 |
| Stream, facing away | 180, 183 | 151 | 37.5, 36.9 | 38.7, 37.2 |
| Stream, facing east | 180, 183 | 151 | 32.2, 40.8 | 38.7, 38.4 |
| Stream, facing west | 180, 183 | 151 | 41.0, 32.3 | 38.7, 38.5 |

From 1 kHz up the near ear is 7 to 20 dB louder at the sides and the two are within 2 dB before and behind. **Front
against back**: on headphones the same bed is about 2 dB quieter behind the head than before it, and the tests hold that
(every bed and four calls: the table under "On the speakers"); whether a person hears it as behind is not tested.

In a gust the wood and the reeds are as much louder as is said, and by themselves they blow evenly (wind of 6 m/s on the
mean, facing them; the reeds' own ruffles are what moves from second to second):

| Wind of the moment | Wood, dB(A): said / played, second to second | Reeds |
|---|---|---|
| 4 m/s | 49.7 / 49.6, 49.5 to 49.7 | 33.9 / 33.8, 32.0 to 34.9 |
| 6 m/s | 55.0 / 54.9, 54.8 to 55.0 | 37.9 / 37.8, 36.0 to 38.9 |
| 10 m/s | 61.6 / 61.5, 61.4 to 61.6 | 42.9 / 42.8, 41.0 to 43.9 |

**Who calls (step 4).** The queries are `birds::within_earshot` and `Animals::within_earshot`: everyone within 300 m, where
it is drawn and only while it is. `sound/creatures.rs` says which species has a voice. Asking takes 0.012 ms a frame (30x26, release), and
nothing with the sound off.

- **Voices are points at their real place**; the engine does distance, air and ground, and is told the level at 1 m. One
  that comes begins with a rest of its preset, so it is not faded in; one that goes fades over a second and keeps its
  source until then, so there are never more than sixteen (`voices.rs`, pure).
- **Foul weather**: the drawn ones follow the birds' and the animals' own rules, as only those that are there are asked for.
  A gull is silent in a gale as well. The songbirds, frogs and crickets stop at the rain and the wind of the earshot README.
- **The engine's daylight follows the sun**, from 0 at 12 degrees under the horizon to 1 at it, by choice: the presets sing
  less in the dark, and at the clock's daylight the dawn chorus would be held down.
- **A gull rests 10 to 15 s and not its preset's 25 to 50**, by choice. A sound opens with a part of its longest rest,
  the same part each time in one world, and a gull stays 20 to 45 s: before, in 7 of 12 worlds a short visit never had a
  call. The first render of a gull was 90 s of silence while the list said it was there.
- **What is said is the level without a head.** The ears add to 2 to 4 kHz from ahead: over 12 worlds a robin plays 4.4 and
  a blackbird 3.3 dB over what is said, and on two speakers both are within 2 dB of the gull. The beds' offsets were
  measured through the head, so beside a bed such a call is that much louder than the numbers say.

A gull circles on a radius of 40 m, 25 m up, over a listener who looks north (`a_gulls_call_comes_from_where_it_flies`,
its rests taken away; a second for each row, some of them shown). In all 30 seconds that sound, the ear on its side is the
louder one:

| Bearing | said, dB(A) | left, right dB(A) | right less left |
|---|---|---|---|
| 268 | 37.0 | 36.2, 29.5 | -6.7 |
| 232 | 36.4 | 34.8, 27.3 | -7.6 |
| 201 | 35.8 | 30.7, 28.3 | -2.3 |
| 174 | 35.5 | 35.5, 35.7 | +0.3 |
| 149 | 35.8 | 24.7, 29.3 | +4.6 |
| 124 | 36.9 | 28.2, 35.3 | +7.1 |
| 95 | 38.8 | 30.6, 38.6 | +8.0 |
| 47 | 41.2 | 33.4, 39.4 | +6.0 |
| 351 | 41.6 | 38.2, 38.0 | -0.2 |
| 303 | 40.3 | 42.9, 34.7 | -8.3 |
| 275 | 38.2 | 33.8, 25.4 | -8.4 |

Each voice alone in calm air, before the listener, dB(A) said / played (one world, so a songbird has its own loudness in it):

| Voice | 10 m | 40 m | 120 m |
|---|---|---|---|
| Gull (25 m up) | 42.5 / 42.4 | 37.1 / 38.3 | 28.3 / 28.3 |
| Blackbird | 57.7 / 65.1 | 46.6 / 54.4 | 36.4 / 44.2 |
| Robin | 57.5 / 65.7 | 44.7 / 52.7 | 33.0 / 39.7 |
| Blue tit | 53.1 / 54.9 | 40.1 / 40.5 | 26.4 / 24.5 |
| Dunnock | 54.1 / 53.5 | 40.7 / 39.0 | 27.7 / 23.1 |
| Frog | 45.8 / 50.0 | 33.6 / 36.2 | 23.4 / 23.9 |
| Crickets | 46.0 / 44.9 | 32.8 / 29.8 | under 20 |

The calls near 5 kHz fall faster than said: the engine's air is one shelf that takes about 0.035 dB a metre more there than
ISO 9613-1. The frog falls 2 dB a step faster, likely the ground under its lowest notes; that was not isolated.

The choosing, on a walk of 200 s over each of 384 start maps (three coasts; 20x16, 30x26 and 44x36 of forty seeds, 100x100 of
eight), by day and by night, five gulls circling (`atrium-earshot`, `tests_voices.rs`):

| Walks | Steps of 0.5 s | Most voices | Steps with all ten | Comings and goings | Shortest stay | Shortest away |
|---|---|---|---|---|---|---|
| 768 | 307,200 | 10 | 45,658 | 1,876 | 2.5 s | 3.5 s |

At every tenth step whoever is left out is covered by the beds, one with a louder of its kind, or no more than the hold of
3 dB louder than the softest of the ten.

**Voices that are missing** (they stay silent, nothing stands in for them), for Pascal to record or find:

| | |
|---|---|
| Birds that are drawn | buzzard, carrion crow, white stork |
| Water birds | mallard, mute swan, goose, heron |
| Animals | sheep, cow, hare, fox, roe deer, grey seal |
| Not drawn, no recording either | a reed's birds (reed warbler, bittern), the skylark and the lapwing of the open field |

The great tit has a recording (`assets/birds/koolmees`) and no preset, so no measured level: it is not heard yet.

**On the speakers (step 6).** One decision of what is heard, where and how loud; two outputs. `output.rs` is all that
differs: `Frame` says where a place of the map is in the engine.

- **Front is what the walker faces** (in the map view, the way the camera looks). The plan left open whether it is that or the
  map's north; facing it is, as the screen before the listener shows what they face. Nobody's head turns it: there is no
  head tracking on speakers.
- **The engine's listener stays on the seat and the map goes round it.** So the speakers' sound depends on where the walker
  is in the map and on nobody's place in the room, and the speakers stay where the engine's room has them, however many
  kilometres the walker goes. (On headphones the engine's listener walks.)
- **The mode is VBAP**, the session's own choice for a 5.1, though it is the mode that follows a listener: the seat does
  not move, so there is nothing to follow. The two that need no listener were measured and are worse here. DBAP takes a
  call down 12 dB for each doubling of distance outside the ring of speakers: a gull 40 m off plays 17 dB too soft.
  World-locked plays each call from all five speakers.
- **The room is the session's default**: 5 by 6 m, speakers at 0, 30 and 110 degrees (ITU-R BS.775) round one seat. The map
  app does not know the rooms that were set up in the sound app.
- **A file has six channels: L, R, C, LFE, Ls, Rs**, said in the sidecar and tested. The LFE has what the engine's bass
  management takes from the five under 120 Hz, and nothing else.
- **A device with fewer than six channels is refused**, with its name and how many it has: played on two, the surrounds would
  be lost without a word.
- **The level at the listener is a mean of two ears and a sum of speakers**, and the beds' offsets, measured on headphones,
  hold for both.

The sea to the west, 158 degrees wide, a walker 100 m from it who turns right round
(`sound/tests/speakers.rs`, 30 s for each row; dB(A), a dash is silence):

| Facing | Sea from the front | L | R | C | LFE | Ls | Rs | Speakers together | Ears: left, right |
|---|---|---|---|---|---|---|---|---|---|
| 0 | -90 | 50.9 | - | 40.5 | 35.1 | 52.9 | 44.5 | 55.6 | 58.1, 51.9 |
| 45 | -135 | 45.6 | - | - | 33.8 | 53.7 | 49.4 | 55.6 | 57.2, 53.2 |
| 90 | 180 | 22.7 | 22.4 | - | 32.0 | 52.5 | 52.5 | 55.6 | 55.3, 55.3 |
| 135 | 135 | - | 45.6 | - | 32.8 | 49.4 | 53.7 | 55.6 | 53.1, 57.2 |
| 180 | 90 | - | 50.9 | 40.3 | 33.3 | 44.5 | 52.9 | 55.6 | 51.8, 58.2 |
| 225 | 45 | 46.3 | 51.0 | 48.3 | 33.9 | 30.2 | 50.9 | 55.6 | 53.9, 57.7 |
| 270 | 0 | 50.7 | 50.7 | 48.3 | 34.1 | 44.4 | 44.5 | 55.6 | 56.3, 56.2 |
| 315 | -45 | 51.0 | 46.4 | 48.3 | 34.5 | 50.8 | 30.0 | 55.6 | 57.7, 54.0 |

An even wind and the rain are in all five main channels at the same level (39.1 and 34.5 dB(A) each; within 0.1 dB, the test
allows 1). A gull that circles is loudest in C, R, Rs, Ls, L and C in turn, always the speaker nearest to its bearing
(halfway between two, either).

Before the listener and behind them, all channels together, dB(A) (calls 40 m off, 20 s with their pauses):

| | said | Before: ears | speakers | Behind: ears | speakers |
|---|---|---|---|---|---|
| Surf | 56.4 | 56.3 | 55.6 | 55.3 | 55.6 |
| Wood | 55.0 | 54.9 | 54.3 | 53.2 | 54.3 |
| Reeds | 37.9 | 37.7 | 37.2 | 35.2 | 37.2 |
| Stream | 38.7 | 39.0 | 38.5 | 37.2 | 38.5 |
| Wind | 46.1 | 46.1 | 46.1 | 46.1 | 46.1 |
| Rain | 51.3 | 51.3 | 51.3 | 51.3 | 51.3 |
| Gull | | 35.5 | 35.4 | 33.1 | 35.4 |
| Blackbird | | 50.1 | 49.5 | 48.0 | 49.5 |
| Robin | | 48.2 | 46.6 | 45.2 | 46.6 |
| Blue tit | | 38.3 | 39.6 | 35.4 | 39.6 |

So the speakers are within 0.7 dB of the headphones for a bed before the listener (the tests allow 1.5) and within 1.6 dB for
a call (allowed 2). Turning changes nothing in their sum, where a head takes 1 to 3 dB from what is behind it. Unweighted, bass
and all, the wind and the rain agree within 0.3 dB.

**Nothing clips in a gale, since the map's scene has 6 dB of headroom** (`HEADROOM_DECIBELS`): full scale is 120 dB SPL where the
engine's empty scene has 114, on both outputs, so everything plays 6 dB softer at the same volume and every level that is said
still holds. Without it the surf at the water's edge ran into the soft clip (it begins at 0.9), on headphones too. The true peaks
there, in a burst of 60 mm an hour with the sea the wind raises and gusts of 1.6 times the wind:

| Wind, sea | Surf, dB(A) | Headphones, before / with the headroom | 5.1, its LFE | 5.1, the loudest of the five |
|---|---|---|---|---|
| 12 m/s, 3.4 m | 82.9 | 0.51 / 0.26 | 0.56 / 0.28 | 0.19 / 0.10 |
| 17.2 m/s, 5.2 m | 87.7 | 0.88 / 0.44 | 0.98 / 0.49 | 0.32 / 0.16 |
| 20.7 m/s, 6.6 m (the top of a gale) | 90.2 | 1.18 / 0.59 | 1.31 / 0.66 | 0.43 / 0.22 |
| 25 m/s, 8.3 m | 92.7 | 1.57 / 0.79 | 1.74 / 0.87 | 0.57 / 0.29 |
| 30 m/s, 10.4 m | 95.1 | 2.07 / 1.04 | 2.30 / 1.15 | 0.76 / 0.38 |

At 30 m/s the loudest waves are still rounded off. The surf over 2 m of sea is an extrapolation (earshot README).

Not judged: how it sounds in a room, and whether the 140 degrees between the two surrounds leave a hole behind. Without a
calibration of the speakers the level in the room is the amplifier's.

Known gaps of the voices: birds of the sky come only while the map is seen from afar, so **a walker hears no gull** unless one
was called with `spawn`; a kind that comes again in one world begins with the same phrases in the same order; the herring
gull's, frog's and crickets' levels have no published source; nobody hears thunder and falls silent; and whether it sounds
like a wood at dawn has not been judged by ear.

Missing: thunder (the plan's step 5); the speakers as they stand in the listener's own room, their calibration, and a receiver
(AirPlay) to play on; a reed's own sound; a river, a weir and a mouth
(the map has no weir and no fall of water, see the earshot README). The asset folder is the one the app was built from.

## Known gaps

- **A bog:** the cotton heads are white diamonds. Only trees have a shadow. Pascal wants shadows on posts,
  bales, lighthouses and tussocks as well.
- **A path across a field is overgrown**: the generator's ground at a point is the tile's kind, and a path
  is a line over it, so hay stands on the path. It needs the paths in `Grounds`, or the tufts kept off them.
- **A tuft has the occlusion and the blur of what is behind it**, since the plants are not in the depth a pass
  reads ("Passes over the frame"): tall hay standing in front of a wood's shaded floor is darkened at its tips
  as that floor is. Small, and the price of an open field that is open.
- **The mild depth of field wipes the grass out** in the near and far thirds of a close, tilted view (its blur
  is wider than a blade), so it is off from the start since Pascal saw it on the grass (`F` turns it on).
- **The numbers of taste are constants** of `plants.wgsl` and `plants.rs`, not keys of a look file, so
  trying one is a save of the shader in the bench and not a `world {"look": ...}`.
- **A faked scene has no plants**: `faked.rs` makes no field and no shape says a kind of ground. The plants'
  scenarios are of real tiles.
- **A tuft casts no shadow.** By the drawing's light a tree's drawn shadow lies under the grass; by the sun a
  tuft takes the shadow of the ground under it ("The trees' shadows by the sun").
- **Not judged by Pascal yet**, and judged by me on stills only: nothing of the wind's movement was looked at.

## A reed marsh's ground (2026-12-24)

The ground of `TileKind::Marsh` is painted whole in place of the drawing (`marsh_ground` in `water.wgsl`):
pale crossed straw of last year's reed in heaps on the higher ground, mud where it is wetter, shallow still
water in the wettest places, and grass at the edge to other land. Colours are measured on the reed margins of
`docs/sketches/dutch-landscape-tiles.png`. The mesh says how far into the marsh each sample is (`Ground::reed_marsh`,
the blue byte of the vertex attribute `field`). A salt marsh is not one.

A creek that no tide reaches has the pools' water (`still_colour` in `water.look`): it is neither the sea's nor fresh, so
it was left in the drawing's pale blue.

- **Where the water stands is one function for the ground and the reeds** (`marsh_wet` in `shader.wgsl`): a bent
  noise, higher where the ground is below the marsh's level. The reeds leave out the sheaves whose middle is in a
  pool, but for some. Only a marsh tile's own reeds do (its kind number in the plant field has
  `plants::THINNED_OVER_POOLS` added); reed along ditches, ponds and lakes stands as before.
- **The pools are ground, not water**: no waves, no probe says water, and no gameplay knows of them.

Known gaps: the sketches have the clumps mirrored in the pools, and these have no mirror. A pool does not know
where the generator's creeks and ponds are, only the ground's height. From above the reeds still hide most of the
ground between the pools.

### The carr (2026-12-24)

An alder carr is painted whole on the ground (`carr_ground` in `water.wgsl`), after "Elzenbroekbos" of
`docs/sketches/dutch-nature-tiles-set-2.png`: hummocks in still brown water (measured: water 120, 108, 74, a
hummock 139, 125, 75, the damp margin 153, 144, 83), with sedge tussocks and here and there a fern on them
(`Form::Sedge`).

- **One function says where a hummock is** (`carr_level` in `shader.wgsl`), asked by the ground and by the plants,
  so nothing grows in the water. A tussock stands whole or not at all, by its middle.
- **The ground is told a share, not a yes** (`carr.rs`, green of the ground's `field` attribute): a half at the
  carr's edge, none 6 m outside it and all 6 m inside. The water sinks away as the share falls, so the edge is
  hummock land running into the grass or the wood with no line. It runs on under a lake beside it, whose own edge
  is drawn over it; stopped at the water's samples it ended in teeth a metre long.
- **It is ground, not water**: no waves and no reflections, only a soft sheen in patches. Sand and earth in the
  drawing stay (they are redder than green), and a path through a carr is trodden earth, as through grass.
- **A carr block asks for 30% of its places for tufts** (`plants::SEDGE_SLOTS`, `PlantField::slots`), and its
  sedge has broad blades. A place asked for and left empty still costs a tuft's vertices: asking for all of them,
  the carr cost 0.8 ms a frame. Measured (release, this Mac, `--bench-profile --size 2560x1720`, best of 8, old and
  new in turn): `alders-in-a-carr-close-tiles` 3.5 to 4.0 ms, `a-carr-beside-pasture-and-wood-tiles` 4.3 to 4.7 ms.
- **Known gaps.** The water does not mirror the alders, which is most of what makes the sketch's water read as
  water. The roots, the trunks and the round shadow discs are the trees'. A fern is a broader, greener tuft, not
  a frond. A path crosses the water as dry earth; a real one would be a bank or planks.

## The wind over the land (2026-12-24)

The crops, the small plants and the trees move in the map's wind (`wind.rs`). Nothing moves in a calm
(`--wind 0`). Looked at with `windy-wheat-close-tiles`, `windy-wheat-wide-tiles` and `windy-wood-edge-tiles`. The gust
field and a tree's sway are in `wind.wgsl`, which the map's shaders and the pass that casts the trees' shadows are
both built with.

- **One gust field** (`gust_in` in `wind.wgsl`, `gust_at` and `wind_at` in `shader.wgsl`): the wind at a place is 0.55 to 1.5 times the wind at
  10 m, in gusts that travel downwind at 0.8 of it. They are fronts, longer across the wind (130 m) than along it
  (24 m), bent, going evenly from light to dark, their shape changing on the way. The sizes, the lull and the peak
  are by eye; the
  speed follows Finnigan's convection velocity of about 1.8 times the wind at the canopy's top (1979; Dupont and
  others 2010 find 1.5), with the wind at the top of wheat taken as 0.45 of the 10 m wind. They are carried by the
  distance the air has gone (`carried.rs`), so a changed speed does not move them.
- **Waves over a stand** (honami, `wave_at`): Py, de Langre and Moulia (J. Fluid Mech. 568, 2006) measured wheat
  0.68 m tall swinging at 2.0 to 3.0 Hz, the canopy waving at about that rate in any wind, waves 1 to 4 canopy
  heights long, longer in more wind (1.4 m and 3.1 m/s in one record). Here: 0.85 m wheat at 2.2 Hz, waves of
  `h * (1 + 0.6 U_top / (f h))`, held to 1 to 4 heights. A wave is stronger in a gust;
  from 10 m/s the trains break into shorter patches and the crests are bent less (by eye).
- **A bent ear is paler** (`wheat_light`), so gusts and waves are bands of light, and the ground of a crop carries
  the same from where no stem is drawn (`grown_and_built`). By eye. A gust is as much lighter as `gust_shade` says:
  the lull is darker by at most 0.6 of what the gust is lighter, and in little wind the whole of it is weak, full
  from 9 m/s. Grass, meadow and damp land carry the same gusts at a sixth of it (`grass_light`), on the ground and
  on each tuft.
- **How far a plant gives** is by eye: a share of its height, grass the most of a light stem (`wind_lean` in
  `plants.wgsl`), wheat deeper (to 0.7), flowers and reeds as grass, rush, cliff turf and marram less than half,
  tulips a quarter, heather hardly. A short cut stem and straw on the ground hardly or not at all.
- **Trees** bend about the foot of their trunk (`tree_sway` in `wind.wgsl`), at `8 / height` Hz and conifers at
  `6 / height`: read off the open-grown broadleaves and the conifers of the data synthesis "The motion of trees in
  the wind" (Biogeosciences preprint bg-2020-427, figure 2: about 0.8 Hz at 10 m, 0.25 Hz at 30 m). When they move
  is the Beaufort scale's land descriptions: leaves and twigs in constant motion at 3.4 to 5.4 m/s, small branches
  to 7.9, small trees swaying to 10.7, large branches to 13.8, whole trees from 13.9. How far is by eye: the top
  to 13 % of the height (small trees more), and the limbs besides, each after the next, to 11 % of the crown's radius
  (`LIMB_REACH`, a smooth field over the crown, so nothing tears); leaves flutter harder in a strong wind. A conifer gives 0.4 of a broadleaf, the Lombardy poplar bends at its top
  (`Shape::curve`), a willow's strands are carried downwind and swing. At the wood's edge of `windy-wood-edge-tiles` (17.45 pixels a
  metre at 960x640) the edge of whole crowns goes to and fro 0.3 pixels (0.02 m) at 4 m/s, 8 to 16 (0.4 to 0.9 m)
  at 10 and 18 to 30 (1.1 to 1.7 m) at 18.
- **The sun's shadows sway with their crowns** (`count_casters`): the shadow's crown is moved as far as the tree
  shader moves the crown's middle, and the trunk's bends from its foot to there (`trunk_shadow`). The pass is told the
  wind and the time (`PassPlan::in_wind`); a landmark's caster has a growth of -1 and stands still.
- **The drawn shadows sway too** (`vertex_drawn_shadow`): the disc under a tree goes as far as its crown's middle does,
  along the rise of the ground there. Without wind the shader asks nothing.
- **What swings starts its count again after ten swings, not after each** (`swings` in `wind.wgsl`). Other swings go at
  0.8, 1.3 and 1.7 times its rate; begun again after one swing they jumped, so each tree and its shadow gave a jerk
  once every swing (four times the change of a usual frame) until 2026-12-25.

### Decisions that look wrong and are right

- The waves' length is from the wind at 10 m and not from the gust at the place: a length that changes under a
  travelling gust makes the pattern swim.
- A wave too small to see is not asked (`wheat_light`); the gusts stay.
- The front of a gust is bent by two sines and not by noise: every lookup of noise there is paid at each pixel of a
  field (four of them cost 0.2 ms more).

### Known gaps

- A shadow takes its crown's sway but not its limbs' own moving.
- A gust that changes the wind's direction is not made: a new direction turns the pattern about the map's corner,
  and a new speed changes the waves' length, so the small waves (not the gusts) jump ("The weather over time").

## Day and night (2026-12-11)

The map can be lit by the sun at an hour of the day (`sun.rs`). Until an hour is asked for, the light is
the drawing's own, which is a convention of maps and not a sun (from the north-west and 65 degrees high,
where the sun never is at this latitude), and every approved picture is as it was.

- **Where the sun stands is astronomy**: the declination of the day (Cooper 1969) and the altitude and
  azimuth of the astronomical triangle, at 53.1 north (Texel) on the first of June (a choice: the meadows
  flower and the hay stands), with the hour as local solar time, so 12 is the sun due south. Tested against
  the almanac's figures: 60.35 degrees high at noon on the longest day, due east and west at six and
  eighteen at an equinox, a longest day of 16.7 hours (the sun's centre on the horizon, without the air's
  bending of the light).
- **The colour of the direct light is physics**: what the air (Leckner 1978) and a clear country haze
  (Ångström, turbidity 0.1) leave of a beam through the air between (Kasten and Young 1989: 1 atmosphere
  overhead, 38 at the horizon), for three wavelengths that stand for red, green and blue, as shares of
  noon's. It goes to **what is lit**: the lit patch of a crown and the tip of a tuft are mixed with it where
  the drawing mixes with white, and the patch is on the side of the crown the sun is on. It lights only while there
  is a beam (`sun::beam`: none with the sun down, whole from 4°, by eye): the colour of a beam on the horizon is
  orange, and laid on crowns with the sun still under it, it made them orange-brown before sunrise.
- **Light on flat ground at a low sun is not golden**, and the picture does not make it so. The clear-sky
  model of Bird and Riordan (1986, without its absorbers) says what the real sky does: as the direct light
  reddens, the blue sky's share of the light on the ground grows, and the two come out within a twentieth
  of neutral. What is golden in the evening is what faces the sun.
- **How bright the picture is shown is by eye**, and named so (`ADAPTED`, `DUSK`, `NIGHT`, `NIGHT_COLOUR`):
  the light on the ground at noon is a hundred million times a moonless night's and the eye follows nearly
  all of it. The share of noon's light is raised to 0.12; with the sun on the horizon the picture is at
  0.55 of noon's and in the night at 0.42, blue. Only where the twilight ends is real (12 degrees under the
  horizon, the end of nautical twilight). In June at this latitude the sun is never more than 15 degrees
  down, so midnight is nearly night.
- **The whole picture of the world is multiplied by the light's colour** (`Draw::Tint`, one full-screen
  fill that multiplies, before the palette and the scale are drawn), and no shader of the ground, the water
  or the trees changes for it. A share of light is raised to 1/2.2 first (`sun::encoded`), since a colour of
  the picture is an encoded byte: without it the evening's ground came out pink.
- **Seen and set three ways**: `H` in the window and in the bench (an hour later, from noon; shift-`H` the
  drawing's own light), `--hour <0 to 24>` with `--picture`, `world {"hour": 19.5}` and
  `world {"hour": "drawn"}`. A scenario says `hour:`; a snapshot's command carries `--hour`.

### The trees' shadows by the sun (2026-12-12)

With an hour, a tree's shadow is the sun's: it lies away from the sun, as long as the sun is low, on whatever
is there. By the drawing's own light the shadow is the drawing's disc, as before. Timber and birds throw theirs by the
same pass and the same rule, and only by the sun.

- **A pass over the frame, not a mesh.** A shadow is not made of triangles on the ground. After the world is
  drawn and its depth read (the same split as for the occlusion, before the plants), each pixel's point is taken
  from the depth (`fs_shadow` in `passes.wgsl`), and it is in a tree's shadow when the way from it towards the sun
  passes through the crown (an ellipsoid of the crown's radius and half height) or the trunk (an upright cylinder).
  The greatest of all the trees' is kept in a mask, and the compose pass multiplies the colour by the shade where the
  mask says. So a shadow falls on the ground, a dike, the water's bed, a wall and another tree's crown, over the
  sides of chunks, with no heights to look up and nothing made again when the hour changes.
- **A pixel asks the trees of one cell of a grid seen from the sun** (`sun_grid.rs`, since 2026-12-25). Seen along
  the light a shadow has no length: a tree and all its shadow are one silhouette. So the frame's casters (the trees
  asked for, the landmarks, the timber and the birds) are listed in a grid of 2 m cells across the sun's way, by three short
  compute steps (they sway, and the view changes which there are), and a pixel asks the list of its own cell: the
  trees in line with it and the sun. A shadow is looked for down to 3 m under the lower of the foot and the paper
  (`passes::SHADOW_BELOW_THE_FOOT`: the beds of ditches and canals lie under the paper).
- **What is straight and thin is a bar** (`shadow_bar.rs`): a box, straight or leaning, of which the timber's parts and a bird's
  plates are made. Seen from the sun its outline is where three strips cross, and how much of the sun a strip hides is
  the strip's width against the soft edge at that distance. So a rail thinner than the soft edge fades with its distance
  and is then left out, the gaps between rails stay open, and no fence closes to a wall of shade at any hour. The tests
  hold the bars of each part and each bird against the outline of its model
  (`a_part_s_shadow_is_its_own_shape_from_every_side`, `a_bird_casts_the_shadow_of_its_own_shape_…`).
  What it costs (2026-12-25, 2560x1720, the GPU's ms for the grid and the mask, before then after, the least of five
  rounds in turn, load 26 to 93): `thunderstorm-at-dusk-walk-tiles` 1.78 then 1.80, `timber-field-gate-tiles` 0.19 then
  0.32, `timber-wide-tiles` 0.49 then 0.47, `windy-wood-edge-tiles` at 17:00 0.43 then 0.47 and by the drawn light none
  both ways. Over open land with no other caster a bird in the sky asks for the pass: 0.5, and 0.2 of the whole frame.
- **What is under a crown is asked of a second grid, seen from above** (`Grid::above`, 4 m cells), and only on wet ground
  and in dew; on a dry day it is not made. Seen from above only the crowns over a place are in its cell, so each question
  stops at its first whole answer. While one grid served both, a wet pixel had to ask every tree in line with a low sun,
  because any of them could be the one it stood under: 46 at 19:48, 4.4 ms.
  What it cost to learn: until then each tree drew a slanted box as long as its shadow, and every pixel the box
  stood over was shaded, though what it showed lay before the box, beyond it or was the sky. The trees hardly grow
  as the sun sinks (2,325 at noon, 3,551 at 19:48) but the boxes do, and in a walk they lie across the whole
  view: of 395 shadings a pixel 31 could shade it. A depth test on the boxes would have left about 100.
- **A crown is not in its own shadow**, nor a trunk: the tree shader gives them their own tones. A point
  within 1.15 of a crown's size (from when the simpler forms of the ball stood out of it at their corners) or 1.5 of a trunk's radius is left to the tree.
- **The grass takes the shadow of the ground under it**: the plants are not in the depth a pass reads, so a
  tuft gets what the ground behind it on the screen gets. For grass under half a metre the difference is
  less than the shadow's soft edge.
- **The soft edge is the sun's**: the sun is a disc 0.533 degrees across, so the edge of a shadow is soft over
  twice the tangent of its angular radius times its distance from what casts it (`sun::ANGULAR_RADIUS_DEGREES`,
  written in front of the shader), and over a pixel at least. A crown 8 m up casts a noon shadow (the sun 59
  degrees high) with an edge 9 cm soft; at 19:00 (9 degrees) it lands 50 m away, soft over half a metre.
- **How dark is physics, and how much of it is shown is by eye.** The shadow is lit by the sky alone: of
  the light on level ground, the sky's share (`sun::in_shade`, the same clear-sky model as the ground's
  light). At noon that is 0.20 of the red, 0.23 of the green and 0.31 of the blue, so a shadow is darker and
  bluer than the ground round it. As the sun sinks the beam weakens and the shadows fade, and they are gone
  about 3.5 degrees over the horizon (`SHADE_SEEN_FROM`: under a hundredth of a colour is not drawn). Shown is
  half of it (`SHADE_SHOWN`, by eye): at noon a shadow multiplies the colour by 0.74 to 0.79, about as dark as
  the drawing's dark green at a quarter, so the drawn map keeps its light shadows.
- **Trees out of sight cast into it**: a chunk whose trees are off the screen but whose shadows reach in, by
  the tallest thing and the sun, has its shadows asked for and not its trees (`scene::standing_in_sight`).
- **By night there are none**, and none to see in the last minutes before sunset.
- **What it costs** follows the trees in line with the sun, not the length of their shadows. The shadows' passes in
  the walk of `thunderstorm-at-dusk-walk-tiles` beside its wood, 2560x1720, ms, the least of five rounds or more of the
  builds in turn (load 4 to 25), and how often a pixel was shaded or asks a tree now:

  | hour | boxes, ms | a pixel | grid, ms | a pixel |
  |---|---|---|---|---|
  | 12:00 | 1.7 | 12 | 0.2 | 1 |
  | 17:00 | 3.4 | 23 | 0.5 | 2 |
  | 19:24 | 12.1 | 90 | 1.0 | 7 |
  | 19:48, 3.6 degrees up | 47.2 | 395 | 1.5 | 14 |
  | 19:48, a dry day | 46.7 | 395 | 1.5 | 12 |

  From above at noon nothing is dearer (`ao-trees-on-a-dike-tiles`
  0.1 to 0.2 ms of the frame both ways, `grass-at-a-wood-under-the-passes-tiles` 0.4 then 0.2,
  `pasture-round-a-pond-tiles` has no trees); the 70x70 map at 1440x900 0.7 both ways, and at 19:36 3.6 then 0.8.
- **A post thinner than a pixel is not given a pixel's width of shadow** (`Caster::of`). A crown's shadow is
  looked for as wide as its soft edge, half a pixel at least; the same for a post of 15 cm seen at 2 m a pixel drew
  its shadow as a line several times too dark.
- **The check of its cost counts, it does not time**: `a_low_sun_asks_no_pixel_for_many_trees` (`sun_grid.rs`, needs a
  GPU) walks the sun from noon to 19:48 beside a wood, in a walk and from above, and fails when a pixel asks 20
  trees and bars or more in the mean, wet or dry, by a fence too; the pure `a_shadow_has_no_length_in_the_grid_however_low_the_sun` holds the cause. The
  profile's line of a scenario says the count too (`shadow_count.rs`).
- **Checked by** `a_shadow_is_lit_by_the_sky_alone_so_it_is_bluer_and_fades_as_the_sun_sinks` (`sun.rs`),
  `a_sun_that_casts_shadows_is_a_pass_with_both_settings_off_and_the_drawing_s_light_is_not` (`passes.rs`),
  `a_tree_out_of_sight_casts_its_shadow_into_it_from_the_sun_s_side_and_by_night_none_does` (`scene.rs`), and on
  the GPU `the_trees_shadows_lie_away_from_the_sun` (the pasture east of a wood is darker at 16:00 than at 08:00,
  when the sun is as high on the other side). The bench's `evening-sun-on-a-wood-and-a-meadow-tiles` shows the
  long shadows of the wood's trunks and crowns over the meadow.

### Known gaps

- **The drawing's disc shadows are still made and held** for every tree (48 triangles, 6.3 kB, nearly all the
  trees hold), though with an hour they are not drawn. Made by the same pass from the drawing's light
  they would be nothing held.
- **A shadow on the grass is the ground's under it**, not cast on the tufts themselves, and a tuft casts none.
- **The water does not answer the hour** beyond the tint: no light on the waves from the sun's side.
- **No moon, no stars, no lit windows**: the night is the day's picture, darker and blue.
- **The day does not pass by itself**: the hour is set, and the world's clock does not move it.
- **The numbers of the eye are constants of `sun.rs`**, not keys of a look file.
- **Ozone and water vapour are left out** of the model; ozone is what makes the twilight sky blue.
- **Pascal's word (2026-12-11), after stepping round the day in his window: "day/night looks oke to me at lease
  for now".** So the numbers by eye stand until one of the gaps above is taken.

### The ground's shadow by the sun (2026-12-19)

With an hour, the ground casts the sun's shadow too: a cliff on its beach and on the sea in front of it, a dune on its
lee, a dike on the polder behind it at evening. It falls on whatever the pixel shows (ground, water, grass, a crown, a
post) and is drawn into the trees' mask by the greatest of the two, so a point in a tree's shadow and the ground's is
in one shadow and nothing is darkened twice.

- **One rule for any high ground.** A point is in the shadow when the way from it towards the sun meets the ground.
  For each metre of the map the field holds the shadow's top: the highest that the ground on the sun's side stands
  over the place, less the sun's fall over the distance (`S = max over q of H(q) − d · tan(elevation)`), so a point
  is in the shadow when it is under it. The field also holds how far (level) the shadow has come from what casts it,
  for the sun's penumbra, and the water's surface: the depth a pass reads under water is the bed, and what is seen is
  the surface, so the point is taken where the way from the eye meets the surface (`fs_ground_shadow` in
  `passes.wgsl`, `ground_shadow.rs`).
- **Made on the CPU by a sweep, looked up once a pixel.** The field is swept along straight lines away from the sun
  (as Timonen and Westerholm's line sweep, 2010), each line carrying its top and lowering it by the sun's fall a step,
  each texel taking the two lines either side of it: no texel is passed on from a texel, so a long shadow is not
  blurred by being carried. A texel's top is what the lines carry to it from the sun's side, with its own ground, not
  the lines' own ground beside it: across a hollow (the foot of slate's wall) the straight line between the ground of
  two lines stands over the texel's by up to a quarter of the ground's bend over a texel, and shaded a texel in the sun
  (the far mesh's check found one on `slate-headland-tiles` at 8:00). The pass reads four texels of an `Rg32Uint`
  texture (8 bytes a metre: the top as a float; the distance in 8 bits, 16 codes a doubling from 0.25 m to 15 km, each
  4.4 per cent further, which no penumbra shows; the share below in 8; the water's surface in 16) by hand, as integer
  textures are not filtered.
- **A slope takes as much of its own shadow as it turns from the sun** (the coordinator, on round dots with hard
  edges on the downs from above at 17:00: the attached shadows of their small steep steps). The ground but rock has
  no light of the sun of its own, so nothing on the lit side fades to meet a shadow, and a shadow that came on whole
  where the slope turns was a hole. So the sweep carries along each line how far its ground has turned past the sun's
  ray (the sine of the angle its profile along the sun's way makes with the ray) at most since the line was last lit,
  and a texel takes that over the sine of the sun's elevation (`share_of_the_shadow`): Lambert's cosine mirrored past
  the turn, none along the ray, all of it where the ground has turned as far from the sun as level ground faces it. A
  slope a degree past a sun of 15 degrees takes a fifteenth; a dune's lee, a dike's back and a cliff's face, turned
  tens of degrees, take all of it, and what they cast on the ground beyond takes the share of the most turned ground
  on the way, so a cliff's shadow on its beach is whole, with the sun's penumbra for its edge. Rock has its light of
  its own and `rock_lit` leaves on what the pass takes off by the same rule. The lift (`GROUND_LIFT`) and the lit test
  (`LIT_WITHIN`) are each as much of their 0.1 m as the share: with the whole lift a slope that only just turns stays
  lit for its first metres and then came on at a quarter of the shadow at once; and the shadow comes on over the
  lift's height again, not at once at it. Checked by `a_slope_takes_its_own_shadow_as_softly_as_it_turns_from_the_sun`:
  on a sheet falling from a level top, rounding over 20 m into slopes from half the sun's slope to twice it, any two
  neighbouring texels facing the sun alike (by 0.01 in that sine) take shares no more than 0.15 apart, at 8, 17 and
  19 (with the shadow all or nothing 330 pairs at 8:00 were up to a whole shadow apart). From above at 17:00 the downs'
  dots are gone and their slopes shade softly; the Dutch dunes at 19:00 keep their lee shadows.
- **What it costs, measured** (release, this Mac, `--bench-profile --frames 30`, 1440x900, the binary before and after
  run in turn three times, the GPU's time of the frame and its passes together): `chalk-cliff-tiles` 2.60 ms before and
  2.60 to 2.63 after at 14:00, 2.63 and 2.59 to 2.65 at 19:00; `chalk-bluff-tiles` 1.82 and 1.86 to 1.88 at 14:00;
  `dunes-from-the-sea-inland-wide-tiles` 3.02 to 3.05 and 3.03 to 3.05 at 14:00, 3.00 and 3.00 to 3.02 at 19:00;
  `harvested-fields-wide-tiles` (flat but for its ditches) 1.63 to 1.71 and 1.70 to 1.72. The shadow pass itself went
  from 0.01 to 0.02 ms (trees and landmarks) to 0.03 to 0.07, and on the harvested fields to 0.16 to 0.20 (not looked
  into). Ground that casts nothing has no field, and the pass then draws nothing of it. Every approved picture is
  unchanged (`--bench-check`); of the scenarios with an hour, drawn before and after at 1440x900, only
  `chalk-bluff-tiles` (0.08 per cent of its pixels) and the two pocket beaches (0.02) changed at all.
- **What a change costs.** A new hour or tide, or chunks that move the field's place, make it whole: 18 to 20 ms on
  the 30x26 start map (1025 by 897 texels, 7.4 MB) and 100 to 105 ms on 70x70 (2305 by 1921, 35 MB), on the frame's
  thread. An edited chunk sweeps again only the lines through it and uploads only the texels they changed: 2.9 ms for
  one chunk on a field the 70x70 map's size (measured on a field of hills in a test). The field lies over the page's
  chunks, so chunks arriving one by one are edits and not a field made whole each time.
- **Checked by** a pure Rust reference that marches from the point towards the sun every 10 cm over the mesh's own
  surface: on a headland with a 60 m cliff and on dunes at six hours and eight ways of a sun 20 degrees up
  (`a_point_is_in_the_ground_s_shadow_when_the_way_to_the_sun_meets_the_ground`), and on every scenario of the bench
  that has relief at 8:00 and 19:00 (`on_every_scenario_with_relief_...`, with `--include-ignored`), every point the
  march finds clearly in or out of the shadow must be so by the field; a wall's shadow is as long as its height over
  the tangent of the sun's elevation; flat ground casts nothing; a changed chunk makes the field a whole sweep would;
  and on the GPU the sea west of the chalk headland is darker at 9:00 than at 15:00
  (`the_ground_s_shadow_lies_away_from_the_sun_on_the_sea`).

Decisions that look wrong and are right:

- **A field made on the CPU, not a march per pixel.** A march towards the sun in the pass, even over a pyramid of
  maxima, is a loop a pixel every frame (estimated 0.5 ms and more at 1440x900, and more at a low sun); the field is
  one lookup a pixel, and its cost is paid when the sun, the tide or the ground changes, which is rare.
- **A face turned from the sun is shaded by the pass and not darkened twice.** `rock_lit` gives a face its own shade;
  where the ground itself faces from the sun the pass will multiply it by a shadow's colour too, so `rock_lit` leaves
  that much on (`view.ground`). A fold turned to a low sun on a face turned from it is lighter by its fold only
  (`rock_facet_most`), in the shadow as the face is.
- **A point whose four texels are lit is lit, whatever its height.** The ground far off is drawn with cells of up to
  8 m (`terrain::mesh_stride`), whose flat triangles cut under a hill's top or a dike's crest by up to 3 m on the
  bench's scenarios, where the field holds every metre; a lift of up to 0.1 m and 1.5 pixels towards the sun
  (`GROUND_LIFT`, `GROUND_TOWARDS_SUN_PIXELS`, by eye) covers the rest by a shadow's edge. A texel is lit when it takes
  none of the shadow or its top is within up to 0.1 m of its ground (`LIT_WITHIN`, as much of it as the share), as
  the tops between the sweep's lines are interpolated. The far
  mesh's check in the scenarios' test (`the_far_mesh_is_lit_where_its_ground_is`) found this: on the 8 m mesh over lit
  ground 4 of the first 100 points were in a shadow with the lift alone, 1 in 100 of all of them by more than the lift,
  and none now.
- **The downs' lee at 17:00 is in a shadow, softly.** The raised downs' slopes reach 0.41 to 0.47, steeper than a sun
  20-some degrees up, so their lee is in the shadow of their own rise; it was drawn as round dark dots with hard edges,
  and now takes as much of the shadow as each slope turns past the ray. Do not take the share out to make the shadow
  "right": the drawn ground has no light of the sun leading into it.
- **A shadow on water or a crown takes the share of the ground that casts it too.** The share is a stand-in for the
  ground's missing light; a point over the ground in a slope's weak shadow is under the slope's top by no more than
  the slope turns, so it is low (grass, a post's foot), and a cliff's or a dune's shadow takes all of it.

Known gaps: the field is made on the frame's thread, so an hour's change on the 70x70 map holds a frame for 100 ms;
there is no debug view of the field; the lit side of a slope does not darken towards the turn (the ground has no light
of the sun), so a sharp brow still has a step of the share there, as a surface that turns at once does; the turn is
the ground's profile along the sun's way, not its whole facing, so a slope across the sun's way takes its shadow by
its fall along the way alone; the ripples' own light in sand is not taken off in a dune's shadow; the texture is 8
bytes a metre of the held chunks' box.

## The weather over time (2026-12-25)

The weather is one state worked out for a moment: `weather_at(Moment { seed, day, hour }, &pins)` (`weather/`), pure
and without allocating. Wind (speed, direction, gustiness), cloud (cover, base, layered or heaped), rain (and how
showery), the air's temperature and humidity come from the kind of day; how far one sees, the fog, the dew and the
wet of the land follow from those, each in its own function. Everything drawn reads that one state. This is step 1 of
`docs/realistic-weather-plan.md`; fog ("Fog and mist") and dew ("Morning dew") are drawn from it. Showers are
drawn ("Showers and wet ground") and gusts are heard as gusty as it says ("Sound"); the drawn gusts do not follow
the gustiness yet, and heaped cloud is told and forecast and not yet drawn.

- **Five kinds of day**, a file each in `weather/kinds/`: a calm day under a high, a passing depression, a showery
  westerly, sea fog, and a hot, humid day ("The thunderstorm"). `sequence.rs` says which follows which, in spells. A map's first day is always a high, so the
  window opens on fair weather. Days are joined over the three hours round midnight.
- **In the window it goes on by itself** with the day's clock, from the map's seed, and stands when the clock stands
  (then only the land dries). A map started again starts its weather again.
- **A hand holds a value** (a pin) until it is let go, and the rest follows the day, what is worked out from the held
  value included. `K` holds the cover, the wind's keys the wind, `X` lets go of all of it. The same from the `world` tool
  (every value by its name, `release`, `weather_seed`, `weather_day`) and the command line (`--wind`, `--weather`,
  `--pin temperature=9,humidity=1`, `--weather-at seed,day,hour`).
- **A forecast** as text: `atrium-map --seed 2 --forecast 7`, or `world {"forecast": 24}`.
- **A picture, a headless world and a bench scenario hold all of it** (`Pins::plain`), so what they drew before is what
  they draw. A scenario asks for the model with `weather-at:`; `--bench-day <scenario> <folder>` draws a whole day
  passing over one.
- **The checks are over many days** (`weather/tests.rs`): forty seeds, thirty days, every hour. Every value is within its
  range, there is no rain from an open sky, no fog in a wind or in dry air, no dew under cloud, in wind or in the
  afternoon, and no jump from an hour to the next or over midnight.

| what | figure | source |
|---|---|---|
| Warmth of the days | June at De Kooy (Den Helder), 1991 to 2020: 18.5 at most, 15.2 mean, 11.8 at least, humidity 79 % | [climate table](https://en.wikipedia.org/wiki/Den_Helder) |
| Dew point | Magnus with 17.62 and 243.12 (Sonntag 1990) | [Dew point](https://en.wikipedia.org/wiki/Dew_point) |
| Height of the cloud base | 125 m for each degree between the air and its dew point (Espy) | [Lifted condensation level](https://en.wikipedia.org/wiki/Lifted_condensation_level) |
| How far one sees in clear air | 192.3 - 41.5 ln(RH) km (FRAM) | [FOGDEW 2010-112](https://meetingorganizer.copernicus.org/FOGDEW2010/FOGDEW2010-112-1.pdf), [AMS 113177](https://ams.confex.com/ams/pdfpapers/113177.pdf) |
| Extinction from it | 3.912 / visibility (Koschmieder, a contrast of 2 %) | `docs/realistic-weather-research.md` |

**By eye**: the course and hours of each kind of day, how often each comes and what follows it, the gustiness, how
fog thickens towards the dew point (`fog.rs`) and how high it stands (the dew's: "Morning dew"). The sun stays at the first of June, so
the temperatures are June's whatever the day's number.

### Decisions that look wrong and are right

- **What moves with the wind is carried by a distance added up, not by wind times the clock** (`carried.rs`): the
  clouds, the gusts, the sea's phase and a storm's foam. Times the clock, a wind that changes a little moves
  everything by a lot, the more the longer the app has run. For a wind that never changed it is exactly the old
  product, which is why no approved picture moved.
- **The drawn wind follows in steps of 0.1 m/s and a degree** (`Screen::follow_the_wind`), because each new wind makes
  the sea's tables and, when it turns, the shelter of the map again (on the worker: "What never runs on the frame's
  thread"). A wind set by hand is drawn exactly.
- **A pattern with a direction or a length turns and stretches about the middle of the view.** Something has to
  stand still when the pattern itself changes; far from there it slides.
- **No cloud stands before the map**: with a base under 900 m the clouds are seen from no higher an eye
  (`KEPT_CLEAR_METRES`). A real base of 200 m would hide the map from most views.
- **A dry overcast is drawn darker than a drizzle** (the approved pictures, "Rain"), so the light rises a little as
  the first rain comes. It is spread over the first 0.2 mm/h, so nothing jumps.
- **The clouds' shade fades in over the first ten degrees of the sun's height** (`SHADE_WHOLE_FROM`). It was nothing
  by night and whole from the first ray, so in a day that passes a covered sky went a fifth darker in one frame at
  sunrise and back at sunset.
- **Dew and wetness are added up again from the evening before at every step**, not kept: a moment gives the same
  weather whichever way the clock came to it. All of it is some 0.02 to 0.07 ms a step. In the window alone the land keeps what it has once a hand holds the rain.

**Cost**: none that shows. Before and after, run in turn, best of nine, 2560x1720: `pasture-close-tiles` 2.8 and
2.8 ms a frame, `clouds-over-mixed-land-tiles` 12.7 and 12.7, `sea-bay-tiles-8ms` 15.9 and 15.8 (the machine loaded by
other work, 7 to 100).

### Known gaps

- The seasons do not change it. No snow, frost or hail.
- At an hour a second the clouds go slower than the weather ("Showers and wet ground").
- Driven by the tests, the tool and `--bench-day` only: nobody has watched it run in the window.
- Wheat's small waves are laid anew at each step of the wind, and the surf's rows shift a little as the period changes.

## What never runs on the frame's thread (2026-12-25)

**Nothing slower than half a millisecond runs on the frame's thread because the clock or the weather moved.** Such a
map is made by one worker thread (`derived.rs`) from a snapshot of its inputs; the one made before stays in use until
the new one is ready; and the swap is one cheap upload. Each says its inputs as a key (the revision of the chunks and
what the clock or the weather gives), so it is never made again when they did not change, and `derived::ask` decides,
with no doing in it, when a new one is asked for: the inputs have moved by a step that shows and none is being made.
With no worker (pictures, the bench, the headless tools, a window's own `screenshot`) the same code makes each on the
spot for exactly its inputs, so approved pictures do not depend on any of it.

| map | a new one when | on the worker, 100x100 map | swapped in by |
|---|---|---|---|
| ground's shadow (`ground_shadow.rs`) | the sun 0.25 degrees on, the tide 0.05 m, a chunk | 110 to 190 ms (swept on half the cores) | a copy on the GPU from a buffer the worker filled |
| shelter from the wind (`shelter.rs`) | the wind 2 degrees round, a chunk | 5 ms | blended over a second, 30 steps of 64 kB |
| dew's shade (`dew_shade.rs`) | the next quarter hour, a chunk | 22 to 47 ms | a write of one byte a place |
| fog's ground (`fog_field.rs`) | the tide 0.25 m, a chunk | 49 ms | a write |
| day panel's picture (`day_panel_svg.rs`) | what it says changes | 2 ms | a small write |
| land past the map (`surroundings/`), walking only | the chunks, the rim, the seed, the sea's colour | 13 to 18 ms on a 20x16 map, a larger one not measured | a new vertex buffer |

The ground's shadow was the large one, and nobody had it on a list: the sun moves every frame of a running clock and
the field was compared with it exactly, so it was made whole on the frame's thread every frame, 450 ms on a 100x100
map (a median frame of 300 ms with the clock at an hour a second). A sun far from the one a field was made for (10
degrees: the evening's, at dawn) draws none until the new one is there. At an hour a second the sun goes 2 to 3
degrees while one field is swept, so the shadows step rather than glide; only the shelter is blended, because a second
field of the ground's shadow is another 40 MB or so of texture and another read a pixel.

**Measuring.** `atrium-map --bench-hitch <scenario>|dutch|chalk|cornish [--start 100x100] [--hours 0..24] [--speed 1]
[--walk | --zoom] [--day <seed>,<day>]` runs the day's clock over it without a window, 60 frames a second in real time, and
says each frame's time on the frame's thread, what ran in it (`frame_spans.rs`: name a new part there), the
slowest frames, and how often a chunk in sight had coarser ground than asked, its mesh still being made. `--zoom` goes from
where the camera opens down to the ground and up again: from map height on 100x100 in six seconds the ground's meshes take
0.05 ms a frame, a chunk is at most one level too coarse (cells of 12 pixels for 6), for at most 2 frames, and the slowest
frames are what they were.

## Morning dew (2026-12-25)

Dew falls on a clear calm night and the sun and the dry morning air take it off (`weather/dew.rs`), and the pass over
the frame draws it (`dew.wgsl`, in `passes.wgsl`'s compose): a pale grey-silver sheen on grass and low plants, glints
of drops toward a low sun, and, walking, a faint white patch round the point straight opposite the sun (the
heiligenschein round the walker's own head shadow).

- **The amount** is followed from the evening before, twice: for ground in the sun and for ground in shadow
  (`dew` and `shade_dew`, both pinnable; a held `dew` is held in shade too). Night: it falls for each degree the grass is
  under the dew point, the grass being up to 5 degrees colder than the air under a clear sky in a calm. Day: the sun dries
  what it warms beyond what the ground radiates away, and the air takes a little for each degree over its dew point,
  which is all that shade has. Over forty seeds, 388 of 392 clear calm nights give 0.05 mm or more at sunrise, 0.17 mm on
  average; the sun has it gone within about three hours of rising; shade keeps it for some hours longer.
- **Where it lies** is told by the colour of each pixel: green and olive of a middling brightness is grass and low
  plants; sand, paths, soil, rock and water are not. The hour's light tint is divided out first.
- **Under a tree and on it** there is none: the pass that casts the trees' shadows writes a second channel, where the sky
  is hidden (the mask is `Rg8Unorm`), from the grid of crowns seen from above. With dew it runs even when the sun casts no
  shadow.
- **After sunrise it goes by how long the sun has been on a place** (`dew_shade.rs`), not by the shadow of this moment:
  a shadow's edge moves tens of metres while the dew dries. Every quarter hour of the day the crowns' shadows of each
  quarter hour since sunrise (four hours at most) are stamped on a grid of 4 m, each weighted by the sun's strength,
  and smoothed over its eight neighbours. A 15 m tree's shade is then a soft band over 20 m and more, and the stripes
  between trunks are gone (tests). The pass reads the share of the sun lost and mixes the two amounts by it.
- **The sheen** is mixed in Oklab: the grass's own colour, paler by `dew_lighten`, less green and greyer by
  `dew_less_green` and `dew_greyer`. It scales each pixel's colour and keeps its hue's side, so the ground's patches
  stay and it never turns blue.
- **Glints** are on the tips of blades and tufts, warm at a low sun, most faint and a few bright, and only where the
  eye looks near the sun's mirrored ray or straight away from the sun.
- **Cost**: without dew nothing: the compose pass is a shader of its own for a frame with dew (`fs_compose_dew`), as asking a
  number of the uniform cost a dry frame 0.04 ms. With it, ms of that pass at 2560x1720, least of three rounds or more, 2026-12-26:

  | scenario | before | now | now, with no dew |
  |---|---|---|---|
  | `dew-on-tufts-at-sunrise-tiles` | 0.75 | 0.43 | 0.24 |
  | `dew-on-a-pasture-at-sunrise-tiles` | 0.71 | 0.41 | 0.25 |
  | `dew-and-ground-fog-at-sunrise-tiles` | 1.02 | 0.63 | 0.42 |

  A dewy frame is cheaper than a dry one was (0.53 on the tufts), but **the dew's own 0.2 is over the 0.1 that was asked**. What is
  left is the look, and no one thing: about 0.08 for the glints (which drop a pixel has, and whether it is a tip), 0.07 for
  where the dew lies and its patches, 0.04 for the sheen's Oklab. Tried and no gain (0.01 ms or less): a table for the Oklab,
  a square for the 2.2 curve of the colours, multiplications for the powers.
  Most of what went was not the dew's but the lighthouses' ("By day the lighthouses cost nothing").
  The shade grid is made on the CPU, 22 to 47 ms on a 100x100 map, once a quarter hour of the day and only while
  shade and sun have different dew (mornings), on the worker ("What never runs on the frame's thread").

| what | figure | source |
|---|---|---|
| Dew on grass | 0.14 +- 0.12 mm a night on temperate grasslands, 0.5 to 0.6 the most measured | [HESS 23, 1179 (2019)](https://hess.copernicus.org/articles/23/1179/2019/) |
| Dew in a Dutch year | 37 mm on grass at Wageningen, against 830 of rain; 0.8 mm a night the theoretical most | [Jacobs and others](https://studio.m-anage.com/ams/pdfpapers/109491.pdf) |
| How often | 250 nights a year with over 0.05 mm at Wageningen (the abstract as a search gave it, the paper not read) | [Jacobs and others, 2006](https://doi.org/10.1029/2005WR004055) |
| Gone after sunrise | tropical grassland's dew ends about 2 h after sunrise (no figure for a Dutch summer morning found) | HESS 2019 |
| Heiligenschein | a bright spot round the shadow of one's head on dewy grass, the drops as lenses | [Wikipedia](https://en.wikipedia.org/wiki/Heiligenschein) |

**By eye**: how much colder than the air the grass gets (5 degrees in a clear calm; search summaries give 1 to 6, no
page could be read to settle it), the wind from which it no longer cools, the rate of fall and its most, how fast the air takes dew, the
sheen's strength, the glints' density, brightness and lobes, the glow's width and strength (`frame.look`), the colour
test for grass, how long the drying takes (1 to 3 hours is what was asked for).

### Decisions that look wrong and are right

- **The dew is drawn over the finished frame and not in the plants' and ground's shaders.** Only there are the
  shadows known (the trees' are drawn into a mask after the world), and dew must stay in them. The price is that the
  material is read from the colour and not from what the ground's shader knows of the place.
- **The shade is worked out on the CPU** and not read from the shadow mask: the mask knows only this moment, and
  only what is on screen.
- **A tip is found in the picture** (a pixel that stands out from those two to each side, and the one above it less):
  the plants are drawn after the depth the passes read is taken.
- **Glints are placed by world cells**, so moving the eye changes which show, and none is drawn where a pixel is wider
  than a few centimetres.
- **The glow is on all dewy grass at that angle**, though the walker casts no shadow to stand in its middle.

### Known gaps

- Grass-coloured things that are not grass (a painted hull, a moss-green wall) would get the sheen; straw-yellow grass
  and heather in flower get little or none.
- The shade grid takes the ground level under each tree and leaves out the ground's own shadow (cliffs, dikes), so
  those keep no dew longer. Making it takes a frame's time or more on a big map; on a fast clock that shows.
- Glints may show on any thin light or dark thing on grass, not only on tips.
- No crown mask without an hour (the drawing's own light), so crowns take the sheen in a picture with pinned dew and no
  `hour`.
- Not built: tracks where dew was brushed off, drops on webs. The sheen is the same at any angle.
- A fog lies over it (`dew-and-ground-fog-at-sunrise-tiles`): the sheen and glints are dimmed by the fog in front of
  them and the glints by the sun the fog takes as well. The ditch does not show as a ribbon of its own in that view.

## Weather and clouds (2026-12-24)

The cloud cover goes from 0 to 1 and the rain is in millimetres an hour (`weather/state.rs`). They are held
with `K` (`--weather 0.45,0` for the window and a picture, `cloud_cover` and `rain` for the `world` and `bench`
tools, `weather:` in a scenario), with how wet the land is beside them ("Rain"). Without that a picture has a clear
sky, which draws what was drawn before there was weather, and the window the day's own ("The weather over time").

**The clouds** are three octaves of value noise in world metres at the cloud base (`clouds.rs`, made once into a picture of 1024 by 1024 that
repeats, the broad part every 54 km and the fine every 11 km, and read by `cloud.wgsl`), over a threshold taken from the noise's own spread so that the share of the sky
that is cloud is the cover asked for. They drift with the wind, the fine octaves a little across it, so a cloud
changes shape as it goes. A change of wind or cover writes a few numbers: the picture stays.

- **The shadow** falls where the sun puts it: every surface follows the way to the sun up to the base and asks
  there (`under_the_clouds` in `shader.wgsl`; the passes over the frame for the ground's shadow mask). It takes
  the direct sun and leaves the sky's light, so a cloud's shadow has the colour of a tree's. None at night.
- **A sky that rains is one even layer** (`Weather::one_layer`, `sky.rs` `under_a_layer`), from the horizon up: stratus,
  which drizzles, is a "generally grey cloud layer with a fairly uniform base", and nimbostratus is "thick enough
  throughout to blot out the Sun" (WMO Cloud Atlas, [stratus](https://cloudatlas.wmo.int/en/stratus-st.html),
  [nimbostratus](https://cloudatlas.wmo.int/en/nimbostratus-ns.html)). A shower and a thunderstorm are neither and keep
  their clouds. The test: over 7 hours, 6 rains from 0.2 to 30 mm/h and 3 covers the brightness of the sky differs by
  less than 2 % from place to place, and by more than 15 % under broken cloud and showers.
- **From 6 oktas the sky closes**: by 0.98 cover the separate shadows are gone, the sun's light is taken all
  over and the walls' and slopes' shading flattens.
- **The clouds are seen** in the sky of a walk, and from an eye above their base, thin (0.22), over the land
  and the paper (the compose pass; `cloud_in_the_sky` and `cloud_over_the_land` in `frame.look`). Between, a
  map view at 30 to 900 m, nothing of them is drawn: what is looked at is never behind a cloud.

| what | figure | source |
|---|---|---|
| Cloud cover in oktas | scattered 3 to 4, broken 5 to 7, overcast 8 | [Met Office](https://weather.metoffice.gov.uk/guides/observations/how-we-measure-cloud), [Okta](https://en.wikipedia.org/wiki/Okta) |
| Fair-weather cumulus | base near the height air must rise to condense; size and spacing follow the boundary layer's eddies | [Öktem and Romps 2021](https://www.romps.berkeley.edu/papers/pubdata/2020/climatology/20climatology.pdf); one case at Cabauw, base about 1300 m, cover 0.3 to 0.7 ([arXiv 2208.05247](https://arxiv.org/pdf/2208.05247)) |
| Light under an overcast sky | 1 − 0.75 (N/8)^3.4 of a clear sky's, so a quarter at 8 oktas | Kasten and Czeplak 1980, as quoted by [White Rose 110263](https://eprints.whiterose.ac.uk/110263/1/clearsky_uk_R2_clean.pdf) |
| Light in a cumulus' shadow | about 30 % less in one measured case, up to about 75 % with only the sky's light | [arXiv 2307.06980](https://arxiv.org/pdf/2307.06980) |
| Drift of low cumulus | with the wind at cloud base or somewhat slower; the wind at 10 m is slowed by the ground | [measurement](https://scilit.com/publications/1b287b184b82fb133a910a2a3077785c), [ECMWF](https://confluence.ecmwf.int/x/VuVcEw) |

**By eye**: the base of 900 m of a weather set by hand (within the usual 600 to 1500 m), the noise's sizes (clouds about half to one
kilometre), the drift at 1.5 times the wind at 10 m, the speed they change shape, the softness of a shadow's
edge (about 40 m), the overcast's cool tint and how dark and how solid the clouds are seen.

**The picture casts the computed noise's shadows** (measured 2026-12-25, after the four cloud pictures looked
nearly unshadowed). At a cover of 0.45, over 20 moments and 900 places, the picture against the noise worked out
in full: 44.8 % of the sun lost against 44.6 %, an edge 74 m wide against 70 m (the fray's cells are 110 m and
were 100), the same spread for a picture's worth of ground (860 by 600 m: a twentieth of them have none, half
have 42 % or less). In the GPU's own pictures over 192 moments, 47.1 % of the ground is shadowed against 48.1 %
in a build from before, and the shadow takes the same 24 % of the light (25 % at most). So the four redrawn
pictures show other places of the same clouds, and with so few clouds in view one picture says little.
`the_baked_clouds_cast_the_shadows_the_computed_ones_did` keeps it so.

**Cost.** Worked out at every pixel (three noises), the clouds cost 0.4 to 0.9 ms more than a clear sky at
2560x1720; read from the picture they cost 0.1 to 0.3 ms of that back in a close view or a walk and 0.8 ms in a
900 m view (this Mac, `--picture --timings`, the two builds run in turn, least of 7). Against a clear sky in the same build they
cost 0.2 ms at 900 m, 0.06 ms close and 0.17 ms in a walk (2026-12-25, a cover of 0.45, least of 9). Per vertex was not taken:
the trees, plants, ground and water have each their own vertices, and a crown's or a far chunk's are too far
apart for a shadow's edge.

**Known gaps.** A
tile just painted is flat and unclouded until its chunk is redrawn. A raining sky is as bright at the horizon as overhead:
the CIE's overcast sky is three times as bright overhead ([CIE](https://cie.co.at/node/4086)), and that is not drawn. The clouds seen are one flat layer: toward the horizon they are streaks, not
heaps.

## Land past the map's edge, and the haze of a walk (2026-12-26)

In a walk the land and the sea go on past the map to the horizon, each thing paler and bluer by the air before it. It is
the first round of the look after Manor Lords (`docs/work-queue.md`): painted, with real light, at real size. Pascal saw
the pictures and the bench window and had it merged. Scenarios: `far-view-over-a-polder-walk-tiles`,
`far-view-along-the-dunes-walk-tiles`, `far-view-over-chalk-downs-walk-tiles`, `far-view-of-cornish-headlands-walk-tiles`.

**The land** (`surroundings/`) is a function of the map's seed, its rim and the heights there:

- **What stands along a side goes on past it** (`land.rs`, `ground.rs`): straight on for 90 m, then fields and woods in lots
  of 110 to 390 m, their kinds taken from the rim that way. The near edge follows the map's surface at every bend.
- **The country is told by the rim's kinds** (`country.rs`): slate gives Cornwall's plateau and hills, chalk gives downs and a
  low weald, anything else is low country. **A polder gets no hills.** The hills' heights are of real places, named there.
- **The coast goes on in its own line** (`shore.rs`, `coast.rs`), as a strip of its own out to 13 km: beach and foredune, or a
  cliff. The grid's cells are far too wide for a beach.
- **Woods, hedges, rows of trees and villages** (`stands.rs`) out to 9 km: over a flat horizon they are all there is to see.
- **The ground curves away**, with the usual bending of light, out to 40 km.

**The haze** is Koschmieder's law in `passes.wgsl`: a thing keeps `exp(-3.912 d / V)` of its own and takes the horizon's
colour for the rest. `V` is **the weather's own visibility** (`haze.rs`), so there is no second number for it: 22 km at a
humidity of 60 %, 47 km at 33 %. It takes out more blue than red, so far land goes blue before it goes pale.
`frame.look`'s `haze_visibility` (10 km) is only the haziest this clear air gets; what a damper day adds lies near the
ground and is the fog's ("Fog and mist"), and the two together are the weather's number. A walk always runs the passes for it.

| haze at | 300 m | 600 m | 1 km | 3 km | 8 km |
|---|---|---|---|---|---|
| V = 10 km | 11 % | 21 % | 32 % | 69 % | 96 % |
| V = 22 km | 5 % | 10 % | 16 % | 41 % | 76 % |
| V = 47 km | 2 % | 5 % | 8 % | 22 % | 49 % |

| what | figure | source |
|---|---|---|
| Horizon | 3.86 km times the root of the eye's height in metres: 5.3 km from 1.9 m, 17 from 20 m, 30 from 60 m | [Young, San Diego State University](https://aty.sdsu.edu/explain/atmos_refr/horizon.html) |
| Lost to sight | at 2 % contrast | Koschmieder 1924, [WMO guide](https://old.wmo.int/extranet/pages/prog/www/IMOP/publications/CIMO-Guide/Prelim_2018_ed/8_I_9_en_MR_tc.pdf) |
| Haze by colour | (wavelength / 0.55 um)^-q, q 1.3 from 6 to 50 km seen, 1.6 over it: red 0.87, green 1, blue 1.25 | Kruse, as given by [Kim, McArthur and Korevaar 2001](https://www.ece.mcmaster.ca/~hranilovic/woc/resources/local/spie2000b.pdf) |
| Far land takes the sky's colour | the air between adds its own scattered light | [AMS glossary](https://glossary.ametsoc.org/wiki/Aerial_perspective) |

By eye: the tones, the lots' sizes, how far the coasts swing, how much of the sun's modelling far land takes
(`FAR_MODELLED`), its patches (`FAR_PATCH`), the sea's tone (`surroundings_sea`).

**Cost**: about 0.1 ms a frame at 2560x1720, and no scene's frame got slower (seven scenes, the least of four rounds before
and after). One mesh of 79,000 to 135,000 triangles, made on the worker ("What never runs on the frame's thread"). From
above it is neither made nor drawn, and the two scenes looked at from above came out byte for byte the same.

**Checked** (`surroundings/tests.rs`): no hole against the map's edge, nothing over the map's own land, and past each side
the kinds along it, on 375 maps (three coasts; forty seeds at three sizes, and only five at 100x100). That test is ignored
for its length; the everyday one takes nine small maps.

### Decisions that look wrong and are right

- **The map's own far side hardly pales.** It is 120 to 340 m off in the four scenarios, where clear air takes 2 to 6 %. No
  haze was added to make up for it: depth comes from what stands kilometres off, from a higher spot, or from a hazier day.
- **The coast is not carried straight out from the map's middle.** It was, and turned off its own line by up to 45 degrees, so
  that a walker on a beach saw land reach out into the sea.
- **A wood that is not the rim's own going on begins 420 m out** (`WOODS_FROM`): nearer, a flat wall of crowns stands beside the
  map's own trees and is seen to be one.
- **Parts of the ground hang down 12 m where they meet** (`HEM`), and the near edge lies 5 cm under the surface: without them
  slivers of sky showed along the joints.
- **Kruse's rule for under 6 km is left out**: the paper that gives it says it may be wrong, and a mist is the fog's, and grey.
- **A side whose way out crosses the outline** (a hole, a deep bay) has no land past it.

### Known gaps

- The nearest land past the edge is flat patches with straight edges, bare of plants, so the map's edge still shows close by.
- Far things throw no shadow.
- The far sea is one flat tone; the living sea ends at the map's edge.
- From low ground one near ridge often hides all that lies behind it (the chalk and Cornish scenarios).

## Fog and mist (2026-12-25)

Step 2 of `docs/realistic-weather-plan.md`. A fog is a layer that lies on the ground, drawn for every pixel in the
pass that composes the frame, so it is the same for land, water, trees, models and birds, from above and in a walk.
The damp's haze (humid air that is not a fog) goes the same way; a walk's clear haze and the rain's are the passes' own
("Land past the map's edge, and the haze of a walk", "Rain").

- **One rule** (`fog.rs`, `fog.wgsl`): what is seen through air of optical depth `τ` keeps `exp(-τ)` of its own
  colour and is the air's colour for the rest; air in which one sees `V` metres takes `3.912 / V` a metre.
- **The layer**: density `exp(-height / depth)` over the ground, `depth` being the weather's fog depth: a thin fog has
  most of its water at the ground (SOFOG3D). The integral
  along a straight way is closed, so nothing is marched; one bank is taken for a whole way, where it is nearest the
  ground.
  Seen down through 15 m of fog of 200 m, about a quarter of the contrast is lost.
- **It lies first and deepest where the ground is low and wet** (`fog_field.rs`, `fog::on`). At Cabauw a radiation fog begins as
  "shallow patches of mist forming along the ground and in the small waterways", and had been under half a metre high for
  two hours when it reached 2 m (Izett and others 2019). So the field has, every 4 m, the ground and the water's surface
  smoothed over some tens of metres, and how low and wet the ground is: 1 on water, in a ditch and 0.6 m under what lies
  round it, a half on a pasture's clay, less on what drains faster. The fog is denser and deeper with it, and a thin or a
  shallow one keeps off the dry ground: over a ditch it has more than 2.5 times the fog of the pasture beside it, and the
  more fog there is the less the ground tells. `a_fog_lies_first_and_deepest_on_low_wet_ground_and_evens_out_as_it_thickens`
  and `a_dike_stands_over_the_smoothed_ground_and_a_ditch_under_it` hold it. The field is made when there is a fog, off the
  frame's thread, and again when a chunk or the tide changes: 1.1 ms for 9 chunks, 2.5 ms for 17.
- **Only a little uneven**: the clouds' noise, drifting by the distance the air has gone (`carried.rs`), moves the density by
  30 % and the height by 20 % either way at most.
- **Sea fog is a bank with a top and a front** the wind brings in. It is as dense up to near its top as at the ground, and falls
  to nothing over the last 15 % of its height (SOFOG3D); its top is level, measured from the sea, so a headland stands out
  of it. The front lies across the wind, `fog_front` metres downwind past the middle of the map's coast; the weather's
  `sea_fog` says it is one. The front is as wide as 0.3 of the height, and billows by 0.8 of it. The share of a way
  behind the front is worked out, so it stands as a wall without steps along the way.
- **The sun** loses the share the fog above a surface takes, so shadows soften with it.
- **The colour** is pale by day and in the twilight, whatever lies under it: fog scatters light. It takes a little of
  the hour's colour, warm towards a low sun and cool away, and not its dimness; only in the night is it as dark as
  the land.
- **When** (`weather/fog.rs`): a radiation fog is thickest just after sunrise and lifts over some hours, faster under a
  higher sun; a sea fog stays while its air keeps coming. A radiation fog begins on the ground, 0.8 m high, and is
  twice as high after each hour and a half, until it is as high as the breeze would have it.
- **To see the cause**: `--debug fog`, or `world {"debug": "fog"}`, draws the optical depth in false colour (black
  none, blue 0.1, green 0.3, yellow 1, red 3).

| what | figure | rests on |
|---|---|---|
| Extinction from visibility | 3.912 / V | Koschmieder, `docs/realistic-weather-research.md` |
| Fog, and its densest | under 1000 m seen (the meteorological meaning); 100 m here | the research file |
| Ground fog from tens of centimetres deep | `FIRST_DEPTH` 0.8 m | [Fog](https://en.wikipedia.org/wiki/Fog) |
| Where a ground fog begins | over the ground and the ditches, under 0.5 m high for two hours before it is at 2 m, 10 to 20 m in the end | [Izett and others 2019](https://link.springer.com/10.1007/s10546-019-00462-3), Cabauw |
| Where it is thickest | in valleys and over calm water | [US National Weather Service](https://www.weather.gov/safety/fog-radiation) |
| A thin fog's profile, and a deep one's top | most water at the ground under 50 m; a top at 255 m whose water falls from 215 m on: 15 % (`TOP_FALLS`) | [SOFOG3D, ACP 25, 6539, 2025](https://acp.copernicus.org/articles/25/6539/2025/) |
| How high a sea fog is | 50 to 100 m, with a very sharp top | [WMO Cloud Atlas, Jersey](https://cloudatlas.wmo.int/en/imgviewer-5076.txt) |
| How wide a sea bank's front is | `FRONT_SOFT`, `FRONT_BILLOWS`: shares of its height, as the eddies of a mixed layer are as large as it is high | reasoned and by eye; **no source found** |
| How fast it deepens, how deep it gets, when it lifts | `DOUBLES_HOURS`, `depth`, `BURNS_OFF_HOURS` | by eye |
| How much denser and deeper over low ground and water, how far off dry ground it keeps, how low is lowest, how wet a soil is | `fog_low`, `DEEPER`, `fog_off_dry_ground`, `LOWEST`, `ORDINARY_DRAINS` | by eye |
| Sun's height for low and high colours, the colours, tint, height of the damp's haze | `frame.look`, `LOW_SUN` | by eye |
| Sizes of banks, how uneven they are, how far the front wanders, the reach of the smoothing | `fog.wgsl`, `fog_field.rs` | by eye |

### Decisions that look wrong and are right

- **The air is measured to the plants, the other passes are not** (`air_depth` in `passes.wgsl`). They take a tuft
  for its ground; with a fog that drew a reed against the sky in the sky's colour, so the whole near field vanished
  into the fog. The samples' depth is kept after the plants only walking in a fog: from above a tuft is
  as far off as its ground to within a metre or two.
- **The sky through the fog is mixed with a third of the bank it looks into**: along the long way up the banks even
  out, and with the whole of the noise the sky had streaks.
- **The noise hardly shows, and more of it is wrong.** It once went from nothing to 2.2 times the fog, so it, and not the land,
  said where the fog lay: blobs across the ditches. What is uneven about a fog is mostly the ground.
- **A dike is cut down before the ground is smoothed** (`RIDGES_CUT`). A plain mean stands higher beside a dike than the field
  does, which made the dike's foot a hollow, with a band of fog along it.
- **The fog on the way counts with the ground half way as well as at its end** (`FOG_LOCAL`), beyond 20 m. With the end's alone
  a ditch far off fogged the whole way to it.
- **A shallow fog has smaller banks** than a deep one.
- **A metre or two of fog hardly shows from straight above**, and it is not made to: the picture of it
  (`ground-fog-on-a-polder-before-sunrise-tiles`) looks across the fields, as a photograph does.
- **One bank and one share behind the front for a whole way**, at the middle of its part near the ground, and no
  noise is read where the depth could not be seen.
- **The fog's ground is filtered from a 16 bit texture and its water widened by a cell**, one sample instead of four
  loads, and no dry value leaks into the surface at a shore.

### Cost

2560x1720, `--bench-profile --frames 60`, old (look-all 606d92e7, with the dew) and new in turn, best of seven, load
average falling from 220 to 45: `fog-on-a-polder-at-sunrise-tiles` 5.7 and 5.9 ms a frame,
`dew-on-a-pasture-at-sunrise-tiles` 5.9 and 6.1, `pasture-round-a-pond-tiles` (a clear day) 5.3 and 5.3. So 0.2 ms;
the aim was 0.3. Walking in fog also pays for the depth after the plants, which was not timed on its own.

The even ground fog, the sea bank's top and the fogged rain (2026-12-25), the GPU's own time for all passes, ms at 2560x1720,
old and new in turn, least of five rounds of 40 frames, load average 40 to 90 from other work:

| scenario | before | after | of which the compose pass |
|---|---|---|---|
| `fog-on-a-polder-at-sunrise-tiles` | 3.73 | 3.71 | 0.50 to 0.51 |
| `fog-on-a-polder-in-a-walk-tiles` | 3.70 | 3.75 | 0.60 to 0.64 |
| `sea-fog-on-a-cornish-coast-tiles` | 7.53 | 7.59 | 0.48 to 0.50 |
| `rain-in-a-fog-in-a-walk-tiles` | 4.87 | 4.93 | 0.71 to 0.77 |
| `rain-on-a-path-close-tiles` | 3.89 | 3.94 | 0.73 to 0.78 |
| `pasture-round-a-pond-tiles`, a clear day | 3.57 | 3.56 | none |

### Known gaps

- The paper round the map and the slab's sides are fogged only as far as the ground is: the paper is not.
- The fog's banks do not rise or tear as it lifts; they thin and deepen.
- How fast a ground fog deepens is by eye, a doubling in an hour and a half; the times of Izett and others make it about an hour.
- Fence lines were not looked at in fog: the polder's scenarios have none.
- At 2 km (a misty morning) a walk near trees shows little, as it should: 150 m loses a fifth.
- Lamps and the lighthouse's beams do not light the fog more than they did the haze.
- Birds are in the depth and so are fogged.
- Nobody has watched it lift or a sea bank come in, in the window.

## Rain (2026-12-24)

Rain is the weather's second number, mm an hour, from drizzle to a downpour (100 at most). With none, nothing of
it is drawn. It is seen falling, on the water and on the land.

**The sky rain needs.** Under any rain the whole sky is covered (`Weather::sky_cover`): the person's cover is kept and comes
back when the rain stops. It was 0.96 of the sky in a drizzle, and the holes and white rims of the last 4 % stood low
in a walk's sky as bright patches over a horizon still as pale as a clear day's. How even it is: "Weather and clouds".

**Falling** (`rain.rs`, `falling.wgsl`): one quad a streak, no vertex data, drawn last in the world, so that what is
nearer hides it. A streak is where a drop goes in one look of 30 ms, at the speed of the median drop of the rain,
leaning with the wind. Walking there are two boxes of drops round the eye (4.5 and 18 m); from above a light veil
of short strokes, anchored in the world in two levels of a lattice that cross-fade as the view grows. The number
of streaks goes with the square root of the rain (all of them from 30 mm/h). No grid and no repeat: every drop's
place is a hash of its number, the walking drops fall and drift a little each their own way, and the veil's
strokes take a new place each time they start again.

**Seen through the air** (`vs_rain` in `passes.wgsl`). With a fog or a haze the streaks are drawn over the finished frame,
each drop faded by the fog's law over its own distance, in the light of the hour and of the storm over it. Without such
air `rain.wgsl` draws them in the map's own frame. Drawn there on a foggy day, a drop faded as what is *behind* it does:
two metres off, it was lost against a wood that was. A shower's veil is split where the fog is: with the eye in the fog the
whole veil is behind it.

**Water** (`wet.wgsl`, `rain_on_water`): rings at real size on every water the living water paints, one in a cell
of two turned lattices, running out to about 0.2 m in 0.9 s, their share of the cells growing with the rain.
Where a pixel is too large for them (`detail_seen`) the water is a little greyer and lighter instead.

**Light follows the rain** (`Weather::overcast_light`). Pascal found the first rain too dark: drizzle was as
dark as a downpour (2026-12-25). Under an overcast sky with rain the share of the sun that reaches the ground
goes from 0.6 (drizzle, 0.5 mm/h) to 0.28 (30 mm/h and more) by the logarithm of the rain, and how heavy the
clouds look with it. Without rain it stays at the measured 0.25, so a drizzle is lighter than a dry overcast
sky: that is wanted for a light map and the approved overcast picture. Measured on the mean brightness of the
walk, the overcast light took 18 %, the wet ground a further 12 % and the haze nothing.

**Wet land** (`wet_colour`, `under_the_weather`): ground, sand, rock, roofs and what grows grow darker, pale
surfaces more (sand up to a quarter, soil and leaves about an eighth, growing things two thirds of that) and a
little richer. No gloss, no reflection. `wetting::after` is the rule of how wet: the land holds a film of 0.4 mm,
rain fills it (`1 - exp(-R t / 0.4)`) as far as that rain keeps it wet (0.3 of it in drizzle, all of it in a
downpour), and after the rain it dries at 0.2 mm/h, in two hours. The window's land
wets and dries with the day's clock while it runs, and with real time otherwise; a rain that is said sets no
wetness, so the land gets wet by itself. A picture, a bench scenario and a headless world have the settled
state (a third as dark in drizzle, wet through from 30 mm/h, dry without) unless the third number says otherwise, so a setting always gives
the same picture.

**Air**: in a walk the haze takes the rain's extinction on top of the clear day's and greys, in the light of the hour (`rain::haze`); from
above there is no air between.

| what | figure | source |
|---|---|---|
| Classes of rain, mm/h | light under 2.5, moderate to 7.6, heavy above, violent above 50; drizzle is drops under 0.5 mm | [rain rate classification](https://barani.squarespace.com/faq-articles/2020/1/19/rain-rate-intensity-classification), [AMS glossary](https://glossary.ametsoc.org/w/index.php?curid=4721) |
| Drop sizes | N(D) = 8000 exp(-ΛD) m⁻³mm⁻¹, Λ = 4.1 R^-0.21 mm⁻¹ (Marshall and Palmer 1948); median by volume 3.67/Λ: 0.8 mm at 0.5 mm/h, 1.2 at 4, 1.8 at 30 | [Raindrop size distribution](https://en.wikipedia.org/wiki/Raindrop_size_distribution) |
| Fall speed | 9.65 - 10.3 exp(-0.6 D) m/s (Atlas, Srivastava and Sekhon 1973, fitted to Gunn and Kinzer 1949): 3 m/s at 0.8 mm, 6 at 2 mm | [CloudMicrophysics.jl](https://clima.github.io/CloudMicrophysics.jl/dev/TerminalVelocity) |
| Streaks | a drop's look depends on the exposure, not only on the drop; it is brief against any usual exposure | [Garg and Nayar](https://www.cs.columbia.edu/CAVE/publications/pdfs/Garg_TR04.pdf) |
| How far one sees | V = 11.6 R^-0.63 km at a contrast of 0.055 (Atlas 1953), so an extinction of about 0.25 R^0.63 per km: at the haze's 2 %, 10 km at 2 mm/h, 3.7 at 10, 1.3 at 50 | [report](https://apps.dtic.mil/sti/pdfs/ADA132659.pdf) |
| Rings | capillary-gravity ripples run at 0.23 m/s at least; the waves of a drop sit near the least group speed | [capillary waves](https://en.wikipedia.org/wiki/Capillary_wave), [drop rings](https://scilit.com/publications/9aeda38cf31915098e0010fb70841f5b) |
| Darker when wet | sand's albedo 0.18 dry and 0.09 wet, black mould 0.14 and 0.08 (Ångström, as quoted); water fills the pores and more light is absorbed | [Darker when wet](https://www.wgtn.ac.nz/scps/staff/pdf/darkerwhenwet.pdf) |
| Drying | evaporation is fast from a wet surface and slows; wind and sun speed it | [Rain or Shine](https://open.library.okstate.edu/rainorshine/chapter/10-3-evaporation-in-the-absence-of-a-water-table/) |

**By eye**: the exposure, the streaks' width, number and faintness, the rings' cells and life, how much darker
and richer the wet colours are (gentler than the measured half), the film of 0.4 mm, the drying rate, the
light under each rain and the haze's grey.

**Cost** (GPU time of a frame at 2560x1720, this Mac, `--picture --timings`, the two weathers run in turn, the
least of 9 runs, after the merge with the wind and the storm, 2026-12-25): 30 mm/h against an overcast sky
without rain costs 0.1 to 0.15 ms in a walk and in 900 m and 30 m views, and against a clear sky 0.2 to 0.35 ms.
A clear sky costs 0.03 to 0.15 ms more than on the branch without the rain. With no rain nothing of the rain is
drawn. The clouds read from a picture are arranged otherwise than the computed ones ("Weather and clouds").

**On a showery day** the rain comes from the clouds one sees, and the ground is wet place by place, with puddles and
splashes: "Showers and wet ground". What stands above (one rate, one wetness) is what a held weather and a picture's
plain weather still are.

**Known gaps.** With no fog and no haze the streaks are still in the map's own frame, so a walk's sky, drawn after them, takes
them for what it covers. The falling streaks do not stop at a roof or a crown (a box of drops is round the eye whatever is
over it). Snow and hail are not drawn.

## Showers and wet ground (2026-12-25)

Step 4 of `docs/realistic-weather-plan.md`. Rain falls from the clouds that are drawn, a shower is seen from afar, and
each place of the map remembers the water that fell on it.

**Where it rains** (`weather/shower.rs`, `shower.wgsl` the same with the numbers written from Rust). `Showers::rain_at`
gives mm an hour at a place, in the air too. Cells are a slow read of the clouds' own noise, carried by the clouds'
drift; where a cell is deep the drawn cloud is whole and darker, so rain has its cloud over it. The rain of the state is
the mean: cells move the rain about (some 0.4 of the land has it, some 4 times as hard) and add none; the factor is fitted
once from the noise. A cell's edge comes in over some hundred metres where it leads and slower, frayed, where it trails.
Ahead of it the wind rises and turns (`outflow_at`, up to 3 m/s) for the crops, the trees and their shadows. Steady rain,
and weather held by hand with no showers, is even: exactly what was drawn before.

**Seen from afar** (`make_veils`, `veiled` in `passes.wgsl`, `veil_gpu.rs`): the light the rain takes along the way from
the eye (0.25 R^0.63 a kilometre) is added up at the corners of a 128 by 80 grid over the frame, at eight distances, in a
small 3D texture that a pixel reads once. No pixel walks through the rain. From above 0.6 of it is shown.

**The water on the ground** (`wet_ground.rs`, `weather/ground_water.rs`). A cell of 16 m holds five numbers in mm: what
wets the surface, what stands on the soil, what stands where it is trodden, what the leaves over it hold and how wet it is
under them. 16 m because a tile is 29 m: a pasture and the sand beside it dry apart. Each frame takes on ten pieces of
128 m (0.05 ms, 0.1 at most, on a map of any size), on the frame's thread; the past of a map that is opened, or put at
another time or weather, is worked out from the 24 hours before, by the worker of `derived.rs` in the window ("What
never runs on the frame's thread") and at once for a picture, so a picture is repeatable.

**Drawn** (`puddles.wgsl`, `wet.wgsl`): puddles in the hollows of a relief in world metres, finer where it is trodden (an
earth track, a path, 4 m round a gate) than in a field, on ground under 3 % steep, never on sand or a deck
(`puddles.rs`); each the pale tone of the sky with a thin dark rim, and rings while it rains. Splash marks on what is bare.
Under a crown the trees' mask of the passes undoes the wet until the leaves drip. No second map of cover is made.

`--debug rain` and `--debug puddles` show both fields. `probe` answers `rain`: what falls on a place, what it falls on, how
much comes through leaves (`weather::RainOn`, for the sound).

| what | figure | source |
|---|---|---|
| A cell | storms over Belgium are mostly a few km across, go at 30 km/h (median) and live 25 minutes when simple, 70 when complex | Goudenhoofdt and Delobbe 2013 |
| The gust ahead | cold pools at Hamburg, some 500 in 14 years: 3 K colder, some 3 m/s of wind | Kirsch, Ament and Hohenegger 2021 |
| Rain and sight | 0.25 R^0.63 a km | Atlas 1953 ("Rain") |
| What soil takes, mm/h | sand over 30, loam 10 to 20, clay loam 5 to 10, clay 1 to 5; `drains` in `wet_ground.rs` says it for each kind | FAO, Irrigation water management |
| Packed soil | wheeled clay takes water 4 to 5 times slower | CSIRO, Soil Research SR00017 |
| Drying | Penman's equation as Shuttleworth (1993) writes it: 0.5 to 0.9 mm/h at a sunny windy noon | Shuttleworth 1993 |
| A crown holds | measured canopies 1 to 3.3 mm; 1 mm here, **no figure for an oak was found** | Link and others 2004 |
| Splashes | drops over 2 mm: some 150 a square metre a second at 10 mm/h | Marshall and Palmer 1948 |

**By eye**: how much of the land is in a cell, the edges' widths and fray, the share of the veil shown from above, how dark its
heart is, the most water that
stands (4 mm, 8 where it is trodden), how much slower a hollow dries, how long a crown drips, the puddles' share of the
ground, sizes and colours, the splashes' size and light, the shower cloud's darkness, how little grass darkens.

### Decisions that look wrong and are right

- **The wetness of the state is not used on a showery day** (`Running::wets_the_ground`). It is one number for the map. A
  wetness that a hand holds, and a picture's plain weather, still have it.
- **A picture with a held shower has had an hour of it**, on dry ground: there is no day before a held weather.
- **The veil is a texture made by a compute step, not a mesh.** A pixel that marched through the rain cost over a
  millisecond on paper, and the veil is soft for hundreds of metres. As a mesh over the frame, with the eight distances
  handed from its corners to each pixel, it cost the compose pass 0.2 to 0.3 ms; the texture and its one read cost 0.1.
- **The rain on the ground is worked out at the ground mesh's corners** (`vertex_ground`), 1 to 8 m apart, where the rain
  changes over tens of metres. `no_pixel_works_out_the_rain_itself` (`shaders.rs`) refuses it in a pixel.
- **A hollow's bays are not asked for where they cannot change the answer** (`puddle_depth`): on most of the ground the
  broad noise alone says dry or drowned.
- **The clouds are asked for a shadow only where a tree throws one** (the compose pass): the reads of the clouds' picture
  were made for every pixel of the frame on a showery day.
- **The wet is undone under a crown, not left out.** The ground is drawn before the trees' mask exists.
- **The clouds go at most a minute a second**, however fast the day's clock runs: at an hour a second they would be somewhere
  else in each frame. The rain that falls is still the state's.

### Known gaps

- One shade for the drying: a wood's edge or a hollow dries no slower than its field (a hollow's puddle does).
- Water does not run: it soaks away, dries or is gone over the most a place holds.
- Bridges keep no ground dry under them; what lies there is water.
- A veil fades out from 1.5 to 4.5 km: further off the grid is too coarse for it, and a shower stood on the horizon as a
  square block. So a cloud that rains far off shows no shaft.
- **What it costs**, `--bench-profile` at 2560x1720, the passes' times added up, ms, the median of nine rounds (load 8 to 19)
  over the same scenario in even rain (`showery = 0`), before and after the work of 2026-12-25 on it; 0.5 was asked:

  | scenario | before | now |
  |---|---|---|
  | `shower-crossing-mixed-land-tiles` | 0.6 | 0.45 |
  | `rain-on-a-path-close-tiles` | 1.0 | 0.55 |
  | `puddles-on-a-track-and-a-gateway-tiles` | 0.6 | 0.3 |

  Close to a wet path it is still a little over: of the 0.55, 0.4 is the ground (reading its water, the puddles and the
  splashes on bare ground that fills the view), 0.1 the compose pass and 0.06 the veil's making, which costs the same
  however little rain is far off. That stays, as it buys the look: without its splashes the ground is 0.2 ms cheaper and without
  the puddles of the field 0.13, and none of a dozen ways to work out the same picture for less gained more than the noise
  (hashes shared between corners and layers, less fine noise, splashes too faint to be seen left out). The frame itself is
  cheaper since 2026-12-26, as is the even rain's: the compose pass 0.45 ms for 0.78 on the path, 0.34 for 0.64 on the track,
  0.30 for 0.51 under the shower, 0.21 for 0.44 under dry clouds (`clouds-over-mixed-land-tiles`), most of it what the
  lighthouses cost by day. With the work of 2026-12-25 the same land on a dry day with the same clouds took 0.3 ms less, and a clear
  day (`pasture-round-a-pond-tiles`) 0.02 ms more, for the rain's place among what the ground's corners hand on.
  Tried and no gain: leaving the ground's part out of the shader as a look of its own (`looks.rs`), skipping the cells
  where the clouds are whole already, leaving the gust out of trees too far to be seen swaying. A step of the water takes
  0.05 ms of CPU, 0.1 at most, on 100 by 100 tiles.

## The thunderstorm (2026-12-25)

Step 5 of `docs/realistic-weather-plan.md`. A thunderstorm is one cell of a heavier kind beside the showers'
(`weather/thunderstorm.rs`; `Showers` answers for both, `shower.wgsl` is the same arithmetic). It comes on the cold front
of some depressions and late on most hot, humid days, never on another kind of day.

**It passes in this order** over a place: the cloud closes from 7.5 km ahead and darkens from 4.5; the gust front 3 km ahead,
4 to 6 minutes before the rain (the wind jumps and veers, the air cools 2 to 8 degrees); the burst, 9.5 km long, 12 to 20
minutes; 40 to 60 minutes of lighter rain; clearing.

**Lightning** (`weather/lightning.rs`) is a pure function of the seed and a span of time: when and where each flash is,
whether it reaches the ground, its strokes. A flash that is seen (`Struck`) stays where it was while the storm goes on, and
so does its thunder: `Flash::thunder_at(listener)` gives when it arrives, from where, and how far off it was. **Nothing
makes a sound yet**; this is what the sound reads (`docs/map-sound-plan.md`, step 5).

**Drawn** by the last pass over the frame (`passes.wgsl`, "a thunderstorm"): the dark under the cell, one light at the flash
that fades with the distance, and the channel (`weather/bolt.rs`, midpoint displacement with three branches) laid over the
picture where nothing is nearer. A flash that stays in the cloud lights the cloud alone.

**Reached** by `Z`, `--pin thunder=1` (with `storm_front`, the metres its rain has still to come, and `storm_from`) and `world
{"thunder": 1}`; the flashes to come with each one's thunder at the camera by `--lightning <seconds>` and `world {"lightning":
60}`. The tool `storm` is another thing: the days since a storm on the beach.

| what | figure | source |
|---|---|---|
| The way it goes | 8 to 13 m/s here; storms over Belgium 30 km/h in the median | Goudenhoofdt and Delobbe 2013 |
| Its cold air | 2 to 8 degrees colder, gusts of 3 to 22 m/s; here up to 10 on top of the wind. Measured in West Africa: **no Dutch figure was found** | `docs/realistic-weather-research.md`, "Storms and thunder" |
| A flash | 3 to 4 strokes as a rule, 40 to 50 ms apart, 0.2 to 0.5 s in all | [Lightning](https://en.wikipedia.org/wiki/Lightning), the same |
| To the ground | half of them, near 60 degrees north | the same |
| Flashes a minute | 1 to 10 by the storm's strength. **Not confirmed: no source was found** | |
| Thunder | the distance over 343 m/s, heard to 16 km | NWS |

**By eye**: the rain of the heaviest burst (50 mm/h, where "violent" begins), the lengths and edges of each part, how
often a storm comes, where in the cell the flashes are and how high one in the cloud is, how fast a stroke's light dies
(55 ms), how dark the land gets (`storm_light` 0.62 in `frame.look`, less at night), how far a flash's light carries and its caps,
the channel's shape, its width in pixels, how far it is seen through rain, the share of the storm's veil shown from above (0.45).

### Decisions that look wrong and are right

- **Its place is a value of the weather, not the clouds' noise.** A shower may be anywhere; a storm that a forecast announces
  for five o'clock must rain on the map at five. `storm_front` says how far off it is, as `fog_front` does for the fog.
- **The weather says it rains a few minutes before and after it does at the middle of the map**, a tenth of a mm an hour. Its
  number is for the whole map, and it was nothing while a far corner had the full burst (47 mm/h on 100 by 100 tiles) and while the
  last drops still fell. So a storm reads the map's own extent (`Thunderstorm::rains`, from its corners, told by
  `Running::set_over`), and the cloud is whole for as long, as no rain falls from an open sky. A fixed reach of 100 by 100 tiles
  stood here first: on 140 by 140 up to 50 mm/h fell on a corner while the number was nothing, on 200 by 200 and on long, narrow maps
  under an open sky too. Checked on maps to 200 by 200, 20 by 500 and 1000 by 10
  (`no_rain_falls_on_a_corner_of_a_map_of_any_size_while_the_weather_has_none`). Where nobody says which map it is (the command
  line's forecast) it is one of the usual size.
- **A storm whose rain a hand holds at none is dry**: it has its lightning and no cell.
- **It has its own way** (`storm_from`): its gust front turns the wind at the ground, and a storm that went with that wind
  would turn round as it came.
- **Lightning goes by the world's seconds, not the day's clock.** At an hour a second a storm is over in under one, and has a
  flash or none; a flash that went with the day would flicker as a frame each.
- **A stroke is up at once and dies away**, sampled at the frame's time: one that falls between two frames shows in the
  second, and a flash is as long at 60 frames a second as at 120.
- **A held storm lets go of the cloud and the rain held before it, and a cloud or rain held after it ends it**: it brings its
  own, and a clear sky with a burst in it is neither.
- **The dark is laid on by the last pass and not by each surface**, once for a pixel: the cloud takes the sky's light as
  well as the sun's, so what lay in shade gets darker too.
- **`lightning = 0` in `frame.look` turns the flashes off** for eyes that cannot bear a flicker. A colour is only mixed towards
  its own by day and never past 0.8 of the way, so nothing goes white but the channel.

**Cost** (release, this Mac, `--bench-profile --size 2560x1720`, before and after in turn, least of five; the machine was loaded by other
work, 40 to 90, so a difference under 0.3 ms says nothing), ms a frame:

| view | before | with it |
|---|---|---|
| `clouds-over-mixed-land-tiles`, dry | 10.7 | 10.6 |
| `pasture-round-a-pond-tiles`, dry | 5.3 | 5.3 |
| `shower-crossing-mixed-land-tiles` | 7.4 | 7.5 |
| the dusk scenario's view in a shower | 13.9 | 14.2 |
| the same under the storm, no flash alight | | 14.2 |
| the walk's view at 13:00 in a shower | 14.5 | 14.8 |
| the same under the storm, no flash alight | | 14.8 |

A flash alight, against the same storm a moment before (in turn in one run, least of seven and of five): 13.9 and 14.0 from above, 14.6 and
15.2 in the walk, so nothing that shows. At its own hour the walk takes over 60 ms with or without a storm, and did before: some 50 are the
trees' shadows under a low sun.

### Known gaps

- Nothing is heard, there is no hail, and no swell stays on the sea after the wind.
- From above the edge of the rain hardly shows against land that is as dark as it.
- In a walk in the burst the rain hides the cloud, so a flash inside the cloud lights only a little of the haze.
- One storm at a time, and always over the map: none is seen passing far off.
- A flash's light has no shadows. Where two are alight at once the brighter is drawn.
- A flash may strike just past the map's edge: its channel then ends on the bare paper.
- `--lightning` and the tool tell the flashes with the storm standing where it is; if the day's clock runs, they move with it.
- Seen in the bench's pictures and a clip only; nobody has watched a storm in the window.

## The tide and ripples in sand (2026-12-13)

The drawing's sea is high water. The tide takes it down (`tide.rs`): the fall is half the range times
1 − cos(2π·h/12.42) hours after high water, with a range of 1.4 m, a round figure for Texel and **not
measured** (the Rijkswaterstaat tables could not be read). `--tide H`, `world {"tide": H}`, key `V`
(shift: back to high water) and the bench's `tide:` all set the same hours.

- **The shader is given the fall, not the hour**: `view.water.z`. Only the sea falls: the fall is scaled
  by the sea's share (a river keeps its level), taken as the most within a metre, because the field
  blends the sea's last metre with the land's and passes through a river's share there.
- **The uncovered bed is wet sand**, from Lekner and Dorf (1988): wet sand gives back about half to two
  thirds of the light of dry sand. The values (`wet_sand_light`, `damp_sand_light`, `damp_sand_height`)
  are by eye, in `water.look`. It is drawn up to the high-water line where the field's depth comes to
  nothing (smooth at a metre), not as far as the drawing's cover, whose outer 2 m texels drew the line as
  a stair, and whose thin water showed through as a band.
- **The bed a river or a creek uncovers is mud, pale and a little shiny** (`wet_mud` in `water.wgsl`; the
  coordinator's briefs of 2026-12-19, from Pascal's sketch of a Helford creek). The sea's bed is sand, which its waves
  work into ripples; where no waves come, in a river's mouth, up a creek and in the sea's creeks sheltered from the
  open sea, the silt settles (the UK BAP's intertidal mudflats: low-energy, sheltered; the Helford's creeks "dry to
  mud", figures in `docs/cornwall-coast-figures.md`, section 8). So the uncovered bed is mud as far as it is not the
  sea's (one less the sea's share) or as far as the generator says the sea's bed is mud there (`Grounds::sea_mud`,
  tiles README, "Where the tide and the salt reach"; the ground's mesh carries it in a sixth vertex attribute,
  `WorldGpuVertex::shore` at location 5, after the rock's, and to the fragment as one `vec2` varying, `shore`, at
  location 14, as the ground's fragment has fifteen of the sixteen varyings a stage may have), with no ripples, but for where the ground under it is bare sand, a slufter's sand plain,
  which the sea washed in (`fragment.bare_sand`, which the mesh carries under the slufter's water too). Its look is
  the photographs of the Helford at low water (`docs/coast-look-references.md`, section 10): a pale silver grey
  (`mud_colour`, #bdbfb8 under the drawing's light, for #b7b7b7 to #d3d3d5 and #adb0a3 in sun), tinted a fifth
  towards the drawing's water, the sky it reflects, with no gloss (`mud_sky`), darker along its rim by the bank, to
  0.8 over its first 0.1 m under high water (`mud_rim_light`, `mud_rim_depth`), with patches of green algae, #a9b19d,
  over a fifth of it, 9 m across (`mud_algae_*`), all by eye in `water.look`. The first version was the drawing's mud,
  #8f8468, at 0.7 of its light: too dark and brown. The sea's wet sand is unchanged: of the approved pictures only
  `zwin-at-low-tide-tiles` differs, by its creek's mud (5.1 % of its pixels).
- **A strand under a wood along a sheltered creek of the sea** (`strand` in `water.wgsl`, `Grounds::strand`, the
  same sixth attribute): a band of grey-brown shale, shingle and weed from 3 m below the high-water line to 2 m above
  it, where the wood's first trunks stand, softened over a metre, over the wood's floor and under the water; the
  photographs' #99927b lit (`strand_colour`; in the canopy's shade, #4c5154, the trees' shadow darkens it), stones of
  12 cm a little lighter and darker as far as a stone is seen (`strand_stone_size`), and a quarter of it weed in
  patches of 0.7 m (`strand_weed_*`); under the water it is wet, at the wet sand's light. Nothing grows on it
  (`STRAND_BARE`). Before it the wood's orange floor ran down to the water between the first trunks.
- **The sea's edge fades into the sand** (Pascal, "build the soft sea edge"). The water used to keep its
  whole colour and its surf to its last centimetre, and stop there at a line. Shallow sea is clear enough to
  see the bed through: the light down to the sand and back up is taken out the same share each metre
  (Beer and Lambert), `exp(-2 k depth)`, with `k` 1.5 a metre, the turbid end of coastal water's 0.5 to 2
  (Kirk 2011; `clarity.rs`, which writes it into the shader). So 5 cm of water shows 86 % of the wet sand
  under it, 20 cm 55 %, half a metre 22 %, a metre 5 %. The wash and the foam thin out over the last
  `edge_depth` (4 cm, by eye, in `water.look`). At high water the shallows by a beach take the sand's tone
  the same way. Only the sea: a lake's bed is not sand.
- **A stream's groove keeps its water at low tide** (Pascal, "make the stream's groove hold water at low tide"). The
  generator says how far below high water each sample's water falls at most (`atrium_tiles::Water::fall_at_most`: the
  tide's range, or less in a groove a stream carved over the sea's sand), carried in the tide texture's second channel
  (a channel of the tide texture, `Rgba16Float`), and the shader takes the tide's fall down to no lower. That water is the
  stream's, so the sea's swell, foam and wash are taken off it as its fall is held (`swell_share`, over the first 10 cm
  held); it is still clear over the sand like the sea's edge. The same carries the pool a beach's trough keeps up to
  the sill of its muis, and the stream out through a mui. And up a stream or a marsh's creek from where it ends in
  tidal water the generator gives its water the tide's share there, fading up it, and a fall down to a trickle of
  0.1 m over its channel's floor (tiles README, "Where the tide and the salt reach"), so at low tide it runs as a thin stream
  between banks of mud.
- **The sea's current goes with the wind and the tide** (`current_at` in `water.wgsl`, the rule as numbers in
  `sea_current.rs`; Pascal 2026-12-18: "Tide, height, angle"). The generator solves a beach's current in parts
  (tiles README, "Solved in parts"); the shader puts them together for the moment, everywhere it reads a flow (the
  marks, the waves a current raises, the foam it carries, the `flow` debug view): the current square to the shore
  between the two tides round the tide's fall, fading to nothing as the bar's crest dries (on the usual beach 0.31
  to 0.42 m below high water; the tides are the map's, `Pieces::current_tides`, and follow the days since a storm:
  the water's uniform holds them, written when they change), and as strong as the share of the sea that breaks over
  the crest makes it: a rip is driven by the waves breaking over the bar and not in the mui, so it goes with the
  share of a Rayleigh sea higher than the crest's depth bears, exp(-(gamma d / H_rms)^2) (as the surf is drawn,
  `breaking_in`), over that share of the solved sea (Pascal: a sea that would not break over the bar at high water
  ran a rip). A sea of 0.3 m runs a seventh of its rip at high water over the usual crest and nine tenths at the
  lowest tide solved: a calm day's rips come with the falling tide; plus the current along the shore of the wind's waves, the wind's way over their speed in deep water
  (g T / 2 pi). The bed holds a faster current back harder (c_f sqrt((2 u_m / pi)^2 + u^2)), which the parts, solved
  with the friction of the square current, do not know: the current u that comes out has u sqrt(a^2 + u^2) what the
  parts' sum had, a = 2 u_m / pi from the reference sea's orbital speed at the depth. So waves square to the shore
  keep the solved current, and at 45 degrees a current along the bar of 1.2 to 1.5 m/s in the parts comes to 0.7 to
  0.8 (along the bar at Egmond up to about 1 m/s in a storm, Ruessink et al. 2001). The whole goes as the square
  root of the waves' height there over the solved metre (the sea's height times what reaches the place,
  `shelter.rs`: Longuet-Higgins 1970, the current as the orbital speed where the waves break), nothing where no
  waves come. The angled parts are taken between the tides round the tide of the moment of the four they are
  solved at (`CurrentTides::angled`, high to low water), and the square current fades as the bar's crest dries, so below it
  the beach has the current along the shore alone. The parts beyond the field's flow are five more `Rgba16Float`
  textures of a chunk's water (bindings 5 to 9: at the other tides less the middle one's, and the angled parts at
  each of their tides), a shared texel of nothing for a chunk with none: 42 MB of the water's on the start map,
  from 30 with the middle tide's alone; `probe` says the parts at a sample (`sea_current`). No measurable cost on the GPU: the water took 4.8 to 7.8
  ms of a frame over the test beach with it and without, the noise between runs larger than any difference.
- **Waves feel the current** (`wave_current.rs`; Pascal: the white water at a mui "should be part of the simulation").
  A wave running into a current against it is slowed and shortened, and the energy coming from behind piles up in
  it: the wave action E (c_g + U) / sigma is kept, not the energy flux (Longuet-Higgins and Stewart 1961; Jonsson
  1990), with the Doppler-shifted dispersion relation. Where c_g + U comes to nothing the current blocks the wave
  (in deep water at a quarter of its speed, which the tests check). The shader reads how much higher the swell is
  from a table of depths and currents against the wave (`raised_by_current`), against the shore's way on a beach
  and the wind's on the floor, and the breaking rule does the rest: nothing places the white water. On a windy day
  the outer breaker line bulges out at a mui; on a calm one a rip raises the waves by up to 1.4 and they stay whole.
- **The current carries the surf's foam** (`carried_foam`): the foam of the waves that broke upstream, the share of a
  Rayleigh sea higher than 0.78 of the depth there, thinned by how long ago, over the 20 s surf foam lasts (Holman,
  Brodie and Spore 2017: "several wave periods"; `waves::RESIDUAL_FOAM_SECONDS`), less what breaks here (the surf
  draws its own). The first 16 m back up the current the shader follows itself, as far as the field reaches (a
  chunk and its neighbour follow the same water, so there is no seam); further back, to a minute, the generator says
  how shallow the bed was (`atrium_tiles::Water::upstream`, the tide texture's third and fourth channels, now
  `Rgba16Float`). The lace is carried with the current, a quarter of the foam's life at a time, and is round:
  turned to follow the current, a lace laid in world metres swung far where the current's way changed a little and
  was torn into hairs.
- **Ripples are real sizes** (`sand.rs`): wave ripples 535 × D50 long (Wiberg and Harris 1994; D50 0.25
  mm gives 13.4 cm) and a sixth as high, symmetric, with their crests along the shore. Wind ripples on dry
  sand are 10 cm long with a ripple index of 18 (Sharp 1963) and their windward side two thirds of them,
  with their crests across the wind and none under a wind of 0.5 m/s. Their light is the cosine on their
  slope over flat ground's, under the sun with its sky share (`sun::sky_share`), so a low sun shows them
  and a high one hardly does.
- **The dry sand is marked in the mesh**: a vertex's colour `r` is 1 on bare sand (sand ground, no water,
  no path, no reed; `Ground::with_bare_sand`), which both ground pipelines read. `ground_main` moved to
  `water.wgsl` for this, and the ground pipeline is built from the joined water module.

### Decisions that look wrong and are right

- **Ripples are drawn only near**. Their detail size is a quarter of a ripple (`ripple_detail`), so they
  fade out where a ripple is about eight pixels. Drawn as far as the frame's rule of detail allows they
  aliased into rings, and (Pascal) many ripples in view at once read as an artefact of the picture.
- **Not everywhere**: they lie in patches (`ripple_patch_size` 9 m, `ripple_patch_share` a half), their
  crests fade and begin again a few ripples on, and the upper beach face under 0.3 to 0.6 m of high water
  (`smooth_beach_depth`) has none, as the wash of the waves planes it smooth. All by eye.
- **The crests wander by at most 0.6 of a ripple** (`RIPPLE_WANDER`). At more, the crests turned every
  way within a metre and showed blotches under a low sun.
- **Wave ripples are drawn on sixteen fixed ways, the two nearest blended** (`ripple_light_turning`), not
  on the way across the bed's slope itself. A ripple's phase is the point's distance along its way, and the
  point is hundreds of metres from the world's origin: at 400 m a turn of 0.03 degrees moves a 13 cm crest by
  a whole ripple, and the slope of the field's 1 m texels turns that much at every texel, so on the start map's
  tidal flat the crests broke into a checkerboard of the texels (Pascal, 2026-12-13). The bench never showed
  it: its faked beach is straight and near the origin. Wind ripples need no such thing; the wind's way is the
  same everywhere.

### Known gaps

- The sea surface at the shore is still drawn at high-water height; the creeks stop at the old waterline.
- No spring or neap tides.
- A sandy beach has its bar, trough and muis (tiles README, "A sandy beach has a bar, a trough and muis"), the trough
  and the muis keep their water at low tide, and the current the waves drive is solved for one sea and one tide: it
  does not follow the wind or the tide. The carried foam's lace has hard edges. A wave's phase does not shorten on a
  current (only its height grows). A zwin's channel across the beach (tiles README, "A zwin and its slufter") is
  one width and straight-sided. A slufter's water (`WaterKind::Slufter`) is drawn as a small water, not blended
  with the sea and with none of its swell, as the waves break at its mouth; its dry floor is bare sand by the
  mouth (`SLUFTER_SAND_FROM`) and salt meadow beyond (`plants::salt_meadow`, `Form::SaltMeadow`): grey-green
  grass a hand high, and in the drifts sea lavender standing 30 cm with a lilac head. Every salt marsh, a marsh on a
  shore of the sea, is the same salt meadow (`Grounds::salt_marsh`), with no sand.
- A ria's creek dries to mud with no channel at low water: the photographs of the Helford show one narrow channel
  winding from side to side of the creek and small runnels. The stream at the creek's head ends at the high-water
  line; a channel down the creek's bed would need the generator's carving of channels over the sea's bed
  (`drainage.rs`), which runs from a river's mouth only, to run from any line's end in the sea's sheltered water.
- The app's waves come into a sheltered creek as far as the wind's directions reach through its mouth
  (`shelter.rs`, with no diffraction); the generator's shelter (`Grounds::sea_mud`, the strand) is of the map and
  not of the wind, so with the wind straight up a ria's mouth its mud has waves breaking over it at high water.
- The drawing's shoreline stroke still lies at the high-water line across the uncovered bed.
- The bench's live reload does not rebuild the ground pipeline, so a ripple change needs a restart.
- The generator's beach is 1:10 over 12 m above high water and was not widened.
- A pocket beach (tiles README, "A short shore of sand held between two shoulders ... is a pocket beach"; bench
  `pocket-beach-tiles`, `pocket-beach-at-low-tide-tiles`, 2026-12-19) is drawn by the same sand, swash, wet sand and
  surf rows as the long beach: looked at, the surf rows bend into the cove with the depth and break evenly across it,
  the swash follows its shore, the berm is bare (no marram under 2 m) and nothing of the long coast is left (no pool of
  a trough at low water, no post, no current: before, the current of the long beach's bar ran round the cove and out
  past a shoulder). Not right yet, and none of it the app's: the cove's bed is the generator's Dutch shelf of 1 in 50,
  so at low water the cove and far beyond it is bare sand; and the sand is the Dutch colour, not Cornish shell sand.
  The change also moved two start maps (the tiles README says which).

## The day's clock (2026-12-13)

One clock moves the sun's hour and the tide together (`daytime.rs`), and a panel at the top of the map
shows it (`day_panel.rs` where everything is, `day_panel_svg.rs` its picture): a button that runs or
stands the clock, a slider of the day's hours coloured by whether the sun is up, the time and the tide in
words, and the speed (a minute, ten minutes or an hour a second). Pascal asked for it: "a way to move
time and also then tide with an gui".

- **Command first**: `world {"advance": hours}` moves the clock, `{"day_playing": true}` runs it and
  `{"day_speed": 600}` sets its speed; the keys (`H`, `T`, shift-`T`) and the panel call the same change.
  A headless world keeps the clock standing: a picture is one moment.
- **Hour and tide stay two numbers, and the clock moves both by the same hours.** Which tide comes at
  which hour is chosen once (`V`, `world {"tide"}`) and then follows. A tide is 12.42 hours, so high water
  comes 50.4 minutes later each day (a test holds it) without that being written anywhere.
- **The panel is drawn again only when what it shows changes** (`day_panel_svg::Shown`): the hour to five
  minutes and the tide to a tenth of a metre, so a clock at an hour a second redraws it 12 times a second,
  not every frame. Measured in the window walking on the beach at an hour a second: 112 to 120 fps.

### Decisions that look wrong and are right

- **The slider is one day, and dragging it back over midnight moves the tide back by most of a day.** The
  sun and the tide move together whichever way the clock goes; a slider that wrapped would need a date.
- **From the drawing's own light the clock starts at noon**, the nearest to the drawing's high light.

## The sea at a steep shore (2026-12-19)

Where the sea meets ground steeper than 1 in 4 (a rock, a wall, the offshore lighthouse's mound, a stone groyne's
side) a wave does not spill over a wide surf zone: it plunges, surges up the face, slams into it or is thrown back.
The rule is pure Rust in `steep_shore.rs` (`response`, tested against the published figures), and the shader
(`shore_found`, `shore_response`, `shore_white_water` in `water.wgsl`) does the same sums with the numbers
`steep_shore::constants` writes into it. `--timings` on a picture prints what the sea of that wind does at five
reference shores (`steep_shore::report`).

**The rule**, for a wave `H0` high in deep water with peak period `Tp`, on a face of slope `tan α` with `h` metres
of water at its foot:

1. The surf similarity `ξ0 = tan α / sqrt(H0 / L0)`, `L0 = g Tp² / 2π`. Battjes (1974): spilling under 0.5,
   plunging 0.5 to 3.3, collapsing or surging over 3.3.
2. Run-up (EurOtop 2018, eq. 5.1 and 5.2): `Ru2% = 1.65 γf ξm-1,0 H`, at most `γf (4.0 − 1.5 / sqrt ξm-1,0) H`,
   with `Tm-1,0 = Tp / 1.1` and `γf` 0.55 for rock, 1 for a smooth face. The white water reaches `Ru / tan α`
   up the face and as far out again, or as far out as the wave breaks on its way in, whichever is more.
3. A wave already broken on the bed before the foot (shoaled height over 0.78 h) arrives as a bore, 0.78 h high.
4. A wall (steeper than 1 in 0.5, fully at 1 in 0.25): EurOtop's impulsiveness `h² / (H Lm-1,0)`: under 0.2
   the wave breaks against the wall (impact), over 0.3 it stands and is thrown back whole (the 2007 manual's
   transition band 0.2 to 0.3; the 2016/2018 manual's single threshold 0.23 lies in it). An impact's white water
   reaches out as far as the wave at the foot is high, times `shore_splash`.
5. A sloping face throws back `Kr = 0.6 ξ² / (6.6 + ξ²)` of the height (Seelig and Ahrens 1981, rubble mound)
   and breaks `1 − Kr²` of the energy; the band is as white as that.
6. What of the sea comes at a face: the flux of the existing directional spread (`cos^2s(θ/2)`, s = 10,
   `waves::DIRECTION_SPREAD_S`) through a face at that angle to the waves, a table of 17 (`SHORE_EXPOSURE`):
   1 square on, about 0.17 along the waves, under 0.001 in the lee.

What it gives (from `--timings`, a sea from 225 degrees open to it):

| shore | 4 m/s (0.38 m, 3.2 s) | 8 m/s (1.81 m, 6.9 s) |
|---|---|---|
| a wall in 3 m of water | stands, no white water, all thrown back | impact, 1.9 m out |
| a wall in 1 m of water | impact (a bore), 0.4 m out | impact (a bore), 0.8 m out |
| a rock face of 1 in 1 to 2.5 m | surging, 0.6 m up and out, half thrown back | surging, 3.6 m up and out |
| a groyne's side of 1 in 2 to 2.5 m | plunging, 1.2 m | plunging, 6.7 m |
| the dike's face, its toe in 0.19 m | plunging, 0.7 m (a bore from the foreshore) | the same |

**What is drawn.** A band of white water along the line where the face comes out of the water, as wide as the
reach above, at real size. Each crest of the floor's plane wave (the same phase and Rayleigh crest height as the
crest foam, `crest_height`) throws a burst: it rises over a tenth of the period, is thrown out to its reach over
a quarter of it, and fades over the foam's life (`FOAM_LIFETIME`, 3 s); it moves along the shore with the crest,
at the wave's speed along it. Between bursts `shore_residual` of it stays as lace. A crisp white line
(`SHORE_LINE`, 0.35 m, by eye) marks the water's edge on the face while there is white water. Round a rock the
same band goes all round, whitest to windward; on a face in the lee the lace is drawn out along the waves' way and
the height is at least `shore_lee` of the open sea's. A face that throws the waves back adds the mirrored wave
of that height to the swell within 11 m of its line (the crossing pattern of a reflection: honest, and cheap
because the plane wave is one sum). A band narrower than a pixel is its mean over the pixel (`detail_seen`).
Calm: none. The debug view `shore` shows the decision (below).

**Where a shore is looked for at all.** Only near one. When a chunk's field is made, `steep_shore::near_map`
marks every step between two samples side by side of 0.17 m or more (the least step a face the shader reads as 1 in 4
can have: the field filtered between samples is at most √2 as steep as its steepest step), at least one of them the
sea's, the shallower no deeper than 2.55 m (the lowest tide's waterline and a metre more), neither past the map's
rim; and for every texel the exact distance to the nearest mark, a byte (`R8Unorm`, binding 10 of the water's group,
`water_shore`). The shader reads it once and looks for no shore farther than 17 m from a mark (`SHORE_MAP_NEAR`: the
11 m the band and the thrown-back wave reach from the line, the 4 m the face is read over, a sample, and the metre
the filtering can be off). A chunk with no mark within 20 m is given the renderer's texel of nothing, which reads
as far. It is made with the field and kept with it, so it is remade only where the field is (a change of a tile's
water), and costs 0.03 ms a chunk with no steep shore and 0.3 to 0.4 ms with one (a wall the length of a chunk),
measured on a field of 97 by 97; on the GPU 9.4 kB a chunk that has one, nothing for the rest.

**How the shore is found.** 24 taps of the field round the point (rings of 3, 6 and 11 m) say which way the
nearest bed about as shallow as the waterline (`SHORE_WATERLINE`, 0.15 m, by eye) is, each tap weighed by how
shallow it is and by one over its distance squared; then a walk of a metre at a time (at most 12) to where the
water is that deep, and four halvings. The face's slope is read from the line to where the bed is four fifths of
the way down to its foot (taps at 0.5, 1, 2 and 4 m); a face that falls more than 1.5 m within a metre is a wall,
which the field (a sample a metre) cannot tell from 2 in 1.

### Decisions that look wrong and are right

- **The sea dike is not a steep shore.** Its face is 1 in 2.5, but its toe stands 9.5 m out on the 1 in 50
  foreshore in 0.19 m of water: every wave of a breeze has broken on the foreshore before it gets there. The
  field's bed to the toe is gentle (the `slope` view never reaches a bank there), so the dike's foot keeps the
  beach's surf and its pictures are unchanged. Learned by building a scenario of the dike's foot first and finding
  nothing to draw. (The drawing paints the dike's lower water-side slope as water where the field has no depth: a
  magenta strip in the `depth` view; the generator's. Since 2026-12-20 the shader does not paint it, see "The strip of
  drawn sea at a dike's foot" below.)
- **The strip of drawn sea at a dike's foot is the beach (2026-12-20).** Along Texel's Wadden dikes the drawing's sea
  reaches the foot of the dike, a strip 3 to 5 m wide on which the field has no depth and no water, with the field's water
  beside it. It was painted as a pool of the drawing (an unmeasured water keeps the drawing's blue, which a bog's pool needs):
  a blue band with a stair-stepped edge (the field's metre texels) along the whole shore at every tide, the sand
  beyond it dry at low water (Pascal: "the blue lines is weird"). `living`'s caller now takes water the drawing has where the
  field has none, with the field's water within 8 m (`water_beside`), for the foreshore's wet sand
  (`land_strip`, `water.wgsl`): a bog's pool has no measured water beside it and keeps its blue. Three bench
  scenarios with a sea dike lose their blue strip by it (`chalk-cliff-end-tiles`, `sandbanks-tiles`,
  `slate-headland-tiles`); Pascal approved the new pictures on 2026-12-24. The thin grey line that stayed along the strip's outer edge at low tide was the bed's mud, not water: the
  sea's share falls to 0 with the water across the field's last texel, so that texel's bed was a river's mud; the bed
  reads the sea's share at its largest within a metre (`sea_nearby`). Left: a soft step in tone, with the field's stair
  edge, between the strip's sand and the wet sand beyond it, and the generator's drawing, which should not paint the sea there.
- **The direction of the shore is not the slope of the field.** The slope over 6 m does not see a groyne: its
  crest is 4 m wide and its two sides cancel. The weighed taps find the nearest shallow ground instead, and the
  gentle beach a groyne stands on does not turn them, because it is deeper than twice the waterline.
- **The band is wider at a groyne's side than at a rock.** A 1 in 2 face plunges (ξ0 about 3) and runs up far
  (6.7 m at 8 m/s); a 1 in 1 face surges and throws half the height back. EurOtop's numbers, not taste.
- **A wall in deep water in a breeze shows only a line.** At 4 m/s in 3 m of water `h²/(H L)` is far over 0.3:
  the waves stand. Only the higher crests of an 8 m/s sea break against a wall in 4 m.
- **The open sea reads one texel for all of it.** Before the map the search ran on every pixel of sea, about 45
  reads of the field each: the faked scenario's water went from 2.2 ms a frame to 14.2 at 1440 by 900. Gating on
  the slope of the field first was tried and dropped, as a groyne's narrow crest has none (see above).
- **The run-up stops at the top of the face.** Above the line the band reaches up the face only while the bed
  still rises: where it has gone flat between the line and the point (`past_top`: the rise from the middle of the
  way is under half of 1 in 4), the point is past the top, a groyne's crest or the mound's, and has none. What runs
  higher goes over the crest as green water; the band is not drawn across the top.
- **The residual is over the lace's threshold.** Under 0.46 (`foam_edge_low`) the lace took all of it and a wall
  in a storm was clean water for six seconds of every nine.

### Measured and looked at

- Scenario `steep-shore-rocks-and-a-wall-faked`: a wall (a beach of 4 in 1) along the east in 4 m of water, a
  rock of 1 in 1 and one of 1 in 2 that stand out of the sea, and one 0.1 m under it (the bench's new `rock`
  shape: `rock east= north= radius= top= side=`, a cone with a flat top, `side` metres down a metre out). Looked
  at from 0 to 7 s in a breeze and a storm: the bursts move along the wall with the crests and fade; the rocks'
  bands are whitest to the south west. Not approved yet.
- The start map's offshore lighthouse mound (its top 0.1 m under high water, sides 1 in 1) gets a band round its
  top's rim; the crest foam of the floor breaking on its apron is still the bigger white there. The approved
  `sea-bay-tiles-8ms@0` differs there (0.18 % of its pixels, over the 0.1 % allowed) and was approved again on 2026-12-20. The white
  patch on the apron with a straight edge across the mound was there before this (the same picture from 7743c1d8's
  shader has it): it is the floor's crest foam (`floor_broken`), which starts at the crest line of the floor's plane
  wave, straight because the floor's wave does not bend round the mound, and fills the apron behind it where the
  wave is over 0.78 of the depth.
- What the water costs a frame, median of 61 frames, `--bench-profile` (the water's cost is what leaving it out
  saves), 7743c1d8's shader against this one, run in turn on this Mac with other work on it (the numbers move by
  about 0.3 ms from run to run):

  | scenario | 1440 by 900, before | after | 480 by 300, before | after |
  |---|---|---|---|---|
  | `sea-bay-tiles-8ms` (open sea, the mound) | 4.7 | 4.85 | 2.1 | 2.3 |
  | `sea-faked-dutch-beach-8ms` (no steep shore) | 2.0 | 2.0 | 0.8 | 0.9 |
  | `steep-shore-rocks-and-a-wall-faked` (most of it near one) | 2.2 | 2.9 | 1.1 | 1.3 |

  With the search switched off by hand the bay was 4.5: what is left is the mound's surroundings, where a pixel
  near the shore does about ten times the water's work.
- Every beach scenario is unchanged (`sea-faked-dutch-beach-*`, `sea-generator-beach-4ms`, zwin, slufter, the
  groyne at low tide).

### Known gaps

- **Cost near a shore.** Within 17 m of a steep step a pixel still reads the field about 45 times. Fewer rings, or
  the direction kept in the map beside the distance, would cut it; not needed at what is on the map today.
- **A low face is not seen.** Where the bed beside a groyne is shallow (0.3 m), its side rises 0.15 to 0.3 m over a
  metre of field and reads as gentler than 1 in 4: no band there, the beach's own surf. Those waves are
  depth-limited bores already, so little is lost.
- **Overtopping is not drawn.** A run-up higher than a groyne's crest stops at the crest's edge; the green water
  that goes over and the white water it makes in the lee are not drawn.
- **No diffraction.** The lee of a rock gets `shore_lee` of the height, by eye.
- **The reflection pattern** is only the floor's plane wave mirrored, within 11 m of a reflecting face; the beach's
  rows are not reflected.
- **The bursts use the floor's plane wave** even where the waves come in as the beach's rows (a groyne's side on a
  beach), so their timing there is not the rows'.
- **The pale halo round a rock** is the wet sand seen through shallow water (the bed's colour), not foam.
- **The band is not drawn on land above high water** (a face the tide uncovers is drawn up to the line).
- **The smooth face's reflection** (Seelig and Ahrens' coefficients for a smooth slope) could not be confirmed;
  a wall uses 1.0 and every sloping face the rubble coefficients.
- **`γf` 0.55 for rock** is the usual EurOtop table value, from memory, not re-read.

## The storm (2026-12-24)

In a strong wind the sea becomes a storm's; in a light one it is the sea it was. `src/storm.rs` decides how much,
`src/storm.wgsl` draws it (a second text of the water shader, joined in front of `water.wgsl`) from two tiling
pictures `src/storm_texture.rs` works out at the start, the taste values are `storm_*` and `streak_strength` in
`water.look`.

### The figures, and where they come from

| What | Figure | Source |
|---|---|---|
| Beaufort 4 to 6 (5.5 to 13.8 m/s) | white horses fairly frequent, then many, then extensive; some spray from 5 | [Beaufort scale](https://en.wikipedia.org/wiki/Beaufort_scale) |
| Beaufort 7 (13.9 to 17.1) | the sea heaps up, foam begins to be blown in streaks | the same |
| Beaufort 8 to 10 (17.2 to 28.4) | spindrift off the crests, well marked then dense streaks, the sea looks white | the same |
| Share of the sea under whitecaps | 3.18e-3 (U − 3.70)³ per cent up to 10.2 m/s, 4.82e-4 (U + 1.98)³ above, to 23 m/s | Callaghan et al. 2008, as cited in [ACP 16, 13725](https://acp.copernicus.org/articles/16/13725/2016/acp-16-13725-2016.pdf); Monahan & O'Muircheartaigh 1980 has 3.84e-6 U^3.41 |
| Spacing of foam streaks | 1 to 300 m; about 20 m on a shallow shelf, some ten times the depth | [Langmuir circulation](https://en.wikipedia.org/wiki/Langmuir_circulation), Marmorino et al. 2005; rows 17 m here, not every one with a streak |
| Run-up on a flat beach | 0.043 √(H₀ L₀) where the Iribarren number is under 0.3 | Stockdon et al. 2006 as given by [Coastal Wiki](https://coastalwiki.org/wiki/Wave_run-up); the paper itself not read |
| Surf zone on the Dutch coast | 300 to 600 m with two or three bars | TU Delft repository. The generator's bed is shallow enough that its whole shelf breaks |
| Spray at a wall | a jet up to about three times the incoming wave's height | Jervis & Peregrine 1996; Peregrine 2003 |

A coast's sea, over a short fetch and shallow water, is shorter and more crossed than the open sea's: short periods
and a wide spread of directions. The Beaufort wave heights are the open ocean's and are not used; heights are
`waves.rs`'s.

**By eye:** the waves' tile (2.2 of the sea's wavelengths over the floor, so longer the longer the period), the foam's tile and how it is
drawn out down the wind, the storm's look growing from 8 to 14 m/s, the size, life and shape of a white horse, the
length, width and wanderings of a streak and its growth from 13.9 to 24.5 m/s, how much deeper, broader and paler a
higher sea is drawn (`storm::highness`, 2 to 7.5 m), the breadth of a storm's foam, the haze of a gale, the
band at a steep shore's foot, the spray's cloud.

### Decisions that look wrong and are right

- **The waves and the foam are pictures, not noise.** A first version added 5 to 7 ms a frame in small noises, a
  milliseconds' worth in each part. A tiling picture read with a level of its own (`textureSampleLevel`: most reads are
  inside an `if`) costs a small part of that and does not glitter far away.
- **The foam's picture holds the order in which foam leaves**, spread evenly over 0 to 1, so an amount of 0.3 covers
  0.3 of the sea: the measured shares hold, and one picture is breaker, surf, horse's tail and streak. Its walls are
  three sizes of scattered cells with a quarter left out, pushed about by noise: one size of cell was a honeycomb.
- **It is read twice as fine as the screen needs** (and fades to the plain amount only where half a metre is under a
  pixel): at its true level the strands average into a flat grey.
- **In a storm every lace is the storm's** (`foam_net`), the surf lines' and the shore's too; under 8 m/s it is the
  breeze's as before.
- **The waves are a tone, not a height**, two copies of the wave picture running over each other at their own speeds
  and ways, lit mostly on their own slopes: the drawing's one light would show only the waves that lie across it, and
  four straight trains drawn one by one made long bars.
- **White horses are cells of two lattices, each staying in its cell**, so a pixel asks two cells. How often a cell
  throws one is worked out from the measured share of the sea (area times lifetime).
- **The storm is a look (`looks.rs`, `LOOK_STORM`).** A chunk with water is drawn with it only while the wind is over
  about 5 m/s, so a breeze pays nothing for the storm's code. It is the only look the wind asks for and no vertex, and
  every mix of looks has a version with it: with two of them the chunks of a marsh or a pasture by the water fell back
  to the whole shader in a storm.
- **In a storm a shallow bed is a beach wherever it is not flat** (`bed_relief`), not only where it slopes. On the
  crest of a bar the slope passes through nothing, `near_share` gave the floor's sea a sliver there, and where all
  round was white that sliver was a thin dark arc along the shore. Under 8 m/s the gate is the slope's as before.
- **A streak is a dash in a row, not a line of noise.** The first streaks were where a drawn-out noise is one half:
  ruler-straight hair lines over a whole map. Now rows a white horse's cell wide hold streaks of 30 to 150 m that
  start where the horse of a cell is thrown, wander, are bent by the gust field frozen in the drifting foam (a moving
  field made them wriggle), and are a mean tone where thinner than the screen shows. Tests measure the mirrored
  pattern: no piece longer than 70 m runs straight, and no 2 m of spacing holds a fifth of the gaps.
- **The height of a sea is drawn by tone, foam and haze.** The generator's bed is 2.5 m at most, so from about 8 m/s
  the whole of it breaks and neither the surf zone's width nor a wave's height there can grow with the wind. What
  grows is what the height in deep water and the period say: crests further apart, deeper troughs, broader bores,
  more lace in the surf, paler air over the breakers, and the measured white horses.
- **Whitecaps stay Callaghan's.** Monahan and O'Muircheartaigh's 3.84e-6 U^3.41 gives 10 % at 20 m/s against
  the measured 5 %.
- **The surf's carried foam goes down the wind, not down the bed's slope.** The slope turns over at a bar's crest,
  and the patches carried from the two sides met in a straight white stroke tens of metres long.
- **A gale's new detail is paid for by what it hides.** Ripple glints are not looked for where a whole storm draws none,
  the foam's picture is not read where there is no foam, the bed is not looked up where the water hides it, and streaks
  are worked out only on open sea (over 1.2 to 2.3 m deep, little other foam). Streaks bend by the gust field's large
  patches alone. With the rows the storm scenarios at 2560x1720 take 10.2, 15.1 and 14.1 ms (before them 10.6, 15.5,
  14.0; best of five, load under 6); the rows themselves are 0.3 to 0.7 ms of it.
- **Nothing is carried by a way that changes from place to place times the clock**: the surf's lace drifted up the
  slope like that, shearing more the longer the world ran and tearing where the slope turns over. It drifts down the
  wind.
- **Spray needs a step of a steep shore** (`steep_shore::spray_sites` reads `near_map`): deep water beside dry land
  alone put spray off a river's cut bank.
- **Shelter is the shelter the shader already had**, with the fetch and the depth: creeks, harbours and ponds keep
  their calm water.

### Measured and looked at

At 2560x1720, the least of eight alternating runs of 60 frames (other work on the machine swung single runs by
10 ms), against `look-all` with the same scenes:

| Scene | `look-all` | With the storm |
|---|---|---|
| `sea-faked-dutch-beach-4ms` | 6.5 ms | 6.5 ms |
| `sea-bay-tiles-4ms` | 14.6 ms | 14.7 ms |
| `storm-beach-faked` (20 m/s) | 8.6 ms | 10.1 ms |
| `storm-slate-headland-tiles` | 11.2 ms | 12.9 ms |
| `storm-estuary-tiles` | 12.8 ms | 14.4 ms |

A storm costs 1.5 to 1.7 ms (aim 1.5); each part of the sea about 0.2 ms of it.

### Known gaps

- Among the surf's foam on the shelf the streaks can hardly be told from it; they are seen on open water.
- The surf's rows of broken waves on a flat beach are less to be told apart than its foam.
- 20 and 24 m/s differ less at a glance than 14 and 20: the shelf is all surf at both.
- The run-up stops at high water: the sand above is the land's part of the shader.
- Spray is small, and a cliff behind a dry or very shallow rock apron has none. It is not sorted against trees.
- The storm's look follows the wind alone; a swell left from a storm raises the sea without it.

## Debug views of the water: what the shader is given (2026-12-10)

Twice a generator bug looked like a shader bug because nothing showed that the depth was zero across a river
mouth. A debug view replaces the water's look with one of the things the shader is given, in false colour. `D`
steps through them in the window and in the bench (off, depth, flow, kind, sea, wetness, filled, shelter, slope, phase, near, detail, circle, occlusion, breaking, shore, rock, off), the
legend is printed once as a view is chosen and is in the title; `world {"debug": "flow"}` over MCP and `call`
sets one (the answer carries the legend); `--debug <view>` is for `--picture` and `--bench-picture`, and the `bench`
tool's `draw` takes `debug`. It is one number in the view's uniform (`view.water.y`, `debug_view.rs`), so a
change rebuilds nothing; a debug view is drawn whether the living water is on or not.

| view | colours |
|---|---|
| `depth` | yellow (shallow) through teal to dark blue (the wave tables' deepest, 12 m, square-root scale); **magenta = painted water with no depth, the bug this view is for**; the drawing dimmed where there is no water |
| `flow` | the way it goes is the hue (red east, yellow-green north, cyan west, violet south), the speed is how far from grey (full at the river's 0.4 m/s), grey = still |
| `kind` | the tint the drawing gives the water, its differences stretched 8 times |
| `sea` | orange = fresh (river, lake), blue = the sea, the mouth's blend between |
| `wetness` | yellow = the field has water and the shader paints it, green = the field has water and nothing is painted (the bank, the reeds), red = painted where the field has none |
| `filled` | orange = the field has water where the drawing has none, pale blue = water in both |
| `shelter` | how much of the open sea's wave height gets to each place past the land upwind, black for none through red and yellow to white for all of it; sea only |
| `slope` | the local slope of the bed over 6 m, black = flat to white = 1 in 20; sea only |
| `phase` | where in its cycle the wave is at time 0, black to white, the crest where it falls back; blue = not a beach proper (floor, bank, mostly fresh); sea only |
| `near` | white = a beach (rows made from the depth), black = a floor (plane wave); sea only |
| `dew` | not the water's: the dew on each place, grey none, blue little to white 0.2 mm; dark where the sky is hidden |
| `detail` | the smallest detail a shader draws in full at each place ("A shader's detail goes by the same rule"): white = 3 cm, orange = 1 m, dark blue = 30 m and more, a dark line at 10 cm, 1 m and 10 m |
| `circle` | not the water's: the depth of field's circle of confusion, black sharp, orange in front of the focus, blue behind; the mild mode's when the mode is off |
| `occlusion` | not the water's: the ambient occlusion's term alone, white open to black closed in (the water draws as the look) |
| `breaking` | the swell's mean wave over the height it breaks at there at this tide, dark blue far from it, green half way, white where it breaks; red over it as much as a current against the waves raises them (full at 1.5); sea only |
| `rock` | not the water's: the bare rock of a cliff (`rock.rs`), grey no rock, green turf, orange the cliff's foot, brown the brow's soil, white the face (slate blue where the sea covers it at high tide), blue its bands, red its re-entrants; turf where the face is not yet wholly bare |
| `shore` | what the sea's mean wave does at a steep shore (steeper than 1 in 4; "The sea at a steep shore"): green = it plunges, yellow = it collapses or surges up the face, red = it breaks against a wall, blue = a wall throws it back, grey = it spills; bright inside the band of white water, dark out to where the shore is looked for (11 m); sea only |

On the river mouth of the start map (`--picture p.png --size 900x600 --view 213,-421,330 --tilt 0 --debug <view>`)
the views showed, for the first time at a glance: the depth continuous from the river into the sea (no step to
dry), the flow of the river setting west (cyan) and stopping dead at the mouth (the sea is grey: the generator's
flow is zero in the sea), and the sea share going from 0 to 1 over the mouth's blend.

### Decisions that look wrong and are right: the debug views

- **`kind` and `filled` are not read from a channel, because there is none.** The water field has four
  channels (depth, flow east, flow north, wetness) and the shader is given no kind and no mark of which
  samples the gap fill supplied. `kind` shows the tint the drawing gives each kind (a lake and the sea differ,
  a canal and a lake hardly do), and `filled` is where the field has water and the drawing has none, which is
  the gap fill and the margin past the shore together (the probe says exactly which, per sample:
  `filled_from_neighbours`). An exact kind and an exact fill would need a fifth channel or a second texture; not
  built, because the views answered what was asked without.
- **Magenta only where the shader paints.** The field's margin past the drawn shore has no depth either, and is
  no bug; it is shown as the shallowest yellow.
- **No arrows or streaks on `flow`.** Hue and strength read at a glance; arrows would have been a second
  pattern to get right at every zoom.
- Tests: the view reaches the uniform (`renderer.rs`), the world, the `world` tool, `--debug` and the redraw command
  of `P` all carry it, and two GPU pictures of the start map (`headless.rs`): in `flow` the river at (300, -400) is
  cyan and the closed lake at (383, -51) is the grey of a still water; in `depth` the points from 120 to 300 m east
  along the mouth (north -421) are all water depth colours, none magenta and none the dimmed drawing, and the colour
  does not step across the border.

## Tests: three commands (2026-12-10)

```sh
cargo test -p atrium-map                          # everyday: the pure tests, about 1.5 s run (2.4 s with the start)
cargo test -p atrium-map -- --ignored gpu::       # only the 12 that draw with a GPU adapter, about 45 s
cargo test -p atrium-map -- --include-ignored     # all of them; run this before a commit, about a minute
```

(`-- --ignored --skip gpu::` is the 66 that lay a map out, about 12 s.) The split is by what a test needs, in one
build (`#[ignore]`, so the pure tests' build is the same as ever and the slow ones show as "ignored" in every run
and are not silently absent; a feature gate would rebuild the crate each time the command changed):

- **A GPU adapter**: the test sits in a `mod gpu` of its test module (that is what `gpu::` selects) and says
  `#[ignore = "needs a GPU adapter ..."]`. With no adapter it fails loudly, or skips knowingly with
  `ATRIUM_BENCH_NO_GPU=skip` (`gpu::adapter_or_loud_skip`).
- **The generator's layout of a map**, which costs seconds in a debug build and is not the GPU: the test says
  `#[ignore = "lays a map out with the generator ..."]`. Measured on 2026-12-10, **this, not the GPU, was most of the
  19.8 s** (the GPU tests were a small part of it): 24 tests took 50 of the 53 serial seconds, each laying out the start
  map or a few (`fixtures.rs` lays each out once per run, so the first test to ask pays and the rest are fast,
  and a test that touches a fixture is slow in the run that has no other). A new test that uses `fixtures::`,
  `Headless::lay_out`, `Pipeline` or a probe of ground or water takes the second mark; if the everyday run
  grows past a few seconds, `cargo test -p atrium-map -- -Zunstable-options --report-time --test-threads=1`
  (with `RUSTC_BOOTSTRAP=1`) lists what to mark.
- `control::survey::Survey` keeps the land of a piece and the terrain made of it after the first question, so
  the tools' probes of one piece cost the layout once (before, each probe made the piece's land and water field again).

## The control surface: seeing and driving the map from outside (2026-12-10)

Written to the project's rule "MCP first, fast iteration" (`AGENTS.md`, `docs/mcp.md`): an agent should see
what Pascal sees and drive it, with numbers instead of a guess from a picture. The models are the sound
side's `crates/cli/src/mcp/` (stdio, hand-written protocol) and `crates/session/src/control/` (JSON lines on
loopback); the code is in `src/control/`, copied in shape and limits and **not shared** (see "What a shared
crate would need").

### Ways to start it

- The window, with the channel on: `atrium-map --control 0` (0 is any free port; it is printed and written to
  `<write root>/control-port`, and the file is removed when the window closes). Off unless asked; loopback only.
- MCP over stdio: `atrium-map mcp`. Bridged to a window with `--connect <port>` or `--connect` (the port is found
  in the file); with a map given (`--start`, `--coast`, `--blank`, `--file`) it is headless on that map; with neither it
  uses a window whose port file it finds and else is headless on the 30x26 start map of seed 1. It says which on
  standard error and in the server's instructions. Standard output carries protocol only.
- One tool from a shell: `atrium-map call <tool> '<json>' [--connect [port]] [map and root options]`, the
  answer printed as one line of JSON. The same code as the MCP server runs it.
- `--read-root` (default the repository) and `--write-root` (default `target/map-app/mcp`): files are read only
  under the first and written only under the second, links followed, by whole folder names (`roots.rs`).

### The tools, and one implementation each

`view`, `screenshot`, `probe`, `pointer`, `world`, `map`, `paint`, `undo`, `way`, `erase_way`, `storm`, `start`, `sound` ("Sound"), `bench` (`commands/`). A tool is
written once against `World` (`world.rs`), which the window (`app/world.rs`) and the headless world
(`headless.rs`, the same offscreen renderer `--picture` uses) implement; the channel carries the tool's name and
its arguments and the window runs the tool on its own thread, so the bridged and the headless answer are one
function. `bench` needs no world and runs in the process that is asked, never over the channel. The keys
that did the same thing (`W`, the wind keys) call the same change as the `world` tool (`keys.rs`). `P` in
the window writes a picture and a text line (camera, wind, time) under the write root and prints the
`--picture ... --view ... --tilt ... --turn ... --time ... --wind ...` command that redraws it
(`snapshot.rs`; a test reads the command back with the real parser).

### Another start map (2026-12-20)

One implementation, `Session::start_again`, reached by the **`start` tool** (`atrium-map call start '{"coast":
"cornish","seed":2,"columns":44,"rows":36}'`; what is left out stays as the map's start has it, `{}` only reads) and
by the keys **`M`** (the next seed, shift-`M` the one before, not under 1) and **`C`** (the next coast of
`Coast::ALL`). `N` was taken by `spawn`, so the seed is on `M`. The revision goes on, the history is emptied (undo
does not cross it), the whole new map is in view and shows as flat hexagons until its blueprint arrives. A map that
differs from its own start map is refused with a note; only the tool's `discard: true` loses changes, no key does.
The seed travels with each map (`Rebuild::seed`, `Layouts::set_seed`, `Pipeline::set_seed`) so the threads that laid
out the map before lay out the next of another seed: the chunks still in flight from the old map are dropped by the
fingerprint plan as after any edit.

**The trees of a chunk stand again when the last chunk of a revision has come** (`Screen::stands_beside`: the
chunks that arrived and the eight beside each). A chunk's trees stood the moment it arrived, their shadows draped
over what its neighbours held then; after a new start map the neighbours were still the old map's, and a Dutch wood's
shadow lay over a chalk cliff's heights as a grey sheet in the air (Pascal saw them after `C`). The same gap was there
for every edit, too small to see. It costs a second standing of the changed chunks and their neighbours per change.

### The days since a storm (2026-12-18)

How many muis of a sandy beach are open, and where its bar lies and how high, follow how long ago the last storm was
(tiles README, "The days since a storm"; Pascal: "a setting saved with the map: days since a storm"). It is part of the
map, so it is saved (`storm 5` after the rows of the `--file`), undone and redone, and a change of it lays the beach
out again. Three ways to the one implementation (`Session::set_days_since_storm`, a step of the undo history each):

- the **`S` key** steps the setting through nothing said (the beach as the generator makes it, which is that of five to
  fourteen days), 1 day (just after a storm: the bar further out and lower, few wide muis), 28 days (the bar welding
  on) and 56 days (welded: most muis filled in, no pool in the trough at low tide), and round again; shift-`S` says
  nothing again (`keys::step_storm`, `keys::STORM_STEPS`). The days are printed.
- the **`storm` tool** (control channel and MCP; `atrium-map call storm '{"days": 1}'`): `{"days": 3}` says it,
  `{"clear": true}` says nothing again, `{}` only reads; the answer has `days_since_storm`, whether the map changed
  and the revision, and `map` answers `days_since_storm` too. The same days say it twice: no step and a note.
- **`--storm <days>`** with `--picture`, after the paints and the ways. A map file says it in its own line.

The days also give the sea a storm's swell, settling over the days after (see "A storm's swell", above), and move
the tides the beach's current is solved at with the bar's crest (tiles README, "Solved in parts").

To see it: `--tide 6.21` (low water) with `--tilt 0` over a long beach, once with `--storm 1` and once with `--storm 56`;
the trough's pool and the muis show most at low tide. No bench scenario has it yet (a scenario's map text can carry the
line), so no bench picture changed with it.

### Drawn paths

The generator makes one walking path. A person can add their own, **ways**, and erase the generated one (the plan is
`docs/drawn-paths-plan.md`). A way is part of the map (`atrium_tiles::Way`,
`TileMap::with_way`), so it is undone, saved (`--file`, Cmd+S: `way footpath 12.3,-30.5 18.2,-34.0` after the rows) and
carried by the pieces with its width. Three ways to the one implementation (`Session::draw_way`, `erase_ways_near`,
`erase_generated_path`, each a step of the undo history): the tools `way {"kind": "footpath"|"track", "points": [[east,
north], ...]}` and `erase_way {"at": [east, north], "radius": metres}` or `erase_way {"generated": true}` (control channel
and MCP; `map` answers the ways and whether the generated path is there), and `--way kind=E,N:E,N` and
`--no-generated-path` with `--picture`. A way over a lake, a pond or the sea, or off the map, is refused and the error says
where. It is bridged over a ditch, a canal or a stream and gated through a fence or a hedge, kept bare of grass and
free of trees and reeds by its own width.

**The tool in the window.** The palette's first group has three more rows, `footpath`, `track` and `erase path`. With
`footpath` or `track` chosen a left drag over the map draws a way instead of turning the camera (middle and right drag,
the wheel and the keys still move it; every other choice is as before). The drag's ground points are walked every half metre
and each is averaged with the line round it over a bell curve 3 m wide (`atrium_tiles::smoothed_line`, 3 m by eye; the generated path is smoothed by the same rule), so a
hand's shake goes and a field path's bend of tens of metres stays; the ends stay where they were put, the line being
continued past each by its reflection. Cutting corners (Chaikin), tried first, kept every wobble longer than its 2 m
points (Pascal 2026-12-13: "some smoothing"). Releasing commits it as one
`Session::draw_way` step, and a drag shorter than 2 m commits nothing. A click without a drag sets a start and the next
click commits a straight way from it (Escape, or choosing another row, forgets the start; the preview follows the
pointer while a start is set). The end of a new way within 3 m of an end of another path snaps to it, else to its line
(`path_snap.rs`; the generated path counts, the stretches come from the pieces the window holds). A way whose end
snapped to the end of a drawn way of its kind becomes one with it, smoothed again for 9 m either side of where they
met (`TileMap::with_way`, Pascal 2026-12-13: two paths drawn from left and right should run into each other smoothly);
one that ends on another's side is a junction and stays a way of its own. While drawing, a
ribbon of the way's width lies on the ground, earth coloured and half see-through, red where `TileMap::with_way` would
refuse (over a lake, a pond, the sea or off the map); the refusal is the window title and the release or the click then
commits nothing and keeps the start (`path_preview.rs`; the colours and the opacity are `path_preview_*` in
`frame.look`, by eye). `erase path`: a left drag erases the ways within 2 m of the pointer, the whole drag one step of
the undo history; a click within half the width and 1 m of the generated path erases it (undo brings it back). The
decisions are pure (`path_tool.rs`, tested without a window); `Session` holds the state.

Two more tools of the control channel and MCP make this reachable without a hand: `choose {"choice": "footpath"}` picks
a palette row (as a click on it; `paint` still takes tile rows only and refuses a path tool) and `drag {"button"?,
"pixels": [[x, y], ...], "shift"?, "release"?}` presses at the first pixel, moves through the rest and releases (unless
`"release": false`), through the window's own pointer handlers, so it is the real gesture rule that runs. A headless world
has no pointer and refuses `drag` (use `way` and `erase_way`). The answer says whether the map changed, the revision, the
note, the choice, the number of ways and whether the generated path is there. Seen driven in the window: a footpath
dragged across a canal gets its bridge, a click-click track, a red preview over the lake, a footpath snapped onto the
generated path, an erase drag that cuts a way in two (one undo restores it), and a click that erases the generated path
(one undo restores it).

Known edges: a way drawn a moment ago is not a snap target until the window's refresh has brought its pieces (about a
second); which stretch is the generated path is not in the pieces, so a click counts as on it when the nearest stretch
is not within 5 cm of a drawn way; a drag erases drawn ways only, never the generated path; there is no control command
for Escape.

**On a slope** (checked 2026-12-19, when the generated path learned the ground: tiles README, "The generated path walks
the ground"; along a dike it now walks the dike's crest) the path is the drawing's bare earth draped over the ground, from above: the texture and the plants kept
off within half its width and its edge (`plants::on_the_path`) are laid by east and north, and the ground under it is
the surface's. On the steepest stretches the generator lays today (a dune's side at 0.37 in `marram-on-a-dune-close`,
0.44 on the 30x26 start map of seed 4, the one looked at; the start maps reach 0.449) it reads as a path on the slope, no wider than on the flat (1.4 m drawn on a
gradient of 0.44 is 1.53 m of slope across it). What a real cliff slope will need, not built: a tread cut level across
the path's width into the slope, with a cut bank above and a fill below, in the ground mesh and the generator's height
(now the path follows the slope across as well as along); steps where it climbs steeper than a person walks and
switchback corners where it turns on a face; and on a slope of 1 in 1 the drawing from above puts 1.4 m of path on 2 m
of face, so the width wants measuring along the ground there.

### Decisions that look wrong and are right

- **A probe reports what the shader is given, not what the generator says.** Water depth, flow, wetness and sea
  share come from `WaterField::at` of the nearest sample (the texture's own half floats), and a gap within 3 m
  is filled from its neighbours as it is for the shader and says so (`filled_from_neighbours`). A canal *tile* can
  therefore be dry at a point: the tile is a hexagon, the water a channel in it.
- **A picture of another size or camera never moves Pascal's view.** In a window a screenshot is the screen as
  it is, or a given camera drawn offscreen and the camera put back; a window refuses another size (it draws at
  its own), a headless world draws any (16 to 4096 a side). The window's renderer draws blue-first, so the
  readback swaps the channels; the picture was looked at and the colours are right.
- **A tile is addressed by row and column or by a point, never half of each.** Half a place is refused, not guessed.
- **The headless clock stands** (paused at 0, or where `world` set it), so two screenshots of one call are the same
  picture; the window's runs with real time until a tool pauses it.
- **Tests that need a GPU fail loudly** with none, as the bench's do (`ATRIUM_BENCH_NO_GPU=skip` skips them knowingly).

### What `map` derives, and what it could not find

The generator has no list of water features. `map` reads `Pieces::water` (the samples) and groups them
(`features.rs`): a *mouth* is where lake samples touch sea samples, a *line meets open water/pond/line* is where
two kinds of water meet along a line, and closed lakes and ponds are flood fills. It says what it could not find
(`not_found` in every answer): a line that branches from a line of its own kind is one body of water here, so
its junction is not listed; where a bridge, a gate or a dam crosses water is not in the water's samples; the
generator's own mouth (a river tile meeting a sea tile) is not exposed. `TileMap` has no tile iterator (counts
come from parsing its text form) and `Start` has no accessors (`MapSource.start_size` repeats the numbers). On
the start map of seed 1 it finds the mouth near (213, -421), the canal joining the river near (331, -345), 3 ponds
and 1 closed lake; the test pins those.

### What a shared crate would need

The sound side and this have the same line reader, limits, server, client, port file, roots and protocol, with
different tools. A shared crate (`atrium-control`) would hold `channel/`, `roots.rs`, the protocol and the
`Handler`/`Failure` types, and each app its tools. What stops it today: the sound side's session crate owns its
copy and this round did not touch it, and a crate boundary should be drawn with both consumers in front of it,
not one (this copy is a rewrite for the map's tools, so it has not been compared line by line with the sound side's). Until then a fix to a limit is made twice.

### Known gaps

- **The window was driven by hand only through `call` and the MCP bridge** (view, probe, world, screenshot,
  pointer, refusal of a size). The keys `P`, `W` and the wind keys through the new path, the pointer and last
  click after a real click, and `paint`/`undo` in a window were not tried by hand; `app/control.rs` and
  `app/world.rs` need a display and have no test.
- A probe lays out the piece it asks about (a debug build: a tenth of a second); there is no cache across pieces.
  For a profile, give `probe` the other end as well (`to_east`, `to_north`, `step`): one call answers for every point
  of the line (60 m in metres in under a second), where a call a point lays the map out each time.
- No `approve` over the tools, by design: a picture is approved by a person looking at it.

## Known gaps

- **The shader bench (2026-12-10).** The water's pipeline and the plants' reload live; the pipelines of the shared
  file alone (the ground as drawn, the trees, the walls) are made once, so a change to `shader.wgsl` reaches them
  only at a restart. Scenes with real tiles have no sharper detail pictures.
  The faked colours are not the generator's. The window (keys, title, reload, refusal) was run for seconds and its reload and
  refusal seen in the log, but the keys and the drag were not tried by hand. The approved pictures' tolerance
  is a judgement made on one machine. The depth of field and the occlusion have a scenario each, and
  their shader (`passes.wgsl`) is compiled in and does not reload live. The sheet's sketch crops are my reading of
  the sketches. No scenario for rain or trees yet; the ground has its grass ("Grass and flowers"). The generator gives no river mouth in a few tiles
  (a lake beside the sea joins it over the whole width of the tiles), so the river mouth is faked.
  **The sea shader's `SEA_FLOOR` of 2.5 m** is the generator's; a faked beach deeper than that (`floor=6`) draws
  its rows only down to 2.5 m and a plane wave beyond.

- **The surf on the real beach (2026-12-10).** The rows are as continuous as the depth is, so wherever the generator's depth
  has a crease (where two coasts meet, a headland) they have a corner there, not a rounded bend: the ring of 8 m rounds
  only the sharpest. The shelter map has no diffraction (a shadow's edge is only as soft as the sea's spread) and no
  new waves grow in a lee however long it is, and a wave that comes in slantwise keeps its whole height. Where a creek or river cuts the
  beach (steeper than 1 in 20) the rows give way to a plane wave over the cut, so a creek mouth has a patch of unrest 10 m
  across. Foam is thin lines with gaps from the crest heights, a lace edge from `crest_foam` and a small wobble of the crest
  (`surf_wobble`); the sketch's lines are slantwise and trail more lace. Judged on stills only.
- **Wind and water (2026-12-10).** The fetch per compass point has no source. The ripple fetch ends at the
  chunk (128 m). The river's mouth is a shallow bar because that is the generator's depth, so there is no dark
  channel as in the sketch. The sea's swell is a plane wave along the wind away from a beach, so it does not
  bend round a headland; behind one it is lower (the shelter map). The wind is one value for the map: no gusts in time or place, and the sound
  of rain and thunder does not read it yet. Mark velocity is written twice (Rust, WGSL) and kept equal by reading.

- **Input has only been tested as logic.** Nobody has watched the window since the camera: the left-drag
  turn and tilt, the grab of the ground, the wheel's and the pinch's size and sign, the trackpad's two-finger
  move and Option-turn, the rotate gesture's direction (winit: positive is counter-clockwise, derived to turn
  the view the same way), the click against drag threshold and `T` are untested by hand. The window was
  started and ran with `--timings` and nothing on stderr but the timings; `--picture` frames of the whole
  map, a 70 m view at tilt 60, tilt 50 turned 40 degrees, a one-tile start and spots were looked at.
- **The rising ground has not been looked at in the window or driven by hand.** Pictures (`--picture`) at
  tilt 70 and 50 from four turns, the rim and a dike close and low, and a raised blank tile were looked at;
  pointing, grabbing and painting on hills are tested as logic and by pictures with `--paint`, not clicked.
- **The tree's look is copied from the generator, and its numbers are mine where it has none.**
  `trees.rs` has `PATCH_SIZE`, `PATCH_OFFSET`, `LIT_WHITE` (`CROWN_LIGHT_OPACITY`), `UNDERSIDE_KEEPS`
  (`BASE_SHADE`), the shadow's colour, opacity and offset and the outline width (0.25), all from
  `crates/tiles/src/svg/tree.rs` and `palette.rs`, which the crate does not export; a change there is not seen
  here. `UNDERSIDE_BELOW` has no source: it is my threshold.
- **Scrub with its crown's middle under the ground was not seen.** Nothing I could lay out (the 30x26 start map,
  one-tile woods, a willow lane) has a `crown_middle` under 1.2 m. `TreeInstance` copies the value with its sign
  and the shader puts the ball there, so the ground should hide the lower half by the depth test, but it was not
  drawn once. A test holds the copy only.
- **A crown that reaches over the rim stays whole**, so woods at the rim hang over the soil wall and the paper
  beyond. That is the generator's rule ("draw it whole"), and looks like a tree at a cliff's edge.
- **The camera can be inside a crown.** There is no collision, so a close low view in a wood puts the camera in a
  crown, where the near cut shows its inside. It was seen at 40 m across in the middle of a wood.
- **A chunk's trees are drawn by size (below, "Drawn by size on the screen"), but every chunk's are still held**,
  and a shadow vertex is 24 bytes (see above).
- **A spot behind a crown is hidden by it**: spots are on the paper and depth-tested, as everything in the world is.
- **The soil colour is copied.** `walls::SOIL` is the generator's `SOIL` (`crates/tiles/src/svg/palette.rs`),
  which the crate keeps to itself; a change there is not seen here.
- **The camera can be inside a hill or under a hilltop.** There is no collision between the camera and
  the ground: a low view that is moved onto a 20 m hill goes into it. The target is on the paper and the
  distance is from the paper, so only a close, tilted view of a high place meets it.
- **Detail level and the chunk choice for detail still take the ground to be at 0** (see above); the
  sight does not. Closer ground under a hill than the level assumes is a little blurrier than it could be.
- **A ray over the map's rim lands on the paper, not on the wall of the far side or the air.** Past the map is
  the plane at 0, as the paper always was.
- **Heights are the generator's, and the app has no way to inspect them but the picture.** The worst
  case (a 20 m hill at the near edge, tilt 70) is a unit test of the sight, and was looked at in pictures; the
  rest of the pointing is tested on the start map's highest hill.
- **No share code for a one-tile start.** `atrium_tiles::TileMap::shared` takes a `Start` and makes a map
  from it, and the share code says how to make the same map; a map begun with `--blank` is not made from a
  start, so the title shows none, and Cmd+S with `--file` is the way to keep it. A code for any map would be
  a format for the whole map in `atrium_tiles`; none is invented here. `TileMap` has no `Default`
  and no way to say where its tiles are (the reason `extent.rs` reads the text form).
- **Detail at 4096 is slow in a debug build** (0.5 s of one thread a chunk, 4 chunks on 4 cores of 13): a
  window of four close chunks takes about 3 s to settle. Drawing one chunk in bands across the idle cores
  would make it a fraction of that; not done.
- **The whole map at tilt 50 leaves empty paper above and below**: the fit is by width, and the map is
  wider than tall on the screen. It could be shifted; it was left centred.
- **The edit is the generator's.** 0.42 s of 0.45 s on 30x26 and 0.92 s of 0.97 s on 44x36 is
  `Layout::new` and `Layout::pieces()`, run again from nothing for every tile; the app's part is 30 to
  120 ms. A change that made the layout incremental would be the generator's.
- **A refresh in progress is not abandoned for a newer edit**; with a slow drag each edit waits for the
  one before it (0.45 s on 30x26).
- **The extent reads the text form of the map**, which is a parse of another crate's output; a
  `TileMap::bounds` would replace `extent.rs`.
- **Detail is bounded by 4096 px a chunk** (32 px/m); closer than that the ground is a magnified picture,
  as the top view's 48 px/m limit allows.
- The first piece with text waits for the fonts if the layout was quicker than they are (up to 0.17 s warm;
  the cold read was 2.6 s once and was not measured again).
- The palette is 700 logical pixels tall; a shorter window cuts the last rows.
- There is no new-start command, no save as. The window title is the only place a
  refusal shows.
