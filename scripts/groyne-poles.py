# Ten metres of a groyne of wooden poles (paalhoofd), as the Zeeland coast has them: two rows of poles set close,
# each a little taller or shorter, leaning a little, dark and wet below, made for the map app
# (`crates/map-app/src/landmarks/groyne_poles.rs`) from copies of Pascal's timber post (`docs/sketches/timber-post.glb`,
# a scan of 61 000 triangles and a picture of 4096). Its light copy is made first, its colour baked onto 27 triangles
# (decimating the scan as it is tore it apart at its picture's seams), then this lays the groyne out of it:
#
#   /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/optimize-model.py -- \
#       docs/sketches/timber-post.glb <light post.glb> 30 256 bake
#   /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python scripts/groyne-poles.py -- \
#       <light post.glb> art/map/models/groyne-poles.glb
#
# The stretch lies along x, its rows either side of it, its feet at the ground (Blender's z = 0, glTF's y = 0). Every
# number is by eye from Pascal's photographs of them (2026-12-18), but the poles' size: 20 to 25 cm across, set
# touching.

import math
import random
import sys

import bmesh
import bpy

arguments = sys.argv[sys.argv.index("--") + 1 :]
post_file, out = arguments[0], arguments[1]
random.seed(1907)

LENGTH = 10.0  # metres of groyne
ROWS_APART = 1.6  # between the two rows' middles
WIDE = (0.20, 0.25)  # a pole's width, the least and the most
WET_UP_TO = 0.7  # how high up a pole the sea wets it dark, in metres

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=post_file)
post = next(thing for thing in bpy.data.objects if thing.type == "MESH")
post_mesh = post.data
picture = post_mesh.materials[0].node_tree.nodes["Image Texture"].image
corners = [post.matrix_world @ point.co for point in post_mesh.vertices]
middle = (
    (min(c.x for c in corners) + max(c.x for c in corners)) / 2.0,
    (min(c.y for c in corners) + max(c.y for c in corners)) / 2.0,
)
foot, top = min(c.z for c in corners), max(c.z for c in corners)
across = max(max(c.x for c in corners) - min(c.x for c in corners), max(c.y for c in corners) - min(c.y for c in corners))

# where each pole stands, how wide and tall, and how it leans
tallest = 0.0
poles = []
for row in (-0.5, 0.5):
    # poles set touching from one end of the stretch to the other, so the stretches join with no gap
    widths = []
    while sum(widths) < LENGTH:
        widths.append(random.uniform(*WIDE))
    fit = LENGTH / sum(widths)
    along = -LENGTH / 2.0
    for wide in widths:
        wide *= fit
        along += wide / 2.0
        # standing 1.4 to 2.0 m over the sand and 0.4 m into it (`groyne_poles.rs`), a few broken off short
        height = random.uniform(1.8, 2.4) if random.random() > 0.08 else random.uniform(1.0, 1.5)
        lean = (random.uniform(-0.04, 0.04), random.uniform(-0.04, 0.04))
        if abs(along) + wide / 2.0 > LENGTH / 2.0 - 0.05:
            lean = (0.0, lean[1])
        # a quarter turn or more each, so the marks the scan has on one face are not on every pole's same face
        turn = random.randrange(4) * math.pi / 2.0 + random.uniform(-0.15, 0.15)
        poles.append((along, row * ROWS_APART + random.uniform(-0.03, 0.03), wide, height, lean, turn))
        tallest = max(tallest, height)
        along += wide / 2.0

# a copy of the post for each pole, cut at the height the sea wets it, the wet part on the picture's dark half
body = bmesh.new()
for x, y, wide, height, lean, turn in poles:
    copy = bmesh.new()
    copy.from_mesh(post_mesh)
    uv_layer = copy.loops.layers.uv.active
    scale_across, scale_up = wide / across, height / (top - foot)
    for vertex in copy.verts:
        at = post.matrix_world @ vertex.co
        ex, ey, up = (at.x - middle[0]) * scale_across, (at.y - middle[1]) * scale_across, (at.z - foot) * scale_up
        ex, ey = ex * math.cos(turn) - ey * math.sin(turn), ex * math.sin(turn) + ey * math.cos(turn)
        vertex.co = (x + ex + lean[0] * up, y + ey + lean[1] * up, up)
    wet_line = WET_UP_TO * random.uniform(0.85, 1.15)
    bmesh.ops.bisect_plane(
        copy,
        geom=copy.verts[:] + copy.edges[:] + copy.faces[:],
        plane_co=(0.0, 0.0, wet_line),
        plane_no=(0.0, 0.0, 1.0),
    )
    bmesh.ops.triangulate(copy, faces=copy.faces[:])
    for face in copy.faces:
        wet = face.calc_center_median().z < wet_line
        for loop in face.loops:
            u, v = loop[uv_layer].uv
            loop[uv_layer].uv = (u / 2.0 + (0.5 if wet else 0.0), v)
    mesh = bpy.data.meshes.new("pole")
    copy.to_mesh(mesh)
    copy.free()
    body.from_mesh(mesh)
    bpy.data.meshes.remove(mesh)

mesh = bpy.data.meshes.new("groyne-poles")
body.normal_update()
body.to_mesh(mesh)
body.free()

# the picture: the post's own on the left, weathered half way to grey by the sea's salt and sun as the
# photographs' poles are, and on the right the same dark and green-brown, wet with the sea
size = picture.size[0]
own = list(picture.pixels)
image = bpy.data.images.new("groyne-poles", width=2 * size, height=size, alpha=False)
soaked = (0.20, 0.19, 0.13)
WEATHERED = 0.5  # how far the post's colour goes to its own grey
pixels = []
for row in range(size):
    for half in (0, 1):
        for column in range(size):
            at = 4 * (row * size + column)
            colour = own[at : at + 3]
            grey = sum(colour) / 3.0
            colour = [channel + (grey - channel) * WEATHERED for channel in colour]
            if half:
                colour = [channel * 0.45 + wet * 0.3 for channel, wet in zip(colour, soaked)]
            pixels.extend(colour + [1.0])
image.pixels = pixels
image.pack()

material = bpy.data.materials.new("groyne-poles")
material.use_nodes = True
shader = material.node_tree.nodes["Principled BSDF"]
texture = material.node_tree.nodes.new("ShaderNodeTexImage")
texture.image = image
material.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
mesh.materials.append(material)

bpy.data.objects.remove(post)
thing = bpy.data.objects.new("groyne-poles", mesh)
bpy.context.scene.collection.objects.link(thing)
for other in list(bpy.data.objects):
    if other is not thing:
        bpy.data.objects.remove(other)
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
print(
    f"groyne-poles: {len(poles)} poles, {len(mesh.polygons)} triangles, tallest {tallest:.2f} m, "
    f"written to {out}"
)
