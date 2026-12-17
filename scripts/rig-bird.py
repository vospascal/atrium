"""Give a light model of a bird in flight a skeleton and its flight loops, for the map app's birds seen from above.

Run with Blender, headless, on a model `scripts/optimize-model.py` made light (`<triangles> <pixels> bake`):

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/rig-bird.py -- <light.glb> <output.glb> <species>

The model that comes out:
- lies flat at the size of the living bird (`SPECIES`: its wingspan), in glTF's axes: back up (+Y), bill to -Z,
  its left wing at -X, the middle of its box at the origin. The source stands like a picture, bill up and back to
  the viewer, as the generator of these models leaves it;
- has five bones, `Body`, `Shoulder.L`, `Wrist.L`, `Shoulder.R`, `Wrist.R`: a wing turns at the shoulder and
  bends at the wrist, which is all that shows from above. A point follows at most two of them: the body and the
  arm across the shoulder, the arm and the hand across the wrist (`JOINT_BAND`);
- has two clips, and each is a loop: `Glide`, and `Flap`, one wingbeat of steady flapping at the bird's own
  rate. They do not share a pose at their ends: the app goes from one to the other by mixing the two poses over
  a moment. A bank is not a clip: the app rolls the whole bird by the turn it flies.
"""

import math
import sys

import bpy
from mathutils import Quaternion, Vector

arguments = sys.argv[sys.argv.index("--") + 1 :]
source, target, species_name = arguments[0], arguments[1], arguments[2]

# A species: its wingspan in metres (the middle of the range in Svensson, Mullarney and Zetterström, "Collins
# Bird Guide", 2nd edition), its wingbeats a second in steady flapping flight, and where its wing's two joints
# are, as shares of the half span from the middle (by eye from the model seen from above).
# The herring gull's rate is the mean of counts in the field, 2.5 strokes a second (range 1.8 to 3.3), as a
# search result summarised a note in The Condor 50 (1948), pages 148 to 151; the note itself was not read.
# Pennycuick's tables (J. exp. Biol. 150, 1990 and 199, 1996) are the better source and could not be opened.
SPECIES = {
    "herring-gull": {"name": "Herring Gull", "span": 1.36, "beats": 2.5, "shoulder": 0.14, "wrist": 0.55},
}
# Half the width of the band across a joint in which a point follows both bones, as a share of the half span
# (by eye: narrower and the wing creases at the joint, wider and the body's side lifts with the wing).
JOINT_BAND = 0.05
# Half the width of the slice of the wing a joint's place is measured in, as a share of the half span.
SLICE = 0.03
# The frames a second the clips are sampled at.
FRAMES_A_SECOND = 30
# The glide, all by eye from film of gulls: the arm is held a little up and the hand a little down from it (a
# gull's wing is kinked at the wrist), and both breathe by `GLIDE_SWAY` over `GLIDE_SECONDS`.
GLIDE_ARM = math.radians(4.0)
GLIDE_HAND = math.radians(-7.0)
GLIDE_SWAY = math.radians(1.5)
GLIDE_SECONDS = 4.0
# The wingbeat, all by eye: the arm swings `FLAP_ARM` each way about `FLAP_ARM_MEAN`; the hand swings
# `FLAP_HAND` each way from the arm's line and `FLAP_HAND_LAG` of a beat behind it, so the tip trails; on the
# way up the hand is drawn back by up to `FLAP_SWEEP`, which shortens the wing as seen from above; the body
# rides `FLAP_HEAVE` metres each way against the wings.
FLAP_ARM = math.radians(24.0)
FLAP_ARM_MEAN = math.radians(3.0)
FLAP_HAND = math.radians(20.0)
FLAP_HAND_LAG = 0.2
FLAP_SWEEP = math.radians(14.0)
FLAP_HEAVE = 0.012

species = SPECIES[species_name]

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.fps = FRAMES_A_SECOND
bpy.ops.import_scene.gltf(filepath=source)
bird = next(item for item in bpy.data.objects if item.type == "MESH")
bird.name = species["name"]
bpy.ops.object.select_all(action="DESELECT")
bird.select_set(True)
bpy.context.view_layer.objects.active = bird
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
if bird.dimensions.y < bird.dimensions.z:
    # standing like a picture, bill up and back to the viewer (Blender's -Y): laid flat, bill to +Y, back up
    for vertex in bird.data.vertices:
        vertex.co = Vector((vertex.co.x, vertex.co.z, -vertex.co.y))
    bird.data.update()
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
    for name, weight in (
        ("Body", 1.0 - on_wing),
        ("Shoulder." + side, on_wing * (1.0 - on_hand)),
        ("Wrist." + side, on_wing * on_hand),
    ):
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


def wings(arm, hand, sweep):
    """The pose of both wings: the arm lifted by `arm` and the hand by `hand` more, the hand drawn back by
    `sweep`, each wing the mirror of the other."""
    pose = {}
    for side, sign in (("L", -1.0), ("R", 1.0)):
        # lifting the left wing (at -X) is a turn about the way forward by a positive angle
        pose["Shoulder." + side] = turned("Shoulder." + side, (FORWARD, -sign * arm))
        pose["Wrist." + side] = turned("Wrist." + side, (FORWARD, -sign * hand), (UP, sign * sweep))
    return pose


def glide(phase):
    sway = math.sin(2.0 * math.pi * phase)
    return wings(GLIDE_ARM + GLIDE_SWAY * sway, GLIDE_HAND - GLIDE_SWAY * sway, 0.0), 0.0


def flap(phase):
    turn = 2.0 * math.pi
    arm = FLAP_ARM_MEAN + FLAP_ARM * math.sin(turn * phase)
    hand = GLIDE_HAND + FLAP_HAND * math.sin(turn * (phase - FLAP_HAND_LAG))
    # the arm rises while its angle's cosine is over nothing; the hand is drawn back most in the middle of that
    rising = max(0.0, math.cos(turn * (phase - FLAP_HAND_LAG / 2)))
    return wings(arm, hand, FLAP_SWEEP * rising * rising), -FLAP_HEAVE * math.sin(turn * phase)


skeleton.animation_data_create()
for bone in skeleton.pose.bones:
    bone.rotation_mode = "QUATERNION"
beat_frames = round(FRAMES_A_SECOND / species["beats"])
for name, frames, pose_at in (
    ("Glide", round(GLIDE_SECONDS * FRAMES_A_SECOND), glide),
    ("Flap", beat_frames, flap),
):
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
    print(f"{name}: {frames} frames, {frames / FRAMES_A_SECOND:.3f} s")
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
