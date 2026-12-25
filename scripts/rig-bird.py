"""Give a light model of a bird in flight a skeleton and its flight loops, for the map app's birds seen from above.

Run with Blender, headless, on a model `scripts/optimize-model.py` made light (`<triangles> <pixels> bake`):

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/rig-bird.py -- <light.glb> <output.glb> <species>

The model that comes out:
- lies flat at the size of the living bird (`SPECIES`: its wingspan), in glTF's axes: back up (+Y), bill to -Z,
  its left wing at -X, the middle of its box at the origin. The source stands like a picture, bill up and back to
  the viewer, as the generator of these models leaves it; one that came out belly up (`flipped`) is turned over,
  and one that came out nose up or down (`level`) is levelled;
- has five bones, `Body`, `Shoulder.L`, `Wrist.L`, `Shoulder.R`, `Wrist.R`: a wing turns at the shoulder and
  bends at the wrist, which is all that shows from above. A species that fans its tail (`tail`) has two more,
  `Tail.L` and `Tail.R`, a half each, turned apart about the tail's base. A point follows at most two of them
  (`JOINT_BAND`);
- has two or three clips, and each is a loop: `Glide` (the wing for going somewhere), `Flap` (one wingbeat of
  steady flapping at the bird's own rate) and, for a bird that soars with a wing of its own for it, `Soar`
  (spread to circle on). They do not share a pose at their ends: the app goes from one to the other by mixing
  the poses over a moment. A bank is not a clip: the app rolls the whole bird by the turn it flies.

A species with `level` is posed from flat: its angles are how far the wing is from level, whatever pose its
scan was made in (a crow and a stork come out in a downstroke). The herring gull's are on top of its own pose.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

arguments = sys.argv[sys.argv.index("--") + 1 :]
source, target, species_name = arguments[0], arguments[1], arguments[2]

# A species.
# - `span` is its wingspan in metres. The herring gull's is the middle of the range in Svensson, Mullarney and
#   Zetterström, "Collins Bird Guide", 2nd edition; the others are the means of birds measured in the hand in
#   Alerstam and others, "Flight speeds among bird species", PLoS Biology 5 (2007), e197, Protocol S1.
# - `beats` is its wingbeats a second in flapping flight. The gull's 2.5 is a mean of counts in the field, from a
#   search result's summary of a note in The Condor 50 (1948). The crow's 3.4 is the rook's, its twin in size,
#   measured in cruising flight (Ling and others, J. R. Soc. Interface 15, 2018, 20180653, as a search result
#   summarised it). The buzzard's and the stork's are worked out: Pennycuick's equation
#   f = 1.08 m^(1/3) g^(1/2) b^-1 S^(-1/4) rho^(-1/3) (J. exp. Biol. 150, 1990, as a search result quoted it)
#   with the mass, span and wing area of Alerstam's list (buzzard 3.4, stork 2.9).
# - `shoulder` and `wrist` are where its wing's two joints are, as shares of the half span from the middle (by
#   eye from the model seen from above).
# - `glide`, `soar`: the arm's angle up from level (or from the scan's own), the hand's from the arm's line, and
#   how far the hand is drawn back (less than nothing: pushed forward), in degrees; and how far each half of the
#   tail is turned out. All by eye from film of the birds.
# - `flap`: the arm swings `arm` each way about `mean`; the hand swings `hand` each way from the arm's line and
#   `lag` of a beat behind it, so the tip trails; on the way up the hand is drawn back by up to `sweep`, which
#   shortens the wing as seen from above; the body rides `heave` metres each way against the wings. By eye.
SPECIES = {
    "herring-gull": {
        "name": "Herring Gull",
        "span": 1.36,
        "beats": 2.5,
        "frames_a_second": 30,
        "shoulder": 0.14,
        "wrist": 0.55,
        "glide": {"arm": 4.0, "hand": -7.0, "sweep": 0.0, "sway": 1.5},
        "flap": {"mean": 3.0, "arm": 24.0, "hand": 20.0, "lag": 0.2, "sweep": 14.0, "heave": 0.012},
    },
    "buzzard": {
        "name": "Common Buzzard",
        "span": 1.24,
        "beats": 3.4,
        "frames_a_second": 60,
        "shoulder": 0.15,
        "wrist": 0.55,
        "flipped": True,
        "level": True,
        # the scan's grey-brown is mauve in the map's light: a buzzard seen from above is a dark warm brown
        "tint": (0.92, 0.76, 0.56),
        # a shallow V with the tips up and the wing pushed forward, the tail fanned
        "soar": {"arm": 9.0, "hand": 9.0, "sweep": -5.0, "sway": 1.0, "tail": 13.0},
        # going somewhere: flatter, the hand drawn back, the tail closed
        "glide": {"arm": 3.0, "hand": -3.0, "sweep": 17.0, "sway": 0.8, "tail": -7.0},
        "flap": {"mean": 4.0, "arm": 27.0, "hand": 18.0, "lag": 0.18, "sweep": 14.0, "heave": 0.02, "tail": -5.0},
        "tail": True,
    },
    "carrion-crow": {
        "name": "Carrion Crow",
        "span": 0.91,
        "beats": 3.4,
        "frames_a_second": 60,
        "shoulder": 0.15,
        "wrist": 0.52,
        "level": True,
        # the scan is a dark grey, which the map's light makes a pigeon's: a crow is black
        "tint": (0.5, 0.5, 0.5),
        "glide": {"arm": 3.0, "hand": -4.0, "sweep": 8.0, "sway": 1.0},
        # deep beats
        "flap": {"mean": 4.0, "arm": 34.0, "hand": 25.0, "lag": 0.2, "sweep": 22.0, "heave": 0.025},
    },
    "white-stork": {
        "name": "White Stork",
        "span": 1.91,
        "beats": 2.9,
        "frames_a_second": 60,
        "shoulder": 0.13,
        "wrist": 0.55,
        "level": True,
        "soar": {"arm": 3.0, "hand": 8.0, "sweep": -3.0, "sway": 1.0},
        "glide": {"arm": 4.0, "hand": -6.0, "sweep": 10.0, "sway": 1.0},
        # slow deep beats
        "flap": {"mean": 3.0, "arm": 31.0, "hand": 24.0, "lag": 0.22, "sweep": 12.0, "heave": 0.05},
    },
}
# Half the width of the band across a joint in which a point follows both bones, as a share of the half span
# (by eye: narrower and the wing creases at the joint, wider and the body's side lifts with the wing).
JOINT_BAND = 0.05
# Half the width of the slice of the wing a joint's place is measured in, as a share of the half span.
SLICE = 0.03
# Half the width of the tail's middle, in which a point follows both halves, as a share of the half span.
TAIL_MIDDLE = 0.04
# How long a gliding and a soaring clip last, in seconds: the wings breathe once.
GLIDE_SECONDS = 4.0
# The step a levelled scan's picture is rounded to in each colour, of 255: a few tones are the map's drawing,
# and the buzzard's feathers packed to 435 KB as a PNG without it (by eye: at 16 the bars of its tail banded).
TONE_STEP = 10

species = SPECIES[species_name]

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.fps = species["frames_a_second"]
bpy.ops.import_scene.gltf(filepath=source)
bird = next(item for item in bpy.data.objects if item.type == "MESH")
bird.name = species["name"]
bpy.ops.object.select_all(action="DESELECT")
bird.select_set(True)
bpy.context.view_layer.objects.active = bird
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)


def moved(into):
    """The bird's points and the normals it carries, moved by a rotation."""
    bird.data.transform(into.to_4x4())
    bird.data.update()


