"""Give a rigged four-legged animal of the map (hare, fox, roe deer, sheep, cow) its run: the loop `Run` and how far
one round of it carries, `stride_run`, written into the model `rig-wild.py` or `rig-animal.py` made.

    python3 scripts/run-gait.py art/map/animals/<species>.glb [<species>-far.glb ...]

Run it again after either rig script: a `Run` already there is replaced. Nothing else of the file changes, not a
byte of its points, picture or other loops, so no pose of those moves. Plain Python, no Blender.

A run is not a fast walk: the feet are down a small share of a stride (`duty`) and the body is in the air between, so
one stride carries several times as far as the legs reach. A foot on the ground goes back under the body as fast as
the body goes on, so it does not slide. The strides, duties and every angle are by eye.
"""

import json
import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from leg_joints import held_tilt  # noqa: E402

TAU = 2.0 * math.pi
KEYS = 48
# how high a point of a standing foot may be and still be its sole, in metres
SOLE = 0.012

# `stride` metres; per pair of legs the share of a stride it is down (`duty`), when each foot lands (`lands`, left
# and right), where the middle of its time on the ground is ahead of the hip (`ahead`, metres) and how high it is
# lifted; how far the body sinks (`crouch`), goes up and down (`bounce`, twice a stride) and tips (`pitch`, degrees,
# the most nose-up at `rears`). `tilt` is for a leg with a wrist or heel of its own (`rig-wild.py`): how the long bone of
# the foot stands as the foot lands, as it leaves and as it is folded most, degrees, more than 0 with its top ahead of
# the ball; `rump` how a hare's hindquarters are turned as its hind feet land and leave (less than 0 with the feet back),
# and `lean` how much farther forward than it sits its body is. The neck's and head's pitch (degrees, nose down is
# minus), the ears', the tail's (less than 0 is raised).
GAITS = {
    # the half-bound of a hare: both hind feet together, thrown forward past the forefeet
    "hare": {
        "stride": 2.2,
        "hind": {"duty": 0.13, "lands": (0.0, 0.03), "ahead": -0.05, "lift": 0.055, "tilt": (-72.0, 25.0, -45.0)},
        "front": {"duty": 0.09, "lands": (0.42, 0.52), "ahead": 0.0, "lift": 0.05, "tilt": (-42.0, 40.0, 95.0)},
        "rump": (-4.0, -34.0), "lean": -16.0,
        "crouch": 0.015, "bounce": 0.025, "pitch": 11.0, "rears": 0.22,
        "neck": -28.0, "head": 12.0, "ears": -35.0, "tail": 0.0,
    },
    "fox": {
        "stride": 2.0,
        "hind": {"duty": 0.17, "lands": (0.0, 0.09), "ahead": 0.02, "lift": 0.07, "tilt": (-35.0, 32.0, 60.0)},
        "front": {"duty": 0.15, "lands": (0.44, 0.55), "ahead": 0.0, "lift": 0.06, "tilt": (-32.0, 40.0, 95.0)},
        "crouch": 0.045, "bounce": 0.02, "pitch": 7.0, "rears": 0.22,
        "neck": -18.0, "head": 10.0, "ears": -25.0, "tail": -26.0,
    },
    # a roe deer bounds: high, all four feet gathered under it
    "roe-deer": {
        "stride": 3.0,
        "hind": {"duty": 0.17, "lands": (0.0, 0.05), "ahead": 0.0, "lift": 0.13, "tilt": (-22.0, 28.0, 45.0)},
        "front": {"duty": 0.15, "lands": (0.42, 0.52), "ahead": 0.0, "lift": 0.10, "tilt": (-26.0, 32.0, 100.0)},
        "crouch": 0.06, "bounce": 0.05, "pitch": 9.0, "rears": 0.22,
        "neck": -12.0, "head": 8.0, "ears": -20.0, "tail": -25.0,
    },
    "sheep": {
        "stride": 1.5,
        "hind": {"duty": 0.24, "lands": (0.0, 0.1), "ahead": 0.0, "lift": 0.07},
        "front": {"duty": 0.23, "lands": (0.45, 0.57), "ahead": 0.0, "lift": 0.07},
        "crouch": 0.05, "bounce": 0.025, "pitch": 5.0, "rears": 0.22,
        "neck": -10.0, "head": 6.0, "ears": 0.0, "tail": 0.0,
    },
    "cow": {
        "stride": 2.8,
        "hind": {"duty": 0.28, "lands": (0.0, 0.12), "ahead": 0.0, "lift": 0.14},
        "front": {"duty": 0.27, "lands": (0.47, 0.6), "ahead": 0.0, "lift": 0.14},
        "crouch": 0.09, "bounce": 0.035, "pitch": 4.0, "rears": 0.22,
        "neck": -8.0, "head": 5.0, "ears": 0.0, "tail": -30.0,
    },
}


