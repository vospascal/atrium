# Ten metres of a groyne of stones (strekdam), the heap of boulders on its crest, made for the map app
# (`crates/map-app/src/landmarks/groyne_stones.rs`):
#
#   /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python scripts/groyne-stones.py -- \
#       art/map/models/groyne-stones.glb
#
# The stretch lies along x, its crest 4 m across and flat at z = 0 (glTF's y = 0), its sides falling 1 in 2 from
# there (the generator's `GROYNE_CREST_HALF` and `GROYNE_SIDE`). Boulders of 1.0 to 2.0 m lie over the crest and
# the top of the sides, a few on top of the others, each a rough sphere of 80 faces pushed out of shape and
# halved, flat shaded. The map app hides what is under high water, just over the crest, so only the boulders' tops show; the
# sides lower down are painted on the sea's bed (`water.wgsl`, `groyne_stones`). By eye from Pascal's photographs of
# groynes of rubble (2026-12-18: "Looks like paving", "Should be 3D", and one of pale boulders of many tones, green
# with weed where the sea wets them): pale grey, beige and brown stones, rounded and angular, darker at the foot,
# and the lower ones' tops green.

import math
import random
import sys

import bmesh
import bpy

out = sys.argv[sys.argv.index("--") + 1]
chance = random.Random(1907)

LENGTH = 10.0  # metres of groyne
CREST_HALF = 2.0  # half the crest's width
SIDE = 2.0  # metres out for a metre down
# how far out from the middle the boulders lie, a few more along the middle than out to the sides, so the heap's
# outline is ragged: the crest and the top 0.5 m of its sides
ACROSS = 3.0
SIZE = (1.0, 2.0)  # a boulder's width, the least and the most
# the stones' tones, dry: pale grey, beige, warmer browns, a cool blue-grey and darker greys, as the photographs'
TONES = [
    (0.72, 0.71, 0.68),
    (0.62, 0.61, 0.59),
    (0.68, 0.63, 0.55),
    (0.56, 0.50, 0.43),
    (0.48, 0.43, 0.38),
    (0.58, 0.59, 0.60),
    (0.44, 0.44, 0.43),
    (0.38, 0.37, 0.36),
]
WEED = (0.30, 0.40, 0.16)  # the green of the weed on the wet stones
# how high over the crest a boulder's weed reaches, in metres: none, a little, over most of a low boulder, and
# over all of one, its top green, as many are in the photographs
WEED_UP_TO = [None, 0.3, 0.7, 3.0]
COLUMNS = len(WEED_UP_TO) * len(TONES)  # each tone with each reach of weed
PICTURE = (128, 64)  # the picture's width and height
LOW, HIGH = -0.8, 1.4  # the heights the picture's rows span, bottom to top


def ground(across):
    """The dam's face `across` metres from its middle."""
    return -max(0.0, abs(across) - CREST_HALF) / SIDE


bpy.ops.wm.read_factory_settings(use_empty=True)

# boulders thrown at random and kept where they do not sit too far into one already there, then a few more on top
boulders = []
for _ in range(4000):
    size = chance.uniform(*SIZE)
    x = chance.uniform(-LENGTH / 2.0, LENGTH / 2.0)
    y = ACROSS * math.copysign(chance.random() ** 1.4, chance.uniform(-1.0, 1.0))
    if all(math.hypot(x - other[0], y - other[1]) > 0.4 * (size + other[2]) for other in boulders):
        boulders.append((x, y, size, 0.0))
