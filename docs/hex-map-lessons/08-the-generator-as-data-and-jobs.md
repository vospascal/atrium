# The generator as data and jobs

Covers Catlike Coding's Hex Map 5.4.0 to 5.8: the map generator split into stages with plain inputs and outputs,
then moved stage by stage onto Unity's Burst jobs (compiled code over plain arrays, optionally on many threads).

The stages of the original generator (parts 23 to 26) are named here, not explained; see the reader of those parts.
No page of these five reports a timing. Nothing on the pages read as instructions to the reader.

## [5.4.0 New Map Generator](https://catlikecoding.com/unity/hex-map/5-4-0/)

**What it changes.** The generator is rewritten as a chain of "mock jobs": each stage becomes a plain struct that holds
exactly what it needs and has one entry point, but still runs on the main thread. A second, experimental generator is
added beside the old one, sharing one settings object, with a toggle in the new-map menu, so both can be run on the same
seed and compared. The stages are peeled off from the last to the first, and after each one the map must still be the
same.

**Ideas worth keeping**

- **A float difference is a different map.** The same seed gave different rivers in two Unity builds, because one runtime
  widened every float operation to double and narrowed it back. The rounding differs in the last place, a threshold
  somewhere flips, and the generator walks a whole other path from there. The author picks the build without that
  widening as the reference. General lesson: "same seed, same map" holds only for one arithmetic. Name the reference
  platform, and keep away from anything whose last bit is not fixed by the language (library trigonometry, fused
  multiply-add, compiler flags that reorder floats).
- **Settings as their own value.** All tunables move out of the generator into one plain settings record that both
  generators read. This is what lets the old and new code be run side by side on identical input.
- **The shape of a stage, before it is parallel.** Each stage becomes a struct of its inputs plus a static entry point
  that builds it and runs it. Two shapes:

  | shape | runs as | stages |
  |---|---|---|
  | per cell | a loop calling `execute(index)` for every cell; later a parallel job | initialize map, set terrain type |
  | whole | one call to `execute()`; later a single-threaded job | create land (with regions), erode land, create climate, create rivers |

  The per-cell shape is written as a loop first so that turning it parallel later changes how it is called, not what it
  does.
- **The resulting pipeline**, in order, with what flows between stages:

  | stage | reads | writes | randomness |
  |---|---|---|---|
  | initialize map | settings (water level) | every cell's water level | none |
  | create land | cells, settings; makes its regions itself | elevations; returns the count of land cells | yes, global stream |
  | erode land | cells, settings | elevations | yes, global stream |
  | create climate | cells (elevation), settings | a new array: clouds and moisture per cell | none |
  | create rivers | cells, climate, land count, settings | river flags; water level of extra lakes | yes, global stream |
  | set terrain type | cells, climate, settings | terrain and plant level per cell | one draw: which noise channel |

  The top-level generator is left with three things: fix the seed, make the empty map, call the stages in order. Data
  that only one stage uses (the regions, the search queue) moves inside that stage.
- **Outputs as out-values, not return values,** because the real jobs will return a handle to the running work instead.
  The general point: the stage signature is shaped for where it is going, so the call sites do not change twice.
- **Temporary lists come from a pool** and go back when the stage ends, because a stage is now created fresh per run.

**Traps the author hit**

- The old generator was not reproducible across builds (above), so "same map as before" first needed a reference build.
- Comparing in the editor uses the widening runtime, so the comparison has to be made in the other build or the
  differences accepted.
- The search queue of the land stage cannot be pooled, so it is created per run; reuse is left for later.

**For us**

- *Float reproducibility.* We already state it: `crates/tiles/README.md` "Decisions that look wrong and are right",
  "No sine, no cosine" (the start map uses only arithmetic and a square root, `start/noise.rs`), and "Known gaps" at
  line 2075 says the same bytes hold on one platform because pool circles use `sin` and `cos`. That gap understates it:
  outside tests, 23 files of `crates/tiles/src` call `sin`, `cos`, `atan2`, `exp`, `powf` or `hypot` (for example
  `layout/creeks/course.rs:87`, `layout/ponds.rs:56`, `layout/chains/smooth.rs:172`, `point.rs:17`, which is the length
  of every vector). The start map is platform-proof; the layout is not, in many more places than the pools.