def times(one, other):
    """One turn after another, quaternions [x, y, z, w]."""
    ax, ay, az, aw = one
    bx, by, bz, bw = other
    return [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]


def back(turn):
    return [-turn[0], -turn[1], -turn[2], turn[3]]


def turned(turn, point):
    x, y, z, _ = times(times(turn, [*point, 0.0]), back(turn))
    return [x, y, z]


def pitched(angle):
    """A turn about the animal's right, nose up for more than 0 (glTF's y is up and it faces -z)."""
    return [math.sin(angle / 2.0), 0.0, 0.0, math.cos(angle / 2.0)]


def plus(one, other):
    return [a + b for a, b in zip(one, other)]


def minus(one, other):
    return [a - b for a, b in zip(one, other)]


def slant(way):
    """The angle of a way in the plane the legs swing in, as `pitched` turns it."""
    return math.atan2(way[2], way[1])


class Rig:
    def __init__(self, nodes):
        self.nodes = nodes
        self.named = {node["name"]: index for index, node in enumerate(nodes) if "name" in node}
        self.parent = {}
        for index, node in enumerate(nodes):
            for child in node.get("children", []):
                self.parent[child] = index
        self.place, self.turn = {}, {}
        for index in range(len(nodes)):
            self.rest(index)

    def rest(self, index):
        if index in self.place:
            return
        node = self.nodes[index]
        place = node.get("translation", [0.0, 0.0, 0.0])
        turn = node.get("rotation", [0.0, 0.0, 0.0, 1.0])
        if index in self.parent:
            above = self.parent[index]
            self.rest(above)
            place = plus(self.place[above], turned(self.turn[above], place))
            turn = times(self.turn[above], turn)
        self.place[index], self.turn[index] = place, turn


def swung(share, reach, stride, down):
    """Where a foot in the air is ahead of the middle of its ground, `share` of its swing gone: it leaves and meets
    the ground at the ground's own speed (a cubic with those two ends)."""
    speed = -stride * (1.0 - down)
    s, s2, s3 = share, share * share, share * share * share
    return (
        (2 * s3 - 3 * s2 + 1) * -reach
        + (s3 - 2 * s2 + s) * speed
        + (-2 * s3 + 3 * s2) * reach
        + (s3 - s2) * speed
    )


def eased(start, end, value):
    share = min(1.0, max(0.0, (value - start) / (end - start)))
    return share * share * (3.0 - 2.0 * share)


def heel_tilt(tilts, since, down):
    """The tilt of a foot's long bone `since` its foot landed, `down` the share of the stride it is on the ground,
    radians: the heel goes on over the planted ball, folds up behind in the air and stretches out again to land."""
    land, leave, fold = (math.radians(angle) for angle in tilts)
    if since < down:
        return land + (leave - land) * eased(0.0, 1.15, since / down) / eased(0.0, 1.15, 1.0)
    share = (since - down) / (1.0 - down)
    tilt = land + (leave - land) * (1.0 - eased(0.35, 0.95, share))
    return tilt + (fold - tilt) * eased(0.0, 0.4, share) * (1.0 - eased(0.45, 0.95, share))


def values_of(document, binary, accessor, code, count):
    accessor = document["accessors"][accessor]
    start = document["bufferViews"][accessor["bufferView"]]["byteOffset"] + accessor.get("byteOffset", 0)
    flat = struct.unpack_from(f"<{accessor['count'] * count}{code}", binary, start)
    return [flat[at : at + count] for at in range(0, len(flat), count)]


