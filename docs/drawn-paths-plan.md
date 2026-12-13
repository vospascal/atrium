# Drawing your own paths: a plan

Asked by Pascal on 2026-12-13: "allowing to draw your own path would be nice, more like how they do in a city
builder". This is a plan; nothing of it is built. The walking path the generator makes is bare earth since the same
day (`Pieces::path`, `plants::on_the_path`), and that is what a drawn path builds on.

## What exists

- **One path, made by the generator** (`crates/tiles/src/layout/path/`): it picks two rim hexes, finds the cheapest way
  between them over the hexes (A*, `search.rs`), warps it into a line through the hexes' centres, and finds a gate
  where it goes through a fence or a hedge and a bridge where it crosses a water line (`crossings.rs`). 1.4 m wide.
- **The drawing draws it** in the colour of dry earth with a darker edge (`svg/layers.rs`, `path`), and its gates
  and bridges as bars.
- **The pieces carry it** (`Pieces::path`, the stretches within 2 m of each piece), and its points are in the piece's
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

1. **A drawn path is part of the map.** `TileMap` gains ways: each a line of points in world metres (the map does not
   move when it grows, so world metres stay put) and a kind (`footpath` 1.4 m, `track` 3 m: a farm track with two
   ruts and grass between them). The text form gains a line per way after the rows:
   `way footpath 12.0,-30.5 18.2,-34.0 ...`. Painting and undo work as they do for tiles: an edit gives a new map.
   Tests: the text form round-trips, and an old map without ways reads as before.
2. **The layout draws every way.** `Layout::path` becomes `Layout::ways`, the generator's path one of them (see "Not
   decided"). A drawn way is draped on the ground as the generated one is. Its gates and bridges are found by line
   intersection with the hedges, fences and water lines, which `crossings.rs` already does for a straight stretch. A way
   that crosses open water, a lake or the sea is refused while it is drawn, not afterwards.
3. **The pieces carry every way with its width** (`Pieces::path` grows a width), so the grass keeps off a track as
   it does off a footpath. Trees and reeds keep off a way by its line, not by its hexes.
4. **A command first** (AGENTS.md): `way {"kind": "footpath", "points": [[e, n], ...]}` and `erase_way` over the
   control channel and MCP, and `--way` on the command line, so a picture of a drawn way can be made and tested before
   there is a tool to draw it.
5. **The tool in the window.** A "path" entry with raise, lower, level and erase. Dragging draws: the pointer's points
   every 2 m, smoothed into a curve (Chaikin's corner cutting, which keeps the curve inside its points), drawn as an
   overlay while it is drawn, red where it cannot go. An end within 3 m of another way's end or line snaps to it. Shift
   draws straight from the last click. Release commits it; the eraser dragged over a way removes the stretch it
   touches.
6. **Measured**: what a drawn way costs from release to screen (the pieces it reaches, as a tile's paint is
   measured), with the aim of the 33 ms a tile costs.

Steps 1 to 4 can be judged in pictures before any of step 5 exists.

## Not decided (Pascal)

- **Does the generator still make its path?** It could stay as the start's path that can be erased, or a map could
  start with none and every path is drawn.
- **Which kinds?** A footpath and a farm track are proposed. A shell path (white, of crushed shells, as on Texel) or
  a brick lane would be more.
- **Does a path cut into a slope?** A real path on a dune flattens the ground across it. Proposed: not at first; the
  way lies on the ground as it is.
