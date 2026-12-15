# Hex-test scripts

These scripts build the hex-tile test in `atrium-landscape.blend` (collection `60_HEX_TEST`,
origin x = 1100). Run them in that file, either through the Blender MCP or with Blender's
Python console: `exec(open(path).read())`.

## Order

| Step | Script | What it does | Run again when |
|---|---|---|---|
| 0 | `crossing_assets.py` | Builds the crossing assets in `32_PROPS`: `prop_gate_posts`, `prop_gate_leaf`, `prop_stile`, `prop_bridge_plank` | an asset's design changes |
| 0 | `camp_assets.py` | Builds the camp assets in `32_PROPS`: `prop_tent`, `prop_fire_ring`, `prop_flames` (stand-in), `prop_log_seat`, `prop_woodpile` | an asset's design changes |
| 1 | `hex_borders.py` | Builds the GN group `hex_borders` and the `borders` modifier on `hex_ground`. Stores the per-kind weights `w_<kind>` and the signed border distances `wall_s`, `hedge_s`, `fence_s`, plus `verge` | the border rules change |
| 2 | `hex_path.py` | Draws the walk curve `hex_path`: the main walk plus a branch over the hay wall, one spline each. Builds `hex_features` (path distance, the forest pond, the pond and camp clearings, the camp's trodden ground and burnt ring) and `hex_path_cut` (thins plants on the path). Adds `ov_d` to `hex_paint_attrs` and the path colours to `mat_hex_ground` | the path or the forest pond moves |
| 3 | `hex_edges.py` | Traces the borders from the evaluated ground into the curves `hex_walls` (stone wall), `hex_fences` (rail fence) and `hex_hedges` (a row of bushes, GN `gen_hedge_row`). Cuts gaps where `hex_path` crosses (1.7 m for a wall, 3.4 m for a fence or hedge) and fills `CROSSINGS` | tiles, borders or path change |
| 4 | `hex_crossings.py` | Places copies of the crossing assets: a stile in a wall gap, gate posts and an opened leaf in a fence or hedge gap, the bridge where a path meets `hex_stream`. Needs `CROSSINGS` from step 3, so run it in the same namespace right after | after step 3 |
| 5 | `hex_camp.py` | Places the camp by the forest pond (fire, flames, tent turned to face the fire, two seats, woodpile) and the sound point `snd_campfire`, an empty whose `atrium_source` property names `sources/fire/campfire.yaml` | the camp moves (keep `FIRE` equal in `hex_path.py`) |

| 6 | `hex_relief.py` | Draws the dike curve `hex_dike`, builds GN `hex_relief` (a dike with a crest and a steep bank down to the wiel; water at −0.4 m), adds it after `paint` on `hex_ground` and on the proxy `hex_normals`, and makes the ground shader add the real slope to the proxy's normal | the dike moves |
| 7 | `hex_sides.py` | Lifts the top edge of `hex_sides` to the ground height, so the soil sides follow the relief | after step 6 |

## Sketch-matched tiles

A tile built to one of Pascal's sketches (`docs/sketches/`) lives in its own collection, at the
sketch's camera angle and scale, and is checked side by side against the sketch. The ideas
list is `art/map/tile-ideas.md`.

| Script | What it does |
|---|---|
| `tile_common.py` | Shared by every tile script (exec it first): the pure shape helpers (`smoothstep`, `catmull_rom`, `segment_distance`, `inside_polygon`, `waves`, `hex_cluster`), `toon_copy` (a toon prop material with its own ramp colours; `camp_assets.py` and `pasture_assets.py` load this file for it) and `Tile`, which writes a tile's heights and masks to a grid (square, or cut to a hex-cluster outline), adds soil sides, paints the ground, adds plant layers, places asset copies, draws fence curves and sets the sketch's camera. `render_compare` writes a render beside its sketch |
| `asset_sheet.py` | `asset_sheet(names, output)`: copies of props in a row on a clean stage (`62_ASSET_STAGE`, x = 1600), turned three-quarters, rendered on their own, to review an asset before a tile uses it |
| `ground_layers.py` | `ground_layers(picture, name)`: splits a picture of ground (a photo or a render) into the sward's base colour, its variation per octave (grain and soft patches) and its accents (white and yellow flowers, heather, tussocks, bare soil: colour, cover, count, size, clustering), and writes a sheet of the layers with a resynthesis built only from the numbers: base and patch noise, tufts from a world-fixed cell grid (the same cell gives the same tuft whichever chunk asks), and the accents in groups where they cluster. Plain numpy apart from loading and saving. References: `docs/sketches/grass-photo-short.png`, `grass-photo-tussocks.png` |
| `pasture_assets.py` | Builds the sheep-camp assets in `32_PROPS`: `prop_pup_tent`, `prop_fire_pit`, `prop_log_bench`, `prop_log_stack`, `prop_sheep_grazing`, `prop_sheep_standing`, `prop_bike_green`, `prop_bike_brown`, `prop_bike_post`. Run `camp_assets.py` first |
| `model_assets.py` | Imports Pascal's own models from `docs/sketches/` into `32_PROPS`: `prop_sheep_model` (`sheep.glb`, 1.35 m, decimated to 8 %) `prop_cow_model` (`cow.glb`, a Friesian, 2.4 m, decimated to 20 %) `prop_swan_model` (`swan.glb`, a standing mute swan, 1.1 m tail to bill and 1.2 m tall, decimated to 20 %) `prop_mallard_male_model` (`mallard-male.glb`, a standing drake, 0.55 m) `prop_mallard_female_model` (`mallard-female.glb`, the duck in the same pose, 0.52 m) `prop_mallard_male_swimming_model` (`mallard-male-swimming.glb`, the drake swimming, 0.55 m) `prop_mallard_female_swimming_model` (`mallard-female-swimming.glb`, the duck swimming, 0.52 m), decimated to 15–20 %, and `prop_swan_swimming_model` (`swan-swimming.glb`, 1.2 m tail to bill, head 0.75 m above the water, sunk 3 cm, decimated to 20 %), `prop_cow_grazing_model` and `prop_sheep_grazing_model` (`cow-grazing.glb`, `sheep-grazing.glb`: sized by height, their backs at the standing models' back heights, 1.47 m and 1.10 m) `prop_heron_model` (`heron.glb`, a grey heron 0.9 m tall), `prop_fox_model` (`fox.glb`, a walking red fox, 0.9 m nose to tail tip, its back 0.40 m) `prop_hare_model` (`hare.glb`, a seated brown hare, 0.5 m to its ear tips), and three greylag geese for flocks: `prop_goose_alert_model` (0.75 m tall, 0.8 m bill to tail), `prop_goose_grazing_model` and `prop_goose_swimming_model` (sunk 3 cm), the last two matched to the alert goose by body width. The timber pieces come the same way: `prop_timber_post_model`, `prop_timber_fence_bay_model`, `prop_wire_fence_bay_model`, `prop_timber_stile_model`, `prop_timber_gate_model` (open) and `prop_timber_gate_closed_model`, their posts 1.1 m above ground and their buried ends below z = 0, `prop_plank_bridge_model` (2.4 m) and `prop_pond_landing_model` (2.0 m), each unskewed on import (`UNSKEW`). `prop_windmill_model` (`windmill.glb`, a thatched polder mill: sails 22 m tip to tip, 24.3 m to the top sail tip, decimated to 10 %). `prop_gemaal_model` (`gemaal.glb`, a brick pumping station sized by its 2.1 m door: 9.6 × 5.4 m, its intake trough sunk 0.97 m below the ground, unskewed and its roof levelled, `LEVEL_ROOF`) and `prop_vogelkijkhut_model` (`vogelkijkhut.glb`, a timber bird hide 3.0 m along its viewing slit and 2.56 m tall, slit to +X, decimated to 3 % of its million vertices). Each gets its head turned to +X, its feet (or a swimming model's flat waterline cut, sunk 2 cm) on z = 0 and about 25 000 vertices, and keeps its own textured material. A new model is one line in `MODELS`. Also `prop_tent_model` (`tent.glb`, a ridge tent 1.44 m to the ridge, the ridge along X), `prop_campfire_model` (`campfire.glb`, a stone ring with burning logs and a modelled flame, 0.9 m across), `prop_roe_deer_model` (`roe-deer.glb`, a doe 1.05 m to her ear tips, back 0.70 m), `prop_stork_model` (`stork.glb`, a white stork 1.0 m tall), `prop_round_hay_bale_model` (`round-hay-bale.glb`, 1.25 m across, spiral ends to ±X) and `prop_beehive_model` (`beehive.glb`, a box hive 0.9 m tall, entrance to +X, its lid levelled, `LEVEL_LID`). A set file holding several props in one mesh goes in `MODEL_SETS`: `campsite-props.glb` gives `prop_log_seat_model_a` and `_b` (0.8–0.9 m) and `prop_woodpile_model`; its tent and fire pit are left out, replaced by `tent.glb` and `campfire.glb` |
| `tree_assets.py` | Builds `prop_tree_rosette` (a leaning bare trunk under a wide, flattish crown of star-shaped leaf clusters) and `prop_bush_elder` (a round shrub of the same clusters with cream flower heads), as the camp sketch draws them |
| `tile_sheep_camp.py` | Builds the sheep pasture with the camp (`63_TILE_SHEEP_CAMP`, x = 1450) to `campsite-sheep-tile-wide.png`: a 19-hex cluster, the path along a post-and-wire fence, the camp by the bend, three of Pascal's sheep, tree, bush, heather and flowers, and the sound point `tile_sc_snd_campfire` |
| `willow_asset.py` | Builds `prop_willow_weeping` in `32_PROPS`: a leaning trunk with mops of hanging strands, which reads from the side |
| `tile_dijk_wiel.py` | Builds Dijk & wiel (`61_TILE_DIJK_WIEL`, origin x = 1300): a 60 m square of pasture, the wiel with mud beaches and reeds, the dike bending round it with a crest path, a fence with a gate, the willow, and `cam_tile_dw` (orthographic, 61° up, as the sketch). Run `willow_asset.py` first |

The tile is one height function and a set of masks of (x, y), computed with numpy and written
to a plain grid mesh. The positions are measured off the sketch (5 m bar = 107 px). The same
numbers can build the tile in the engine.

Tiles live in `hex_centres`: one vertex per tile, with an INT attribute `kind`. The kinds
are `meadow, wheat, hay, pond, heath, wood, wet` (0–6).

## Decisions that look wrong and are right

- **Crossings are copies of assets, not meshes built on the spot.** Every placed gate, stile
  and bridge shares its asset's mesh. Editing the asset updates every crossing, and the same
  pieces can be used anywhere else. Each asset has its origin on the ground at the centre of
  the crossing. Local X runs along the border (along the path for the bridge), so placing
  one is just a position and a turn.
- **A camp is a placed thing, not part of a tile.** It is assets plus a ground mark (the same
  mask as the path) plus a sound point. The sound point names an existing Atrium source
  instead of carrying audio, so the map says where a sound is and the engine plays it.
- **Material slots are set before `bm.to_mesh`.** Clearing a mesh's material slots afterwards
  resets every face to slot 0, which silently lost the tent's door and shaded slope.
- **Renders go out without the painterly pass.** The scene holds a hand-built compositor,
  `comp_painterly` (Kuwahara size 3, a noise warp of about 7 px, paper grain), and no script
  makes it. It was switched off on 2026-12-08 (`render.use_compositing = False`; the node
  group is kept) because it made every render softer than its sketch. On the sheep-camp tile
  the mean edge strength was 0.056 with it, 0.087 without, and 0.065 for the sketch.
- **One tent slope is painted darker.** The toon shading gave both roof slopes the same tone
  from above, so the tent read as a flat board.
- **A gate opens onto the grass side.** The script samples the crop weights at both possible
  leaf positions and picks the lower one.
- **Walls, hedges and fences are traced, not live.** The border field is a GN field, but the
  wall generator (`gen_fence`) needs a curve. Turning a field's zero line into a curve inside
  GN has no clean node, so step 3 does marching triangles in Python on the evaluated mesh.
  In the real renderer the program computes these lines itself; here a script stands in.
- **Border distances are signed by side.** `wall_s` is positive on the field side and negative
  on the grass side. A plain "distance to the border" has its minimum on the line, so it
  has no zero crossing to trace.
- **Values more than 3 m from the border are ignored when tracing.** Otherwise a jump from
  +20 to −99 where a pair stops applying would trace a fake wall.
- **The border loop stores attributes on every pass instead of passing fields.** Fields
  passed through a repeat zone came out empty (all zeros). Storing named attributes on the
  geometry on each pass works.
- **The modifier only reads the centres object after a depsgraph update.** A freshly added
  modifier saw a centres object with zero points. `ground.update_tag()` followed by
  `view_layer.update()` fixes it.
- **The ground shader reads 7 packed attributes, not ~20 loose ones.** With one attribute per
  value, the real-time render turned the ground black. `hex_paint_attrs` packs them into
  vectors.

- **A tile's plants shade from a proxy with twice the real relief.** Seen from above under the
  scene's high sun, a real 1.7 m dike barely changed the shade of the grass on it, and the
  first renders looked flat. The sketch shows its banks clearly. The ground itself already
  doubles its slope in the shader (`relief_gain`).
- **The cloud tint is switched off per object, not removed.** The map's large pale patches
  (noise in `mat_hex_ground` and `blade_paint`) are wanted on the hex map. They are what made
  the tile look blotchy next to its evenly lit sketch. An object with the custom property
  `no_cloud = 1` (read as an object attribute by the ground and as an instancer attribute by
  the grass) has no clouds.
- **The mesh willow has its own strand material.** `mat_willow_strand` reads `crown_normal`
  from the instancer, because the willow generator instances its strands. On a plain mesh
  that reads zero and the crown went dark. `mat_willow_strand_mesh` reads the same attributes
  from the geometry.
- **A tree's crown is a few hundred small leaf rosettes, not one mesh.** A crown of large
  rosettes on its shell alone read as a hollow ring of leaves with the trunk showing through.
  Filling the crown's depth with smaller ones, the inner ones darker, gave the sketch's dense,
  starry crown.
- **The sheep is Pascal's model, not a built one.** The procedural `prop_sheep_grazing` and
  `prop_sheep_standing` stay in `pasture_assets.py` but no tile uses them: two rounds of curls,
  head and legs never read as well as the modelled sheep. The tile has one standing and
  two grazing sheep (`prop_sheep_grazing_model`), as the sketch draws them. It is decimated to 8 %
  because the glb's 270 000 vertices are far more than a sheep a few pixels tall needs.
  The cow, the swan and the mallard pair come in the same way and wait for the Veenweide
  and eendenkooi tiles. A swimming model is cut flat at its waterline: put its z = 0 on the water
  plane and the 2 cm sink hides the cut. `mallard-male-swimming.glb` comes turned 47° off the
  other files' axis, so its `MODELS` line turns it by 47° instead of 90°; `swan-swimming.glb`
  already faces +X and is not turned; `fox.glb` needs 80° (its tail curves, so the long axis
  alone said 67°; a top view showed the body 13° further) and `hare.glb` 81°. Check each new
  file's facing on the asset stage, from above (`asset_sheet(..., elevation_degrees=89)`).
  Poses of one animal are matched by a part that does not change with the pose. The cow and
  sheep match by back height; the geese match by body width, because the alert goose's highest
  back point is the base of its upright neck, and matching that made the grazing goose 14 %
  too big.
- **Renders exclude every other collection.** `render_compare` (tile_common.py) and
  `asset_sheet` exclude every top-level collection except the one being rendered and the one
  holding the lights, then restore them. The camp tile went from 29.5 s to 4 s with no pixel
  changed by more than 8 of 255: the time was the grass and tuft layers of every other tile
  and test scene, rebuilt for a camera that could not see them. Objects the kept collection
  depends on (tuft and prop sources) are still evaluated. `asset_sheet.py` loads
  `tile_common.py` for this.
- **Model textures are 1024, not the glbs' 4096 and 8192.** Rendered side by side on the
  asset stage, which is closer than any tile, 1024 changed 44 of 2.16 million pixels by more
  than 8 of 255. The full sizes held about 1.5 billion pixels in memory (with leftovers from
  re-imports); at 1024 the ten live textures take about 10 MB packed. `TEXTURE_SIZE` in
  `model_assets.py`; the glbs keep the full textures if a closer view ever needs them.
- **A set file is split by touching boxes, then picked by a point.** `campsite-props.glb` is
  one mesh of a million vertices with every prop in it. Splitting it into loose parts gives
  over a hundred pieces (each guy line, peg, stone); joining the pieces whose boxes touch gives
  back exactly the five props, and a point near each prop's centre in the file names it. The
  whole set takes one scale (4.2, so the tent is 1.3 m) because the props were modelled to
  each other's size. The camp tile uses the file's seats and woodpile. Its tent and fire pit
  were replaced (2026-12-08) by Pascal's `tent.glb` and `campfire.glb`: the fire pit's flame
  was a flat card whose lower corners were fused into the back stones, and three scripted ways
  of cutting it out (by height, by plane, by texture patch) all left pieces or holes. The set's
  tent and fire pit stay in `MODEL_SETS` as `None`, so they are picked and thrown away rather
  than left for another prop's point to land on.
- **The beehive's lid is levelled on its own.** The zinc lid's top sloped 10.6° along the file's
  Y while the boxes' walls stood within 0.2° (2026-12-08); the sketch draws it flat. `level_lid`
  finds the lid as what overhangs the walls and scales the height above its underside to a
  level plane, so the boxes do not move. Afterwards the lid is within 0.4°. Unskewing the whole
  hive would have tilted the walls instead.
- **The timber models are unskewed, not straightened or rebuilt.** Pascal's timber glbs come
  out of his generator a few degrees skewed (2026-12-08: the pond landing's deck tops leaned
  6.3°, the open gate's faces 3-6°, the closed gate's 2-4°, the rest under 2°). `unskew` maps
  the three area-weighted face directions back onto X, Y and Z: one linear map for the whole
  model, so every vertex and the texture stay. Two other ways were tried first and dropped.
  Straightening each loose piece tore the models apart, because the pieces are scraps of
  surface (part of a post's side, half a plank), not whole beams. Rebuilding the pieces from
  straight blocks lost Pascal's texture, and its beam lengths were read off by eye. The small
  bends left after unskewing read fine at map distance (Pascal). The ground line (`sink`) is
  where each file's posts turn darker and greener, read off the texture by height and the
  sketch PNGs; rails and hinges at the same heights make that reading rough, to about a tenth
  of the height. The pale rail tops on `timber-fence-bay.glb` are in the file's own texture.
  Only the timber files are unskewed. Measured on every model (2026-12-08): 54-83 % of a
  timber model's surface faces within 10° of an axis, so its face directions show the skew;
  the tent, logs, fire pit and animals have 5-27 %, and their readings (up to 9°) are the
  round logs and the bodies' own shape, not a skew, so unskewing would shear them. The tent's
  flat faces are already within 0.4° and the swimming birds' waterline cuts within 1.1°.
- **The gemaal's roof is levelled on its own; its walls are left.** The roof was skewed apart
  from the rest (2026-12-08): the ridge fell 6° along its length and sat toward the back, and
  each slope's pitch drifted 3-6° from one end to the other. `level_roof` moves the ridge,
  slice by slice, to midway between the eaves and makes it level, fading the shift out at the
  eaves so the walls stay. The slopes are still 30° and 36°, because the file's back eave is
  0.28 m higher than the front; giving both one pitch put the ridge 0.5 m off the walls' middle,
  which looked lopsided beside the sketch. Making the two walls one height as well was tried
  twice. Both times the trough and the outlet headwall were taken for the house's walls, and
  measured beside them the walls already stand within about 1° (the "5° lean" first read was
  the plinth step), so it was dropped. Not every building is unskewed: `vogelkijkhut.glb`
  reads 6° only because its shed roof slopes, and unskewing would level the roof and tilt
  the walls.
- **The windmill's sails look lumpy from the side, at every decimation.** Seen along the sails,
  the lattice's depth shows as bumps. The full 408 000-vertex import looks the same as the 10 %
  one (2026-12-08), so the decimation is not the cause; face-on, the lattice and sailcloth read
  as in the sketch. `asset_sheet` makes the stage ground deeper for tall assets, so the mill
  stands on ground in the picture.
- **Every thing on a tile is an asset first.** Tent, fire pit, logs, sheep, bikes and post are
  built in `32_PROPS` and checked on the asset stage before a tile places copies of them.
  The tile script only says where they stand. A better sheep improves every tile at once.
- **Props on the sheep tile are drawn 1.92 times their size (`PROP_SCALE`).** Pascal asked for
  20 % more than the sketch's 1.6 so they read on the render. The sketch draws
  everything standing on the ground at about that size against the ground (a sheep about
  2.4 m long) so it reads at map scale. Ground, path and fence stay real. Set it to 1 for a
  true-scale view.
- **The sheep tile's camera is at 45°, not the 60° the ground outline suggests.** The sketch's
  ground looks nearly top-down, but its props are drawn from the side. At 60° the tree and the
  sheep were seen from straight above.
- **The sheep tile's grass is tinted.** The grass clumps' own colour is cooler than the sketch's
  warm olive sward; `tint` on the grass layer brings it there. A darker tint read as moss.
- **Water on a tile is flat ground painted as water.** Inside the pond outline the ground is
  flat at the water level and `ov_c` paints it. There is no separate water object, so reeds
  stand where the paint says they do.

## Known gaps

- `ground_layers.py`: the rebuild paints tufts from the world-fixed cell grid (`cell_hash`,
  `tuft_strokes`); built as two halves or as one it is identical, so the grid cuts without a
  seam. The drawing itself is rough: blades are single pixels with no soft edge and the dark
  pocket under each tuft is a hard bar, so the rebuild reads as bricks of tufts. Measured
  (2026-12-08), its up-down profile dips at 5 px where the photos' dips at 11, and too deep
  (-0.17 against -0.12). Two rounds were tried; the next step is the brush in a real render
  (shader or stamped texture), measured with the same script. Some flower specks fall below
  the accent limits and stay in the grain. Sizes are in pixels: the photos carry no scale.
- Sheep camp against its sketch: the heather patches read pale instead of lilac; flowers are
  fewer; the ground is more foreshortened (45° camera); at map scale the bikes read as thin
  outlines. There is no sheep sound in `sources/` yet,
  so the sheep have no sound point.
- `render_compare` and `asset_sheet` write to this session's scratch folder (`SCRATCH`);
  change it to keep renders elsewhere.

- Dijk & wiel against its sketch: the tufts are smaller and darker than the sketch's; the gate
  reads as a dark slab rather than an open five-bar gate; the back edge has no grassy
  skyline bumps; the mud beach where the path meets the water is smaller; the short grass is
  more speckled than the sketch's smooth sward.

- The tile layout and the path points are written in the scripts themselves; there is no
  editor.
- The pond centre and radius are constants in `hex_path.py`. Only one extra pond is
  supported.
- `hex_paint_attrs` and the base of `mat_hex_ground` were built by hand through the MCP and
  exist only in the `.blend`. Step 2 adds to them but does not build them.
- The camp's trodden ground ends in a fairly hard ring of tall grass.
- The flames are a static stand-in; flicker driven by the crackle's loudness is for the engine.
- A crossing at the very end of a border line is not detected (the gap runs off the end).
- These are bpy scripts. Whether they may live in this repo, given Blender's GPL, has not
  been decided; they are kept here so the test can be rebuilt.