def standing(document, binary):
    """The rig as the animal stands, at the first key of its loop `Stand`: a scan may hold a paw up."""
    nodes = [dict(node) for node in document["nodes"]]
    stand = next(run for run in document["animations"] if run["name"] == "Stand")
    for channel in stand["channels"]:
        path = channel["target"]["path"]
        if path in ("rotation", "translation"):
            output = stand["samplers"][channel["sampler"]]["output"]
            count = 4 if path == "rotation" else 3
            nodes[channel["target"]["node"]][path] = list(values_of(document, binary, output, "f", count)[0])
    return Rig(nodes)


def soles(document, binary, rig, stood):
    """The points each lowest leg joint carries that are at the ground as the animal stands, from the joint, in its own
    frame."""
    parts = document["meshes"][0]["primitives"][0]["attributes"]

    def values(name, code, count):
        return values_of(document, binary, parts[name], code, count)

    joints = document["skins"][0]["joints"]
    found = {}
    for point, held, weights in zip(
        values("POSITION", "f", 3), values("JOINTS_0", "B", 4), values("WEIGHTS_0", "f", 4)
    ):
        joint = joints[held[max(range(4), key=lambda at: weights[at])]]
        apart = turned(back(rig.turn[joint]), minus(point, rig.place[joint]))
        if stood.place[joint][1] + turned(stood.turn[joint], apart)[1] < SOLE:
            found.setdefault(joint, []).append(apart)
    return found


