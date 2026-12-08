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
| `tile_common.py` | Shared by every tile script (exec it first): the pure shape helpers (`smoothstep`, `catmull_rom`, `segment_distance`, `inside_polygon`, `waves`, `hex_cluster`) and `Tile`, which writes a tile's heights and masks to a grid (square, or cut to a hex-cluster outline), adds soil sides, paints the ground, adds plant layers, places asset copies, draws fence curves and sets the sketch's camera. `render_compare` writes a render beside its sketch |
| `asset_sheet.py` | `asset_sheet(names, output)`: copies of props in a row on a clean stage (`62_ASSET_STAGE`, x = 1600), turned three-quarters, rendered on their own, to review an asset before a tile uses it |
| `pasture_assets.py` | Builds the sheep-camp assets in `32_PROPS`: `prop_pup_tent`, `prop_fire_pit`, `prop_log_bench`, `prop_log_stack`, `prop_sheep_grazing`, `prop_sheep_standing`, `prop_bike_green`, `prop_bike_brown`, `prop_bike_post`. Run `camp_assets.py` first |
| `model_assets.py` | Imports Pascal's own models from `docs/sketches/` into `32_PROPS`: `prop_sheep_model` (`sheep.glb`, 1.35 m, decimated to 8 %) `prop_cow_model` (`cow.glb`, a Friesian, 2.4 m, decimated to 20 %) `prop_swan_model` (`swan.glb`, a standing mute swan, 1.1 m tail to bill and 1.2 m tall, decimated to 20 %) `prop_mallard_male_model` (`mallard-male.glb`, a standing drake, 0.55 m) `prop_mallard_female_model` (`mallard-female.glb`, the duck in the same pose, 0.52 m) `prop_mallard_male_swimming_model` (`mallard-male-swimming.glb`, the drake swimming, 0.55 m) `prop_mallard_female_swimming_model` (`mallard-female-swimming.glb`, the duck swimming, 0.52 m), decimated to 15–20 %, and `prop_swan_swimming_model` (`swan-swimming.glb`, 1.2 m tail to bill, head 0.75 m above the water, sunk 3 cm, decimated to 20 %), `prop_cow_grazing_model` and `prop_sheep_grazing_model` (`cow-grazing.glb`, `sheep-grazing.glb`: sized by height, their backs at the standing models' back heights, 1.47 m and 1.10 m) and `prop_heron_model` (`heron.glb`, a grey heron 0.9 m tall). Each gets its head turned to +X, its feet (or a swimming model's flat waterline cut, sunk 2 cm) on z = 0 and about 25 000 vertices, and keeps its own textured material. A new model is one line in `MODELS`. A set file holding several props in one mesh goes in `MODEL_SETS`: `campsite-props.glb` gives `prop_tent_model` (2 m long, 1.3 m tall, with guy lines and pegs), `prop_log_seat_model_a` and `_b` (0.8–0.9 m) `prop_woodpile_model` and `prop_fire_pit_model` (stones, teepee logs and embers; its flame is a dark card standing at the back of the ring, which Pascal edits by hand) |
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
  already faces +X and is not turned. Check each new file's facing on the asset stage.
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
  each other's size. The camp tile uses the file's tent, seats, woodpile and fire pit.
  The fire's flame card stands at the back of the ring and its lower corners are fused into
  the back stones, so three scripted ways of cutting it out (by height, by plane, by texture
  patch) all left pieces or holes. Pascal edits it by hand instead; do not script it again.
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
