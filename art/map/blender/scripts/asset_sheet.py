"""Render a row of props on a clean stage, to review assets on their own before a tile uses them.

    exec(open(SCRIPTS + "asset_sheet.py").read())
    asset_sheet(["prop_pup_tent", "prop_sheep_grazing"], "pasture-assets")

Copies of the assets stand in a row on a plain ground plane at STAGE (away from every tile),
seen from three-quarters (each copy turned 35 degrees, camera 35 degrees up), orthographic. The stage is
rebuilt on each call; while it renders every other collection but the lights' is excluded.
"""
import bpy, math
from mathutils import Vector

exec(open("/Users/pascal.vos/Documents/atrium/art/map/blender/scripts/tile_common.py").read(), globals())

STAGE = Vector((1600.0, 0.0, 0.0))
STAGE_COLLECTION = "62_ASSET_STAGE"


def asset_sheet(names, output, gap=1.0, elevation_degrees=35.0, azimuth_degrees=-35.0, size=(2000, 900)):
    collection = bpy.data.collections.get(STAGE_COLLECTION)
    if collection is None:
        collection = bpy.data.collections.new(STAGE_COLLECTION)
        bpy.context.scene.collection.children.link(collection)
    for o in list(collection.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    # lay the copies out along X by their widths
    widths = [max(bpy.data.objects[n].dimensions.x, bpy.data.objects[n].dimensions.y) for n in names]
    total = sum(widths) + gap * (len(names) - 1)
    x = -total / 2
    for name, width in zip(names, widths):
        source = bpy.data.objects[name]
        copy = source.copy() if source.modifiers else bpy.data.objects.new(name + "_stage", source.data)
        copy.name = name + "_stage"
        collection.objects.link(copy)
        copy.location = STAGE + Vector((x + width / 2, 0, 0))
        copy.rotation_euler = (0, 0, math.radians(-azimuth_degrees))   # turn the asset, not the camera
        copy.scale = (1, 1, 1)
        x += width + gap
    # ground
    mesh = bpy.data.meshes.get("stage_ground") or bpy.data.meshes.new("stage_ground")
    mesh.clear_geometry()
    half = total / 2 + 6
    # deep enough that a tall asset (the 24 m windmill) still stands on ground in the picture
    depth = max(12.0, 2.5 * max(bpy.data.objects[n].dimensions.z for n in names))
    mesh.from_pydata([(-half, -depth, 0), (half, -depth, 0), (half, depth, 0), (-half, depth, 0)], [], [(0, 1, 2, 3)])
    mesh.materials.clear()
    mesh.materials.append(bpy.data.materials["mat_hex_soil"])
    ground = bpy.data.objects.new("stage_ground", mesh)
    collection.objects.link(ground)
    ground.location = STAGE
    # camera
    data = bpy.data.cameras.get("cam_stage") or bpy.data.cameras.new("cam_stage")
    data.type = 'ORTHO'
    data.ortho_scale = total * 1.04 + 1.0
    data.clip_end = 1000
    camera = bpy.data.objects.new("cam_stage", data)
    collection.objects.link(camera)
    elevation = math.radians(elevation_degrees)
    azimuth = 0.0   # the row stays level in the picture; each copy is turned instead
    height = max(bpy.data.objects[n].dimensions.z for n in names)
    aim = STAGE + Vector((0, 0, height * 0.4))
    view = Vector((math.sin(azimuth) * math.cos(elevation), -math.cos(azimuth) * math.cos(elevation), math.sin(elevation)))
    camera.location = aim + view * 200
    camera.rotation_euler = (math.pi / 2 - elevation, 0, azimuth)
    scene = bpy.context.scene
    previous = scene.camera
    width, height_px = scene.render.resolution_x, scene.render.resolution_y
    scene.camera = camera
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.filepath = SCRATCH + output + ".png"
    with only_collections(STAGE_COLLECTION):      # from tile_common.py
        bpy.ops.render.render(write_still=True)
    scene.render.resolution_x, scene.render.resolution_y = width, height_px
    scene.camera = previous
    return SCRATCH + output + ".png"
