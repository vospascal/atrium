# One fall's debris of chalk, some years old, lying at the foot of a chalk cliff, made for the map app
# (`crates/map-app/src/landmarks/chalk_blocks.rs`):
#
#   /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python scripts/chalk-blocks.py -- \
#       art/map/models/chalk-blocks.glb
#
# The cliff is on the model's -x side (the generator turns the model so its +x points out to sea, with up to 25
# degrees either way); the fan reaches 8 m out from it along x and is 12 m across at its outer edge along y,
# narrower under the cliff. Blocks of 0.5 to 3 m, the big ones at the outer edge and the small ones near the cliff
# (Beachy Head 1999: "boulders over 3 m at its edge", `docs/chalk-coast-figures.md` section 7). Chalk breaks along
# beds 0.3 to 0.8 m thick and joints 0.5 to 1.5 m apart, so a block is a slab, but a broken one: its corners moved
# well out of square, two to four of them knocked off, and its faces broken by a few lumps that stand out of them (a
# clean box with one corner cut read as a crate, not as rock), flat shaded, lying tilted, the lowest sunk into the
# ground to the model's 0.4 m. Ground is at z = 0 (glTF's y = 0).
#
# Colours: the chalk toned down to the wall's as the app draws it (a fall's own white, #f2f0ec on photographs, stood
# out from the face; Pascal 2026-12-24), the lowest part dark green weed #444f46 and over it yellow-green algae
# #c0b48a, both measured (`docs/coast-look-references.md`, "Fallen blocks and fans"). The algae reach half a
# metre over the weed and fade out there (by eye: with the whole side in the algae's colour the heap was cream
# boxes); over them a side is the chalk, a little greyer than a top. The picture's rows are heights, so the weed's
# and the algae's edges are level lines along each block and not its faces' sawtooth, with a band at the top of the
# picture for the faces that look up; its columns are a block's tone and how high its weed reaches.

import math
import random
import sys

import bmesh
import bpy
from mathutils import Euler

out = sys.argv[sys.argv.index("--") + 1]
chance = random.Random(2019)

COUNT = 18
REACH = 8.0  # how far out from the cliff the fan lies, along x
HALF_WIDTH = (2.4, 6.0)  # half the fan's width at the cliff and at its outer edge
SIZE = (0.5, 3.0)  # a block's longest side, the least and the most
BEDS = (0.3, 0.8)  # the thickness of a bed of chalk
SUNK = 0.4  # the most a block goes into the ground
SIDE_UP = 0.55  # a face whose normal points up by more than this is a top
TOP = (0xE2, 0xDE, 0xD0)
SIDE = (0xCF, 0xCA, 0xBA)  # the chalk of a side, a little greyer than a top; by eye
ALGAE = (0xC0, 0xB4, 0x8A)
ALGAE_OVER_WEED = 0.5  # how far over the weed's edge the algae reach, in metres, and
ALGAE_FADE = 0.3  # over how many metres they fade out into the chalk; by eye
WEED = (0x44, 0x4F, 0x46)
# how high over the ground the weed reaches up a block, in metres: a level line over the whole fall, a little
# different for each block
WEED_AT = [0.10, 0.20, 0.30, 0.42]
TONES = 6  # a block's tone: a little lighter or darker
COLUMNS = TONES * len(WEED_AT)
PICTURE = (128, 64)
LOW, HIGH = -SUNK, 3.0  # the heights the picture's rows span, bottom to top
BAND = 0.9  # the share of the picture's rows that are heights; over it, the white of the faces that look up


