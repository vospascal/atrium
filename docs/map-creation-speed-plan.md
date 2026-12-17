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

### E. Needs Pascal's OK: these change what is made

- **A better preconditioner for the solves** (modified incomplete Cholesky, Bridson's notes): a few times fewer
  iterations, the answer different within the solver's tolerance, every lake's water and all pictures re-approved.
- **Borders that do not carry a change** (the common reason a tile changes pieces 800 m away): today a border is
  cut in even 3 m steps over its whole length, so a change of its length moves every point. Anchoring the steps to
  fixed places would keep an edit local; every border of every map moves by less than a step.
- **Reeds anchored to the ground**, not walked from the start of their line: the same.
- **No SVG text between the generator and the app**: the pieces' shapes tessellated and drawn directly (lyon is
  MIT/Apache). Large; it replaces the 209 ms of writing and the 6 ms a chunk of parsing and rasterising.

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
