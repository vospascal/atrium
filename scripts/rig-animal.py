"""Give a light model of a standing animal a skeleton and its loops, for the map app's animals.

Run with Blender, headless, on a model `optimize-model.py` made light onto a shape of `animal-shape.py`:

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/rig-animal.py -- <light.glb> <output.glb> <species> [<triangles>]

The light model may also be one this script made: it is given its skeleton anew.

With <triangles> the light mesh is first decimated to about that many, keeping its texture coordinates: the far
form of the same animal, drawn when it is small on the screen.

The model that comes out:
- stands at the animal's real size (`animal_align.SIZES`), facing glTF's -Z, its feet at height 0, its head turned
  forward (the scans look aside);
- a quadruped has the bones `Body`, `Neck`, `Head`, `Tail`, `EarL`, `EarR` and four legs of two (`FrontUpperL`,
  `FrontLowerL`, ...), a bird `Body`, `Neck1`, `Neck2`, `Head`, `Tail`, `LegL`, `LegR`. A point follows at most two;
- has its loops as clips, each a loop but `LieDown`, which is played once (and backwards to get up);
- says on the skeleton's node, as `extras`, how far a walking step carries it (`stride_walk`), a grazing one
  (`stride_graze`) and the height the water stands at when it swims (`waterline`), in metres: the app reads them,
  so the legs and the speeds cannot drift apart.

A walking foot is put where it is by inverse kinematics: while it is on the ground it goes back under the body as
fast as the body goes on, so it does not slide.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Quaternion, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from animal_align import light_model  # noqa: E402
from on_ground import Skin  # noqa: E402

arguments = sys.argv[sys.argv.index("--") + 1 :]
source, target, species = arguments[0], arguments[1], arguments[2]
far_triangles = int(arguments[3]) if len(arguments) > 3 else None

FRAMES_A_SECOND = 30
X, Y, Z = Vector((1.0, 0.0, 0.0)), Vector((0.0, 1.0, 0.0)), Vector((0.0, 0.0, 1.0))
TAU = 2.0 * math.pi

# Every joint is (y, z) in metres of the aligned model, read off side views of it: y forward, z up. `x` is how
# far a leg or an ear stands off the middle. The band is how far either side of a joint a point follows both bones.
# `lies` is how it lies: how far the body comes `down`, how far forward the top and the hoof of each leg go, how far the
# legs go `out` to the sides (front, hind), metres, and how far the tail turns aside, radians.
QUADRUPEDS = {
    "sheep": {
        "neck": (0.11, 0.60), "head": (0.29, 0.79), "nose": (0.53, 0.79), "band": 0.07, "neck_band": 0.13,
        "graze_dip": 11.0, "neck_most": 92.0, "neck_stretch": (0.02, -0.03), "graze_step": 0.07,
        "tail": (-0.40, 0.60), "tail_from": -0.44,
        "ear_x": 0.11, "ear_z": 0.77,
        "front": {"hip": (0.08, 0.45), "knee": (0.09, 0.20), "hoof": (0.09, 0.0), "x": 0.13},
        "hind": {"hip": (-0.36, 0.46), "knee": (-0.41, 0.20), "hoof": (-0.39, 0.0), "x": 0.13},
        "legs_under": 0.33, "leg_thick": 0.09, "stride_walk": 0.62, "stride_graze": 0.30, "nose_down": 0.07,
        "lies": {"down": 0.225, "front": (0.0, -0.03), "hind": (0.10, 0.10), "out": (0.0, 0.05), "tail": 0.0},
    },
    "cow": {
        "neck": (0.34, 1.17), "head": (0.72, 1.43), "nose": (1.20, 1.23), "band": 0.11, "neck_band": 0.22,
        "graze_dip": 13.0, "neck_most": 68.0, "neck_stretch": (0.16, -0.20), "graze_step": 0.26,
        "tail": (-1.01, 1.30), "tail_from": -1.02,
        "ear_x": 0.21, "ear_z": 1.40,
        "front": {"hip": (0.20, 0.92), "knee": (0.18, 0.45), "hoof": (0.21, 0.0), "x": 0.26},
        "hind": {"hip": (-0.86, 0.98), "knee": (-0.95, 0.50), "hoof": (-0.92, 0.0), "x": 0.26},
        "legs_under": 0.70, "leg_thick": 0.17, "tuft_from": -1.05, "stride_walk": 1.20, "stride_graze": 0.55, "nose_down": 0.12, "hoof_tall": 0.11,
        "lies": {"down": 0.56, "front": (-0.08, -0.12), "hind": (0.16, 0.30), "out": (0.0, 0.10), "tail": 0.8},
    },
}
BIRDS = {
    "mallard-male": {
        "neck": (0.11, 0.28), "middle": (0.12, 0.32), "head": (0.13, 0.35), "nose": (0.285, 0.35), "band": 0.025, "neck_thick": 0.095,
        "tail": (-0.18, 0.18), "tail_from": -0.19,
        "hip": (-0.06, 0.13), "foot": (-0.05, 0.0), "legs_under": 0.085, "stride_walk": 0.16, "stride_graze": 0.10,
        "waterline": 0.150, "nose_down": 0.03, "dip": "up-end", "graze_dip": 20.0, "neck_most": 110.0,
    },
    "mallard-female": {
        "neck": (0.11, 0.27), "middle": (0.115, 0.30), "head": (0.125, 0.335), "nose": (0.27, 0.33), "band": 0.025, "neck_thick": 0.09,
        "tail": (-0.17, 0.17), "tail_from": -0.18,
        "hip": (-0.055, 0.12), "foot": (-0.045, 0.0), "legs_under": 0.08, "stride_walk": 0.15, "stride_graze": 0.09,
        "waterline": 0.140, "nose_down": 0.03, "dip": "up-end", "graze_dip": 20.0, "neck_most": 110.0,
    },
    "swan": {
        "neck": (0.36, 0.58), "middle": (0.25, 0.84), "head": (0.32, 1.10), "nose": (0.59, 0.99), "band": 0.05, "neck_thick": 0.165,
        "tail": (-0.42, 0.34), "tail_from": -0.44,
        "hip": (-0.02, 0.28), "foot": (0.0, 0.0), "legs_under": 0.20, "stride_walk": 0.30, "stride_graze": 0.18,
        "waterline": 0.370, "nose_down": 0.10, "dip": "neck", "graze_dip": 22.0, "neck_most": 110.0,
    },
    "goose": {
        "neck": (0.17, 0.42), "middle": (0.155, 0.52), "head": (0.18, 0.62), "nose": (0.38, 0.59), "band": 0.035, "neck_thick": 0.11,
        "tail": (-0.25, 0.30), "tail_from": -0.27,
        "hip": (-0.04, 0.22), "foot": (-0.03, 0.0), "legs_under": 0.15, "stride_walk": 0.26, "stride_graze": 0.16,
        "waterline": 0.240, "nose_down": 0.05, "dip": "neck", "graze_dip": 24.0, "neck_most": 110.0,
    },
}

quadruped = species in QUADRUPEDS
shape = QUADRUPEDS[species] if quadruped else BIRDS[species]

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.fps = FRAMES_A_SECOND
body_mesh, rigged_before = light_model(source, species)
FOOT_TALL = 0.15 if quadruped else 0.04


def corner_of(point):
    """Which leg stands under a point: its side and, of a quadruped, its pair."""
    middle = (shape["front"]["hip"][0] + shape["hind"]["hip"][0]) / 2 if quadruped else -math.inf
    return point.x > 0.0, point.y > middle


if far_triangles is not None:
    stood = {}
    for vertex in body_mesh.data.vertices:
        corner = corner_of(vertex.co)
        stood[corner] = max(0.0, min(stood.get(corner, math.inf), vertex.co.z))
    # the points along the picture's seams joined: apart, the collapse opens the skin into cracks along them
    welded = bmesh.new()
    welded.from_mesh(body_mesh.data)
    bmesh.ops.remove_doubles(welded, verts=welded.verts, dist=1e-5)
    welded.to_mesh(body_mesh.data)
    welded.free()
    body_mesh.data.calc_loop_triangles()
    modifier = body_mesh.modifiers.new("far", "DECIMATE")
    modifier.ratio = min(1.0, far_triangles / len(body_mesh.data.loop_triangles))
    modifier.use_collapse_triangulate = True
    bpy.ops.object.modifier_apply(modifier=modifier.name)
    # the collapse takes a foot's lowest points or puts one under the ground: each foot is set where it stood
    for corner, height in stood.items():
        foot = [vertex.co for vertex in body_mesh.data.vertices if corner_of(vertex.co) == corner]
        low = min(point.z for point in foot)
        for point in foot:
            if point.z < low + FOOT_TALL:
                point.z += (height - low) * (1.0 - (point.z - low) / FOOT_TALL)


def eased(start, end, value):
    share = min(1.0, max(0.0, (value - start) / (end - start)))
    return share * share * (3.0 - 2.0 * share)


def at(joint, x=0.0):
    return Vector((x, joint[0], joint[1]))


# ---- the head turned forward: the scan looks aside, so the neck and head are turned back about the neck's base
def forward_weight(point):
    """How much a point goes with the head and neck turning: all of the head, none of the body."""
    first, second = at(shape["neck"]), at(shape["head"])
    along = (second - first).normalized()
    side = (point - first).dot(along)
    if point.y < shape["neck"][0] - shape["band"] * 3 or point.z < shape["neck"][1] - (0.25 if quadruped else 0.08):
        return 0.0
    return eased(-shape["band"], shape["band"] * 2.0, side)


if not rigged_before:
    front_most = max(body_mesh.data.vertices, key=lambda vertex: vertex.co.y if forward_weight(vertex.co) > 0.9 else -1e9)
    tip = [v.co for v in body_mesh.data.vertices if forward_weight(v.co) > 0.9 and v.co.y > front_most.co.y - shape["band"]]
    tip_x = sum(point.x for point in tip) / len(tip)
    turned_by = math.atan2(tip_x, front_most.co.y - shape["neck"][0])
    for vertex in body_mesh.data.vertices:
        weight = forward_weight(vertex.co)
        if weight > 0.0:
            pivot = Vector((0.0, shape["neck"][0], vertex.co.z))
            vertex.co = pivot + Matrix.Rotation(turned_by * weight, 3, "Z") @ (vertex.co - pivot)
    body_mesh.data.update()
    print(f"{species}: head turned back by {math.degrees(turned_by):.0f} degrees")

# ---- the bones
skeleton_data = bpy.data.armatures.new(species + " skeleton")
skeleton = bpy.data.objects.new(species + " skeleton", skeleton_data)
scene.collection.objects.link(skeleton)
bpy.context.view_layer.objects.active = skeleton
bpy.ops.object.mode_set(mode="EDIT")


def bone(name, head, tail, parent=None):
    made = skeleton_data.edit_bones.new(name)
    made.head, made.tail = head, tail
    made.parent = parent
    return made


LEGS = []
if quadruped:
    middle_y = (shape["front"]["hip"][0] + shape["hind"]["hip"][0]) / 2
    height = shape["front"]["hip"][1]
    root = bone("Body", Vector((0.0, middle_y, height)), Vector((0.0, middle_y + 0.2, height)))
    neck = bone("Neck", at(shape["neck"]), at(shape["head"]), root)
    head = bone("Head", at(shape["head"]), at(shape["nose"]), neck)
    bone("Tail", at(shape["tail"]), at(shape["tail"]) + Vector((0.0, -0.1, -0.15)), root)
    for side, sign in (("L", -1.0), ("R", 1.0)):
        ear = Vector((sign * shape["ear_x"], shape["head"][0], shape["ear_z"]))
        bone("Ear" + side, ear, ear + Vector((sign * 0.1, 0.0, 0.0)), head)
        for pair in ("front", "hind"):
            leg = shape[pair]
            name = pair.capitalize()
            upper = bone(f"{name}Upper{side}", at(leg["hip"], sign * leg["x"]), at(leg["knee"], sign * leg["x"]), root)
            lower = bone(f"{name}Lower{side}", at(leg["knee"], sign * leg["x"]), at(leg["hoof"], sign * leg["x"]), upper)
            if "hoof_tall" in shape:
                hoof = at(leg["hoof"], sign * leg["x"])
                bone(f"{name}Foot{side}", hoof, hoof + Vector((0.0, 0.1, 0.0)), lower)
            LEGS.append((pair, side, sign))
else:
    root_at = Vector((0.0, 0.0, shape["waterline"]))
    root = bone("Body", root_at, root_at + Vector((0.0, 0.1, 0.0)))
    first = bone("Neck1", at(shape["neck"]), at(shape["middle"]), root)
    second = bone("Neck2", at(shape["middle"]), at(shape["head"]), first)
    bone("Head", at(shape["head"]), at(shape["nose"]), second)
    bone("Tail", at(shape["tail"]), at(shape["tail"]) + Vector((0.0, -0.08, 0.02)), root)
    leg_x = shape["hip"][1] * 0.3
    for side, sign in (("L", -1.0), ("R", 1.0)):
        bone("Leg" + side, at(shape["hip"], sign * leg_x), at(shape["foot"], sign * leg_x), root)
bpy.ops.object.mode_set(mode="OBJECT")

# ---- which bones each point follows
groups = {item.name: body_mesh.vertex_groups.new(name=item.name) for item in skeleton_data.bones}


def chain_weights(point, joints, wide=None):
    """The weights along a chain of joints [(name, at, towards)] from the body outwards: the last joint the point
    is past (within its band) shares it with the one before."""
    weights = {"Body": 1.0}
    before = "Body"
    for index, (name, start, end) in enumerate(joints):
        along = (end - start).normalized()
        # the joint at the body's end blends over a wider band, so a neck turned far down does not fold
        band = wide if wide is not None and index == 0 else shape["band"]
        share = eased(-band, band, (point - start).dot(along))
        if share <= 0.0:
            break
        weights = {before: 1.0 - share, name: share} if share < 1.0 else {name: 1.0}
        before = name
    return weights


def point_weights(point):
    band = shape["band"]
    # the tail first: a cow's hangs down behind the hind legs
    if point.y < shape["tail_from"] + band and (point.z > shape["legs_under"] or point.y < shape["tail_from"] - band):
        share = eased(shape["tail_from"] + band, shape["tail_from"] - band, point.y)
        if share > 0.0:
            return {"Body": 1.0 - share, "Tail": share}
    if point.y < shape.get("tuft_from", -math.inf) and point.z > shape["hind"]["knee"][1] * 0.6:
        return {"Tail": 1.0}
    if quadruped:
        neck_at, head_at, nose_at = at(shape["neck"]), at(shape["head"]), at(shape["nose"])
        in_front = point.y > shape["neck"][0] - shape["neck_band"] and point.z > shape["neck"][1] - band * 4
        if in_front:
            weights = chain_weights(point, [("Neck", neck_at, head_at), ("Head", head_at, nose_at)], shape["neck_band"])
            if "Head" in weights and abs(point.x) > shape["ear_x"] - band / 2 and point.z > shape["ear_z"] - band:
                side = "R" if point.x > 0 else "L"
                share = eased(shape["ear_x"] - band / 2, shape["ear_x"] + band / 2, abs(point.x))
                return {"Head": 1.0 - share, "Ear" + side: share}
            if weights != {"Body": 1.0}:
                return weights
        if point.z < shape["legs_under"] + band:
            pair = "front" if point.y > (shape["front"]["hip"][0] + shape["hind"]["hip"][0]) / 2 else "hind"
            leg = shape[pair]
            side = "R" if point.x > 0 else "L"
            name = pair.capitalize()
            tall = shape.get("hoof_tall", 0.0)
            if tall > 0.0 and point.z < tall * 1.8:
                level = eased(tall * 1.8, tall, point.z)
                if level >= 1.0:
                    return {f"{name}Foot{side}": 1.0}
                return {f"{name}Lower{side}": 1.0 - level, f"{name}Foot{side}": level}
            below = eased(leg["knee"][1] + band / 2, leg["knee"][1] - band / 2, point.z)
            if below >= 1.0:
                return {f"{name}Lower{side}": 1.0}
            if below > 0.0:
                return {f"{name}Upper{side}": 1.0 - below, f"{name}Lower{side}": below}
            into = eased(shape["legs_under"] + band, shape["legs_under"] - band, point.z)
            # the belly hangs as low as the legs begin: only what is round a leg goes with it
            hip, knee = leg["hip"], leg["knee"]
            down = min(1.0, max(0.0, (hip[1] - point.z) / (hip[1] - knee[1])))
            off = math.hypot(point.y - hip[0] - (knee[0] - hip[0]) * down, abs(point.x) - leg["x"])
            into *= eased(shape["leg_thick"] * 1.7, shape["leg_thick"], off)
            if into >= 1.0:
                return {f"{name}Upper{side}": 1.0}
            return {"Body": 1.0 - into, f"{name}Upper{side}": into} if into > 0.0 else {"Body": 1.0}
        return {"Body": 1.0}
    if point.z < shape["legs_under"]:
        side = "R" if point.x > 0 else "L"
        share = eased(shape["legs_under"], shape["legs_under"] - band, point.z)
        return {"Body": 1.0 - share, "Leg" + side: share}
    along, off = along_neck(point)
    # nothing of the body reaches over the head, however far off the line the crown of it is
    crown = point.z > shape["head"][1] and point.y > shape["middle"][0]
    base = band * BASE_BAND
    near = 1.0 if crown else eased(shape["neck_thick"] * NECK_FADES, shape["neck_thick"], off)
    near *= eased(shape["neck"][1] - base * 1.5, shape["neck"][1] - base * 0.5, point.z)
    if near <= 0.0:
        return {"Body": 1.0}
    weights, before = {"Body": 1.0}, "Body"
    for name, start in zip(("Neck1", "Neck2", "Head"), NECK_STARTS):
        wide = base if name == "Neck1" else band
        share = eased(-wide, wide, along - start)
        if share <= 0.0:
            break
        weights = {before: 1.0 - share, name: share} if share < 1.0 else {name: 1.0}
        before = name
    return weights if weights == {"Body": 1.0} else fading(weights, near)


# how much wider the neck blends with the body at its base than at its other joints, and how far off its line, as
# a share of its thickness, the body's points still follow it a little
BASE_BAND = 2.5
NECK_FADES = 1.7
NECK_LINE = [] if quadruped else [Vector((0.0, *shape[name])) for name in ("neck", "middle", "head", "nose")]
# how far along the neck each of its bones begins
NECK_STARTS = [sum((b - a).length for a, b in zip(NECK_LINE[:index], NECK_LINE[1:index + 1])) for index in range(3)]


def smoothed_at_base(weighted, base, radius, first):
    """Smooths the share of the neck's first bone `first` over the mesh round the neck's base, `radius` about `base`,
    a few times over: the points of the breast and back there follow the neck down a little, the neck's lowest
    follow the body, and no step opens where the two meet."""
    places = {}
    for vertex in body_mesh.data.vertices:
        places.setdefault(tuple(round(c, 4) for c in vertex.co), []).append(vertex.index)
    place_of = {index: key for key, indices in places.items() for index in indices}
    beside = {key: set() for key in places}
    for edge in body_mesh.data.edges:
        one, other = (place_of[index] for index in edge.vertices)
        if one != other:
            beside[one].add(other)
            beside[other].add(one)
    only = {"Body", first}
    share = {key: weighted[indices[0]].get(first, 0.0) if set(weighted[indices[0]]) <= only else None
             for key, indices in places.items()}
    near = [key for key in places if share[key] is not None and (Vector(key) - base).length < radius]
    for _ in range(4):
        new = {}
        for key in near:
            others = [share[other] for other in beside[key] if share[other] is not None]
            new[key] = (share[key] + sum(others) / len(others)) / 2 if others else share[key]
        share.update(new)
    for key in near:
        for index in places[key]:
            weighted[index] = {"Body": 1.0 - share[key], first: share[key]}


def fading(weights, near):
    """`weights` of the neck's bones, faded towards the body's as `near` goes from 1 to 0: a neck whose points stop
    all at once where it meets the body shows a notch there as it bends down. A point keeps to two bones."""
    if near >= 1.0:
        return weights
    name, weight = max(((name, weight) for name, weight in weights.items() if name != "Body"),
                       key=lambda item: item[1])
    kept = (weight if "Body" in weights else 1.0) * near
    return {"Body": 1.0 - kept, name: kept}


def along_neck(point):
    """How far along the neck's line, from its base to the bill, the line's nearest point to `point` is, and how far
    off it `point` lies (sideways and in the side view): a swan's neck bends back over itself, so height or length
    alone would give the bend to the body."""
    best, travelled = (0.0, 1e9), 0.0
    for index, (start, end) in enumerate(zip(NECK_LINE, NECK_LINE[1:])):
        segment = end - start
        share = (point - start).dot(segment) / segment.length_squared
        low = -10.0 if index == 0 else 0.0
        high = 10.0 if index == len(NECK_LINE) - 2 else 1.0
        share = min(high, max(low, share))
        off = (point - (start + segment * min(1.0, max(0.0, share)))).length
        if off < best[1]:
            best = (travelled + segment.length * share, off)
        travelled += segment.length
    return best


weighted = {vertex.index: point_weights(vertex.co) for vertex in body_mesh.data.vertices}
if not quadruped:
    smoothed_at_base(weighted, at(shape["neck"]), shape["neck_thick"] * 2.5, "Neck1")
for vertex in body_mesh.data.vertices:
    for name, weight in weighted[vertex.index].items():
        if weight > 1e-4:
            groups[name].add([vertex.index], weight, "REPLACE")
body_mesh.parent = skeleton
body_mesh.modifiers.new("skeleton", "ARMATURE").object = skeleton

rest = {item.name: item.matrix_local.to_quaternion() for item in skeleton_data.bones}
heads = {item.name: item.head_local.copy() for item in skeleton_data.bones}
skin = Skin(body_mesh, weighted, skeleton_data.bones)


# ---- poses
class Pose:
    """Turns of bones about the animal's own axes (x right, y forward, z up), each carried by its parent, and
    where the body and legs are moved."""

    def __init__(self):
        self.turns = {}
        self.moves = {}

    def copy(self):
        made = Pose()
        made.turns, made.moves = dict(self.turns), dict(self.moves)
        return made

    def turn(self, name, pitch=0.0, yaw=0.0, roll=0.0):
        """`pitch` raises the front end, `yaw` turns to the left, `roll` puts the right side down; radians."""
        whole = self.turns.get(name, Quaternion())
        whole = Quaternion(Z, yaw) @ Quaternion(X, pitch) @ Quaternion(Y, roll) @ whole
        self.turns[name] = whole

    def move(self, name, by):
        self.moves[name] = self.moves.get(name, Vector()) + by


def apply(pose, frame):
    for item in skeleton.pose.bones:
        name = item.name
        turn = pose.turns.get(name, Quaternion())
        item.rotation_quaternion = rest[name].inverted() @ turn @ rest[name]
        item.location = rest[name].inverted() @ pose.moves.get(name, Vector())
        item.keyframe_insert("rotation_quaternion", frame=frame)
        item.keyframe_insert("location", frame=frame)


def smooth(value):
    value = min(1.0, max(0.0, value))
    return value * value * (3.0 - 2.0 * value)


def bump(phase, start, length):
    """0 outside [start, start + length] of a loop's phase, a smooth hill of height 1 inside."""
    share = (phase - start) % 1.0 / length
    return math.sin(math.pi * share) ** 2 if 0.0 <= share <= 1.0 else 0.0