- *Peel off and compare to the bytes.* We already do this: the display-list change was held "byte for byte" against
  the CLI's drawings of three start maps and an oracle outside the crate (README "Pieces of the drawing"). The tutorial
  keeps two generators and forwarding constructors alive during the move; our house rule forbids that inside the crate,
  and the oracle outside it is the better form.
- *Stages with plain data between them.* Our start generator is already staged: `start/dispatch.rs` first decides a
  `Plan` (frame, belts, river, dikes, canals, streams, polders, places), each by its own rule file, then paints a `Canvas`
  from it, broad to particular. That split of deciding from painting is the same idea as the tutorial's stages. Ours
  differs in that the painting stages share one mutable `Canvas` and depend on order by design ("each over what the ones
  before it left").

## [5.5.0 The First Burst Job](https://catlikecoding.com/unity/hex-map/5-5-0/)

**What it changes.** The simplest stage, setting every cell's water level, becomes a real compiled parallel job. Its
reference to the grid object becomes a flat native array of cell records, and its reference to the settings object
becomes the one number it uses. The rest of the generator still works on the grid, so the cell data is copied into the
array, the job runs, and the data is copied back.

**Ideas worth keeping**

- **Why this stage first:** it is per cell, touches no neighbour, and uses no random numbers. It proves the plumbing
  (array in, job scheduled, array out) with nothing else to get wrong.
- **What a compiled job may hold** (Unity-only, the general rule follows): no references to managed objects, so no grid
  class and no settings class; only plain values and native arrays. The settings object is replaced by the single
  field the job reads. The cell count disappears because the array knows its length.
- **The cell update is read, change, write back**: take the record out of the array by value, set the field, store the
  whole record. Arrays of plain records, not objects with identity.
- **Batching:** the parallel loop is given the cell count divided by eight as its batch size, so the work is cut into
  eight equal runs (and one small one). Cheap work per item needs big batches, or the overhead of handing out work
  dominates.
- **Migration by copying.** Copying the grid into a temporary array and back around one stage is accepted as a
  temporary cost so the rest can stay unchanged; it is to be removed once neighbouring stages use the array too.
- **Dependencies are explicit:** scheduling takes a handle of the work it must wait for and returns its own. Here it is
  completed at once, because the next stage is not yet a job.

General lesson for Rust: a stage is a function of owned or borrowed plain data. Inputs as `&[T]` and small `Copy`
values, outputs as `&mut [T]` or a returned `Vec<T>`, no reference to a big shared object. A per-cell stage is then
`output.par_iter_mut().enumerate()` with rayon, or disjoint `chunks_mut` handed to scoped threads; the borrow checker
gives what Unity's job safety system checks at run time.

**Traps the author hit**

- The job's own field holding the array cannot be replaced while it runs (relevant in 5.6).
- The copy in and out around one job costs more than this job saves; it is kept only as a step of the migration.

**For us**

- *Per-cell work in runs.* We already do this in `crates/tiles/src/layout/height/relief.rs:118-122`: the relief is
  sampled a run of 8 rows per job (`ROWS_PER_JOB`, `parallel::runs`) on every core with `parallel::in_parallel`, and
  the parts are joined in row order. The comment there gives the reason it is the same on any machine: a sample depends
  on its point alone, and lowest, highest and deepest are order-free. That is exactly the tutorial's per-cell job.
- Ours differs in how results come back: `crates/tiles/src/parallel.rs` collects each job's result into a
  `Mutex<BTreeMap>` keyed by job index. For results that are just slices of one big array, handing each thread a
  disjoint `&mut` run of the output (`chunks_mut` under `std::thread::scope`) would need no lock and no reassembly. Could
  use later if a whole-map layer gets large; at 780 tiles the lock is not the cost (not measured).

## [5.6 Create Climate Burst Job](https://catlikecoding.com/unity/hex-map/5-6/)

**What it changes.** The climate stage (clouds and moisture evolved over 40 cycles) becomes a compiled job. The two
stages between initialize and climate are skipped because they use random numbers. To get there, hex coordinates
become a pair of integers, a small value type replaces the grid for neighbour lookups, the climate lists become native
arrays, and the settings become individual fields.

**Ideas worth keeping**

- **Order of conversion follows difficulty, not pipeline order:** first the stages without random numbers, then the one
  that needs a single random value, the stage that consumes a random stream last.
- **No global mutable state in a job.** The wrap width of the map lived in a static field; a compiled job cannot read
  that. The coordinate constructor and the neighbour step get the wrap width as a parameter instead. A table of the six
  neighbour offsets can stay static because it is constant at compile time.
- **Map info as a small value.** A read-only record of the map's size and wrap width (zero when the map does not wrap)
  replaces the grid object for everything a stage needs about the layout:

  | field or method | meaning |
  |---|---|
  | `size` | columns and rows |
  | `wrap_size` | columns if the map wraps, else 0 |
  | cell index of a coordinate | offset coordinates `(x + z/2, z)`; out of range means no cell; index = `column + row * columns` |
  | neighbour index | step the coordinate by the direction's offset (wrapping if needed), then the line above |

  This is the whole of the grid that a stage needs, and it copies freely into every thread.
- **The two climate buffers.** The original stage keeps a current and a next array and swaps them each cycle. In the
  job, the output array is the current one, and the second is allocated inside the job as scratch that dies with it; the
  two local names are swapped each cycle instead of the job's field. After 40 cycles the output holds the result
  (40 is even, so the last swap leaves the result in the output array).
- **Why it is still one thread.** The author could have scheduled one parallel job per cycle, but 40 schedules cost
  more than the work, so the whole stage is one single-threaded compiled job. The gain is compilation, not cores.
- **Why it is not trivially parallel anyway** (from the climate stage as written in part 25, which these pages keep):
  each cell *pushes* its dispersal, runoff and seepage into its neighbours' entries of the next buffer, and clears its
  own entry of the current one. Two cells next to each other write the same entry. The parallel form is to *pull*: each
  cell computes its own next value from its own state and from what each neighbour would send it, a pure function of the
  current buffer.

  ```
  next[c] = keep(current[c]) + sum over neighbours n of sent(current[n], from n to c)
  ```

  With a fixed order of neighbours the sum is the same on any thread count. It will differ in the last bits from the
  push form (another order of additions), so converting is a deliberate change of output, not a refactor.
- **Settings are copied field by field, and derived once.** The job holds the seven floats it uses and the main
  dispersal direction (the opposite of the wind), computed when the job is made rather than per cell per cycle.

**Traps the author hit**

- A static, changeable field (the wrap width) blocked compilation; every function that read it needed a variant taking
  it as a parameter.
- The array the job is given cannot be reassigned during the run, which forced the local swap.
- While neighbouring stages were not yet converted, the native cell data had to be refreshed from the grid before this
  stage and kept alive across it; easy to read stale data if one copy is forgotten.

**For us**

- *Explicit map info, no globals.* Our start generator already passes a `Copy` value: `Frame` in
  `crates/tiles/src/start/frame.rs` (size and the seed's mirrors) is given to every rule and owns the one place where a
  hex becomes a site. No global state is read by the start rules (checked: no `static`, thread-local or lazy global
  under `start/` outside its tests).
- *Flat arrays.* Ours are not flat: `TileMap` (`crates/tiles/src/api.rs:34`) and the start `Canvas`
  (`crates/tiles/src/start/canvas.rs`) hold `BTreeMap<Hex, Tile>`. That fits a sparse, hand-edited map that can grow in
  any direction. For a much bigger generated start map (today capped at `MOST_HEXES` = 5000, `arrange/mod.rs:36`) the
  generator could work on a dense array indexed as in the table above and convert to `TileMap` once at the end. Later.
- *Push versus pull, and the two-buffer step.* `crates/map-app/src/shelter.rs`, `carried_into_land`, already does a
  two-buffer step in pull form: it gathers each unknown land cell from known neighbours into a list, then applies the
  list, so a cell never reads a value written in the same round. Any future whole-map field we iterate (ground wetness
  spreading from water, say) should be written this way from the start: pull, two buffers, fixed neighbour order. Then it
  can go on threads by rows without changing a bit.
- *Wind as a derived direction.* The climate stage's "main dispersal is opposite the wind" is the same move as our
  shelter map's sweeps, which carry openness downwind from outside the map (`shelter.rs`, `swept`). Its 39 directions are
  independent sweeps summed with weights in a fixed order; they are run one after another now. Could use later: one
  direction per thread, then the same weighted sum in direction order, which keeps the bytes.

## [5.7 Set Terrain Type Burst Job](https://catlikecoding.com/unity/hex-map/5-7/)

**What it changes.** The last stage, choosing each cell's terrain and plant level from temperature and moisture bands,
becomes a parallel compiled job. The noise texture it sampled is read before the job into an array of one sample per
cell, and the random choice of noise channel moves out with it. The job reads native cell data, the map info and the
climate array, and its settings become fields.

**Ideas worth keeping**

- **A pure per-cell function.** For one cell: temperature from latitude (row over number of rows, by hemisphere mode),
  plus jitter from the cached noise sample; then a land cell looks its biome up in a 4 by 4 table by temperature band
  and moisture band, and an underwater cell picks its terrain from its depth, its neighbours' elevations and the
  temperature. Output is
  the cell's terrain and plant level. Nothing depends on another cell's output.
- **Pull out what the job cannot do.** Sampling a texture is not available inside the compiled job, but it is needed
  only once per cell, so all samples are taken first into a read-only array. The single random draw (which noise channel
  to use) is taken there too, so the job itself has no randomness at all. General lesson: the expensive or impure inputs
  of a per-cell stage are precomputed into per-cell arrays; the stage becomes a function of arrays.
- **Read-only and write markers.** Inputs that are only read are marked read-only (Unity-only attribute, checked by its
  safety system). In Rust this is just `&[T]` against `&mut [T]`.
- **Neighbour reads in a parallel write.** A parallel job may normally only touch its own index. This stage reads
  neighbours' elevations while writing its own cell, so the author switches that safety check off for the cell array,
  arguing the neighbours' elevations never change in this stage. In Rust the compiler would refuse the same thing, and
  rightly: each cell writes back its whole record (elevation included) while another thread reads it, which is a data
  race even if the bits written are the same. The honest form is two arrays: cell data read-only, terrain and plant
  level in a separate output array written per index.
- **Rock desert threshold derived once**: the elevation above which dry land is rock is computed from the maximum
  elevation and the water level when the job is made.

**Traps the author hit**

- The texture sampling (not allowed in a job) had to be found and moved out.
- The parallel neighbour read tripped the safety system and needed an explicit opt-out.
- Lifetimes again: the native cell data and the climate array must live until this job finishes, and be copied back to
  the grid afterwards.

**For us**

- *Noise without a texture.* We do not need the precompute step: our noise is a stateless hash of a world cell, seed and
  salt (`crates/tiles/src/random.rs`, `cell_hash`, `value_noise`), callable from any thread at any point. The start
  rules read it through `start/noise.rs` (`field`). It is better than the tutorial's texture lookup for parallel work,
  because a per-cell function can sample it itself.
- *Per-cell kind from per-cell values.* Our start map has no per-cell biome lookup; kinds are painted by rules over
  belts and places (`start/dispatch.rs`), with noise deciding inside a belt (heath or sand, raised or not:
  `start/dunes.rs`, `start/sand_country.rs`). Those noise decisions are per-tile pure functions already. Could use later:
  if a bigger start map wants regional variety (wet and dry country), a moisture field and a small band table, as here,
  is a cheap and testable way to choose among kinds of one belt.
- *Separate output arrays.* Our relief writes `heights` per run of rows into its own vectors and reads only its input
  surface (`relief.rs`), so it already has the honest form, not the opt-out.

## [5.8 Create Rivers Burst Job](https://catlikecoding.com/unity/hex-map/5-8/)

**What it changes.** The river stage becomes a compiled job. Its random numbers can no longer come from the engine's
global generator, so the job owns a small generator seeded from the map seed, and from here on maps differ from the
original generator's. Managed lists become native lists, the grid becomes cell data and map info, and climate, rivers
and terrain are chained by job handles with one wait at the end.

**Ideas worth keeping**

- **Why rivers are the hard stage.** A river is a random walk: from an origin chosen by weight (wet, high cells), each
  step picks among the allowed downhill or level neighbours, with weights that favour going down and avoid sharp turns,
  until it reaches water, joins a river already there, or stops in a hollow (where it may make a lake). Each step
  depends on the last, each river depends on the rivers before it (it ends where it meets one, and its cells are no
  longer origins), and the budget of river length is spent in order. None of this splits by cell.
- **What the author did about it: nothing parallel.** The stage is one single-threaded compiled job. The gain is the
  compiled code and that it can be chained with the other jobs without the main thread in between.
- **Random numbers inside a job.** The engine's global generator is not available in the job and its algorithm cannot be
  copied, so the author does not try to imitate it; he switches to a small generator from the maths library and accepts
  that maps change. The job holds its own generator state, created from the seed plus a fixed offset per stage (4 here:
  its place in the pipeline, any unique number would do). Every draw (an origin from the list, a direction from the
  candidate list, the chance of an extra lake) uses that state. Because the stage is sequential and owns its stream, the
  sequence of draws is fixed, and the result does not depend on thread timing.
- **A side effect the author notes:** once rivers stop drawing from the global stream, the one draw left in the terrain
  stage (the noise channel) gets another value, so terrain changes too. That is the case against one shared stream:
  every stage's output depends on how many numbers every earlier stage drew.
- **Fixed-capacity scratch lists.** Candidate directions per step fit in 30 entries (the author's stated maximum, since
  directions are entered more than once to weight them), so one list of that capacity is made once per job and cleared
  each step; river origins get a list sized to the cell count.
- **No logging in the job.** The warning when the river budget is not used up is dropped; it was not an error.
- **A chain of jobs.** Climate, rivers and terrain now each take the previous job's handle as their dependency, and only
  the last is waited for. The two random stages before climate (land, erosion) stay as main-thread code for now.

**Traps the author hit**

- Exact reproduction of the old maps had to be given up at this stage; the engine's generator cannot be reproduced.
- Changing one stage's use of the global stream changed a later stage's output (the noise channel).
- Rounding moved from the engine's rounding function to the maths library's; a different rounding of the river budget
  would also have changed maps.

A trap the page does not mention: seeding by "seed plus stage number" makes stage 4 of seed 10 the same stream as
stage 3 of seed 11. Mixing the seed and the stage number through a hash avoids streams that coincide across seeds.

**For us**

- *One stream per rule.* We already do better than this. `crates/tiles/src/start/noise.rs` gives each start rule its own
  `Dice`, seeded from `cell_hash(seed, 0, 0, salt)` with a salt per rule (`SALT_BELTS`, `SALT_BENDS`, `SALT_PLACES`,
  ...), and says why: one rule drawing one more value does not move what any other rule drew. That is the fix for the
  side effect the author ran into, and the hash avoids the seed-plus-offset collision above.
- *One stream per item.* Our creeks go one step further: `crates/tiles/src/layout/creeks/network.rs:61` seeds each
  marsh region's stream from the hash of the region's first hex, so a region's creeks do not depend on the other regions
  or on the order they are visited. The creek growth is our random walk (`layout/creeks/grow.rs`). The regions are still
  done one after another (`network.rs`, `build`); because each has its own stream, they could be handed to
  `parallel::in_parallel` today and joined in region order with the same bytes. Only worth it if a big map has many
  marshes (not measured).
- *Rivers.* Our start river is not a walk: it is a row of knots eased with a smoothstep, chosen by dice
  (`start/river.rs`, README "No sine, no cosine"), and streams, dikes and the canal walk the real grid toward it. The
  tutorial's lesson for a bigger map is where the parallelism can be: across independent basins or regions, each with a
  stream seeded from something fixed to the world, never inside one walk.
- *A chain with one wait.* The app's piece drawing already overlaps work and delivers each result as it finishes
  (`crates/map-app/src/parallel.rs`, `in_finishing_order`), with 13 draw threads (README "Measured"). The generator's own
  stages run in sequence on one thread, apart from the relief and the pieces (`relief.rs`, `svg/pieces.rs:143`). The map
  app README notes that layout and cutting are 0.42 s of an edit's 0.45 s on 30x26, so a chain of generator stages, not
  the drawing, is where time would be won later.

## Top picks from these pages

- **Seed a stream per stage, and per item, through a hash, never one shared stream.** The author's terrain changed when
  his rivers stopped drawing from the global generator; our `Dice` per rule and per-region creek streams are the right
  form, and the rule should hold for every new random stage.
- **Write whole-map iterations in pull form with two buffers.** The climate stage pushes into neighbours and so stayed on
  one thread; a pull with a fixed neighbour order is parallel and deterministic, which matters for a future wetness or
  shelter-like layer.
- **Make a per-cell stage a pure function of arrays, precomputing what it cannot do itself.** The terrain stage became
  parallel by moving the noise sampling and its one random draw out; inputs `&[T]`, output its own `&mut [T]`.
- **Keep reads and writes in separate arrays instead of switching a safety check off.** The neighbour read in the
  terrain job works by argument, not by construction; in Rust the separate output array is free.
- **Name which arithmetic the "same bytes" promise holds for.** The tutorial's two builds gave two maps; our README's
  known gap names only the pool circles, while trigonometry and `hypot` run through much more of the layout.