lying = len(boulders)
for _ in range(lying // 6):
    size = chance.uniform(SIZE[0], (SIZE[0] + SIZE[1]) / 2.0)
    x = chance.uniform(-LENGTH / 2.0, LENGTH / 2.0)
    y = chance.uniform(-CREST_HALF, CREST_HALF)
    boulders.append((x, y, size, 0.3 * size))

body = bmesh.new()
uv_layer = body.loops.layers.uv.new("UVMap")
lowest, highest = 0.0, 0.0
for x, y, size, lifted in boulders:
    made = bmesh.ops.create_icosphere(body, subdivisions=2, radius=size / 2.0)
    flat = chance.uniform(0.55, 0.8)
    turn = chance.uniform(0.0, math.tau)
    tone = chance.randrange(len(TONES))
    weed = chance.randrange(len(WEED_UP_TO))
    # pushed out of shape: stretched, and each point moved in or out a little, so it is rounded and angular
    stretch = (chance.uniform(0.8, 1.25), chance.uniform(0.8, 1.25))
    # on the face under it, a sixth of its height into it, tilted with the side it lies on
    foot = ground(y) + lifted
    tilt = 0.0 if abs(y) <= CREST_HALF else math.copysign(1.0 / SIDE, y)
    moved = {}
    for vertex in made["verts"]:
        bump = chance.uniform(0.88, 1.08)
        ex, ey, ez = (
            vertex.co.x * stretch[0] * bump,
            vertex.co.y * stretch[1] * bump,
            vertex.co.z * flat * bump,
        )
        ex, ey = ex * math.cos(turn) - ey * math.sin(turn), ex * math.sin(turn) + ey * math.cos(turn)
        z = foot + size * flat * 0.5 * 0.66 + ez - tilt * ey
        moved[vertex] = (x + ex, y + ey, z)
    for vertex, at in moved.items():
        vertex.co = at
        lowest, highest = min(lowest, at[2]), max(highest, at[2])
    # the weed is in the picture's rows, up to a height, so its edge is a line along the boulder and not the faces'
    column = weed * len(TONES) + tone
    for face in {face for vertex in made["verts"] for face in vertex.link_faces}:
        for loop in face.loops:
            v = (loop.vert.co.z - LOW) / (HIGH - LOW)
            loop[uv_layer].uv = ((column + 0.5) / COLUMNS, min(0.98, max(0.02, v)))

mesh = bpy.data.meshes.new("groyne-stones")
body.normal_update()
body.to_mesh(mesh)
body.free()
for polygon in mesh.polygons:
    polygon.use_smooth = False

# the picture: a column for each tone and reach of weed, speckled; each darker low down, where the sea wets it, and
# darkest at high water's level (z = 0) and under it, and green with weed up to its reach, a little ragged
width, height = PICTURE
image = bpy.data.images.new("groyne-stones", width=width, height=height, alpha=False)
pixels = []
for row in range(height):
    z = LOW + (row + 0.5) / height * (HIGH - LOW)
    wet = max(0.0, min(1.0, (0.4 - z) / 0.5))
    for column in range(width):
        index = (column * COLUMNS) // width
        dry = TONES[index % len(TONES)]
        reach = WEED_UP_TO[index // len(TONES)]
        if reach is not None:
            edge = reach + chance.uniform(-0.04, 0.04)
            weedy = max(0.0, min(1.0, (edge - z) / 0.08))
            dry = tuple(d + (w - d) * 0.8 * weedy for d, w in zip(dry, WEED))
        colour = tuple(channel * (1.0 - 0.4 * wet) for channel in dry)
        speckle = 1.0 + chance.uniform(-0.07, 0.07)
        pixels.extend([max(0.0, min(1.0, channel * speckle)) for channel in colour] + [1.0])
image.pixels = pixels
image.pack()

material = bpy.data.materials.new("groyne-stones")
material.use_nodes = True
shader = material.node_tree.nodes["Principled BSDF"]
texture = material.node_tree.nodes.new("ShaderNodeTexImage")
texture.image = image
material.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
mesh.materials.append(material)

thing = bpy.data.objects.new("groyne-stones", mesh)
bpy.context.scene.collection.objects.link(thing)
bpy.context.view_layer.objects.active = thing
thing.select_set(True)
# half the faces: a groyne is twenty stretches and a map has a few, and at 80 faces a boulder a start map's
# groynes were about 300 000 triangles; at half, the boulders keep their rounded, angular look
halved = thing.modifiers.new("halved", "DECIMATE")
halved.ratio = 0.5
bpy.ops.object.modifier_apply(modifier=halved.name)
bpy.ops.export_scene.gltf(
    filepath=out,
    export_format="GLB",
    use_selection=True,
    export_yup=True,
    export_apply=True,
    export_image_format="AUTO",
)
print(
    f"groyne-stones: {len(boulders)} boulders ({lying} lying), {len(mesh.polygons)} triangles, "
    f"from {lowest:.2f} to {highest:.2f} m, written to {out}"
)