def held(phase, up, top, down, end):
    """0 to 1 from `up` to `top`, 1 until `down`, back to 0 by `end`, over a loop's phase."""
    if phase < up or phase > end:
        return 0.0
    if phase < top:
        return smooth((phase - up) / (top - up))
    if phase < down:
        return 1.0
    return 1.0 - smooth((phase - down) / (end - down))


# ---- quadrupeds
def angle_of(start, end):
    return math.atan2(end[1] - start[1], end[0] - start[0])


def leg_ik(pose, pair, side, body_down, body_pitch, foot_y, foot_z, hip_forward=0.0, folded=0.0):
    """Bends a leg so its hoof is at (foot_y, foot_z) with the body `body_down` lower than at rest and pitched
    `body_pitch`: the upper bone and the knee by the law of cosines, the knee of a front leg forward and of a
    hind leg back. `hip_forward` moves the leg's top along the body; the hoof is flat on the ground, or `folded` (0 to
    1) in line with the leg."""
    leg = shape[pair]
    name = pair.capitalize()
    middle = heads["Body"]
    hip_y, hip_z = leg["hip"]
    # the hip goes with the body: down, and round its middle by its pitch
    dy, dz = hip_y + hip_forward - middle.y, hip_z - middle.z
    hip = (
        middle.y + dy * math.cos(body_pitch) - dz * math.sin(body_pitch),
        middle.z - body_down + dy * math.sin(body_pitch) + dz * math.cos(body_pitch),
    )
    pose.move(f"{name}Upper{side}", Vector((0.0, hip_forward, 0.0)))
    upper_length = math.dist(leg["hip"], leg["knee"])
    lower_length = math.dist(leg["knee"], leg["hoof"])
    reach = math.dist(hip, (foot_y, foot_z))
    # a scan's legs stand all but straight: rather than sink the whole body, a leg too short for a step is drawn
    # out by what it lacks, as a shoulder blade gives in the animal, so a planted hoof stays where it is put
    short = max(0.0, reach - (upper_length + lower_length - 1e-4))
    if short > 0.0:
        away = Vector((0.0, foot_y - hip[0], foot_z - hip[1])).normalized()
        pose.move(f"{name}Lower{side}", Quaternion(X, -body_pitch) @ (away * short))
    reach = min(upper_length + lower_length - 1e-4, max(abs(upper_length - lower_length) + 0.02, reach))
    towards = math.atan2(foot_z - hip[1], foot_y - hip[0])
    inner = math.acos(max(-1.0, min(1.0, (upper_length**2 + reach**2 - lower_length**2) / (2 * upper_length * reach))))
    upper = towards + (inner if pair == "front" else -inner)
    knee = (hip[0] + upper_length * math.cos(upper), hip[1] + upper_length * math.sin(upper))
    lower = math.atan2(foot_z - knee[1], foot_y - knee[0])
    upper_turn = upper - angle_of(leg["hip"], leg["knee"]) - body_pitch
    lower_turn = lower - angle_of(leg["knee"], leg["hoof"]) - body_pitch - upper_turn
    pose.turn(f"{name}Upper{side}", pitch=upper_turn)
    pose.turn(f"{name}Lower{side}", pitch=lower_turn)
    # the hoof stays flat on the ground however the leg leans
    if "hoof_tall" in shape:
        pose.turn(f"{name}Foot{side}", pitch=(-body_pitch - upper_turn - lower_turn) * (1.0 - folded))


