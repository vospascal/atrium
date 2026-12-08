"""Build the sheep-pasture camp assets in 32_PROPS, after docs/sketches/campsite-sheep*.png.
Same rules as camp_assets.py: plain meshes, metres, origin on the ground, local +X forward,
placed copies share the mesh. Material slots are set before bm.to_mesh.

- prop_pup_tent        a rust canvas ridge tent, 2 m long (local X), front at +X: closed flaps
                       behind the front pole, sod skirt, guy lines and pegs
- prop_sheep_grazing   a sheep with its head down, 1.3 m long, facing +X
- prop_sheep_standing  the same sheep looking up
- prop_bike_green      a Dutch step-through bike, 1.75 m long, wheels along X
- prop_bike_brown      the same bike in brown
- prop_bike_post       a thick wooden post to lean bikes on, 1.5 m
- prop_fire_pit        a ring of round pale stones round ash, with a small crossed fire
                       (prop_flames goes on top)
- prop_log_bench       a log to sit on, 1.4 m along X, pale end grain
- prop_log_stack       split logs in a small pyramid, end grain along X

Run camp_assets.py first (it makes toon_copy's source material and mat_tent_door).
"""
import bpy, bmesh, math, random
from mathutils import Vector, Matrix

props = bpy.data.collections["32_PROPS"]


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


# ramp colours are linear (the sketch's rust tent is about #b5552e)
canvas = toon_copy("mat_wood_fence", "mat_pup_canvas", [(0.09, 0.02, 0.008), (0.26, 0.055, 0.02), (0.42, 0.11, 0.04)])
canvas_shade = toon_copy("mat_wood_fence", "mat_pup_canvas_shade", [(0.08, 0.017, 0.007), (0.28, 0.055, 0.018), (0.44, 0.12, 0.04)])
rope = toon_copy("mat_wood_fence", "mat_rope", [(0.30, 0.25, 0.17), (0.50, 0.43, 0.30), (0.66, 0.58, 0.42)])
wool = toon_copy("mat_wood_fence", "mat_sheep_wool", [(0.36, 0.29, 0.19), (0.64, 0.55, 0.39), (0.84, 0.77, 0.60)])
face = toon_copy("mat_wood_fence", "mat_sheep_face", [(0.17, 0.10, 0.05), (0.38, 0.25, 0.14), (0.56, 0.40, 0.25)])
hoof = toon_copy("mat_wood_fence", "mat_sheep_legs", [(0.09, 0.06, 0.035), (0.20, 0.13, 0.08), (0.32, 0.23, 0.15)])
frame_green = toon_copy("mat_wood_fence", "mat_bike_green", [(0.05, 0.10, 0.08), (0.13, 0.25, 0.19), (0.26, 0.42, 0.33)])
frame_brown = toon_copy("mat_wood_fence", "mat_bike_brown", [(0.12, 0.07, 0.04), (0.28, 0.17, 0.10), (0.45, 0.30, 0.19)])
tyre = toon_copy("mat_wood_fence", "mat_bike_tyre", [(0.22, 0.18, 0.12), (0.45, 0.39, 0.28), (0.66, 0.60, 0.46)])   # cream tyre walls
reflector = toon_copy("mat_wood_fence", "mat_bike_reflector", [(0.25, 0.02, 0.01), (0.55, 0.05, 0.02), (0.80, 0.15, 0.06)])
post_wood = toon_copy("mat_wood_fence", "mat_post_weathered", [(0.12, 0.09, 0.06), (0.30, 0.24, 0.16), (0.48, 0.40, 0.29)])
saddle = toon_copy("mat_wood_fence", "mat_bike_saddle", [(0.16, 0.08, 0.04), (0.36, 0.20, 0.10), (0.55, 0.34, 0.18)])
bark = toon_copy("mat_wood_fence", "mat_log_bark", [(0.05, 0.03, 0.015), (0.13, 0.08, 0.04), (0.25, 0.16, 0.08)])
end_grain = toon_copy("mat_wood_fence", "mat_log_end", [(0.40, 0.28, 0.15), (0.66, 0.50, 0.30), (0.86, 0.72, 0.50)])
pit_stone = toon_copy("mat_wood_fence", "mat_pit_stone", [(0.34, 0.31, 0.27), (0.62, 0.58, 0.52), (0.85, 0.82, 0.76)])
ash = toon_copy("mat_wood_fence", "mat_pit_ash", [(0.10, 0.08, 0.06), (0.20, 0.16, 0.12), (0.32, 0.27, 0.21)])
wood = bpy.data.materials["mat_wood_fence"]
pole = toon_copy("mat_wood_fence", "mat_tent_pole", [(0.06, 0.04, 0.02), (0.14, 0.09, 0.05), (0.24, 0.16, 0.09)])
door = bpy.data.materials["mat_tent_door"]


