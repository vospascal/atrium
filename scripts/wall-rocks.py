# The rocks lying under a cliff behind a sand beach, made for the map app:
#
#   /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python scripts/wall-rocks.py -- \
#       art/map/models
#
# writes `slate-boulders.glb` (`crates/map-app/src/landmarks/slate_boulders.rs`), a heap of angular blocks of slate of
# 1 to 3 m with their edges worn round, and `chalk-singles.glb` (`landmarks/chalk_singles.rs`), a few lone blocks of
# chalk. Both lie as the chalk's fall does (`scripts/chalk-blocks.py`): the cliff on the model's -x side, x out from
# it, y along it, the ground at z = 0 and each block well sunk into it, as into sand. No weed: they lie over high
# water. Sizes and colours by eye from the photographs of Whiterocks and Ballybunion.

import math
import random
import sys

import bmesh
import bpy
from mathutils import Euler

out = sys.argv[sys.argv.index("--") + 1]

COLUMNS = 6  # a block's tone, a column of the picture each
LICHEN = (0x99, 0x75, 0x2B)  # `SLATE_LICHEN` in `water.wgsl`


def block(chance, body, size):
    """A block as long as `size`: a box with its corners moved out of square, its edges and corners worn round."""
    half = (size / 2.0, size * chance.uniform(0.6, 0.9) / 2.0, size * chance.uniform(0.4, 0.65) / 2.0)
    made = []
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                at = [s * h * (1.0 + chance.uniform(-0.25, 0.2)) for s, h in zip((sx, sy, sz), half)]
                made.append(body.verts.new(at))
    hull = bmesh.ops.convex_hull(body, input=made, use_existing_faces=False)
    inside = list(set(hull["geom_interior"] + hull["geom_unused"]))
    bmesh.ops.delete(body, geom=inside, context="VERTS")
    kept = [vertex for vertex in made if vertex.is_valid]
    edges = list({edge for vertex in kept for edge in vertex.link_edges})
    worn = bmesh.ops.bevel(
        body, geom=kept + edges, offset=0.16 * min(half) * 2.0, segments=2, profile=0.6, affect="EDGES"
    )
    faces = set(worn["faces"])
    verts = {vertex for face in faces for vertex in face.verts}
    verts |= {vertex for vertex in kept if vertex.is_valid}
    # every point of the block: what is joined to the bevel's
    stack = list(verts)
    while stack:
        vertex = stack.pop()
        for edge in vertex.link_edges:
            other = edge.other_vert(vertex)
            if other not in verts:
                verts.add(other)
                stack.append(other)
    return list(verts), half