def stand_legs(pose, body_down=0.0, body_pitch=0.0):
    for pair, side, _ in LEGS:
        leg = shape[pair]
        leg_ik(pose, pair, side, body_down, body_pitch, leg["hoof"][0], 0.0)


# a lateral walk: each foot a quarter of a stride after the one before
WALK_ORDER = {("hind", "L"): 0.0, ("front", "L"): 0.25, ("hind", "R"): 0.5, ("front", "R"): 0.75}
DUTY = 0.66


def foot_in_stride(phase, stride, duty, lift):
    """Where a foot is, forward of where it stands at rest and over the ground, `phase` of its own stride: on the
    ground it goes back `stride * duty` in that share of the time, so with the body going on `stride` in a whole
    stride it stays where it is."""
    reach = stride * duty / 2
    if phase < duty:
        return reach - stride * phase, 0.0
    swung = (phase - duty) / (1.0 - duty)
    return -reach + 2 * reach * smooth(swung), lift * math.sin(math.pi * swung)


def crouch(stride):
    """How far the body must go down for the legs to reach both ends of a stride."""
    needed = 0.0
    for pair in ("front", "hind"):
        leg = shape[pair]
        length = math.dist(leg["hip"], leg["knee"]) + math.dist(leg["knee"], leg["hoof"])
        for end in (-stride * DUTY / 2, stride * DUTY / 2):
            across = abs(leg["hoof"][0] + end - leg["hip"][0])
            reachable = math.sqrt(max(length**2 * 0.985 - across**2, 0.0))
            needed = max(needed, leg["hip"][1] - reachable)
    return needed


