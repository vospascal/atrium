# Hex Map lessons 2: rivers, roads, water and ground textures

Covers Catlike Coding's Hex Map parts 6 (Rivers), 7 (Roads), 8 (Water) and 14 (Terrain Textures), by Jasper Flick.
Read in full on 2026-12-10 and set against `crates/tiles` and `crates/map-app` as they are on that day.

A note on scale before anything else: the tutorial's world is in loose units (a hex has an outer radius of 10, the
"solid" inner part of a hex is 0.8 of that, and the strip between two hexes is the rest). Our hexes are 29.44 m
centre to centre and everything is in metres. Where a tutorial constant is a share of a hex it carries over as an
idea; where it is a speed or a time it does not.

## [Part 6: Rivers](https://catlikecoding.com/unity/tutorials/hex-map/part-6/)

**What it builds.** Rivers that run from cell to cell through the middles of cell edges, at most one in and one out
per cell, so a cell is empty, a start, an end, straight, a one-step (60 degree) turn or a two-step (120 degree)
curve. The terrain mesh gets a channel cut into it, and a second mesh per chunk carries the water surface, whose
texture coordinates encode the way the water runs so that a shader can scroll noise along it.

**Ideas worth keeping**

- *Three ways to put rivers on hexes.* Through cells (centre to centre), along cell edges, or no river structure at
  all and only water cells that suggest one. He picks through cells because edges already carry slopes and cliffs.
  The choice decides everything after it: through-cell rivers need a per-cell triangulation for each river shape.
- *Data: an incoming and an outgoing direction per cell, each with a flag.* "Is this a start or end" is simply
  `incoming != outgoing` as flags. Setting an outgoing river also sets the neighbour's incoming one and clears any
  river that would now overlap. One setter keeps both cells consistent, so an invalid pair can never be stored.
- *Validity is enforced on every edit that could break it.* A river may not flow to a higher neighbour. When a cell's
  elevation changes, any river that now runs uphill is removed. (Part 8 widens the rule, below.)
- *Refresh only what the edit touches.* Changing a river refreshes only the two cells' chunks, not their neighbours,
  because a river changes no shared geometry the way an elevation change does. The scope of a rebuild depends on the
  kind of edit.
- *Always the same number of vertices per edge.* Every hex edge is cut into four segments (five vertices at 0, 1/4,
  1/2, 3/4, 1). Without a river it is just a finer fan; with one, the middle vertex is dropped to the stream bed, which
  makes a V-shaped channel with sloping walls and no extra quads. A uniform vertex count keeps every code path the same.
- *Bed and surface are fixed offsets below the cell's own level.* Bed at `(elevation - 1.75) * step`, water surface
  at `(elevation - 0.5) * step`. Because they come from the integer elevation and are never randomly displaced, two
  cells at the same level always have the same bed, so water never seems to run uphill across the jitter of the land.
- *Channel width stays constant through a cell.* The channel is half an edge wide. For a straight river the cell
  centre becomes a line of that width; the line halfway out is 3/4 of an edge long, so its second and fourth vertices
  sit at 1/6 and 5/6 of it, not 1/4 and 3/4. For a zigzag the centre line is widened to 2/3 because rotating it 60
  degrees pinches it. For a curve the centre line is pushed into the inside of the bend by half the distance to the
  edge middle, times `1 / 0.866` to convert the inner radius to the outer one. Each fix is a ratio worked out on paper.
- *The cells beside a river must match the channel's moved centre.* The non-river sixths of a cell move their centre
  point the same way the river sixths did (towards the edge middle on the inside of a curve, a quarter towards a
  corner beside a straight river). Otherwise the two meshes overlap.
- *The flow is carried in texture coordinates.* U runs 0 to 1 across the river from the left bank to the right bank
  looking downstream; V grows downstream. The geometry is built for an outgoing river and the coordinates are flipped
  for an incoming one. A river start or end is a triangle whose tip has U = 1/2.
