"""Make a light copy of a model for the map app, looking the same from the map's distances.

Run with Blender, headless:

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/optimize-model.py -- \
        <input.glb> <output.glb> <triangles> <texture pixels> [bake [stones <metres tall>] [paint <metres tall>] [onto <light.glb>]]

What it does to the model, and why:
- the mesh is decimated (collapse) to about <triangles>;
- its colour picture becomes one of <texture pixels> square, written as PNG (the map app reads PNG, as it
  does its other pictures, and has no JPEG decoder). Without `bake` the model's own picture is scaled and
  the decimated mesh keeps its texture coordinates: right for a simple shape (the beach post, a box). With
  `bake` the decimated mesh gets texture coordinates of its own (smart UV project) and the original's
  colour is baked onto them in Cycles, from the full mesh to the light one: for a shape whose many seams
  the decimation pulls apart (the lighthouse showed lines of the picture's background across its tower);
- with `bake`, the light mesh's normals are smoothed over their neighbours (the full mesh's are bumpy at a
  scale its density hides, and the light one showed them as streaks down the lighthouse's tower);
- with `stones`, a heap of rough stones is laid round the model's foot before the bake, and baked with it:
  an offshore lighthouse stands on stones heaped round it against the sea's scour (Pascal, with a photograph
  of the Roter Sand). <metres tall> is how tall the model stands in the world, so the stones are sized in
  metres: `STONES` below;
- with `paint`, the scan's own colours are replaced by flat paints before the bake (`painted_flat`): a
  scanned picture carries dirt, shadow and flecks of what was seen through a railing's bars, which the
  light mesh showed as black strokes (Pascal, on the offshore lighthouse: "this not acceptable"; "paint it
  your self"). <metres tall> is the model's height in the world. The shaft is painted in bands by height,
  each the colour most of the scan has at that height, so a band's edge is level whatever the triangles;
  above it each of the scan's faces takes its paint, the dirt counted as white and anything dark under the
  roof as white too (it is what was seen between the bars). It also keeps most of the triangles for the
  part above the shaft (`PAINT_KEEP_TOP`);
- with `onto`, the bake goes onto a light model given instead of one made by decimation (Pascal's light
  versions of the lighthouses, made clean in another tool: crisp railings and panels no decimation of a scan
  gives). Only its shape is read (its pictures, in KTX2, which Blender does not read, are dropped), it must
  stand where the full model stands, and its own normals are kept, so its edges stay crisp; <triangles> is
  then not used;
- the metal-roughness and normal textures are dropped, and the metal made 0: the map app draws flat
  colours lit by a few tones, with no physically based shading and no normal maps, so they are never read.
"""

import os
import sys

import bpy

