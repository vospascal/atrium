# From objects to data: the project releases 2.0 to 3.4

Covers the later "project" releases of Catlike Coding's Hex Map (Jasper Flick, Unity and C#): 2.0.0, 2.1.0, 2.2.0, 2.3.0, 3.0.0, 3.1.0, 3.2.0, 3.3.0 and 3.4.0.
These pages modernise the finished tutorial project, then turn the cell from a scene object holding fields and references into a few packed integers in arrays owned by the grid.

## [2.0.0 URP](https://catlikecoding.com/unity/hex-map/2-0-0/)

**What it changes.** The project moves from Unity's old built-in pipeline to the Universal Render Pipeline. The old surface shaders are translated almost line for line into Shader Graph graphs, each calling custom functions written in HLSL. The page is mostly a list of settings plus the order the water materials are drawn in.

**Ideas worth keeping**
- **First port, then improve.** The pipeline move changes as little as it can: same shading, new host. Improvements come in later releases, measured against a port that is known to look the same.
- **What the shaders shared, before and after.** Before: one surface shader per material, plus two include files. One held the hex metrics. The other held the per-cell data lookup. After: the same two files, renamed to `.hlsl`. Every material gets two entry points, one for the vertex stage (gather per-cell data) and one for the fragment stage (base colour, alpha where needed, and an "exploration" factor). They all live in one shared custom-functions file. Only the terrain and the feature (objects on cells) shaders get files of their own.
- **Per-cell data reaches the GPU in two ways.** A global texture with one texel per cell holds visibility, exploration and terrain type (laid out below under 2.2). A terrain mesh vertex carries the indices of up to three cells in its third UV set, and its blend weights in the vertex colour. The vertex stage samples the texture three times and blends. Features carry no indices. They find their cell from their world position (in 2.0 through a lookup texture, in 2.2 analytically).
- **The cell index becomes a texture coordinate by wrapping rows**: u = (index + 0.5) / width. The integer part of u is the row, the fraction is the column. v = (row + 0.5) / height. Sample with no filtering and no mip level.
- **Editing mode is a function argument, not a shader variant.** Shader Graph turns a keyword into a boolean and passes it in. The HLSL just takes a bool, which in edit mode forces "visible and explored".
- **Draw order only where it matters.** Roads and the four water materials each get their own transparent queue (roads first, then water from Transparent-9 to -6). This keeps the batcher from switching materials back and forth, which depth sorting inside one queue would cause. Order matters in one place only: rivers come last, because a waterfall is the only water that overlaps other water.
- **Roads avoid depth fighting with a tiny offset toward the camera** in the vertex stage, not by moving the mesh up.
- **Unknown ground is hidden with the background colour.** Unexplored terrain turns off lighting and shows an emissive colour equal to the solid background, so it melts into the frame.
- Unity-only settings worth one line each as general lessons. Shadow normal bias had to be zero, because otherwise holes appear in terrain shadows. The fade band of the last cascade is a fraction of the whole shadow distance, not of the last cascade, whatever the documentation says. A bounding sphere option that is meant to be conservative rendered far too many shadow casters.

**Traps the author hit.** Normal bias punching holes in terrain shadows. A setting that does something other than its documentation says. Batches broken by depth sorting when every transparent material shares one queue.

**For us.**
- We already share code between shaders, and do it more strictly. `crates/map-app/src/shaders.rs` builds every shader from the shared `shader.wgsl`, then constants written from Rust, then the shader's own file (`LIST`, `SHARED`). So a number tested in Rust (`waves.rs`) is the number in WGSL. The page does not say whether its HLSL metrics are generated from C# or kept in step by hand.
- "Port verbatim, then improve" is the same rule as our "shaders replace the SVG layer by layer", with the approved pictures of the bench as the proof that the port is the same (`crates/map-app/README.md`, "The approved pictures").
- A flag as an argument instead of a variant is worth keeping for our debug views.
- The queue-per-material advice is Unity batching. What carries over: draw order should be forced only where things overlap.

## [2.1.0 Code Cleanup](https://catlikecoding.com/unity/hex-map/2-1-0/)

