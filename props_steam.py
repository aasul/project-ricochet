from math import cos, sin, tau

from timing import STEAM_CLIPS, STEAM_IMPACTS
from utils.forms import octahedron, ring
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def forge():
    name = "forge_terminal"
    rig = armature(name + "_rig", {
        "root": ((0, 0, 0), (0, 0, 0.3), None),
        "blueprint": ((0, -0.24, 1.29), (0, -0.24, 1.48), "root"),
        "hammer": ((0, -0.28, 1.93), (0, -0.28, 2.09), "root"),
        "hammer_stage": ((0, -0.29, 1.79), (0, -0.29, 2.20), "root"),
    })
    base = Parts()
    base.box((0, 0.03, 0.10), (1.56, 1.25, 0.20), "iron", chamfer=0.13)
    base.box((0, -0.17, 0.34), (1.16, 0.75, 0.47), "steel", chamfer=0.11)
    base.box((0, -0.17, 0.63), (1.25, 0.80, 0.18), "iron", chamfer=0.061)
    base.box((0, -0.175, 0.733), (1.08, 0.68, 0.066), "hazard", chamfer=0.039)
    for x in (-0.50, 0.50):
        base.beam((x, 0.30, 0.13), (x, 0.42, 2.21), 0.15, "steel", sides=6)
        base.beam((x, 0.40, 2.18), (x, -0.40, 2.24), 0.13, "iron", sides=6)
        base.beam((x, 0.38, 0.56), (x, 0.42, 1.96), 0.041, "copper", sides=6)
        base.box((x, -0.557, 0.41), (0.105, 0.045, 0.21), "amber", chamfer=0.012)
    base.box((0, -0.11, 2.27), (1.27, 0.59, 0.26), "steel", chamfer=0.063)
    base.box((0, -0.42, 2.24), (0.49, 0.05, 0.08), "hazard", chamfer=0.013)
    base.box((0, -0.564, 0.40), (0.49, 0.08, 0.26), "obsidian",
             chamfer=0.035, rotation=(-0.16, 0, 0))
    for x in (-0.14, -0.047, 0.047, 0.14):
        base.box((x, -0.613, 0.431), (0.059, 0.028, 0.105), "cyan", chamfer=0.008)
    base.beam((0, -0.29, 1.82), (0, -0.29, 2.25), 0.15, "iron")
    mount(rig, "root", base)

    hammer = Parts()
    hammer.beam((0, -0.29, 1.94), (0, -0.29, 2.24), 0.082, "plate")
    for x in (-0.17, 0.17):
        hammer.beam((x, -0.21, 1.94), (x, -0.21, 2.22), 0.037, "copper")
    hammer.box((0, -0.28, 1.93), (0.54, 0.39, 0.26), "steel", chamfer=0.048)
    hammer.box((0, -0.28, 1.785), (0.48, 0.33, 0.068), "hazard", chamfer=0.022)
    mount(rig, "hammer", hammer)
    stage = Parts()
    stage.beam((0, -0.29, 1.74), (0, -0.29, 2.36), 0.117, "steel")
    ring(stage, (0, -0.29, 1.84), 0.114, 0.019, "copper", sides=8)
    mount(rig, "hammer_stage", stage)
    hologram = Parts()
    outline = [(-0.25, 1.10), (0.24, 1.10), (0.17, 1.18), (0.10, 1.22),
               (0.13, 1.29), (0.35, 1.42), (0.35, 1.46), (-0.35, 1.46),
               (-0.27, 1.38), (-0.12, 1.33), (-0.13, 1.23)]
    for (x, z), (u, v) in zip(outline, outline[1:] + outline[:1]):
        for y in (-0.335, -0.145):
            hologram.beam((x, y, z), (u, y, v), 0.011, "cyan", sides=4)
        hologram.beam((x, -0.335, z), (x, -0.145, z), 0.008, "cyan", sides=4)
    for z in (1.12, 1.41):
        ring(hologram, (0, -0.24, z), 0.40, 0.006, "cyan", sides=12)
    mount(rig, "blueprint", hologram)

    clips = STEAM_CLIPS[name]
    add_clip(rig, "idle_active", clips["idle_active"], {
        "blueprint": {15: Pose((0, 0, 0.046), (0, 0, 18)), 30: Pose((0, 0, 0.09)),
                      45: Pose((0, 0, 0.046), (0, 0, -18))},
    })
    impact = STEAM_IMPACTS[name]["forge_hammer"][1]
    off = Pose((0, 0, -0.48), scale=0.12)
    stroke = {9: 0.11, 14: 0.09, impact: -1.02, 21: -0.60, 28: 0.06}
    add_clip(rig, "forge_hammer", clips["forge_hammer"], {
        "hammer": {frame: Pose((0, 0, travel)) for frame, travel in stroke.items()},
        "hammer_stage": {frame: Pose((0, 0, min(0, travel * 0.56))) for frame, travel in stroke.items()},
        "blueprint": {11: Pose((0, 0, 0.055), scale=1.12),
                      impact: Pose((0, 0, -0.034), (0, 0, 24), 1.26),
                      24: off, 36: off},
    })
    add_clip(rig, "idle_depleted", clips["idle_depleted"], {
        "blueprint": {0: off, 36: Pose((0, 0, -0.48), scale=0.21), 72: off},
    })


