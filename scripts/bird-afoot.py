"""Give a flying bird of the map the legs, neck and folding wings it needs to run, take off and land: for a bird that
also stands on the ground as an animal of its own (`crates/map-app/README.md`, "A stork takes wing").

    python3 scripts/bird-afoot.py <rigged.glb> <output.glb> <species>

The model `rig-bird.py` made comes out with
- nine bones more: `Neck`, `Throat`, `Head`, and `Hip`, `Ankle`, `Toes` with `.L` and `.R`. At rest they lie as the
  bird flies, its legs trailing and its neck stretched, so its flight loops look as they did;
- three clips, each of which moves only some bones: `Fold` (the wings, held against the body), `Reach` (the body
  tipped up, the neck raised, the legs hanging down to land on) and `Run` (as `Reach`, the legs running, one round a
  stride). The app mixes them over a flight loop.

Its legs are cut from the body along the ring where they leave it, so they can go forward to under the belly and
stretch: a scan in flight has only their ends. Every point keeps its place, its picture and its normal. Plain
Python, no Blender. Every angle and length here is by eye, set beside the standing bird's model.
"""

import json
import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from glb_turns import back, minus, pitched, plus, times, turned  # noqa: E402

TAU = 2.0 * math.pi
KEYS = 24

# Places are metres from the middle of the bird as it flies: up, and back (the bill is at less than 0).
SPECIES = {
    "white-stork": {
        # where its legs leave the body, its ankles and where its toes begin, and the neck's joints: back
        "hip": 0.300, "ankle": 0.350, "toes": 0.480, "leg_from": 0.33, "aside": 0.026,
        "neck": -0.150, "throat": -0.255, "head": -0.350,
        # which points go with a joint of the neck: from which of its rings on
        "neck_rings": (-0.19, -0.27, -0.37),
        # on its feet: how high the middle of the bird is, how far its body is tipped up, degrees, and where the
        # joints of its neck are (up from the ground, back) and how the head is held
        "stands": 0.60, "tipped": 38.0,
        "raised": ((0.790, -0.130), (0.905, -0.165), (1.020, -0.145)), "bill": -10.0,
        # its hips up from the ground and back, its two leg bones, how long a running stride is, the share of it a
        # foot is down, and how high it is lifted
        "hips": (0.52, 0.09), "bones": (0.265, 0.25), "stride": 1.4, "duty": 0.32, "lift": 0.17,
        # folded, against the body: the wing's way down from straight back, degrees, the hand's from the arm's, and how
        # far out along the arm the hand begins
        "arm_down": 2.0, "hand_down": 2.0, "hand_from": 0.12,
    },
}


def values_of(document, binary, accessor):
    accessor = document["accessors"][accessor]
    code = {5126: "f", 5123: "H", 5121: "B"}[accessor["componentType"]]
    count = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[accessor["type"]]
    start = document["bufferViews"][accessor["bufferView"]].get("byteOffset", 0) + accessor.get("byteOffset", 0)
    flat = struct.unpack_from(f"<{accessor['count'] * count}{code}", binary, start)
    return [list(flat[at : at + count]) for at in range(0, len(flat), count)]


def of_axes(along, upper):
    """The turn that takes a right wing at rest (along +x, its back +y) to one that goes `along` with its back to
    `upper`."""

    def unit(way):
        length = math.sqrt(sum(part * part for part in way))
        return [part / length for part in way]

    along = unit(along)
    dot = sum(a * b for a, b in zip(along, upper))
    upper = unit([u - dot * a for u, a in zip(upper, along)])
    third = [
        along[1] * upper[2] - along[2] * upper[1],
        along[2] * upper[0] - along[0] * upper[2],
        along[0] * upper[1] - along[1] * upper[0],
    ]
    m = [[along[row], upper[row], third[row]] for row in range(3)]
    w = math.sqrt(max(0.0, 1.0 + m[0][0] + m[1][1] + m[2][2])) / 2.0
    x = math.copysign(math.sqrt(max(0.0, 1.0 + m[0][0] - m[1][1] - m[2][2])) / 2.0, m[2][1] - m[1][2])
    y = math.copysign(math.sqrt(max(0.0, 1.0 - m[0][0] + m[1][1] - m[2][2])) / 2.0, m[0][2] - m[2][0])
    z = math.copysign(math.sqrt(max(0.0, 1.0 - m[0][0] - m[1][1] + m[2][2])) / 2.0, m[1][0] - m[0][1])
    return [x, y, z, w]


def mirrored(turn):
    """The same turn on the bird's other side."""
    return [turn[0], -turn[1], -turn[2], turn[3]]


def down_angle(way):
    """How far a way is turned down from straight back, as `pitched` turns it."""
    return math.atan2(-way[1], way[2])