**What it changes.** A style pass: public configuration fields become private serialised fields, and fields used from outside become properties. A collection type that only one manager used becomes a type nested inside that manager. It also fixes a unit selection bug that came from a component's starting state, and the default map becomes 20 by 15 with no wrapping.

**Ideas worth keeping**
- **A type with one user lives inside that user.** Here that is a nested type. For us it would be a private module.
- **The starting state of a component is part of its behaviour.** The bug: a game interface component was enabled in the scene, so units could be selected in edit mode until the mode was toggled once. The fix was to save the scene with it disabled.
- **Do not wrap a small map.** World wrapping on a 20 by 15 map shows the same ground twice on screen.

**Traps the author hit.** That selection bug, which only appeared before the first mode toggle.

**For us.** Already our rule: `AGENTS.md` (visibility does the enforcing), and `crates/tiles/src/api.rs` keeps `Tile` `pub(crate)` and the tile table a private field of `TileMap`. Nothing new to take.

## [2.2.0 Cell Visuals Upgrade](https://catlikecoding.com/unity/hex-map/2-2-0/)

**What it changes.** The hex grid overlay, the cell lookup for features and a new brush highlight are all computed in the fragment shader from the world position. They no longer come from textures or UI objects. One texture channel is freed up and used to colour underwater ground by depth.

**Ideas worth keeping**
- **Keep CPU bookkeeping out of the GPU texture.** The cell texture's blue channel held a "this cell's visibility is still animating" mark that only the CPU read. It moves to a separate `bool` array on the CPU, which frees the channel.
- **The per-cell texture after this release** (one RGBA8 texel per cell):

  | channel | before 2.2 | from 2.2 |
  |---|---|---|
  | R | visibility, animated 0 to 255 | same |
  | G | explored, animated 0 to 255 | same |
  | B | 255 while a transition runs (CPU only) | water surface height, 0 to 30 units in 255 steps, 0 if not underwater |
  | A | terrain type index | same |

- **Colour by depth from one number per cell.** The vertex stage takes the highest water surface of the (up to three) cells it blends. The fragment stage computes submergence = water surface − max(fragment height, 0). It multiplies the colour by a mix from white to a blue filter (0.25, 0.25, 0.75), by submergence / 15 clamped to 0..1. Depth falls out of a per-cell level and the fragment's height, so it needs no depth texture.
- **Hex space.** Divide world x and z by the centre-to-centre distance of east-west neighbours. Neighbours are then exactly 1 apart. The page's hexes are pointy-top with zigzag rows, like ours.
- **Nearest cell centre with no lookup.** In hex space the centres form two rectangular lattices of period (1, √3), one shifted by half of that. Take the position modulo (1, √3) and subtract the half step: that gives the vector from the nearest centre of one lattice. Do the same after shifting by the half step for the other lattice. The shorter vector wins. In pseudocode:

  ```text
  a = mod(p, (1, √3)) − (0.5, √3/2);  b = mod(p − (0.5, √3/2), (1, √3)) − (0.5, √3/2)
  v = shorter of a, b;  centre = p − v
  ```

  Offset coordinates for sampling the cell texture: column = centre.x, minus ½ when the first lattice won. Row = centre.y / (√3/2). This is approximate but enough for nearest sampling.
- **Hexagonal distance from the centre, 0 at the centre and 1 on the edges**: q = |v|; d = 2 · max(q · (1, √3)/2, q.x). The dot product measures the slanted edges, the x term the vertical ones.
- **Antialiased lines from one distance.** Smoothing width = fwidth(d), about one pixel on each side. Three helpers: step up at a threshold, step down at a threshold, and a band between two thresholds (the product of the first two).
- **The grid line**: colour × (0.2 + 0.8 · step down at 0.965). The edge darkens to 20 % over the outer 3.5 % of the distance. **The highlight** is a white ring: add the band from 0.68 to 0.8 to the colour, then clamp.
- **Which cells the brush touches** comes from one uniform vector: brush centre in hex space (x, y), brush size² + ½, and the wrap width. A cell is highlighted when its centre's squared hex-space distance to the brush centre is below that threshold. For wrapping: if |dx| is more than half the wrap width, subtract the wrap width. With no wrapping the width is 0 and the test does nothing. A circle matches the hex rings of a brush only up to size 6; the largest brush is 4.
- **Feature visibility switched to the same analytical lookup** and fixed wrong cells near edges that the lookup texture had produced.