def portal():
    name = "biome_portal"
    z = 2.70
    rig = armature(name + "_rig", {
        "root": ((0, 0, 0), (0, 0, 0.32), None),
        "ring_outer": ((0, -0.14, z), (0, -0.33, z), "root"),
        "ring_inner": ((0, 0.12, z), (0, -0.03, z), "root"),
        "core_iris": ((0, 0.04, z), (0, -0.09, z), "root"),
    })
    base = Parts()
    base.box((0, 0, 0.12), (3.72, 1.65, 0.24), "iron", chamfer=0.16)
    base.box((0, -0.06, 0.28), (3.16, 1.12, 0.18), "steel", chamfer=0.13)
    base.box((0, -0.42, 0.378), (2.16, 0.12, 0.054), "hazard", chamfer=0.018)
    for x in (-1.39, 1.39):
        base.box((x, 0, 0.65), (0.73, 1.04, 1.30), "steel", chamfer=0.14)
        base.box((x, -0.54, 0.67), (0.24, 0.06, 0.69), "iron", chamfer=0.03)
        base.box((x, -0.579, 0.73), (0.064, 0.025, 0.47), "cyan", chamfer=0.009)
    for i in range(8):
        angle = i * tau / 8
        next_angle = angle + tau / 8
        a = (1.80 * cos(angle), 0, z + 1.91 * sin(angle))
        b = (1.80 * cos(next_angle), 0, z + 1.91 * sin(next_angle))
        base.beam(a, b, 0.205, "steel", sides=4)
        x, _, h = a
        base.box((x, 0, h), (0.43, 0.75, 0.38), "iron", chamfer=0.08,
                 rotation=(0, -angle, 0))
        base.box((x, -0.393, h), (0.25, 0.04, 0.19), "hazard", chamfer=0.026,
                 rotation=(0, -angle, 0))
    mount(rig, "root", base)
    for bone, y, radius, color in (("ring_outer", -0.23, 1.59, "cyan"),
                                   ("ring_inner", 0.145, 1.32, "violet")):
        part = Parts()
        ring(part, (0, y, z), radius, 0.069, "iron", axis="Y", sides=8)
        ring(part, (0, y - 0.069, z), radius, 0.018, color, axis="Y", sides=8)
        for i in range(0, 8, 2):
            angle = i * tau / 8
            part.box((radius * cos(angle), y, z + radius * sin(angle)), (0.19, 0.22, 0.27),
                     "steel", chamfer=0.032, rotation=(0, -angle, 0))
        mount(rig, bone, part)
    iris = Parts()
    for i in range(8):
        angle = i * tau / 8
        outline = [(r * cos(angle + a), z + r * sin(angle + a))
                   for r, a in ((0.15, -0.23), (1.15, -0.42), (1.22, 0.29), (0.43, 0.43))]
        iris.blade(outline, 0.066, 0.01, "obsidian")
        (x, h), (u, v) = outline[:2]
        iris.beam((x, -0.012, h), (u, -0.012, v), 0.014, "violet", sides=4)
    octahedron(iris, (0, -0.078, z), 0.16, -0.20, 0.20, "cyan")
    mount(rig, "core_iris", iris)

    clips = STEAM_CLIPS[name]
    add_clip(rig, "idle_dormant", clips["idle_dormant"], {
        "ring_outer": {30: Pose(angles=(0, 9, 0))},
        "ring_inner": {30: Pose(angles=(0, -12, 0))},
        "core_iris": {30: Pose((0, 0.045, 0), scale=0.98)},
    })
    opened = Pose((0, 0, -2.34), (0, 90, 0), 0.12)
    impact = STEAM_IMPACTS[name]["activate"][1]
    add_clip(rig, "activate", clips["activate"], {
        "ring_outer": {13: Pose(angles=(0, 40, 0)), impact: Pose(angles=(0, 135, 0)),
                       34: Pose(angles=(0, 265, 0)), 42: Pose(angles=(0, 360, 0))},
        "ring_inner": {13: Pose(angles=(0, -42, 0)), impact: Pose(angles=(0, -133, 0)),
                       34: Pose(angles=(0, -265, 0)), 42: Pose(angles=(0, -360, 0))},
        "core_iris": {14: Pose((0, 0.12, 0), (0, 30, 0), 0.84),
                      impact: Pose((0, 0.11, -0.20), (0, 61, 0), 0.52), 42: opened},
    })
    duration = clips["idle_open"]
    add_clip(rig, "idle_open", duration, {
        bone: {i * duration // 4: Pose(angles=(0, i * sign * speed, 0)) for i in range(5)}
        for bone, sign, speed in (("ring_outer", 1, 90), ("ring_inner", -1, 90))
    } | {"core_iris": {0: opened, duration: opened}})

