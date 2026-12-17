# Making map creation and a painted tile fast: the plan (2026-12-17)

Pascal: "i would love if we could make tile creation also faster", "if i start it 20x20 then make a change its
faster then 70x70.. this shouldnt be", "can use some agents to go though all the creation and see how to speed up
also look online if there any tricks that we can borrow".

Six agents read the creation part by part and one searched for published techniques. Rounds A to D are built (each says so); E is not.
A figure marked *measured* was measured by the lead; every other gain is an estimate from reading the code and
must be measured before and after its round.

## Where the time is now (70x70, seed 1, 14 cores, after `9e8559f`)

| | first load | a usual painted tile (4 chunks) | a tile that changes 32 chunks |
|---|---|---|---|
| the generator's layout | 0.74 s | 0.73 s | 0.73 s |
| the generator's pieces | 1.18 s | 0.82 s | 0.84 s |
| the app's chunks | 2.43 s + 0.16 s upload | 0.05 s | 0.36 s |
| in all | 4.5 s | 1.6 s | 1.9 s |

## The rounds, in order

### A. The app builds each chunk's land on the one delivering thread (measured) — DONE 2026-12-17

Built: first load's chunks 2434 to 386 ms, a 32-chunk edit 360 to 57 ms, 4 chunks 50 to 18 ms, the pictures the
same. The smaller things on the window's thread listed below were measured and left: a painted tile is on screen
1.62 to 1.69 s after the edit and all but 25 ms of that is the generator. They matter while a map loads or a
drag paints many tiles, not for one tile. The land itself (11 ms of thread time a chunk) is the next thing a
chunk costs.

`Pipeline::rebuild` calls `Land::of` (ground, plant fields, water fields, moss) inside the closure that
`in_finishing_order` runs on the calling thread. *Measured*: 2.33 s of the 2.34 s the first load's chunks take, 349
of 352 ms of the 32-chunk edit. The 13 draw threads' own work is 1.9 s of thread time, about 0.15 s of wall.

- Move `Land::of` into the worker (`draw_chunk`), return it with the chunk. No picture changes.
- Expected: first load's chunks 2.4 s to about 0.35 s; the 32-chunk edit 360 to about 40 ms; 4 chunks 50 to 15 ms.
- With it, smaller things on the window's thread: the detail worker is not asked while a refresh runs (it starts
  13 more threads beside the 13); a chunk's arrival forgets the walls, surroundings and shelter of the whole map
  (invalidate only at the burst's end or where the rim changed); the share code (7 ms at 70x70) is made for every
  painted tile of a drag; an edit made while a refresh runs waits for all of it (set the pipeline's `stop` when a
  newer map is wanted).

### B. Keep the solves whose input is the same, by the input itself — DONE 2026-12-17

Built (tiles README, "A solve is kept when what it is solved from is the same"): on a usual painted tile the lakes
and the bed 325 to 50 to 55 ms, the sea's currents 270 to 290 to 24 to 27 ms; the tile on screen 1.62 to 1.69 s
to 1.12 s after the edit. A tile near the beach solves the currents again (1.45 s). The same pieces to the bit
(`made` unchanged) and the 178 edits of `layout/tests/kept.rs` hold the lakes and the current against a layout
made whole. Seen while measuring, for round D: the first way drawn after a painted tile writes every piece again
(430 ms in the pieces, the next way 100), since the ground is a new one.

The key is equality of what the solver is handed, so there is no reasoning about how far an edit reaches and no
print that can forget an input.

- **The sea's currents** (292 ms): after the domain is made, everything is a function of the grid's origin and size
  and the arrays `from_land`, `depth`, `open`. Keep them and the result in `Kept`; when they are equal to the bit,
  take the result. About 250 ms on any edit that leaves the beach and the sea's bed alone.
- **Each lake solve** (7 a layout, 31 ms each for the river's lake): keep the cells handed to `solve` (depth, what
  lies beyond each face, source, held, friction) and the field; equal cells, same field. About 215 ms of 325.
- **`scour::made` and `drainage::carved`'s cells** (64 and 45 ms) are serial loops of independent cells: on every
  core, in rows, the same to the bit.

This is also what lets round D take a piece of lake or sea far from the edit: today a lake's flow differs in its
last bit everywhere when its shore changes anywhere, because it is solved again.

### C. The serial and the wasteful, each the same to the bit — DONE 2026-12-17

Built by six agents, a step each in its own worktree, each patch read and merged, then measured together on a
quiet machine (tiles README, "The steps that did a thing many times over, or on one core"): chains 148 to 20 ms,
pools 126 to 11, trees 38 to 4.5, notes 106 to 27, shading 84 to 54, sheet 38 to 10.5, the relief after an edit
70–120 to 37, a lake's solve 31 to 12, a round of the currents 44 to 14. The same pieces to the bit. Not done of
the table below, each measured as not worth it or not provable: the box test before `distance_between` and the
seven index builds of `laid_out_lines` (6.5 ms in all), the trees' region-box skip (ground does not provably
imply a region box), the notes' lazy `clear` and label buckets (9 ms together; the time was in the ticks'
inside test), the shading's flat-cell skip (a flat cell may be water with a tint), the copy of the earlier
heights (1 to 2 ms), a parallel matrix product (an iteration is tens of microseconds).