def make(name, seed, places, top, side, stained=False):
    """The model `name`: a block at each of `places` (x, y, size, sunk share of its height); `stained`, its tops have
    the wall's ochre lichen in patches and a crack or two."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    chance = random.Random(seed)
    body = bmesh.new()
    uv_layer = body.loops.layers.uv.new("UVMap")
    for x, y, size, sunk in places:
        verts, _ = block(chance, body, size)
        lean = math.radians(chance.choice([10, 18, 26, 34]))
        tilt = Euler((chance.uniform(-lean, lean), chance.uniform(-lean, lean), chance.uniform(0.0, math.tau)), "XYZ")
        matrix = tilt.to_matrix()
        for vertex in verts:
            vertex.co = matrix @ vertex.co
        bottom = min(vertex.co.z for vertex in verts)
        height = max(vertex.co.z for vertex in verts) - bottom
        for vertex in verts:
            vertex.co = (vertex.co.x + x, vertex.co.y + y, vertex.co.z - bottom - sunk * height)
        column = chance.randrange(COLUMNS)
        for face in {face for vertex in verts for face in vertex.link_faces}:
            face.normal_update()
            for loop in face.loops:
                if stained and face.normal.z > 0.6:
                    # a top is seen from above, and lies so on its column of the picture's upper half
                    across = max(-0.45, min(0.45, (loop.vert.co.x - x) / size))
                    along = max(-0.45, min(0.45, (loop.vert.co.y - y) / size))
                    loop[uv_layer].uv = ((column + 0.5 + across) / COLUMNS, 0.75 + 0.5 * along)
                else:
                    loop[uv_layer].uv = ((column + 0.5) / COLUMNS, 0.75 if face.normal.z > 0.6 else 0.25)
    bmesh.ops.recalc_face_normals(body, faces=body.faces[:])
    mesh = bpy.data.meshes.new(name)
    body.to_mesh(mesh)
    body.free()
    for polygon in mesh.polygons:
        polygon.use_smooth = False

    width, height = (32 * COLUMNS, 64) if stained else (16 * COLUMNS, 32)
    image = bpy.data.images.new(name, width=width, height=height, alpha=False)
    pixels = []
    patches, cracks = [], []
    if stained:
        patches = [
            (chance.uniform(0, width), chance.uniform(height / 2, height), chance.uniform(2.0, 5.5))
            for _ in range(5 * COLUMNS)
        ]
        cracks = [(chance.uniform(0.0, math.tau), chance.uniform(-7.0, 7.0)) for _ in range(COLUMNS)]
    for row in range(height):
        for column in range(width):
            cell = (column * COLUMNS) // width
            tone = 0.92 + 0.16 * cell / (COLUMNS - 1)
            upper = row >= height // 2
            colour = top if upper else side
            if stained and upper:
                ragged = chance.uniform(0.6, 1.4)
                if any(math.hypot(column - at, row - up) < reach * ragged for at, up, reach in patches):
                    colour = tuple(0.45 * plain + 0.55 * ochre for plain, ochre in zip(colour, LICHEN))
                way, off = cracks[cell]
                from_middle = (column - (cell + 0.5) * width / COLUMNS, row - 0.75 * height)
                along = from_middle[1] * math.cos(way) - from_middle[0] * math.sin(way)
                wavers = 1.6 * math.sin(along * 0.45 + way) + chance.uniform(-0.4, 0.4)
                # from one edge to about the middle, not across
                if along > -1.0 and abs(from_middle[0] * math.cos(way) + from_middle[1] * math.sin(way) - off - wavers) < 0.5:
                    colour = tuple(0.68 * channel for channel in colour)
            speckle = tone * (1.0 + chance.uniform(-0.05, 0.05))
            pixels.extend([min(1.0, channel / 255.0 * speckle) for channel in colour] + [1.0])
    image.pixels = pixels
    image.pack()
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    texture = material.node_tree.nodes.new("ShaderNodeTexImage")
    texture.image = image
    material.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    mesh.materials.append(material)
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.objects.active = thing
    thing.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=f"{out}/{name}.glb",
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
        export_image_format="AUTO",
    )
    axes = [[vertex.co[axis] for vertex in mesh.vertices] for axis in range(3)]
    spans = ", ".join(f"{min(values):.2f} to {max(values):.2f}" for values in axes)
    print(f"{name}: {len(places)} blocks, {len(mesh.polygons)} faces, {spans}")


# a heap against the wall: the big ones touching, a smaller one or two fallen out from them
make(
    "slate-boulders",
    7,
    [
        (3.6, -0.6, 3.2, 0.2),
        (3.3, 2.1, 2.5, 0.2),
        (5.6, 0.8, 2.1, 0.25),
        (3.2, -3.2, 2.0, 0.2),
        (5.3, -2.0, 1.4, 0.2),
        (7.0, 2.8, 1.2, 0.2),
    ],
    # the wall's `slate_face` (`water.look`) on top, its `slate_lower` in the shade of its sides
    (0x92, 0x88, 0x76),
    (0x6E, 0x66, 0x58),
    stained=True,
)
# lone blocks, far apart, one with a chip beside it
make(
    "chalk-singles",
    11,
    [
        (1.6, -4.5, 1.9, 0.35),
        (3.8, 1.2, 1.2, 0.3),
        (4.6, 1.9, 0.6, 0.2),
        (2.2, 5.6, 0.9, 0.3),
    ],
    (0xE2, 0xDE, 0xD0),
    (0xCF, 0xCA, 0xBA),
)