**Traps the author hit.** The texture grid stretched on cliffs and terraces, because it was projected straight down. The lookup texture read the wrong cell near some edges. The highlight circle stops matching hex rings above brush size 6. Loading has to refresh the cell texture only after every field of the cell is read. The water level must be written on every elevation or water change, not only when the "view elevation" changes. Including the metrics file twice broke the build until each file included it once.

**For us.**
- **Could use now, and it is the best idea on these pages for the map app.** Our hex grid is a layer of the generator's SVG (`crates/tiles/src/svg/mod.rs:23`, "the faint hex grid"). It is baked into every piece's raster, so showing or hiding it means drawing again. On sloping ground it should stretch the way the page's texture did (we lay the top-view drawing on the terrain; not checked by eye on a dune face). Our pending tiles and the empty places beside the map are meshes: `crates/map-app/src/scene.rs:306` (`triangles_on_ground`) cuts each hexagon into 6 × 10² triangles (`DRAPE_PARTS`, line 39). These follow the ground and are lifted 5 cm (`OVERLAY_LIFT_METRES`, line 35) to avoid depth fighting. A fragment test in the ground shader would cost no mesh and no lift, follow the ground exactly and stay sharp at any zoom. The hexes to show could come from one uniform (pointer, brush) or a small per-tile texture (pending, kind). For us, hex space is metres / 29.44 (`SPACING`, `crates/tiles/src/hex.rs:15`).
- Our cell lookup on the CPU is cube rounding (`Hex::containing`, `crates/tiles/src/hex.rs:62`). The two-lattice method is the one to use in WGSL, because it has no branches on which coordinate to fix up.
- The depth tint does not fit as given: we already have depth per metre from the relief (`crates/map-app/src/water_field.rs`, `crates/tiles/README.md`, "A piece also says where its water is"), which is finer than a level per tile. The general point is worth remembering, though. All our water stands at 0, so depth equals minus the ground height, and a shader could get it from the height alone if it ever needs depth where no field is uploaded.
- "Keep CPU bookkeeping out of the GPU's data" is a rule worth keeping for any per-tile texture we add.

## [2.3.0 Leaner Cells](https://catlikecoding.com/unity/hex-map/2-3-0/)

**What it changes.** The per-cell road array, the river fields, the wall and exploration booleans all go into one integer of bit flags. The per-cell array of neighbour references goes too: a neighbour is now found by stepping the coordinates and asking the grid. The page's stated reason is memory once maps hold several continents.

**Ideas worth keeping**
- **One flags integer per cell**:

  | bits | meaning |
  |---|---|
  | 0–5 | road through edge NE, E, SE, SW, W, NW |
  | 6–11 | river comes in through that edge |
  | 12–17 | river goes out through that edge |
  | 18 | walled |
  | 19 | explored |
  | 20 | explorable |

  Masks name the groups (all roads, all incoming, all outgoing, any river).
- **Direction helpers built from a start bit.** A private "has/with/without (start bit shifted by the direction)" sits under public helpers per feature (has road, with river in, and so on). Since the flags are immutable values, each "set" returns new flags.
- **A direction from a six-bit group**: shift the group down and match the one set bit against the six directions. This assumes exactly one bit is set.
- **"Explored" reads both bits.** A cell counts as explored only if it is both explored and explorable. Explorable is set when the map is created, so loading clears every flag except that one.
- **Neighbours are computed, not stored.** A step function on hex coordinates gives the six neighbour coordinates. The grid turns coordinates into an index with one bounds check (`x = X + Z/2`, index = x + z · width), and a try-get variant returns whether the cell exists. The author argues that going through one central array is no slower than a per-cell array, and that access is more local because the data is no longer scattered.
- **Whether a neighbour exists is not stored as a flag**, because almost every cell has all six.
- **The save format does not change**: the stored bits are read and written in the old layout.

