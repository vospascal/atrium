# Hex Map lessons 1: the grid, its shape, and chunks

Covers parts 1 to 5 of Jasper Flick's "Hex Map" tutorial (Catlike Coding, Unity and C#): the grid and its
coordinates, colour blending, elevation and terraces, irregularity from noise, and larger maps in chunks.

Read in full on 2026-12-10. Unity terms are translated; "cell" is the tutorial's word for our "tile".

## [Part 1: Creating a Hexagonal Grid](https://catlikecoding.com/unity/tutorials/hex-map/part-1/)

**What it builds.** A rectangle of pointy-top hexagons drawn as one mesh, each cell six triangles from its
centre, with a coordinate label on every cell. A click finds the cell under the pointer and recolours it, and a
small palette picks the colour. The coordinate work (offset, axial, cube, and position to cell) is the part
that lasts.

**Ideas worth keeping**

- **Why hexagons.** A square has two kinds of neighbour (edge at distance 1, diagonal at √2); a hexagon has
  six neighbours that are all edge neighbours at one distance. Every later rule (blending, slopes, movement)
  has only one case per direction.
- **The two radii.** Outer radius R (centre to corner, equal to the edge length) and inner radius
  r = R·√3/2 ≈ 0.866·R (centre to edge midpoint). Neighbouring centres are 2r = √3·R apart, and rows are
  1.5·R apart. The author takes R = 10 units.
- **Corners as a fixed table.** The six corner offsets of a pointy-top hex start at the top and go clockwise:
  (0, R), (r, R/2), (r, −R/2), (0, −R), (−r, −R/2), (−r, R/2). The table repeats the first corner at the end,
  so "corner i and corner i + 1" needs no wrap-around.
- **Store a rectangle, compute in axial.** Storage is offset coordinates (column x, row z) so the map is a
  rectangle and the index is x + z·width. The centre of an offset cell is
  x_world = (x + z/2 − ⌊z/2⌋)·2r, z_world = z·1.5·R. The ⌊z/2⌋ term pulls every second row back, which turns
  the rhombus that plain axial placement gives into a rectangle.
- **Axial and cube coordinates.** Axial X = x − ⌊z/2⌋, Z = z; the third coordinate Y = −X − Z is never
  stored. In cube form every step to a neighbour adds 1 to one coordinate and takes 1 from another, so the six
  directions are uniform. Distance is (|ΔX| + |ΔY| + |ΔZ|)/2.
- **Position to cell, with the rounding fix.** Divide: x = p_x/(2r), then shift by the row,
  o = p_z/(3R), X = x − o, Y = −x − o. Round all three. Near an edge the rounded values can fail to sum to
  zero; then the coordinate that moved most in rounding is the wrong one, and it is rebuilt from the other
  two. This is the standard "cube round".
- **Brute force first.** Every click rebuilds the whole mesh, on purpose, until the mesh is complicated
  enough that a shortcut would be a guess.
- **Pointing goes against the drawn mesh.** The click is a ray against a collider made from the mesh that is
  drawn, so what is pointed at is what is seen.
- Unity-only: prefabs, label canvases, an inspector drawer, the event system that keeps a click on the palette
  from painting the map (general lesson: input over the interface must not reach the world).

**Traps the author hit**

- Corner i + 1 ran off the end of the table for the sixth triangle; fixed by a seventh entry equal to the first.
- Position to cell gave coordinates that did not sum to zero, only near edges; found by logging whenever the
  sum was not zero, fixed by the rounding rule above.
- The inner-radius aside on the page prints 0.886 for √3/2; the code's constant, 0.866, is the right one.

**For us**

- Cube rounding: we already do it, `Hex::containing` in `crates/tiles/src/hex.rs` (always applies the fix
  instead of testing the sum first; same result). `Place::at` in `crates/tiles/src/place.rs` wraps it, with a
  test that points near every corner land in the right place.
