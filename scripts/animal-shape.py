"""Make the clean light shape an animal's scan is baked onto (`optimize-model.py ... bake onto <shape.glb>`).

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/animal-shape.py -- <scan.glb> <shape.glb> <triangles>

A scan of wool or feathers is many shells lying over each other: decimated as it is, the light mesh runs inside
them and the bake finds nothing there, which came out as black holes. So the scan is first remeshed by voxels to
one closed surface (`VOXEL` of its longest side), that surface decimated to about <triangles>, and its picture
baked onto it from the scan. Its pictures are not needed here and are left out.
"""

import sys

import bpy

arguments = sys.argv[sys.argv.index("--") + 1 :]
source, target, triangles = arguments[0], arguments[1], int(arguments[2])
# the voxel of the remesh as a share of the scan's longest side: fine enough to keep the legs and the bill,
# coarse enough to close the gaps between wool blobs and feathers
VOXEL = 0.012

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=source)
meshes = [item for item in bpy.data.objects if item.type == "MESH"]
bpy.ops.object.select_all(action="DESELECT")
for mesh in meshes:
    mesh.select_set(True)
bpy.context.view_layer.objects.active = meshes[0]
if len(meshes) > 1:
    bpy.ops.object.join()
shape = bpy.context.view_layer.objects.active
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
shape.data.materials.clear()
for layer in list(shape.data.uv_layers):
    shape.data.uv_layers.remove(layer)
shape.data.remesh_voxel_size = max(shape.dimensions) * VOXEL
bpy.ops.object.voxel_remesh()


def count():
    shape.data.calc_loop_triangles()
    return len(shape.data.loop_triangles)


modifier = shape.modifiers.new("decimate", "DECIMATE")
modifier.ratio = min(1.0, triangles / max(count(), 1))
modifier.use_collapse_triangulate = True
bpy.ops.object.modifier_apply(modifier=modifier.name)
bpy.ops.object.shade_smooth()
print(f"shape: {count()} triangles")
bpy.ops.export_scene.gltf(
    filepath=target, export_format="GLB", export_normals=True, export_texcoords=False, export_materials="NONE"
)
