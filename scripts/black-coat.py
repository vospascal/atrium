"""Paint a model's charcoal patches black, in the picture it has, keeping its shading and everything else.

Run with Blender, headless, on the finished near and far models:

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/black-coat.py -- art/map/animals/cow.glb

For the cows (2026-12-25): the sketch paints their patches soft charcoal-brown (about 98, 80, 73), which under the
sun read grey-mauve from map height, and a Holstein is black and white. What is darker than `DARK_BELOW` goes
towards a neutral black, keeping how light each spot is against the others; what is lighter than `LIGHT_FROM` keeps
its colour, and between the two it goes smoothly. A model painted this way already is left as it is: black is
below `ALREADY`. Only the picture's bytes in the file change.
"""

import json
import os
import struct
import sys
import tempfile

import bpy
import numpy

# the mean of red, green and blue, of 1: below it a spot is a patch, above the other it is the light coat
DARK_BELOW = 0.42
LIGHT_FROM = 0.55
# how much of its lightness a patch keeps, and its black's red, green and blue against that
KEEPS = 0.5
TINT = (1.02, 0.99, 0.99)
# a picture whose patches' median is under this has been painted
ALREADY = 0.22

path = sys.argv[sys.argv.index("--") + 1]
data = open(path, "rb").read()
length = struct.unpack("<I", data[12:16])[0]
description = json.loads(data[20 : 20 + length])
binary = data[28 + length :]
views = description["bufferViews"]
if len(description["images"]) != 1:
    raise SystemExit("black-coat takes a model of one picture")
index = description["images"][0]["bufferView"]
replaced = views[index]
start = replaced.get("byteOffset", 0)

held = tempfile.NamedTemporaryFile(suffix=".png", delete=False)
held.write(binary[start : start + replaced["byteLength"]])
held.close()
image = bpy.data.images.load(held.name)
# the colours as the file has them, not brought to light's scale
image.colorspace_settings.name = "Non-Color"
width, height = image.size
pixels = numpy.empty(width * height * 4, numpy.float32)
image.pixels.foreach_get(pixels)
pixels = pixels.reshape(height, width, 4)
colour = pixels[:, :, :3]
light = colour.mean(axis=-1)
dark = (light > 0.02) & (light < DARK_BELOW)
if not dark.any() or numpy.median(light[dark]) < ALREADY:
    os.remove(held.name)
    raise SystemExit(f"black-coat: {path} has nothing left to paint")
share = numpy.clip((LIGHT_FROM - light) / (LIGHT_FROM - DARK_BELOW), 0.0, 1.0)
share = (share * share * (3.0 - 2.0 * share))[:, :, None]
black = (light * KEEPS)[:, :, None] * numpy.array(TINT, numpy.float32)
pixels[:, :, :3] = colour * (1.0 - share) + black * share
pixels[:, :, 3] = 1.0
image.pixels.foreach_set(pixels.reshape(-1))
image.filepath_raw = held.name
image.file_format = "PNG"
image.save()
picture = open(held.name, "rb").read()
os.remove(held.name)

# the picture's bytes put in place of the old ones, every buffer view after it moved
new_binary = bytearray()
for number, view in sorted(enumerate(views), key=lambda item: item[1].get("byteOffset", 0)):
    offset = view.get("byteOffset", 0)
    content = picture if number == index else binary[offset : offset + view["byteLength"]]
    new_binary += b"\0" * (-len(new_binary) % 4)
    view["byteOffset"] = len(new_binary)
    view["byteLength"] = len(content)
    new_binary += content
new_binary += b"\0" * (-len(new_binary) % 4)
description["buffers"][0]["byteLength"] = len(new_binary)
text = json.dumps(description, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
with open(path, "wb") as file:
    file.write(struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(text) + 8 + len(new_binary)))
    file.write(struct.pack("<I", len(text)) + b"JSON" + text)
    file.write(struct.pack("<I", len(new_binary)) + b"BIN\0" + bytes(new_binary))
print(f"black-coat: {path} painted")
