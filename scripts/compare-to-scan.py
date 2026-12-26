"""Lay an animal of the map beside the scan it was made from, to see and measure what the making of it lost.

Run with Blender, headless, from the repository's root:

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/compare-to-scan.py -- \
        <folder of the scans> <folder to write to> [<kind> ...] [--app <atrium-map>] [--trial <model.glb>]
    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/compare-to-scan.py -- <folder of the scans> \
        --check [<kind> ...]

With `--check` it draws nothing: it says how much of the skin of each kind's near and far model is `foreign` (below)
and fails if that is over `BOUND` (`FAR_BOUND`) for any. Run it on an animal that was made or painted anew.

For each kind (all of `SCANS` if none is named) it writes `<kind>.png`, a sheet, and prints what it measured; then
`all.png`, the scan over ours of every sheet in the folder, so the kinds can be drawn by a few runs side by side. A
sheet has two rows, the animal from the side and from above, each from one camera, which is the map's: the scan and
our model (`art/map/animals/<kind>.glb`, as it stands) in one neutral light, the picture's colour alone of both,
their outlines over each other (red: only the scan's, blue: only ours), and with `--app` what the app draws
(`--bench-picture` of the scenario with every animal in a line). With `--trial` another model of the one kind named
takes a place between ours and the app's.

The scan is stood as our model stands by `animal_align.py` and then moved, turned and scaled onto it as it was
before its bones moved it, so what shows as two outlines is what the pose or the turned head changed, or the
triangles lost.

What it prints, scan against ours: triangles; how fine the picture is; the mean colour (0 to 255) of the back, the
flank, the belly and the head and how much the lightness varies over each (`varies`); how much of our skin has a
colour the scan has nowhere near that place, however light a facet was painted (`foreign`), and whether two pieces of skin on one spot of the picture are
why; how sharp the skin is (`edges`, the mean step between two pixels of the sheet); how much of the outline differs.
"""

import copy
import math
import os
import subprocess
import sys
import tempfile

import blf
import bpy
import imbuf
import numpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from animal_align import align  # noqa: E402
from animal_paint import FACETS, MOST_TURNED, blackened  # noqa: E402

# each kind's scan, how far east it stands in the scenario and how high the sand is under it there, metres (found by
# laying the app's picture over ours at every height)
SCENARIO = "every-animal-in-a-line-on-sand-tiles"
SCANS = {
    "fox": ("fox", 47.5, 1.95),
    "sheep": ("sheep", 52.1, 2.05),
    "cow": ("cow", 58.0, 2.4),
    "roe-deer": ("roe-deer", 49.7, 1.95),
    "hare": ("hare", 39.3, 2.15),
    "grey-seal": ("grey-seal", 54.7, 2.25),
    "goose": ("goose-alert", 40.7, 2.1),
    "mallard-female": ("mallard-female", 37.0, 2.25),
    "mallard-male": ("mallard-male", 38.1, 2.2),
    "swan": ("swan", 42.4, 2.05),
    "heron": ("heron", 44.1, 2.0),
    "stork": ("stork", 45.7, 1.95),
}
NORTH = -40.0
# the views, degrees from straight down: the flattest the map's camera goes, and 65 degrees down
VIEWS = (("from the side, 20 degrees down", 70.0), ("from above, 65 degrees down", 25.0))
# the map's camera (`camera.rs`), degrees from the top of the picture to its bottom
FIELD_OF_VIEW = 35.0
PIXELS = 480
GREY = 0.5
BAND = 26
# how far from every colour the scan has around a place ours counts as foreign, of 1, and how far around that is, as
# a share of the animal's length: 500 triangles put the edge of a white belly up to so far off. A far model's few
# triangles slide the picture over the skin by more; it is drawn under 45 pixels long (`animals/view.rs`), of which
# its share is two
FOREIGN = 0.12
AROUND = 0.03
FAR_AROUND = 0.05
# the most of a near and of a far model's skin that may be foreign (`--check`). Baked right the worst, the hare, has
# 0.7 % and 3.4 %; baked from 0.2 % over the skin seven of the twelve near ones had 1.1 % to 5.2 %
BOUND = 0.01
FAR_BOUND = 0.04
# how much of the animal's length that is judged over, from its tail: the head is turned from where the scan has it
UP_TO = 0.7
# the most pixels a metre the map's camera comes to (`camera.rs`)
CLOSEST = 160.0

