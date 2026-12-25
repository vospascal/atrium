"""How far the hock and the wrist of an animal fold, for the scripts that bend its legs (`rig-wild.py`, `run-gait.py`)."""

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
