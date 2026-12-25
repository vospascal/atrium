# The map app's timber props (`crates/map-app/src/props/`), made clean from Pascal's scans in `docs/sketches/`:
# a fence post, the bays of a post-and-rail and of a wire fence, the two leaves of a field gate, a stile, and the
# parts of a plank bridge with and without handrails. Run with Blender, headless:
#
#   /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python scripts/timber-props.py -- \
#       docs/sketches art/map/models
#
# It writes `timber-atlas.png` (1024 pixels, every prop's one picture) and one `timber-*.glb` a part, without
# pictures. The atlas is cut from the scans' own textures, seen flat (unlit), so it has their grain, tones and nail
# heads and none of their shadow. The shapes are bevelled boxes and rounds with the small irregularity real timber
# has, at real sizes (README of the map app, "Timber props"): the scans are chunky drawings, a quarter of a million
# to a million triangles each, and here a post is 40.
#
# Every part is made in metres with x along it, y across and z up from the ground (glTF's x, z south and y up); the
# app places and stretches it.

import json
import math
import os
import random
import struct
import sys
import tempfile

import bmesh
import bpy
import numpy
from mathutils import Vector

arguments = sys.argv[sys.argv.index("--") + 1 :]
scans, out = os.path.abspath(arguments[0]), os.path.abspath(arguments[1])
chance = random.Random(1873)

# ---------------------------------------------------------------------------------------------- the atlas

ATLAS = 1024
ROW = 64  # a strip's height
INSET = 4  # pixels of a strip left unused at its sides, so a smaller level does not reach the next one
RENDER = 2048  # the scans are seen at this, a scan being about 1 unit across

# What each strip is cut from: a scan, the way it is seen from (`front`: along +y; `top`: down), the rectangle in the
# scan's units (across, then up the picture: z from the front, -y from above), how the middle of the rectangle rises per unit across (a rail that is not
# level), and whether the grain runs up the rectangle and not across it. A strip's grain runs along u: for a post and
# a pile u is its height, the foot at 0.
STRIPS = [
    ("post_a", "timber-post", "front", (-0.060, -0.002), (-0.482, 0.400), 0.0, True),
    ("post_b", "timber-post", "front", (-0.044, 0.014), (-0.482, 0.400), 0.0, True),
    ("rail_a", "timber-fence-bay", "front", (-0.330, 0.330), (-0.052, -0.012), 0.022, False),
    ("rail_b", "timber-fence-bay", "front", (-0.330, 0.330), (0.182, 0.224), 0.056, False),
    ("bar_a", "timber-gate-closed", "front", (-0.120, 0.220), (-0.293, -0.243), 0.035, False),
    ("bar_b", "timber-gate-closed", "front", (-0.110, 0.120), (0.170, 0.220), 0.000, False),
    ("tread_a", "timber-stile", "front", (-0.340, -0.050), (0.000, 0.040), 0.000, False),
    ("tread_b", "timber-stile", "front", (-0.340, -0.050), (0.156, 0.196), 0.000, False),
    ("plank_a", "plank-bridge", "top", (-0.353, -0.274), (-0.243, 0.163), 0.0, True),
    ("plank_b", "plank-bridge", "top", (-0.264, -0.182), (-0.243, 0.163), 0.0, True),
    ("plank_c", "plank-bridge", "top", (-0.250, -0.196), (-0.243, 0.163), 0.0, True),
    ("plank_d", "plank-bridge", "top", (0.291, 0.365), (-0.243, 0.163), 0.0, True),
    ("board", "plank-bridge", "top", (-0.432, -0.381), (-0.220, 0.140), 0.0, True),
    ("pile", "plank-bridge", "front", (-0.437, -0.383), (-0.215, 0.255), 0.0, True),
]
# Squares of 64 pixels in the row under the strips: an end of a square post, an end of a round pile, and flat colours.
SQUARE_ROW = len(STRIPS)
SQUARES = {
    "end_square": ("timber-stile", "top", (-0.460, -0.388), (-0.062, 0.010)),
    "end_round": ("plank-bridge", "top", (-0.440, -0.372), (0.157, 0.225)),
}
FLAT = {"iron": (78, 70, 62), "wire": (96, 90, 82), "gap": (60, 48, 36)}
SQUARE_ORDER = ["end_square", "end_round", "iron", "wire", "gap"]


