"""Where the skin of a posed animal is over the ground, for the scripts that make the loops (`rig-animal.py`,
`rig-wild.py`): a leg, a tail or a chin laid on the ground is laid there by its own points, for a scan's legs are all
different and a bone says nothing of how thick the skin round it is."""

import math

from mathutils import Matrix, Quaternion, Vector


def first_clear(low):
    """The least share, 0 to 1, at which `low(share)` is not under 0, or 1."""
    steps = 24
    for step in range(steps + 1):
        if low(step / steps) >= 0.0:
            break
    if step == 0:
        return 0.0
    near, far = (step - 1) / steps, step / steps
    for _ in range(12):
        half = (near + far) / 2
        near, far = (near, half) if low(half) >= 0.0 else (half, far)
    return far


class Skin:
    """The points of a mesh with the bones each follows (`weighted`, by its index), at rest."""

    def __init__(self, mesh, weighted, bones):
        self.points = [(vertex.co.copy(), weighted[vertex.index]) for vertex in mesh.data.vertices]
        self.above = {bone.name: bone.parent.name if bone.parent else None for bone in bones}
        self.heads = {bone.name: bone.head_local.copy() for bone in bones}
        self.ways = {bone.name: bone.tail_local - bone.head_local for bone in bones}
        self.of = {}

    def lowest(self, pose, names):
        """How high the lowest point is that follows any of the bones `names`, in a pose."""
        names = tuple(names)
        if names not in self.of:
            self.of[names] = [point for point in self.points if any(point[1].get(name, 0.0) > 0.0 for name in names)]
        carried = {None: Matrix.Identity(4)}
        return min(
            sum(weight * (self.carried(pose, name, carried) @ point).z for name, weight in weights.items())
            for point, weights in self.of[names]
        )

    def carried(self, pose, name, known):
        """What a bone does to what follows it in a pose; `known` holds those already worked out."""
        if name not in known:
            head = self.heads[name]
            own = Matrix.Translation(head + pose.moves.get(name, Vector()))
            own = own @ pose.turns.get(name, Quaternion()).to_matrix().to_4x4() @ Matrix.Translation(-head)
            known[name] = self.carried(pose, self.above[name], known) @ own
        return known[name]

    def turned_clear(self, pose, name, axis=None, most=math.pi / 2):
        """Lifts a bone's far end, `most` radians at the most, only as far as it takes to have what follows it off the
        ground: straight up from where it points, or about `axis` of the bone it hangs from."""
        held = pose.turns.get(name, Quaternion())
        if axis is None:
            known = {None: Matrix.Identity(4)}
            way = self.carried(pose, name, known).to_3x3() @ self.ways[name]
            axis = known[self.above[name]].to_3x3().inverted() @ way.cross(Vector((0.0, 0.0, 1.0))).normalized()

        def low(share):
            pose.turns[name] = Quaternion(axis, most * share) @ held
            return self.lowest(pose, (name,))

        low(first_clear(low))

    def folded_clear(self, posed, leg):
        """The pose `posed(folded, raised)` with a leg (the bones `leg`) folded only as far, 0 to 1, as it takes to have it
        on the ground under a body that comes down; folded whole and still in the ground, it is raised."""
        folded = first_clear(lambda share: self.lowest(posed(share, 0.0), leg))
        return posed(folded, -min(0.0, self.lowest(posed(folded, 0.0), leg)))

    def settled(self, posed, leg, foot, folded):
        """The pose `posed(raised, foot_raised)` with a leg on the ground: the whole of it raised as far as the bones `leg`
        above its foot are in the ground, and its foot (`foot`) raised out of it or, as far as the leg is `folded` (0 to
        1), let down onto it; a leg that still stands is only kept out of the ground."""
        raised = foot_raised = 0.0
        for _ in range(12):
            pose = posed(raised, foot_raised)
            raised -= min(0.0, self.lowest(pose, leg))
            low = self.lowest(posed(raised, foot_raised), foot)
            foot_raised -= low * (1.0 if low < 0.0 else folded) * 0.7
        return posed(raised, foot_raised)
