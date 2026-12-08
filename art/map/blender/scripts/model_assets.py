"""Pascal's own models (glb files in docs/sketches/) as props in 32_PROPS.

The files are gltfpack exports (meshopt-compressed, quantised, one textured mesh each, a
hundred thousand vertices or more). Each prop gets its head (or front) turned to +X, its feet
on z = 0, its real size, and is decimated so several can stand on a tile. Each keeps its own
textured material. A swimming model is cut flat at its waterline; it is sunk a little below
z = 0 so the water plane hides the cut edge.

A set file (MODEL_SETS) holds several props in one mesh. It is split into loose parts, parts
whose boxes touch are joined into one prop, and each prop is picked by the point nearest its
centre in the file's own coordinates. The whole set is scaled by one factor so the props keep
the sizes they were modelled at against each other.
Run in Blender: exec(open(path).read()).
"""
import bpy, math
import numpy as np
from mathutils import Vector, Matrix

SKETCHES = "/Users/pascal.vos/Documents/atrium/docs/sketches/"
# The glbs carry 4096 and 8192 textures. Measured 2026-12-08 on the asset stage (closer than
# any tile): at 1024 only 44 of 2.16 million pixels changed by more than 8 of 255. 8192 costs
# 64 times the memory of 1024, so textures are shrunk to this on import.
TEXTURE_SIZE = 1024

# name, file, size (m: length nose to tail, or ("height", m) for the highest point), decimate
# ratio, turn that brings the head to +X, sink below z = 0 (m; swimming models only), stage spot.
# A grazing model is sized by height: its highest point is the back, set to the standing
# model's back height (measured 2026-12-08: cow 1.47 m, sheep 1.10 m), so the pair match.
MODELS = [
    ("prop_sheep_model", "sheep.glb", 1.35, 0.08, 90.0, 0.0, (4.0, -62.0)),
    ("prop_cow_model", "cow.glb", 2.4, 0.2, 90.0, 0.0, (8.0, -62.0)),
    ("prop_swan_model", "swan.glb", 1.1, 0.2, 90.0, 0.0, (12.0, -62.0)),
    ("prop_mallard_male_model", "mallard-male.glb", 0.55, 0.15, 90.0, 0.0, (15.0, -62.0)),
    ("prop_mallard_female_model", "mallard-female.glb", 0.52, 0.15, 90.0, 0.0, (16.5, -62.0)),
    # this file comes turned 47 degrees off the others' axis
    ("prop_mallard_male_swimming_model", "mallard-male-swimming.glb", 0.55, 0.15, 47.0, 0.02,
     (18.0, -62.0)),
    ("prop_mallard_female_swimming_model", "mallard-female-swimming.glb", 0.52, 0.2, 90.0, 0.02,
     (19.5, -62.0)),
    # this file already faces +X
    ("prop_swan_swimming_model", "swan-swimming.glb", 1.2, 0.2, 0.0, 0.03, (22.0, -62.0)),
    ("prop_cow_grazing_model", "cow-grazing.glb", ("height", 1.47), 0.18, 90.0, 0.0, (36.0, -62.0)),
    ("prop_sheep_grazing_model", "sheep-grazing.glb", ("height", 1.10), 0.085, 90.0, 0.0,
     (39.0, -62.0)),
    # a grey heron stands about 0.9 m tall
    ("prop_heron_model", "heron.glb", ("height", 0.9), 0.13, 90.0, 0.0, (41.0, -62.0)),
]

# file, scale (file units to metres), props: (name or None to leave out, centre x, y in the
# file, turn that brings the front to +X, decimate ratio, stage spot)
MODEL_SETS = [
    # the tent, 0.31 units from ground to pole top, becomes 1.3 m like prop_pup_tent
    ("campsite-props.glb", 4.2, [
        ("prop_tent_model", 0.0, 0.26, 90.0, 0.05, (26.0, -62.0)),
        # the flame is a dark card standing at the back of the ring; Pascal edits it himself
        ("prop_fire_pit_model", -0.10, -0.30, 0.0, 0.2, (34.0, -62.0)),
        ("prop_log_seat_model_a", -0.16, -0.14, 0.0, 0.25, (29.0, -62.0)),
        ("prop_log_seat_model_b", -0.01, -0.45, 0.0, 0.25, (30.5, -62.0)),
        ("prop_woodpile_model", 0.25, -0.21, 0.0, 0.15, (32.0, -62.0)),
    ]),
]