def scan_view(name, way):
    """The scan `name` seen flat from `way`, as rows of pixels from the bottom, and the units its picture spans."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(scans, name + ".glb"))
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "FLAT"
    scene.display.shading.color_type = "TEXTURE"
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = scene.render.resolution_y = RENDER
    scene.render.film_transparent = True
    camera = bpy.data.cameras.new("camera")
    camera.type = "ORTHO"
    camera.ortho_scale = 1.0
    holder = bpy.data.objects.new("camera", camera)
    scene.collection.objects.link(holder)
    scene.camera = holder
    towards = Vector({"front": (0, -1, 0), "top": (0, 0, 1)}[way])
    holder.location = towards * 5
    holder.rotation_euler = (-towards).to_track_quat("-Z", "Y").to_euler()
    path = os.path.join(tempfile.gettempdir(), f"timber-{name}-{way}.png")
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(path)
    pixels = numpy.empty(RENDER * RENDER * 4, dtype=numpy.float32)
    image.pixels.foreach_get(pixels)
    os.remove(path)
    return pixels.reshape(RENDER, RENDER, 4)


def cut(view, across, up, rise, wide, tall, upright):
    """The rectangle `across` by `up` of `view`, `wide` by `tall` pixels, rows from the top, the colour of what is
    seen there: an empty pixel takes the mean of the strip. `upright` turns it so that up runs along u."""
    middle = sum(across) / 2.0
    count_along, count_over = wide, tall
    result = numpy.zeros((count_over, count_along, 4), dtype=numpy.float32)
    # a mean over a few samples in each pixel, as the render is several times the strip
    for part_along in (0.25, 0.75):
        for part_over in (0.25, 0.75):
            along = (numpy.arange(count_along) + part_along) / count_along
            over = (numpy.arange(count_over) + part_over) / count_over
            if upright:
                # along the strip is up the rectangle, over it is across
                xs = across[0] + over[:, None] * (across[1] - across[0]) + 0 * along[None, :]
                zs = up[0] + along[None, :] * (up[1] - up[0]) + 0 * over[:, None]
            else:
                xs = across[0] + along[None, :] * (across[1] - across[0]) + 0 * over[:, None]
                zs = up[1] - over[:, None] * (up[1] - up[0]) + rise * (xs - middle)
            columns = numpy.clip(((xs + 0.5) * RENDER).astype(int), 0, RENDER - 1)
            rows = numpy.clip(((zs + 0.5) * RENDER).astype(int), 0, RENDER - 1)
            result += view[rows, columns] / 4.0
    seen = result[:, :, 3] > 0.5
    mean = result[seen][:, :3].mean(axis=0) / max(result[seen][:, 3].mean(), 1e-6)
    result[~seen, :3] = mean
    alpha = numpy.clip(result[:, :, 3:4], 1e-3, 1.0)
    result[:, :, :3] = numpy.where(seen[:, :, None], result[:, :, :3] / alpha, result[:, :, :3])
    result[:, :, 3] = 1.0
    return result


STRIP_ROW = {entry[0]: index for index, entry in enumerate(STRIPS)}


def build_atlas():
    atlas = numpy.ones((ATLAS, ATLAS, 4), dtype=numpy.float32)
    atlas[:, :, :3] = numpy.array((150, 120, 86), dtype=numpy.float32) / 255.0
    views = {}

    def view(name, way):
        if (name, way) not in views:
            views[(name, way)] = scan_view(name, way)
        return views[(name, way)]

    for index, (_, scan, way, across, up, rise, upright) in enumerate(STRIPS):
        atlas[index * ROW : (index + 1) * ROW] = cut(view(scan, way), across, up, rise, ATLAS, ROW, upright)
    # the single post's scan is redder than the fence's: its strips are toned to the fence's rails, above the foot
    wood = atlas[STRIP_ROW["rail_a"] * ROW : (STRIP_ROW["rail_b"] + 1) * ROW, :, :3].mean(axis=(0, 1))
    for name in ("post_a", "post_b"):
        strip = atlas[STRIP_ROW[name] * ROW : (STRIP_ROW[name] + 1) * ROW, :, :3]
        strip *= wood / strip[:, ATLAS // 3 :].mean(axis=(0, 1))
        numpy.clip(strip, 0.0, 1.0, out=strip)
    for index, name in enumerate(SQUARE_ORDER):
        top, left = SQUARE_ROW * ROW, index * ROW
        if name in SQUARES:
            scan, way, across, up = SQUARES[name]
            atlas[top : top + ROW, left : left + ROW] = cut(view(scan, way), across, up, 0.0, ROW, ROW, False)
        else:
            atlas[top : top + ROW, left : left + ROW, :3] = numpy.array(FLAT[name], dtype=numpy.float32) / 255.0
    bpy.ops.wm.read_factory_settings(use_empty=True)
    picture = bpy.data.images.new("atlas", ATLAS, ATLAS, alpha=True)
    picture.pixels.foreach_set(atlas[::-1].ravel())
    picture.filepath_raw = os.path.join(out, "timber-atlas.png")
    picture.file_format = "PNG"
    picture.save()


# ---------------------------------------------------------------------------------------------- the shapes

class Mesh:
    """Faces with flat normals and a place in the atlas at each corner."""

    def __init__(self):
        self.mesh = bmesh.new()
        self.uv = self.mesh.loops.layers.uv.new("atlas")

    def face(self, points, uvs):
        corners = [self.mesh.verts.new(point) for point in points]
        face = self.mesh.faces.new(corners)
        for loop, (u, v) in zip(face.loops, uvs):
            loop[self.uv].uv = (u, 1.0 - v)

    def triangles(self):
        return sum(len(face.verts) - 2 for face in self.mesh.faces)

    def write(self, name):
        data = bpy.data.meshes.new(name)
        self.mesh.normal_update()
        self.mesh.to_mesh(data)
        thing = bpy.data.objects.new(name, data)
        bpy.context.scene.collection.objects.link(thing)
        bpy.ops.object.select_all(action="DESELECT")
        thing.select_set(True)
        bpy.context.view_layer.objects.active = thing
        path = os.path.join(out, f"{name}.glb")
        bpy.ops.export_scene.gltf(
            filepath=path,
            use_selection=True,
            export_materials="NONE",
            export_normals=True,
            export_texcoords=True,
            export_yup=True,
        )
        print(f"{name}: {self.triangles()} triangles, {os.path.getsize(path)} bytes")
        bpy.data.objects.remove(thing)


def strip_uv(strip, along, over):
    """The place `along` (0 to 1) and `over` (0 to 1) of a strip."""
    row = STRIP_ROW[strip]
    u = (2.0 + along * (ATLAS - 4)) / ATLAS
    v = (row * ROW + INSET + over * (ROW - 2 * INSET)) / ATLAS
    return (u, v)


def square_uv(name, across, over):
    index = SQUARE_ORDER.index(name)
    u = (index * ROW + INSET + across * (ROW - 2 * INSET)) / ATLAS
    v = (SQUARE_ROW * ROW + INSET + over * (ROW - 2 * INSET)) / ATLAS
    return (u, v)


def across_of(corner, count):
    """How far over the strip the face from `corner` to the next one reaches. A flat side takes the strip's whole
    width, so its grain stays as fine as the scan's and runs along the timber; a chamfer takes a sliver."""
    if count == 8 and corner % 2 == 0:
        return 0.0, 0.12
    return 0.0, 1.0


