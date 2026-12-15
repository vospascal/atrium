"""Sheep pasture with a camp, as a tile of its own, built to docs/sketches/campsite-sheep-tile-wide.png
(the layout, at map scale) and campsite-sheep-tile.png (the close-up the assets follow).

A hex cluster of pasture about 60 m across. A small rust-orange pup tent, a stone fire pit with
a log bench on each side and a log stack, two bikes at a post where the path bends. A winding
path comes in at the bottom and runs along a post-and-wire fence to the right edge; three sheep
graze beyond the fence. A broadleaf tree and a flowering bush stand on the left, heather patches
and flowers in the grass.

Positions are measured off the wide sketch (the tile is 1120 px wide for about 60 m, camera about
60 degrees above the horizon, orthographic): x = (px - 630) / 18.7, y = (630 - py) / 16.2.

Run in Blender: exec(open(path).read()). Uses tile_common.py; run camp_assets.py (for
prop_flames), pasture_assets.py, tree_assets.py and model_assets.py first.
"""
exec(open("/Users/pascal.vos/Documents/atrium/art/map/blender/scripts/tile_common.py").read())

ORIGIN = Vector((1450.0, 0.0, 0.0))
HEX_RADIUS = 6.9      # 19 small hexes, about 60 m across
HALF = 31.0
STEP = 0.25
COLLECTION = "63_TILE_SHEEP_CAMP"
# The sketch draws everything that stands on the ground about 1.6 times its real size against
# the ground (a sheep about 2.4 m long, the tent about 4 m), as map art does so things read
# at map scale. Placed props follow it; the ground, path and fence stay at real size.
# Pascal 2026-12-08: 20 % bigger than that (1.6 -> 1.92) reads better on the render.
PROP_SCALE = 1.92
# The sketch's ground looks nearly top-down but its props are drawn from the side. A camera at
# 45 degrees is the compromise: props show their sides, the ground is a little more foreshortened.
ELEVATION = 45.0

PATH = [(-7.5, -28.0), (-10.2, -20.4), (-8.6, -15.4), (-5.9, -10.5), (-4.2, -7.0), (-1.6, -3.7),
        (3.7, -1.2), (11.8, 2.5), (17.6, 5.6), (23.0, 8.0), (27.3, 11.1), (31.0, 15.5)]
FENCE = [(-17.4, -4.3), (-11.8, -3.7), (-5.9, -2.8), (-0.5, -1.2), (4.3, 0.6), (9.6, 2.8), (13.6, 4.9),
         (17.6, 7.4), (21.4, 9.6), (23.2, 10.6)]   # ends at the tile's edge
TENT = (-15.8, -8.6)
FIRE = (-11.5, -11.4)
LOG_BENCHES = [(-13.6, -11.2, 15.0), (-9.3, -11.9, 15.0)]
LOG_STACK = (-10.0, -9.8, 10.0)
BIKE_POST = (-5.6, -6.4)
BIKES = [("prop_bike_green", -6.9, -6.9, 0.0), ("prop_bike_brown", -4.3, -6.6, 180.0)]   # front wheels to the post
TREE = (-19.7, -2.2)
BUSH = (-21.7, -3.9)
# Pascal's sheep models (model_assets.py): one standing and two grazing, as the sketch draws them
SHEEP = [("prop_sheep_model", -13.6, 16.0, 0.0), ("prop_sheep_grazing_model", 12.8, 21.0, 190.0),
         ("prop_sheep_grazing_model", 8.8, 7.7, 165.0)]
HEATHER = [(-21.4, -7.4), (11.2, -14.2), (21.4, -1.9), (-8.6, 13.6), (-19.8, 22.0), (3.7, 25.0),
           (17.6, 21.0), (-13.9, 0.0)]

PATH_LINE = catmull_rom(PATH, closed=False)
OUTLINE = hex_cluster(HEX_RADIUS)
TENT_ANGLE = math.atan2(FIRE[1] - TENT[1], FIRE[0] - TENT[0])   # the open end faces the fire


def fields(px, py):
    path_distance, path_arc, _ = segment_distance(px, py, PATH_LINE)
    height = 0.12 * waves(px, py, 3, 8.0) + 0.5 * smoothstep(16, 28, py) * (0.5 + 0.5 * waves(px, py, 8, 3.0))

    path_core = smoothstep(0.55, 0.3, path_distance)
    path_edge = smoothstep(0.9, 0.5, path_distance)
    camp = np.hypot(px - FIRE[0], py - FIRE[1])
    trodden = np.maximum(path_edge, smoothstep(3.8, 1.2, camp + 0.6 * waves(px, py, 13, 1.0)) * 0.8)
    # bare trodden earth round the fire pit, as in the close-up
    fire_earth = smoothstep(2.4, 1.4, camp + 0.3 * waves(px, py, 17, 0.6))
    # the tent's footprint (no grass through the canvas)
    along = (px - TENT[0]) * math.cos(TENT_ANGLE) + (py - TENT[1]) * math.sin(TENT_ANGLE)
    across = -(px - TENT[0]) * math.sin(TENT_ANGLE) + (py - TENT[1]) * math.cos(TENT_ANGLE)
    under_tent = (np.abs(along) < 1.38) & (np.abs(across) < 0.96)

    heather = np.zeros(px.shape)
    for hx, hy in HEATHER:
        r = np.hypot(px - hx, (py - hy) * 1.4) + 0.8 * waves(px, py, int(hx * 5 + hy), 0.7)
        heather = np.maximum(heather, smoothstep(2.0, 0.8, r))
    bush_flowers = smoothstep(3.2, 1.5, np.hypot(px - BUSH[0], py - BUSH[1]))
    grass = (1.0 - path_core) * (1.0 - fire_earth) * (~under_tent)
    flowers = grass * np.maximum(smoothstep(0.35, 0.7, waves(px, py, 61, 1.1)), bush_flowers)
    tufts = grass * (1.0 - 0.7 * trodden) * smoothstep(0.1, 0.6, waves(px, py, 41, 0.9))
    return dict(height=height, fire_earth=fire_earth, path_core=path_core, path_edge=trodden, heather=heather * grass,
                grass=grass * (1.0 - 0.7 * heather), flowers=flowers * (1.0 - heather), tufts=tufts)