def shrink_textures(model):
    """Scales the model's textures down to TEXTURE_SIZE and packs the result into the .blend."""
    for slot in model.material_slots:
        if not (slot.material and slot.material.node_tree):
            continue
        for node in slot.material.node_tree.nodes:
            image = node.image if node.type == 'TEX_IMAGE' else None
            if image and max(image.size) > TEXTURE_SIZE:
                image.scale(TEXTURE_SIZE, TEXTURE_SIZE)
                image.pack()


def import_mesh(file_name):
    """Imports a glb and returns its mesh object with the world transform baked in."""
    before = set(bpy.data.objects.keys())
    bpy.ops.import_scene.gltf(filepath=SKETCHES + file_name)
    model = [o for o in bpy.data.objects if o.name not in before and o.type == 'MESH'][0]
    shrink_textures(model)
    model.data.transform(model.matrix_world)
    model.matrix_world = Matrix.Identity(4)
    return model


def vertex_box(mesh):
    co = np.zeros(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    return co.min(0), co.max(0)


def select_only(model):
    for other in bpy.context.selected_objects:
        other.select_set(False)
    bpy.context.view_layer.objects.active = model
    model.select_set(True)


def finish(model, name, turn_degrees, scale, decimate_ratio, sink, spot):
    """Turns, scales by `scale`, centres with its lowest point on z = 0 (less `sink`) and
    decimates a prop, and puts it in 32_PROPS at its stage spot."""
    old = bpy.data.objects.get(name)
    if old and old != model:
        bpy.data.objects.remove(old, do_unlink=True)
    model.name = name
    model.data.name = name
    for collection in list(model.users_collection):
        collection.objects.unlink(model)
    bpy.data.collections["32_PROPS"].objects.link(model)

    mesh = model.data
    mesh.transform(Matrix.Rotation(math.radians(turn_degrees), 4, 'Z'))
    low, high = vertex_box(mesh)
    mesh.transform(Matrix.Translation(Vector((0.0, 0.0, -sink)))
                   @ Matrix.Scale(scale, 4)
                   @ Matrix.Translation(Vector((-(low[0] + high[0]) / 2, -(low[1] + high[1]) / 2, -low[2]))))

    select_only(model)
    decimate = model.modifiers.new("decimate", 'DECIMATE')
    decimate.ratio = decimate_ratio
    bpy.ops.object.modifier_apply(modifier="decimate")
    model.location = (spot[0], spot[1], 0.0)
    return model


def import_model(name, file_name, size, decimate_ratio, turn_degrees, sink, spot):
    model = import_mesh(file_name)
    model.data.transform(Matrix.Rotation(math.radians(turn_degrees), 4, 'Z'))
    low, high = vertex_box(model.data)
    if isinstance(size, tuple):
        scale = size[1] / (high[2] - low[2])
    else:
        scale = size / (high[0] - low[0])
    return finish(model, name, 0.0, scale, decimate_ratio, sink, spot)


def import_model_set(file_name, scale, props):
    whole = import_mesh(file_name)
    select_only(whole)
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.mesh.separate(type='LOOSE')
    bpy.ops.object.mode_set(mode='OBJECT')
    pieces = list(bpy.context.selected_objects)

    # join pieces whose boxes touch (a guy line to its peg, a log to the log it lies on)
    boxes = [vertex_box(piece.data) for piece in pieces]
    margin = 0.004
    parent = list(range(len(pieces)))

    def root(index):
        while parent[index] != index:
            parent[index] = parent[parent[index]]
            index = parent[index]
        return index

    for i in range(len(pieces)):
        for j in range(i + 1, len(pieces)):
            if np.all(boxes[i][0] - margin <= boxes[j][1]) and np.all(boxes[j][0] - margin <= boxes[i][1]):
                parent[root(i)] = root(j)
    groups = {}
    for index, piece in enumerate(pieces):
        groups.setdefault(root(index), []).append(piece)

    joined = []
    for members in groups.values():
        select_only(members[0])
        for member in members[1:]:
            member.select_set(True)
        bpy.ops.object.join()
        low, high = vertex_box(members[0].data)
        joined.append((members[0], (low[:2] + high[:2]) / 2))

    for name, centre_x, centre_y, turn_degrees, decimate_ratio, spot in props:
        nearest = min(joined, key=lambda entry: np.hypot(*(entry[1] - (centre_x, centre_y))))
        joined.remove(nearest)
        if name is None:
            bpy.data.objects.remove(nearest[0], do_unlink=True)
        else:
            finish(nearest[0], name, turn_degrees, scale, decimate_ratio, 0.0, spot)
    for left_over, _ in joined:
        bpy.data.objects.remove(left_over, do_unlink=True)


if __name__ == "__main__":
    for entry in MODELS:
        import_model(*entry)
    for file_name, scale, props in MODEL_SETS:
        import_model_set(file_name, scale, props)
