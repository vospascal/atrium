# Making a map by hand: a plan

Written 2026-12-09 with Pascal. A plan, not built. It is about the *creation* part of the hex-tile
landscape (`crates/tiles`): how a person makes a map, and how it gets from the command line into
something you can touch. What the generator does with a map is in `crates/tiles/README.md`.

## What Pascal decided

- **You place by hand, and you get the place you want** (2026-12-09: "just placing by hand, start
  with paint freely, You get the place you want"). You pick a kind and put it on a tile, any kind,
  anywhere, as often as you like. The game does not hand you tiles one at a time; when he said maps
  are "placed like in dorf romantik" on 2026-12-08 he meant placing by hand, not that game's dealing.
  Dealing could be a rule on top later. It is not planned.
- **A seed makes the start, then you change it, then you share** (2026-12-08). Not a blank page and
  not a world generator. The share code is the start's size and seed plus the tiles you changed.
- **Get a feeling first** (2026-12-09: "focus on actual creation part a bit to get a feeling"). The
  first thing built is for finding out what placing should feel like, before the real screen.
- **Stand somewhere and listen is the goal** (2026-12-08). Creation ends in a spot you can stand on.
- **It is an app of its own, with its own goal** (2026-12-09: "the 2 have there own goal one more
  visual more game like with sounds the other more an app with just sounds no ui visualization
  stuff there just different"). The map app is visual and game-like, with sounds. The existing
  Atrium app (`examples/compose-scene`) is the sound app. They share the engine and the generator,
  not their screens, and the map app is not a part to be moved into the other one later.
- **Its own renderer in Rust, on wgpu, and the SVG stays as the blueprint** (2026-12-09: "i personaly
  would go more to the tinyglade route", "start with svgs for tiles like we created and then
  slowely build our shaders ... the svg can be background ... we always keep them so we can debug
  faster we layer our 3d shaders and things on top of them they are the blue print", "and use wgpu
  then"). No whole game engine. The drawing the generator makes is the first picture the app shows
  and always stays under everything: a shader is drawn on top of it, where the SVG says that
  thing is (the SVG's layer is the mask), water first as his example ("we do it on top the svg so
  we always keep the svg under it and we know where to paint on top of it"). Nothing is taken out
  of the SVG.
- **A map grows every way** (2026-12-09: "we do want that just like in dorfromantic"), also to the
  north and the west. The generator's maps keep their place on the grid for this
  (`crates/tiles/README.md`, "Changing a map by hand").
- **resvg shows the SVG, and insta is wanted for snapshot tests** (2026-12-09, both his suggestions).

## What exists, measured on 2026-12-09

- **Nothing places a tile.** A map changes by editing its text and running `atrium-cli tiles` again.
  `TileMap` can be read from text, started from a seed, arranged from counts and read from a share
  code; it has no "put this kind here".
- **The board can already grow and shrink.** A map need not be a rectangle or connected, `..` is no
  tile, and a share code holds tiles added outside the start's rectangle and tiles taken away. So
  "fixed board or growing board" is not a choice to make: you start from the seed's rectangle and
  can paint past its edge.
- **The app's editor map knows nothing of tiles.** It is the scene map of sounds and features
  (`examples/compose-scene`, `editor/EditorMap.kt`). The app reaches Rust through `crates/session`,
  which does not depend on `atrium-tiles`.
- **The layout is quick and the drawing is slow** (release build, median of three seeds):

  | start map | tiles | layout | drawing (SVG text) | SVG size |
  |---|---|---|---|---|
  | 20 x 16 | 320 | 48 ms | 415 ms | 1.9 MB |
  | 30 x 26 | 780 | 116 ms | 1061 ms | 4.2 MB |
  | 44 x 36 | 1584 | 258 ms | 2331 ms | 7.3 MB |

  So where a placed tile belongs is known fast enough to feel direct; the picture is not. Where the
  drawing's time goes has not been measured.
- **resvg draws our SVG right, in about half a second** (resvg 0.51, Apache-2.0 or MIT, pure Rust;
  a scratch test on the same three start maps). Its picture of the 20 x 16 start is the same to the
  eye as `rsvg-convert`'s: patterns, the soft edges, the clip at the rim and the labels.

  | start map | reading the SVG | drawing at 2048 px wide | at 4096 px wide |
  |---|---|---|---|
  | 20 x 16 | 164 ms | 424 ms | 1261 ms |
  | 30 x 26 | 151 ms | 506 ms | 1576 ms |
  | 44 x 36 | 199 ms | 636 ms | 1829 ms |

  The very first read took 2.6 s (the system fonts). A whole refresh of the 780-tile map is so
  about 1.8 s today: layout 0.12, writing the SVG 1.06, reading it 0.15, drawing it 0.5. The
  largest part is our own writing of the SVG.
- **The SVG's layers have no names.** The file is nine clipped groups and three softened ones in a
  fixed order; `svg/layers.rs` has one function per layer. To take one layer out, the generator
  must be able to draw the layers apart.
- **The generator's 3D model is not the way to a live picture**: 4.5 s and 78 MB at 320 tiles,
  24 s and 351 MB at 1584.

## What placing is

One tool at a time, on the tile under the pointer.

| Tool | Does |
|---|---|
| Kind | Click sets the tile to the kind picked in the palette. Drag paints every tile the pointer passes. Painting on an empty place beside the map adds a tile there. |
| Line | The same gesture with a line kind (ditch, stream, canal, dike, willows): a drag lays a chain of tiles, which the generator already joins into one line. |
| Raise, Lower | Click marks the tile raised or lowered; again takes the mark off. |
| Erase | Takes the tile away. |
| Pick | Takes the kind under the pointer into the palette. |

- **The palette** is the kinds by role, as in the README's table: grass, arable, woody, rough, open
  water, pool, lines. Each shows its colour and name.
- **What the map refuses, the tool says in plain words** and does not place: open water, a pond and
  a water line cannot be raised or lowered.
- **Undo** takes back one gesture, a whole drag included, as the scene editor does.
- **The share code** is shown and follows every change. **Save** writes the `.map` text.
- **New start**: a size and a seed.

Open, to be found out on the bench and not decided here: whether a drag should fill an area or only
the tiles it passes; whether the hex grid shows while you paint; how a tile looks between being
placed and the picture settling.

## Steps

Steps 1 and 2 are built (2026-12-09) as `crates/map-app`; its README says what is checked and
what is not.

1. **A window with the blueprint.** A new binary crate: winit for the window, wgpu for the drawing
   (Metal on the Mac), resvg to turn the generator's SVG into a texture. A start map from a size
   and a seed, pan and zoom. Done when the map we know from the pictures stands in a window.
2. **Placing.** The tools above. The placed tile is drawn at once by wgpu as a flat hex in its
   kind's colour, and the blueprint follows when the generator has drawn it again, off the frame's
   thread. Needs a way to put a tile on a `TileMap`. The share code follows. Done when Pascal can
   make a map by hand from a start, share it, and say what feels wrong.
3. **Masks, and a quicker blueprint.** The generator draws a layer alone as a picture of its own,
   which is the mask that says where a shader paints. Measure where the 1.06 s of writing goes
   before changing it; a refresh of the 780-tile map is 3.0 s in the app today (layout 0.12,
   writing the SVG 1.08, reading it 0.15, drawing it at 4096 px 1.69).
   **Experiment, 2026-12-09** (outside the repo, the finished SVG cut into pieces after the fact;
   780 tiles, 4 px/m, 14 cores, labels not drawn): the picture as squares of 128 m fixed to the
   ground, each a small SVG of its own holding only what reaches into it, long lines and fields
   cut to the square. A piece counts as changed when its text differs.

   | one tile | pieces changed (of 56) | reading and drawing them | whole wait |
   |---|---|---|---|
   | changed inside the map | 6 | 31 ms | 0.46 s |
   | added at the north edge | 1 | 3 ms | 0.41 s |
   | added at the west edge | 2 | 21 ms | 0.42 s |
   | removed at the edge | 10 | 35 ms | 0.45 s |
   | removed inside the map | 12 | 61 ms | 0.51 s |

   The wait was 3.0 s. What is left is the layout (0.12 s) and writing the whole SVG (0.30 s),
   both whole-map work: on 1584 tiles they are 0.27 + 0.65 s and the pieces 20 to 100 ms.
   Opening the map: every piece in 0.11 s, against 1.7 s for the page in one render. Three things
   it taught: (1) a piece drawn out of the whole parsed drawing costs 92 ms, as a drawing of its
   own 3 to 30 ms, because blurred groups and the clip path cover the whole map; (2) a long line
   kept whole makes every piece it passes look changed (46 of 56 pieces for one tile) until it is
   cut to the piece (6 of 56); (3) the paper rect and the two-decimal viewBox make every piece
   differ a little when the map grows, so a piece must be drawn in the world's coordinates and on
   transparent. So the order after the chunks in the app: the generator writes per piece (the same
   groundwork as the masks), then the layout by search from the changed tile.
   **Built, 2026-12-09.** The generator makes its drawing as a list of shapes and writes it whole
   or per piece (`Layout::pieces`, `crates/tiles/README.md` "Pieces of the drawing"); the app
   draws a chunk from its piece and redraws the pieces whose fingerprint changed
   (`crates/map-app/README.md`). Measured in the app, release, 14 cores: one tile on 780 tiles is
   0.42 to 0.46 s (1 to 10 of 56 pieces, read and drawn in 9 to 43 ms), on 1584 tiles 0.95 to
   1.0 s; opening is 0.57 s and 1.17 s. The wait was 3.0 s in the morning. What is left is the
   generator's: `Layout::new` 0.11 s and `pieces()` 0.31 s on 780 tiles, both over the whole map.

   **Next for the wait, in this order:** (a) the relief (height samples, contours, shading) made
   per piece and kept between changes, since it is most of `pieces()`; (b) the layout by search
   from the changed tile; (c) the generator made local where it is not: reeds walked from a
   line's start, contours joined in another order, flow arrows at shares of a line's length make
   far pieces change text when a line grows (15 of 20 far pieces kept on the 30x26 start, seed 1,
   when two rows and columns are added).
   **Perspective, 2026-12-10.** The app looks at the ground at an angle with a real camera (tilt 0
   to 70 degrees, turn, 35 degree field of view); the pieces lie on the ground and each gets a
   sharper picture when the camera is close. The ground is still flat: the one function that
   gives a ground point its height returns 0, and real height and things that stand up come
   next. Empty places that touch the map show as pale spots, and `atrium-map --blank` starts
   from one tile. The controls are Pascal's: left drag turns, middle or right drag moves, the
   wheel zooms about the centre; a left click places. Open: a share code for a map that did not
   come from a start map, and more than one level of raising.

   **Real height, 2026-12-10.** A piece says how high its ground is (`Pieces::heights`, a sample
   every metre, the ones the contours were traced on) and the app draws each chunk as ground
   that rises, at real heights, with depth, a soil wall where the map ends, and a pointer that
   lands on the raised ground. A frame is 3 to 6 ms; the meshes of one edit are 0.4 ms. Next:
   things that stand up (trees first), and raising a tile more than once.

   **Trees that stand, 2026-12-10.** A piece says which trees stand on it (`Pieces::trees`) and
   its drawing leaves the crowns out; the app stands each tree on the ground as a crown on a
   trunk in the drawing's own look (flat colour in three tones, a dark line round the crown, a
   soft shadow). 3,120 trees on 780 tiles; a frame is 4 to 11 ms. Open: the trees' proportions
   are the model's (long thin trunks) and have not been judged by Pascal; reeds, fences, gates
   and bridges still lie flat; the camera can end up inside a crown or a hill.

4. **The first shader on top: water.** The app's water shader draws over the SVG where the water
   mask is. What it needs from the generator is pulled out by this step and no earlier: the mask
   and which way the water flows (direction and speed are already recorded). A key hides the
   shader to see the SVG under it.
   **Built, 2026-12-10.** A piece says where its water is (`Pieces::water`: the water alone as a
   drawing, what the drawing draws over it, and depth, flow and kind per metre), and the app
   paints living water over the drawing with a look per kind: wind ripples on lakes, marks that
   follow the flow in streams and canals, swell and a surf line on the sea, from real sizes
   (`crates/map-app/src/waves.rs`). `W` hides it. Target: Pascal's sketch
   `docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png`. Not as close as the sketch yet:
   the sea has one surf line where the sketch has three or four (a real 0.25 m swell on the
   generator's 1:13 beach breaks only in the last 6 m), and canals are smoother and sparser.
   Next, wanted by Pascal the same day: depth of field that adapts to zoom (modes to judge by
   eye) and HBAO, as passes over the finished frame.

   **Flow, wind and the bench, 2026-12-10.** Pascal: "the water inland should flow towards sea
   always", waves "should depend on the wind", and at a river mouth "it's not like a cut in the
   water, it flows through continuously". Built: every line runs to the sea and the river (lake
   tiles) has a flow field; the bed runs on through a mouth; the app has a wind (speed and
   direction, keys `+ - , .`) that sets the sea's waves and the ripples, and marks carried by the
   flow. And the way shaders are made from now on (his wish: standalone first, few tiles, faked
   surroundings, tested, easy to change): the bench, `atrium-map --bench`, with scenario files,
   live reload, approved pictures and a sheet; see "Shaders and the bench" in
   `crates/map-app/README.md`. Open: the sea's surf is far from the sketch (in work in the bench);
   the generator's sea bed (1:13, 2.5 m) is not a real beach and whether to change it is undecided.

   **In the queue, noted 2026-12-10 (Pascal): sandbanks in a wide river mouth.** His words: "if its
   wide might have sand bank if not just normal". Target picture: the right half of
   `docs/sketches/river-mouth-tiles.png` ("Tidal sandbanks"): bars of sand that split the mouth
   into curving channels, pale shallows round them. A generator matter (land in the water, by the
   width of the mouth); nothing makes them today. Not started.

5. **The next ones, one at a time.** Ground and its patterns, height and a tilted view, trees.
   Each is drawn over the SVG by its mask and can be hidden. Not ordered here; each gets its own
   plan when it is its turn.
6. **Sounds: stand and listen.** Pick a spot on the map; what is within earshot of it, with distance
   and direction, becomes the scene the engine plays.

## Tests

- **insta for what reads as text.** The start maps are frozen today as three fingerprints, which
  say that a map changed and not where. The map's text is small and readable, so as a snapshot a
  change shows as the tiles that moved. The same holds for `Layout::summary`. insta is a
  development dependency only (1.49, Apache-2.0); the crate still has no dependency for its users.
- **Pictures for the drawing.** A changed drawing as a text diff of a 2 MB SVG tells little. With
  resvg in the tests' tools a before and an after picture and their difference can be made by the
  suite itself, which is what was done by eye until now.
- **The app's decisions stay pure**: which tile is under the pointer, what a gesture changes, what
  an undo restores are functions without a window, tested without a device (`AGENTS.md`, "keep
  the decision pure").

## Not decided

- **An entity system** (`bevy_ecs`, as Tiny Glade uses). Nothing in steps 1 to 4 moves by itself,
  so it is not taken in now; it is pulled in when something lives on the map.
- **The app's name.** It is `atrium-map` in `crates/map-app` for now.
- **Whether it must run on iPhone and iPad.** wgpu does; nothing here is checked there.

## What other advice said, and what we do with it

Pascal asked another assistant, which did not know this repository, how two games in the genre are
built and how to start. Taken: SVG first and kept as the debug view, resvg, insta, wgpu, shaders
that grow out of the SVG's patterns. Not taken, with the reason: a sound library or middleware
(Atrium's engine is the sound); a hex crate (the generator has its hex arithmetic); "first move the
output from SVG to map data" (already so: `Layout` is the data and the SVG reads it); a cached
picture per hex with its six neighbours (a tile here changes borders, fences and creeks further
away than its neighbours, so how far a change reaches must be measured first).

## Not in this plan

- Dealt tiles, scores, or any rule about what may go where beyond what the map already refuses.
- Placing models, animals or sounds on the map (Pascal 2026-12-08: leave them out for now).
- A bigger or different start map; the seed start is a convenience and a source of test maps.
