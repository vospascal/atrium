"""Trees and shrubs drawn as in the camp sketch (campsite-sheep-tile.png), in 32_PROPS:

- prop_tree_rosette   a leaning bare trunk that forks into branches under a wide, flattish
                      crown of star-shaped leaf clusters; about 6 m tall, 6.5 m across
- prop_bush_elder     a round shrub of the same leaf clusters, 1.5 m tall, with flat cream
                      flower heads on top

Each leaf cluster is a rosette of five to seven flat leaves around a centre, facing up and out
of the crown, so the crown reads as many small stars rather than one blob. Leaves in the crown's
lower half use the darker leaf material. Origins on the ground; run in Blender:
exec(open(path).read()).
"""
import bpy, bmesh, math, random
from mathutils import Vector, Matrix

props = bpy.data.collections["32_PROPS"]


def toon_copy(source, name, colours):
    material = bpy.data.materials.get(name)
    if material is None:
        material = bpy.data.materials[source].copy()
        material.name = name
    ramp = [n for n in material.node_tree.nodes if n.bl_idname == "ShaderNodeValToRGB"][0].color_ramp
    for element, colour in zip(ramp.elements, colours):
        element.color = (*colour, 1)
    return material


bark = toon_copy("mat_wood_fence", "mat_tree_bark_warm", [(0.06, 0.035, 0.02), (0.15, 0.09, 0.05), (0.27, 0.17, 0.10)])
leaf_light = toon_copy("mat_wood_fence", "mat_leaf_light", [(0.10, 0.16, 0.03), (0.26, 0.38, 0.07), (0.46, 0.58, 0.16)])
leaf_dark = toon_copy("mat_wood_fence", "mat_leaf_dark", [(0.04, 0.08, 0.02), (0.12, 0.21, 0.05), (0.24, 0.34, 0.09)])
blossom = toon_copy("mat_wood_fence", "mat_elder_blossom", [(0.40, 0.36, 0.26), (0.72, 0.67, 0.52), (0.90, 0.87, 0.74)])


def asset(name, bm, materials, location):
    mesh = bpy.data.meshes.get(name) or bpy.data.meshes.new(name)
    mesh.materials.clear()   # before to_mesh: clearing slots afterwards resets every face to slot 0
    for material in materials:
        mesh.materials.append(material)
    bm.to_mesh(mesh)
    bm.free()
    o = bpy.data.objects.get(name)
    if o is None:
        o = bpy.data.objects.new(name, mesh)
        props.objects.link(o)
    o.data = mesh
    o.location = location
    return o


def limb(bm, points, radius_start, radius_end, material_index=0, sides=7):
    """A tapering tube through a list of points."""
    rings = []
    for k, point in enumerate(points):
        t = k / (len(points) - 1)
        radius = radius_start + (radius_end - radius_start) * t
        ahead = points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]
        axis = ahead.normalized()
        side = axis.orthogonal().normalized()
        up = axis.cross(side)
        rings.append([bm.verts.new(point + (side * math.cos(2 * math.pi * s / sides) + up * math.sin(2 * math.pi * s / sides)) * radius)
                      for s in range(sides)])
    for a, b in zip(rings[:-1], rings[1:]):
        for s in range(sides):
            f = bm.faces.new((a[s], a[(s + 1) % sides], b[(s + 1) % sides], b[s]))
            f.material_index = material_index
            f.smooth = True


def rosette(bm, centre, normal, size, material_index, rng):
    """Five to seven flat leaves around a centre, in the plane facing `normal`."""
    normal = normal.normalized()
    u = normal.orthogonal().normalized()
    v = normal.cross(u)
    count = rng.randint(5, 7)
    turn = rng.uniform(0, 2 * math.pi)
    for k in range(count):
        angle = turn + 2 * math.pi * k / count
        direction = u * math.cos(angle) + v * math.sin(angle)
        across = normal.cross(direction)
        length = size * rng.uniform(0.8, 1.1)
        tip = centre + direction * length + normal * length * 0.12
        outline = [centre + direction * 0.08 * length,
                   centre + direction * 0.45 * length + across * 0.24 * length,
                   centre + direction * 0.8 * length + across * 0.17 * length,
                   tip,
                   centre + direction * 0.8 * length - across * 0.17 * length,
                   centre + direction * 0.45 * length - across * 0.24 * length]
        f = bm.faces.new([bm.verts.new(p) for p in outline])
        f.material_index = material_index
        if f.normal.dot(normal) < 0:
            f.normal_flip()


