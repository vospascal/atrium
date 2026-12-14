"""Make a light copy of a model for the map app, looking the same from the map's distances.

Run with Blender, headless:

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/optimize-model.py -- \
        <input.glb> <output.glb> <triangles> <texture pixels>

What it does to the model, and why:
- the mesh is decimated (collapse) to about <triangles>, the texture coordinates kept;
- the base colour texture is scaled to <texture pixels> square and written as PNG (the map app reads PNG, as it does
  its other pictures, and has no JPEG decoder);
- the metal-roughness and normal textures are dropped: the map app draws flat colours lit by a
  few tones, with no physically based shading and no normal maps, so they are never read.
"""

import os
import sys

import bpy

arguments = sys.argv[sys.argv.index("--") + 1 :]
source, target, triangles, pixels = arguments[0], arguments[1], int(arguments[2]), int(arguments[3])

bpy.ops.wm.read_factory_settings(use_empty=True)
written_pictures = []
bpy.ops.import_scene.gltf(filepath=source)

meshes = [item for item in bpy.context.scene.objects if item.type == "MESH"]
for item in meshes:
    had = sum(len(polygon.vertices) - 2 for polygon in item.data.polygons)
    modifier = item.modifiers.new("decimate", "DECIMATE")
    modifier.decimate_type = "COLLAPSE"
    modifier.ratio = min(1.0, triangles / max(had, 1))
    modifier.use_collapse_triangulate = True
    bpy.context.view_layer.objects.active = item
    bpy.ops.object.modifier_apply(modifier="decimate")
    has = sum(len(polygon.vertices) - 2 for polygon in item.data.polygons)
    print(f"{item.name}: {had} triangles to {has}")

for material in bpy.data.materials:
    if not material.use_nodes:
        continue
    tree = material.node_tree
    shader = next((node for node in tree.nodes if node.type == "BSDF_PRINCIPLED"), None)
    if shader is None:
        continue
    for name in ("Metallic", "Roughness", "Normal"):
        for link in list(shader.inputs[name].links):
            tree.links.remove(link)
    for node in list(tree.nodes):
        if node.type in ("NORMAL_MAP", "SEPARATE_COLOR", "SEPRGB"):
            tree.nodes.remove(node)
    shader.inputs["Metallic"].default_value = 0.0
    shader.inputs["Roughness"].default_value = 1.0
    colour_links = shader.inputs["Base Color"].links
    colour_node = colour_links[0].from_node if colour_links else None
    for node in list(tree.nodes):
        if node.type == "TEX_IMAGE" and (colour_node is None or node.name != colour_node.name):
            tree.nodes.remove(node)
    if colour_node is not None:
        # scaled, written as a PNG beside the output and loaded again: the exporter's AUTO keeps the
        # format of the file an image came from
        kept = colour_node.image
        kept.scale(pixels, pixels)
        written = os.path.splitext(target)[0] + "-colour.png"
        kept.filepath_raw = written
        kept.file_format = "PNG"
        kept.save()
        colour_node.image = bpy.data.images.load(written)
        written_pictures.append(written)

for image in list(bpy.data.images):
    if image.users == 0:
        bpy.data.images.remove(image)

bpy.ops.export_scene.gltf(
    filepath=target,
    export_format="GLB",
    export_image_format="AUTO",
    export_normals=True,
    export_texcoords=True,
    export_materials="EXPORT",
)

for written in written_pictures:
    os.remove(written)
