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


def overlord():
    joints = {
        "root": ((0, 0, 1.73), (0, 0, 2.15), None),
        "torso": ((0, 0, 2.08), (0, 0, 3.73), "root"),
        "halo": ((0, 0.19, 3.69), (0, 0.19, 4.09), "torso"),
        "reactor": ((0, -0.52, 2.88), (0, -0.67, 2.88), "torso"),
        "shutter_L": ((0.68, -0.37, 2.86), (0.68, -0.37, 3.21), "torso"),
        "shutter_R": ((-0.68, -0.37, 2.86), (-0.68, -0.37, 3.21), "torso"),
    }
    arms = []
    for side, sign in SIDES:
        for tier in ("upper", "lower"):
            upper = tier == "upper"
            suffix = f"{tier}_{side}"
            shoulder = (sign * (0.92 if upper else 0.70), 0.03, 3.53 if upper else 2.62)
            elbow = (sign * (1.52 if upper else 1.25), -0.10, 3.15 if upper else 2.17)
            wrist = (sign * (1.74 if upper else 1.01), -0.50, 2.77 if upper else 1.67)
            head = (wrist[0], -0.88, wrist[2] - 0.16)
            joints.update({
                f"shoulder_{suffix}": (shoulder, elbow, "torso"),
                f"elbow_{suffix}": (elbow, wrist, f"shoulder_{suffix}"),
                f"piston_{suffix}": (wrist, head, f"elbow_{suffix}"),
            })
            arms.append((suffix, sign, upper))
        hip, knee = (sign * 0.44, 0.04, 1.72), (sign * 0.64, -0.16, 1.09)
        ankle = (sign * 0.69, 0.13, 0.53)
        joints.update({
            f"hip_{side}": (hip, knee, "root"), f"knee_{side}": (knee, ankle, f"hip_{side}"),
            f"heel_{side}": (ankle, (ankle[0], -0.24, 0.24), f"knee_{side}"),
        })
    rig = armature("boss_overlord_rig", joints)
    hip = Parts()
    hip.shell((0, 0.04, 1.71), ((-0.53, 0.14), (-0.20, 0.51), (0.21, 0.63),
                               (0.42, 0.47)), "obsidian", sides=6)
    hip.shell((0, 0.04, 1.71), ((-0.25, 0.45), (-0.15, 0.55)), "gold", sides=6)
    hip.beam((0, 0.075, 1.25), (0, 0.075, 0.99), 0.22, "iron", tip=0.165, sides=6)
    ring(hip, (0, 0.075, 1.008), 0.153, 0.021, "red", sides=8)
    mount(rig, "root", hip)
    chest = Parts()
    chest.shell((0, 0.025, 2.76), ((-0.82, 0.40), (-0.47, 0.61), (0.43, 0.93),
                                  (0.87, 0.86), (1.06, 0.44)), "obsidian", sides=8)
    chest.beam((0, -0.24, 2.88), (0, -0.66, 2.88), 0.66, "iron", tip=0.64, sides=12)
    ring(chest, (0, -0.674, 2.88), 0.548, 0.042, "gold", axis="Y", sides=12)
    chest.box((0, -0.31, 3.669), (0.55, 0.52, 0.30), "steel", chamfer=0.072)
    chest.box((0, -0.581, 3.669), (0.36, 0.039, 0.059), "red", chamfer=0.009)
    for _, sign in SIDES:
        x = sign * 0.72
        chest.box((x, 0.41, 3.04), (0.34, 0.38, 1.08), "steel", chamfer=0.062,
                  rotation=(0, sign * -0.31, 0))
        chest.beam((sign * 0.41, -0.38, 2.21), (sign * 0.90, -0.34, 3.29),
                   0.102, "gold", tip=0.089, sides=6)
    mount(rig, "torso", chest)
    reactor = Parts()
    reactor.beam((0, -0.55, 2.88), (0, -0.718, 2.88), 0.455, "crimson", tip=0.427, sides=12)
    ring(reactor, (0, -0.741, 2.88), 0.389, 0.029, "red", axis="Y", sides=12)
    for i in range(6):
        a = i * tau / 6
        reactor.beam((0.19 * cos(a), -0.768, 2.88 + 0.19 * sin(a)),
                     (0.40 * cos(a + 0.32), -0.779, 2.88 + 0.40 * sin(a + 0.32)),
                     0.058, "amber" if i % 2 else "gold", tip=0.042, sides=6)
    octahedron(reactor, (0, -0.772, 2.88), 0.26, -0.224, 0.225, "amber")
    mount(rig, "reactor", reactor)
    for side, sign in SIDES:
        shutter = Parts()
        outline = [(0.40, 2.24), (0.64, 2.39), (0.77, 2.88), (0.61, 3.35),
                   (0.35, 3.49), (0.41, 3.23), (0.51, 2.91), (0.47, 2.57)]
        pts = [(sign * x, z) for x, z in outline]
        shutter.blade(pts if sign > 0 else pts[::-1], -0.49, -0.742, "steel")
        shutter.beam((sign * 0.62, -0.765, 2.56), (sign * 0.64, -0.765, 3.21),
                     0.031, "amber", sides=6)
        mount(rig, f"shutter_{side}", shutter)
    halo = Parts()
    ring(halo, (0, 0.19, 3.69), 0.726, 0.081, "iron", axis="Y", sides=12)
    ring(halo, (0, 0.092, 3.69), 0.681, 0.021, "red", axis="Y", sides=12)
    for i in range(8):
        a = i * tau / 8
        x, z = 0.734 * cos(a), 3.69 + 0.734 * sin(a)
        halo.box((x, 0.173, z), (0.31, 0.325, 0.255), "gold", chamfer=0.028,
                 rotation=(0, -a, 0))
    halo.box((0, 0.181, 4.47), (0.30, 0.29, 0.26), "steel", chamfer=0.051)
    halo.box((0, 0.018, 4.496), (0.154, 0.044, 0.116), "amber", chamfer=0.009)
    mount(rig, "halo", halo)

    for suffix, sign, upper in arms:
        for joint, radius, style in (("shoulder", 0.24 if upper else 0.19, "steel"),
                                     ("elbow", 0.218 if upper else 0.145, "obsidian")):
            bone = f"{joint}_{suffix}"
            a, b, _ = joints[bone]
            limb = Parts()
            leg(limb, a, b, radius, style, stripe="gold")
            for d in (-1, 1):
                limb.beam((a[0], a[1] + d * radius * 0.65, a[2] - 0.04),
                          (b[0], b[1] + d * radius * 0.65, b[2] + 0.044),
                          radius * 0.22, "plate", sides=6)
            mount(rig, bone, limb)
        piston = Parts()
        bone = f"piston_{suffix}"
        a, b, _ = joints[bone]
        x, y, z = b
        r = 0.244 if upper else 0.181
        piston.beam(a, b, r * 0.71, "plate", sides=8)
        piston.box((x, y, z), (r * 2.0, r * 1.6, r * 1.65), "obsidian", chamfer=0.045)
        piston.box((x, y - r * 0.79, z), (r * 1.7, 0.060, r * 1.35), "gold", chamfer=0.026)
        ring(piston, (x, y - r * 0.96, z), r * 0.50, 0.026, "amber" if upper else "red",
             axis="Y", sides=8)
        for d in (-1, 1):
            piston.box((x + d * r * 0.65, y - 0.011, z + r * 0.42), (0.084, 0.21, 0.07),
                       "hazard", chamfer=0.009)
        mount(rig, bone, piston)
    for side, sign in SIDES:
        for joint, radius, style in (("hip", 0.183, "obsidian"), ("knee", 0.163, "steel")):
            bone = f"{joint}_{side}"
            a, b, _ = joints[bone]
            limb = Parts()
            leg(limb, a, b, radius, style, stripe="gold")
            mount(rig, bone, limb)
        heel = Parts()
        x = sign * 0.69
        heel.box((x, -0.057, 0.37), (0.36, 0.53, 0.33), "obsidian", chamfer=0.053)
        heel.shell((x, 0.015, 0.25), ((-0.052, 0.115), (0.051, 0.179)), "steel", sides=6)
        ring(heel, (x, 0.014, 0.201), 0.105, 0.019, "red", sides=6)
        mount(rig, f"heel_{side}", heel)

    for name, duration, lean, lift in (("idle", 64, 0, 0.09), ("move", 40, 9, 0.15)):
        motion = {
            "root": {0: Pose(angles=(lean, 0, 0)), duration // 4: Pose((0, 0, lift), (lean, -3, 0)),
                     duration * 3 // 4: Pose((0, 0, lift * 0.75), (lean, 3, 0)),
                     duration: Pose(angles=(lean, 0, 0))},
            "reactor": {f: Pose(angles=(0, 90 * i, 0)) for i, f in enumerate(range(0, duration + 1, duration // 4))},
            "halo": {duration // 4: Pose(angles=(0, 0, 6)), duration * 3 // 4: Pose(angles=(0, 0, -6))},
        }
        for suffix, sign, upper in arms:
            strength = 1 if upper else -1
            motion[f"shoulder_{suffix}"] = {
                duration // 4: Pose(angles=(5 * strength + lean, 0, -6 * sign)),
                duration * 3 // 4: Pose(angles=(-5 * strength + lean, 0, 6 * sign)),
            }
        for side, sign in SIDES:
            motion[f"knee_{side}"] = {duration // 4: Pose(angles=(12 + sign * 7, 0, 0)),
                                      duration * 3 // 4: Pose(angles=(12 - sign * 7, 0, 0))}
        add_clip(rig, name, duration, motion)
    slam = {"root": {18: Pose((0, 0, 0.33), (-8, 0, 0)), 38: Pose((0, 0, 0.24), (-15, 0, 0))},
            "reactor": {24: Pose((0, -0.078, 0), (0, 145, 0), 1.19),
                        38: Pose((0, -0.12, 0), (0, 218, 0), 1.24)}}
    barrage = {"torso": {12: Pose(angles=(-9, 0, 12)), 40: Pose(angles=(8, 0, -13))},
               "halo": {24: Pose(angles=(-23, 0, 16)), 40: Pose(angles=(-28, 0, 16))},
               "reactor": {12: Pose(angles=(0, 80, 0)),
                           26: Pose((0, -0.10, 0), (0, 180, 0), 1.23),
                           40: Pose((0, -0.17, 0), (0, 300, 0), 1.33)}}
    for suffix, sign, upper in arms:
        lift = -116 if upper else -71
        slam[f"shoulder_{suffix}"] = {28: Pose(angles=(lift + 8, 0, sign * 22)),
                                       38: Pose(angles=(lift, 0, sign * 25))}
        slam[f"elbow_{suffix}"] = {30: Pose(angles=(-43, 0, 0)), 38: Pose(angles=(-55, 0, 0))}
        barrage[f"shoulder_{suffix}"] = {22: Pose(angles=(-19, -sign * 12, -sign * 31)),
                                          40: Pose(angles=(-36, -sign * 8, -sign * 27))}
        barrage[f"piston_{suffix}"] = {22: Pose((0, 0.08, 0.03)), 40: Pose((0, -0.29, -0.03))}
    add_clip(rig, "windup_slam", 38, slam)
    add_clip(rig, "windup_barrage", 40, barrage)

    phase = {"root": Pose((0, 0, 0.14)), "halo": Pose((0, 0.03, 0.155), (-15, 0, 0)),
             "reactor": Pose((0, -0.15, 0), (0, 55, 0), 1.22),
             "shutter_L": Pose(angles=(0, 0, -46)), "shutter_R": Pose(angles=(0, 0, 46))}
    for suffix, sign, upper in arms:
        phase[f"shoulder_{suffix}"] = Pose(angles=(-32 if upper else 18, 0, sign * 24))
    phase_clips(rig, 60, phase, {"root": Pose((0, 0.08, -0.12), (9, 0, 0)),
                                  "reactor": Pose((0, 0, 0), (0, -60, 0), 0.76),
                                  "halo": Pose(angles=(21, 0, 0))})
    ready = dict(phase, root=Pose((0, 0, -0.17), (13, -4, 0)),
                 torso=Pose(angles=(14, 0, 0)), reactor=Pose((0, -0.19, 0), (0, 75, 0), 1.29))
    impact_pose = dict(ready, root=Pose((0.04, 0.15, -0.27), (-29, -8, 9)),
                       torso=Pose(angles=(-21, 0, 0)), halo=Pose((0, 0.08, 0.19), (-25, 7, 15)),
                       reactor=Pose((0, -0.45, 0.14), (-12, 149, 17), 1.44))
    wreck = dict(impact_pose, root=Pose((0.17, 0.44, -0.77), (-71, -14, 10), 0.93),
                 torso=Pose(angles=(15, 0, 0)), halo=Pose((-0.29, 0.11, 0.33), (-65, 11, 36)),
                 reactor=Pose((0.2, -0.75, 0.28), (-25, 228, 28), 0.24))
    for suffix, sign, upper in arms:
        impact_pose[f"piston_{suffix}"] = Pose((0, -0.18, 0.08), (23, 0, sign * 15))
        wreck[f"piston_{suffix}"] = Pose((sign * 0.16, -0.26, -0.12), (49, 12, sign * 29))
    finish_clips(rig, ready, impact_pose, wreck)


ASSETS = {"boss_warden": warden, "boss_overlord": overlord}
