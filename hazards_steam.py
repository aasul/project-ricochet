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

    clips = STEAM_CLIPS[name]
    add_clip(rig, "idle_raised", clips["idle_raised"], {
        "warning_lamp": {15: Pose(angles=(0, 37, 0), scale=1.12)},
        "piston_head": {15: Pose((0, 0, -0.018))},
    })
    armed = Pose((0, 0, 0.13))
    amber = Pose(angles=(0, 0, 0), scale=1.28)
    add_clip(rig, "windup", clips["windup"], {
        "piston_head": {9: Pose((0, 0, 0.056)), 20: armed},
        "warning_lamp": {5: amber, 10: Pose(scale=0.72), 15: amber, 20: amber},
    })
    impact = STEAM_IMPACTS[name]["slam_impact"][1]
    stroke = {0: armed.offset[2], 5: -0.14, impact: -2.24, 13: -2.12, 17: -2.23, 24: -2.23}
    add_clip(rig, "slam_impact", clips["slam_impact"], {
        "piston_head": {frame: Pose((0, 0, travel)) for frame, travel in stroke.items()},
        **{bone: {frame: Pose((0, 0, min(0, travel * fraction))) for frame, travel in stroke.items()}
           for bone, fraction in (("ram_stage_upper", 0.39), ("ram_stage_lower", 0.73))},
        "warning_lamp": {0: amber, impact: Pose(scale=1.49), 16: Pose(scale=0.88)},
    })


