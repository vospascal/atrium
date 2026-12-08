"""Shared pieces for sketch-matched tiles (tile_*.py). Exec this first, in the same namespace:

    exec(open(SCRIPTS + "tile_common.py").read())

A tile is a height function and masks of (x, y) in metres from the tile centre, computed with
numpy on a plain grid. The pure helpers here (smoothstep, catmull_rom, segment_distance,
inside_polygon, waves, hex_cluster) have no Blender in them, so the same numbers can build the
tile in the engine. The rest writes the grid to Blender and places assets on it.
"""
import bpy, bmesh, math
import numpy as np
from mathutils import Vector, Matrix

SCRIPTS = "/Users/pascal.vos/Documents/atrium/art/map/blender/scripts/"
SCRATCH = "/private/tmp/claude-502/s/737060731709/scratchpad/"
SIDE_BOTTOM = -0.9    # soil sides go down to here


# ---------------------------------------------------------------- pure shape helpers
def smoothstep(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def catmull_rom(points, closed, samples=8):
    pts = [np.array(p, float) for p in points]
    count = len(pts)
    out = []
    segments = count if closed else count - 1
    for i in range(segments):
        p0 = pts[(i - 1) % count] if closed or i > 0 else pts[0]
        p1 = pts[i]
        p2 = pts[(i + 1) % count]
        p3 = pts[(i + 2) % count] if closed or i + 2 < count else pts[-1]
        for k in range(samples):
            t = k / samples
            out.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t
                              + (-p0 + 3 * p1 - 3 * p2 + p3) * t * t * t))
    if not closed:
        out.append(pts[-1])
    return np.array(out)


def segment_distance(px, py, line, nearest=False):
    """Distance from each point to a polyline and the arc length of the closest point
    (plus the closest point itself when nearest=True)."""
    best = np.full(px.shape, 1e9)
    arc = np.zeros(px.shape)
    near_x = np.zeros(px.shape)
    near_y = np.zeros(px.shape)
    run = 0.0
    for a, b in zip(line[:-1], line[1:]):
        ab = b - a
        length = float(np.hypot(*ab))
        t = np.clip(((px - a[0]) * ab[0] + (py - a[1]) * ab[1]) / max(length * length, 1e-9), 0, 1)
        cx, cy = a[0] + t * ab[0], a[1] + t * ab[1]
        d = np.hypot(px - cx, py - cy)
        closer = d < best
        best = np.where(closer, d, best)
        arc = np.where(closer, run + t * length, arc)
        near_x = np.where(closer, cx, near_x)
        near_y = np.where(closer, cy, near_y)
        run += length
    if nearest:
        return best, arc, run, near_x, near_y
    return best, arc, run


def inside_polygon(px, py, poly):
    inside = np.zeros(px.shape, bool)
    for a, b in zip(poly, np.roll(poly, -1, axis=0)):
        crosses = ((a[1] > py) != (b[1] > py))
        x_at = a[0] + (py - a[1]) * (b[0] - a[0]) / np.where(b[1] - a[1] == 0, 1e-9, b[1] - a[1])
        inside ^= crosses & (px < x_at)
    return inside


def waves(px, py, seed, scale):
    """Smooth deterministic noise: a few rotated sine waves (easy to repeat in the engine)."""
    rng = np.random.default_rng(abs(seed))
    total = np.zeros(px.shape)
    for k in range(6):
        angle = rng.uniform(0, math.pi)
        frequency = (k + 1) * 0.7 / scale
        phase = rng.uniform(0, 2 * math.pi)
        total += np.sin((px * math.cos(angle) + py * math.sin(angle)) * frequency + phase) / (k + 1)
    return total / 2.45


def hex_cluster(radius, rings=2):
    """Outline of a cluster of pointy-top hexes (19 for two rings), as in the hex sketches.
    Returns the closed outline as an (n, 2) array, counter-clockwise."""
    corners = [(radius * math.cos(math.radians(30 + 60 * k)), radius * math.sin(math.radians(30 + 60 * k)))
               for k in range(6)]
    edges = {}
    for q in range(-rings, rings + 1):
        for r in range(-rings, rings + 1):
            if max(abs(q), abs(r), abs(q + r)) > rings:
                continue
            cx = math.sqrt(3) * radius * (q + r / 2)
            cy = -1.5 * radius * r
            pts = [(round(cx + x, 4), round(cy + y, 4)) for x, y in corners]
            for k in range(6):
                a, b = pts[k], pts[(k + 1) % 6]
                key = (min(a, b), max(a, b))
                edges[key] = None if key in edges else (a, b)
    boundary = [edge for edge in edges.values() if edge is not None]
    following = {a: b for a, b in boundary}
    start = boundary[0][0]
    loop = [start]
    while True:
        nxt = following[loop[-1]]
        if nxt == start:
            break
        loop.append(nxt)
    return np.array(loop)


