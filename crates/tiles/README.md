# atrium-tiles

A hex map where each tile only has a *kind* (twenty-three of them: pasture, wood, lake, sea, ditch, dike,
willows, marsh, chalk, slate, ...) and, if it is land, perhaps a mark that raises or lowers it into a hill or a hollow,
turned into a *layout*: merged regions with organic outlines, what stands on the border
where two kinds meet, lines of water, raised ground and planted lanes that run through the tiles and
split them into sides, tidal creeks that a marsh grows, one walking path with bridges and gates and the paths a person draws (ways), trees, pools,
reeds, drifts of heather, of marram and of dune grass, and a height over all of it (lines of equal height are drawn, heavy and numbered every fourth, with dashed
half-way lines on gentle ground, ticks that point downhill on the innermost lines and the heights of hilltops,
and the slopes and the depth of water are shaded). The layout is drawn as a vector outline (SVG), from above or tilted: seen from the
south, 50 degrees above the horizon, with the trees standing up and the cut faces of the block showing.
It is also made into a 3D model, one height function over the whole map turned into triangles, and written as a
glTF binary (`.glb`) that Blender opens.

It is a prototype to look at. Later each tile's outline gets replaced by real art and more kinds
get added, so what matters now is that the geometry is right and that the same map and seed give
the same bytes. The vocabulary is there to express Dutch landscapes: a polder with straight ditches,
a canal, a dike with a pond behind it, a stream valley, a bog with pools, an orchard, bulb fields,
salt marsh with tidal creeks, dunes and sea. No audio, no engine type, no dependency, and nothing that knows Blender
(a `.glb` is a file Blender can read; the crate only writes it).
**Nothing outside the `atrium-cli tiles` command consumes the layout yet.**

```text
atrium-cli tiles (--map <file> [--share <columns>x<rows>]
                  | --pick <kind>=<n>,... [--raise <n>] [--lower <n>] [--patches calm|mixed]
                  | --start <columns>x<rows> | --code <share code>)
                 --out <file.svg|file.glb|file.map> [--seed <n>] [--view top|tilted]
```

`--pick pasture=8,wood=5,lake=3` arranges that many tiles of each kind into one compact map from
the seed and prints it as text; save that, edit it by hand, and give it back with `--map`. The seed
is used for both the arranging and the layout (default 1). The extension of `--out` chooses what is written:
`.svg` is the drawing, `.glb` the 3D model and `.map` the map as text (from any source, with no layout made);
any other extension is an argument error that names all three, and `--view` with a `.glb` or a `.map` is one
too (a model and a text have no view). `--start 30x26` makes a start map, see "Start maps" (`--coast dutch|chalk|cornish` says of which coast, the Dutch one when it is not given; it also prints the share code of that map, see
"The share code"). `--code <code>` reads a share code back into a map (the fourth source; it takes no `--raise`, `--lower` or
`--patches`, the code stands for a finished map, marks and all); `--map <file> --share 30x26 --seed 7` prints the code of the
map as changes on the start map of that size and seed. With `--code`, `--seed` is the seed of the layout only: the code holds the map,
not the seed the layout is drawn with. `--raise 3 --lower 2` raise and lower that
many land tiles, in groups; `--patches calm|mixed` says how big the patches of land are (calm, the
default, is one patch of each land kind where the board allows). All three go with `--pick` only: with
`--map` they are an argument error, because the marks are written in the map. `--view` is `top` (the
default) or `tilted`; anything else is an argument error that exits with 2. Lines are laid first, as
chains of tiles, then ponds and open water, then land grows round them (see "Arranging").

```rust
let map = TileMap::parse(text)?;              // or TileMap::arranged(&Picks::new(&[(TileKind::Wood, 5), ...]).raised(3), seed)?
let layout = Layout::new(&map, seed);
let svg = layout.svg(View::Top);   // or View::Tilted
let glb: Vec<u8> = layout.glb();   // the same layout as a 3D model, glTF binary
```

## The text form

One line per row, the top row north, one token per column, separated by white space. A token is the
**two-character code** of a kind, or `..` for no tile (one `.` alone is an error). Odd rows sit half
a hex to the right ("odd-r"). Blank lines and lines starting with `#` are skipped and do not count
as rows. A map need not be connected. A text is moved to its corner (first row 0, first
column 0), so two maps drawn in different places of a text are equal when they have the same shape, kinds and
marks, unless it says where it lies: a line `at <row> <column>` before the first row gives the place of the
first token of the first row (`at -2 -1`), and the map lies there. A map changed by hand keeps its place on the
grid and can lie north and west of the corner ("Changing a map by hand"); it is written with that line, and a map
in its corner is written without it, as it always was. `TileMap::parse(&map.to_string()) == map` holds for both.
No kind has the code `at`. The code of a kind lives in that kind's rules file.

After the rows come the **lines about the paths**: a line for each way drawn on the map, `way footpath 12.3,-30.5
18.2,-34.0` (a kind, `footpath` or `track`, then points as east,north in metres, with a comma and no space), and the
line `path off` when the path the generator makes was erased. They may come in any order and only after the rows.
The points of a way are metres on the grid, so **a text with a way line stays where it is read** (it is not moved to
its corner) and is written with the `at` line even when it lies in its corner. A map without ways and with its path
reads and writes exactly as before. Points are kept as whole decimetres, so a way is `Eq` and reads back as written.
`way` and `path` are not codes of a kind. The line `storm 5` (a whole number of days, said once, among the lines about
the paths and after them when written) says it is five days since a storm, which the bar and the muis of a sandy
beach follow ("A sandy beach has a bar, a trough and muis"); a map without it is the beach as it was before the
line existed. `storm` is not the code of a kind.

The lines `height <row> <column> <metres>` (`height 126 54 14.46`, one for each tile that has a number, in any order
among the other lines and after the rows) give the ground of a tile a surveyed height, from 0 to 1000 m to the
centimetre: see "Surveyed heights" below. Row and column are as the rows of the text count them, so **a text with
height lines stays where it is read**, as one with ways does, and is written with the `at` line. `height` is not the
code of a kind. A number may stand on a tile of any kind, water too: it is used where the tile is ground.

A code may be followed, with no space, by a **mark**: `+` raises the tile and `-` lowers it, `he+` a
raised heath tile and `pa-` a lowered pasture tile. Land can carry a mark, and so can a dike and a willow
lane (a raised line carries the ridge across); open water (lake, sea), a pond and a water line (stream,
ditch, canal) cannot, because water stands at one level (the rules say which, by role: `Role::water`).
`la+` is an error that says open water cannot be raised or lowered; `he++`, `he+-`, `+he` and `..+` are
not tiles. A map with a mark is written with every column three characters wide so the marks line up
and a person can edit it (`he  he+ pa-`, odd rows indented two spaces, no trailing space); a map
without marks is written as it always was. A map written back and read again is equal, and written a
second time is the same text. The example is `art/map/tiles/hills.map`.

| role | kinds (code name) |
|---|---|
| ground, Grass | `pa` pasture, `me` meadow, `ha` hay, `da` damp |
| ground, Arable | `cr` crop, `bu` bulbs, `or` orchard |
| ground, Woody | `wo` wood, `ca` carr |
| ground, Rough | `he` heath, `bo` bog, `sa` sand, `ma` marsh, `ch` chalk, `sl` slate |
| open water | `la` lake, `se` sea |
| pool | `po` pond |
| line, water | `st` stream (winding, 3 m), `di` ditch (straight, 2 m), `cn` canal (straight, 8 m) |
| line, raised | `dk` dike (winding, 4 m crest) |
| line, planted | `wi` willows (straight, 2.5 m lane, grown weeping willows 12 m tall every 14 m on both sides, the sides 8 m apart) |

## The model

- **A tile only has a kind, and perhaps a mark.** Everything else (what stands between two tiles, where
  the path goes, where a stream ends) is decided by the layout from the neighbours. The mark (`Lift`,
  `src/lift.rs`: raised or lowered) is the one thing besides the kind that the text form writes, and
  it says only that, not how high: that is the kind's `rise` and the height's business.
- **A kind has a role, and the role is data.** `Role::Ground(Land)` (land: a class, Grass, Arable,
  Woody or Rough, and the height data `level`, `roughness`, `wavelength`), `Role::OpenWater(Bed)`
  (how the bed falls away), `Role::Pool(Basin)` (a pond's depth), `Role::Line(LineRules { family,
  straight, width })` where the family carries what is particular to it: `Water(Channel)` and
  `Raised(Ridge)` a cross-section, `Planted(Row)` the row of trees along it (spacing, distance from
  the middle, crown). So a land kind cannot carry a bed and a line cannot carry a level. How a kind
  *clumps* when a map is arranged lives in `Land`, `Bed` and `Basin`, because only those grow by
  clumping; a line is laid as a walk and reads its `straight`. The layout
  asks the rules what a kind is and never matches on a kind's name; only `kinds/` and `meet.rs` do
  (`meet.rs` for the pairs that are exceptions to their classes, and for the one border that is a
  raised bank, the sea dike). A kind's rules also carry its fill, its walk cost, an SVG pattern, tree
  rules, pool rules and creek rules, where it has them. What the path may do with a line is a
  question to the family (`is_walkable`: a dike and a lane may be walked along as well as across, a
  water line only crossed, by a bridge), and so is what joins what (`joins`).
- **A ground is a kind whose role is Ground or OpenWater, and the ground map is per sixth.** A hex
  is six sixths: the sixth of corner `c` is the kite centre, door `c - 1`, corner `c`, door `c`.
  A land or open-water hex has all six of its own kind. A *line hex* is cut by its line into
  *sides*, the runs of sixths between consecutive line directions, and each side takes the land on
  its own side, by rounds of votes: every half-edge on the side's rim that faces a sixth whose
  ground is already known and is land gives that ground one vote. Round one counts only land
  hexes, later rounds count what earlier ones settled, and all sides of a round are decided from
  the state before it, so the order does not matter; a tie goes to the earlier kind in
  `TileKind::ALL`. A side that never gets a vote takes the *bank ground*: the land kind most common
  ring by ring outwards from the hex (pasture if the map has no land). A pond is one side of all six
  sixths. The map still stores one kind per tile; sides are computed from the lines and never stored.
- **Borders are where the ground on the two sides of a segment differs.** A segment is half a hex
  edge (door to corner, between a sixth of one hex and a sixth of its neighbour) or a spoke (centre
  to door, between two sixths of one hex, which can differ only along a line). A *chain* is a run of
  such segments through nodes (corners, doors, centres) that are not junctions. A *free* chain is
  half-edges only: through the doors, then either *grown* (smoothed over a few tiles) or *laid out*
  (straight stretches), see "Grown borders are smooth, laid-out borders are straight". A *line-borne* chain is spokes
  only, and its points are copied from the line, so the border and the line are the same points and
  the two regions it separates share every point of it. Its `border` is `None`: nothing stands on a
  line, so nothing is drawn, no gate or reeds are made. A region is a connected set of sixths of one
  ground, so two sides of a line with the same ground are one region and the line is drawn over it.
  The sixths are cut at the spokes, but a line need not pass through the centre (see "Lines cross
  their hex" below): the topology stays in sixths and the geometry is the line's own points, whichever
  way it runs between the doors. So the course of a line comes from one place, `Line::points`, and the
  border, the cross-section in the height, the reeds, the flow, the path's bridges and the 3D model
  all read it, and the drawn line and the ground border cannot disagree.
- **Open water is a kind, not a count of tiles.** A lake or sea hex is a region like any land: one
  lake hex alone is a rounded blob through its six doors, adjacent lake hexes merge. A pond never
  merges and is never a lake.
- **Centres, doors, corners.** Hexes are pointy-top, `SPACING` 29.44 m apart centre to centre, in
  metres with x east and y north. A hex has a centre, six corners (each shared by up to three
  hexes) and six doors (each edge's midpoint, shared by two). Corners and doors have integer keys
  from the lattice they sit on, so chaining edges never compares floats.
- **Lines cross their hex from door to door.** A line hex has *links*: doors through which the line
  goes on into the next hex. They are found in steps (`links.rs`): every line is a candidate to link
  to every adjacent line of its own family and a water line to every adjacent pond; then a line tile
  that touches a run of a *wider* line it joins keeps one link into it, the one most nearly straight
  ahead of its own run; then, of any three hexes that all touch each other and are all linked, one
  link is dropped (see the decisions); then a water line with fewer than two links of its own takes
  links to adjacent open water until it has two, the one most opposite to its first link first, so a
  canal that runs along a lake is not joined to it tile after tile and a lone stream tile between two
  lakes joins both. A planted lane links only to planted lanes, a dike only to dikes. A hex with one
  link of its own also has a *tail*, the opposite door, where the line ends (after a pass between
  doors 120 degrees apart, the door that carries the line straight on along the doors before it); a
  hex with none has two tails on one axis chosen by the hash of the hex and the seed. A line is a
  maximal run of hexes of the same kind joined by links. Where three or more of a hex's *own* links
  meet is a junction: each arm is a line of its own that starts at the junction's centre.
- **A narrower line runs into a wider one, and the wider one passes through.** Where two kinds of
  one family link (a ditch and a canal, a ditch and a stream) the link is a link of the narrower
  kind's hex and a *feeder* of the wider kind's, which is crossed by its own line door to door as if
  the narrow one were not there, and is not a junction because of it. The narrow line carries on
  from the shared door, straight on in the direction it arrived by, until it meets the wider line's
  course in that hex, and ends *on* it, at the hex's *joint*. The joint is a vertex of the wider line
  too (a control point, so after the warp it is exactly the same point on both), the flow graph
  finds the ditch's end on a vertex of the canal, and for the border graph the joint is where the
  hex's centre is: the canal's two halves and the narrow line's arm meet there, so a ditch that
  separates a pasture bank from a meadow bank goes on separating them into the canal. All the narrow
  lines that run into one hex end at one joint, the first one's. Where the wider hex is a junction
  on its own links, the narrow line ends at its centre. Equal widths of two kinds would keep today's
  junction with arms (no pair of kinds is that way yet).
- **A line crosses its hex from door to door, and turns at the centre only where it turns by 60
  degrees.** The control points of a line are `door, [centre,] door, [centre,] ...`; the centre is
  one only where the two doors are adjacent (a 60 degree turn) or are opposite and the line winds
  (`lines::passes_through_centre`, the one place that says so). A pass between doors 120 degrees
  apart, and a straight line between opposite doors, goes door to door. So a line of tiles looks the
  same along every axis of the grid: along a row the doors are on one line, and in a column that
  zigzags (north-east, north-west, north-east, ...) they are too, and the line through them is
  dead straight for a straight kind and wanders by the warp alone for a winding one. A winding line
  is a Catmull-Rom spline through its control points with every control point itself a sample, then
  the warp on each sample. Because doors and the centres that remain are control points, two
  winding lines that share a door or a centre still meet at exactly the same point after the warp.
  Gates, winding bridges that turn at the centre and the shore ends of lines rely on that.
- **Straight lines are held still, and so is the warp round them.** A ditch or canal is the
  polyline of its raw control points, so a run of collinear hexes (along a row, or down a zigzag
  column) is dead straight (see the decisions). The warp is built from the map, the seed and
  those raw polylines, and its weight is a smoothstep of the distance to the nearest rim edge *or*
  straight segment, so it is exactly zero on every straight line and grows to full strength over the
  same 6 m as at the rim. A pond that a ditch runs to is not moved at its centre, a stream that
  meets a ditch ends exactly on its raw door and the joint a narrow line ends on is not moved;
  nothing is adjusted by hand. The one thing a straight
  line does that is not a polyline of its control points: at open water it runs 4.5 m on past the
  door (the open water is drawn over it), and the door itself is still a vertex before that point.
- **Height is one function of the world, in metres above the water (0).** `Surface::height(point)`.
  The ground under the point decides what it is made of: a land ground has a level, its roughness
  made of world-fixed noise, and is drawn towards the height of every border within reach (0 at open
  water, the mean of the two levels between two lands), so that on a border both sides agree; open
  water has a bed that falls away from its shore (from the nearest land: a mouth is no shore, nor is the door of a line that runs into it); then the sea dike, ponds, water lines and raised
  lines are laid on in that order, each as a cross-section across its line. It is sampled on a 1 m
  grid, fixed to the world, for the contour lines, the shading and the summary. Two kinds of ground have
  relief with a direction, both functions of the point alone (and chalk stands as downs with a cliff at the sea, the
  bullet after next): sand by the sea stands in a *foredune*
  (`height/foredune.rs`: a beach rising 0.10 m per metre, a seaward face of 0.36, a crest 7 to 10 m high
  between 28 and 42 m from the water, a lee that comes down over 30 m; a short shore of sand held between two
  shoulders of higher ground is a pocket beach instead, a beach up to a berm, `height/pocket.rs`), and damp ground within 80 m of open
  water lies in *swales* (`height/swales.rs`: troughs and ridges along the shore, 20 m apart, 0.2 m of
  relief). Both read the distance to the shore and the way along it, so their contours are lines along it.
- **Hills and hollows are a second function of the world, laid on the ground field** (`height/hills.rs`).
  Every raised tile has a hill round its centre, a bump `k(d) = (1 - (d/R)^2)^2` out to `R = SPACING`
  (29.44 m, the centre-to-centre distance, so one hill ends exactly at the centres of the tiles beside
  it) and nothing beyond. Where hills overlap they sum, `f(p) = sum k_i`, and the amplitude is the
  mean weighted by the kernels, `sum k_i a_i / sum k_i`; the rise is `amplitude(p) * s(f(p))` with
  `s(f) = 1 - (1 - min(f, 1))^2`. `s` leaves a lone hill alone and saturates where hills overlap: along
  the line between two neighbouring raised tiles `f` is 1 or more, so they are one ridge at the
  weighted mean of their two heights, three are a plateau, and where the plateau begins `s` is flat, so
  there is no crease. The amplitude of a tile is the mean of `Land::rise` over the grounds of its six
  sixths (a dike or willow tile takes that of the land beside it), times a seeded factor from 0.75 to
  1.25 of the seed and the hex alone, so a ridge is not level. The numbers per kind, in metres:
  sand 8, heath 5, wood 5, crop 2, orchard 2, pasture, meadow and hay 1.5, bog 1, damp 0.4, marsh 0.4,
  carr 0.3. They were chosen so that the dry kinds stand high
  (a sand tile is a dune, a heath or wood tile a rise), the arable and grass kinds a little, and the
  wet kinds hardly at all, so a raised damp meadow is still damp. A lone hill at its largest (10 m of
  sand) has a steepest slope of 0.72 m per metre, 36 degrees; at 5 m (heath, wood) 0.36, 20 degrees.
  A lowered tile has the same kernel and sum with no amplitude, `hollow(p) = s(f_lowered(p))`.
  `land::height` puts them together: `height = (base + rise(p) * keep) * (1 - 0.7 * hollow(p))`, with
  `base` what it always was (level, relief, border pull) and `keep` a smoothstep over the first 12 m
  of the distance to the nearest water (`height/water.rs`: open water on either side of any chain,
  the edge of any water line, the outline of any pond). The hill makes way for water because all
  inland water stands at one level (see the known gaps). Lowering multiplies, so land never goes under
  the water and a hollow fades by itself at a shore: a lowered pasture at 0.5 m is a wet dip at 0.15 m,
  a lowered heath at 2 m a hollow at 0.6 m. Only the hills in a point's own hex and the six beside it
  can reach it, so a sample costs seven lookups and, with no marks, nothing. Open water, ponds,
  water lines, dikes and the sea dike are laid over the ground as they always were.
- **Chalk stands as downs, comes down to other land and to inland water under a scarp, and is cut off by a cliff at
  the sea** (`kinds/chalk.rs`, `Land::downs` and `Land::cliff`; `layout/lifts.rs`, `downs`; `height/downs.rs`,
  `height/cliff.rs`; Pascal 2026-12-19: a new kind, "Real Dover, up to 100 m", like the four chalk sketches in
  `docs/sketches`). Plain chalk is a level of 16 m with a wander of 4 m over 140 m (by eye: the low bluffs of the
  ledges sketch are 15 to 25 m). A raised chalk tile is not a hill with a seeded factor but a *down*: it stands
  `rise_per_ring` = 12 m over the level for each ring of raised chalk between it and the nearest tile on the map
  that is neither raised chalk nor sea (the sea and the rim are no edge), at most `highest` = 85 m, so nine rings
  in the top is 101 m, Dover's (Shakespeare Cliff 106 m, South Foreland about 100 m, OS). No random factor: the
  ground is as high whatever the seed. The down is laid with the hills' kernel and mean (`Hills::down`), with the
  sea's and the rim's hexes round it carrying the mean of their raised neighbours, so the down runs on at its
  height to the cliff. Measured on a raised block nine rings deep (`tests/cliffs.rs`): 28.5 to 29.2, 39 to 42, 50
  to 55, 62 to 67, 75 to 79, 88 to 90, 99 to 101 and 100 to 103 m at the centres of rings 1 to 8. Between rings
  the slope is 0.41 to 0.47; a lone raised tile is a rise of 12 m whose steepest is 0.91 (42 degrees). Where chalk
  meets other land it comes down on its own ground under a *scarp*: the height is capped by the other land's
  level plus `scarp_slope` = 0.4 (1 in 2.5, 22 degrees, by eye: the steep side of the South Downs is 1 in 2 to
  1 in 3) times the distance to the border, with a brow rounded over 4 m, and the border is at the other land's
  level, so the land beside chalk is never lifted (a test compares a pasture with and without the down beside
  it, to the bit). It comes down to inland water the same way, to 0: a lake's shore, the edge of a water line,
  a pond's outline. The steepest ground on chalk away from the sea is 0.95 (on four maps of every kind and
  the two bench maps, sampled a quarter metre apart). At the sea there is no border pull: the shore is exactly
  0, then a *foot* rising 1 in 10 (`Cliff::foot`, `foot_slope`: the place of the shingle), then a *face* of 75 degrees (`face_slope` = `STEEPEST_FACE` = 3.732), then the
  down's height with a brow rounded over 6 m (`brow`). The cliff is a cap: the smooth minimum of the down's height
  and that profile of the distance to the nearest sea shore of a ground with a cliff (`height/cliff.rs`, the one
  profile every kind's figures go through). Where chalk is steeper than its `Bare::slope` (1, 45 degrees) the
  drawing draws it bare (`Tone::Bare` in `svg/shading.rs`, chalk's `Bare::tone` `#e9e3cf`, by eye from the
  sketches' white), from 1.3 to 1.6 times it in twelve steps, and the app grows no turf there. The drawing's bare tone
  begins over the bare slope and not under it (it began at 0.85 until 2026-12-19): the map app paints the face itself
  from that slope with a crisp edge, and a cream that began under it showed through the app's turf as a white blur at
  the brow and as a faint white on the steepest turf between the downs' rings (0.95). The turf is `#a8a15c`: the
  khaki olive of the turf at Haven Brow in late summer sun (the hue of its median `#7e7a40`,
  `docs/coast-look-references.md`, section 2; never a lawn's green) at the lightness of the map's own grounds. At
  the photograph's own lightness the down was a dark stain beside the pasture (`#b4bb62`), whose colour is far
  lighter than a photograph's pasture; so the lit face is about 1.4 times as light as the turf where the
  photographs measure 2 to 3, and the face reads by its edge, its soil band and its shade instead (by eye).
- **A chalk cliff's foot follows the shore's plan, and the sea's bed off chalk is its wave-cut platform**
  (`height/foot.rs`, `height/platform.rs`, `Cliff::bay_foot`, `Cliff::platform`; round 2 of the chalk coast,
  2026-12-19). On the chalk coast the beach is "missing at headlands" and "collects in bays at cut-off valley mouths"
  (GCR28, `docs/chalk-coast-figures.md` section 6): at Beachy Head and the South Foreland the sea reaches the face, at
  Birling Gap a strip of shingle stays dry. How far a place of the shore lies back in a bay is the share of water in
  a disc of 60 m round it, measured on the map's own grounds every 6 m along each sea shore of a kind with a cliff
  and read between (beyond the map's rim the ground goes on as it is at the rim): 0.48 to 0.52 along a straight shore
  of hexes, 0.38 to 0.44 at the head of a bay three tiles wide, 0.2 to 0.3 in a sea hex set into the land, 0.75 to
  0.85 at the tip of a tile standing out (measured; the thresholds are by eye from them). The foot is `bay_foot` =
  15 m wholly in a bay (share 0.40 and under), the kind's `foot` = 4 m along a straight shore (0.46 to 0.54) and
  none at a point (0.66 and over), by smoothsteps between. 15 m is Birling Gap's beach at mid tide measured on a
  photograph (`docs/coast-look-references.md` section 3): no published width was found, in GCR28, the SMP or
  elsewhere, so it is named by eye; 4 m is the Seven Sisters' "narrow and intermittent" beach. At 1 in 10 (a
  gravel beach's face is "1 in 10 or steeper") the bay's foot stands 1.5 m at the face, the pocket beach's berm.
  The face begins where the distance to a shore point less that point's foot is least, a smallest of continuous
  functions of the point (the least along a segment of a foot that widens evenly is found in closed form,
  `least_less_width`), so the face's line has no step where the nearest shore point changes. Off a shore of a
  kind with a `platform` the sea's bed falls at its slope, 1 in 60 (Langdon Bay's platform at Dover, about 200 m
  wide, Hurst 2016 and GCR28), to the sea's deepest, in the place of the Dutch shelf of 1 in 50 then 1 in 100;
  where such a shore meets one without, the two beds are mixed by how near each kind of shore is within 15 m, so
  the bed has no step. With the map's tide of 1.4 m the platform dries 84 m out at low water, against 70 m on the
  sand bed: Dover's tide of 5.8 m would bare all 200 m, which the map's one tide cannot. Slate has no foot and no
  platform: a slate cove's beach is the sand the person paints there (the pocket beach), and no slope of a Cornish
  platform was found. A map with no shore whose foot varies, every map with no chalk, builds neither, so its
  heights are as they were to the bit. What they read, for an edit (`prints.rs`): a foot's width reads the grounds
  within 60 m of its shore point, so each segment of a foot is noted with its two widths over all it can move a
  face (`FOOT`), and a change of a tile near the shore reaches every cell the changed widths reach; the platform
  reads which shores have one, noted as the chains of those shores (`PLATFORM`).
- **Fallen blocks lie at the foot of a chalk cliff, a heap about every 50 m under a face of 70 m**
  (`height/blocks.rs`, `kinds::Blocks`, `LandmarkKind::ChalkBlocks`; chalk coast round 4, 2026-12-19). Figures
  (`docs/chalk-coast-figures.md` section 7): boulders stay "commonly for many years", some 30 boulder arcs along
  1,500 m south of St Margaret's under cliffs of 70 to 100 m. By eye: the spacing is 50 m x 70 / the face's height
  (a bluff of 16 m has one in 220 m, a face of 100 m one in 35); none where the ground 10 m inland of the face's top
  stands under 10 m (a valley's mouth, a cliff's end); the heap's middle 3 to 7 m seaward of where the face begins,
  its model's cliff side to the face, turned up to 25 degrees. *Uneven on purpose*: the shore is cut into cells of
  10 m, each with a number from the seed (`cell_unit`) deciding whether it holds a heap and where, so two lie close
  and then none for a long way; a pitch looked like a fence. The face's height is read from the ground itself,
  walking inland to where it stops climbing steeply, not from the kind's figures, so a cliff the downs cut low has
  few. The shores come from `Feet` (a ground with blocks has a foot), so a map with no chalk builds none and is as
  it was. Slate has none: its wall is worked by the sea and no model of its blocks exists. A heap on a point's bed
  stands under water at high tide, as the photographs have the sea over the debris. Gaps: the cell length of 10 m is
  by eye; the heaps do not age (no rounded old ones, no fresh white fan); none lies out on the platform.
- **Where a cliff ends at the sea beside other land the chalk is lifted to that land's height and a sea dike ends
  against it as a bank built up to it** (`land::up_to_the_land_beside`, `sections::embankment`; round 2). The
  cliff's foot, measured from its own shore, met the other land as measured from its own: by heath, whose ground
  stands 1.7 m over the sea a few metres in, the chalk stood at its foot's 0.1 m, so the border stood a wall down to
  the shore, 7.1 steep (bog 5.2, sand's foredune 11.1, all on a quarter metre). Within `END_BLENDED` = 10 m of a
  border with a land with no cliff, and within as much of its shore with open water, a ground with a cliff is lifted
  towards that land's own height where it stands higher, wholly on the border, by a smoothstep each way (by eye: the
  lift of a dune's 5 m then leans no more than 1 in 1.3, under the face's slope), and never higher than the face rises
  from that shore, so the shore stays at 0; of several such lands near, the one that lifts the most. Away from the
  water the scarp already brings the down to that land's level on the border, so nothing is lifted there. (Lifted
  along the whole border by the nearest land alone, the random maps had the shore at 0.64 m and steps of 0.26 to
  0.53 m where the nearest land changed and where a marsh, a wood and chalk meet inland, found by the shore and step
  tests.) A sea dike laid its 3 m on top of whatever ground it reached round its
  chain's end, the chalk's foot and face as well, and leaned slate's wall to 3.9 by its side slope added to the
  face's. On a cliff's ground it now adds its rise only where the ground is under its own land's level, and above
  that it fills only what lies under its crest, `max(ground, level + rise)`: the two agree on the border, where the
  scarp has come down to that level. Measured beside every land with no cliff, plain and raised, on a quarter
  metre within 60 m of the point (`tests/cliff_ends.rs`): nothing steeper than the face's 3.731 farther than 4.5 m
  from the point where the three meet, nothing past the face steeper than turf holds, and the top of the cliff 40 m
  in from the sea comes down along the shore to the neighbour no steeper than the scarp. Within those 4.5 m, beside
  sand only, the foredune rises 4.3 steep on its own ground, beside chalk and slate alike (`AT_THE_POINT`).
- **A strip of plain downs between raised ones is a dry valley cut into the down, which the cliff cuts off
  hanging** (`valleys.rs`, `height/cuts.rs`, `lifts::downs`; round 2, reworked in round 3 after the owner rejected
  a saw of equal humps). What the person paints is the valley: plain tiles of a kind that stands as downs with a
  raised tile both ways along one line of hexes, at most three tiles between them, so nothing new is drawn and the
  valley is read from the tiles every time, whatever is added round it. The down's rings are counted through a
  valley as if it were raised, so the brow beside it stands at the down's own height and does not fall a ring to
  each valley; the valley is then cut into the down along the middle lines of its tiles (on to the sea at its mouth
  and on to the ground it opens onto): a rounded floor 6 to 15 m across in a valley one tile wide (by eye; along every
  tile of a wider one), and each side rising from it at 19 to 23 degrees, the most of a chalk dry valley's steep side
  (French, section 9), until it meets the down, into which it rounds over 4 m. Each valley takes the slope of each
  side and its floor's width from the seed and its first tile, so valleys painted alike are siblings and not copies.
  The cliff cuts the valley off at its floor: the plain chalk's 16 m with its wander, inside the Seven Sisters' 12 m
  (Birling Gap) to 18 m (Crowlink) (GCR28). A valley that heads in the down (its tiles reach no ground but the down,
  the sea and each other) has a floor that rises inland from its mouth at 1 in 25 (by eye: no gradient of a dry
  valley's floor was found), never to within half a ring of its sides; one that opens inland onto other ground runs
  through at that ground's level. How wide and deep a valley is follows from the painting: a narrow strip between
  deep downs is a narrow valley 30 m deep, a strip three tiles wide between low downs a wide shallow one. Measured
  (`tests/valleys.rs`, `tests/brow.rs`): the valleys of the seven sisters hang at 14.7 to 18.9 m on chalk, their floors
  rise 1.18 m a row; across one the ground leans at most 20.6 degrees on chalk (18.0 on slate) and goes through flat
  at its floor; along `brow::varied_coast`, painted as a coast is, the brow is level within two metres over 350 m of
  its long stretch, slopes along the shore at most 0.46 (the down's own between rings is 0.41 to 0.47), and its four
  dips are 32, 17, 12 and 10 m deep and 120, 120, 50 and 40 m wide, at gaps of 410, 120 and 90 m. What it reads, for
  an edit (`prints.rs`): a valley's cut reads its middle lines with their floors, its sides' slopes, its floor's width
  and the highest the downs stand, so each valley is noted with all of those over the box its sides can reach
  (`VALLEY`).
- **Chalk lowered at the sea has slipped: a sea cliff, grassy ledges, the high cliff** (`kinds::Slips`,
  `height/ledges.rs`, `lifts::slipped`, `TileMap::marked`; Pascal 2026-12-19, the ledges sketch; Folkestone Warren and Cow
  Gap, `docs/chalk-coast-figures.md` section 10). The person asks for it by lowering (`ch-`) chalk that touches the sea,
  which `marked` now allows for a kind whose cliff has `slips` and only at the sea (beside a lake, a pond or a water
  line it is refused still): slipped ground stands metres over the sea and cannot fill. The lowered chalk tiles
  connected to the sea are slipped and take no hollow (a lowered chalk tile away from the sea is a hollow to the bit);
  there the cliff's profile is the foot as it is, a sea cliff of 8 m, steps (a tread rising 1 in 20, a riser of 5 to
  8 m) and the high cliff, all a cap on what the down stands at with no hollow. **By eye, none was found in a source:**
  the 8 m (the Warren's is up to 15), the tread's 1 in 20, treads 18 to 30 m, risers 5 to 8 m, two steps, the
  wobble of 2 m and the 90 m wavelength that make each step differ and bend; and the risers' slope, about 72 degrees
  (3.0), a small face of chalk as the sketch's risers are. The Warren's High Cliff is published at 55 degrees, but as a
  grassed slope with scars: a riser of 5 to 8 m at 55 degrees is three or four of the heights' samples across and
  the map app drew it all soil; at 72 degrees, with the app's soil cap going with the face's height, it is a white
  face under a line of soil. Where it meets ground that is not slipped it ends against a scarp of 69 degrees (`join_slope`,
  2.6), the slip's flank: the staircase is that of each place's own distance from the shore, and off the slipped
  ground the cap is no lower than the scarp, which rises from the sea cliff's height at the slipped ground's edge
  (the tiles' discs, the cusps between two rounded). A cap carried out from each tile's own edge (`min over tiles of
  cap + slope * distance`) was the first try: it stood a rib up between every two tiles and cut a tile of down that
  reaches into the slipped ground into a block with a face for each slipped neighbour. Measured (`tests/ledges.rs`, strips of 1 to 3 tiles under 1 to 3 rings of raised chalk): never
  a fall inland over slipped ground, nowhere steeper than a riser behind the sea cliff, risers differ along
  the shore. Kept across an edit by what it reads: each slipped tile is noted over what it carries out (`SLIPPED`,
  58 m), and `kept.rs` has a landslip run, which fails with the note taken out. Known gaps: on plain chalk (16 m) the
  steps are cut by the down at about the first riser, the ledges show in full only under raised chalk; a strip of one
  tile has the sea cliff and the scarp only; a tile of down that reaches into the slipped ground stands in it as a
  rounded stack.
- **Slate stands as downs as chalk does, and is cut off at the sea by a wall with a slope of head over it**
  (`kinds/slate.rs`; the Cornish hard-rock coast of the four `cornwall-*` sketches, figures in
  `docs/cornwall-coast-figures.md`). The cliff's figures are the kind's (`kinds::Cliff`, `SlopeOverWall`) and
  `height/cliff.rs` reads them, chalk's and slate's alike. Plain slate is a level of 24 m (the plain of 20 to 30 m
  the figures give) with a wander of 5 m over 60 m, rougher than chalk's by eye (the sketches' tops are lumpy).
  A raised slate tile is a down of 10 m a ring, at most 76 m over the level, so the highest is 100 m (Pentire
  Point 80 to 100 m, the Rumps' 63 m tops) seven or eight rings in; measured on a block fourteen rings deep
  (`tests/cliffs.rs`, seeds 1 to 3): 33 to 37, 41 to 45, 51 to 55, 62 to 65, 72 to 75, 81 to 86, 91 to 97 m at the
  centres of rings 1 to 7 and 97 to 104 m beyond. Its step is less than chalk's 12 m and its cap the same 100 m
  because the Cornish plateau is lower and the high points are headlands, not a long down. Its scarp is 1 in 2
  (0.5, by eye: rough ground comes down steeper than chalk downland); the steepest up it measured is 0.500, a lone
  raised tile's steepest 0.90. At the sea it has no foot (the shore is 0 and the face begins there), a *wall* of
  75 degrees to 12 m (the water-worn zone at Porth Nanven, about 12 m, GCR volume 28) and over it a *slope* of
  45 degrees (1, the slopes of head over the fault planes at Tintagel, GCR) that rounds over into the top with a
  brow of 20 m of height (by eye: the slope bends over into the plateau, it has no edge). As built, the wall stands
  to 11.94 m and the slope is at most 0.995 (`slate_s_cliff_is_a_wall...`). Where slate is steeper than 1.25 (51
  degrees, by eye: the slope of head of 45 degrees keeps its turf, the wall is bare) it is drawn bare in its
  `Bare::tone` `#6f5f52`, the Rumps' walls at mid height as measured on a photograph
  (`docs/coast-look-references.md` section 7); its ground colour `#716d48` is the mean of four turf medians there,
  a duller olive-brown than chalk's. The steepest turf on slate is 1.05. Where the shores on two sides are near,
  the two slopes of head meet in a crest that is rounded as the brow is (`cliff::crest`): on a ridge three tiles
  wide (86 m, the bench's `slate-headland-tiles`), raised from the neck, the crest is 32 to 46 m and its steepest
  within 3 m of the top is 0.10 to 0.23; where the ridge forks at its tip, 31 to 32 m and 0.31 at most.
- **The foot of a slate cliff is broken rock** (`height/reefs.rs`, `Cliff::reefs`, 2026-12-24, after the `cornwall-*`
  sketches; the figures publish almost no size, so by eye, listed at the end of `docs/cornwall-coast-figures.md`
  section 4). A kind's figure like the platform, so the next hard rock names its own.
  - *It is part of the ground's height*, not a landmark and not tiles: it is smaller than a hex, and the water's depth,
    the foam of the steep shore and the mesh follow from it with nothing else to keep in step.
  - *A function of the place in the world and the seed.* Ribs are lines of one strike (215 degrees), so a whole coast
    runs one way; nothing is counted along a shore, or an edit at one end would move every rock. It reads only the
    shore segments within `REACH`.
  - *It comes in stretches.* A noise of 90 m says where the shore is rocky and drives width, height and reach
    together; elsewhere the wall stands in open water. A broad apron (10 to 28 m) lies along the wall, ribs run out
    of it, loose rocks lie off it. Ribs of one width, evenly spaced, read as a comb: most are 4 to 10 m, one in five
    20 to 35 m, one line in four has none, and each tapers and ends as separate rocks. Where the coast runs along the
    strike they are short ledges.
  - *The wall itself is not cut.* The gaps between the ribs are the only gullies. A notch into the face stood spikes of
    rock into the turf; kept under the wall's top it was a thin line of water on the wall and could not be seen.
  - *Shoulders*: slate within 26 m of the sea and of a cove's sand lies bare. *Boulders* 4 to 6 m long stand on the
    sand within 9 m of the slate, few and close against it: small ones every few metres read as dark specks.
  - *Which samples are bare rock is told* (`Grounds::foot_rock`): a flat top of a rib has no slope to say it.
  - The cliff's own profile tests run without it (`Layout::bare_of_reefs`), and `tests/reefs.rs` checks over sizes and
    seeds that rock stands out of the sea, only near slate, and that chalk and Dutch maps are unchanged.
- **Contours are lines you can read** (`height/contours.rs`, `svg/`). The interval follows the map: with
  `range` the highest land sampled, 0.5 m up to 8 m, 1 m up to 20 m, 2 m up to 40 m, 5 m above, the interval of a
  paper map of downs (`interval_for`; `hills.map`,
  14.4 m, is drawn every metre, a flat polder every half metre). The levels are `0.25 + i * interval` for a whole
  `i`, negative below the water. A line with `i % 4 == 0` and `i != 0` is an *index line* (`Contour::is_index`;
  `Relief` says the interval and the spacing of the index lines), and the drawing makes it heavy (0.30 wide, 0.85
  opaque against the others' 0.12 and 0.40) and writes its height on it, "4.25", with no unit and no trailing
  zero. The rule leaves out `i = 0`, the *foot line*, in `Contour` itself: see the decisions.
  Where the interval is more than 0.5 m the contours also have *half-way lines* on land, at
  `0.25 + (i + 1/2) * interval` (0.75, 1.75, ... at a metre; 1.25, 3.25, ... at two), `Contour::is_halfway`. They
  are drawn only along the stretches where the ground is gentle (`svg/halfway.rs`): where the slope at the line,
  read from the 1 m grid, is under `(interval / 2) / 5` m per metre, which is where the two whole lines on either
  side would be more than 5 m apart. A gap of under 3 m is drawn through and a stretch of under 6 m is dropped, so
  the line does not flicker on a slope that hovers about the limit. They are thin (as thin as the others), dashed
  1 m on and 0.8 m off, a little more opaque (0.55) because a dashed line looks fainter, and have no numbers.
  A number goes on an index line on land that is longer than 25 m, one per 70 m of its length (rounded, at least
  one), on the straightest stretch its section has that is 6 m or more from the rim and 2 m or more from the path
  and a metre past the crown of any tree, along the line and never upside down; no two numbers overlap, and one
  that would is left out, and none goes where the ground is steeper than 2 (63 degrees: only a cliff's face is,
  where the lines are a metre apart on the page) (`svg/contour_numbers.rs`, `svg/labels.rs`,
  `svg/annotations.rs`). There are *ticks*:
  strokes 1 m long at right angles to a line, about one every 8 m and at least three, on the downhill side, which
  is read from the surface a step to each side of the line and never from the way the line was traced, so they
  point out of a hilltop and into a hollow (`svg/ticks.rs`). A line has them when it is longer than 12 m, has
  no line with ticks inside it, is not a bank, and is a closed line, or an open one that runs from rim to rim and
  with the chord between its ends encloses 200 m2 or more (a top or a hollow the rim cuts). A half-way line has
  them on the stretches that are drawn. At the top of each hill (the highest 1 m sample inside a closed line whose
  ticks point outward, when it encloses 40 m2 or more and stands out of its surroundings, see the decisions),
  highest first and none within 45 m of one taken, a *spot height* is a dot and a number to one decimal, "14.4"
  (`svg/spot_heights.rs`). The legend says what the map has: "contours every 1 m", "heavy every 4 m, numbers are
  metres above the water" (when there is an index line), "dashed: half-way lines on gentle ground" (when any is
  drawn) and "tick points downhill" (when there are ticks). The text is written after the flipped group, with a
  move and a turn of its own and a halo of the paper's colour, so it is never mirrored; tilted, a number sits
  where the lifted line is and runs along its projected direction.
- **Relief with a direction is a function of the distance to the shore, read from the shore's nearest feet, and the
  profile is built by integrating its slope** (`height/foredune.rs`, `height/swales.rs`, `height/shore.rs`,
  `layout/scatter/pools.rs`). Sand has a `Land::foredune` flag, and damp ground `Land::swales`
  (`reach`, `spacing`, `relief`) and its pools `PoolRules::troughs`; the sea is a `Bed::sea`. The foredune's numbers come from
  the Dutch coast: a beach of 1:10 (1.5 m at 15 m), a foredune crest 30 to 40 m from the shore and 7 to 10 m high, a seaward
  slope of about 1:3 and a gentler lee, sand level again 60 to 70 m behind the water. Four things are deliberate. (1) The slope
  is what is written down (0.10 on the beach, a ramp to 0.36, a ramp to 0 under the crest, a smoothstep lee) and the height
  is its integral, so there is no step anywhere and the crest's distance *follows* from its height: a higher crest stands
  farther from the water, as a face of fixed slope has it. (2) The crest height is noise read at the shore's nearest feet
  (value noise of 45 m wavelength, 8.5 m plus or minus 1.5), and a slower noise (120 m) makes a notch (a blowout) down to
  4.8 m, smoothly, never below the dune foot (3.04 m). The point is not given the one nearest foot: on a medial axis (the
  middle of a bay) the nearest foot jumps, and so would the crest, so the feet within 6 m of the nearest distance are
  averaged with weights that fall to nothing at that limit (`shore::across_from`), and a segment is counted once though
  the bucket index visits it once per bucket (counting it twice doubled its weight and made a seam). (3) The sea's pull on the
  sand is *held*, not removed: the profile is what the height already is there, so the sea chain pulls it nowhere, but it
  still counts against the other borders and still kills the wander at the shore, so the shore is exactly 0 and a heath or
  a lake beside the sand cuts the dune off through the ordinary border pull, with no spill onto the other ground. The
  dune also gives way to water that is not the sea (a pond or a ditch in a dune valley) over 12 m, as every hill does
  (`water::distance` takes whether the sea counts), and sand that another ground separates from the sea has none
  (`foredune::at` takes only the sea chains that have this ground on a side). (4) The sand's own wander is damped over the face and the crest
  (80 percent) so the ridge is a ridge, and over the beach by the square of its height over the level, because
  the first version's 2.2 m of wander put the 1 m of beach under the water. The *start maps* no longer mark the column of
  tiles behind the beach as raised (`start/dutch/coast.rs` paints sand): the height makes the dune, and a hill on top of it
  stacked to 12 m. That changed every start map, so `START_VERSION` is 2 and the three fingerprints were taken again.
  (5) A tile the user raises on the foredune does not stack on it either, and it cost a second look: the hills sum on top
  of the ground, so a raised sand tile on the ridge made 16 to 19 m (a crest of 7 to 10 m and a hill of 8 m times 0.75 to
  1.25) and put a round bump on the ridge. A high dune behind the beach *is* the foredune there, grown higher, so the hill's
  rise is multiplied by `room = 1 - smoothstep(0, amplitude, over)` (`hills::Hills::room`), where `over` is how many metres
  the foredune already stands over the sand's level at that point (`land::height`, less what a border near it takes
  away, so it is 0 on every border and the ground across it, which has no foredune, is lifted by the same hill and the height
  cannot step). Behind the lee, on the beach and wherever sand has no foredune `over` is 0 and the room is exactly 1, so
  heath, lake sand and every map without a sea are byte for byte what they were (`hills.map`, seed 1, is identical); where the
  dune is as high over its level as the hill the hill adds nothing; between them a smoothstep, with no crease. A hill of 8 m
  centred on a crest of 8.5 m therefore adds about 1.9 m and not 8, and the highest point of such a tile is at most 0.11 of
  the hill over what the hill alone would be. The amplitude is the hills' own there (the weighted mean `rise` uses) and not
  the kind's `rise`: a tile at the water has sixths that are water and count as 0, so the hill of the shore tile of a
  sand strip is lower than 8 m times its factor. A smooth maximum of the dune and the hill was thought of and not
  built; it needs the hill as a surface of its own (the ground without the foredune), where this rule stays inside `land::height`.
  The top of such a dune is level along the shore and was looked at again as a possible fault: two raised tiles side by side on
  the ridge stand within 0.2 m of 13.5 m for 18 m along the shore, and across it the top is a shoulder (11.3 m to 12.3 m and back
  over 21 m). It is left so. Two raised tiles are one ridge by the rule of the hills, and a crest that runs level along the shore is
  what a foredune is.
  Swales are `relief * cos(2 pi (distance / spacing + wobble))` in the nearest open water's distance, a seeded wobble of
  the phase (80 m wavelength, 0.15 cycle) and of the depth (70 m, 25 percent), so the troughs are 15 to 25 m apart and
  0.2 m deep, faded in over the first 12 m from the shore and out over the last 40 percent of the reach, and killed by
  `calm` at the borders, so they never take damp ground under the water or make a step. The long pools of the troughs
  (6 to 14 m by 1.2 to 2 m, `Troughs`) are found by stepping across the swales to where the wave is lowest
  (`swales::trough_near`) and turned along the chord of the trough 6 m either side, not the wiggle of the shore at one point;
  a pool has an `outline` of its own (`ponds::long`, `radius` is half its length) and drawing, height, reeds and the model all
  follow that one shape. Far damp ground (past the reach of the water) keeps its round puddles. Two more things about the long
  pools were learned by measuring and are deliberate. (6) They are **not rolled for**. A chance of 0.07 per 10 m cell, the first
  version, laid one pool to about 2300 m2 of damp ground within reach (99 on 227 000 m2 over twelve start maps) and none on
  `uiterwaard.map` seed 3: the roll alone was 1 in 1430 m2, and the snap to the trough and the clearances took another 41 percent
  (level 15, another pool 16, centre outside the patch 10, line 9, outline outside the patch 8, path 7, no trough 3 of 167
  candidates). Now every cell of a patch within reach is a candidate, taken in the order of its hash, and it is laid where it
  keeps `Troughs::gap` (11 m) clear of every other pool and is level, inside, clear of the path, lines and ponds and its trough
  does not bend by more than 15 degrees where it lies (`Trough::tangent`, across a bay or round a spit it does, and a pool
  there was up to 66 degrees off the shore). The gap, and not a chance, says how many: the 11 m is a choice, no figure is
  published for pools in a river foreland, taken to give one pool to 600 to 1000 m2 of ground within reach (a tile is 750 m2):
  measured 733 to 959 m2 on each of the twelve start maps, 802 m2 over all of them (283 pools, sampled areas), and four on `uiterwaard.map` (1926 m2
  of it within reach). A failed candidate costs nothing, the next cell snaps to the same trough. (7) The outline is moved
  across by the same warp a pond's is, scaled so that its largest move (3.8 m) is a fifth of the pool's width: the pool bends
  and swells by up to 0.3 m, is never folded and stays more than three times as long as wide (`LONGEST_RATIO` 4.5, as 1.4 of
  the width is the most the outline can add). Contours, shading, trees, the path and the 3D model read the same `Surface::height`, so
  nothing else changed: the path stays off the sea because the beach is above the water (a test walks the path of every start map).
- **A short shore of sand held between two shoulders of higher ground is a pocket beach: a beach up to a berm, no
  foredune, no bar, no muis** (`height/pocket.rs`, 2026-12-19, for the coves of the Cornish and chalk coasts:
  `docs/sketches/cornwall-cove-wide.png`, `chalk-cove-wide.png`). Before, sand meeting the sea always had the Dutch barrier
  coast's profile, so a cove 100 m wide had a ridge of 7 to 10 m standing across the back of its beach, a bar and a trough off
  it, and a longshore current solved over that bar that wrapped round the cove and out past a shoulder. No cove has that: the
  West Penwith coves are where "small streams enter the sea through steep sided valleys", their beaches "constrained by high
  cliffs and hard geology" and named with streams and valleys, not dunes (SMP2 PDZ9, `docs/cornwall-coast-figures.md` sections
  5 and 6); on chalk the beach collects in bays at cut-off valley mouths (`docs/chalk-coast-figures.md` section 6).
  - *The rule, from the shore alone.* A *run* is the sea's shores of a ground with `Land::foredune` joined end to end at their
    nodes. It is *held* when at each of its two ends the sea's shore goes on as land of another ground that stands at least as
    high as the berm: the ground's level, the hill of raised tiles at that node (`Hills::rise`) and a sea dike's crest. The map's
    rim, a river's mouth, or low ground at an end (a marsh, an unraised meadow or wood) leaves it open: a coast that goes on. No
    kind is named, so a rock or chalk kind is a shoulder when it arrives by its level alone. A held run is a pocket beach by its
    length: wholly up to 400 m, not at all from 800 m, a smoothstep between (`FULL`, `NONE`, by eye: West Penwith's coves are a
    few hundred metres, and bays of 2 and 6 km have dunes, "less so at Whitesand Bay", BGS Penzance memoir; a bar stretch is at
    least 300 m). A closed shore (an island) is never one. The decision is a pure function of the chains and a height at each
    end (`pocket::shares`), tested without a map.
  - *The profile.* The foredune's beach of 1 in 10, whose slope falls to nothing over 4 m under the berm's crest, `BERM` 1.5 m
    over high water at 17 m from the water, then level; where the sand reaches that far back it rises to its own level between 45
    and 72 m, as the foredune's lee ends, so the sand beyond the reach of the sea's shore does not step. The berm's height: the
    2 per cent run-up of Stockdon et al. (2006) on a 1 in 10 face is 0.9 m for the map's sea of a metre at 8 s and 1.6 m for
    Penwith's one-year-in-ten sea of 2 to 2.5 m (SMP2); 1.5 m by eye between, nearer the seas that build it (the form of the
    formula as usually quoted, the paper was not opened). The sand's own wander (2.2 m) is none on the beach and the berm and
    comes back where the sand rises to its level. The ground behind (the valley) is met by the ordinary border pull, at the mean
    of the two levels. The share is read at the shores within 40 m farther than the nearest (`pocket::across_from`), so where
    sand fronts both a coast and a cove the profile goes from the ridge to the berm as a lee does: over the foredune's own 6 m
    blend it was a wall of 1 in 1; measured, the sand there is no steeper than 0.56 where the same sand with a foredune on both
    shores was 0.72 (a lone hill's slope).
  - *The bed and the current.* A shore whose share is a half or more is not `sandy` to the beach (`beach.rs`): no bar, no
    trough, no muis, no groynes, no posts, and so the sea's bed off it is the sea's own even shelf. The current's domain is
    where there is a bar (`circulation.rs`), so a cove has none; before, the waves of the bench's wind drove a current along
    the cove's bar, round its back and out past a shoulder, the current of a long barred beach on 130 m. A small embayed beach
    under a large sea has at most one rip, topographically held against a headland at one or both ends, or in the middle of a
    larger embayment (Gallop et al. 2020, reviewing Short and Masselink 1999 and Castelle and Coco 2012; the embayment scaling
    parameter, as usually quoted `S_l^2 / (100 C_l H_b)` with cellular circulation under 8, was not read in the papers). That
    rip is not made: it needs a channel in the bed, and the even shelf has none. A gap, not a wrong.
  - *The plan shape, measured, not changed.* The shore's smoothing (`chains/smooth.rs`) on the bench's cove (sand four tiles
    along the back and one up each side) gives a run 131 m long on a chord of 103 m, 30 m deep at 0.6 of the chord: an
    indentation of 0.30, a crescent's depth, but a U, straight in at the ends and flat along the back, where a held beach is
    an arc (a static bay is the parabolic shape of Hsu and Evans 1989 behind one headland, near a circular arc between two). A
    row of sand along one row of sea tiles is nearly straight (5 m off its 100 m chord). Better would be to draw a pocket run's
    chain, before the warp, as an arc through its two end nodes with the tiles' own indentation, the shoulders' shores meeting
    it tangentially, inside the chains' rule that they cross nothing (`obstacles`, `settle`); not built.
  - *Maps without one are the same to the last bit.* `pocket::shares` is `None` when no shore's share is above 0, and every
    path then is the one before: the dune, the wander, the beach's `sandy`, the chains' prints (a share is mixed into a chain's
    print only when above 0). Of the 36 start maps the tests lay out, one has a pocket beach: 44 by 36, seed 11, 72 m of sand
    between raised heath, its sand up to 1.5 m lower over 1135 samples of a metre and the bar gone off it (4831 samples of
    sea). The 70 by 70 start map of seed 1 (not one the tests lay out; the app opens 30 by 26, which has none) has one of 17 m between heath: the dune behind it, up to 7.8 m, is a
    berm at 1.5 m over 3868 samples, the bar gone over 2884, and a raised sand tile there now stands its whole hill
    (`room` is 1 where no foredune stands). Left for the owner to decide (`layout/tests/pocket.rs` pins the one).
- **Raised rock behind a sand beach at the sea ends in a cliff wall, not in a grassy scarp** (`height/back_wall.rs`,
  `cliff::behind_a_beach`, 2026-12-24, the first step of the Portrush Whiterocks coast:
  `docs/irish-and-english-beach-figures.md` section 1). The rule, for any painted map and per stretch of border: a
  border between a ground with a cliff (chalk, slate) and a ground with a foredune (sand) is a *wall* where the rock is
  **raised** (the down adds `RAISED` m or more) and a shore of the sea and of sand is within `AT_THE_SEA` = 120 m,
  whichever way the border runs, so a sea cliff turns the corner and runs on behind the beach. Plain rock, a dry
  valley (the way down to the beach), rock farther back or beside grass, crops, heath or a lake keep the scarp. A wall
  shorter than `SHORTEST` = 24 m stays a slope: a few metres of bare rock read as a fault.
  - **The border itself is moved in and out** (`SWINGS`, buttresses and bays of 13 and 32 m) before anything is made
    of the chains, because a laid-out border runs dead straight with the warp held still. Moving the height alone
    would leave turf on a bay's floor and sand painted over a buttress. The rock's wander also runs to the wall, so
    its top goes up and down as a sea cliff's does.
  - **The foot** is made of models, not of ground: under chalk a fall with its fan, lone blocks or a bare bay, under
    slate heaps of rounded boulders (`height/wall_rocks.rs`, `scripts/wall-rocks.py`), and under chalk a broken band of
    shingle told to the shader as strand (`beach_shingle` in `water.wgsl`). Boulders as humps of the 1 m height field
    came out as spiky stars: a height field cannot hold a rounded 2 m block. No foredune, and no cove boulders of
    `reefs.rs`, at a wall.
  - **The face's foot is the map app's** (`land.rs`, `under_a_face`; `water.wgsl`, `rock_ground`). The tiles' kinds
    are not the face: its border swings up to 12 m, so it rises over samples of sand. The mesh calls every such sample
    slate (slate within 14 m, rising 0.3 m) and closes the flat ones with face on both sides
    (`Ground::with_closed_face`); the shader alone draws the line, where the slope passes 0.65, waved. Cost to learn:
    a triangle is its first corner's ground, so a corner left sand stood as a yellow sliver; marking them as bare rock
    in the tiles drew a stair of 1 m squares; and the "yellow" was the slate's pocket grass painted in the sand's
    colour. `map-app`'s `toe_tests.rs` counts both faults over the Cornish start maps.
  - Chalk's face keeps the narrower rule (chalk 1 m higher within 2 m), which its approved pictures show.
- **A bog's pools are lobed before the warp, and peat brown** (`PoolRules::lobes`, `ponds::lobed`, 2026-12-15, Pascal:
  "the ponds a bit more of an organic shape as well"). A pool of 2 to 5 m is about the warp's own size (3.8 m), so the
  warp alone left it a round hole; its radius towards an angle is now waves of 2, 3 and 5 to a turn at the cell's own
  turns (`grid::turns`), depth 0.6, never past the radius, so `reach` and every clearance stay as they were. Only the
  bog has lobes; ponds and damp ground's puddles stay round. A finer fray is not here: the map draws a pool from the
  drawing's 2 m texels, which smooth it away, so the map's shader frays the edge (map-app README, "A raised bog").
  The fill is peat water, `#3d3326`, and `Grounds::in_a_pool` says which samples are in a pool of a bog or damp
  ground, which the water's field does not hold, so the map grows nothing and lays no moss there.
- **The drawing asks one function where a thing goes.** `View::project(point, height)` gives a place on
  the page: from above it ignores the height, tilted it puts north up, foreshortens north-south by
  `sin 50 degrees` and lifts by `height * cos 50 degrees`. Every layer says at what height each of its
  things is (the ground's height for outlines, borders, the path and trees, 0 for open water, ponds and
  water lines, the ground at its middle for a perched pool, a contour's own level) and projects;
  none knows which view it is drawn in. `View::Top` therefore draws what it always drew, byte for byte.
- **The flow is drawn as small chevrons, placed in the map and then projected.** `svg/flow_arrows.rs`: one chevron for
  about every 15 m of a water line, at least one for a line longer than 8 m, at the middle of its share of the line or
  the nearest dry place to it, never in open water or a pond (a straight line runs on 4.5 m under a shore and an arrow
  there would lie over the lake). A chevron is a right angle at its tip, as wide as 0.4 of the line's width (0.8 to
  1.6 m) and half as deep, drawn in a darker tone of the water, 0.22 m thin and 65 % opaque, so that it is read and not
  looked at; it points the way the water runs, which is the line's tangent there turned by its flow. The placing is
  computed in the map's coordinates and only then projected through the drawing, so both views agree and a test can
  hold each chevron to the tangent by number. The legend has one line for them, only on a map that has any.
- **Shading is a layer of its own, over the regions and under the contours.** Hill shading on land comes
  from the slope of each 1 m cell, but not of the four corners of that cell alone: the slope is the weighted mean
  of the nine cells round it (1 2 1 / 2 4 2 / 1 2 1), so one rough cell does not make a block. Light from the
  north-west, 45 degrees up; the brightness against flat ground grows from nothing at 0.02 to all of it at
  0.5, in twelve steps each way, at most 0.30 opaque, nothing on flat ground. Water gets a dark tint that grows
  from the shore to about 0.25 at the deepest bed of its kind (across a mouth, the mix of the two), in five steps. Cells in a row with the same step are
  one strip and one `<path>` is written per overlay; each layer is a group blurred by half a metre and clipped to
  the map (see the decisions), and a big map has some six thousand strips in thirty elements.
- **Tilted, the block has a cut face.** Under every south-facing rim edge the soil is drawn from the
  ground down to a flat base 1.5 m under the lowest height, with water over its bed where the rim
  cuts a lake, the sea or a ditch; and a tree stands: a shadow, a trunk and a crown whose top is at its
  height (from the same size value as its crown; scrub 0.4 times, a kind's core 1.3 times, a lane's
  willow 12 m). A hedge, scrub or alders (1.8, 1.2 and 5 m) is drawn on the ground in a darker tone
  and again lifted; reeds are upright strokes of 1.5 m.
- **Patch depth is how far a point is inside its patch**: the distance to the nearest chain of its
  region's ground, at most 40 m. The same distance is the bed's depth and what the trees read: scrub
  at the edge, a larger crown in a kind's core, and trees only round the edge for a heath or a bog.
  For open water on a map where a lake meets the sea the distance is to *land*: the border between the
  two is no edge of either (see "A river's bed runs on through its mouth").

- **Water runs one way along each water line, and the whole network decides which.** `layout/flow` records a `Flow`
  (`Forward`, towards the line's last point, or `Backward`) on every water line (a ring of water has no ends and runs
  the way its points do); the points are never reordered, so everything that read a line still reads it. The rule is
  one for every network, not a list of cases (`flow/direction.rs`, pure, tested on bare graphs; `flow/graph.rs` builds
  the graph from a layout). The water lines are a graph. *Nodes*, by position with a tolerance of 0.05 m (lines that
  meet are made to meet at the very same point, so no hex links are needed): the two ends of a line within 0.05 m of
  each other are one node (the arms of a junction, a ditch that ends at a canal's door, a creek branch that ends at the
  fork point where another creek ends), and an end that lies on a vertex inside another line is also a node of that
  line, which splits it there. *Bodies of standing water* are in the graph too (2026-12-10): every region of open water
  and every pond. The nodes of the lines that lie in one lake or pond (inside it or within 0.5 m of its shore) are joined to
  each other by *crossings*, as long as the straight distance between them (a crossing is a way water goes between two
  places in a body no line runs along; it turns no line); in the sea there are none, as every node is an outlet. A lake
  that shares a shore chain with the sea is joined to it by a node of its own in the middle of that chain, its *mouth*,
  which is at the sea. Every node knows whether it is at the sea and how far it is from the sea as the crow flies
  (infinity on a map with none). *Outlets*, per connected network (lines and crossings): if the network reaches the sea,
  the sea is the only outlet, every node at it, and the lakes and ponds on the way are passed through and are not
  ends; if not, every node at standing water (inside a region of open water, within 0.5 m of a shore chain with open water
  on one side, in a pond or within 0.5 m of its outline) and the rim is then not an outlet at all. A network that touches
  no standing water has exactly ONE outlet: a node on the rim (within 0.5 m of a hex edge with
  no hex beyond it) that is an end of a line of the widest width in the network, the next widest width if no line of
  the widest has a rim end, picked from the seed when there are several; if the network has no rim end at all, one free
  end (a node only one segment reaches) picked from the seed. On a map with a sea, where the seed would pick among
  candidates, the one nearest the sea as the crow flies is taken instead (the seed breaks an exact tie): water that has
  no way to the sea along the water still leaves the map on the sea's side. A map with no sea has no sea node, no distance
  and the rule it had before, and its drawing is byte for byte what it was (three demo maps are held by a hash, two of them
  with no sea). Each line then runs towards whichever of its two end nodes
  is nearer to an outlet along the network, in metres; a tie is broken by the seed per line, and the same map and seed
  always break it the same way. So a stream runs into the lake it reaches, a ditch into the canal that leads to the lake,
  the creeks of a marsh, side branches included, to the sea, and a ditch across the whole map runs off one side, which
  one the seed says. `Channel::speed` is how fast the middle of the channel runs, in m/s: a stream 0.4, a canal 0.05, a
  ditch 0.02, a marsh's creeks 0.3. These are the speeds of lowland water (a canal in a polder is nearly still, a ditch
  creeps, a stream and a tidal creek run); they are one number per kind (see the known gaps), not measured on a map.

- **The 3D model** (`src/model/`, written by `src/glb/`). The geometry is the product: an app will later build the
  same thing in process from the same map and seed, and the `.glb` is one way of writing it out, which is why the
  two are kept apart. `model/` is pure geometry in the map's own coordinates (x east, y north, z up, metres, the
  water at 0) and knows no glTF; `glb/` knows glTF and nothing of layouts: the axis change `(x, y, z)` to
  `(x, z, -y)` (a rotation, so no triangle is reordered), the JSON (a small writer: strings escaped, no NaN, `f32`
  data in the shortest text that reads back as it), the buffer layout (one view per array, every view on 4 bytes) and
  the container. `Layout::glb` is `glb::encode(&model::Model::new(self))`. The model has:
  - *the ground*, a triangle lattice over every hex, the same cut for every hex: each hex is its six corner triangles
    (centre, corner c, corner c + 1) and each is cut `N = 32` times along its sides (`lattice.rs`), so a side is
    about 0.53 m and a hex is 6 x 32^2 = 6144 triangles and 3169 vertices. A vertex is found by an integer key (the
    position on the corner lattice times `N`), never by comparing floats, so neighbours share the vertices of their
    common edge exactly and a corner is one vertex for its three hexes: a map of H hexes with E shared edges and T
    corners shared by three has `H (3N(N+1) + 1) - E (N+1) + T` vertices. A vertex's height is `Surface::height`
    there and `height_near` on the rim, where the ground under a point is not defined. Its normal comes from the
    slope of the height function (central differences 0.25 m either way, one-sided where a probe falls off the map),
    not from the triangles, so shading is smooth and does not show the lattice. Its texture coordinate is the world
    position `(x, y)` in metres, so a material tiles at real scale. A triangle belongs to the ground under its
    centroid, and the triangles of one kind are one part, `ground.<kind>`, whose material is named the same and has
    the kind's `fill` (sRGB made linear), roughness 1. All ground parts index one set of vertices, so the ground is
    watertight; open water is a ground, its part the bed.
  - *the water*, one part `water`: a flat sheet at z = -0.02 made of the lattice triangles that have a vertex under 0
    and every triangle that shares a vertex with one of those, in a blending material (the lake kind's colour, alpha
    0.85, roughness 0.15). The renderer's depth test cuts the shoreline where the ground crosses the water, so lakes,
    the sea, ponds, streams, ditches, canals and creeks all come out of this one rule, with no outline to triangulate.
    A map with nothing under the water has no `water` part. Each vertex of the sheet also has a flow, `(east, north)` in
    metres per second (`src/flow.rs`, pure; the water of a piece reads it too): a point in open water has the flow of its
    lake (`layout/lakes`, below; exactly zero in the sea and in a lake that stands still), and any other point the nearest
    water line whose reach covers it, the reach being half the line's width plus 1.5 m, and none gives exactly zero. The
    direction is the line's tangent at the nearest point turned the way the water runs; the size is the line's
    `speed` times `1 - 0.5 (across / half width)^2` inside the channel (fastest in the middle, half as fast at the bank)
    and falls smoothly (smoothstep) from half the speed at the bank to nothing 1.5 m past it. With two lines in reach
    the nearer centre line wins, so a junction does not blend two directions. Nothing moves in the model: the flow is
    recorded for a shader, and later the sound, to read.
  - *the paths*, one part `path` for each path (the generated one and every way): a ribbon as wide as its path (1.4 m for the generated path and a footpath, 3 m for a track; a known gap: the drawing draws a track as its two ruts, the model still as one ribbon), cut every 0.5 m, whose two edge points of each cross
    section are half a width either side of the line across its direction, so it is its width to rounding even in a
    bend, each 0.04 m over the ground under it and with the ground's normal. Where the ground under the middle is
    under the water, and for 2 m past it either side, the ribbon holds the level of the banks (linear between the last
    dry point before and the first after) instead of dipping into the ditch, and an edge that is still over higher
    ground is lifted to it. "The ground" is the higher of the surface and of what the lattice draws there
    (`Lattice::interpolate`, which finds the triangle by the way the lattice is cut), see the decisions.
  - *the trees*, as placed copies and not geometry of their own, so that the app or a script can swap them for real
    trees: two shared solids, a unit icosphere cut once (42 vertices) for the crown and a unit six-sided cylinder for
    the trunk, and for each tree of the layout one node `tree.<kind>.<class>` at its foot (`height_near` of its
    point) with a trunk and a crown as children. The crown is scaled to the tree's radius and 0.8 of it in height,
    its centre `0.8 x radius` under the tree's top, so its top is at the tree's height; the trunk is 0.08 of the
    radius wide and runs from the ground to the crown's centre. The node's `extras` say `kind`, `class`, `radius` and
    `height`, so a consumer can replace a placeholder by name and still know its size. The class is scrub, plain or
    core, or `row` for a tree of a planted lane (the layout has four classes, not three), whose kind is its line's
    (`willows`); any other tree's kind is the ground it stands on. Materials are `tree.crown.<class>` and
    `tree.trunk`, in the colours the drawing uses (`svg::tree_colours`, `PATH_FILL`, `TRUNK`).
  - *`_FLOW`*, a custom attribute (its name must start with an underscore) on the primitive of the `water` part only
    (Blender 5.2's glTF import, with its default options, keeps it as a point attribute `_FLOW` of type FLOAT2 on the
    water mesh with the values untouched, checked on `hills.glb` and a stream map; there is no option to turn on):
    a `VEC2` of `f32` for every vertex of the sheet, the flow above. It is in the **map's axes**, x east and y north,
    not glTF's (y up, north -z): it is a speed on the ground and nothing turns it, so a consumer reads it as
    `(east, north)` and does not apply the axis change that positions and normals have. The scene's `extras` say
    so (`flow`) when the file has water.
  - The file has one scene, whose `extras` say the layout's summary line, the tile spacing and, with water, how to read `_FLOW`; one root node `tiles`
    holding a node for each ground part, `water` and `path`, and a `trees` node holding the trees. One buffer, one
    accessor set for the ground's vertices shared by all its meshes, and one for each solid shared by every tree of
    it. A mesh of a tree is named after its material (`tree.crown.core`).
  - Counted on `hills.map` (35 hexes, seed 1): 108 257 ground vertices, 215 040 ground triangles, a water sheet of
    2 471 triangles, a path of 1 094, 149 trees in 455 nodes, 6 241 548 bytes; the polder (`ditch-between-fields.map`)
    is 7 118 984 bytes, most of it the ground: a vertex is 32 bytes and a triangle 12. `art/map/tiles/hills.glb` is
    that file, from `cargo run --release -p atrium-cli -- tiles --map art/map/tiles/hills.map --out art/map/tiles/hills.glb`.

- **Arranging** (`src/arrange/`): `TileMap::arranged(&Picks, seed)` lays the kinds on the first `n` hexes of a
  spiral in three groups. Lines first, each kind as a *walk* (`walk.rs`): a chain of tiles from a
  random free hex that touches no line, each next tile on a free neighbour of the head that touches
  no line of the same family but the head, so no triangles and no merging; a straight kind keeps its
  heading with chance 0.85, a winding one takes straight, left and right alike; a walk that is stuck
  carries on from its other end, then starts anew, and when no hex satisfies the condition it is
  relaxed. Then ponds and open water, the first tile of each at a free hex beside the end of a water
  line (each end for at most one kind), then they grow by clumping (`grow.rs`); then land, which
  grows round all of it, by `PatchSize`: `Calm` (the default) one land kind at a time, the largest
  first, each a compact patch (`calm.rs`); `Mixed` every kind split into patches of three to five
  tiles that grow all at once from starts of their own (`patches.rs`, then `grow.rs`). Last,
  `Picks::raised` and `Picks::lowered` put marks on land tiles (`lift.rs`): only on land, one at most
  to a tile; the first of a kind of mark on a random land tile weighted by the kind's `rise` (raised)
  or `level` (lowered), each later one with chance 0.75 on a land neighbour of one already marked
  (weighted the same), otherwise a new start, so hills land mostly on heath, sand and wood and make
  ridges. More marks than there are land tiles is an error that says how many there are.

Steps, in the order `Layout::new` runs them unless a step says otherwise, one concern per file in `src/layout/`: `links` (which
way a line goes through a hex) and `ground` (the ground map per sixth; `sixths` is the combinatorics
of sixths and the segments between them), `lines` (a plan of the raw straight polylines first, then
the lines), `curve` and `warp`, `chains` (border chains: `chains.rs` finds them and decides which are grown and which
laid out; `smooth`, `straight`, `obstacles` and `settle` in `chains/` make their points), `index` (one bucket
grid of segments that the warp, the height and the chains' clearance checks all ask), `patches` (the connected sixths of one ground, which the chains ask for a patch's size and the regions take their outlines round), `regions`, `ponds` (pools of pond hexes),
`creeks/` (what a marsh grows; one file per step: `regions`, `mouths`, `tree`, `grow`, `prune`, `reaches`, `course`, `network`), `flow` (which way each water line runs; after the creeks and ponds), `lakes` (how the water of the lakes moves: after the surface, from the directions `flow` gave; `basin`, `stretches`, `rim`, `solve`, `field`, `build`), `lifts` (the raised and lowered tiles as plain data for the height:
a hex and an amplitude), `height` (the surface: ground field, hills and hollows, open-water bed, `arrivals` (where a line runs into water), line
cross-sections, contours; it needs the regions, chains, lines, ponds and the hills), `path` (search, ends,
crossings, `walking` (what a stretch of ground costs to walk and the steepest a path takes), `measure` (that cost of every
hex's half steps, kept across an edit), `crests` (a dike's crest, which the path walks along it), and `drawn`, the ways a person drew; it is found after the height and the lakes,
and walks over the surface, which does not read it), `scatter` (pools, trees, the rows of trees along planted lanes, reeds, drifts of heather, of marram and of dune grass). `src/meet.rs` says what stands where two grounds meet
and what a path needs to cross it. `src/svg/` draws. The relief (the 1 m samples and what they show)
is taken the first time the drawing or the summary asks, not when the layout is made. `src/model/` makes a layout
into geometry and `src/glb/` writes that as glTF; both are private, `Layout::glb` is the one method they add.

## Changing a map by hand

`src/edit.rs` and `src/place.rs`, for a consumer that points at a map and changes it one tile at a time (the map app,
`docs/map-creation-plan.md`). A `Place` is a row and a column of the text form and knows where it lies in metres
(`Place::at(east, north)`, `centre`, `corners`); the axial coordinates the layout works in stay inside the crate.
`TileMap::painted(place, kind)` changes a tile's kind or adds a tile, `marked(place, lift)` raises, lowers or levels
it (`Lift` is the mark, public for this), `erased(place)` takes it away, and `kind(place)` and `lift(place)` read. Each
gives a new map and leaves the old one alone, so a list of maps is an undo history. `TileKind::colour()` is the kind's
fill, for showing a tile before the layout has drawn it. A refusal is a `TilesError` in plain words, written to be shown
to the person as it is.

**Ways** (`src/way.rs`; Pascal 2026-12-13, "allowing to draw your own path would be nice"): a `Way` is a `WayKind`
(`Footpath` 1.4 m, `Track` 3 m) and a line of points in world metres. `TileMap::with_way(way)` adds one (refused,
with where, when a point every metre along it is off the map or in a tile of open water, a lake, the sea or a pond; a
water line is crossed on a bridge, so it is no reason), `without_ways_near((east, north), radius)` erases what is
within the radius (a way whose middle goes becomes two, a piece under a metre goes), and `without_generated_path()`
erases the path the generator makes, for good: the map says so in its text (`path off`). `ways()` and
`has_generated_path()` read. A change of a tile keeps the ways and the erased path. The layout has `paths`: the
generated path first, then each way in order, each with its width; a way's line is its points as given (no warp),
its hexes are those the line passes through, and its bridges and gates are found by where the line crosses the water
lines the tiles laid and the borders that are a fence or a hedge (`layout/path/drawn.rs`, `crossings::along_line`).
`Pieces::paths(piece)` gives every path's stretches within `PATH_MARGIN` of a piece, each with its width; the stretches
and their widths are in the piece's fingerprint, so a way redraws only the pieces it reaches.

**Timber props** (`src/prop.rs`, `src/layout/props/`): `Pieces::props(piece)` says where fences, gates, stiles,
posts and bridges stand, each as two places in metres; a consumer says how they look. All of it follows from the
finished layout and nothing is drawn by chance but by place (which gates stand open: one in four), so the same map
and seed give the same props. A prop is in the piece its middle is on and in that piece's fingerprint.

- **Bridges** stand where a path crosses a water line, both ends on the path's line, a sill past the top of each
  bank, the deck at most 1.2 m over the water. Over more than 2.5 m of water they have handrails (a stream, a
  canal), over less they are a plank (a ditch). A footpath's deck is 1.2 m, a track's 3 m. The drawing has no
  bridge and no crossing bar: its path stops at the bridge's ends and the water under it stays water.
- **Fences** where ditches and canals drain the land (within 60 m): the ditches are the fences, and timber stands
  only beside a path that has a grazed field on one side, and at the foot of a dike or sea dike a grazed field comes
  to. Elsewhere along every border of a pasture or damp field that no hedge, water or sea keeps: rails within 6 m
  of a path, wire further off, set back where the ground falls more than 2.5 m within 8 m. No post or bay stands
  in water, within 0.6 m of a trunk, on a path, or where one end would be 1.6 m over the other. The drawing shows
  only a field border's line; the props are the fence.
- **Where fences meet** (`ends.rs`, `built.rs`): a fence that comes within 1.5 m of one that stands already ends
  there, on a post the two share (the post the other ends at, or its nearest, or a new one that parts the bay); no
  fence passes through another, and a border two rules would fence has the fence of the first (field borders, then
  path sides, then dike feet). Ends within 4 m of each other are joined where the ground takes a bay. A corner is no
  sharper than 60 degrees along a fence and 45 at a shared post: a field that ends in a point has the point cut off
  where it is 1.5 m wide. Less than 6 m of fence that comes to nothing is not built. The foot of a dike is fenced only
  where no other dike, and no other bend of the same one, covers it, and no fence of any rule stands on a dike's slope
  or crest: a field's border ends at the fence at its foot. A path that slants through a fence (under some 37 degrees)
  has its gate or stile square to itself and the fence turns to that. The fence of a field's border is smoothed as a
  path's line is, by the same function (`smoothing.rs`).
- **Openings:** a stile where a footpath crosses a fence, a gate where a track does, a gate on the dam where a path
  comes off a bridge into a polder's field (from each post at most three bays of rail to the water, the shortest way
  between straight out and 45 degrees back along the bridge; no gate where the rails cannot reach it on both sides, or
  where the path bends away from the bridge at once), and a post where two paths meet.
- **Sizes:** rail bays at most 2.4 m and posts 1.1 m with rails at 0.45 and 0.9 m (Pascal's
  `docs/sketches/timber-module-sheet.md`; a stock post-and-rail fence to BS 1722-7 has the same 1.1 m and three or
  four rails, [Bracknell Forest drawing SD/300/01B](https://www.bracknell-forest.gov.uk/sites/default/files/2021-08/timber-fencing.pdf));
  wire bays at most 3 m (stakes 3 to 5 m apart,
  [Forestry Commission, Forest fencing](https://cdn.forestresearch.gov.uk/2022/02/fctg002.pdf)); gates 1.2 and
  3.2 m ([Peak District National Park, Field gates](https://www.peakdistrict.gov.uk/__data/assets/pdf_file/0023/64643/fieldgates.pdf));
  a stile 1 m; a footbridge at least 1.2 m (Hampshire County Council, footbridge guidance).

Decisions that look wrong and are right: the line is set back from a cliff *before* its crossings with paths are
found, or a stile is left standing alone where the fence no longer is; a fence's gate or stile is kept only where the
fence goes on on both sides of it by a bay and a half or comes to water, and where it is dropped the path goes past the
fence's end; a path through a hedge gets no gate, because nothing draws the hedge it would hang in, and nor does one
that comes into a polder's field where no fence is; a bridge over wide
water may lie some metres off the crossing where the path bends, and only its ends are on the path; a line set off to
one side (`line.rs`, `beside`) is trimmed by its distance from the line it came from, not by looking for where it
crosses itself: on the inside of a bend tighter than the offset it swings back over itself, and at a fork of dikes it
runs over the other dike, and all of that is nearer than the offset; a line moved back from a cliff is unfolded before
it is smoothed and again after, because each of its points finds its own way back in metre steps and eight directions,
and a fold cut off after the smoothing leaves a corner; only a field's border is smoothed: the line beside a path or a
dike comes from a smooth one, and smoothed itself it is drawn into the slope of a dike it goes round, where no fence
may stand (the dike's own line smoothed first lost half the fence at the feet); a gate at a bridge is square to the
bridge, not to the path: square to a path that slants, one of its rails lies across the bridge's end; every new bay
asks what stands already (`Built::crossed`), whichever rule it came from.

What it cost to learn: until 2026-12-26 each line was fenced as if it were alone, and no check asked how two bays
meet. Over the 480 maps of `the_timber_of_every_start_map_stands_right` 6,281 pairs of bays crossed, 9,073 bays ran
within a metre of another and 13,605 posts had a corner under 30 degrees, on 336 maps, most of them at the feet of
dikes; 30,020 bays stood on a dike, along its crest beside the path or up its slope at the end of a field's border, on
160 maps; and the rails from 141 posts of gates at bridges, on 85 maps, stopped short of the water, so that the gate
could be walked round. Now none (`tests/meetings.rs`, which also finds zigzags, needless gaps, bays in a path and bays
across the way onto a bridge). **Count the gates and stiles after a change of these rules:** a rule a little too
strict takes a bay from beside a stile, the stile goes with it, and the map has fewer faults for having no stiles
(once 0 of 1,843, once 436). On 53 of 480 maps 137 sides of gates and stiles closed nothing, and no check saw it until
one asked what each gate closes. 130 of them came of a rule that put a gate wherever a path came into a polder's field
"through its ditch line": no ditch lay beside any of them in the 48 maps looked at, and the rule and its 78 gates are
gone. **Smoothing alone was not the fix:** put on the first placing it took the doubled bays from 9,073 to 777, the
sharp corners from 13,605 to 2,514 and the crossings from 6,281 to 1,200, but left the zigzags (9,112 to 8,962) and
20,709 bays on dikes. **A check finds only what it was told of:** the fences on dikes and the open gates were seen on
the bench, after the first checks had passed on every map.

Known gaps: a gate's open leaf is not checked against the fence beside it; two trunks close together on a line leave a
gap of a step; the props are recomputed for the whole layout on every change (30x26: 5 to 12 ms, 100x100: 65 to 190
ms, on a busy machine, about twice what it was before fences minded one another; most of it is asking the ground, half
metre by half metre, for water, slopes, paths and dikes); a wall or hedge is not a prop; Pascal's woven reed screen is
not placed.

**The drawing's frame is a promise** (`Layout::svg`): the `viewBox` is in metres and in the top view a point east and
north is at `(east, -north)`. A test holds it, because a consumer that shows the drawing finds the tile under a point
that way. `Layout::map_svg` is the same drawing without the legend, with one margin on all four sides: the map app
has a palette for a key, and the legend's column lies west of the map, where a map that grows west would push it along.

**Decisions that look wrong and are right**

- **A way is part of the map and is not checked against it again.** `with_way` refuses a way over open water or
  off the map at the moment it is drawn; a tile painted under it afterwards (a lake over a footpath) is not refused
  and the way goes on across it, drawn as it is, because painting must not be refused for something far away
  and a text read from a file is not checked either. The layout draws what the map says.
- **A bridge is found where the way crosses a water line the tiles laid, not a creek.** The generator's own path
  never bridges a tidal creek (it never enters a marsh), and a way that crosses one is drawn across it with no
  bridge; a creek is mud, not a ditch.
- **A path wider than a footpath keeps trees, reeds, pools and the numbers off by its edge.** The distances were
  made from a footpath's line (2.5 m for a tree), so a track keeps the same distance from its edge, which is
  0.8 m farther from its line (`PathIndex`). The generated path is a footpath and nothing of it changed.
- **The share code holds the ways and the erased path** (format 3, 2026-12-13, Pascal: a map shared came back
  without its paths): see "The share code".
- **A changed map is not moved to its corner.** A map from text, a seed or picks lies in its corner (first row 0, first
  column 0), and that used to be true of every map: `from_tiles` moved it there, which is what made two maps equal
  wherever they were written. The first version of painting therefore refused a tile north of row 0 or west of column 0,
  because moving the map one row down would move every tile, and the layout decides by position: one tile would redraw
  the whole map and its share code would list every tile as changed. Pascal wanted maps to grow every way (2026-12-09),
  so a map now has a place on the grid: a change leaves the other tiles where they are, rows and columns north and west
  of the corner are negative, two maps are equal when they have the same tiles at the same places, and the text of a
  map that is not in its corner starts with a line that says where it lies (`at -2 -1`, see "The text form"). Measured
  on the 20x16 start at seed 3 with two rows added north and two columns west (`layout/tests/grown.rs`): of what stood
  more than four tiles from the old edge, all 600 trees stand where they stood and the ground is as high to 0.2 mm; 17
  of 22 pools and 249 of 293 clumps of reeds stayed, the others belong to a patch or a shore that reaches the old edge
  and is a bigger patch or a longer shore now. Erasing the whole north row or west column moves nothing either.
- **A painted tile keeps its mark when the new kind can carry one.** The mark is the ground's height and the kind is
  what covers it: a raised heath painted wood is a wooded hill. Painted to water it is level, because water cannot be
  marked and the text of the map would not read back.
- **A tile that touches water cannot be lowered by hand** (Pascal, 2026-12-09: "only allow them on spots that dont get
  filled with water, at least for now"). A hollow beside a lake, the sea, a pond or a water line has nothing to hold
  the water back. `marked` refuses it and says which water the tile touches; raising and levelling there are as
  anywhere. It is a rule for the hand and not for the map: the text form and the start maps may hold a lowered tile
  beside water (a dune slack by the sea is one), and in the height field a hollow never goes under water anyway
  (`layout/height/hills.rs`). The other idea, that such a tile becomes water, is not built. The one exception is chalk
  (a kind whose cliff has `slips`) at the sea: slipped ground stands metres over the sea and cannot fill (above, "Chalk
  lowered at the sea has slipped"); beside a lake, a pond or a water line it is refused still. The rule is here and not in
  the app because which kinds are water is the generator's to know.
- **Taking the mark off a tile that has none is nothing, not a refusal**, also on water: a drag with the Level tool
  across a lake should not complain.
- **Painting does not ask whether the place touches the map, and cannot be refused.** A map need not be connected, and
  a rule about what a person may reach belongs to the tool that points, not to the map. `painted` gives a map and not a
  `Result`, since nothing is left that could fail.

## Pieces of the drawing

`src/piece.rs` and, in `src/svg/`, `sheet.rs`, `assemble.rs`, `whole.rs`, `cut.rs`, `margin.rs` and `pieces.rs`. The
map app places one tile at a time. The drawing of the whole map is 4.3 MB at 30x26 tiles (780 tiles), and the app read
and drew all of it for every change (1.7 s). `Layout::pieces()` writes the same top view as squares of ground, each an
SVG of its own, and says for each a fingerprint, so a consumer reads and draws only the pieces whose fingerprint changed.

```rust
let pieces = layout.pieces();
for (piece, fingerprint) in pieces.fingerprints() { /* in order: row, then column */ }
let svg: Option<&str> = pieces.svg(Piece::new(column, row));
let water: Option<&Water> = pieces.water(Piece::new(column, row));
```

**A piece also says what kind of ground it has** (`src/grounds.rs`, 2026-12-11): `pieces.grounds(piece)` is a
`Grounds`, the `TileKind` of the ground at every metre, on the samples of the heights below (129 by 129, both
ends of a side counted) and `None` outside the map, for a consumer that grows something on a kind of ground (the
map app's grass). It is what `Surface::ground` says at the point, so it follows the warped borders of the fields
and not the hexes, and a line (a path, a ditch) is not in it: under a path it says the field. It is in the
piece's fingerprint, so a hex painted from one kind to another changes the fingerprint of the pieces it reaches
even where the drawing's colours would be the same. It is made in the step that writes the pieces, which is 91 ms
at 70x70 with it; what it adds to that step is not measured apart.

**A piece also says how high its ground is** (`src/heights.rs`, 2026-12-10): `pieces.heights(piece)` is a `Heights`,
a sample every metre over the square with both ends of a side counted (129 by 129), for a consumer that lays the
drawing over ground that rises. Four things about it are deliberate:

- *They are the samples the contours and the shading were made from* (`Relief`), read and not computed again, so the
  lines of the drawing lie on the ground they were traced on and the heights cost nothing beside the drawing.
- *It is what is seen, not the ground*: where the ground is under water the height is 0, the water. All water stands
  at one level, so nothing is below 0. A consumer that wants the bed has to ask for something that is not here yet.
- *A sample one step outside the map has a height* (the mean of the samples inside that it touches, as the contours
  use), so a square of four samples that the rim crosses can be drawn; farther out there is none. "No height" must be
  asked before the clamp at 0: `f64::max` makes 0 of a NaN, which put the whole world outside the map at the water's
  level until a test said that a point far from the map had a height.
- *The fingerprint of a piece covers its heights too*, so one comparison says whether the drawing or the ground under
  it changed. Two pieces that share a side hold the same samples along it, because the grid is whole metres of the
  world and so are a piece's sides.

**A piece also says where its clumps of reeds are** (2026-12-13): `pieces.reeds(piece)`, each clump the layout's
scatter puts along the water (both sides of a water line, round a pond, along a shore of reeds), metres east and
north, for a consumer that grows reed there. A clump within `Pieces::REED_MARGIN` (3 m) of a piece's square is one of
that piece's too, so a consumer that grows less wide than that round a clump needs no other piece; the clumps are in
the piece's fingerprint. The drawing still draws each as its dot.

**A piece also says which trees stand on it, and does not draw them** (`src/standing.rs`, 2026-12-10):
`pieces.trees(piece)` are `StandingTree`s, each with its foot, the radius of its crown, its height and its colours, for
a consumer that stands the trees on the ground. Deliberate:

- *The pieces' drawing leaves the crowns out* (`assemble::Trees::LeftOut`), because a crown drawn on the ground would
  lie under its own tree. The drawing of the whole map (`svg`, `map_svg`) keeps them, so the two no longer show the
  same thing where a tree is. A consumer that compares a piece with the whole drawing has to leave the trees aside.
- *A tree is in the piece its foot is on*, once; its crown may reach over the side, and a consumer draws it whole.
- *How a tree is proportioned is said once*, in `standing.rs`: the crown is a ball of the tree's radius flattened to 0.8
  of it up and down, its top at the tree's height, on a trunk of 0.08 of the radius to the crown's middle. The 3D model
  (`model/trees.rs`) reads the same functions, so the tree in the `.glb` and the tree on the screen are one shape.
- *Scrub is lower than its crown is high*, so the middle of its crown is under the ground and half a ball shows. That
  is what scrub is here; do not clamp it.
- *The colours travel with the tree* (crown, the line round it, trunk), as `TileKind::colour` does for a tile: the
  palette is the generator's.
- *The fingerprint covers the trees.*

**A piece also says where its water is** (`src/water.rs`, `src/flow.rs`, 2026-12-10): `pieces.water(piece)` is a
`Water`, for a consumer that paints living water over the drawing. It has the piece's water alone as an SVG, and on the
grid of `Heights` (129 by 129, a sample every metre, the same samples) three things for each sample: `depth`, `kind` (a
`WaterKind`) and `flow`. `None` where no shape of water reaches into the piece. Deliberate:

- *The drawing of the piece does not change*, byte for byte (a test holds the hash of the 56 texts of the start map, and
  the CLI's drawing of the whole map is the same bytes as before). The water is given as well, not instead: under the
  consumer's water the drawing keeps the bank, the shore, the pattern of the sea and the contours below the water.
- *What is in the water's SVG*: the fill of the open water with its depth tint, the water of the water lines, the ponds
  and the pools with the tint of the ponds, in the colours and the order of the drawing, cut by the same code with the
  same margin and numbers (`write` in `pieces.rs` is run on a second sheet). *What is not*: the pattern of the sea, the
  casing of a water line (a dark outline, `OUTLINE`; it is a bank, not water, so it stays in the drawing and shows round
  the consumer's water), the outline of a pond or a pool, the contours, the chevrons, the shore lines, the reeds, the
  labels and the paper. The fill of a region has a stroke of its own colour (it fills the seam between
  regions); that is water and stays. `layers::Seen` says which layers draw all of themselves and which the water alone.
  The two tint layers are the costly ones to write, so the water's sheet holds clones of the groups the drawing has
  (`assemble.rs`), and does not write them again.
- *Depth is minus the relief sample*, where the sample is under the water and inside the map: the same samples the
  contours below the water and the tint are made from, so the bed of a lake, a pond and a water line is as deep as the
  relief says. It is 0 on land, outside the map (a sample one step past the rim is outside here, unlike `Heights`, which
  gives it a mean; `Water::is_outside` says which samples those are, for a consumer that carries the water on past the
  rim so that the rim is no shore) and beyond the grid. The scattered pools of bogs and damp ground are perched on the ground and the
  relief does not know them (they are made after it), so a sample of a pool has no depth and no kind, though its shape is
  in the SVG.
- *A sample has a kind exactly where its depth is above 0*: the sea or a lake (read from the kind's bed rules, `Bed::sea`),
  a pond, a stream, a ditch, a canal or a creek. Where two waters overlap the open water wins over a pond and a pond over
  a water line, as a ditch that runs into a lake is the lake where it is under it (the line runs on under the shore, so
  the bed of the lake is what the relief has there). Between water lines the nearest wins, the rule the flow uses. A
  test checks on twelve start maps of 20x16 and a map with every water that no sample under the water is left without
  a kind and a depth.
- *The flow is the model's flow function* (`flow::flow_at`, moved from `model/` to the crate's top so that the pieces
  and the model both read it). On a line it is given only the water lines that can reach the wet samples of the piece
  (the box of the samples, grown by the half width and the fade of each line), and only the samples that are wet and
  not in a pond are asked, which is what keeps the cost small. In open water it is the lake's field
  (`Lakes::velocity`, one source for the model's vertices and the pieces' samples, a sum over the lakes whose box holds the
  point): a lake sample keeps its kind, `Lake`, and has a flow where the lake carries a river; it is exactly 0 in the sea,
  in ponds, in a lake that stands still and on land. The fade of 1.5 m past a bank of a line is not carried into open
  water: open water is no line's.
- *`over_svg()` is what the drawing draws over the water*, so a consumer that paints moving water over `svg()` can draw
  the things back on top. Layer by layer, in the drawing's order (`assemble.rs`, `Sheet::add_over`): **in** are the rim
  (a thing: the edge of the map), the borders (what stands where two kinds meet: hedges, fences, banks, beaches), the
  reeds, the path and the labels. **Left out** are the signs on the water, which the
  moving water replaces: the contours below the water, the hex grid, the chevrons of the flow, the pattern of the sea.
  Also left out, though they lie over the water in the drawing, are the casing of a water line and the outline of a pond
  or a pool: they are the shore of the water itself, half of each lies outside the water's fill and stays visible
  round the consumer's water, and the half inside would have to be drawn as a stroke over the water, which is a sign
  that the consumer's own shore should make. The trees are left out of every piece. The labels are all of them (contour
  numbers and spot heights) and are not told apart by whether their line lies under water.
- *It is made from the text the piece's own writer already cut* (`write` in `pieces.rs`): the groups marked as over are
  kept as the piece is written and put into a second document with the same header, the same clip and the same
  numbers, so every line of it is a line of `svg` in the same order (a test holds that) and nothing is cut twice. A piece
  with water but nothing over it has an empty, valid document.
- *The fingerprint covers the water*, its text, what is over it and every sample.

Known gaps of the water:

- **A narrow line falls between samples.** A ditch is 1 m wide and a sample every metre, so part of a ditch has no sample
  of its own, and its depth is 0 where the sample missed the trough. The SVG has the whole ditch.
- **Along the rim the samples stop before the water does.** A sample outside the map has no depth, and the rim runs
  through the grid in steps, so a notch of a sample or two is dry along the rim where the SVG's water goes to the rim
  (seen on the sea at the west of the start map).
- **A piece can have water and no wet sample**: the shape reaches into its grown square, but only the margin or a pool
  or a ditch that missed the samples is in it (5 of the 48 pieces with water of the start map at seed 1).
- **Where a line is held by one bed and reached by another** (two lines side by side), the kind and the flow are those of
  the nearest, which may be the one whose bed does not hold the sample. Seen nowhere on the test maps; reasoned.
- **The over drawing is whole, not cut to the water.** It holds every border, path and reed of the piece, also on
  dry land, as the drawing has them; drawn over the consumer's water and everything else it covers the same pixels with
  the same colours, so it costs bytes (a piece with water has about 20 kB of it) and no look. A consumer that wants only
  what is near the water has to clip it itself.
- **A bridge or a reed seen through moving water is the drawing's**: no shadow on the water, no reflection.
- **No pools in `WaterKind`** until the relief carves them: a pool with a depth would be a change to the height, and so to
  contours and shading.

**Measured, water** (release build, 14 cores, the start map 30x26 seed 1, `Layout::pieces()`): 0.320 s the first time
(relief made) and 0.175 s after, before; 0.32 to 0.35 s and 0.185 s after (steady about 5% more, the first about 2%, within
the noise of the machine; the same with `over_svg`, which costs a second string per piece with water). A first version that wrote the tint layers again for the water's sheet was 10% slower; sharing
them was the fix.

Known gap: a corner of the rim that pokes into a square of samples none of which is inside the map has no heights
round it (a sliver of at most a few decimetres).

**What a piece is.** A square of ground of `Piece::SIDE` = 128 m, fixed to the world: column = floor(east / 128), row =
floor(-north / 128), so rows run south as a `Place`'s do, and both may be negative. Its SVG has the `viewBox` of its square
in the frame of the top view (a point east, north is at `(east, -north)`, the promise of `Layout::svg`), `width` and
`height` 512, and nothing of the map it came from: not the map's `viewBox`, not its bounds (a test paints a tile 60 rows and 60 columns
away, which moves the map's whole frame, and all 56 pieces are the same text). It holds no paper: no background
rectangle, the consumer clears to the colour. It holds the definitions it uses (the patterns of the kinds drawn in it,
the blur if something is blurred, the clip path cut to it) and every shape that reaches into its square grown by the
margin, in the order of the whole drawing, the groups round them as they are in the whole. Fingerprints are FNV-1a over
the text and are comparable within one run.

**How it is made: the drawing as data, written whole or per piece.** Each layer in `svg/` used to format SVG text and
`mod.rs` concatenated it; a piece would then have had to find out where things lie by reading the text back, which the
experiment did (`docs/map-creation-plan.md`) and which is the wrong way round, since the layer knows. Now a layer returns a
*group* (`sheet.rs`): what wraps it (nothing, clipped to the map, softened and clipped, the label group) and its shapes in
order. A shape is a path (its attributes, how it is painted, and its parts: points, whether closed, and the data exactly as
the whole drawing writes it, the shading's relative `h` and `v` or the absolute `M L`), a circle (centre, radius, and what
else is said of it), or a thing placed at a point (a text, a shadow: where it is, how far it reaches,
its text). `whole.rs` writes the whole drawing from the list, byte for byte what it was: the existing test holds the top
view of the three demo maps, and this change was held to the bytes by comparing, before and after, the CLI's drawings of the
start maps 30x26 seed 1, 20x16 seed 3 and 44x36 seed 2 and of the three demo maps, and `svg` and `map_svg` in both views of
seven maps (an oracle outside the crate). `pieces.rs` writes a piece from the same list.
`assemble.rs` is the one place that says which layer comes after which.

**The margin** (`margin.rs`, one place): half the widest stroke or three standard deviations of the blur, whichever is
more, to the next whole metre, and a metre more: 6 m. The widest stroke is a canal's casing, 8 m and a thin outline on
both sides; the blur is `SOFTEN`, 0.5 m, which reaches 1.5 m. A shape whose box does not touch the square grown by 6 m
cannot colour a pixel of the square. A test reads every stroke width of the drawings of every start map and fails when one
is wider than `widest_stroke()` knows of, so a wider stroke added anywhere makes it say that the margin must grow.

**What is cut and what is kept whole** (`cut.rs`, pure geometry with its own tests). A part wholly inside the grown
square is written as the whole drawing writes it. A part that crosses it is cut: a closed or filled one as a polygon
(Sutherland-Hodgman, per ring, so a hole is cut like any other ring; the new sides lie in the margin, where nothing
shows), an open unfilled line into the stretches inside it (Liang-Barsky per segment; a line that leaves and comes
back is two stretches). Circles and placed things are in or out by their reach. A cut part keeps the way its data is
written: the shading's strips stay relative `h` and `v`, which halved the size of a piece (170 to 104 kB on average).

**Why long lines are cut.** A contour line that crosses the map, kept whole, makes every piece it passes look changed
when a tile far away changes: 46 of 56 pieces for one tile in the experiment, 6 cut. The cut keeps what a piece shows of a
line and nothing of the rest of it.

**Why dashed lines are not cut.** A dash pattern starts at the start of the subpath, so a stretch cut out of the middle
starts its dashes somewhere else and every dash shifts. A dashed part is therefore kept whole in every piece its box
touches. The longest on the 30x26 start at seed 1 is 216 m in 277 points (a half-way contour), more than a piece and less
than three; a test holds that none is over 500 m, which is the length at which this stops being cheap.

**Why there is no paper.** The paper is the colour of the consumer's canvas and not a property of the ground: a piece is
ground only, and the consumer clears to the paper colour before it lays pieces down.

**Measured** (release build, 14 cores, medians of 5): 30x26 seed 1: `Layout::new` 116 ms, `map_svg` 167 ms (299 ms the first
time, which makes the relief that is lazy), `pieces()` 172 ms (306 ms the first time): 56 pieces, mean 104 kB, largest 331 kB,
5.8 MB in all (the whole drawing is 4.3 MB; a shape that crosses a side is in both pieces). 44x36 seed 1: 269, 379
(635 first), 376 (660 first) ms; 108 pieces, mean 99 kB, largest 331 kB, 10.7 MB in all. `map_svg` is about 5% slower
than before the display list (160 and 362 ms with the relief made, before), the price of holding points and text for
every part.

On the 30x26 start at seed 1, the pieces that change (of 56): paint row 13, column 15 to wood 6; add a pasture at row -1,
column 10: 1; add a heath at row 8, column -1: 2; erase row 0, column 10: 10; erase row 13, column 15: 10 (12 before the parts
of a path were put in order, see below). One tile painted far from the rest (row 20, column 25, wood) changes 8, and at other
seeds 1 to 8. The tests hold ceilings with room (10, 3, 4, 16, 16).

**Decisions that look wrong and are right**

- **The parts of a path are written in the order of their data, not the order the layout has them in.** The parts of one
  path are one shape to the renderer, so the order does not show, but the order the contours were traced in changes when
  tiles are added, and a piece then differed with no line of it different. Sorting dropped "erase row 13, column 15" from
  12 pieces to 10. It is the one place where a piece is not the whole drawing's order; a part wholly inside is still its
  text as the whole drawing writes it.
- **The blur of a piece is defined over the piece, in user space.** An SVG filter that says nothing of its region covers
  the box of what it blurs, grown by a tenth: in the whole drawing that is the whole map, in a piece it is whatever strips
  are left in it, a few metres, and the blur would stop short of the box and show a seam where the next piece begins.
  `definition_over` gives the filter the grown square as its region. This is reasoned from the SVG specification and not
  yet seen: the app's rasteriser is what compares a piece with the whole drawing.
- **The shading's own piece type is called `Strip`.** It was `Piece` before there was a `Piece` that anyone may name.
- **Texts and circles are in a piece by their reach, and never cut.** A text reaches as far as its box and its halo; a
  circle as far as its radius. The margin already covers their strokes.

**Known gaps**

- **A piece far from a change is not always the same text.** Two rows added north and two columns west of the 30x26 start
  (seed 1) leave 15 of the 20 pieces more than six tiles from the old edge the same text (the test holds 60%); at other
  seeds it is 8 to 10 of 20, and on 44x36 30 of 54. What differs is never the ground but what the generator makes of a
  whole thing: **the reeds** along a stream, which are walked from the start of the line (`scatter/reeds.rs`), so a line
  that grows at its north end shifts every clump on it by the fraction of a step (0.06 m at 250 m from the change);
  **the contours**, whose lines come out with the same points in another order or the other way round (so a stretch of
  one is written from its other end, and the label of its number, placed on the first free stretch from the start of the
  line, moves); this is the order `join` in `height/contours.rs` traces them in, which follows the order of the grid's
  crossings, and why adding tiles reverses some of them was not followed further; **the chevrons**, which are placed at
  equal shares of a line's length, so a longer line moves them (0.01 m seen). Each is a candidate to make local by
  anchoring it in the world and none is done: the pieces were to be a way of writing the drawing, and the generator is another job.
- **Only the top view has pieces.** The tilted view's shapes are in the sheet and are written whole; nothing cuts them.
- **No pixels are compared here.** That a piece looks like the whole drawing is the app's check, which has a rasteriser;
  what is held here is the text: that every shape that reaches into a piece is in it, that no shape that does not is,
  and that what is cut keeps every point of it inside the square.
- **A piece is a square of 128 m for all maps.** A map of one tile is as many pieces as its drawing touches (four or six),
  and a dense piece is 330 kB; neither side was tuned.

## Start maps

`TileMap::started(&Start::new(columns, rows)?, seed)` (and `atrium-cli tiles --start 30x26 --seed 7`) makes a
map of a whole landscape from nothing but a size, a coast and a seed. A start is of one of three coasts
(`Start::with_coast`, `Coast::Dutch`, `Chalk`, `Cornish`; `--coast` on the command lines), and each coast is its own
set of rules in its own folder: "The Dutch coast" (the default, and what the rest of this section is about until the
next heading says otherwise), "The chalk coast" and "The Cornish coast" below.

### The Dutch coast

A whole Dutch estuary landscape: the sea on one side, a river that winds
from the sand country into it with a mouth that widens over the dunes, a salt marsh behind its own dike, beach,
foredune and dune valley, a wood belt, bulb fields, two polders with ditches every third line, a canal, a peat lake
with a ring of hay land, an orchard, a willow lane, a wiel behind a river dike, and in the sand country a stream
with carr and meadow, a duck decoy, a bog and a sand drift. A size is at least 20 columns by 16 rows and at most
ten thousand hexes (`MOST_HEXES` in `start/entry.rs`, its own number since 2026-12-20; the arranging of `--pick`
keeps its 5000); `Start::new` says which when it is not.

Three rules came from looking at the pictures, and each has a test over the same seeds and sizes as the other start tests: a
wiel has no ditch, canal or stream tile next to it (the ditches give way to it, as they do to every claimed tile, and keep one tile clear
all round); a wiel stands in grass (pasture, meadow, hay or damp) and a willow lane runs over grass only, never through the orchard
or the ring of the peat lake; and an orchard is on every 30x26 map and every 44x36 map, and on most 20x16 maps. The orchard is a flower of
seven tiles where one fits and otherwise a triangle of three tiles that touch each other and lie off the ditch lines of their polder
(an earlier orchard that took ditch lines killed the only ditch of a 20x16 map). The polder is drawn before the places for this, so a
place can ask what the polder will put there.

Two more came from the user looking at them. Bulb fields lie inland: a band that begins about a third of the way into the polder
(`Belts::bulb_start`, never less than two tiles from the wood belt, and a tile and a half short of the sand country), in which a
parcel is bulbs by the polder's share (0.40 to 0.85) and every other parcel is the polder's own mix, so the bulbs have grass
round them ("tulip fields are mostly not close to the beach, they are more inland near grass fields"). The first rule put them in the
strip nearest the dunes, as on the old dune sand of the Bollenstreek, and on a map this compressed that read as tulips behind
the beach. Measured over the 120 test maps: every map has bulb fields, none beside the sea, sand, the wood belt or the marsh, and
their neighbours are grass 3175 times against 331 for crop and orchard. And a wiel is given up on a map it would leave without a
ditch (`dutch/plan.rs`): a wiel keeps the ditches one tile away, and on one 20x16 map that was the only ditch of the polder.

A bulb field lies in beds 4 m wide: pink, yellow, purple and red, deep as a field in flower is (Pascal 2026-12-17, of
pictures of fields in bands of colour: "deeper color"; they were three pale ones). `TileKind::beds` says their width, their
colours and the headland's soil (`kinds/bulbs.rs`), so a consumer paints and plants the beds as the drawing draws them; where
each field's beds lie is the layout's (below).

And the hay round the peat lake is a closed ring at both sizes (`places::LAKE_SIZES`). Tiles lie at 1, 1.73, 2 and 2.65
tile widths from a centre tile and a tile is in when it is nearer than the radius, so the smaller ring's radius of 2.0 took the six
tiles at 1.73 and left out the six at exactly 2: six hay tiles that did not touch, each a field of its own, and round the lake a star.
It is 2.1, twelve tiles. That changed start maps, so `START_VERSION` is 4 (3 was the bulb fields).

And a parcel is the strip between two ditches, all of it (2026-12-18, Pascal, of bulb fields a ditch ran through and
of single bulb tiles: "there mostly full fields", "the smaller pieces here as well"). A parcel was counted in threes
from the polder's first line, whatever line the ditches were on, so in two polders of three a ditch ran down the middle
of every parcel; and a parcel was bulbs tile by tile, as far as the band reached, which left corners of a tile or two.
Now a parcel is the ditch's line and the two lines of fields after it (`polder::parcel`), it is in the bulb band if any of
its tiles is, and then all of it is bulbs but the tiles within one of the wood belt or the sand country. That changed start
maps, so `START_VERSION` is 5: every share code made before is refused.

**Bulb fields are farmed** (`layout/beds.rs`, `Grounds::beds`, 2026-12-18; Pascal: "farmers plant these efficently thats
not diagonal", "if it cant fit a whole row width then might be better not to do tulips", and his sketch of a bulb field:
the beds, a strip of bare soil, the grass of the bank, the ditch). The layout finds each field of bulbs as it finds a
crop's (`fields::Grid`: the bulbs' ground on a grid of 2 m, cut where a line or a path runs, and what hangs together is a
field), and says for every sample of bulbs' ground what it is:

- *in no field*: within 3 m of water (the bank), at the foot of a dike, at a path's verge, or in a piece under 400 m²
  or one no whole bed fits in. Grass, for whoever draws it.
- *the headland*: in a field, but no bed is planted there. Bare soil.
- *a bed*: planted. A bed is planted at a point only if, across the whole of its 4 m there, it lies 3 m or more inside the
  field's edge: so a bed is whole or is not there, it ends square, and where a field's side slants the beds end in steps.

The beds of a field run along the edge it lies along most: of the stretches of line and path the field ends at that run
within 30° of the field's own long way, the way that has the most metres of them within 5° of it (20 m at least); a field
that lies along nothing runs its beds along its own long way (the main axis of its cells). What it cost to learn: the
long way alone leans a few degrees off the ditch wherever the field's outline has a corner cut off, and the beds then end
in steps all along the ditch; and the mean of every edge near the long way put the beds of a field between a ditch and a
slanting dike at an angle between the two, along neither ("this is weird there still on a angle", "the ones touching the
dyke"). The way across the beds is one of 1024 steps of a half turn (`Grounds::BED_DIRECTIONS`, `Grounds::bed_across`), so
the tiles' own count of beds and a consumer's are of the same number; beds are counted from the map's corner along that
way, with no start of their own, so a field's first bed may begin up to a bed's width inside its headland. The numbers (bank
3 m, headland 3 m, 400 m², 30°, 5°, 20 m) are by eye. A piece with bulbs is not carried over an edit, as one with a crop is
not (`Grounds::has_fields`): a ditch drawn three tiles away turns its beds.

The drawing draws each field as it is laid (`BulbFields::drawn`, 2026-12-18): the region of bulbs is a pasture's grass, as
the map app grows it on the bank; over it each field's outline is the headland's soil, and over that each planted stretch
of a bed is a rectangle in its bed's colour, one path for the soil and one for each colour. The bulbs had a pattern of
stripes one way, 20° off north, over every field, which agreed with no field's beds. The outline is the edges of the field's
2 m cells, so it goes in steps along a side that slants to the grid, as the beds end in steps there; a planted stretch is
found by asking every half metre along the bed (`planted`), so its end is drawn to within a quarter metre.

A dike is grass from the foot of one slope to the foot of the other (`Grounds::on_a_dike`, 2026-12-18; Pascal: "tulips now
run up the dyke .. which is weird net would never do"). Its ground is the land's beside it, as its height rises from it,
so a consumer that grows a field's crop on a field's ground asks here too: the map app grows a dike's grass on it and
stops the wheat, its margin and its wheel tracks at the foot. A crop's fields themselves are not cut by a dike, as the
bulbs' are, so a field's tramlines run on under the slope; the consumer leaves them off it.

**The start version is each coast's own** (`VERSION` in `dutch/mod.rs`, `chalk/mod.rs`, `cornish/mod.rs`; the Dutch
coast's is 5, the two rock coasts' 1, and `START_VERSION` in this file's history is the Dutch one). It is written into
every share code of that coast. A test per coast freezes the text of a few start maps as snapshots (three Dutch ones in
`src/start/dutch/snapshots/`, two of each rock coast in `src/start/snapshots/`, kept with `insta`, the crate's one
development dependency); when one fails, that coast's rules changed what a seed makes, and its `VERSION` has to be raised
in the same change (that is what the comment on the test says), because every code made before it would otherwise read
back as a different map. The version is in each snapshot's name, so raising it asks for new snapshots
(`INSTA_UPDATE=always cargo test -p atrium-tiles the_start_maps`) and the old files are deleted with it. They were
three FNV-1a fingerprints until 2026-12-09: a fingerprint says that a map changed, a snapshot shows the rows and tiles
that moved, which is what was looked for by hand each time the start rules changed. *One version for all coasts was
the first design and lasted an afternoon* (2026-12-20): the rock coasts are new and will be tuned, and each tuning
would have refused every code of a Dutch map, whose rules had not changed.

**Why.** The map is where the hand crafting of a landscape begins, not where it ends: the seed makes a start, the
person changes tiles by hand (`--out start.map`, edit, `--map start.map`), and later such a map is shared. So a start has to
be a whole landscape at the first look, with every kind of the vocabulary in its place, and plain text that reads
back as the same map (it is a `TileMap`, no new type is kept). The only public surface is `Start`, `Coast` and `TileMap::started`;
everything under `src/start/` is private.

**The plane.** Every coast is planned on one canonical plane in tile units (x east, y south, the sea in the west; on the
Dutch coast the marsh and the large polder in the north) and mirrored at the one place where a hex is asked for (`frame.rs`): the
seed picks whether the sea is west or east and whether the marsh bank and the large polder are north or south. The
chain rules (dikes, canal, stream) walk the real grid and ask the frame which two directions lead toward the river,
so a mirror never leaves a rule half done.

**What the seed varies.** The mirrors; the river's middle row, the length and height of each bend and its
mouth; the width of every belt (sea and dunes about a tenth of the width each with a floor of two tiles, beach and
foredune one tile each, the wood belt one or two, the sand country about the eastern third); the sites of the places, some of which are
left out on a small map; the axis of the ditches of each polder and the axis of the canal (always another one);
the noise that shapes the dunes, the heath, the woods and the parcels.

The Dutch rules, each in its own file under `dutch/`, in the order `dutch/plan.rs` paints them (broad to particular, each
over what the ones before it left); the first row and the last are shared by every coast and lie in `start/` itself:

| file | rule |
| --- | --- |
| `frame.rs`, `axis.rs`, `noise.rs`, `canvas.rs` (in `start/`) | the mirrored plane, the three hex axes, the seeded noise and dice, the tiles with what is already claimed |
| `belts.rs` | the widths of the north-south belts |
| `coast.rs`, `dunes.rs` | sea, beach, the sand tile the foredune stands on (the height makes the dune: `layout/height/foredune.rs`); the dune valley (lowered sand, a few ponds that never touch), the lee (heath or sand by noise, raised by noise), the wood belt |
| `polder.rs` | the fields of the two polders in parcels four tiles long, each the strip between two ditches, bulb fields by the whole parcel in a band inland among the grass |
| `sand_country.rs` | heath and wood on sand, some raised, and a meadow strip one tile wide along the river |
| `river.rs` | the winding river, two tiles wide inland, widening over the dunes into the mouth; sea and lake tiles |
| `marsh.rs`, `dikes.rs` | the salt marsh on the first stretch of one bank; one dike per bank as a thin chain from the high ground to the sand country; the wet foreland between dike and river, found by flooding |
| `places.rs` | peat lake and hay ring, orchard, willow lane, wiel, duck decoy, bog, drift: each by random sites kept clear of everything laid before |
| `canal.rs` | one straight canal from the rim to the river through the large polder, the only break in a dike |
| `stream.rs` | a stream through the sand country to the river with carr and meadow beside it |
| `ditches.rs` | a ditch on every third line of a polder's axis, wherever the land is still free, runs of at least three tiles |
| `plan.rs` | the order the rules are asked in and nothing else |
| `entry.rs`, `dispatch.rs` (in `start/`) | `Start`, `Coast`, `TileMap::started`; `dispatch.rs` is the one `match` on the coast (which rules, which version) |


### The chalk coast

`Start::new(columns, rows)?.with_coast(Coast::Chalk)` (`--coast chalk`): downs cut off at the sea by a white cliff, as
between Seaford and Eastbourne and at Dover. It is made of what the layout already knows of chalk ("Chalk stands as
downs" and what follows it): the start only says which tiles are chalk, which are raised and which lowered, and the
heights, the cliff, its foot, the hanging valleys and the ledges come from the layout as they do for a map painted by
hand. Along the coast, in an order the seed picks: a haven (a river's valley through the downs with a tidal creek in a
salt marsh at its mouth, as the Cuckmere's), the long cliff with one bay and with dry valleys that hang over it, and
at one end a stretch that has slipped into ledges. Behind the downs lies low farmland.

| file (`chalk/`) | rule |
| --- | --- |
| `stretches.rs` | where along the coast the haven, the bay and the slipped stretch lie, and how wide each is |
| `shore.rs` | the shore's line: a wander of 0.8 tiles over 11, points and bights of 4 % of the coast's length, the bay, a bight at the haven's mouth; the sea |
| `downs.rs` | the chalk: a band of raised tiles behind the cliff 2 to 7 rings deep (a cliff of 40 m to Dover's 100 m), plain chalk behind it with hills of raised tiles 200 m across, the inland edge swinging over the farmland |
| `slip.rs` | the slipped stretch: one then two tiles of lowered chalk at the sea |
| `valleys.rs` | the bay's valley and others 10 to 15 tiles apart: a line of plain chalk through the raised band, some heading in the down |
| `haven.rs` | the valley's floor (marsh as far as the tide reaches, meadow beyond), the creek (sea) and the stream that runs into it from the rim; a farmed tile left beside the sea becomes marsh |
| `weald.rs` | the farmland behind the downs: crop, pasture, hay and woods by noise |
| `plan.rs` | the order: farmland, downs, valleys, the haven's floor, the sea, the haven's water, the salt |

Shared with the Cornish coast, in `start/`: `brow.rs` (how deep the raised band is along the coast) and `line.rs`
(a winding line and the chain of tiles under it).

**Decisions that look wrong and are right.**

- *The band of raised chalk keeps one depth for 120 to 320 m, then changes over 90 to 180 m* (`brow.rs`), and is not
  a noise. Pascal, of a cliff whose top went up and down with every tile: "it can stay at one height for longer time
  or slope up or slowly down like in the example images". A noise gave a saw.
- *The hills behind the cliff keep four tiles off the raised band.* A strip of plain chalk up to three tiles wide
  between raised ones is a dry valley to the layout, cut down to hang over the cliff; hills nearer the band made
  valleys nobody placed.
- *The haven's banks are marsh, not meadow, as far as the sea reaches.* The sea beside grass or a crop is a sea dike
  (`meet.rs`), which is right for a polder and wrong in a valley of the downs. The last rule turns whatever farmed
  tile is left beside the sea into marsh, and a test over every size and seed finds none.
- *A stream's chain is halved where it would pass over a tile* (`line.rs`). A line was sampled every quarter tile,
  and where the creek bent sharply two samples lay two tiles apart: the stream was in two pieces, one of which began
  in the middle of the map. Found by the test that every stream runs from the rim into the sea, on one map of 160.
- *The creek and the stream are split from one chain.* They were walked apart, from the mouth to the tide's end and
  from there to the rim, and the two ends did not always touch.

**Known gaps.** The haven's mouth is marsh to the sea: the Cuckmere's has a shingle bar, and sand that ends at a
river's mouth here gets a foredune. The lighthouse of the sketches is not placed (its model is not wired into the
app). A chalk start has no path: the walking path is the layout's and comes with any map.

### The Cornish coast

`Start::new(columns, rows)?.with_coast(Coast::Cornish)` (`--coast cornish`): slate cliffs with heath over them, a
headland, one to four coves each with a pocket beach and a stream, and a wooded tidal creek with a marsh at its head,
as the Helford's side creeks; small fields behind. As with chalk the start says only which tiles are what ("Slate
stands as downs as chalk does", "A short shore of sand held between two shoulders of higher ground is a pocket
beach"): the layout makes the wall, the beach between its shoulders and the creek's mud.

| file (`cornish/`) | rule |
| --- | --- |
| `stretches.rs` | where along the coast the creek, the headland and the coves lie: a stretch of about 260 m each (West Penwith's coves lie a few hundred metres to a kilometre apart, `docs/cornwall-coast-figures.md`) |
| `shore.rs` | the shore's line with its coves; the headland, a ridge three tiles wide that bends toward its tip and forks there; the sea, and sea the land closes off made land |
| `cliffs.rs` | slate in a band behind the shore, raised 1 to 7 rings deep by the same brow as chalk's, the whole headland raised; a belt of heath behind it |
| `farmland.rs` | small fields by noise: pasture, hay, meadow, a little crop, a few woods |
| `creek.rs` | the creek: 80 m wide at its mouth, 40 m at its head, winding to half the land's width; woods on its banks, marsh at its head, a stream into it from the rim; a farmed tile left beside its water becomes wood |
| `coves.rs` | a stream down each cove's valley, plain slate beside it so the valley is cut through the cliff, its banks wooded in places; sand at the cove's head where the land meets the sea |
| `plan.rs` | the order: farmland, cliffs and heath, the creek's valley, the coves' valleys, the sea, the creek's water, the coves' water and beaches, the banks' wood |

**Decisions that look wrong and are right.**

- *The coves' streams lean away from the creek as they go inland, each more than the one before.* They were
  parallel, which drew a comb of wooded stripes over the farmland; and a stream that leaned toward the creek ran
  into its bend and ended there, with its upper half a second stream that began at nothing.
- *A cove's beach is the land at the sea across the cove's head, whatever the shore's line says.* It was the tiles
  within 1.3 of the line, and on a small map the sea's tiles fell so that a cove had no sand, or the sand lay on the
  headland's flank with no shoulder. The beach has to be short and held between higher shoulders to be a pocket
  beach to the layout, so a test asks that of every beach.
- *Sea that the land closes off becomes raised slate* (`shore::close_pools`). Between the two points of the
  headland's fork a small map can leave one tile of sea that touches no other: a pond of salt water 30 m up.
- *Wood on the creek's banks, and few woods elsewhere.* The first maps had woods by noise everywhere and wooded
  banks along every stream, and nothing read as the creek. The creek's woods are what say where it is.

**Known gaps.** The streams do not join each other. No engine house stands on the cliff (its model is not wired
into the app). There are no high stacks off the headland (the islets are low), and no harbour in a cove. At low water
the bay dries far out as sand: the slate's sea bed is the sea's own, with no rock platform.

**The tests of the rock coasts** (`start/tests.rs`) run over four sizes (20x16 to 70x70) and forty seeds of each
coast, 320 maps: the same start and seed make the same map; no grass and no crop lies beside the sea; the sea is one
water and every stream runs from the rim into it; a chalk coast has a high cliff, a slip and a valley's mouth at the
sea, a marsh and farmland; a Cornish coast has a cliff, a beach at the sea with a shoulder of slate at every beach,
a wooded bank, a marsh, heath and a headland; and a layout of each is made.

## The share code

`TileMap::shared(&start, seed)` gives a short text and `TileMap::from_shared(code)` gives the map back (the CLI: `--share`, `--code`).
**What is in a code is a start map's size, coast and seed, and the tiles that differ from it** (a changed kind or mark, a tile taken away,
a tile added, also outside the start's rectangle on any side). It is not the map: a start map of 30x26 is 780 tiles and a code of it is 12
or 13 characters, because the other end can make the start from the seed. The price is that a code dies when the start rules change what a
seed makes; it is paid in the open: every code carries `START_VERSION`, `from_shared` refuses a code of another start version ("made by an
older version of the start maps") or another format version in plain words, and there is no layer that reads old codes (the project keeps
no compatibility layer). The start version is the code's coast's own ("Start maps"), so a change to one coast's rules refuses that
coast's codes and no other's. The frozen snapshots of the start tests are what makes forgetting to raise a version a failing test.

The text is Crockford base32 in lower case in groups of five with `-`; reading ignores case, spaces and dashes and takes `o` for `0` and
`i`, `l` for `1`. Under it is a bit string, written by `share/bits.rs`:

| part | bits |
| --- | --- |
| nine numbers: format version, start version, columns, rows, seed, reach north (how many rows north of the start's first a changed tile lies), reach west and reach east (columns west of its first and east of its last), count of changes | each a *nibble varint*: groups of 3 payload bits, low group first, each with a continue bit in front (so 0..7 costs 4 bits) |
| per change, sorted by position (row-major, `(row + reach north) * width + (column + reach west)` with `width = reach west + columns + reach east`): the gap to the previous position | a varint |
| per change: the tile | 5 bits kind (0 no tile; 1..23 by the frozen `KINDS` table in `tile_code.rs`) and 2 bits mark (none, raised, lowered; 3 is refused) |
| the paths (`way_code.rs`): whether the generated path is erased, how many ways, and per way its kind (by the frozen `WAY_KINDS`, footpath 0, track 1), its points beyond two, and its points in whole decimetres: the first as it is, the second as the step from it, every later one as how much its step differs from the one before | 1 bit, then varints; a point's two numbers folded (0, -1, 1, -2 as 0, 1, 2, 3) and in groups of 1 bit |
| the days since a storm: 0 when the map does not say, else one more than the days | a varint |
| the coast of the start map: its place in `Coast::ALL` (Dutch 0, chalk 1, Cornish 2; a number past the last is refused as a coast this program does not have) | a varint |
| zeros up to a multiple of 5 bits, then a CRC-16/CCITT (poly 0x1021, init 0xFFFF) over every bit before it, the zeros included | 16, then the group of five bits is done |

This is format 6 (2026-12-20): it holds the coast of the start map after the days since a storm, and the start
version in the header is that coast's own. Every code grew by 4 bits, a character at most (an unchanged 30x26 start map
of a seed under 8 is 15 characters), and every code made before is refused, as with each raise. The coast is in the code and not in
the seed because a code names the rules that make its start: a seed that also picked the coast would have changed
what every seed makes.

Format 5 (2026-12-19) has chalk and slate, kind numbers 22 and 23, at the end of `KINDS`. The layout
of the bits is as format 4's; the version was raised because a code with chalk in it read by format 4 would be
refused as "no kind of tile", and the header rule of `tile_code.rs` says a new kind is a new format. It refuses
every code made before, as each raise has. Slate came in the same round as chalk, before format 5 was ever
released, so it joined format 5 rather than raising it to 6: no code of format 5 without slate was ever given out.
If chalk is ever released on its own first, slate raises the format.

Format 4 (2026-12-18) holds the days since a storm after the paths (`storm 5` in the text; Pascal chose
"storm in share code", knowing that it refuses every code made before). Every code grew by 4 bits, a character at
most: 5 days is 8 bits.

Format 3 (2026-12-13) holds the paths, which a map shared as format 2 lost (Pascal: "fix it"). Every
code grew by 5 bits, a character at most. A drawn way is smoothed and has a point every metre, so a step is about the
step before and the difference is most often nothing: written in groups of one bit, 0 costs 2 bits. Measured on 596 m
of drawn ways on a 30x26 start: a character a metre (groups of two bits gave 1.25, the code's usual three 1.64), so a
100 m path adds about 100 characters. Every point is kept: a map comes back exactly, joined ways and all; a way into
open water is refused as `with_way` refuses it, and ways from a code are not joined again. Fewer characters would need
fewer points in the map itself (a way kept as fewer points that are smoothed when drawn), which is not built.

Format 2 (2026-12-09). Format 1 had one number, how far east a changed tile lay, because a map was always in its corner; a map now
keeps its place and grows north and west too, so there are three. A code of format 1 is refused as "an older version of the share format".

Measured: the unchanged start map is 12 characters for a seed under 8 and 13 for one under 64 (it was 12 for both in format 1; the two
new numbers are 8 bits). The figures that follow were measured in format 1 and are a character more at most now. Over
20 seeds at 30x26 one changed tile costs 3.6 characters on top of that, ten scattered ones 3.3 each, a hundred 2.4 each. Three tiles edited
by hand in the text of the 30x26 seed 11 start gave a code of 27 characters with the dashes.

Why a CRC and not a hash: a CRC-16 detects every burst of 16 bits or fewer, and one changed character is a burst of five, so every
single-character mistake is refused, which a test proves for three codes rather than hoping for it with a hash. The mistyped letters
`o`, `i`, `l` are read as digits so they never cost the person a refusal.

**Decisions that look wrong and are right** (they are also in that section below): the kind numbers have their own table, not the order of
`TileKind::ALL`, because a new kind put in the middle of `ALL` would silently change what every code means; the checksum covers the
padding, so a code cannot be extended with zeros; a tile is 7 bits (5 of kind, 2 of mark) and not fewer, because the five bits leave room for a number
that is no kind, which is refused by name instead of read as something else.

## Adding a kind

One new file and the lines the compiler forces:

1. `src/kinds/<kind>.rs` with `pub(super) const RULES: KindRules` (name, code, walk cost, fill, role,
   and a pattern, trees, pools or creeks if it has them). The role carries the height data and
   how the kind is arranged: a land kind its `level`, `roughness`, `wavelength`, `rise` (how high a raised
   tile of it stands above its flat, in metres, above 0: the amplitude of its hill) and `clump` (keep
   `level - roughness` above 0.05, a test checks, and keep the level off 0.25 + 0.5 k by more than
   its roughness or the flat kind shows contour lines), open water its `Bed` and `clump`, a pond its
   `Basin` and `clump`, a water line its `Channel` (the cross-section and the `speed` of the middle in m/s: the flow needs a number for every water line, and a new one should be in the same range as the three it resembles), a raised line its `Ridge`, a planted line its `Row`
   (with the `height` of its trees). A kind with trees gives their height range in its tree rules
   (wood 10-18 m, carr 8-12, orchard 3-4.5, heath 6-9, bog 3-5). A kind with pools gives a `middle`
   (metres of depth into its patch where they have their full chance) or `None` to have them anywhere.
   Whether a kind can be raised or lowered is not a field: water cannot (`Role::water`), the rest can.
2. `src/kinds/mod.rs`: `mod <kind>;` and the variant in `TileKind` and in `TileKind::ALL` (and the
   list of names and the count of roles in its tests).
3. `src/kinds/dispatch.rs`: its arm in the one exhaustive `match`.
4. For a ground, `src/meet.rs`: nothing is forced if its class already says what stands beside every
   other class; add an override to `overridden` for a pair that is an exception. A new class needs a
   row in the exhaustive match in `by_class` (no wildcard), and a new border variant forces its name
   and `needs_gate` in `meet.rs` (and `embankment`, if it is a raised bank) and its drawing in
   `border_drawing` in `svg/border.rs`, and, if something stands on it, its height in
   `Border::standing_height`.
5. A kind of an existing family needs nothing more: the layout asks the family. A *new line family*
   is a variant of `LineFamily` with its answers in `definition.rs` (`is_water`, `is_walkable`, `row`),
   and the compiler then stops at the three places that have to say what it does: `height/mod.rs`
   (its effect on height, if any), and wherever a match over the family is exhaustive. What it
   *draws* is a function in `svg/layers.rs` that returns its shapes as a group (see "Pieces of the drawing") with a
   colour in `svg/palette.rs` and a line in `svg/assemble.rs`, and what it *scatters* is a file in `layout/scatter/` (the willows' row is
   `row.rs`). Also: the CLI's help text (`crates/cli/src/tiles.rs`) lists the kinds by hand, and the
   text-form table above.

A kind's code must not clash with another's (a test checks that names and codes are unique, two
lower-case letters, and found again). The compiler forces only the exhaustive matches; the tests that
count the roles and list the names, and the SVG test that lists every kind, are the other places a
new kind shows. Adding the willows (the first line family added after the model was made) touched
the rules file, `kinds/mod.rs`, `kinds/dispatch.rs`, `kinds/definition.rs` (the family and its
questions), `height/mod.rs` (forced), `path/terrain.rs` (forced), `scatter/trees.rs` (forced, and
`TreeClass::Row`), a new `scatter/row.rs`, `svg/layers.rs`, `svg/palette.rs`, `svg/assemble.rs`, and the CLI
help; the surprise was that three places matched on `Raised` where they meant "the path may walk
here" (cost, clearance, and the doc of the gate rule), now asked of the family.

## Decisions that look wrong and are right

- **Surveyed heights: a number on a tile is read, not computed** (`height` lines, `TileMap::heights`,
  `layout/lifts.rs`; `atrium-cli tiles heights`; 2026-12-20, Pascal: "as large and as true as possible" for Texel).
  `art/map/tiles/texel.map` (150 m a tile) and `texel-75m.map` carry the island's real ground height per tile from
  AHN4's 5 m ground model (CC0), written by `atrium-cli tiles heights --ahn <folder of M5_<SHEET>.TIF> --map <file>
  [--tile-metres 150]`. The sheets stay out of the repository (65 MB; the page and the 14 sheet names are in
  `docs/texel-real-heights-plan.md`); only the numbers are in the map file. What was decided, and what each cost:
  1. **The map is fitted to the Dutch grid (RD) by a check, not by hand** (`cli/src/tiles/heights.rs`, `fit`). The map was
     read off a picture and has no coordinates, so the shift is found by the agreement of the data's land mask with the
     map's tiles, coarse over the whole data (100 m steps), then fine (15 m); the tile length is the command's
     `--tile-metres`, and 135 to 165 m were tried: 150 is the best. The agreement as the command counts it (`judge`) is
     the share of land tiles *the sheets reach* that have data (99.3 % for `texel.map`, 99.1 % for the 75 m map) and the
     share of sea tiles *without data, or with data beside a land tile* (97.9 % and 95.8 %); it **stops below 90 % on
     either** and writes nothing. Both amendments came from a first count that stopped at 94.7 % land and 86.8 % sea
     (the plan's plain count, with the 13 sheets the plan names): of the 405 land tiles without data 358 lay north of their
     top edge (y = 575 000: Eierland and De Cocksdorp), which sheet `04DZ2` (x 115 000 to 120 000, y 575 000 to 581 250) now
     covers, so the maps are made from 14 sheets; and of the 183 sea tiles with data 155 touch land, 20 are two
     tiles off, 8 three: the picture put the coast up to a tile from the true one, which is no fault of the fit.
     Not "tightened" to a number: the plain count is still printed on the `# fit` line. Two tiles off or more, 28 sea
     tiles, are the tidal flats measured at low tide and the picture's coast.
  2. **A tile's height is the mean of the data's pixels inside its hexagon** (the layout's own hexagons, `Place::at`), and a
     tile with under half of its ground in the data has none, so it keeps the generator's (a number on 7 884 of
     8 005 land tiles: 64 lie where AHN has no sheet, x 110 000 to 115 000 north of y = 575 000, and 57 have no data). Averaging loses peaks: the dunes' 24.7 m peak is
     21.5 m a tile at 75 m and the 150 m map's highest tile is 16.5 m; the Hoge Berg (15.6 m at its top) is 14.5 m. A known gap.
  3. **The datum**: `Heights` are metres above the water, 0 everywhere, and all inland water stands at one level, so NAP 0
     is the water and a tile's mean is cut at 0 (**land below the sea is not drawn**: the polders' 0 to -1.9 m are a flat
     0 to 0.4 m). Of `texel.map`'s crop tiles 82 % are under 0.5 m, 406 of them cut; the rest are the higher fields
     of the island's east, up to 4.3 m. The datum is not moved: the lowest land would need the sea to stand higher than the
     lakes and ditches, which a single water level cannot give.
  4. **How a number enters the hills**: a tile with a number is a hill of that many metres (`lifts::raised`), in place of its
     kind's `Land::rise` times the seeded factor, raised with no `+`; a `+` on it changes nothing, a number of 0 is no hill
     (on a raised tile too: the survey says it is level), and a raised tile of a kind that stands as downs keeps the
     downs' rule. The kernel is a hill one tile wide (`R = SPACING`, 29.44 m): the map is drawn in proportion and not at
     real size (a tile of 150 m stands as 29.44 m, "lengths 1 to 5.1"), so the island is drawn about five times
     narrower than it is and its hills are **about five times steeper than the real ones** (the Hoge Berg's 14.5 m
     stands over three tiles, about 90 m, where it is 450 m). A map at real scale, tiles of 29.44 m, would carry the
     same numbers true. Neighbouring numbered tiles are one ridge by the rule of the hills (their weighted mean, no
     crease), so a stretch of dunes is a ridge and not a row of bumps.
  5. **The share code (format 6) holds the kinds only**: a map with heights is not shareable by code until the format
     says so (`TileMap::shared` leaves them out without a word, `from_shared` gives none).
  6. **Cost per change**: a number is read, not computed. An edit of a kind changes no height line (`with_tiles` keeps a
     number on every tile that is still there, whatever it is painted: on water it is kept and not used, because water
     stands at 0 (`lifts::raised`), and it applies again when the tile is ground; only a tile taken away loses its
     number), and a tile with no number costs what it did. The map has more hills than a hand-marked one (7 884 instead of about a thousand);
     a point still asks seven tiles. Not measured on its own.
  The check over the real sheets is `the_texel_map_agrees_with_the_real_sheets` in `cli/src/tiles/heights.rs`, which runs
  when `ATRIUM_AHN_FOLDER` names the folder of the sheets and is skipped otherwise.
- **The Wadden islands: the kind map is made from TOP10NL's land use and LGN's classes by a command, and the heights fit it by its header**
  (`atrium-cli tiles landuse`, `cli/src/tiles/landuse.rs` and `vector.rs`; `art/map/tiles/{vlieland,terschelling,ameland,
  schiermonnikoog}.map`, 150 m a tile; 2026-12-21, Pascal: "can we also do vlieland and terschelling and ameland and
  schiermonnikoog"; the plan and the sources are in `docs/wadden-islands-plan.md`). `texel.map` was read off a picture by a
  script that is lost (made again the same day by this command: decision 7); these are made by a command that stays, from the Kadaster's TOP10NL (CC-BY 4.0, PDOK's OGC API: the
  polygons of `terrein_vlak` and `waterdeel_vlak` in RD, fetched with `--fetch` into a scratch folder) and Wageningen's LGN
  (CC BY 4.0, `--lgn LGN2025.tif`, decision 6), then given heights by `tiles heights` from AHN4. What was decided, and what each
  cost to learn:
  1. **A tile is the kind with the largest share of its cells, counted by kind and not by data class.** The polygons are
     painted on a raster of 10 m cells (water over ground, even-odd, `vector.rs`), each cell goes to the layout's own
     hexagon (`Place::at`), and the class table (`landuse.rs`, `Class`) maps `duin` and `zand` both to sand, `heide` to heath,
     `bos`, `populieren` and `griend` to wood, `grasland`, `dodenakker`, `braakliggend` and `bebouwd gebied` to pasture,
     `akkerland` to crop, the orchards and nurseries to orchard, `zee`, `droogvallend` and no polygon at all to sea, `meer, plas`
     and `waterloop` to lake. Beach and dune are one count, so a thin island with sea on both sides is not cut by a
     sea share that beats each of its parts. `overig`, railway, jetties and rock revetments say nothing about the ground and are
     not counted; a tile of only those is pasture (a village street).
  2. **The sea is what no polygon covers, and it is cleaned to one water.** Of the land only the largest piece stays; a piece of
     100 tiles or more besides it (another island, the mainland) is not written at all, a smaller one (a sandbank) is sea;
     sea that no edge of the data reaches is a lake; tiles farther than 5 from land are not written. The first
     Ameland box lay on the mainland (islands' positions guessed from longitude were several km off), and the first Vlieland box
     ended where the land went on (the Vliehors's sand runs to RD y = 579 865, 1.1 km past its edge): the test over the committed maps
     (`each_island_is_one_land_in_one_sea_with_no_hole...`) finds a land tile with a missing neighbour, and the command prints
     `# land lies in RD ...` and the pieces it left out with where they are, so a wrong box shows in text.
  3. **The map carries its frame, and `tiles heights` reads it** (the second line, `# Row 0 column 0 is at RD <east>,<north>`; `--at`
     says it by hand). The shift search that fitted Texel settled 1.3 km off on Schiermonnikoog, a long thin island whose land
     agrees with the data along its whole length at many shifts: land 95 % and sea 80 %, and no heights written. With
     the frame given the agreement is 99.5 % of the land, and the search is kept only for a map read off a picture.
  4. **A sea tile whose data lies under high water is a drying flat, and agrees** (`FLATS_UNDER_NAP`, 1 m, in `heights.rs`
     `judge`). AHN measured the Wadden flats at low tide and TOP10NL calls them sea (`droogvallend`), and the model's sea is at
     high water: Ameland's sea agreed 88.9 % and Schiermonnikoog's 81.7 %, under the 90 % stop, with 211 and 305 sea tiles with
     data far from land. 131 and 263 of those are flats (mean under 1 m NAP); the 80 and 42 left are the sandbanks and the
     neighbouring islands' ends. The rule can only raise a count, so Texel's numbers (counted before it, 99.3 % and 97.9 %) are
     not lower; they were not counted again, the sheets being gone. The flats stay sea, and their heights are not used.
  5. **Known gaps.** No dikes, ditches, canals, roads or villages (a line of 2 to 8 m is never the largest share of a tile of 150 m,
     and there is no village kind: a village is pasture, though LGN has the buildings and roads); `waterloop` polygons wide enough to win a tile are lakes, not canals; the
     tidal flats are sea; the heights of the dunes are the tile's mean (Vlieland's highest is 37.1 m, Terschelling's 25.4 m,
     Ameland's 17.8 m, Schiermonnikoog's 11.7 m) and land below the sea is cut at 0, as for Texel; the sandbanks and the
     neighbouring islands' ends are not drawn; the map is in proportion, so hills are about five times too steep.
  6. **LGN tells the dunes and the salt marsh apart, and only that** (`landuse.rs`, `refined`; Pascal 2026-12-21: "the sand and green
     part is a bit different" from Google's map, and TOP10NL has no salt marsh and only one `duin` class). The national grid of land use
     (`lgn.rs` reads `LGN2025.tif`, 56 000 x 65 000 pixels of 5 m, 375 MB LZW-packed: only the 512-pixel tiles a lookup reaches
     are unpacked, about 150 of 13 970 for an island). TOP10NL still draws the land, the sea and the lakes, the wood, heath and crop;
     LGN is asked only for the cells TOP10NL calls grass or sand: class 30 (kwelder) is marsh whatever TOP10NL says; of what
     TOP10NL calls dune or sand, 31 and 35 (open sand) stay sand, 32 and the grasses (low dune vegetation) are pasture, 33, 34 and
     36 to 38 (dune scrub, dune heath, heath) are heath, and the woods are wood. A cell is looked up at its centre, so a
     10 m cell is the pixel its middle falls in. On Vlieland this moves 188 000 of 8.8 million cells: sand 1 543 tiles to
     1 042, pasture 157 to 486, marsh 0 to 152. The table is one function and is where a different look is chosen (dune grass as
     meadow, scrub as wood). The file is not in the repository (a download link by e-mail from lgn.nl, CC BY 4.0, attribution in
     the map's first line); the real-grid check is `the_national_grid_unpacks_to_classes_of_the_legend` (`ATRIUM_LGN_FILE`).
     What it cost to learn: the LZW code width rises one code later in the unpacking than in the packing (the unpacking is
     one table entry behind), and a test that packs with the same rule proves nothing about a file written by another encoder,
     so the unpacking was checked on the national file itself before anything was built on it. The licence text of the download
     (`licentie.txt`, CC BY 4.0) is the one that counts: lgn.nl's page says CC-BY-SA, and the 4TU record CC BY.
  7. **Texel again, and three islands without heights** (same day, Pascal: "you can do those as well"). `texel.map` and `texel-75m.map`
     are replaced by the command's (the old ones are in git, `79f32897`, and had 213 dike and 98 canal tiles, 132 damp and the raised
     marks, none of which the data gives: the layout draws the sea dike where grass meets the sea, and a canal under a tile wide is not
     a polygon); its sand is 313 tiles and not 1 443 because LGN calls Texel's dunes low dune vegetation, as Google's map shows them green.
     `griend.map`, `rottumeroog.map` and `rottumerplaat.map` (75 m a tile, 122, 237 and 1 019 tiles) have no height lines: the AHN store has
     no sheet of them (403 for AHN3 to 6), and a map without heights is moved
     to its corner and takes the generator's. The Rottums are two islands because one map keeps one land: a piece of under 100 tiles besides
     the island (the Zuiderduintjes, 86 at 75 m) is sea, and one of 100 or more is not written.
- **An inland box from the same two commands: the Posbank, twice** (2026-12-26). Both are centred on the point Pascal named
  (52.02661 N, 6.01712 E, RD 198231,448883): `art/map/tiles/posbank.map`, 5 by 5 km at 150 m a tile, heights in proportion, box
  `195700,446400,200700,451400`, and `posbank-heath.map`, the 2 by 2 km in its middle at real size (29.44 m a tile), box
  `197200,447900,199200,449900`. The maps' comment lines have the box and the options; the AHN sheets are 33DZ2, 33GZ1, 40BN2 and
  40EN1, and 40BN2 alone for the heath. A first box lay 1.5 km further north and was mostly the woods above the place he meant:
  **ask for the point before the box.** What an inland box needed, and what was decided:
  1. **Where the data has no sea, ground no polygon covers is not counted.** TOP10NL cuts roads and houses out of `terrein_vlak`, and
     for an island what is not covered is the sea: the first inland run made the streets of Velp sea. The sign is the data's own
     (`zee` or `droogvallend` in `waterdeel_vlak`; every island's box has them), not an option. A map with no sea is kept whole, since
     land across a river is not another island.
  2. **The base is the lowest tile, down to a whole metre** (8 m above NAP for the 5 km, the river's meadows; 33 for the heath;
     `tiles heights --base` says another), because the water stands at 0. A map with a sea keeps NAP 0. The base is written in the map's
     third line.
  3. **The heights of the 150 m map are divided by what the lengths are divided by** (`--in-proportion`, 5.10), so a slope is the
     world's: the steepest between two tiles is 9.0 degrees, and 39.0 with the real metres. What it costs: trees keep their
     real size, so the whole relief, 19 m, is as high as one tree and the hills hardly show. Only a map at real size has both right
     (the heath's steepest is 25.1 degrees, its relief 74 m). Without the option the metres are the real ones, as the islands have
     them; in proportion Texel's steepest slope would be 4.8 degrees and not 23.1, and its highest tile 3.3 m and not 17.0.
  4. **With no sea any data gives a tile its height** (`heights::least_share`). Beside a sea a tile with under half of its ground in the
     data has no number, since that may be a strip of beach; inland it kept the generator's metre or so among neighbours of 28 to 50 m,
     and four such tiles were deep round pits in the heath.
  5. **With no sea a lake must outweigh what is not counted** (`landuse::kinds`): two tiles of Rheden's yards with a cell or a few of
     water in them were lakes. Texel's maps have the same fault (3 tiles, 37 at 75 m) and keep it: there the rule also made land in the sea.
  6. **Known gaps.** All wood is one kind (TOP10NL tells needle, leaf and mixed wood apart: 116, 124 and 1 068 ha in the 5 km), drift
     sand is drawn as dune sand, roads, paths and car parks are not drawn, a village is pasture, and the river is a chain of lakes,
     since it is narrower than a tile. All water stands at 0, so a pond on high ground lies in a pit (one in the heath, two tiles,
     6 to 12 m under its banks). At the map's edge the ground falls off between the outer hexagons, as nothing holds it up from
     outside: on land 70 m high the edge is a saw. A hedge between wood and pasture (`meet.rs`) is in the map app only the
     drawing's flat dark stripe, which reads as a dark rim round every pasture in a wood.
  The check over the real sheets is `the_wadden_island_maps_agree_with_the_real_sheets`, which runs when `ATRIUM_AHN_WADDEN` names a
  folder with a folder of sheets for each island and is skipped otherwise. The tiles are 3 739 (Vlieland), 6 616 (Terschelling),
  4 685 (Ameland) and 3 792 (Schiermonnikoog), all under Texel's 9 557.
- **A heath's heather is laid by the generator, not by its pattern or a consumer's noise** (`layout/scatter/heather.rs`,
  `Drift`, `Pieces::drifts`, 2026-12-15, Pascal: "place the drifts like the reeds"). A heath was a fill with a regular
  grid of mauve dots, and the map app grew its heather where a noise of its own said. The two did not agree, and the
  dots showed through between the bushes. Now a drift may stand in each cell of a world-fixed grid of 8 m (four in
  five do): an ellipse 6 to 16 m long and 3 to 7 m wide, its long way within 26 degrees of east to west, and up
  to two smaller lobes, 40 to 75 % of it, their middles out on its edge, each turned up to 40 degrees from it.
  One ellipse a drift read as regular stripes; with the lobes the outlines are irregular (Pascal: "keep the
  lobes"). Each lobe is kept where its middle, its edge at eight places and four places halfway out are on
  the heath and off the water, else tried at 0.7 and 0.45 of its size. Neighbours overlap into the patches of
  Pascal's `docs/sketches/open-heide-tile.png`. All by eye. The drawing paints each drift as a soft mauve patch: the whole
  drift and its inner 70 %, each a see-through `#b79ac0`, the old dots' colour. All the drifts' outlines are one
  shape and their inner parts a second, each outline 16 points in relative data: one shape a drift in absolute data
  made the start map's drawing 28 % longer, this 16 % (699 kB of 5.06 MB; it has much heath). A heath has no pattern now. A piece
  carries every drift that reaches its square, in its fingerprint. On the bench's three-hex heath they cover
  about half of it; Pascal's photographs show more. Not yet: drifts by the slope or the soil.

- **Heather and marram are one list of drifts, each saying its ground** (`layout/scatter/drifts.rs`, `marram.rs`,
  `Drift::ground`, 2026-12-15). Marram is laid exactly as heather is, with its own numbers (`Planting`): a cell of
  6 m, three in four with a drift, an ellipse 4 to 10 m long and 2.4 to 6 m wide, turned any way (dunes have no
  east to west grain the way the heath's drifts follow the wind). It grows on sand at least 2 m over high water,
  halfway up the dune's foot (`height/foredune.rs`), so the beach below stays bare; by eye from the "Zeeduin" of
  `docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png`. A drift is the plant of its ground, so a consumer
  asks `ground()` and not a second list; heather's salts are its old ones, so its drifts did not move (checked:
  with marram left out every drawing print was what it was). The drawing paints marram as a pale green
  `#b4b886` patch the way it paints heather mauve (`palette::DRIFT_FILLS`): a darker green read as a stain.
  It costs 9 % of the start map's drawing (478 kB). Asking the height of the ground is slow, so the grid's
  columns are laid on all cores, in order: marram took 274 ms of the 70 by 70 start map's 1.4 s layout on one
  core, 28 ms now (heather 16 ms, now 3), what is made the same.

- **A crop's fields and their tramlines** (`layout/fields.rs`, `Grounds::tramline`, 2026-12-15, Pascal: a
  drawing of a field's tracks, "make it as natural as possible", and Fendt's pages on guidance and U-turns). A
  region of crop is one ground however many fields it holds: a ditch or a path is drawn over it and does not cut
  it. So the fields are found apart: the region on a 2 m grid, less every cell within 1 m past the half width of
  water or a path, and what hangs together is a field (one under 2000 m² gets no tramlines). A field has tramlines only if a farm
  track (`WayKind::Track`, not a footpath, so not the generated path) passes within 6 m past its half width and
  bank (Pascal: "a field in the middle of nowhere is not reachable by a tractor"; draw a track and they appear).
  The way in is a tramline too: from the point of the track nearest the field's middle, square off the track,
  across the margin to the headland, which it turns onto in a curve. In each, a tramline
  runs round the headland, half a 24 m boom in from the crop (the field less its 3 m margin), following the edge;
  the distance to the edge is averaged over 8 m first, so a tractor rounds the corners of the map's hex edge
  instead of driving into each. Inside it, straight passes a boom apart run along the field's long way (the main
  axis of its cells' spread), the first a boom in from a long side's headland, and neighbours are joined at
  alternating ends in a half circle a boom across whose top is on the headland, so the passes are one line back
  and forth; a pass meets the headland in a curve 8 m wide. A field whose inside reaches no more than half a boom past its
  headland has no passes (sprayed from the headland alone), and a pass gives way to the headland where it comes
  within 3 m of it (a side slanting to the passes): two tramlines that near run their four wheel tracks together
  into one bare strip, which Pascal took for a footpath. A piece's grounds say, for each sample of crop, how far
  the nearest tramline's middle is, signed and up to 4 m either way, in a byte (in the fingerprint): signed so
  that a consumer interpolating between samples a metre apart does not round off the crease at the middle,
  which took one wheel track of each pair with it. The fields are found when first
  asked for, before the pieces are written: 1 ms at 70 by 70. Boom and headland from WUR and Horsch's tramline
  guide; the turn, the smoothing and the smallest field by eye. Known gaps: the drawing's crop stripes keep one
  angle (Pascal: fine as is); a field's end is told by how square its edge is to the passes, so a field with no
  clear ends has its passes stop at the headland without turning.
- **Some fields are harvested, their straw in round bales** (`Fields::harvested`, `Fields::bales`,
  `LandmarkKind::RoundBale`, 2026-12-15, Pascal: "harvested field, same tracks but crops cut off", "some fields by
  seed"). One field in three a track reaches is harvested (`Grounds::harvested`), picked by the seed and where the
  field's middle lies on a 10 m grid, not by its number, so drawing a way elsewhere does not harvest another
  field. A field no track reaches is never harvested: it is not worked. On a harvested one, round bales lie along
  windrows 9 m apart down its long way, one every 55 m or so from a place the seed picks: about 20 a hectare,
  1.5 to a hex (Dutch wheat, 9 to 10 t of grain and some 5 t of straw a hectare, bales of 250 kg; Pascal thought
  12 too few). None within 2.5 m of a tramline's middle or of the margin. A bale is a landmark with a turn
  (`Landmark::turn`, the way of its axis): square to the passes, as a baler drops it, give or take 10°.

- **Marram is thickest on the foredune; grey dune grass is a third drift behind it** (`marram.rs`, `dune_grass.rs`,
  `Plant`, `Surface::distance_to_the_sea`, 2026-12-15, Pascal: "thickest on the foredune, thinning to grass
  behind it"). Marram thrives where the wind brings it fresh sand, and dies back where the sand lies still and
  short grasses and moss close over it (the grey dune). So a drift says its plant, not its ground (`Drift::plant`):
  sand grows two. Every marram drift is kept out to 70 m from the sea, about where the foredune's lee ends, then
  fewer, to one in eight from 160 m on (`lay`'s `keeps`, a share of the cells kept, from the distance of the
  drift's middle to the sea, measured as the foredune measures it). Dune grass drifts are larger, 10 to 24 m, in
  nine cells of ten of 10 m, none nearer the sea than 40 m (the crest) and all from 120 m on. Sand that no sea
  borders is all far from it: inland drift sand has few marram drifts and much grass. All by eye. The drawing
  paints dune grass a greyer patch, `#aab093`. Laying it costs 9 ms of the 70 by 70 layout; the start map's
  drawing is 0.2 % shorter (fewer marram drifts, one more shape).

- **Two drawn ways that meet end to end are one way** (`TileMap::with_way`, `Way::joined`, Pascal 2026-12-13): where an
  end of a new way is within 0.15 m of an end of a drawn way of its kind (an end snapped to another is that end to the
  decimetre), the two are joined and the line is smoothed again within 9 m of the joint (`smoothing::smoothed_around`,
  three bell curves' widths; beyond, every point is where it was), so a path drawn from the left and one from the right
  bend smoothly through where they met; a way between two ends joins both. Kept apart, each was smooth on its own and
  they met in a corner. A way that ends on another's side is a junction and stays its own, and a footpath does not join
  a track. Should the smoothed joint go into water, the way is added as drawn, not joined.
- **The walking path is smoothed, except where it walks on a dike** (`smoothing.rs`, Pascal 2026-12-13: he pointed at its
  kinks). The line through the hexes' centres and doors turns by up to 60 degrees within a few metres where it changes hex;
  it is averaged over a bell curve 3 m wide along it, as a drawn path is (`smoothed_line`, which the app calls for a drag:
  one rule for both). It is held where it must not move: at every bridge and gate, which stay where they were found, and
  along every dike hex from door to door. Smoothed there too it came up to 1.09 m off the dike's own line (ten seeds of a
  row of dikes), which has the same turns and is not smoothed; held, it is the dike's line exactly. The drawings are
  2.5 to 3.2 kB longer for it: the smoothed line is written with a point a metre.

- **A raised chalk tile is no hill: it is as high as its ring, and the land beside chalk is not lifted.** A hill's
  seeded factor and a border at the mean of the two levels are right for a dune or a rise, and wrong for a down of
  100 m: the factor made a headland's top 25 m higher or lower by the seed, and a border at the mean of 16 m and
  0.5 m stood a pasture's ditches 8 m up the side of the down. So a down's height is its ring (`lifts::downs`, 12 m
  a ring), the border of chalk with other land is at the other land's level, and the chalk comes down on its own
  ground under a scarp (`height/downs.rs`), which for a down of 100 m reaches some 250 m: further than any other
  part of the surface (`prints::REACH`, 192 m). Raising `REACH` for every map would have cost every map; the
  scarps have indexes of their own in 64 m buckets and are noted over their whole reach (`downs::Scarps`). The
  scarp holds at inland water too: made a hill's way (fading over 12 m) a plain down stood 16 m over a pond 2 m
  from its edge, walls of 80 degrees the step test found as soon as chalk was on its random maps. The cliff is a cap
  on the down and not a pull of the sea's border, as `water::distance` must stay a function of the point and the
  hill's keep must not fade the down at its sea shore (it is asked without the sea): the sea's border of a cliff
  ground draws nothing (`meet::overridden`, `Border::Fade` with no pull) and the shore is exactly 0. The face is
  75 degrees and not sheer because the height is a field sampled every metre (the app's mesh, the relief, the
  chunk's picture at a pixel a metre): at 3.7 m a metre a 100 m face is 27 samples across and drawn, a 16 m bluff
  is 4; at 85 degrees the bluff would be one sample and a step.
- **A cliff's figures belong to its kind, and one profile reads them all.** Chalk's foot, face and brow were
  constants in `height/cliff.rs`; slate needed a wall and a slope over it, so the figures moved into
  `kinds::Cliff` and the profile became the lower of the face's line and the slope's line (convex: each part no
  steeper than the one under it). Chalk's `slope_over_wall` is `None` and its profile is its old one, to the bit:
  its maps' drawings, models and the bench's chalk pictures were compared before and after. `face_slope` is
  `STEEPEST_FACE` for both, the 75 degrees the 1 m sampling allows (above).
- **A slope over a wall is rounded at a crest; two faces meeting are not.** The profile is a function of the
  distance to the nearest shore, so where two shores are near, the two profiles meet in an edge: on a slate ridge
  86 m wide, two slopes of 45 degrees met in a knife edge 0.4 m below where the down would be. The crest is
  rounded by the brow (`cliff::crest`): the smooth minimum of the profiles from every two shores that lie across
  the point from each other. The shores are told apart by the way they lie from the point, in sixteen ways, each
  shore counting a little farther in a way the more it lies off it (`Ways`, `OFF_THE_WAY`), so a shore moves from
  one way to the next with no jump. Two cheaper ways failed the step test: rounding from the nearest shore stepped
  1.5 m where the nearest changed between two shores at different angles, and pairing each shore's nearest point
  along it stepped 1.9 m where such a point vanished at a hex's corner. Chalk is left out: the Needles' ridge is a
  knife edge of bare rock, and rounding it changed chalk's maps.
- **Two kinds of downs meeting are blended over 30 m, and each measures its scarp and its cliff from the other's
  borders too.** Each kind comes down under its own scarp and is cut by its own cliff, so where chalk met slate the
  two heights stood apart on their border: 1.5 m in a tenth of a metre beside a pasture, a wall's height by the sea.
  Blending the two near their border (`land::DOWNS_BLENDED`, half of each on it) is only continuous if both stand at
  the same height where the border meets other land and the sea, so the scarp counts the borders of any kind of
  downs with other land (`downs::scarped`) and the cliff the sea shore of any kind with a cliff (`cliff::capped`).
  With one kind of downs on a map that is its own borders and shore, which is why chalk's maps did not change.
- **How far a shore lies back in a bay is a share of water in a disc, not the curvature of the shore.** The shore of
  hexes zigzags at every side, so its curvature says nothing until it is smoothed over a few tiles, and then a bay's
  head and a straight stretch beside a point read alike; the share of water within 60 m reads a bay as a bay
  whatever its outline. Two things it cost to learn: a disc of 90 or 120 m read the straight shore of a narrow sea
  (the class tests' plateau, a strip one tile wide) as a bay, so the disc is local; and a disc that left out what
  lay beyond the map read the head of a bay two rows from the rim as straight, its land half off the map, so beyond
  the rim the ground goes on as it is at the rim. Rays sent out over the water were tried and read a point's tip as
  straight, since the bay beside it stops them.
- **A foot that varies along the shore is a smallest of the distance less the width, not the width at the nearest
  shore point.** The face's place from the nearest point's own width steps wherever the nearest point jumps (inside
  every bend), by as much as the two widths differ; the least over the shore of distance less width is continuous,
  and on a shore whose foot is the kind's own everywhere it is the old profile to the bit, which `face_distance`
  answers `None` for, so a straight coast is untouched.
- **A cliff's ground is lifted to its neighbour's at the cliff's end, and the neighbour is left alone.** The cliff's
  foot and the neighbour's shore are two profiles from two shores that meet at a point; one of them must give. The
  neighbour's height is its own kind's rules (a dune's profile, a heath's wander), shared with every map without
  chalk, so the chalk gives, and only upward and only within 10 m of the border: a lowering would cut into the down
  away from the sea, where the scarp already meets the other land at its level.
- **A dry valley is what the person paints, and the down runs on over it.** A drawn line or a lowered tile would
  each be a second way to say what the tiles already say: plain between raised is a valley wherever it is, and it
  stays one as the map grows round it. In round 2 a valley was an edge of the down: each tile beside it stood one ring
  (12 m), every stretch between two valleys rose to its middle and fell again, and a coast painted with a valley every
  four tiles was seven equal humps, which the owner rejected as a saw. Counted through, the down stands at its own
  height to the valley's shoulder, and the valley is a cut of its own, so its depth and width follow from what is
  painted on each side of it.
- **A valley needs raised tiles on opposite sides, not merely on two sides.** Round 2 took two raised neighbours two
  directions apart; every plain tile along the straight edge of a down has those, and once a valley was cut into the
  down it cut the 100 m headland of `chalk-cliff-tiles` to 62 m from its plain margin.
- **A valley's cut is the least of each stretch's own, not the one of the nearest stretch.** A valley's middle line
  zigzags from tile to tile; the nearest stretch changes from one side of a bend to the other with a floor that is not
  the same, and the ground stepped there by 1.5 m. The least of continuous cuts has no step.
- **Both sides of a valley are steep, and none takes French's gentle side of 7 to 11 degrees.** That is of the
  asymmetric valleys inland whose one side faces the sun; a side of 7 degrees under a down three rings high runs
  300 m and took every stretch of brow between two valleys painted 120 m apart down with it. The Seven Sisters'
  dips are alike on both sides in the photographs (by eye).
- **A share code numbers the kinds by its own table, and the checksum covers the padding.** `share/tile_code.rs` has a frozen list of the
  23 kinds that can be changed; the number is the place in that list, not in `TileKind::ALL`, so that adding a kind to the vocabulary
  (put it at the end of the list) never changes what an old code says. A test freezes the numbers. The CRC is computed over the
  zero bits that pad to a whole character as well, otherwise a code could be lengthened by zeros and still read. A tile costs 7 bits,
  more than the information needs, and ten scattered changes cost 3.3 characters each, not 3: a six-bit tile or Rice coded gaps would not
  clearly win and would make "no kind of tile" unreachable.
- **The start maps' places are not laid in the order of their drawing.** The polder is drawn before `placer.rest`, so an orchard can stay
  off the ditch lines and a wiel can ask whether a tile is grass; the ditches are drawn last, as before, and give way to what the
  places claimed. Taking the orchard first (as a flower or a triangle on a ditch line) failed at 20x16 seeds 6, 7, 12 and 33: it
  killed the only ditch of the map. That is why the triangle is off the ditch lines and of radius 0.6.
- **`path::ends::choose` floods from the farthest rim pair inwards.** It used to flood for every pair of rim hexes and take the best;
  it now groups pairs by distance and floods lazily from the largest, which gives the same pair (a test compares it with the old
  exhaustive search on small maps, odd maps and `every_kind` seeds 1 to 12) and was 98% of the time of `Layout::new`. If that test
  fails, the lazy order is wrong, not the test.
- **The drawing uses every core, and is the same on any machine.** Sampling the height on the 1 m grid, shading its cells and
  the ticks of the height lines are done by `src/parallel.rs` (`std::thread::scope`, no dependency): jobs in a fixed order, results
  in the order of the jobs, and each job reads its own point or line and nothing a neighbour made. A cell the rim cuts tries the
  hexes beside it, not every hex of the map (that alone was 137 ms). Measured on 2026-12-09, release, 10 performance cores: the
  drawing of 320 / 780 / 1584 tiles went from 415 / 1061 / 2331 ms to 120 / 298 / 590 ms, and every drawing is byte for byte what it
  was (the three in `art/map/tiles` and a 30x26 start). It was done for the map app, where a placed tile waits for the drawing. Do not
  "simplify" a job into pushing to a shared list: the order of the SVG's pieces would then depend on which thread finished first.
  What is left is the height lines being traced (74 ms of 780 tiles), the sampling (63 ms), writing the shading's 1.6 MB of paths
  (52 ms) and the numbers on the heavy lines (41 ms).
- **The tests share their layouts.** `src/fixtures.rs` (test builds only) lays a (map, seed) out once per test binary and every test
  that needs that layout borrows it; do not call `Layout::new` in a test for a map the fixtures already have, it was a minute of the
  suite. The start seeds are `START_SEEDS` (12) at three sizes; the cheap map properties still run over 40 seeds per size.

- **A triangle of links loses one, in a fixed order of preference.** Three line hexes that all touch
  each other, with all three pairs linked, made a closed little triangle and, in a clump of canal
  tiles, a mesh of junctions; a ditch that ran up to a row of canal tiles forked into both canal tiles
  it touched. Now one link of each triangle goes, and which one is decided so that the survivors
  look like what a person would draw: a link between two kinds of line goes first (a ditch joins a
  canal once), then a link between a line and a pond (a pond is joined by one of two ditches that
  touch it, not both), and a link between two lines of one kind last (a run of one kind stays whole);
  among equals the one that leaves more of its hexes with exactly two links on opposite doors, the
  straighter result; among equals still the greatest pair of hexes, so the choice does not depend on
  the order they were looked at. The thinning goes hex by hex in a fixed order over the hex and its
  neighbours `d` and `d + 1`, and one pass is enough because dropping a link never makes a triangle.
  This runs after `one_way_in` (see the zigzag entry): a line tile that touches several tiles of one run of a
  wider line has already been cut down to the link straight ahead, which a triangle alone could not choose
  (two triangles, each dropping a link on its own, left a loop). Open water is not part of this: it is linked
  after the thinning and only to a line that has fewer than two links, so a canal along a lake is a
  canal and not a comb of lake links, and the one price is that two tiles of a short ditch that both
  touch one lake end in it twice (a U) rather than fork.
- **Lines are laid before land, as walks.** Grown by the clumping rule like everything else, `ditch=5`
  gave a blob or five scattered tiles, and `canal=4` a clump that was a mesh until the links were
  thinned. Placed first, as chains from a free hex that touches no line, they are lines, and the land
  and the water that grow after them take the room that is left, so a pond or a lake starts at the
  end of a stream (the first tile beside an end, each end for one kind) and a field grows up to a
  ditch from both sides. The walk avoids touching a line of the same family, which means arranged
  maps never contain a ditch beside a canal or a triangle of lines; the layout still handles them
  for hand-written maps, which is where a ditch runs up to a canal. The price: a line is placed
  without knowing what the land will be, so it can end against the rim of the spiral, a walk that
  gets stuck in the corner of the spiral is two chains (about one seed in a hundred for six ditch
  tiles), and the land kinds grow into what is left, so the last of them may have leftover
  hexes that are not one patch. What the alternative gave is what the brief for this change
  recorded: with every kind growing by the one clumping rule, `ditch=6` was a blob or scattered
  tiles, never a line, because a line's neighbours are the one thing it must not take.
- **The row of trees is part of the line's data and the scatter, not a kind of tree of the land.**
  Willows are a planted *line* (a lane), so the layout splits tiles on it, chains the borders along it
  and lets the path walk on it, the same as for a dike, with no case for them; the trees are one file
  of the scatter that reads the family's `Row`. They are placed by distance along the line from the
  end with the smaller coordinates, so the same line gets the same trees from whichever end it was
  found, and the two sides are a quarter and three quarters of the spacing in, which staggers them
  by half. Where the path *crosses* the lane (it goes through a lane hex by a door that is not a
  direction of the lane) the trees within 2.5 m of it in that hex are left out; where it *follows*
  the lane the trees stand along it, because that is what a lane with a path looks like. A tree is
  also left out where the ground is not land (a lake beside the lane's end, off the map) or within
  2.5 m of a water line's edge or a pond's outline. Wood trees keep 1 m from a lane as from a dike
  and do not avoid its willows (see the known gaps).
- **Contours reach the rim by extending the field one sample and clipping the lines.** Marching
  squares skipped every cell with a corner off the map, so each line stopped up to a metre short of
  the rim and the map's edge looked eaten. The height is not sampled outside the map (it is not
  defined there, and a sample there would be a made-up number the contours then showed): the grid is
  extended by giving each point that touches a sample inside it (corners included, so that a cell
  with one corner inside has all four) the mean of those samples, the lines are traced over that,
  and every line is cut where it leaves the map, by bisection on the ground locator, so that it ends
  on the rim to a millionth of a metre. What the lines do in the thrown-away strip does not matter;
  what they do in the last metre inside is an extrapolation by one step of the nearest samples, which
  is a constant extension and not a slope, so a contour's last metre can be a little off a true one.
- **Borders go through the doors, not the corners.** A hex boundary zig-zags; the doors of its edges
  lie on a much straighter line, so the outline does not show the grid. A border chain therefore
  runs `[start junction corner, door, door, ..., door, end junction corner]`; only its two ends are
  corners. A lone island of fewer than three hexes becomes a rounded blob through its doors, whatever kind
  it is (see "Grown borders are smooth, laid-out borders are straight").
- **Grown borders are smooth, laid-out borders are straight, and the kind of border decides which.**
  A border through the doors is the staircase of the grid at any scale above a tile: at 30 tiles across
  a river looked like a staircase, and no setting of the warp could fix that, because the warp is noise
  and the steps are not. Two things stand on borders. A *grown* one (shores, banks, the edge of a wood,
  heath or bog: everything but a fence, hedge or verge between two fields) was never drawn by anyone, so
  it is smoothed. A *laid-out* one (a fence, hedge or verge with a farmed ground, grass or arable, on
  both sides: `meet::is_laid_out`) was drawn by somebody with a line, so it runs in straight stretches.
  The two must not be one rule: smoothing a fence rounds a field, and straightening a shore makes a
  lake a polygon (the first version laid out every `Verge`, which includes the one along open water,
  and the crop field's lake bank became a straight diagonal with a corner). The second version laid out
  every hedge, which includes the one along a wood: on a start map the wood belt behind the dunes, whose
  edge steps a tile every few rows, came out as a row of saw teeth 50 m long, because straight stretches
  follow the steps where smoothing turns them into a slope. So the edge of a wood, a carr, a heath or a
  bog grows whatever stands on it, and only a border with a field on both sides is laid out.
  *Not round a small patch*: a border with a patch of fewer than three tiles on either side of it
  (`chains::SMALLEST_LAID_OUT_PATCH`, counted in sixths by `layout/patches.rs`) is grown and not laid out where
  it goes *round* the patch: where it is closed, or its straight stretches turn by more than a right angle from
  the first to the last (`chains::ROUND`, `straight::turning`: left turns less right turns, so a zigzag counts
  for nothing). One crop tile in pasture was a hexagon with the tile's own shape and six 17 m sides, which is a
  grid showing and not a field; a patch of one or two tiles has no side long enough to be straight (one: 6 to
  10 m, two: 8 to 16 m), and three tiles in a row is the smallest block that is still laid out. The first rule
  was for closed rings only (the area a ring encloses, `islands.rs`, now gone), and it missed the same tile on
  a shore: one hay tile against a lake has an open border from shore to shore, which was laid out as a triangle
  with its point away from the water, and the six loose hay tiles round a start map's smaller peat lake made a
  star. The second try grew every border of a small patch that had a corner at all, and that undid two good
  fences on `lake-wood-heath.map` (a pasture tile below the lake with a 40 degree corner, a pair of pasture
  tiles on the rim with one of 35): a border that runs *along* a small patch is a fence like any other, so the
  test is how far it turns. A lone tile with three of its six sides on the water turns about 80 degrees and
  stays two fences of 22 m.
  A closed fence round such a patch also takes only 0.35 of the warp (`settle::FIELD_WOBBLE`). The corners of a
  grown patch of two tiles were 31 to 57 degrees (the turn over 6 m) and no setting of the smoothing helped,
  because it is not the smoothing: before the warp the ring's sharpest turn is 14 degrees, after it 31 to 57.
  The warp moves a point by up to 3 m with a 12 m wavelength, which on a shore is wobble and on a ring of 150 m
  is a corner every few metres. With a third of it the corners are 20 to 30 degrees (lone tile 20 to 24) and
  the tests hold them to 35 and 30. Only a closed chain can take less: the ends of an open one are nodes that
  other chains share, and they are where the whole warp puts them.
  *Grown* (`chains/smooth.rs`): the doors' spline is sampled every 3 m and replaced by `2G - GG`, G a
  Gaussian mean of sigma 30 m (about a tile), the filter that does not shrink a ring or round a
  corner's inside as a plain mean does; the move is capped at 11 m (a soft clamp, so nothing has a
  kink where it starts to bind). The end nodes do not move and the move tapers to nothing over 30 m
  towards them; nor does it move at a *pin*, a door that a line ends on (a creek's mouth is a door of
  the shore: without the pin the shore moved away from the creeks and the flow tests found the creeks
  running into dead ends). Odd reflection at the ends, so a straight chain is not touched and a slope
  stays one. A closed chain is smoothed all round with sigma `min(30, 0.07 L)`, so a small island is a
  smaller blob and not a point. The result must cross nothing and keep clear of what is near, and it
  is checked against the final lines, ponds, the rim and the other chains, not the raw ones, because
  the warp has run by then. *Clear* is: half a line's width + 2 m from lines, 2 m from ponds, 1 m from
  the rim, 2 m from other chains; each *relative*: a chain may be no nearer to a piece (4 m long) of an
  obstacle than the smaller of that clearance and how near it was before smoothing, less 2 cm.
  A crossing is distance 0, so the unsmoothed chain never breaks the rule, and a chain that ends on a line
  (nearer than 2 m by construction) is allowed to be as near as it was. Where the rule would break the
  chain eases its strength there (reach 30 m), ten rounds, then, three more rounds that release a chain
  back to what it was; every step is deterministic and no step looks at which way a chain runs.
  *Laid out* (`chains/straight.rs`): the midpoints of consecutive doors lie on one line where the doors
  zigzag, so they are taken and simplified (Douglas and Peucker, 4 m: a zigzag is 3.7 m either side
  of its line and a hex-wide jog is over it). Two things were learnt the hard way. A corner of the grid
  is cut off by the midpoints (3.7 m), so a short stretch between two longer ones is put back as the
  meeting of the two (corners within 14 m, turns over 12 degrees). And Douglas and Peucker keep a
  point of a zigzag when the two points it is drawn between are at opposite extremes of it: a border
  that ends on a hex corner has its node half a door off the line of its doors, so on a chain of six
  doors or more the stretches are fitted (least squares, cut at the farthest point and rejoined at the
  corner) to the midpoints between the nodes. The first and the last stretch run *through the end nodes*, to
  the next real corner or to the other node (a chain between two nodes with no corner is two points), and
  not to a point near them with a short step from the node onto it: a fence that ended on a hex corner
  ended with a hook of 5 to 15 m. The straight version is kept unless it breaks the rule of clearance
  below, and the rule was the cause of most fences that were not straight: over the start maps (12
  seeds at 30 by 26), the demo maps and the eighteen sketches, 31 of 101 chains over 60 m were a
  stepped hook (13) or door to door (18). Measured before anything was changed, 29 of the 31 were
  refused where the chain *meets* a line, a ridge, a pond's outline or another chain, 2 to 8 m from
  the end node it ends on: 11 against another laid-out chain at a junction (0.0 to 0.6 m too near what
  the doors came to), 9 against a hedge-ridge line (0.0 to 1.0 m), 8 against a water line (0.1 to 1.0
  m, 6 m from the node, the stream's 6 m clearance) and 1 against a planted row. The doors leave a
  line at a right angle and the straight stretch through the node at some other angle, so a piece of
  the line a few metres along is a little nearer to the straight fence than it was to the doors, and
  the rule said "no nearer than the doors were". The other 2 were mid-chain, 34 and 49 m from the
  nearer end, 3.0 and 0.9 m too near a ditch: the fence crosses the ditch at a door (the hex where
  the ditch runs through the border), the straight stretch crosses it at an angle at some other place.
  The rule near a *meeting*, which is a door of the chain that lies within 2 m of a line, a pond or
  another chain (where it ends on one or crosses one), is now that a piece of that obstacle must be
  as far from the chain as a fence that leaves it at 20 degrees would be: the distance along the
  obstacle from the meeting times sin 20 degrees, up to the clearance and no more than the doors
  were (`obstacles::LEAVES_AT`; the clearance is whole again 17.5 m from a meeting for a stream's
  6 m, 11.7 m for a ridge's 4 m and 5.8 m for a pond's 2 m). A fence that runs along a ditch at 10
  degrees is still refused, and so is one that runs alongside it further on. The rule at the end nodes
  alone made 94 of 96 straight and left those two; the same rule at a crossing door made one of them
  straight too. Where the straight version still breaks the rule it is tried with *one corner* (`Drawn::Cornered`,
  `straight::cornered`): in the first stretch that breaks it, a corner added at a door of the chain
  or the middle of two (both legs at least 20 m, the corner at least 1 m off the stretch), or a
  corner between two stretches moved to a door or a middle within 10 m of it; the smallest change
  that keeps the rule is taken, the end nodes stay, and it is checked as a whole. A field corner
  is what a real parcel has where a fence has to cross a ditch where the grid says. Only then the
  doors (`Drawn::Doors`). The corner is tried twice over: first against the other chains through their doors,
  then, in rounds (`MOST_ROUNDS`), against the others as they are now. Two straight chains that leave one node
  can each keep clear of the other's doors and still not of the other's straight stretch (start map 12 of
  version 4: a hay field of four tiles in an L, whose long side was drawn as one chord across its own corner and
  left the node 19 degrees from the fence next to it); the second check used to send both back to their doors.
  Now a chain that breaks the rule there is tried with one corner that keeps it against the others as they are
  *and* through their doors, and only a round that finds no corner sends what is left to its doors, which every
  other chain was checked against. The old step onto the stretch (`Drawn::Stepped`) is gone: after the
  rule above nothing chose it (0 of about 1,460 chains over 73 maps), and what it drew was the hook. Over
  the same 33 maps now: 96 of 97 chains over 60 m straight, 1 with one corner (a 47 degree corner at
  the ditch crossing, legs of 37 m each), 0 door to door; counted by the doors' length, as the
  101 were, 129 straight, 1 cornered and 0 doors, from 93, 19 stepped and 18 doors. Over 40 more
  start maps (20 by 16 and 44 by 36, seeds 1 to 20 of each) 1109 chains are straight, 15 cornered
  and 2 door to door, both 38 m long (a straight line 1.2 and 1.8 m from a pond's edge, where the
  clearance is 2 m, with no corner to put in 38 m). The chain is drawn as a polyline, not a spline, and the warp is held still along
  it, so a gate and a hedge's posts stand on what is drawn (a corner that was added or moved is not on
  the segments the warp was held still along, as door to door never was). If nothing straight keeps the
  rule it goes back to the doors, and that is what the grown chains were checked against.
  A path gate is where the path crosses the fence or hedge, not at the door: the fence no longer goes
  through the door (up to 15 m off it, the width of the zigzag of doors).
  Cost: the 5000-hex `--pick` took 9.2 s before and 8.6 to 9.0 s after (three runs each, alternating).
  The warp's "nearest held segment" and the clearance checks share one bucket grid (`layout/index.rs`,
  moved from `height/`): the warp scanned every held segment for every point, and the fences are held now; its output
  is byte for byte what it was.
  The bound of 11 m is the first guess, kept: it is under half a row (12.75 m), so a staircase of one
  row every two tiles is not made flat (13.9 m off its best-fit line before, 6.4 m after, in
  `a_shore_that_steps_down_one_row_every_two_tiles_becomes_a_slope`) but it is a slope, and no point of
  a grown chain moves by more than 11 m (just over a third of a tile). Known remains: the corner step does not
  see two stretches of exactly equal length; a chain that needs more than one corner to keep clear is on
  the doors (none over 60 m in the maps measured).
- **Trees keep off water by their crown, and everything a line draws is clipped to the map.** Before, a tree
  was kept 2.5 m from a water line's edge, a pond's outline or a pool by its trunk alone, so any crown over
  2.5 m reached over the water; a planted row was only kept off ground that is not land. Now a trunk keeps its
  crown's radius plus 1 m from every pond and pool outline (and is never inside one), from the centre line of a
  water line by half its width plus that, and from open water (`scatter/water.rs`, one index shared by the
  scattered trees and the rows). A row keeps only the trees that would not stand in water: a row is planted, and
  a row cut to the crown rule would lose its line. The path is not an obstacle for a crown: a trunk is 2.5 m off
  it, as before, and a crown may reach over it. In the drawing every layer of a line (water, banks, a dike's crest
  and slopes, reeds, flow chevrons, contours) is a group clipped to `map-outline`, in both views, so a ditch in
  the outermost row is cut at the rim and not drawn over it; the top view's `viewBox` is the map's, as before.
- **The rim is never warped.** The warp's displacement is multiplied by a smoothstep of the distance
  to the nearest rim edge, so it is exactly 0 on the rim. Rim edges are straight corner to corner.
  This is what lets every region share its chains with its neighbours exactly and the areas of all
  regions add up to the hexes' area (a test checks it to 0.1 %). Note that the area test would also
  pass with any warp at all, because shared boundaries cancel in the sum: it proves the rings are
  chained and oriented right, not that the warp is gentle. The warp is bounded by its amplitudes
  (3.0 + 0.8 m on each axis) and the tests check that and its smoothness separately.
- **The map stores one kind per tile; halves, thirds and sixths are computed from lines, never
  stored or turned.** A line splits its hex, so a ditch between pasture and crop has pasture on one
  bank and crop on the other, and the field boundary runs along the ditch. The obvious alternative is
  a tile kind for each split ("half pasture, half crop") with a rotation. That multiplies the
  vocabulary by every pair and every turn, and the author would have to draw each ditch's two banks
  twice, once as the ditch and once as the tile; here the ditch is placed once and the banks follow
  from the neighbours. The first version had one bank ground for the whole hex, so a ditch could
  never be a field boundary and a pasture and a crop met in a fence right beside it.
- **A line is its own border and nothing stands on it.** Where the grounds on the two sides of a
  line differ, the chain between them is the line's own points, shared by the two regions point for
  point, and it has no `Border`. A fence beside a ditch would be a second drawn line a few metres
  from the first, and the regions would have a sliver between them. A gate there is wrong too: the
  path crosses the line by a bridge (water) or along or across a dike, so crossing a line-borne chain
  needs nothing beyond crossing the line. The type is `Option<Border>` so a drawing, a gate or a
  reed clump cannot forget it. A path's gate is decided by the grounds on the two sides of the door,
  and a door that is a line direction of either hex has none.
- **The warp is held still along straight lines.** The first version never warped a straight line
  and adjusted its ends by hand: at a pond to the warped centre, at a door shared with a winding
  line to the warped door. Each adjustment was a place where the line and what it joined could part,
  and each was needed again for every new way a straight line could end. Holding the warp's weight
  at zero on every straight segment, over the same 6 m as at the rim, makes all of them true
  without a case: the line is its raw polyline, the warp does not move what touches it, and
  everything that meets it meets it exactly. The price is that the plan of the straight lines must
  come before the warp (the build order is links, ground, raw straight polylines, warp, the rest).
- **Height is one function of the world, not blended per tile from tile centres.** A height
  interpolated between tile centres changes in a pattern that repeats every tile, and the hex grid
  shows in the contour lines at once. Here it depends on the ground under the point and the distance
  to the nearest borders, lines and ponds, and on world-fixed noise, so a hill is not cut at a tile
  border and adding a tile changes nothing three tiles away.
- **Hills are a function of the world made from tile centres, not a height per tile.** The obvious
  model is a height for each raised tile, flat or domed, blended with its neighbours. That is a pattern
  that repeats every tile: the contours show the hexes, and two raised tiles side by side would be two
  bumps with a saddle between them. Here each raised tile is a kernel round its centre that ends
  exactly at its neighbours' centres, the kernels sum, and the saturating `s` makes the sum a ridge
  between two tiles and a plateau between three (the sum is 1 or more all along the line between two
  neighbouring centres, `1.00` at the ends and `1.07` at the quarter points, which is why `R` is
  `SPACING` and not less). A tile's own height is a seeded factor of 0.75 to 1.25 of the hex alone, so
  the same tile is as high in any map. The cost is that the grid is still there for what is asked of
  it, which hexes are near a point, and that a hill's shape is the kernel's (its flanks are steepest
  about three quarters of the way out, 0.72 m per metre for the highest sand) and not a thing a person drew.
- **A hill makes way for water, because all inland water stands at one level.** A ditch or a pond is at 0
  and everything laid over the ground is a trough or a bank cut from the ground's height, so a hill that
  reached the water would leave a ditch 5 m deep in a ridge, or a lake on a slope. `keep` is a
  smoothstep over 12 m of the distance to the nearest water, so a hill is nothing at the edge of the
  water and in full from 12 m, and the ground cuts into a hill instead of the water standing
  in it. The distance is a function of the point alone: open water on either side of any chain,
  the edge of any water line (its centre line less half its width, at least 0) and the outline of any
  pond, whatever the ground under the point. Filtered by that ground (only the shores of the land the
  point is on) it would step across a land-land border near a shore, because the two sides would be
  measured from different shores. A test
  (`a_lake_shore_does_not_move_and_a_hill_is_in_full_from_twelve_metres_of_water`) holds every shore at
  exactly 0 and the fade to the formula. The price is that a ridge with a ditch through it has a
  trough in it that widens as the ridge is high: a bank is as wide as the ground is tall.
- **Lowering multiplies, it does not subtract.** `height = (base + rise * keep) * (1 - 0.7 * hollow)`:
  a hollow takes 70 % of whatever the ground would be, so the middle of a lowered tile is 0.3 times
  itself, land never goes under the water (a subtraction of 1 m would put a pasture at 0.5 m under it),
  and a hollow fades by itself at a shore, where the ground is already 0. The price is that a hollow is
  deeper in high ground, which is where it is wanted: a lowered heath at 2 m is at 0.6 m, a lowered pasture
  at 0.5 m a wet dip at 0.15 m. The two do not cancel: a raised and a lowered tile side by side is a
  hill next to a hollow, and both are continuous.
- **Calm is the default for arranging, and the first idea was not the one that worked.** Real terrain does
  not change every thirty metres, and growing every land kind one hex at a time round the others cut
  each kind up. Measured over seeds 1 to 30, on `pasture=12,wood=8,heath=8,crop=6,lake=4` (38 tiles)
  and `pasture=20,meadow=10,wood=10,heath=10,bog=6,sand=6,ditch=5,lake=6` (62), connected patches
  per land kind and the mean patch of land in tiles:

  | | one hex at a time (before) | calm | mixed |
  |---|---|---|---|
  | 5 kinds, patches per kind | 1.483 | 1.025 | 2.525 |
  | 8 kinds, patches per kind | 1.528 | 1.050 | 3.211 |
  | 5 kinds, mean patch | 5.73 | 8.29 | 3.37 |
  | 8 kinds, mean patch | 6.76 | 9.84 | 3.22 |

  The obvious fix, growing the kinds one after another, largest first, gave 1.525 and 1.572: no better
  than one hex at a time. Two more rules did it, and alone neither reaches the goal of 1.25 on both: a patch starts in the smallest free region that is
  big enough for it, on a hex with fewest free hexes beside it (a corner of the free ground, 1.242 and
  1.211 alone), and a patch passes over a hex whose taking would cut the free hexes in two
  (`Board::would_cut`, a local test of the six round it: 1.142 and 1.200 alone). What is left over for
  the last kind is all it gets, so the rules keep it in one piece. `mixed` is the scattered
  arrangement made on purpose: patches of three to five (never a remainder of one or two: those sizes are not
  drawn), a start of their own touching none of their kind, all growing at once; the mean patch is
  3.2 to 3.4 because patches of one kind that touch are one patch when counted. Water and lines are
  laid before land from the same seed, so they are in the same place in both. Cost to learn: the
  default change moved every arranged map, and a test that held a picked map's top view to the byte had
  to hold the old map as text instead (`the_big_pick` in `svg/tests.rs`).
- **A bog's pools are in the middle of it, by depth, and lie level.** Pools used to lie anywhere in a bog,
  about one in ten of them within 3 m of its edge (24 of 264 on a 19-tile bog in a ring of pasture over
  seeds 1 to 10), where the ground falls to the border. `PoolRules::middle` makes the chance of a cell having
  a pool a smoothstep of the depth (`Surface::depth`) from nothing at the edge to the full chance at 12 m
  (bog; the damp meadow has `None` and puddles anywhere). The ramp alone still leaves a few at 2 m, so a
  pool of such a kind also lies wholly inside its patch with a metre of ground round it, which makes
  "none within 3 m" true by construction (the smallest pool has a 2 m radius). The base chance
  went from 0.35 to 0.47 so that a large bog keeps its pools: 264 before, 268 after (252 of them deeper
  than 8 m, against 195). Separately, a pool is skipped where the height at any point of its outline
  differs from the height at its middle by more than 0.3 m (a pool lies level), which on the raised
  and lowered map costs pools on the slopes. Note that patch depth ignores the rim: a bog that fills the
  whole map has no edge and all its pools are "in the middle", so a test of this needs a ring of
  another kind round the bog.
- **Borders between kinds are ragged at half a metre, because a triangle takes the ground under its centroid.** The
  lattice is the same for every hex and has no idea where the warped borders run, so each triangle of 0.53 m goes
  wholly to the ground at its middle, and a border between two kinds is a staircase of triangles, up to half a lattice
  step off the true line. It shows in Blender where two colours meet (a lake's shore, pasture against crop, a wood's
  edge). It is not a gap, because the parts share their vertices, and the height does not step, because it is the
  surface's. The fix is to cut the lattice along the chains, so that a border is a line of edges, which gives up
  "the same lattice for every hex" and with it the exact welding by integer key; or to draw the colour as a texture
  from the ground map and keep one part. Neither was worth it before a real ground texture exists.
- **The water sheet is 2 cm low and wider than the water.** The ground is exactly 0 on every shore (the surface
  holds it there), and two surfaces at one height flicker where they meet; at -0.02 the sheet is under the ground
  wherever the ground is 0 or more, and the depth test cuts the shoreline where the ground crosses -0.02: 2 cm
  from the true shore on a bank of 1:1, 20 cm on a bank of 1:10. The sheet is made of whole lattice triangles, those with a
  vertex under 0 and those that touch them, so it reaches past every shore by one to two lattice steps; the part
  of it that is over dry ground is under that ground and costs nothing but triangles. A polygon of the water would
  need an outline of every pond, ditch and creek and a triangulation that agrees with the lattice at every shore.
  The cost: water is flat and at one level, as it is in the height function, so a hillside lake is not possible
  (the known gap on inland water levels), and the sheet is 2 471 triangles on `hills.map` for one pond.
- **Trees are placeholders with names and numbers, not trees.** A node `tree.wood.core` with a trunk and a crown and
  `extras` of its kind, class, radius and height is a thing a consumer can find and replace with a real tree of the
  right size, which is the point of the model being the product. The copies share two solids, so the file holds
  104 triangles of tree however many there are. The crown is an icosphere cut once (80 faces) because that is as
  round as a placeholder needs to be, and the trunk is six-sided for the same reason. Each copy is in its material,
  so a mesh is a solid in a colour and the `tree.crown` of the brief is `tree.crown.<class>` in the file (four
  meshes over one set of accessors).
- **The model type is not public.** `Model` has no caller outside the crate: the CLI wants a file, and the app that
  will build it in process does not exist yet. A `pub` type with nobody to call it is the failure the project rules
  name, so `Layout::glb` is the only public thing this adds, and `model` and `glb` are private modules. When the app
  wants the geometry rather than the bytes, `Model` becomes public then, with its caller.
- **The path is lifted from what is drawn, and a bridge starts 2 m before the water.** The first ribbon followed the
  surface and had the banks of a ditch poking through it, up to 22 cm: the lattice is linear between vertices half a
  metre apart, and a ditch bank has a sharp lip, so the drawn ground is over the true surface at a lip and the
  ribbon, cut every half metre, cannot follow a lip anyway. Two changes, measured by a test that samples inside the
  ribbon's triangles against the lattice: an edge is lifted over the higher of the surface and the lattice's
  interpolation (`Lattice::interpolate`, exact, found from the way the lattice is cut), and the deck of a bridge
  starts `BRIDGE_MARGIN` = 2 m before the water and ends 2 m after, at the level of the banks, which is about as far as
  a ditch's bank runs. The ribbon is now nowhere more than 1 cm under the drawn ground, and in a render a few
  millimetres of ground can still show through at the end of a bridge. Cost to learn: a ribbon that is "always 4 cm
  over the ground" at its edge points is not above the ground between them.
- **The ground's normals come from the height function, not the triangles.** From the triangles the shading would show
  the lattice on every slope; from the slope of the height (a quarter metre either way) it is smooth, and the only
  place the lattice shows is where the surface has a feature smaller than a step: the lip of a 2 m ditch, which at
  0.53 m is a few triangles across and shows as a scallop in the shading of its bank in a close render. A finer
  lattice near lines would fix it and would give up the same lattice everywhere (see the first entry).
- **The drawing tests hold a picked map as text.** They fingerprint the bytes of the top view of three
  maps; the third was `TileMap::arranged(...)` and moved when the arranging did. It is now the text of
  the map the old arranging made from those picks and seed 5, so a change to the arranging cannot be
  mistaken for a change to the drawing. The fingerprint of that map did change once, on purpose, when
  the bog pools moved.
- **Contour levels sit a quarter metre off the flat kinds' levels, at every interval, and read 4.25.** The
  levels are `0.25 + i * interval`, and the interval is 0.5, 1 or 2 m. The flat kinds stand at 0.5, 0.9, 1.0 and
  1.1 m and their roughness does not reach a level, so a field has no contour line, and 0 (the shore) is not a
  level, so a shore is not drawn twice (the land dips to it and the bed falls from it). The first levels tried,
  whole and half metres, ran across every pasture at 0.5 and made scribble of the noise. A wood (1.1 with 0.3 of
  relief) does cross 1.25, which is meant: it is rough. When the interval became a whole metre the quarter metre
  stayed, because moving the levels to whole metres would have put a line along every 1.0 m pasture and
  hay field again; the price is that a heavy line reads "4.25", "8.25", "12.25". The numbers are true (metres
  above the water), and a reader soon sees they are a quarter over the round ones.
- **The foot line, `0.25`, is not an index line: the rule says so.** The first version counted `i % 4 == 0`, which
  makes `i = 0` an index line, and drew it so; it follows every shore, every ditch bank and every pond (the land
  dips from its 0.5 to the water's 0 within a few metres and 0.25 is half way down), so on a flat polder it was
  the loudest thing on the map and wrote "0.25" four times along one ditch, on the ditch. The fix at first was an
  exception in the drawing (`is_heavy`, which left out `i = 0` while `is_index` still counted it), which made the
  legend's "heavy every 4 m" untrue of a line `is_index` called an index line. The rule is now in `Contour`
  itself: an index line is `i % 4 == 0 && i != 0`, there is one question (`is_index`) and the drawing, the
  numbers and the legend ask it. The foot line is drawn at the ordinary weight, never numbered, and has its ticks
  if it is an innermost line. At a metre the first index line is therefore 4.25, at half a metre 2.25.
- **Half-way lines are drawn only where the ground is gentle, and dashed, because that is what a paper map does.**
  The interval is chosen for the highest land, so a map with a 14 m dune is drawn every metre and a pasture
  tile raised by 1.7 m or lowered by 0.35 m has one faint line, or none: a low rise or a shallow dip does not show.
  Lines at the half levels everywhere would double the lines on every slope and bury the dune's faces. So they
  are drawn where two whole lines would be more than 5 m apart, which is where the half-way line is needed. The
  limits (5 m, 6 m, 3 m) are the owner's; what was learned is that the slope has to be smoothed along the line
  before it is read, because one grid cell's slope is noisy at the 1 m of the grid: a stretch that is gentle is
  gentle for metres, so a gap under 3 m is closed. A half-way line is not drawn heavier or numbered, and a
  half-way level at 0.25 + half an interval below the water is not traced at all.
- **Ticks are on the innermost lines that have ticks, and the side is read from the surface.** A line does not
  say which side is up. Ticks on every line would be a hedge of them across a hillside and say nothing the next
  line does not; on the innermost line of a top or a hollow they say the one thing the lines cannot. The side is
  found by sampling the surface at the tip of the tick on each side of the line, summed along it, and each tick
  is kept only if its own tip is lower than its foot, so what is drawn is what the surface says there; the
  winding of the line (which way the tracer went along it) is never read, because it is the tracer's accident,
  not the ground's. A line where fewer than three ticks have a downhill is level to the noise and has none. A
  ticked closed line that is a hilltop is where a spot height goes.
  The line that takes the ticks is the innermost *that has some*, not just the innermost: when half-way lines
  came, a hill whose last line was a half-way ring drawn on a few metres of it would otherwise have taken the
  ticks from the whole ring round it and left itself with fewer than three (the 7.9 beside the wood did, for a
  run). A line too short for ticks, or a half-way line drawn on too little of itself, no longer takes them from
  the line outside it.
- **A line the rim cuts has ticks when it encloses 200 m2, and a bank or a shore has none.** The lowered pasture
  at the east rim and the shelf of the raised one are only shown by lines that run from rim to rim, so an open
  line gets ticks when it and the chord between its ends enclose no line with ticks. Open lines are far more
  numerous than rings, and on rolling heath, where the 0.5 m interval puts a line through bumps of a few
  centimetres, nearly every little rim-cut sliver would have ticks: the first version put a line of 3 ticks on the
  polder, which was not allowed to be louder. 200 m2, about a quarter of a tile, is the least that is a top or a
  hollow and not the rim's bit of ground; it keeps the lowered tile (917 m2) and the raised one's shelf (1852), and
  drops the polder's (65). The same pass is the bank rule: ticks that point at water say nothing of a top, and
  every ditch of a polder has a foot line along it, so a line where the surface 3 m or 6 m past any tick, the way
  it points, is at or under the water has none. A pond or a ditch has no ticks round it. Where the ground is
  gentle the bank can be longer than 6 m (a bank of 0.25 m over 10 m is a long slope), and that line still has
  ticks; see the known gaps.
- **Spot heights are on hills, and a hill stands out of its surroundings at two distances.** The rule is the
  closed line: innermost with ticks, a hilltop, 40 m2. That alone gave a rough wood a "1.4" and a flat heath
  patch a "2.3" (a 5 cm bump inside a 2.25 ring). The top must stand 1.0 m above the mean of the surface 25 m
  away in 8 directions, those on the map (fewer than three on the map and it is not judged): the prominence of a
  hill. That did not take the heath's: the patch stands 1.5 m over the pasture and lake round it, so 25 m out
  is low (its mean there 0.79 m). It also has to stand 0.3 m above the mean 10 m out, which tells a hill from a
  plateau: the heath patch is 0.13 above the ground 10 m round it, the dune 1.04, the hill by the wood 1.18, the
  one in the north-west 0.50. The 0.3 m is the owner's rule with a second distance added, not part of it; between
  0.16 (the highest plateau) and 0.50 (the lowest hill) is where the cut falls and is not a measured limit.
- **Numbers keep clear of the path and of crowns.** A place for a number is skipped when its middle, or either
  end of the stretch the text covers, is within 2 m of the path or within a tree's crown radius plus 1 m of the
  tree, and the next straightest stretch of the section is taken; a line with no free place has no number. The
  ends are asked as well as the middle because the text is 4 to 5 m long: a middle 2.1 m from the path puts the
  end of "8.25" on it. A number is not moved aside, because a number off its line says the wrong height.
- **Shading: finer steps, a wider stencil, a dead zone that fades in, and a half-metre blur.** The first version
  cut the strength into five steps and the dead zone began at a step (a fifth of full shade, 0.05 brightness), so
  the first tone jumped on at 0.06 opacity: an edge. The full shade was the dike bank's (one metre in two and a
  half, brightness 0.31 on the dark side), so every dark slope over 0.17 m per metre was the one tone, and a dune,
  to 0.7 m per metre, was a block. Now the strength starts at nothing at 0.02 and grows to all of it at 0.5 (a
  slope of 0.5 m per metre facing away), in twelve steps rounded to the nearest, so the first tone is 0.025 opaque.
  Twelve and not more: a hill's flank changes its brightness by up to 0.04 per metre (a 5 m heath hill's foot,
  `8a/R^2` times the light's horizontal part), a step is 0.04 of brightness, and with sixteen a smooth hill had
  neighbouring cells two steps apart (a test holds one raised heath tile in plain heath to one). Full shade moved
  from 0.25 to 0.5 because the dune's lee is the steepest thing there is and should be the last tone, and the dike,
  now at about 0.6 of it (opacity about 0.18 on its dark bank against 0.30), is still plainly light on one side
  and dark on the other. The stencil alone still left the 1 m strips visible as stairs along the edge of a
  steep slope and along a lake's tint, so every layer of shading is an SVG group with `feGaussianBlur` of 0.5 m
  and clipped to the map outline (`clipPath` `map-outline`, the hexes as one path with the rim edges following the
  ground, so nothing bleeds over the rim, tilted too). What it cost on `hills.map`: 44 bytes in the group
  attributes and about 3 KB (top) to 8 KB (tilted) for the filter and the clip path; rendering at 3600 px with `rsvg-convert`
  1.00 s against 0.91 s (top) and 0.86 s against 0.78 s (tilted), a tenth. The water tint is blurred as well: at
  twice the size it had the same stairs along its rings as the slopes did.
- **Patch depth ignores the rim.** Depth is the distance to the nearest chain of the region's ground,
  and the map's edge is not a chain. A wood that the map cuts off runs on beyond it, so its trees at
  the edge of the map are as deep as they would be if the map were bigger, and a wood that fills the
  map has no edge at all and is all core. Counting the rim made every map's border a scrub edge and
  put a ring of half-crowns round it. The same distance is a lake's depth: a lake that reaches the
  rim is as deep at the rim as inside.
- **The wood's core starts at 15 m, not 12.** A hex is 14.7 m from its middle to the middle of an
  edge, so with a core from 12 m a single wood tile had a core: in 6 of 30 seeds one tree stood in
  the middle of it, and "a single tile is a small copse" was false. Measured over 300 seeds, a core
  from 15 m gives a single hex none, and a wood of 19 hexes, whose middle is tens of metres deep, a large core.
- **The water lines are laid under open water too.** A ditch that runs into a lake runs on 4.5 m
  under it; if the trough were cut off at the shore the bed would step by the ditch's depth where
  it ends. So a water line is `min(ground, trough)` everywhere, and the same for the bed.
- **A pond's parabola is in the radial fraction, not the distance to the edge.** The warp moves each
  outline point by its own noise, so the centre can be 4 m from the nearest part of the edge, and a
  parabola in the distance to the edge was 0.72 deep at the middle, not 1.0. Along the ray from the
  middle, as a fraction of how far the edge is in that direction, the middle is always the
  deepest point.
- **The pull of the borders has a fan where three grounds meet.** The weights grow without bound
  towards a chain, which makes the height exactly the border's height on it, from both sides. At a
  point where three grounds meet the limit depends on the direction one comes from (the two borders
  have different heights), so within a metre of such a point a step of 0.1 m can change the height by
  more than 0.25. It is a property of the formula, not a bug in it, and the continuity test leaves
  out steps within a metre of the end of a chain.
- **The ground under a point is found from the rings, by the nearest edge to the east.** The point is
  in the region whose ring has, nearest on its east, an edge running north (the region is on its
  left). An edge running south on its own means the point is outside the map; where two regions share
  a border the twin edge runs north, so an edge is stored lower end first and the tie is exact. A
  test checks it against even-odd containment on the rings at random points.
- **The relief is taken when first asked for.** A 1 m grid over a 400-hex map is 300 000 samples; a
  layout nobody draws or summarises does not pay for them.
- **A lake is a kind, not three water tiles in a triangle.** The first version had one `water` kind
  and decided from the neighbours whether a tile was a pond, a stream or a lake. That made it
  impossible to place a lone lake hex, a straight ditch or a sea next to a lake. Now `lake` and `sea`
  are open water, `pond` is a pool, and the lines are lines, each by what the author wrote. The
  `water` kind and the one-letter codes are gone, not aliased.
- **A line skips the centre of a hex it crosses between doors 120 degrees apart, and a narrow line runs
  into a wide one.** Lines used to go `door, centre, door` and only a *straight* line skipped the centre,
  and only between opposite doors, so along a row a canal was straight and down a column of tiles, where
  every hex is crossed between two doors 120 degrees apart (the tiles zigzag, a half tile left and right)
  it swung 7.4 m either side of the line through its doors; a dike wobbled with the grid the same way. The
  rule now is one function, `lines::passes_through_centre`: the centre is a control point only for doors 60
  degrees apart, and for opposite doors of a winding line. It is a rule about doors, not a kind, so a column of
  any line is the same as a row of it. What it cost to learn: a north-south canal with two ditches across it
  came out as *ten* lines with a diamond-shaped loop and blind stubs, and the two causes were separate.
  (1) The thinning of triangles looked at one triangle at a time, so a ditch tile that touched three tiles
  of a zigzag canal (above, ahead, below) was in two triangles and each dropped a link on its own, leaving
  it joined to the tile above and the tile below and the canal forked round it. A ditch is now joined to
  *one* tile of a run of canal tiles it touches, the one most nearly straight ahead of its run, before the
  triangles are looked at (`links::one_way_in`). (2) Where two kinds met, a hex with three or more links was a
  junction with one arm per link, centre to door, all of the hex's own wide kind, so a ditch made the canal
  grow a wide round-capped arm half a tile long towards it. Now the wider hex is crossed by its own line as
  if the narrow one were not there (the link is a *feeder*), and the narrow line carries on into the hex and
  ends on the wide line's course, at a joint that is a vertex of both. The last hex of a line (its tail) also
  had to change: the opposite door of the link is off the line through the doors of a zigzag column, so after
  a pass between doors 120 degrees apart the tail is the door that carries the line straight on. Winding
  lines still keep the centre between opposite doors and at a 60 degree turn, where a bridge over a stream
  and a path that follows a dike rely on both passing through the same warped centre. The price: a stream
  down a column has only its warp to wander by (a row of stream tiles always did), so `beekdal.map` is less
  sinuous than it was; and a bend of 120 degrees is a corner cut from door to door.
- **Tails replace spring pools and flowing off the rim.** The first version put a pool at a dead end
  of a stream, so a two-tile stream read as a dumbbell, and sent it off the map through "the most
  opposite rim door". A line now simply crosses its hex door to door, so a dead end continues to
  the opposite door and stops there (or runs off the map if that is a rim edge). The axis of a lone
  hex comes from the hash of the hex and the seed, so it is stateless.
- **Two mechanisms for bridges, because a line may or may not pass through the centre.** Over a winding
  line that turns at the centre (60 degrees, or opposite doors) the bridge is found by structure: the
  hex's warped centre, which both lines pass through exactly. Over a straight line, and over a winding line
  that crosses between doors 120 degrees apart, the centre is not a control point and the path is warped
  while a straight line is not, so the two meet near the centre but not at it; the bridge is found by
  intersecting the path with the line inside the hex (the odd crossing nearest the centre). Intersecting
  every winding line instead would find the same places only up to rounding and miss a path that grazes
  the line; the structure cannot. The tests assert the structural bridge sits at exactly the warped centre
  and the intersected one is within 1e-6 m of both lines.
- **The path may only cross a water line, and the search state carries the door.** A water-line hex
  has two line directions (links or tails), which split the other four doors into two arcs. The
  path must enter and leave through doors that are not line directions, and in different arcs: the
  line really separates them. Whether a step out of a hex is allowed depends on the door the hex was
  entered by, so A* works on (hex, door entered by) and not on hexes: a hex-only search cannot tell
  a crossing from a path that runs along the line. A line the path
  may walk along (a dike, a lane) has no such rule: the path may run along it or across it, and
  it is cheap (0.5 and 0.6), so a path follows a dike or a lane when that is the way.
- **A* stays exact with a dike in the map.** The heuristic is the hex distance times the cheapest step
  of any kind (0.5, the dike), not times 1: a dike makes a step cheaper than 1. The lane (0.6) is
  not cheaper than that, so it changes nothing here.
- **The generated path walks the ground: Tobler's cost past 1 in 10 over a half step, Minetti's steepest every 2 m,
  a dike's crest, and the line it lays measured too**
  (2026-12-19, for the high ground that is coming: chalk cliffs to 100 m with dry valleys, Cornish coves and headlands,
  `docs/sketches/`). The path used to be found before the heights and knew nothing of slope; it is now found after the
  surface and the lakes (the heights never read the path, so there is no cycle), and `path/walking.rs` is the rule, a
  pure function of points and heights:
  - *What a stretch costs* comes from Tobler's hiking function (W. Tobler, *Three presentations on geographical
    analysis and modeling*, NCGIA Technical Report 93-1, 1993, fitted to Imhof's walking times): `6 e^(-3.5 |s + 0.05|)`
    km/h on a gradient `s`, 6 km/h at its fastest on a descent of 1 in 20, 5.04 on the flat, 3.55 up 1 in 10. A path is
    walked both ways, so a stretch takes the mean of its time up and its time down over the time on the flat: 1.21
    times the flat at 1 in 10, 2.74 at a foredune's 1 in 3, 3.46 at a dike's flank of 1 in 2.5, 4.12 at the steepest.
  - *It is taken over a half step, and only past 1 in 10.* Each half step (the ~15 m from a hex's centre to a door) is
    costed by its grade, its rise over its run, and adds the time Tobler gives past that of 1 in 10, the grade a trail is
    laid at to be walked comfortably (IMBA's "ten percent average guideline", *Trail Solutions*, 2004, taken up by the
    USDA Forest Service's trail guides): 1 in 3 adds 1.53 times its run, the steepest 2.91, 1 in 10 and less nothing. A
    step from hex to hex costs its ground's walk cost (as before) times the two halves' factor. The factor is never under
    1, so the search's estimate stays a lower bound and A* exact. Tobler fitted his function to whole stretches of path
    and their mean gradients, not to the bumps under a stride. **This looks too lenient and is right**: the first version
    costed every 2 m piece by Tobler from the flat up, and on the 70x70 start map of seed 1 the path left its dune path and
    the river's dike and cut 900 m across the polder over eight bridges (3,321 m became 2,494 m). Measured: the polder is
    level, so it cost what it did, and a bridge cost what it did (2 plus the ground at its door; its banks were level
    before and are level now); the dunes are not a roll of decimetres but hills of 2 to 11 m 29 m apart (sand: a median
    of 0.08 over 2 m, a tenth of the pieces steeper than 0.3), and that added a third to the dune walk, 330 m a
    kilometre, where the kinds' walk costs preferred the old way by only 5 to 15 %. Costed by the grade of half steps
    without the 1 in 10 it still went across (512 m off its old line); past 1 in 20, still (533 m); past 1 in 12 or 1 in
    10 it keeps its dunes and dike and leaves them only where they are too steep to walk. What it gives up: a path along
    a ridge or a valley leaves it for a traverse along its side at 1 in 10 or less where that is shorter, as a trail
    builder would lay it (the made-up ridge's test). Also tried and not taken: the grade read from heights averaged over
    a hex's width, as a map's contours give them, which kept the corridor too but doubled the heights asked and widened
    what an edit must re-measure.
  - *The steepest stretch it takes* is a gradient of **0.45** (24 degrees), up or down, measured every 2 m so a bump too
    steep to walk is never averaged away: the steepest that walking was measured on by A. E. Minetti et al., *Energy cost
    of walking and running at extreme uphill and downhill slopes*, Journal of Applied Physiology 93, 2002 (treadmill
    gradients from -0.45 to +0.45). Past it there is no published measure of what walking costs. It was chosen over the
    critical gradient of about 0.25 above which a mountain path zigzags (M. Llobera and T. J. Sluckin, *Zigzagging:
    theoretical insights on climbing strategies*, Journal of Theoretical Biology 249, 2007, from Minetti's costs)
    because today's ground has a dike's flank of 1 in 2.5 and a foredune of about 1 in 3 that people do walk straight
    up, and a hex of 29 m cannot zigzag on a flank 7.5 m wide: at 0.25 the path could not get onto a dike anywhere.
  - *Along a dike the path walks its crest* (`path/crests.rs`). It used to go through every hex's centre, but a line
    between doors 120 degrees apart goes from door to door and passes the centre 7.4 m off, and a dike's crest is 4 m
    wide: the path went down the dike's land side and back up at every such bend, up to 8 m off the crest and 1.5 to 2 m
    down (on the 70x70 start map of seed 1: 1,385 m of dike walked at 1.43 times the flat, the largest single cost of
    its old way). Now the path takes the dike line's own points from door to door, and the search measures the halves of
    that crest. Visible on every map whose path follows a dike: it no longer zigzags.
  - *A bridge is level.* Where the ground under the line is below the water, from 2 m before it to 2 m after (as the
    model's ribbon lays the deck, `model/ribbon.rs`), a stretch is flat and not measured: else every ditch's bank is a
    cliff. Measured before this, half the steep stretches of the start maps' paths were bridges.
  - *The line laid is measured too.* The search measures the half steps; the line laid is a curve through their ends,
    smoothed, which cuts corners and samples a sharp edge (where sand meets heath) in another place. On a 50x40 start
    map (seed 2) a stretch of it came out at 0.479. So the made line is measured every 2 m (`walking::too_steep`), the
    door nearest each stretch too steep is closed and the path found again (`path::found`); each round closes a door at
    least, so it ends. (One door a round took six rounds of 4 ms each after a painted tile at 70x70.)
  - *The ends are the kinds'.* Many pairs of rim hexes are equally far apart, and the seed picks one by its place in the
    list of those the path can join, so a door too steep anywhere lengthened or shortened the list and moved the ends,
    and the whole path, to the other side of the map (the 20x16 start map of seed 4, south to north). The ends are now
    chosen on the level (`Terrain::on_the_level`), as before the ground was asked, and kept wherever the path can still
    join them; only where it cannot are they chosen on the ground as it is.
  - *On flat ground it is the path it was, to the bit*: on the flat the grade is 0, nothing is added (`run + 0.0` is
    the run) and the factor is exactly 1, and 1 times a cost is that cost, so every step of the search costs what it
    did, along a dike's crest too (`on_flat_ground_every_step_costs_what_its_ground_does_to_the_bit`).
  - *Proved for what is coming*, on made-up heights over a map of pasture (`path/tests.rs`): a 100 m cliff whose top is
    left by a dry valley rising 1 in 5 (the path goes down its floor; with no valley there is no path), a valley that
    bends back on itself round a spur it could climb at 1 in 3 (it keeps to the floor), and a ridge 60 m high that bends
    back on itself round low ground (it keeps to the ridge). Each test fails with the rule taken out.
  - *Kept across an edit* (`path/measure.rs`, "A step is kept by what it reads"): a hex's six half steps are taken from
    the layout before when the print of their warped points is the same and `Changed` says the surface round them is
    (the warp is held within 6 m of what is still, so it moves only near an edit; a point costs 0.05 µs to warp and 1.5
    µs to give a height). The run of edits in `layout/tests/kept.rs` holds them against a layout made whole; with the
    key broken it fails at the first step.
  - *A drawn way is not moved.* It is the person's own ("you get the place you want"); the summary says how many drawn
    ways have a stretch steeper than a person walks (`, 1 drawn way steeper than a person walks`), and nothing else does.
  - *What it moved* (2026-12-19, against `7743c1d8`, the 36 start maps of the fixtures and 70x70 seeds 1 and 2): no
    path is the same hex for hex, as the dikes' crests move every path along a dike by up to 8 m and a few decimetres of
    relief now choose between routes that cost the same. 10 move by less than a hex (30 m); 28 have stretches more than
    30 m off their old line, 39 stretches of 7.0 km in all, and for 28 of them (6.0 km) the old line there was steeper
    than 0.45 (up to 1 in 0.8): the path went round ground too steep to walk. The other 11 (1.0 km) went round a dune
    hill climbed at 0.36 to 0.45 instead of over it, or are the few hexes either side of such a detour; three maps moved
    only so (30x26 seeds 4 and 7, 44x36 seed 2). The farthest: 205 m at 70x70 seed 1 (the corner by the river's
    mouth, where its old line went down dune faces of 0.55 to 0.72; it now crosses the wood strip and 150 m of meadow
    to the dike, over one bridge more, 3,321 m become 2,970 m) and 177 m at 44x36 seed 4. Before, the start maps' paths
    had stretches of up to 1 in 0.8 that were not bridges; now none past 0.45
    (`the_path_of_every_start_map_is_nowhere_steeper_than_a_person_walks`). Cost to learn: the first measure counted
    every ditch under a bridge as a slope of 1 in 1, the first limit tried (0.25) would have shut the path off every
    dike, and the first cost redrew a whole map's path across its polder.
- **A water line is never an end of the path.** The path would have to come into a rim hex of a water
  line from outside the map, and the rule for crossing needs the door it came in by. Ends are the
  rim hexes that can be entered and are not water lines, which can reach each other in the state
  graph (not just in the hex graph, which would promise paths the arcs rule forbids).
- **Pond, marsh and junction hexes are closed to the path.** A pond fills the middle of its hex, marsh
  has no walk cost, and where three lines meet there is no door to cross by. A line hex costs the walk
  cost of the ground at the door the path enters by (the path stays on one side), and a water line adds
  2.0 for the bridge.
- **Samples are evenly spaced along the curve, not in the spline's parameter.** A Catmull-Rom
  segment between control points that are far apart is traversed faster, and sampling it at equal
  parameter steps left gaps of 2.7 m where 1.5 m was wanted. Each segment is measured and cut into
  equal lengths; the control points stay samples exactly.
- **What stands where two grounds meet is two steps.** First an explicit list of kind pairs that are
  exceptions (pasture and damp fade, carr and any grass is scrub, sand and open water is a beach,
  marsh and open water is mud, the sea never meets grass or arable without a dike), then one
  exhaustive `match` on the two classes with no wildcard. The classes are what make a new grass kind
  cost nothing; the list is where the vocabulary's exceptions live and is the one place a pair is
  special-cased.
- **Scatter is fixed to the world.** Trees and pools are on a grid of cells fixed to the world, each
  holding one candidate whose place and size come from the stateless hash of the cell and the seed.
  Which cells a map covers does not change what is in a cell. Pools are placed before trees, and
  trees keep clear of them, so a pool is never under a tree. An orchard has almost no jitter so its
  rows continue across tile borders; that is the whole difference between an orchard and a wood.
- **Reeds follow the water and are hashed by the world cell they would stand in.** A line is walked at
  fixed steps, and whether a clump stands at a step on a side comes from the hash of the world cell
  of that place, so it is the same whichever line or direction found it. A clump is dropped near a
  bridge or the path, and inside open water (the end of a ditch runs under a lake).
- **Creeks are a few trees, not a comb.** A marsh drains by a few mouths. The *shore* is the marsh hexes that touch
  open water (with none, the hexes on the rim); a region takes one mouth for every 4.5 tiles of shore (rounded up or
  down by the seed, never fewer than one), spread along the shore and never beside each other. Each mouth grows a
  tree of hexes, a hex taking one parent, so hexes are shared between mouths as drainage basins and every creek
  runs to its own mouth. The tree winds (a creek never turns the same way twice running, never doubles back beside
  an ancestor), forks rarely, and is then pruned at the tips until 0.5 to 0.65 of the region's hexes carry a
  creek (a region of one or two hexes keeps one creek). The trunk and the forks are never pruned. A tree is cut at
  its forks into *reaches*, because a line has one width: trunk 4.5 m (the way from the mouth to the first fork),
  reach 2.5 m, tip 1.4 m, by how much of the basin drains through it, so widths only grow towards the mouth. A
  narrower creek ends at the fork's *joint*, which is a vertex of the wider one. A joint (a fork or a tip) is one
  seeded point in its hex, 2.5 to 7.5 m from the centre in any direction, the same for every reach that meets there;
  a mouth stays at the middle of the shore door. Between joints a creek crosses each door at a seeded point along
  it, keeping its half width and 2 m from the door's ends, and no control point is at a hex centre. A hex the
  lattice runs the creek through nearly straight (opposite doors, or a zigzag whose door middles turn under 15
  degrees) gets one *swing*, a point beside the way across, on the other side from the hex before it: 3 m plus 1.1 m
  for every metre of width (trunk about 8 m, tip about 4.5 m, three quarters to all of it by the hex's hash), never
  nearer than half its width and 2 m to the hex's edge, nor 3 m to its centre. A course that still passes within 2 m
  of a centre is led round it. Nothing in it looks at which way the shore faces. A marsh with neither open water nor
  a rim edge has none, because they would have nowhere to run.
- **The random source is copied, not shared.** `src/random.rs` is the xorshift64* of `atrium-recipe`
  copied in: the workspace deliberately has no random crate, and depending on the recipe crate for
  a random number would tie two unrelated crates together. It adds a stateless cell hash, which the
  scatter, the line axes, the reeds and the warp's noise use.
- **A dark line is drawn only where something is.** The drawing outlines the map's rim and the
  borders that have something standing on them (fence, hedge, reeds, ...); a line-borne chain has
  nothing and is not drawn. Where one ground fades into
  another (pasture into heath) the two fills meet with no line, because a line there read as a
  fence. Each region is stroked in its own fill colour so no hairline shows between two fills.
- **Open water is drawn over the water lines.** The ends of lines that run into a lake or sea are
  extended past the door and then covered by the water, so a line never stops short of a warped shore.
- **The legend has its own column left of the map.** Laid over the map's corner it hid tiles.
- **`TileKind` lives in `kinds/`, not in `api.rs`.** The facade uses the kinds and the kinds never
  use the facade; had the enum been in `api.rs`, the two would have been a module cycle
  (`scripts/dep-cycles.py` reports none now).
- **`Layout::svg` is implemented in `svg/`, not in `layout/`.** For the same reason: the drawing
  uses the layout, so the layout must not name the drawing.
- **Every layer asks one projection where a thing goes, and no layer knows the view.** Separate
  drawing code per view would have meant every layer written twice, and the two would drift: a fix to
  the beach would reach one view and not the other. Instead `View::project(point, height)` is the only place a view exists, a layer says how high its
  things are, and what a view cannot show (the cut faces, standing trees) asks `shows_height`. A test
  holds the top view of three maps to the bytes it had before the tilted view existed, so the
  projection cannot quietly change it. Cost to learn: the group stays `scale(1,-1)` so that coordinates
  are north-up in both views, which is why the tilted maths lifts with a plus.
- **The cut faces are drawn first, before any ground.** They hang south of the rim, so the ground in
  front of them (a southern hex drawn later) covers part of them, and the faces among themselves are
  north to south. Drawn last, a face would be painted over the very land it is the side of.
- **Regions are flat and only their outlines are lifted; there is no height mesh.** A region is
  filled at one place in a tilted drawing: its outline is lifted to the ground's height along it, its
  inside is not. On a slope the fill is a flat sheet between a rising rim. This is cheap and, at the
  real scale of this land (a dike is a couple of metres high, a hex is 29 m across), reads well enough
  with the shading and contours; a mesh would need its triangles drawn in painter's order and is a
  step this prototype has not taken.
  See the known gaps.
- **The vertical scale is the real one.** One metre up is `cos 50 degrees` of a metre of page, the same
  as one metre across is one metre. The soil under the map is 1.5 m below the lowest height and is
  hardly visible, a dike is a thin ridge, the sea dike a line. Exaggerating it would make the picture
  easier to read and untrue; trees at their real height are what makes the tilt read.
- **A short border is a ribbon that comes to a point at both ends, not a rounded or skipped stroke.**
  A border is a stroke centred on its chain with butt ends; where a chain is short (the beach where a
  canal runs into the sea) the square end sticks out sideways over the border beside it and the beach
  looked like a wide block. The brief's idea was to skip a chain shorter than its width, but over 4721
  chains in 159 seeds the shortest was 1.33 times its width, so that would never fire. A solid,
  square-ended border (verge, alders, beach, dike) is now a polygon with a sine profile, 0 wide at both
  ends and full width over `min(width, length / 2)`. Closed chains and dashed or round strokes are
  unchanged.
- **Both shadings round to the nearest, and land's dead zone fades in.** Land used to round down, which left a
  dead zone below a fifth of full shade so that gentle noise on a field was bare, but the first tone then came on
  at a fifth of the cap, an edge. Now the strength is measured from the end of a small dead zone (0.02) and rounded,
  so tones start from nothing; the cost is that a rough field, a wood or a heath, has a faint tone where the
  ground is not flat (the big pick's shading went from 5 058 strips to 5 981). Water rounds so that the deepest
  bed reaches the last step.
- **A perched pool follows the ground at each point of its outline.** Pools were drawn at the ground height of
  their middle. The placement only checks that the outline is within 0.3 m of that height (the scatter skips a pool
  that is not), so on a raised bog the high side floated and the low side sank by up to 0.29 m in the cases
  measured (seeds 1 to 6 on a map with raised bog tiles among bog), a fifth of a metre up the page tilted. The
  outline now takes the ground's height at each of its points (sampled every 2 m like the other lines that lie on
  the ground). The price is that a pool on a slope is drawn as a lifted blob and not a level sheet.
- **A tree's shadow is not drawn when its middle is off the map and is clipped when it crosses the rim.** It lay
  on the background beyond the rim of the tilted view. The decision is `shadow_fate` in `svg/tree.rs` (off the map,
  whole, clipped) and the clip is the same `map-outline` path as the shading's, defined only when a shadow uses it.
- **Text is written outside the flipped group, over everything.** Inside `scale(1,-1)` text is mirrored, and with a
  transform of its own to undo it the position and angle would be a second set of rules. Outside it a label is a
  move and a turn (`translate(x y) rotate(a)`, a in [-90, 90)), placed north up like everything else and turned over
  only when written. They come last so that a tree does not cover a number; the cost is that a number over a wood
  is over the trees (with its halo).
- **Which way water flows is decided by the distance to standing water along the network, and it is wrong where
  that is not how water goes.** The owner asked only for the direction to be recorded, "the rest we can do later in
  shaders", so the rule had to be one that the map already has the data for, and the map has no gradient: the
  water is 0 everywhere inland (see the gaps), so "downhill" says nothing about a ditch. What it does have is where
  the water goes at the end: a lake, the sea, a pond. So each line runs towards its end that is nearer, along the
  network, to standing water; a network that touches none runs to one rim end, its widest line's, and failing
  any rim end to an end the seed picks (`layout/flow`).
  Three things this gets wrong, on purpose and in the open: (1) *No real gradient.* A ditch can flow "uphill"
  between two hills, because all inland water is at one level and the direction comes from the network and not
  from the ground; a stream that runs along a slope runs towards the lake even if the lake is on the high side. The
  direction is plausible on a polder and a marsh, where the real water is nearly level and the outlet decides, and
  it is arbitrary on a map with a stream between two rim ends (`beekdal.map` runs to the south-west at seed 1; a ditch
  across a whole map runs one way for some seeds and the other for others, the test sees both in seeds 1 to 32: the
  seed is a coin). (2) *A rim end is not where water really ends.* The first rule made every rim end of a network an outlet, and on
  `poldermolen.map` the canal then flowed away from its junction both ways and the ditch ran off the map instead of
  into the canal: three outlets, no hierarchy. A rim end is only where the drawing stops, so only one may stand in
  for the outlet, and it is the main channel's (the widest line's): the narrow line runs into the wide one and a channel
  across the map runs one way, which end of it the seed says (the test sees both in seeds 1 to 16). Standing water
  is a real end, so a network that touches it keeps all its standing-water nodes as outlets and never looks at the rim.
  This still ignores the ground: the main channel's rim end is any rim end of it, not the lower one. (3) *A line between two equal outlets is a tie*,
  broken by the seed for that line, the same way every time for the same map and seed. What it cost to
  learn: the first version let any node that ends a line be the seed's outlet, and a chain of two lines then flowed
  *into its own middle*; an outlet picked from the seed must be a free end (one segment reaches it), which makes a
  chain run one way. And an end that lands on the middle of another line (a creek's side branch) is made a node of
  that line, which splits it there, so the branch joins the network where it joins the creek.
- **Inland water runs to the sea, and open water moves (2026-12-10).** The owner saw that a river of lake tiles ran from
  the east rim into the sea with no current, and a ditch beside it ran away from the sea. Two changes, one for the lines and
  one for the lakes. *The lines* (`layout/flow`, above): the sea is the only outlet of a network that reaches it, the
  lakes and ponds on the way are passed through (a lake that shares a shore with the sea is joined to it at a mouth), and
  where a network has no way to the sea but the map has a sea, the candidate rim end or free end nearest the sea as the
  crow flies is the outlet, not one the seed liked. On the start map 30x26 at seed 1 one ditch turned round (the
  rest already ran to the lake or the sea) and the whole drawing differs in its 22 chevrons and nowhere else. *The
  lakes* (`layout/lakes`): a lake that carries water through has a velocity field, solved once in `Layout::new`
  after the surface (the depth is the surface's) and read by `Water::flow`, `flow_at` and so the model, from one
  source. The sea has none and a lake with no outlet stands still, exactly.
  - *The physics, and its size.* Depth-averaged ideal flow: a velocity potential, `speed = -grad(phi)`, and what enters a
    cell leaves it (`depth * grad(phi)` has no divergence), so water runs faster where the river narrows or is shallow and
    slower where it widens, and a bank lets nothing through. 4 m cells on a grid fixed to the world (seven across the
    narrowest river of tiles, 2 700 cells in the start map's river), velocities kept on the faces of the cells (staggered)
    and interpolated linearly, so a 1 m sample shows no step at a cell edge (a test walks 1 cm at a time along 12 lines and
    allows a jump of 0.012 m/s) and a wall face has exactly nothing through it. Conjugate gradients, diagonal as
    preconditioner, to 1e-5. Open water is not turbulent, has no eddies and no separation: ideal flow squeezes through a
    narrow place and speeds round a convex corner of the shore (peaks of 1.5 to 1.7 m/s against a mean of 0.7 on the start
    map's river, and the same at the mouth's corners), which a real river does not do. *Not built*: any friction, a free
    surface, tides, or anything that changes with the rain.
  - *Where water comes in and goes out.* A river comes onto the map at the rim where a lake reaches it, at
    `Bed::inflow_speed` (0.5 m/s, `kinds/lake.rs`), along the way the stretch of rim as a whole faces. It leaves by the sea
    at a mouth (held at phi 0 there), or by the stretch of rim nearest the sea (the seed on a tie or with no sea) when a lake
    with no mouth reaches the rim in two places or more: a river across the map; the other stretches are inlets. Lines that
    end in the lake bring their own discharge, speed times width times depth. A lake with a mouth or a rim outlet is a river's
    and a line that starts in it takes only its own discharge; a lake with neither (a stream in and a stream out,
    on the way to the sea) moves only by what its lines bring and the outflow line takes whatever arrives. The speed of a
    river: the IJssel carries about 300 to 340 m3/s on average (Wikipedia) through a main channel 80 to 120 m wide (Gensen et
    al. 2020, table 1 in Schoonderwoerd 2024, University of Twente), which at an estimated 5 m depth is 0.5 to 0.7 m/s, and
    the design flood runs at 1.4 m/s (the same thesis, 3.4.1); the Overijsselse Vecht, 30 to 50 m3/s on average, has side
    channels designed for 0.5 to 1 m/s at its average winter discharge (memo on the Vechterweerd side channel). **No measured
    mean velocity was found**, and the depth is my estimate; 0.5 m/s is the low end of what these give, one constant, and
    the river of the start map ends up at 0.6 to 1.0 m/s in its narrows because the same discharge goes through less width.
  - *What it cost to learn.* (1) A river crossing a rim edge by edge at 0.5 m/s funnels: a lake that reaches a pointed end of
    the map (three edges facing three ways) took water in from each, 34 m3/s through a river 20 m wide (1.7 m/s). The
    inflow is now along the mean normal of the stretch, a face taking the part of that speed that points through it, so
    a slanted edge carries what its length would (a test sums a staircase over a hex edge). (2) Reading the field as zero
    beyond the cells took the last half cell along every wall to nothing, 6% of the discharge of a river three cells
    wide; along a wall the nearest faces stand for the half cell now. (3) The first rule made a river run through a lake into a
    *stream* (a lake that reaches the rim once and drains by a stream): the stream took 30 m3/s through one cell at 1.5 m/s. A
    stream carries a few tenths of a cubic metre a second, so a river runs only through a lake that can put it down: the
    sea, or the rim. The brief said "inlet when the lake drains to the sea elsewhere"; I read it as by a mouth or the rim and
    not by a line, and a lake that reaches the rim once and drains by a stream has a bank there. (4) 4 m cells leave the
    water at 0.75 m from a slanting shore going partly across it: across the shore it is 22% of the speed there on the start
    map's river (the flow through the whole shore sums to 0.2% of the discharge, as it goes in as much as out). 2 m cells
    would halve it at four times the cost.
  - *Cost* (release): the lakes of the start map 30x26 solve in 7.9 ms (2 700 cells, nearly all of it conjugate gradients
    on a long thin basin: some 300 iterations), 17 ms at 44x36; the graph and the decision with bodies are 0.8 and 2 ms. The
    whole `Layout::new` is 0.111-0.116 s before and 0.116-0.124 s after at 30x26 and 0.262-0.270 s and 0.283-0.286 s at 44x36.
    It would be cheaper with an incomplete-Cholesky or multigrid preconditioner (the iterations go with the length of the
    river in cells), with 8 m cells (about 8 times, a river 6 cells across), or with the lakes solved on several threads;
    none is needed yet.
  - *Known gaps.* Nothing in the drawing shows the direction of a river (the chevrons are on lines only); the wide mouth basin is
    a lake of ideal flow and not an estuary (no tide, no salt); a line that takes water out of a lake takes it through a few
    cells and runs quickly there; a lake joined to a river only by a ditch is not fed by it; and a lake in a
    system with a sea that reaches it by a pond is crossed by the straight distance, not through water.
- **A river's bed runs on through its mouth: the border between a lake and the sea is no shore (2026-12-10).** The app
  showed a pale band straight across the mouth of the start map's river, and the owner's picture of what he wants
  (`docs/sketches/river-mouth-tiles.png`) has the water flow through "continuously", not "like a cut". The bed was a
  distance to the nearest chain of the water's own ground, and the chain where the lake meets the sea is a chain of both
  grounds, so on each side of it the water was shallow towards a shore that is not one: 0 on the border, 0.35 m 5 m
  towards the sea and 0.91 m 5 m towards the river (seed 1), in a mouth 140 m wide with a bed of 1.5 to 2.5 m on either
  side. It was also what made the river speed up through the mouth, because the same water went through a shallow
  place (0.75 m/s 2 m inside the border, against 0.2 m/s 10 m in).
  - *The rule* (`layout/height/bed.rs`). On a map that has a mouth, the depth of open water is its distance to land: the
    nearest chain with open water on one side only, for the lake and the sea alike. A mouth chain (open water on both
    sides) is no shore, in the bed, in `Surface::depth` and so in everything that reads the depth. A map with no
    mouth is read exactly as before, to the last bit (`NO_MOUTH` in `layout/tests/mouth.rs` holds the hash of the heights
    of three such maps, taken before the change).
  - *The join.* A lake bed (slope 0.2, deepest 1.5) and the sea's (0.08, 2.5 at the time; now 0.02 then 0.01 to 2.5) differ, and a step from one to the
    other at the border would be the bar again as a cliff. So within 30 m (`JOIN`) of the border, on either side, the depth is
    a mix of the two beds, each read at the same distance from land: `(1 - share) * own + share * other`, where `share =
    0.5 * (1 - smoothstep(0, 30, distance to the border))`. On the border it is half of each, whichever side you are on, so
    there is no step; the share has no slope at the border or at 30 m, so there is no corner at either; from 30 m out the
    bed is its kind's own. Where the land is far (the middle of a mouth: 66 m from land on seed 1), the depth runs from the sea's
    2.5 m, 30 m out, to 2.0 m on the border to the river's 1.5 m, 30 m in; near a bank it is shallow at either side of the
    border and rises together. 30 m is a quarter of the mouth and a few tiles' worth of corner: wide enough
    to read as one stretch of water, narrow enough that the sea and the river are their own beds at either end. It is a
    choice, not a measurement.
  - *What reads it.* The tint's scale is the kind's deepest bed, so across a mouth it is the same mix
    (`Surface::deepest_at`), or the tint would step down where the lake's 1.5 m was read against the sea's 2.5 m and the pale
    band would be back as a tone. The contours, the shading, `Water::depth`, the relief and the soil under the water read
    the height, so they follow. The lakes' basin reads the height too: its depth at the mouth is 2 m and not
    nothing, so the river passes through the mouth at 0.2 m/s and the corner jets are 0.57 m/s at the most 3 to 10 m inside
    the border (1.00 before). The discharge is unchanged (the three sections still agree within 4%).
  - *What still marks the border between the lake and the sea in the drawing, on purpose.* (1) The sea has its wave
    pattern and the lake has none, and the pattern stops at the border; (2) the two kinds have their own base fill
    (`#7fa6a8` and `#8fb0ad`), so the tone steps there; (3) the hex lines of the lattice cross it, as they cross
    everything; (4) a depth contour crosses the join where the depth passes a contour's level (a contour is a line of equal
    depth, not a border). There is no shore chain drawn on a mouth (a mouth chain's border is `Border::Fade`, which draws nothing:
    `border_drawing` is `None` for it), and the sea has no edge line. Taking out the pattern's edge or blending the fills was asked for by no one and is not
    done: it is a drawing choice, and the next thing to look at in the app.
  - *What it cost to learn.* A lake bed and a sea bed cannot share one distance without a join: at 66 m from land they are
    1.5 and 2.5, so taking the lake out of the sea's shore and the sea out of the lake's would have left a step of a metre
    on the border, the bar as a cliff. The brute-force depth test (`the_nearest_chain_of_a_ground_...`) had to learn that the
    distance of open water on a map with a mouth is to land. And the sea's height has a foredune's lift near its shore, so
    a comparison of the bed before and after cannot be read off the height there: the test for maps with no mouth compares
    hashes taken before the change.
  - *Known gaps.* The join is 30 m and symmetric; a mouth narrower than 60 m has the beds mixed over the whole of it
    and the depth there is the sea's and lake's mix at once; a river that joins the sea not at a straight border but round
    a spit has several mouth chains, each joined the same way (no map has one yet).
- **A river keeps a channel through its mouth to the sea (2026-12-13).** The beds are made for high water, and across a
  mouth the bed is the two kinds' mixed, read from the land on either side: on seed 1 it is 0.9 m deep across the middle
  of the mouth with a bar of 0 m on the river's side, and the sea's bed stays under the tide's 1.4 m range for 100 m out.
  So when the app's tide went out, the mouth fell dry and the river stopped at a wall of sand (Pascal: "this is weird
  river stops ?"). A real river keeps its water running to the sea in a channel (a geul) it scours deeper than the flats
  round it; natural mouths with no ships to dredge for are 2 to 10 m deep, with deep channels beside banks that fall dry
  at low water (Pascal's note).
  - *The rule: the water shapes its bed, in rounds* (`layout/height/scour.rs`; Pascal: "erosion and calculate flow of
    water", "we know the m3/s", "build the loop"). The sea's bed is mixed into the river's for `RIVER_JOIN` 150 m up
    (`bed.rs`), and the tide reaches `TIDE_REACH` 250 m up, its share falling to nothing along a smoothstep. On a grid of
    4 m round the mouth, five rounds: the lake's flow is solved at low water on the bed as it is, and each cell of the
    river the tide reaches moves half way to its depth for that flow, below low water by its flow per metre of width over
    1 m/s, the speed at which a tidal channel in sand neither grows nor fills (Escoffier 1940; O'Brien 1969). Where the
    water carries under 0.05 to 0.2 m2/s it does not dig, and the sand settles to a flat a quarter of the tide's fall
    above low water, which dries. The change is smoothed once over the cells round each, and the row of the sea along
    the border is given the river's depth beside it. Then out over the sea's sand (`drainage.rs`): the river's water,
    where its low-water flow crosses the border, with the ebb of the tide's prism up the river (pi times the prism over
    the M2 period, 12.42 h), each stream's discharge, and each cell of sand's own ebb run down the bed to the sea along a
    priority flood (Barnes, Lehman and Mulla 2014), and each channel is as big as what it carries at 1 m/s, eight times as
    wide as deep, with sides of 1 in 5. On seed 1 the river brings 35 m3/s and the tide 1 m3/s; one channel about 17 m
    across its floor comes out of the river round the north of the big bank into the sea, and the rest of the mouth
    dries to flats at low water.
  - *Decisions that look wrong and are right.*
    - *The flow that shapes the bed is solved at low water, with friction; the map's flow at high water, without.* At
      high water the drawn river is far wider than its water needs, and the flow fills it as an even sheet: it shaped
      nothing (tried first, by rounds of up to 15, until the river side silted dry or went blocky). At low water most of
      the bed is above the water, and the river must go through it.
    - *A dry cell carries a film that thins the higher it lies* (`lakes::film`, a softplus of 0.1 m), not a fixed 5 cm.
      With every dry cell alike the river was pushed through all of them, scoured them all to the low-water line, and
      left a 4 cm sheet across the whole mouth. With the film the river keeps to the lowest of the bed as made (its
      thalweg), and that grows into its channel. With the bed holding shallow water back (Manning 1891, speed as the
      depth to the two thirds; `lakes/solve.rs`) a deeper cell draws more flow, which is what makes a channel grow.
    - *Digging is gated by the flow per metre, not by speed.* A film runs fast and carries nothing; gated by speed every
      film dug down to the low-water line.
    - *A hollow that the water does not run through keeps its water at low tide.* Water the tide leaves behind, not a
      fault (Pascal: it makes sense, and both kinds of mui are valid: this one, and the deeper channel through the surf,
      across the beach, through which the water runs back to the sea, known for its dangerous current). Two are left on
      the start map, by the shore south-east of the big bank and beside the marsh creek's groove.
    - *A channel over the sea's sand is no deeper below the sand than its water is deep.* The marsh creek's channel was
      cut down past low water, a straight trench 20 m wide across the surf that bent the waves' rows (the surf phase
      test found it); now it is a groove.
    - *No slope limit on the shaped bed.* Slumping each cell to at most 1 in 5 of its neighbours widened every channel by
      15 m a side and flooded the flats north of the banks; the smoothing over one ring of cells is enough. The bed's
      sides reach about 1 in 2 at the worst of the start maps (the tests allow that, gentler than the 30 degrees sand
      stands at under water).
    - *The ebb is sized from the prism, the river from its solved flow; the sea side gets them from the low-water solve.*
      The flow is conserved, so the low-water solve's crossing is the river's discharge; using the high-water solve for
      it meant solving the map's flow before the sea's channels were carved, and the flow and the bed disagreed by 20 %
      across the bars.
    - *A channel's water stays in it when the tide goes out* (Pascal, 2026-12-13: "make the stream's groove hold water
      at low tide"). Each stretch of channel keeps how deep its own water stands on its floor, `deep`, the depth it was
      sized by, and `Water::fall_at_most` tells the app how far below high water the water falls at most there: its
      floor less that depth, and the tide's whole range everywhere else. Only the sea's samples get it: the river's lake
      has its own level. On the start map 513 samples above low water hold water at low tide, from under a millimetre at
      a groove's edge to 0.84 m in the river's channel where it shoals onto the sand.
    - *A channel's floor slopes from one cell to the next; it is no row of level floors.* Each stretch had one floor
      below high water, so a groove down a beach of 1 in 50 was a stair of 4 m treads 8 cm high, and its sides, cut at
      1 in 5 into the rising sand, swelled at the top of each tread: once water stood in it, its edge was a row of beads.
      The carved bed is kept in cells of a metre, not two, as the 2 m cells left a zigzag on a groove 3 m wide (20 ms the
      carving, 1.6 ms more).
  - *What it cost.* About 246 ms a layout (seven solves of the lakes, about 24 ms each, and the carving), on every layout
    that changes the water; a drawn way does not run it. Tests that held the beds to their profiles leave the shaped bed
    out by name (`Surface::in_a_channel`, `Surface::scoured`), with the slopes they allow and the measured worst written
    in. The drawing of the start map changed (the depth tint and contours), with its new fingerprint and this reason.
  - *Known gaps.* The rounds are five of half the way, by eye. The shaped bed is on 4 m cells, coarse for a channel 17 m
    across. The water a groove keeps at low tide is level with its floor less its depth, not solved: it does not know
    where the groove ends in a pool, and is not drawn running faster as the groove steepens.
- **A sandy beach has a bar, a trough and muis (2026-12-13).** Pascal, with a photograph: "the ones that can be across
  the beach … that's what were missing still": a mui is a deeper channel through the surf, across the beach, through
  which the water runs back to the sea, and the trough behind the bar keeps water like a pool at low tide.
  - *The rule* (`height/beach.rs`). On the sea's bed off a shore of sand, between high and low water, a bar along the
    shore with its trough landward: one wave of `sin(2 pi x) sin(pi x)` from a fifth of the way to low water to just
    short of it, scaled so the crest stands 0.75 m above the trough's bottom, the slip-face bars' 0.5 to 0.75 m
    (Masselink, Kroon and Davidson-Arnott 2006: an intertidal bar is rarely more than a metre). The crest dries at low
    water. The trough is what a Dutch beach calls a zwin: it runs along the shore, and a mui runs square to it, out to
    sea (Pascal). A beach is not barred all along: the shore is walked in stretches with a bar, 300 to 1200 m, and
    stretches of plain beach with none, 150 to 500 m, the bar fading over 120 m at their ends (`BAR_STRETCH`,
    `PLAIN_STRETCH`, by eye; about 70 % of a long beach has a bar). Along a stretch with a bar, every 120 to 300 m,
    each gap drawn from the seed, is a place a mui may be, and the seed says what is there (`BarState::chances`, by eye: no
    study gives a share): an open mui seven times in ten, a filled one in seven times in fifty (a shallow dip across
    the bar, 0.2 of the channel, too high for the trough's water to run out at low tide), and none in the rest. So an
    open mui comes about every 600 m of beach, irregularly, and every 250 to 300 m where there is a bar. Pascal: a mui
    at every place, every 90 to 210 m along a bar all along, read as "too many muis", "there should be parts that are
    just beach"; and from a summary he gave (no source named), 10 to 30 muis of 15 to 30 m on 10 km, every 200 to 500
    m on average, with long stretches with none. The Argus studies found them closer, 243 m on average at Noordwijk
    over 15 months, irregular, most open and some filling as the tide fell (Quartel 2009), and 131 m (Joosse 2021).
    An open mui cuts the bar: 20 m across, with sides of 8 m, its floor the depth of its water (0.15 m) below a level that is the sill's
    (0.9 m below high water) as far as the crest and falls from there to low water (Dutch Argus studies: intertidal
    rips 131 and 243 m apart on average, irregular). At low tide the trough keeps its water up to the sill, or, where the bar fades out,
    up to its crest, which sinks with it, so the pool ends of itself
    (`Water::fall_at_most`), a pool of up to about 0.25 m, and the mui a stream out through the bar; the channels the
    water carves over the sand (`drainage.rs`) run along the trough to the mui, as a runnel does. No bar within 100 m
    of a river's mouth, which has its own flats, none where the nearest shore is not sand, and none round an island
    whose shore is under 2 km (about 600 m across; by eye): a bar and its rips are a long beach's, and round a small
    island the waves bend in and meet behind it (Pascal, with a picture of an islet ringed by a bar and a mui).
  - *The current is solved, not drawn* (`height/circulation.rs`, `Layout::sea_flow`; Pascal: the white water at a mui
    "should be part of the simulation", after a first round that laid a current along the trough by hand). The waves
    drive it: where they break they give up their momentum and push the water shoreward, hard over the bar and less
    in a mui, which is deeper, so the water piles up behind the bar and goes back to sea along the trough and out
    through the mui. The steady, depth-averaged balance of the nearshore (Longuet-Higgins 1970; Bowen 1969 for rips
    over an uneven bed): the waves' push is their loss of energy flux over their speed, shoreward (Dingemans, Radder
    and De Vriend 1987), their flux g H^2 c / 8 kept until the wave is 0.78 of the depth and then held at that, none
    across dry sand; the bed holds the current back by c_f sqrt((2/pi u_m)^2 + u^2), c_f 0.01 (Longuet-Higgins's),
    u_m the waves' orbital speed; the set-up counts in the depth (Bowen et al. 1968); no water is made or lost. Solved
    for the set-up by conjugate gradients on cells of 4 m, five times over as the friction follows the current (the
    speed it is taken at is the geometric mean of the last two, or it swings between too fast and too slow), out to
    2.6 times the way to low water; the sea beyond, the map's rim and a shore that is no beach hold the set-up at 0.
    On the start map, waves of a significant height of a metre square to the shore at 0.2 m below high water:
    over the bar 0.2 to 0.5 m/s shoreward, in the trough 0.4 to 0.8 m/s to the mui from both sides, out through it
    1 to 2 m/s, set-up 0.24 m.
  - *Solved in parts, for the consumer's tide and sea* (`SeaCurrent`, `Water::sea_current`; Pascal 2026-12-18: the
    current "with the wind and the tide", "Tide, height, angle"). A layout knows no wind and no time, so the
    current is solved for waves of `CURRENT_WAVE_HEIGHT` (1 m) square to the shore at three tides (`CurrentTides`:
    high water, and a half and three quarters of the way down to where the bar's crest dries; 0, 0.21 and 0.31 m
    on the usual beach, on a core each), and at four (high water, the last of those, a third of the way on from
    the crest's drying to low water, and low water) the current along the shore of waves at an angle, in two
    parts linear in the waves' way: a wave at an angle pushes the water along the shore
    by its push times the sine of its angle, which as it shallows goes as its speed (Snell), so the push is the sine
    in deep water, a sum of the waves' way east and north, times the push of the square wave times sqrt(g d) over
    their speed in deep water. With the friction held at the square wave's (as Longuet-Higgins 1970 takes it) each
    part is linear in its push and is solved once; the consumer adds them for its waves (the map app:
    `sea_current.rs`, which also lets the friction go with the current that comes out, and scales the whole by the
    waves' height). On the straight test beach waves of 6 s from 45 degrees drive the water along the bar at 1.2 to
    1.6 m/s with the square wave's friction at the middle tide, 0.03 to 0.05 out past the breakers. Each tide's
    angled parts are solved with its own waves and friction, because the jet along the bar moves out as the tide
    falls and the waves break further out: 55 m out (the bar's landward side) 1.8 m/s at high water and 1.0 at
    0.3 m, 65 m out (its seaward side) 0.4 and 1.7, so the middle tide's at every tide, as it was first, was a third
    off at high water. And it runs at every tide down to low water, where first the beach had no current once the
    bar dried: it needs no water over the bar, as it runs where the waves break, at 0.7 m on the bar's seaward
    side (1.2 m/s 65 m out) and at low water out on the beach's slope (0.15 to 0.35 from 90 to 160 m out), none on
    the dry bar (2026-12-18, measured). Below the bar's crest the square current, which is left out there, holds
    nothing of it back. The domain reaches 2.6 of the way to the low-water line, past where waves of a metre
    start to break at low water (about 2.2 of it). Below the last of its tides the square current fades to
    nothing by where the bar's crest dries, `CurrentTides::gone`: solved with the crest dry it ran in through the mui and not out, as the solve carries no
    water over dry sand, and the swash that feeds a rip over an awash bar is not in it. The rip out through a mui
    runs 1.2 m/s at high water and 1.0 at the two lower tides on the test beach: a metre's sea breaks over the bar
    all that time. The tides follow the crest the days since a storm leave (`BarState::crest_fall`: 0.42 m below
    high water on the usual beach, 0.65 just after a storm, the bar further out and lower, 0.55 welded): fixed at
    the usual beach's, a bar after a storm lost its rips while it was still covered. A map's pieces say them
    (`Pieces::current_tides`), for the consumer to put the current together between. A piece's water holds the
    parts only where it has any (most pieces have none). 31 ms the
    three tides and the two angles of the test beach of the map app's bench, the first time a piece's water asks
    (27 ms on the start map with the angles of four tides, as with the middle one's: the five tides and eight
    angles run side by side);
    kept after an edit that leaves the beach's bed as it was.
    Known gaps: a sea of another height breaks elsewhere than the solved one, which the consumer takes in only as
    how much of it breaks over the crest (the map app's `sea_current.rs`), so a small sea's current along the shore
    stays where a metre's runs; the foam carried upstream (`Water::upstream`) is followed back along the square
    current; below the bar's crest only the current along the shore is solved, so waves square to the shore drive
    none there (the set-up's rips run backwards over a dry crest, see `CurrentTides::gone`).
  - *Each sample says how shallow the bed was upstream* (`Water::upstream`, `UPSTREAM_AGES`): the current followed back
    from 15 to 35 and from 35 to 60 s ago, the shallowest bed at high water in each. The map app finds from it how much
    of the waves broke there at its tide and sea, and so how much foam the current carries past the bar.
  - *The beach posts* (`Pieces::landmarks`, `LandmarkKind::BeachPost`; Pascal: "can we add the strandpalen?", with Rijkswaterstaat's maps of the
    numbered posts on Texel and Ameland). A post about every 250 m along a beach of sand, the spacing of
    the posts between the main ones a kilometre apart (Rijkswaterstaat, Kustlijnkaarten 2024), all drawn as the main
    one: a post a kilometre was one or two on a map of a few kilometres, and every 250 m is not wrong (Pascal). As
    many as a shore's length is 250 m, rounded, evenly along it (a map's beach is cut into shores by a river's
    mouth and the map's edge, and a post a kilometre from a place the seed picked left the 70 by 70 start map's
    584 m shore with none), 12 m up the beach from the high-water line (by eye: on the dry
    beach, short of the dune's foot), none within 100 m of a river's mouth, none where the ground there is not 0.2 m
    above high water (a narrow beach), and none round a small island. Round a closed shore from a place the seed
    picks: spaced from a start without rounding, the last stood 120 m from the first. The posts are not numbered. The `map` tool lists
    where each stands (`landmarks`).
  - *Groynes, of stone or of poles* (`beach.rs`, `groyned`; Pascal 2026-12-18: "Generator, regular", and "netherlands
    has 2 kinds wood poles and stone", with photographs). A groyne halfway between every two beach posts of a shore
    of sand, so about every 250 m (the Holland coast's are about 200 m long and 200 m apart, a TU Delft study of
    them), 200 m out from the high-water line, square to the shore's way over 40 m each side: square to one short
    segment of the wiggly high-water line, the first ran out aslant. Built only out into open sea: its head
    150 m from every shore and its middle 75 m (`GROYNE_OPEN`); one placed where the bench's sea bay turns ran
    200 m across the bay along its other shore. None within 100 m of a river's mouth. Each has an open mui
    beside it (`MUI_BESIDE`, 25 m along the shore, on a side the shore's hash picks for all its groynes), and
    the muis by chance keep 70 m from it. A groyne of either kind holds the sand the waves drive along the
    shore: the trough behind the bar is filled to the beach's own slope within 15 m of it, less and less out to
    40 m (`GROYNE_HOLDS`), so at low tide the trough's water stands clear of it (Pascal: "The water probably
    wouldn't go to that point", of the trough's water running up to the stones on both sides). The mui's side is
    where the sand ends, so it drains the trough right beside it; with its middle at 50 m it drew little water,
    and the rip ran out along the groyne instead. A shore's groynes are all of one kind, which the shore's hash picks,
    half and half (`POLES_SHARE`): stone along the Holland coast, poles in Zeeland and on the islands, and a
    stretch of real coast is all one or the other. *Stone* is part of the sea's bed: a crest 4 m across (6 m read as a broad road of stones) 0.05 m under
    high water all along it (`GROYNE_TOP`), its sides 1 in 2 down to the bed, so the waves break on it and the
    current goes round it; and a heap of boulders on the crest (`LandmarkKind::GroyneStones`). The crest is that
    high so the boulders stand out of the water at every tide: the map app draws the sea as a sheet at high water
    and hides what is under it, so a crest a metre over the bed, as first built, showed its stones only painted
    flat at low tide (Pascal: "Looks like paving", "Should be 3D"). A real groyne's head is often under high water;
    this one is not. Just under high water and not at it: at its level the map app read the crest as no water at
    all and drew the drawing's sea. `Grounds::groyne_stones` says how much of each sample its painted sides are, out
    to 5 m from its middle (`GROYNE_STONES_OUT`), a share so that the map app's coarse far meshes did not step its
    edge. *Poles* leave the bed as it is. Both are landmarks one for every 10 m stretch (`GROYNE_SECTION_METRES`), from 20 m up the dry beach
    (`GROYNE_INLAND`, as in Pascal's photographs a groyne starts on the beach, not at the water's edge) out to its head,
    every other one turned round, each with the bed under it (`Landmark::bed`, the level at its middle and its rise
    along it from the relief at its two ends), since in the sea the map app's drawn ground is the high-water sheet,
    not where they stand. Heights and widths are by eye: no source for a crest's height was found. Known gap: a groyne on a stretch of plain beach has its mui, but a
    mui only cuts a bar, so there it is no channel.
  - *A zwin and its slufter: a marsh painted through the dunes to the sea* (`beach.rs`, `Zwin`; `height/mod.rs`,
    `outlets`; `land.rs`, `rounded_off`; `slufter.rs`; Pascal 2026-12-18: "Paint marsh", as De Slufter on Texel,
    then "Slufter does fill with sea water also it's mostly sand", then photographs and a map of it: a sand
    plain by the mouth, salt meadow purple with sea lavender beyond). There is no tool for it: a gap of marsh
    tiles painted through the sand from the marsh behind to the sea is one, and the marsh's own creeks
    (`layout/creeks`) already gather to one that comes out through it. A creek's end that has the sea 8 m ahead
    of it, within 90 m of a sandy shore (`ZWIN_SAND`; a creek on a coast of mud runs out on its own bed), out of
    a marsh whose shore on open water is no longer than 150 m (`ZWIN_MOUTH`, five hexes, by eye), is an outlet.
    A marsh open to the sea or a river's mouth along a longer shore is a salt marsh on the coast (kwelder), not a
    basin behind the dunes: the start map's marsh lies along its river's mouth, and without that rule it became a
    slufter. Painting the gap's seaward half as sea gives the funnel of beach De Slufter has at its mouth.
    - *Its channel runs on to past low water.* Its size is the creek's tidal prism, the marsh's area times
      `ZWIN_FLOODED` (0.3 m, by eye: how deep the tide stands on the marsh on average) shared among the marsh's
      outlets, through the rule the river's mouth has (`drainage.rs`): the peak ebb pi P / T scoured to
      `SCOURING_SPEED`, its floor `WIDE_FOR_DEEP` times as wide as it is deep. The test map's marsh gives a
      channel 0.66 m deep and 5.3 m across. Its course is walked from the creek's end in steps of 4 m
      (`ZWIN_STEP`), each to the one of the ways within a quarter turn of the last that ends farthest from the
      shore and still in the sea, less 0.1 m for every twelfth of a half turn (`ZWIN_TURNING`, by eye), until it
      is past the low-water line: the way the water drains at low tide. Square to the shore it ran into an
      inlet's side when the gap's seaward half was painted sea; following the slope of the distance alone turned
      it back inland, where the distance rises too. Its floor shoals out past low water, its sides are the
      steepest a channel has, and in it the water at low tide stands at the beach's level there, so it keeps
      water down to the sea. Its course is a mouth to the bar, the groynes, the muis and the posts, which keep
      clear of it as of a river's.
    - *It winds and flares out over the beach* (Pascal 2026-12-18, from the list: "straight-sided and of one width,
      does not meander"; his aerial photograph of De Slufter's mouth). From where it comes out its course is moved
      from side to side in bends 12 of its widths long (a channel's usual 10 to 14, Leopold and Wolman's meander
      wavelength), 1.2 widths either way (less than a river's 2 to 3, as the beach's slope keeps it heading out; by
      eye), which side first a hash of the seed and where it comes out picks, the bends beginning over the first
      half bend and no point moved out of the sea (`wound`, `ZWIN_BEND_*`). Its floor is 3 times as wide at the
      low-water line as where it comes out and as much shallower, the same water through it, as it spreads to the
      lobe of sand its ebb drops past it (`ZWIN_FAN`, by eye). Its notes reach over its whole course and its
      marsh, so an edit there lays it again.
    - *The dunes round off into the gap.* A gap cut through the foredune had walls of 1 in 2 (the border's 14 m
      reach). Land other than the marsh rises from a slufter's edge no steeper than 1 in 4 (`ZWIN_DUNE_SLOPE`, a
      grown-over dune's slope; by eye), so the dunes fall to the gap in a long round shoulder, and all along the
      slufter's edge, up to 100 m out (`ZWIN_DUNES`). The slufter's floor takes no hill. It was so only within
      200 m of the mouth, and the floor took the hills of the raised dunes beside it, which reach over their
      border: on a slufter painted into the 70 by 70 start map the floor stood 8.75 m up beside dunes rounded down
      to 2 m, a wall along the edge away from the mouth (Pascal 2026-12-19: "these is a bug!"). A test finds a
      step anywhere along a slufter's edge (7 m in a metre before, under 1 now, the most at a corner where three
      grounds meet).
    - *The marsh behind it is a slufter.* Its floor lies about high water, from 0.3 m under it where the zwin
      comes out to 0.4 m over it 200 m in, with hollows and higher ground of 0.25 m either way at 30 m
      (`slufter.rs`, by eye: De Slufter's meadow is 0.9 to 1.8 m over NAP on its map, about high water and up to
      a metre over it, and it fills completely only in a north-westerly storm at a spring tide, texel.net; the
      app has no spring tides, so its ordinary tide comes in over the lowest of it, about one sample in twenty).
      Where it lies under high water its water is the sea's (`WaterKind::Slufter`): it comes in at high tide and
      is gone at low tide (all the tide reaches it, and it falls to the bottom), and it lies still, as the waves
      break on the sand of its mouth; as the sea's water it had the sea's swell, which came in through the gap
      and broke on the flats. The drawing fills it with the sea's own colour cell by cell (`shading.rs`,
      `Tone::Sea`), so a consumer that paints its water where the drawing has water paints it there. Within 110 m
      of where the zwin comes out, fading to none by 130 m, it is the sea's bare sand (`SAND_ALL`, `SAND_NONE`:
      De Slufter's sand plain is a fifth of its length, which on a map of hexes was a strip), and it is washed
      in along the main channel as a tongue, 22 m either side of it and fading by 32 m, out to 250 m from the
      mouth and none by 350 m (`BANK_*`, `REACH_*`, as on Pascal's map of De Slufter). Each of those distances
      is moved by up to 30 m either way by a noise of 40 m and one of a third of that (`RAGGED`), so the sand's
      edge is ragged, as the banks on the map are; with a fade of 60 m and no noise it was a smooth ring. The main channel is the
      creek that comes out and, up from it at every join, the creek that drains the most, by the length of
      creek above it (`slufter::channels`): the creeks' widths do not tell it, as all but the one that comes
      out are as wide, and sand along every creek, some 40 m apart, covered the whole meadow. Beyond, salt
      meadow, grazed and with no reed, and in drifts 45 m across over about a third of it sea lavender in flower
      (`LAVENDER_*`; July and August, drawn in flower by choice, as the heather is). The region is drawn with a
      pasture's fill and no marsh pattern, the sand plain over it in the sand's fill and the drifts in a lilac
      at most 0.55 over the green (`Tone::Sand`, `Tone::Lavender`, in place of the land's shading in their
      cells: the floor is all but flat), its shore on the sea as a beach's and not a marsh's mud, and no reed
      grows on it (`scatter/reeds.rs`); `Grounds::salt_marsh` tells the map app the floor's share of sand and of
      sea lavender. A marsh that is a slufter is found by asking the region a point is in (`Locator::region`),
      only within the box round a zwin's marsh.
    - *Why the channel is carved here and not by the water.* The river's mouth gets its channels from the water's
      rounds (`drainage.rs`, `scour.rs`), which run only on a map with a river's mouth. A zwin's channel is one line
      whose size the prism gives, so it is laid analytically, as the muis are.
    The start map has none, and its drawing is what it was. Finding zwins is part of the surface step (2.5 ms on
    the start map); a slufter costs its pieces about 30 ms on the test map (153 ms for 36 pieces), the region of
    every sample of its box asked again. Known gaps: the channel does not move with the storms; the slufter's water stands at high water's level
    over the whole of it at once, and comes in only by the tide's level, not along its creeks first (in a basin of
    a few hundred metres the tide's lag would be minutes; the creeks, lowest, fill first as it is).
  - *Where the tide and the salt reach: salt meadow, oaks to the water, and the tide up a creek* (`height/tidal.rs`,
    `height/shelter.rs`; `scatter/reeds.rs`, `scatter/trees.rs`, `scatter/water.rs`, `species.rs`, `water.rs`,
    `grounds.rs`, `svg/layers.rs`; the coordinator's briefs of 2026-12-19 from Pascal's sketch
    `cornwall-tidal-creek-wide.png`, a Helford creek; figures in `docs/cornwall-coast-figures.md`, sections 8 and 9).
    **The salt decides, not the tide.** The tide rises and falls a long way up a river whose water is fresh: the
    Dutch tidal rivers are lined with reed and willow, and common reed grows up the Fal. What keeps reed and alders
    away, makes a marsh a salt marsh and lets an oak wood come down to the water is the sea's water. The first
    version keyed all of it to the tide's reach (a shore where the tide fell a tenth of a metre or more): it took
    5,170 of the 53,992 clumps of reed of the 36 start maps and the big pick, some 3,000 of them along tidal rivers
    whose water is fresh, and made 12,973 of their 137,785 trees a low oak wood along those rivers. Keyed to the
    salt it takes 2,190 clumps (2,144 on salt marshes, 44 up streams, 2 on the sea's shore) and changes 534 trees,
    each lower, by a sheltered sea (233 of them in the big pick), with 6 gone and 12 new.
    - *The tide* is as it was: a shore is tidal where the tide falls at least `TIDAL_FROM` of its range (0.07, by
      eye): every shore of the sea, and a river's up from its mouth as far as the tide comes
      (`bed::Mouth::tide_share`). It runs up a stream or a marsh's creek from where it ends in tidal water
      (`Tidal::line_ends`: in it, within 3 m of a tidal shore, or at a fork of a line the tide runs up), its share
      less the farther up along a smoothstep, to none `TIDE_REACH` (250 m) from that end, by straight distance. As
      the tide falls the line's water falls with it to `TRICKLE` (0.1 m, by eye) over its channel's floor, and its
      banks lie bare (`Water::fall_at_most`). A ditch and a canal take none: they meet tidal water through a sluice
      or a lock that keeps the tide out.
    - *The salt*: a shore of the sea is salt (`Surface::is_a_salt_shore`), a river's is not: the share of the sea's
      water across a mouth is a half on its border and less up the river (`bed.rs`'s mix of the two beds; the map
      app's `MOUTH_BLEND_METRES`). Up a stream or a creek the sea's water comes from where it ends in the sea or on
      its shore, as the tide does, and the line is salt as far as that share is `SALT_FROM` (a half) or more, 125 m
      up (`Surface::line_salt_share`).
    - *A marsh on a salt shore is a salt marsh* (`Surface::is_a_salt_marsh`): salt meadow, no reed, mud below it at
      low tide, as a slufter's meadow but with none of the sea's sand (`Grounds::salt_marsh`, `SaltMarshFloor`). It is
      drawn with a pasture's fill and no marsh pattern, as a slufter is. A marsh up a tidal river is a reed marsh.
    - *No reed and no alders in the sea's water*: no reed on a salt marsh, within a metre of a salt shore
      (`FROM_THE_SALT`, by eye) or up a line as far as it is salt; no border of alders drawn on a salt shore. Up a
      tidal river both stay, with mud uncovered below them at low tide.
    - *How sheltered a shore of the sea is* (`height/shelter.rs`). A wood comes down to the water of a ria's creek and
      keeps back from an open coast, so the generator needs a shelter of its own, of the map and not of the wind (the
      map app's `shelter.rs` is of the wind of the moment, for the waves drawn now). The UK's Marine Nature
      Conservation Review grades a shore's exposure by its fetch (Hiscock 1996, as the MarLIN glossary gives it):
      "extremely sheltered" is a fully enclosed coast with a fetch of up to about 3 km, "ultra sheltered" one of tens
      to a few hundred metres. On a map a few hundred metres across the fetch to the rim is what there is to ask, and
      the sea goes on past the rim, so a place 2 m off the shore is asked in 32 ways round whether the water runs from
      it to the rim or 1 km (`OPEN_FETCH`, a third of the 3 km) without meeting land; it is sheltered when fewer than
      4 of the 32 do (`SHELTERED_BELOW`, a window of 45 degrees, by eye: "fully enclosed" with a narrow window). It is
      asked every 10 m along each shore of the sea (`SHELTER_EVERY`), the ways from the one facing the water outwards,
      and the asking stops at the fourth open way, so an open coast is answered after four. A ria with a narrow mouth
      sees the open sea only through it, and its shores by the mouth are exposed.
    - *A wood on a sheltered shore comes down to the water.* The row of the wood's cells along it is drawn to the lip
      of the bank (`to_the_lip`), its trunk between 1 m from the high-water line (`TRUNK_CLEARANCE_AT_THE_TIDE`, by
      eye) and half its crown further in, so its crown hangs over the water by half its radius less a metre at the
      least; the rest keeps its crowns back as from any water, and on an exposed shore every wood keeps back, the
      waves and the salt wind keeping it behind its beach or its cliff. The edge has no scrub: Rackham, *The Ancient
      Woods of the Helford River* (2019), "the canopy sweeps down to high water", and the last trees at the creek
      heads "hang horizontally for forty feet over the water". On the bench's ria crowns are over at least three in
      five places along its sheltered wooded shores. A wood comes down only to a stretch it is on
      (`Surface::distance_to_a_wood_s_sheltered_shore`): one behind a chalk or slate cliff, a beach or a marsh on a
      sheltered shore keeps back as from any water (`a_wood_behind_a_cliff_on_a_sheltered_shore_...`, the ria with a
      slate and a chalk cliff in it: no crown over the cliffs' sea shore). The cliff's shore is a sheltered salt shore
      all the same, so the bed below it is mud.
    - *Near a sheltered wooded shore a wood is a low oak wood* (`Species::of_a_creek_wood`): within 60 m all its trees,
      fading to none by 120 m (`CREEK_WOOD`, by eye: four hexes), are drawn from 9 parts oak to 1 of ash, tree by tree
      on a hash, and as tall as 0.65 of the wood's (`CREEK_WOOD_HEIGHT`, by eye: old coppice).
    - *A strand under the wood* (`Surface::strand`, `Grounds::strand`): along a sheltered shore with a wood on it, a
      band of shale, shingle and weed from `STRAND_DOWN` (3 m) below the high-water line to `STRAND_UP` (2 m) above
      it, where the row of first trunks stands, softened over `STRAND_EDGE` (1 m): the photographs of the Helford's
      creeks show a strand a few metres wide between the canopy's edge and the mud (`docs/coast-look-references.md`,
      section 10). It lies on the wood's ground and in the water only, so where the wood's shore ends against a
      cliff none is on the rock or at its foot. The map app paints it over the wood's floor.
    - *The sea's bed is mud where it is sheltered* (`Surface::sea_mud`, `Grounds::sea_mud`): nearer a sheltered
      stretch of its shore than an exposed one, out to `MUD_REACH` (300 m) from it and fading over the last half, and
      turning to sand over `MUD_BLEND` (30 m) either side of where the two are as near: a ria's creeks dry to mud, an
      open coast's bed is sand its waves work. A river's bed is mud too, which the map app has from the share of each
      water across a mouth; this is the sea's only. The map app draws the mud the tide uncovers.
    Costs: the surface step is 4.0 ms on the 30 by 26 start map and 6.5 on 44 by 36 (2.7 and 4.6 before any of this,
    3.6 and 6.0 with the tide alone; the shelter is the rest). A shore's distance up the river is asked of the
    border's hundred or so segments, as the index's rings out to 250 m for each of two thousand shore segments took
    20 ms. The trees cost nothing more (1.1 and 1.7 ms). The tide's prints (`Surface::tide_prints`) carry the lines'
    ends and the sheltered and the exposed stretches, so a piece's water is read again when the tide up a line or
    the shelter changes; a chain's print carries which of its stretches are sheltered; the grounds are read again
    after every edit. Known gaps: the shelter is the fetch to the rim and to 1 km, not a wave climate, so a ria wider
    than the map is all open; the tide and the salt up a line are by straight distance, not along it; crowns are
    round and do not lean out over the water; a carr does not come down to the water (it is alder); brackish reed
    and sea club-rush where the sea's share is fading up a line are left out (reed stands where it is under a half);
    a salt marsh's floor is at the height a marsh has, not raised to about high water as a slufter's is; a sea inlet
    behind a narrow gap is sheltered whatever lies round it, so a lagoon behind dunes would have its wood come down
    to it.
  - *A sheltered creek's channel down its mud to low water* (`height/low_water.rs`; `Surface::low_water`, read by
    `bed.rs` and `Surface::fall_at_most`). The sea's bed is made for high water, as deep as it is far from land, so a
    ria's creek a few tens of metres across lies under the tide's range everywhere and dried to flat mud with nothing
    in it; the photographs of the Helford's creeks at low water show one narrow winding channel of water a few metres
    wide across the mud (`docs/coast-look-references.md`, section 10), and the upper Helford "runs dry ... except for
    a narrow channel" (`docs/cornwall-coast-figures.md`, section 8). On a 4 m grid over the sheltered shores and as far
    out as their mud reaches (`MUD_REACH`), each cell of the sea whose bed is more mud than sand (`MUDDY`, the mud's
    share read every 16 m, `MUD_EVERY`) lets out on the ebb at its peak pi times the water it holds between high and
    low water over the tide's period, as the sand round a river's mouth does in `drainage.rs`; each stream and marsh
    creek that ends in the mud brings its own discharge (its channel's speed, width and depth). It runs down the bed
    to where the sea keeps water at low tide (a cell under the tide's range by `tidal::TRICKLE` or more, as the river
    mouth's channel or a beach's trough keeps it) or to the map's rim, flooded back up from there (a priority flood,
    Barnes, Lehman and Mulla 2014). A run that carries a line's water, or `drainage::LEAST_FLOW` of the mud's own, is
    a channel: as `drainage.rs`, its section is the ebb's peak at `SCOURING_SPEED` (1 m/s; Friedrichs 1995 found the
    same in channels sheltered from waves, in mud as in sand), `WIDE_FOR_DEEP` (8) times as wide as deep, its floor as
    deep below the mud as its water and no deeper than that below low water, shoaling at `SHOALING` (1 in 40) onto
    the sea's bed where it comes out and rising to the bed at its head, never above the bed as it is. It winds about
    the creek's middle line (the way down a bed as deep as it is far from land) in bends `BEND_LONG` (12) of its widths
    long, Leopold and Wolman's meander wavelength (1960, as a zwin's), swinging half their meander's amplitude either
    way (`swing`: 3.04 w^1.1 m), each half bend 0.7 to 1.3 times as long and swinging 0.5 to 1 times as far as that
    (`BEND_LENGTHS`, `BEND_SWINGS`, by eye: a regular sine looked drawn), never so far that its cut comes within
    `KEEP_OFF` (the strand's 3 m) of the shore. The bed takes the deeper of the sea's and the channel's, its sides no
    steeper than 1 in 5 up to the shore. At low tide a channel fed by a line holds the line's trickle (0.1 m) on its
    floor, where its floor is above low water; the map app draws it as water with no change of its own, as it draws a
    river mouth's channel from `fall_at_most`. On the bench's creek (`tidal-creek-at-low-tide-tiles`): the stream's
    channel carries 0.48 m³/s and is 2.0 m across its floor and 0.25 m deep, the marsh creek's 0.54 m³/s and 2.1 m, and
    below where they join 1.2 m³/s, 3.1 m and 0.39 m; their floors lie 0.4 to 1.1 m below high water, above low water
    everywhere, so the stream's trickle runs all the way down to the map's rim; the bends are 24 to 37 m long and
    swing 3 to 5 m either way. The start map of 44 by 36 at seed 8 has one, 35 m from its marsh's creek to the river
    mouth's channel; the other start maps have no sheltered shore whose mud a line ends in, and are as they were to
    the bit (a test holds every map with no channel to `low_water` being none).
    - *Why a channel fed by the mud alone is dry at low tide.* Its floor is above low water and nothing runs into it
      once the ebb has run off: the blind arm of the bench's creek lets out 0.12 m³/s, under `LEAST_FLOW`, and gets
      none, as Port Navas "dries entirely except for a pool at its entrance" (`docs/cornwall-coast-figures.md`).
    - *Why its water stands over the whole cut and not only where it is deeper* (`drainage::Held::OverTheCut`). A
      river mouth's channel writes its water's height only where its floor is deeper than the stand, which on a 1 m
      grid drew the edge of a channel 2 m wide as a staircase; the creek's channel writes the stand of its deepest
      stretch over its whole cut, so the water's edge is where the sides meet it.
    - *Why the trickle runs over the head as a film* (`Surface::fall_at_most`). Where a line comes down to the shore
      the channel's sides rise to the land at 1 in 5 and hold its floor up above where the cut puts it; the water
      there is as deep as the cut holds it, not as the stand says, or the first metre or two of every channel below a
      line's end was dry.
    - *Why the bends do not sweep from side to side of the creek.* The photographs show bends sweeping across a creek
      a hundred metres or more wide with a range of 4.7 m; the bench's creek is 50 to 60 m across with the Texel range
      of 1.4 m (`TIDE_RANGE_METRES`), so its ebb is about a third and its channel about 1.8 times narrower, and twelve of
      its widths make bends of 24 to 37 m with swings of 3 to 5 m in the middle of the creek. The size follows the
      water; a creek's range of its own is the gap below.
    Costs: the surface step is unchanged on a map with no sheltered shore (3.8 to 3.9 ms on the 30 by 26 start map,
    15.6 to 15.9 on 70 by 70, which have none: the step returns at once); 6.8 to 11.9 ms on the 44 by 36 start map at
    seed 8 and 1.5 to 4.0 ms on the bench's creek, made whole after any tile's edit as the surface is (best of five,
    release). The grid's cells are read on every core; the mud's share is read every 16 m, as on every 4 m cell it
    took 145 ms of thread time on the 44 by 36 map. The channel's stretches are in the tide's prints
    (`Surface::tide_prints`, only where there is one, so a map without keeps its print) and are noted in the pieces'
    cells (`prints.rs`, `CREEK_CHANNEL`), so a piece the channel crosses is cut again when it moves and no other.
    Known gaps: no runnels: the smaller drainage runnels across the mud are neither carved nor drawn (a flow traced
    over the bed's even slopes lays them out as a comb of parallel lines, and a groove under 2 m wide does not show in
    the bed's 1 m heights; they would be the map app's, drawn on the mud); the creek has the Texel tide's range, not
    the Helford's; the bed's crease where the channel's side meets the sea's bed follows the 1 m cells of the carved
    bed and shades as a faint staircase along the banks.
  - *The days since a storm: the bar and the muis follow the sea of the days before* (`height/bar_state.rs`,
    `TileMap::days_since_storm`, `Beach::new`; Pascal 2026-12-18, of how many muis are open after calm or storm:
    "a setting saved with the map: days since a storm"). The map's text says it in a line after the rows,
    `storm 5` (a whole number, once; `TileMap::with_days_since_storm` in code; the map app's `storm` tool, `S`
    key and `--storm`, its README). A map that says nothing is the beach as it was before there was a setting, to
    the last bit (a test holds it, on the beach's depths, its muis and the pieces' fingerprints): it is the stage
    of five to fourteen days. The state is five numbers read off the days by smoothsteps between three stages:
    *just after* (up to 2 days) the bar lies 0.06 of the way to low water further out and stands 0.6 of its relief,
    the places for muis are twice as far apart and the channels half as wide again, nearly all open (0.8 open, 0.05
    filled); *usual* (5 to 14 days) is the constants of the section above; *welded* (42 days and more) the bar
    lies 0.08 of the way nearer the high-water line and stands 0.35 of its relief, over a trough that is no longer
    deeper than the sill, so it keeps no pool at low tide, with 0.1 of the places open and 0.6 filled. Between
    the stages the numbers go by a smoothstep, 2 to 5 days and 14 to 42, so no day is a jump.
    - *The sources, and what is by eye.* The order of the states is Wright and Short's beach states (Marine
      Geology 56, 1984): a storm drives a beach towards the dissipative end (bar out and flat, wide surf zone,
      few rips), calm rebuilds it through the intermediate states, with rips cutting the bar, to the reflective
      end, where the bar has welded and the rips are filled; erosion takes hours and the way back "weeks or
      months" (Bosboom and Stive, *Coastal Dynamics*). Welding of intertidal bars in about six weeks is from a
      summary of a TU Delft study ("Beach growth driven by intertidal sandbar welding"; two bars moved onshore over
      six weeks and the beach grew by up to 20 m): the paper itself was not opened. Rip spacing grows with the
      surf zone's width, 2 to 4 times it (Hino 1974; Falqués et al. 1999, 2000), so a bar pushed out has fewer
      rips: the factor 2 is by eye. Crescentic bars are wiped out in storms and form again after the peak (Calvete
      et al. 2005). Every number of the three stages, and the days they begin and end on, is by eye, kept to those
      directions and timescales: no study gives them as functions of days.
    - *Where the evidence does not agree, or is silent.* At Noordwijk the number of open intertidal rips rose
      with the wave heights of the days before, though weakly (r = 0.26; Quartel 2009): a measure of the waves'
      height, not of the days since a storm, and it says nothing of the first two days. Holman et al. (2006), at
      one embayed beach, found that the spacing of rips after a storm's reset did not follow the bar's distance
      from the shore: that the muis are fewer after a storm is a trend of the beach states, not a law.
    - *The places are drawn at the usual gaps and moved out.* The places for muis are drawn exactly as before,
      whatever the days, and a place is then as many times as far from the start of its stretch as the state says,
      and dropped if that is past the stretch's end. So the stretches with a bar and the plain stretches, and the
      chance each place has, are the same at every stage, and stepping the days stretches the pattern of muis
      instead of drawing a new one (the first version drew its gaps scaled, which shuffled the plain stretches).
    - *The groynes' muis follow too, but longer.* Every beach of sand has groynes (above) and a mui is placed
      beside each, so on the start maps nearly all the open muis are the groynes': six 2 km beaches had 38, 2 of
      them not a groyne's. Left open at every stage the setting changed hardly anything. A rip held by a structure is
      a permanent one and outlasts a free one (Short, *Handbook of Beach and Shoreface Morphodynamics*, 1999), so
      each groyne's mui is open until the welded stage, where `held_open` (0.4, by eye) of them are, the ones a
      hash of the groyne's place picks, the same ones first. The same six beaches: 41 open just after a storm, 38
      after nine days, 15 after ninety. Just after a storm the groynes' muis do not become fewer, as a groyne is
      every 250 m whatever the sea; they are wider.
    - *What a change of the setting costs.* The map differs, so the layout is made whole (the lakes' solves and
      the sea's current are solved again: the current reads the bed). The heights are sampled again only along the
      sea's shores of sand: the state is part of the shores' prints (`prints.rs`, `BEACH_SHORE`), not of the
      whole surface's. `layout/tests/kept.rs` runs every stage, a tile painted at one and the setting taken away
      against layouts made whole.
    - *Known gaps.* The state is one for the whole map, all its beaches. The bar's shift is
      the same everywhere along a beach and the muis of the days do not migrate along the shore (Quartel found open
      rips moving 4.6 m a day, filled ones 2.4). The current is solved for its reference sea whatever the
      days: the muis' channels follow the days, and so the current through them, but not the waves' heights that
      the days since a storm would go with.
  - *The lighthouse* (`LandmarkKind::Lighthouse`; Pascal: "now do the eierland lighthouse", his model of it).
    One on a map at most, on the highest ground behind its sandy beaches: looked for square to the shore behind
    every beach post, from 40 to 500 m, every 5 m, if it is at least 4 m over high water (a dune, not the beach;
    distances and height by eye). The Eierland lighthouse stands on a dune of 20 m behind the North Sea's beach
    at the north of Texel (Wikipedia, "Eierland Lighthouse"). A map with no beach post has none. A landmark
    other than a post is mixed into its piece's fingerprint with its kind; a post is not, so the fingerprints
    did not change when the posts became landmarks.
  - *The offshore lighthouse* (`LandmarkKind::OffshoreLighthouse`; Pascal's model after the Roter Sand: "this can
    only be placed offshore so it is standing on top of stones"). One on a map at most, out at sea off its sandy
    beaches: looked for square to the shore in front of every beach post, from 60 to 1500 m, every 10 m, at the
    place whose nearer side, a shore or the map's rim, is farthest, if that is 80 m (by eye). Farthest from a
    shore alone put it on the rim, as the sea runs on past it: on the 70 by 70 map the sea is a strip 250 m wide. It
    is turned to face out to sea, the way from the beach of the post it stands off (2026-12-18), so the map app's
    white sector of its light shines out to sea; it faced east on every map. The beach posts are turned square to
    their shore.
  - *Landmarks in the water stand on a mound of the sea's bed* (`Mound`, `LandmarkKind::mound`). The generator
    raises the bed to it under each, before the water is worked out, so the water knows the landmark is there: it
    is shallow over the mound, the waves break round it and the current goes round it. The mound is a heap of
    stones (Pascal: "make sure the water interacts with it as well"): flat on top over the foot and an apron of 4 m,
    0.1 m under high water, its side one in one (all by eye); the landmark's foot is at low water (the Roter Sand's
    top is about 31 m over low water, ingenieur.de 2025). Its top is just under high water and not lower, the depth
    of real scour protection, because the map app draws the sea as a sheet at high water's level and hides what
    is under it: stones lower down would never be seen. Each mound is in the prints over its reach. A new thing
    that stands in the water is a `Mound`, a place for it here (`Surface::in_the_water`), and its model made with
    `stones` (`scripts/optimize-model.py`).
  - *Decisions that look wrong and are right.*
    - *No water runs faster than its fall from the set-up behind it* (Bernoulli, sqrt(2 g (eta behind - eta)), eta
      behind the highest within 60 m). The balance leaves out the water's inertia, which is what holds a narrow jet
      back: without it the rip's neck came out at 2.9 m/s, faster than the 0.18 m fall from the trough could make it.
      With it, 2.07 m/s at most.
    - *The sea's edge in the solve is the map's rim*. The start map's sea is 60 m wide in front of the beach; with only
      the domain's far edge open the water had nowhere to go, and the solve was eddies a cell wide.
    - *The waves are passed from cell to cell, not followed along a line from each cell*. Along a line, whether a
      step landed on the bar's crest differed from cell to cell, and the current alternated every 25 m along a bar
      that is the same all along.
    - *How far along the shore a point is from a mui is found from two distances*, to the mui's foot on the high-water
      line and to the shore, as the hypotenuse and a side; no normal of the shore is kept. On a curved shore it is
      a little off, and costs nothing.
    - *The sill is 0.5 m above low water*, not 0.4: a pool of 0.15 m showed the sand through it (the sea's clarity,
      map-app's `clarity.rs`) and read as wet sand, not water.
    - *The mouth keeps 100 m clear*, not 200: at 200 the start map's beach, 550 m from the map's edge to the mouth, kept
      one mui of three.
  - *What it cost.* 22 ms a layout (317 to 340 ms on the start map), 10 of it in carving the runnels. Each mui is noted
    in the heights' prints over all it reaches, as it is placed along a whole shore. The sea's profile tests leave the
    bar out by name (`Surface::on_a_beach_bar`); the drawing's fingerprint changed with this reason.
  - *Known gaps.* The bar's size and place are the same all along a beach, and its two faces alike (a real bar's
    landward slip face is steeper). The muis are placed by chance, not where the water would break through, and how many are
    open follows the days since a storm only as the map says them (above), not the waves of the days. The current
    is solved for one sea and one tide (a layout knows no wind): it does not grow with the waves nor change with the
    tide, though rips run fastest near low water and with a bigger sea. Waves come in square to the shore (no
    longshore current from an oblique sea). The water's inertia and its sideways mixing are left out (the rip's neck
    is held by its fall instead).
- **The sea's bed is a sandy coast's, not a ramp of 1 in 12.5 (2026-12-10).** The bed was 0.08 m of depth for each metre
  from the shore down to 2.5 m: that is 31 m from the shore, and all the rest of a sea 180 m across was a flat floor.
  The app's sea shader takes the wave from the wind and breaks it by depth, so on that bed a calm-day wave broke in the
  last 6 m and a strong breeze broke over the whole shelf, and there was one row of surf, not the several a beach has.
  The bed was not real, so it is the profile of the Holland coast now, simplified to two slopes (`Bed::depth_at`,
  `kinds/sea.rs`): **1 in 50 (0.02) from the shore down to 1.5 m, 75 m out, and then 1 in 100 (0.01) down to 2.5 m,
  175 m out.** The deepest is still 2.5 m, so the tint's five steps (a fifth of the way down each: `shading.rs`) and
  the depth patches of the summary (`DEEP`, `DEPTH_CAP`) did not need touching: they read as "deeper out there" over
  175 m and not over 31, a step about every 35 m. The lake's bed (0.2, 1.5 m) is as it was, to the last bit.
  - *Depth by distance from the shore* (start maps of 30x26, seeds 1 to 6, away from the mouth and a creek's mouth;
    `layout/tests/beach.rs`): 10 m 0.20 m (0.80 before), 50 m 1.00 (2.50), 100 m 1.75 (2.50), 150 m 2.25 (2.50), from
    175 m on 2.50. The sea of a start map reaches 165 to 187 m from its shore at the farthest, so 200 m does not exist
    on it, and the floor was chosen to be one it reaches.
  - *Sources, and what is and is not confirmed.* Bosboom and Stive, *Coastal Dynamics* (TU Delft; section 1.4.2 on the
    cross-shore profile of the Dutch coast): the beach slope falls from about 1 in 20 at the dune foot to about 1 in 50
    near the waterline, and is about 1 in 125 at 10 m depth (MSL -10 m). The Kustgenese 2.0 atlas of the Dutch lower
    shoreface (Deltares for Rijkswaterstaat, on `iplo.nl`) and its literature study: the lower shoreface lies between
    about the -8 m and -20 m contours with bed slopes of about 1 in 200 to 1 in 1000, and the change from about 1 in
    100 to about 1 in 1000 is what the seaward limit of the shoreface is read from. Breaker bars on the Holland coast lie
    in less than about 10 m of water, to about 8 m at the farthest (the same literature). JARKUS is the yearly survey
    of fixed cross-shore transects about 250 m apart, since 1963. *Not confirmed:* one search result said a Delfland and
    Rijnland study has a beach slope of 1 in 35 going over gently to 1 in 150 to 1 in 200 in the surf zone (MSL to -8 m),
    and 1 in 45 to 1 in 60 with a steeper subtidal 1 in 100 to 1 in 130 for North Holland; I could not open the study and
    did not use the figures. 1 in 50 and 1 in 100 are round figures inside what was confirmed, not measurements
    of one coast, and the knee at 1.5 m is a choice: it makes the first 75 m the beach face and the inner surf zone.
  - *What reads it.* The tint, the depth contours, `Water::depth`, the relief and the lake's basin read the height,
    so they follow, with no code of their own. A sea is far more tint steps and far more depth contours than before
    on the start map (the whole drawing is 1,857 bytes longer); the sketch maps with a small sea (the kwelder's is one to two
    hexes across, 30 to 50 m) only reach 0.6 to 1 m and read as a lighter sea with one or two contours, which is what
    a sea that narrow has of a beach. The creeks that run into it (`Marsh` into the sea) are 0.4 m deep at their mouth against a
    bed of 0.16 m 8 m out, so the creek's depth runs on for its stretch and then the bed takes over: it falls from 0.40
    to the bed's and then follows it down, and does not dip under the bed (the test floor is the lower of the creek's
    depth and the bed's).
  - *At the river's mouth.* The sea is now the shallower bed where the river comes in: 66 m from land it is 1.3 m, and the lake's
    1.5 m, so the depth along the middle of the mouth is 1.4 to 1.5 m the whole way (2.5, 2.0 on the border, 1.5 before:
    the sea is shallower than the river now, as a beach is). Nothing steps (`Mouth`/`JOIN` are the same 30 m of a
    smooth mix, and the mouth tests read the beds' own profiles), but the sea side of the mouth is lighter in the tint
    than the river, which is the sea's tint scale against the lake's (a fifth of 2.5 m against a fifth of 1.5 m).
    The river's speed through the mouth went from 0.14 to 0.21 m/s at the middle of the mouth, and the fastest corner
    jet within 40 m of the border from 0.63 to 0.82 m/s (the same probe before and after, seed 1, flow at the lake's
    field): faster through a shallower place, still under 1 m/s.
  - *What it cost to learn.* A sea bed that reaches 175 m out is a function of the shore that far, so a change to a
    shore moves the depth of every sea piece within 175 m of it (it was 31 m): the heath at the edge of the start map
    that changed 2 pieces changes 10, all of them sea along that coast, and the ceiling of that edit in
    `one_tile_changes_few_of_the_pieces` is 12. That is the cost of a gentle bed, not a bug, and the way out would be a
    bed that is not read from the shore. The tests that assumed the old numbers (a mouth is 1.9 m deep and the depth
    along it never rises towards the river) were about the old bed, and now say what the beds are.
  - *Not done: breaker bars.* They are the part of a real profile the pictures want most (the sea picture of the
    owner has several rows of surf), and what a bar is on a map is a term in the depth: a hump of 0.5 to 1 m over
    about 40 m, at 2 to 5 m depth from the shore, one to three of them, irregular along the shore, that move with the
    seed. It needs (1) a floor deeper than 2.5 m and a sea wider than 175 m, or only the first bar fits; (2) a noise
    along the shore that is a function of the point alone, as the foredune's is (`height/foredune.rs`); (3) the depth
    to be allowed to rise going out, which the tint's steps and the mouth's mix read as a depth that is not monotone;
    and (4) a check of what the shader does with a bar. The shader may do rows of surf from the gentle bed alone;
    it is the thing to look at before adding bars.
- **Where water meets water there is no bank: a line that runs into open water or a pond (2026-12-10).** The app
  showed the big canal of the start map (seed 1, at 334,-345) run into the river with the river's dark bank stroke
  across its mouth like a dam, the river's pale shallow band across it, a dark tongue of depth in front of it and a
  contour bent round the tongue. All of it was one cause: the line hex has the ground of its banks, so the shore chain
  of the open water ran straight across the line's door and everything that reads a shore (the bed, the bank stroke,
  the reeds) treated the door as shore. The same went for a stream into a lake, a creek into the sea and a ditch into a
  lake or a pond. It is one rule for every kind of join (`layout/height/arrivals.rs`).
  - *What is an arrival.* The last stretch of a water line (`LEAD` = 10 m back from where it is in the water to its
    end, 4.5 m past the door) when its end is in open water (`Locator`) or in a pond. A line that ends on another
    line, a creek fork or a ditch into a canal is not one: two troughs meet and the lower wins, which has no bank to
    take away (looked at on the start maps: those joins were already right, and are not touched).
  - *The shore is cut, not moved.* The part of a shore chain that is inside the arriving water (a capsule as wide as
    the line round its tail) is left out (`cut`): from the distance to land the bed uses (`Surface::depth`,
    `bed.rs`), and from the bank stroke the drawing puts along the chain (`layers::borders`, in pieces), and from
    the outline of a pond (`layers::pools`: a fill that has no stroke and the open pieces of the outline as strokes).
    The chains themselves are not touched, so what the grounds, the shading of the land and the borders do is as it was.
  - *The depth runs on.* Past the end of a line (`Arrival::beyond`) its depth goes on as a strip as wide as the line,
    deepest in the middle (`depth * (1 - (across / half)^2)`), for two widths of the line (`STRETCH_IN_WIDTHS`, 16 m
    for the 4 m canal, 4.5 m for a 1.5 m stream) falling by a smoothstep to the bed there. The stretch comes from the
    line's width, not from the lake: a wide river takes a long time to be the lake's, a ditch does not. The canal is
    2.0 m deep and the lake's deepest is 1.5, so a canal's depth falls smoothly from 2.0 to 1.5 over its stretch and
    the "no shallower than the line's own depth" of the brief is read as "no shallower than the smaller of the
    line's depth and the bed's there". The strip is held to what its bank allows from the land (`allowed_from_land`,
    the line's own `bank_run`) and fades out where the ground is not a bed (the crest of a sea dike, `DIKE_SKIRT`), or
    a creek would dig the dike.
  - *How a trough and a bed are laid together* (`excess_over`). Not by the deeper of the two: that has a corner where
    one overtakes the other, and the 0.1 m height-step test and the contours see it. The water is the bed, and deeper
    by what the line is deeper than the bed, with the first 15 cm of that rounded off. So where a line and a bed are
    about as deep the water is up to 2 cm shallower than either (0.38 for 0.4 in a pond), which is the price of no corner.
  - *What it cost to learn.* (1) A segment index may visit a segment twice; a smooth blend taken per visit is not
    idempotent and a 4 cm difference showed between two maps that only differed far away (`grown.rs`,
    `one_tile_changes_few_of_the_pieces`). The sharp maximum is taken over the segments and arrivals, and the one
    smooth step with the bed after. (2) A strip with no cap by the distance to land dug a 3 m hole in a sea dike's crest, and one
    that was not faded left a 0.28 m step where the ground rises from the bed. (3) The shore chain is not the
    water's edge for a line: cutting it by the line's width leaves a small stub at each corner, which is the bank
    stroke ending with its round cap, on purpose.
  - *What the drawing shows at a join now.* The bank stroke ends at the two corners of the mouth (a small stub of it
    on each side) and does not cross; the depth contours bend round the end of the arriving water, not across it,
    and the tint is the line's depth running on to the bed. The base fills of the line's water and the open water
    differ (the fills are not blended), the sea's pattern stops at its edge and the hex lines cross it: those still mark
    the join, as they mark a lake and the sea. Bank plants (`scatter/reeds.rs`, `Surface::in_arriving_water`) do not stand
    in the mouth of a line, on a shore or round a pond; beside a line they stood outside its water already.
  - *Tests.* `layout/tests/mouth.rs`: the depth along the middle of every line into open water or a pond on the
    start maps of 30x26, seeds 1 to 6, from 15 m inside to 15 m out (27 joins in all: no dip of more than 10 cm
    below the lower of the line's depth and the bed at the far end), across the mouth of the seed 1 canal, and a hash
    of the heights of maps with no such join (`NO_JOIN`, taken before). `svg/join_tests.rs`: no bank stroke or pond outline
    of the drawing has a segment that crosses a cut across the mouth, 0.8 of the line's width, and no bank plant stands in
    it; it reads the shapes the layers make, not pixels.
  - *Known gaps.* The stretch of two widths and the strip's parabolic profile are a choice, not a measurement. A line
    that runs into open water at a sharp angle to the shore has a mouth whose corners are not the same distance from
    its end. The canal's depth is held to its bank from the land, so a wide canal into a shallow lake runs out of
    bank before its stretch is over. The picture still shows the canal's deeper tongue in the river (2.0 against 1.5)
    as a darker patch: it is the depth running on, and if it is not wanted the way to lose it is a shorter stretch.
- **A wide mouth has sandbanks, and the number is the river's own rule, not a width picked by eye (2026-12-10).** The
  owner's picture of a river mouth (`docs/sketches/river-mouth-tiles.png`, "Tidal sandbanks") has two or three long bars
  in the mouth, drawn out along the current, with a deeper channel between and pale shallows round each. "If it's wide
  it might have a sandbank, if not just a normal mouth": so the layout decides them itself (`layout/bars`), from the
  mouth's shape and the seed, with no hand placing and no new kind of tile.
  - *When, and how many* (`layout/bars/rule.rs`). The bar-mode predictor of Crosato and Mosselman (2009, Water
    Resources Research 45, W03424, equation 18, read in the paper's own text): `m = (B/h) / pi * sqrt((b - 3) * f(theta)
    * Cf)`, with `b = 4` for a sand-bed river, `f(theta) = 1.7 sqrt(theta)`, `Cf = g / C^2` and `theta = h i / (Delta
    D50)` (the Chezy equation gives the speed, so the mode depends on width and depth only). The mode is the number of
    half bars across: 1 is alternate bars, 2 central bars, 3 two across (their table 1), a river of mode 1.5 or less
    meanders and one of 2.5 or more braids, and their data put braiding at a width-to-depth ratio of about 50. A mouth
    below 1.5 has no bar. The count is `floor((m + 1) / 2 + 0.5)`, none below 1.5, at most 3. **Not in the paper and
    chosen here: C = 40 m^0.5/s, D50 = 0.25 mm, relative density 1.65, a slope of 1 in 10 000.** They are a lowland
    sand-bed river's (the paper's table has slopes from 1.1 in 10 000 up, Chezy 20 to 70), and a river at its mouth is
    flatter, so they err towards fewer bars. With them `m = (B/h) / 39.6` at 1.5 m deep, and the mouth's depth `h` is the
    mean of the lake's bed across the mouth (about 1.4 m on the start maps). The paper's own warning: it is good up
    to a ratio of about 100 and worse above it, being linear, which is why the count stops at three. **The game's
    flow speed is not used**: it is a scaled-down picture of a river, and bankfull speed from the slope is what
    the predictor is about. Numbers: 40 m wide is none, 85 m none, 95 m one (at 1.5 m deep), 130 m two, 240 m three.
    The start maps' mouths are 95 to 175 m wide: 32 of the 36 (20x16, 30x26, 44x36, seeds 1 to 12) get two by the
    rule, four of the 20x16 ones (under 100 m) get one.
  - *Where and what shape.* Wholly in the lake's water above the mouth, never out in the sea: the downstream tip is 14 m or
    more from the border, the nose a bar's length farther up. The flow is the way the lake's water lies about the mouth
    (the middle of the lake's water within 160 m, kept within 55 degrees of straight through the border), because the
    water above a mouth is often a funnel that lies slantwise to it. The room is the stretch across the flow that is
    water at 20, 40, 60 and 80 m above the mouth; the bars share it, `n` bars and `n + 1` channels of the same width.
    A bar is **7 times as long as wide at most** (the tidal bars of the numerical models of Zhang et al. 2022, Frontiers
    in Earth Science, table 1, are 4.6 to 9.9 times; **the field range of Leuven et al. 2016 was not read**), rounded at
    the upstream nose, widest a quarter of the way down, drawn out to a point downstream (`shape.rs`), with a sideways bend
    of up to a quarter of a channel. One that does not fit is made slimmer and shorter, never less than 3.5 times as long
    as it is wide; when it still does not fit it is tried 0.6 and then 1.2 of its lengths farther up the water, behind
    where it would be (alternate bars lie one behind another, and a funnel has room up its length where it has none
    across), and then **left out**. Three of the 36 start maps get fewer bars than the rule (20x16 seeds 11 and 12,
    30x26 seed 10: one for two). It keeps **8 m of water** (`MIN_CHANNEL`) from every shore, other bar and line of
    water, a creek that runs into the mouth included.
  - *What a bar is.* An island: a region of sand, a hole of the same outline in the lake's region and a closed chain with a
    beach on it (`attach`), added after the flow and before the height. So the depth (the distance to land: the shallows
    come free: the lake's bed, 1 in 5 down to 1.5 m), the lake's flow (a wall: the same discharge goes round it, through the
    channels, which are faster), the drawing (sand with the beach's own fill and edge, no reeds, no trees) and the
    pieces' fingerprint all follow without a line of their own. Only the height is the bar's (`Bar::height`): 0 at its
    shore, rising to **0.3 m** over 4 m with a smoothstep, no dune (a beach's foredune lift is only on the sea's shore).
    A bar is dry in `Water` (no kind, no depth) and in the height.
  - *What a near edit does.* The bars follow the mouth chain, the shores about it and the lake's shape: they come from
    those and the seed, with the random numbers keyed on the mouth's place to 100 m. An edit of a tile far from the
    mouth leaves them where they are (a test paints two far corners and compares the rings); an edit that moves the mouth's
    chain or the banks within about 160 m of it moves or drops them, as it moves the beach.
  - *What it cost to learn.* (1) A row of bars as wide as the mouth did not fit: the river above the mouth is a funnel,
    50 to 100 m wide where the mouth is 130 to 170, so the first version laid fewer than the rule on most start maps; the room is measured above the mouth now, and a bar that finds none
    abreast goes behind its neighbour (that took 17 of 36 short of the rule down to 3). (2) A bar straight along the mouth's normal
    ran into a bank on a funnel that lies at 45 degrees; the flow is read from the water's own shape. (3) Counting a bar
    as land makes the sea beyond its tip shallow too, as the sea's bed is the distance to land, so the middle of the
    mouth can be 0.8 to 1.1 m deep and not the 1.4 it was: the mouth tests that read the depth along the middle (`layout/tests/
    mouth.rs`) now skip the dry sand and ask for the beds' floor at the distance to the bar. (4) The flow field reads
    through a bilinear grid of 4 m cells, so right at a bar's shore the velocity is not zero: the test that nothing
    flows through sand asks 5 m in from the shore.
  - *Known gaps.* The bars are a row across the mouth and not a braided pattern (no bar behind a bar, no channels that split
    and join); one bar where the rule says two is the funnel's fault, not a better rule; the 7 to 1 length is the models'
    and not read off a river; the sea beyond the tip is as shallow as the beach profile says at that distance, which is
    shallower than a river's real mouth bar and its channel; no tide turns the water; a mouth that is a river round a
    spit (several mouth chains) gets bars at each in turn, none of the maps has one.
- **A creek has one mouth and one width per line, so the tree is cut where it forks.** The first version made every
  hex of the shore a mouth and walked the whole marsh by breadth-first search: a comb of parallel stubs, each a
  few tiles long, with no creek winding and none joining another. The rule now: 1 mouth per 4.5 shore tiles
  (`tiles_per_mouth`), at least 2 tiles apart and spread by `SPACING_SHARE`; growth by seeded weighted random turns
  (a tip may turn a sixth, a fork two), no 3 tiles side by side with another creek that it does not join
  (`SIDE_BY_SIDE`), best of 6 growths with a fork worth 8 hexes; pruning of the shortest twigs first but one fork kept
  for every 5 hexes; widths 4.5, 2.5 and 1.4 m by drainage. What it cost to learn: (1) *the growth must be tried
  several times*: a thin strip of marsh (the kwelder is eight hexes) stalled at two hexes on a bad turn, which the
  best of 6 fixes; (2) *pruning the shortest twigs first removed every fork*, since a fork's branches are the short
  twigs, hence the fork protection; (3) widths by drainage rather than by depth in the tree, because only drainage
  is monotone towards the mouth whatever the shape; (4) the flow needed no change, because every creek is a line
  that ends on the one before it at a shared vertex and the flow graph already makes those one node; the
  12 start maps of 30x26 are tested to run to standing water. (5) The spacing of mouths was first 0.6 of the tiles
  per mouth, which left a thin start-map marsh (30x26 seed 2) with two lines and failed the start test's three:
  it is 1.0 now. (6) *The course was the lattice with rounded corners.* Every fork and bend was a hex centre moved
  sideways by 3 to 6 m, always across the way to the parent, so every fork sat in one of six directions from its
  centre (288 of 288 joints on the measured maps) and a creek was straight runs of a tile or two with 60 or 120
  degree turns. Now joints are seeded anywhere in a ring of the hex (18 % within 5 degrees of the six corner
  directions, which is what an even spread gives), doors are crossed anywhere along them and straight runs swing.
  The three measures first asked for (share of length within 10 degrees of a hex axis under 45 %, trunk sinuosity
  1.15 to 1.8, few passes within 1 m of a centre) were *already met by the old course* (23 % as laid, 1.38, 2 %),
  because 3 to 6 m of zigzag at every centre is nowhere near an axis: they do not tell a lattice from a meander,
  and are kept only as floors. What does tell them apart is the share of length in straight runs of 20 m or more
  (22 % before, 11 % now), and joints in the six corner directions (100 % before). The first swing, a bump in each
  straight hex, put the course through the centre (a wave with its zero at the middle of the hex), and a second
  swing in the same hex made the wave one hex long, which needs bends tighter than the creek is wide; a swing a
  hex, alternating, wave two hexes long, is what stays smooth *for a trunk*. (7) *The side creeks were straight.*
  A wave of two hexes is 59 m, which is 13 widths of a trunk and right for it (a meander is about 11 widths
  long: Leopold and Wolman 1960 for rivers, and tidal channels keep such a ratio too, Marani and others 2002),
  but 24 widths of a 2.5 m creek and 42 of a tip; and most side creeks are two or three hexes long, joint to
  door to joint, with no hex between to swing in at all. Over the measured maps the tips were 1.09 times as
  long as the way between their ends and the stretches between forks 1.08. Now a creek swings as often in a
  hex as its width asks (`course::swings_in_a_hex`, `CreekRules::meander_per_width`, at most twice): the two
  narrower widths swing twice, a quarter and three quarters of the way across, and once in the half hex between
  a door and a joint at either end, by no more than 0.3 of that half's length (`END_SWING`). The bend that was
  too tight for a trunk is not for them: a wave of 29 m swinging 5 m has a radius of 4.4 m, under one trunk
  width and nearly two of a 2.5 m creek. Tips are 1.21 now and the stretches between forks 1.25 (1.24 and 1.30
  as drawn); trunks are as they were. A zigzag of left and right turns has its door
  middles in one straight line, so swings must be chosen by that line and not by the hex directions. Only about a
  dozen trunks of the measured maps are over 60 m (the marshes are small), so the sinuosity mean rests on few.
- **No `state.rs` and no `gpu.rs`.** The default layout has them for crates with runtime state and a
  GPU; this one has neither, only pure functions of a map and a seed. The crate is not small enough
  to opt out of the layout otherwise.
- **Test-only fields.** A few fields (`Chain::control`, `Line::control`,
  `Region::sixth_count`, and in the drawing `Annotations::spots`, `Label::world`, `Label::height`,
  `Stretch::turning`) are read only by the tests, which check the structure of the layout, and are
  marked so. They are not public.

- **A river dike is a thin chain, not a band.** The first trial painted a band of tiles at a distance from the river
  (a distance test over the plan). On a hex grid that came out as fragments: a band that is two tiles wide on one
  slope is one on another, and the layout made a dike of three here and of nine there, where a dike has to be one
  line from the dunes to the sand country (the layout asks four tiles of a dike line). So a dike is traced as the
  hexes along an offset curve, consecutive duplicates removed, and *thinned*: where three tiles of the chain touch each
  other the middle one is dropped, so that no tile has more than two dike neighbours. What it cost to learn: the
  thinning must leave a six-connected path (on a hex grid it is the path that is the barrier), which the forelands
  rely on, and the canal that breaks the dike has to be counted: a canal candidate is only taken if every piece of the
  dike it leaves is still at least four tiles (`Dikes::survives`).
- **The foreland and the marsh are flooded, not measured.** Between the dike and the river the land is wet (damp
  meadow, pasture, and salt marsh on the first stretch of the north bank). It is found by flooding from the water with
  the dike chain and the canal as walls, so that it is exactly the land on the river's side, whatever the dike did to
  its tiles. A distance would have put marsh behind a dike that bent away. The flood passes over the ground and pools
  of the dune valley, so a dune pond near the mouth can be swallowed by the marsh; that is the same water in a
  different state, not a mistake.
- **The canal and the peat lake are chosen together.** A canal is a straight line that must reach the river through
  a polder that also needs room for the peat lake and its ring; choosing the lake first left no canal that fit, and
  the canal first left the lake no room on a small map. So the lake is tried with a clone of the place finder
  (`Placer` is `Clone`) for each canal candidate, and the first pair that fits is kept. A map where none fits has no
  canal: measured over seeds 1 to 40, that is 3 maps at 20x16 and none at 30x26 or 44x36 (the tests then ask for
  nothing of a canal that is not planned).
- **Places are painted with `claim_free`, the canal and the dike with `claim`.** A place may never overwrite what a
  rule that cannot give way has laid: the first hay ring was drawn over a dike tile and the layout reported a dike of
  three. A claim says "this tile is mine, whatever was here" (water, dike, canal); a free claim says "mine if nobody
  has it". The decoy is the one place that paints in two passes, its pond and pipes first and its wood after, because
  the wood overwrote the pond.
- **Ditches come last and give way to everything.** A ditch run is laid over land that nothing else has claimed, and
  a run of fewer than three tiles is left as the field. Lines three apart in one axis never touch, so no ditch tile has
  more than two ditch neighbours; across the whole polder that is only true because a ditch never joins the canal's axis
  (the canal is on another axis than the polder's ditches, by construction).
- **No sine, no cosine.** The river is a row of knots eased with a smoothstep, and the noise is arithmetic and a
  square root (`noise.rs`), so a start map does not depend on how a platform rounds a trigonometric function (the
  pools' circles in the layout do, see the gaps). The first river was a noise curve and was too straight and too
  uniform; the knot curve is the better river, because the seed chooses the size and the length of every bend and
  not just where a fixed wiggle falls.
- **The sea is drawn from the river's mouth, not by the coast.** `river.rs` claims sea and lake tiles itself, from the
  dunes' end westwards, so the river and the sea are one water with no land tile between the last river tile and the sea;
  the coast rule only draws the beach and foredune around it. The test of the river reaching the sea asks for a path of
  open water from the opposite rim to the sea.
- **The plan is kept for the tests only.** `Plan` and `Built` of the Dutch start (`start/dutch/plan.rs`) exist in test builds, so the tests ask
  "what did the seed decide" (the canal, the streams, the dikes, the decoys) instead of guessing it back from tiles;
  a normal build discards it.

## How long it takes as the map grows (2026-12-10)

`Layout::timed` and `Layout::pieces_timed` make what `Layout::new` and `Layout::pieces` make and also say how
long each step took (`StepTimes`); the two plain functions are the timed ones with the times dropped, so there is
one path and the times are of what really runs. The map app prints them with `--timings`. The measurement is a
test that is not run with the others, and it goes past the most hexes a start map may have
(`Start::past_the_most`, for tests only):

```text
cargo test --release -p atrium-tiles -- --ignored --nocapture the_steps_of_a_start_map_as_it_grows
ATRIUM_TILES_SIZES=224x224,316x316 cargo test --release ...       those sizes instead
```

A start map from nothing, seed 1, release, 14 cores. The most memory held is `/usr/bin/time -l` of the test's
program, one size a run. "Before" is the first measurement of the time, with nothing made faster, and for the
memory the most it was, before it was worked on ("Where the memory goes", below):

| start map | tiles | pieces | layout | cutting | in all | before | most memory | before |
|---|---|---|---|---|---|---|---|---|
| 30x26 | 780 | 56 | 0.09 s | 0.13 s | 0.2 s | 0.5 s | 0.08 GB | 0.13 GB |
| 70x70 | 4 900 | 270 | 0.42 s | 0.73 s | 1.15 s | 4.2 s | 0.34 GB | 0.55 GB |
| 100x100 | 10 000 | 524 | 0.76 s | 1.5 s | 2.3 s | 9.9 s | 0.67 GB | 1.05 GB |
| 158x158 | 24 964 | 1 254 | 2.0 s | 4.1 s | 6.1 s | 40 s | 1.5 GB | 2.5 GB |
| 224x224 | 50 176 | 2 438 | 4.3 s | 7.7 s | 12.0 s | 90 s | 2.8 GB | 4.6 GB |
| 316x316 | 99 856 | 4 736 | 9.8 s | 21.1 s | 30.9 s | 295 s | 5.6 GB | 9.4 GB |

Nothing breaks at a hundred thousand tiles, and the start rules themselves cost nothing (50 ms). The test prints
`made`, one number from the fingerprints of every piece: it is the same before and after everything below at
the four sizes it was taken at before any change (30x26 `56a91c39f4d3b9af`, 70x70 `b90a5b806b2ed3da`, 100x100
`13bb448dd6f0afae`, 158x158 `26f1606133f49cae`). The two largest have no number from before the first fixes:
316x316 (`082c01517db42cbb`) is unchanged since before the path's, 224x224 (`bceea269de796207`) since before the
last three (the regions' rows, the land's shores, the levels on every core). A change that is meant to make the
generator faster and nothing else must leave them as they are; they are of this code on this machine.

### What was slow, and what was done (2026-12-10)

Every step but two grew faster than the map, and each for the same reason: a question about one place was put
to everything of its kind on the whole map. None of the fixes changes an answer; each asks only what is near,
with the same arithmetic, and has a test that puts the question both ways.

| step | 780 tiles | 10 000 | 99 856 | before, at 99 856 | what it was |
|---|---|---|---|---|---|
| `notes` | 12 ms | 0.31 s | 7.6 s | 78 s | every metre of every index line measured its distance to the whole rim, the whole path and every tree in the line's box. Now the rim, the path and the trees are in buckets (`svg::contour_numbers::Taken`, `Outline`). |
| trees, pools, reeds (was `scatter`) | 24 ms | 0.34 s | 5.8 s | 74 s | every candidate measured every line and every pool, and asked every region whether it was inside it. Now `scatter::nearby::Nearby`: lines and ponds in buckets, and each region's edges in rows 4 m high, so the sea (one region whose ring has every shore) is not asked edge by edge. |
| `shading` | 17 ms | 0.16 s | 1.5 s | 49 s | each of the 1 m cells asked every pond and every pool whether it was in it. Now `layout::PoolIndex`. |
| `path` | 1 ms | 27 ms | 0.7 s | 33 s | the flood that says which rim hexes can reach each other, and the search, kept what they knew in sorted maps of (hex, door) and looked the rules of every door up in the maps of the grounds and the links. Now the rules are read once into a table with a place per hex, and a search keeps flat arrays (`path::terrain`). |
| `relief` | 68 ms | 0.73 s | 8.2 s | 30 s | four things: each point asked a hash table about the hill of its tile and of the six round it (now a table with a place per tile, `hills::ByHex`); and three more: the ground under a point looked at every edge of its 1 m row (now cells 32 m wide, `height::locate`); a sample of open water looked through nearly two thousand 8 m buckets for land within 175 m (now the land's shores have their own index with 32 m buckets, `bed::Mouth`); and the levels of the height lines were traced one after the other (now on every core). The heights were also grown past the rim twice; once now. |
| the pieces written, with their water | 20 ms | 0.16 s | 2.0 s | 17 s | each piece went through every shape of the sheet and every ring of the outline. Now what reaches a piece is listed once (`svg::by_piece`). (It also writes the text of the parts now, which the sheet did.) |
| `sheet` | 5 ms | 0.09 s | 2.3 s | 9.3 s | it kept pace with the map, on one core: the land's shading (hundreds of thousands of strips, each placed and written as text) was 270 of its 470 ms at 4900 tiles and the height lines 88. Now nothing is written there at all: a part keeps its points and is written when a piece takes it whole, on the core that writes the piece, and a part a piece cuts (the foot line of the land is one line round the whole map) is written from what is left of it, so its whole text is never made. A line's numbers are written straight into its text. |
| `chains` | 43 ms | 0.24 s | 1.6 s | 1.6 s | untouched. |

What is still slower than it need be, measured but not yet looked into: `notes` still grows faster than the
map (a number is checked against every label placed so far, and whether a ring of ticks is the innermost is
asked of every other ring whose box holds it) and is as long as the relief at 99 856 tiles; `pools` is 4.0 s
of the 5.8 s there. The sampling in `relief` is the largest step at every size, on every core already: a
profile of it at 25 thousand tiles has two thirds of a land point's time in the borders near it, the foredune
(the nearest sea shore within 75 m is searched for under every point of sand, also where there is none) and the
hills, and a list is allocated for every point.

### Where the memory goes (2026-12-10)

The same measurement with `ATRIUM_TILES_MEMORY=1` before it says, for every step, what it left held, the most
that was held while it ran, and what the system had for the program after it; and at the end what the layout,
the pieces and what is kept for the next layout hold. The tests' program counts every allocation for it
(`counted.rs`; the count is off unless asked, and the times of such a run are not the times).

It was 94 KB a tile, and most of it was the drawing held more than once. At 70x70, in MB:

| | held at most | the system has, at the end | what was done |
|---|---|---|---|
| before | 462 | | |
| the shading's strips let go when the sheet has them | 379 | | they were kept until the pieces were cut |
| a part keeps no text | 341 | | every part of the sheet had its points and its text, and the text of a part that a piece cuts was never read |
| the heights held once | 312 | 510 | they were held as sampled and again grown past the rim; now grown, with a bit a point for what is inside the map (`contours::Inside`) |
| the height lines joined from one sorted list | 307 | 446 | a table with a small list per crossing was ten times the pieces of line themselves: 85 MB for a moment |
| a strip is made where the view puts it | 307 | 363 | the sheet takes its corners as they are; before, a strip was points with a height each and the sheet's part a second copy |
| the tints of the water on two sheets, held once | 288 | 346 | the drawing's sheet and the water's own each had a copy |

(What the system has was first read after the third; in a run that does not count, `/usr/bin/time -l` says
0.55 GB before all of it and 0.34 GB after.)

So 462 to 288 MB held at most and 0.55 to 0.34 GB for the system, about 59 KB a tile, with the same pieces
(`made` at all six sizes) and a little less time. The two numbers differ because memory that is given back is
kept by the allocator: what the system has is what was ever held at one time of each size, which is why a
step that holds much for a moment (the tracing) costs as much as one that keeps it.

What holds the rest at 70x70: the pieces themselves 130 MB (their text about 75, the water's samples about
35, the heights 18), the sheet 85 (the shading's strips 58), the layout 62 (the samples 16, the height lines,
the surface 13). The pieces are what the generator hands over, so the next step is not in the generator alone:
a piece whose text nobody reads (the app reads only the pieces that changed) need not be written.

Things that look wrong and are right:

- **A part has no text.** It was written once and copied into each piece that took it whole, which looks
  cheaper than writing it for each. A part is taken whole by one piece, or by the few whose margins it lies
  in, and the pieces are written on every core, so the writing costs less there than it did on the sheet; and
  the text was half of what a sheet held.
- **The shading knows the view.** `Shading::new` takes the drawing, not the layout, and its strips are on the
  page already. From above that is where they are on the map, so the tests read them as before.
- **The sum that grows the heights past the rim starts at minus nothing**, as the sum of an iterator of
  numbers does: the same bits where every neighbour is minus nothing.

Things that look wrong and are right:

- **A bucket search may be handed a segment that is too far, never miss one that is near.** A distance that
  comes out exactly at the limit can belong to a segment whose box is a hair outside the square asked about,
  so every "within" question looks `SLACK` (a thousandth of a millimetre) wider than asked and then applies
  the real limit to each segment. Without it the answer at an exact limit could differ from asking everything.
- **`<=` and `>=` are two questions.** "Is anything within 2.5 m" and "is everything at least 2.5 m away" differ
  at exactly 2.5 m, so `SegmentIndex` has `reaches` and `clear_by` and each caller uses the one its old loop used.
- **The ground finder breaks a tie by the number of the edge.** Where two edges cross a ray at one place, the
  old row scan kept the first it met; the cells meet edges in another order, so the first is said outright.
- **A region is asked through its own rows, not through the ground finder.** They agree except for a point
  exactly on a boundary, and "the same bytes" has no "except".
- **The most hexes of a start map is ten thousand, and it is the app's number, not the generator's.** It was
  the arranging's 5000 until 2026-12-20 (Pascal, after the app was measured at 100x100: "Raise to 10,000"). The
  generator makes ten times that, but every edit still lays the whole map out and cuts it again (0.46 s of the
  0.49 s a usual tile takes at 70x70 in the app, 0.87 of 0.93 s at 100x100), and the app holds every chunk:
  2.4 GB at 70x70 and 4.2 GB at 100x100, of which the generator's part is a tenth. The arranging of `--pick`
  keeps 5000, which is its own reason: it looks at every hex for each one it places. The start tests run at
  100x100 on the three coasts; the Dutch shore wobbles by 0.22 of the sea's width, so the check of the sea belt
  allows that and not a fixed two tiles.

### What one painted tile changes (2026-12-10)

An edit lays the whole map out and cuts it again (the heights excepted, see the next section), and the app
then draws the pieces whose fingerprint changed. How many those are, and why some are far from the tile, is a measurement of its own, also not run with the
others:

```text
cargo test --release -p atrium-tiles -- --ignored --nocapture what_one_painted_tile_changes
```

It paints one tile to wood (a wood to pasture), for the tile in the middle of a start map and sixteen spread
over it, and says for each how many pieces changed, how many of them more than 150 m from the tile, in which
part (the drawing, or only the water under it), and how far from the tile each part of the layout differs to
the bit. Seed 1:

| start map | pieces | fewest changed | the middle of the seventeen | most | more than 150 m away, of all that changed |
|---|---|---|---|---|---|
| 44x36 | 108 | 1 | 9 | 51 | 113 of 207 |
| 70x70 | 270 | 2 | 7 | 114 | 203 of 302 |

So a tile usually changes the handful of pieces round it, and the "half the map" of the first measurement was
the tile in the middle, which is the worst there is. Four things carry a change far, and each was found by the
layout's parts differing farther than the tile reaches:

- **The path gets other ends** (the middle tile of both maps, a lake tile: 51 of 108 and 114 of 270 pieces).
  The path is one route across the whole map between two ends chosen for the whole map, so a tile can move
  all of it. One tile in seventeen did; one more made it take another way near the tile, which is local.
- **A border is cut into even steps over its whole length** (`chains::smooth::evenly`). A coast, a lake shore
  or a wood's edge is one chain from junction to junction, up to the length of the map; a tile that moves a
  junction or adds one changes the chain's length, so every one of its 3 m points lands somewhere else, by up
  to 1.5 m along the line, and the Gaussian mean is taken of other points. The line is nearly where it was
  and not one byte of it is the same: the heights beside it, the height lines, their numbers and the shading
  follow. This is the common one: 39 and 38 pieces for a sand tile on the west coast, to 830 m.
- **Reeds are walked at 2.5 m steps from the start of their line** (`scatter::reeds::walk`), so a shore that
  changes near the tile moves every clump after it on that shore (to 750 m, a few pieces).
- **The water of a lake moves as one solve over the lake** (`layout::lakes`). A change of its shore anywhere
  changes the flow everywhere in it in the last bit (0.0000001 m/s where the water moves 0.5 to 0.9 m/s):
  17 pieces to 1270 m with the same drawing, heights and trees, read again for their water.

None of the four is bounded yet, and that is a choice: bounding the borders and the reeds changes where every
border and clump of every map is (by less than a step, but all goldens), and an edit's wait is not there. At
70x70 the layout and the cutting of the whole map were 1.6 s of every edit, whatever it changed, and reading
and drawing the changed pieces 8 ms a piece: 0.06 s for the usual tile, 0.9 s for the worst. The whole-map
work was therefore made faster first (the sheet and the hills, above: 1.6 s to 1.2 s). The carriers matter
again when only what an edit reaches is laid out and cut: they are what makes that reach long.

### After a drawn way only the paths and what keeps clear of them are laid out again (2026-12-13)

A drawn way took 190 ms from release to screen, 88 ms of it the layout of the whole map made again, the water
chains (42 ms), the pools (18) and the lakes (9) first, though a way changes none of them (Pascal: "make it faster").
`Layout::kept` now also keeps the layout without its paths, trees, reeds and pools (`Ground`): the map without its
ways, the seed, the regions, chains, ponds, lines, the generated path, the surface, the lakes, the warp, the heights
sampled every metre whole, and every pool that may be made (`scatter::pools::Candidate`). `Layout::timed_after`
takes it when the new map is that map with other ways and the same seed, and makes again only the drawn paths and
the scatter; any other edit lays the map out whole, as before.

- **The pools are found without the paths and chosen with them.** A pool keeps clear of the paths, so the pools
  changed with a way, and finding them was 22 of the 30 ms left. Every check but the paths' is made once (the
  candidates, in the order they were made); `pools::build` then keeps, in that order, those clear of the paths, and
  of a trough's those clear of the pools of their kind kept before them, which is what the one pass did, to the bit.
- **The shading is made again** though it is of the heights: it shades a cell in a pool as water, and the pools move
  with the paths.
- **The same, to the bit**: `a_layout_made_after_one_of_the_same_ground_with_other_ways_is_the_layout_made_whole`
  holds the drawing, every piece's fingerprint and the summary against a layout made whole, for ways drawn, joined,
  taken away, and the generated path erased.

Measured in the window (`--timings`, four drags): the layout 9 to 11 ms (it was 87 to 90), a way on screen 105 to
129 ms (it was 184 to 202). Kept costs the heights twice, whole and as samples.

**Then only the pieces a way reaches are written** (`pieces_timed_after(kept, earlier)`, the pieces cut before). The
pieces carry what the next pieces take again:

- *Each piece's print of what it was given* (`given` in `svg/pieces.rs`): the parts of the drawing and of its water
  that reach into it, with their groups and shapes and what of them is written, and the outline's rings near it. A
  piece's text is written from these alone, so a piece given the same takes the text it had, after any edit (since
  2026-12-17: "A piece is taken after any edit", below, which also says what is taken of its water and grounds).
  Where a shape is in its group is left out of the print: a drawing is not written from it, and with it one label
  more early in the labels made every later piece look changed (24 of 56 pieces were written again for a way that
  reached one).
- *The shading*, kept with a print of the pools (`pools_print`): taken again on the same ground
  (`Layout::ground_id`) when the pools are the same, and else by runs of rows (since 2026-12-17: "The drifts
  are the ground's, and the shading is taken by runs of rows", below).
- *The notes of the heights alone* (`OfGround`: the half-way lines, the ticks, the spot heights); the labels keep
  clear of the paths and trees and are placed again.

The same test holds every piece (its fingerprint, drawing, heights, grounds and water) against pieces cut whole, and
that pieces are taken. Measured: the pieces 18 to 22 ms (they were 75 to 79: the notes 2, the sheet 4, the pieces
written 5, their fingerprints 6), a way on screen in 55 to 71 ms, of which the chunk the window draws again from the
piece is 17 ms a chunk and the layout 9 to 12 (its trees 7). The pieces hold the shading for the next cut
(`Pieces::held_bytes` counts it).

### What an edit waited for (2026-12-17)

A painted tile took 2.9 s on a 70x70 start map before anything was on screen, and less on a smaller map, though it
changes the same few pieces (Pascal: "if i start it 20x20 then make a change its faster then 70x70.. this shouldnt
be"). Nearly all of it was the whole map laid out and cut again; the 32 chunks it changed were 0.37 s. Five things
were waiting, none of them the work itself. Each answer is the same (`made` of 70x70 `79c99d3182012604` and of
30x26 `b64d11c9ebfa18b2`, before and after):

| | before | after |
|---|---|---|
| the water of the pieces, thread time | 11.3 s | 1.2 s |
| the pieces written | 912 ms | 209 ms |
| the lakes and the bed they shape | 669 ms | 325 ms |
| the sea's currents | (inside the pieces) | 292 ms |
| the shading | 165 ms | 84 ms |
| the heights and fingerprints | 100 ms | 40 ms |
| a painted tile on 70x70, layout + pieces + its chunks | 1.07 + 1.47 + 0.37 = 2.9 s | 0.73 + 0.84 + 0.36 = 1.9 s |
| a usual tile on 70x70 (4 chunks) | | 0.73 + 0.82 + 0.05 = 1.6 s |
| a painted tile on 20x20 | | 0.12 + 0.17 + 0.09 = 0.38 s |

- **The sea's currents are solved before the pieces are written** (`layout.currents()` in `svg/pieces.rs`). They
  are made on first asking, and the first piece of sea asked while every other piece's thread waited on the lock:
  half the water's thread time was waiting. The fields of the crop were found the same way already.
- **A segment index knows the box round all its segments** (`SegmentIndex::wholly_beyond`): asked for the nearest
  within 250 m from far off, as the tide is from every sample of a long lake to the border at its mouth, it walked
  every empty ring of 8 m buckets out to 250 m (4,000 buckets) to answer "nothing". Now a point farther than the
  reach (and `SLACK`) from the box is answered at once, with the same number. This one sped up the water, the
  shading and the lakes.
- **The heights under a basin's cells are read on every core** (`Basin::new`): a river's lake has nearly 6,000
  cells, each a full height, and it is read seven times a layout (the five rounds of the mouth's bed and the two
  at high and low water); 42 to 5.5 ms each. The lakes are solved on every core too, though one lake is most of it.
- **The heights and fingerprints of the pieces written afresh are made on every core**; a taken piece keeps its own.
- **The questions the currents put to the beach are asked on every core** (135 ms of the currents', on one).

Left, of an edit on 70x70, after the lakes and the currents are kept and the steps below are made faster: every
step is still of the whole map (`docs/map-creation-speed-plan.md` has the round that takes pieces after any edit).

### A solve is kept when what it is solved from is the same (2026-12-17)

After any edit the river's lake was solved seven times again and the sea's currents five rounds again, 0.6 s
together on a 70x70 map, though most edits touch neither. Both are now taken from the layout before when their
input is the same to the bit, and solved when it is not:

| a painted tile on 70x70 | before | after |
|---|---|---|
| the lakes and the bed they shape | 325 ms | 50 to 55 ms |
| the sea's currents | 270 to 290 ms | 24 to 27 ms (the questions to the beach, then the comparison) |
| layout + pieces + its 4 chunks | 0.73 + 0.82 + 0.02 = 1.6 s | 0.47 + 0.55 to 0.61 + 0.02 = 1.1 s |
| in the window, from the edit to the screen | 1.62 to 1.69 s | 1.12 s |
| a tile near the beach (32 chunks; the currents are solved again) | 1.6 s | 1.45 s |

- **The key is what the solver is handed, not what the edit was.** A lake's field is a function of the cells
  given to `solve` and nothing else (which cells, each one's depth, what lies beyond its four faces, what is put
  in, whether it is held, whether the bed holds the water back), so `lakes::Memo` keeps those with the field and
  compares them (`lakes/build.rs`). The currents are a function of the grid and of `depth`, `from_land` and `open`
  once the domain is made, so `Circulation` keeps those and `solve` compares them before its five rounds
  (`height/circulation.rs`). There is no reasoning about how far an edit reaches and no print that can forget an
  input: a new thing the solver reads is in the comparison because it is in what the solver reads. Do not replace
  this with a print of the map round the lake; that is the kind of key that goes stale.
- **Numbers are compared by their bits**, not with `==`: -0.0 and 0.0 are equal to `==` and give another answer
  to `1.0 / x`, and a NaN is never equal to itself, which would solve every time.
- **Where it is carried.** The lake solves of a layout go with its ground into `Kept` and to `timed_after` of the
  next map (`Layout::lake_solves`); the currents are made when the pieces are cut, so `timed_after` moves them
  from the ground it could not use into `Kept::currents` and `pieces_timed_after` takes them
  (`Layout::currents_after`). A layout made with nothing kept solves everything, as before.
- **The check** is the run of 178 edits of `layout/tests/kept.rs`: each layout made after the one before has the
  lakes and the current of a layout made whole, to the bit, and the test fails unless some were taken and some
  solved (2,074 lake solves taken; the current taken 114 times and solved again 67).
- With it, the first bed of the river's mouth and the cells the low water drains over are read on every core
  (`scour::made` 64 ms, `drainage::carved`'s cells 45 ms, each cell its own): this is in the first load too
  (the lakes and the bed 325 to 275 ms).

What it costs: the cells of every solve of the last layout are held beside the fields (`Kept::held_bytes` counts
them), and the currents' two arrays.

### The steps that did a thing many times over, or on one core (2026-12-17)

Each step below is the same to the bit (`made` unchanged), and faster because it stopped doing something again or
alone. Measured on a 70x70 start map, 14 cores, quiet machine:

| step | before | after |
|---|---|---|
| chains | 148 ms | 20 ms |
| pools | 126 ms | 11 ms |
| trees | 38 ms | 4.5 ms |
| notes | 106 ms | 27 ms |
| shading | 84 ms | 54 ms |
| sheet | 38 ms | 10.5 ms |
| relief after an edit | 70 to 120 ms | 36 to 38 ms |
| lakes and the bed, first load (a lake's solve 31 to 12 ms) | 275 ms | 138 ms |
| the sea's currents when solved (a round 41 to 47 ms to 13 to 15) | 270 to 290 ms | 110 to 125 ms |
| first load, layout + pieces | 0.68 + 1.08 s | 0.29 + 0.79 s |
| a usual painted tile, layout + pieces + its 4 chunks | 0.47 + 0.58 + 0.02 = 1.1 s | 0.20 + 0.39 + 0.02 = 0.6 s |
| a tile by the beach (32 chunks, the currents solved again) | 1.45 s | 0.20 + 0.55 + 0.05 = 0.8 s |

What is deliberate and would look wrong to a later reader:

- **Chains settle in rounds of a snapshot** (`chains/settle.rs`): every chain is judged against the chains as the
  round began and the reshaping comes after, in order, so the judging runs on every core. Do not let a reshaped
  chain be seen by later chains of the same round. **A chain that was not reshaped in the round before is judged
  only against the chains that were** (`Obstacles::breaks_among_replacements`): it broke nothing then (one that
  breaks is always reshaped; the rule rests on that), its own line is the same, and a segment's verdict is "any
  obstacle too near", each obstacle judged alone, so only what moved can add a break. The obstacles keep their
  first index and hold the reshaped chains in a small second one (`Obstacles::replace`); building the index of
  everything again was 2.3 ms of a 3.5 ms round, 12 times.
- **Pools and trees are found a column of cells a job** and joined in column order, which is the order they came
  out in before and the order the pieces depend on. In `pools::candidates` the search for the nearest shore
  (`has_swales_near`, nearly all of the 126 ms) comes after "in a patch of the kind, or rolled for a round pool":
  it cannot be stricter, since a round pool is judged at its warped middle, up to 3.8 m from the cell's point.
  `Patches::holding_of` asks only the regions of the kind, so the sea's region costs nothing.
- **Whether a line has another inside it** (`svg/ticks.rs`, `Ring`) is asked of the edges at the point's height
  only, sorted into at most 64 bands: every point of every other line against every edge of the ring was 474
  million edge tests, 60% of the notes. The crossing count is a whole number, so which edges are looked at changes
  nothing; `Ring` and `Point::inside` share the one test (`Point::ray_east_crosses`). This was not among the leads
  a reading of the code gave (those named the numbers' `clear` test and the labels' overlap, 9 ms together): the
  parts were timed first.
- **A `Drawing` is not shared between cores** (its reach and its heights already asked for are a `Cell` and a
  `RefCell`): the notes hand a job the drawing's outline or samples, and each layer of the sheet is written by a
  job with a drawing of its own (`svg/assemble.rs`), whose reach is added to the sheet's after, a lowest and a
  highest. `Layer::ALL` is in the order of cost, so the dearest job starts first; the order the layers are drawn
  in is the order `assemble` takes them, as before.
- **A row of the shading is made whole on its core**, cells, runs and strips with their boxes, and the rows joined
  in order. A flat cell is not skipped before its lookups: it may be a pond or open water with a tint of depth.
- **A height line is looked for only in the 16 by 16 blocks of cells that hold its level** (`contours.rs`,
  `Blocks`), but the cells are still visited row after row, left to right: that order decides where a closed line
  starts. Do not walk block by block. The pieces at a crossing are read beside the piece's place in the sorted
  list, not searched for.
- **The two conjugate-gradient solvers add every sum on one thread in the order of the cells**
  (`lakes/solve.rs`, `circulation.rs` `balance`): a sum in chunks ends in another last bit. So an iteration is
  three passes instead of seven, over rows that hold a cell's diagonal, conductances and neighbours together, and
  not spread over cores (an iteration is 16 µs for a lake and 45 µs for the currents, less than starting threads).
  A face with no cell beyond points at a slot after the last cell that holds 0 for ever, with a conductance of 0:
  it takes exactly nothing from the sum (x - 0 * 0 is x to the bit) and the loop needs no test.

Left then, of a usual painted tile (0.6 s): the pieces written with their water and grounds (180 to 195 ms, all
of them, though 4 changed) and the heights and fingerprints (41), both since taken away (the next section); the
shading (54), the lakes and the bed (50), the relief (37, of which 24 the sampling of the changed cells), the notes
(27), the marram (27), the currents' questions (25) and the chains (20). Of a first load (1.1 s): the relief
(330 ms, a height every metre), the pieces written (190), the lakes (138) and the currents (120).

### A piece is taken after any edit when what it reads is the same (2026-12-17)

Until now only a drawn way took pieces from the pieces before; a painted tile wrote all 270 pieces of a 70x70 map
again, though 4 changed (200 ms, and 41 ms of heights and fingerprints). A piece is made of two things, and each
has its own key now.

**Its text, from the drawing.** `given` prints what `write` writes the piece from, and a piece with the same print
takes the text it had, of its drawing and of its water, on whatever ground. Three things kept every piece from
matching after a tile, each found by printing the groups of one far piece before and after:

- The shading was printed as "the ground's number and the pools" and not by its points, it being most of a
  drawing's points. Any tile is another ground. It is printed by its points now.
- A shape was printed whole when its box reached the piece. A strip of the shading runs along its row as far as
  the tone is the same, a height line and a region's outline cross many pieces, and a change at one end made
  every piece along them look changed. `given` now cuts each part to the piece's square as `path_in` does and
  prints what is left; a group or a path of which nothing is left is not printed, as it is not written. The
  cutting is done twice for a piece that is then written, which costs less than writing all of them (the prints
  are 115 ms of thread time over 270 pieces, they were 45; the writing was 1.3 s).
- The end of a dashed height line is placed by how far along its whole line it is, and comes out a last bit apart
  (464.4999999999998 for 464.5000000000002) when the line changed anywhere, which is the same text. Absolute path
  data is every number to two decimals and nothing else, so `mix_data` prints the hundredths, and the bits only
  where a number is within a millionth of the middle between two hundredths (which way that is written is not for
  a multiplication to say). Relative data (`polygon_data`, the shading's) leaves points out by a test on the
  numbers themselves, so there the bits are printed.

**Its samples, from the layout.** What is read of the layout and not of the sheets has its own rules:

- *The heights* are always read again (9 to 19 ms of thread time for all pieces).
- *The grounds* are read again on another ground. On the same ground they are taken only with the same pools and
  where no crop grows: a track that reaches a field of crop gives the whole field its tramlines, and a way through
  a field cuts it in two, so the grounds of a piece change though the way is drawn nowhere near it. **This was a
  bug before this round**: such a piece kept the tramlines the field had before the way
  (`a_way_by_a_field_of_crop_changes_the_tramlines_of_pieces_it_does_not_reach` fails with the old rule).
- *The water's samples* (depth, kind, flow, the tide's share and fall, where the sea's water came from) are taken
  on the same ground as before, and on another ground when all they are read from is the same
  (`Water::read_again`). A sample is read from its bed and from the ponds and water lines near it (`Read`, whose
  print the water keeps: 15 ms for all pieces), from the ground under it (the piece's grounds, read again and held
  against the earlier ones sample for sample), and then by its kind: a sample of sea from the current, the beach
  and the carved channels, a sample of a lake from the lakes' fields over the piece and the mouth's borders
  (`water::Sources`, which the pieces carry). The current and a lake's field are the same when they are the same
  `Arc` (round B takes them from the layout before); the beach, the channels and the borders are compared by a
  print of what `fall_at_most` and `tide_share` read (`Surface::tide_prints`, 2.7 ms). Reading was 0.8 s of thread
  time for the 192 pieces with water, more than half of it `fall_at_most` (the nearest of the beach's shores for
  every sample of sea).

What is deliberate and would look wrong to a later reader:

- **The beach's print is not of `Beach` whole.** `sandy` is as long as the map has chains, so it differs after any
  edit that makes a border anywhere, and with it in the print every piece of sea was read again after a tile
  inland. Only the shores' own chains are asked of it, so the print holds, for each segment of the shores,
  whether its chain is sand (`Beach::print`).
- **The pieces along the line north 0 never take their water's samples.** Their corner is -0.0 and the samples'
  grid says 0.0, so the point the water asks the ground at and the point the grounds were noted at differ in a
  bit. That the ground is the same at both is very likely and not proven, so `Read::on_the_grounds` says no. It
  is 11 pieces of 270, 3 of them sea.
- **The water's kinds are trusted to say what it asks.** With the bed, the ponds, the lines and the grounds the
  same, every sample has the kind it had, so a piece with no sample of sea is taken though the beach changed.
  Do not move the test of the kinds before the test of the print and the grounds.
- **Taken text is copied, not shared.** Copying the 144 MB of text of all pieces is 1 ms of thread time; an `Arc`
  would save nothing that can be measured.
- **Each piece's fingerprint is made on the core that made its heights.** The water's text is part of it, read
  byte by byte, and on one thread that was most of the 41 ms the step took (now 5; 9 on a first load). The
  fingerprint of the drawing's text is kept with a piece (`Entry::text`) and taken with it.

The net: the 178 edits of `layout::tests::kept` now cut the pieces after every edit with the pieces before it and
hold every piece (its drawing, heights, grounds, water, trees, reeds and fingerprint) against the pieces of the
whole layout: 8,909 of 10,140 pieces took their text, 5,233 of the 8,708 with water took its samples, none
differs. That test takes 56 s (it took 35), so the tiles' tests take 68 s. `made` is unchanged
(`79c99d3182012604`, `b64d11c9ebfa18b2`).

Measured on a 70x70 start map, 14 cores, in the window (`--timings`), from the edit to the screen:

| | before | after |
|---|---|---|
| pieces written, with their water and grounds, a usual tile (266 to 268 of 270 take their text) | 180 to 205 ms | 30 to 55 ms |
| heights and fingerprints | 41 ms | 5 ms |
| the pieces of a usual tile | 425 ms | 200 to 250 ms |
| a usual painted tile | 0.67 s | 0.44 to 0.49 s (layout 0.20, pieces 0.20 to 0.25, chunks 0.02) |
| a tile by the beach (32 chunks; the current is solved again, so the sea's pieces are read again) | 0.84 s | 0.66 s |
| the first path after a painted tile | 0.42 s | 0.21 to 0.23 s |
| the next path | 0.15 s | 0.14 to 0.17 s |
| first load | 1.5 s | 1.43 s |

Left then, of a usual painted tile (0.45 s): in the layout the lakes and the bed (52 ms), the marram (31), the
chains (21) and fifteen steps of about 10; in the pieces the shading (55), the relief (36), the pieces (30 to
55), the notes (27), the currents' questions (24) and the sheet (10).

### The drifts are the ground's, and the shading is taken by runs of rows (2026-12-17)

Two things an edit still made whole, though the edit could not have changed most or any of them. The same pieces
to the bit (`made` unchanged).

- **A way lays no drifts.** The heather, the marram and the dune grass keep off the water and the wrong ground
  and not off a path (`drifts::lay` asks the regions, the surface and the water lines), so a layout of the same
  ground with other ways takes them from the one before, as it takes the pools' candidates (`Ground::drifts`,
  `scatter::build`). They were 45 of the 54 to 65 ms the layout of a drawn way took: measured per step, the cost
  is not the roll or the first look at a place but `fits`, the height of the ground at a dozen places of every
  lobe tried (marram 277 thread ms of 350, dune grass 80 of 110, heather 21 of 24). A painted tile still lays
  them all (40 ms): the ground is another.
- **The shading is taken by runs of rows.** `shading::Kept` is the three layers and, for each run of 8 rows of
  cells, how many strips it gave each overlay of each layer and a print of the pools over it. A path's parts are
  the strips of its overlay run after run, so a run's strips are found in the earlier layers by counting and
  nothing is held twice. A run is taken when the pools over it print the same and the relief says the surface
  under its rows (and the two rows each side that the slope and the rim's means read) is what it was
  (`Relief::as_before`, the same `again` of the prints the heights are sampled by, with the number of the ground
  it compares with). A taken run's strips come overlay after overlay and not in the order its rows gave them:
  the same to the paths, each of which takes its own overlay's strips in the order they come.

Things that look wrong and are right:

- *A run is whole rows of the map, though a tile changes a few columns of them.* A strip is a run of cells with
  one overlay along its row and ends where the overlay changes, so what lies left and right of an edit in the
  same row can not be taken without knowing each strip's place, which the layers do not say.
- *A tile makes a third of the runs again, not the tenth its own rows are.* The prints hold a point changed
  within `REACH` (192 m, the bed of the sea) of anything that differs, rounded out to cells of 64 m: about 600 of
  a 70x70 map's 1,800 rows. That is the heights' rule, and the shading reads nothing the heights do not.
- *The shading taken whole on the same ground is still there* (`Kept::taken_whole`): it copies three `Arc`s and
  the runs' counts, and a path that takes no pool away makes nothing.

Measured on a 70x70 start map, 14 cores, in the window (`--timings`), from the edit to the screen:

| | before | after |
|---|---|---|
| the layout of a drawn way | 54 to 65 ms | 12 to 13 ms |
| the shading after a usual painted tile (151 of 225 runs taken) | 55 ms | 34 ms |
| the shading after a path that takes pools away | 59 ms | 18 ms |
| the first path after a painted tile | 0.21 to 0.23 s | 0.135 s |
| the next path | 0.14 to 0.17 s | 0.10 s |
| a usual painted tile | 0.44 to 0.49 s | 0.44 to 0.46 s |
| a tile by the beach | 0.66 s | 0.68 s |

Over the 178 edits of the kept test, on its small maps (where `REACH` is most of a map), 3,132 of 15,010 runs
are taken and none of the pieces cut with them differs from the pieces cut whole.

Left, of a usual painted tile (0.44 s): in the layout (0.20 s) the lakes and the bed (54 ms), the marram (29),
the chains (19), the pools (12), the path, the flow, the surface and the regions (10 to 11 each) and the dune
grass (9); in the pieces (0.19 s) the relief (42), the shading (34: 18 the runs shaded again, 14 the strips put
into their layers and paths), the notes (31), the pieces (30), the currents' questions (26) and the sheet (13).
The drifts after a tile are taken cell by cell since the section below.

### A step is kept by what it reads: the three keys, and what a new step owes (2026-12-17)

Every step of the layout walks the whole map, so each step added makes every edit slower, on every map, by what
it costs on the whole of it. A step is therefore kept across an edit by one of three keys, and a new step picks
one when it is written. Pascal's rule (2026-12-17): choose what still holds when more things are added.

| what the step reads | its key | where |
|---|---|---|
| the ground, and nothing of the ways | **the same ground**: taken whole when only the ways differ | `Ground`, `scatter::Earlier::OfTheGround` (the pools' candidates, the drifts, the relief, the lakes) |
| the surface near where it stands, and nothing else | **`Changed`**: taken wherever the surface's prints say nothing within `REACH` differs | `height/prints.rs`; the heights sampled, the shading's runs of rows, the drifts' cells |
| something a solver is handed | **the input itself**, compared to the bit | `lakes::Memo`, `Circulation` |

- **`Changed` is one type, made once from the two surfaces' prints** (`Prints::changed_since`), and asked by
  place (`in_box`) or by rows of samples (`in_rows`). Before, the relief had its own flags and the shading its own
  index into them; a third copy for the drifts would have been the third chance to get the rounding wrong.
- **The drifts of a plant are taken cell by cell of its grid** (`drifts::lay`, `drifts::Cells`): with the flat
  list of drifts, how many each cell gave says which are whose, so nothing is held twice. A cell is taken when
  `Changed` says nothing may differ in its box grown by how far a drift reaches (`Planting::reach`). A plant
  that is laid with `lay` is taken so without doing anything for it. What it owes is in `lay`'s own words:
  `grows` and `keeps` answer from the surface alone and from nothing of it past `REACH` of the place asked
  (marram and dune grass ask the distance to the sea up to 160 and 120 m; a `const` assertion in each file
  holds that under `REACH`). A plant that keeps off the paths, the trees or the pools must not be laid there.
- **What a new step owes**: its key; a line in the run of edits of `layout/tests/kept.rs` that holds what it
  made after each edit against a layout made whole, with a count that fails the test unless some was taken and
  some was made; and one run of that test with the key broken on purpose, to see it fail (taking every cell of
  the drifts blindly fails at the first step of the first run). A step with none of the three keys says in its
  README entry what it costs per edit on a 70 by 70 map.
- **A layout can be made ahead: before the pieces of the one before it are cut** (`Layout::timed_ahead`,
  2026-12-17). `timed_after` needs what was `kept` of the layout before, and that is there only once its pieces
  are cut (the heights and the sea's current are made with the pieces), so a second edit waited for all of the
  first. A layout made whole reads of the one before only what that one's layout made (`OfAnotherGround`: the
  lakes' solves, the surface's prints, the drifts and their cells), so that is handed on as copies (`Ahead`)
  and the next layout made from it at once; `LaidAhead::after` then leaves `kept` as `timed_after` would, and
  it is the only way to the layout, so its pieces cannot be cut without it. A map that differs only in its ways
  is given back: its layout is the kept ground with its heights. What a new step owes for this: what a layout
  made whole takes of the one before goes in `OfAnotherGround` and nowhere else, and must be made by the
  layout, not when its pieces are cut. The run of edits makes two layouts of three ahead and holds each
  against a layout made whole (118 of 178), every count of what is taken the same as with none made ahead.

Things that look wrong and are right:

- *The lakes and the bed are still 53 ms of every tile, though every solve is taken.* Measured: the first bed
  3.6 ms, seven times the cells of every lake built and held against the solves kept (3.9 ms each, 27 ms), five
  rounds of the bed (1.9 ms each), the channels 7.9, the prints 5.4. The cells are built to be compared, which is
  the key ("the input itself"); a print of the map round a lake in their place is the stale key the section on
  the solves warns against. Not changed.
- *The pools' candidates (12 ms) are not taken by `Changed`*, though they do not read the paths: they read the
  warp, which is of the whole map's held lines, and order their troughs over the map.

Measured on a 70x70 start map, 14 cores:

| | before | after |
|---|---|---|
| heather, marram and dune grass after a usual painted tile | 43 ms | 2.8 ms |
| the same after a tile by the beach | 43 ms | 20 ms |
| the layout of a usual painted tile | 205 ms | 167 to 176 ms |
| a usual painted tile, in the window, from the edit to the screen | 0.44 to 0.46 s | 0.41 to 0.44 s |

Over the 178 edits of the kept test 2,271,521 of 5,883,028 cells of the plants' grids take their drifts, and
every drift is that of the layout made whole.

### The path waits for the heights, and measures them (2026-12-19)

The generated path now walks the surface (decisions, "The generated path walks the ground"), so it is found after the
lakes and the bed they shape, and its search measures every hex it may enter: six half steps from the centre to a door
(along a dike, from the middle of its crest), cut every 2 m or less, about 46 heights a hex (223 thousand on a 70x70
start map), each 1.5 µs on one core, on every core. Its key is "the surface near where it stands" (`Changed`) and the
print of its warped points: after an edit a hex takes its half steps from the layout before where neither differs
(`path/measure.rs`). A drawn way costs nothing more: the generated path is the ground's and is taken whole with it. The
ends are chosen on the level as before (the same floods, about 12 ms at 70x70), the search is what it was, and it is run
again when the line it lays is too steep somewhere, with every door near a too steep stretch closed at once. Measured as
the `path` step of `Layout::timed` and of `Layout::timed_after`, start maps of seed 1, release, the minimum of 5 runs on
14 cores while other builds ran (so read the differences, not the totals):

| | before | after | of which measuring the heights |
|---|---|---|---|
| 30x26, laid out whole | 1.2 ms | 7.9 ms | 6.0 ms |
| 30x26, after a painted tile in the middle | 1.2 ms | 7.4 ms | 5.5 ms (`Changed` reaches 192 m: most of a small map) |
| 70x70, laid out whole | 11.7 ms | 37 ms | 16 ms |
| 70x70, after a painted tile in the middle | 11.5 ms | 25 ms | 8.6 ms (six in ten hexes taken) |
| after a drawn way | 0 | 0 | 0 |

### After an edit the heights are sampled only where the surface differs (2026-12-10)

The heights sampled every metre were the largest step of an edit (350 ms of 1.2 s at 70x70), and nearly all
of them come out the same. So a layout can be handed what was kept of the one before:

```rust
let (layout, steps) = Layout::timed_after(&map, seed, kept.as_mut()); // `None` the first time
let (pieces, times) = layout.pieces_timed_after(kept.as_ref(), earlier.as_ref()); // the pieces cut before
let kept = Some(layout.kept());                                         // for the layout after the next edit
```

The pieces are the same with it and without, to the bit. What is kept is the samples (8 bytes a square metre
of the map's box, about 30 MB at 70x70; twice that since 2026-12-13, see below) and one number for every 64 m cell of the grid that says what the surface
held near that cell (`layout/height/prints.rs`): the edges the ground is found from, the segments of the
borders and of the lines with what they are, ponds, the ends of lines in open water, hills, sandbanks, all in
the order the surface holds them. A cell is sampled again when its number or that of a cell within 192 m
differs, which is farther than anything a height is made of looks (the bed of the sea, 175 m, is the
farthest); when the seed, the bounds or the mouth differ, every cell is. The lowest, the highest and the
deepest of a map are kept per cell and put together again, and the height lines are traced over the whole
grid as before (48 ms at 70x70).

| 70x70, seed 1 | relief before | after | pieces before | after | the edit, in all, before | after |
|---|---|---|---|---|---|---|
| a usual tile (row 26, column 26, 4 pieces) | 370 ms | 74 ms | 772 ms | 460 ms | 1.23 s | 0.92 s |
| the middle tile (the path moves, 114 pieces) | 350 ms | 109 ms | 822 ms | 516 ms | 2.12 s | 1.78 s |

On a small map there is little to win: at 30x26 most of the map is within reach of any tile, and the relief
goes from 66 to 56 ms.

It rests on two things no compiler checks: that everything a height is made of is noted, and that nothing
looks farther than 192 m. The first is helped by the prints naming every field of the surface (a new field
does not compile until it is noted or passed over on purpose). Both are checked by
`layout::tests::kept`: 178 edits of every kind there is (every kind of tile on one place after the other, the
sea and its shore, a line that grows a tile at a time, raised and lowered tiles, tiles taken out of the rim
and added past it), each laid out after the one before, and each relief held against the one taken whole:
every sample, height line and number to the bit. 159 of them sampled a part of the map and not all of it.
The reasons for what a cell's number is made of (which chain a segment is of as its place among the cell's
chains, the 32 m round a cell, the ground at its middle) are in the module's own text.

The same numbers can serve the steps that are still whole (the shading, each piece's heights, the sheet, the
pools); they do not yet.

## Known gaps

- Surveyed heights (the entry of that name under "Decisions that look wrong and are right"). The north-west corner of Texel
  (64 land tiles, x 110 000 to 115 000 north of y = 575 000) is in no AHN sheet and has the generator's heights; land below the
  sea is not drawn (cut at 0); a tile's mean loses the peaks (24.7 m is 21.5 m at 75 m a tile); a map drawn in proportion
  has its hills about five times too steep unless its heights are in proportion too (`--in-proportion`, only `posbank.map`); a map with heights has no share code; and a coast a tile off the true one
  (the picture's) is kept as drawn: the heights there are those of the tile's own hexagon.
- The Wadden islands (the entry "The Wadden islands: the kind map is made from TOP10NL's land use and LGN's classes" under "Decisions that
  look wrong and are right"): no dikes, ditches, roads or villages (LGN has buildings and roads, there is no kind for a village); the
  tidal flats are sea; sandbanks are not drawn; the dunes' heights are tile means.
- Slate (round 1 of the Cornish coast, 2026-12-19). The wall and the slope are one tone and one turf: the rock's
  zones (dark at the water, orange lichen on the ledges, pale grey crags higher up, `docs/coast-look-references.md`
  section 7) are the look round's, and so are the outcrops through the turf of the slope that the sketches show,
  the thrift, sea campion, heather and gorse, and the turf's winter brown. The wall is the published 12 m at every
  height of cliff, where photographs show it a quarter to a half of the cliff's whole height: half of plain slate's
  24 m, but an eighth of a 100 m headland. A sheltered coast's lower wall (the figures give none) is not told from
  an exposed one. No reefs, stacks, boulder beach, sea caves or zawns; a cove is two cliffs only where the person
  paints it so. Where slate meets chalk, the two are blended over 30 m (a map no coast has). A chalk ridge
  rising from its neck stands at up to 1 in 1 there (the class tests leave chalk out of the ridge map), and where
  chalk, heath and marsh meet, the scarp leans 1.06 within 3 m of the point (`AT_A_JUNCTION`).

- Chalk (rounds 1 and 2 of the chalk coast, 2026-12-19). The cliff is a plain face: no ledges stepping down to the
  shingle (the ledges sketch), fallen blocks only as the heaps at its foot (`height/blocks.rs`), no notch and no overhang; the platform is the bed's slope only, with
  none of its channels (0.4 to 1 m deep), weed zones or boulder arcs. The map app paints the face, its soil band, its
  splash zone and a shingle foot itself (map app README, "The face"), the foot as wide as the shore's plan makes it
  (`rock::FOOT_UNDER`, `FOOT_SEA_REACH`). A cove's valley reaches the beach only
  where the person paints sand at its mouth; the figures say a dry valley hangs 12 to 18 m over the beach and only a
  river valley reaches it, so the cove sketch's valley hangs. No stack and no arch: a lone chalk tile in the sea is a
  stack a tile wide, 16 m high plain and a 49 m pyramid raised, 644 m² at high water, with no foot; three raised tiles
  in a row off a point stand 44 to 55 m with a sea hex between each two; a one-tile bay in a raised shore is a notch
  29 m wide whose foot is 15 m from both sides, so it is a beach with the faces set back. A stack smaller than a hex
  (Old Harry is a few metres across) would be a feature of its own under the tiles, placed at a point's tip and laid
  as a pond is (a list the surface holds, a profile round each, noted in the prints), about one file and a step; not
  built. The cliff stands only at the sea: chalk at a lake comes down under its scarp, as to a pond or a stream. Rings
  count a pond, a lake or a water
  line in a raised down as its edge, so a pond in a down sits in a dell of 12 m a ring; nothing makes a down's
  stream a dry valley. A map with a down over 40 m is drawn with contours every 5 m, so its dunes and fields lose
  their lines. Valleys closer together than their sides need (two painted four tiles apart under a down of seven
  rings) leave the stretch between them a ridge lower than the down, which is right for the slopes but may surprise a
  person who painted the stretch to stand high; a dry valley's width and depth were not found, so the floor's width is
  by eye. A valley is noted in the prints over all its sides reach, up to some 200 m beyond its tiles for a down 85 m
  high, so an edit near a valley redraws that much. The feet's shares and the valleys' cuts cost the
  surface step 2 ms on a 30 by 26 map with a chalk coast (three valleys) and 6 ms on a 70 by 70 one (twelve), and the
  relief step about a tenth more (best of five alternated runs: 65 to 73 ms and 303 to 341 ms).
- The sea's still water over a slufter (format 4 above) and a channel that comes to the sea through a dike's foot:
  the strip of a line's water past its end dug the dike's skirt (ground of 0 to 0.3 m on the sea's side) down to
  under 0 as soon as it began, a step of 0.3 m, found by the step test once chalk changed the random maps
  (`sections::water_lines`). It now digs from the ground as it fades; no approved picture or snapshot changed.
- A pocket beach's cove has no rip and its plan is a U, not an arc (`height/pocket.rs`, above). Its bed is the sea's Dutch
  shelf of 1 in 50, so at low water the whole cove and far past its mouth is bare: a Cornish cove's bed falls to several metres
  within 100 m, which a sea of its own kind would say. Its sand is the Dutch sand's colour; Porthcurno's is "pale, biodiverse
  shellsands" (`docs/cornwall-coast-figures.md` section 5). A colour per beach would be a colour the shore's run carries (the
  run is already found, `pocket::shares`), drawn by the drawing's sand fill and the map app's sand tint from it; a colour per
  map a word in the map's text, as `storm` is. Neither is built. A shore of sand a few metres long, a sixth of a hex between
  two shoulders, is a pocket beach by the rule (the 70 by 70 start map's 17 m one); a least length was not set.
- The generated path has no zigzag: above a gradient of about 0.25 a real path climbs a slope in switchbacks (Llobera and
  Sluckin 2007), and here it goes straight up to 0.45 and finds another way past it; on a hex of 29 m nothing smaller can
  turn. Tobler's cost sees only the gradient along the way, so a stretch along the contour of a steep side costs what
  the flat does: the path takes a valley's floor or a ridge's crest where those are shorter or lower, not because a
  side is steep across it (a cross slope has no published walking cost here). A path cut level into a cliff's slope,
  and steps where it is steeper, are the drawing's and the model's to make, and neither does (the app drapes the path
  over the ground). The steepest stretch is measured over 2 m; a step of the ground shorter than that (a bank's lip) is
  averaged over it.

- The relief with a direction is not everywhere it could be: the sand's own wander is not stretched along the shore
  within 150 m of the sea (the optional anisotropy was not built), and the lee of a foredune and the damp ground's swales
  are only as straight as the distance to the shore is: at a medial axis (a bay, the inside of a spit) the swale
  contours kink, because the nearest shore changes. The notch of the foredune is a smooth dip to 4.8 m and not a
  breach down to the beach, and a foredune with a pond or ditch in its lee is cut by the 12 m hill rule, not
  shaped like a blowout.
- A foredune of 7 to 10 m puts a map of the sea and its sand country up to a contour interval of 1 m (the interval follows the
  highest land), and where a raised sand tile is laid over it the two used to stack (the hills summed on top); now they
  combine (decision 5 above) and a raised tile on the ridge stands at most 1.5 m over the higher of the dune and a hill on
  sand far from the sea. The half-metre swales of a damp patch are then not drawn on such a map.
  Measured on 14 start maps at 30x26: the highest land went from 13 to 16 m before the foredune to 13 to 19 m with
  it, and five of them passed 16 m, where the interval used to become 2 m and the dunes lost half their lines. The
  step to 2 m was therefore moved from 16 m to 20 m (`interval_for`): a dune coast keeps its lines every metre.
- The swales' spacing is 20 m, but the contours show 18 to 22 m because the wobble moves the phase: the measured
  swing is within the 15 to 25 m asked for, not narrower. The outline of a long pool is only gently irregular (a fifth of
  its width at most), smoother than the lake shore beside it. A damp patch under three tiles within reach has long pools by
  the same rule but not a guaranteed count (`uiterwaard.map` seed 3 has 4 on 1926 m2, one per 481 m2, denser than the asked
  600 to 1000 because a patch that small is mostly edge). The highest plain hill (no foredune under it) is 15.1 m (start seed 4), 0.1 m over
  the 15 m asked for; the test bounds it at 15.2 m. The hills' steep sides at water are pre-existing and untouched.
- No placed things: no camp, mill, pumping station, bird hide or other building, and nothing placed
  because of what the land is (a pond beside a wood, a path to a gate).
- No animals and no sound points; nothing to hear yet.
- The 3D model does not have, and needs next: hedges, fences, scrub and the other things that stand on borders;
  reeds; gates and bridges (the path crosses a ditch at the level of its banks but there is no deck, rail or posts);
  the perched pools of bogs and damp meadows; and the cut soil face along the rim, so the map is a slab of paper
  with no thickness. There is no export to scene features (what an engine would place: sound points, animals).
- The file is large: one detail level only, a lattice of 0.53 m everywhere, so flat pasture costs as many triangles
  as a dune (6 144 a hex, 6 to 7 MB for 35 hexes, 180 to 200 KB a hex). A coarser far lattice, or one that is finer
  only near lines and steep ground, needs a lattice that is not the same for every hex, see the decisions.
- The ground has a flat colour per kind and no texture, so a kind is one tone; the texture coordinates are there (world
  metres) for when it has one. Trees are placeholders (see the decisions) and every tree is upright and unrotated.
- The model's path ribbon is one flat-coloured strip with no verge, and the water is one flat sheet at 0 with no waves
  or depth colour. Its flow is recorded (`_FLOW`) but nothing moves: no animation, no foam, and nothing reads the
  direction yet, neither a shader nor the sound.
- The flow's speed is one number per kind of line (stream 0.4, canal 0.05, ditch 0.02, creeks 0.3 m/s) and a profile
  across the channel: it does not change with the depth, the width where a line widens, a bend, a drop or the rain, and
  it is the same on the whole length of a line from its source to its mouth.
- Tides do not turn the creeks: a marsh's creeks always run to the sea, though a real tidal creek runs both ways in a
  day. Making them reverse needs a clock the layout does not have, and the direction would then not be one value on a
  line.
- No flow inside a pond or the sea, and none in a lake that has no outlet: the sheet over them has exactly zero flow,
  so a stream's current stops at a pond's shore. A lake that carries water through has the field of `layout/lakes`
  (see "Open water moves" in the decisions). A line's reach (half its width plus 1.5 m) is what a shader sees of a
  stream's mouth, and a straight line's 4.5 m under the shore is in it.
- Arranged maps never put two lines of one family side by side, so `--pick` cannot make a ditch that
  runs up to a canal or a stream that joins a ditch; write those by hand. A walk that is stuck in
  the corner of the spiral becomes two chains.
- Trees do not avoid each other, so a lane's willows overlap the trees of a wood it runs through or
  beside. The row is cut only where the path crosses it, never for a gate or a bridge elsewhere.
- A planted lane has no height of its own (a lane on a slope is the slope) and no verge or ditch beside
  it. A willow's crown is a plain circle in the drawing.
- A contour's last metre before the rim is a constant extension of the nearest samples, not the
  true height there, and a segment of a contour (about a metre) that leaves the map and comes back
  between two vertices that are both inside is not cut: it needs a rim notch smaller than a cell.
- The path the generator makes is one, between the two rim hexes farthest apart that can reach each other, and it never
  crosses open water or marsh. A water line is never an end of it. A way a person draws is not so held: it goes where it is
  drawn (not into open water, see `with_way`), lies on the ground as it is and does not cut into a slope.
- One inland water level: the water is 0 everywhere, a pond, a ditch, a canal, a lake. In a real
  polder the canal stands higher than the ditches and the sea higher than the land behind its dike.
  This is why a hill makes way for water (the 12 m fade); with water at its own levels a hill could
  run to the water's edge and a ditch could cross a ridge in a cutting. As it is, a ridge with a ditch
  through it has a trough in it, and a raised tile next to water is a hill that is cut away over its
  last 12 m before the water.
- Tilted, a region is a flat fill inside a lifted outline (see the decisions): on a steep slope the
  fill does not follow the ground (patterns and the fill itself stay flat). There is no height mesh.
  A hill therefore shows in the tilted view only through the shading, the contours, the lifted
  outlines and what stands on it (trees, the path's ends); the fill of a hill is a flat sheet.
- The walking path does not avoid steep ground: its cost is the kind's walk cost and the water it
  crosses, not the slope, so it goes over a 36 degree dune as it goes over a pasture. Hills do not
  change where a gate or a bridge goes either.
- Marks are not aware of lines: `--raise` puts hills on land tiles at random, so a dike may end at the
  foot of a hill or a ditch run through one (the ditch then cuts the hill, see above). A dike on a
  raised tile stands its 3 m crest on the hill. A raised dike or willow tile has the amplitude of
  the land beside it, the mean of the two where its sides differ.
- Patches: calm is one patch per land kind only where the board allows. A line that cuts the free
  ground (a ditch across the middle) leaves a kind two patches, and a map with many kinds of the same
  size has no order to prefer. Mixed patches of one kind that touch are one patch.
- A tile is raised or lowered, never both. A raised tile beside a lowered one is a hill beside a hollow
  and the two kernels overlap on the border between them, where the hill's height is multiplied by the
  hollow's factor: there is no tuning of that join beyond what the formula gives.
- A perched pool follows the ground at each point of its outline, so on a slope it is a lifted blob and not a level
  sheet of water; the scatter still places pools by the old test (the outline within 0.3 m of the middle's height).
- Stroke widths are not foreshortened, so an east-west line looks up to 1.3 times as thick as it is
  across north-south. A bridge deck is at the ground height clamped at 0, so over a deep ditch it
  does not rise.
- A tree's shadow is an ellipse on the ground at one height; on a slope it is not draped over it, and a shadow
  that is clipped at the rim is clipped by the lifted rim, not by the tree's own ground.
- The shading uses one light, fixed, and a fixed scale: brightness under 0.02 shows nothing and 0.5 is the last
  tone, and there is no cast shadow of the ground or the trees on the ground. A thin ridge (a dike crest, 2 m
  wide) is smoothed by the nine-cell stencil over about 4 m, so its sides are less crisp than a single cell's would be.
- Spot heights and numbers: a spot height needs a closed ring, so a hill the rim cuts has none even where its top
  is on the map; the numbers keep clear of the path and of crowns, and do not avoid the ticks, only each other and
  the rim; a map whose index lines are all short or near the rim or the path has none, and the legend still says
  what an index line is. The prominence limits (1.0 m at 25 m, 0.3 m at 10 m) are two points on one curve and
  were not tried on a map with a high plateau next to a lake.
- Ticks are drawn in the plane of their contour, 1 m long on the ground, so tilted they are foreshortened and
  small, and at 1800 px (6 px to the metre) they are 6 px; they do not follow the slope down.
- The ticks of an open line are decided by what it encloses, not by what the ground does: a rim-cut line of
  200 m2 or more on rolling heath, where the 0.5 m interval runs through bumps of a few centimetres, has ticks.
  On `hills.map` the west edge has one (a line at 2.25 m, 111 m long, with 14 ticks); the polder has none.
- The bank rule reads 3 m and 6 m. A pond whose bank is gentler than 0.25 m in 6 m has ticks round it, and a
  hollow that is deep enough to reach 0 m in its middle has none, however much of a hollow it is.
- A half-way line is drawn on a seed's gentle ground, and a seed moves it: the raised pasture of `hills.map` has
  one at seeds 1 and 2 and none at seed 3, where the foot of its plateau is steeper.
- The foot line (0.25 m) is never heavy or numbered, so a rise lower than the first index line above it (2.25 m at
  half-metre intervals, 4.25 m at a metre) shows thin lines, half-way lines, ticks and perhaps a spot height, and
  no number.
- A plain half tile with nothing on the split does not exist: a split needs a line (or a border
  between two kinds) to be on, and there is no kind for "half pasture, half crop" with no ditch.
- Where a line's sides have three grounds meeting the height has a fan (see the decisions), and
  creeks all share one cross-section (0.4 m deep, banks of 2.0 m a metre), whatever their width.
- Narrow lines that run into one wide hex all end at the joint the first of them found. Where the second comes
  in at an angle (a ditch down a zigzag canal's flank, not along a row or across it) it is cut short to that
  point and does not run straight on to the canal. A narrow line that runs *along* the wide line's course
  (it never meets it) ends at the nearest point of it. Reeds of a narrow line are left out of the water of a
  wider one, but nothing else (trees, the contour numbers) knows the narrow line's end lies inside it.
- The tail rule that carries a line straight on after a 120 degree pass is only for the hex that ends a line;
  a pass after a 60 degree bend still ends at the opposite door, so a line that turns on its last hex turns
  once more.
- A stream's tail simply ends at a door, in the middle of the map if the hex beyond is on the map.
- Pools of a bog may overlap each other.
- The same map and seed give the same bytes on one platform; the circles of pools use `sin` and
  `cos`, which the platform's maths library may round differently in the last place.
- Start maps: the drawing of a start map is hex-angled. A river bank, the edge of a wood and the shore of the sea
  are staircases of whole tiles (the coast is a straight column of hexes with a notch or two), because the map is
  tiles; the outline smoothing of the layout rounds them but does not make a river bend as a river does. Smoothing a
  coast needs the layout to know that the tiles on one side of a line are water, which only the hand-made art will.
- Start maps: a map is one estuary. Only the mirrors, the belts and the places vary, never what the landscape is
  (a river and a sea always); a lowland without a coast, a bog district or a hill country are other generators.
- Start maps: a place that finds no site in a hundred tries is left out, so a small map is missing some. Measured over
  seeds 1 to 40, 16 of 40 maps at 20x16 have no orchard (24 have; the rule asks for at least half), none at 30x26 and none at
  44x36. The willow lane needs grass all along its way, so it appears less: 18 of 40 maps at 30x26 have one (25 before it
  had to stay out of the orchard and the lake ring) and no 20x16 map has one. Wiel and lane now keep to grass and a wiel has no
  ditch beside it; a lane may still run over grass that is a bulb field's neighbour, which is fine, but nothing checks that it
  leads anywhere.
- Share codes: a code does not carry the seed of the layout (`--seed` with `--code` draws with the seed you give), only the map;
  ten scattered changes cost 3.3 characters each (the floor with this tile size is about 3); the size and positions are
  limited to 2^24 rows or columns; a varint written with a longer form than needed still reads (the checksum is what is
  checked); and every code dies when `START_VERSION` is raised, which is the intent, with no way to read the old ones.
- Start maps: the canal's last tile at the rim is cut off flat by the clip and not rounded, which is right;
  the marsh creeks are the layout's: they run to the sea but are not laid by the start.
- Start maps: a stream is always straight enough to be a chain of whole tiles and a canal is straight along one hex axis;
  a bendy canal is hand work.