def frame(start, end, side):
    """The way along from `start` to `end`, and two ways square to it, the first near `side`."""
    along = (Vector(end) - Vector(start)).normalized()
    first = Vector(side) - along * along.dot(Vector(side))
    first.normalize()
    return along, first, along.cross(first)


def beam(
    mesh,
    start,
    end,
    wide,
    tall,
    chamfer,
    strip,
    side=(0.0, 1.0, 0.0),
    along=(0.0, 1.0),
    bend=(0.0, 0.0),
    rings=1,
    caps=(None, None),
):
    """A beam from `start` to `end`, `wide` across towards `side` and `tall` across the other way, its long edges
    chamfered (none for `chamfer` 0), in `rings` lengths, bent `bend` (across, the other way) at its middle. `along`
    is the part of the strip it takes; `caps` the square each end is closed with (`None`: left open, as an end
    that is inside another timber)."""
    forward, first, second = frame(start, end, side)
    if chamfer > 0.0:
        half_w, half_t = wide / 2.0, tall / 2.0
        profile = [
            (half_w - chamfer, half_t),
            (half_w, half_t - chamfer),
            (half_w, -half_t + chamfer),
            (half_w - chamfer, -half_t),
            (-half_w + chamfer, -half_t),
            (-half_w, -half_t + chamfer),
            (-half_w, half_t - chamfer),
            (-half_w + chamfer, half_t),
        ]
    else:
        profile = [(wide / 2, tall / 2), (wide / 2, -tall / 2), (-wide / 2, -tall / 2), (-wide / 2, tall / 2)]
    start, end = Vector(start), Vector(end)
    count = len(profile)

    def ring(number):
        share = number / rings
        middle = start.lerp(end, share)
        swing = math.sin(math.pi * share)
        middle += first * bend[0] * swing + second * bend[1] * swing
        return [middle + first * s + second * t for s, t in profile]

    loops = [ring(number) for number in range(rings + 1)]
    for number in range(rings):
        low, high = loops[number], loops[number + 1]
        u_low = along[0] + (along[1] - along[0]) * number / rings
        u_high = along[0] + (along[1] - along[0]) * (number + 1) / rings
        for corner in range(count):
            other = (corner + 1) % count
            over, over_other = across_of(corner, count)
            mesh.face(
                [low[corner], high[corner], high[other], low[other]],
                [
                    strip_uv(strip, u_low, over),
                    strip_uv(strip, u_high, over),
                    strip_uv(strip, u_high, over_other),
                    strip_uv(strip, u_low, over_other),
                ],
            )
    for which, square in enumerate(caps):
        if square is None:
            continue
        points = loops[0] if which == 0 else list(reversed(loops[-1]))
        mesh.face(
            points,
            [
                square_uv(
                    square,
                    0.5 + (point - (start if which == 0 else end)).dot(first) / (wide * 1.05),
                    0.5 + (point - (start if which == 0 else end)).dot(second) / (tall * 1.05),
                )
                for point in points
            ],
        )


