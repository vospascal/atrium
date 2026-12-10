# Hex Map lessons 5: generating land, regions and erosion, the water cycle, biomes and rivers, wrapping

Covers Catlike Coding's Hex Map parts 23 to 27 (Jasper Flick, Unity and C#): the procedural map generator and the
east-west wrapping that ends the series. Read in full from the page text on 2026-12-10, checked against our code.

A note on scale before anything else. The tutorial's map is a continent or a planet: one cell is tens of
kilometres, and "temperature by latitude" or "rain shadow behind mountains" are real at that size. Our tile is
29.44 m from centre to centre (`SPACING`, `crates/tiles/src/hex.rs`), so the 30 by 26 start map is about 0.9 km by
0.66 km. Rain on a field of one kilometre is the same everywhere; a 10 m dune cools the air by under a tenth of a
degree. So most of the climate *ideas* below are kept for their method, and each "For us" says what plays the same
role at the scale of a Dutch polder, where centimetres of height above the water decide what grows.

Pascal, 2026-12-10, on parts 25, 26 and 27: they "don't apply now but can if maps are bigger". So where a "For us"
below says a thing does not apply, read it as: not at this size. "If the map grows" says at what size each does.

## [Part 23: Generating Land](https://catlikecoding.com/unity/tutorials/hex-map/part-23/)

**What it builds.** A generator object, kept apart from the grid, that fills a new map: the world starts as ocean,
and blobs of cells ("chunks") are raised or sunk until a chosen share of the map is land. Height comes from chunks
overlapping, and the same seed with the same settings gives the same map again.

**Ideas worth keeping**

- **A chunk is a search from a random cell, not a set of random cells.** Picking cells at random scatters them and can
  pick one twice. Instead the generator reuses its pathfinding priority queue:
  1. Pick a random first cell; it is the chunk's centre. Give it priority 0 and put it in the frontier.
  2. Take the cell with the lowest priority from the frontier, change it (raise or sink), count it.
  3. Put each neighbour that has not been queued in this search into the frontier, with priority
     `distance(neighbour, centre) + jitter`, where `jitter` is 1 with probability `jitterProbability` and 0 otherwise.
  4. Stop when the chunk has its size or the frontier is empty; empty the frontier.
  A search phase number per cell, raised by one per search, says "already queued" without clearing anything.
- **Why the jitter is 0 or 1 and why 0.5 is its maximum.** Priority by distance alone grows a perfect hexagon. Adding
  1 to some cells delays them by one ring, so the outline frays. Adding the same amount to every cell changes
  nothing, so a probability `p` and `1 - p` give the same kind of map; 0.5 is the most ragged. Larger jitter values
  than 1 turn chunks into ribbons. Tunable `jitterProbability`, range 0 to 0.5, default 0.25.
- **Without a centre the search draws a line.** Before distance was in the priority, every cell had priority 0, the
  queue returned them in insertion order and the chunk crawled north-west in a straight line until it hit the edge.
- **Chunk size is random in a range**: `chunkSizeMin` and `chunkSizeMax`, each 20 to 200, defaults 30 and 100.
- **A land budget instead of a chunk count.** Chunks overlap by any amount, so a count of chunks says little about the
  land. The budget is `round(cellCount * landPercentage / 100)` (`landPercentage` 5 to 95, default 50). A raise spends
  one unit only when a cell crosses the water surface from below; the search stops at once when the budget hits 0,
  so the land share is exact. The loop raises chunks until the budget is spent.
- **Height is the stack of chunks.** Each raise adds to the cell's elevation; terrain is first shown as elevation
  bands so the stacking can be seen. A water level (1 to 5, default 3) means a cell must be pushed up `waterLevel`
  times before it is land, so a high water level needs more overlap, which makes coasts more erratic and mountains
  more common: the same effect as small chunks.
- **High-rise chunks**: with `highRiseProbability` (0 to 1, default 0.25) a chunk raises by 2 instead of 1, which makes
  long cliff lines (a step of 2 is a cliff in this series). Because a cell can now jump past the water level, "became
  land" is tested as "was below, is now at or above".
- **Sinking**: with `sinkProbability` (0 to 0.4, default 0.2) a chunk sinks instead, by 1 or 2. A sunk land cell gives
  its unit back to the budget. The cap of 0.4 keeps sinking rarer than raising, or the budget may never be spent.
  Sinking is what breaks up the round blobs into bays and channels.
- **Elevation limits as obstacles, not clamps**: `elevationMinimum` (-4 to 0, default -2) and `elevationMaximum` (6 to
  10, default 8). A cell that would pass the limit is skipped *and its neighbours are not queued*, so the chunk grows
  round a peak instead of piling onto it.
- **Reproducible maps**: save the global random state, seed it, generate, restore it, so nothing else that uses the
  random source is disturbed. A new random seed is the old random number mixed (exclusive or) with the clock's ticks
  and the run time, then masked to be positive. A "use fixed seed" switch regenerates the shown seed.

**Traps the author hit**

- Searching during generation advanced the cells' search phase past the grid's own counter and would have broken
  unit pathfinding; the fix is to reset every cell's phase to 0 when generation ends.