def srgb(hex_colour):
    channels = [int(hex_colour[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return np.array([c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels])


# ---------------------------------------------------------------- Blender side
def toon_copy(source, name, colours):
    """A copy of a toon prop material with its colour ramp set to new colours (dark to light)."""
    material = bpy.data.materials.get(name)
    if material is None:
        material = bpy.data.materials[source].copy()
        material.name = name
    ramp = [n for n in material.node_tree.nodes if n.bl_idname == "ShaderNodeValToRGB"][0].color_ramp
    for element, colour in zip(ramp.elements, colours):
        element.color = (*colour, 1)
    return material


def begin_tile(name):
    collection = bpy.data.collections.get(name)
    if collection is None:
        collection = bpy.data.collections.new(name)
        bpy.context.scene.collection.children.link(collection)
    for o in list(collection.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    return collection


class Tile:
    """A tile's ground on a grid: heights and masks from `fields(px, py)` (a dict with at least
    'height'), cut to `outline` (an (n, 2) polygon) or a square of half-width `half`."""

    def __init__(self, collection, prefix, origin, half, step, fields, outline=None, normals_gain=2.0):
        self.collection = collection
        self.prefix = prefix
        self.origin = origin
        self.half = half
        self.step = step
        self.fields = fields
        self.outline = outline
        self.ground, self.F, self.px, self.py = self._grid(prefix + "_ground", step, 1.0)
        self.normals, _, _, _ = self._grid(prefix + "_normals", 1.0, normals_gain)
        self.normals.hide_render = True
        self.normals.hide_viewport = True
        self._sides()

    def _grid(self, name, step, relief_gain):
        count = int(round(2 * self.half / step)) + 1
        axis = np.linspace(-self.half, self.half, count)
        gx, gy = np.meshgrid(axis, axis)
        px, py = gx.ravel(), gy.ravel()
        quads = []
        for j in range(count - 1):
            for i in range(count - 1):
                a = j * count + i
                quads.append((a, a + 1, a + count + 1, a + count))
        quads = np.array(quads)
        if self.outline is not None:
            # keep the quads whose centre is inside, then pull the cut edge onto the outline
            centre_x = px[quads].mean(axis=1)
            centre_y = py[quads].mean(axis=1)
            quads = quads[inside_polygon(centre_x, centre_y, self.outline)]
            used = np.unique(quads)
            remap = -np.ones(len(px), int)
            remap[used] = np.arange(len(used))
            px, py, quads = px[used], py[used], remap[quads]
            edge_count = {}
            for quad in quads:
                for k in range(4):
                    key = tuple(sorted((quad[k], quad[(k + 1) % 4])))
                    edge_count[key] = edge_count.get(key, 0) + 1
            rim = np.array(sorted({v for key, n in edge_count.items() if n == 1 for v in key}))
            closed = np.vstack([self.outline, self.outline[:1]])
            _, _, _, nx, ny = segment_distance(px[rim], py[rim], closed, nearest=True)
            px = px.copy(); py = py.copy()
            px[rim], py[rim] = nx, ny
        values = self.fields(px, py)
        me = bpy.data.meshes.get(name) or bpy.data.meshes.new(name)
        me.clear_geometry()
        me.vertices.add(len(px))
        me.vertices.foreach_set("co", np.column_stack([px, py, values["height"] * relief_gain]).ravel())
        me.loops.add(len(quads) * 4)
        me.polygons.add(len(quads))
        me.loops.foreach_set("vertex_index", quads.ravel())
        me.polygons.foreach_set("loop_start", np.arange(0, len(quads) * 4, 4))
        me.polygons.foreach_set("loop_total", np.full(len(quads), 4))
        me.update(calc_edges=True)
        me.polygons.foreach_set("use_smooth", np.ones(len(quads), bool))
        o = bpy.data.objects.new(name, me)
        self.collection.objects.link(o)
        o.location = self.origin
        return o, values, px, py

    def _sides(self):
        """Soil sides: every rim edge of the ground dropped to a flat underside."""
        bm = bmesh.new()
        bm.from_mesh(self.ground.data)
        verts, faces = [], []
        for edge in bm.edges:
            if not edge.is_boundary:
                continue
            a, b = edge.verts
            face = edge.link_faces[0]
            # wind the side so it faces outward (away from the ground face it borders)
            loop = [l for l in face.loops if l.edge == edge][0]
            if loop.vert != a:
                a, b = b, a
            base = len(verts)
            verts += [b.co.copy(), a.co.copy(), Vector((a.co.x, a.co.y, SIDE_BOTTOM)), Vector((b.co.x, b.co.y, SIDE_BOTTOM))]
            faces.append((base, base + 1, base + 2, base + 3))
        bm.free()
        name = self.prefix + "_sides"
        me = bpy.data.meshes.get(name) or bpy.data.meshes.new(name)
        me.clear_geometry()
        me.from_pydata(verts, [], faces)
        me.materials.clear()
        me.materials.append(bpy.data.materials["mat_hex_soil"])
        o = bpy.data.objects.new(name, me)
        self.collection.objects.link(o)
        o.location = self.origin

    def store(self, name, data, kind='FLOAT'):
        me = self.ground.data
        attribute = me.attributes.get(name)
        if attribute is not None:
            me.attributes.remove(attribute)
        attribute = me.attributes.new(name, kind, 'POINT')
        attribute.data.foreach_set("vector" if kind == 'FLOAT_VECTOR' else "value", np.asarray(data).ravel())

    def paint(self, shadow, base, light, ov_a=None, ov_b=None, ov_c=None, ov_d=None):
        """The ground shader's inputs (mat_hex_ground): palette per point and the overlays
        ov_a (bare, windrow, damp), ov_b (puddle, heather, sand), ov_c (mud, water, -),
        ov_d (path core, path edge, burnt)."""
        zeros = np.zeros((len(self.px), 3))
        self.store("pal_shadow", shadow, 'FLOAT_VECTOR')
        self.store("pal_base", base, 'FLOAT_VECTOR')
        self.store("pal_light", light, 'FLOAT_VECTOR')
        for name, value in (("ov_a", ov_a), ("ov_b", ov_b), ("ov_c", ov_c), ("ov_d", ov_d)):
            self.store(name, zeros if value is None else value, 'FLOAT_VECTOR')
        self.ground.data.materials.clear()
        self.ground.data.materials.append(bpy.data.materials["mat_hex_ground"])
        self.ground["no_cloud"] = 1.0

    def layer(self, name, seed, density, spacing, height, size_jitter, yaw_jitter, tufts, mask,
              mask_from=0.2, mask_to=0.8, tint=None):
        """One plant layer from the hex test's cover generator, on a mask stored with store()."""
        modifier = self.ground.modifiers.new(name, 'NODES')
        modifier.node_group = bpy.data.node_groups["gen_cover_layer"]
        inputs = modifier.properties.inputs
        inputs.Socket_1.value = seed
        inputs.Socket_2.value = density
        inputs.Socket_3.value = spacing
        inputs.Socket_4.value = height
        inputs.Socket_5.value = size_jitter
        inputs.Socket_6.value = yaw_jitter
        inputs.Socket_7.value = bpy.data.collections[tufts]
        inputs.Socket_8.value = self.normals
        inputs.Socket_9.value = True
        inputs.Socket_10.value = mask
        inputs.Socket_11.value = mask_from
        inputs.Socket_12.value = mask_to
        inputs.Socket_13.value = 0.0
        if tint is not None:
            inputs.Socket_14.value = tint
        return modifier

    def height_at(self, x, y):
        return float(self.fields(np.array([x]), np.array([y]))["height"][0])

    def place(self, asset, name, x, y, rotation=0.0, scale=1.0, lift=0.0):
        """A linked copy of an asset (shares its mesh and modifiers' data) standing on the ground."""
        source = bpy.data.objects[asset]
        o = source.copy() if source.modifiers else bpy.data.objects.new(name, source.data)
        o.name = name
        self.collection.objects.link(o)
        o.matrix_world = Matrix.Translation(self.origin + Vector((x, y, self.height_at(x, y) + lift))) \
            @ Matrix.Rotation(rotation, 4, 'Z') @ Matrix.Scale(scale, 4)
        return o

    def curve(self, name, lines, generator_source):
        """A curve on the ground with a copy of a prop's generator modifier (fences, walls)."""
        data = bpy.data.curves.new(name, 'CURVE')
        data.dimensions = '3D'
        for line in lines:
            spline = data.splines.new('BEZIER')
            spline.bezier_points.add(len(line) - 1)
            for point, (x, y) in zip(spline.bezier_points, line):
                point.co = (x, y, self.height_at(x, y))
                point.handle_left_type = point.handle_right_type = 'AUTO'
        o = bpy.data.objects.new(name, data)
        self.collection.objects.link(o)
        o.location = self.origin
        source = bpy.data.objects[generator_source].modifiers["fence"]
        modifier = o.modifiers.new("fence", 'NODES')
        modifier.node_group = source.node_group
        for key in dir(source.properties.inputs):
            if key.startswith("Socket_") and key != "Socket_0":
                try:
                    getattr(modifier.properties.inputs, key).value = getattr(source.properties.inputs, key).value
                except Exception:
                    pass
        return o

    def camera(self, name, elevation_degrees, ortho_scale, target=(0.0, 0.0)):
        """Orthographic, looking north, as the sketches are drawn."""
        data = bpy.data.cameras.get(name) or bpy.data.cameras.new(name)
        data.type = 'ORTHO'
        data.ortho_scale = ortho_scale
        data.clip_end = 1000
        o = bpy.data.objects.new(name, data)
        self.collection.objects.link(o)
        elevation = math.radians(elevation_degrees)
        aim = self.origin + Vector((target[0], target[1], 0.0))
        o.location = aim + Vector((0.0, -math.cos(elevation), math.sin(elevation))) * 200
        o.rotation_euler = (math.pi / 2 - elevation, 0.0, 0.0)
        return o


def cloud_switch():
    """The map's cloud tint (large pale patches) can be switched off per object with the custom
    property no_cloud = 1: read as an object attribute by the ground and as an instancer
    attribute by the grass. The hex map has no such property, so it keeps its clouds."""
    for tree, attribute_type in ((bpy.data.materials["mat_hex_ground"].node_tree, 'OBJECT'),
                                 (bpy.data.node_groups["blade_paint"], 'INSTANCER')):
        mix = tree.nodes["Mix"]
        for node in [x for x in tree.nodes if x.label.startswith("no_cloud")]:
            tree.nodes.remove(node)
        source = tree.nodes["Map Range"].outputs["Result"]   # the cloud noise, mapped
        attribute = tree.nodes.new("ShaderNodeAttribute"); attribute.label = "no_cloud_attr"
        attribute.attribute_type = attribute_type; attribute.attribute_name = "no_cloud"
        keep = tree.nodes.new("ShaderNodeMath"); keep.operation = 'SUBTRACT'; keep.label = "no_cloud_keep"
        keep.inputs[0].default_value = 1.0
        tree.links.new(attribute.outputs["Fac"], keep.inputs[1])
        scale = tree.nodes.new("ShaderNodeMath"); scale.operation = 'MULTIPLY'; scale.label = "no_cloud_scale"
        tree.links.new(source, scale.inputs[0]); tree.links.new(keep.outputs["Value"], scale.inputs[1])
        tree.links.new(scale.outputs["Value"], mix.inputs["Factor"])


class only_collections:
    """While rendering, exclude every top-level collection except `keep` and the ones holding
    lights, so the grass and tuft layers on every other tile and test scene are not rebuilt.
    Objects the kept ones depend on (tuft sources, prop sources) are still evaluated, as the
    already excluded 39_TUFT_SOURCES shows. The previous exclusions are restored afterwards."""

    def __init__(self, *keep):
        self.keep = set(keep)

    def __enter__(self):
        self.excluded = []
        for layer_collection in bpy.context.view_layer.layer_collection.children:
            collection = layer_collection.collection
            lit = any(o.type == 'LIGHT' for o in collection.all_objects)
            if collection.name in self.keep or lit or layer_collection.exclude:
                continue
            layer_collection.exclude = True
            self.excluded.append(layer_collection)
        return self

    def __exit__(self, *error):
        for layer_collection in self.excluded:
            layer_collection.exclude = False


def top_collection(obj):
    """The top-level scene collection an object sits in."""
    for collection in bpy.context.scene.collection.children:
        if obj.name in collection.all_objects:
            return collection.name
    return None


def render_compare(camera, sketch, name, size=1360):
    """Render the tile's camera and write it beside the sketch: SCRATCH/<name>.png and
    SCRATCH/<name>-compare.png."""
    scene = bpy.context.scene
    previous = scene.camera
    width, height = scene.render.resolution_x, scene.render.resolution_y
    scene.camera = camera
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.filepath = SCRATCH + name + ".png"
    with only_collections(top_collection(camera)):
        bpy.ops.render.render(write_still=True)
    scene.render.resolution_x, scene.render.resolution_y = width, height
    scene.camera = previous

    def load(path):
        image = bpy.data.images.load(path, check_existing=False)
        w, h = image.size
        pixels = np.array(image.pixels[:]).reshape(h, w, 4)
        bpy.data.images.remove(image)
        return pixels

    left, right = load(sketch), load(SCRATCH + name + ".png")
    if left.shape[0] != right.shape[0]:
        rows = np.linspace(0, left.shape[0] - 1, right.shape[0]).astype(int)
        cols = np.linspace(0, left.shape[1] - 1, int(left.shape[1] * right.shape[0] / left.shape[0])).astype(int)
        left = left[rows][:, cols]
    sheet = np.concatenate([left, np.ones((left.shape[0], 20, 4)), right], axis=1)
    out = bpy.data.images.new("compare", sheet.shape[1], sheet.shape[0], alpha=True)
    out.pixels[:] = sheet.ravel()
    out.filepath_raw = SCRATCH + name + "-compare.png"
    out.file_format = 'PNG'
    out.save()
    bpy.data.images.remove(out)
