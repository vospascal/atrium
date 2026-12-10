# Hex Map 9 to 13: features, walls, bridges and map files

Covers Catlike Coding's Hex Map parts 9 (Terrain Features), 10 (Walls), 11 (More Features), 12 (Saving and
Loading) and 13 (Managing Maps), read in full on 2026-12-10, and what each means for `crates/tiles` and `crates/map-app`.

Units: the tutorial's cell is 10 units from centre to corner (set in part 1), so two cell centres are about 17.3
units apart. Ours are 29.44 m apart (`SPACING`), so one of its units is roughly 1.7 m of ours. Its numbers are
picked by eye at that scale. They are not real sizes.

## [Part 9: Terrain Features](https://catlikecoding.com/unity/tutorials/hex-map/part-9/)

**What it builds.** Small objects (buildings, farm plots, trees) are placed on the cells while the terrain mesh
is built. Each cell gets three painted density levels (urban, farm, plant, each 0 to 3). A fixed random table
decides where things stand, which model they get and how they are turned, so the result is the same after
every rebuild.

**Ideas worth keeping**

- *Features are built in the same pass as the mesh, per chunk.* The chunk's rebuild clears a feature container
  and refills it. A feature manager has the same three calls as a mesh (clear, add, apply), so the chunk does not
  care whether it is adding triangles or objects. Each object is an instance of a reusable model (a "prefab").
- *Candidate spots come from the cell's topology.* Seven per cell: the centre, and the centroid of each of the
  six inner triangles, `(centre + v1 + v5) / 3`, where v1 and v5 are the two inner corners on that side. A spot
  is skipped when the cell is under water, or a road goes through that side. The centre is skipped when the cell
  has any river or road. Spots beside a river are added from the river code path, so they are not lost.
- *Random values come from a hash grid, not a random generator called at build time.* A table of N x N records
  (N = 256), filled once from a seed (1234). A world point picks its record by
  `i = floor(x * s) mod N`, `j = floor(z * s) mod N`, with s = 0.25, so one record covers a 4 x 4 unit square.
  Each record holds five independent values in [0, 1): one per feature type (a: urban, b: farm, c: plant),
  d for which variant of a model, e for the turn about the vertical (angle = 360 degrees x e).
  Because the value depends on the place only, rebuilding a chunk gives every feature the same answer.
- *Density by thresholds that grow monotonically.* Each level has a triple of thresholds, one per model size,
  checked from the largest model down; the first threshold the hash is under picks that model, none picks
  nothing. Level 1: (0, 0, 0.4). Level 2: (0, 0.4, 0.6). Level 3: (0.4, 0.6, 0.8). Read it as hash ranges:
  [0, 0.4) is a hut at level 1, a house at level 2 and a tower block at level 3. Raising the level never moves
  or removes a feature; it upgrades the ones that are there and fills new spots. Total chance: 40, 60, 80 percent.
- *Variety inside a level.* Each size has a list of models; the variant is `list[floor(d x length)]`.
  The model list is ordered from large to small to match the threshold order.
- *Several feature types share one spot.* Each type picks its candidate with its own hash value (a, b, c), so
  their patterns are independent. When more than one type wants the spot, the one with the lowest hash wins,
  and the comparison carries the winner's hash forward to the next type. Lowest hash means "most sure",
  so the rule does not depend on the order the types are checked in.
- *Model origins at the base.* A model whose origin is at its foot can be placed at the ground height with no
  correction. The first test cube had its origin in the middle and sank halfway in.
- *Features follow the terrain's noise.* The spot is moved by the same horizontal noise that moves the cell's
  vertices, so a feature stays inside its warped cell.
- *Per-cell data changes only refresh the cell's own chunk* for density levels, because a feature depends only
  on its own cell.

**Traps the author hit**

- Random turns from a live random generator made every feature in a chunk twitch to a new angle on each edit.
  Fix: the hash grid.
- Seeding the engine's global random generator for the table made every later random event predictable.
  Fix: save the generator's state, seed and fill, then restore it. (General lesson: never seed a shared generator.)