arguments = sys.argv[sys.argv.index("--") + 1 :]
source, target, triangles, pixels = arguments[0], arguments[1], int(arguments[2]), int(arguments[3])
baking = arguments[4:5] == ["bake"]
stones_tall = float(arguments[arguments.index("stones") + 1]) if "stones" in arguments else None
painting_tall = float(arguments[arguments.index("paint") + 1]) if "paint" in arguments else None
given_light = arguments[arguments.index("onto") + 1] if "onto" in arguments else None
# how many times a baked model's normals are averaged with their neighbours' (by eye: 5 left streaks on the
# Eierland lighthouse's tower, 20 shaded it as evenly as the full model; the offshore one's wider tower still
# had creases down its shaded side at 20, Pascal)
NORMAL_SMOOTHING = 40
# the space between the pieces of a baked picture, as a share of it: 6 pixels of 2048, filled with each
# piece's edge colour 16 rings out (`filled`), so the empty picture's black does not run into a piece as the
# picture is made smaller for the distance (at 4 pixels and 8 it showed as a dark line down a seam of the
# offshore lighthouse's tower, Pascal)
UV_MARGIN = 0.003
FILL_RINGS = 16
# `paint`: the scan's colours sorted into paints, each painted its median colour (by eye: these split the
# offshore lighthouse's scan into its red, white, black, glass and dirt)
RED, WHITE, DARK, GLASS, GREY = range(5)
# how fine the height bands of a painted model's shaft are, and the shortest band kept, in steps (24 cm on
# the offshore lighthouse: the scan has flickers of red and white 6 cm high under its gallery)
PAINT_STEPS = 1024
PAINT_SHORTEST = 8
# how strongly the part of a painted model over its shaft is kept from the decimation, against the shaft's 1:
# at 0.05 nearly all of the offshore lighthouse's triangles go to its gallery, railings and lantern (its shaft,
# a cone, keeps about 1300), where an even decimation gave the top a third of them and the railings came out
# as a lumpy wall
PAINT_KEEP_TOP = 0.05
# the share of a painted model's height at its top its roof is looked for in (by eye: the offshore
# lighthouse's roof is its top 12 %, the Eierland's its top 10 %; its gallery's deck, 25 % down, must not be)
ROOF_SHARE = 0.15
# the share of a painted model's picture across, at its right edge, that holds its shaft's bands
BAND_STRIP = 0.02
# the share of a baked picture across that the stones get, if there are any (by eye)
STONES_STRIP = 0.12
# the stones round an offshore lighthouse's foot, in metres, all by eye and the same as the generator's
# heap (`atrium_tiles::Mound`): how high the heap's flat top is over the foot, how far it reaches
# past the foot's rim (the apron), how far in under the foot's rim the stones start, how many and how big
# across. Only the apron has stones: the heap's side is under high water, which the map app draws as a
# sheet that hides whatever is under it
STONES = {"over": 1.3, "apron": 4.0, "inside": 0.3, "count": 400, "size": (0.8, 1.8)}


def stone_heap(foot_radius, foot_height, metre):
    """A heap of stones round a foot of `foot_radius` whose bottom is at `foot_height` (model units, z up),
    with `metre` model units to a metre: one object of rough stones (icosahedra pushed out of shape)."""
    import bmesh
    import math
    import random

    chance = random.Random(1)
    mesh = bmesh.new()
    inner = foot_radius - STONES["inside"] * metre
    outer = foot_radius + STONES["apron"] * metre
    for _ in range(STONES["count"]):
        # spread evenly over the ring's area
        radius = math.sqrt(chance.uniform(inner * inner, outer * outer))
        angle = chance.uniform(0.0, 2.0 * math.pi)
        top = foot_height + STONES["over"] * metre
        size = chance.uniform(*STONES["size"]) * metre
        made = bmesh.ops.create_icosphere(mesh, subdivisions=1, radius=size / 2)
        for vertex in made["verts"]:
            vertex.co.x *= chance.uniform(0.7, 1.3)
            vertex.co.y *= chance.uniform(0.7, 1.3)
            vertex.co.z *= chance.uniform(0.45, 0.8)
        turn = chance.uniform(0.0, 2.0 * math.pi)
        for vertex in made["verts"]:
            x, y = vertex.co.x, vertex.co.y
            vertex.co.x = x * math.cos(turn) - y * math.sin(turn) + radius * math.cos(angle)
            vertex.co.y = x * math.sin(turn) + y * math.cos(turn) + radius * math.sin(angle)
            # each stone lies on the heap's face, a little into it: the generator raises the sea's bed to
            # the face (`atrium_tiles::Mound`), so the stones stand out of the drawn bed
            vertex.co.z += top + size * 0.15
    data = bpy.data.meshes.new("stones")
    mesh.to_mesh(data)
    heap = bpy.data.objects.new("stones", data)
    bpy.context.scene.collection.objects.link(heap)
    # grey-brown granite, darker and greener low down where the sea wets it and weed grows
    material = bpy.data.materials.new("stones")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = nodes["Principled BSDF"]
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 4.0 / metre
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (0.24, 0.23, 0.21, 1.0)
    ramp.color_ramp.elements[1].color = (0.55, 0.53, 0.49, 1.0)
    links.new(noise.outputs["Fac"], ramp.inputs["Fac"])
    position = nodes.new("ShaderNodeNewGeometry")
    height = nodes.new("ShaderNodeSeparateXYZ")
    links.new(position.outputs["Position"], height.inputs["Vector"])
    wet = nodes.new("ShaderNodeMapRange")
    # wet and weedy at the heap's face, the water's level at high tide, dry from 0.6 m over it
    wet.inputs["From Min"].default_value = foot_height + STONES["over"] * metre
    wet.inputs["From Max"].default_value = foot_height + (STONES["over"] + 0.6) * metre
    links.new(height.outputs["Z"], wet.inputs["Value"])
    weed = nodes.new("ShaderNodeMix")
    weed.data_type = "RGBA"
    weed.inputs["B"].default_value = (0.13, 0.14, 0.08, 1.0)
    links.new(ramp.outputs["Color"], weed.inputs["A"])
    invert = nodes.new("ShaderNodeMath")
    invert.operation = "SUBTRACT"
    invert.inputs[0].default_value = 1.0
    links.new(wet.outputs["Result"], invert.inputs[1])
    links.new(invert.outputs["Value"], weed.inputs["Factor"])
    links.new(weed.outputs["Result"], shader.inputs["Base Color"])
    data.materials.append(material)
    print(f"stones: {len(data.polygons)} triangles")
    return heap