def asset(name, bm, materials, location, smooth=False):
    mesh = bpy.data.meshes.get(name) or bpy.data.meshes.new(name)
    mesh.materials.clear()   # before to_mesh: clearing slots afterwards resets every face to slot 0
    for material in materials:
        mesh.materials.append(material)
    bm.to_mesh(mesh)
    bm.free()
    for polygon in mesh.polygons:
        polygon.use_smooth = smooth
    o = bpy.data.objects.get(name)
    if o is None:
        o = bpy.data.objects.new(name, mesh)
        props.objects.link(o)
    o.data = mesh
    o.location = location
    return o


def rod(bm, a, b, radius, material_index=0, segments=6):
    direction = b - a
    rotation = direction.to_track_quat('Z', 'Y').to_matrix().to_4x4()
    matrix = Matrix.Translation((a + b) / 2) @ rotation
    made = bmesh.ops.create_cone(bm, cap_ends=True, segments=segments, radius1=radius, radius2=radius,
                                 depth=direction.length, matrix=matrix)
    for f in {f for v in made["verts"] for f in v.link_faces}:
        f.material_index = material_index


def blob(bm, centre, radii, material_index=0, segments=10, rings=6, rotation=None):
    matrix = Matrix.Translation(centre) @ (rotation or Matrix.Identity(4)) @ Matrix.Diagonal((*radii, 1.0))
    made = bmesh.ops.create_uvsphere(bm, u_segments=segments, v_segments=rings, radius=1.0, matrix=matrix)
    for f in {f for v in made["verts"] for f in v.link_faces}:
        f.material_index = material_index
        f.smooth = True


def ring(bm, centre, axis_normal, radius, thickness, material_index=0, segments=20, sides=5):
    """A torus (a bike tyre) around `centre`, in the plane whose normal is `axis_normal`."""
    normal = axis_normal.normalized()
    u = normal.orthogonal().normalized()
    v = normal.cross(u)
    grid = []
    for i in range(segments):
        angle = 2 * math.pi * i / segments
        radial = u * math.cos(angle) + v * math.sin(angle)
        row = []
        for k in range(sides):
            phi = 2 * math.pi * k / sides
            row.append(bm.verts.new(centre + radial * (radius + thickness * math.cos(phi)) + normal * thickness * math.sin(phi)))
        grid.append(row)
    for i in range(segments):
        for k in range(sides):
            f = bm.faces.new((grid[i][k], grid[(i + 1) % segments][k], grid[(i + 1) % segments][(k + 1) % sides], grid[i][(k + 1) % sides]))
            f.material_index = material_index