def quad(mesh, points, square):
    """A flat piece facing the way its corners go round (counter-clockwise seen from there)."""
    corners = [(0.1, 0.1), (0.9, 0.1), (0.9, 0.9), (0.1, 0.9)]
    mesh.face(points, [square_uv(square, *corner) for corner in corners])


def disc(mesh, middle, normal, radius, square, sides=6):
    """A flat round of `sides` sides facing `normal`: a bolt's head, a fitting."""
    normal = Vector(normal).normalized()
    helper = Vector((0, 0, 1)) if abs(normal.z) < 0.9 else Vector((1, 0, 0))
    first = helper.cross(normal).normalized()
    second = normal.cross(first)
    points = [
        Vector(middle)
        + first * radius * math.cos(math.tau * index / sides)
        + second * radius * math.sin(math.tau * index / sides)
        for index in range(sides)
    ]
    mesh.face(points, [square_uv(square, 0.5 + 0.4 * math.cos(math.tau * i / sides), 0.5 + 0.4 * math.sin(math.tau * i / sides)) for i in range(sides)])


def pointed_post(mesh, at, side, foot, shoulder, top, chamfer, strip, bend=(0.004, 0.003), middle_ring=True, turn=0.0):
    """A square post with chamfered edges and a low pyramid on top, standing at `at` (x, y), from `foot` to
    `shoulder` and its point at `top`; its grain up, the foot of the strip at its foot."""
    half, c = side / 2.0, chamfer
    profile = [
        (half - c, half),
        (half, half - c),
        (half, -half + c),
        (half - c, -half),
        (-half + c, -half),
        (-half, -half + c),
        (-half, half - c),
        (-half + c, half),
    ]
    spin_c, spin_s = math.cos(turn), math.sin(turn)
    profile = [(x * spin_c - y * spin_s, x * spin_s + y * spin_c) for x, y in profile]
    heights = [foot, (foot + shoulder) / 2.0, shoulder] if middle_ring else [foot, shoulder]

    def ring(height):
        share = (height - foot) / (shoulder - foot)
        swing = math.sin(math.pi * share)
        return [Vector((at[0] + x + bend[0] * swing, at[1] + y + bend[1] * swing, height)) for x, y in profile]

    loops = [ring(height) for height in heights]

    # the strip's green foot belongs at the ground, not under it; a bridge's post has no ground of its own
    ground = 0.0 if foot > -0.5 else foot

    def u_of(height):
        return min(max((height - ground) / (top - ground), 0.0), 1.0)

    for number in range(len(heights) - 1):
        low, high = loops[number], loops[number + 1]
        for corner in range(8):
            other = (corner + 1) % 8
            over, over_other = across_of(corner, 8)
            mesh.face(
                [low[other], high[other], high[corner], low[corner]],
                [
                    strip_uv(strip, u_of(heights[number]), over_other),
                    strip_uv(strip, u_of(heights[number + 1]), over_other),
                    strip_uv(strip, u_of(heights[number + 1]), over),
                    strip_uv(strip, u_of(heights[number]), over),
                ],
            )
    apex = Vector((at[0], at[1], top))
    last = loops[-1]
    for corner in range(8):
        other = (corner + 1) % 8
        points = [last[other], apex, last[corner]]
        mesh.face(
            points,
            [square_uv("end_square", 0.5 + (p.x - at[0]) / (side * 1.05), 0.5 + (p.y - at[1]) / (side * 1.05)) for p in points],
        )


