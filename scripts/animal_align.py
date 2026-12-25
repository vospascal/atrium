"""Stand an animal's light model as `rig-animal.py` rigs it: facing +Y (glTF's -Z), feet at z = 0 in the middle of
x, at its real size. The scans stand facing -Y, some a little turned."""

import math

import bpy
from mathutils import Matrix, Vector

# Per species: the size the model is scaled to, as the length of its box from nose to tail, as the height of its box (`height`), or as the height of its
# back over the ground (`back`, the top of its wool or coat at the shoulders, in metres), where its figures are
# from in `crates/map-app/src/animals/`, and how its yaw is found: from its hooves (`feet`, the line from the hind
# pair to the front pair) or from the long axis of all its points (`body`).
SIZES = {
    "sheep": {"back": 0.80, "back_at": 0.80, "yaw": "feet"},
    "cow": {"back": 1.45, "back_at": 0.89, "yaw": "feet"},
    "mallard-male": {"length": 0.57, "yaw": "body"},
    "mallard-female": {"length": 0.54, "yaw": "body"},
    "swan": {"length": 1.20, "yaw": "body"},
    "goose": {"length": 0.76, "yaw": "body"},
    "heron": {"height": 0.92, "yaw": "body"},
    "stork": {"height": 1.05, "yaw": "body"},
    "hare": {"height": 0.56, "yaw": "body"},
    "fox": {"length": 1.08, "yaw": "body"},
    "roe-deer": {"back": 0.66, "back_at": 0.62, "yaw": "body"},
    "grey-seal": {"length": 1.90, "yaw": "body"},
}


def align(mesh, species):
    """Turns, scales and places the mesh's points as `SIZES` says; returns the scale."""
    size = SIZES[species]
    data = mesh.data
    for vertex in data.vertices:
        vertex.co = Vector((-vertex.co.x, -vertex.co.y, vertex.co.z))
    low = min(vertex.co.z for vertex in data.vertices)
    high = max(vertex.co.z for vertex in data.vertices)
    if size["yaw"] == "feet":
        # the hooves: the lowest points, in front of and behind the middle
        feet = [vertex.co for vertex in data.vertices if vertex.co.z < low + 0.08 * (high - low)]
        middle = sum(point.y for point in feet) / len(feet)
        front = [point for point in feet if point.y > middle]
        hind = [point for point in feet if point.y <= middle]
        along = sum(front, Vector()) / len(front) - sum(hind, Vector()) / len(hind)
    else:
        centre = sum((vertex.co for vertex in data.vertices), Vector()) / len(data.vertices)
        xx = sum((vertex.co.x - centre.x) ** 2 for vertex in data.vertices)
        yy = sum((vertex.co.y - centre.y) ** 2 for vertex in data.vertices)
        xy = sum((vertex.co.x - centre.x) * (vertex.co.y - centre.y) for vertex in data.vertices)
        angle = 0.5 * math.atan2(2.0 * xy, xx - yy)
        along = Vector((math.cos(angle), math.sin(angle), 0.0))
        if along.y < 0.0:
            along = -along
    turn = Matrix.Rotation(math.atan2(along.x, along.y), 4, "Z")
    for vertex in data.vertices:
        vertex.co = turn @ vertex.co
    low = Vector(min(vertex.co[axis] for vertex in data.vertices) for axis in range(3))
    high = Vector(max(vertex.co[axis] for vertex in data.vertices) for axis in range(3))
    if "height" in size:
        scale = size["height"] / (high.z - low.z)
    elif "back" in size:
        scale = size["back"] / ((high.z - low.z) * size["back_at"])
    else:
        scale = size["length"] / (high.y - low.y)
    middle = Vector(((low.x + high.x) / 2, (low.y + high.y) / 2, low.z))
    for vertex in data.vertices:
        vertex.co = (vertex.co - middle) * scale
    # the legs of a quadruped and of a bird are a mirrored pair: centred on the middle of the feet
    feet = [vertex.co.x for vertex in data.vertices if vertex.co.z < 0.08 * (high.z - low.z) * scale]
    offset = (min(feet) + max(feet)) / 2
    for vertex in data.vertices:
        vertex.co.x -= offset
    data.update()
    return scale


def light_model(source, species):
    """Imports a light model to be rigged, as the one object of the scene, and says whether it had a skeleton: a model
    these scripts rigged can be rigged again. Its skeleton and loops are dropped, and it stands turned and at its size
    already; a model without one is aligned."""
    bpy.ops.import_scene.gltf(filepath=source, disable_bone_shape=True)
    mesh = next(item for item in bpy.data.objects if item.type == "MESH")
    mesh.name = species
    skeleton = next((item for item in bpy.data.objects if item.type == "ARMATURE"), None)
    if skeleton:
        place = mesh.matrix_world.copy()
        mesh.parent = None
        mesh.matrix_world = place
        mesh.modifiers.clear()
        mesh.vertex_groups.clear()
        bones = skeleton.data
        bpy.data.objects.remove(skeleton)
        bpy.data.armatures.remove(bones)
        for action in list(bpy.data.actions):
            bpy.data.actions.remove(action)
    bpy.ops.object.select_all(action="DESELECT")
    mesh.select_set(True)
    bpy.context.view_layer.objects.active = mesh
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if skeleton is None:
        align(mesh, species)
    return mesh, skeleton is not None