- The integer remainder of a negative coordinate is negative, so a negative index. Fix: add N when below 0.
  Unmentioned in the page: the code truncates towards zero instead of taking the floor, so the record around 0
  covers 8 units instead of 4. Harmless there, because the map lies in positive coordinates.
- The engine's random value can be exactly 1, which indexes one past a list. Fix: scale every stored value by 0.999.
- First version: comparing the plant hash to the urban hash even when farm had already won. Fix: keep the winner's hash.
- Two more, from my own reading of the numbers and not from the page. Spots are about 4.6 units apart and a record
  covers 4 units, so two spots can read the same record and get the same model and turn. And the table repeats
  every 1024 units, while the page's largest map (part 13, 80 x 60 cells) is about 1390 units wide.

**For us**

- Hash fixed to the world: **we already do this, better.** `crates/tiles/src/random.rs` `cell_hash` is a stateless
  splitmix hash of (seed, cell, salt): no table, no period, no global state, and the floor is a real floor
  (`scatter/grid.rs` `cells`). A salt plays the part of the a to e fields. README, decisions: "Scatter is fixed to the
  world" and "Reeds follow the water and are hashed by the world cell". Our values are in [0, 1) by construction
  (53 bits), and `Random::below` clamps, so the 0.999 trick is not needed.
- One candidate per world cell, not seven per hex: **ours differs, on purpose.** Cell sizes are per kind and in
  metres (wood 4.5 m, carr 6 m, orchard 7 m, heath 18 m, bog 20 m), and a candidate is kept only if it lands
  on its kind's ground (`layout/scatter/trees.rs`). This is what real scale needs. It also avoids the shared-record trap,
  since a cell has exactly one candidate.
- Monotone density: **we already have the property** in `grid.rs` `present`: presence is `roll < chance` and the
  place does not depend on the chance, so raising a kind's chance only adds trees. We have no painted density per
  tile. Our tree class (scrub, plain, core) comes from depth in the patch. If Pascal ever wants "thin wood /
  thick wood" on one kind, the tutorial's cumulative threshold table is the way: it keeps every tree in place.
- Independent hash per feature type: **mostly done; one small coupling.** Pools and trees use the same salts
  (`grid.rs` `SALT_ACROSS`, `SALT_UP`, `SALT_CHANCE`). Only the bog has both, on cells of 20 m (trees) and 14 m (pools).
  The same cell index therefore gets the same roll and the same offset in both, so every bog cell index with a
  tree candidate (roll under 0.25) also has a pool candidate (roll under 0.47), at 0.7 times the position. Harmless
  as far as I can see. A salt per layer would make it independent, as the tutorial does with its separate values.
- Lowest hash wins: **could use later**, if two scatter layers ever share ground (flowers and bushes in a meadow).
  Today a point has one ground, and pools are placed before trees, which keep clear of them: a fixed priority.
- Origin at the foot: **already** for our trees (`standing.rs`, the node at the foot in the `.glb`). Not checked for
  the Blender assets in `art/map/blender/`.
- Instancing: **already** (`crates/map-app/src/trees.rs`, one instance buffer per chunk, 48 bytes a tree).

## [Part 10: Walls](https://catlikecoding.com/unity/tutorials/hex-map/part-10/)

**What it builds.** A cell can be marked walled. A wall stands on every edge between a walled and an unwalled
cell, so the walls enclose the marked area. Walls are a built mesh, not a placed model, because their shape
follows the cell edges and the ground. They get thickness, corners, openings for roads and rivers, end caps,
and they keep off water and cliffs.

**Ideas worth keeping**

- *A wall is a boundary of painted data.* The cell stores one flag; the wall is where the flag differs across an
  edge. Inside and outside do not matter. Changing the flag refreshes the cell and its neighbours, because the
  wall lies between them.