def main(source, target, species):
    form = SPECIES[species]
    data = open(source, "rb").read()
    size = struct.unpack("<I", data[12:16])[0]
    document = json.loads(data[20 : 20 + size])
    binary = bytearray(data[28 + size :][: document["buffers"][0]["byteLength"]])
    nodes = document["nodes"]
    named = {node["name"]: index for index, node in enumerate(nodes)}
    if "Neck" in named:
        sys.exit(f"{source} has legs already: give the model as rig-bird.py made it")

    def add(values, kind, code="f", target=None):
        binary.extend(b"\0" * (-len(binary) % 4))
        flat = [part for value in values for part in (value if isinstance(value, list) else [value])]
        view = {"buffer": 0, "byteOffset": len(binary), "byteLength": struct.calcsize(code) * len(flat)}
        if target:
            view["target"] = target
        document["bufferViews"].append(view)
        binary.extend(struct.pack(f"<{len(flat)}{code}", *flat))
        accessor = {
            "bufferView": len(document["bufferViews"]) - 1,
            "componentType": {"f": 5126, "H": 5123, "B": 5121}[code],
            "count": len(values),
            "type": kind,
        }
        if kind in ("SCALAR", "VEC3"):
            rows = [value if isinstance(value, list) else [value] for value in values]
            accessor.update(min=[min(part) for part in zip(*rows)], max=[max(part) for part in zip(*rows)])
        document["accessors"].append(accessor)
        return len(document["accessors"]) - 1

    body = nodes[named["Body"]]
    body_place, body_turn = body["translation"], body["rotation"]

    # the bones: each one's parent and where it is at rest; all are turned as the model's own axes are
    bones = [("Neck", "Body", form["neck"]), ("Throat", "Neck", form["throat"]), ("Head", "Throat", form["head"])]
    for side in ("L", "R"):
        bones += [
            (f"Hip.{side}", "Body", form["hip"]),
            (f"Ankle.{side}", f"Hip.{side}", form["ankle"]),
            (f"Toes.{side}", f"Ankle.{side}", form["toes"]),
        ]
    skin = document["skins"][0]
    binds = [part for part in values_of(document, binary, skin["inverseBindMatrices"])]
    slot, rest = {}, {}
    for name, parent, z in bones:
        aside = {"L": -form["aside"], "R": form["aside"]}.get(name[-1], 0.0) if "." in name else 0.0
        rest[name] = [aside, 0.0, z]
        if parent == "Body":
            local, turn = turned(back(body_turn), minus(rest[name], body_place)), back(body_turn)
        else:
            local, turn = minus(rest[name], rest[parent]), [0.0, 0.0, 0.0, 1.0]
        nodes.append({"name": name, "translation": local, "rotation": turn})
        named[name] = len(nodes) - 1
        nodes[named[parent]].setdefault("children", []).append(named[name])
        slot[name] = len(skin["joints"])
        skin["joints"].append(named[name])
        binds.append([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *(-part for part in rest[name]), 1])
    skin["inverseBindMatrices"] = add([[float(part) for part in bind] for bind in binds], "MAT4")

    # the points: the legs' triangles have the ring they leave the body by as their own
    primitive = document["meshes"][0]["primitives"][0]
    parts = {name: values_of(document, binary, at) for name, at in primitive["attributes"].items()}
    indices = [value[0] for value in values_of(document, binary, primitive["indices"])]
    places = parts["POSITION"]
    own = {}
    for first in range(0, len(indices), 3):
        triangle = indices[first : first + 3]
        ends = [places[at] for at in triangle if places[at][2] > form["leg_from"] and abs(places[at][0]) < 0.1]
        if not ends:
            continue
        side = "L" if sum(end[0] for end in ends) < 0.0 else "R"
        for corner, at in enumerate(triangle):
            if places[at][2] > form["leg_from"]:
                own[at] = (at, side)
                continue
            if (at, side) not in own:
                own[(at, side)] = (len(places), side)
                for values in parts.values():
                    values.append(list(values[at]))
            indices[first + corner] = own[(at, side)][0]
    for at, side in own.values():
        z = places[at][2]
        if z < form["leg_from"]:
            held = {f"Hip.{side}": 1.0}
        elif z < (form["ankle"] + form["toes"]) / 2.0:
            held = {f"Ankle.{side}": 1.0}
        elif z < form["toes"] + 0.01:
            held = {f"Ankle.{side}": 0.5, f"Toes.{side}": 0.5}
        else:
            held = {f"Toes.{side}": 1.0}
        joints = [slot[name] for name in held] + [0] * (4 - len(held))
        parts["JOINTS_0"][at] = joints
        parts["WEIGHTS_0"][at] = [*held.values()] + [0.0] * (4 - len(held))
    neck, throat, head = form["neck_rings"]
    for at, (x, _, z) in enumerate(places):
        if z < neck and abs(x) < 0.1:
            name = "Head" if z < head else "Throat" if z < throat else "Neck"
            parts["JOINTS_0"][at] = [slot[name], 0, 0, 0]
            parts["WEIGHTS_0"][at] = [1.0, 0.0, 0.0, 0.0]
    for name, values in parts.items():
        kind = {2: "VEC2", 3: "VEC3", 4: "VEC4"}[len(values[0])]
        primitive["attributes"][name] = add(values, kind, "B" if name == "JOINTS_0" else "f", 34962)
    primitive["indices"] = add(indices, "SCALAR", "H", 34963)

    def clip(name, keys):
        """A clip of a second from what each bone does at each key: its place or none, and its turn."""
        run = {"name": name, "channels": [], "samplers": []}
        count = len(next(iter(keys.values())))
        clock = add([key / (count - 1) for key in range(count)], "SCALAR")
        for bone, values in keys.items():
            for path, kind, column in (("translation", "VEC3", 0), ("rotation", "VEC4", 1)):
                track = [value[column] for value in values]
                if track[0] is None:
                    continue
                if path == "rotation":
                    for before, now in zip(track, track[1:]):
                        if sum(a * b for a, b in zip(before, now)) < 0.0:
                            now[:] = [-part for part in now]
                run["samplers"].append({"input": clock, "interpolation": "LINEAR", "output": add(track, kind)})
                run["channels"].append(
                    {"sampler": len(run["samplers"]) - 1, "target": {"node": named[bone], "path": path}}
                )
        document["animations"].append(run)

    def held(keys, tip, up, chain):
        """Adds the bones of a chain from the body: each its place (up, back) from the bird's middle and its turn."""
        above_place, above_turn, above_rest = plus(body_place, [0.0, up, 0.0]), times(pitched(tip), body_turn), None
        for name, (high, behind), angle in chain:
            place = [rest[name][0], high, behind]
            turn = pitched(angle)
            keys.setdefault(name, []).append(
                [turned(back(above_turn), minus(place, above_place)), times(back(above_turn), turn)]
            )
            above_place, above_turn = place, turn

    def pose(keys, tip, up, feet, toes, neck_share):
        """The whole bird but its wings: `feet` where each foot is, from the ground up and back, `toes` its slant."""
        tip = math.radians(tip)
        keys.setdefault("Body", []).append([plus(body_place, [0.0, up, 0.0]), times(pitched(tip), body_turn)])
        ground = -form["stands"]
        joints = [(ground + high + up, behind) for high, behind in form["raised"]]
        # as stretched out as it flies, less so as it holds it up
        root = plus(body_place, turned(pitched(tip), minus(rest["Neck"], body_place)))
        flown = [
            plus(root, [0.0, up, 0.0]),
            plus(root, turned(pitched(tip * 0.5), [0.0, up, form["throat"] - form["neck"]])),
            plus(root, turned(pitched(tip * 0.4), [0.0, up, form["head"] - form["neck"]])),
        ]
        joints = [
            tuple(there[axis + 1] + (at[axis] - there[axis + 1]) * neck_share for axis in (0, 1))
            for at, there in zip(joints, flown)
        ]
        ways = [math.atan2(b[0] - a[0], a[1] - b[1]) for a, b in zip(joints, joints[1:])]
        bill = math.radians(form["bill"]) * neck_share
        held(keys, tip, up, [
            ("Neck", joints[0], (tip + ways[0]) / 2.0),
            ("Throat", joints[1], (ways[0] + ways[1]) / 2.0),
            ("Head", joints[2], bill),
        ])
        first, second = form["bones"]
        for side, (high, behind), slant in zip("LR", feet, toes):
            hip = (ground + form["hips"][0] + up, form["hips"][1])
            foot = (ground + high, behind)
            way = (foot[0] - hip[0], foot[1] - hip[1])
            far = math.hypot(*way)
            # a leg that has to reach further than it is long is stretched, both bones alike
            longer = max(1.0, far / (first + second) * 1.002)
            one, two = first * longer, second * longer
            corner = math.acos(max(-1.0, min(1.0, (one**2 + far**2 - two**2) / (2.0 * one * far))))
            # a wading bird's ankle bends back
            angle = math.atan2(-way[0], way[1]) - corner
            ankle = (hip[0] - one * math.sin(angle), hip[1] + one * math.cos(angle))
            shank = math.atan2(-(foot[0] - ankle[0]), foot[1] - ankle[1])
            held(keys, tip, up, [
                (f"Hip.{side}", hip, angle),
                (f"Ankle.{side}", ankle, shank),
                (f"Toes.{side}", foot, math.radians(slant)),
            ])

    reach = {}
    for _ in range(2):
        pose(reach, form["tipped"] * 0.7, 0.0, [(0.03, 0.02), (0.05, -0.03)], (140.0, 140.0), 0.55)
    clip("Reach", reach)

    run = {}
    stride, duty = form["stride"], form["duty"]
    for key in range(KEYS + 1):
        feet, toes = [], []
        for lands in (0.0, 0.5):
            since = (key / KEYS - lands) % 1.0
            middle = form["hips"][1] - 0.02
            if since < duty:
                share = since / duty
                feet.append((0.012 + 0.05 * max(0.0, share - 0.6), middle + stride * duty * (share - 0.5)))
                toes.append(180.0 - 90.0 * max(0.0, share - 0.6))
            else:
                share = (since - duty) / (1.0 - duty)
                eased = share * share * (3.0 - 2.0 * share)
                feet.append((
                    0.012 + 0.02 * (1.0 - share) + form["lift"] * math.sin(math.pi * share),
                    middle + stride * duty * (0.5 - eased),
                ))
                toes.append(144.0 - 60.0 * math.sin(math.pi * min(1.0, share * 1.3)) + 36.0 * eased)
        bob = 0.015 * math.cos(2.0 * TAU * (key / KEYS - duty - 0.08))
        pose(run, form["tipped"], bob, feet, toes, 1.0)
    clip("Run", run)

    # the wings against the body: the arm goes back, its front edge up, and the hand lies back along it, drawn in
    # over it: folded in three, as a wing is, it would need the elbow this skeleton has not
    arm = math.radians(form["arm_down"])
    fold = math.radians(form["hand_down"])
    keys = {}
    for side in ("R", "L"):
        shoulder, wrist = nodes[named[f"Shoulder.{side}"]], nodes[named[f"Wrist.{side}"]]
        shoulder_rest = times(body_turn, shoulder["rotation"])
        upper = [-1.0, 0.0, 0.0]
        lies = of_axes([-0.02, -math.sin(arm), math.cos(arm)], upper)
        hand = of_axes([-0.04, -math.sin(arm + fold), math.cos(arm + fold)], upper)
        if side == "L":
            lies, hand = mirrored(lies), mirrored(hand)
        arm_now = times(lies, shoulder_rest)
        hand_now = times(hand, times(shoulder_rest, wrist["rotation"]))
        keys[f"Shoulder.{side}"] = [[None, times(back(body_turn), arm_now)] for _ in range(2)]
        keys[f"Wrist.{side}"] = [
            [[0.0, form["hand_from"], 0.0], times(back(arm_now), hand_now)] for _ in range(2)
        ]
    clip("Fold", keys)

    compacted(document, binary, target)