def gallop(rig, gait, soles, stood):
    """The turns of every joint that moves, and the body's places, at each key."""
    turns = {}
    places = []
    body = rig.named["Body"]
    lean = math.radians(gait.get("lean", 0.0))
    for key in range(KEYS + 1):
        phase = key / KEYS
        pitch = math.radians(gait["pitch"]) * math.cos(TAU * (phase - gait["rears"])) + lean
        # highest in the air: after the hind feet push off and after the forefeet do
        up = gait["bounce"] * math.cos(TAU * 2.0 * (phase - gait["rears"] - 0.05)) - gait["crouch"]
        place = plus(rig.place[body], [0.0, up, 0.0])
        tip = pitched(pitch)
        now = {body: times(tip, rig.turn[body])}
        places.append(place)

        def at_rest_on_body(index):
            return plus(place, turned(tip, minus(rig.place[index], rig.place[body])))

        rump = rig.named.get("Rump")
        rear = tip
        if rump is not None:
            # tucked under as the hind feet land, thrown back as they leave
            tucked, thrown = (math.radians(angle) for angle in gait["rump"])
            duty = gait["hind"]["duty"] + gait["hind"]["lands"][1]
            gone = eased(-0.02, duty, phase) * (1.0 - eased(duty + 0.12, 0.9, phase))
            rear = times(tip, pitched(tucked + (thrown - tucked) * gone))
            now[rump] = times(rear, rig.turn[rump])

        for pair in ("hind", "front"):
            legs = gait[pair]
            for side, lands in zip("LR", legs["lands"]):
                name = pair.capitalize()
                upper, lower = rig.named[f"{name}Upper{side}"], rig.named[f"{name}Lower{side}"]
                foot = rig.named.get(f"{name}Foot{side}")
                if foot is not None:
                    # the feet of a pair are as high as the one that stands
                    ankle = [*rig.place[foot]]
                    ankle[1] = stood.place[foot][1]
                else:
                    # a leg of two bones stands on the end of the lower one
                    along = turned(rig.turn[lower], [0.0, 1.0, 0.0])
                    far = (rig.place[lower][1] - 0.02) / -along[1]
                    ankle = plus(rig.place[lower], [part * far for part in along])
                cannon = rig.named.get(f"{name}Cannon{side}")
                hip = at_rest_on_body(upper)
                if rump is not None and pair == "hind":
                    hip = plus(at_rest_on_body(rump), turned(rear, minus(rig.place[upper], rig.place[rump])))
                down = legs["duty"]
                since = (phase - lands) % 1.0
                reach = gait["stride"] * down / 2.0
                lifted, trailing = 0.0, 0.0
                if since < down:
                    ahead = reach - gait["stride"] * since
                else:
                    share = (since - down) / (1.0 - down)
                    # no further out than the leg goes
                    ahead = swung(share, reach, gait["stride"], down)
                    limit = reach * 1.25
                    ahead = limit * math.tanh(ahead / limit) if abs(ahead) > reach else ahead
                    lifted = legs["lift"] * math.sin(math.pi * share) ** 0.7  # soon clear of the ground
                    trailing = math.radians(55.0) * math.sin(math.pi * min(1.0, share * 1.6)) ** 2
                    if share > 0.625:
                        trailing = 0.0
                # with a wrist or heel the two bones above end there, and its long bone goes on to the ball of the foot
                long_from = rig.place[foot] if foot is not None else ankle
                heel, tilt = ankle, 0.0
                if cannon is not None:
                    tilt = heel_tilt(legs["tilt"], since, down)
                    heel = rig.place[cannon]
                    long = math.dist(heel[1:], long_from[1:])
                    if since >= down:
                        trailing += 0.6 * max(0.0, tilt - math.radians(legs["tilt"][1]))
                middle = rig.place[upper][2] - legs["ahead"]
                # the two bones from the hip to the ankle, the joint between bending the way it does at rest
                first = math.dist(rig.place[upper][1:], rig.place[lower][1:])
                second = math.dist(rig.place[lower][1:], heel[1:])
                rest_way = minus(heel, rig.place[upper])
                rest_first = minus(rig.place[lower], rig.place[upper])
                rest_second = minus(heel, rig.place[lower])
                # an elbow and a hock point back; a stifle, and the knee of a foreleg of two bones, forward
                bend = 1.0 if (pair == "front") == (cannon is None) else -1.0
                last = lower if foot is None else foot
                raised = lifted
                # the ankle is put where the sole, however the foot is turned, is as high as it is lifted
                def reached(tilt):
                    """Where the two bones go for a tilt of the long one: the first's slant, the knee, the heel."""
                    over = [0.0, long * math.cos(tilt), -long * math.sin(tilt)] if cannon is not None else [0.0] * 3
                    way = minus(plus([ankle[0], ankle[1] + raised, middle - ahead], over), hip)
                    length = min(math.hypot(way[1], way[2]), (first + second) * 0.999)
                    length = max(length, abs(first - second) * 1.05)
                    corner = math.acos(
                        max(-1.0, min(1.0, (first**2 + length**2 - second**2) / (2 * first * length)))
                    )
                    first_slant = slant(way) + math.copysign(corner, bend)
                    knee = plus(hip, [0.0, first * math.cos(first_slant), first * math.sin(first_slant)])
                    end = plus(hip, [0.0, length * math.cos(slant(way)), length * math.sin(slant(way))])
                    return over, first_slant, knee, end

                def slants(tilt):
                    over, _, knee, end = reached(tilt)
                    return slant(minus(end, knee)), slant([-part for part in over])

                for _ in range(6):
                    held = tilt if cannon is None else held_tilt(pair, tilt, slants)
                    over, first_slant, knee, end = reached(held)
                    now[upper] = times(pitched(first_slant - slant(rest_first)), rig.turn[upper])
                    now[lower] = times(
                        pitched(slant(minus(end, knee)) - slant(rest_second)), rig.turn[lower]
                    )
                    if cannon is not None:
                        rest_long = minus(long_from, heel)
                        now[cannon] = times(pitched(slant([-part for part in over]) - slant(rest_long)), rig.turn[cannon])
                        end = minus(end, over)
                    if foot is not None:
                        # flat as it stands
                        now[foot] = times(pitched(-trailing), stood.turn[foot])
                    joint = knee if foot is None else end
                    lowest = min(
                        (joint[1] + turned(now[last], point)[1] for point in soles.get(last, [])),
                        default=lifted,
                    )
                    raised += lifted - lowest
        # the neck goes against the body's tipping, so the head stays about level
        counter = -0.7 * (pitch - lean) - 0.4 * lean
        extra = {
            "Neck": math.radians(gait["neck"]) + counter,
            "Head": math.radians(gait["neck"] + gait["head"]) + counter,
            "EarL": math.radians(gait["neck"] + gait["head"] - gait["ears"]) + counter,
            "EarR": math.radians(gait["neck"] + gait["head"] - gait["ears"]) + counter,
            "Tail": math.radians(gait["tail"]) - 0.5 * (pitch - lean),
        }
        for name, angle in extra.items():
            if name in rig.named:
                now[rig.named[name]] = times(rear if name == "Tail" else tip, times(pitched(angle), rig.turn[rig.named[name]]))
        for index, turn in now.items():
            above = rig.parent.get(index)
            held = now.get(above, rig.turn[above]) if above is not None else [0.0, 0.0, 0.0, 1.0]
            local = times(back(held), turn)
            kept = turns.setdefault(index, [])
            # the short way round from the key before
            if kept and sum(a * b for a, b in zip(kept[-1], local)) < 0.0:
                local = [-part for part in local]
            kept.append(local)
    return turns, places