cloud_switch()
tile = Tile(begin_tile(COLLECTION), "tile_sc", ORIGIN, HALF, STEP, fields, outline=OUTLINE)
F, PX, PY = tile.F, tile.px, tile.py

# palette as Dijk & wiel's pasture (the two sketches share it)
variation = (0.5 + 0.5 * waves(PX, PY, 51, 4.0))[:, None]
ones = np.ones((len(PX), 1))
shadow = srgb("6f7d2e") * ones
base = srgb("a3ad4a") * (1 - variation) + srgb("b0b552") * variation
light = srgb("cfcd72") * ones
zeros = np.zeros(len(PX))
tile.paint(shadow, base, light,
           ov_a=np.column_stack([F["fire_earth"], zeros, zeros]),
           ov_d=np.column_stack([F["path_core"], F["path_edge"], zeros]))
for name in ("grass", "tufts", "heather", "flowers"):
    tile.store("m_" + name, F[name])

# the sketch's sward is warmer and more olive than the grass clumps' own colour
tile.layer("layer_grass", 0, 40, 0.1, 1.0, 0.25, 0.5, "grass_clump_variants", "m_grass",
           tint=(0.55, 0.56, 0.16, 1.0))
tile.layer("layer_tufts", 5, 0.7, 1.4, 1.4, 0.3, 3.142, "tuftsrc_cover_tussock", "m_tufts",
           tint=(0.16, 0.24, 0.05, 1.0))
tile.layer("layer_heather", 7, 10, 0.3, 1.4, 0.25, 3.142, "tuftsrc_cover_heather", "m_heather")
tile.layer("layer_flowers", 9, 5, 0.3, 1.0, 0.25, 3.142, "tuftsrc_cover_flower", "m_flowers", 0.3, 0.8)
tile.ground.modifiers["layer_flowers"].properties.inputs.Socket_2.value = 12

# fence: post-and-wire, posts about 5 m apart as drawn
fence = tile.curve("tile_sc_fence", [FENCE], "prop_fence_wire")
fence.modifiers["fence"].properties.inputs.Socket_4.value = 5.0   # post spacing
fence.modifiers["fence"].properties.inputs.Socket_5.value = 1.2   # height

# the camp: every piece a copy of its asset
tile.place("prop_tent_model", "tile_sc_tent", TENT[0], TENT[1], TENT_ANGLE, PROP_SCALE)
tile.place("prop_campfire_model", "tile_sc_campfire", FIRE[0], FIRE[1], 0.0, PROP_SCALE)
for index, (x, y, angle) in enumerate(LOG_BENCHES):
    seat = ("prop_log_seat_model_a", "prop_log_seat_model_b")[index % 2]
    tile.place(seat, "tile_sc_log_bench_%d" % index, x, y, math.radians(angle), PROP_SCALE)
tile.place("prop_woodpile_model", "tile_sc_log_stack", LOG_STACK[0], LOG_STACK[1], math.radians(LOG_STACK[2]), PROP_SCALE)
tile.place("prop_bike_post", "tile_sc_bike_post", BIKE_POST[0], BIKE_POST[1], 0.0, PROP_SCALE)
for name, x, y, angle in BIKES:
    tile.place(name, "tile_sc_" + name[5:], x, y, math.radians(angle), PROP_SCALE)
sound = bpy.data.objects.new("tile_sc_snd_campfire", None)
tile.collection.objects.link(sound)
sound.location = ORIGIN + Vector((FIRE[0], FIRE[1], tile.height_at(*FIRE) + 0.5))
sound["atrium_source"] = "sources/fire/campfire.yaml"

# tree, bush, sheep
tile.place("prop_tree_rosette", "tile_sc_tree", TREE[0], TREE[1], 0.0, PROP_SCALE * 0.8)
tile.place("prop_bush_elder", "tile_sc_bush", BUSH[0], BUSH[1], 0.0, PROP_SCALE)
for index, (name, x, y, angle) in enumerate(SHEEP):
    tile.place(name, "tile_sc_sheep_%d" % index, x, y, math.radians(angle), PROP_SCALE)

CAMERA = tile.camera("cam_tile_sc", ELEVATION, 67.0)
SKETCH = "/Users/pascal.vos/Documents/atrium/docs/sketches/campsite-sheep-tile-wide.png"
bpy.context.view_layer.update()