- *Centre line and cross-section.* The wall stands halfway between the two cells' edge vertices. Its thickness
  offset at each end is `o = normalise(far - near, with the vertical part set to 0) x t / 2`, with t = 0.75.
  Near face at centre minus o, far face at centre plus o, a top quad between the two top edges. Height 3,
  later 4, one elevation level.
- *Follow the edge in pieces.* Each cell edge has five vertices (four sub-segments), so a wall is four segments
  per edge and follows the warped edge and the terrace steps.
- *Corners as a case table with a pivot.* Where three cells meet, eight walled/unwalled combinations exist.
  Six need a wall. In each, one cell is alone on its side of the wall: that cell is the pivot, and the corner
  piece runs from its edge with one neighbour to its edge with the other. The corner piece is the edge piece
  with the pivot playing both near points, so there is one builder for both.
- *Seat the wall on uneven ground.* Horizontal position is the midpoint. The height is not the mean:
  `y = low + (high - low) x 1/3`, where 1/3 is one vertical terrace step, then lowered by 1 more. The wall
  is raised by that 1 so the top stays where it was. The higher side buries the foot; nothing floats.
- *Warp the skeleton, not the solid.* The edge vertices are moved by the noise first; the wall's faces are then
  built from them unwarped. The thickness stays even instead of jittering.
- *Openings.* A road or a river through an edge removes the middle two of the four segments. Each open end gets
  a cap quad across the wall's thickness. The far cap is built in reverse order so it faces outward.
- *Where walls make no sense.* Not if either cell is under water, not across a cliff edge. For a corner: nothing
  if the pivot is under water; otherwise a wall runs towards a side only if that side is dry and not a cliff.
  Both: corner piece. One: a cap. Where a wall meets the foot of a cliff, a wedge (two faces narrowing to a
  point inside the cliff, plus a triangle on top) closes the gap against the sloped cliff face.

**Traps the author hit**

- A single quad is visible from one side only. Fix: a second, reversed quad.
- Paper-thin walls vanish at grazing angles. Fix: thickness. It is still not even, because the offsets at the
  two ends are not parallel (the base is a trapezoid); the fix came later with "warp the skeleton".
- Gaps at every cell corner. Fix: corner pieces. Then gaps again, because the edge and corner pieces had different
  top heights. Fix: give the left and right ends of a piece their own top height.
- Gaps in the shadows of thin walls, from the shadow's normal offset pushing faces apart. Fix: offset 0, or cast
  shadows from both sides of each face.
- One straight wall per edge looked wrong on terraces; walls floated over the lower side. Fixes as above.
- Walls at the map edge stay open; the author keeps them away from the edge instead of capping them.

**For us**

- Boundary of painted data: **we already do this.** Our borders are where the ground differs across a segment, and
  `meet.rs` decides what stands there (hedge, fence, bank) from the two grounds. A border chain runs through the
  doors, not the corners (tiles README, decisions: "Borders go through the doors, not the corners"), so we never
  build the three-cell corner case by case. A chain ends at a junction node, and the junction is where a 3D hedge
  will need the tutorial's corner lesson: one piece that joins the arms, with the tops continuous.
- Gaps for crossings: **already, as gates.** `layout/path/crossings.rs` `needs_gate` puts a gate where the path crosses a
  hedge or fence, and a line is its own border with nothing standing on it, so no hedge crosses water.
- Standing walls: **later, and soon.** Hedges, fences, reeds, gates and bridges still lie flat in the app
  (`docs/map-creation-plan.md`, "Trees that stand"), and the 3D model lacks them (tiles README, "Known gaps").
  The data is there: chain points and `Border::standing_height` (`meet.rs`; hedge 1.8 m, scrub 1.2 m, alders 5 m).
  When built: extrude a cross-section along the chain points that are already warped (the "warp the skeleton"
  lesson; our path ribbon already does this, tiles README "the path"); sink the foot on the lower side as the trunks
  do (`trunk_sink`, `crates/map-app` README "Trees that stand"); cap both ends at a gate; nothing on water borders.
  At real size a hedge is narrow, so the two-sided face and shadow traps will apply once shadows are cast.

