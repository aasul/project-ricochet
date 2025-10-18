from math import cos, sin, tau

from mathutils import Vector


def ring(parts, center, radius, tube, style, *, axis="Z", sides=12):
    """Open industrial ring with a shared low-poly outline on all segments."""
    u = Vector((1, 0, 0))
    v = Vector((0, 1, 0) if axis == "Z" else (0, 0, 1))
    center = Vector(center)
    points = [
        center + radius * (cos(i * tau / sides) * u + sin(i * tau / sides) * v)
        for i in range(sides)
    ]
    for a, b in zip(points, points[1:] + points[:1]):
        # Extend the rod ends a little to avoid visible gaps at the corners.
        step = (b - a).normalized() * tube * 0.35
        parts.beam(a - step, b + step, tube, style, sides=6)


def octahedron(parts, center, width, bottom, top, style):
    parts.shell(center, ((bottom, 0.001), (0, width), (top, 0.001)), style, sides=4)


def leg(parts, a, b, radius, style, *, stripe=None):
    a, b = Vector(a), Vector(b)
    parts.beam(a, b, radius * 0.63, "iron", tip=radius * 0.52, sides=6)
    parts.beam(a.lerp(b, 0.06), a.lerp(b, 0.42), radius, style, tip=radius * 0.85, sides=6)
    parts.beam(a.lerp(b, 0.42), a.lerp(b, 0.55), radius * 0.87,
               stripe or "iron", tip=radius * 0.74, sides=6)
    parts.beam(a.lerp(b, 0.56), a.lerp(b, 0.91), radius * 0.48, "plate", sides=6)


def side_blade(parts, x, outline, thickness, style):
    """Extrude a Y/Z outline across X."""
    area = sum(y * next_z - next_y * z
               for (y, z), (next_y, next_z) in zip(outline, outline[1:] + outline[:1]))
    if area < 0:
        outline = outline[::-1]
    start = len(parts.vertices)
    parts.blade(outline, thickness / 2, -thickness / 2, style)
    parts.vertices[start:] = [(x - v, u, z) for u, v, z in parts.vertices[start:]]
