---
name: map-landscapes
description: How a landscape is added to or changed in the map generator (crates/tiles) — a start map of a new coast (like the Dutch, chalk and Cornish ones), a new rule of an existing coast, or a new tile kind a landscape needs. The order of work that keeps it cheap (brief, checks over many seeds, text, then pictures), the building blocks to reuse, and the faults already paid for. Use before writing or changing anything under crates/tiles/src/start/, before adding a Coast, and when asked for "another landscape", "another coast" or "a start map of X".
---

# Landscapes in the map generator

A start map is a whole landscape made from a size, a coast and a seed
(`TileMap::started(&Start::new(columns, rows)?.with_coast(coast), seed)`). A coast is a folder of
rules under `crates/tiles/src/start/`. The generator only says **which tile is of which kind and
whether it is raised or lowered**; the heights, cliffs, beaches, creeks and drawing come from the
layout, as they do for a map painted by hand. So most of a new landscape is deciding where the
kinds go, not building terrain.

The design record is the tiles README, "Start maps" (one section per coast, each with its
decisions and known gaps). Read the section of the coast you touch; do not restate it here.

## The order of work (this is what keeps it cheap)

`AGENTS.md`, "What a round costs", has the measurements. For a landscape that means:

1. **A brief of features before any code.** From the sketch or the reference: the list of things
   the landscape must have (a headland, two coves, a creek), each with its real size from a
   published figure (`docs/cornwall-coast-figures.md` is the model) and converted to tiles (a tile
   is 29.44 m). Ask Pascal to confirm the list, not the code. Every later round by eye is a
   feature that was not on this list.
2. **The checks first.** Add the coast to the list in `crates/tiles/src/start/tests.rs` and write
   what must hold for every seed and size before the rules exist. The shared checks (the same map
   every time, no grass or crop beside the sea, the sea one water, every stream from the rim into
   the sea, a layout is made) apply to any coast with a sea; add one test of what this coast must
   have. They run over four sizes and forty seeds in under a second:
   `cargo test -p atrium-tiles --release start::tests`.
3. **The rules, one file each**, composed in `plan.rs` from broad to particular.
4. **Look at text.** `target/release/atrium-cli tiles --start 30x26 --coast <name> --seed 1 --out
   <scratch>/c.map` writes the map as two-letter codes (`se` sea, `ch+` raised chalk, `ch-`
   lowered); a failing check names the size and seed to print. Count kinds with a one-line script
   rather than guess a share from a picture.
5. **Then one picture**, of the smallest map that shows the thing:
   `target/release/atrium-map --picture out.png --start 44x36 --coast <name> --seed 1 --view
   <east>,<north>,<metres> --tilt 60 --turn 90 --hour 14`. The seed mirrors the plane, so the sea
   is west on some seeds and east on others; `--turn 90` looks from a western sea.
6. **Pictures for Pascal** of two sizes (44x36 and 70x70) once the checks pass. He judges the look;
   do not bless a snapshot or call a look right without him.
7. Snapshots, version, docs (below), then the whole suite once: `cargo test -p atrium-tiles
   --release` (about 100 s) and the map app's.

## Adding a coast

- `start/<coast>/`: `mod.rs` (`pub(super) const VERSION: u64 = 1;` and `started`), `plan.rs`
  (the order the rules are asked in and nothing else), and a file per rule. Copy the shape of
  `start/cornish/`: `stretches.rs` (what lies where along the coast), `shore.rs` (the shore's
  line and the sea), then the land rules, then the water.
- `start/entry.rs`: the variant in `Coast`, **appended** to `Coast::ALL` (its place is its number
  in every share code; never reorder), and its name.
- `start/dispatch.rs`: its arm in `started` and in `version`. These are the only `match`es on
  the coast; the compiler refuses a coast without them.
- Nothing else branches on the coast: the command lines read `Coast::from_name`, the share code
  its number, and the map app prints `coast.name()`. A `match` on the coast anywhere but
  `dispatch.rs` is the fault to look for.
- Snapshots: the test freezes two maps of the coast; make them with `INSTA_UPDATE=always cargo
  test -p atrium-tiles --release the_start_maps_of_the_rock_coasts`.

**The version is the coast's own.** Whoever changes what a size and a seed make of a coast
raises that coast's `VERSION` in the same change and makes its snapshots again (the old files
are deleted); codes of the other coasts stay good. Never accept a changed snapshot under the
version it had.

## Building blocks to reuse

In `start/` itself, shared by every coast:

- `frame.rs`: the canonical plane in tile units, x east, y south, the sea in the west, mirrored by
  the seed in one place. Plan on it (`frame.site(hex)`, `frame.hex_at(site)`, `frame.hexes()`,
  `extent_x()`, `extent_y()`) and never ask which way the sea is.
- `noise.rs`: `field(seed, salt, wavelength, site)` in 0 to 1 for anything patchy (woods, fields,
  hills), `Dice` for a few picked numbers. Every use has its own salt constant.
- `canvas.rs`: `paint`, `paint_marked` (raised or lowered), `claim`/`is_claimed` for what a later
  rule must leave alone, `kind`, `into_map`.
- `line.rs`: `Winding` (a line that bends at knots) and `along` (the chain of tiles under a line,
  each sharing an edge with the next). Every stream, creek and valley is one of these.
- `brow.rs`: how deep a band of raised tiles is along the coast: level stretches, then slopes.

A third coast that needs a shore line, a band behind it or fields by noise will find the same idea
twice in `chalk/` and `cornish/`. Lift it into `start/` then, with the third use, and not before.

## What the layout makes of tiles (so the generator need not)

- Sea beside **grass or a crop** is a sea dike (`meet.rs`). A rock coast wants none: its last rule
  turns a farmed tile left beside the sea into marsh or wood.
- Chalk and slate: plain tiles are downs, **raised** tiles stand a ring higher for each ring from
  the edge of their raised area, **lowered** chalk at the sea is slipped ground. A strip of plain
  tiles up to three wide between raised ones is a dry valley cut through; nearer than four tiles
  to a raised band, hills make valleys nobody placed.
- A short shore of **sand** between higher shoulders is a pocket beach; sand that just ends gets a
  foredune.
- **Sea** tiles in a chain inland are a tidal creek with mud; **stream** tiles are a line of water.
- Marsh beside the sea is salt marsh.

Tiles README: "Chalk stands as downs", "Slate stands as downs as chalk does", "A short shore of
sand held between two shoulders", and "Adding a kind" for a kind that does not exist yet (one file
and the lines the compiler forces; a new kind is also a new share code format).

## Faults already paid for

- A cliff top from noise is a saw. Use the brow: level for 120 to 320 m, a slope of 90 to 180 m.
- A line sampled at fixed steps skips a tile where it bends sharply, and the stream is in two
  pieces. `line::along` halves the step; use it, do not walk a line by hand.
- Two chains walked separately (a creek, then its stream) do not always touch. Walk one chain and
  split it.
- Parallel streams read as a comb. Let them lean apart inland, and away from any larger water they
  would run into.
- A feature placed by distance from a computed line can miss on a small map. Place it by what the
  tiles are (the land at the sea across the cove) and check it on 20x16.
- Sea the land closes off is a pond at cliff height. Make it land.
- Woods everywhere hide the one wood that means something. Decide what each kind is there to say.
- The 20x16 map is where rules break; the 70x70 map is where a rule that is a share of the width
  looks flat or too small. Check both ends.

## Not built yet

A coast's numbers are constants in its files, so a change of one needs a build of the tiles and of
the app. Until they are read from a data file, change several numbers per build and judge them
from text and the checks, not one render each.