## [Part 11: More Features](https://catlikecoding.com/unity/tutorials/hex-map/part-11/)

**What it builds.** Towers on the walls, bridges where a road crosses a river, and "special" features: one
large unique model (castle, ziggurat, a stand of giant trees) that takes a whole cell.

**Ideas worth keeping**

- *Towers only at corners, by hash.* A tower is a placed model, origin at its base, at the midpoint of a corner
  wall piece, turned so its own right axis lies along `right - left` (vertical part set to 0). The hash is read at
  the corner's centroid `(pivot + left + right) / 3` and a tower stands when value e is under 0.5. Only where the two
  outer cells have the same elevation, so a tower never sits on a sloped wall.
- *Bridge between two known points.* The road centres on both sides of the river are known from the road code.
  The bridge goes at their midpoint, its forward axis along `c2 - c1`, and is stretched along that axis by
  `|c2 - c1| / L`, with L = 7, the length it was modelled at. The model sits under a root with uniform scale,
  so the stretch reaches every part.
- *One bridge per crossing.* The road code runs once per cell side, so it would place several. The bridge is added
  only from one chosen side relative to the river (straight river: the side after the incoming river; bend: the
  middle side of the outer curve), and only if a road exists on the far side too.
- *A special feature is an index per cell, 0 for none.* One model, at the warped centre, turned by the hash.
- *Precedence rules, enforced at edit time and at build time.* A river beats a special (cannot set one on a river
  cell; adding a river clears it, on both cells). A special beats roads (setting it removes the cell's roads; a
  road cannot be added to or from a special cell). A special suppresses the small features of its cell. Water
  suppresses both.

**Traps the author hit**

- Towers on slopes were cut by the sloped wall. Fix: level corners only.
- Tower feet and wall feet floated where the two sides differ in height. Fix: extend the foundation 1 unit into
  the ground and make the wall 1 unit taller.
- A bridge of fixed length was too short or too long, because the noise moves the road centres. Fix: stretch it;
  modest stretching looks better than a bridge that misses its road.
- One bridge per cell side. Fix: choose one side; require roads on both banks.
- Large features floated over rivers, sat on roads and overlapped small features. Fix: the precedence rules.

**For us**

- Bridges: **already, by structure.** We bridge where the one path crosses a water line, found by the line passing
  the hex centre or by intersecting the path with the line (`layout/path/crossings.rs` `bridge_on_line`; tiles README,
  decisions: "Two mechanisms for bridges"). One path means one bridge per crossing with no de-duplication rule. The drawn
  bridge is as long as the water it spans plus 2.5 m (`svg/layers.rs` line 575, `BRIDGE_OVERHANG` in `svg/palette.rs`),
  which is the tutorial's stretch computed from the water instead of the road. When a modelled bridge stands in the
  app: give it a design length and stretch only along its length, under a uniform-scale root. My suggestion beyond
  the page: model the two ends apart from the deck, so only the deck stretches.
- Towers by hash at corners: **could use later** for gate posts or stiles along hedges; we already place things on
  lines at fixed steps (`scatter/row.rs`, willows every 7 m; reeds by world cell).
- Special features: **later.** "No placed things: no camp, mill, pumping station" is a known gap (tiles README), and
  placing models is left out for now (`docs/map-creation-plan.md`, "Not in this plan"). A mill per tile would be a third
  thing per tile besides kind and mark, so it would change the text form and the share code's 7 bits per tile (a new
  format version that refuses the old one). Take the precedence rules with it: decide them in the generator, at build
  time, so a hand-written map cannot reach a bad state.

## [Part 12: Saving and Loading](https://catlikecoding.com/unity/tutorials/hex-map/part-12/)

**What it builds.** A binary map file. The cell's colour becomes a terrain type index, then every cell writes
its editable values in a fixed order. The record shrinks from 45 to 11 bytes per cell, and a version number
goes in front.

**Ideas worth keeping**

- *Store the source, not what is derived.* Save the elevation level, not the vertical position; the terrain type,
  not its colour. Then a change of style or scale later does not invalidate files.
