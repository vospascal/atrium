# Hex Map, parts 15 to 22: distances, paths, movement and vision

Covers Catlike Coding's Hex Map tutorial (Jasper Flick, Unity and C#), parts 15 to 22: Distances, Pathfinding,
Limited Movement, Units, Animating Movement, Fog of War, Exploration and Advanced Vision.

The tutorial's hexes are pointy-top like ours, outer radius 10 units, inner radius 5√3. Ours are 29.44 m centre to
centre (`crates/tiles/src/hex.rs`, `SPACING`): inner radius 14.72 m, outer radius (`RADIUS`) 17.00 m.

## [Part 15: Distances](https://catlikecoding.com/unity/tutorials/hex-map/part-15/)

**What it builds.** A grid overlay that can be switched on and off, a split between editing and navigating, and a
number on every cell saying how far it is from a chosen cell. The distance starts as coordinate arithmetic and turns
into a search once water, cliffs, roads and walls make steps dearer or impossible. It ends with Dijkstra's algorithm.

**Ideas worth keeping**
- **Grid overlay by projection.** A tiling texture holds a 2 by 2 cell patch of hex lines, sampled with the world's
  horizontal position and multiplied into the colour. The patch is not square, so the axes scale apart:
  u = x / (4 r_inner), v = z / (3 r_outer), 34.64 and 30 units here. It ignores height, so lines stretch down cliffs.
- **Hex distance in cube coordinates.** With x + y + z = 0 for every cell, d = (|Δx| + |Δy| + |Δz|) / 2 =
  max(|Δx|, |Δy|, |Δz|). The positive and negative differences cancel to zero, so the absolute sum is twice the
  largest. It is exact only on open ground; once anything blocks or slows travel, the map must be searched.
- **Breadth-first search.** A first-in first-out frontier starts with the chosen cell at 0; each cell taken out gives
  unvisited neighbours its distance plus 1. "Unvisited" is a sentinel distance (the largest integer) set before the
  search, so no closed set is needed. Obstacles are skips in the neighbour loop: no cell, visited, under water, a
  cliff edge, a wall without a road through it.
- **Costs per step.** Road 1, flat edge 5, slope 10, plus the feature levels (buildings, farms, plants) of the cell
  entered when there is no road. The 1 against 10 was picked first because the difference is easy to see.
- **Dijkstra.** With unequal steps the frontier is ordered by distance, and a cell already in it has its distance
  lowered when a cheaper way turns up. A list sorted after every insert stands in for a queue, on purpose (part 16).
- **Watch the search.** It is slowed to 60 steps a second (a Unity coroutine) so each step can be seen.

**Traps the author hit**
- Breadth-first search was wrong as soon as roads were cheaper: it assumes cells arrive in order of distance. A
  sorted frontier was still wrong, because a cell first reached the dear way kept that distance; lowering distances
  of cells already in the frontier fixed it.
- The grid switch lived in a shared material and survived into the next session (Unity-only): set display switches
  explicitly at start-up.

**For us**
- Hex distance: we already do this in axial form, `Hex::distance` (`crates/tiles/src/hex.rs` line 55):
  (|Δq| + |Δr| + |Δq + Δr|) / 2, the cube formula with s = −q − r.
- Grid overlay: we have none. The map app draws pale hexagons only for empty places beside the map and under the
  pointer (`crates/map-app/README.md`, "Spots are a function of the map"), so under our organic outlines the tiles
  cannot be seen. Could use now as a debug view: the fragment shader can compute the distance to the hex edge from
  the world position, and the switch is one number in a uniform, like the water's debug views.
- Costs and blocked kinds: we already do this, as `walk_cost` per kind (pasture 1, wood 1.5, damp 2, crop 3, carr 4,
  dike 0.5, willows 0.6; open water, ponds, water lines and marsh none) in
  `crates/tiles/src/layout/path/terrain.rs`. Ours is richer: a water line may only be crossed, so the search state is
  the hex plus the door it was entered by.
- Slope cost: the tutorial charges a slope twice a flat edge. Our walking path ignores steepness (known gap,
  `crates/tiles/README.md` line 2021). `Layout::new` builds the path before the surface
  (`crates/tiles/src/layout/mod.rs` lines 141 and 149), but `Surface::new` does not read the path, so the path could
  move after it and add a cost per metre climbed between centre and door; adding cost keeps A* exact.