# ---------------------------------------------------------------- pup tent
def build_tent():
    """A canvas ridge tent as in campsite-sheep-tile.png: tall and steep, the ridge sagging a
    little between two poles with wooden knobs, the front closed by two flaps meeting behind
    the front pole (a narrow dark gap at the foot), a darker sod skirt along the hems, and light
    guy lines from the pole tops and the hems to wooden pegs."""
    bm = bmesh.new()
    length, half_width, height = 1.0, 0.75, 1.3
    along_steps, down_steps = 10, 6

    def slope_point(side, u, v):
        """u: -1 (back) .. 1 (front) along the ridge; v: 0 (ridge) .. 1 (hem); side: +1 left, -1 right."""
        ridge = height - 0.06 * math.cos(u * math.pi / 2)            # sags between the poles
        hem = half_width + 0.03 * (1 - abs(u))                        # the hem bellies out mid-length
        bow = 0.035 * math.sin(v * math.pi) * (1 - 0.7 * abs(u))      # canvas bows in between ridge and hem
        return Vector((u * length, side * (v * hem - bow * 0.5), ridge * (1 - v) + 0.03 * v - bow))

    def surface(points, material_index, outward):
        rows = len(points)
        cols = len(points[0])
        verts = [[bm.verts.new(p) for p in row] for row in points]
        for a in range(rows - 1):
            for d in range(cols - 1):
                f = bm.faces.new((verts[a][d], verts[a + 1][d], verts[a + 1][d + 1], verts[a][d + 1]))
                f.material_index = material_index
                f.smooth = True
                if f.normal.dot(outward) < 0:
                    f.normal_flip()

    for side, material_index in ((1, 1), (-1, 0)):   # left slope darker, so the ridge reads from above
        surface([[slope_point(side, -1 + 2 * a / along_steps, d / down_steps) for d in range(down_steps + 1)]
                 for a in range(along_steps + 1)], material_index, Vector((0, side, 1)))
        # sod skirt: a strip of canvas lying on the ground outside the hem
        surface([[slope_point(side, -1 + 2 * a / along_steps, 1.0) + Vector((0, side * k * 0.09, -0.02 * k))
                  for k in (0, 1)] for a in range(along_steps + 1)], 1, Vector((0, 0, 1)))

    # gables: the back closed; the front two flaps, each from the apex to its hem corner and down
    # to a foot just short of the middle, so a narrow dark gap shows between them at the ground
    for u, sign in ((-1, -1), (1, 1)):
        apex = slope_point(1, u, 0) + Vector((sign * 0.01, 0, 0))
        for side in (1, -1):
            corner = slope_point(side, u, 1) + Vector((sign * 0.01, 0, 0))
            foot = Vector((u * length + sign * 0.02, side * (0.06 if u > 0 else 0.0), 0.03))
            f = bm.faces.new([bm.verts.new(p) for p in (apex, corner, foot)])
            f.material_index = 0
            if f.normal.dot(Vector((sign, 0, 0))) < 0:
                f.normal_flip()
    gap = [bm.verts.new(p) for p in ((length - 0.01, 0.06, 0.03), (length - 0.01, -0.06, 0.03), (length - 0.01, 0, 0.45))]
    bm.faces.new(gap).material_index = 2
    # poles with wooden knobs; the front pole stands just in front of the flaps
    for u in (1, -1):
        x = u * (length + 0.035)
        rod(bm, Vector((x, 0, 0)), Vector((x, 0, height + 0.08)), 0.016, 4, 6)
        blob(bm, Vector((x, 0, height + 0.1)), (0.03, 0.03, 0.03), 4, 6, 4)
    # guy lines and pegs
    line = 0.004

    def guy(start, peg):
        rod(bm, start, peg + Vector((0, 0, 0.06)), line, 3, 4)
        rod(bm, peg + Vector((0, 0, -0.02)), peg + Vector((0, 0, 0.1)), 0.012, 4, 4)

    for u in (1, -1):
        guy(Vector((u * (length + 0.035), 0, height + 0.06)), Vector((u * (length + 1.1), 0, 0)))
    for side in (1, -1):
        for u in (-0.9, 0.0, 0.9):
            guy(slope_point(side, u, 0.62), Vector((u * length * 1.15, side * (half_width + 0.7), 0)))
    asset("prop_pup_tent", bm, [canvas, canvas_shade, door, rope, pole], (0, -58, 0))