- *What one cell stores (final form, 11 bytes):* terrain type, elevation, water level, urban, farm and plant level,
  special index (one byte each); walled (one byte); incoming river and outgoing river (one byte each: 0 for none,
  otherwise 128 + direction 0 to 5, so the top bit says "present"); roads (one byte, bit i set for a road through
  side i, `flags |= 1 << i`, read back with `flags & (1 << i)`). Map of 300 cells: 13,500 bytes, then 5,400, 4,800, 3,300.
- *Binary or text is a trade.* Text is readable, editable and easy to share; binary is small and fast, which the
  author wants for saving large maps every turn.
- *Loading writes the fields, not the setters.* Setters refresh and validate on each change; the loader writes the
  values, then refreshes every chunk once.
- *A header from the first file on.* One integer, 0, before the cells. Without it the first bytes would be the first
  cell's data and no later reader could tell versions apart. A reader refuses a header it does not know.

**Traps the author hit**

- Loading the elevation into the field skipped the code that moves the cell to its height, so loaded cells stayed
  flat. Fix: pull that code out of the setter into one function called by both the setter and the loader.
- Shrinking the integers to bytes made earlier files unreadable without an error: reading fewer bytes per cell
  misaligns everything after; reading more runs off the end. So the header must exist before anyone has files.
- Files hold a lock while open; a forgotten close locks out the next save. Fix: a scope that always closes (in Rust,
  dropping the file does this).

**For us**

- Source, not derived: **we already do this, further.** A tile stores only a kind and perhaps a mark; rivers, roads,
  walls and trees are all derived from the neighbours (tiles README, "The model"). The text form is 2 or 3 characters
  a tile, so a 44 x 36 map is a few kilobytes. Size is not our problem; the layout time is.
