# atrium-map

A desktop app (macOS first) that shows the hex-tile landscape of `atrium-tiles` in a window, seen at an
angle with real perspective over ground that really rises (the generator's heights, in metres, no
exaggeration), and lets a person lay tiles on it by hand, starting from one tile if they like. It is the first two steps of `docs/map-creation-plan.md`: the blueprint in a window, and placing by
hand. No audio, no game engine, no UI toolkit: winit for the window, wgpu for the
drawing, resvg to turn the generator's SVG into a picture. ("Blueprint" is the page's picture of the map,
the generator's drawing as the window shows it; the session and the worker still say so.)

```text
atrium-map [--start <columns>x<rows> | --blank [<kind>]] [--seed <n>] [--file <path.map>] [--timings] [--threads <n>]
atrium-map --picture <out.png> [--size <w>x<h>] [--scale <f>] [--view <east>,<north>,<metres across>]
           [--tilt <degrees>] [--turn <degrees>] [--pointer <east>,<north>]
           [--paint <row>,<column>=<kind or tool>]... [--choose <kind or tool>]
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
overall and within 2 px of a border. `--view` is the point looked at and the metres of ground across the
map area at that point; the window starts tilted 50 degrees, north up, with the whole map in view.

### Controls

Pascal's own choice (2026-12-10), not the first design (which had a right-drag turn and zoom about the
pointer). **None of it has been tried by hand**: the logic is tested (`gesture.rs`, `camera.rs`,
`screen.rs`), the window was only started.

- Left drag turns (sideways) and tilts (up and down) the camera round the point looked at, which stays
  in the middle of the map area. Middle and right drag move along the ground: the ground that was under the
  pointer at the press stays under it, at any tilt and turn; above the horizon, where the ray meets no
  ground, the point looked at moves by the pointer's distance at its own scale.
- The wheel zooms and so does a pinch, about the point looked at and not about the pointer.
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
  degrees looking at the same point.
- No spot is shown under the pointer while a drag is turning or moving.

## How it is built

Decisions are pure and tested without a window or a GPU; the window and the GPU do what they decide.

| file | decides |
|---|---|
| `camera.rs` | the camera: perspective projection of the ground, the ray of a pixel, pan, zoom, turn, tilt, limits |
| `sight.rs` | the part of the ground the screen sees, as a convex polygon (the hull of the screen's corners on the paper and on the highest ground); which chunks it touches |
| `terrain.rs` | the ground: a mesh for each chunk from its `Heights`, the height at a point (the same triangles), the ray against the ground |
| `rim.rs` | which sides of which tiles are the map's rim: the one rule the walls are made from |
| `walls.rs` | the soil walls along the rim: triangles from the rim and the terrain |
| `gesture.rs` | what a press is: a click, a turn, a stroke, a pick or a grab |
| `spots.rs` | the empty places that touch the map: the one rule shared by the pale hexagons and the tool |
| `screen.rs` | what a scroll, pinch, wheel or grab means; which chunks, detail and palette are current |
| `chunks.rs` | the page as chunks, one for each of the generator's `Piece`s: their ground, which touch a rectangle, the order to draw them |
| `plan.rs` | from two lists of fingerprints, which pieces to draw and which chunks to drop |
| `shown_page.rs` | which chunks of the window are in, whatever order they arrive in |
| `extent.rs` | the ground the page covers, from the map's tiles |
| `scene.rs` | the frame as an ordered list of draws: the ground, the walls, the pending hexagons draped on the ground and the spots in the world, the palette in pixels |
| `session.rs`, `tool.rs`, `stroke.rs`, `history.rs` | what a gesture changes, the refresh bookkeeping, undo |
| `detail.rs` | which chunks get a sharper picture and how sharp, the memory budget, what to ask for and what to drop |
| `palette.rs`, `palette_svg.rs` | the rows and the SVG they are drawn from |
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
  generator's 128 m squares fixed to the world, each drawn at a fixed 4 px/m (512 px); `chunks::ground`
  is tested against `Piece::corner`. After an edit the map is laid out, cut into pieces
  (`Layout::pieces()`), and the fingerprint of every piece is compared with the fingerprint of the chunk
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
  inside 512 px, which is what is shown, is not affected. `seams.rs` counts the band apart (`EDGE_BAND`),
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
- **Perspective is the GPU's, through the clip-space `w`; there is no depth buffer** (`camera.rs`,
  `scene.rs`). The CPU turns a ground corner into window pixels and multiplies the clip coordinates by its
  depth in front of the camera (which is linear in east and north, the ground being flat), so the GPU
  interpolates the picture's coordinates perspective-correctly and the chunks need no projection matrix of
  their own. Every corner is worked out once per ground corner, so two chunks that share an edge share its
  pixels to the bit and there is no crack. A chunk that crosses the near plane (0.5 m in front of the
  camera) is clipped to it before it is cut into triangles: a corner behind the camera has no pixel. The
  ground has no height yet: `camera::ground_height()` is the one place that says so (0), and the ray, the
  projection and the sight all ask it.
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
  screen; a tilted screen has no one scale). Base is the 512 px chunk; the detail levels are 1024, 2048 and
  4096 px for the same 128 m (8, 16 and 32 px/m), with the same 4 m gutter in proportion (a level/32 px
  gutter, with mips down to a 1 px one: 6, 7 and 8 levels). The level is chosen from the scale at the
  nearest ground of the chunk (the camera's own `nearest_depth`), with a tolerance of 1.2 so that a view that
  is a hair over 4 px/m does not ask for 1024. At rest (250 ms without a move) it asks for the missing ones,
  nearest first, on all cores on a thread of its own (so an edit never waits for a 4096 picture), and keeps
  each by (fingerprint, level). The budget is **1 GiB of GPU memory, mips included** (a 4096 picture is
  101 MB, a 2048 25 MB, a 1024 6 MB); past it the pictures longest unwanted go first, and a request is cut to
  what fits. An edit's fingerprint changes drop the pictures of the chunks it changes, and asks in flight for
  them are forgotten; a result drawn from an older revision of the map is refused. The drawing threads hold
  at most 640 MB of pictures at once. Mip chains are made with an exact halving of even sizes
  (`Image::halved_evenly`, 7 times faster than the general mean, tested equal to it).
- **A chunk is drawn from the sight, not from a rectangle.** The ground the screen shows is a quadrilateral
  once the camera is tilted; `chunks::nearest_first` orders by it and the detail asks for the chunks it
  touches and nothing more.- **Five threads of worker, not one.** The refresh and its chunks, the detail (on a thread of its own),
  the fonts, the palette. Each takes only the newest request: ten edits during a refresh are one refresh
  after it, and the app asks again when one finishes if the map changed. A refresh in progress is not
  abandoned for a newer edit: the session asks for one at a time. Skipping a refresh loses nothing, since
  the pieces drawn are compared with those of the newest map.
- **A step of the history is the map to go back to, not the inverse of each change.** Restoring a tile's
  kind, mark and absence one by one is where undo bugs live; a map is some hundreds of tiles.
- **The flat hexagon of a change goes when a blueprint of that revision or a later one arrives**, not
  when "a refresh finishes": an edit made during a refresh is still shown flat after it.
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
  the cells that touch the gap, so there is paper there (height 0) and no sheet pulled down to a hole.
  `Terrain::height` (every lookup: pointing, walls, draped hexagons, the camera's idea of the highest
  ground) and the ray's hit use the same rule on the same triangles, so what is pointed at is what is
  drawn; `terrain.rs` tests the lookup against the mesh's own vertices by barycentric coordinates, which does not
  go through the lookup. Full resolution was measured and is cheap (below); no coarser mesh exists, and
  none should be added unless a measurement asks for it.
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
- **The rim is a wall of soil, from the surface down to 0, and nothing where the surface is 0** (the sea has
  no cut face). The wall's sides are what `rim::of` says: a tile's sides whose neighbour has no tile,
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

## Measured (release, this Mac, 14 cores, 13 draw threads unless said)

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
chunk (129x129 vertices) and are held next to the 1 MB of each chunk's 512x512 picture; the
frame costs at most 1.5 ms more than flat in these measurements. The edit is unchanged: it is the generator's.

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
back (the second is the same frame again, after the pipelines are made, which is what each frame of the window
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

## Known gaps

- **Input has only been tested as logic.** Nobody has watched the window since the camera: the left-drag
  turn and tilt, the grab of the ground, the wheel's and the pinch's size and sign, the trackpad's two-finger
  move and Option-turn, the rotate gesture's direction (winit: positive is counter-clockwise, derived to turn
  the view the same way), the click against drag threshold and `T` are untested by hand. The window was
  started and ran with `--timings` and nothing on stderr but the timings; `--picture` frames of the whole
  map, a 70 m view at tilt 60, tilt 50 turned 40 degrees, a one-tile start and spots were looked at.
- **The rising ground has not been looked at in the window or driven by hand.** Pictures (`--picture`) at
  tilt 70 and 50 from four turns, the rim and a dike close and low, and a raised blank tile were looked at;
  pointing, grabbing and painting on hills are tested as logic and by pictures with `--paint`, not clicked.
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
