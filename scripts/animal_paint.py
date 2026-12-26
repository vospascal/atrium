"""What the scripts that paint the map's animals share: the picture of a finished model put in place of its old one,
with nothing else of the file changed, how strongly a scan's facets are painted into it, and the black a cow's patches
are painted (`black-coat.py`)."""

import json
import struct

import numpy

# how much a facet of the scan is lighter for facing up and ahead more than the light skin does there, or darker for
# facing so less, so the picture has the facets the light skin has no triangles for (by measure: at 0.2 the fox is as
# sharp in one light as its scan; at 0.35 the sheep's wool is too hard), and the most of a turn that counts
FACETS = 0.2
MOST_TURNED = 0.6
# the mean of red, green and blue, of 1: below it a spot is a patch, above the other it is the light coat
DARK_BELOW = 0.42
LIGHT_FROM = 0.55
# how much of its lightness a patch keeps, and its black's red, green and blue against that
KEEPS = 0.5
TINT = (1.02, 0.99, 0.99)


def parts(path):
    """A .glb file's description and its binary part."""
    data = open(path, "rb").read()
    length = struct.unpack("<I", data[12:16])[0]
    return json.loads(data[20 : 20 + length]), data[28 + length :]


def view_of(description, binary, number):
    view = description["bufferViews"][number]
    start = view.get("byteOffset", 0)
    return binary[start : start + view["byteLength"]]


def picture_of(path):
    """The bytes of the one picture a model has."""
    description, binary = parts(path)
    if len(description["images"]) != 1:
        raise SystemExit(f"{path} has not one picture")
    return view_of(description, binary, description["images"][0]["bufferView"])


def put_picture(path, picture):
    """Writes the model again with `picture` (a PNG file's bytes) for its own; every buffer view after it moves."""
    description, binary = parts(path)
    index = description["images"][0]["bufferView"]
    joined = bytearray()
    views = description["bufferViews"]
    for number, view in sorted(enumerate(views), key=lambda item: item[1].get("byteOffset", 0)):
        content = picture if number == index else view_of(description, binary, number)
        joined += b"\0" * (-len(joined) % 4)
        view["byteOffset"] = len(joined)
        view["byteLength"] = len(content)
        joined += content
    joined += b"\0" * (-len(joined) % 4)
    description["buffers"][0]["byteLength"] = len(joined)
    text = json.dumps(description, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(path, "wb") as file:
        file.write(struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(text) + 8 + len(joined)))
        file.write(struct.pack("<I", len(text)) + b"JSON" + text)
        file.write(struct.pack("<I", len(joined)) + b"BIN\0" + bytes(joined))


def coordinates_of(path):
    """Where on the picture the points of a model's one mesh are."""
    description, binary = parts(path)
    number = description["meshes"][0]["primitives"][0]["attributes"]["TEXCOORD_0"]
    accessor = description["accessors"][number]
    held = view_of(description, binary, accessor["bufferView"])
    count = accessor["count"] * 2
    return numpy.frombuffer(held, numpy.float32, count, accessor.get("byteOffset", 0)).reshape(-1, 2)


def blackened(colour):
    """Colours (0 to 1, the last axis red, green and blue) with the dark ones brought to a neutral black, keeping how
    light each is against the others; the light ones keep their colour, and between the two it goes smoothly."""
    light = colour.mean(axis=-1)
    share = numpy.clip((LIGHT_FROM - light) / (LIGHT_FROM - DARK_BELOW), 0.0, 1.0)
    share = (share * share * (3.0 - 2.0 * share))[..., None]
    return colour * (1.0 - share) + (light * KEEPS)[..., None] * numpy.array(TINT, numpy.float32) * share