- Validation: **ours is stricter.** `TileMap::parse` refuses bad tokens in plain words, and the app refuses a file that
  does not read instead of falling back to the start (`crates/map-app` README, "A map file that exists and does not read
  is an error"). No setter side effects exist to forget: every load lays the map out from nothing.
- Versions: **the share code has them, the `.map` text has none.** The code carries a format version and
  `START_VERSION` and refuses others, with no old readers (tiles README, "The share code"), which is the tutorial's
  header without its compatibility branch. The text form is self-describing (two-letter codes), so it cannot silently
  misalign as bytes do; it can only be misread if a code is renamed or reused. As far as I saw, only uniqueness of
  codes is tested (`kinds/mod.rs`); a frozen list as for the share code would close that.
- Bit packing: **already** in the share code (`share/bits.rs`: nibble varints, 5 + 2 bits per changed tile, a CRC).
- **A gap the tutorial shares and we should not keep:** the hash seed is not in the file. In the tutorial it is a
  constant in the scene. In our app the layout seed is `--seed`, default 1 (`crates/map-app/src/command_line.rs`
  lines 34 and 136), and the `.map` file is the text form alone (`crates/map-app/src/map_file.rs` line 34 writes
  `TileMap::to_string`, which has no seed: `crates/tiles/src/api.rs` lines 236 to 274). A map saved from the start of
  seed 7 and opened with `--file` alone is laid out with seed 1: every tree, pool, reed and warp moves. The share code
  has the same gap and says so (tiles README, "Known gaps"); the map app's README does not mention it for files.

## [Part 13: Managing Maps](https://catlikecoding.com/unity/tutorials/hex-map/part-13/)

**What it builds.** New maps of three sizes from a menu, the map size in the file (format version 1), and a
save/load menu with a list of map files, a name field and delete.

**Ideas worth keeping**

- *Size in cells, not chunks.* The map is asked for in cells; chunks follow by division. The chunk size can then
  change without changing any map. Sizes must be positive multiples of the chunk size (5 x 5). Small 20 x 15,
  medium 40 x 30, large 80 x 60.
- *Creation can fail, and says so.* Making a map returns whether it worked, so a load of a bad size stops
  instead of reading cells into the wrong grid.
- *Size goes before the cells* in the file. Loading reads the size, makes a map of it, then reads the cells. If the
  size equals the current map, the old cells are overwritten in place instead of rebuilt.
- *The camera is clamped again* after a new or loaded map, because a smaller map can leave it outside. Bounds:
  `x_max = (columns - 0.5) x 2 x inner radius`, `z_max = (rows - 1) x 1.5 x outer radius`.
- *File list:* every `*.map` in the save folder, sorted by name (the system gives no order), names without the
  extension, filled again each time the menu opens. Load refuses a missing file; delete ignores one.
- *The name field becomes a path.* The page notes that a name with a path separator could write anywhere; it suggests
  restricting the characters.

**Traps the author hit**

- New maps were drawn on top of the old ones. Fix: destroy the old chunks first.
- Sizes that are not multiples of the chunk size gave too few chunks (integer division). Fix: refuse them.
- The camera stayed outside a smaller map until it was moved. Fix: re-clamp after every new or loaded map.
- Version 0 files have no size. The author raises the version to 1 and then reads version 0 as 20 x 15: a
  compatibility branch, which our house rule would not take.

**For us**

- Chunks independent of the map: **we already do better.** Our pieces are 128 m squares fixed to the world, whatever
  the map (tiles README, "What a piece is"), and a map is any set of tiles placed anywhere, growing in every direction.
  No size rule, nothing to divide.
- Size in the file: **not needed.** The text form says where every tile is (`at <row> <column>` and one line per row).
- Rebuild in place when the size matches: **already, by fingerprints.** The app redraws only the pieces whose
  fingerprint changed (`crates/map-app` README, "A chunk is a `Piece`"), which covers opening another map too.
- Camera after a map change: **could use when the app can open or start a map itself.** There is no new-start
  command and no save-as yet (`crates/map-app` README, "Known gaps"). When there is, re-fit the view to the new page
  (`extent.rs`), since only the first page fits the view today.
- Names and paths: **already** for the control surface (`--read-root`, `--write-root`, whole folder names, links
  followed: `crates/map-app` README, "Ways to start it"). An in-app save-as should take the same rule.
- Sorted listing: **a general rule we keep** (the output must not depend on the order the system gives).

**For bigger maps (all five pages).** Every feature in the tutorial reads only its own cell, the cell across an edge,
or the three cells at a corner. So the author can mark each edit with its reach: density levels refresh the cell's
own chunk only, walls and terrain type the neighbours' too. Our layout has unbounded parts: smoothed borders over
about a tile, the one path over the whole map, the flow over a whole network, reeds walked from a line's start (tiles
README, "Known gaps" of the pieces). So one edit on 1584 tiles costs about a second of whole-map layout (`crates/map-app`
README, "The edit is the generator's"). To grow, write down the reach of each layout step (own tile, neighbours, a
bounded radius, unbounded), as the tutorial does per property. Then an incremental layout knows what to redo.

## Top picks from these pages

- **Put the layout seed in the `.map` file** (a `seed <n>` line like `at`). Today a saved map reopened without the
  same `--seed` moves every tree, pool and reed (see part 12, "For us").
- **Write down the reach of each layout step.** This is the tutorial's own-cell versus neighbours refresh split,
  applied to our steps. It is the first step towards the incremental layout that bigger maps need.
- **For standing hedges and fences: warp the skeleton, then build the solid, and sink the foot on the low side.**
  That gives even thickness, nothing floating, gaps and caps at gates, and a joint piece at junctions. It is the
  next 3D gap after trees.
- **Keep density monotone if density ever becomes per tile.** Use cumulative thresholds over one hash per spot, so
  raising a level only upgrades and adds, and never moves what is there.
- **One salt per scatter layer.** It makes pools and trees independent on the bog, as the tutorial gives each
  feature type its own hash value.
- **When placed things come, decide precedence in the generator** (river beats landmark beats path beats small
  scatter), so no map text can reach a bad state.