if bird.dimensions.y < bird.dimensions.z:
    # standing like a picture, bill up and back to the viewer (Blender's -Y): laid flat, bill to +Y, back up
    moved(Matrix(((1.0, 0.0, 0.0), (0.0, 0.0, 1.0), (0.0, -1.0, 0.0))))
if species.get("flipped"):
    # belly up: turned over about the way forward
    moved(Matrix(((-1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, -1.0))))
if species.get("level"):
    # the body's line, fitted to the points near the middle, made level
    near = [vertex.co for vertex in bird.data.vertices if abs(vertex.co.x) < 0.08 * bird.dimensions.x / 2]
    middle_y = sum(point.y for point in near) / len(near)
    middle_z = sum(point.z for point in near) / len(near)
    slope = sum((point.y - middle_y) * (point.z - middle_z) for point in near) / sum(
        (point.y - middle_y) ** 2 for point in near
    )
    print(f"{species['name']}: the scan's nose is {math.degrees(math.atan(slope)):.1f} degrees up")
    moved(Matrix.Rotation(-math.atan(slope), 3, "X"))

written_picture = None
if species.get("level"):
    import numpy

    # the picture's colours rounded, saved and loaded again, so the exporter writes it as it now is
    texture = next(
        node for node in bird.material_slots[0].material.node_tree.nodes if node.type == "TEX_IMAGE"
    )
    colour = numpy.empty(len(texture.image.pixels), dtype=numpy.float32)
    texture.image.pixels.foreach_get(colour)
    step = TONE_STEP / 255.0
    tinted = colour.reshape(-1, 4) * numpy.array((*species.get("tint", (1.0, 1.0, 1.0)), 1.0), numpy.float32)
    rounded = numpy.minimum(numpy.round(tinted.ravel() / step) * step, 1.0).astype(numpy.float32)
    rounded[3::4] = 1.0
    picture = bpy.data.images.new("tones", *texture.image.size, alpha=True)
    picture.pixels.foreach_set(rounded)
    written_picture = os.path.splitext(target)[0] + "-colour.png"
    picture.filepath_raw = written_picture
    picture.file_format = "PNG"
    picture.save()
    bpy.data.images.remove(picture)
    old = texture.image
    texture.image = bpy.data.images.load(written_picture)
    bpy.data.images.remove(old)

