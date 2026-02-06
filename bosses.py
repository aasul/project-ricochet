from math import cos, sin, tau

from timing import FINISHERS
from utils.forms import leg, octahedron, ring
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount

SIDES = (("L", 1), ("R", -1))


def phase_clips(rig, duration, open_pose, shock_pose):
    add_clip(rig, "phase_transition", duration, {
        bone: {duration // 3: shock_pose.get(bone, Pose()), duration - 7: pose, duration: pose}
        for bone, pose in open_pose.items()
    })
    add_clip(rig, "idle_phase_2", 48, {
        bone: {0: pose, 12: Pose(pose.offset, (pose.angles[0] + 4, pose.angles[1],
                                               pose.angles[2]), pose.scale * 1.04),
               25: pose, 37: Pose(pose.offset, (pose.angles[0] - 3, pose.angles[1],
                                               pose.angles[2]), pose.scale), 48: pose}
        for bone, pose in open_pose.items()
    })


def finish_clips(rig, ready, impact_pose, wreck, *, stagger_frames=42, death_frames=54):
    add_clip(rig, "stagger_glory_ready", stagger_frames, {
        bone: {0: pose, stagger_frames * 5 // 14: Pose(pose.offset, (pose.angles[0] + 6, pose.angles[1] - 5,
                                              pose.angles[2]), pose.scale),
               stagger_frames * 5 // 7: pose, stagger_frames: pose}
        for bone, pose in ready.items()
    })
    duration, impact = FINISHERS["gk_boss_finisher"]
    add_clip(rig, "gk_boss_finisher", duration, {
        bone: {0: ready.get(bone, Pose()), impact - 4: ready.get(bone, Pose()),
               impact: pose, duration: wreck[bone]}
        for bone, pose in impact_pose.items()
    })
    add_clip(rig, "death", death_frames, {
        bone: {11: impact_pose[bone], death_frames - 17: pose, death_frames: pose} for bone, pose in wreck.items()
    })


