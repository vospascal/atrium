"""Splits a picture of ground (a photo or a render) into the layers the map builds ground from,
and measures each one, so a render can be measured the same way as the photo it copies.

    exec(open(SCRIPTS + "ground_layers.py").read())
    numbers = ground_layers(picture_path, "grass-short")

The layers:

- base: the sward's one colour (median of the picture without its accents).
- scale bands: the sward's variation split into octaves (1, 2, 4 ... 64 px), as the spread of
  brightness and of two colour axes in each. The small bands are the grain, the large ones
  the soft patches. A shader can add one noise per band at the measured strength.
- accents: things standing out from the sward around them. White flowers, yellow flowers,
  heather, dark tussocks and bare soil, each with its colour, cover, count, size and spacing.

Colour axes, in sRGB 0-255: brightness (Rec. 709 luma), red-green (R - G) and yellow-blue
((R + G) / 2 - B). Accents are found against the local sward, not one global colour, so a
patch of lighter grass is not a flower. The limits are in units of each axis's robust spread
(1.4826 x median absolute deviation), so a render with less contrast is judged by the same rule.

The sheet (SCRATCH/<name>-layers.png) shows, left to right: the picture, base + patches,
the grain (grey + 3x), the accents in their colours on the base, and a resynthesis built only
from the numbers. If the resynthesis reads as the picture, the numbers hold what matters.

Everything but `load_picture` and `save_picture` is plain numpy, so the engine can use it.
"""
import bpy
import numpy as np

SCRATCH = "/private/tmp/claude-502/s/737060731709/scratchpad/"
BAND_COUNT = 7                  # octaves 1 .. 64 px
GRAIN_BANDS = 3                 # bands 1, 2 and 4 px are grain; the rest are patches
ACCENT_MINIMUM_PIXELS = 2
LUMA = np.array([0.2126, 0.7152, 0.0722])

# accent rules: (name, test on the axis scores z = deviation / robust spread)
ACCENT_RULES = (
    # first try (z > 2 brightness, > 1 yellow) took the sward's own pale blade tips for yellow
    # flowers (383 on the short photo) and for bare soil; real flowers stand out much further
    ("heather", lambda luma, red_green, yellow_blue: (red_green > 2.0) & (yellow_blue < -3.0)),
    ("white_flower", lambda luma, red_green, yellow_blue: (luma > 4.0) & (yellow_blue < -1.0)),
    ("yellow_flower", lambda luma, red_green, yellow_blue: (luma > 3.0) & (yellow_blue > 3.0)),
    ("bare", lambda luma, red_green, yellow_blue: (red_green > 3.0) & (luma < -0.5)),
    ("tussock", lambda luma, red_green, yellow_blue: luma < -3.0),
)


# ---------------------------------------------------------------- picture in and out (Blender)
def load_picture(path):
    """sRGB 0-255, rows top to bottom, shape (height, width, 3)."""
    image = bpy.data.images.load(path, check_existing=False)
    width, height = image.size
    pixels = np.empty(width * height * 4, np.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    return pixels.reshape(height, width, 4)[::-1, :, :3].astype(float) * 255.0


def save_picture(rgb, path):
    height, width, _ = rgb.shape
    rgba = np.concatenate([np.clip(rgb, 0, 255) / 255.0, np.ones((height, width, 1))], axis=2)
    image = bpy.data.images.new("ground_layers", width, height, alpha=True)
    image.pixels[:] = rgba[::-1].ravel()
    image.filepath_raw = path
    image.file_format = 'PNG'
    image.save()
    bpy.data.images.remove(image)


# ---------------------------------------------------------------- pure helpers
def to_axes(rgb):
    red, green, blue = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    return np.stack([rgb @ LUMA, red - green, (red + green) / 2.0 - blue], axis=-1)


def from_axes(axes):
    # solve luma = .2126 R + .7152 G + .0722 B, red_green = R - G, yellow_blue = (R + G)/2 - B
    matrix = np.array([[LUMA[0], LUMA[1], LUMA[2]], [1.0, -1.0, 0.0], [0.5, 0.5, -1.0]])
    return axes @ np.linalg.inv(matrix).T


def blur(field, sigma):
    """Gaussian blur of a (height, width) or (height, width, channels) array, mirrored edges."""
    if sigma <= 0:
        return field.copy()
    height, width = field.shape[:2]
    pad = int(min(3 * sigma + 1, height - 1, width - 1))
    padded = np.pad(field, [(pad, pad), (pad, pad)] + [(0, 0)] * (field.ndim - 2), mode="reflect")
    frequency_y = np.fft.fftfreq(padded.shape[0])[:, None]
    frequency_x = np.fft.rfftfreq(padded.shape[1])[None, :]
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (frequency_y ** 2 + frequency_x ** 2))
    if field.ndim == 3:
        kernel = kernel[..., None]
    smoothed = np.fft.irfft2(np.fft.rfft2(padded, axes=(0, 1)) * kernel, s=padded.shape[:2], axes=(0, 1))
    return smoothed[pad:pad + height, pad:pad + width]


