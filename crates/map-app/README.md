# atrium-map

A desktop app (macOS first) that shows the hex-tile landscape of `atrium-tiles` in a window and lets a
person paint tiles on it. It is the first two steps of `docs/map-creation-plan.md`: the blueprint in a
window, and placing by hand. No audio, no game engine, no UI toolkit: winit for the window, wgpu for the
drawing, resvg to turn the generator's SVG into a picture. ("Blueprint" is the page's picture of the map,
the generator's drawing as the window shows it; the session and the worker still say so.)

```text
atrium-map [--start <columns>x<rows>] [--seed <n>] [--file <path.map>] [--timings] [--threads <n>]
atrium-map --picture <out.png> [--size <w>x<h>] [--scale <f>] [--view <east>,<north>,<metres across>]
           [--paint <row>,<column>=<kind or tool>]... [--choose <kind or tool>]
           [--unrefreshed | --patched] [--seams]
```

`--picture` draws one frame offscreen with the window's own drawing code and writes a PNG. It is how the
app is looked at without a screen, and how a close view, a retina scale (`--scale 2`) or a painted state is
checked. It does not go through winit, so input is not covered by it. `--patched` draws only the pieces
whose fingerprint the `--paint`s changed, then draws every chunk again from its piece and says how the page
differs from that (it must not: 0 of 255 in 0 pixels); with a `--view` it also has the close view rest
before the edit and draws it again after, as the window's thread does. `--seams` draws the frame twice, once
from the chunks and once from the generator's whole drawing in one piece, and says how far they differ (the
chunks' pixels, their gutters, the frame, and at a close view the close picture), overall and within 2 px of
a border.

## How it is built

Decisions are pure and tested without a window or a GPU; the window and the GPU do what they decide.

| file | decides |
|---|---|
| `view.rs` | pan, zoom about a point, screen point to metres and back, limits |
| `screen.rs` | what a scroll, pinch, wheel or click means; which chunks, close picture and palette are current |
| `chunks.rs` | the page as chunks, one for each of the generator's `Piece`s: their ground, which touch a rectangle, the order to draw them |
| `plan.rs` | from two lists of fingerprints, which pieces to draw and which chunks to drop |
| `shown_page.rs` | which chunks of the window are in, whatever order they arrive in |
| `extent.rs` | the ground the page covers, from the map's tiles |
| `scene.rs` | the frame as an ordered list of draws in pixels |
| `session.rs`, `tool.rs`, `stroke.rs`, `history.rs` | what a gesture changes, the refresh bookkeeping, undo |
| `sharpen.rs` | when the close picture is asked for, and when a shown one is stale |
| `close_picture.rs` | where each piece's square falls in the close picture, which pieces to draw again |
| `palette.rs`, `palette_svg.rs` | the rows and the SVG they are drawn from |
| `command_line.rs`, `shortcut.rs`, `page_frame.rs` | argument parsing, key shortcuts, the frame of the whole drawing (`--seams` only) |
| `renderer.rs`, `gpu.rs`, `offscreen.rs`, `app.rs`, `workers.rs`, `pipeline.rs`, `piece_draw.rs`, `parallel.rs`, `rasterise.rs`, `seams.rs` | carry it out |

## Decisions that look wrong and are right

- **The camera is in metres, and the page's extent is worked out from the map's tiles.** The page grows
  when a tile is added at an edge; the map must not jump. Only the first page fits the view. A piece
  says nothing of the map it came from (that is its point), and the union of the pieces is up to 127 m
  too big on every side, so the view could not be fitted to it. `extent.rs` reads the tiles from the
  text form of the map (`at <row> <column>`, then a line per row, `..` for no hex; the one stable way out
  of `TileMap` that says where every tile is), takes the corners of every hex and adds the 6 m margin the
  generator draws. A test holds it to the generator's own frame (`map_svg`'s `viewBox`) to a centimetre.
- **Pictures and the target are not sRGB formats.** Colours are bytes in the sRGB encoding all the way,
  so nothing converts and `TileKind::colour` comes out as that colour. An sRGB target would brighten
  every flat hexagon against the blueprint beside it.