def warden():
    joints = {
        "root": ((0, 0.04, 1.26), (0, 0.04, 1.58), None),
        "torso": ((0, 0.02, 1.55), (0, 0.02, 2.61), "root"),
        "helm": ((0, -0.11, 2.60), (0, -0.11, 3.06), "torso"),
        "furnace": ((0, -0.42, 2.17), (0, -0.62, 2.17), "torso"),
    }
    for side, sign in SIDES:
        hip = (sign * 0.46, 0.06, 1.27)
        knee = (sign * 0.54, -0.15, 0.73)
        ankle = (sign * 0.58, 0.045, 0.22)
        shoulder = (sign * 0.83, 0.032, 2.45)
        elbow = (sign * 1.12, -0.09, 1.76)
        tool = (sign * 1.20, -0.47, 1.38)
        joints.update({
            f"hip_{side}": (hip, knee, "root"), f"knee_{side}": (knee, ankle, f"hip_{side}"),
            f"foot_{side}": (ankle, (ankle[0], -0.30, 0.12), f"knee_{side}"),
            f"shoulder_{side}": (shoulder, elbow, "torso"),
            f"elbow_{side}": (elbow, tool, f"shoulder_{side}"),
            f"rib_{side}": ((sign * 0.62, -0.36, 2.17), (sign * 0.62, -0.36, 2.62), "torso"),
        })
    joints.update({
        "saw_R": ((-1.20, -0.47, 1.38), (-1.20, -0.65, 1.38), "elbow_R"),
        "claw_L": ((1.20, -0.47, 1.38), (1.20, -0.55, 1.04), "elbow_L"),
        "hook": ((1.20, -0.57, 1.22), (1.20, -0.58, 0.58), "claw_L"),
    })
    rig = armature("boss_warden_rig", joints)

    hips = Parts()
    hips.box((0, 0.03, 1.35), (1.26, 0.71, 0.37), "iron", chamfer=0.061)
    hips.box((0, -0.365, 1.33), (0.66, 0.13, 0.246), "hazard", chamfer=0.024)
    for _, sign in SIDES:
        hips.beam((0.15 * sign, 0.23, 1.38), (0.57 * sign, 0.26, 1.58), 0.09, "rust", sides=6)
    mount(rig, "root", hips)
    chest = Parts()
    chest.box((0, 0.075, 2.13), (1.64, 0.88, 1.19), "obsidian", chamfer=0.12)
    chest.box((0, -0.404, 2.15), (1.02, 0.16, 0.87), "iron", chamfer=0.066)
    chest.box((0, 0.483, 2.20), (1.13, 0.25, 0.85), "rust", chamfer=0.052)
    chest.box((0, -0.36, 2.64), (0.85, 0.226, 0.22), "steel", chamfer=0.037)
    for _, sign in SIDES:
        x = sign * 0.57
        chest.beam((x, 0.37, 2.37), (x, 0.37, 2.96), 0.116, "iron", sides=6)
        chest.beam((x, 0.37, 2.88), (x, 0.37, 3.06), 0.147, "rust", sides=6)
        chest.beam((x, 0.37, 3.033), (x, 0.37, 3.064), 0.095, "red", sides=6)
    mount(rig, "torso", chest)
    furnace = Parts()
    furnace.box((0, -0.518, 2.17), (0.81, 0.193, 0.708), "crimson", chamfer=0.057)
    furnace.box((0, -0.613, 2.17), (0.66, 0.067, 0.634), "red", chamfer=0.043)
    for z in (1.94, 2.07, 2.20, 2.33, 2.46):
        furnace.beam((-0.27, -0.667, z), (0.27, -0.667, z), 0.035, "amber", sides=6)
    mount(rig, "furnace", furnace)
    helm = Parts()
    helm.box((0, -0.115, 2.853), (0.64, 0.56, 0.47), "iron", chamfer=0.074)
    helm.box((0, -0.406, 2.843), (0.51, 0.122, 0.27), "steel", chamfer=0.029)
    helm.box((0, -0.477, 2.898), (0.41, 0.029, 0.062), "red", chamfer=0.009)
    helm.box((0, -0.296, 3.045), (0.172, 0.251, 0.13), "rust", chamfer=0.018)
    for _, sign in SIDES:
        a, b, c = (sign * 0.25, -0.13, 2.99), (sign * 0.45, -0.10, 3.19), (sign * 0.43, -0.26, 3.393)
        helm.beam(a, b, 0.126, "steel", tip=0.081, sides=6)
        helm.beam(b, c, 0.083, "plate", tip=0.008, sides=6)
        helm.box((sign * 0.212, -0.447, 2.755), (0.103, 0.11, 0.19), "rust", chamfer=0.013)
    helm.box((0, -0.252, 3.344), (0.09, 0.18, 0.112), "obsidian", chamfer=0.033)
    helm.beam((0, -0.245, 3.045), (0, -0.245, 3.351), 0.075, "iron", tip=0.045, sides=4)
    mount(rig, "helm", helm)

    for side, sign in SIDES:
        ribs = Parts()
        for i, z in enumerate((1.87, 2.04, 2.22, 2.39, 2.54)):
            a = (sign * 0.64, -0.398, z + 0.04)
            b = (sign * 0.44, -0.64, z - 0.035)
            c = (sign * (0.095 + abs(i - 2) * 0.031), -0.713, z + 0.012)
            ribs.beam(a, b, 0.082, "steel", tip=0.061, sides=6)
            ribs.beam(b, c, 0.065, "iron", tip=0.035, sides=6)
        mount(rig, f"rib_{side}", ribs)
        for joint, radius, style in (("hip", 0.233, "steel"), ("knee", 0.226, "steel"),
                                     ("shoulder", 0.282, "rust"), ("elbow", 0.218, "steel")):
            bone = f"{joint}_{side}"
            a, b, _ = joints[bone]
            part = Parts()
            leg(part, a, b, radius, style, stripe="hazard")
            if joint == "shoulder":
                part.box((sign * 0.93, 0.02, 2.45), (0.65, 0.71, 0.39), "steel",
                         chamfer=0.068)
                for y in (-0.20, 0.15):
                    part.beam((sign * 0.91, y, 2.59), (sign * 1.17, y, 2.92),
                              0.111, "iron", tip=0.012, sides=4)
            mount(rig, bone, part)
        foot = Parts()
        foot.box((sign * 0.58, -0.099, 0.136), (0.51, 0.73, 0.272), "iron", chamfer=0.056)
        foot.box((sign * 0.58, -0.207, 0.237), (0.41, 0.51, 0.169), "steel", chamfer=0.033)
        foot.box((sign * 0.58, -0.472, 0.131), (0.37, 0.034, 0.105), "hazard", chamfer=0.012)
        mount(rig, f"foot_{side}", foot)
    saw = Parts()
    x, z = -1.2, 1.38
    for radius, a, b, style in ((0.52, -0.46, -0.58, "steel"), (0.37, -0.57, -0.61, "iron"),
                                (0.20, -0.607, -0.659, "hazard"), (0.102, -0.651, -0.677, "amber")):
        saw.beam((x, a, z), (x, b, z), radius, style, sides=16)
    for i in range(16):
        a = i * tau / 16
        pts = [(x + r * cos(a + d), z + r * sin(a + d))
               for r, d in ((0.50, -0.12), (0.65, -0.05), (0.665, 0.09), (0.49, 0.19))]
        saw.blade(pts, -0.487, -0.564, "plate" if i % 4 else "rust")
        a += 0.10
        saw.beam((x + cos(a) * 0.31, -0.621, z + sin(a) * 0.31),
                 (x + cos(a + 0.2) * 0.45, -0.589, z + sin(a + 0.2) * 0.45),
                 0.026, "obsidian", sides=4)
    mount(rig, "saw_R", saw)
    claw = Parts()
    claw.box((1.20, -0.476, 1.34), (0.4, 0.37, 0.27), "steel", chamfer=0.045)
    for _, sign in SIDES:
        a, b, c = (1.20 + sign * 0.125, -0.55, 1.31), (1.20 + sign * 0.21, -0.73, 1.075), (1.2 + sign * 0.09, -0.85, 0.94)
        claw.beam(a, b, 0.081, "obsidian", tip=0.065, sides=6)
        claw.beam(b, c, 0.066, "plate", tip=0.017, sides=4)
    mount(rig, "claw_L", claw)
    hook = Parts()
    for i in range(4):
        z = 1.174 - 0.119 * i
        if i % 2:
            hook.beam((1.2, -0.58, z + 0.057), (1.2, -0.58, z - 0.058), 0.031, "steel", sides=4)
        else:
            ring(hook, (1.2, -0.58, z), 0.059, 0.016, "steel", axis="Y", sides=8)
    hook.blade([(1.12, 0.77), (1.15, 0.48), (1.31, 0.39), (1.43, 0.49),
                (1.43, 0.64), (1.36, 0.56), (1.29, 0.53), (1.25, 0.63),
                (1.28, 0.77)], -0.548, -0.627, "rust")
    mount(rig, "hook", hook)

    add_clip(rig, "idle", 60, {
        "torso": {30: Pose((0, 0, 0.026), (-3, 0, 0))},
        "furnace": {15: Pose(scale=1.06), 39: Pose(scale=1.08)},
        "hook": {15: Pose(angles=(12, 0, -8)), 46: Pose(angles=(-8, 0, 9))},
        "saw_R": {f: Pose(angles=(0, 90 * i, 0)) for i, f in enumerate(range(0, 61, 15))},
    })
    move = {"root": {10: Pose((0, 0, 0.067), (0, 3, 0)), 30: Pose((0, 0, 0.067), (0, -3, 0))},
            "torso": {10: Pose(angles=(3, 0, -5)), 30: Pose(angles=(3, 0, 5))},
            "hook": {10: Pose(angles=(22, 0, 0)), 30: Pose(angles=(-20, 0, 0))}}
    for i, (side, _) in enumerate(SIDES):
        for bone, angles in (("hip", (-17, -2, 17, 2)), ("knee", (4, 3, 5, 29)),
                             ("foot", (11, -7, -19, -18)), ("shoulder", (11, 0, -11, 0))):
            move[f"{bone}_{side}"] = {f: Pose(angles=(angles[(j + i * 2) % 4], 0, 0))
                                      for j, f in enumerate(range(0, 41, 10))}
    add_clip(rig, "move", 40, move)
    add_clip(rig, "windup_slam", 35, {
        "root": {10: Pose((0, 0.13, -0.09)), 35: Pose((0, 0.17, -0.17), (-12, 0, 0))},
        "torso": {22: Pose(angles=(-12, 0, -13)), 35: Pose(angles=(-14, 0, -18))},
        "shoulder_R": {27: Pose(angles=(-129, 0, -12)), 35: Pose(angles=(-132, 0, -12))},
        "elbow_R": {28: Pose(angles=(-59, 0, 0)), 35: Pose(angles=(-64, 0, 0))},
        "saw_R": {f: Pose(angles=(0, -90 * i, 0)) for i, f in enumerate((0, 12, 20, 25, 29, 32, 35))},
        "claw_L": {26: Pose(angles=(16, -5, -20)), 35: Pose(angles=(18, -7, -21))},
    })
    add_clip(rig, "windup_barrage", 38, {
        "torso": {11: Pose(angles=(-7, 0, -14)), 32: Pose(angles=(14, 0, 12)),
                  38: Pose(angles=(16, 0, 15))},
        "shoulder_L": {12: Pose(angles=(-54, 0, 38)), 30: Pose(angles=(-76, 0, -22)),
                       38: Pose(angles=(-79, 0, -22))},
        "claw_L": {16: Pose(angles=(23, 0, 11)), 38: Pose(angles=(-17, 0, 3))},
        "hook": {12: Pose(angles=(-29, 0, 14)), 29: Pose((0, -0.44, 0.02), (-67, 0, -9)),
                 38: Pose((0, -0.47, 0.04), (-70, 0, -9))},
        "furnace": {29: Pose(scale=1.1), 38: Pose(scale=1.15)},
    })
    phase_clips(rig, 52, {
        "root": Pose((0, 0, -0.045)), "torso": Pose(angles=(-5, 0, 0)),
        "rib_L": Pose(angles=(0, 0, -37)), "rib_R": Pose(angles=(0, 0, 37)),
        "furnace": Pose((0, -0.09, 0), scale=1.15), "helm": Pose(angles=(-7, 0, 0)),
    }, {"root": Pose((0, 0.07, -0.14), (11, 0, -5)), "furnace": Pose(scale=0.73)})
    ready = {"root": Pose((0, 0, -0.25), (9, 0, 0)), "torso": Pose(angles=(13, 0, 0)),
             "helm": Pose(angles=(15, -7, 0)), "furnace": Pose((0, -0.10, 0), scale=1.2),
             "rib_L": Pose(angles=(0, 0, -53)), "rib_R": Pose(angles=(0, 0, 53)),
             "knee_L": Pose(angles=(31, 0, 0)), "knee_R": Pose(angles=(31, 0, 0)),
             "hip_L": Pose(angles=(-25, 0, 0)), "hip_R": Pose(angles=(-25, 0, 0))}
    impact_pose = dict(ready, root=Pose((0, 0.16, -0.36), (-27, 8, -7)),
                       torso=Pose(angles=(-25, 0, 0)), helm=Pose(angles=(-31, 18, 12)),
                       furnace=Pose((0, -0.26, 0.07), (-22, 0, 0), 1.26),
                       saw_R=Pose(angles=(0, 90, 0)), hook=Pose(angles=(-27, 0, 12)))
    wreck = dict(impact_pose, root=Pose((0.23, 0.42, -0.72), (-82, 18, -15), 0.92),
                 torso=Pose(angles=(10, 0, 0)), furnace=Pose((0.19, -0.37, 0.14), scale=0.27),
                 helm=Pose(angles=(-42, 22, 18)), saw_R=Pose(angles=(0, 165, 0)),
                 hook=Pose(angles=(29, 10, 16)))
    finish_clips(rig, ready, impact_pose, wreck)

