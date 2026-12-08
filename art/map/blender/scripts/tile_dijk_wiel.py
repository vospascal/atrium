"""Dijk & wiel as a tile of its own, built to docs/sketches/dijk-en-wiel-map.png.

A square patch of pasture 60 m wide. A wiel (the scour pond a dike breach leaves) lies right of
centre; the dike bends round its west and north side with a footpath on the crest, a steep
grass bank down to the water and a two-rail fence with a farm gate behind. A weeping willow
stands on the left, mud beaches at the pond's south side, sparse tall tufts in short grass.

Positions are measured off the sketch (5 m bar = 107 px, camera about 61 degrees above the
horizon, orthographic). Everything is a function of (x, y) in metres from the tile centre,
so the same numbers can build the tile in the engine.

Run in Blender: exec(open(path).read()). Uses tile_common.py and willow_asset.py (run that
first), and the hex test's assets: mat_hex_ground, mat_hex_soil, gen_cover_layer, the tuft
collections, prop_fence_rails, prop_gate_*.
"""
exec(open("/Users/pascal.vos/Documents/atrium/art/map/blender/scripts/tile_common.py").read())

ORIGIN = Vector((1300.0, 0.0, 0.0))
HALF = 30.0           # tile is 60 x 60 m
STEP = 0.25           # ground grid spacing
WATER = -1.0          # water surface, metres below the field
CREST = 1.7           # dike crest above the field
COLLECTION = "61_TILE_DIJK_WIEL"

# pond outline measured off the sketch (x right, y away from the camera)
POND = [(-6.3, 4.1), (-3.7, 9.4), (1.0, 12.1), (9.4, 13.1), (17.3, 12.1), (24.3, 10.5),
        (28.0, 6.2), (27.6, 1.4), (25.7, -2.3), (22.0, -5.5), (15.0, -7.7), (8.0, -10.3),
        (2.6, -9.9), (-0.6, -7.4), (-3.4, -3.4), (-5.6, 0.9)]
# crest path: from the beach at the pond's south-west, round the west and north side
PATH = [(3.8, -10.0), (-3.7, -8.1), (-10.7, -4.9), (-15.2, 0.5), (-16.3, 6.5), (-14.0, 12.5),
        (-8.4, 16.6), (-1.4, 17.7), (8.0, 17.7), (15.0, 16.6), (23.4, 13.9), (28.5, 12.6)]
# fence behind the crest, with the gate between GATE_LEFT and GATE_RIGHT
FENCE_LEFT = [(-9.8, 17.0), (-4.2, 19.4), (1.0, 20.6), (3.0, 21.2)]
FENCE_RIGHT = [(8.0, 21.2), (10.3, 20.6), (15.0, 19.1), (16.4, 18.4)]
WILLOW = (-20.0, -10.0)
BARE_SPOTS = [(-21.0, 21.0), (-12.5, 22.5), (-11.0, -12.5), (-22.0, -16.5), (18.0, -12.0),
              (-24.0, 2.0)]


POND_LINE = catmull_rom(POND, closed=True)
PATH_LINE = catmull_rom(PATH, closed=False)


def fields(px, py):
    """Everything the tile needs at each point: height and the paint/scatter masks."""
    pond_distance, _, _ = segment_distance(px, py, np.vstack([POND_LINE, POND_LINE[:1]]))
    inside = inside_polygon(px, py, POND_LINE)
    pond_signed = np.where(inside, -pond_distance, pond_distance)   # + outside the water
    path_distance, path_arc, path_length = segment_distance(px, py, PATH_LINE)

    # field: gentle swells, a little more toward the back edge (the sketch's skyline bumps)
    field = 0.07 * waves(px, py, 3, 9.0) + 0.6 * smoothstep(20, 30, py) * (0.5 + 0.5 * waves(px, py, 8, 3.0))
    # dike: rises from the beach end of the path, full height after 14 m, fades at the far end
    rise = smoothstep(2.0, 14.0, path_arc) * (1.0 - smoothstep(path_length - 6.0, path_length, path_arc))
    dike = CREST * rise * (1.0 - smoothstep(1.3, 8.0, path_distance))
    height = np.maximum(field, dike + 0.4 * field)
    # the wiel's bank: steep from the water up, wherever it meets higher ground
    beach_side = np.maximum(smoothstep(-2.0, -9.0, py - 0.25 * px),                  # south shore
                            smoothstep(5.0, 1.0, np.hypot(px - 3.0, py + 10.5)))   # the path's beach
    bank = WATER + 0.12 + np.maximum(pond_signed, 0) * (0.55 - 0.42 * beach_side)
    height = np.minimum(height, bank)
    height = np.where(pond_signed < 0, WATER, height)     # the water surface itself is flat

    # masks
    water = smoothstep(0.0, -0.35, pond_signed)
    depth = np.clip(-pond_signed / 7.0, 0, 1)
    mud_noise = waves(px, py, 21, 1.6)
    mud = smoothstep(1.2 + 1.6 * beach_side, 0.3, pond_signed) * (pond_signed > -0.4) * np.clip(
        0.15 + 1.1 * beach_side + 0.6 * mud_noise, 0, 1)
    path_core = smoothstep(0.55, 0.3, path_distance) * smoothstep(0.0, 2.0, path_arc) \
        * (1.0 - smoothstep(path_length - 5.0, path_length - 1.0, path_arc))
    path_edge = smoothstep(0.85, 0.45, path_distance) * (path_core > 0.0)
    bank_slope = smoothstep(0.3, 1.0, pond_signed) * (1.0 - smoothstep(0.0, 0.25, path_distance - 1.0)) \
        * (height > 0.25) * (pond_signed < 9.0)
    bare = np.zeros(px.shape)
    for bx, by in BARE_SPOTS:
        r = np.hypot(px - bx, py - by) + 0.35 * waves(px, py, int(bx * 7 + by), 0.5)
        bare = np.maximum(bare, smoothstep(1.1, 0.4, r))
    reed_clumps = smoothstep(-0.05, 0.35, waves(px, py, 31, 1.4))
    reeds = smoothstep(1.6, 0.6, pond_signed) * smoothstep(-1.2, -0.3, pond_signed) * reed_clumps
    grass = (pond_signed > 0.35) * (1.0 - path_core) * (1.0 - 0.8 * bare) * (1.0 - mud)
    tufts = grass * smoothstep(0.1, 0.6, waves(px, py, 41, 0.9))
    return dict(height=height, water=water, depth=depth, mud=mud, path_core=path_core,
                path_edge=path_edge, bank=bank_slope * grass, bare=bare, reeds=reeds,
                grass=grass * (1.0 - 0.6 * bank_slope), tufts=tufts)