- *V is stretched so one texture repeat covers a cell and one connection.* Each of the five segments adds 0.2:
  centre 0.4, middle 0.6, edge 0.8, across the connection to 1.0. Reversed rivers use `0.8 - v` and `0.6 - v`, which can
  go negative; with a repeating texture -0.2 is the same as 0.8, so no seam.
- *Animated water as two strips of noise.* Each sample reads a narrow strip of a noise texture: U scaled by 1/16, V
  shifted by time. The two samples scroll at slightly different speeds (0.25 and 0.23 per second along V, plus 0.005 and
  -0.0052 per second sideways) on different channels, and are multiplied. Added to a semi-transparent blue and clamped,
  this reads as moving water whose pattern never repeats exactly. In maths:
  `river = noise_a(u/16 + 0.005 t, v - 0.25 t) * noise_b(u/16 - 0.0052 t, v - 0.23 t)`.
- *One chunk, several meshes,* each with only the vertex attributes it needs, filled from a shared pool of scratch
  buffers (static buffers broke as soon as two meshes were filled at once).

**Traps the author hit**

- Pinched channels in straight cells (fixed by 1/6), in zigzags (2/3) and in curves (inner-to-outer radius factor).
- The water's width wanders, because the land is randomly displaced up and down while the bed and surface are not;
  higher land makes steeper banks that narrow the water. Accepted.
- After turning displacement back on, high waterfalls vanished behind cliffs. Deepening the bed from -1 to -1.75 levels
  gave the water room; going further would make the walls too vertical.
- Quads split along one diagonal are not symmetric on a non-flat surface, so the water meets the two banks differently.
  Accepted, because displacement breaks the symmetry anyway.

**For us**

- *Rivers through cells versus our lines.* We already route lines door to door through hexes, and the course is one
  polyline or spline that everything reads (`crates/tiles/README.md`, "The model", "Lines cross their hex from door to
  door" and "A line crosses its hex from door to door, and turns at the centre only where it turns by 60 degrees").
  Ours is more general: any number of links per hex, junctions, a narrow line ending on a wider one, and no per-shape
  triangulation at all, because the height is one function and the channel is a cross-section along the line. The
  tutorial's five hand-built cases do not fit and we should not go back to them.
- *Constant channel width through bends.* We get this for free from a cross-section along a curve; the tutorial's 1/6,
  2/3 and 1.1547 are the price of building channels from hex triangles. Nothing to take.
- *Direction carried in UV.* We carry flow as a vector field instead: `_FLOW` per vertex of the model's water sheet in
  m/s (`crates/tiles/README.md`, "The 3D model") and a field texture of depth and flow per chunk in the app
  (`crates/map-app/README.md`, "Living water", `water_field.rs`). A field is better for us: it has a real speed, joins
  and lakes work without special meshes, and two chunks agree on a shared side. The UV convention is worth knowing only
  if we ever make ribbon meshes for narrow lines that are thinner than a field sample (our field is 1 m; a ditch is 2 m).
- *Two noises at slightly different speeds.* Our marks use two lattices half a life apart with fades that add to one
  (`water.wgsl`, `marks`), carried at the water's real speed. That is a sounder form of the same idea (two phases so no
  pattern stays still). Already done.