- With water level 3 the map had far too little land, because the budget still assumed the surface was at 1.
- Negative elevation was stored as a byte and came back as a huge height; it is now stored plus 127, with a new file
  version that subtracts it again on load.
- An off-by-two in the chunk size (an exclusive upper bound with `- 1` instead of `+ 1`) is left in on purpose so that
  the screenshots stay valid.
- A seed reproduces a map only together with every setting and the map size: a small change of one probability gives
  a completely different map, because everything draws from one random stream.

**For us**

- *Chunk growth*: we grow patches differently. `crates/tiles/src/arrange/grow.rs` (`next_to`) takes a free neighbour
  of the patch with the most (or, by the kind's `clump` chance, the least) hexes of its own kind around it;
  `arrange/calm.rs` starts a patch at a "corner" of the free ground (fewest free neighbours, in the smallest free
  region that fits) and refuses a hex that would cut the free ground in two. The tutorial's centre-distance priority
  with jitter makes roundish, ragged blobs from a random centre; ours makes patches that fill the room left between
  lines. Ours is the right rule for a board that is mostly full, theirs for an empty ocean. Could use now: the
  distance-plus-jitter search is a better way to make the groups of raised tiles in `arrange/lift.rs` than its
  "neighbour of one already marked with chance 0.75", if hills should be blobs and not walks.
- *Several levels of raising* is open in `docs/map-creation-plan.md` ("more than one level of raising"). The stacking
  rule (each chunk adds a level, a cap that the chunk grows round) is a ready answer for a generator; but our hills
  are a smooth function that saturates where hills overlap (`layout/height/hills.rs`, README "The model"), so stacking
  would need a level count per tile in `Lift`, not more chunks. At our scale a Dutch rise of several levels is a push
  moraine or a high dune ridge; those are tens of metres and kilometres long, bigger than a start map.
- *The budget*: our arranger already takes exact counts per kind (`Picks`), and the start map works in belts and
  shares, so a land budget is not needed. What we lack is the second half: the tutorial reports the budget it failed
  to spend (part 24); see there.
- *Seeds*: we already do better. `crates/tiles/src/start/noise.rs` (lines 18 to 21) gives each rule its own salted
  stream (`Dice::new(seed, salt)`) and world-fixed value noise (`random::value_noise`), so one rule drawing one more
  value moves nothing else. The tutorial's single stream is exactly the "everything changes" trap it warns about. Our
  share code fixes "the settings must match" by carrying `START_VERSION` and refusing other versions; the tutorial's
  load code keeps reading old file versions, which our no-compatibility rule forbids.

## [Part 24: Regions and Erosion](https://catlikecoding.com/unity/tutorials/hex-map/part-24/)

**What it builds.** A water border round the map, a split of the map into one to four regions where land may start,
a guard against settings that can never be met, and erosion that wears cliffs into slopes while keeping the amount of
land roughly the same.

**Ideas worth keeping**

- **Constrain where a chunk starts, not where it may grow.** A border of `mapBorderX` and `mapBorderZ` cells (each 0
  to 10, default 5) narrows the range the random first cell is drawn from. Chunks may still grow into the border, so
  the coast is natural and not cut off along a line.
- **How far a chunk reaches**: an unjittered chunk is a hexagon, and a hexagon of radius r holds `3r^2 + 3r + 1` cells
  (six triangles of `1 + 2 + ... + r` cells round the centre). Radius 5 is 91 cells, below the default maximum chunk of
  100, so a border of 5 can be crossed; radius 8 is 217. To be sure land never reaches the edge, keep
  `chunkSizeMax < 3b^2 + 3b + 1` for a border b.
- **A smaller start area with the same land share makes one big continent** ("Pangea"); too high a share then fills
  the area and the continent looks rectangular.
- **The guard**: with a border, a high land share may be impossible, and the raise loop would never end. Detecting
  it ahead is not possible, so the loop stops after 10,000 rounds and logs how much budget was left. Such a map is
  still valid and still varied, because full cells block growth and sinking keeps adding shapes.
- **Regions**: a list of rectangles where chunks may start. Each round of the land loop visits every region once and
  raises (or, for all regions together, sinks) a chunk there, so land is shared evenly; the loop returns the moment the
  budget reaches 0, even in the middle of a round.
  1. One region: the map less its borders.
  2. Two: split at half the width or half the height (a coin decides), each side pulled back by `regionBorder` (0 to
     10, default 5) from the split line, so the gap between regions is twice the region border.
  3. Three: thirds of the width only (thirds of the height are too thin).
  4. Four: the four quarters.
  The author says plainly that straight splits show, and that irregular, overlapping or unequal regions, or different
  settings per region (a continent and an archipelago), are all possible.
- **Erosion moves height, it does not delete it.**
  1. A cell is *erodible* if a neighbour is at least two levels below it (a cliff).
  2. Collect every erodible cell. The target is to keep `floor(count * (100 - erosionPercentage) / 100)` of them
     (`erosionPercentage` 0 to 100, default 50; 100 means "no cliff is left").
  3. While the list is longer than the target: pick a random erodible cell, pick one of its cliff-bottom neighbours at
     random, lower the cell by 1 and raise that neighbour by 1.
  4. Bookkeeping, only round the change: remove the cell from the list if it is no longer erodible (swap with the last
     entry and drop the last, order does not matter); a neighbour of the lowered cell that is now exactly two above it
     joins the list; the raised target joins if it is now erodible; a neighbour of the target that is now exactly one
     above it has lost its cliff and leaves the list.
- **What erosion does not change**: the topology. Land masses stay joined or apart; only thin links and tiny islands
  can change. So four eroded regions are still four continents.

**Traps the author hit**

- Lowering a cell once does not make it non-erodible, so removing every visited cell under-eroded; keep it until it is
  done.
- Lowering a cell can make its neighbours erodible, so the list can grow: without adding them, 100 percent left cliffs.
- Lowering without raising a neighbour ate a large share of the land; moving the level to the cliff bottom conserves
  the total height, but the land share then drifts by a few percent either way, more with more erosion.
- The optimisations change the result slightly, because the target cell is added to the list at another moment.

**For us**

- *Borders and regions*: our start map is already a partition, and a richer one: `crates/tiles/src/start/belts.rs`
  lays north-south belts (sea, beach, foredune, dune valley, wood belt, polders, sand country), and every place keeps
  a clearance from the rim and from what was laid before (`start/stream.rs` keeps 1 and 1.5 tiles from the polders and
  the east rim; `start/places.rs` keeps a spacing from everything). The tutorial's lesson that fits us: *constrain
  the start, let the growth spill over*, which avoids a straight edge where a belt ends. Our belts already blend by
  noise in places (dune lee heath or sand by noise, `start/dunes.rs`).
- *The guard and the report*: `start/places.rs` gives each place 100 tries (`TRIES`, line 35) and leaves it out
  silently; the README counts how often (16 of 40 small maps have no orchard). I found no report of a left-out place
  in `start/` or `arrange/`. Could use now: the start map's summary should say which places it could not lay, as the
  tutorial logs the unspent budget. A person who shares a code then knows what the seed lacks.
- *Erosion*: does not fit as it stands. Our height is a continuous function in metres, and its steps are already
  smoothed by the border pull and the saturating hills; there are no integer cliffs to wear down. Two parts carry
  over. (1) If marks get several levels, "no step of two levels between neighbours" is the same as the tutorial's
  erosion at 100 percent and can be enforced with its work-list. (2) The work-list itself (a list of cells that break
  a local rule, swap-remove, re-check only the neighbours of what changed) is the general shape of "the layout by
  search from the changed tile", step (b) of the plan in `docs/map-creation-plan.md`.
- *Regions for growth*: at our scale a region is a polder, the land one water board keeps at one water level, bounded
  by dikes and its main canal. See "If the map grows".

## [Part 25: Water Cycle](https://catlikecoding.com/unity/tutorials/hex-map/part-25/)

**What it builds.** A debug mode of the terrain shader that shows one number per cell, then a small water-cycle
simulation on the cells, run during generation only: water evaporates into clouds, the wind carries the clouds,
rain falls, water runs downhill and spreads over level ground, and high ground squeezes clouds out (rain shadows).
The resulting moisture picks the terrain.

**Ideas worth keeping**

- **Show the number before tuning it.** A toggle on the terrain material shows a per-cell value in 0 to 1 as grey,
  read from a spare channel of the cell data texture and interpolated between cells like the terrain. The value is
  stored as a byte up to 254, because 255 already means "visibility in transition" in that channel.
- **Climate data lives in the generator, not in the cell**: a list of `(clouds, moisture)` per cell, thrown away
  after generation.
- **One cycle for one cell**, in this order (all factors are 0 to 1):
  1. *Evaporation*. Water cell: moisture is set to 1 and `clouds += evaporationFactor`. Land cell:
     `e = moisture * evaporationFactor`, `moisture -= e`, `clouds += e`. Default `evaporationFactor` 0.5.
  2. *Precipitation*. `p = clouds * precipitationFactor`, `clouds -= p`, `moisture += p`. Default 0.25.
  3. *Altitude cap*. `cloudMaximum = 1 - viewElevation / (elevationMaximum + 1)` (the "+ 1" lets a little cloud over
     the highest cells); clouds above it fall at once as moisture. This alone makes rain shadows.
  4. *Dispersal by wind*. `d = clouds / (5 + windStrength)`. The neighbour downwind (opposite the direction the wind
     comes from) gets `d * windStrength`, the other five get `d` each, and the cell keeps no cloud. With strength 1
     this is an even sixth each. Wind direction default north-west, strength 1 to 10, default 4.
  5. *Runoff and seepage*. `r = moisture * runoffFactor / 6` and `s = moisture * seepageFactor / 6`. For each
     neighbour lower in *view* elevation (the water surface, if any, else the ground), move `r` to it; for each at the
     same view elevation, move `s`. Defaults 0.25 and 0.125.
  6. The cell's remaining moisture is added to its own next value, capped at 1.
- **Two buffers.** Every write goes to a "next" list; the cell's current entry is cleared; after all cells, the lists
  swap. So the result does not depend on the order cells are visited in.
- **40 cycles**, a fixed number. The first list starts with `startingMoisture` (0 to 1, default 0.1) so a map with
  much land does not come out dry; the second starts at 0.
- **A partial cycle, on purpose.** Water bodies never run dry: they are an endless source, and water is lost only at
  the map edge, where a neighbour is missing. The longer it runs, the more water is in the air; the cycle count is a
  tunable in disguise.
- **Moisture to terrain**: five even bands looked wrong; thresholds 0.05, 0.12, 0.28 and 0.85 (desert, sand, stone,
  grass, mud) looked natural. Water cells are mud.

**Traps the author hit**

- In-place updates in row order carried clouds across the whole map to the north-east in one cycle, but only one step
  south-west; it hid over 40 cycles except at the edges. The two-buffer swap fixes it.
- Runoff by ground height drained the coast dry into the sea; using the view elevation, so that a shore cell is level
  with the water and not above it, keeps coasts wet.
- Without moisture evaporating again from land, clouds died a few cells inland; land evaporation lets them travel.
- Precipitation that removed water instead of storing it as moisture made the land black again.
- Unit movement overwrites the debug channel; acceptable because it is for generation only.

**For us**

- *The debug view*: we do this already and more. `D` in the map app steps through views of what the water shader is
  given (depth, flow, kind, sea, wetness, filled, shelter, slope, phase and more; `crates/map-app/README.md`, "Debug
  views of the water"). The tutorial's caution about a shared channel holds for us: the water field is four
  channels, and "kind" and "fill" are already approximate because of it (`docs/work-queue.md`, line 102).
- *Two buffers*: we already decide from the state before a round in the layout: the ground of a line hex's sides is
  settled "by rounds of votes", and all sides of a round are decided from the state before it (`crates/tiles/README.md`,
  "The model"). Keep that rule for any new field computed by neighbours.
- *The order trap, turned into a tool*: our shelter map (`crates/map-app/src/shelter.rs`, `swept`) is the same
  physics as the wind carrying clouds, with land as the cloud maximum of 0: it carries "open sea" downwind and stops
  it at land. It does it in one pass per direction by visiting lines from the upwind side first, so each line reads a
  finished one. That is the in-place ordering the tutorial had to undo, used on purpose: for pure transport with no
  spreading, an upwind sweep gives in one pass what 40 cycles approach. For spreading (seepage), the tutorial's two
  buffers are needed.
- *The water cycle at one kilometre*. Pascal, 2026-12-10: "Water cycle can work in 1 km as well why not?" It can.
  The page's cycle has two halves. The ground half (steps 1, 5 and 6: water lands, runs to lower ground, spreads
  over level ground, evaporates again, and open water is an endless source) is field-scale hydrology and is real
  on one kilometre; it runs as written, on two buffers. The air half (steps 2 to 4: clouds carried by the wind and
  squeezed out by high ground) gives the same answer everywhere on a map this small, because a kilometre of flat
  land does not change the rain; there it reduces to one number for the map, or to a thing in time: a shower that
  comes in on the wind, crosses the map in minutes and wets it, after which the ground drains and dries over hours
  and days. In a polder the cycle then has a Dutch end the page lacks: field to ditch, ditch to the main canal by a
  mill or a pump, canal to the river, river to the sea.
  What varies over a Dutch kilometre, and could be computed this way on our tiles:
  - **Wetness of the ground, from height above the water in centimetres.** What decides whether a field is wet is how
    far its surface stands above the water in the nearest ditch (the polder's water level), not the rain. A derived
    wetness per tile (or per sixth) could be: open water and its banks are sources at 1, runoff goes to lower ground
    and "seepage" spreads over level ground, as in steps 5 and 6, and the result falls with the height above the
    local water level. Our heights are in metres with levels per kind (pasture 0.5, damp 0.4, carr 0.12, sand 3.0;
    `crates/tiles/src/kinds/`), so the input is there. Not built: nothing in `crates/tiles` computes a ground wetness
    (the map app's "wetness" channel is water only: 0 on land, 1 plus the sea's share on water).
  - **Seepage in the Dutch sense (kwel) is not the tutorial's seepage.** The tutorial's seepage is water spreading
    sideways over level ground. Kwel is groundwater pushed up behind a dike by the higher water outside it, which
    makes a wet strip on the polder side. In our start map this is the land just behind the river dike, where the
    wiel already stands (`start/places.rs`). A "source" term for tiles within a few tiles behind a dike that holds
    back higher water would give it.
  - **Where the water comes from**: rain is one number for the map (the Dutch mean is about 850 mm a year, with
    roughly 550 to 600 mm evaporating; to be checked against KNMI before use); the rest is boundary water: the sea,
    the river from outside the map, the tide in the marsh creeks, and seepage. The tutorial's "water bodies are an
    endless source" is the right model for that: the outside water is a fixed level, not a store.
  - **Exposure to the sea wind**: salt spray and wind from the south-west shape the dune vegetation (bare foredune,
    grey dune, scrub, then wood in the lee). The shelter sweep already answers "how much open sea gets here" on water;
    carried a few hundred metres onto land with a decay it would be an exposure layer for what grows on the dunes.
    It belongs in the generator if it should shape the drawing, in the app if only the look reads it.

## [Part 26: Biomes and Rivers](https://catlikecoding.com/unity/tutorials/hex-map/part-26/)

**What it builds.** Rivers placed after the water cycle, starting high and wet and walking downhill, with lakes where
they get stuck; a temperature per cell from latitude, height and noise; and a 4 by 4 biome table of temperature
against moisture that sets each cell's terrain and plant level, with a few rules on top (rock deserts, snow caps,
plants along rivers, a varied sea floor).

**Ideas worth keeping**

- **River origin weight**: `w = moisture * (elevation - waterLevel) / (elevationMaximum - waterLevel)`, high and wet.
- **Weighted choice by copies.** A properly weighted pick is replaced by a list in which a land cell appears once if
  `w > 0.25`, twice if `w > 0.5` and four times if `w > 0.75`. Pick a random entry and swap-remove it; a cell drawn
  again is skipped by the checks below.
- **River budget**: `round(landCells * riverPercentage / 100)` river cells (`riverPercentage` 0 to 20, default 10).
  `landCells` is the land budget less what the land loop failed to spend. Each river's length is subtracted. A
  warning is logged if it is not used up; the maximum of 20 is kept low because candidates run out.
- **An origin is valid** if it has no river and no neighbour has a river or is under water: this spreads rivers out
  and avoids one-step rivers at the coast.
- **The walk**, from the origin, until it reaches water:
  1. Look at every neighbour; note the lowest neighbour elevation.
  2. Skip a neighbour that is the origin or already has a river coming in, and one that is higher.
  3. If a neighbour has a river going out (the start of an older river) and is not higher, flow into it and stop: two
     short rivers become one long one.
  4. Otherwise give each remaining direction weight 1, plus 3 if it goes downhill, plus 1 if it is not a sharp turn
     (120 degrees from the last direction; at the origin every direction gets this). So downhill and gentle is 5,
     downhill and sharp 4, level and gentle 2, level and sharp 1. Pick by weight.
  5. If nothing is left: at the origin, there is no river. Otherwise, if every neighbour is at least as high, make a
     one-cell lake: set the cell's water level to the lowest neighbour's elevation, and if that equals the cell's own,
     lower the cell by one. End the river.
  6. After each step, where all neighbours are at least as high, make an extra lake with `extraLakeProbability`
     (0 to 1, default 0.25): water level to the cell's elevation, the cell one lower. The river then runs through it.
- **Lakes above sea level** follow from this: a cell's water level is its own, not the map's.
- **Temperature**:
  1. `latitude = z / rows`. Both hemispheres: double it and fold anything above 1 back (`2 - latitude`); north only:
     `1 - latitude`.
  2. `T = lerp(lowTemperature, highTemperature, latitude)`, both 0 to 1, defaults 0 and 1, unclamped, so a cold equator
     is possible.
  3. Height: `T *= 1 - (viewElevation - waterLevel) / (elevationMaximum - waterLevel + 1)`.
  4. Jitter: `T += (noise(position * 0.1) * 2 - 1) * temperatureJitter` (default 0.1), with one of the noise texture's
     four channels chosen at random per map, so the jitter differs per map without a new texture.
- **The biome table.** Temperature bands at 0.1, 0.3, 0.6 and moisture bands at 0.12, 0.28, 0.85 give an index
  `t * 4 + m` into a table of (terrain, plant level). The driest column is desert at every temperature; the coldest
  row is snow, the next tundra (mud), the two warm rows grass. Plants grow with warmth and wetness: none in the coldest
  row or the driest column, up to level 3 in the warmest, wettest corner.
- **Rules on top of the table**, in order: desert sand at or above `elevationMaximum - (elevationMaximum -
  waterLevel) / 2` becomes rock; any other land at the maximum elevation becomes snow; snow has no plants; a cell
  with a river gets one plant level more, up to 3.
- **The sea floor**, by elevation: river lakes above sea level and the shallow ring one below the water get grass,
  negative elevation rock, the rest mud. The shallow ring is refined by counting its land neighbours: more than three
  land neighbours is an inlet (grass); otherwise any cliff to land makes it rock, any slope to land makes it a beach
  (sand); none, shallow sea (grass). Green underwater cells in the coldest band become mud.

**Traps the author hit**

- Random directions gave broken river pieces, overwrote older rivers and could step off the map.
- Uphill steps were silently refused by the river code, which left gaps; uphill directions had to be excluded.
- Zigzag rivers looked wrong until sharp turns got less weight.
- Good origins cluster, so rivers came in bunches and some were one step long; the neighbour check spreads them.
- Lakes of more than one cell were left out deliberately: they allow loops, where a river leaves a lake and comes back
  into it, and river beds along a lake's bottom.
- A rare wrong flow at a river's end at the shore (an estuary drawn the wrong way after a reversed river) was fixed by
  also checking that the cell has an incoming river.

**For us**

- *Our rivers are planned, not walked.* The start map's river is a curve through seeded knots eased by a smoothstep
  (`start/river.rs`), and its stream is a walk from the rim toward the river that keeps its heading with chance 0.6
  (`start/stream.rs`, `KEEP_HEADING`). The arranger's line walks keep heading with 0.85 for straight kinds and turn
  freely for winding ones (README, "Arranging"). Our walks have a goal (the river) instead of a slope, which is right on
  flat land, where water goes where people dug it. Could use now: the tutorial's two weights (prefer the way down,
  penalise 120 degree turns) are a better momentum rule for the winding stream than one keep-heading chance.