def shape_of(path):
    """The mesh of the glTF model at `path`, imported without its pictures: a copy of the file is written
    with them taken out, as Blender's importer refuses a model whose pictures are KTX2."""
    import json
    import struct
    import tempfile

    data = open(path, "rb").read()
    length = struct.unpack("<I", data[12:16])[0]
    description = json.loads(data[20 : 20 + length])
    rest = data[20 + length :]
    for key in ("images", "textures", "samplers"):
        description.pop(key, None)
    for material in description.get("materials", []):
        material["pbrMetallicRoughness"] = {"metallicFactor": 0.0, "roughnessFactor": 1.0}
        for key in ("normalTexture", "occlusionTexture", "emissiveTexture"):
            material.pop(key, None)
    for key in ("extensionsUsed", "extensionsRequired"):
        kept = [name for name in description.get(key, []) if name != "KHR_texture_basisu"]
        if kept:
            description[key] = kept
        else:
            description.pop(key, None)
    text = json.dumps(description).encode()
    text += b" " * (-len(text) % 4)
    shape = tempfile.NamedTemporaryFile(suffix=".glb", delete=False)
    shape.write(struct.pack("<III", 0x46546C67, 2, 20 + len(text) + len(rest)))
    shape.write(struct.pack("<I", len(text)) + b"JSON" + text + rest)
    shape.close()
    before = set(bpy.context.scene.objects)
    bpy.ops.import_scene.gltf(filepath=shape.name)
    os.remove(shape.name)
    made = [item for item in bpy.context.scene.objects if item not in before and item.type == "MESH"]
    if len(made) != 1:
        raise SystemExit("onto takes a model of one mesh")
    return made[0]


