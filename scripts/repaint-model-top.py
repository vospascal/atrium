"""Paint out the dark specks of a light model's part over its shaft, in the picture it has, keeping the rest.

Run with Blender, headless:

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/repaint-model-top.py -- \
        <scan.glb> <light.glb> <output.glb> <metres tall>

For the offshore lighthouse (Pascal, 2026-12-18: "solve any issues you see"): its light model has the scan's
photograph baked on (`optimize-model.py ... bake stones 31 onto <Pascal's light version>`), which he liked on the
tower, and its gallery, railings and lantern had black specks: that light version has thousands of small
triangles there, each baked to a small piece of the picture from one spot of the photograph, and on a rivet, a
shadow or a gap between the railing's bars that spot is dark. Pascal's light version is no longer on disk, so
the model is not baked again: its own picture is kept and painted over. The scan is sorted into paints as
`optimize-model.py`'s `paint` sorts it (`model_paint.py`); each of the light model's triangles over the shaft
up to the foot of the lantern's glass takes the paint of the scan's face its middle looks at, along its normal
out and in as a bake looks (the nearest face instead was a corbel beside the wall under it, which painted red
tongues on the white), else the nearest, and in its piece of the picture, to a pixel and a half past its edge, what is dark is painted
over in that paint: only the dark, as the paints count each of the scan's faces over the shaft by its own
colour, and under the corbels the scan's photograph has red run into the white, which painted whole red
tongues there. Glass keeps its photograph (the gallery's windows). A triangle reaching down into the shaft is
left (by its middle, long thin ones painted a notch into the photograph's red band), and so is the lantern (the
paint counts what is dark under the roof as white, seen between the bars, which made its glass a checker of
black and white); the glass's foot is where the lowest twentieth of the scan's faces sorted as glass over the
shaft are. The stones (the picture's right strip, `STONES_STRIP` of it) and the shaft keep
what they had. Then every pixel no piece covers takes the colour of the nearest one, so the empty black between
the pieces does not run into them as the picture is made smaller. Only the picture in the file changes: its
bytes are put in place of the old ones, the mesh and everything else as it was.
"""

import json
import os
import struct
import sys
import tempfile

import bpy
import numpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from model_paint import DARK_UNDER, GLASS, painted_flat  # noqa: E402

arguments = sys.argv[sys.argv.index("--") + 1 :]
scan, light_path, target, tall = arguments[0], arguments[1], arguments[2], float(arguments[3])
# the share of the light model's picture across, at its right edge, that holds its stones (`optimize-model.py`)
STONES_STRIP = 0.12
# how far along its normal, out and in, a triangle looks for the scan's surface, as a share of the model's size
# (the bake's longest reach, `optimize-model.py`)
LOOK = 0.05
# how far past its edge a triangle's piece of the picture is painted, in pixels: the picture is sampled between
# pixels, and a triangle's edge pixel takes half of the one beside it
PAST_THE_EDGE = 1.5



def across(one, other):
    """The cross product of two vectors in the plane (the last axis), a number: twice the area they span."""
    return one[..., 0] * other[..., 1] - one[..., 1] * other[..., 0]


bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=scan)
full = next(item for item in bpy.context.scene.objects if item.type == "MESH")
shaft = painted_flat(full, tall)[0]
paint = full.data.color_attributes["paint"].data
sorted_as = numpy.empty(len(full.data.polygons), numpy.int32)
full.data.attributes["sorted"].data.foreach_get("value", sorted_as)
centres = numpy.empty(len(full.data.polygons) * 3, numpy.float32)
full.data.polygons.foreach_get("center", centres)
heights = centres.reshape(-1, 3)[:, 2]
lantern = numpy.percentile(heights[(sorted_as == GLASS) & (heights > shaft)], 5)
print(f"repaint: over the shaft at {shaft:.3f} to the lantern's glass at {lantern:.3f}, in the scan's units")
before = set(bpy.context.scene.objects)
bpy.ops.import_scene.gltf(filepath=light_path)
light = next(item for item in bpy.context.scene.objects if item not in before and item.type == "MESH")
image = next(
    node.image
    for slot in light.material_slots
    for node in slot.material.node_tree.nodes
    if node.type == "TEX_IMAGE" and node.image is not None
)
width, height = image.size
pixels = numpy.empty(width * height * 4, numpy.float32)
image.pixels.foreach_get(pixels)
pixels = pixels.reshape(height, width, 4)

from mathutils.bvhtree import BVHTree  # noqa: E402

