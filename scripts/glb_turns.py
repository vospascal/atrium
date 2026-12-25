"""Turns (quaternions, [x, y, z, w]) and places in glTF's axes, for the scripts that write loops into a model without
Blender (`run-gait.py`, `bird-afoot.py`)."""

import math


def times(one, other):
    """One turn after another, quaternions [x, y, z, w]."""
    ax, ay, az, aw = one
    bx, by, bz, bw = other
    return [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]


def back(turn):
    return [-turn[0], -turn[1], -turn[2], turn[3]]


def turned(turn, point):
    x, y, z, _ = times(times(turn, [*point, 0.0]), back(turn))
    return [x, y, z]


def pitched(angle):
    """A turn about the animal's right, nose up for more than 0 (glTF's y is up and it faces -z)."""
    return [math.sin(angle / 2.0), 0.0, 0.0, math.cos(angle / 2.0)]


def plus(one, other):
    return [a + b for a, b in zip(one, other)]


def minus(one, other):
    return [a - b for a, b in zip(one, other)]