**Traps the author hit.** The flags can say things the map does not allow: several incoming rivers, for example. The direction helper silently picks one. Roads and rivers are stored on both cells of an edge, so every change has to update the neighbour too, and each such method does it by hand. "Begin or end direction of the river" could no longer be read directly and was removed. The triangulation now caches the two river directions, because they are no longer plain field reads.

**For us.**
- **We already go further.** A tile stores only its kind and an optional mark (`crates/tiles/src/api.rs:15`, `Tile { kind, lift }`). Lines, links, roads (our path), river directions and flow are all derived by the layout from the neighbours (`crates/tiles/README.md`, "The model", and the decision "The map stores one kind per tile"). Nothing like "a road on both sides of an edge" can disagree, because nothing about edges is stored.
- Our neighbours are already computed from coordinates (`Hex::neighbour`, `crates/tiles/src/hex.rs:45`, with a constant table of offsets).
- The packed bits fit where we do store bits: the share code already packs a tile into 7 bits (5 of kind, 2 of mark; `crates/tiles/README.md`, "The share code"), more tightly than the page.
- The general lesson for later: if a value is stored on both sides of an edge, both sides need updating together. Deriving the value instead avoids that, as we do.

## [3.0.0 No More Cell Game Objects](https://catlikecoding.com/unity/hex-map/3-0-0/)

**What it changes.** After an engine upgrade and some settings, the main work: every reference to a cell held anywhere outside the grid becomes an integer index, and then the cell stops being a scene object and becomes a plain serialisable class. The cells now live in exactly one place, the grid's array.

**Ideas worth keeping**
- **Order: first make every holder use indices, then change what a cell is.** The indices went in one consumer at a time, with the project working after each:
  1. the shader data's list of cells in transition;
  2. the cell's "path from" link used by the search;
  3. the grid's current path start and end;
  4. the unit's location, its travel location and its path (now a list of indices);
  5. the game interface's current cell;
  6. the editor's previous cell for drags;
  7. the chunk's array of cells.

  Only then did the cell class drop its engine base type.
- **−1 means "no cell"**, in place of null.
- **One owner removes a whole class of bug.** In Unity a serialisable class held from two places comes back as two copies after a hot reload. Holding cells only in the grid makes that impossible. The general lesson: a value with two owners can come back as two values.
- **A cell's world position becomes a plain stored field**, since there is no longer a scene transform to read it from.
- **Do the minimum to keep things working while the shape is still moving.** The author says outright that the cell type is transitional and does not tidy code that will change again.
- Side notes from the same page: turning off shadows for very flat props (farms) saves many draw calls and nothing visible. Faster play-mode entry (Unity-only) is defended as a matter of iteration speed.

**Traps the author hit.** Unity code tested cells for existence with the engine's implicit object-to-boolean conversion all over the place. To keep that working, an implicit conversion to bool was added to the new class. The priority queue's "next with same priority" reference was left as a reference, marked non-serialised, because the search was going to be rewritten anyway.

**For us.**
- We never had cell objects. `TileMap` is a `BTreeMap<Hex, Tile>` (`crates/tiles/src/api.rs:34`), and everything else refers to tiles by `Hex` or `Place`, values that cannot dangle.
- The order of the steps is the lesson to keep for any future change of a core type: change every holder to an identifier first, then change the thing itself.
- The added boolean conversion is a compatibility layer. Our house rule would update every caller in the same change instead of adding one.

## [3.1.0 Condensing Hex Values](https://catlikecoding.com/unity/hex-map/3-1-0/)

**What it changes.** Saving and loading of the flags moves into the flags type. Every read of a cell's fields goes through getters. Then seven small integers (elevation, water level, three feature levels, special index, terrain type) are packed into one 32-bit value. It also fixes a lost-save bug.