def box(length, width, thickness):
    """A broken slab of the sides, as the points of a hull: its corners moved out of square, two to four knocked
    off, and a few lumps standing out of its faces."""
    half = (length / 2.0, width / 2.0, thickness / 2.0)
    corners = [(sx, sy, sz) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
    cut = set(chance.sample(range(8), chance.choice([2, 3, 3, 4])))
    points = []
    for index, (sx, sy, sz) in enumerate(corners):
        at = [s * h * (1.0 + chance.uniform(-0.2, 0.2)) for s, h in zip((sx, sy, sz), half)]
        if index in cut:
            # the corner knocked off by a plane through a fifth to a half of each of its three edges, each its own
            for axis in range(3):
                moved = list(at)
                moved[axis] -= (sx, sy, sz)[axis] * chance.uniform(0.2, 0.5) * 2.0 * half[axis]
                points.append(moved)
        else:
            points.append(at)
    # the lumps: a point on a face, off its middle, standing out of it by a tenth to a quarter of the slab's half
    # thickness that way
    for _ in range(chance.choice([2, 3, 4])):
        axis = chance.randrange(3)
        side = chance.choice([-1, 1])
        at = [chance.uniform(-0.6, 0.6) * h for h in half]
        at[axis] = side * half[axis] * (1.0 + chance.uniform(0.1, 0.25))
        points.append(at)
    return points


body = bmesh.new()
uv_layer = body.loops.layers.uv.new("UVMap")
bpy.ops.wm.read_factory_settings(use_empty=True)

placed = []
blocks = []
for index in range(COUNT):
    longest = SIZE[0] + (SIZE[1] - SIZE[0]) * ((index + chance.uniform(0.0, 1.0)) / COUNT) ** 1.5
    # the big ones lie out at the edge, the small ones near the cliff
    out_by = (longest - SIZE[0]) / (SIZE[1] - SIZE[0])
    blocks.append((longest, out_by))
chance.shuffle(blocks)
blocks.sort(key=lambda block: -block[0])
for longest, out_by in blocks:
    for _ in range(600):
        x = REACH * min(0.97, max(0.04, 0.08 + 0.85 * out_by ** 0.8 + chance.uniform(-0.14, 0.14)))
        x = min(x, REACH - 0.4 * longest)
        half_width = HALF_WIDTH[0] + (HALF_WIDTH[1] - HALF_WIDTH[0]) * x / REACH
        y = chance.uniform(-half_width, half_width)
        if all(math.hypot(x - other[0], y - other[1]) > 0.5 * (longest + other[2]) * 0.8 for other in placed):
            placed.append((x, y, longest))
            break
    else:
        # no room: left out
        placed.append(None)
placed = [block for block in placed if block is not None]

lowest, highest = 0.0, 0.0
first = True
for x, y, longest in placed:
    width = longest * chance.uniform(0.5, 0.9)
    # whole beds thick, over a quarter to half of its length
    bed = chance.uniform(*BEDS)
    beds = max(1, round(longest * chance.uniform(0.22, 0.5) / bed))
    thickness = min(bed * beds, 1.7, 0.8 * width)
    thickness = max(thickness, 0.28)
    points = box(longest, width, thickness)
    made = [body.verts.new(point) for point in points]
    hull = bmesh.ops.convex_hull(body, input=made, use_existing_faces=False)
    # a lump that does not reach out of the hull is in both lists
    inside = list(set(hull["geom_interior"] + hull["geom_unused"]))
    bmesh.ops.delete(body, geom=inside, context="VERTS")
    kept = [vertex for vertex in made if vertex.is_valid]
    bmesh.ops.remove_doubles(body, verts=kept, dist=0.001)
    kept = [vertex for vertex in kept if vertex.is_valid]
    # lying tilted: most a few degrees, some leaning up to 25
    lean = math.radians(chance.choice([4, 8, 12, 18, 25]))
    tilt = Euler((chance.uniform(-lean, lean), chance.uniform(-lean, lean), chance.uniform(0.0, math.tau)), "XYZ")
    matrix = tilt.to_matrix()
    for vertex in kept:
        vertex.co = matrix @ vertex.co
    bottom = min(vertex.co.z for vertex in kept)
    # sunk into the ground by up to SUNK, the first (the biggest) all the way
    sink = SUNK if first else chance.uniform(0.0, SUNK) * chance.choice([0.0, 0.5, 1.0, 1.0])
    first = False
    for vertex in kept:
        vertex.co = (vertex.co.x + x, vertex.co.y + y, vertex.co.z - bottom - sink)
        lowest, highest = min(lowest, vertex.co.z), max(highest, vertex.co.z)
    tone = chance.randrange(TONES)
    weed = chance.randrange(len(WEED_AT))
    column = weed * TONES + tone
    for face in {face for vertex in kept for face in vertex.link_faces}:
        face.normal_update()
        top = face.normal.z > SIDE_UP
        for loop in face.loops:
            if top:
                v = 0.5 * (1.0 + BAND)
            else:
                v = min(BAND - 0.01, max(0.01, (loop.vert.co.z - LOW) / (HIGH - LOW) * BAND))
            loop[uv_layer].uv = ((column + 0.5) / COLUMNS, v)

# it lies from the cliff out: the cliff side of the fan at x = 0, its middle over the origin along y
bmesh.ops.recalc_face_normals(body, faces=body.faces[:])
least_x = min(vertex.co.x for vertex in body.verts)
middle_y = (min(vertex.co.y for vertex in body.verts) + max(vertex.co.y for vertex in body.verts)) / 2.0
for vertex in body.verts:
    vertex.co = (vertex.co.x - least_x, vertex.co.y - middle_y, vertex.co.z)
mesh = bpy.data.meshes.new("chalk-blocks")
body.to_mesh(mesh)
body.free()
for polygon in mesh.polygons:
    polygon.use_smooth = False

# the picture: a column for each tone and reach of weed; up the rows the weed, the algae and then the chalk, the
# weed's edge a level line a little ragged; the band over the rows white
width, height = PICTURE
image = bpy.data.images.new("chalk-blocks", width=width, height=height, alpha=False)
pixels = []
band_rows = round(height * BAND)
for row in range(height):
    z = LOW + (row + 0.5) / band_rows * (HIGH - LOW)
    for column in range(width):
        index = (column * COLUMNS) // width
        tone = 0.93 + 0.14 * (index % TONES) / (TONES - 1)
        reach = WEED_AT[index // TONES]
        if row >= band_rows:
            colour = TOP
        else:
            edge = reach + chance.uniform(-0.03, 0.03)
            weedy = max(0.0, min(1.0, (edge - z) / 0.06))
            grown = max(0.0, min(1.0, (edge + ALGAE_OVER_WEED + ALGAE_FADE - z) / ALGAE_FADE))
            colour = tuple(s + (a - s) * grown for s, a in zip(SIDE, ALGAE))
            colour = tuple(a + (w - a) * weedy for a, w in zip(colour, WEED))
        speckle = tone * (1.0 + chance.uniform(-0.04, 0.04))
        pixels.extend([max(0.0, min(1.0, channel / 255.0 * speckle)) for channel in colour] + [1.0])
image.pixels = pixels
image.pack()

material = bpy.data.materials.new("chalk-blocks")
material.use_nodes = True
shader = material.node_tree.nodes["Principled BSDF"]
texture = material.node_tree.nodes.new("ShaderNodeTexImage")
texture.image = image
material.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
mesh.materials.append(material)

thing = bpy.data.objects.new("chalk-blocks", mesh)
bpy.context.scene.collection.objects.link(thing)
bpy.context.view_layer.objects.active = thing
thing.select_set(True)
bpy.ops.export_scene.gltf(
    filepath=out,
    export_format="GLB",
    use_selection=True,
    export_yup=True,
    export_apply=True,
    export_image_format="AUTO",
)
xs = [vertex.co.x for vertex in mesh.vertices]
ys = [vertex.co.y for vertex in mesh.vertices]
print(
    f"chalk-blocks: {len(placed)} blocks, {len(mesh.polygons)} triangles, x {min(xs):.2f} to {max(xs):.2f}, "
    f"y {min(ys):.2f} to {max(ys):.2f}, z {lowest:.2f} to {highest:.2f} m, written to {out}"
)