# ---------------------------------------------------------------- sheep
def build_sheep(name, grazing, location):
    """A sheep as the close-up sketch draws it: a big round fleece of small curly lumps on short
    dark legs, a tan face with a longer muzzle, ears out to the sides, a wool cap on the head."""
    random.seed(7)
    bm = bmesh.new()
    body = Vector((0, 0, 0.58))
    radii = Vector((0.58, 0.37, 0.33))
    blob(bm, body, radii * 0.92, 0, 12, 8)
    # fleece: many small curls over the body's surface, all round (back, flanks, chest, rump)
    for _ in range(190):
        azimuth = random.uniform(0, 2 * math.pi)
        polar = math.acos(random.uniform(-0.75, 1.0))
        direction = Vector((math.sin(polar) * math.cos(azimuth), math.sin(polar) * math.sin(azimuth), math.cos(polar)))
        size = random.uniform(0.055, 0.08)
        blob(bm, body + Vector((direction.x * radii.x, direction.y * radii.y, direction.z * radii.z)) * 0.95,
             (size, size, size * 0.85), 0, 6, 4)
    blob(bm, body + Vector((-radii.x * 0.98, 0, 0.08)), (0.08, 0.07, 0.08), 0, 6, 4)   # tail
    if grazing:
        neck = [Vector((0.5, 0, 0.55)), Vector((0.62, 0, 0.42))]
        head = Vector((0.74, 0, 0.3))
        tilt = Matrix.Rotation(math.radians(62), 4, 'Y')
    else:
        neck = [Vector((0.5, 0, 0.7)), Vector((0.6, 0, 0.8))]
        head = Vector((0.74, 0, 0.88))
        tilt = Matrix.Rotation(math.radians(-10), 4, 'Y')
    for point in neck:                                                       # woolly neck
        blob(bm, point, (0.17, 0.16, 0.16), 0, 8, 5)
    blob(bm, head, (0.18, 0.12, 0.14), 1, 10, 6, tilt)                      # skull
    blob(bm, head + tilt @ Vector((0.17, 0, -0.03)), (0.12, 0.085, 0.09), 1, 8, 5, tilt)   # muzzle
    blob(bm, head + tilt @ Vector((-0.06, 0, 0.11)), (0.11, 0.11, 0.07), 0, 7, 4, tilt)    # wool cap
    for side in (1, -1):
        ear = head + tilt @ Vector((-0.03, side * 0.16, 0.05))
        blob(bm, ear, (0.1, 0.045, 0.028), 1, 6, 4, tilt @ Matrix.Rotation(side * 0.35, 4, 'X'))
        blob(bm, head + tilt @ Vector((0.08, side * 0.105, 0.045)), (0.025, 0.014, 0.025), 2, 6, 4)   # eye
    for x in (0.3, -0.32):                                                   # short dark legs
        for y in (0.15, -0.15):
            rod(bm, Vector((x, y, 0.0)), Vector((x, y, 0.36)), 0.035, 2)
    asset(name, bm, [wool, face, hoof], location, smooth=True)


# ---------------------------------------------------------------- bike
def build_bike(name, frame, location):
    bm = bmesh.new()
    wheel = 0.34
    rear = Vector((-0.55, 0, wheel))
    front = Vector((0.55, 0, wheel))
    for hub in (rear, front):
        ring(bm, hub, Vector((0, 1, 0)), wheel, 0.022, 1)
        for k in range(8):   # a few spokes
            angle = math.pi * k / 4
            rod(bm, hub, hub + Vector((math.cos(angle), 0, math.sin(angle))) * (wheel - 0.02), 0.004, 1, 3)
    crank = Vector((-0.05, 0, 0.3))
    seat = Vector((-0.24, 0, 0.86))
    head_top = Vector((0.43, 0, 0.92))
    head_low = Vector((0.47, 0, 0.7))
    tube = 0.018
    rod(bm, rear, crank, tube, 0)                 # chain stay
    rod(bm, rear, seat, tube, 0)                  # seat stay
    rod(bm, crank, seat, tube, 0)                 # seat tube
    rod(bm, crank, head_low, tube, 0)             # down tube
    rod(bm, crank + Vector((0.08, 0, 0.12)), head_top + Vector((-0.02, 0, -0.06)), tube, 0)   # low step-through tube
    rod(bm, head_low, head_top, tube * 1.2, 0)    # head tube
    rod(bm, head_low, front, tube, 0)             # fork
    rod(bm, head_top, head_top + Vector((-0.06, 0, 0.14)), tube, 0)
    rod(bm, head_top + Vector((-0.1, -0.3, 0.16)), head_top + Vector((-0.1, 0.3, 0.16)), 0.014, 0)  # handlebar
    blob(bm, seat + Vector((0, 0, 0.05)), (0.13, 0.08, 0.035), 2, 8, 4)  # saddle
    # rear rack and chain guard
    rod(bm, rear + Vector((-0.2, 0, 0.34)), rear + Vector((0.28, 0, 0.42)), 0.012, 0)
    rod(bm, rear + Vector((-0.2, 0, 0.34)), rear, 0.01, 0)
    blob(bm, Vector((-0.28, 0.05, 0.32)), (0.28, 0.015, 0.07), 0, 8, 4)
    blob(bm, rear + Vector((-0.22, 0, 0.36)), (0.02, 0.035, 0.025), 3, 6, 4)   # red reflector on the rack
    asset(name, bm, [frame, tyre, saddle, reflector], location)