- *Merging into an older line* answers a known gap: arranged maps never join two lines of one family, so `--pick` cannot
  make a ditch that runs up to a canal (`crates/tiles/README.md`, lines 1999 to 2001). The tutorial's rule (a walk that
  reaches the start of an older line flows into it and stops) is the shape of the fix: let a narrow walk end beside a
  wider line of its family, which the layout already joins as a feeder.
- *A lake where a walk ends* we already do: ponds and open water start beside the end of a water line
  (`arrange/grow.rs`, `Start::BesideWaterEnd`). In the Dutch sand country, a stream with no way out ends in a pool in a
  hollow (a ven), which is that rule.
- *Water at its own level per cell* is the tutorial's quiet big idea for us. Our known gap says all inland water stands
  at 0 (`crates/tiles/README.md`, lines 2011 to 2016), which is why hills make way for water and why flow has no gradient
  (the flow decision, around line 1568). In a real polder, levels differ by decimetres: the main canal (boezem) stands
  above the polder ditches, the river and the sea above the land behind the dike. A water level per region of water,
  set from the kind and the polder it lies in, would give flow a real direction, let a hill run to the water's edge,
  and give seepage its cause. The tutorial shows the data model is one number per cell.
- *Temperature by latitude* does not apply at this size: our map spans a minute of latitude, and the rule needs a
  map that spans degrees. Height cools air by about 6.5
  degrees per kilometre, so a 20 m dune is 0.13 degrees cooler: nothing. What is real at our scale is the *slope's
  aspect*: a dune slope facing north stays cooler and damper than one facing south, and the plants differ (to be
  sourced before use). Our height function gives the aspect at every point.