arguments = sys.argv[sys.argv.index("--") + 1 :]


def option(name):
    if name not in arguments:
        return None
    at = arguments.index(name)
    value = arguments[at + 1]
    del arguments[at : at + 2]
    return value


checking = "--check" in arguments
if checking:
    # it writes to no folder
    arguments[arguments.index("--check")] = None
app, trial = option("--app"), option("--trial")
scans, folder = arguments[0], arguments[1]
kinds = arguments[2:] or list(SCANS)
if trial and len(kinds) != 1:
    raise SystemExit("--trial takes one kind")
if not checking:
    os.makedirs(folder, exist_ok=True)


class Animal:
    """One model: its points as it was before its bones moved it (`rest`) and as it stands, its triangles, their
    corners' texture coordinates and its picture, 0 to 1 as the file has it."""

    def __init__(self, path, kind):
        before = set(bpy.data.objects)
        actions = set(bpy.data.actions)
        bpy.ops.import_scene.gltf(filepath=path, disable_bone_shape=True)
        made = [item for item in bpy.data.objects if item not in before]
        self.object = next(item for item in made if item.type == "MESH")
        skeleton = next((item for item in made if item.type == "ARMATURE"), None)
        self.rigged = skeleton is not None
        mesh = self.object.data
        node = next(
            item.inputs["Base Color"].links[0].from_node
            for item in self.object.active_material.node_tree.nodes
            if item.type == "BSDF_PRINCIPLED"
        )
        self.image = node.image
        if not self.rigged:
            bpy.ops.object.select_all(action="DESELECT")
            self.object.select_set(True)
            bpy.context.view_layer.objects.active = self.object
            bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
            align(self.object, kind)
            self.rest = points_of(mesh)
            self.stands = self.rest
        else:
            world = numpy.array(self.object.matrix_world)
            self.rest = moved(points_of(mesh), world)
            stand = next(item for item in bpy.data.actions if item not in actions and item.name.startswith("Stand"))
            for track in skeleton.animation_data.nla_tracks:
                track.mute = True
            skeleton.animation_data.action = stand
            skeleton.animation_data.action_slot = stand.slots[0]
            bpy.context.scene.frame_set(int(stand.frame_range[0]))
            posed = self.object.evaluated_get(bpy.context.evaluated_depsgraph_get())
            self.stands = moved(points_of(posed.data), numpy.array(posed.matrix_world))
        mesh.calc_loop_triangles()
        corners = numpy.empty(len(mesh.loop_triangles) * 3, numpy.int32)
        mesh.loop_triangles.foreach_get("vertices", corners)
        self.triangles = corners.reshape(-1, 3)
        loops = numpy.empty(len(mesh.loop_triangles) * 3, numpy.int32)
        mesh.loop_triangles.foreach_get("loops", loops)
        coordinates = numpy.empty(len(mesh.loops) * 2, numpy.float32)
        mesh.uv_layers.active.data.foreach_get("uv", coordinates)
        self.uv = coordinates.reshape(-1, 2)[loops].reshape(-1, 3, 2)
        self.smooth = bool(mesh.polygons[0].use_smooth)
        width, height = self.image.size
        texels = numpy.empty(width * height * 4, numpy.float32)
        self.image.pixels.foreach_get(texels)
        self.texels = texels.reshape(height, width, 4)[:, :, :3]
        for item in made:
            item.hide_render = True

    def show(self, points):
        """A plain copy of it with its points at `points`, facing east as the scenario's animals do."""
        mesh = bpy.data.meshes.new("shown")
        turned = numpy.stack([points[:, 1], -points[:, 0], points[:, 2]], axis=1)
        mesh.from_pydata(turned.tolist(), [], self.triangles.tolist())
        mesh.uv_layers.new(name="uv").data.foreach_set("uv", self.uv.reshape(-1))
        mesh.polygons.foreach_set("use_smooth", [self.smooth] * len(mesh.polygons))
        shown = bpy.data.objects.new("shown", mesh)
        bpy.context.scene.collection.objects.link(shown)
        return shown

    def sampled(self, count, seed=1, texel=False):
        """`count` points spread evenly over its skin at rest: where, which way out, the colour there and, asked for,
        the texel it is from."""
        chance = numpy.random.default_rng(seed)
        corner = self.rest[self.triangles]
        across = numpy.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0])
        areas = numpy.linalg.norm(across, axis=1)
        chosen = chance.choice(len(areas), count, p=areas / areas.sum())
        share = chance.random((count, 2))
        over = share.sum(axis=1) > 1.0
        share[over] = 1.0 - share[over]
        weight = numpy.stack([1.0 - share.sum(axis=1), share[:, 0], share[:, 1]], axis=1)[:, :, None]
        uv = (self.uv[chosen] * weight).sum(axis=1) % 1.0
        height, width = self.texels.shape[:2]
        row = numpy.minimum((uv[:, 1] * height).astype(int), height - 1)
        column = numpy.minimum((uv[:, 0] * width).astype(int), width - 1)
        normal = across[chosen] / numpy.maximum(areas[chosen], 1e-20)[:, None]
        found = (corner[chosen] * weight).sum(axis=1), normal, self.texels[row, column]
        return (*found, (row, column)) if texel else found