def masked_blur(field, weight, sigma):
    """Blur that ignores pixels with weight 0 (normalised convolution)."""
    weight3 = weight[..., None] if field.ndim == 3 else weight
    return blur(field * weight3, sigma) / np.maximum(blur(weight3 * np.ones_like(field), sigma), 1e-6)


def robust_spread(values):
    return 1.4826 * np.median(np.abs(values - np.median(values))) + 1e-6


def label_components(mask):
    """4-connected labels of a boolean mask: (labels array, count)."""
    height, width = mask.shape
    labels = np.zeros((height, width), int)
    count = 0
    for start_y, start_x in zip(*np.nonzero(mask)):
        if labels[start_y, start_x]:
            continue
        count += 1
        stack = [(start_y, start_x)]
        labels[start_y, start_x] = count
        while stack:
            y, x = stack.pop()
            for next_y, next_x in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if 0 <= next_y < height and 0 <= next_x < width and mask[next_y, next_x] and not labels[next_y, next_x]:
                    labels[next_y, next_x] = count
                    stack.append((next_y, next_x))
    return labels, count


def clark_evans(points, area):
    """Mean nearest-neighbour distance over the random expectation: < 1 clustered, 1 random,
    > 1 evenly spaced. None with fewer than 3 points."""
    if len(points) < 3:
        return None
    distances = np.sqrt(((points[:, None, :] - points[None, :, :]) ** 2).sum(-1))
    np.fill_diagonal(distances, np.inf)
    expected = 0.5 / np.sqrt(len(points) / area)
    return float(distances.min(1).mean() / expected)


def hex_colour(rgb):
    return "#" + "".join(f"{int(round(np.clip(c, 0, 255))):02X}" for c in rgb)


def colour_of(hex_text):
    return np.array([int(hex_text[i:i + 2], 16) for i in (1, 3, 5)], float)


# ---------------------------------------------------------------- tufts from a world-fixed cell grid
def cell_hash(cell_x, cell_y, seed, salt):
    """A number in [0, 1) for each integer cell, fixed by the cell's world coordinates alone
    (lowbias32 by Chris Wellons, public domain). The same cell gives the same number whichever
    chunk asks, which is what lets the ground be cut anywhere without a seam."""
    value = (np.asarray(cell_x, np.int64) * 0x8DA6B343 + np.asarray(cell_y, np.int64) * 0xD8163841
             + seed * 0xCB1AB31F + salt * 0x165667B1) & 0xFFFFFFFF
    value = value.astype(np.uint64)
    value ^= value >> np.uint64(16)
    value = (value * np.uint64(0x7FEB352D)) & np.uint64(0xFFFFFFFF)
    value ^= value >> np.uint64(15)
    value = (value * np.uint64(0x846CA68B)) & np.uint64(0xFFFFFFFF)
    value ^= value >> np.uint64(16)
    return value.astype(np.float64) / 4294967296.0


