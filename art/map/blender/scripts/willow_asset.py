"""prop_willow_weeping: a weeping willow that reads from the side, as in the tile sketches.

A leaning trunk forks into a few limbs; from each limb end hangs a mop of strands that arch out
and fall nearly to the ground, with gaps between the mops so the trunk shows. Strands are thin
ribbons in mat_willow_strand, which reads blade_t (0 at the top of a strand, 1 at its tip),
crown_normal (outward from the mop, for shading) and clump_rand (per strand tone).

Origin at the foot of the trunk, height about 8 m. Run in Blender: exec(open(path).read()).
"""
import bpy, bmesh, math, random
from mathutils import Vector

NAME = "prop_willow_weeping"
SEED = 11
STRANDS_PER_MOP = 260
STRAND_POINTS = 7
STRAND_WIDTH = 0.11

random.seed(SEED)
# trunk: foot, fork, then limbs to the mop centres (x, y, z), leaning a little to +x
FORK = Vector((0.35, 0.0, 2.6))
MOPS = [
    (Vector((1.9, 0.4, 6.4)), 2.1),
    (Vector((-0.9, 0.9, 6.9)), 2.0),
    (Vector((0.6, -1.3, 7.3)), 1.9),
    (Vector((-1.6, -0.6, 5.6)), 1.6),
    (Vector((2.6, -1.0, 5.2)), 1.5),
]


def tube(bm, start, end, radius_start, radius_end, sides=8):
    axis = (end - start).normalized()
    side = axis.orthogonal().normalized()
    up = axis.cross(side)
    rings = []
    for centre, radius in ((start, radius_start), (end, radius_end)):
        ring = []
        for k in range(sides):
            angle = 2 * math.pi * k / sides
            ring.append(bm.verts.new(centre + (side * math.cos(angle) + up * math.sin(angle)) * radius))
        rings.append(ring)
    for k in range(sides):
        bm.faces.new((rings[0][k], rings[0][(k + 1) % sides], rings[1][(k + 1) % sides], rings[1][k]))


old = bpy.data.objects.get(NAME)
if old:
    bpy.data.objects.remove(old, do_unlink=True)
mesh = bpy.data.meshes.get(NAME) or bpy.data.meshes.new(NAME)
mesh.clear_geometry()
mesh.materials.clear()
mesh.materials.append(bpy.data.materials["mat_bark"])
# mat_willow_strand reads crown_normal and clump_rand from the instancer (the willow generator
# instances its strands); this willow is a plain mesh, so it gets a copy that reads them from
# the geometry. Same colours and light, so both willows match.
strand = bpy.data.materials.get("mat_willow_strand_mesh")
if strand is None:
    strand = bpy.data.materials["mat_willow_strand"].copy()
    strand.name = "mat_willow_strand_mesh"
for node in strand.node_tree.nodes:
    if node.bl_idname == "ShaderNodeAttribute":
        node.attribute_type = 'GEOMETRY'
mesh.materials.append(strand)

bm = bmesh.new()
blade_t = bm.verts.layers.float.new("blade_t")
clump_rand = bm.verts.layers.float.new("clump_rand")
crown_x = bm.verts.layers.float.new("crown_x")
crown_y = bm.verts.layers.float.new("crown_y")
crown_z = bm.verts.layers.float.new("crown_z")

# trunk and limbs (material 0)
tube(bm, Vector((0, 0, -0.2)), Vector((0.15, 0, 1.4)), 0.42, 0.36)
tube(bm, Vector((0.15, 0, 1.4)), FORK, 0.36, 0.3)
for centre, _ in MOPS:
    middle = FORK.lerp(centre, 0.55) + Vector((0, 0, 0.4))
    tube(bm, FORK, middle, 0.2, 0.13)
    tube(bm, middle, centre, 0.13, 0.06)
trunk_faces = list(bm.faces)
for face in trunk_faces:
    face.material_index = 0

# strands (material 1)
for centre, radius in MOPS:
    for _ in range(int(STRANDS_PER_MOP * radius / 2.0)):
        # a start point on the upper part of the mop's dome
        azimuth = random.uniform(0, 2 * math.pi)
        polar = random.uniform(0.05, 1.15)
        outward = Vector((math.sin(polar) * math.cos(azimuth), math.sin(polar) * math.sin(azimuth), math.cos(polar)))
        start = centre + outward * radius * random.uniform(0.55, 1.0)
        flat = Vector((outward.x, outward.y, 0))
        flat = flat.normalized() if flat.length > 1e-3 else Vector((1, 0, 0))
        drop = random.uniform(3.2, 4.6) * (0.75 + 0.25 * radius / 2.0)
        spread = random.uniform(0.5, 1.2)
        tone = random.random()
        points = []
        for k in range(STRAND_POINTS):
            t = k / (STRAND_POINTS - 1)
            # arch out over the first third, then hang
            points.append(start + flat * spread * math.sin(min(t * 2.2, 1.0) * math.pi / 2)
                          + Vector((0, 0, 0.35 * math.sin(min(t * 3.0, 1.0) * math.pi) - drop * t * t)))
        side = Vector((-flat.y, flat.x, 0)) * STRAND_WIDTH * 0.5
        # shading normal: outward from the mop, tipped up so the crown reads light from above
        # (mat_willow_strand lights it from (0.35, -0.45, 0.82)); a pure side normal goes dark
        normal = ((start - centre).normalized() + Vector((0.1, -0.15, 1.1))).normalized()
        row = []
        for k, point in enumerate(points):
            taper = 1.0 - 0.6 * (k / (STRAND_POINTS - 1))
            pair = (bm.verts.new(point - side * taper), bm.verts.new(point + side * taper))
            for vert in pair:
                vert[blade_t] = k / (STRAND_POINTS - 1)
                vert[clump_rand] = tone
                vert[crown_x], vert[crown_y], vert[crown_z] = normal
            row.append(pair)
        for a, b in zip(row[:-1], row[1:]):
            face = bm.faces.new((a[0], a[1], b[1], b[0]))
            face.material_index = 1
            face.smooth = True

bm.to_mesh(mesh)
bm.free()

# crown_normal as one vector attribute (bmesh has no float-vector vertex layers)
count = len(mesh.vertices)
values = []
for k in range(count):
    values += [mesh.attributes["crown_x"].data[k].value, mesh.attributes["crown_y"].data[k].value,
               mesh.attributes["crown_z"].data[k].value]
for name in ("crown_x", "crown_y", "crown_z"):
    mesh.attributes.remove(mesh.attributes[name])
crown = mesh.attributes.new("crown_normal", 'FLOAT_VECTOR', 'POINT')
crown.data.foreach_set("vector", values)

willow = bpy.data.objects.new(NAME, mesh)
bpy.data.collections["32_PROPS"].objects.link(willow)
willow.location = (24.0, -50.0, 0.0)   # beside the other props