def round_pile(mesh, at, radius, bottom, tip, top, sides=8):
    """A round pile standing at `at` with its tip driven down and its end grain on top."""

    def ring(height, size):
        return [
            Vector((at[0] + size * math.cos(math.tau * index / sides), at[1] + size * math.sin(math.tau * index / sides), height))
            for index in range(sides)
        ]

    loops = [ring(bottom, radius * 0.3), ring(tip, radius * 0.97), ring(top, radius)]
    heights = [bottom, tip, top]

    def u_of(height):
        return (height - bottom) / (top - bottom)

    for number in range(2):
        low, high = loops[number], loops[number + 1]
        for corner in range(sides):
            other = (corner + 1) % sides
            # mirrored from side to side, so there is no seam
            over, over_other = (0.0, 1.0) if corner % 2 == 0 else (1.0, 0.0)
            mesh.face(
                [low[corner], low[other], high[other], high[corner]],
                [
                    strip_uv("pile", u_of(heights[number]), over),
                    strip_uv("pile", u_of(heights[number]), over_other),
                    strip_uv("pile", u_of(heights[number + 1]), over_other),
                    strip_uv("pile", u_of(heights[number + 1]), over),
                ],
            )
    last = loops[-1]
    mesh.face(
        last,
        [
            square_uv("end_round", 0.5 + (p.x - at[0]) / (2.1 * radius), 0.5 + (p.y - at[1]) / (2.1 * radius))
            for p in last
        ],
    )


# ---------------------------------------------------------------------------------------------- the parts

# Pascal's module sheet: a post 1.1 m over the ground, rails at 0.45 and 0.90 m, bays of 2.4 m. Its 125 mm is the
# slim end of what is sawn; the posts are 150 mm and the rails 110 by 50 mm, the stout end, as his drawings are
# stout: at 125 mm by 90 by 40 the fence read as wire from the side of the scan.
POST_SIDE = 0.15
POST_TOP = 1.10
POST_SHOULDER = 1.045
POST_FOOT = -0.20  # what the ground covers
RAILS = (0.45, 0.90)
BAY = 2.4


def post():
    mesh = Mesh()
    pointed_post(mesh, (0.0, 0.0), POST_SIDE, POST_FOOT, POST_SHOULDER, POST_TOP, 0.018, "post_a")
    mesh.write("timber-post")


def rail_fittings(mesh, rail_heights, length, plate_height, side):
    """At each end of each rail, its half of the plate on the post's face with a bolt's head, both faces."""
    face = side / 2.0 + 0.004
    for height in rail_heights:
        for end, sign in ((0.0, 1.0), (length, -1.0)):
            for y, way in ((-face, -1.0), (face, 1.0)):
                low, high = height - plate_height / 2.0, height + plate_height / 2.0
                points = [(end, y, low), (end + sign * 0.078, y, low), (end + sign * 0.078, y, high), (end, y, high)]
                if (sign < 0) != (way > 0):
                    points.reverse()
                quad(mesh, [Vector(p) for p in points], "end_square")
                disc(mesh, (end + sign * 0.038, y + way * 0.004, height), (0.0, way, 0.0), 0.022, "iron")


def unit_long(mesh, length):
    """Lays a part `length` long along x from 0 to 1, for the app to stretch to its place."""
    for vertex in mesh.mesh.verts:
        vertex.co.x /= length


def rail_bay():
    mesh = Mesh()
    for number, height in enumerate(RAILS):
        tilt = (0.008, -0.006)[number]
        beam(
            mesh,
            (0.0, 0.0, height + tilt),
            (BAY, 0.0, height - tilt),
            0.052,
            0.115,
            0.012,
            ("rail_a", "rail_b")[number],
            bend=(0.004 * (1 - 2 * number), -0.008),
            rings=2,
        )
    rail_fittings(mesh, RAILS, BAY, 0.15, POST_SIDE)
    unit_long(mesh, BAY)
    mesh.write("timber-rail-bay")


