"""The skin of an animal's light model as plain points and triangles, and two repairs of it that `rig-wild.py` makes
before it gives the skin its bones. Pure Python, no Blender. Neither adds a triangle.

- **Tunnels** (`Skin.close_tunnels`). A scan of a neck bent back on itself touches the shoulder in places, and what
  is left open between them is a hole right through the animal: a slit with the sky in it, which opens as the neck
  bends. A closed skin has points - edges + triangles = 2, each tunnel takes 2 off. The shortest ring of
  edges round the inside of a tunnel is cut and both of its lips are capped.
- **Webs** (`Skin.part`). Where a scan sits on its heels its tail, rump and feet are one skin, and a triangle from
  the tail to a foot is drawn out into a plank as the foot goes. The two triangles on such an edge are laid along
  the other diagonal of their four corners, until none that can be bettered is left.
"""

import heapq
import math


def minus(one, other):
    return tuple(a - b for a, b in zip(one, other))


def cross(one, other):
    return (
        one[1] * other[2] - one[2] * other[1],
        one[2] * other[0] - one[0] * other[2],
        one[0] * other[1] - one[1] * other[0],
    )


def dot(one, other):
    return sum(a * b for a, b in zip(one, other))


def edges_of(face):
    return ((face[0], face[1]), (face[1], face[2]), (face[2], face[0]))


