# Drawing your own paths: a plan

Asked by Pascal on 2026-12-13: "allowing to draw your own path would be nice, more like how they do in a city
builder". Steps 1 to 5 are built (2026-12-13, marked below); the measurement (6) is
not. The walking path the generator makes is bare earth since the same day (`Pieces::paths`,
`plants::on_the_path`), and that is what a drawn path builds on.

## What exists

- **One path, made by the generator** (`crates/tiles/src/layout/path/`): it picks two rim hexes, finds the cheapest way
  between them over the hexes (A*, `search.rs`), warps it into a line through the hexes' centres, and finds a gate
  where it goes through a fence or a hedge and a bridge where it crosses a water line (`crossings.rs`). 1.4 m wide.
- **The drawing draws it** in the colour of dry earth with a darker edge (`svg/layers.rs`, `path`), and its gates
  and bridges as bars.
- **The pieces carry it** (`Pieces::paths`, the stretches within 2 m of each piece), and its points are in the piece's
  fingerprint, so a change to the path redraws only the pieces it reaches.
- **Nothing grows on it** (`plants::on_the_path`). Trees and reeds are not kept off it yet: the scatter keeps trees
  off the path's hexes by structure, not by the line.
- **A map is tiles only** (`TileMap`, its text form one token per hex). An edit gives a new map, and the history of
  maps is the undo list (`edit.rs`). A tile's edit costs about 33 ms of chunk work for 2 chunks.

## What a city builder does, and what fits here

City builders draw a road in one of three ways: straight from a click to a click, a curve through a middle point,
or free by dragging. They snap: an end to an end, a road to the middle of another (a junction), to angles of 15
degrees. The road is shown as it will be while it is drawn, red where it cannot go. Tiny Glade, the model for this
app's look, draws a path by dragging and smooths it into a curve, and lets the ground decide where it can go.

For a footpath in a Dutch landscape the free drag fits best: field paths bend, they are not laid out with a
protractor. A click-to-click straight way is the second mode for a dike path or a lane.

## The plan

1. **Built.** **A drawn path is part of the map.** `TileMap` gains ways: each a line of points in world metres (the map does not
   move when it grows, so world metres stay put) and a kind (`footpath` 1.4 m, `track` 3 m: a farm track with two
   ruts and grass between them). The text form gains a line per way after the rows:
   `way footpath 12.0,-30.5 18.2,-34.0 ...`. Painting and undo work as they do for tiles: an edit gives a new map.
   Tests: the text form round-trips, and an old map without ways reads as before.
2. **Built** (`Layout::paths`, not `ways`: the generated path is one of them). **The layout draws every way.** `Layout::path` becomes `Layout::ways`, the generator's path one of them (see "Decided"). A drawn way is draped on the ground as the generated one is. Its gates and bridges are found by line
   intersection with the hedges, fences and water lines, which `crossings.rs` already does for a straight stretch. A way
   that crosses open water, a lake or the sea is refused while it is drawn, not afterwards.
3. **Built.** **The pieces carry every way with its width** (`Pieces::paths`, a `Stretch` has its width), so the grass keeps off a track as
   it does off a footpath. Trees and reeds keep off a way by its line, not by its hexes.
4. **Built** (`way`, `erase_way`, `--way`, `--no-generated-path`; `crates/map-app/README.md`, "Drawn paths"). **A command first** (AGENTS.md): `way {"kind": "footpath", "points": [[e, n], ...]}` and `erase_way` over the
   control channel and MCP, and `--way` on the command line, so a picture of a drawn way can be made and tested before
   there is a tool to draw it.
5. **Built** (`crates/map-app/README.md`, "Drawn paths"). **The tool in the window.** Three palette rows, `footpath`, `track` and
   `erase path`, not one "path" entry. A left drag draws (walked every half metre, averaged over a bell curve 3 m wide so a hand's shake goes, ends kept), a click then a
   click draws straight (not Shift as planned: Shift is the stroke's), an end within 3 m of another path's end, then its
   line, snaps. The preview is a half see-through ribbon, red where the map refuses it. The eraser's drag is one undo
   step; a click on the generated path erases it. MCP first: `choose` and `drag` drive it in the real window.
6. **Measured** 2026-12-13 (`crates/map-app/README.md`, "Edit to screen for a drawn way"): 184 to 202 ms from release
   to screen on the start map, against 321 to 431 ms for painting one tile the same way. Its chunk work is 17 ms
   (one chunk) to 33 ms (three), within the aim of the 33 ms a tile's two chunks cost; the rest is the whole
   layout again (88 ms, of which the water chains 42 and the pools 18) and the pieces (76 to 81 ms), which a way
   does not change. Then the layout of a map that differs only in its ways was made from the last one's ground: 9 to 11 ms, a way on
   screen in 105 to 129 ms. Then only the pieces a way reaches were written, with the shading and the notes of the heights
   taken again: the pieces 18 to 22 ms (were 75 to 79), a way on screen in 55 to 71 ms.


Built differently from the plan: trees and reeds keep off a way by its line and its width in the scatter (not only
the grass); a way over water is refused by `TileMap::with_way` when it is drawn, as planned, and not again when a
tile is painted under it later; the share code holds the ways since format 3 (2026-12-13, see "The share code" in `crates/tiles/README.md`).

## Decided

- **The generator still makes its path, and it can be erased** (Pascal, 2026-12-13). It is the start's path: a map
  has it until a person erases it, and from then on its text says so.

## Not decided (Pascal)

- **Which kinds?** A footpath and a farm track are built; a track is two ruts with grass between (Pascal 2026-12-13). A shell path (white, of crushed shells, as on Texel) or
  a brick lane would be more.
- **Does a path cut into a slope?** A real path on a dune flattens the ground across it. Proposed: not at first; the
  way lies on the ground as it is.