def tuft_strokes(origin_x, origin_y, width, height, spacing, blade_length, blade_count, fan_degrees, seed):
    """Blade samples of every tuft touching a window of the world: one tuft per cell of
    `spacing`, its base jittered inside the cell, a fan of `blade_count` blades leaning up to
    `fan_degrees` either side of upright. Returns x, y (window pixels), t (0 at the base, 1 at
    the tip), shade (per tuft, -1..1), and the base's window x and world y (the y orders the
    drawing far to near)."""
    reach = int(np.ceil(blade_length / spacing)) + 1
    first_x = int(np.floor(origin_x / spacing)) - reach
    first_y = int(np.floor(origin_y / spacing)) - reach
    cells_x = np.arange(first_x, int(np.floor((origin_x + width) / spacing)) + reach + 1)
    cells_y = np.arange(first_y, int(np.floor((origin_y + height) / spacing)) + reach + 1)
    cell_x, cell_y = [a.ravel() for a in np.meshgrid(cells_x, cells_y)]
    base_x = (cell_x + cell_hash(cell_x, cell_y, seed, 1)) * spacing
    base_y = (cell_y + cell_hash(cell_x, cell_y, seed, 2)) * spacing
    size = 0.7 + 0.6 * cell_hash(cell_x, cell_y, seed, 3)
    shade = 2.0 * cell_hash(cell_x, cell_y, seed, 4) - 1.0
    blade = np.arange(blade_count)
    lean = np.radians(fan_degrees) * (2.0 * (blade[None, :] + cell_hash(cell_x[:, None], cell_y[:, None] * 31 + blade[None, :], seed, 5)) / blade_count - 1.0)
    length = blade_length * size[:, None] * (0.6 + 0.4 * cell_hash(cell_x[:, None] * 17 + blade[None, :], cell_y[:, None], seed, 6))
    steps = int(np.ceil(blade_length * 1.3 * 2))
    t = (np.arange(steps) + 0.5) / steps
    # each blade bows: it leaves the base steeper and bends outward toward its tip
    bend = lean[..., None] * (0.6 + 0.4 * t[None, None, :])
    along = length[..., None] * t[None, None, :]
    x = base_x[:, None, None] + along * np.sin(bend)
    y = base_y[:, None, None] - along * np.cos(bend)          # up the picture
    shape = x.shape
    return (x.ravel() - origin_x, y.ravel() - origin_y, np.broadcast_to(t, shape).ravel(),
            np.broadcast_to(shade[:, None, None], shape).ravel(),
            np.broadcast_to(base_x[:, None, None], shape).ravel() - origin_x,
            np.broadcast_to(base_y[:, None, None], shape).ravel())


def draw_tufts(rgb, origin, tufts, seed):
    """Paint each tuft layer over rgb, far (small base y) to near. A tuft with a `shadow` first
    darkens a pocket at its foot, as wide as its fan: the photos' up-down correlation dips below
    zero 7-12 px down, which is the dark ground between the rows of tufts. Blades run from the
    dark colour at the base to the light one at the tip, mostly dark (t to the power `tip`)."""
    height, width, _ = rgb.shape
    for index, tuft in enumerate(tufts):
        x, y, t, shade, base_x, base_y = tuft_strokes(origin[0], origin[1], width, height, tuft["spacing"],
                                              tuft["blade_length"], tuft["blade_count"], tuft["fan_degrees"],
                                              seed * 7 + index)
        order = np.argsort(base_y, kind="stable")
        x, y, t, shade, base_x, base_y = x[order], y[order], t[order], shade[order], base_x[order], base_y[order]
        dark, light = colour_of(tuft["dark"]), colour_of(tuft["light"])
        if tuft.get("shadow"):
            foot = t == t.min()          # one sample per blade at its base
            half_width = tuft["blade_length"] * np.sin(np.radians(tuft["fan_degrees"]))
            for offset_x in np.arange(-half_width, half_width + 0.5, 1.0):
                for offset_y in (0.0, 1.0):
                    column = np.floor(base_x[foot] + offset_x).astype(int)
                    row = np.floor(base_y[foot] - origin[1] + offset_y).astype(int)
                    inside = (column >= 0) & (column < width) & (row >= 0) & (row < height)
                    rgb[row[inside], column[inside]] = dark - tuft["shadow"]
        column, row = np.floor(x).astype(int), np.floor(y).astype(int)
        inside = (column >= 0) & (column < width) & (row >= 0) & (row < height)
        colour = dark[None, :] + (light - dark)[None, :] * (t ** tuft.get("tip", 1.0))[:, None]
        colour += (tuft["shade_spread"] * shade)[:, None]
        rgb[row[inside], column[inside]] = colour[inside]
    return rgb