points = [vertex.co.copy() for vertex in bird.data.vertices]
low = Vector(min(point[axis] for point in points) for axis in range(3))
high = Vector(max(point[axis] for point in points) for axis in range(3))
middle = (low + high) / 2
scale = species["span"] / (high.x - low.x)
for vertex in bird.data.vertices:
    vertex.co = (vertex.co - middle) * scale
bird.data.update()
half = species["span"] / 2
points = [vertex.co.copy() for vertex in bird.data.vertices]


def along(share):
    """Where the wing's joint at `share` of the half span is: a quarter of the chord behind the leading edge,
    in the middle of the wing's thickness, from the points of both wings within `SLICE` of it (a light model
    has few points: a narrower slice of the gull's 600 triangles missed its trailing edge)."""
    near = [point for point in points if abs(abs(point.x) / half - share) < SLICE]
    front, back = max(point.y for point in near), min(point.y for point in near)
    return front - 0.25 * (front - back), sum(point.z for point in near) / len(near)


shoulder_at, wrist_at = along(species["shoulder"]), along(species["wrist"])
tip_at = along(0.97)
# the wing's trailing edge where it leaves the body: what lies behind it this near the middle is the tail
beside_the_body = species["shoulder"] + 2 * JOINT_BAND
root = [point for point in points if beside_the_body + SLICE < abs(point.x) / half < beside_the_body + 5 * SLICE]
trailing_edge = min(point.y for point in root)

# how far up from level the scan's own wing is, at the arm and at the hand from the arm's line
arm_is = math.atan2(wrist_at[1] - shoulder_at[1], (species["wrist"] - species["shoulder"]) * half)
hand_is = math.atan2(tip_at[1] - wrist_at[1], (0.97 - species["wrist"]) * half) - arm_is
if not species.get("level"):
    arm_is = hand_is = 0.0
print(f"{species['name']}: the scan's arm is {math.degrees(arm_is):.1f} up and its hand {math.degrees(hand_is):.1f} more")

