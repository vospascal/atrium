"""Paint a model's charcoal patches black, in the picture it has, keeping its shading and everything else.

Run with Blender, headless, on the finished near and far models:

    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/black-coat.py -- art/map/animals/cow.glb \
        [art/map/animals/cow-brown.png]

For the cows (2026-12-25): the sketch paints their patches soft charcoal-brown (about 98, 80, 73), which under the
sun read grey-mauve from map height, and most Holsteins are black and white. Some are brown: with a second path the
picture is written there as it was, for them. The black is `animal_paint.blackened`'s. A
model painted this way already is left as it is: black is below `ALREADY`. Only the picture's bytes in the file change.
"""

import os
import sys
import tempfile

import bpy
import numpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from animal_paint import DARK_BELOW, blackened, picture_of, put_picture  # noqa: E402

# a picture whose patches' median is under this has been painted
ALREADY = 0.22

path, *brown = sys.argv[sys.argv.index("--") + 1 :]
held = tempfile.NamedTemporaryFile(suffix=".png", delete=False)
held.write(picture_of(path))
held.close()
image = bpy.data.images.load(held.name)
# the colours as the file has them, not brought to light's scale
image.colorspace_settings.name = "Non-Color"
width, height = image.size
pixels = numpy.empty(width * height * 4, numpy.float32)
image.pixels.foreach_get(pixels)
pixels = pixels.reshape(height, width, 4)
light = pixels[:, :, :3].mean(axis=-1)
dark = (light > 0.02) & (light < DARK_BELOW)
if not dark.any() or numpy.median(light[dark]) < ALREADY:
    os.remove(held.name)
    raise SystemExit(f"black-coat: {path} has nothing left to paint")
if brown:
    with open(brown[0], "wb") as file:
        file.write(picture_of(path))
pixels[:, :, :3] = blackened(pixels[:, :, :3])
pixels[:, :, 3] = 1.0
image.pixels.foreach_set(pixels.reshape(-1))
image.filepath_raw = held.name
image.file_format = "PNG"
image.save()
put_picture(path, open(held.name, "rb").read())
os.remove(held.name)
print(f"black-coat: {path} painted")
