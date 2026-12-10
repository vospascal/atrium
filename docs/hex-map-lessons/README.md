# Lessons from Catlike Coding's Hex Map

Read on 2026-12-10, on Pascal's word ("go through them all and learn something from each and every one"):
all 27 parts of Jasper Flick's Unity tutorial [Hex Map](https://catlikecoding.com/unity/tutorials/hex-map/) and
the twenty later releases of [the project](https://catlikecoding.com/unity/hex-map/), 2.0 to 5.8. Eight readers
took a group of pages each, read every page in full from its text, and set each idea against our own hex map
(`crates/tiles`, `crates/map-app`). This file is the way in: what each page teaches in one line, what is worth
doing now, what matters when maps grow, what does not fit, and what the reading turned up in our own code.

The tutorial is a strategy game on a continent: one cell is tens of kilometres, heights are whole levels, and
the map is generated. Ours is a Dutch place at real size: a tile is 29.44 m, a start map is under a kilometre,
heights are metres, and a person places the kinds by hand. So most pages give a method, not a feature.

The author's code is MIT-0 and his text and pictures are CC BY-NC-SA 4.0. These files hold the ideas in our own
words, with formulas, and none of his text or code. The source is on Bitbucket
(`catlikecoding-projects/hex-map-project`, a `release/x.y.z` branch per release). The index page lists nothing
beyond these 47 pages; its link for 5.8 points at 5.7 by mistake, the page itself is at `/unity/hex-map/5-8/`.

## The files

| File | Pages |
|---|---|
| [01 Grid, shape and chunks](01-grid-shape-and-chunks.md) | parts 1 to 5 |
| [02 Rivers, roads, water and ground textures](02-rivers-roads-water-and-ground-textures.md) | parts 6, 7, 8, 14 |
| [03 Features, walls and files](03-features-walls-and-files.md) | parts 9 to 13 |
| [04 Distances, paths, movement and vision](04-distances-paths-movement-and-vision.md) | parts 15 to 22 |
| [05 Generating land, water cycle, biomes and wrapping](05-generating-land-water-cycle-biomes-and-wrapping.md) | parts 23 to 27, and "If the map grows" |
| [06 From objects to data](06-from-objects-to-data.md) | releases 2.0 to 3.4 |
| [07 The editor's interface, input and menus](07-editor-interface-input-and-menus.md) | releases 4.0 to 5.3, and the series' facts |
| [08 The generator as data and jobs](08-the-generator-as-data-and-jobs.md) | releases 5.4 to 5.8 |

Every page has a section in its file with what it builds, the ideas worth keeping, the traps the author hit,
and what it means for us, checked against our code.

## One thing from each page

"Have" means we already do it, often by another road. "Now" means it answers something open today. "Later"
means it waits for a thing we do not have yet (a ground shader, movers, bigger maps). "No" means it does not fit.
Parts 25, 26 and 27 are "later" on Pascal's word (2026-12-10): they "don't apply now but can if maps are bigger".

| Page | The one thing | For us |
|---|---|---|
| 1 Creating a Hexagonal Grid | Store a rectangle, compute in axial and cube coordinates; turning a position into a cell needs a rounding fix | Have. Ours stays right for negative rows, where his `z / 2` goes wrong |
| 2 Blending Cell Colors | Every shape shared by two or three cells has one owner, chosen by direction | Later, only if the ground is ever built per tile on the GPU |
| 3 Elevation and Terraces | Turn three cells to one fixed order before handling the cases; holes showed only for some rotations | Now, as a test: every arrangement round one corner. Whole levels and terraces: no |
| 4 Irregularity | Noise must be a function of the place in the world, never of a generator called in build order | Have (`random.rs`), and ours is held still at the rim |
| 5 Larger Maps | A change marks its chunk and its neighbours' chunks, and the rebuild happens once, later; a brush is every cell within N steps | Now: the brush. Later: a bounded refresh |
| 6 Rivers | A rule that can be broken by an edit is checked again on every such edit (rivers run downhill) | Later, when water has levels |
| 7 Roads | One rule per sixth of a cell, not one per shape; a road gives way to a river | Have in spirit (lines through sixths); our path is a different thing |
| 8 Water | A coordinate that runs from shore to open water drives foam and waves, and the wobble shrinks to nothing at the shore; never flood by itself | Now: shrink our surf wobble at the waterline (not checked that it shows). His foam bands widen towards the shore: no, real waves crowd there |
| 9 Terrain Features | Placing from a hash of the place, and density by thresholds that only grow, so a higher level adds and never moves | Have the hash. Now, small: a salt per scatter layer |
| 10 Walls | Warp the centre line first, then build the solid from it; sink the foot on the low side; gaps with end caps | Later: standing hedges and fences |
| 11 More Features | A bridge is fitted between two known points; which thing wins a tile is a rule enforced at edit time | Have bridges sized from the water. Later: precedence when placed things come |
| 12 Saving and Loading | Store the source, not what is derived from it | Have, but the source is not whole: the layout seed is not in a `.map` |
| 13 Managing Maps | Making a map can fail, and says why | Have. Our size is not tied to whole chunks |
| 14 Terrain Textures | A triangle blends at most three kinds; the kinds are indices into a texture array sampled in world coordinates | Later, the next shader: a ground-map texture per chunk and a layer per kind |
| 15 Distances | Hex distance is half the sum of the three cube differences; make the search visible before trusting it | Have |
| 16 Pathfinding | A* stays exact while the estimate never overshoots; the order of ties decides which of the equal paths is drawn | Have A*. Our tie order is fixed by coordinate; not looked at in a picture |
| 17 Limited Movement | A counter per search marks what was visited, so nothing is cleared between searches | Later, when many searches run |
| 18 Units | Search again only when the cell under the pointer changes | Later, for movers |
| 19 Animating Movement | The state jumps, the drawing travels: one clock for the whole journey, a curve through the edge midpoints, facing from its derivative | Later: a mover's place as a function of time along `Path::line` |
| 20 Fog of War | One small texture with an entry per cell, read by every shader, uploaded once per frame when something changed | Now or soon: pointer, selection and reach without new meshes |
| 21 Exploration | Finding is kept apart from showing; one switch puts every shader in edit mode | Have (debug views) |
| 22 Advanced Vision | After a height edit nobody knows whose view changed: set a flag and recompute everything once per frame | Later: what a listener hears, with a real line of sight |
| 23 Generating Land | A blob is a search from a centre with priority "distance plus 0 or 1 at random"; a budget counts what is reached | Later: blob-shaped hills, if raising gets more levels |
| 24 Regions and Erosion | Constrain where growth starts and let it spill over; a loop that tries until a share is met needs a stop and a report | Now: a start map says which places it could not lay |
| 25 Water Cycle | Each round reads one buffer and writes the other, so the visiting order cannot matter; show the number before tuning it | Works at one kilometre too (Pascal): the rain is the same everywhere and the cycle decides where it goes: runoff, seepage, drying, the ditches. Only rain that differs from place to place waits for a bigger map |
| 26 Biomes and Rivers | A cell has its own water level, so a lake can stand above the sea; a table of bands picks what grows | Later, for bigger maps: the table and the walked rivers make the start. Sooner, and the big one: a water level per body of water |
| 27 Wrapping | One number says the map wraps; every pattern's period must divide the chunk's width | Later, when a map is a world that goes round. Sooner, on any big map: periods that divide a chunk, and re-centring on the camera |
| 2.0 URP | Port first, improve after; edit mode is an argument, not a second shader | Practice we follow |
| 2.1 Code Cleanup | A type with one user lives inside that user | Have (`AGENTS.md`) |
| 2.2 Cell Visuals Upgrade | The hex grid, the highlight and "which cell is this pixel in" are worked out in the fragment shader from the world position | Now: replaces our draped hexagon meshes and the grid baked into every piece |
| 2.3 Leaner Cells | Neighbours are computed, not stored; what can be derived is not kept | Have: a tile is a kind and a mark |
| 3.0 No More Cell Game Objects | First make every holder use an index, then change what the thing is | Practice, for any change to a core type |
| 3.1 Condensing Hex Values | A packed layout is a table of bits, and its ends are where the bugs are (sign, top field) | Have a 7-bit tile in the share code; test the ends |
| 3.2 Separating Search Data | An algorithm's scratch state is not map data | Have. Later: flat arrays |
| 3.3 Hex Cell Data | Group fields by what is read together, and convert one consumer at a time | Later. His proxy layer in between is what our rules forbid |
| 3.4 Cell Struct | A refresh has named levels (this cell, its neighbours too), and changes that touch neighbours live in one place | Later: bound what an edit lays out again |
| 4.0 UI Toolkit | The panel tree is data, the wiring is code; a panel is redrawn from state whenever it is shown | Later, when panels come. Ours must redraw from state: undo and MCP change it too |
| 4.1 Better Dragging | Keep the current cell until the pointer is 1.25 corner radii from its centre; cut the stroke over the panels and off the map | Now: both |
| 5.0 New Input System | One table from input to action | Now: a key-to-command table in place of the `if` chain |
| 5.1 New Map Menu | Presets instead of free numbers; a dialog is built from state each time it opens | Now, as commands first: new, with sizes |
| 5.2 Save and Load Menu | One dialog, two modes; the list is the folder | Now, as commands: open and save-as, and what his lacks (ask before overwriting, write atomically) |
| 5.3 Storing the Found Path | Recompute on change, not every frame; copy the result out of the scratch | Have as a habit |
| 5.4 New Map Generator | Stages with plain data between them; a float that rounds differently is a different map | Have stages. Now: say which arithmetic "same bytes" holds for |
| 5.5 The First Burst Job | Make the simplest per-cell stage parallel first: no neighbour, no random number | Have (the relief in runs of rows) |
| 5.6 Create Climate Burst Job | No global state; the map's shape is a small value; gather from neighbours instead of pushing into them | Have in the shelter map. Rule for every new whole-map field |
| 5.7 Set Terrain Type Burst Job | A per-cell stage is a pure function of arrays; what it reads and what it writes are separate arrays | Have: our noise is stateless, so nothing needs precomputing |
| 5.8 Create Rivers Burst Job | A stage owns its random stream; a walk is sequential and stays so | Have, and better: a hashed stream per rule and per marsh region |

## Worth doing now

In the order I would take them. Each is small, and each answers something open today.

1. **Put the layout seed in the `.map` file** ([03](03-features-walls-and-files.md), part 12). A map made
   with `--seed 7` and opened again with `--file` alone is laid out with seed 1, so every tree, pool and reed
   moves. Confirmed by reading `map_file.rs`, `command_line.rs` and the text form.
2. **Cut a stroke where the pointer leaves the map** ([07](07-editor-interface-input-and-menus.md), 4.1). Our
   stroke never asks which region the pointer is over, so a Shift-drag onto the palette keeps painting the ground
   under it (`app.rs`, the `Stroke` arm). Confirmed by reading, not by running.
3. **A stroke command on the control surface** (07). `paint` is one tile and one undo step per call, so an
   agent cannot make what a drag makes. That is our own rule, MCP first. Reported by the reader; not checked.
4. **Sticky cells and a radius brush** (07, 4.1; [01](01-grid-shape-and-chunks.md), part 5). Sticky cells give
   clean one-tile chains for ditches and dikes. The brush answers a question the map plan leaves open (whether
   a drag fills an area).
5. **The hex grid and the highlight in the ground shader** ([06](06-from-objects-to-data.md), 2.2), fed by
   **one state texture with an entry per tile** ([04](04-distances-paths-movement-and-vision.md), part 20).
   It replaces the draped hexagon meshes lifted 5 cm and the grid layer baked into every piece, and it is the
   base for selection and reach later.
6. **A start map says which places it could not lay** ([05](05-generating-land-water-cycle-biomes-and-wrapping.md),
   parts 23 and 24). A place gets 100 tries and is then left out without a word.
7. **Small ones**: write the map file atomically (07); a salt per scatter layer, so pools and trees on the bog
   roll apart (03); shrink the surf's wobble towards the waterline ([02](02-rivers-roads-water-and-ground-textures.md),
   part 8; look first whether it shows).

The next shader, the ground, has its plan in 02 (part 14): a texture per chunk of kind indices, up to three
kinds blended by distance to the border, and a texture array with a layer per kind, sampled in world metres.

## When maps grow

What the pages say about a map ten or a hundred times the tiles. The fullest account is "If the map grows" in
[05](05-generating-land-water-cycle-biomes-and-wrapping.md).

- **Parts 25, 26 and 27 as they stand.** Not for a map of one kilometre, and for a bigger one, with one correction from Pascal ("water cycle can work in 1 km as well"): the ground half of
  the water cycle (rain lands, runs off, seeps, stands, dries, drains to the ditches) is real at one kilometre and
  is the wetness layer below; a shower can also cross a small map in time. What waits for a map of tens of
  kilometres is only rain that differs from place to place (a wet coast, a dry side of a ridge). The biome table and the walked rivers then make the start map, and the hand
  changes it. Wrapping applies when the map is a world that goes round. What they need is in place: random streams
  per rule and region, noise in world coordinates, and chunks that do not depend on the map's size.

- **The first wall is the layout, not the drawing.** Three readers found it on their own. His edit refreshes a
  chunk and its neighbours; ours lays the whole map out again: 0.42 s on 30x26 and 0.92 s on 44x36, growing
  with the map. The first step is to write down how far each layout step reaches (own tile, neighbours, a
  bounded radius, the whole map) and how far each thing read from a distance reaches (the sea bed 175 m, the
  sea share 32 m, the shelter map, the join blend) (01, 02, 03, 06).
- **A water level per body of water** (05, part 26; 02, part 8). All our inland water stands at 0, a known
  gap. Levels would give the flow a real downhill, let a hill run to the water's edge and give seepage behind a
  dike its cause.
- **Derived layers over the whole map**: wetness from the height above the local water, exposure to the sea
  wind, and a table of bands that picks what grows by itself inside the kind a person chose (05). Write them
  gathering from neighbours, with two buffers and a fixed order of neighbours, and they can run on threads
  without changing a bit (08).
- **Generate in regions with their own random streams**, hashed from the seed and the region's place, never one
  shared stream (05, 08). For us a region is a polder. Our `Dice` per rule already has the shape.
- **Flat arrays for a big start map** (08). The map and the start canvas are sorted maps of tiles, and start
  maps stop at 5000 hexes.
- **The shelter map coarsens**: its cell doubles from 8 m once the map is wider than 2 km. Its sweep is ordered
  upwind, so it can be made in tiles, each reading the finished edge of the one upwind (05). Its 39 directions
  could also run side by side (08).
- **One texel per tile as the far view** (05, 06): beyond some distance, draw tiles from that texture.
- **Float precision** (05, part 27): past about 10 km, keep every pattern's period a divisor of a
  whole number of chunks and reduce the coordinates, or re-centre on the camera.
- **Say which arithmetic "same bytes" holds for** (08, 5.4). His two builds gave two maps from one seed.

## What does not fit

- **Whole levels, terraces and erosion of cliffs** (3, 24): our height is a smooth function in metres.
- **His water's look** (8): flow written into texture coordinates, foam bands by a square root, an estuary as
  a special mesh. Ours has a real flow speed in a field, surf from travel time over depth, and mouths blended
  from a share field.
- **The strategy game** (15 to 22): units, turns and fog as a game. The algorithms and the per-cell texture
  carry over.
- **The layers he keeps between releases** (3.0 to 3.4): proxies and old file versions that still read. Our
  rule is to change every caller in the same change.

## What the reading found in our own project

Corrected on the spot, in the docs only:

- `crates/map-app/README.md` still said the river mouth was a shallow bar with a pale band, in two places. The
  generator's bed has run on through the mouth since 2026-12-10; a probe finds 1.5 m in the river and never
  less than 0.9 m through the mouth.
- `crates/map-app/README.md` had two bullets run together on one line.
- `crates/tiles/README.md` listed the layout's steps "in the order they run" with the path after the height.
  The path is found before it.

Open, not touched:

- The layout seed is not in a `.map` file, a stroke paints under the palette, and the save is not atomic
  (all three confirmed by reading the code).
- No stroke command over MCP; the map plan says Raise toggles off on a second click and the app has a Level
  tool instead; the two-letter kind codes of the text form are tested for being unique but not frozen
  (reported by the readers, not checked).
- The tiles README's known gap on "same bytes" names only the pool circles; a reader counted 23 layout files
  that use the platform's `sin`, `cos`, `hypot` and the like (not recounted). The start map itself uses none.
- Pools and trees share their hash salts (`layout/scatter/grid.rs`); only the bog has both.

Not sourced: the Dutch figures in 05 (rain and evaporation per year, salt-marsh zones, dune slopes facing north
and south). They are marked there as to be checked before use.