- **A chunk is a `Piece`, one to one, and the generator says which ones changed.** The page is the
  generator's 128 m squares fixed to the world, each drawn at a fixed 4 px/m (512 px); `chunks::ground`
  is tested against `Piece::corner`. After an edit the map is laid out, cut into pieces
  (`Layout::pieces()`), and the fingerprint of every piece is compared with the fingerprint of the chunk
  already shown (`plan.rs`): pieces that are new or differ are drawn, on-screen ones first, on all cores,
  and each goes to the window as it lands; chunks whose piece is no longer in the drawing are dropped; the
  rest are left alone, and that is exact by construction, not by a tolerance: `--patched` draws every
  chunk again from its piece after an edit and the page differs in 0 pixels. This replaced a rule that
  guessed what an edit reached (the changed hexes grown by four tiles, a settling pass for the rest after
  a pause, the SVG's frame moved onto a grid and its paper cut out of the text); all of it is gone, and
  with it the half-second after a pause when half the cores drew chunks nobody asked for. 4 px/m: 6 px/m
  (what the generator writes for the whole drawing) made 1.8 times the pixels for a map that is shown at
  one to three px/m, and the close picture draws anything closer than that.
- **Each chunk's picture has a gutter of 16 px (4 m) of its neighbours' ground, and the quad shows only
  the inside.** Without it the GPU's smoothing at a chunk's border repeats the chunk's own last row
  instead of reading the neighbour's, a visible line when zoomed in. The piece draws everything within
  6 m of its square (the generator's margin: half the widest stroke, 8 m, and a metre), so the gutter
  has real ground in it and not a cut edge; the picture is drawn through a transform that shows 4 m more
  on every side. The gutter is 16 so that it is still a whole pixel at the fifth level (16, 8, 4, 2, 1),
  so a chunk has five levels and not the full chain (`image.rs` tests that the levels of a chunk are the
  levels of the same pixels in one piece, as far down as the gutter reaches).
- **What resvg does at the edge of a picture shows in the outer 6 px of the gutter, and nowhere else.**
  A blur has nothing beyond the edge of the picture to blur with and a round shape just outside it leaks a
  row; the gutters of 30 chunks differ from the whole drawing by up to 109 of 255 within 6 px of the
  picture's edge (1 461 pixels) and by at most 17 of 255 further in (350 pixels over 4 of a million). The
  inside 512 px, which is what is shown, is not affected. `seams.rs` counts the band apart (`EDGE_BAND`),
  so that a stroke along a cut edge would show up as a difference further in; none does. Pieces are not
  drawn with a margin beyond the gutter: a margin of 16 to 128 px more made no difference in the earlier
  design either.
- **Each piece is read again every time it is drawn; the parsed tree is not kept.** Reading a piece
  is 1 ms (56 pieces: 52 to 63 ms of thread time), drawing it 26 ms, so a cache of trees would save 4
  percent of the drawing and hold every piece's tree in memory. The jobs are therefore independent
  (`parallel.rs` hands each piece's picture back in the order they finish), and nothing is shared
  between threads but the fonts.
- **The fonts are read once, by drawing one letter, beside the first layout** (`rasterise::load_fonts`).
  The resolver reads the system's fonts when text first needs one, not when it is made, so the first
  version's "read the fonts at start" did nothing (2 µs), and the first piece with a height number made all
  twelve threads wait for the one that read them: reading 56 pieces cost 1.6 s of thread time (28 ms each)
  where it costs 60 ms. Read on a thread of its own at start it is 125 to 165 ms here (2.6 s was measured
  once, cold) and overlaps the layout, so the first load never waits for it unless the layout is
  quicker. The palette's labels wait for it too, once.
- **The page is drawn from the pieces only; the generator's whole drawing is read for `--seams` and
  nowhere else** (`seams.rs`, `WholePage`). It is the reference the chunks and the close picture are
  measured against, not a path of the app.
- **A chunk arrives if its piece is on the page, in any order** (`shown_page.rs`). The refresh runs one at
  a time on one thread, so the events of one edit come in order; what is out of order is the chunks of a
  refresh, which land as they finish. There is no revision per chunk any more: the old rule (an older
  revision never replaces a newer) was for two threads drawing the same chunks.
- **The close picture is drawn from the pieces too, a piece at a time, and kept per piece**
  (`close_picture.rs`). Each piece in view is drawn at the view's scale into the box of the picture its
  square covers (rounded out to whole pixels, over the paper), on all cores, and the boxes are laid
  together with no clipping: a piece holds everything within 6 m, so a pixel on the border of two is
  complete in either. The pictures are kept for that view with the fingerprint each was drawn from, so
  after an edit only the pieces that changed are drawn again. An edit that changes no piece in view
  leaves the shown picture alone (`Screen::page_arrived` says whether the edit reaches the view); one that
  does drops it when the page arrives, which is after the layout and the cut, so the view is soft only
  for the chunks and the redraw. The worker draws the close view again itself after such an edit (the
  window already asked for it) rather than wait for the app to ask again.
- **Four threads of worker, not one.** The refresh and its chunks (and the close pictures, after them),
  the fonts, the palette. Each takes only the newest request: ten edits during a refresh are one refresh
  after it, and the app asks again when one finishes if the map changed. A refresh in progress is not
  abandoned for a newer edit: the session asks for one at a time. Skipping a refresh loses nothing, since
  the pieces drawn are compared with those of the newest map.
- **A step of the history is the map to go back to, not the inverse of each change.** Restoring a tile's
  kind, mark and absence one by one is where undo bugs live; a map is some hundreds of tiles.
- **The flat hexagon of a change goes when a blueprint of that revision or a later one arrives**, not
  when "a refresh finishes": an edit made during a refresh is still shown flat after it.
- **Painting where there is no tile is refused unless it touches one** (`tool.rs`). The neighbours are
  found from `Place::corners`, so the app has no hex arithmetic of its own.
- **A drag walks the line between two pointer reports** (`stroke.rs`), or a quick drag skips tiles.
- **A map file that exists and does not read is an error**, not a quiet fall back to the start map, or
  Cmd+S would overwrite the person's file with something they never saw.

## Measured (release, this Mac, 14 cores, 13 draw threads unless said)

30x26 start (780 tiles): a page of 56 pieces. 44x36: 108 pieces. From an edit to the changed chunks being
in the window, split (`--patched --timings`, which does what the window's thread does without the event loop):

| | 30x26 | 44x36 |
|---|---|---|
| first load: layout, pieces, read and draw (wall), upload | 0.11, 0.31, 0.13, 0.01 s = 0.57 s | 0.26, 0.65, 0.23, 0.02 s = 1.17 s |
| first load, 1 thread | 0.12, 0.32, 1.29, 0.01 = 1.7 s | 0.26, 0.68, 2.42, 0.03 = 3.4 s |
| first load, 4 threads | 0.12, 0.31, 0.32, 0.01 = 0.75 s | 0.26, 0.69, 0.61, 0.02 = 1.6 s |
| a tile inside the map | 6 of 56: 0.11, 0.31, 0.03, 0.002 = 0.45 s | 5 of 108: 0.28, 0.65, 0.04, 0.001 = 0.97 s |
| a tile added at the north edge | 1: 0.11, 0.30, 0.007, 0.0004 = 0.42 s | 3: 0.27, 0.64, 0.03, 0.001 = 0.95 s |
| a tile added at the west edge | 2: 0.11, 0.32, 0.03, 0.001 = 0.46 s | 4: 0.26, 0.68, 0.02, 0.001 = 0.96 s |
| the largest change seen (a tile at row 18, column 22) | | 38: 0.23, 0.66, 0.12, 0.008 = 1.0 s |
| a tile inside, 1 thread / 4 threads | 0.19 s / 0.07 s drawing | 0.16 s / 0.06 s drawing |

Before the pieces the same edits took 0.62 to 0.69 s on 30x26 and 1.15 to 1.27 s on 44x36, the first
load 1.42 s and 2.9 s; the settling after a pause took another 1 to 4 s. What is left is the
generator's: layout and cutting are 0.42 s of 0.45 on 30x26 and 0.92 s of 0.97 on 44x36. Reading a piece
is 1 ms and drawing one 26 ms on one thread on average.

Fingerprints: one tile changes 6 of 56 pieces inside, 1 at the north edge, 2 at the west edge on 30x26
and 5, 3 and 4 of 108 on 44x36; a tile that reaches farther (row 18, column 22) changed 38. `--patched`
then compares every chunk with its piece drawn again: 0 of 255 in 0 pixels, every time.

`--seams`, the frame drawn from chunks against the frame of the whole drawing in one piece, largest
difference of any channel over the whole frame and within 2 px of a chunk border (30x26, 1440x900):

| view | whole frame | at the borders |
|---|---|---|
| the whole map | 5 of 255, 1 pixel over 4 | 2 |
| 1500 m across | 2 | 2 |
| 700 m across, ~1.4 px/m | 4 | 3 |
| 300 m across | 12 (225 pixels over 4) | 4 |
| 40 m across at a chunk corner (`256,-256,40`) | 11 (233 over 4) | 2 |
| 12 m across at a chunk corner (`256,-256,12`) | 11 (591 over 4) | 2 |

The close picture, from the pieces, against the whole drawing at the same scale (largest of 255, pixels
over 4 of 1.1 million, largest within 2 px of a piece border): 40 m across at a corner 23, 788, 8; 12 m
across 35, 1 853, 11; 100 m across 24, 979, 9. The chunks' own pixels against the whole drawing: at most 27
of 255, with 5 290 of 9.95 million on-page pixels over 4 (182 within 4 px of a chunk border, 5 108 further
in: noise, not a seam, since the border is 3 percent of the area and holds 3 percent of the differences).
Those are the rasteriser anti-aliasing cut shapes and a whole path differently; the whole drawing has
nothing beyond its page, so pixels off it are left out (a piece draws to 6 m past the map's frame).

- Sharpening at rest from the pieces: 4 pieces at 1440x900, 60 m across, 127 ms (it was 0.55 to
  0.7 s from the whole tree); 441 ms at 2880x1800; 4 pieces at 40 m across (~30 px/m) 70 ms and at 12 m
  across (~100 px/m) 71 to 98 ms. Very close (6 m across on 2880x1800, ~400 px/m) it is 460 ms for the 4
  pieces, and 377 ms for the one piece at 1440x900: what resvg does for one piece's shapes grows with
  the zoom, and one piece is one core. After an edit that changes ground in
  view the close view is soft from the page arriving (after the layout and the cut) until the redraw: the
  changed pieces' chunks (0.04 s) and the changed pieces' close pictures (0.07 s at 40 m), about 0.11 s
  in all at 30x26; an edit elsewhere never makes it soft. At a corner a tile changes all four pieces
  in view, so none is kept; with a view of several pieces the unchanged ones are laid together as they
  were (tested in `close_picture.rs`).
- One edit including the share code: under 1 ms.

## Known gaps

- **Input has only been tested as logic.** Nobody has watched the window: pan direction on a trackpad,
  the pinch's scale, the wheel's feel and chunks appearing as they land are untested by eye. The window was
  started and ran 9 s with `--timings` and nothing on stderr but the timings; `--picture` frames of
  the whole map and of a 60 m view were looked at and are right (the labels read, the hatching and the
  trees are there).
- **The edit is the generator's.** 0.42 s of 0.45 s on 30x26 and 0.92 s of 0.97 s on 44x36 is
  `Layout::new` and `Layout::pieces()`, run again from nothing for every tile; the app's part is 30 to
  120 ms. A change that made the layout incremental would be the generator's.
- **A refresh in progress is not abandoned for a newer edit**; with a slow drag each edit waits for the
  one before it (0.45 s on 30x26).
- **The extent reads the text form of the map**, which is a parse of another crate's output; a
  `TileMap::bounds` would replace `extent.rs`.
- **A very close view is slow to sharpen** (0.38 to 0.46 s at ~400 px/m) and soft for that long after an edit in
  view.
- The first piece with text waits for the fonts if the layout was quicker than they are (up to 0.17 s warm;
  the cold read was 2.6 s once and was not measured again).
- The palette is 700 logical pixels tall; a shorter window cuts the last rows.
- There is no hover outline, no new-start command, no save as. The window title is the only place a
  refusal shows.
