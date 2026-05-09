from math import cos, sin, tau

from timing import STEAM_CLIPS, STEAM_IMPACTS
from utils.forms import octahedron, ring
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def laser_pylon():
    name = "hazard_laser_pylon"
    rig = armature(name + "_rig", {
        "root": ((0, 0, 0), (0, 0, 0.35), None),
        "turret_head": ((0, 0, 2.64), (0, 0, 2.91), "root"),
        "emitter_L": ((0.31, -0.23, 2.71), (0.31, -0.49, 2.71), "turret_head"),
        "emitter_R": ((-0.31, -0.23, 2.71), (-0.31, -0.49, 2.71), "turret_head"),
    })
    base = Parts()
    base.shell((0, 0, 0), ((0, 0.53), (0.09, 0.63), (0.25, 0.58), (0.32, 0.49)), "iron")
    base.shell((0, 0, 0), ((0.25, 0.42), (0.47, 0.39), (1.85, 0.25), (2.43, 0.28)),
               "steel", sides=6)
    base.shell((0, 0, 0), ((2.31, 0.30), (2.39, 0.38), (2.52, 0.35), (2.58, 0.23)), "hazard")
    for x in (-0.30, 0.30):
        base.beam((x, -0.16, 0.22), (x * 0.62, -0.17, 2.21), 0.079, "iron", tip=0.055, sides=6)
        base.beam((x * 0.85, -0.239, 0.77), (x * 0.70, -0.232, 1.78),
                  0.023, "cyan", tip=0.014, sides=4)
    base.box((0, -0.349, 0.68), (0.26, 0.11, 0.43), "obsidian", chamfer=0.033)
    base.box((0, -0.414, 0.69), (0.14, 0.027, 0.29), "frost", chamfer=0.013)
    mount(rig, "root", base)
    turret = Parts()
    turret.box((0, 0.02, 2.73), (0.98, 0.66, 0.45), "steel", chamfer=0.10)
    turret.box((0, 0.08, 3.045), (0.59, 0.48, 0.31), "iron", chamfer=0.063)
    turret.box((0, -0.169, 3.045), (0.35, 0.04, 0.089), "cyan", chamfer=0.014)
    for x in (-0.22, 0.22):
        turret.box((x, 0.269, 2.93), (0.20, 0.17, 0.11), "frost", chamfer=0.018)
    mount(rig, "turret_head", turret)
    for side, x in (("L", 0.31), ("R", -0.31)):
        lens = Parts()
        lens.beam((x, -0.17, 2.71), (x, -0.51, 2.71), 0.18, "iron", tip=0.158)
        lens.beam((x, -0.48, 2.71), (x, -0.55, 2.71), 0.133, "frost", sides=8)
        lens.beam((x, -0.54, 2.71), (x, -0.57, 2.71), 0.083, "cyan", tip=0.066)
        ring(lens, (x, -0.564, 2.71), 0.122, 0.015, "cyan", axis="Y", sides=8)
        mount(rig, f"emitter_{side}", lens)

    clips = STEAM_CLIPS[name]
    duration = clips["idle_spin"]
    add_clip(rig, "idle_spin", duration, {
        "turret_head": {i * duration // 4: Pose(angles=(0, 0, i * 90)) for i in range(5)},
        "emitter_L": {duration // 2: Pose(angles=(7, 0, 0))},
        "emitter_R": {duration // 2: Pose(angles=(-7, 0, 0))},
    })
    add_clip(rig, "overcharge", clips["overcharge"], {
        "turret_head": {7: Pose(angles=(-8, 0, 0)), 14: Pose(angles=(13, 0, 0)),
                        18: Pose(angles=(-5, 0, 0))},
        "emitter_L": {8: Pose((0, 0.05, 0), scale=0.86), 14: Pose((0, -0.18, 0), scale=1.25)},
        "emitter_R": {8: Pose((0, 0.05, 0), scale=0.86), 14: Pose((0, -0.18, 0), scale=1.25)},
    })


def crusher():
    name = "hazard_crusher_piston"
    rig = armature(name + "_rig", {
        "root": ((0, 0, 0), (0, 0, 0.35), None),
        "piston_head": ((0, 0, 2.74), (0, 0, 3.34), "root"),
        "ram_stage_upper": ((0, 0.04, 2.96), (0, 0.04, 3.45), "root"),
        "ram_stage_lower": ((0, 0.04, 2.91), (0, 0.04, 3.42), "root"),
        "warning_lamp": ((0, -0.49, 3.75), (0, -0.49, 3.93), "root"),
    })
    frame = Parts()
    for x in (-1.23, 1.23):
        frame.box((x, 0, 0.14), (0.68, 1.22, 0.28), "iron", chamfer=0.09)
        frame.box((x, 0.03, 1.86), (0.46, 0.71, 3.48), "steel", chamfer=0.083)
        frame.box((x, -0.35, 1.78), (0.28, 0.09, 3.04), "iron", chamfer=0.03)
        for z in (0.57, 2.94):
            frame.box((x, -0.40, z), (0.31, 0.082, 0.34), "hazard", chamfer=0.029)
        frame.beam((x, 0.43, 0.38), (x, 0.43, 3.57), 0.075, "copper")
    frame.box((0, 0.03, 3.69), (3.03, 0.96, 0.62), "steel", chamfer=0.12)
    frame.box((0, -0.464, 3.69), (2.51, 0.064, 0.37), "iron", chamfer=0.054)
    frame.beam((0, 0.04, 2.97), (0, 0.04, 3.81), 0.49, "iron")
    ring(frame, (0, 0.04, 2.98), 0.44, 0.041, "hazard", sides=8)
    mount(rig, "root", frame)
    head = Parts()
    head.beam((0, 0.04, 2.63), (0, 0.04, 3.55), 0.31, "plate")
    for x in (-0.51, 0.51):
        head.beam((x, 0.04, 2.54), (x, 0.04, 3.44), 0.086, "steel", sides=6)
    head.box((0, 0, 2.62), (1.82, 1.03, 0.46), "steel", chamfer=0.083)
    head.box((0, -0.522, 2.61), (1.61, 0.069, 0.28), "hazard", chamfer=0.02)
    for x in (-0.64, -0.22, 0.22, 0.64):
        head.box((x, 0, 2.32), (0.31, 0.91, 0.14), "iron", chamfer=0.028)
    mount(rig, "piston_head", head)
    for bone, bottom, radius in (("ram_stage_upper", 2.95, 0.425),
                                 ("ram_stage_lower", 2.91, 0.365)):
        stage = Parts()
        stage.beam((0, 0.04, bottom), (0, 0.04, 3.85), radius, "steel")
        ring(stage, (0, 0.04, bottom + 0.054), radius, 0.029, "copper", sides=8)
        mount(rig, bone, stage)
    lamp = Parts()
    lamp.beam((0, -0.49, 3.72), (0, -0.562, 3.72), 0.137, "steel", sides=8)
    lamp.beam((0, -0.558, 3.72), (0, -0.64, 3.72), 0.10, "amber", tip=0.061)
    lamp.box((0.079, -0.619, 3.762), (0.06, 0.04, 0.06), "red", chamfer=0.008)
    mount(rig, "warning_lamp", lamp)