def walk_legs(pose, phase, stride, lift, body_down, body_pitch=0.0):
    for pair, side, _ in LEGS:
        forward, up = foot_in_stride((phase - WALK_ORDER[(pair, side)]) % 1.0, stride, DUTY, lift)
        leg_ik(pose, pair, side, body_down, body_pitch, shape[pair]["hoof"][0] + forward, up)


def neck_down():
    """The neck's and the head's pitch that put the nose near the ground with the front dipped: the neck turned
    down as far as brings the muzzle there, never more than it turns (`neck_most`), the head turned back a little
    against it so the muzzle reaches forward; with `neck_stretch` the neck also reaches forward and down, as a
    grazing neck is longer than a standing one and the scans' necks are short."""
    neck = Vector((0.0, shape["neck"][0], shape["neck"][1]))
    head = Vector((0.0, shape["head"][0], shape["head"][1]))
    nose = Vector((0.0, shape["nose"][0], shape["nose"][1]))
    pivot = heads["Body"]
    dip = Quaternion(X, -math.radians(shape["graze_dip"]))

    def pitches(angle):
        return -angle, angle * 0.25

    def nose_height(angle):
        neck_pitch, head_pitch = pitches(angle)
        first = Quaternion(X, neck_pitch)
        turned_head = neck + first @ (head - neck)
        turned_nose = turned_head + (first @ Quaternion(X, head_pitch)) @ (nose - head)
        stretch = Vector((0.0, *shape["neck_stretch"]))
        return (pivot + dip @ (turned_nose + stretch - pivot)).z

    steps = [math.radians(step) for step in range(0, int(shape["neck_most"]) + 1)]
    best = min(steps, key=lambda angle: abs(nose_height(angle) - shape["nose_down"]))
    return pitches(best)