def wire_bay():
    mesh = Mesh()
    for number, height in enumerate(RAILS):
        beam(
            mesh,
            (0.0, 0.0, height),
            (BAY, 0.0, height),
            0.03,
            0.03,
            0.0,
            "pile",
            bend=(0.0, -0.014),
            rings=2,
            along=(0.3, 0.3),
        )
        # a rod's colour: every corner of it on the wire square
        for face in mesh.mesh.faces:
            if all(abs(corner.co.z - height) < 0.04 for corner in face.verts):
                for loop in face.loops:
                    u, v = square_uv("wire", 0.5, 0.5)
                    loop[mesh.uv].uv = (u, 1.0 - v)
    face = POST_SIDE / 2.0 + 0.006
    for height in RAILS:
        for x in (0.035, BAY - 0.035):
            for y, way in ((-face, -1.0), (face, 1.0)):
                disc(mesh, (x, y, height), (0.0, way, 0.0), 0.042, "iron")
    unit_long(mesh, BAY)
    mesh.write("timber-wire-bay")


def handrail_bay():
    """The two rails of a bridge's handrail between two of its posts, over the deck."""
    mesh = Mesh()
    beam(mesh, (0.0, 0.0, 0.93), (BAY, 0.0, 0.93), 0.085, 0.095, 0.02, "rail_b", bend=(0.0, -0.004), rings=2)
    beam(mesh, (0.0, 0.0, 0.52), (BAY, 0.0, 0.52), 0.045, 0.11, 0.012, "rail_a", bend=(0.0, -0.006), rings=2)
    rail_fittings(mesh, (0.52,), BAY, 0.14, 0.14)
    unit_long(mesh, BAY)
    mesh.write("timber-handrail-bay")


def bridge_post():
    """A handrailed bridge's square post: from the bed up through the deck to over the handrail."""
    mesh = Mesh()
    pointed_post(mesh, (0.0, 0.0), 0.14, -1.6, 0.99, 1.055, 0.017, "post_b", bend=(0.003, 0.002))
    mesh.write("timber-bridge-post")


GATE_BARS = (0.19, 0.37, 0.55, 0.74, 1.02)  # their middles


def gate_leaf(name, width):
    """A braced gate leaf `width` wide hung at x = 0, its iron straps there and its ring latch at the far end."""
    mesh = Mesh()
    stile_wide, thick = 0.105, 0.07
    left, right = 0.035, width - 0.035
    for x, strip in ((left + stile_wide / 2, "post_b"), (right - stile_wide / 2, "post_a")):
        pointed_post_in_leaf(mesh, x, stile_wide, thick, 0.12, 1.135, strip)
    for number, height in enumerate(GATE_BARS):
        strip = ("bar_a", "bar_b")[number % 2]
        lean = chance.uniform(-0.004, 0.004)
        beam(
            mesh,
            (left + 0.04, 0.0, height + lean),
            (right - 0.04, 0.0, height - lean),
            0.042,
            0.108 if number < 4 else 0.12,
            0.011,
            strip,
            bend=(0.0, -0.004),
            rings=1 if width < 2.0 else 2,
        )
    # the brace from the foot of the hanging stile to the head of the latch stile
    beam(mesh, (left + 0.07, -0.038, 0.17), (right - 0.07, -0.038, 1.0), 0.036, 0.11, 0.009, "bar_a", side=(0.0, 1.0, 0.0))
    # strap hinges
    for height in (0.37, 0.90):
        reach = 0.30 if width < 2.0 else 0.62
        y = -(thick / 2 + 0.028)
        low, high = height - 0.045, height + 0.045
        quad(mesh, [Vector(p) for p in ((-0.02, y, low), (0.11, y, low), (0.11, y, high), (-0.02, y, high))], "iron")
        low, high = height - 0.028, height + 0.028
        quad(mesh, [Vector(p) for p in ((0.11, y, low), (reach, y, low), (reach, y, high), (0.11, y, high))], "iron")
        for x in (0.03, 0.085, reach - 0.04):
            disc(mesh, (x, y - 0.004, height), (0, -1, 0), 0.020, "wire")
    # the ring latch: an octagonal ring hanging on the latch stile
    middle = Vector((right - stile_wide / 2, -(thick / 2 + 0.02), 0.69))
    for index in range(8):
        a, b = math.tau * index / 8, math.tau * (index + 1) / 8
        points = [
            middle + Vector((math.cos(angle) * radius, 0.0, math.sin(angle) * radius))
            for angle, radius in ((a, 0.078), (b, 0.078), (b, 0.048), (a, 0.048))
        ]
        quad(mesh, list(reversed(points)), "iron")
    disc(mesh, (middle.x, middle.y - 0.003, 0.77), (0, -1, 0), 0.032, "iron")
    mesh.write(name)


def pointed_post_in_leaf(mesh, x, wide, thick, foot, top, strip):
    """A gate's upright end member: a chamfered beam standing, its end grain up."""
    beam(mesh, (x, 0.0, foot), (x, 0.0, top), wide, thick, 0.01, strip, side=(1.0, 0.0, 0.0), caps=(None, "end_square"))


