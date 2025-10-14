from math import cos, pi, sin, tau

import bpy
from mathutils import Euler, Vector

from .materials import material


class Parts:
    """Build one rigid mesh from a group of flat-shaded solids."""

    def __init__(self):
        self.vertices = []
        self.faces = []
        self.styles = []

    def _add(self, vertices, faces, style):
        offset = len(self.vertices)
        self.vertices.extend(vertices)
        self.faces.extend(tuple(offset + index for index in face) for face in faces)
        self.styles.extend([style] * len(faces))

    def _rings(self, rings, style):
        sides = len(rings[0])
        faces = [tuple(reversed(range(sides)))]
        for ring in range(len(rings) - 1):
            lo = ring * sides
            hi = lo + sides
            for i in range(sides):
                j = (i + 1) % sides
                faces.append((lo + i, lo + j, hi + j, hi + i))
        faces.append(tuple(range((len(rings) - 1) * sides, len(rings) * sides)))
        self._add([vertex for ring in rings for vertex in ring], faces, style)

    def box(self, center, size, style, *, chamfer=0, rotation=None):
        x, y, z = (dimension / 2 for dimension in size)
        if chamfer:
            c = min(chamfer, x * 0.8, y * 0.8)
            outline = [(-x + c, -y), (x - c, -y), (x, -y + c), (x, y - c),
                       (x - c, y), (-x + c, y), (-x, y - c), (-x, -y + c)]
        else:
            outline = [(-x, -y), (x, -y), (x, y), (-x, y)]
        offset = Vector(center)
        transform = Euler(rotation).to_matrix() if rotation else None
        rings = []
        for height in (-z, z):
            ring = [Vector((u, v, height)) for u, v in outline]
            rings.append([offset + (transform @ vertex if transform else vertex) for vertex in ring])
        self._rings(rings, style)