def graze_head(pose, phase=0.0, nibble=True):
    neck_pitch, head_pitch = neck_down()
    pose.move("Neck", Vector((0.0, *shape["neck_stretch"])))
    pose.turn("Neck", pitch=neck_pitch, yaw=math.radians(9.0) * math.sin(TAU * phase))
    nibbling = math.radians(5.0) * math.sin(TAU * phase * 9.0) * (1.0 if nibble else 0.0)
    pose.turn("Head", pitch=head_pitch + nibbling, yaw=math.radians(6.0) * math.sin(TAU * (phase * 2.0 + 0.3)))


def ears_and_tail(pose, phase, ear_at=(0.31, 0.74), tail_at=(0.12, 0.6)):
    for index, side in enumerate(("L", "R")):
        flick = bump(phase, ear_at[index], 0.06)
        pose.turn("Ear" + side, roll=(-0.6 if side == "L" else 0.6) * flick, yaw=0.3 * flick)
    swish = bump(phase, tail_at[0], 0.14) + bump(phase, tail_at[1], 0.14)
    pose.turn("Tail", yaw=math.radians(30.0) * swish * math.sin(TAU * phase * 14.0))


def quadruped_clips():
    stride_walk, stride_graze = shape["stride_walk"], shape["stride_graze"]
    down_walk, down_graze = crouch(stride_walk), crouch(stride_graze)

    def breathing(pose, seconds):
        pose.move("Body", Vector((0.0, 0.0, 0.004 * math.sin(TAU * seconds / 3.0))))

    def stand(phase, seconds):
        pose = Pose()
        stand_legs(pose)
        breathing(pose, seconds)
        pose.turn("Head", yaw=math.radians(7.0) * math.sin(TAU * phase), pitch=math.radians(2.0) * math.sin(TAU * phase * 2))
        ears_and_tail(pose, phase)
        return pose

    def walk(phase, seconds):
        pose = Pose()
        pose.move("Body", Vector((0.0, 0.0, -down_walk + 0.012 * math.cos(TAU * phase * 2))))
        walk_legs(pose, phase, stride_walk, 0.09 * stride_walk, down_walk - 0.012 * math.cos(TAU * phase * 2))
        nod = math.radians(5.0) * math.sin(TAU * (phase * 2 + 0.15))
        pose.turn("Neck", pitch=nod)
        pose.turn("Head", pitch=-nod * 0.6)
        pose.turn("Tail", yaw=math.radians(8.0) * math.sin(TAU * phase))
        return pose

    dip = math.radians(shape["graze_dip"])

    def graze(phase, seconds):
        pose = Pose()
        pose.turn("Body", pitch=-dip)
        # one front foot a short step ahead of the other, as a grazing animal stands
        for pair, side, _ in LEGS:
            forward = shape["graze_step"] * (1.0 if side == "L" else -0.3) if pair == "front" else 0.0
            leg_ik(pose, pair, side, 0.0, -dip, shape[pair]["hoof"][0] + forward, 0.0)
        breathing(pose, seconds)
        graze_head(pose, phase)
        ears_and_tail(pose, phase)
        return pose

    def graze_walk(phase, seconds):
        pose = Pose()
        pose.move("Body", Vector((0.0, 0.0, -down_graze)))
        pose.turn("Body", pitch=-dip)
        walk_legs(pose, phase, stride_graze, 0.12 * stride_graze, down_graze, -dip)
        neck_pitch, head_pitch = neck_down()
        pose.move("Neck", Vector((0.0, *shape["neck_stretch"])))
        pose.turn("Neck", pitch=neck_pitch, yaw=math.radians(6.0) * math.sin(TAU * phase))
        pose.turn("Head", pitch=head_pitch + math.radians(3.0) * math.sin(TAU * phase * 3))
        return pose

    def look(phase, seconds):
        pose = Pose()
        stand_legs(pose)
        breathing(pose, seconds)
        side = held(phase, 0.08, 0.18, 0.35, 0.45) - held(phase, 0.52, 0.64, 0.82, 0.92)
        pose.turn("Neck", pitch=math.radians(14.0), yaw=math.radians(16.0) * side)
        pose.turn("Head", pitch=math.radians(-6.0), yaw=math.radians(28.0) * side)
        for side_name in ("L", "R"):
            pose.turn("Ear" + side_name, roll=(-0.25 if side_name == "L" else 0.25))
        ears_and_tail(pose, phase, (0.3, 0.7), (0.05, 0.55))
        return pose

    def lying(share, seconds=0.0, phase=0.0, chew=0.0):
        """`share` of the way down: the front first, onto its wrists, then the hind end; getting up is the same
        backwards. It lies on its breast and belly, the legs folded beside them: a forefoot back under the elbow, a hind
        foot forward along the flank with the hock by the tail."""
        pose = Pose()
        lies = shape["lies"]
        front = smooth(share / 0.65)
        hind = smooth((share - 0.35) / 0.65)
        wheelbase = shape["front"]["hip"][0] - shape["hind"]["hip"][0]
        pitch = math.atan((hind - front) * lies["down"] * 0.8 / wheelbase)
        down = lies["down"] * (front + hind) / 2
        pose.move("Body", Vector((0.0, 0.0, -down)))
        pose.turn("Body", pitch=pitch)
        for pair, side, sign in LEGS:
            sunk = front if pair == "front" else hind
            hip_forward, foot_forward = (far * sunk for far in lies[pair])
            name, out = pair.capitalize(), sign * lies["out"][pair == "hind"] * sunk
            leg = [f"{name}Upper{side}", f"{name}Lower{side}"] + ([f"{name}Foot{side}"] if "hoof_tall" in shape else [])

            def folded(raised, foot_raised):
                trial = pose.copy()
                leg_ik(trial, pair, side, down, pitch, shape[pair]["hoof"][0] + foot_forward, foot_raised, hip_forward, sunk)
                trial.move(f"{name}Upper{side}", Vector((out, 0.0, raised)))
                return trial

            pose = skin.settled(folded, leg[:-1], leg[-1:], sunk)
        # it breathes, and what it lies on goes with it: legs laid down anew in every frame would tremble
        pose.move("Body", Vector((0.0, 0.0, 0.004 * math.sin(TAU * seconds / 3.2))))
        # the head up over the lying body, chewing the cud from side to side
        pose.turn("Neck", pitch=math.radians(9.0) * hind - pitch * 0.5)
        pose.turn("Head", pitch=math.radians(-6.0) * hind + math.radians(2.5) * chew * math.sin(TAU * phase * 8),
                  yaw=math.radians(5.0) * chew * math.sin(TAU * phase * 4))
        ears_and_tail(pose, phase, (0.2, 0.71), (0.4, 0.8))
        # a long tail lies down behind it and to one side, and goes there as the hind end comes down
        aside = Vector((-0.6, 0.8, 0.0))
        pose.turns["Tail"] = Quaternion(aside, lies["tail"] * hind) @ pose.turns.get("Tail", Quaternion())
        skin.turned_clear(pose, "Tail", aside)
        return pose

    return [
        ("Stand", 6.0, stand),
        ("Walk", 1.0, walk),
        ("Graze", 4.0, graze),
        ("GrazeWalk", 1.0, graze_walk),
        ("Look", 8.0, look),
        ("LieDown", 3.0, lambda phase, seconds: lying(phase)),
        ("Lie", 4.0, lambda phase, seconds: lying(1.0, seconds, phase, 1.0)),
    ]