STILE_WIDE = 1.0  # between the middles of its two posts


def stile():
    """Two rails between two posts and a tread each side of them, one higher than the other, on their own legs."""
    mesh = Mesh()
    for number, height in enumerate(RAILS):
        beam(
            mesh,
            (0.0, 0.0, height),
            (STILE_WIDE, 0.0, height),
            0.055,
            0.11,
            0.012,
            ("tread_a", "tread_b")[number],
            bend=(0.0, -0.008),
            rings=1,
        )
    face = POST_SIDE / 2.0 + 0.004
    for height in RAILS:
        for x, sign in ((0.0, 1.0), (STILE_WIDE, -1.0)):
            for y, way in ((-face, -1.0), (face, 1.0)):
                disc(mesh, (x + sign * 0.02, y + way * 0.003, height), (0.0, way, 0.0), 0.024, "iron")
    for way, height, strip, plank_x in ((-1.0, 0.30, "tread_a", 0.45), (1.0, 0.57, "tread_b", 0.55)):
        inner, outer = way * 0.02, way * 0.59  # as far out as the scan's: 1.18 m tread end to tread end
        beam(mesh, (plank_x, inner, height), (plank_x + 0.015, outer, height), 0.17, 0.07, 0.016, strip, side=(1.0, 0.0, 0.0), caps=("end_square", "end_square"))
        leg_y = outer - way * 0.08
        for x, sign in ((plank_x - 0.055, 1.0), (plank_x + 0.055, -1.0)):
            beam(mesh, (x, leg_y, POST_FOOT), (x + 0.004, leg_y, height - 0.035), 0.08, 0.08, 0.015, "post_b", side=(1.0, 0.0, 0.0))
            # the knee brace from the leg up to the plank
            beam(mesh, (x + sign * 0.02, leg_y, height - 0.17), (x + sign * 0.06, leg_y, height - 0.04), 0.035, 0.05, 0.0, strip)
        # a rail across under the plank between its legs
        beam(mesh, (plank_x - 0.055, leg_y, height * 0.42), (plank_x + 0.055, leg_y, height * 0.42), 0.035, 0.065, 0.0, strip)
        for y in (outer - way * 0.05, outer - way * 0.14):
            for x in (plank_x - 0.045, plank_x + 0.045):
                disc(mesh, (x, y, height + 0.036), (0.0, 0.0, 1.0), 0.017, "iron", sides=5)
    mesh.write("timber-stile")


DECK_LENGTH = 1.2  # of a deck module
DECK_WIDE = 1.2  # the app stretches it to the path
PLANK_THICK = 0.055


def plank(mesh, x, wide, y_from, y_to, strip, along, lift=0.0, caps=True):
    """A deck plank across the bridge: its top at z = 0, chamfered along its top edges, and no underside."""
    half = wide / 2.0
    c = 0.012
    profile = [(-half, -PLANK_THICK), (-half, -c), (-half + c, 0.0), (half - c, 0.0), (half, -c), (half, -PLANK_THICK)]
    skew = chance.uniform(-0.006, 0.006)
    start = [Vector((x + s - skew, y_from, lift + z + chance.uniform(-0.002, 0.002))) for s, z in profile]
    end = [Vector((x + s + skew, y_to, lift + z + chance.uniform(-0.002, 0.002))) for s, z in profile]
    for corner in range(5):
        over, over_other = (profile[corner][0] + half) / wide, (profile[corner + 1][0] + half) / wide
        if corner == 0:
            over, over_other = 0.0, 0.06
        if corner == 4:
            over, over_other = 0.94, 1.0
        mesh.face(
            [start[corner], start[corner + 1], end[corner + 1], end[corner]],
            [
                strip_uv(strip, along[0], over),
                strip_uv(strip, along[0], over_other),
                strip_uv(strip, along[1], over_other),
                strip_uv(strip, along[1], over),
            ],
        )
    if caps:
        for points, at, flip in ((start, y_from, False), (end, y_to, True)):
            ordered = list(reversed(points)) if flip else points
            mesh.face(
                ordered,
                [square_uv("end_square", 0.5 + (p.x - x) / (wide * 1.1), 0.5 + (p.z - lift + PLANK_THICK / 2) / 0.07) for p in ordered],
            )