skeleton_data = bpy.data.armatures.new(species["name"] + " Skeleton")
skeleton = bpy.data.objects.new(species["name"] + " Skeleton", skeleton_data)
scene.collection.objects.link(skeleton)
bpy.context.view_layer.objects.active = skeleton
bpy.ops.object.mode_set(mode="EDIT")
body = skeleton_data.edit_bones.new("Body")
body.head, body.tail = (0.0, -0.1 * half, 0.0), (0.0, 0.1 * half, 0.0)
for side, sign in (("L", -1.0), ("R", 1.0)):
    arm = skeleton_data.edit_bones.new("Shoulder." + side)
    arm.head = (sign * species["shoulder"] * half, shoulder_at[0], shoulder_at[1])
    arm.tail = (sign * species["wrist"] * half, wrist_at[0], wrist_at[1])
    arm.parent = body
    hand = skeleton_data.edit_bones.new("Wrist." + side)
    hand.head = arm.tail
    hand.tail = (sign * half, tip_at[0], tip_at[1])
    hand.parent = arm
    if species.get("tail"):
        tail = skeleton_data.edit_bones.new("Tail." + side)
        tail.head = (0.0, trailing_edge, shoulder_at[1])
        tail.tail = (sign * 0.05 * half, trailing_edge - 0.25 * half, shoulder_at[1])
        tail.parent = body
bpy.ops.object.mode_set(mode="OBJECT")


def eased(start, end, value):
    share = min(1.0, max(0.0, (value - start) / (end - start)))
    return share * share * (3.0 - 2.0 * share)


groups = {bone.name: bird.vertex_groups.new(name=bone.name) for bone in skeleton_data.bones}
for vertex in bird.data.vertices:
    point = vertex.co
    out = abs(point.x) / half
    side = "L" if point.x < 0.0 else "R"
    on_wing = eased(species["shoulder"] - JOINT_BAND, species["shoulder"] + JOINT_BAND, out)
    if out < beside_the_body + SLICE:
        on_wing *= eased(trailing_edge - JOINT_BAND * half, trailing_edge, point.y)
    on_hand = eased(species["wrist"] - JOINT_BAND, species["wrist"] + JOINT_BAND, out)
    weights = (
        ("Body", 1.0 - on_wing),
        ("Shoulder." + side, on_wing * (1.0 - on_hand)),
        ("Wrist." + side, on_wing * on_hand),
    )
    if species.get("tail") and out < beside_the_body + SLICE:
        on_tail = eased(trailing_edge, trailing_edge - JOINT_BAND * half, point.y)
        if on_tail >= 1.0:
            right = min(1.0, max(0.0, 0.5 + point.x / (2.0 * TAIL_MIDDLE * half)))
            weights = (("Tail.L", 1.0 - right), ("Tail.R", right))
        elif on_tail > 0.0:
            weights = (("Body", 1.0 - on_tail), ("Tail." + side, on_tail))
    for name, weight in weights:
        if weight > 0.0:
            groups[name].add([vertex.index], weight, "REPLACE")
bird.parent = skeleton
bird.modifiers.new("skeleton", "ARMATURE").object = skeleton

FORWARD, UP = Vector((0.0, 1.0, 0.0)), Vector((0.0, 0.0, 1.0))
rest = {bone.name: bone.matrix_local.to_quaternion() for bone in skeleton_data.bones}


def turned(name, *turns):
    """The pose of a bone turned, one turn after the other, by an angle about an axis given in the bird's own
    axes at rest (which the bone's parent carries with it)."""
    whole = Quaternion()
    for axis, angle in turns:
        whole = Quaternion(axis, angle) @ whole
    return rest[name].inverted() @ whole @ rest[name]