| step | now | what | expected |
|---|---|---|---|
| chains | 148 ms | every chain's `Grown::new` and each round of `settle` on every core, longest first; `settle` re-checks only chains near one that was reshaped; a box test before `distance_between`; the index of lines, ponds and rim built once, not 7 + 13 times | 40 to 60 ms |
| pools | 126 ms | the checks in the order that rules out most first: no regions of the kind, in the patch (asking only regions of that kind, not the sea), then the outline and `has_swales_near`; the cell loops by column on every core | 20 to 40 ms |
| trees | 38 ms | by (kind, column) on every core; skip cells outside every region box of the kind | 5 to 10 ms |
| notes | 106 ms | `clear` only for the stretch a section may keep, not three times a metre of every index line; halfway lines and spot heights per contour on every core; label overlap through buckets | 40 to 60 ms |
| shading | 84 ms | the rows' runs and strips on every core; flat cells skipped before any lookup | 50 to 60 ms |
| relief after an edit | 112 ms | height lines traced only through the 64 m blocks whose lowest and highest hold the level; no clone of the earlier heights | 60 to 80 ms |
| sheet | 38 ms | its layers on every core, added in order | 12 to 15 ms |
| the lake and current solvers' loops | 217 + 250 ms when they run | flat neighbour tables, three passes an iteration instead of six, the same sums in the same order | 1.5 to 2x |

### D. A piece is taken after any edit when what it reads is the same — DONE 2026-12-17

Built (tiles README, "A piece is taken after any edit when what it reads is the same"): after a
usual tile 266 to 268 of the 270 pieces take their text and nearly all their water's samples; the pieces written
200 to 30 to 55 ms, the heights and fingerprints 41 to 5 ms, a usual tile on screen 0.67 to 0.44 to 0.49 s, by
the beach 0.84 to 0.66 s, the first path after a tile 0.42 to 0.22 s. What came out otherwise than planned:

- Printing the shading by its content was not enough: a shape was printed whole, so a strip, a height line or a
  region's outline changed at one end made every piece along it look changed. The print is of what is cut into
  the piece; and of the hundredths a number is written as, since a dashed line's end moves by a last bit.
- The second key is as planned, but the lake's field and the current are compared as the same `Arc` (round B
  hands them on) and the beach, the channels and the mouth's borders by a print of the whole; no window of them.
- Copying taken text is 1 ms; no `Arc`. The fingerprints went onto every core instead.
- The crop's tramlines were a bug, as suspected: fixed, with a test that fails on the old rule.
- The shading (55 ms of every tile) is not taken by D, though the table below said so. Done after D (below),
  by runs of rows and with nothing held twice: 34 ms.

As planned:

Today only a drawn way takes pieces; a painted tile writes all 270 (209 ms + 40 ms).

- The shading's print holds the ground's number, so every piece with shading looks changed after any tile: print
  its content instead. Then `write` can be taken across grounds.
- A second key for what is not in the sheet: a hash of the piece's raw samples, of the lake field's and the
  currents' window, of the ponds and lines that reach it; the grounds made again and compared (0.4 ms a piece).
- Taken data shared (`Arc`), not copied; the water's print made once on the core that wrote it.
- Expected: 250 ms to 30 to 60 ms for a usual tile. Needs B first.
- The net: the 178-edit test (`layout::tests::kept`) extended to cut pieces after each edit and hold every piece
  against a whole cut. It passes `earlier = None` today, so taking is not tested there at all.
- To check on the way: a way drawn through a field of crop changes the tramlines of the whole field, and a piece
  the way does not come near takes its old grounds. Possibly a bug today; no test has a crop.

### E. Needs Pascal's OK: these change what is made — PLANNED 2026-12-17, nothing built