nearest = BVHTree.FromObject(full, bpy.context.evaluated_depsgraph_get())
into_full = full.matrix_world.inverted() @ light.matrix_world
turn_into_full = into_full.to_3x3().inverted().transposed()
reach = max(full.dimensions) * LOOK
layer = light.data.uv_layers.active.data
painted = 0
for face in light.data.polygons:
    corners = [numpy.array(layer[loop].uv) * (width, height) for loop in face.loop_indices]
    if sum(corner[0] for corner in corners) / len(corners) > width * (1.0 - STONES_STRIP):
        continue
    middle = into_full @ face.center
    lowest = min((into_full @ light.data.vertices[vertex].co).z for vertex in face.vertices)
    highest = max((into_full @ light.data.vertices[vertex].co).z for vertex in face.vertices)
    if lowest <= shaft or highest >= lantern:
        continue
    normal = (turn_into_full @ face.normal).normalized()
    hits = [
        nearest.ray_cast(middle + normal * reach * way, -normal * way, 2.0 * reach) for way in (1.0, -1.0)
    ]
    hits = [hit for hit in hits if hit[2] is not None]
    if hits:
        index = min(hits, key=lambda hit: (hit[0] - middle).length)[2]
    else:
        _, _, index, _ = nearest.find_nearest(middle)
    if index is None or sorted_as[index] == GLASS:
        continue
    colour = paint[full.data.polygons[index].loop_start].color_srgb[:3]
    # each triangle of the face's fan: the pixels whose middles lie inside it, grown by `PAST_THE_EDGE`
    for second in range(1, len(corners) - 1):
        triangle = numpy.array([corners[0], corners[second], corners[second + 1]])
        low = numpy.maximum(numpy.floor(triangle.min(axis=0) - PAST_THE_EDGE).astype(int), 0)
        high = numpy.minimum(numpy.ceil(triangle.max(axis=0) + PAST_THE_EDGE).astype(int), (width - 1, height - 1))
        xs, ys = numpy.meshgrid(numpy.arange(low[0], high[0] + 1), numpy.arange(low[1], high[1] + 1))
        points = numpy.stack([xs + 0.5, ys + 0.5], axis=-1)
        inside = numpy.ones(xs.shape, bool)
        area = across(triangle[1] - triangle[0], triangle[2] - triangle[0])
        for start in range(3):
            edge = triangle[(start + 1) % 3] - triangle[start]
            length = max(numpy.hypot(*edge), 1e-9)
            # the signed distance of each pixel's middle to the edge's line, positive inside
            distance = across(edge, points - triangle[start]) * numpy.sign(area or 1.0) / length
            inside &= distance > -PAST_THE_EDGE
        dark = pixels[ys, xs, :3].mean(axis=-1) < DARK_UNDER
        pixels[ys[inside & dark], xs[inside & dark], :3] = colour
    painted += 1
print(f"repaint: the dark of {painted} faces over the shaft painted over")

# every pixel no piece covers (black, as the bake and its fill left it) takes the mean of the covered ones
# beside it, ring by ring, until none is left
known = pixels[:, :, :3].sum(axis=2) > 0.0
rings = 0
while not known.all():
    total = numpy.zeros((height, width, 3), numpy.float32)
    count = numpy.zeros((height, width), numpy.float32)
    for down, across in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        shifted = numpy.roll(known, (down, across), axis=(0, 1))
        total += numpy.roll(pixels[:, :, :3], (down, across), axis=(0, 1)) * shifted[:, :, None]
        count += shifted
    grow = ~known & (count > 0)
    pixels[grow, :3] = total[grow] / count[grow][:, None]
    known |= grow
    rings += 1
pixels[:, :, 3] = 1.0
print(f"repaint: the empty space filled in {rings} rings")
image.pixels.foreach_set(pixels.reshape(-1))
written = tempfile.NamedTemporaryFile(suffix=".png", delete=False).name
image.filepath_raw = written
image.file_format = "PNG"
image.save()
picture = open(written, "rb").read()
os.remove(written)

# the picture's bytes put in place of the old ones in the light model's file, every buffer view after it moved
data = open(light_path, "rb").read()
length = struct.unpack("<I", data[12:16])[0]
description = json.loads(data[20 : 20 + length])
binary = data[20 + length + 8 :]
views = description["bufferViews"]
image_views = [item["bufferView"] for item in description["images"]]
if len(image_views) != 1:
    raise SystemExit("repaint takes a model of one picture")
replaced = views[image_views[0]]
start, old = replaced.get("byteOffset", 0), replaced["byteLength"]
padded = picture + b"\0" * (-len(picture) % 4)
shift = len(padded) - (old + (-old % 4))
for view in views:
    if view.get("byteOffset", 0) > start:
        view["byteOffset"] += shift
replaced["byteLength"] = len(picture)
binary = binary[:start] + padded + binary[start + old + (-old % 4) :]
binary += b"\0" * (-len(binary) % 4)
description["buffers"][0]["byteLength"] = len(binary)
description["images"][0]["mimeType"] = "image/png"
text = json.dumps(description, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
with open(target, "wb") as file:
    file.write(struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(text) + 8 + len(binary)))
    file.write(struct.pack("<I", len(text)) + b"JSON" + text)
    file.write(struct.pack("<I", len(binary)) + b"BIN\0" + binary)
print(f"repaint: written {target}")