- *The biome table* fits, re-read: the person chooses the kind by hand, so the table does not choose the kind; it
  chooses **what grows by itself inside a kind**. A table indexed by bands of derived layers (wetness from height above
  the water, salt or exposure from the sea wind, perhaps aspect) could set the scatter: rushes in the wet band of a
  pasture, marram on an exposed foredune, mosses on a north slope. The clearest Dutch case is the salt marsh, where the
  zones (bare pioneer mud with glasswort, then low marsh, then high marsh) follow how often the tide floods it, that is
  the height above mean high water in decimetres. Our marsh is one kind at level 0.5 m with creeks; a zone by height
  would be a table lookup. Today `scatter` decides trees by patch depth and kind (`layout/scatter/`, README "Patch
  depth"), and reeds by distance to water: a band table would be a third input, not a replacement.
- *Plants plus one along rivers* we have in spirit: reeds follow water and the willow lane is a planted row.
- *The coast classification by counting land neighbours* fits the sea bed work: a shallow tile with many land
  neighbours is an inlet, one beside sand a beach. Our borders already say what stands where sea meets land
  (`meet.rs`, the sea dike), and sandbanks in a wide mouth are queued (`docs/map-creation-plan.md`).

## [Part 27: Wrapping](https://catlikecoding.com/unity/tutorials/hex-map/part-27/)

**What it builds.** Optional east-west wrapping (a cylinder, not a sphere or a torus): the map's columns of chunks move
to stay centred on the camera, the east and west edges become neighbours, and everything that depends on position
(distance, noise, shaders, editing, units, visibility, generation) is taught about the seam.

**Ideas worth keeping**

- **Why only east-west**: a hex grid cannot cover a sphere (the best tilings need twelve pentagons); a cylinder needs
  no exceptions, and polar regions are left unplayable. Wrapping both ways makes a torus, used by some games.
- **One number says it**: a wrap size, the map's width in cells, 0 when not wrapping. It is a static global, so code
  without a grid reference can ask; it is saved with the map (a new file version writes a flag after the size).
- **Columns of chunks**: chunks are grouped under one parent per column of chunks. The camera's column is
  `floor(x / chunkWidth)`. With `c` that column and `n` columns, columns from `c - n/2` to `c + n/2` stay at offset 0, a
  column west of that range moves by `+n * chunkWidth`, one east of it by `-n * chunkWidth`. Nothing is rebuilt;
  only parents move, and only when the camera changes column. With an even `n`, one side has one column more; harmless.
- **The camera wraps**: its x is brought back into `[0, width)` by adding or subtracting the width, then the map is
  centred on it.
- **Textures that survive a teleport**: every world-space texture scale must repeat a whole number of times per chunk
  width. The base scale is `1 / chunkWidth` (`chunkSizeX * 2 * innerRadius`, 0.00866 here); the terrain uses twice it,
  roads three times, water foam twice and waves three times, all close to the old hand-picked scales. Shared constants
  go into one shader include so the shader and the code agree.
- **Neighbours across the seam**: the last cell of a row is the west neighbour of the first; on even rows the first
  cell's south-west neighbour is the previous cell (the last of the row below); on odd rows the last cell's south-east
  neighbour is the first cell of the row below.
- **Noise across the seam**: the perturbation noise is too coarse to tile, so within the first one and a half cell
  widths the sample is blended with the sample one map width east: `t = x / cellWidth - 0.5`, `mix(eastSample,
  sample, t)`. The half-cell shift keeps the blend away from the parts of the east column that sit at negative x.
- **Coordinates normalise themselves**: on construction, the offset column `x + z/2` (integer division) is brought into
  `[0, wrapSize)` by adding or subtracting the wrap size once; once is enough because columns move at most half a map.
- **Distance**: compute the cube-coordinate distance as usual (sum of the three absolute differences, halved), and
  again with the other cell shifted one wrap size east, and if that is not shorter, west; keep the smallest.
- **Edges drawn from a neighbour's position**: a neighbour whose chunk column is more than one away from this cell's
  is across the seam; shift its position by a map width before using it (water shores, their corners).
- **The cell data texture** repeats horizontally and clamps vertically.
- **Units** become children of their column and change parent when they cross into another column; a path segment
  that crosses the seam shifts its curve's control points by a map width; turning toward a target picks the shorter
  way round.
- **Generation**: the east-west map border makes no sense on a wrapping map, so the region border is used there
  instead, and 0 where only one region (or a north-south split) touches the seam, so land may cross it.

**Traps the author hit**

- Teleported chunks shifted the textures, because UVs came from world position at scales that did not divide the
  chunk width.
- Shore edges at the seam were stretched across the whole map, because the neighbour's position was used unshifted.
- The noise cross-fade first did not match, because part of the east column lies at negative x.
- A brush at the seam was cut off and coordinates on moved chunks were wrong until coordinates normalised themselves.
- Editing at the top or bottom edge could crash: a lookup by position skipped the bounds check. Route it through the
  checked lookup.
- With wrapping and no erosion a straight seam showed in the land, because chunk growth used the unwrapped distance
  and almost never crossed. The wrapped distance fixed it.
- Features across the seam read the visibility of the wrong cell until the data texture repeated in u.
- Units stayed behind when their column moved, then ran the long way across the map, then faced the wrong way.
- Strong temperature jitter shows the cross-fade as a sudden change; acceptable only because the jitter is small.

**For us**

- *Wrapping does not apply now.* Today's map is a place, not a planet, and it grows every way (Pascal, 2026-12-09;
  maps keep their place on the grid with negative rows and columns, `crates/tiles/README.md`, "Changing a map by
  hand"). At this size a seam would also contradict "the rim is no shore": water at the rim is carried on past it
  (`Water::is_outside`). It applies once a map is a whole world that should go round; then the list above is the
  checklist, and the rim rule changes on the wrapped sides (there is no rim there to carry water past).
- *Tiling scales as a rule for world-space patterns* could be used later. Our patterns are in world metres so they run
  across chunk sides (`crates/map-app/README.md`, "Living water"). On a map of tens of kilometres, 32-bit floats in a
  shader lose millimetres and then centimetres of precision in `fract` and hashes of large coordinates. If every
  pattern's period divides a fixed length that is a whole number of chunks (a multiple of `Piece::SIDE`, 128 m), world
  coordinates can be reduced modulo that length before they reach the shader, with no seam: the tutorial's rule for a
  different reason. Lattice marks hashed by cell index need the index taken modulo the same count. Not needed at 1 km.
- *Agreement across a seam*: where the tutorial cross-fades noise over one cell, we make neighbouring chunks agree
  exactly (every sample two chunks both hold is equal in every channel, a test over 420 thousand samples; map-app
  README, "Living water"). Ours is stricter and possible because both sides are computed from the same world data.
  The cross-fade is the fallback if a field ever comes from something that cannot be made to agree.
- *A per-cell data texture for the whole map*: the tutorial keeps one texel per cell for the whole map. Ours keeps
  per-metre fields per chunk (161 by 161 for the water) and one whole-map shelter grid. See the next section. Our
  chunks never move (fixed to the world, found changed by fingerprint, `plan.rs`); what survives of the moving
  columns is re-centring the scene on the camera, a floating origin for a very large map.

## If the map grows

Where we are: start maps of 20 by 16 to 44 by 36 tiles, about 0.6 to 1.3 km across, and a hard limit of 5000 hexes in
the arranger (`MOST_HEXES`, `crates/tiles/src/arrange/mod.rs`, because it looks at every hex each time it places one).
The app draws 128 m chunks, one per `Piece`, and redraws a chunk only when its fingerprint changed. An edit on 44 by 36
waits 0.97 s, 0.92 s of it the generator's whole-map `Layout::new` and `pieces()` (map-app README, "Known gaps").

What these pages say that matters at ten or a hundred times the tiles:

- **Parts 25 to 27 as they stand, at the size where each becomes real.** They are not for a map of one kilometre,
  and they are for a bigger one (Pascal, 2026-12-10).
  - *The water cycle (25)*: its ground half works at one kilometre already (see part 25, "For us"). What a wider
    map adds is the air half in space: once the weather differs across the map (tens of kilometres and more: a
    coast that is wetter than the inland, a ridge with a dry side), clouds carried by the wind and rain that differs
    from place to place apply as written too. Our rule of published
    physics then asks for real figures in place of its factors of 0 to 1 (rain and evaporation in millimetres a
    year, a wind rose), and the wind is the one the water's waves already use.
  - *Biomes and rivers (26)*: on a generated map of that size the table chooses the kind itself, as in the page, from
    bands of wetness and warmth, and rivers are walked downhill from wet, high ground with lakes where they stop. On
    a map a person paints, the table still only proposes: it can make the start map, and the hand changes it.
    Temperature by latitude needs a map that spans degrees; temperature by height needs real relief.
  - *Wrapping (27)*: when the map is a world that goes round. One wrap size, neighbours and distance across the
    seam, world patterns whose period divides the chunk's width, and chunks shown again round the camera. Our chunks
    are fixed to the world and found by fingerprint, so showing a chunk a second time one map-width away is a draw
    with an offset, not a rebuild.
  What is ready for all three today: random streams per rule and per region, stateless noise in world coordinates,
  whole-map layers written as gather-from-neighbours on two buffers, and chunks that do not depend on the map's size.

- **Generate in regions, with region-local randomness.** The tutorial's regions are rectangles where land starts,
  visited in turn. For us the natural region is the polder (or a stretch of dune coast, or a reach of the river):
  bounded by dikes and canals, with its own water level and its own ditch axis. Our start map already plans in such
  units (two polders, each with its own ditch axis, `start/polder.rs`). To stay deterministic when regions are made
  in any order or on demand, a region's random numbers must come from `cell_hash(seed, region column, region row,
  salt)` and never from a shared stream; `crate::random` already has that shape. The tutorial's single stream would
  make region A depend on whether region B was made first.
- **What is whole-map today and would have to become local or regional.** The flow direction of every water line is a
  decision over the whole network (distance to the sea along it, README "Water runs one way"); the one walking path
  runs between the two rim hexes farthest apart; contours are joined in an order that changes when tiles are added;
  reeds are walked from a line's start; the shelter map is one grid over the whole map. The tutorial's generator
  never faces this (it runs once, then the map is fixed); ours runs again after every edit, so each of these is a
  candidate for "anchored in the world", as the pieces' README already lists.
- **Whole-map textures coarsen.** The shelter map is a 256 by 256 grid whose cell is 8 m and doubles whenever the map
  is wider than 256 cells (`crates/map-app/src/shelter.rs`, lines 31 to 34 and `Grid::of`): at 2 km the surf's shadows
  are 16 m cells, at 8 km 64 m. Because the sweep is ordered upwind, it can be made per tile of the grid in upwind order,
  each tile reading the finished edge of the tile upwind of it, at a fixed 8 m: the same trick as the tutorial's
  columns, used for data instead of meshes.
- **A per-tile data texture is cheap at any size.** One texel per hex (kind, mark, a wetness band, a shelter share)
  is 1584 texels for 44 by 36 and a million for a map of a thousand tiles a side. The tutorial reads exactly such a
  texture in its terrain shader. For us it would be the far level of detail: beyond some distance, draw tiles from that
  texture instead of reading and drawing each chunk's SVG.
- **Precision comes before wrapping**: f32 world positions are fine to about 10 km at millimetre level; beyond
  that, reduce coordinates modulo a tiling length or re-centre on the camera (Part 27). That is needed on any big
  map, wrapped or not; a landscape with a coast and an inland has two ends and does not wrap, a world does.
- **What must stay deterministic**: a start map from size, seed and `START_VERSION` (the share code depends on it);
  any derived layer (wetness, exposure, water levels) from the map and the seed alone, independent of the order
  regions or chunks are computed in, which is the tutorial's two-buffer lesson at the scale of regions.
- **Budgets with a guard and a report** (Parts 23, 24, 26): any generator that tries until a share is met needs a stop
  and must say what it did not reach. Our places stop at 100 tries but do not say so.

## Top picks from these pages

- **A water level per region of water** (Part 26, lakes above sea level): the one change that closes our "one inland
  water level" gap and gives flow a gradient, hills a true shore and seepage a cause.
- **A derived wetness layer from height above the local water** (Part 25, runoff and seepage on two buffers): cheap on
  tiles, turns our heights in metres into what a Dutch field actually is, wet or dry by decimetres.
- **A table of what grows by itself, indexed by bands of derived layers** (Part 26, the biome matrix): the hand
  chooses the kind, the bands choose the scatter inside it; salt marsh zones by height are the first case.
- **Momentum and merge rules for walks** (Part 26): weight the way on and penalise 120 degree turns for the winding
  stream, and let an arranged narrow line end into a wider one, which fixes a known gap of `--pick`.
- **Report what a start map could not lay** (Parts 23 and 24, the unspent budget warning): small, and a shared code
  then says honestly what its seed lacks.
- **Distance-plus-jitter growth for groups of marks** (Part 23): blob-shaped hills from a centre, with the elevation
  cap, if raising gets more than one level.
- **For bigger maps: an upwind sweep in tiles and a per-tile data texture** (Parts 25 and 27): keeps the shelter map at
  8 m on any map, and gives a far view that costs one texel per hex.