class Skin:
    """`points` places; `faces` three point numbers each, anticlockwise from outside; `uvs` each face's three
    places on the picture."""

    def __init__(self, points, faces, uvs):
        self.points = [tuple(point) for point in points]
        self.faces = [tuple(face) for face in faces]
        self.uvs = [tuple(tuple(uv) for uv in corners) for corners in uvs]
        self.moved = set()
        self._islands()

    def _islands(self):
        """Which pieces of the picture each point lies in, and where: a triangle laid anew takes its three places
        from one piece, or it would show everything on the picture between two."""
        parent = {}

        def root(key):
            while parent.setdefault(key, key) != key:
                parent[key] = parent[parent[key]]
                key = parent[key]
            return key

        key_of = lambda point, uv: (point, round(uv[0], 5), round(uv[1], 5))
        for face, corners in zip(self.faces, self.uvs):
            keys = [root(key_of(point, uv)) for point, uv in zip(face, corners)]
            parent[root(keys[1])] = root(keys[0])
            parent[root(keys[2])] = root(keys[0])
        self.pieces = {}
        for face, corners in zip(self.faces, self.uvs):
            for point, uv in zip(face, corners):
                self.pieces.setdefault(point, {})[root(key_of(point, uv))] = uv

    def _picture_of(self, face):
        """Three places on the picture for a triangle laid anew: in a piece all three points lie in, or else one
        spot, the colour of its first point."""
        common = set(self.pieces[face[0]]) & set(self.pieces[face[1]]) & set(self.pieces[face[2]])
        if common:
            piece = min(common, key=str)
            return tuple(self.pieces[point][piece] for point in face)
        spot = next(iter(self.pieces[face[0]].values()))
        return (spot, spot, spot)

    def by_edge(self):
        """The face on the left of each edge as it runs."""
        return {edge: number for number, face in enumerate(self.faces) for edge in edges_of(face)}

    def drop_flecks(self, least=20):
        """Takes away what hangs loose: a part of fewer than `least` triangles."""
        parent = list(range(len(self.points)))

        def root(at):
            while parent[at] != at:
                parent[at] = parent[parent[at]]
                at = parent[at]
            return at

        for a, b, c in self.faces:
            parent[root(b)] = root(a)
            parent[root(c)] = root(a)
        count = {}
        for face in self.faces:
            count[root(face[0])] = count.get(root(face[0]), 0) + 1
        kept = [number for number, face in enumerate(self.faces) if count[root(face[0])] >= least]
        dropped = len(self.faces) - len(kept)
        self.faces = [self.faces[number] for number in kept]
        self.uvs = [self.uvs[number] for number in kept]
        return dropped

    def characteristic(self):
        used = {point for face in self.faces for point in face}
        edges = {frozenset(edge) for face in self.faces for edge in edges_of(face)}
        return len(used) - len(edges) + len(self.faces)

    # ---- tunnels
    def _inside(self, place):
        """Whether a place is inside the skin: a line out of it goes through it an odd number of times."""
        way = (0.5377, 0.2113, 0.8162)
        through = 0
        for a, b, c in self.faces:
            first, second, third = (self.points[point] for point in (a, b, c))
            along, across = minus(second, first), minus(third, first)
            normal = cross(way, across)
            slope = dot(along, normal)
            if abs(slope) < 1e-14:
                continue
            off = minus(place, first)
            u = dot(off, normal) / slope
            turned = cross(off, along)
            v = dot(way, turned) / slope
            if u >= 0.0 and v >= 0.0 and u + v <= 1.0 and dot(across, turned) / slope > 0.0:
                through += 1
        return through % 2 == 1

    def _parts_skin(self, ring, by_edge):
        """Whether cutting along a ring of points leaves the skin in two."""
        cut = {frozenset(edge) for edge in zip(ring, ring[1:] + ring[:1])}
        seen, waiting = {0}, [0]
        while waiting:
            for a, b in edges_of(self.faces[waiting.pop()]):
                if frozenset((a, b)) in cut:
                    continue
                beside = by_edge.get((b, a))
                if beside is not None and beside not in seen:
                    seen.add(beside)
                    waiting.append(beside)
        return len(seen) < len(self.faces)

    def _shortest_ring(self, bridge):
        """The shortest ring of edges round the inside of a tunnel, or with `bridge` round what bridges it, and None if
        there is no tunnel. The rings looked at are, from each point, the shortest ways to both ends of every edge,
        closed by that edge."""
        beside = {}
        for face in self.faces:
            for a, b in edges_of(face):
                beside.setdefault(a, set()).add(b)
        length_of = lambda a, b: math.dist(self.points[a], self.points[b])
        rings = {}
        for start in beside:
            before, far, waiting = {start: None}, {start: 0.0}, [(0.0, start)]
            while waiting:
                gone, point = heapq.heappop(waiting)
                if gone > far[point]:
                    continue
                for other in beside[point]:
                    there = gone + length_of(point, other)
                    if there < far.get(other, math.inf):
                        far[other], before[other] = there, point
                        heapq.heappush(waiting, (there, other))

            def way(point):
                points = []
                while point is not None:
                    points.append(point)
                    point = before[point]
                return points

            for a in beside:
                for b in beside[a]:
                    if a < b and before[a] != b and before[b] != a:
                        one, other = way(a), way(b)
                        if set(one) & set(other) == {start}:
                            rings[frozenset(one + other)] = (far[a] + far[b] + length_of(a, b), one + other[-2::-1])
        by_edge = self.by_edge()
        for _, ring in sorted(rings.values()):
            middle = tuple(sum(self.points[point][axis] for point in ring) / len(ring) for axis in range(3))
            # a ring round a bridge has the bridge's flesh in its middle, one round an opening has air
            if self._inside(middle) != bridge or self._parts_skin(ring, by_edge):
                continue
            # capped as a fan from its first point: none of its spokes may be an edge already
            for turn in range(len(ring)):
                fan = ring[turn:] + ring[:turn]
                if not any(other in beside[fan[0]] for other in fan[2:-1]):
                    return fan
        return None

    def _cut_and_cap(self, ring):
        by_edge = self.by_edge()
        copy = {}
        for point in ring:
            copy[point] = len(self.points)
            self.points.append(self.points[point])
            self.pieces[copy[point]] = self.pieces[point]
        left = {}
        for at, point in enumerate(ring):
            before, after = ring[at - 1], ring[(at + 1) % len(ring)]
            # round the point from the edge that leaves it to the one that comes in, on the ring's left
            towards = after
            while True:
                number = by_edge[(point, towards)]
                left.setdefault(number, set()).add(point)
                face = self.faces[number]
                towards = face[(face.index(point) + 2) % 3]
                if towards == before:
                    break
        for number, points in left.items():
            self.faces[number] = tuple(copy[point] if point in points else point for point in self.faces[number])
        for lip in ([copy[ring[0]], *(copy[point] for point in reversed(ring[1:]))], list(ring)):
            for at in range(1, len(lip) - 1):
                face = (lip[0], lip[at], lip[at + 1])
                self.faces.append(face)
                self.uvs.append(self._picture_of(face))
        self.moved |= set(ring) | set(copy.values())

    def _collapse(self, edge):
        """Draws an edge's two points into one, if the skin stays one skin."""
        a, b = edge
        round_ = lambda point: {other for face in self.faces if point in face for other in face} - {point}
        if len(round_(a) & round_(b)) != 2:
            return False
        self.points[a] = tuple((one + other) / 2 for one, other in zip(self.points[a], self.points[b]))
        self.pieces[a] = {**self.pieces[b], **self.pieces[a]}
        faces, uvs = [], []
        for face, corners in zip(self.faces, self.uvs):
            if a in face and b in face:
                continue
            faces.append(tuple(a if point == b else point for point in face))
            uvs.append(corners)
        self.faces, self.uvs = faces, uvs
        self.moved = (self.moved - {b}) | {a}
        return True

    def close_tunnels(self, bridge=False):
        """Closes every tunnel, or with `bridge` cuts what bridges it (two paws that touch); returns how many there
        were. The triangles the caps take are given back by drawing the shortest edges about them together, and the
        dents they leave are smoothed out."""
        most, closed = len(self.faces), 0
        while self.characteristic() < 2:
            ring = self._shortest_ring(bridge)
            if ring is None:
                raise SystemExit("a tunnel with no ring of edges round it")
            places = [tuple(round(part, 3) for part in self.points[point]) for point in ring]
            print("cutting a bridge at" if bridge else "closing a tunnel at", places)
            self._cut_and_cap(ring)
            closed += 1
        while len(self.faces) > most:
            edges = sorted(
                (math.dist(self.points[a], self.points[b]), a, b)
                for face in self.faces for a, b in edges_of(face)
                if a < b and a in self.moved and b in self.moved
            )
            if not any(self._collapse((a, b)) for _, a, b in edges):
                raise SystemExit("no edge about the closed tunnels can be drawn together")
        for _ in range(8):
            beside = {}
            for face in self.faces:
                for a, b in edges_of(face):
                    beside.setdefault(a, set()).add(b)
            self.points = [
                tuple((place[axis] + sum(self.points[other][axis] for other in beside[point]) / len(beside[point])) / 2
                      for axis in range(3)) if point in self.moved else place
                for point, place in enumerate(self.points)
            ]
        return closed

    # ---- webs
    def part(self, apart):
        """Turns edges whose ends `apart(one, other)` puts far from each other (0 for two points that move as one,
        more the worse) wherever the other diagonal is better; returns how many were turned."""
        def normal(face):
            a, b, c = (self.points[point] for point in face)
            return cross(minus(b, a), minus(c, a))

        turned = 0
        for _ in range(len(self.faces)):
            by_edge = self.by_edge()
            best = None
            for (a, b), number in by_edge.items():
                other = by_edge.get((b, a))
                if a > b or other is None:
                    continue
                now = apart(a, b)
                if now <= 0.0:
                    continue
                c = next(point for point in self.faces[number] if point not in (a, b))
                d = next(point for point in self.faces[other] if point not in (a, b))
                if (c, d) in by_edge or (d, c) in by_edge or c == d:
                    continue
                gain = now - apart(c, d)
                if gain <= 1e-3 or best is not None and gain <= best[0]:
                    continue
                first, second = (c, a, d), (d, b, c)
                was = normal(self.faces[number]), normal(self.faces[other])
                whole = tuple(one + two for one, two in zip(*was))
                # neither may turn away from where the two looked
                if any(dot(normal(face), whole) <= 0.2 * math.hypot(*normal(face)) * math.hypot(*whole)
                       for face in (first, second)):
                    continue
                best = gain, number, other, first, second
            if best is None:
                break
            _, number, other, first, second = best
            self.faces[number], self.faces[other] = first, second
            self.uvs[number], self.uvs[other] = self._picture_of(first), self._picture_of(second)
            turned += 1
        return turned