- Offset outside, axial inside: we already do it. `Place` (row, column, "odd-r") is the public form and axial
  `Hex` stays private (tiles README, "Changing a map by hand"). Ours differs in two ways that matter: rows run
  south, and maps grow north and west, so rows and columns can be negative. The tutorial's `z / 2` is integer
  division that truncates towards zero, which is wrong for negative rows; ours writes `(row - (row & 1)) / 2`
  (`crates/tiles/src/api.rs`, `hex_at` and `column_of`), which is exact for negative rows too. Anyone porting
  code from the tutorial must keep that.
- Corners: ours go further. The tutorial's corners are floats added to a float centre, so two cells meeting at
  a corner agree only if the floating-point sums agree. Ours are integer keys on a corner lattice
  (`hex.rs`, `corner_key`, `door_key`), and the 3D model's lattice finds every vertex by an integer key, so
  neighbours share edge vertices exactly (tiles README, "The 3D model").
- Our size: `SPACING` 29.44 m is the tutorial's 2r, so our R = 17.0 m and rows are 25.5 m apart.
- Pointing against the drawn surface: already done, `Terrain::hit` (map-app README, "Pointing is a ray
  against the ground, not against the paper").
- Coordinate labels: our equivalent is the `probe` tool of the control channel, which answers the row,
  column and kind of the tile under a point (`crates/map-app/src/control/probe.rs`). It serves an agent better
  than labels drawn on the map; a label overlay is not needed.

## [Part 2: Blending Cell Colors](https://catlikecoding.com/unity/tutorials/hex-map/part-2/)

**What it builds.** Neighbour links between cells, then colour transitions between neighbours. It ends with a
decomposition of the hex grid into three shapes (solid cores, two-cell bridges, three-cell corner
triangles), each made by exactly one cell.

**Ideas worth keeping**

- **Directions as a small ring.** Six named directions (NE, E, SE, SW, W, NW) with opposite(d) = (d + 3) mod 6,
  next and previous with wrap-around. All neighbour logic is phrased in directions, not indices.
- **Neighbours stored as links, set both ways at creation.** While cells are made row by row, a new cell links
  to the ones already made: west always; on even rows south-east at i − width and south-west at i − width − 1;
  on odd rows south-west at i − width and south-east at i − width + 1. Setting one direction also sets the
  opposite on the other cell. Border cells end up with two to five neighbours. The author notes the
  alternative, looking neighbours up from coordinates each time.
- **Solid core and blend ring.** Each cell keeps an inner hexagon of solid colour (the corners scaled by a
  solid factor, 0.75 here) and blends only in the outer ring. A vertex where three cells meet needs the
  average of all three colours, or a hard line appears.
- **Bridges, not trapezoids.** The ring between two cells becomes a rectangle straight across the edge: from
  the solid corners, move by the bridge vector, (corner_d + corner_{d+1})·(1 − solid factor). That leaves a
  triangle where three cells meet, filled with the three cell colours.
- **Each shared shape has one owner.** A bridge is shared by two cells and a corner triangle by three, so
  each is made only by one of them: bridges only in the first three directions (NE, E, SE), corner triangles
  only in the first two (NE, E). The third corner of the triangle is found by walking the next direction's
  bridge from the end of this one. No colour averaging is needed after that: each vertex carries one cell's
  colour.
- **A missing neighbour means no shape.** At the border, a bridge or triangle is skipped instead of being made
  towards a stand-in.

**Traps the author hit**

- Blending across the whole hexagon made a blurry mess where cells could not be told apart; the solid core
  fixed it.
- A border cell used itself as a stand-in for its missing neighbours. Neighbouring border cells disagreed on
  the stand-in colour, so hard lines stayed along the border; the fix was to make no shape there at all.
- The trapezoid blend let the two side cells leak into a bridge between two cells; cutting the trapezoid to a
  rectangle fixed it.
- The first full triangulation made every bridge twice (once from each cell), overlapping; ownership by
  direction fixed it. The author says plainly that the simpler structure only became visible after the
  complicated one was working.

**For us**

- Neighbour links: does not fit. Our neighbours come from coordinates (`Hex::neighbour`) and the map is a
  lookup by hex (`kind_at`). A map that grows every way and is changed one tile at a time keeps no links to
  repair, which is the right choice for us.
- Three shapes, one owner each: we already have the same topology in other words. Our hex has a centre, six
  doors (shared by two) and six corners (shared by three), with integer keys (tiles README, "Centres, doors,
  corners"). We draw regions with outlines rather than a mesh per tile, so the ownership rule is not needed
  in the drawing. It is the rule to use later if the ground is ever made per tile on the GPU for a map too
  big to rasterise from SVG: one owner per edge and per corner, picked by direction.
- Colour blending by vertex colour: does not fit. Our ground picture is the generator's drawing, with
  borders grown or laid out through the doors (tiles README, "Borders go through the doors, not the
  corners").

## [Part 3: Elevation and Terraces](https://catlikecoding.com/unity/tutorials/hex-map/part-3/)

**What it builds.** Each cell gets an integer elevation level, and connections between cells become flat
ground, terraced slopes, or cliffs, decided by the level difference. Every configuration of three cells at a
corner is triangulated, including terraces meeting cliffs.

**Ideas worth keeping**

- **Integer levels times a step height.** Elevation is an integer; height = level·step. Step 5 units here
  (on a 10-unit cell), reduced to 3 in part 4.
- **A connection type from the pair.** Same level: flat. Difference of exactly one: slope. More: cliff. The
  type is a pure function of two levels, and everything after asks it.
- **Terrace interpolation.** With T terraces per slope there are S = 2T + 1 steps (T = 2, so 5). Step i moves
  horizontally by h = i/S and vertically by v = ⌊(i + 1)/2⌋/(T + 1). The integer division makes height change
  only on odd steps, so even steps are flat treads. Colours are interpolated with h alone. A strip of quads
  walks i from 1 to S.
- **Canonical rotation before the cases.** A corner touches three cells. The author rotates the three
  (keeping their winding) so the lowest is "bottom", then names the case by the types of the left, right and
  top edges. That turns every combination of three edge types into a short list: SSF, SFS, FSS (terraces round both sides), SCS,
  SCC, CSS, CSC (a slope meeting a cliff), CCSR, CCSL (two cliffs and a slope on top), and FFF, CCF, CCCR,
  CCCL (one plain triangle).
- **Terraces meeting a cliff.** The terraces cannot run on into a cliff, so they collapse to a boundary point
  on the cliff edge, one level above the bottom cell: b = 1/|E_cliff − E_bottom|, boundary =
  lerp(bottom, cliff top, b). Below it, each terrace step is a triangle fanned to the boundary; above it,
  another fan if the top edge is a slope, else one triangle. Placing the boundary one level up, not at the
  cliff's corner, avoids long thin triangles on a high cliff and leaves the upper terraces free.

**Traps the author hit**

- Terracing every edge looked wrong on big differences (thin terraces with big jumps) and was wasted on flat
  ones; the three connection types fixed it.
- An empty case method showed up as holes only for some corners, depending on which cell was rotated to the
  bottom: the case list has to be complete before it looks right anywhere.
- For the two-cliffs-and-a-slope cases the existing methods were reused with the top cell as "bottom", which
  made the interpolator b negative and the triangulation wrong; the fix takes its absolute value.
- Keeping terraces level against the cliff was considered and rejected: the quads would not be planar and
  looked messy.

**For us**

- Discrete levels and terraces: do not fit, on purpose. Our height is one continuous function of the world in
  metres (tiles README, "Height is one function of the world, not blended per tile from tile centres"), and a
  raised tile is a kernel that sums with its neighbours into ridges and plateaus, so two raised tiles are one
  ridge and not two steps ("Hills are a function of the world made from tile centres"). A Dutch landscape has
  no terraces, and our rule is real size with no exaggeration.
- Connection type as a pure function of a pair: we already do this where it matters, in `meet.rs` (what
  stands where two grounds meet) and the line families' `joins` (tiles README, "The model").
- Canonical rotation and a named, complete case list: worth keeping as a habit for any rule about three tiles
  at a corner (our "a triangle of links loses one, in a fixed order of preference" is one). The tutorial's
  holes appeared only for some rotations, which is exactly what our house rule "a check finds the class, not
  the case" asks a test to catch: a test that lays every combination of roles round one corner and checks the
  result, not one picked map. Not checked whether such a test exists for our corner and junction rules.

## [Part 4: Irregularity](https://catlikecoding.com/unity/tutorials/hex-map/part-4/)

**What it builds.** Every vertex is moved by coherent noise so the honeycomb looks natural, cells stay level,
each cell gets a small height offset, and cell edges are cut into thirds so outlines can wander. The cracks
that the moving opens where terraces meet cliffs are closed.

**Ideas worth keeping**

- **Noise must be a function of position.** The displacement has to be the same every time the map is built,
  or the map would jump on every edit. Coherent noise (multi-octave Perlin) keeps nearby points moving
  together. Shared vertices stay shared because both cells sample noise at the same unmoved position.
- **Four noises in one texture.** A tiling texture of fractal Perlin noise holds a different pattern in each
  of its four channels (mean 0.5), read with bilinear filtering. It is data, not colour: no sRGB conversion,
  no compression, no mip levels. Reading a texture is cheaper than computing octaves, at the cost of memory
  and visible repetition.
- **Centre the noise, then scale it.** Displacement = (sample·2 − 1)·strength. Strength 5 on a cell of
  radius 10 gave at most √75 ≈ 8.66 units, later lowered to 4 (at most √32 ≈ 5.66 in the plane).
- **Scale the sampling to the world.** Sampling at world position × 0.003 makes one texture span 333 units,
  about twenty cells; repetition is then only noticeable on a featureless map, about every twenty cells.
- **Level cells, vary the cell.** Moving vertices up and down made labels and terraces a mess, so only the
  two horizontal coordinates are moved. Height variety comes from one offset per cell instead:
  (sample·2 − 1)·1.5, half of the final step height of 3.
- **One source for a cell's height.** All vertices that belong to a cell read the same stored position.
- **More vertices per edge.** Each edge is split into thirds (four points), so a cell has 18 sides after the
  moving. A small "edge" type of four points with a fan (centre to edge) and a strip (edge to edge) keeps the
  triangulation code as short as before.
- **Move once, and only what may move.** Points that are made by interpolating between other points must be
  made from the moved points and then left alone. The boundary point on a cliff is interpolated between the
  moved ends of the cliff edge and is not moved again; every other point of those fans is moved explicitly.

**Traps the author hit**

- Noise in 0 to 1 pushed every point one way and covered the labels until it was centred.
- Sampling at raw world coordinates tiled the texture every unit, so neighbouring vertices got unrelated
  values and terraces tore apart; scaling the sampling fixed it.
- The per-cell height offset opened cracks where code still read level times step; reading the stored
  position everywhere fixed it.
- Cracks where terraces meet cliffs: the boundary point got noise of its own and left the cliff edge; the
  same with one plain triangle in the two-cliffs case. Fix: build from the moved ends, do not move again.
- Tuning at the end: solid factor 0.75 to 0.8, step height 5 to 3, noise strength 5 to 4, because a cell that
  strays too far is hard to point at and to fill.
- Unity-only: a texture in a static field is lost when scripts reload; it is set again on enable (general
  lesson: whatever a live reload can drop, the reload must restore).

**For us**

- World-fixed noise, sampled at the unmoved point: we already do it. The warp (`crates/tiles/src/layout/warp.rs`)
  is value noise of the point and the seed, two octaves (12 m wavelength at 3 m, 5 m at 0.8 m). Ours goes
  further where the tutorial cannot: the warp fades to zero over 6 m at the rim and along every straight line
  (tiles README, "The rim is never warped" and "The warp is held still along straight lines"), so straight
  ditches stay straight and the rim stays exact. For scale: our largest move is about 0.22 of a tile's radius
  (3.8 m of 17 m), the tutorial's 0.4 per axis.
- "Move once, and derive from moved points": we already follow it. Winding lines are splines through control
  points that are doors and centres, so two lines that share a door meet at the same point after the warp
  (tiles README, "A line crosses its hex from door to door").
- Data textures are not colour: our water field texture is a float format (`crates/map-app/src/renderer.rs`,
  `Rgba16Float`), and the water shader makes its noise from a hash, with no noise texture
  (`crates/map-app/src/water.wgsl`, `hash4`, `value_noise3`). If a noise texture is ever added for the ground or
  for bigger maps, the tutorial's settings are the ones to use: linear, uncompressed, bilinear.
- Level cells with a per-cell height offset: does not fit; our height is continuous and the warp is in the
  plane only.
- Splitting edges into more points: does not apply; our outlines are chains through doors with their own
  smoothing.

## [Part 5: Larger Maps](https://catlikecoding.com/unity/tutorials/hex-map/part-5/)

**What it builds.** The grid is cut into chunks of 5 by 5 cells, each with its own mesh, and an edit
rebuilds only the chunks it touches, once per frame. A camera rig with zoom, pan and turn, and an editor with
a brush radius and separate switches for colour and height. A map of 20 by 20 chunks (10 000 cells) works.

**Ideas worth keeping**

- **Why chunks.** One mesh has a size limit, and one big mesh must be rebuilt whole. Larger chunks mean fewer
  draw calls; smaller chunks are culled better against the view. The author picks 5 by 5 and leaves tuning
  for later. The map's size is given in chunks, so it is always a whole number of them.
- **Cell to chunk.** chunk = (⌊x/5⌋, ⌊z/5⌋) of the offset coordinates; the local index is
  (x − 5·chunk_x) + 5·(z − 5·chunk_z). Each cell keeps a reference to its chunk.
- **A change dirties its chunk and its neighbours' chunks.** A cell's geometry reaches only its six
  neighbours (bridges and corners), so a change can only alter its own chunk and the chunks of neighbours in a
  different chunk. That bound is what makes the local rebuild exact.
- **Mark dirty now, rebuild once later.** Marking is a flag; a late pass in the frame rebuilds every dirty
  chunk once, after all edits of that frame. A brush that touches many cells costs one rebuild per chunk.
- **Skip an edit that changes nothing.** A setter returns early when the value is the same, so no rebuild is
  asked for.
- **Shared scratch buffers.** The vertex, colour and index lists are only used while one chunk is being
  built, so all chunks share one set. At 20 by 20 chunks this saved over 100 MB of allocation.
- **The camera rig.** A pivot on the ground, a swivel for the pitch under it, and a stick for the distance.
  Zoom z in 0 to 1 interpolates the distance (250 to 45 units) and the pitch (90 degrees, straight down, when
  far out; 45 when close), so a far view becomes a map view. Pan speed is interpolated with zoom too (400 to
  100 units per second). The input direction is normalised so diagonals are not faster, and scaled by the
  larger of the two input axes so it eases out when keys are released. Panning is turned by the rig's turn,
  so "forward" follows the view. The turn is kept in 0 to 360 degrees.
- **Clamp the target, not the camera.** The pivot stays between the first and the last cell centre:
  x_max = (columns − 0.5)·2r and z_max = (rows − 1)·1.5·R. The half and the whole cell come from the origin
  being at the first cell's centre and from the row offset.
- **A brush is a hex range.** Radius N covers every cell within N steps. The tutorial walks rows from the
  bottom up and from the top down; the same set in cube form is: for ΔZ from −N to N, ΔX from
  max(−N, −ΔZ − N) to min(N, −ΔZ + N). A lookup by coordinates returns nothing outside the map, and the brush
  skips it.
- **Each property is optional in the tool.** Paint colour, height, both or neither, so a person can change
  one thing without touching the other.

**Traps the author hit**

- Painting along a chunk's edge left seams, because the neighbour across the edge kept its old bridge; fixed
  by also dirtying the neighbours' chunks.
- Rebuilding immediately on every change rebuilt one chunk many times per stroke; fixed by the dirty flag
  and one rebuild late in the frame.
- The "skip if unchanged" check also skipped the very first assignment of height 0, so cells started without
  their height; fixed by starting the stored level at the smallest integer, a value never used.
- Cells were given colour and height before they had a chunk, which crashed; refreshing is skipped while a
  cell has no chunk, since every chunk is built once at the end anyway.
- Labels cut off three-character coordinates such as −10 on a larger map; widened from 5 to 10 units.
- Unity-only: the interface took the arrow keys meant for panning; its key navigation was turned off.

**For us**

- Chunks: we already have them, differently and better for a map that grows. Our chunk is the generator's
  `Piece`, a 128 m square fixed to the world (map-app README, "A chunk is a `Piece`, one to one"), so adding a
  row in the north changes no chunk's identity, and no map must be a whole number of chunks. In size the two
  agree: a piece is about 22 of our tiles (16 384 m² over 750 m²), the tutorial's chunk 25 cells.
- Rebuild only what changed: we do it by another route. The tutorial knows in advance which chunks an edit
  can reach, because its geometry reaches one ring of neighbours. We lay out the whole map again and compare
  the fingerprints of all pieces, which is exact by construction and needs no rule about reach (map-app
  README, same section). Our generator is not neighbour-local (flow over the whole network, the path, lines
  walked from their start), so no fixed reach holds; the fingerprints replaced an earlier rule that guessed
  one (the changed tiles grown by four, plus a settling pass).
  **Later, for bigger maps:** the whole layout per edit is what grows. Measured in the tiles README
  ("Pieces of the drawing", "Measured"): `Layout::new` plus `pieces()` is 116 + 172 ms at 30x26 (780 tiles)
  and 269 + 376 ms at 44x36 (1584 tiles); arranging and start maps stop at 5000 hexes (`MOST_HEXES`,
  `crates/tiles/src/arrange/mod.rs`). The tutorial's lesson is that local rebuilds need a known reach. The
  known non-local parts are listed in the tiles README "Known gaps" of the pieces (reeds, contour order,
  chevrons, some gates and bridges); bounding those is the work before a map of many thousand tiles.
- Mark dirty, build once: we already do it. Each worker takes only the newest request, so ten edits during a
  refresh are one refresh after it (map-app README, "Five threads of worker, not one").
- Skip an edit that changes nothing: we already do it. `tool::apply` returns `Outcome::Unchanged` and the
  session makes no revision and no undo step for it, and a stroke visits each tile once
  (`crates/map-app/src/session.rs`, `touch`).
- Shared scratch: we already share the one index buffer of a full chunk's ground mesh across all chunks
  (map-app README, "One set of triangles is the ground, three times").
- Camera: ours keeps tilt and zoom apart and zooms about the point looked at (map-app README, "Controls",
  Pascal's choice of 2026-12-10). The tutorial's rule, tilt going to straight down as one zooms out, could
  help on a big map seen whole, where a tilted view hides the far side; it would be a change to the controls
  and must be asked for. Pan speed with zoom is already implicit in ours, since a grab keeps the ground under
  the pointer. Clamping the target, not the camera: we already do it ("the target stays on the page",
  map-app README, "The field of view is 35 degrees").
- Brush radius: could use now. `docs/map-creation-plan.md` leaves open whether a drag should fill an area or
  only the tiles it passes. A brush of radius N in hex steps is a cheap answer, and a stroke is already one
  undo step. Ours must check every cell of the brush against the spot rule (paint only on or beside a tile,
  `spots::is_spot`), and the order matters for cells beyond the rim: a cell two rings out becomes paintable
  only after the ring inside it is painted.
- Separate switches for colour and height: we already have the equivalent. Kind and raise, lower, level are
  separate tools, and a painted tile keeps its mark when the new kind can carry one (tiles README,
  "Changing a map by hand").

## Top picks from these pages

- **Bound the reach of a tile change before growing maps far past 1584 tiles.** The tutorial's local rebuild
  is exact only because each cell's geometry reaches one ring; ours redoes the whole layout per edit and the
  time grows with the map.
- **A hex-radius brush in the map app.** It answers an open question of the plan with a few lines of cube
  arithmetic and one undo step per stroke.
- **Keep negative rows correct in any ported hex code.** The tutorial's truncating `z / 2` breaks north of
  row 0, where our maps now grow; ours is right and should stay so.
- **A test per corner configuration, not per map.** The tutorial's holes appeared only for some rotations of
  three cells; a test that lays every combination of roles round one corner finds that class.
- **One owner per shared edge and corner, by direction.** Not needed while the ground is drawn from SVG; the
  rule to use if the ground is ever built per tile on the GPU for maps too big to rasterise.
- **Tilt towards straight down when zoomed out**, offered to Pascal as an option for big maps seen whole;
  not built unless he asks.