def bridge_deck():
    mesh = Mesh()
    width = DECK_LENGTH / 5.0  # 0.24 m a plank, as the scan has them against its width
    half = DECK_WIDE / 2.0
    for number in range(5):
        x = width * (number + 0.5)
        wide = width - 0.02 - chance.uniform(0.0, 0.008)
        strip = ("plank_a", "plank_b", "plank_c", "plank_d", "plank_a")[number]
        jut = chance.uniform(-0.015, 0.015), chance.uniform(-0.015, 0.015)
        tone_lift = chance.uniform(-0.003, 0.003)
        if number in (1, 3):
            # a plank in two, as the scan's middle has them
            cut_at = chance.uniform(-0.12, 0.12)
            share = (cut_at + half) / DECK_WIDE
            plank(mesh, x, wide, -half + jut[0], cut_at - 0.004, strip, (0.0, share), tone_lift, caps=True)
            plank(mesh, x, wide, cut_at + 0.004, half + jut[1], strip, (share, 1.0), tone_lift - 0.002, caps=True)
        else:
            plank(mesh, x, wide, -half + jut[0], half + jut[1], strip, (0.0, 1.0), tone_lift)
    # the side beams, flush under the planks' ends: the edge a person sees from the bank
    for y in (-half + 0.035, half - 0.035):
        beam(mesh, (0.0, y, -PLANK_THICK - 0.08), (DECK_LENGTH, y, -PLANK_THICK - 0.08), 0.07, 0.16, 0.0, "rail_b")
    mesh.write("timber-bridge-deck")


def bridge_end():
    """The end of a bridge on its bank: a wider board a little bowed out, on a sill across with an iron strap at
    each side. x = 0 is the outer edge, the deck begins at x = `END`."""
    mesh = Mesh()
    half = DECK_WIDE / 2.0 + 0.02
    # the board, bowed outwards in the middle, in three lengths
    outer = [(0.02, -half), (-0.04, -half / 3), (-0.04, half / 3), (0.02, half)]
    inner = 0.30
    for index in range(3):
        (x0, y0), (x1, y1) = outer[index], outer[index + 1]
        top = [Vector((x0, y0, 0.004)), Vector((inner, y0, 0.004)), Vector((inner, y1, 0.004)), Vector((x1, y1, 0.004))]
        u0, u1 = (y0 + half) / (2 * half), (y1 + half) / (2 * half)
        mesh.face(top, [strip_uv("board", u0, 0.05), strip_uv("board", u0, 0.95), strip_uv("board", u1, 0.95), strip_uv("board", u1, 0.05)])
        low = [Vector((x0, y0, -PLANK_THICK)), Vector((x1, y1, -PLANK_THICK))]
        mesh.face(
            [top[0], top[3], low[1], low[0]],
            [strip_uv("board", u0, 0.0), strip_uv("board", u1, 0.0), strip_uv("board", u1, 0.12), strip_uv("board", u0, 0.12)],
        )
    for y, x0, way in ((-half, 0.02, -1.0), (half, 0.02, 1.0)):
        points = [Vector((x0, y, -PLANK_THICK)), Vector((inner, y, -PLANK_THICK)), Vector((inner, y, 0.004)), Vector((x0, y, 0.004))]
        if way > 0:
            points.reverse()
        quad(mesh, points, "end_square")
    for x, y in ((0.07, -half + 0.08), (0.07, half - 0.08), (0.24, -half + 0.08), (0.24, half - 0.08)):
        disc(mesh, (x, y, 0.009), (0, 0, 1), 0.016, "iron", sides=5)
    beam(mesh, (0.19, -half - 0.02, -PLANK_THICK - 0.07), (0.19, half + 0.02, -PLANK_THICK - 0.07), 0.14, 0.13, 0.014, "rail_b", side=(1.0, 0.0, 0.0), caps=("end_square", "end_square"))
    for y, way in ((-half - 0.028, -1.0), (half + 0.028, 1.0)):
        points = [Vector((0.14, y, -0.20)), Vector((0.24, y, -0.20)), Vector((0.24, y, -0.01)), Vector((0.14, y, -0.01))]
        if way > 0:
            points.reverse()
        quad(mesh, points, "iron")
    mesh.write("timber-bridge-end")


def bridge_pile():
    mesh = Mesh()
    round_pile(mesh, (0.0, 0.0), 0.125, -1.9, -1.35, 0.26)
    mesh.write("timber-bridge-pile")


build_atlas()
bpy.ops.wm.read_factory_settings(use_empty=True)
post()
rail_bay()
wire_bay()
handrail_bay()
bridge_post()
gate_leaf("timber-gate-narrow", 1.2)
gate_leaf("timber-gate-wide", 3.2)
stile()
bridge_deck()
bridge_end()
bridge_pile()
