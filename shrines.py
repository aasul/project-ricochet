from math import cos, sin, tau

from utils.forms import octahedron, ring
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def blood():
    rig = armature("shrine_blood_rig", {
        "root": ((0, 0, 0), (0, 0, 0.31), None),
        "heart": ((0, 0, 1.88), (0, 0, 2.08), "root"),
        "cage_L": ((0.28, 0.02, 1.27), (0.37, 0.02, 1.68), "root"),
        "cage_R": ((-0.28, 0.02, 1.27), (-0.37, 0.02, 1.68), "root"),
    })
    pedestal = Parts()
    pedestal.shell((0, 0, 0), ((0, 0.59), (0.08, 0.64), (0.17, 0.58), (0.25, 0.47)),
                   "iron", sides=8)
    pedestal.shell((0, 0, 0), ((0.23, 0.43), (0.44, 0.38), (0.93, 0.25), (1.18, 0.37),
                               (1.27, 0.50), (1.43, 0.52)), "obsidian", sides=8)
    pedestal.shell((0, 0, 0), ((1.25, 0.51), (1.33, 0.524), (1.38, 0.524)), "crimson", sides=8)
    pedestal.shell((0, 0, 0), ((1.420, 0.449), (1.449, 0.401)), "red", sides=8)
    pedestal.blade([(0, 0.32), (0.19, 0.49), (0.13, 0.86), (0, 1.12),
                    (-0.13, 0.86), (-0.19, 0.49)], -0.17, -0.394, "crimson")
    pedestal.blade([(0, 0.40), (0.061, 0.57), (0, 0.95), (-0.061, 0.57)], -0.395, -0.410, "red")
    for i in range(6):
        a = i * tau / 6
        x, y = cos(a), sin(a)
        pedestal.beam((x * 0.52, y * 0.52, 0.12), (x * 0.32, y * 0.32, 0.69),
                      0.064, "steel", tip=0.039, sides=4)
        pedestal.beam((x * 0.29, y * 0.29, 0.76), (x * 0.438, y * 0.438, 1.32),
                      0.035, "crimson", tip=0.052, sides=6)
    mount(rig, "root", pedestal)
    for side, sign in (("L", 1), ("R", -1)):
        cage = Parts()
        for y in (-0.16, 0.19):
            a, b = (sign * 0.27, y, 1.30), (sign * 0.46, y, 1.59)
            c, d = (sign * 0.35, y, 1.96), (sign * 0.243, y, 2.077)
            cage.beam(a, b, 0.082, "iron", tip=0.062, sides=4)
            cage.beam(b, c, 0.063, "steel", tip=0.041, sides=4)
            cage.beam(c, d, 0.042, "crimson", tip=0.008, sides=4)
        mount(rig, f"cage_{side}", cage)
    heart = Parts()
    heart.shell((0, 0, 1.84), ((-0.32, 0.014), (-0.135, 0.15), (0.048, 0.251),
                                  (0.178, 0.198), (0.241, 0.084)), "crimson", sides=7)
    for x, top in ((-0.125, 2.20), (0.128, 2.156)):
        heart.shell((x, -0.007, 1.97), ((-0.14, 0.12), (-0.011, 0.15),
                                       (0.085, 0.126), (top - 1.97, 0.013)), "red", sides=5)
    heart.beam((0.092, -0.19, 1.93), (0.008, -0.187, 1.74), 0.042, "viscera", tip=0.025, sides=4)
    heart.beam((0.008, -0.187, 1.74), (-0.065, -0.13, 1.64), 0.025, "red", tip=0.006, sides=4)
    mount(rig, "heart", heart)

    add_clip(rig, "idle_active", 60, {
        "heart": {11: Pose((0, 0, 0.039), (0, 0, 66), 1.08),
                  16: Pose((0, 0, 0.055), (0, 0, 96), 0.97),
                  26: Pose((0, 0, 0.079), (0, 0, 156), 1.15),
                  39: Pose((0, 0, 0.035), (0, 0, 234)),
                  50: Pose((0, 0, 0.024), (0, 0, 300), 1.045),
                  60: Pose(angles=(0, 0, 360))},
        "cage_L": {28: Pose(angles=(0, 4, 0))}, "cage_R": {28: Pose(angles=(0, -4, 0))},
    })
    depleted = Pose((0, 0, -0.555), (0, 0, 0), 0.19)
    add_clip(rig, "activate", 38, {
        "heart": {7: Pose((0, 0, 0.15), (0, 0, 78), 1.16),
                  13: Pose((0, 0, 0.33), (0, 0, 163), 1.36),
                  19: Pose((0, 0, 0.26), (0, 0, 243), 0.88),
                  28: Pose((0, 0, -0.43), (0, 0, 333), 0.27),
                  38: Pose(depleted.offset, (0, 0, 360), depleted.scale)},
        "cage_L": {12: Pose(angles=(0, 34, -7)), 38: Pose(angles=(0, -15, 0))},
        "cage_R": {12: Pose(angles=(0, -34, 7)), 38: Pose(angles=(0, 15, 0))},
    })
    add_clip(rig, "idle_depleted", 72, {
        "heart": {0: depleted, 36: Pose((0, 0, -0.532), (0, 0, 19), 0.21), 72: depleted},
        "cage_L": {0: Pose(angles=(0, -15, 0)), 34: Pose(angles=(0, -14, 0)),
                   72: Pose(angles=(0, -15, 0))},
        "cage_R": {0: Pose(angles=(0, 15, 0)), 34: Pose(angles=(0, 14, 0)),
                   72: Pose(angles=(0, 15, 0))},
    })