**Ideas worth keeping**
- **First make every access go through one getter, then change the storage.** Once nothing reads the fields directly, packing them is a change in one place.
- **Packed values are an immutable struct with get and with.** get(mask, shift) = (bits >>> shift) & mask. with(value, mask, shift) clears the field and inserts (value & mask) << shift, returning a new value. Masking the input is kept as cheap insurance.
- **The layout** (bit 31 on the left):

  | bits | field | range |
  |---|---|---|
  | 0–4 | elevation, stored + 15 | −15 to 16 |
  | 5–9 | water level | 0 to 31 |
  | 10–11 | urban level | 0 to 3 |
  | 12–13 | farm level | 0 to 3 |
  | 14–15 | plant level | 0 to 3 |
  | 16–23 | special index | 0 to 255 |
  | 24–31 | terrain type index | 0 to 255 |

- **A signed range in unsigned bits** by an offset added on write and subtracted on read.
- **The top field needs a logical shift.** With the terrain index in bits 24 to 31 the integer can be negative, and an arithmetic right shift would fill in ones. The getter shifts as unsigned.
- **The file format stays as it was**: each field is still written as a byte, with elevation + 127. The author puts off writing the packed integer directly until the cell's final shape is known.
- **Close files deterministically.** Saving to the file just loaded could fail with a sharing violation, because the reader was only closed when the garbage collector ran. The fix is a scoped dispose.

**Traps the author hit.** The arithmetic shift on the sign bit. Negative elevations. The old load had kept an offset elevation in the field for a while before fixing it; the new load computes the elevation in a local first. The unclosed reader that lost saves.

**For us.**
- In memory we have nothing to pack: a `Tile` is a kind (21 variants) and an `Option<Lift>`, two bytes. The cost of a big map is not there but in the derived layers (a sample every metre: 300 000 for 400 hexes, `crates/tiles/README.md`, "The relief is taken when first asked for").
- The table habit is ours already: our only packed format, the share code, is documented as a bit table and frozen by tests (`crates/tiles/README.md`, "The share code").
- The unclosed-file bug does not fit Rust: dropping a file closes it.
- Worth keeping: when a packed or GPU field gets a signed or top-bit value, write a test across the whole range, including both ends.

## [3.2.0 Separating Search Data](https://catlikecoding.com/unity/hex-map/3-2-0/)

**What it changes.** Everything only the search used moves out of the cell into a struct array owned by the grid: distance, next with same priority, path from, heuristic and search phase. So does the visibility counter, because visibility depends on units, which the grid manages. The priority queue now works on indices only.

**Ideas worth keeping**
- **Search data is not cell data.** It is scratch state of an algorithm, it has a different lifetime, and with the cells' fields it made every cell larger for the sake of a search that is not running most of the time. As its own array it can be reset, replaced or (later) given to a job without touching the map.
- **The struct**: five ints (distance, next with same priority, path from, heuristic, search phase), 20 bytes. The priority is distance + heuristic. Links are cell indices.
- **No clearing between searches: a phase counter.** Each search adds 2 to a shared phase. A cell whose stored phase is below the current one counts as unvisited, so its old data is overwritten, not read. On first reach the phase is set to the current value (in the frontier), and when the cell leaves the queue it goes up by 1 (done). The generator, which runs its own searches on the same array, sets all phases back to 0 when it ends.
- **Bucket priority queue with intrusive lists.** One list slot per integer priority holds the index of the first cell. The cells in a bucket are chained through "next with same priority" in the search array, so enqueueing allocates nothing. Buckets are last in, first out, which the author says gives the best-looking paths on a hex grid. The minimum only moves up. Dequeue scans from it and returns false when empty, so no count field is needed. Lowering a cell's priority walks its old bucket to unlink it, then enqueues it again.
- **Visibility as a counter per cell, owned by the grid.** Incremented and decremented for each unit that sees the cell. A refresh of the cell texture happens only at the changes from 0 to 1 and 1 to 0. Going 0 to 1 also sets the explored flag.

**Traps the author hit.** The visibility search uses the same search array as pathfinding, and overwriting "path from" there broke the displayed path. Clearing it could even loop forever. The fix is to copy the old "path from" value when visibility writes a cell. The release did not compile partway through. The author says so and goes on until it compiles again.