- *Validity on every edit.* Our water is all at one level inland, so "never uphill" cannot be checked; our README says
  openly that a ditch can flow uphill between two hills (`crates/tiles/README.md`, decisions, "Which way water flows is
  decided by the distance to standing water along the network"). Later, if water gets levels, take the tutorial's rule:
  a direction is valid only if the destination is not higher, checked again whenever a height or a level changes.
- *Refresh scope depends on the kind of edit.* Our pieces and fingerprints do this generally; the check worth adding is
  a ceiling per tool on how many pieces one edit may change (one exists: `one_tile_changes_few_of_the_pieces`).

## [Part 7: Roads](https://catlikecoding.com/unity/tutorials/hex-map/part-7/)

**What it builds.** Roads that, like rivers, run through edge middles from cell to cell, but have no direction and can
branch: any subset of the six directions, which is 14 shapes up to rotation. Roads are a separate mesh drawn on top of
the terrain as a blended decal, and they bend out of the way of rivers in the same cell.

**Ideas worth keeping**

- *One rule per sixth, not one per shape.* Fourteen shapes are too many to build by hand, so each sixth of a cell is
  triangulated the same way: if a road leaves through its edge, a strip from the edge halfway in, then two triangles to
  the road's centre; if not, but the cell has roads, a thin "road edge" triangle so the hub is closed. The shapes emerge
  from six independent decisions. Compare with rivers, where five hand-built cases were affordable.
- *A road reuses the terrain's vertices.* The road strip lies exactly on the middle two segments of the terrain's edge
  vertices (the same five-vertex edge as rivers). No new positions, so it follows every bump of the ground.
- *U says "how far from the middle of the road".* 1 on the centre line, 0 at the sides; V is unused. The shader turns
  that into a soft-edged band.
- *Avoid bulges with a second interpolation factor.* The two points that bound a sixth's road piece go halfway from the
  centre to the corners if the neighbouring sixth also has a road, and only a quarter of the way if it does not. That
  one rule rounds off the hub.
- *Rules for where a road may go.* Not through an edge that has a river, and not across an elevation step of more than
  one level (no roads up cliffs). A new river removes any road on its edge (the river wins), and a height
  change removes roads that became too steep. As with rivers, every edit re-checks what it can break.
- *Roads give way to rivers by moving their hub, then pruning.* With a river start or end, the road centre moves a third
  of the way to the opposite edge middle. With a straight river, the road centre moves half way to the corner away from
  the river and the cell centre a quarter, which splits the hub in two; any part of the road on a side with no road
  leaving is dropped. With a zigzag, the hub moves away from the inner corner by 0.2. On the inside of a curve the hub is
  pulled 0.7 of the way to the edge; on the outside 0.25 towards the middle of the three outer edges. Then gaps between
  the road and the river are closed with extra edge triangles.
- *Drawing on top without z-fighting.* Two steps: draw roads after the ground (a later queue), and give them a depth
  offset so they win the depth test against the coplanar ground. In general terms: a polygon offset (slope-scaled depth
  bias) on the decal pipeline, plus draw order.
- *The road look.* Alpha is `smoothstep(0.4, 0.7, u * (noise + 0.5))` with noise sampled at world position times 0.025;
  the colour is multiplied by `0.75 * noise2 + 0.25`. The `+ 0.5` keeps the mean of the multiplier at 1 so noise frays
  the edge without eating the road. Fully clear below 0.4, fully opaque above 0.7.

**Traps the author hit**

- Roads exactly coplanar with the ground flickered and vanished as the camera moved (fixed by order plus depth bias).
- The first hubs bulged at cell centres (fixed by the 1/4 interpolation where no road is beside).
- Roads crossed rivers and overlapped the water; then a straight river left islands of road with nowhere to go (fixed by
  pruning per side).
- Bridges were explicitly left out of this part.

**For us**

- *Our path is not this.* We have one walking path per map, found by A* over (hex, door entered by) so that it may cross
  a water line only by a bridge and only between the two arcs the line separates (`crates/tiles/README.md`, decisions,
  "The path may only cross a water line, and the search state carries the door"). Painted road networks with branches
  do not exist. If Pascal ever wants painted lanes or tracks, the per-sixth rule is the cheap way to get any branching
  shape without enumerating cases; our door-to-door line machinery would need a junction rule for a family that may
  branch. Later, not now.
- *A river removes a road.* Our path is recomputed from the map every time, so a new ditch simply reroutes it; no
  stored road to invalidate. Already covered by design.
- *Decal over ground.* In the 3D model the path ribbon is lifted 4 cm, and over the higher of the true surface and the
  lattice's own interpolation, because ditch lips poked up to 22 cm through it (`crates/tiles/README.md`, "The path is
  lifted from what is drawn"). A depth bias would not have fixed that: it helps only with surfaces that really are
  coplanar. In the app the path is part of the drawing, not a mesh. Where a depth bias would help is the app's pending
  hexagon, which sits 5 cm over the ground and is depth-tested without writing depth (`crates/map-app/README.md`, "The
  ground rises"). If that ever flickers, use `wgpu::DepthBiasState` on its pipeline; note the app uses reversed Z
  (compare Greater), so the bias must push towards larger depth values, the opposite sign of the tutorial's.
  Not checked in a running app.
- *Frayed edge by noise times the across-coordinate.* Useful later for a dirt track or a sheep path drawn by a shader
  instead of the SVG: the formula needs only a distance across the path, which our ribbon or a signed distance to the
  path's polyline can give. Could use later.

## [Part 8: Water](https://catlikecoding.com/unity/tutorials/hex-map/part-8/)

**What it builds.** Cells get a water level; a cell is under water when its level is above its elevation. Open water is
flat hexagons, a separate shore mesh carries a distance-to-shore coordinate that drives foam and fades the open-water
waves, rivers are hidden under water and cut off at the surface where they fall into it, and estuaries blend the river
pattern into the shore pattern. Finally rivers may also flow out of lakes.

**Ideas worth keeping**

- *Water level per cell, as an integer like elevation.* Under water means `level > elevation`; the surface sits at
  `(level - 0.5) * step`, the same offset as a river surface, so a river at the same elevation meets a lake at the same
  height.
- *Do not auto-flood.* Propagating a level change to all connected cells would keep levels consistent, but one unlucky
  edit could flood the whole map and force every chunk to rebuild in one frame. He leaves consistency to the user. The
  lesson: an edit whose reach is unbounded is a performance trap, so bound it or make it explicit.
- *Open water versus shore water.* A water sixth whose neighbour is under water is a plain triangle plus a connecting
  quad and corner triangle (no displacement needed, it is flat). A sixth facing land is a fan plus a strip plus a corner,
  with the same five-vertex edges as the land, so its outline follows the displaced coast.
- *The shore coordinate.* The shore strip lives in its own mesh with V = 0 on the water side and V = 1 on the land side.
  The corner triangle's third vertex gets 0 if the next neighbour is water and 1 if it is land. Everything about foam
  and fading comes from this one number.
- *A wider shore strip so the foam is seen.* Water hexagons are shrunk to 0.6 of the radius (land's solid part is 0.8),
  and the land side of the strip is placed on the neighbour's solid edge, worked out from the neighbour's centre. Steep
  coasts no longer hide the whole strip under the ground.
- *Open-water waves.* Two noise samples at world position times 0.025, one scrolled along each axis by time. A
  diagonal "blend wave" `b = sin^2(0.1 (x + z) + noise_a.y + noise_b.z + t)` chooses, per place and moment, between two
  channels of each sample, so the whole sea does not change at once:
  `waves = smoothstep(0.75, 2, lerp(a.z, a.w, b) + lerp(b_sample.x, b_sample.y, b))`.
  The smoothstep from 0.75 leaves part of the surface without crests.
- *Shore foam.* With `s` the shore coordinate made `sqrt(s) * 0.9`, and noise `n` sampled at world times 0.015 and
  drifting at 0.25 per second, two bands of foam: an advancing one `sin^2(10 (s + n.x (1 - s)) - t)` and a weaker
  receding one `0.7 sin^2(10 (s + n.y (1 - s)) + t + 2)`. Foam is the larger of the two, times `s`. Distortion shrinks to
  nothing at the land so the foam hugs the coastline. Ten radians across the strip gives about three bands.
- *Waves fade into the shore.* The shore shader computes the open-water waves too, multiplies them by `(1 - s)`, and
  takes `max(foam, waves)`, so there is no seam between the two meshes. Both functions live in one shared include.
- *Rivers stop at the surface.* River quads are skipped in cells under water. A river that falls into water is cut at
  the surface: the bottom two vertices are moved towards the top two by `t = (water - bottom) / (top - bottom)`, not
  just raised, or the waterfall would lean away from the cliff. The vertices are displaced first and then
  interpolated, then added without further displacement, so the shortened quad lies exactly in the original.
- *Estuary: a trapezoid of its own.* Where a river reaches the shore at the same level, the shore strip is replaced by
  two plain shore triangles at the sides and, in the middle, a quad, a triangle and a quad in a third mesh. That mesh has
  two coordinate sets: the shore coordinate (for foam) and the river coordinate (for flow). The left quad's diagonal is
  rotated so the geometry is symmetric.
- *Estuary flow coordinates.* V continues the river's: 0.8 at the river end to 1.1 at the sea end, because this strip is
  half again as long as a normal connection (0.6 of an inner radius against 0.4) and each normal connection adds 0.2.
  To make the flow fan out, the outer sea-side corners get U of 1.5 and -0.5 and V of 1.0, and the near sea-side
  points U of 0.7 and 0.3 and V of 1.15. The pattern then widens and curves as it leaves the river.
- *Estuary blend.* `water = lerp(shore_water, river, w)` with `w` stored in the first coordinate set's U: 1 where the
  river is, 0 at the two far top corners so the river pattern dies out there. The shore coordinate alone could not be
  used, because the far corners are on the water side.
- *Rivers out of lakes.* A river may run to a higher cell if this cell's water level equals that cell's elevation (it
  spills over the lake's rim). The check runs on both elevation and level changes. The estuary then has its flow
  coordinates mirrored: U reflected (1.5 to -0.5, 0 to 1), V mapped as `0.8 - v` (0.8 to 0, 1 to -0.2, 1.1 to -0.3, 1.15 to
  -0.35).

**Traps the author hit**

- Neighbouring water cells at different levels leave gaps; he accepts it rather than flood-fill (above).
- Shore corner triangles had wrong coordinates when the next neighbour was land (the third vertex lies on land).
- The first shore strip was mostly hidden under steep coasts; the wider strip then put too much under the land, fixed by
  using the water edge on one side and the land's solid edge on the other. The visible foam got too strong; scaled by 0.9.
- Transparent rivers and lakes swapped order with the camera; fixed by always drawing rivers after water.
- Underwater rivers showed through the surface; their quads were removed.
- Cut waterfalls did not match the uncut ones until displacement was applied before the interpolation.
- The river mesh skipped the edge's middle vertex while the shore used it, giving gaps or overlaps at estuaries; the
  estuary mesh joins the river end to the edge's middle.
- Unity's surface shader compiler failed with two coordinate sets on one texture name; worked around with a custom
  vertex function. Unity-only; nothing general to learn.

**For us**

- *Shore coordinate in the mesh versus depth in a field.* We make the surf from the depth: the phase is
  `(time + travel(depth)) / period`, with travel time a table of the integral over our real two-slope bed
  (`crates/map-app/README.md`, "The surf's phase is a function of the depth alone"). The crests are lines of equal
  depth, so they follow any coast without a mesh strip, and the row count follows the bed (about 0.35 / slope). Ours is
  better for real size. One lesson from the tutorial still applies: its coordinate is baked per vertex, so it cannot
  disagree across a chunk border. Our first version walked shoreward in the shader and broke at chunk edges; the fix
  was the same move (a function of a value already in the field, not a search). Already done.
- *The `sqrt` of the shore coordinate does not fit.* It makes foam bands wider towards the land. Real crests come closer
  together towards the shore (shallow-water speed is the root of g times depth). Ours gets this from the travel-time
  table. Do not copy the stylised curve.
- *Waves fade into foam with `max`, in one shared function.* We already do the analogous thing: one `swell` function
  returns tone and foam for the sea, and every place reads it (`water.wgsl`). Already done.
- *Distortion that vanishes at the shore.* The idea that noise may move a foam band offshore but not at the waterline is
  sound for us too: our `wobbled` phase noise (`water.wgsl`) has a fixed amplitude in cycles. Could use now: scale the
  wobble by how far from the shore the point is (for example by the depth over the breaking depth), so that the run-up
  line hugs the drawn shore. Not checked whether it is visible today.
- *Estuary by a special mesh with two coordinate sets.* We do it generally: the sea share field weights the swell so it
  dies into the river, the base colour is averaged along the share's gradient over 32 m, and the flow marks of the river
  are carried on by the real flow (`crates/map-app/README.md`, "The mouth" and "One water across a join"). The
  tutorial fakes a fanning flow with U running out to 1.5 and -0.5; we have a solved potential flow in the lake that
  really fans and slows (`crates/tiles/README.md`, "Inland water runs to the sea, and open water moves"). Ours fits our
  rules; theirs does not.
- *Cut the river at the surface by interpolating along the quad, after displacement.* We have no river quads; our
  water is one field and one depth test. The general lesson, derive a point from the final positions and not from the
  raw ones or a shared edge will not match, we already follow: the joint where a ditch meets a canal is a control point
  of both, so after the warp it is the same point (`crates/tiles/README.md`, "A narrower line runs into a wider one").
- *Per-cell water level and lake outflow.* We have no water levels: all inland water stands at 0
  (`crates/tiles/README.md`, "A hill makes way for water, because all inland water stands at one level"). Later, for
  bigger maps with real relief (a stream valley that falls), the tutorial's rule is the minimal model worth starting
  from: a level per body, a river valid only downhill or out of a body at its rim, re-checked on every edit. It would
  also give our flow direction a real gradient instead of the network distance.
- *Do not auto-flood: bound the reach of an edit.* We met the same thing in another form: our sea bed now reads the
  shore up to 175 m away, so one shore tile changes 10 pieces instead of 2 (`crates/tiles/README.md`, "The sea's bed is
  a sandy coast's", "What it cost to learn"). For bigger maps every quantity read from a distance (bed, shelter, sea
  share, ripple fetch) sets the size of an edit's blast; list them with their reach and keep a test per reach.

## [Part 14: Terrain Textures](https://catlikecoding.com/unity/tutorials/hex-map/part-14/)

**What it builds.** Replaces the flat per-cell colours with textures (sand, grass, mud, stone, snow) that blend across
cell edges and corners. Every triangle carries up to three terrain type indices and a fixed splat pattern in its vertex
colours; the shader samples a texture array three times and sums by weight.

**Ideas worth keeping**

- *A triangle blends at most three kinds.* The worst case is a corner where three cells meet. So three weights and three
  indices per triangle are always enough on a hex grid, however many kinds there are.
- *The weights are barycentric and fixed; the indices vary.* The vertex colour is a splat pattern: (1,0,0) inside a
  cell, a red to green ramp across an edge strip, red, green and blue at a corner's three vertices. The pattern is the
  same everywhere; which textures the channels mean is set per triangle by the indices. An edge between two cells of the
  same kind still ramps red to green, but both channels point at the same texture, so nothing shows.
- *The indices are per triangle, stored per vertex.* All vertices of a triangle carry the same three indices (here in a
  spare texture coordinate set), so interpolation leaves them unchanged. This needs unshared vertices: two triangles
  that meet at a vertex may need different indices and different weights there. In WGSL the general form is a vertex
  output marked `@interpolate(flat)`, which avoids rounding issues altogether.
- *Texture array.* One GPU resource with N layers of the same size, format, mip count, filtering and wrap mode, indexed
  by an integer in the shader. It removes any limit on the number of kinds (a splat with fixed texture slots stops at
  four or five). The colour is `sum over i of weight_i * array(uv, index_i)`.
- *World-space texture coordinates.* `uv = world_xz * 0.02`, which tiles about every four cells. Textures then line up
  across every cell and chunk with no coordinates in the mesh.
- *Texture choice.* Subtle, non-photographic patterns without distinct features, so tiling does not show and they do
  not clash with the low-polygon terrain.
- *The array is packed offline once* (in Unity by an editor wizard; the form is Unity-only), in the target format.

**Traps the author hit**

- Errors about missing data until every triangle and quad of the terrain got its type indices: a per-vertex attribute
  must be written by every path that adds geometry.
- Cliff and steep faces stretch the texture, because the coordinates ignore height. Left unsolved (the usual fix is
  triplanar sampling or cliff textures).
- Unity details: the array needs a newer shader target, a 5.6 bug needs the array left readable, and the colour space
  flag had to be checked by hand. Unity-only.

**For us**

- *Our ground today is the drawing, not textures.* The app draws the generator's SVG as each chunk's ground picture on
  the height mesh (`crates/map-app/README.md`, "The ground rises"), and the shaders replace it layer by layer, water
  first (`docs/map-creation-plan.md`, "What Pascal decided"). A ground shader is the next layer after water, and this
  page is the plan for it: a texture array with one layer per kind (21 kinds, one array), world-metre coordinates.
- *World coordinates in metres: already done.* The model's ground already has texture coordinates in world metres, so a
  material tiles at real scale (`crates/tiles/README.md`, "The 3D model"), and the app's patterns are in world metres
  (`crates/map-app/README.md`, "The patterns are in world metres"). At real scale the factor is the texture's size in
  metres (a 2 m grass texture is `world / 2`), not the tutorial's 0.02.
- *Fixes a known gap in the model.* Our ground mesh gives each lattice triangle the kind under its centroid, so borders
  are a 0.53 m staircase in Blender (`crates/tiles/README.md`, "Borders between kinds are ragged at half a metre", line
  1239). The README names two fixes (cut the lattice along chains, or a texture from the ground map). The tutorial's is
  a third, but it does not drop in: our lattice shares vertices exactly (the integer-key welding is a decision), and the
  splat needs per-triangle indices. For us the version that fits is a *ground-map texture*: a raster of kind indices
  (and, where two meet, a blend distance from the border chains) per chunk, read in the fragment shader, with up to three
  kinds blended near a border by distance. It keeps one mesh and the welded lattice, and the border follows the warped
  chains instead of the triangles. Could use when the ground shader is started; this is the first thing it needs.
- *Hard borders versus blends.* The tutorial blends every edge. Our borders are drawn things (a hedge, a ditch, a fade;
  `meet.rs` decides), and many are sharp on purpose. A ground shader should take the blend width from what stands on the
  border, not one width for all. Not in the tutorial; our rule.
- *Steep faces.* Our steepest land is about 36 degrees (a 10 m dune), which stretches a world-projected texture by
  about 1 / cos 36 = 1.24; ditch banks are steeper but metres wide. Triplanar is not needed yet. Could use later if
  cut faces (the rim wall, `walls.rs`) get a soil texture.
- *Flat interpolation of indices.* In WGSL use `@interpolate(flat)` for any per-triangle index, so no one writes the
  same value three times and hopes. Could use now, whenever an index travels from vertex to fragment.

## Top picks from these pages

- **A ground-map texture of kind indices with up to three kinds blended by distance to the border**, as the first piece
  of a ground shader: it is what part 14 teaches, adapted to our welded lattice, and it closes the ragged-border gap of
  the model (`crates/tiles/README.md` line 1239).
- **A texture array with one layer per kind, sampled in world metres at real texture scale**: no limit on kinds, no
  coordinates in the mesh, and our meshes and patterns are already in world metres.
- **List every quantity read from a distance (sea bed 175 m, shelter, sea share 32 m, fetch, join blend 3.5 m) with its
  reach, and test each reach against the pieces an edit may change**: part 8's refusal to auto-flood is the same worry,
  and bigger maps make it bite.
- **Scale the surf's phase wobble down towards the waterline**, as part 8 shrinks its foam distortion at the shore, so
  the run-up hugs the drawn coast: small change, may be visible at once.
- **Keep the tutorial's "valid only downhill, re-checked on every edit" rule ready for when inland water gets levels**:
  it is the smallest model that would give our flow direction a real gradient on bigger maps with valleys.
