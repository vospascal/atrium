"""How far the hock and the wrist of an animal fold, and values keyed over a stride, for the scripts that make the
loops (`rig-wild.py`, `run-gait.py`)."""

import math

# from the leg straight, degrees: a hock folds forward, a wrist back, and a wrist gives a little the other way
FOLDS = {"hind": (8.0, 160.0), "front": (-14.0, 160.0)}


def held_tilt(pair, wanted, slants):
    """The tilt of a foot's long bone nearest to `wanted` at which its hock or wrist is within `FOLDS`, or least
    beyond them. `slants` gives the angles of the bone above the joint and of the long bone for a tilt, more with the
    lower end forward. All in radians."""
    way = 1.0 if pair == "hind" else -1.0
    least, most = (math.radians(angle) for angle in FOLDS[pair])
    best, best_beyond = wanted, math.inf
    for step in range(181):
        for tilt in (wanted + math.radians(step), wanted - math.radians(step)):
            above, long_bone = slants(tilt)
            fold = (way * (long_bone - above) - least) % math.tau
            if fold <= most - least:
                return tilt
            beyond = min(fold - (most - least), math.tau - fold)
            if beyond < best_beyond - 1e-3:
                best, best_beyond = tilt, beyond
    return best


def keyed(keys, phase):
    """The values at `phase` of a stride, `keys` a list of (phase, value, value, ...) in order: a smooth line through
    them that goes round (Catmull and Rom's)."""
    count = len(keys)
    after = next((at for at, key in enumerate(keys) if key[0] > phase % 1.0), count)
    points = [keys[(after + step) % count] for step in (-2, -1, 0, 1)]
    times = [keys[(after + step) % count][0] + (after + step) // count for step in (-2, -1, 0, 1)]
    whole = phase % 1.0
    gap = times[2] - times[1]
    share = (whole - times[1]) / gap
    found = []
    for one, two, three, four in zip(*(point[1:] for point in points)):
        leaving = (three - one) / (times[2] - times[0]) * gap
        coming = (four - two) / (times[3] - times[1]) * gap
        found.append(
            (2 * share**3 - 3 * share**2 + 1) * two + (share**3 - 2 * share**2 + share) * leaving
            + (3 * share**2 - 2 * share**3) * three + (share**3 - share**2) * coming
        )
    return found