def painted_flat(full, tall):
    """Paints `full`, a scanned model `tall` metres high, in flat paints (see `paint` in the docstring), and
    returns the shaft: the height in model units it is painted in bands up to, above which the triangles are
    kept from the decimation, the model's bottom and top, and the colour of each of `PAINT_STEPS` heights."""
    import numpy

    mesh = full.data
    image = next(item for item in bpy.data.images if item.size[0] > 0)
    width, height = image.size
    texels = numpy.empty(width * height * 4, numpy.float32)
    image.pixels.foreach_get(texels)
    texels = texels.reshape(height, width, 4)[:, :, :3]
    count = len(mesh.polygons)
    if len(mesh.loops) != 3 * count:
        raise SystemExit("paint takes a model of triangles")
    coordinates = numpy.empty(len(mesh.loops) * 2, numpy.float32)
    mesh.uv_layers.active.data.foreach_get("uv", coordinates)
    coordinates = numpy.clip(coordinates.reshape(-1, 3, 2).mean(axis=1), 0.0, 0.9999)
    centres = numpy.empty(count * 3, numpy.float32)
    mesh.polygons.foreach_get("center", centres)
    heights = centres.reshape(-1, 3)[:, 2]
    areas = numpy.empty(count, numpy.float32)
    mesh.polygons.foreach_get("area", areas)
    colour = texels[(coordinates[:, 1] * height).astype(int), (coordinates[:, 0] * width).astype(int)]
    red, green, blue = colour[:, 0], colour[:, 1], colour[:, 2]
    lightness = colour.mean(axis=1)
    paint = numpy.full(count, GREY)
    paint[lightness > 0.55] = WHITE
    paint[lightness < 0.25] = DARK
    paint[(blue > red + 0.06) & (lightness < 0.55)] = GLASS
    paint[red > green + 0.25] = RED
    colours = {kind: numpy.median(colour[paint == kind], axis=0) for kind in range(5) if (paint == kind).any()}

    # the bands: at each height the paint of red, white and dark that covers most of the scan
    bottom, top = heights.min(), heights.max()
    step = numpy.minimum(((heights - bottom) / (top - bottom) * PAINT_STEPS).astype(int), PAINT_STEPS - 1)
    cover = numpy.zeros((PAINT_STEPS, 3))
    for column, kind in enumerate((RED, WHITE, DARK)):
        numpy.add.at(cover[:, column], step[paint == kind], areas[paint == kind])
    band = numpy.array([RED, WHITE, DARK])[cover.argmax(axis=1)]
    changed = True
    while changed:
        changed = False
        start = 0
        for index in range(1, PAINT_STEPS + 1):
            if index == PAINT_STEPS or band[index] != band[start]:
                if index - start < PAINT_SHORTEST and 0 < start and index < PAINT_STEPS:
                    band[start:index] = band[start - 1]
                    changed = True
                start = index
    # the shaft ends a metre over the top of the last red band but the gallery's, under the gallery's
    # corbels; the roof starts at the topmost dark band
    gallery = max(index for index in range(PAINT_STEPS) if band[index] == RED)
    gallery_start = max(index for index in range(gallery) if band[index] != RED) + 1
    red_tops = [
        index for index in range(1, gallery_start) if band[index - 1] == RED and band[index] != RED
    ]
    # a tower red all the way up (the Eierland lighthouse) has no band under its top: its shaft is the red,
    # to half a metre under its top
    shaft_top = red_tops[-1] / PAINT_STEPS + 1.0 / tall if red_tops else gallery / PAINT_STEPS - 0.5 / tall
    shaft = bottom + shaft_top * (top - bottom)
    # the roof: the faces facing up in the top `ROOF_SHARE` of the height that are dark or glass-coloured
    # (the Eierland lighthouse's roof is a blue-grey the sorting counts as glass), painted all in the paint
    # most of them have, its ribs left: the scan has light flecks on it (the offshore lighthouse's) or comes
    # out in patches of both (the Eierland's). Under it anything dark is white, seen between the bars. Its
    # radius is how far out most of them reach; the mast beside it is further out and keeps its own paint
    normals = numpy.empty(count * 3, numpy.float32)
    mesh.polygons.foreach_get("normal", normals)
    facing_up = normals.reshape(-1, 3)[:, 2] > 0.3
    middle = centres.reshape(-1, 3)[:, :2]
    axis = (middle.min(axis=0) + middle.max(axis=0)) / 2.0
    radius = numpy.linalg.norm(middle - axis, axis=1)
    roofing = facing_up & (heights > top - ROOF_SHARE * (top - bottom)) & numpy.isin(paint, (DARK, GLASS))
    painted = numpy.where(heights <= shaft, band[step], paint)
    above = heights > shaft
    painted[above & (painted == GREY)] = WHITE
    if roofing.any():
        roof_paint = max((DARK, GLASS), key=lambda kind: areas[roofing & (paint == kind)].sum())
        roof = numpy.percentile(heights[roofing], 5)
        roof_radius = numpy.percentile(radius[roofing], 95)
        painted[above & (painted == DARK) & (heights < roof)] = WHITE
        covered = (heights >= roof) & (radius <= roof_radius) & numpy.isin(paint, (DARK, GLASS, GREY))
        painted[covered & facing_up] = roof_paint
    else:
        roof = top
        painted[above & (painted == DARK)] = WHITE
    metres = lambda value: round(float((value - bottom) / (top - bottom) * tall), 2)
    print(f"paint: shaft to {metres(shaft)} m, roof from {metres(roof)} m")

    attribute = mesh.color_attributes.new("paint", "BYTE_COLOR", "CORNER")
    corner = numpy.ones((count, 3, 4), numpy.float32)
    corner[:, :, :3] = numpy.array([colours[int(kind)] for kind in range(5)])[painted][:, None, :]
    attribute.data.foreach_set("color_srgb", corner.reshape(-1))
    material = bpy.data.materials.new("paint")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    source_node = material.node_tree.nodes.new("ShaderNodeVertexColor")
    source_node.layer_name = "paint"
    material.node_tree.links.new(source_node.outputs["Color"], shader.inputs["Base Color"])
    mesh.materials.clear()
    mesh.materials.append(material)
    return shaft, bottom, top, numpy.array([colours[int(kind)] for kind in band]), band, painted