# ---- birds
def bird_legs(pose, body_down, forward_of, lift_of, body_pitch=0.0):
    """The legs swung so each foot is `forward_of(side)` ahead of where it stands and `lift_of(side)` over the
    ground, the leg bone moved down or up as its swing shortens it, under a body moved down by `body_down` and
    pitched `body_pitch` about its middle."""
    hip_y, hip_z = shape["hip"]
    foot_y = shape["foot"][0]
    length = math.dist(shape["hip"], shape["foot"])
    rest_angle = math.asin((foot_y - hip_y) / length)
    # the hip goes with the body round its middle
    dy, dz = hip_y, hip_z - shape["waterline"]
    swung_y = dy * math.cos(body_pitch) - dz * math.sin(body_pitch)
    swung_z = shape["waterline"] - body_down + dy * math.sin(body_pitch) + dz * math.cos(body_pitch)
    for side in ("L", "R"):
        reach = max(-0.8, min(0.8, (foot_y - swung_y + forward_of(side)) / length))
        angle = math.asin(reach)
        pose.turn("Leg" + side, pitch=angle - rest_angle - body_pitch)
        # z of the foot: hip + move - length * cos(angle), at the ground plus its lift
        move = lift_of(side) + length * math.cos(angle) - swung_z
        # the move is the bone's own, carried by the body's pitch: turned back so it stays straight down
        pose.move("Leg" + side, Quaternion(X, -body_pitch) @ Vector((0.0, 0.0, move)))


