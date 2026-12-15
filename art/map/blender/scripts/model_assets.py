"""Pascal's own models (glb files in docs/sketches/) as props in 32_PROPS.

The files are gltfpack exports (meshopt-compressed, quantised, one textured mesh each, a
hundred thousand vertices or more). Each prop gets its head (or front) turned to +X, its feet
on z = 0, its real size, and is decimated so several can stand on a tile. Each keeps its own
textured material. A swimming model is cut flat at its waterline; it is sunk a little below
z = 0 so the water plane hides the cut edge. A timber model (fence, gate, stile, bridge) is
built on axes but comes out of Pascal's generator a few degrees skewed: UNSKEW measures the
three main face directions and maps them back onto X, Y and Z, which keeps every vertex and the
texture. Its posts reach below z = 0 by their buried length (the sink), as the sketches draw
the darker buried ends.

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
# ratio, turn that brings the head to +X, sink below z = 0 (m: a swimming model's waterline cut, a timber model's buried length), stage spot.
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
    # a walking red fox, 0.9 m nose to tail tip (its tail hangs low), which puts its back at
    # 0.40 m; the file has it 23 degrees off the others' axis and its body 13 more
    ("prop_fox_model", "fox.glb", 0.9, 0.15, 80.0, 0.0, (44.0, -62.0)),
    # a seated, alert brown hare, 0.5 m to its ear tips; turned 9 degrees off the others' axis
    ("prop_hare_model", "hare.glb", ("height", 0.5), 0.13, 81.0, 0.0, (46.0, -62.0)),
    # Greylag geese, for flocks in the fields. The alert one stands 0.75 m with its neck up, so
    # 0.8 m bill to tail. The other two match it by body width (folded wings, the same in every
    # pose; measured 2026-12-08: matching the back height instead made the grazing goose 14 %
    # too big, because the alert goose's highest back point is the base of its neck): the
    # grazing one's back is 0.45 m, the swimmer is 0.77 m long and sunk 3 cm. The grazing file
    # is turned 5 degrees off the others' axis, the swimming file 25.
    ("prop_goose_alert_model", "goose-alert.glb", ("height", 0.75), 0.12, 90.0, 0.0, (48.0, -62.0)),
    ("prop_goose_grazing_model", "goose-grazing.glb", ("height", 0.45), 0.12, 85.0, 0.0, (49.5, -62.0)),
    ("prop_goose_swimming_model", "goose-swimming.glb", 0.77, 0.12, 65.0, 0.03, (51.0, -62.0)),
    # Timber: the posts stand 1.1 m above ground (module sheet). The buried share of each file's
    # height is read off the darker, greener band on its posts (texture by height, and the
    # sketch PNGs): post 22 %, fence bay 22 %, wire fence 25 %, stile 32 %, open gate 25 % (its
    # posts 1.15 m up), closed gate 20 %. So height = 1.1 / (1 - share), sink = share * height.
    ("prop_timber_post_model", "timber-post.glb", ("height", 1.41), 0.15, 0.0, 0.31, (44.0, -66.0)),
    ("prop_timber_fence_bay_model", "timber-fence-bay.glb", ("height", 1.41), 0.03, 0.0, 0.31, (47.0, -66.0)),
    ("prop_wire_fence_bay_model", "wire-fence-bay.glb", ("height", 1.47), 0.15, 0.0, 0.37, (50.0, -66.0)),
    ("prop_timber_stile_model", "timber-stile.glb", ("height", 1.62), 0.15, 0.0, 0.52, (53.5, -66.0)),
    ("prop_timber_gate_model", "timber-gate.glb", ("height", 1.53), 0.15, 0.0, 0.38, (57.0, -66.0)),
    ("prop_timber_gate_closed_model", "timber-gate-closed.glb", ("height", 1.44), 0.15, 0.0, 0.29, (60.0, -66.0)),
    # The bridge is 2.4 m long; its piles are dark from 42 % of their height down (the water line).
    ("prop_plank_bridge_model", "plank-bridge.glb", 2.4, 0.15, 0.0, 0.68, (64.0, -66.0)),
    # The landing is 2.0 m along X; its posts are greener below 22 % of their height.
    ("prop_pond_landing_model", "pond-landing.glb", 2.0, 0.15, 0.0, 0.44, (68.0, -66.0)),
    # A thatched polder mill: sails 22 m tip to tip (a common vlucht for a drainage mill), which
    # makes it 24.3 m from the brick footing to the top sail tip. The sails face -Y in the file,
    # so the usual 90 degree turn brings them to +X.
    ("prop_windmill_model", "windmill.glb", ("height", 24.3), 0.1, 90.0, 0.0, (90.0, -66.0)),
    # A brick pumping station, sized by its door (0.209 file units tall, made 2.1 m), so 6.3 m
    # from the intake trough's floor to the gable tops. The ground is the house's plinth foot,
    # 0.97 m above the trough floor; the door faces -Y in the file, so the usual turn.
    ("prop_gemaal_model", "gemaal.glb", ("height", 6.3), 0.1, 90.0, 0.97, (100.0, -66.0)),
    # A timber bird hide, 3.0 m along its slit wall, which makes it 2.56 m to the roof and its
    # side door about 1.8 m. The slit faces -Y in the file. Not unskewed: its "skew" reading
    # (6 degrees) is the shed roof's real slope, and its walls are within 0.5 degrees. The
    # foundation posts reach a few centimetres below the cladding; 5 cm go into the ground.
    # The file has a million vertices, so it keeps 3 %.
    ("prop_vogelkijkhut_model", "vogelkijkhut.glb", ("height", 2.56), 0.03, 90.0, 0.05, (110.0, -66.0)),
    # A ridge tent, 1.44 m to the ridge (Pascal 2026-12-08: 20 % bigger than the first 1.2 m;
    # the set's tent was 1.3 m); its two gable ends are alike
    # and face the file's Y, so the turn puts the ridge along X like the other tents. Sized by
    # height because its guy lines spread it wider than the canvas.
    ("prop_tent_model", "tent.glb", ("height", 1.44), 0.06, 90.0, 0.0, (26.0, -62.0)),
    # A ring of stones round burning logs with a modelled flame, replacing the set's fire pit
    # and its flat flame card: 0.9 m across, like the log seats beside it (0.87 m)
    ("prop_campfire_model", "campfire.glb", 0.9, 0.025, 0.0, 0.0, (34.0, -62.0)),
    # A roe deer doe, 1.05 m to her ear tips, which puts her back at 0.70 m (roe deer stand
    # 0.65-0.75 m at the shoulder); the file has her head 79 degrees off +X
    ("prop_roe_deer_model", "roe-deer.glb", ("height", 1.05), 0.25, 79.0, 0.0, (54.0, -62.0)),
    # A white stork standing 1.0 m tall, its bill to -Y in the file
    ("prop_stork_model", "stork.glb", ("height", 1.0), 0.06, 90.0, 0.0, (57.0, -62.0)),
    # A round bale lying on its side, 1.25 m across and as wide; its spiral ends face X already
    ("prop_round_hay_bale_model", "round-hay-bale.glb", ("height", 1.25), 0.05, 0.0, 0.0, (60.0, -62.0)),
    # A box hive of three boxes under a zinc lid, 0.9 m tall; its entrance slot faces -Y in the
    # file. Its lid is levelled (LEVEL_LID).
    ("prop_beehive_model", "beehive.glb", ("height", 0.9), 0.15, 90.0, 0.0, (63.0, -62.0)),
]

# Files built on axes: unskewed on import (see the docstring).
UNSKEW = {"timber-post.glb", "timber-fence-bay.glb", "wire-fence-bay.glb", "timber-stile.glb",
          "timber-gate.glb", "timber-gate-closed.glb", "plank-bridge.glb", "pond-landing.glb",
          "gemaal.glb"}
# Files whose gabled roof (ridge along the file's X) is skewed on its own: see level_roof.
LEVEL_ROOF = {"gemaal.glb"}
# Files whose flat lid slopes on its own: see level_lid.
LEVEL_LID = {"beehive.glb"}

# file, scale (file units to metres), props: (name or None to leave out, centre x, y in the
# file, turn that brings the front to +X, decimate ratio, stage spot)
MODEL_SETS = [
    # Scaled so its tent (0.31 units to the pole top) would be 1.3 m. Its tent and fire pit are
    # left out: tent.glb and campfire.glb replace them (the fire pit's flame was a flat card
    # fused into the stones that no script could cut out).
    ("campsite-props.glb", 4.2, [
        (None, 0.0, 0.26, 90.0, 0.05, None),
        (None, -0.10, -0.30, 0.0, 0.2, None),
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


def face_directions(mesh, window_degrees=25.0):
    """The three main face directions, area-weighted over the faces within window_degrees of
    each world axis, as the rows of a matrix."""
    count = len(mesh.polygons)
    normals = np.zeros(count * 3)
    mesh.polygons.foreach_get("normal", normals)
    normals = normals.reshape(-1, 3)
    areas = np.zeros(count)
    mesh.polygons.foreach_get("area", areas)
    rows = np.zeros((3, 3))
    for k in range(3):
        signed = normals * np.sign(normals[:, k:k + 1] + 1e-12)
        near = signed[:, k] > math.cos(math.radians(window_degrees))
        mean = (signed[near] * areas[near, None]).sum(0)
        rows[k] = mean / np.linalg.norm(mean)
    return rows


def unskew(mesh, rounds=3):
    """Maps the measured face directions onto X, Y and Z. Measured 2026-12-08: the pond landing's
    deck tops leaned 6.3 degrees, the open gate's faces 3-6, the closed gate's 2-4; after three
    rounds every direction is within 0.01 degrees."""
    for _ in range(rounds):
        rows = face_directions(mesh)
        mesh.transform(Matrix([[*rows[0], 0.0], [*rows[1], 0.0], [*rows[2], 0.0], [0.0, 0.0, 0.0, 1.0]]))
    mesh.update()


def level_roof(mesh, end_share=0.15):
    """Makes a gabled roof's ridge level and puts it midway between the eaves, slice by slice
    along X. Below the eaves nothing moves; the shift grows to its full amount at the ridge.
    Measured 2026-12-08 on gemaal.glb: the ridge fell 6 degrees along its length and sat toward
    the back, and each slope's pitch drifted 3-6 degrees end to end; afterwards the slopes lean
    under 1 degree and keep their pitch end to end. The slopes stay 30 and 36 degrees because
    the file's back eave is 0.28 m higher than the front; giving them one pitch instead would
    move the ridge 0.5 m off the walls' middle, which looked lopsided."""
    count = len(mesh.polygons)
    normals = np.zeros(count * 3)
    mesh.polygons.foreach_get("normal", normals)
    normals = normals.reshape(-1, 3)
    centres = np.zeros(count * 3)
    mesh.polygons.foreach_get("center", centres)
    centres = centres.reshape(-1, 3)
    roof = (normals[:, 2] > 0.35) & (normals[:, 2] < 0.97) & (centres[:, 2] > np.median(centres[:, 2]))
    eave_z = np.percentile(centres[roof, 2], 2)
    middle_y = (np.percentile(centres[roof, 1], 1) + np.percentile(centres[roof, 1], 99)) / 2
    co = np.zeros(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    x_low, x_high = centres[roof, 0].min(), centres[roof, 0].max()
    inner = (x_high - x_low) * end_share          # the gable ends' parapets stand above the ridge
    samples = []
    for x in np.linspace(x_low + inner, x_high - inner, 12):
        near = co[(np.abs(co[:, 0] - x) < (x_high - x_low) / 40) & (co[:, 2] > eave_z)]
        if len(near):
            top = near[near[:, 2] > near[:, 2].max() - 0.004]
            samples.append((x, top[:, 1].mean(), near[:, 2].max()))
    samples = np.array(samples)
    ridge_y = np.polyval(np.polyfit(samples[:, 0], samples[:, 1], 1), co[:, 0])
    ridge_z_fit = np.polyfit(samples[:, 0], samples[:, 2], 1)
    ridge_z = np.polyval(ridge_z_fit, co[:, 0])
    target_z = np.polyval(ridge_z_fit, (x_low + x_high) / 2)
    share = np.clip((co[:, 2] - eave_z) / (ridge_z - eave_z), 0.0, 1.0)
    moved = co.copy()
    moved[:, 1] += (middle_y - ridge_y) * share
    above = co[:, 2] > eave_z
    moved[above, 2] = eave_z + (co[above, 2] - eave_z) * (target_z - eave_z) / (ridge_z[above] - eave_z)
    mesh.vertices.foreach_set("co", moved.ravel())
    mesh.update()


def level_lid(mesh, top_share=0.1):
    """Makes a box's flat lid level, leaving the box under it upright. The lid is what
    overhangs the box's walls; its top (upward faces in the highest `top_share` of the height)
    is fitted with a plane, and every vertex above the lid's underside is lowered or raised
    by its share of the height to that plane. Measured 2026-12-08 on beehive.glb: the lid's top
    sloped 10.6 degrees along the file's Y while the boxes' walls stood within 0.2 degrees."""
    count = len(mesh.polygons)
    normals = np.zeros(count * 3)
    mesh.polygons.foreach_get("normal", normals)
    normals = normals.reshape(-1, 3)
    centres = np.zeros(count * 3)
    mesh.polygons.foreach_get("center", centres)
    centres = centres.reshape(-1, 3)
    co = np.zeros(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    low, high = co[:, 2].min(), co[:, 2].max()
    top = (normals[:, 2] > math.cos(math.radians(25))) & (centres[:, 2] > high - top_share * (high - low))
    plane = np.linalg.lstsq(np.column_stack([centres[top, 0], centres[top, 1], np.ones(top.sum())]),
                            centres[top, 2], rcond=None)[0]
    body = co[co[:, 2] < low + 0.7 * (high - low)]
    body_low, body_high = np.percentile(body[:, :2], 1, axis=0), np.percentile(body[:, :2], 99, axis=0)
    overhang = np.any((co[:, :2] < body_low - 0.002) | (co[:, :2] > body_high + 0.002), axis=1) \
        & (co[:, 2] > low + 0.5 * (high - low))
    underside = co[overhang, 2].min()
    plane_z = co[:, 0] * plane[0] + co[:, 1] * plane[1] + plane[2]
    target_z = float(np.mean(centres[top, 0]) * plane[0] + np.mean(centres[top, 1]) * plane[1] + plane[2])
    above = co[:, 2] > underside
    moved = co.copy()
    moved[above, 2] = underside + (co[above, 2] - underside) * (target_z - underside) / (plane_z[above] - underside)
    mesh.vertices.foreach_set("co", moved.ravel())
    mesh.update()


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
    if file_name in UNSKEW:
        unskew(model.data)
    if file_name in LEVEL_ROOF:
        level_roof(model.data)
    if file_name in LEVEL_LID:
        level_lid(model.data)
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