Measured before planning, on the 70x70 start map, seed 1, after the leftovers of D (headless, `--paint`,
`--patched`, `--timings`; the generator's part of an edit is the layout and the pieces):

| the tile painted | what it was | chunks drawn | the sea's current | the lakes | relief | pieces written |
|---|---|---|---|---|---|---|
| 26,27 crop; 33,20 wood; 55,55 heath; 50,25 bog; 40,45 lake | land among land or ditches | 1 to 8 | taken (25 ms) | taken (53 ms) | 35 to 60 ms | 29 to 40 ms |
| 20,50 heath | a stream | 14 | taken | taken | 44 ms | 37 ms |
| 10,10 wood | heath by the sand | 21 | taken | taken | 93 ms | 159 ms |
| 30,10 sand | a pond in the dunes | 8 | solved again (124 ms) | taken | 74 ms | 79 ms |
| 5,6 wood | sea | 32 | solved again (117 ms) | taken | 94 ms | 82 ms |
| 45,15 wood | a lake by the sea | 56 | solved again (122 ms) | solved again (146 ms) | 107 ms | 150 ms |
| 35,35 meadow | the big lake | 130 | solved again (128 ms) | taken (59 ms) | 142 ms | 180 ms |

What that says:

- **A usual tile is already local in what it changes** (1 to 8 chunks, 266 to 268 of 270 pieces take their
  text). Its 0.44 s is not work on what changed: it is the steps that walk the whole map whatever the edit (the
  layout 205 ms, and of the pieces the relief's prints and height lines, the notes, the shading's strips, the
  sheet, the currents' questions). That is why 20x20 is faster than 70x70, and none of the four ideas below
  touches it.
- **An edit of water is the slow one** (0.7 to 0.9 s): the sea's current is solved again, the lake's field too
  when the lake changes, and every piece of that water is read again.
- **The solves** are conjugate gradients with the diagonal as the preconditioner (`lakes/solve.rs`,
  `height/circulation.rs`). First load: the river's lake seven times, 5,845 cells, 723 to 780 iterations, 12 to
  15 ms each, 89 ms; the sea five rounds, 17,971 cells, 290 to 491 iterations, 13 to 29 ms each, 89 ms.

The four ideas, with what each is worth now:

| | what it saves, measured or estimated | what changes | work | verdict |
|---|---|---|---|---|
| **E1. A better preconditioner** (modified incomplete Cholesky, level 0, for both solves) | the solves about 3 times faster (a few times fewer iterations, each about twice the work): first load 1.43 to about 1.3 s; an edit of water about 60 ms less for the sea, 60 for a lake. A usual tile: nothing, its solves are taken | every lake's and the sea's flow, within the solver's tolerance (1e-5 of what is put in for a lake; the sea is solved to 1e-7, so its last digits). `made` changes; the bench's pictures of water are approved again, most likely the same picture | two solvers, one agent each, a day | **worth doing only for water edits and first load** |
| **E2. Borders that do not carry a change** | nothing measurable on 70x70 any more: since D a tile far from a changed border takes its text, and a usual tile draws 1 to 8 chunks | every border of every map moves by less than 3 m | middle | **drop**, until a measured edit shows a border carrying a change far |
| **E3. Reeds anchored to the ground** | the same: nothing measurable | every reed bed | small | **drop**, with E2 |
| **E4. No SVG text between the generator and the app** | first load about 0.2 s (the text written 180 of the 241 ms, parsed 439 thread ms); an edit about 20 ms | nothing seen, if the tessellation matches resvg's to the pixel, which it will not everywhere | large: a second renderer of every shape | **not now**: the shaders replace the drawing layer by layer anyway (decision of 2026-12-09), and each layer replaced takes its text away |

Not on the first list, and worth more to a painted tile than any of the four:

- **E5. A warm start of a solve that must be made again** (from the field kept of the layout before): an edit of
  water needs a few tens of iterations, not 750. But then a layout made after an edit is no longer the layout
  made whole to the bit, only within the tolerance, and the 178-edit test (the proof that keeping is safe) would
  have to compare with a tolerance. **Not recommended**: it trades the one check that finds every stale key.
- **F. An edit costs what it touches** (exact, needs no OK, the same pieces to the bit): the whole-map steps taken
  where their input is the same, largest first: the bed the lakes shape (54 ms; the solves are kept, the rounds
  round them are not), the drifts after a tile (40), the chains (20), the pools (12), then the reach of the
  prints by what changed (a land edit far from the sea looks 192 m round itself because the sea's bed could;
  that is a third of the relief and of the shading), the notes (31) and the currents' questions (26). Each is a
  round like D's leftovers: a key, a test that fails on a stale key, 10 to 50 ms. Estimated together: a usual
  tile 0.44 to about 0.25 to 0.30 s. Below that the layout has to be made by region, which is the bigger-maps
  work (`project: bigger maps later, not no`).

F is begun (2026-12-17, Pascal: "do what you think is the best in the future when we add more things as well"):
the drifts after a tile are taken cell by cell (43 to 3 ms; a usual tile 0.44 to 0.46 s to 0.41 to 0.44 s), with
the one type that says where the surface changed (`height::Changed`) now shared by the relief, the shading and
the drifts, and the rule for a new step written down (tiles README, "A step is kept by what it reads"). Measured
on the way and left as they are: the lakes and the bed (53 ms, of which 27 is building every lake's cells seven
times to compare them with the solves kept, which is the key) and the pools' candidates (12 ms; they read the
warp of the whole map). Next of F, largest first: the chains (20), the reach of the prints by what changed (a
third of the relief's 42 and the shading's 34), the notes (31), the currents' questions (26).

### A sand tile painted in the sea (measured 2026-12-17, nothing built)

Pascal: "creation is fast now what about adding an sand tile in the middle of the ocean". In the window, 70x70,
seed 1, sand painted at 5,6, at 5,7 and at 8,3: **0.65 to 0.89 s** from the edit to the screen, against 0.41 to
0.44 s for a usual tile. Where it goes (the first and the slowest of them):

| | a usual tile | sand in the sea |
|---|---|---|
| layout | 170 ms | 180 to 190 ms |
| relief | 42 ms (72 cells sampled) | 94 to 144 ms (103 to 210 cells sampled, 47 to 127 ms of it) |
| the sea's current | 26 ms (taken) | 108 to 115 ms (solved again: 89 ms the five rounds, 26 the questions) |
| shading | 34 ms | 43 to 53 ms |
| pieces written, with their water | 30 ms | 77 to 180 ms (every piece of the sea reads its water again) |
| chunks drawn and uploaded | 4, 20 ms | 32 to 73, 70 to 165 ms |

Three things found:

- **The offshore lighthouse jumps.** Sand painted at 5,6 moves it from (120, -137) to (97, -1317), 1.2 km down
  the coast: it is looked for off the sandy beaches, and the new sand takes its place. So one tile changes the
  sea's bed in two places far apart (its mound), and the chunks of both are drawn. Whether a landmark should
  stay where it is until its own place is taken is Pascal's to say; it changes what is made.
- **The heights are sampled far more widely than they change.** Of the cells sampled again, those that came out
  other than they were: 2 of 72 for a usual tile, 21 of 103 for the sand in the sea. The prints hold everything
  changed within 192 m (`REACH`, the sea's bed) of anything that differs, whatever differs. Noting each thing
  over the cells it can reach itself (a border between two fields 40 m, a shore of the sea 175 m) would sample
  a handful of cells: about 35 ms of a usual tile (the relief and the shading's rows) and 60 ms or more of the
  sand in the sea. Exact, but every reach has to be proven from the code that reads it (`land.rs`, `bed.rs`,
  `swales.rs`, `sections.rs`, `scour.rs`, `drainage.rs`): a round of its own, held by the run of edits.
- **The current is one solve of the whole coast**, so any sand by the sea solves all of it again and every piece
  of the sea reads its water again. The solver is at what it can do with the same arithmetic (2.5 ns a cell an
  iteration). Faster needs E1 (a better preconditioner, about 60 ms less), which changes the water within the
  solver's tolerance.

Also measured for F and left: the ticks on the height lines are 22 to 25 ms of the notes' 31 and already on
every core; the height lines are traced over the whole map after every edit, 15 ms.

Recommended order: F first (it is what a painted tile waits for, and it needs no re-approval), E1 when the first
load or an edit of water is the thing that bothers, E2 to E5 not.

Asked of Pascal: whether E1's change of every water's flow within the solver's tolerance is acceptable (it means
approving the bench's water pictures again), and whether a painted tile at 0.25 to 0.30 s is the goal or the
goal is "feels instant", which is a question for the app (show the tile at once, the generator's answer after)
and not for the generator.

### A press while the last edit is still being made (measured and built 2026-12-17)

Pascal: "when i press on it before its completely rendered i feel does take a longer time". It does, and it is
waiting in line, not the two edits slowing each other: the app makes one refresh at a time, a press made
during one starts its own when that one ends, and of several waiting only the newest map is made. On 70x70 a
tile alone is on screen 0.39 to 0.41 s after the press, a second one pressed 0.1 s after the first 0.85 s, the
last of four pressed 0.15 s apart 1.1 s; the same tiles pressed one by one took the same time step for step.

What is seen in that time is the flat hexagon of the change, which the app already drew at once for every
painted tile, however many a drag paints. The one place it did not show was a tile with trees: the hexagon lay
under them. Built: a tile that is of another kind now is cleared of its trees while it waits
(`crates/map-app/README.md`, "A flat hexagon of a tile that is of another kind now has no trees on it").

Built after that (Pascal: "you pick optimize the user experience"): the layout of the next edit is made while
the pieces of the last are cut and drawn, on a thread of its own, one layout ahead (`Layout::timed_ahead` in
the tiles README, `pipeline::Layouts` in the app's). Nothing is dropped and the pieces are the same to the
bit. A second tile pressed 0.1 s after the first: 0.85 to 0.65 s. Tiles pressed 0.15 s apart: every one gets
its own result, one about every 0.17 s where it was a batch every 0.41 s. A tile alone is 0.39 s as before.
Stopping a refresh for a newer edit was not built: both the layout and the pieces hand what they made to the
next, so a refresh cut short would have to be made again whole.

Every exact shortening of an edit (F) still shortens all of this with it.

## What it should add up to

| | at the start | after A (measured) | after A and B (measured) | after A to C (measured) | after A to D (measured) |
|---|---|---|---|---|---|
| first load, 70x70, in the window | 4.5 s | 2.45 s | 2.4 s | 1.5 s | 1.43 s |
| a usual painted tile, 70x70, edit to screen | 1.6 s | 1.6 s | 1.12 s | 0.67 s | 0.44 to 0.49 s |
| a tile that changes 32 chunks, by the beach | 1.9 s | 1.6 s | 1.45 s | 0.84 s | 0.66 s |
| the first path after a painted tile | | | 0.57 s | 0.42 s | 0.21 to 0.23 s (0.15 when it takes no pools away) |

D was estimated at 0.3 to 0.4 s for a usual tile and came out at 0.44 to 0.49: it took away the pieces written
(200 to 30 to 55 ms) and the heights and fingerprints (41 to 5), not the shading (55), and by the beach the
current is solved again, so the sea's pieces are read again.

After D a usual tile is the layout (0.20 s: the lakes 52 ms, the marram 31, the chains 21, fifteen steps of about
10) and the pieces (0.20 to 0.25 s: the shading 55, the relief 36, the pieces 30 to 55, the notes 27, the
currents' questions 24). What is left is whole-map by nature (the chains' settling, the tracing of height lines,
the prints), a step of its own to take in rows (the shading), or needs E.

### After D: the exact leftovers (DONE 2026-12-17)

The same pieces to the bit; the tiles README, "The drifts are the ground's, and the shading is taken by runs of
rows", has the decisions.

- A drawn way lays no heather, marram or dune grass again (they do not read the paths): the layout of a way 54
  to 65 ms to 12 to 13 ms, a path on screen 0.14 to 0.17 s to 0.10 s, the first path after a tile 0.22 to 0.135 s.
- The shading is taken by runs of 8 rows where the relief's prints say the surface is what it was: after a usual
  tile 55 to 34 ms (a third of the rows lie within the prints' reach of a tile and are shaded again), after a
  path that takes pools away 59 to 18 ms. A usual tile stays 0.44 to 0.46 s.

Left without E, each some tens of ms of a tile's 0.44 s: the lakes and the bed (54), the relief (42), the drifts
after a tile (40; cell by cell of their grid, not built), the shading (34), the notes (31).

## From the search online

- Memoised steps with early cutoff (Salsa, as rustc and rust-analyzer use it): a step made again whose result is
  equal stops the change there. Rounds B and D are this, by hand.
- A halo per step (Boris the Brave, "Infinite modifying in blocks"): each step names how far it looks, and its key
  is what lies within that. The relief's 192 m prints are this.
- World Machine and Gaea rebuild everything downstream and their tiled builds differ at tile edges: a warning to
  hold "the same to the bit", not a model.
- Fixed chunks and ordered results keep threads deterministic; a sum over threads does not. `in_parallel` is that.
- No primary source was found for how Tiny Glade or Townscaper regenerate locally.