- Per-hex numbers as a debug view: could use now. When the walking path looks wrong, each hex's cost and search
  distance in a probe answer shows why, which is the project's "show the problem" rule.

## [Part 16: Pathfinding](https://catlikecoding.com/unity/tutorials/hex-map/part-16/)

**What it builds.** Picking a start and an end cell, marking them, and finding the shortest path between them: an
early exit, a "came from" link per cell, A*, and a priority queue of its own.

**Ideas worth keeping**
- **Highlights that are always seen.** A white outline sprite per cell (17 units across, tinted blue, red, white),
  drawn after all transparent geometry with the depth test off, so no cliff hides it. Not pretty; findable.
- **Early exit.** Stop when the end cell leaves the frontier: its distance is final. An unreachable end makes the
  search cover everything reachable.
- **The path is a tree of "came from" links,** set when a cell is first reached and again when a cheaper way is found.
  Walking them back from the end gives the path reversed. Of many equal paths, the processing order picks one.
- **A\*.** Priority = distance so far + an estimate of what remains, computed once when a cell enters the frontier.
  The estimate must never exceed the true remaining cost (admissible): hex distance times the cheapest step, 1 (a
  road). Times 5 (a flat step) visits far fewer cells but returns longer paths where roads exist. Zero is Dijkstra.
- **A bucketed priority queue.** Costs are small integers, so the queue is an array indexed by priority; each slot is
  a chain of cells linked through a "next with the same priority" field on the cell (no allocation). Insert: put the
  cell at the head of its slot's chain, growing the array as needed. Remove: walk up from a remembered minimum to
  the first non-empty slot and take its head. Lower a priority: find the cell in its old slot's chain (the caller
  passes the old priority), unlink it, insert again.
- **Why the minimum only climbs** (my reasoning, the page only measures it): with a consistent estimate no new
  priority is below that of the cell just taken out, so each slot is passed once. Insert still lowers the minimum if
  needed, so this is about speed, not correctness.
- **Last in, first out per slot.** Each chain is a stack, so among equal priorities the newest cell goes first; the
  search and its paths zigzag, which the author finds looks better than the straight runs of the sorted list.

**Traps the author hit**
- The plain step count as estimate barely helped, because a real step cost 5; times 5 steered well but overestimated
  where roads were. The only safe factor is the cheapest step.