def points_of(mesh):
    points = numpy.empty(len(mesh.vertices) * 3, numpy.float32)
    mesh.vertices.foreach_get("co", points)
    return points.reshape(-1, 3).astype(numpy.float64)


def moved(points, matrix):
    return points @ matrix[:3, :3].T + matrix[:3, 3]


def laid_onto(scan, ours):
    """Moves, turns about the upright axis and scales the scan's points onto our skin at rest, by the seven tenths
    of its points that lie nearest: a head we turned forward does not pull at it."""
    tree = BVHTree.FromPolygons(ours.rest.tolist(), ours.triangles.tolist())
    points = scan.sampled(3000)[0]
    total = numpy.eye(4)
    for _ in range(40):
        found = [tree.find_nearest(Vector(point)) for point in points]
        nearest = numpy.array([hit[0] for hit in found])
        distance = numpy.array([hit[3] for hit in found])
        near = distance <= numpy.quantile(distance, 0.7)
        a, b = points[near], nearest[near]
        a_middle, b_middle = a.mean(axis=0), b.mean(axis=0)
        a, b = a - a_middle, b - b_middle
        angle = math.atan2((a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]).sum(), (a[:, :2] * b[:, :2]).sum())
        turn = numpy.array(Matrix.Rotation(angle, 3, "Z"))
        scale = (b * (a @ turn.T)).sum() / (a * a).sum()
        step = numpy.eye(4)
        step[:3, :3] = turn * scale
        step[:3, 3] = b_middle - step[:3, :3] @ a_middle
        points = moved(points, step)
        total = step @ total
    scan.rest = scan.stands = moved(scan.rest, total)
    return float(numpy.median(distance))