**For us.**
- **Already done, differently.** Our A* (`crates/tiles/src/layout/path/search.rs:40`) keeps its cost, its links back and its done set in `BTreeMap`/`BTreeSet` local to one call. Nothing is stored on a tile and nothing is shared between searches, so the trap above cannot happen. The state is (hex, door entered by) and not hex alone (`crates/tiles/README.md`, "The search state carries the door").
- **Later, for bigger maps**: dense arrays indexed by state, plus the phase counter, instead of maps allocated per call. They would avoid one allocation per node and a tree lookup per step. With us a state is a hex times seven door options (none or one of six), so an array would be seven entries per tile. Not measured; worth doing only when a profile shows the path search (`path::ends::choose` runs several floods).
- The bucket queue needs integer costs. Ours are 1, 0.5 and 0.6 (`crates/tiles/README.md`, "A* stays exact with a dike in the map"). In tenths they would be integers. Our tie-break by state keeps paths deterministic. A LIFO bucket is deterministic too, but it would choose differently among equal paths, which would change the drawings.

## [3.3.0 Hex Cell Data](https://catlikecoding.com/unity/hex-map/3-3-0/)

**What it changes.** Flags, values and coordinates go into a 16-byte struct, `HexCellData`, kept in a public array on the grid. Positions get a separate array. The shader data, the mesh builder, the feature placer and the map generator are rewritten to work on cell indices and these structs, not on cell objects.

**Ideas worth keeping**
- **Group by what is used together.** The struct holds flags (4 bytes), packed values (4) and coordinates (two ints, 8): everything that generation and meshing read for a cell and its neighbours. Positions (12 bytes) are read less often and get their own array. Search data and visibility already had theirs.
- **The cell becomes a proxy during the move.** The cell class's flags, values, coordinates and position become properties that read and write the grid's arrays. Code not yet converted keeps working while each consumer is changed.
- **Convert one consumer at a time**, in the order of dependency: shader data first (cell parameter becomes an index), then the mesh builder top down, then the generator.
- **Derive instead of store.** The chunk column a cell lies in (needed for wrapping water) is computed from the coordinates, not stored: (X + Z/2) / chunk width.
- **Bounds check returns an index**: try-get-index gives −1 and false outside the map.
- **The mesh builder passes (index, data) pairs** down its call chain and puts indices straight into the vertices' cell data. Corners get three pairs, ordered by elevation as before.
- **Writing data directly skips the side effects.** The generator now sets elevation and flags in the array, which no longer refreshes anything. So after generating it calls one explicit "refresh everything" over all cells.

**Traps the author hit.** A struct read from the array is a copy: the generator has to write it back, and in places assigns the array element and the local copy in one statement to keep both current. For river creation, the generator sets the flags of both cells itself and skips the editor's checked "set outgoing river", which is safe only because it creates rivers where nothing is in the way. Code that bypasses a setter loses the setter's refresh, so a full refresh is needed afterwards.

**For us.**
- Our layout already works this way. It reads the map, derives everything, and holds the result in its own structures. Nothing writes through a tile object, and nothing has a refresh side effect to lose.
- **The scaling point for later is the refresh, not the storage.** Here, an edit refreshes the cell's chunk and its neighbours' chunks (made explicit in 3.4). For us the drawing is local (only pieces whose fingerprint changed are drawn), but every edit runs `Layout::new` and `Layout::pieces()` again from nothing: 0.42 s of 0.45 s on 30 by 26, 0.92 s of 0.97 s on 44 by 36 (`crates/map-app/README.md`, "Known gaps", "The edit is the generator's"). It grows with the size of the map. Our layout is global by design (warp, lines, flow, the one path, regions), so bounding an edit is harder for us than for the tutorial, where meshing reads only a cell and its ring.
- "Group by use" is what to remember if we ever lay tiles out flat for the GPU or for workers.

## [3.4.0 Cell Struct](https://catlikecoding.com/unity/hex-map/3-4-0/)

**What it changes.** The last per-cell references (unit, chunk, label) become grid arrays. Refreshing, saving, loading, labels and highlights move to the grid. Property setters on the cell become explicit "set" methods that handle what depends on neighbours. The cell class becomes a small struct holding only an index and the grid.