**For us**
- A* with an admissible estimate: we already do this. `crates/tiles/src/layout/path/search.rs` multiplies hex
  distance by `Terrain::cheapest_step()` (0.5, the dike); the tiles README explains it ("A* stays exact with a dike
  in the map"). Ours is a `BinaryHeap` with lazy deletion plus `BTreeMap`s, right for one search per layout with
  fractional costs.
- Bucketed queue: does not fit while costs are fractions (0.5, 0.6, 1.5). Later, for frequent searches by animals
  on bigger maps, costs in tenths make it possible.
- Tie order: ours breaks ties by state order (`search.rs` line 33), a fixed preference by coordinates. Not checked
  by picture whether that makes L-shaped runs on even ground; the spline and warp soften it. If it does, preferring
  the state nearer the straight line from start to end stays deterministic and looks straighter.

## [Part 17: Limited Movement](https://catlikecoding.com/unity/tutorials/hex-map/part-17/)

**What it builds.** Movement split into turns with a budget each, paths shown at once instead of animated, a timed
and much faster search, and a search that only searches.

**Ideas worth keeping**
- **Turns from distance.** Speed s is the budget per turn (24, chosen not to divide by the step cost 5). The turn a
  cell is reached in is derived from its distance, never stored.
- **Lost movement.** If the next step does not fit in the rest of a turn, either allow it (units that move a cell or
  two a turn always move) or waste the rest (fast units). The tutorial wastes: with turn(d) = ⌊(d − 1) / s⌋ (the form
  fixed in part 19), entering at cost c from d gives d' = d + c, and if turn(d') > turn(d) then d' = turn(d') · s + c.
  Four flat steps reach 20; the fifth costs 29, not 25. Waste is cost, so the search prefers paths that waste less
  and speed can change the path. (My note: an earlier arrival is never worse, so Dijkstra's reasoning still holds.)
- **Search phases instead of clearing.** A global counter p grows by 2 per search. A cell with phase < p is unseen,
  p is in the frontier, p + 1 is finished. Nothing is reset between searches, and finished cells are skipped
  outright: the closed set of a proper A*.
- **Measure, then cut.** Worst case, corner to corner on 4,800 featureless cells: 45 ms in the editor, 15 ms in a
  build. Labels only on the path: 23 and 6 ms. The closed set halved distance evaluations (28,239 to 14,120): 20 and
  5 ms. Clearing only the old path, not every cell: 14 and 3 ms. Searching only when the end cell changes removed the
  per-frame repeats.
- **Finding apart from showing.** The search returns whether a path exists; showing and clearing walk only the path.

**Traps the author hit**
- ⌊d / s⌋ was off by one: with speed 3 and steps of 1, the third step landed in turn 1 though it fit the budget.
- Most of the time went to display (labels on every cell, clearing the whole map), not to the search.

**For us**
- Turns and budgets: do not fit; nothing here is turn-based.
- Search phases: could use later, when several animals search often. In Rust, a `Vec<u32>` of phases by dense tile
  index, a counter that grows by 2, and one full reset when it wraps.
- Finding apart from showing: we already do this; `search::cheapest` returns hexes only.

## [Part 18: Units](https://catlikecoding.com/unity/tutorials/hex-map/part-18/)

**What it builds.** Units placed and removed in edit mode, saved with the map, selected with a click, given a path to
the cell under the cursor and moved (by teleport for now). Editing and play become two input handlers.

**Ideas worth keeping**
- **A unit has a cell, and the cell knows its unit.** Setting the location moves the unit, sets the new back
  reference and clears the old one, in one setter. One unit per cell, because it is simpler.
- **Re-seat on edit.** When a cell's height changes, the unit on it is put back on the cell, or it floats or sinks.
- **Units are saved apart from cells:** a count, then per unit its cell coordinates (sturdier than an index) and its
  facing. The file version goes from 1 to 2 and old files are still read.
- **Two input handlers, one toggle.** Editor and game interface are separate; the toggle enables one and disables the
  other, so neither checks a mode. Finding the cell under a ray moves into the grid, shared by both.
- **Search only when the hovered cell changes,** and only to valid destinations, which the unit judges (not under
  water, not occupied). Other units block the search.

**Traps the author hit**
- Units could not path to cells where a unit had stood: the setter did not clear the old cell's reference.
- Old paths stayed on screen when the cursor left the map, a new unit was selected or the mode changed; each case
  needed an explicit clear.

**For us**
- Entities (sound sources, sheep, a walker): could use later. Store them apart from the tiles, by position in metres:
  our world is continuous and a tile is 29.44 m across, so the tile is derived (`Hex::containing`, `hex.rs` line 62).
  The share code holds tiles only (`crates/tiles/README.md`, "The share code"); entities would need their own part.
- Re-seat on edit: when an edit changes a piece's fingerprint (map-app README, "A chunk is a `Piece`"), the entities
  in it take their height again from `Terrain::height`, as the trees are stood on the ground per piece.
- Old file versions: our rule is no compatibility layers; a format change converts the repository's maps in the same
  change. The share code's frozen kind table is the deliberate exception (tiles README).
- Two input handlers: could use later, when "stand and listen" needs clicks of its own; today `gesture.rs` decides
  what a press is in the one mode there is. One unit per cell does not fit.

## [Part 19: Animating Movement](https://catlikecoding.com/unity/tutorials/hex-map/part-19/)

**What it builds.** Units that travel their path: first centre to centre, then along curves through the cell edges,
at a steady pace without lost time, facing the way they go and turning to face the first step before setting off.

**Ideas worth keeping**
- **Game state teleports, the drawing travels.** The unit owns its destination the moment the order is given; the
  journey is animation only. Draw the path first as a debug aid (small spheres every tenth of a segment).
- **Edge to edge.** Centre, edge midpoint, next edge midpoint cuts corners and lowers the sharpest turn from 120 to
  90 degrees, but with speed in cells per second (4) the pace became erratic.
- **Quadratic Bézier per cell.** For path cells c₀ … cₙ, segment i has A = midpoint(cᵢ₋₂, cᵢ₋₁),
  B = centre(cᵢ₋₁), C = midpoint(cᵢ₋₁, cᵢ); the first has A = B = start centre, the last B = C = end centre.
  P(t) = (1 − t)² A + 2 (1 − t) t B + t² C, P'(t) = 2 [(1 − t)(B − A) + t (C − B)]. Neighbours share end point and
  tangent, so the path is smooth; the unit slows in turns, keeps pace on straights, and starts and stops at rest.
- **Keep one t for the whole journey.** When it passes 1, subtract 1 and go to the next segment, so no overshoot is
  lost. Start at t = Δt · speed so it moves on the first frame; snap to the destination at the end.
- **Facing from the derivative,** with its vertical part set to 0 so the unit does not lean on slopes.
- **Turning in place at a constant angular speed.** Spherical interpolation between the two orientations (the short
  way round: 350 to 10 degrees is 20) at rate ω / θ, ω = 180 degrees per second, θ the angle; skipped when θ = 0.

**Traps the author hit**
- The turn count bug (part 17). Straight corner cuts made the pace jump; curves fixed it.
- Restarting t at 0 per segment lost the overshoot: a stutter at low frame rates.
- At t = 0 of the first segment the derivative is zero (A = B) and gives no direction; starting at Δt avoids it.
- Turning before moving showed the unit at its destination first, as its location was already set; the start
  position is put back before turning.
- Heights are interpolated between centres, so units float and sink on uneven ground; accepted.

**For us**
- Our walking path: we already have a smooth line, built differently. `crates/tiles/src/layout/path/mod.rs` takes
  door, centre, door, ... as control points, samples a Catmull-Rom spline through them evenly along its length and
  warps it. It passes through the centres; the tutorial's curve only bends towards them. A walker follows `Path::line`.
- Movement as a pure function of time: could use later, and it improves on the tutorial. Place = the point at arc
  length speed · (now − start), speed in metres per second (a walker about 1.3 to 1.4 m/s). Nothing integrates per
  frame, so the lost-time trap cannot happen, it is testable without a window, and the standing headless clock
  (map-app README, "The headless clock stands") gives the same picture twice.
- Height: read `Terrain::height` at the mover's point each frame; floating would break the real-size rule.
- Bézier through door midpoints, facing from the derivative, turning at a fixed angular speed: could use later for
  animals wandering tile to tile without a drawn path; the turning rate should be the animal's own.

## [Part 20: Fog of War](https://catlikecoding.com/unity/tutorials/hex-map/part-20/)

**What it builds.** A texture with one pixel per cell that all shaders read, holding first the terrain type (so a
type change needs no new mesh), then visibility. Units see cells in a range found by a bounded search, their sight
moves with them, and what is not seen is drawn darker.

**Ideas worth keeping**
- **Why a texture.** Visibility in the mesh would mean rebuilding meshes whenever sight changes; an overlay would need
  a mesh hugging every cliff; shader arrays hold a few thousand bytes. A texture holds millions of cells cheaply.
- **The cell data texture.** RGBA, one byte each, no mipmaps, linear, point filtered, clamped: R visibility, G explored
  (part 21), B "in transition" (part 22), A terrain type. Changes go into a CPU array and set a dirty flag; the array is
  uploaded at most once per frame however many cells changed. A new map resizes the texture rather than remaking it.
- **The mesh carries cell indices, not data.** Each vertex has up to three cell indices and three blend weights, as
  blend zones mix two or three cells. From index i: x = (i + 0.5) / W, row = ⌊x⌋, u = x − row, v = (row + 0.5) / H.
  Read in the vertex stage (so with an explicit mip level); bytes arrive as 0 to 1, so the type is scaled by 255.
- **Darken per cell, then blend:** colour = Σₖ wₖ · terrainₖ · visₖ, so the seen cell wins more of a blend zone than
  if blended first and darkened after. Hidden is not black: vis' = 0.25 + 0.75 · vis.
- **Visibility is a count.** Each cell counts the viewers that see it and is visible above 0. Gaining sight adds 1,
  losing it subtracts 1, and only crossings between 0 and 1 touch the texture. Viewers overlap freely.
- **Vision range by the same search:** no destination, no turns, no path links, every step 1, neighbours past the
  range skipped; each cell taken out is seen. Range 3. A ring loop would do, but the search leaves room for part 22.
- **Sight moves with the traveller,** cell by cell along the curve; the cell being passed is remembered so a new order
  mid-journey moves sight from there, not from the old start.
- **Things without cell indices** (prefab trees, buildings) find their cell from world position with a second tiling
  texture over the 2 by 2 patch that stores the cell offset inside it: cell = 2 · (⌊uv⌋ + offset).

**Traps the author hit**
- Sight stayed after a unit died. Roads and water stayed bright until they too carried cell indices.
- Features read visibility per vertex, so a wall between two cells flickers between their states; accepted.
- Without the half-texel offset the wrong cell is read.

**For us**
- A per-tile data texture: we have none. The map app has per-chunk water fields (`water_field.rs`: depth, flow,
  wetness per metre) and one whole-map grid (`shelter.rs`, 256 by 256, 8 m cells doubling on wider maps, remade when
  the wind turns or a chunk changes): the same pattern for continuous data. A per-tile one could use now for what
  belongs to a tile and changes while the mesh does not: under the pointer, selected, within earshot, a fresh paint
  fading in. Not the kind: a kind change moves borders beyond the tile and must go through the generator.
- In wgpu the index arithmetic and the half-texel trap disappear: `textureLoad` takes integer texel coordinates, or a
  storage buffer of `u32` is indexed by tile. The texel is the tile's place in the map's bounding rectangle; our maps
  grow north and west (tiles README, "Changing a map by hand"), so the texture is remade when the map outgrows it.
- Our ground mesh is per chunk on a 1 m lattice, so vertices cannot carry tile indices. The shader finds the tile from
  the world position with the cube rounding of `Hex::containing` (`hex.rs` line 62), a few operations, no lookup
  texture. A hard hexagon suits an overlay; a world effect blends with the neighbour by the distance to the edge.
- Upload once per frame when dirty matches "rebuild only what was touched": `queue.write_texture` on changed rows.
- Visibility as a count: could use later for sound ("how many sources reach this tile"), the same add and subtract.

## [Part 21: Exploration](https://catlikecoding.com/unity/tutorials/hex-map/part-21/)

**What it builds.** Never-seen cells are not drawn at all and stay known once seen; edit mode shows everything; the
explored state is saved; units cannot be sent into unknown cells.

**Ideas worth keeping**
- **One switch for edit mode in every shader:** the shared cell-data read forces visibility and explored to 1 when
  editing, so no shader can forget it.
- **Explored is set by the cell** (private setter) when its view count first reaches 1, stored in G, combined over the
  three cells in the vertex stage.
- **An opaque surface vanishes against the background only if every light term goes,** with e the explored value:
  albedo · e, specular · e, occlusion = e (which removes the sky's reflection), emission = background · (1 − e).
  Transparent surfaces fade alpha by e. The background (#68615B) was matched by eye and set as the camera's colour.
- **The mover owns its rules.** Move cost and "may I stand there" move from the grid into the unit (negative cost for
  "cannot"); the search takes the unit. Unknown cells become invalid, so they are walls until explored.
- **A chosen path is kept;** searching again each step could be shorter but makes movement erratic.

**Traps the author hit**
- Black was not invisible: first the specular highlights, then the grazing-angle reflection of the sky showed the
  shape. Each light term needed killing on its own. Shadows and occlusion by unknown high ground remain; accepted.

**For us**
- Exploration: does not fit. A place is made by hand; nothing in it is unknown to its maker.
- The "kill every light term" rule is the lesson to keep for anything we fade into the paper colour.
- The mover owns its cost: could use later. `Terrain` in `crates/tiles/src/layout/path/terrain.rs` is the only cost
  model, the walking path's. When a second mover arrives (a sheep that never crosses a ditch), the search takes the
  rules as a parameter; per `AGENTS.md`, not before.

## [Part 22: Advanced Vision](https://catlikecoding.com/unity/tutorials/hex-map/part-22/)

**What it builds.** Smooth fades as cells come into and out of sight, vision that depends on height, a full recompute
of sight when heights change, and a hidden map edge.

**Ideas worth keeping**
- **Fades are visual only.** The state stays binary; the texture moves towards it. A list holds cells in transition;
  each frame every value moves by δ = max(1, ⌊Δt · 255⌋) (a full fade in one second; at least 1 so very high frame
  rates still progress; an integer because a long frame can push it past 255), clamped to 0 and 255. An arrived cell
  leaves the list by swapping in the last entry. The update runs while the list is not empty.
- **No duplicates without searching the list:** channel B marks "in the list"; a marked cell is not added again, and
  the mark clears on arrival. Otherwise a flickering cell is listed twice and fades twice as fast.
- **Immediate mode while loading,** then the old setting back: a loaded map shows a state that already was, and
  thousands of fades would start at once.
- **View height** = the higher of ground and water surface. A viewer's range grows by its own view height; a
  neighbour at d + 1 is seen only if d + 1 + its view height ≤ range, so high cells are seen less far and, when
  skipped, hide what lies behind them.
- **No seeing round corners:** a step is allowed only if d + 1 ≤ hex distance from the viewer, so sight follows
  shortest paths only. Far off, many shortest paths remain, so a little bending stays; short ranges hide it.
- **When heights change, recompute everything, once.** No cell can know whose sight its change affects, so a change
  sets a flag; once per frame, if set, every count goes to 0 and every viewer adds its sight again.
- **Hidden map edge.** Rim cells are unexplorable (never visible or explored) and block sight, so the map fades out
  instead of ending in a cut, and rivers and roads seem to run on beyond it.

**Traps the author hit**
- Duplicates in the transition list (above).
- View height as the range alone worked only while all else was at height 0; on a plateau the range should be 0.
  Adding the neighbour's height to the distance fixed it and gave blocking.
- Sight bent round obstacles until the shortest-path check. Forests and walls were left out of the rule on purpose:
  players could not predict it.

**For us**
- The rule is a game rule: integer height steps added to cell counts, no metres anywhere. For "stand and listen"
  (`docs/map-creation-plan.md`, step 6: what is within earshot, with distance and direction) the real-size rule asks
  for the physical version: a straight line from the ear (about 1.6 m up) to each source tested against
  `Surface::height` at 1 m steps, and where a dike or dune cuts it, the extra path over the top for the barrier's
  attenuation. What transfers is the shape: a bounded search from the listener, a blocking rule, no bending.
- The once-per-frame full reset after a height change: could use later as it is, for what each listener hears.
- Fades: could use later, better on the GPU: store per tile the target and the time of the last change, and let the
  shader compute the fade from the clock. A change writes one texel; nothing runs while nothing changes.
- Hidden edge: does not fit. Our rim is a cut block on purpose (`rim.rs`, `walls.rs`), and water already runs on past
  it (commit 09d1b26).
- `crates/map-app/src/shelter.rs` is already a visibility sweep of this family ("open to the sea" carried downwind,
  stopped by land); a sweep outward from a listener on such a grid would give a "heard directly" map.

## Top picks from these pages

- **A per-tile state texture (or storage buffer) read by every shader, uploaded once per frame when dirty**: one base
  for pointer, selection, earshot range and fades, without touching meshes or the generator.
- **A mover's place as a pure function of time along `Path::line`, in metres per second, height from the terrain**:
  steady, testable movement for a walker or a sheep, free of the lost-time and floating traps.
- **Earshot as a bounded search with a blocking rule, using real line of sight over `Surface::height`**: the
  tutorial's structure for step 6 of the plan, with physics in place of its game rule.
- **Recompute what each listener hears once per frame after any height edit**: the simplest correct answer to "whose
  view did this edit change", and a stroke of many tiles costs one recompute.
- **A slope cost on the walking path**: closes the known gap at `crates/tiles/README.md` line 2021, keeps A* exact,
  and needs only the path built after the surface in `Layout::new`.
- **Search phases and flat arrays when searches become frequent**: not now; the first tool for animals on bigger maps.
