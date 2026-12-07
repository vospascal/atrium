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

## Known gaps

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