def gravity_well():
    name = "hazard_gravity_well"
    rig = armature(name + "_rig", {
        "root": ((0, 0, 0), (0, 0, 0.23), None),
        "grav_ring": ((0, 0, 0.42), (0, 0, 0.57), "root"),
        "singularity_core": ((0, 0, 0.62), (0, 0, 0.78), "root"),
    })
    base = Parts()
    base.shell((0, 0, 0), ((0, 1.03), (0.10, 1.19), (0.21, 1.19), (0.29, 0.97)), "iron")
    ring(base, (0, 0, 0.255), 0.99, 0.053, "steel", sides=8)
    ring(base, (0, 0, 0.298), 0.83, 0.027, "violet", sides=8)
    for i in range(8):
        a = i * tau / 8
        x, y = cos(a), sin(a)
        base.box((0.91 * x, 0.91 * y, 0.28), (0.20, 0.33, 0.16), "steel",
                 chamfer=0.035, rotation=(0, 0, a))
        base.box((0.92 * x, 0.92 * y, 0.363), (0.054, 0.174, 0.022), "cyan",
                 chamfer=0.008, rotation=(0, 0, a))
    mount(rig, "root", base)
    gyro = Parts()
    ring(gyro, (0, 0, 0.42), 0.67, 0.043, "obsidian", sides=12)
    ring(gyro, (0, 0, 0.458), 0.63, 0.019, "violet", sides=12)
    for x in (-0.60, 0.60):
        gyro.beam((x, 0, 0.43), (0.41 * x, 0, 0.72), 0.07, "steel", tip=0.018, sides=4)
    mount(rig, "grav_ring", gyro)
    core = Parts()
    octahedron(core, (0, 0, 0.62), 0.26, -0.24, 0.26, "obsidian")
    for z in (0.52, 0.62, 0.72):
        ring(core, (0, 0, z), 0.23 - abs(z - 0.62), 0.018, "violet", sides=8)
    octahedron(core, (0, -0.11, 0.64), 0.15, -0.15, 0.17, "cyan")
    mount(rig, "singularity_core", core)
    clips = STEAM_CLIPS[name]
    duration = clips["idle_pull"]
    add_clip(rig, "idle_pull", duration, {
        "grav_ring": {i * duration // 4: Pose(angles=(8 * (i % 2), 0, i * 90)) for i in range(5)},
        "singularity_core": {i * duration // 4: Pose((0, 0, 0.08 * (i % 2)), (0, 0, -i * 90))
                             for i in range(5)},
    })
    impact = STEAM_IMPACTS[name]["pulse_eject"][1]
    add_clip(rig, "pulse_eject", clips["pulse_eject"], {
        "grav_ring": {7: Pose(angles=(8, 0, 30), scale=0.75),
                      impact: Pose((0, 0, 0.09), (0, 0, 85), 1.26), 19: Pose(angles=(0, 0, 155))},
        "singularity_core": {7: Pose((0, 0, -0.075), (0, 0, -50), 0.68),
                             impact: Pose((0, 0, 0.54), (0, 0, -125), 1.36),
                             18: Pose((0, 0, 0.22), (0, 0, -220)), 24: Pose(angles=(0, 0, -360))},
    })


def cryo_mine():
    name = "hazard_cryo_mine"
    rig = armature(name + "_rig", {
        "root": ((0, 0, 0), (0, 0, 0.21), None),
        "core_crystal": ((0, 0, 0.86), (0, 0, 1.04), "root"),
    })
    base = Parts()
    base.shell((0, 0, 0), ((0, 0.44), (0.075, 0.51), (0.22, 0.46), (0.35, 0.33)), "iron", sides=6)
    base.shell((0, 0, 0), ((0.22, 0.32), (0.44, 0.40), (0.58, 0.32)), "steel", sides=6)
    for i in range(6):
        a = i * tau / 6
        x, y = cos(a), sin(a)
        base.beam((0.35 * x, 0.35 * y, 0.38), (0.29 * x, 0.29 * y, 1.13),
                  0.055, "steel", tip=0.046, sides=4)
        base.beam((0.37 * x, 0.37 * y, 0.48), (0.54 * x, 0.54 * y, 1.16),
                  0.096, "frost", tip=0.006, sides=4)
    ring(base, (0, 0, 1.13), 0.29, 0.05, "iron", sides=6)
    ring(base, (0, 0, 1.161), 0.244, 0.014, "cyan", sides=6)
    mount(rig, "root", base)
    shard = Parts()
    shard.shell((0, 0, 0.86), ((-0.36, 0.01), (-0.10, 0.22), (0.19, 0.198), (0.64, 0.003)),
                "frost", sides=5)
    shard.beam((0, -0.20, 0.79), (0, -0.021, 1.45), 0.043, "cyan", tip=0.004, sides=4)
    mount(rig, "core_crystal", shard)
    add_clip(rig, "idle_pulse", STEAM_CLIPS[name]["idle_pulse"], {
        "core_crystal": {9: Pose((0, 0, 0.028), (0, 0, 90)),
                         18: Pose((0, 0, 0.069), (0, 0, 180), 1.08),
                         27: Pose((0, 0, 0.028), (0, 0, 270)), 36: Pose(angles=(0, 0, 360))},
    })


def bounce_bumper():
    name = "hazard_bounce_bumper"
    rig = armature(name + "_rig", {
        "root": ((0, 0, 0), (0, 0, 0.24), None),
        "bumper_ring": ((0, 0, 1.43), (0, 0, 1.63), "root"),
        "cap": ((0, 0, 1.81), (0, 0, 2.04), "root"),
    })
    base = Parts()
    base.shell((0, 0, 0), ((0, 0.68), (0.11, 0.76), (0.27, 0.68), (0.34, 0.52)), "iron")
    base.shell((0, 0, 0), ((0.28, 0.49), (0.42, 0.43), (1.19, 0.31), (1.83, 0.27)), "steel")
    base.shell((0, 0, 0), ((0.39, 0.49), (0.52, 0.46), (0.58, 0.40)), "hazard")
    for i in range(4):
        a = i * tau / 4
        x, y = cos(a), sin(a)
        base.beam((0.46 * x, 0.46 * y, 0.31), (0.34 * x, 0.34 * y, 1.26),
                  0.08, "iron", tip=0.064, sides=6)
        base.beam((0.43 * x, 0.43 * y, 0.52), (0.36 * x, 0.36 * y, 1.02),
                  0.021, "amber", sides=4)
    mount(rig, "root", base)
    bumper = Parts()
    bumper.shell((0, 0, 1.43), ((-0.25, 0.55), (-0.13, 0.75), (0.13, 0.75), (0.25, 0.56)), "iron",
                 sides=12)
    ring(bumper, (0, 0, 1.47), 0.733, 0.025, "cyan", sides=12)
    ring(bumper, (0, 0, 1.35), 0.729, 0.026, "amber", sides=12)
    mount(rig, "bumper_ring", bumper)
    cap = Parts()
    cap.shell((0, 0, 1.81), ((-0.21, 0.29), (0.00, 0.42), (0.14, 0.49), (0.29, 0.38)), "steel")
    ring(cap, (0, 0, 2.098), 0.286, 0.014, "cyan", sides=8)
    cap.shell((0, 0, 2.092), ((-0.019, 0.21), (0.014, 0.15)), "amber")
    mount(rig, "cap", cap)
    clips = STEAM_CLIPS[name]
    add_clip(rig, "idle", clips["idle"], {
        "bumper_ring": {18: Pose(scale=1.035)}, "cap": {18: Pose((0, 0, 0.014))},
    })
    impact = STEAM_IMPACTS[name]["rebound_hit"][1]
    add_clip(rig, "rebound_hit", clips["rebound_hit"], {
        "cap": {impact: Pose((0, 0, -0.16)), 8: Pose((0, 0, 0.14)), 12: Pose((0, 0, -0.043))},
        "bumper_ring": {impact: Pose((0, 0, -0.10), scale=0.82),
                        8: Pose((0, 0, 0.11), scale=1.22), 12: Pose(scale=0.94)},
    })


ASSETS = {
    "hazard_laser_pylon": laser_pylon,
    "hazard_crusher_piston": crusher,
    "hazard_gravity_well": gravity_well,
    "hazard_cryo_mine": cryo_mine,
    "hazard_bounce_bumper": bounce_bumper,
}