def crown(bm, centre, radii, count, size, rng, flowers=0):
    """Rosettes over a squashed dome; the lower half darker."""
    for _ in range(count):
        azimuth = rng.uniform(0, 2 * math.pi)
        polar = math.acos(rng.uniform(-0.35, 1.0))
        direction = Vector((math.sin(polar) * math.cos(azimuth), math.sin(polar) * math.sin(azimuth), math.cos(polar)))
        depth = rng.uniform(0.55, 1.0)   # fill the crown, not just its shell
        point = centre + Vector((direction.x * radii.x, direction.y * radii.y, direction.z * radii.z)) * depth
        facing = (direction + Vector((0, 0, 0.9))).normalized()
        inner = depth < 0.75
        rosette(bm, point, facing, size * rng.uniform(0.8, 1.1), 2 if inner or direction.z < -0.05 else 1, rng)
    for _ in range(flowers):
        azimuth = rng.uniform(0, 2 * math.pi)
        polar = rng.uniform(0.1, 1.0)
        direction = Vector((math.sin(polar) * math.cos(azimuth), math.sin(polar) * math.sin(azimuth), math.cos(polar)))
        head = centre + Vector((direction.x * radii.x, direction.y * radii.y, direction.z * radii.z)) * 1.02
        for _ in range(9):   # a flat head of tiny cream florets
            offset = Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), 0)) * 0.11
            made = bmesh.ops.create_uvsphere(bm, u_segments=5, v_segments=3, radius=0.035,
                                             matrix=Matrix.Translation(head + offset))
            for f in {f for v in made["verts"] for f in v.link_faces}:
                f.material_index = 3


def build_tree():
    rng = random.Random(4)
    bm = bmesh.new()
    # trunk: leans and curves to the right, forks at 2.4 m
    trunk = [Vector((0, 0, -0.1)), Vector((0.12, 0, 0.8)), Vector((0.35, 0.05, 1.6)), Vector((0.62, 0.08, 2.4))]
    limb(bm, trunk, 0.24, 0.17)
    fork = trunk[-1]
    tips = [Vector((-1.6, 0.6, 4.4)), Vector((-0.4, -1.2, 4.7)), Vector((1.4, 0.9, 4.8)), Vector((2.4, -0.6, 4.3)),
            Vector((0.6, 1.6, 4.6))]
    for tip in tips:
        middle = fork.lerp(tip, 0.5) + Vector((0, 0, 0.35))
        limb(bm, [fork, middle, tip], 0.11, 0.04)
    crown(bm, Vector((0.5, 0.1, 4.9)), Vector((3.2, 2.9, 1.3)), 340, 0.42, rng)
    asset("prop_tree_rosette", bm, [bark, leaf_light, leaf_dark, blossom], (30, -58, 0))


def build_bush():
    rng = random.Random(9)
    bm = bmesh.new()
    for angle in (0.4, 2.3, 4.2):   # a few stems
        limb(bm, [Vector((0, 0, 0)), Vector((math.cos(angle) * 0.3, math.sin(angle) * 0.3, 0.6))], 0.04, 0.02)
    crown(bm, Vector((0, 0, 0.75)), Vector((1.0, 0.9, 0.7)), 110, 0.28, rng, flowers=12)
    asset("prop_bush_elder", bm, [bark, leaf_light, leaf_dark, blossom], (37, -58, 0))


build_tree()
build_bush()
