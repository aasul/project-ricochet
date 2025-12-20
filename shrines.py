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


def relic():
    rig = armature("relic_pedestal_rig", {
        "root": ((0, 0, 0), (0, 0, 0.35), None),
        "relic": ((0, 0, 1.54), (0, 0, 1.70), "root"),
        "gimbal": ((0, 0, 1.28), (0, 0, 1.5), "root"),
    })
    base = Parts()
    base.shell((0, 0, 0), ((0, 0.52), (0.075, 0.56), (0.16, 0.51),
                          (0.21, 0.41), (0.96, 0.325), (1.04, 0.46)), "obsidian", sides=8)
    base.shell((0, 0, 0), ((0.10, 0.54), (0.17, 0.515)), "gold", sides=8)
    base.shell((0, 0, 0), ((0.955, 0.348), (1.043, 0.465), (1.095, 0.425)), "gold", sides=8)
    ring(base, (0, 0, 1.099), 0.381, 0.016, "cyan", sides=12)
    base.box((0, -0.327, 0.57), (0.187, 0.052, 0.57), "gold", chamfer=0.019)
    base.box((0, -0.361, 0.57), (0.066, 0.022, 0.482), "cyan", chamfer=0.011)
    for i in range(3):
        a = (i + 0.5) * tau / 3
        x, y = cos(a), sin(a)
        base.beam((x * 0.37, y * 0.37, 0.17), (x * 0.33, y * 0.33, 0.96),
                  0.054, "steel", tip=0.041, sides=4)
    mount(rig, "root", base)
    gimbal = Parts()
    ring(gimbal, (0, 0, 1.28), 0.398, 0.035, "gold", sides=12)
    for i in range(3):
        a = i * tau / 3
        x, y = cos(a), sin(a)
        gimbal.beam((x * 0.38, y * 0.38, 1.28), (x * 0.45, y * 0.45, 1.53),
                    0.073, "gold", tip=0.032, sides=4)
        gimbal.beam((x * 0.449, y * 0.449, 1.49), (x * 0.468, y * 0.468, 1.57),
                    0.029, "cyan", tip=0.008, sides=4)
    mount(rig, "gimbal", gimbal)
    relic = Parts()
    octahedron(relic, (0, 0, 1.54), 0.215, -0.25, 0.26, "cyan")
    for i in range(4):
        a = (i + 0.5) * tau / 4
        x, y = 0.214 * cos(a), 0.214 * sin(a)
        relic.beam((0, 0, 1.788), (x, y, 1.54), 0.009, "gold", sides=4)
        relic.beam((x, y, 1.54), (0, 0, 1.298), 0.009, "gold", sides=4)
    mount(rig, "relic", relic)

    add_clip(rig, "idle_hover", 72, {
        "relic": {18: Pose((0, 0, 0.071), (0, 0, 90)), 36: Pose(angles=(0, 0, 180)),
                  54: Pose((0, 0, 0.071), (0, 0, 270)), 72: Pose(angles=(0, 0, 360))},
        "gimbal": {18: Pose(angles=(9, 5, -90)), 36: Pose(angles=(0, 0, -180)),
                   54: Pose(angles=(-9, -5, -270)), 72: Pose(angles=(0, 0, -360))},
    })
    add_clip(rig, "claim", 32, {
        "relic": {8: Pose((0, 0, 0.20), (0, 0, 90), 1.12),
                  15: Pose((0, 0, 0.36), (-8, 0, 180), 1.06),
                  23: Pose((0, -0.14, 0.61), (-15, 0, 265), 0.36),
                  32: Pose((0, -0.29, 0.85), (-18, 0, 360), 0.001)},
        "gimbal": {9: Pose((0, 0, 0.066), (15, 0, 34), 1.12),
                   17: Pose((0, 0, -0.07), (-12, 0, 73), 0.96),
                   32: Pose((0, 0, -0.18), (0, 0, 90), 0.82)},
    })


ASSETS = {"shrine_blood": blood, "relic_pedestal": relic}