def bird_nose_down():
    """The pitches of the neck's two bones and the head's that put the bill near the ground with the body tipped
    forward (`graze_dip`), the neck turned no further than it goes (`neck_most`)."""
    pivot = Vector((0.0, 0.0, shape["waterline"]))
    neck_at, middle, head, nose = (Vector((0.0, *shape[name])) for name in ("neck", "middle", "head", "nose"))
    dip = Quaternion(X, -math.radians(shape["graze_dip"]))

    def pitches(angle):
        return -angle * 0.55, -angle * 0.45, angle * 0.45

    def nose_height(angle):
        first_pitch, second_pitch, head_pitch = pitches(angle)
        first = Quaternion(X, first_pitch)
        second = first @ Quaternion(X, second_pitch)
        third = second @ Quaternion(X, head_pitch)
        point = neck_at + first @ (middle - neck_at) + second @ (head - middle) + third @ (nose - head)
        return (pivot + dip @ (point - pivot)).z

    steps = [math.radians(step) for step in range(0, int(shape["neck_most"]) + 1)]
    best = min(steps, key=lambda angle: abs(nose_height(angle) - shape["nose_down"]))
    return pitches(best)


def neck(pose, first_pitch=0.0, second_pitch=0.0, head_pitch=0.0, first_yaw=0.0, second_yaw=0.0, head_yaw=0.0):
    pose.turn("Neck1", pitch=first_pitch, yaw=first_yaw)
    pose.turn("Neck2", pitch=second_pitch, yaw=second_yaw)
    pose.turn("Head", pitch=head_pitch, yaw=head_yaw)