def compacted(document, binary, target):
    """Writes the model without the parts nothing points at any more."""
    used = {document["skins"][0]["inverseBindMatrices"]}
    primitive = document["meshes"][0]["primitives"][0]
    used.update([primitive["indices"], *primitive["attributes"].values()])
    for run in document["animations"]:
        for sampler in run["samplers"]:
            used.update([sampler["input"], sampler["output"]])
    order = {old: new for new, old in enumerate(sorted(used))}
    accessors = [document["accessors"][old] for old in sorted(used)]
    views = sorted({accessor["bufferView"] for accessor in accessors} | {document["images"][0]["bufferView"]})
    kept, out = [], bytearray()
    for old in views:
        view = dict(document["bufferViews"][old])
        start = view.get("byteOffset", 0)
        out.extend(b"\0" * (-len(out) % 4))
        view["byteOffset"] = len(out)
        out.extend(binary[start : start + view["byteLength"]])
        kept.append(view)
    place = {old: new for new, old in enumerate(views)}
    for accessor in accessors:
        accessor["bufferView"] = place[accessor["bufferView"]]
    document["images"][0]["bufferView"] = place[document["images"][0]["bufferView"]]
    document["accessors"], document["bufferViews"] = accessors, kept
    document["skins"][0]["inverseBindMatrices"] = order[document["skins"][0]["inverseBindMatrices"]]
    primitive["indices"] = order[primitive["indices"]]
    primitive["attributes"] = {name: order[at] for name, at in primitive["attributes"].items()}
    for run in document["animations"]:
        for sampler in run["samplers"]:
            sampler.update(input=order[sampler["input"]], output=order[sampler["output"]])
    out.extend(b"\0" * (-len(out) % 4))
    document["buffers"][0]["byteLength"] = len(out)
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(target, "wb") as file:
        file.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(out)))
        file.write(struct.pack("<I4s", len(text), b"JSON") + text)
        file.write(struct.pack("<I4s", len(out), b"BIN\0") + out)
    print(f"{target}: {len(document['skins'][0]['joints'])} bones, {28 + len(text) + len(out)} bytes")


main(*sys.argv[1:])