def write(path):
    data = open(path, "rb").read()
    size = struct.unpack("<I", data[12:16])[0]
    document = json.loads(data[20 : 20 + size])
    binary = data[28 + size :]
    skeleton = next(node for node in document["nodes"] if "stride_walk" in node.get("extras", {}))
    species = skeleton["name"].removesuffix(" skeleton")
    gait = GAITS[species]
    before = next((run for run in document["animations"] if run["name"] == "Run"), None)
    if before is not None:
        # it was the last thing written
        first = document["accessors"][before["samplers"][0]["input"]]["bufferView"]
        accessor = before["samplers"][0]["input"]
        binary = binary[: document["bufferViews"][first]["byteOffset"]]
        del document["bufferViews"][first:]
        del document["accessors"][accessor:]
        document["animations"].remove(before)
    binary = binary[: document["buffers"][0]["byteLength"]]
    binary = bytearray(binary + b"\0" * (-len(binary) % 4))

    def add(values, kind):
        flat = [part for value in values for part in (value if isinstance(value, list) else [value])]
        document["bufferViews"].append(
            {"buffer": 0, "byteOffset": len(binary), "byteLength": 4 * len(flat)}
        )
        binary.extend(struct.pack(f"<{len(flat)}f", *flat))
        accessor = {
            "bufferView": len(document["bufferViews"]) - 1,
            "componentType": 5126,
            "count": len(values),
            "type": kind,
        }
        if kind == "SCALAR":
            accessor.update(min=[min(flat)], max=[max(flat)])
        document["accessors"].append(accessor)
        return len(document["accessors"]) - 1

    rig = Rig(document["nodes"])
    stood = standing(document, binary)
    turns, places = gallop(rig, gait, soles(document, binary, rig, stood), stood)
    clock = add([key / KEYS for key in range(KEYS + 1)], "SCALAR")
    run = {"name": "Run", "channels": [], "samplers": []}

    def track(node, what, output):
        run["samplers"].append({"input": clock, "interpolation": "LINEAR", "output": output})
        run["channels"].append(
            {"sampler": len(run["samplers"]) - 1, "target": {"node": node, "path": what}}
        )

    body = next(index for index, node in enumerate(document["nodes"]) if node.get("name") == "Body")
    track(body, "translation", add(places, "VEC3"))
    for node, values in turns.items():
        track(node, "rotation", add(values, "VEC4"))
    document["animations"].append(run)
    skeleton["extras"]["stride_run"] = gait["stride"]
    document["buffers"][0]["byteLength"] = len(binary)
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = 12 + 8 + len(text) + 8 + len(binary)
    with open(path, "wb") as out:
        out.write(struct.pack("<4sII", b"glTF", 2, whole))
        out.write(struct.pack("<I4s", len(text), b"JSON") + text)
        out.write(struct.pack("<I4s", len(binary), b"BIN\0") + binary)
    print(f"{path}: Run, {gait['stride']} m a stride, {len(run['channels'])} tracks")


for path in sys.argv[1:]:
    write(path)