def build_post():
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((0, 0, 0.75)) @ Matrix.Diagonal((0.2, 0.2, 1.5, 1)))
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((0, 0, 1.52)) @ Matrix.Diagonal((0.23, 0.23, 0.05, 1)))
    asset("prop_bike_post", bm, [post_wood], (15, -58, 0))


# ---------------------------------------------------------------- fire pit, log bench, log stack
def log_with_ends(bm, a, b, radius, segments=10):
    """A log: bark round the side, pale end grain on both cut faces."""
    direction = b - a
    rotation = direction.to_track_quat('Z', 'Y').to_matrix().to_4x4()
    made = bmesh.ops.create_cone(bm, cap_ends=True, segments=segments, radius1=radius, radius2=radius,
                                 depth=direction.length, matrix=Matrix.Translation((a + b) / 2) @ rotation)
    axis = direction.normalized()
    for f in {f for v in made["verts"] for f in v.link_faces}:
        f.material_index = 1 if abs(f.normal.dot(axis)) > 0.9 else 0


def build_fire_pit():
    """A ring of round pale stones round ash, with a small crossed fire laid in it; the flames
    are prop_flames, placed on top."""
    random.seed(5)
    bm = bmesh.new()
    count = 11
    for k in range(count):
        angle = 2 * math.pi * k / count + random.uniform(-0.08, 0.08)
        size = random.uniform(0.13, 0.17)
        blob(bm, Vector((math.cos(angle) * 0.55, math.sin(angle) * 0.55, size * 0.55)),
             (size, size * 0.9, size * 0.7), 0, 8, 5)
    disc = bmesh.ops.create_circle(bm, cap_ends=True, segments=16, radius=0.45, matrix=Matrix.Translation((0, 0, 0.015)))
    for f in {f for v in disc["verts"] for f in v.link_faces}:
        f.material_index = 1
    for angle in (0.3, 1.9, 3.6, 5.0):   # four short logs leaning in to the middle
        out = Vector((math.cos(angle), math.sin(angle), 0))
        a = out * 0.36 + Vector((0, 0, 0.04))
        b = out * 0.04 + Vector((0, 0, 0.2))
        direction = b - a
        rotation = direction.to_track_quat('Z', 'Y').to_matrix().to_4x4()
        made = bmesh.ops.create_cone(bm, cap_ends=True, segments=7, radius1=0.05, radius2=0.04,
                                     depth=direction.length, matrix=Matrix.Translation((a + b) / 2) @ rotation)
        for f in {f for v in made["verts"] for f in v.link_faces}:
            f.material_index = 2
    asset("prop_fire_pit", bm, [pit_stone, ash, bark], (18, -58, 0), smooth=True)


def build_log_bench():
    bm = bmesh.new()
    log_with_ends(bm, Vector((-0.7, 0, 0.21)), Vector((0.7, 0, 0.21)), 0.21)
    asset("prop_log_bench", bm, [bark, end_grain], (20.5, -58, 0))


def build_log_stack():
    """Split logs stacked in a small pyramid, end grain toward the viewer's side."""
    bm = bmesh.new()
    radius = 0.07
    for row, count in enumerate((4, 3, 2)):
        for k in range(count):
            y = (k - (count - 1) / 2) * radius * 2.05
            z = radius + row * radius * 1.75
            log_with_ends(bm, Vector((-0.28, y, z)), Vector((0.28, y, z)), radius, 8)
    asset("prop_log_stack", bm, [bark, end_grain], (23, -58, 0))


build_fire_pit()
build_log_bench()
build_log_stack()
build_tent()
build_sheep("prop_sheep_grazing", True, (4, -58, 0))
build_sheep("prop_sheep_standing", False, (6.5, -58, 0))
build_bike("prop_bike_green", frame_green, (10, -58, 0))
build_bike("prop_bike_brown", frame_brown, (12.5, -58, 0))
build_post()