def wings(arm, hand, sweep, tail):
    """The pose of both wings and the tail: the arm lifted by `arm` and the hand by `hand` more, the hand drawn
    back by `sweep`, each half of the tail turned out by `tail`, each side the mirror of the other. Angles in
    radians, from level for a levelled scan and from the scan's own pose otherwise."""
    pose = {}
    for side, sign in (("L", -1.0), ("R", 1.0)):
        # lifting the left wing (at -X) is a turn about the way forward by a positive angle
        pose["Shoulder." + side] = turned("Shoulder." + side, (FORWARD, -sign * (arm - arm_is)))
        pose["Wrist." + side] = turned(
            "Wrist." + side, (FORWARD, -sign * (hand - hand_is)), (UP, sign * sweep)
        )
        if species.get("tail"):
            # a point behind the base goes towards +X by a positive turn about the way up
            pose["Tail." + side] = turned("Tail." + side, (UP, sign * tail))
    return pose


def steady(posture):
    """A clip of a held wing: the wings breathe by the posture's `sway` once over the clip."""

    def pose(phase):
        sway = math.radians(posture["sway"]) * math.sin(2.0 * math.pi * phase)
        return (
            wings(
                math.radians(posture["arm"]) + sway,
                math.radians(posture["hand"]) - sway,
                math.radians(posture["sweep"]),
                math.radians(posture.get("tail", 0.0)),
            ),
            0.0,
        )

    return pose


def flap(phase):
    turn = 2.0 * math.pi
    stroke = species["flap"]
    arm = math.radians(stroke["mean"]) + math.radians(stroke["arm"]) * math.sin(turn * phase)
    hand = math.radians(species["glide"]["hand"]) + math.radians(stroke["hand"]) * math.sin(
        turn * (phase - stroke["lag"])
    )
    # the arm rises while its angle's cosine is over nothing; the hand is drawn back most in the middle of that
    rising = max(0.0, math.cos(turn * (phase - stroke["lag"] / 2)))
    sweep = math.radians(stroke["sweep"]) * rising * rising
    return (
        wings(arm, hand, sweep, math.radians(stroke.get("tail", 0.0))),
        -stroke["heave"] * math.sin(turn * phase),
    )


skeleton.animation_data_create()
for bone in skeleton.pose.bones:
    bone.rotation_mode = "QUATERNION"
frames_a_second = species["frames_a_second"]
glide_frames = round(GLIDE_SECONDS * frames_a_second)
clips = [("Glide", glide_frames, steady(species["glide"]))]
if "soar" in species:
    clips.append(("Soar", glide_frames, steady(species["soar"])))
clips.append(("Flap", round(frames_a_second / species["beats"]), flap))
for name, frames, pose_at in clips:
    action = bpy.data.actions.new(name)
    skeleton.animation_data.action = action
    for frame in range(frames + 1):
        pose, heave = pose_at(frame / frames)
        for bone_name, turn in pose.items():
            skeleton.pose.bones[bone_name].rotation_quaternion = turn
            skeleton.pose.bones[bone_name].keyframe_insert("rotation_quaternion", frame=frame)
        # the body bone points forward, so its own Z is the bird's up, the other way round
        skeleton.pose.bones["Body"].location = rest["Body"].inverted() @ Vector((0.0, 0.0, heave))
        skeleton.pose.bones["Body"].keyframe_insert("location", frame=frame)
    track = skeleton.animation_data.nla_tracks.new()
    track.name = name
    track.strips.new(name, 0, action).name = name
    track.mute = True
    skeleton.animation_data.action = None
    print(f"{name}: {frames} frames, {frames / frames_a_second:.3f} s")
for bone in skeleton.pose.bones:
    bone.rotation_quaternion = Quaternion()
    bone.location = (0.0, 0.0, 0.0)

followed = max(sum(1 for group in vertex.groups if group.weight > 0.0) for vertex in bird.data.vertices)
triangles = sum(len(polygon.vertices) - 2 for polygon in bird.data.polygons)
print(f"{species['name']}: {triangles} triangles, span {species['span']} m, a point follows at most {followed} bones")
print(f"shoulder {shoulder_at}, wrist {wrist_at}, tip {tip_at}, trailing edge {trailing_edge:.3f}")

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
)
if written_picture:
    os.remove(written_picture)