def camera_for(points, tilt):
    """The view of the map's camera that holds `points`: how far north of the feet it looks and how many metres
    across, and Blender's camera there."""
    angle = math.radians(tilt)
    east = (points[:, 1].min() + points[:, 1].max()) / 2.0
    forward = numpy.array([0.0, math.sin(angle), -math.cos(angle)])
    up = numpy.array([0.0, math.cos(angle), math.sin(angle)])
    world = numpy.stack([points[:, 1], -points[:, 0], points[:, 2]], axis=1)
    half = math.tan(math.radians(FIELD_OF_VIEW / 2.0))
    # from far off, and closer by halves of what is left, or a small animal ends up behind the camera
    north, metres = 0.0, 10.0
    for _ in range(40):
        place = numpy.array([east, north, 0.0]) - forward * metres / 2.0 / half
        offset = world - place
        depth = offset @ forward
        across, high = offset[:, 0] / depth / half, offset @ up / depth / half
        middle = (high.min() + high.max()) / 2.0
        north += middle * metres / 2.0 / up[1] / 2.0
        metres *= (1.0 + max(numpy.abs(across).max(), numpy.abs(high - middle).max()) / 0.92) / 2.0
    camera = bpy.context.scene.camera
    camera.data.angle = math.radians(FIELD_OF_VIEW)
    camera.location = Vector(numpy.array([east, north, 0.0]) - forward * metres / 2.0 / half)
    camera.rotation_euler = (angle, 0.0, 0.0)
    return east, north, metres


def material(image, lit):
    made = bpy.data.materials.new("shown")
    made.use_nodes = True
    nodes, links = made.node_tree.nodes, made.node_tree.links
    nodes.clear()
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = image
    shader = nodes.new("ShaderNodeBsdfDiffuse" if lit else "ShaderNodeEmission")
    output = nodes.new("ShaderNodeOutputMaterial")
    links.new(texture.outputs["Color"], shader.inputs["Color"])
    links.new(shader.outputs[0], output.inputs["Surface"])
    return made


def drawn(shown, image, lit):
    """What the scene's camera sees of it over the grey, and how much of each pixel it covers."""
    scene = bpy.context.scene
    shown.data.materials.clear()
    shown.data.materials.append(material(image, lit))
    for item in scene.objects:
        if item.type == "MESH":
            item.hide_render = item != shown
    written = os.path.join(tempfile.gettempdir(), f"compare-to-scan-{os.getpid()}.png")
    scene.render.filepath = written
    bpy.ops.render.render(write_still=True)
    picture = read(written)
    os.remove(written)
    cover = picture[:, :, 3:]
    return picture[:, :, :3] * cover + GREY * (1.0 - cover), cover[:, :, 0]


