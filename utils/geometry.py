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

    def beam(self, start, end, radius, style, *, tip=None, sides=8):
        start, end = Vector(start), Vector(end)
        normal = (end - start).normalized()
        basis = Vector((0, 0, 1)).rotation_difference(normal)
        angles = [tau * i / sides + pi / sides for i in range(sides)]
        self._rings([
            [origin + basis @ Vector((r * cos(angle), r * sin(angle), 0)) for angle in angles]
            for origin, r in ((start, radius), (end, radius if tip is None else tip))
        ], style)

    def shell(self, center, profile, style, *, sides=8):
        x, y, z = center
        angles = [tau * i / sides + pi / sides for i in range(sides)]
        self._rings([
            [(x + r * cos(a), y + r * sin(a), z + height) for a in angles]
            for height, r in profile
        ], style)

    def blade(self, outline, back, front, style):
        # An X/Z outline wound counterclockwise extrudes toward the front (-Y).
        self._rings([[(x, y, z) for x, z in outline] for y in (back, front)], style)

    def mesh(self, name, origin=(0, 0, 0)):
        place = origin is not None
        if not place:
            bounds = tuple(zip(*self.vertices))
            origin = tuple((min(axis) + max(axis)) / 2 for axis in bounds)
        offset = Vector(origin)
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([Vector(vertex) - offset for vertex in self.vertices], [], self.faces)
        mesh.update()

        slots = {}
        for style in dict.fromkeys(self.styles):
            slots[style] = len(mesh.materials)
            mesh.materials.append(material(style))
        uv = mesh.uv_layers.new(name="UVMap").uv
        for face, style in zip(mesh.polygons, self.styles):
            face.use_smooth = False
            face.material_index = slots[style]
            normal_axis = max(range(3), key=lambda axis: abs(face.normal[axis]))
            u_axis, v_axis = ((1, 2), (0, 2), (0, 1))[normal_axis]
            coords = [mesh.vertices[i].co for i in face.vertices]
            uvs = []
            for axis in (u_axis, v_axis):
                values = [co[axis] for co in coords]
                lo, hi = min(values), max(values)
                uvs.append([(value - lo) / (hi - lo) if hi > lo else 0.5 for value in values])
            for loop, texcoord in zip(face.loop_indices, zip(*uvs)):
                uv[loop].vector = texcoord

        obj = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        if place:
            obj.location = offset
        return obj
