"""The flat paints a scanned model is painted in, for the map app's model scripts (`optimize-model.py`,
`repaint-model-top.py`): the scan's colours sorted into a few paints, each its median colour, the shaft in
bands by height and the part above it face by face. Imported by those scripts, run with Blender."""

import bpy

# `paint`: the scan's colours sorted into paints, each painted its median colour (by eye: these split the
# offshore lighthouse's scan into its red, white, black, glass and dirt)
RED, WHITE, DARK, GLASS, GREY = range(5)
# how light a colour is under which it is sorted as dark, the mean of its red, green and blue, 0 to 1
DARK_UNDER = 0.25
# how fine the height bands of a painted model's shaft are, and the shortest band kept, in steps (24 cm on
# the offshore lighthouse: the scan has flickers of red and white 6 cm high under its gallery)
PAINT_STEPS = 1024
PAINT_SHORTEST = 8
# the share of a painted model's height at its top its roof is looked for in (by eye: the offshore
# lighthouse's roof is its top 12 %, the Eierland's its top 10 %; its gallery's deck, 25 % down, must not be)
ROOF_SHARE = 0.15


def painted_flat(full, tall):
    """Paints `full`, a scanned model `tall` metres high, in flat paints (`paint` in `optimize-model.py`'s docstring),
    each face's in the corner colour attribute "paint" and the paint its own colour sorted it into, before the
    bands and the roof, in the face attribute "sorted", and
    returns the shaft: the height in model units it is painted in bands up to, above which the triangles are
    kept from the decimation, the model's bottom and top, and the colour of each of `PAINT_STEPS` heights."""
    import numpy

    mesh = full.data
    image = next(item for item in bpy.data.images if item.size[0] > 0)
    width, height = image.size
    texels = numpy.empty(width * height * 4, numpy.float32)
    image.pixels.foreach_get(texels)
    texels = texels.reshape(height, width, 4)[:, :, :3]
    count = len(mesh.polygons)
    if len(mesh.loops) != 3 * count:
        raise SystemExit("paint takes a model of triangles")
    coordinates = numpy.empty(len(mesh.loops) * 2, numpy.float32)
    mesh.uv_layers.active.data.foreach_get("uv", coordinates)
    coordinates = numpy.clip(coordinates.reshape(-1, 3, 2).mean(axis=1), 0.0, 0.9999)
    centres = numpy.empty(count * 3, numpy.float32)
    mesh.polygons.foreach_get("center", centres)
    heights = centres.reshape(-1, 3)[:, 2]
    areas = numpy.empty(count, numpy.float32)
    mesh.polygons.foreach_get("area", areas)
    colour = texels[(coordinates[:, 1] * height).astype(int), (coordinates[:, 0] * width).astype(int)]
    red, green, blue = colour[:, 0], colour[:, 1], colour[:, 2]
    lightness = colour.mean(axis=1)
    paint = numpy.full(count, GREY)
    paint[lightness > 0.55] = WHITE
    paint[lightness < DARK_UNDER] = DARK
    paint[(blue > red + 0.06) & (lightness < 0.55)] = GLASS
    paint[red > green + 0.25] = RED
    colours = {kind: numpy.median(colour[paint == kind], axis=0) for kind in range(5) if (paint == kind).any()}

    # the bands: at each height the paint of red, white and dark that covers most of the scan
    bottom, top = heights.min(), heights.max()
    step = numpy.minimum(((heights - bottom) / (top - bottom) * PAINT_STEPS).astype(int), PAINT_STEPS - 1)
    cover = numpy.zeros((PAINT_STEPS, 3))
    for column, kind in enumerate((RED, WHITE, DARK)):
        numpy.add.at(cover[:, column], step[paint == kind], areas[paint == kind])
    band = numpy.array([RED, WHITE, DARK])[cover.argmax(axis=1)]
    changed = True
    while changed:
        changed = False
        start = 0
        for index in range(1, PAINT_STEPS + 1):
            if index == PAINT_STEPS or band[index] != band[start]:
                if index - start < PAINT_SHORTEST and 0 < start and index < PAINT_STEPS:
                    band[start:index] = band[start - 1]
                    changed = True
                start = index
    # the shaft ends a metre over the top of the last red band but the gallery's, under the gallery's
    # corbels; the roof starts at the topmost dark band
    gallery = max(index for index in range(PAINT_STEPS) if band[index] == RED)
    gallery_start = max(index for index in range(gallery) if band[index] != RED) + 1
    red_tops = [
        index for index in range(1, gallery_start) if band[index - 1] == RED and band[index] != RED
    ]
    # a tower red all the way up (the Eierland lighthouse) has no band under its top: its shaft is the red,
    # to half a metre under its top
    shaft_top = red_tops[-1] / PAINT_STEPS + 1.0 / tall if red_tops else gallery / PAINT_STEPS - 0.5 / tall
    shaft = bottom + shaft_top * (top - bottom)
    # the roof: the faces facing up in the top `ROOF_SHARE` of the height that are dark or glass-coloured
    # (the Eierland lighthouse's roof is a blue-grey the sorting counts as glass), painted all in the paint
    # most of them have, its ribs left: the scan has light flecks on it (the offshore lighthouse's) or comes
    # out in patches of both (the Eierland's). Under it anything dark is white, seen between the bars. Its
    # radius is how far out most of them reach; the mast beside it is further out and keeps its own paint
    normals = numpy.empty(count * 3, numpy.float32)
    mesh.polygons.foreach_get("normal", normals)
    facing_up = normals.reshape(-1, 3)[:, 2] > 0.3
    middle = centres.reshape(-1, 3)[:, :2]
    axis = (middle.min(axis=0) + middle.max(axis=0)) / 2.0
    radius = numpy.linalg.norm(middle - axis, axis=1)
    roofing = facing_up & (heights > top - ROOF_SHARE * (top - bottom)) & numpy.isin(paint, (DARK, GLASS))
    painted = numpy.where(heights <= shaft, band[step], paint)
    above = heights > shaft
    painted[above & (painted == GREY)] = WHITE
    if roofing.any():
        roof_paint = max((DARK, GLASS), key=lambda kind: areas[roofing & (paint == kind)].sum())
        roof = numpy.percentile(heights[roofing], 5)
        roof_radius = numpy.percentile(radius[roofing], 95)
        painted[above & (painted == DARK) & (heights < roof)] = WHITE
        covered = (heights >= roof) & (radius <= roof_radius) & numpy.isin(paint, (DARK, GLASS, GREY))
        painted[covered & facing_up] = roof_paint
    else:
        roof = top
        painted[above & (painted == DARK)] = WHITE
    metres = lambda value: round(float((value - bottom) / (top - bottom) * tall), 2)
    print(f"paint: shaft to {metres(shaft)} m, roof from {metres(roof)} m")

    mesh.attributes.new("sorted", "INT", "FACE").data.foreach_set("value", paint.astype(numpy.int32))
    attribute = mesh.color_attributes.new("paint", "BYTE_COLOR", "CORNER")
    corner = numpy.ones((count, 3, 4), numpy.float32)
    corner[:, :, :3] = numpy.array([colours[int(kind)] for kind in range(5)])[painted][:, None, :]
    attribute.data.foreach_set("color_srgb", corner.reshape(-1))
    material = bpy.data.materials.new("paint")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    source_node = material.node_tree.nodes.new("ShaderNodeVertexColor")
    source_node.layer_name = "paint"
    material.node_tree.links.new(source_node.outputs["Color"], shader.inputs["Base Color"])
    mesh.materials.clear()
    mesh.materials.append(material)
    return shaft, bottom, top, numpy.array([colours[int(kind)] for kind in band]), band, painted