def read(path):
    """A picture's pixels as the file has them, 0 to 1, the bottom row first."""
    image = bpy.data.images.load(path)
    image.colorspace_settings.name = "Non-Color"
    image.alpha_mode = "CHANNEL_PACKED"
    width, height = image.size
    pixels = numpy.empty(width * height * 4, numpy.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    return pixels.reshape(height, width, 4)


def write(path, pixels):
    height, width = pixels.shape[:2]
    image = bpy.data.images.new("sheet", width, height)
    image.colorspace_settings.name = "Non-Color"
    whole = numpy.ones((height, width, 4), numpy.float32)
    whole[:, :, :3] = pixels
    image.pixels.foreach_set(whole.reshape(-1))
    image.filepath_raw = path
    image.file_format = "PNG"
    image.save()
    bpy.data.images.remove(image)


def labelled(picture, text):
    """The picture under a band with its label."""
    width = picture.shape[1]
    held = imbuf.new((width, BAND))
    blf.size(0, 15)
    blf.color(0, 1.0, 1.0, 1.0, 1.0)
    with blf.bind_imbuf(0, held):
        blf.position(0, 6, 8, 0)
        blf.draw_buffer(0, text)
    written = os.path.join(tempfile.gettempdir(), f"compare-to-scan-label-{os.getpid()}.png")
    imbuf.write(held, filepath=written)
    band = read(written)[:, :, :3] + 0.12
    os.remove(written)
    return numpy.concatenate([picture, numpy.clip(band, 0.0, 1.0)], axis=0)


def app_picture(kind, view, tilt):
    """What the map draws from the same place. The map's camera looks at a point at height 0, under the sand, so it
    is the further from that point; and it comes no closer than `CLOSEST`, so a small animal's picture is a smaller
    one drawn larger."""
    east, north, metres = view
    _, stands, ground = SCANS[kind]
    angle = math.radians(tilt)
    metres += 2.0 * ground / math.cos(angle) * math.tan(math.radians(FIELD_OF_VIEW / 2.0))
    north += NORTH + ground * math.tan(angle)
    pixels = min(PIXELS, int(CLOSEST * metres))
    written = os.path.join(tempfile.gettempdir(), f"compare-to-scan-app-{os.getpid()}.png")
    camera = f"view={stands + east:.3f},{north:.3f},{metres:.3f} tilt={tilt:g} turn=0"
    command = [app, "--bench-picture", SCENARIO, written, "--size", f"{pixels}x{pixels}", "--camera", camera]
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(done.stdout + done.stderr)
    picture = read(written)[:, :, :3]
    os.remove(written)
    nearest = numpy.arange(PIXELS) * pixels // PIXELS
    return picture[nearest][:, nearest]


def outlines(scan, ours):
    picture = numpy.full((*scan.shape, 3), GREY)
    both, only_scan, only_ours = (scan > 0.5) & (ours > 0.5), (scan > 0.5) & (ours <= 0.5), (ours > 0.5) & (scan <= 0.5)
    picture[both], picture[only_scan], picture[only_ours] = (0.85, 0.85, 0.82), (0.85, 0.2, 0.15), (0.15, 0.35, 0.85)
    return picture, (only_scan.sum() + only_ours.sum()) / max((scan > 0.5).sum(), 1)


def patches(points, normals, ends):
    """Which of the points are on the back, the flank, the belly and the head. The trunk is the middle of the
    animal's length and its upper half; the head what is ahead of it and high."""
    low, high = ends
    along = (points[:, 1] - low[1]) / (high[1] - low[1])
    up = (points[:, 2] - low[2]) / (high[2] - low[2])
    trunk = (along > 0.3) & (along < 0.62) & (up > 0.3)
    return {
        "back": trunk & (normals[:, 2] > 0.6),
        "flank": trunk & (numpy.abs(normals[:, 0]) > 0.7),
        "belly": trunk & (normals[:, 2] < -0.5),
        "head": (along > 0.85) & (up > 0.5),
    }


def edges(picture, cover):
    """The mean step in lightness between neighbouring pixels, of 255, where the skin covers both."""
    light = picture.mean(axis=2)
    whole = cover > 0.99
    down = numpy.abs(numpy.diff(light, axis=0))[whole[1:] & whole[:-1]]
    right = numpy.abs(numpy.diff(light, axis=1))[whole[:, 1:] & whole[:, :-1]]
    steps = numpy.concatenate([down, right])
    return steps.mean() * 255.0


def shared_texels(model):
    """Which texels of the model's picture more than one of its triangles is painted from: two pieces of skin laid
    over each other on the picture, of which only the last baked has its own colour."""
    height, width = model.texels.shape[:2]
    count = numpy.zeros((height, width), numpy.int32)
    for corner in model.uv * (width, height):
        low = numpy.maximum(numpy.floor(corner.min(axis=0)).astype(int), 0)
        high = numpy.minimum(numpy.ceil(corner.max(axis=0)).astype(int), (width, height))
        if (high <= low).any():
            continue
        column, row = numpy.meshgrid(numpy.arange(low[0], high[0]) + 0.5, numpy.arange(low[1], high[1]) + 0.5)
        (ax, ay), (bx, by), (cx, cy) = corner
        turned = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
        if abs(turned) < 1e-9:
            continue
        first = ((bx - column) * (cy - row) - (by - row) * (cx - column)) / turned
        second = ((cx - column) * (ay - row) - (cy - row) * (ax - column)) / turned
        # a texel on the edge two neighbours have in common belongs to both, and is no fault
        inside = (first > 0.02) & (second > 0.02) & (1.0 - first - second > 0.02)
        count[low[1] : high[1], low[0] : high[0]] += inside
    return count > 1


def foreign(scan, model, black, reach=AROUND):
    """How much of the model's skin behind the neck has a colour the scan has nowhere near that place, lighter or
    darker by as much as a facet is painted being the same colour; how much of that lies on texels two pieces of skin
    share; and how much of all the skin does, and how much is black, never painted. `black` is for a cow whose patches
    were painted black (`black-coat.py`)."""
    points, _, colours = scan.sampled(60000)
    if black:
        colours = blackened(colours)
    tree = KDTree(len(points))
    for index, point in enumerate(points):
        tree.insert(point, index)
    tree.balance()
    places, _, ours, texel = model.sampled(6000, 2, True)
    low, high = scan.rest[:, 1].min(), scan.rest[:, 1].max()
    around = reach * (high - low)
    kept = places[:, 1] < low + UP_TO * (high - low)
    places, ours, texel = places[kept], ours[kept], (texel[0][kept], texel[1][kept])
    wrong = numpy.zeros(len(places), bool)
    for index, (place, colour) in enumerate(zip(places, ours)):
        # round the scan's nearest place, for the skins lie apart
        near = colours[[found for _, found, _ in tree.find_range(tree.find(place)[0], around)]]
        tone = (near @ colour) / numpy.maximum((near * near).sum(axis=1), 1e-6)
        tone = numpy.clip(tone, 1.0 - FACETS * MOST_TURNED, 1.0 + FACETS * MOST_TURNED)
        wrong[index] = numpy.linalg.norm(near * tone[:, None] - colour, axis=1).min() > FOREIGN
    shared = shared_texels(model)[texel]
    return wrong.mean(), shared[wrong].mean() if wrong.any() else 0.0, shared.mean(), (ours.max(axis=1) < 0.02).mean()


def measure(name, animal, ends):
    points, normals, colour = animal.sampled(60000)
    said = []
    for patch, held in patches(points, normals, ends).items():
        if held.sum() < 50:
            said.append(f"{patch} none")
            continue
        red, green, blue = colour[held].mean(axis=0) * 255.0
        varies = colour[held].mean(axis=1).std() * 255.0
        said.append(f"{patch} {red:.0f},{green:.0f},{blue:.0f} varies {varies:.0f}")
    corner, flat = animal.rest[animal.triangles], animal.uv
    skin = numpy.linalg.norm(numpy.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]), axis=1).sum()
    one, two = flat[:, 1] - flat[:, 0], flat[:, 2] - flat[:, 0]
    height, width = animal.texels.shape[:2]
    fine = math.sqrt(numpy.abs(one[:, 0] * two[:, 1] - one[:, 1] * two[:, 0]).sum() * height * width / skin)
    print(f"  {name}: {len(animal.triangles)} triangles, a picture of {width} with {fine:.0f} texels a metre; ", end="")
    print("; ".join(said))