cloud_switch()
tile = Tile(begin_tile(COLLECTION), "tile_dw", ORIGIN, HALF, STEP, fields)
F, PX, PY = tile.F, tile.px, tile.py

# palette from the sketch: short yellow-green pasture, the bank a little greener and darker
bank = F["bank"][:, None]
variation = (0.5 + 0.5 * waves(PX, PY, 51, 4.0))[:, None]
shadow = srgb("6f7d2e") * (1 - bank) + srgb("5f7428") * bank
base = (srgb("a3ad4a") * (1 - variation) + srgb("b0b552") * variation) * (1 - bank) + srgb("93a845") * bank
light = srgb("cfcd72") * (1 - bank) + srgb("bccb67") * bank
zeros = np.zeros(len(PX))
tile.paint(shadow, base, light,
           ov_a=np.column_stack([F["bare"], zeros, zeros]),
           ov_c=np.column_stack([F["mud"], F["water"], zeros]),
           ov_d=np.column_stack([F["path_core"], F["path_edge"], zeros]))
for name in ("grass", "tufts", "bank", "reeds"):
    tile.store("m_" + name, F[name])

# plants. The plants shade from a proxy with twice the real relief (Tile's normals_gain): seen
# from above under a high sun, a real 1.7 m dike barely changes the shade of the grass on it.
tile.layer("layer_grass", 0, 40, 0.1, 1.0, 0.25, 0.5, "grass_clump_variants", "m_grass")
tile.layer("layer_bank", 3, 20, 0.28, 1.15, 0.25, 0.4, "tuftsrc_pond_grass", "m_bank")
# the sketch's tufts stand out from the sward: a deeper green than the short grass
tile.layer("layer_tufts", 5, 0.7, 1.4, 1.4, 0.3, 3.142, "tuftsrc_cover_tussock", "m_tufts",
           tint=(0.16, 0.24, 0.05, 1.0))
tile.layer("layer_reeds", 12, 5.0, 0.55, 2.4, 0.25, 0.35, "tuftsrc_pond_reeds", "m_reeds", 0.2, 0.7)

# fence: the props' rail generator along two curves, the gate between them
tile.curve("tile_dw_fence", (FENCE_LEFT, FENCE_RIGHT), "prop_fence_rails")
gate_mid = ((FENCE_LEFT[-1][0] + FENCE_RIGHT[0][0]) / 2, (FENCE_LEFT[-1][1] + FENCE_RIGHT[0][1]) / 2)
gate_angle = math.atan2(FENCE_RIGHT[0][1] - FENCE_LEFT[-1][1], FENCE_RIGHT[0][0] - FENCE_LEFT[-1][0])
tile.place("prop_gate_posts", "tile_dw_gate_posts", gate_mid[0], gate_mid[1], gate_angle, 1.4)
hinge = (gate_mid[0] - math.cos(gate_angle) * 1.5 * 1.4, gate_mid[1] - math.sin(gate_angle) * 1.5 * 1.4)
tile.place("prop_gate_leaf", "tile_dw_gate_leaf", hinge[0], hinge[1], gate_angle, 1.4)

# the weeping willow (willow_asset.py): mops of hanging strands on a leaning trunk
tile.place("prop_willow_weeping", "tile_dw_willow", WILLOW[0], WILLOW[1], math.radians(-20), 1.25)

# camera as the sketch: orthographic, 61 degrees above the horizon, looking north
CAMERA = tile.camera("cam_tile_dw", 61.0, 63.5, target=(0.0, -0.8))
SKETCH = "/Users/pascal.vos/Documents/atrium/docs/sketches/dijk-en-wiel-map.png"
bpy.context.view_layer.update()