def bird_clips():
    duty = 0.62
    stride_walk, stride_graze = shape["stride_walk"], shape["stride_graze"]
    hip_length = math.dist(shape["hip"], shape["foot"])
    sit = shape["legs_under"] - 0.02

    def legs_still(pose, down=0.0):
        bird_legs(pose, down, lambda side: 0.0, lambda side: 0.0)

    def legs_walking(pose, phase, stride, down, body_pitch=0.0):
        steps = {"L": foot_in_stride(phase % 1.0, stride, duty, 0.3 * stride),
                 "R": foot_in_stride((phase + 0.5) % 1.0, stride, duty, 0.3 * stride)}
        bird_legs(pose, down, lambda side: steps[side][0], lambda side: steps[side][1], body_pitch)

    def crouched(stride):
        return hip_length - math.sqrt(max(hip_length**2 - (stride * duty / 2) ** 2, 0.0)) + 0.004

    def tail_wag(pose, phase, start):
        wag = bump(phase, start, 0.16)
        pose.turn("Tail", yaw=math.radians(22.0) * wag * math.sin(TAU * phase * 18.0))

    def stand(phase, seconds):
        pose = Pose()
        legs_still(pose)
        side = held(phase, 0.1, 0.18, 0.34, 0.42) - held(phase, 0.55, 0.63, 0.82, 0.9)
        neck(pose, head_yaw=math.radians(30.0) * side, second_yaw=math.radians(10.0) * side)
        tail_wag(pose, phase, 0.7)
        return pose

    def walk(phase, seconds):
        down = crouched(stride_walk)
        pose = Pose()
        pose.move("Body", Vector((0.0, 0.0, -down)))
        pose.turn("Body", roll=math.radians(6.0) * math.sin(TAU * phase))
        legs_walking(pose, phase, stride_walk, down)
        bob = math.radians(7.0) * math.sin(TAU * phase * 2)
        neck(pose, first_pitch=bob, second_pitch=-bob * 0.5, head_pitch=-bob * 0.5)
        return pose

    dip = math.radians(shape.get("graze_dip", 0.0))

    def graze(phase, seconds):
        pose = Pose()
        pose.turn("Body", pitch=-dip)
        bird_legs(pose, 0.0, lambda side: 0.0, lambda side: 0.0, -dip)
        first, second, head = bird_nose_down()
        pluck = math.radians(7.0) * math.sin(TAU * phase * 7.0)
        sweep = math.sin(TAU * phase)
        neck(pose, first, second + pluck, head, first_yaw=math.radians(12.0) * sweep, head_yaw=math.radians(8.0) * sweep)
        tail_wag(pose, phase, 0.4)
        return pose

    def graze_walk(phase, seconds):
        down = crouched(stride_graze)
        pose = Pose()
        pose.move("Body", Vector((0.0, 0.0, -down)))
        pose.turn("Body", pitch=-dip, roll=math.radians(3.0) * math.sin(TAU * phase))
        legs_walking(pose, phase, stride_graze, down, -dip)
        first, second, head = bird_nose_down()
        neck(pose, first, second + math.radians(5.0) * math.sin(TAU * phase * 2), head)
        return pose

    def look(phase, seconds):
        pose = Pose()
        legs_still(pose)
        side = held(phase, 0.1, 0.2, 0.36, 0.44) - held(phase, 0.54, 0.64, 0.8, 0.9)
        neck(pose, first_pitch=math.radians(12.0), second_pitch=math.radians(6.0), head_pitch=math.radians(-14.0),
             second_yaw=math.radians(18.0) * side, head_yaw=math.radians(45.0) * side)
        return pose

    def lie_down(phase, seconds):
        share = smooth(phase)
        pose = Pose()
        down = sit * share
        pose.move("Body", Vector((0.0, 0.0, -down)))
        legs_still(pose, down)
        neck(pose, first_pitch=math.radians(-8.0) * share, second_pitch=math.radians(-6.0) * share)
        return pose

    def lie(phase, seconds):
        pose = lie_down(1.0, seconds)
        pose.move("Body", Vector((0.0, 0.0, 0.004 * math.sin(TAU * phase))))
        side = held(phase, 0.3, 0.4, 0.6, 0.7)
        neck(pose, head_yaw=math.radians(25.0) * side)
        return pose

    def swim(phase, seconds):
        pose = Pose()
        legs_still(pose)
        push = math.sin(TAU * phase * 2)
        pose.move("Body", Vector((0.0, 0.0, 0.006 * push)))
        pose.turn("Body", pitch=math.radians(1.6) * math.cos(TAU * phase * 2), roll=math.radians(1.5) * math.sin(TAU * phase))
        neck(pose, first_pitch=math.radians(-3.0) * push, head_pitch=math.radians(3.0) * push)
        pose.turn("Tail", yaw=math.radians(6.0) * math.sin(TAU * phase))
        return pose

    def float_still(phase, seconds):
        pose = Pose()
        legs_still(pose)
        pose.move("Body", Vector((0.0, 0.0, 0.004 * math.sin(TAU * phase * 2))))
        side = held(phase, 0.08, 0.16, 0.32, 0.42) - held(phase, 0.52, 0.6, 0.8, 0.9)
        neck(pose, head_yaw=math.radians(35.0) * side, second_yaw=math.radians(12.0) * side,
             head_pitch=math.radians(4.0) * math.sin(TAU * phase))
        tail_wag(pose, phase, 0.44)
        return pose

    def dabble(phase, seconds):
        pose = Pose()
        legs_still(pose)
        under = held(phase, 0.02, 0.2, 0.74, 0.94)
        wiggle = math.sin(TAU * phase * 7.0) * held(phase, 0.2, 0.28, 0.66, 0.74)
        if shape["dip"] == "up-end":
            # tipped up: head and breast under, the tail in the air, paddling to stay there
            pose.turn("Body", pitch=math.radians(-72.0) * under, roll=math.radians(5.0) * wiggle)
            neck(pose, first_pitch=math.radians(-25.0) * under, second_pitch=math.radians(-20.0) * under,
                 head_pitch=math.radians(10.0) * under)
        else:
            pose.turn("Body", pitch=math.radians(-18.0) * under)
            neck(pose, first_pitch=math.radians(-62.0) * under, second_pitch=math.radians(-48.0) * under,
                 head_pitch=math.radians(30.0) * under, head_yaw=math.radians(12.0) * wiggle)
        pose.turn("Tail", yaw=math.radians(25.0) * wiggle, pitch=math.radians(8.0) * under)
        return pose

    def preen(phase, seconds):
        pose = Pose()
        legs_still(pose)
        nibble = math.sin(TAU * phase * 11.0)
        back = held(phase, 0.0, 0.14, 0.86, 1.0)
        # back over the shoulder and the bill down into the feathers
        neck(pose, first_pitch=math.radians(28.0) * back, second_pitch=math.radians(48.0) * back,
             head_pitch=(math.radians(-118.0) + math.radians(10.0) * nibble) * back,
             first_yaw=math.radians(14.0) * back,
             head_yaw=(math.radians(22.0) + math.radians(14.0) * math.sin(TAU * phase * 3.0)) * back)
        tail_wag(pose, phase, 0.8)
        return pose

    def sleep(phase, seconds):
        pose = Pose()
        legs_still(pose)
        breath = 0.004 * math.sin(TAU * phase * 2)
        pose.move("Body", Vector((0.0, 0.0, breath)))
        # the neck laid back along the back, the bill tucked in under the wing's edge
        neck(pose, first_pitch=math.radians(38.0), second_pitch=math.radians(72.0), head_pitch=math.radians(-132.0),
             first_yaw=math.radians(16.0), head_yaw=math.radians(30.0))
        return pose

    return [
        ("Stand", 6.0, stand),
        ("Walk", 1.0, walk),
        ("Graze", 4.0, graze),
        ("GrazeWalk", 1.0, graze_walk),
        ("Look", 8.0, look),
        ("LieDown", 2.0, lie_down),
        ("Lie", 6.0, lie),
        ("Swim", 1.6, swim),
        ("Float", 8.0, float_still),
        ("Dabble", 4.0, dabble),
        ("Preen", 6.0, preen),
        ("Sleep", 6.0, sleep),
    ]


skeleton.animation_data_create()
for item in skeleton.pose.bones:
    item.rotation_mode = "QUATERNION"
for name, seconds, pose_at in quadruped_clips() if quadruped else bird_clips():
    frames = round(seconds * FRAMES_A_SECOND)
    action = bpy.data.actions.new(name)
    skeleton.animation_data.action = action
    for frame in range(frames + 1):
        apply(pose_at(frame / frames, frame / FRAMES_A_SECOND), frame)
    track = skeleton.animation_data.nla_tracks.new()
    track.name = name
    track.strips.new(name, 0, action).name = name
    track.mute = True
    skeleton.animation_data.action = None
for item in skeleton.pose.bones:
    item.rotation_quaternion = Quaternion()
    item.location = (0.0, 0.0, 0.0)

skeleton["stride_walk"] = shape["stride_walk"]
skeleton["stride_graze"] = shape["stride_graze"]
skeleton["waterline"] = shape.get("waterline", 0.0)

followed = max(sum(1 for group in vertex.groups if group.weight > 0.0) for vertex in body_mesh.data.vertices)
triangles = sum(len(polygon.vertices) - 2 for polygon in body_mesh.data.polygons)
print(f"{species}: {triangles} triangles, a point follows at most {followed} bones")

bpy.ops.export_scene.gltf(
    filepath=target,
    export_format="GLB",
    export_image_format="AUTO",
    export_normals=True,
    export_texcoords=True,
    export_materials="EXPORT",
    export_skins=True,
    export_animations=True,
    export_animation_mode="NLA_TRACKS",
    export_force_sampling=True,
    export_optimize_animation_size=False,
    export_extras=True,
)