**Ideas worth keeping**
- **The final shape: arrays at the top, small structs where fields travel together.** The grid holds, all indexed by cell index:

  | array | element | who uses it |
  |---|---|---|
  | cell data | flags, values, coordinates (16 bytes) | generation, meshing, editing, units |
  | positions | 3 floats | meshing, units, labels |
  | search data | 5 ints | search, generator |
  | visibility | int | visibility |
  | units | unit reference | units, editing |
  | chunk of each cell | reference, private | refresh |
  | label of each cell | reference, private | labels, path display |

  Plus the shader side: one RGBA8 texel per cell and a CPU-only `bool` per cell for transitions.
- **The cell as a handle.** A struct of (index, grid) is the convenient front for code that still wants "a cell": two cells are equal when both match, and the default value (no grid) means "no cell". The author keeps the grid reference instead of a global so that a second grid (another region or layer) stays possible.
- **Refresh has named levels on the grid.** There is a refresh of the position only (height from elevation plus noise, label moved with it), of one cell (its chunk), of a cell with its dependents (its chunk, any neighbour's chunk that differs, and its unit's position), and of everything (after generating or loading).
- **Saving and loading belong to whoever owns the arrays.** The grid loops over the data array and asks the values and the flags to write themselves.
- **Rules on values are small static functions.** Whether a river may flow from one cell to another (from elevation ≥ to elevation, or from water level = to elevation) is a function of two packed values and is used by setting, validation and removal alike.
- **Mutations that touch neighbours stay in one place.** The "set" methods on the cell handle (elevation, water level, feature levels, special index, walls, terrain type) carry the knock-on effects: removing roads that became too steep, checking rivers again, refreshing the neighbours' chunks.

**Traps the author hit.** With struct cells, a null check no longer works. The bool conversion now tests whether the grid is set, and one null comparison in the editor had to change. Overloading equality forced the boxed equality method and a hash method too. The page's own `ClearPath` listing shows the old object-based lines next to the new index loop, which shows how easily leftovers survive a move like this.

**For us.**
- The final shape is close to what a GPU or worker side of ours would need: a flat array per concern, indexed one way. `TileMap` is ordered and sparse (a `BTreeMap`, because a map need not be connected and can grow north and west into negative rows; `crates/tiles/src/api.rs:26-36`). A dense row-major array like the tutorial's assumes a rectangle. If we ever upload tiles to the GPU (the per-tile texture of 2.2), the step is a dense copy over the bounding box with "no tile" as a value. The stored map would stay as it is.
- Keeping the decision pure: the tutorial's set methods mix deciding (which roads must go) with doing (refreshing chunks). Its static river rule is the pure part. Our rule in `AGENTS.md` keeps them apart, and in the map app the decisions are pure and tested (`crates/map-app/README.md`, "How it is built").
- Against our rules: the cell handle, the bool conversion and the proxy properties of 3.3 are compatibility layers kept from one release to the next, and the grid reference "for a second grid later" is surface with no user yet. We would update every caller in the same change and drop both. The step order (indices first, proxies while consumers move, delete last) is still the right order inside one change.

## Top picks from these pages

- **The analytical hex in the fragment shader (2.2).** Grid lines, pointer and brush highlight and per-tile lookup with no mesh, no lift and no stretched texture. It would replace our draped hexagon meshes and the baked grid layer.
- **A per-tile data texture holding only what the GPU reads (2.0, 2.2).** One texel per tile, indexed from a hex-space lookup. CPU-only bookkeeping stays out of it.
- **Change every holder to an index first, change the thing last (3.0 to 3.4).** The order that kept the project working at every step. It is worth following for any change to a core type of ours.
- **Scratch state of an algorithm is not map data, and a phase counter saves clearing it (3.2).** Ours is already separate; dense arrays plus a phase counter are the step for big maps.
- **Bound what an edit refreshes (3.4).** The tutorial's refresh is a cell's chunk and its neighbours'. Ours redraws locally but lays out the whole map again for every edit, which is the first wall on bigger maps.
- **Write a packed layout as a bit table and test its ends (3.1).** The sign-bit and offset traps are the ones a test across the full range catches.
