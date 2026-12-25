"""Give the light models of the wild animals (heron, stork, hare, fox, roe deer, grey seal) their skeletons and
loops, for the map app's animals.

Run with Blender, headless, on a model `optimize-model.py` made light (onto a shape of `animal-shape.py`, the
seal without one):

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/rig-wild.py -- <light.glb> <output.glb> <species> [<triangles>]

The model that comes out is as `rig-animal.py`'s: at its real size (`animal_align.SIZES`), facing glTF's -Z,
its feet at height 0, its loops as clips, and `stride_walk`, `stride_graze` and `waterline` as extras of the
skeleton's node. Each kind of body has its own skeleton:

- **a quadruped** (hare, fox, roe deer): legs of three bones, upper, lower and a foot that stays level while the
  others bend, so a paw stays flat on the ground;
- **a wader** (heron, stork): the same legs, two of them, with the ankle bent backwards, and a neck of two bones;
- **a seal**: no legs; a body that bends at its middle and chest, a neck, a head, the fore flippers and the tail
  flippers.

Every joint is (y, z) in metres of the aligned model, read off side views of it: y forward, z up. A foot on the
ground goes back under the body as fast as the body goes on, so it does not slide.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from animal_align import align  # noqa: E402

arguments = sys.argv[sys.argv.index("--") + 1 :]
source, target, species = arguments[0], arguments[1], arguments[2]
far_triangles = int(arguments[3]) if len(arguments) > 3 else None

FRAMES_A_SECOND = 30
X, Y, Z = Vector((1.0, 0.0, 0.0)), Vector((0.0, 1.0, 0.0)), Vector((0.0, 0.0, 1.0))
TAU = 2.0 * math.pi

# A leg's joints from the hip out: hip, knee, ankle, toe. `bend` is +1 where the knee (the middle joint) points
# forward and -1 where it points back. `x` is how far the leg stands off the middle. The gait: when in a stride
# each leg comes down (`order`), the share of it on the ground (`duty`), how high a foot is lifted (`lift`), how
# far the whole body goes up and down (`bounce`).
QUADRUPEDS = {
    "hare": {
        "neck": (0.07, 0.25), "head": (0.11, 0.34), "nose": (0.215, 0.32), "band": 0.02, "neck_thick": 0.075,
        "tail": (-0.17, 0.07), "tail_from": -0.17, "ear_x": 0.015, "ear_z": 0.37,
        "front": {"hip": (0.06, 0.20), "knee": (0.035, 0.11), "ankle": (0.062, 0.028), "toe": (0.095, 0.01),
                  "x": 0.035, "bend": -1.0, "under": 0.17},
        "hind": {"hip": (-0.11, 0.16), "knee": (-0.015, 0.11), "ankle": (-0.11, 0.035), "toe": (0.0, 0.01),
                 "x": 0.06, "bend": 1.0, "under": 0.20},
        "stride_walk": 0.55, "stride_graze": 0.16, "duty": 0.3, "duty_graze": 0.5,
        # a half-bound: the hind feet come down and push off together, the forefeet land one after the other
        "order": {("hind", "L"): 0.0, ("hind", "R"): 0.0, ("front", "L"): 0.45, ("front", "R"): 0.57},
        "lift": 0.09, "bounce": 0.07, "graze_dip": 24.0, "neck_most": 70.0, "nose_down": 0.04,
        "neck_stretch": (0.01, -0.015), "stand": "sitting",
    },
    "fox": {
        "neck": (0.22, 0.40), "head": (0.34, 0.49), "nose": (0.52, 0.41), "band": 0.035, "neck_thick": 0.12,
        "tail": (-0.25, 0.39), "tail_from": -0.26, "ear_x": 0.045, "ear_z": 0.52,
        "front": {"hip": (0.14, 0.31), "knee": (0.105, 0.155), "ankle": (0.125, 0.035), "toe": (0.17, 0.012),
                  "x": 0.065, "bend": -1.0, "under": 0.27},
        "hind": {"hip": (-0.19, 0.33), "knee": (-0.255, 0.14), "ankle": (-0.23, 0.035), "toe": (-0.19, 0.012),
                 "x": 0.065, "bend": -1.0, "under": 0.29},
        # a trot: the legs in diagonal pairs
        "stride_walk": 0.56, "stride_graze": 0.22, "duty": 0.45, "duty_graze": 0.7,
        "order": {("hind", "L"): 0.0, ("front", "R"): 0.0, ("hind", "R"): 0.5, ("front", "L"): 0.5},
        "lift": 0.055, "bounce": 0.012, "graze_dip": 14.0, "neck_most": 75.0, "nose_down": 0.09,
        "neck_stretch": (0.02, -0.02), "stand": "standing",
    },
    "roe-deer": {
        "neck": (0.17, 0.60), "head": (0.255, 0.83), "nose": (0.43, 0.79), "band": 0.045, "neck_thick": 0.13,
        "tail": (-0.40, 0.55), "tail_from": -0.41, "ear_x": 0.055, "ear_z": 0.91,
        "front": {"hip": (0.075, 0.48), "knee": (0.055, 0.25), "ankle": (0.055, 0.045), "toe": (0.095, 0.012),
                  "x": 0.065, "bend": -1.0, "under": 0.40},
        "hind": {"hip": (-0.31, 0.50), "knee": (-0.40, 0.29), "ankle": (-0.375, 0.05), "toe": (-0.33, 0.012),
                 "x": 0.065, "bend": -1.0, "under": 0.43},
        # a lateral walk: each foot a quarter of a stride after the one before
        "stride_walk": 0.64, "stride_graze": 0.30, "duty": 0.64, "duty_graze": 0.7,
        "order": {("hind", "L"): 0.0, ("front", "L"): 0.25, ("hind", "R"): 0.5, ("front", "R"): 0.75},
        "lift": 0.10, "bounce": 0.012, "graze_dip": 16.0, "neck_most": 120.0, "nose_down": 0.07,
        "neck_stretch": (0.03, -0.04), "stand": "standing",
    },
}

WADERS = {
    "heron": {
        "neck": (0.075, 0.66), "middle": (0.105, 0.755), "head": (0.025, 0.855), "nose": (0.32, 0.785),
        "band": 0.028, "neck_thick": 0.07, "tail": (-0.26, 0.34), "tail_from": -0.29, "centre": 0.50,
        "leg": {"hip": (-0.10, 0.37), "knee": (-0.145, 0.235), "ankle": (-0.145, 0.028), "toe": (-0.07, 0.008),
                "x": 0.06, "bend": -1.0, "under": 0.36},
        "stride_walk": 0.34, "stride_graze": 0.24, "duty": 0.68, "duty_graze": 0.72,
        "lift": 0.10, "nose_down": 0.20, "graze_dip": 24.0, "neck_most": 100.0,
        # the neck drawn down into the shoulders as it stands (radians of each of its two bones and the head)
        "hunch": (-0.35, 0.85, -0.5),
    },
    "stork": {
        "neck": (0.115, 0.76), "middle": (0.15, 0.835), "head": (0.072, 0.94), "nose": (0.37, 0.895),
        "band": 0.03, "neck_thick": 0.075, "tail": (-0.27, 0.40), "tail_from": -0.31, "centre": 0.58,
        "leg": {"hip": (-0.095, 0.46), "knee": (-0.125, 0.31), "ankle": (-0.14, 0.034), "toe": (-0.05, 0.008),
                "x": 0.055, "bend": -1.0, "under": 0.45},
        "stride_walk": 0.52, "stride_graze": 0.34, "duty": 0.65, "duty_graze": 0.7,
        "lift": 0.11, "nose_down": -0.02, "graze_dip": 38.0, "neck_most": 140.0, "hunch": (0.0, -0.1, 0.1),
    },
}

SEAL = {
    "hips": (-0.30, 0.17), "tail_from": -0.52, "chest": (0.15, 0.22), "neck": (0.45, 0.33), "head": (0.62, 0.46),
    "nose": (0.93, 0.47), "band": 0.09, "flipper": (0.20, 0.06), "stride_walk": 0.42, "stride_graze": 0.25,
}

kind = "quadruped" if species in QUADRUPEDS else "wader" if species in WADERS else "seal"
shape = QUADRUPEDS.get(species) or WADERS.get(species) or SEAL

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.fps = FRAMES_A_SECOND
bpy.ops.import_scene.gltf(filepath=source)
body_mesh = next(item for item in bpy.data.objects if item.type == "MESH")
body_mesh.name = species
bpy.ops.object.select_all(action="DESELECT")
body_mesh.select_set(True)
bpy.context.view_layer.objects.active = body_mesh
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
align(body_mesh, species)
def eased(start, end, value):
    share = min(1.0, max(0.0, (value - start) / (end - start)))
    return share * share * (3.0 - 2.0 * share)


def smooth(value):
    return eased(0.0, 1.0, value)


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


def at(joint, x=0.0):
    return Vector((x, joint[0], joint[1]))


def degrees(value):
    return math.radians(value)


# ---- the legs, each side's own: a scan stands with one foot before the other, lifts one, or crosses it over, so
# each leg is found by what hangs together under the belly and not by the side of the middle it stands on
def places_of(vertices):
    """Points that lie in one place (split along the picture's seams) under one number."""
    number, of = {}, []
    for vertex in vertices:
        of.append(number.setdefault(tuple(round(c, 4) for c in vertex.co), len(number)))
    return of


def leg_parts(cut, how_many):
    """The `how_many` largest parts of the mesh under `cut` that hang together, each a list of vertex numbers."""
    of = places_of(body_mesh.data.vertices)
    parent = list(range(max(of) + 1))

    def root_of(at_):
        while parent[at_] != at_:
            parent[at_] = parent[parent[at_]]
            at_ = parent[at_]
        return at_

    low = [vertex.co.z < cut for vertex in body_mesh.data.vertices]
    for edge in body_mesh.data.edges:
        first, second = edge.vertices
        if low[first] and low[second]:
            parent[root_of(of[first])] = root_of(of[second])
    parts = {}
    for index, vertex in enumerate(body_mesh.data.vertices):
        if low[index]:
            parts.setdefault(root_of(of[index]), []).append(index)
    # the brush of a fox hangs to the ground: what reaches behind the tail's base is no leg
    legs = [part for part in parts.values()
            if min(body_mesh.data.vertices[i].co.y for i in part) > shape["tail_from"] - 0.07]
    return sorted(legs, key=len, reverse=True)[:how_many]


# how much wider the neck blends with the body at its base than at its other joints, and how far off its line, as
# a share of its thickness, the body's points still follow it a little
BASE_BAND = 2.5
NECK_FADES = 1.7
LEGS = {}
def squared():
    """Turns a quadruped so that its front legs stand straight before its hind ones, with x = 0 between them: the
    scans stand a little askew, and the long axis of all their points takes the head and the tail with it."""
    for _ in range(2):
        under = min(shape["front"]["under"], shape["hind"]["under"])
        for share in (0.8, 0.65, 0.5, 0.4, 0.3, 0.2):
            parts = leg_parts(under * share, 4)
            if len(parts) == 4 and len(parts[-1]) >= 4:
                break
        middles = [sum((body_mesh.data.vertices[i].co for i in part), Vector()) / len(part) for part in parts]
        middles.sort(key=lambda point: point.y)
        hind, front = (middles[0] + middles[1]) / 2, (middles[2] + middles[3]) / 2
        turn = Matrix.Rotation(math.atan2(front.x - hind.x, front.y - hind.y), 3, "Z")
        centre = (front + hind) / 2
        for vertex in body_mesh.data.vertices:
            vertex.co = turn @ (vertex.co - Vector((centre.x, 0.0, 0.0)))
        body_mesh.data.update()
        print(f"{species}: squared by {math.degrees(math.atan2(front.x - hind.x, front.y - hind.y)):.1f} degrees")


# the hare sits, its hind feet under it: it keeps the align's turn
if kind == "quadruped" and species != "hare":
    squared()

# ---- the head turned forward: a scan looks aside, so the neck and head are turned back about the neck's base
if kind != "seal":
    def forward_weight(point):
        first, second = at(shape["neck"]), at(shape["head"])
        along = (at(shape["nose"]) - first).normalized() if kind == "wader" else (second - first).normalized()
        side = (point - first).dot(along)
        if point.y < shape["neck"][0] - shape["band"] * 3 or point.z < shape["neck"][1] - 0.04:
            return 0.0
        return eased(-shape["band"], shape["band"] * 2.0, side)

    front = [v.co for v in body_mesh.data.vertices if forward_weight(v.co) > 0.9]
    most = max(point.y for point in front)
    tip = [point for point in front if point.y > most - shape["band"]]
    turned_by = math.atan2(sum(point.x for point in tip) / len(tip), most - shape["neck"][0])
    for vertex in body_mesh.data.vertices:
        weight = forward_weight(vertex.co)
        if weight > 0.0:
            pivot = Vector((0.0, shape["neck"][0], vertex.co.z))
            vertex.co = pivot + Matrix.Rotation(turned_by * weight, 3, "Z") @ (vertex.co - pivot)
    body_mesh.data.update()
    print(f"{species}: head turned back by {math.degrees(turned_by):.0f} degrees")

# the points of each leg as the full light mesh has them: the far form's are matched to them
LEG_POINTS = []
if kind != "seal":
    pairs = ("front", "hind") if kind == "quadruped" else ("leg",)
    mean = lambda part, axis: sum(body_mesh.data.vertices[i].co[axis] for i in part) / len(part)
    found = {}
    if species != "hare":
        # the cut that parts the most legs, the highest first
        under = min(shape[pair]["under"] for pair in pairs)
        for share in (0.8, 0.65, 0.5, 0.4, 0.3, 0.2):
            parts = leg_parts(under * share, 2 * len(pairs))
            if len(parts) == 2 * len(pairs) and len(parts[-1]) >= 4:
                break
        if len(parts) != 2 * len(pairs):
            raise SystemExit(f"{species}: {len(parts)} legs found")
        parts.sort(key=lambda part: mean(part, 1))
        for number, pair in enumerate(("hind", "front") if kind == "quadruped" else ("leg",)):
            two = sorted(parts[2 * number: 2 * number + 2], key=lambda part: mean(part, 0))
            for side, part in zip(("L", "R"), two):
                found[(pair, side)] = part
    for pair in pairs:
        leg = shape[pair]
        for side, sign in (("L", -1.0), ("R", 1.0)):
            joints = {name: list(leg[name]) for name in ("hip", "knee", "ankle", "toe")}
            x = sign * leg["x"]
            part = found.get((pair, side))
            if part:
                points = [body_mesh.data.vertices[i].co for i in part]
                low = min(point.z for point in points)
                soles = [point for point in points if point.z < low + 0.03]
                off = sum(point.y for point in soles) / len(soles) - (leg["ankle"][0] + leg["toe"][0]) / 2
                x = sum(point.x for point in points) / len(points)
                # where its own foot stands, the hip staying where the body has it
                joints["toe"][0] += off
                joints["ankle"][0] += off
                joints["knee"][0] += off * 0.55
                if low > 0.03:
                    # a lifted paw: its joints are where it is held, and the legs' bending brings it down
                    for name, share in (("toe", 1.0), ("ankle", 1.0), ("knee", 0.5)):
                        joints[name][1] += low * share
                LEG_POINTS.extend((point.copy(), (pair, side)) for point in points)
                print(f"{species}: {pair} {side} stands {off:+.3f} m off at x {x:+.3f}, sole at {low:.3f}")
            LEGS[(pair, side)] = dict(leg, **joints, sign=sign, x=x)

if far_triangles is not None:
    body_mesh.data.calc_loop_triangles()
    # thin legs, ears and bill are kept from the collapse more than the body, or they are gone at 120 triangles
    group = body_mesh.vertex_groups.new(name="decimated")
    for vertex in body_mesh.data.vertices:
        thin = kind != "seal" and vertex.co.z < (0.45 if kind == "wader" else 0.6) * shape.get(
            "neck", (0.0, 0.5))[1]
        group.add([vertex.index], 0.35 if thin else 1.0, "REPLACE")
    modifier = body_mesh.modifiers.new("far", "DECIMATE")
    modifier.ratio = min(1.0, far_triangles / len(body_mesh.data.loop_triangles))
    modifier.use_collapse_triangulate = True
    modifier.vertex_group = "decimated"
    bpy.ops.object.modifier_apply(modifier=modifier.name)
    body_mesh.vertex_groups.clear()
    # a collapsed edge can put a point under the feet
    for vertex in body_mesh.data.vertices:
        vertex.co.z = max(vertex.co.z, 0.0)


# which leg each of the points low down is of
LEG_OF = {}
if LEG_POINTS:
    nearest_leg = KDTree(len(LEG_POINTS))
    for number, (point, _) in enumerate(LEG_POINTS):
        nearest_leg.insert(point, number)
    nearest_leg.balance()
    highest = max(point.z for point, _ in LEG_POINTS)
    for vertex in body_mesh.data.vertices:
        _, number, off = nearest_leg.find(vertex.co)
        if off < 0.035 and vertex.co.z <= highest + 0.02:
            LEG_OF[vertex.index] = LEG_POINTS[number][1]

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


def leg_names(pair, side):
    stem = pair.capitalize()
    return f"{stem}Upper{side}", f"{stem}Lower{side}", f"{stem}Foot{side}"


def leg_bones(pair, side, root):
    leg = LEGS[(pair, side)]
    x = leg["x"]
    upper_name, lower_name, foot_name = leg_names(pair, side)
    upper = bone(upper_name, at(leg["hip"], x), at(leg["knee"], x), root)
    lower = bone(lower_name, at(leg["knee"], x), at(leg["ankle"], x), upper)
    bone(foot_name, at(leg["ankle"], x), at(leg["toe"], x), lower)


if kind == "quadruped":
    middle_y = (shape["front"]["hip"][0] + shape["hind"]["hip"][0]) / 2
    height = shape["front"]["hip"][1]
    root = bone("Body", Vector((0.0, middle_y, height)), Vector((0.0, middle_y + 0.1, height)))
    neck_bone = bone("Neck", at(shape["neck"]), at(shape["head"]), root)
    head_bone = bone("Head", at(shape["head"]), at(shape["nose"]), neck_bone)
    bone("Tail", at(shape["tail"]), at(shape["tail"]) + Vector((0.0, -0.1, -0.05)), root)
    for side, sign in (("L", -1.0), ("R", 1.0)):
        ear = Vector((sign * shape["ear_x"], shape["head"][0], shape["ear_z"]))
        bone("Ear" + side, ear, ear + Vector((sign * 0.05, 0.0, 0.05)), head_bone)
        for pair in ("front", "hind"):
            leg_bones(pair, side, root)
elif kind == "wader":
    root_at = Vector((0.0, shape["leg"]["hip"][0], shape["centre"]))
    root = bone("Body", root_at, root_at + Vector((0.0, 0.1, 0.0)))
    first = bone("Neck1", at(shape["neck"]), at(shape["middle"]), root)
    second = bone("Neck2", at(shape["middle"]), at(shape["head"]), first)
    bone("Head", at(shape["head"]), at(shape["nose"]), second)
    bone("Tail", at(shape["tail"]), at(shape["tail"]) + Vector((0.0, -0.08, -0.04)), root)
    for side in ("L", "R"):
        leg_bones("leg", side, root)
else:
    root = bone("Body", at((-0.05, 0.12)), at((0.05, 0.12)))
    rear = bone("Rear", at(shape["hips"]), at((shape["tail_from"], 0.08)), root)
    bone("Flukes", at((shape["tail_from"], 0.08)), at((-0.9, 0.05)), rear)
    chest = bone("Chest", at(shape["chest"]), at(shape["neck"]), root)
    neck_bone = bone("Neck", at(shape["neck"]), at(shape["head"]), chest)
    bone("Head", at(shape["head"]), at(shape["nose"]), neck_bone)
    for side, sign in (("L", -1.0), ("R", 1.0)):
        place = Vector((sign * shape["flipper"][0], 0.30, shape["flipper"][1] + 0.06))
        bone("Flip" + side, place, place + Vector((sign * 0.18, -0.02, -0.06)), chest)
bpy.ops.object.mode_set(mode="OBJECT")

# ---- which bones each point follows: at most two
groups = {item.name: body_mesh.vertex_groups.new(name=item.name) for item in skeleton_data.bones}


def off_segment(point, start, end):
    """How far a point is from a segment in the side view, and how far along it (0 to 1)."""
    along = (end[0] - start[0], end[1] - start[1])
    to = (point.y - start[0], point.z - start[1])
    share = max(0.0, min(1.0, (to[0] * along[0] + to[1] * along[1]) / (along[0] ** 2 + along[1] ** 2)))
    return math.hypot(to[0] - along[0] * share, to[1] - along[1] * share), share


def blend(first, second, share):
    """`share` of the second bone, the rest of the first."""
    if share <= 0.0:
        return {first: 1.0}
    if share >= 1.0:
        return {second: 1.0}
    return {first: 1.0 - share, second: share}


def leg_weights(point, pair, side):
    """The weights of a point of a leg: down the chain at each joint, into the body above its top."""
    leg = LEGS[(pair, side)]
    upper, lower, foot = leg_names(pair, side)
    band = shape["band"] * 0.7
    knee, ankle = leg["knee"], leg["ankle"]
    if point.z < ankle[1] + band:
        return blend(foot, lower, eased(ankle[1] - band, ankle[1] + band, point.z))
    if point.z < knee[1] + band:
        return blend(lower, upper, eased(knee[1] - band, knee[1] + band, point.z))
    return blend(upper, "Body", eased(leg["under"] - band * 2, leg["under"] + band, point.z))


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


def neck_weights(point, joints, band, neck_thick):
    """Along the neck's line from its base: `joints` [(bone, start (y, z))], the last one started has it, sharing
    the band with the one before. A point farther off the line than the neck is thick stays with the body."""
    line = [Vector((0.0, *start)) for _, start in joints] + [at(shape["nose"])]
    best, travelled, starts = (0.0, 1e9), 0.0, []
    for index, (start, end) in enumerate(zip(line, line[1:])):
        starts.append(travelled)
        segment = end - start
        share = (point - start).dot(segment) / segment.length_squared
        low = -10.0 if index == 0 else 0.0
        high = 10.0 if index == len(line) - 2 else 1.0
        share = min(high, max(low, share))
        off = (point - (start + segment * min(1.0, max(0.0, share)))).length
        if off < best[1]:
            best = (travelled + segment.length * share, off)
        travelled += segment.length
    along, off = best
    # the crown and crest reach farther off the line than the neck is thick
    crown = point.z > shape["head"][1] - 0.02 and point.y > shape["neck"][0] - 0.14 and kind == "wader"
    base = band * BASE_BAND
    near = 1.0 if crown else eased(neck_thick * NECK_FADES, neck_thick, off)
    near *= eased(shape["neck"][1] - base * 1.5, shape["neck"][1] - base * 0.5, point.z)
    if near <= 0.0:
        return None
    if crown and along < starts[-1]:
        along = starts[-1] + band
    weights, before = None, "Body"
    for index, ((name, _), start) in enumerate(zip(joints, starts)):
        wide = base if index == 0 else band
        share = eased(-wide, wide, along - start)
        if share <= 0.0:
            break
        weights = blend(before, name, share)
        before = name
    return weights and fading(weights, near)


def point_weights(point, index):
    band = shape["band"]
    if kind == "seal":
        x, y, z = point
        side = "R" if x > 0 else "L"
        if abs(x) > shape["flipper"][0] and z < 0.2 and 0.0 < y < 0.45:
            share = eased(shape["flipper"][0], shape["flipper"][0] + 0.08, abs(x))
            return blend("Chest", "Flip" + side, share)
        if y < shape["tail_from"] + band:
            return blend("Flukes", "Rear", eased(shape["tail_from"] - band, shape["tail_from"] + band, y))
        if y < shape["hips"][0] + band * 2:
            return blend("Rear", "Body", eased(shape["hips"][0] - band * 2, shape["hips"][0] + band * 2, y))
        along = (at(shape["head"]) - at(shape["neck"])).normalized()
        past = (point - at(shape["neck"])).dot(along)
        if past > -band and y > shape["neck"][0] - band:
            past_head = (point - at(shape["head"])).dot((at(shape["nose"]) - at(shape["head"])).normalized())
            if past_head > -band:
                return blend("Neck", "Head", eased(-band, band, past_head))
            return blend("Chest", "Neck", eased(-band, band, past))
        return blend("Body", "Chest", eased(shape["chest"][0] - band, shape["chest"][0] + band, y))

    # the tail first: it hangs behind the hind legs
    if index not in LEG_OF and point.y < shape["tail_from"] + band and (point.z > shape.get("hind", shape.get("leg"))["under"] * 0.55
                                                or point.y < shape["tail_from"] - band):
        share = eased(shape["tail_from"] + band, shape["tail_from"] - band, point.y)
        if share > 0.0:
            return blend("Body", "Tail", share)
    side = "R" if point.x > 0 else "L"
    if index in LEG_OF:
        return leg_weights(point, *LEG_OF[index])
    if kind == "wader":
        if point.z < shape["leg"]["under"]:
            nearest = min(("L", "R"), key=lambda name: abs(point.x - LEGS[("leg", name)]["x"]))
            return leg_weights(point, "leg", nearest)
        joints = [("Neck1", shape["neck"]), ("Neck2", shape["middle"]), ("Head", shape["head"])]
        return neck_weights(point, joints, band, shape["neck_thick"]) or {"Body": 1.0}

    # ears
    if point.z > shape["ear_z"] and point.y > shape["neck"][0] - 0.12:
        return blend("Head", "Ear" + side, eased(shape["ear_z"], shape["ear_z"] + 0.03, point.z))
    if point.z > shape["head"][1] and point.y > shape["neck"][0]:
        return {"Head": 1.0}
    joints = [("Neck", shape["neck"]), ("Head", shape["head"])]
    if point.y > shape["neck"][0] - band * 2 and point.z > shape["neck"][1] - band * 2:
        weights = neck_weights(point, joints, band, shape["neck_thick"])
        if weights:
            return weights
    # the legs: the one whose line is nearest, if the point is below its top
    best = None
    for (pair, name), leg in LEGS.items():
        if point.z > leg["under"] + band or (species == "hare" and name != side):
            continue
        off = min(off_segment(point, leg[a], leg[b])[0]
                  for a, b in (("hip", "knee"), ("knee", "ankle"), ("ankle", "toe")))
        across = abs(point.x - leg["x"])
        # below the belly it is a leg whatever it is off the line; above, only near the leg
        reach = 1.0 if point.z < leg["knee"][1] + band else (0.09 if species == "hare" and pair == "hind" else 0.06)
        if off < reach and (best is None or math.hypot(off, across) < best[0]):
            best = (math.hypot(off, across), pair, name)
    if best:
        return leg_weights(point, best[1], best[2])
    return {"Body": 1.0}


weighted = {vertex.index: point_weights(vertex.co, vertex.index) for vertex in body_mesh.data.vertices}
if kind == "wader":
    smoothed_at_base(weighted, at(shape["neck"]), shape["neck_thick"] * 2.5, "Neck1")
for vertex in body_mesh.data.vertices:
    for name, weight in weighted[vertex.index].items():
        if weight > 1e-4:
            groups[name].add([vertex.index], weight, "REPLACE")
body_mesh.parent = skeleton
body_mesh.modifiers.new("skeleton", "ARMATURE").object = skeleton

rest = {item.name: item.matrix_local.to_quaternion() for item in skeleton_data.bones}
heads = {item.name: item.head_local.copy() for item in skeleton_data.bones}


# ---- poses
class Pose:
    """Turns of bones about the animal's own axes (x right, y forward, z up), each carried by its parent, and
    where the body and legs are moved."""

    def __init__(self):
        self.turns = {}
        self.moves = {}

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


# ---- legs: put the ankle where it is to be, and keep the foot level
def angle_of(start, end):
    return math.atan2(end[1] - start[1], end[0] - start[0])


def leg_ik(pose, pair, side, body_down, body_pitch, ankle_y, ankle_z, foot_pitch=0.0):
    """Bends a leg so its ankle is at (ankle_y, ankle_z) with the body `body_down` lower than at rest and pitched
    `body_pitch`, by the law of cosines; the foot is turned to `foot_pitch` from how it lies at rest."""
    leg = LEGS[(pair, side)]
    upper_name, lower_name, foot_name = leg_names(pair, side)
    middle = heads["Body"]
    hip_y, hip_z = leg["hip"]
    dy, dz = hip_y - middle.y, hip_z - middle.z
    hip = (
        middle.y + dy * math.cos(body_pitch) - dz * math.sin(body_pitch),
        middle.z - body_down + dy * math.sin(body_pitch) + dz * math.cos(body_pitch),
    )
    upper_length = math.dist(leg["hip"], leg["knee"])
    lower_length = math.dist(leg["knee"], leg["ankle"])
    reach = math.dist(hip, (ankle_y, ankle_z))
    # a scan's legs stand all but straight: rather than sink the whole body, a leg too short for a step is drawn
    # out by the few centimetres it lacks, as a shoulder blade gives in the animal
    short = max(0.0, reach - (upper_length + lower_length - 1e-4))
    if short > 0.0:
        away = Vector((0.0, ankle_y - hip[0], ankle_z - hip[1])).normalized()
        pose.move(lower_name, Quaternion(X, -body_pitch) @ (away * short))
    reach = min(upper_length + lower_length - 1e-4, max(abs(upper_length - lower_length) + 0.01, reach))
    towards = math.atan2(ankle_z - hip[1], ankle_y - hip[0])
    inner = math.acos(max(-1.0, min(1.0, (upper_length**2 + reach**2 - lower_length**2) / (2 * upper_length * reach))))
    upper = towards + leg["bend"] * inner
    knee = (hip[0] + upper_length * math.cos(upper), hip[1] + upper_length * math.sin(upper))
    lower = math.atan2(ankle_z - knee[1], ankle_y - knee[0])
    upper_turn = upper - angle_of(leg["hip"], leg["knee"]) - body_pitch
    lower_turn = lower - angle_of(leg["knee"], leg["ankle"]) - body_pitch - upper_turn
    pose.turn(upper_name, pitch=upper_turn)
    pose.turn(lower_name, pitch=lower_turn)
    pose.turn(foot_name, pitch=foot_pitch - body_pitch - upper_turn - lower_turn)


def stands(pair, side):
    """Where a leg's ankle is when the animal stands: at its own height, a lifted paw brought down."""
    leg = LEGS[(pair, side)]
    low = shape[pair]["ankle"][1]
    return leg["ankle"][0], low


def stand_legs(pose, body_down=0.0, body_pitch=0.0, forward=None):
    for pair, side in LEGS:
        y, z = stands(pair, side)
        leg_ik(pose, pair, side, body_down, body_pitch, y + (forward(pair, side) if forward else 0.0), z)


def foot_in_stride(phase, stride, duty, lift):
    """Where a foot is, forward of where it stands at rest and over the ground, `phase` of its own stride: on the
    ground it goes back `stride * duty` in that share of the time, so with the body going on `stride` in a whole
    stride it stays where it is."""
    reach = stride * duty / 2
    if phase < duty:
        return reach - stride * phase, 0.0
    # the swing leaves and meets the ground going back as fast as the ground does (a cubic with that slope at both
    # ends), so the foot does not scuff forward as it comes down
    swung = (phase - duty) / (1.0 - duty)
    slope = -stride * (1.0 - duty)
    forward = (-reach * (2 * swung**3 - 3 * swung**2 + 1) + slope * (swung**3 - 2 * swung**2 + swung)
               + reach * (-2 * swung**3 + 3 * swung**2) + slope * (swung**3 - swung**2))
    return forward, lift * math.sin(math.pi * swung)


def walk_legs(pose, phase, stride, duty, lift, order, body_down, body_pitch=0.0, rise=0.0):
    """Each leg where its stride has it; `rise` is what the whole body is raised over `body_down`."""
    for pair, side in LEGS:
        forward, up = foot_in_stride((phase - order[(pair, side)]) % 1.0, stride, duty, lift)
        _, z = stands(pair, side)
        # both sides step about the same place, however the model stands
        y = (stands(pair, "L")[0] + stands(pair, "R")[0]) / 2
        # a foot rolls up off its toe as it leaves and lands flat
        roll = -(0.35 if species == "hare" else 0.7) * math.sin(math.pi * min(1.0, up / max(lift, 1e-6))) if up > 0.0 else 0.0
        leg_ik(pose, pair, side, body_down - rise, body_pitch, y + forward, z + up, roll)


def crouch(stride, duty, most=0.035):
    """How far the body must go down for the legs to reach both ends of a stride."""
    needed = 0.0
    for pair, side in LEGS:
        leg = LEGS[(pair, side)]
        length = math.dist(leg["hip"], leg["knee"]) + math.dist(leg["knee"], leg["ankle"])
        for end in (-stride * duty / 2, stride * duty / 2):
            across = abs(leg["ankle"][0] + end - leg["hip"][0])
            reachable = math.sqrt(max(length**2 * 0.98 - across**2, 0.0))
            needed = max(needed, leg["hip"][1] - stands(pair, side)[1] - reachable)
    return min(needed, most)


def nose_down_pitches(chain, parts):
    """The pitches of the neck's bones and the head's that bring the nose nearest `nose_down` with the body tipped
    forward by `graze_dip` about its middle, the neck turned no further than `neck_most`: `chain` the joints from
    the neck's base to the nose, `parts` each bone's share of the turn."""
    joints = [Vector((0.0, *shape[name])) for name in chain]
    pivot = heads["Body"]
    dip = Quaternion(X, -degrees(shape["graze_dip"]))
    stretch = Vector((0.0, *shape.get("neck_stretch", (0.0, 0.0))))

    def nose_height(angle):
        point, turn = joints[0].copy(), Quaternion()
        for part, start, end in zip(parts, joints, joints[1:]):
            turn = turn @ Quaternion(X, -angle * part)
            point += turn @ (end - start)
        return (pivot + dip @ (point + stretch - pivot)).z

    steps = [degrees(step) for step in range(0, int(shape["neck_most"]) + 1)]
    best = min(steps, key=lambda angle: abs(nose_height(angle) - shape["nose_down"]))
    return [-best * part for part in parts]


def breathing(pose, seconds, deep=0.003):
    pose.move("Body", Vector((0.0, 0.0, deep * math.sin(TAU * seconds / 3.0))))


# ---- quadrupeds
def quadruped_clips():
    stride_walk, stride_graze = shape["stride_walk"], shape["stride_graze"]
    duty, duty_graze = shape["duty"], shape["duty_graze"]
    order, lift = shape["order"], shape["lift"]
    lateral = {("hind", "L"): 0.0, ("front", "L"): 0.25, ("hind", "R"): 0.5, ("front", "R"): 0.75}
    graze_order = order if species == "hare" else lateral
    down_walk, down_graze = crouch(stride_walk, duty), crouch(stride_graze, duty_graze)
    dip = degrees(shape["graze_dip"])
    hare = species == "hare"

    def ears(pose, phase, back=0.0, when=(0.27, 0.71), turn=1.0):
        for index, side in enumerate(("L", "R")):
            flick = bump(phase, when[index], 0.07)
            sign = -1.0 if side == "L" else 1.0
            # `back` lays them along the back
            pose.turn("Ear" + side, pitch=back, roll=sign * (0.25 * flick * turn), yaw=0.55 * flick * turn * sign)

    def tail(pose, phase, start=0.6, by=18.0):
        pose.turn("Tail", yaw=degrees(by) * bump(phase, start, 0.2) * math.sin(TAU * phase * 6.0))

    def stand(phase, seconds):
        pose = Pose()
        stand_legs(pose)
        breathing(pose, seconds)
        side = held(phase, 0.1, 0.2, 0.34, 0.44) - held(phase, 0.55, 0.66, 0.84, 0.94)
        pose.turn("Neck", yaw=degrees(8.0) * side)
        pose.turn("Head", yaw=degrees(14.0) * side, pitch=degrees(2.0) * math.sin(TAU * phase * 2))
        ears(pose, phase)
        tail(pose, phase)
        return pose

    def walk(phase, seconds):
        rise = shape["bounce"] * math.sin(TAU * phase * 2.0)
        pitch = 0.0
        if hare:
            # a hop: off the hind feet and up, down onto the front ones
            # gathered low over the hind feet as they take hold, then thrown up and forward by both of them
            rise = shape["bounce"] * (bump(phase, 0.22, 0.55) - 0.3 * bump(phase, 0.0, 0.22))
            pitch = degrees(11.0) * math.sin(TAU * (phase - 0.12))
        pose = Pose()
        pose.move("Body", Vector((0.0, 0.0, rise - down_walk)))
        pose.turn("Body", pitch=pitch)
        walk_legs(pose, phase, stride_walk, duty, lift, order, down_walk, pitch, rise)
        nod = degrees(3.0) * math.sin(TAU * (phase * 2 + 0.15))
        pose.turn("Neck", pitch=nod - pitch * 0.6)
        pose.turn("Head", pitch=-nod * 0.6)
        pose.turn("Tail", yaw=degrees(7.0) * math.sin(TAU * phase), pitch=degrees(16.0) if species == "fox" else 0.0)
        if hare:
            ears(pose, 0.0, back=degrees(12.0) + pitch)
        return pose

    necks = nose_down_pitches(("neck", "head", "nose"), (1.0, -0.3))

    def head_down(pose, phase, nibble):
        neck_pitch, head_pitch = necks
        pose.move("Neck", Vector((0.0, *shape["neck_stretch"])))
        pose.turn("Neck", pitch=neck_pitch, yaw=degrees(8.0) * math.sin(TAU * phase))
        chew = degrees(4.0) * math.sin(TAU * phase * 11.0) * nibble
        pose.turn("Head", pitch=head_pitch + chew, yaw=degrees(6.0) * math.sin(TAU * (phase * 2.0 + 0.3)))

    def graze(phase, seconds):
        pose = Pose()
        down = down_graze * 0.5 + (0.03 if hare else 0.0)
        pose.move("Body", Vector((0.0, 0.0, -down)))
        pose.turn("Body", pitch=-dip)
        for pair, side in LEGS:
            y, z = stands(pair, side)
            ahead = (0.03 if side == "L" else -0.01) if pair == "front" and not hare else 0.0
            leg_ik(pose, pair, side, down, -dip, y + ahead, z)
        breathing(pose, seconds)
        head_down(pose, phase, 1.0)
        ears(pose, phase, back=degrees(20.0) if hare else 0.0)
        tail(pose, phase, 0.35)
        return pose

    def graze_walk(phase, seconds):
        down = down_graze + (0.02 if hare else 0.0)
        rise = 0.035 * bump(phase, 0.22, 0.55) if hare else 0.0
        pose = Pose()
        pose.move("Body", Vector((0.0, 0.0, rise - down)))
        pose.turn("Body", pitch=-dip)
        walk_legs(pose, phase, stride_graze, duty_graze, lift * 0.8, graze_order, down, -dip, rise)
        head_down(pose, phase, 0.0)
        if hare:
            ears(pose, 0.0, back=degrees(20.0))
        return pose

    def look(phase, seconds):
        pose = Pose()
        stand_legs(pose)
        breathing(pose, seconds, 0.002)
        side = held(phase, 0.12, 0.2, 0.36, 0.44) - held(phase, 0.55, 0.63, 0.82, 0.9)
        up = degrees(6.0 if hare else 12.0)
        pose.turn("Neck", pitch=up, yaw=degrees(18.0) * side)
        pose.turn("Head", pitch=-up * 0.7, yaw=degrees(28.0) * side)
        # ears pricked and turning, one after the other
        ears(pose, phase, back=-degrees(8.0), when=(0.46, 0.93), turn=0.8)
        return pose

    def lying(share, seconds=0.0, phase=0.0, rest_=0.0):
        """`share` of the way down: a fox sits, a hare flattens into its form, a deer lies, front first."""
        pose = Pose()
        hind_under = LEGS[("hind", "L")]["hip"][1] - shape["hind"]["ankle"][1]
        front_under = LEGS[("front", "L")]["hip"][1] - shape["front"]["ankle"][1]
        wheelbase = shape["front"]["hip"][0] - shape["hind"]["hip"][0]
        if species == "fox":
            # on its haunches, the forelegs straight under a raised chest
            sunk_front, sunk_hind = 0.0, smooth(share) * hind_under * 0.86
        elif hare:
            sunk_front, sunk_hind = smooth(share) * front_under * 0.55, smooth(share) * hind_under * 0.3
        else:
            sunk_front = smooth(share / 0.65) * front_under * 0.62
            sunk_hind = smooth((share - 0.35) / 0.65) * hind_under * 0.62
        if species == "fox":
            pitch = math.asin(min(0.85, sunk_hind / wheelbase))
            # as low as keeps the shoulders at their standing height, the forelegs straight under them
            dy = LEGS[("front", "L")]["hip"][0] - heads["Body"].y
            dz = LEGS[("front", "L")]["hip"][1] - heads["Body"].z
            down = dy * math.sin(pitch) + dz * (math.cos(pitch) - 1.0)
        else:
            pitch = math.atan((sunk_hind - sunk_front) / wheelbase)
            down = (sunk_front + sunk_hind) / 2
        pose.move("Body", Vector((0.0, 0.0, -down + 0.003 * math.sin(TAU * seconds / 3.0))))
        pose.turn("Body", pitch=pitch)
        for pair, side in LEGS:
            y, z = stands(pair, side)
            sunk = sunk_front if pair == "front" else sunk_hind
            under = front_under if pair == "front" else hind_under
            if species == "fox":
                # the forefeet come back under the shoulders as the chest rises; the hind feet go forward beside them
                dy = LEGS[("front", "L")]["hip"][0] - heads["Body"].y
                dz = LEGS[("front", "L")]["hip"][1] - heads["Body"].z
                tuck = dy * (math.cos(pitch) - 1.0) - dz * math.sin(pitch) if pair == "front" else 0.3 * smooth(share) * wheelbase
                leg_ik(pose, pair, side, down, pitch, y + tuck, z, -0.0 if pair == "front" else 0.0)
            else:
                tuck = (-0.18 if pair == "front" else 0.3) * sunk / under * wheelbase
                leg_ik(pose, pair, side, down, pitch, y + tuck, z)
        side = held(phase, 0.2, 0.3, 0.45, 0.55) - held(phase, 0.62, 0.7, 0.86, 0.95)
        level = 0.85 if species == "fox" else 0.7
        pose.turn("Neck", pitch=-pitch * level + degrees(4.0) * share, yaw=degrees(10.0) * side * rest_)
        pose.turn("Head", pitch=-pitch * 0.2, yaw=degrees(22.0) * side * rest_)
        if species == "fox":
            # the brush laid along the ground and round
            # down to the ground behind it and round to the feet
            pose.turn("Tail", pitch=-pitch + degrees(58.0) * smooth(share), yaw=degrees(130.0) * smooth(share))
        ears(pose, phase, back=degrees(38.0) * smooth(share) if hare else 0.0, when=(0.16, 0.66))
        return pose

    return [
        ("Stand", 6.0, stand),
        ("Walk", 1.0, walk),
        ("Graze", 4.0, graze),
        ("GrazeWalk", 1.0, graze_walk),
        ("Look", 8.0, look),
        ("LieDown", 3.0, lambda phase, seconds: lying(phase)),
        ("Lie", 5.0, lambda phase, seconds: lying(1.0, seconds, phase, 1.0)),
    ]


# ---- herons and storks
def wader_clips():
    stride_walk, stride_graze = shape["stride_walk"], shape["stride_graze"]
    duty, duty_graze, lift = shape["duty"], shape["duty_graze"], shape["lift"]
    order = {("leg", "L"): 0.0, ("leg", "R"): 0.5}
    down_walk, down_graze = crouch(stride_walk, duty), crouch(stride_graze, duty_graze)
    dip = degrees(shape["graze_dip"])
    hunch = shape["hunch"]
    heron = species == "heron"

    def neck(pose, first=0.0, second=0.0, head=0.0, first_yaw=0.0, second_yaw=0.0, head_yaw=0.0):
        pose.turn("Neck1", pitch=first, yaw=first_yaw)
        pose.turn("Neck2", pitch=second, yaw=second_yaw)
        pose.turn("Head", pitch=head, yaw=head_yaw)

    def stand(phase, seconds):
        # the neck drawn in, stock still but for breathing and the head's small turns
        pose = Pose()
        stand_legs(pose)
        breathing(pose, seconds, 0.002)
        side = held(phase, 0.3, 0.36, 0.52, 0.58) - held(phase, 0.76, 0.82, 0.9, 0.96)
        neck(pose, *hunch, head_yaw=degrees(12.0) * side)
        return pose

    def look(phase, seconds):
        pose = Pose()
        stand_legs(pose)
        side = held(phase, 0.1, 0.2, 0.36, 0.44) - held(phase, 0.54, 0.64, 0.8, 0.9)
        # the neck stretched up, the bill level
        up = degrees(22.0 if heron else 10.0)
        neck(pose, first=up * 0.6, second=up * 0.4, head=-up * 1.0,
             second_yaw=degrees(14.0) * side, head_yaw=degrees(32.0) * side)
        return pose

    def walk(phase, seconds):
        down = down_walk
        pose = Pose()
        rise = 0.008 * math.sin(TAU * phase * 2.0)
        pose.move("Body", Vector((0.0, 0.0, rise - down)))
        pose.turn("Body", roll=degrees(2.5) * math.sin(TAU * phase))
        walk_legs(pose, phase, stride_walk, duty, lift, order, down, 0.0, rise)
        # the head goes on in steps: held back while the body goes on, thrust forward with each step
        bob = math.sin(TAU * (phase * 2.0 + 0.1))
        neck(pose, first=degrees(5.0) * bob, second=-degrees(7.0) * bob, head=degrees(2.0) * bob)
        return pose

    low = nose_down_pitches(("neck", "middle", "head", "nose"), (0.8, 0.4, -0.6))

    def stalking(phase):
        """The neck of a heron stalking or watching the water: forward and low, the bill down; a stork's head
        right down in the grass."""
        if heron:
            return (-degrees(48.0), degrees(6.0), degrees(20.0))
        return tuple(low)

    def graze(phase, seconds):
        pose = Pose()
        # a stork bends its legs as well to get its bill into the grass
        down = down_graze * 0.6 + (0.0 if heron else 0.09)
        pose.move("Body", Vector((0.0, 0.0, -down)))
        pose.turn("Body", pitch=-dip)
        stand_legs(pose, down, -dip)
        first, second, head = stalking(phase)
        # a stork pecks and picks as it looks; a heron holds still and moves only to aim
        peck = 0.0 if heron else degrees(13.0) * (bump(phase, 0.18, 0.1) + bump(phase, 0.55, 0.1) + bump(phase, 0.8, 0.08))
        sway = math.sin(TAU * phase)
        neck(pose, first - peck, second, head - peck * 0.6, first_yaw=degrees(6.0) * sway,
             head_yaw=degrees(7.0) * sway)
        return pose

    def graze_walk(phase, seconds):
        down = down_graze
        pose = Pose()
        pose.move("Body", Vector((0.0, 0.0, -down)))
        pose.turn("Body", pitch=-dip)
        walk_legs(pose, phase, stride_graze, duty_graze, lift, order, down, -dip)
        first, second, head = stalking(phase)
        neck(pose, first, second, head, head_yaw=degrees(3.0) * math.sin(TAU * phase))
        return pose

    def strike(phase, seconds):
        """A heron draws its head back, stabs down and forward fast, holds, and comes up: once."""
        pose = Pose()
        down = down_graze * 0.6
        coil = held(phase, 0.0, 0.2, 0.26, 0.33)
        stab = held(phase, 0.27, 0.34, 0.5, 0.8)
        dipped = dip + degrees(18.0) * stab
        pose.move("Body", Vector((0.0, 0.01 * stab, -down - 0.05 * stab)))
        pose.turn("Body", pitch=-dipped)
        stand_legs(pose, down + 0.05 * stab, -dipped)
        first, second, head = stalking(phase)
        first += degrees(34.0) * coil - degrees(32.0 if heron else 8.0) * stab
        second += -degrees(46.0) * coil - degrees(18.0) * stab
        head += degrees(16.0) * coil - degrees(12.0) * stab
        neck(pose, first, second, head)
        return pose

    def preen(phase, seconds):
        pose = Pose()
        stand_legs(pose)
        nibble = math.sin(TAU * phase * 11.0)
        back = held(phase, 0.0, 0.16, 0.84, 1.0)
        neck(pose, first=degrees(20.0) * back, second=degrees(55.0) * back,
             head=(-degrees(125.0) + degrees(9.0) * nibble) * back, first_yaw=degrees(20.0) * back,
             head_yaw=(degrees(28.0) + degrees(12.0) * math.sin(TAU * phase * 3.0)) * back)
        return pose

    def sleep(phase, seconds):
        pose = Pose()
        stand_legs(pose)
        breathing(pose, phase * 6.0, 0.003)
        neck(pose, first=-degrees(15.0), second=degrees(30.0), head=-degrees(55.0))
        return pose

    return [
        ("Stand", 6.0, stand),
        ("Walk", 1.0, walk),
        ("Graze", 6.0, graze),
        ("GrazeWalk", 1.0, graze_walk),
        ("Look", 8.0, look),
        ("Preen", 6.0, preen),
        ("Sleep", 6.0, sleep),
        ("Strike", 2.5, strike),
    ]


# ---- the seal
def seal_clips():
    def flukes(pose, phase, start):
        # the hind flippers fanned and rubbed together now and then
        stir = bump(phase, start, 0.22)
        pose.turn("Flukes", pitch=degrees(16.0) * stir, yaw=degrees(14.0) * stir * math.sin(TAU * phase * 9.0))

    def head_up(pose, share):
        """`share` of the way from the head up (the model as it is) to the chin on the sand."""
        down = smooth(share)
        pose.turn("Chest", pitch=-degrees(10.0) * down)
        pose.turn("Neck", pitch=-degrees(22.0) * down)
        pose.turn("Head", pitch=degrees(8.0) * down)

    def breathe(pose, seconds, deep=0.008):
        swell = math.sin(TAU * seconds / 4.0)
        pose.move("Body", Vector((0.0, 0.0, deep * swell)))

    def stand(phase, seconds):
        pose = Pose()
        breathe(pose, seconds)
        side = held(phase, 0.1, 0.2, 0.4, 0.5) - held(phase, 0.6, 0.7, 0.85, 0.95)
        pose.turn("Neck", yaw=degrees(12.0) * side)
        pose.turn("Head", yaw=degrees(20.0) * side)
        flukes(pose, phase, 0.55)
        return pose

    def look(phase, seconds):
        pose = Pose()
        breathe(pose, seconds)
        side = held(phase, 0.08, 0.2, 0.36, 0.46) - held(phase, 0.54, 0.66, 0.82, 0.94)
        up = held(phase, 0.0, 0.14, 0.86, 1.0)
        pose.turn("Chest", pitch=degrees(8.0) * up)
        pose.turn("Neck", pitch=degrees(16.0) * up, yaw=degrees(22.0) * side)
        pose.turn("Head", pitch=-degrees(8.0) * up, yaw=degrees(32.0) * side)
        return pose

    def walk(phase, seconds):
        """Galumphing: the chest heaves up and forward off the flippers, lands, and the rear is drawn after."""
        pose = Pose()
        heave = bump(phase, 0.0, 0.55)
        draw = bump(phase, 0.5, 0.45)
        pose.move("Body", Vector((0.0, 0.035 * math.sin(TAU * phase), 0.07 * heave + 0.02 * draw)))
        pose.turn("Body", pitch=degrees(5.0) * math.sin(TAU * phase))
        pose.turn("Chest", pitch=degrees(9.0) * heave - degrees(5.0) * draw)
        pose.turn("Neck", pitch=-degrees(8.0) * heave)
        pose.turn("Rear", pitch=-degrees(10.0) * draw + degrees(4.0) * heave)
        pose.turn("Flukes", pitch=degrees(12.0) * draw)
        for side, sign in (("L", -1.0), ("R", 1.0)):
            pose.turn("Flip" + side, yaw=sign * degrees(24.0) * math.sin(TAU * phase),
                      roll=sign * -degrees(14.0) * heave)
        return pose

    def lie_down(phase, seconds):
        pose = Pose()
        head_up(pose, phase)
        return pose

    def lie(phase, seconds):
        pose = Pose()
        head_up(pose, 1.0)
        breathe(pose, seconds, 0.012)
        # an eye open now and then: the head rolls a little, a fore flipper scratches the flank
        stir = held(phase, 0.3, 0.4, 0.55, 0.65)
        pose.turn("Head", roll=degrees(22.0) * stir, yaw=degrees(8.0) * stir)
        scratch = bump(phase, 0.68, 0.2)
        pose.turn("FlipR", pitch=degrees(20.0) * scratch * math.sin(TAU * phase * 14.0), yaw=-degrees(30.0) * scratch)
        flukes(pose, phase, 0.08)
        return pose

    return [
        ("Stand", 6.0, stand),
        ("Walk", 1.6, walk),
        ("Look", 8.0, look),
        ("LieDown", 3.0, lie_down),
        ("Lie", 8.0, lie),
    ]


skeleton.animation_data_create()
for item in skeleton.pose.bones:
    item.rotation_mode = "QUATERNION"
clips = {"quadruped": quadruped_clips, "wader": wader_clips, "seal": seal_clips}[kind]()
for name, seconds, pose_at in clips:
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
skeleton["waterline"] = 0.0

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