def banded(light, stone_faces, baked, pixels, full, shaft, bottom, top, band_colours, band, painted):
    """Paints the strip at the baked picture's right edge in the shaft's bands, the bottom of the picture
    the bottom of the model, and moves the faces of `light`'s shaft onto it at their heights: a band's edge
    is then level and sharp, where baked from the full mesh it came out in steps of its triangles."""
    import numpy

    colour = baked.reshape(pixels, pixels, 4)
    rows = numpy.minimum(numpy.arange(pixels) * PAINT_STEPS // pixels, PAINT_STEPS - 1)
    colour[:, int(pixels * (1.0 - BAND_STRIP)) + 1 :, :3] = band_colours[rows][:, None, :]
    layer = light.data.uv_layers.active.data
    moved = 0
    for face in light.data.polygons:
        if face.index in stone_faces:
            continue
        # by its middle: the decimation leaves long thin triangles up the shaft, some reaching past its top,
        # and baked they gave the bands' edges steps
        if face.center.z > shaft:
            continue
        moved += 1
        for loop, vertex in zip(face.loop_indices, face.vertices):
            share = (light.data.vertices[vertex].co.z - bottom) / (top - bottom)
            layer[loop].uv = (1.0 - BAND_STRIP / 2.0, min(max(share, 0.0), 1.0))
    print(f"paint: {moved} faces of the shaft in bands")
    # a triangle smaller than a pixel of the picture is not baked at all, and many of them packed together
    # are further from a baked one than the fill reaches: they came out black on the gallery's deck. Each
    # takes the paint of the full mesh's face nearest it, from a height of the strip in that paint.
    from mathutils.bvhtree import BVHTree

    nearest = BVHTree.FromObject(full, bpy.context.evaluated_depsgraph_get())
    rows = {}
    for kind in (RED, WHITE, DARK):
        steps = numpy.flatnonzero(band == kind)
        if len(steps):
            rows[kind] = (steps[len(steps) // 2] + 0.5) / PAINT_STEPS
    rows[GLASS] = rows[GREY] = rows[DARK]
    patched = 0
    for face in light.data.polygons:
        if face.index in stone_faces or face.center.z <= shaft:
            continue
        across = sum(layer[loop].uv.x for loop in face.loop_indices) / face.loop_total
        up = sum(layer[loop].uv.y for loop in face.loop_indices) / face.loop_total
        if colour[min(int(up * pixels), pixels - 1), min(int(across * pixels), pixels - 1), :3].sum() > 0.0:
            continue
        _, _, index, _ = nearest.find_nearest(face.center)
        kind = int(painted[index]) if index is not None else WHITE
        for loop in face.loop_indices:
            layer[loop].uv = (1.0 - BAND_STRIP / 2.0, rows[kind])
        patched += 1
    print(f"paint: {patched} faces too small to bake take their paint from the strip")


bpy.ops.wm.read_factory_settings(use_empty=True)
written_pictures = []
bpy.ops.import_scene.gltf(filepath=source)

meshes = [item for item in bpy.context.scene.objects if item.type == "MESH"]
if baking:
    if len(meshes) != 1:
        raise SystemExit("bake takes a model of one mesh")
    full = meshes[0]
    paint_shaft = painted_flat(full, painting_tall) if painting_tall is not None else None
    keep_above = paint_shaft[0] if paint_shaft is not None else None
    light = full.copy()
    light.data = full.data.copy()
    bpy.context.scene.collection.objects.link(light)
    if given_light is not None:
        bpy.data.objects.remove(light)
        light = shape_of(given_light)
        meshes = []
    else:
        for attribute in list(light.data.color_attributes):
            light.data.color_attributes.remove(attribute)
        meshes = [light]
for item in meshes:
    if baking:
        # the points split along the picture's seams are joined first, or the decimation pulls the
        # pieces apart and the light mesh has gaps along them; the baking gives it new seams of its own
        bpy.context.view_layer.objects.active = item
        bpy.ops.object.select_all(action="DESELECT")
        item.select_set(True)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.remove_doubles(threshold=max(item.dimensions) * 1e-4)
        bpy.ops.object.mode_set(mode="OBJECT")
    had = sum(len(polygon.vertices) - 2 for polygon in item.data.polygons)
    modifier = item.modifiers.new("decimate", "DECIMATE")
    modifier.decimate_type = "COLLAPSE"
    modifier.ratio = min(1.0, triangles / max(had, 1))
    modifier.use_collapse_triangulate = True
    if baking and keep_above is not None:
        group = item.vertex_groups.new(name="decimated")
        vertices = item.data.vertices
        group.add([vertex.index for vertex in vertices if vertex.co.z <= keep_above], 1.0, "REPLACE")
        group.add([vertex.index for vertex in vertices if vertex.co.z > keep_above], PAINT_KEEP_TOP, "REPLACE")
        modifier.vertex_group = "decimated"
    bpy.context.view_layer.objects.active = item
    bpy.ops.object.modifier_apply(modifier="decimate")
    has = sum(len(polygon.vertices) - 2 for polygon in item.data.polygons)
    print(f"{item.name}: {had} triangles to {has}")

heap = None
if baking and stones_tall is not None:
    import mathutils

    corners = [full.matrix_world @ mathutils.Vector(corner) for corner in full.bound_box]
    bottom = min(corner.z for corner in corners)
    metre = (max(corner.z for corner in corners) - bottom) / stones_tall
    # the foot's radius: the farthest point of the mesh from its upright axis within a metre of its bottom
    centre = sum(corners, mathutils.Vector()) / 8
    foot = max(
        (vertex.co.xy - centre.xy).length
        for vertex in full.data.vertices
        if vertex.co.z < bottom + metre
    )
    heap = stone_heap(foot, bottom, metre)

for material in bpy.data.materials:
    if material.name == "stones":
        continue
    if not material.use_nodes:
        continue
    tree = material.node_tree
    shader = next((node for node in tree.nodes if node.type == "BSDF_PRINCIPLED"), None)
    if shader is None:
        continue
    for name in ("Metallic", "Roughness", "Normal"):
        for link in list(shader.inputs[name].links):
            tree.links.remove(link)
    for node in list(tree.nodes):
        if node.type in ("NORMAL_MAP", "SEPARATE_COLOR", "SEPRGB"):
            tree.nodes.remove(node)
    shader.inputs["Metallic"].default_value = 0.0
    shader.inputs["Roughness"].default_value = 1.0
    colour_links = shader.inputs["Base Color"].links
    colour_node = colour_links[0].from_node if colour_links else None
    for node in list(tree.nodes):
        if node.type == "TEX_IMAGE" and (colour_node is None or node.name != colour_node.name):
            tree.nodes.remove(node)
    if colour_node is not None and not baking:
        # scaled, written as a PNG beside the output and loaded again: the exporter's AUTO keeps the
        # format of the file an image came from
        kept = colour_node.image
        kept.scale(pixels, pixels)
        written = os.path.splitext(target)[0] + "-colour.png"
        kept.filepath_raw = written
        kept.file_format = "PNG"
        kept.save()
        colour_node.image = bpy.data.images.load(written)
        written_pictures.append(written)

if heap is not None:
    # the light mesh takes a copy of the stones, the full one's are what the bake reads their colour from
    joined = heap.copy()
    joined.data = heap.data.copy()
    bpy.context.scene.collection.objects.link(joined)
    bpy.ops.object.select_all(action="DESELECT")
    joined.select_set(True)
    light.select_set(True)
    bpy.context.view_layer.objects.active = light
    bpy.ops.object.join()

def filled(picture, pixels):
    """The picture's pixels with every one the bake left empty (black) given the mean colour of the baked
    ones beside it, ring by ring out from them, `FILL_RINGS` rings: the misses inside a piece and a margin
    round each piece, so the empty black does not run into a piece as the picture is made smaller."""
    import numpy

    colour = numpy.empty(pixels * pixels * 4, dtype=numpy.float32)
    picture.pixels.foreach_get(colour)
    colour = colour.reshape(pixels, pixels, 4)
    # Cycles writes a point it found nothing for as black, not as empty, so black is empty too
    known = (colour[:, :, 3] > 0.0) & (colour[:, :, :3].sum(axis=2) > 0.0)
    for _ in range(FILL_RINGS):
        total = numpy.zeros((pixels, pixels, 3), dtype=numpy.float32)
        count = numpy.zeros((pixels, pixels), dtype=numpy.float32)
        for down, across in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            shifted_known = numpy.roll(known, (down, across), axis=(0, 1))
            total += numpy.roll(colour[:, :, :3], (down, across), axis=(0, 1)) * shifted_known[:, :, None]
            count += shifted_known
        grow = ~known & (count > 0)
        colour[grow, :3] = total[grow] / count[grow][:, None]
        colour[grow, 3] = 1.0
        known = known | grow
    colour[:, :, 3] = 1.0
    return colour.reshape(-1)


def unwrap():
    """New texture coordinates for the selected faces, packed into the whole picture. A decimated mesh has
    thousands of small pieces: unwrapped as they come (smart project at 66 degrees, a margin of 0.003), the
    lighthouse's tower covered 19 % of its picture and the rest was margins round single triangles; joined
    at up to 80 degrees and packed tight it covers 57 %."""
    import math

    bpy.ops.uv.smart_project(angle_limit=math.radians(80), island_margin=UV_MARGIN)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(margin=UV_MARGIN, rotate=True, shape_method="CONCAVE")


if baking:
    bpy.context.view_layer.objects.active = light
    for layer in list(light.data.uv_layers):
        light.data.uv_layers.remove(layer)
    light.data.uv_layers.new(name="baked")
    bpy.ops.object.select_all(action="DESELECT")
    light.select_set(True)
    stones_slot = light.data.materials.find("stones")
    stone_faces = {face.index for face in light.data.polygons if face.material_index == stones_slot}
    if not stone_faces:
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        unwrap()
        bpy.ops.object.mode_set(mode="OBJECT")
    else:
        # the stones are plain grey, so they get a narrow strip of the picture (`STONES_STRIP`) and the
        # model the rest: packed together, 400 stones took a third of it and the tower came out blurred
        for faces, (start, width) in (
            (lambda face: face.index not in stone_faces, (0.0, 1.0 - STONES_STRIP)),
            (lambda face: face.index in stone_faces, (1.0 - STONES_STRIP, STONES_STRIP)),
        ):
            for face in light.data.polygons:
                face.select = faces(face)
            bpy.ops.object.mode_set(mode="EDIT")
            unwrap()
            bpy.ops.object.mode_set(mode="OBJECT")
            layer = light.data.uv_layers.active.data
            for face in light.data.polygons:
                if faces(face):
                    for loop in face.loop_indices:
                        layer[loop].uv.x = start + layer[loop].uv.x * width
    picture = bpy.data.images.new("baked", pixels, pixels, alpha=True)
    material = bpy.data.materials.new("baked")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 1.0
    texture = material.node_tree.nodes.new("ShaderNodeTexImage")
    texture.image = picture
    material.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    material.node_tree.nodes.active = texture
    light.data.materials.clear()
    light.data.materials.append(material)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 4
    if paint_shaft is not None:
        for loop in light.data.uv_layers.active.data:
            loop.uv.x *= 1.0 - BAND_STRIP
    size = max(full.dimensions)
    full.select_set(True)
    if heap is not None:
        heap.select_set(True)
    light.select_set(True)
    bpy.context.view_layer.objects.active = light
    # baked with a short reach, which takes each point's colour from the full model's surface right there
    # and not from a thin part beside it (at 1 % and 3 % the Eierland lighthouse's glass had the frame's
    # white over it). Where the light mesh strayed further from the full one than that, the bake finds
    # nothing: those points, and the space between the pieces, are filled from their neighbours in the
    # picture (`filled`).
    def bake(reach):
        picture.pixels.foreach_set([0.0] * (pixels * pixels * 4))
        bpy.ops.object.bake(
            type="DIFFUSE",
            pass_filter={"COLOR"},
            use_selected_to_active=True,
            cage_extrusion=size * 0.002,
            max_ray_distance=size * reach,
            margin=0,
        )

    bake(0.006)
    if paint_shaft is not None or given_light is not None:
        # a painted model has no flecks to pick up, so what the short reach missed (whole triangles of the
        # light mesh's gallery came out black) is baked again with a long one; so is a light model given, which
        # may lie further from the full one's surface than the short reach (the round bale, a clean cylinder
        # among the scan's loose straws, came out mostly black)
        import numpy

        near = numpy.empty(pixels * pixels * 4, numpy.float32)
        picture.pixels.foreach_get(near)
        # each longer reach fills only what the shorter ones missed (the bale's cylinder needed 0.2 of its size)
        for reach in (0.05, 0.2):
            bake(reach)
            far = numpy.empty(pixels * pixels * 4, numpy.float32)
            picture.pixels.foreach_get(far)
            missed = numpy.repeat(near.reshape(-1, 4)[:, :3].sum(axis=1) == 0.0, 4)
            near = numpy.where(missed, far, near)
        picture.pixels.foreach_set(near)
    baked = filled(picture, pixels)
    if paint_shaft is not None:
        banded(light, stone_faces, baked, pixels, full, *paint_shaft)
    picture.pixels.foreach_set(baked)
    written = os.path.splitext(target)[0] + "-colour.png"
    picture.filepath_raw = written
    picture.file_format = "PNG"
    picture.save()
    texture.image = bpy.data.images.load(written)
    written_pictures.append(written)
    # the light mesh's normals are smoothed over their neighbours: the full mesh's own are bumpy at a
    # fine scale its density hides, and the light mesh, whether it takes over those or works out its
    # own from its lumpy walls, showed them as streaks of light and shade down the lighthouse's tower.
    # A light model given (`onto`) is clean and keeps its own
    if given_light is None:
        bpy.ops.object.select_all(action="DESELECT")
        light.select_set(True)
        bpy.context.view_layer.objects.active = light
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.merge_normals()
        for _ in range(NORMAL_SMOOTHING):
            bpy.ops.mesh.smooth_normals(factor=1.0)
        bpy.ops.object.mode_set(mode="OBJECT")
    bpy.data.objects.remove(full)
    if heap is not None:
        bpy.data.objects.remove(heap)

for material in list(bpy.data.materials):
    if material.users == 0:
        bpy.data.materials.remove(material)
for image in list(bpy.data.images):
    if image.users == 0:
        bpy.data.images.remove(image)

bpy.ops.export_scene.gltf(
    filepath=target,
    export_format="GLB",
    export_image_format="AUTO",
    export_normals=True,
    export_texcoords=True,
    export_materials="EXPORT",
)

for written in written_pictures:
    os.remove(written)