def set_up():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 12
    scene.cycles.use_denoising = False
    scene.cycles.max_bounces = 2
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 2
    scene.render.resolution_x = scene.render.resolution_y = PIXELS
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"
    scene.camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(scene.camera)
    # a soft sun from the upper left on the side that is seen, and an even sky: white skin square to the sun is white
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 1.6
    sun.data.angle = math.radians(20.0)
    sun.rotation_euler = Vector((-0.5, -0.35, 0.8)).to_track_quat("Z", "Y").to_euler()
    scene.collection.objects.link(sun)
    scene.world = bpy.data.worlds.new("world")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.55


if checking:
    over = []
    for kind in kinds:
        set_up()
        scan = Animal(os.path.join(scans, SCANS[kind][0] + ".glb"), kind)
        near, far = (Animal(f"art/map/animals/{name}.glb", kind) for name in (kind, kind + "-far"))
        laid_onto(scan, near)
        painted = kind == "cow"
        judged = [(kind, near, painted, AROUND, BOUND), (kind + "-far", far, painted, FAR_AROUND, FAR_BOUND)]
        if painted:
            # the same model in its other coat
            brown = copy.copy(near)
            brown.texels = read("art/map/animals/cow-brown.png")[:, :, :3]
            judged.append(("cow-brown", brown, False, AROUND, BOUND))
        for name, model, painted, reach, bound in judged:
            wrong, _, _, black = foreign(scan, model, painted, reach)
            said = f"{wrong * 100.0:.1f} % of the skin foreign of at most {bound * 100.0:g}"
            print(f"{name}: {said}, {black * 100.0:.1f} % black")
            if wrong > bound:
                over.append(name)
    print(f"too much foreign skin: {', '.join(over)}" if over else "no model has too much foreign skin")
    sys.exit(1 if over else 0)