# ---------------------------------------------------------------- the split
def texture_profile(luma, accent_of):
    """Correlation of the sward's detail (finer than 12 px) with itself shifted 0, 1, 2 ... px
    across and up-down. Tufts show as how fast it falls and where it dips below zero."""
    detail = luma - blur(luma, 12.0)
    detail[accent_of >= 0] = 0.0
    detail -= detail.mean()
    correlation = np.real(np.fft.ifft2(np.abs(np.fft.fft2(detail)) ** 2))
    correlation /= correlation[0, 0]
    return ([round(float(v), 2) for v in correlation[0, :40]],
            [round(float(v), 2) for v in correlation[:40, 0]])


def split_layers(rgb):
    height, width, _ = rgb.shape
    axes = to_axes(rgb)
    background_sigma = max(width, height) / 12.0
    accent_free = np.ones((height, width))
    for _ in range(3):
        local_sward = masked_blur(axes, accent_free, background_sigma)
        deviation = axes - local_sward
        spreads = np.array([robust_spread(deviation[..., k][accent_free > 0]) for k in range(3)])
        score = deviation / spreads
        accent_of = np.full((height, width), -1)
        for index, (_, rule) in enumerate(ACCENT_RULES):
            hit = rule(score[..., 0], score[..., 1], score[..., 2]) & (accent_of < 0)
            accent_of[hit] = index
        # drop specks smaller than the minimum
        for index in range(len(ACCENT_RULES)):
            labels, count = label_components(accent_of == index)
            if count:
                sizes = np.bincount(labels.ravel())
                small = (sizes < ACCENT_MINIMUM_PIXELS)[labels] & (labels > 0)
                accent_of[small] = -1
        accent_free = (accent_of < 0).astype(float)

    # the sward with its accents filled from the local sward
    sward = np.where(accent_of[..., None] >= 0, local_sward, axes)
    base = np.median(sward[accent_free > 0], axis=0)
    levels = [sward] + [blur(sward, 2.0 ** (k - 1)) for k in range(1, BAND_COUNT + 1)]
    bands = [levels[k] - levels[k + 1] for k in range(BAND_COUNT)]
    band_spreads = [[float(band[..., c].std()) for c in range(3)] for band in bands]
    patches = levels[GRAIN_BANDS] - base
    grain = sward - levels[GRAIN_BANDS]

    # grain streak direction: correlation length of the grain's brightness along x and along y
    grain_luma = grain[..., 0] - grain[..., 0].mean()
    power = np.abs(np.fft.fft2(grain_luma)) ** 2
    correlation = np.real(np.fft.ifft2(power))
    correlation /= correlation[0, 0]

    def half_width(series):
        below = np.nonzero(series < 0.5)[0]
        return float(below[0]) if len(below) else float(len(series))

    profile_x, profile_y = texture_profile(axes[..., 0], accent_of)
    sward_rgb = rgb[accent_free > 0]
    sward_luma = sward_rgb @ LUMA

    def colour_between(low, high):
        chosen = (sward_luma >= np.percentile(sward_luma, low)) & (sward_luma <= np.percentile(sward_luma, high))
        return hex_colour(np.median(sward_rgb[chosen], axis=0))

    # tuft height: where the up-down correlation first reaches zero; row spacing: where it is lowest
    crossing = np.nonzero(np.array(profile_y) <= 0.0)[0]
    tuft_height = float(crossing[0]) if len(crossing) else 6.0
    tuft_spacing = float(np.argmin(profile_y[:30]))
    tufts = [
        # the sward's own blades between the tufts: fine, dense, low contrast. A first try at
        # full contrast (15-30 % to 80-95 %) covered the tufts and flattened the up-down profile
        {"spacing": max(2.0, tuft_height / 2.0), "blade_length": max(2.0, tuft_height / 2.0), "blade_count": 3,
         "fan_degrees": 50.0, "dark": colour_between(20, 35), "light": colour_between(60, 75), "shade_spread": 3.0,
         "tip": 1.0},
        # the tufts: a fan of blades as tall as the measured tuft, one per measured row spacing,
        # each over a dark pocket at its foot
        {"spacing": tuft_spacing, "blade_length": tuft_height * 1.2, "blade_count": 9,
         "fan_degrees": 55.0, "dark": colour_between(3, 12), "light": colour_between(96, 100), "shade_spread": 6.0,
         "tip": 1.6, "shadow": 10.0},
    ]

    accents = {}
    image_area = float(width * height)
    for index, (name, _) in enumerate(ACCENT_RULES):
        mask = accent_of == index
        labels, count = label_components(mask)
        if not count:
            accents[name] = {"cover_percent": 0.0, "count": 0}
            continue
        sizes = np.bincount(labels.ravel())[1:]
        centres = np.array([np.argwhere(labels == k + 1).mean(0) for k in range(count)])
        colours = rgb[mask]
        accents[name] = {
            "colour": hex_colour(np.median(colours, axis=0)),
            "colour_p10": hex_colour(np.percentile(colours, 10, axis=0)),
            "colour_p90": hex_colour(np.percentile(colours, 90, axis=0)),
            "cover_percent": round(100.0 * mask.mean(), 2),
            "count": int(count),
            "per_10000_px": round(count / image_area * 10000.0, 1),
            "size_px_p10_p50_p90": [int(round(v)) for v in np.percentile(sizes, [10, 50, 90])],
            "largest_px": int(sizes.max()),
            "spacing_clark_evans": None if (r := clark_evans(centres, image_area)) is None else round(r, 2),
            "_sizes": sizes,
            "_colours": colours,
        }
    numbers = {
        "size_px": [width, height],
        "base": hex_colour(from_axes(base)),
        "band_px": [int(2 ** k) for k in range(BAND_COUNT)],
        "band_spread_luma": [round(s[0], 1) for s in band_spreads],
        "band_spread_red_green": [round(s[1], 1) for s in band_spreads],
        "band_spread_yellow_blue": [round(s[2], 1) for s in band_spreads],
        "grain_spread": [round(float(grain[..., c].std()), 1) for c in range(3)],
        "patch_spread": [round(float(patches[..., c].std()), 1) for c in range(3)],
        "grain_length_px_x_y": [half_width(correlation[0, : width // 2]), half_width(correlation[: height // 2, 0])],
        "profile_x": profile_x[:16],
        "profile_y": profile_y[:16],
        "tufts": tufts,
        "accents": accents,
    }
    layers = {"axes": axes, "base": base, "patches": patches, "grain": grain, "accent_of": accent_of}
    return numbers, layers


def resynthesise(numbers, shape, seed=1, origin=(0.0, 0.0), use_tufts=True):
    """A picture built only from the numbers, layer by layer as the map would paint it:
    1. the base colour with one noise per patch band (8 px and up) at its measured spread,
    2. the tufts, drawn from the world-fixed cell grid (`draw_tufts`), over a little leftover
       grain noise,
    3. the accents, as blobs of their measured count, sizes and colours; kinds that cluster
       (Clark-Evans under 0.8) come in small groups.
    `origin` is the window's place in the world: the tufts depend on it, so two windows side
    by side join without a seam. The noise and accents here are only stand-ins and do not."""
    random = np.random.default_rng(seed)
    height, width = shape
    base = to_axes(colour_of(numbers["base"]))
    axes = np.broadcast_to(base, (height, width, 3)).copy()
    spreads = np.array([numbers["band_spread_luma"], numbers["band_spread_red_green"], numbers["band_spread_yellow_blue"]]).T
    for k, spread in enumerate(spreads):
        if use_tufts and k < GRAIN_BANDS:
            spread = spread * 0.4          # the tufts carry most of the grain
        white = random.standard_normal((height, width, 3))
        band = blur(white, 2.0 ** (k - 1) if k else 0.0) - blur(white, 2.0 ** k)
        band /= band.reshape(-1, 3).std(0) + 1e-9
        axes += band * spread
    rgb = from_axes(axes)
    if use_tufts:
        patches = rgb - from_axes(np.broadcast_to(base, (height, width, 3)))
        tufted = draw_tufts(np.zeros_like(rgb) + np.nan, origin, numbers["tufts"], seed)
        painted = ~np.isnan(tufted[..., 0])
        # a tuft takes the patch it stands in, so the soft patches show through the tufts
        rgb[painted] = tufted[painted] + patches[painted]
    rows, columns = np.mgrid[0:height, 0:width]
    for name, accent in numbers["accents"].items():
        if not accent.get("count"):
            continue
        clustered = (accent.get("spacing_clark_evans") or 1.0) < 0.8
        group_size = 4 if clustered else 1
        for _ in range(max(1, accent["count"] // group_size)):
            group_y, group_x = random.uniform(0, height), random.uniform(0, width)
            for _ in range(group_size):
                area = float(random.choice(accent["_sizes"]))
                radius = np.sqrt(area / np.pi)
                centre_y = group_y + (random.normal(0, 4) if clustered else 0.0)
                centre_x = group_x + (random.normal(0, 6) if clustered else 0.0)
                stretch = random.uniform(0.7, 1.4)
                inside = ((rows - centre_y) / (radius / stretch)) ** 2 + ((columns - centre_x) / (radius * stretch)) ** 2 <= 1.0
                picks = random.integers(0, len(accent["_colours"]), inside.sum())
                rgb[inside] = accent["_colours"][picks]
    return rgb


def layers_sheet(rgb, numbers, layers, scale=3):
    height, width, _ = rgb.shape
    base_rgb = from_axes(np.broadcast_to(layers["base"], (height, width, 3)))
    patches_rgb = from_axes(layers["base"] + layers["patches"])
    grain_rgb = from_axes(np.array([128.0, 0.0, 0.0]) + 3.0 * layers["grain"])
    accents_rgb = base_rgb.copy()
    hit = layers["accent_of"] >= 0
    accents_rgb[hit] = rgb[hit]
    panels = [rgb, patches_rgb, grain_rgb, accents_rgb, resynthesise(numbers, (height, width))]
    gap = np.full((height, 4, 3), 255.0)
    sheet = np.concatenate(sum([[panel, gap] for panel in panels], [])[:-1], axis=1)
    return np.repeat(np.repeat(sheet, scale, axis=0), scale, axis=1)


def ground_layers(picture_path, name):
    rgb = load_picture(picture_path)
    numbers, layers = split_layers(rgb)
    save_picture(layers_sheet(rgb, numbers, layers), SCRATCH + name + "-layers.png")
    for accent in numbers["accents"].values():
        accent.pop("_sizes", None)
        accent.pop("_colours", None)
    numbers["sheet"] = SCRATCH + name + "-layers.png"
    return numbers