for kind in kinds:
    set_up()
    scan = Animal(os.path.join(scans, SCANS[kind][0] + ".glb"), kind)
    models = [("ours", Animal(os.path.join("art/map/animals", kind + ".glb"), kind))]
    if trial:
        models.append(("trial", Animal(trial, kind)))
    off = laid_onto(scan, models[0][1])
    if trial and not models[1][1].rigged:
        laid_onto(models[1][1], models[0][1])
    ends = scan.rest.min(axis=0), scan.rest.max(axis=0)
    print(f"{kind}: the scan lies {off * 100.0:.1f} cm (median) from our skin")
    measure("scan", scan, ends)
    for name, model in models:
        measure(name, model, ends)
        wrong, of_it, shared, black = (share * 100.0 for share in foreign(scan, model, kind == "cow"))
        print(f"  {name}: {wrong:.1f} % of the skin foreign, {of_it:.0f} % of that on shared texels; ", end="")
        print(f"{shared:.1f} % of all the skin is, {black:.1f} % is black")
    rows = []
    for title, tilt in VIEWS:
        everything = numpy.concatenate([scan.stands] + [model.stands for _, model in models])
        view = camera_for(everything, tilt)
        lit, plain, covers = [], [], []
        for name, animal in [("scan", scan)] + models:
            shown = animal.show(animal.stands)
            in_light, _ = drawn(shown, animal.image, True)
            alone, cover = drawn(shown, animal.image, False)
            bpy.data.objects.remove(shown)
            lit.append(labelled(in_light, f"{kind}, {name}, {title}" if name == "scan" else name))
            plain.append(labelled(alone, f"{name}, the picture's colour alone"))
            covers.append(cover)
            print(f"  {name} {title}: edges {edges(alone, cover):.2f}, in the light {edges(in_light, cover):.2f}")
        columns = list(lit)
        if app:
            columns.append(labelled(app_picture(kind, view, tilt), "in the app"))
        columns += plain
        for (name, _), cover in zip(models, covers[1:]):
            over, differs = outlines(covers[0], cover)
            columns.append(labelled(over, f"red: only the scan, blue: only {name}; {differs * 100.0:.0f} % differs"))
            print(f"  {name} {title}: {differs * 100.0:.1f} % of the outline differs")
        rows.append(numpy.concatenate(columns, axis=1))
    write(os.path.join(folder, kind + ".png"), numpy.concatenate(rows[::-1], axis=0))

# every sheet in the folder, also of other runs: half the size, the side views and under them those from above, the
# scan over ours
sheets = [os.path.join(folder, kind + ".png") for kind in SCANS]
sheets = [read(path)[:, :, :3] for path in sheets if os.path.exists(path)]
strips = []
for bottom in (PIXELS + BAND, 0):
    pairs = []
    for sheet in sheets:
        row = sheet[bottom : bottom + PIXELS + BAND]
        pair = numpy.concatenate([row[:, PIXELS : 2 * PIXELS], row[:, :PIXELS]], axis=0)
        pairs.append((pair[::2, ::2] + pair[1::2, ::2] + pair[::2, 1::2] + pair[1::2, 1::2]) / 4.0)
    for start in range(0, len(pairs), 6):
        strip = pairs[start : start + 6]
        strip += [numpy.full_like(strip[0], GREY)] * (6 - len(strip))
        strips.append(numpy.concatenate(strip, axis=1))
write(os.path.join(folder, "all.png"), numpy.concatenate(strips[::-1], axis=0))
