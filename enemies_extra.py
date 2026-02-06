from math import cos, radians, sin

import pin_enemies

from timing import FINISHERS
from utils.forms import leg, octahedron, ring, side_blade
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount

SIDES = (("L", 1), ("R", -1))


def reactions(rig, enemy, height, weakpoint, limbs, ready, contact, final):
    add_clip(rig, "stagger", 16, {
        "root": {3: Pose((0, 0.09, height * 0.05), (-13, 7, 4)),
                 7: Pose((0, 0.055, height * 0.02), (-7, -4, -3))},
        weakpoint: {4: Pose(angles=(15, -9, 7)), 8: Pose(angles=(-7, 3, 0))},
    })
    add_clip(rig, "stagger_glory_ready", 32, {
        bone: {0: pose, 13: Pose(pose.offset, (pose.angles[0] + 7, pose.angles[1] - 6, pose.angles[2])),
               24: pose, 32: pose}
        for bone, pose in ready.items()
    })
    tumble = {
        "root": {6: Pose((0, 0.035, 0.05), (90, 16, 0)),
                 12: Pose(angles=(180, 0, 0)),
                 18: Pose((0, -0.035, -0.047), (270, -16, 0)),
                 24: Pose(angles=(360, 0, 0))},
        weakpoint: {6: Pose(angles=(24, 17, 0)), 18: Pose(angles=(-26, -16, 0))},
    }
    wall = {"root": {0: Pose(angles=(-21, 0, 0)),
                     3: Pose((0, height * 0.15, height * 0.045), (-81, 8, -5), 0.91),
                     11: Pose((0, height * 0.18, -height * 0.06), (-88, 12, -7), 0.86)}}
    for i, bone in enumerate(limbs):
        sign = 1 if i % 2 == 0 else -1
        tumble[bone] = {6: Pose(angles=(57 * sign, -25, 21 * sign)),
                        18: Pose(angles=(-48 * sign, 27, -18 * sign))}
        wall[bone] = {3: Pose(angles=(-23, sign * 38, sign * 26)),
                      11: Pose(angles=(-35, sign * 46, sign * 28))}
    add_clip(rig, "ragdoll_tumble", 24, tumble)
    add_clip(rig, "ragdoll_wall_splat", 11, wall)

    name = f"gk_{enemy}_finisher"
    duration, impact = FINISHERS[name]
    add_clip(rig, name, duration, {
        bone: {0: ready.get(bone, Pose()), impact - 5: ready.get(bone, Pose()),
               impact: contact[bone], duration: final[bone]}
        for bone in contact
    })


def attack(rig, windup_frames, strike_frames, impact, ready, hit, follow):
    add_clip(rig, "attack_windup", windup_frames, {
        bone: {windup_frames - 4: pose, windup_frames: pose} for bone, pose in ready.items()
    })
    add_clip(rig, "attack_strike", strike_frames, {
        bone: {0: ready.get(bone, Pose()), impact: pose,
               impact + 3: follow.get(bone, pose)}
        for bone, pose in hit.items()
    })


def stalker():
    joints = {
        "root": ((0, 0.13, 0.73), (0, 0.13, 0.94), None),
        "thorax": ((0, 0.12, 0.85), (0, -0.33, 1.13), "root"),
        "head": ((0, -0.32, 1.13), (0, -0.58, 1.13), "thorax"),
    }
    for side, sign in SIDES:
        hip, knee = (0.23 * sign, 0.18, 0.77), (0.37 * sign, -0.10, 0.49)
        hock, foot = (0.39 * sign, 0.25, 0.25), (0.42 * sign, 0.05, 0.07)
        shoulder, elbow = (0.255 * sign, -0.16, 1.03), (0.43 * sign, 0.04, 0.78)
        wrist = (0.50 * sign, -0.25, 0.61)
        joints.update({
            f"hip_{side}": (hip, knee, "root"),
            f"knee_{side}": (knee, hock, f"hip_{side}"),
            f"hock_{side}": (hock, foot, f"knee_{side}"),
            f"foot_{side}": (foot, (foot[0], -0.08, 0.04), f"hock_{side}"),
            f"shoulder_{side}": (shoulder, elbow, "thorax"),
            f"elbow_{side}": (elbow, wrist, f"shoulder_{side}"),
            f"scythe_{side}": (wrist, (wrist[0], -0.54, 0.45), f"elbow_{side}"),
            f"spark_{side}": ((0.50 * sign, -0.55, 0.555), (0.50 * sign, -0.67, 0.555),
                             f"scythe_{side}"),
        })
    rig = armature("enemy_stalker_rig", joints)
    abdomen = Parts()
    abdomen.shell((0, 0.22, 0.79), ((-0.13, 0.16), (-0.05, 0.29), (0.09, 0.28),
                                     (0.21, 0.14)), "obsidian", sides=6)
    abdomen.box((0, 0.419, 0.809), (0.25, 0.06, 0.119), "crimson", chamfer=0.027)
    mount(rig, "root", abdomen)
    chest = Parts()
    chest.beam((0, 0.15, 0.88), (0, -0.34, 1.13), 0.25, "obsidian", tip=0.15, sides=6)
    for side, sign in SIDES:
        chest.beam((sign * 0.085, -0.36, 1.19), (sign * 0.23, 0.23, 1.23),
                   0.063, "steel", tip=0.043, sides=4)
        chest.beam((sign * 0.21, 0.06, 1.19), (sign * 0.25, 0.28, 1.345),
                   0.046, "plate", tip=0.006, sides=4)
    mount(rig, "thorax", chest)
    head = Parts()
    head.beam((0, -0.325, 1.141), (0, -0.59, 1.144), 0.177, "obsidian", tip=0.115, sides=6)
    head.box((0, -0.596, 1.153), (0.205, 0.024, 0.038), "red", chamfer=0.006)
    for _, sign in SIDES:
        head.beam((sign * 0.10, -0.48, 1.085), (sign * 0.086, -0.67, 1.025),
                  0.029, "plate", tip=0.006, sides=4)
    head.box((0, -0.446, 1.314), (0.13, 0.14, 0.072), "crimson", chamfer=0.019)
    mount(rig, "head", head)
    for side, sign in SIDES:
        for joint, radius, style in (("hip", 0.092, "obsidian"), ("knee", 0.069, "steel"),
                                     ("hock", 0.048, "obsidian"), ("shoulder", 0.084, "obsidian"),
                                     ("elbow", 0.070, "rust")):
            bone = f"{joint}_{side}"
            a, b, _ = joints[bone]
            part = Parts()
            leg(part, a, b, radius, style)
            mount(rig, bone, part)
        foot = Parts()
        foot.box((sign * 0.42, 0.012, 0.037), (0.132, 0.194, 0.074), "obsidian", chamfer=0.016)
        for dx in (-0.032, 0.032):
            x = sign * 0.42 + dx
            foot.beam((x, -0.053, 0.043), (x, -0.147, 0.012), 0.023, "plate", tip=0.006, sides=4)
        mount(rig, f"foot_{side}", foot)
        scythe = Parts()
        x = sign * 0.50
        scythe.box((x, -0.24, 0.62), (0.119, 0.136, 0.126), "obsidian", chamfer=0.023)
        side_blade(scythe, x, [(-0.21, 0.68), (-0.51, 0.65), (-0.79, 0.49),
                               (-0.82, 0.26), (-0.66, 0.42), (-0.46, 0.49),
                               (-0.27, 0.52)], 0.059, "steel")
        side_blade(scythe, x, [(-0.34, 0.53), (-0.48, 0.49), (-0.66, 0.42),
                               (-0.82, 0.26), (-0.72, 0.44), (-0.5, 0.53)], 0.074, "plate")
        scythe.box((x, -0.269, 0.682), (0.082, 0.069, 0.024), "red", chamfer=0.008)
        mount(rig, f"scythe_{side}", scythe)
        pin_enemies.mount_flash(rig, f"spark_{side}", "amber")

    add_clip(rig, "idle", 36, {
        "thorax": {9: Pose(angles=(2, 4, -3)), 22: Pose((0, 0, -0.025), (5, -2, 3))},
        "head": {10: Pose(angles=(-4, 0, -8)), 24: Pose(angles=(-5, 0, 7))},
        "scythe_L": {18: Pose(angles=(11, 0, -5))}, "scythe_R": {23: Pose(angles=(9, 0, 5))},
    })
    motion = {"root": {4: Pose((0, 0, 0.062), (6, -5, 0)),
                       12: Pose((0, 0, 0.062), (6, 5, 0))}}
    for i, (side, _) in enumerate(SIDES):
        for joint, angles in (
            ("hip", (-22, 7, 22, -5)), ("knee", (11, -12, 12, 37)),
            ("hock", (13, 2, -12, -20)), ("foot", (-6, 3, -7, -11)),
            ("shoulder", (19, 4, -21, -6)), ("elbow", (-29, -8, 18, 7)),
        ):
            motion[f"{joint}_{side}"] = {
                f: Pose(angles=(angles[(j + i * 2) % 4], 0, 0))
                for j, f in enumerate(range(0, 17, 4))
            }
    add_clip(rig, "move", 16, motion)
    ready = {"root": Pose((0, 0.10, -0.09), (-11, 0, 0)),
             "thorax": Pose(angles=(-19, 0, -8)),
             "shoulder_L": Pose(angles=(-51, 14, 25)), "shoulder_R": Pose(angles=(-49, -14, -26)),
             "scythe_L": Pose(angles=(-30, 0, 25)), "scythe_R": Pose(angles=(-30, 0, -25))}
    hit = {"root": Pose((0, -0.29, 0.09), (16, 0, 0)),
           "thorax": Pose(angles=(18, 0, 11)),
           "shoulder_L": Pose(angles=(58, 0, -47)), "shoulder_R": Pose(angles=(62, 0, 45)),
           "scythe_L": Pose(angles=(22, 0, -28)), "scythe_R": Pose(angles=(18, 0, 29))}
    attack(rig, 14, 16, 4, ready, hit, {"root": Pose((0, -0.19, 0.018), (20, 0, 0))})

    reactions(rig, "stalker", 1.35, "head", ("shoulder_L", "shoulder_R", "hip_L", "hip_R"),
              {"root": Pose((0, 0, -0.12)), "head": Pose(angles=(12, 13, -10)),
               "thorax": Pose(angles=(19, 0, 0)), "hip_L": Pose(angles=(-18, 0, 0)),
               "hip_R": Pose(angles=(-18, 0, 0)), "knee_L": Pose(angles=(25, 0, 0)),
               "knee_R": Pose(angles=(25, 0, 0))},
              {"root": Pose((0.09, 0.12, -0.15), (-34, 13, -17)),
               "thorax": Pose(angles=(-26, -10, 10)), "head": Pose((0.03, 0.02, 0.12), (-55, 45, 0)),
               "scythe_L": Pose(angles=(41, 0, 34)), "scythe_R": Pose(angles=(36, 0, -38))},
              {"root": Pose((0.17, 0.31, -0.47), (-72, 27, -20), 0.90),
               "thorax": Pose(angles=(14, 0, 0)), "head": Pose((0.11, -0.08, 0.19), (-92, 69, 5), 0.48),
               "scythe_L": Pose(angles=(48, 0, 43)), "scythe_R": Pose(angles=(46, 0, -46))})

    pin_enemies.stalker(rig)


def shieldbearer():
    joints = {
        "root": ((0, 0, 0.86), (0, 0, 1.06), None),
        "torso": ((0, 0, 1.07), (0, 0, 1.53), "root"),
        "head": ((0, -0.06, 1.53), (0, -0.06, 1.8), "torso"),
        "shield": ((0.38, -0.43, 1.13), (0.38, -0.55, 1.13), "elbow_L"),
        "baton": ((-0.47, -0.22, 0.95), (-0.51, -0.58, 1.19), "elbow_R"),
    }
    for side, sign in SIDES:
        hip, knee = (0.21 * sign, 0.01, 0.86), (0.24 * sign, -0.105, 0.47)
        ankle = (0.25 * sign, 0.035, 0.13)
        shoulder = (0.36 * sign, -0.005, 1.43)
        elbow = (0.46 * sign, -0.15 if sign < 0 else -0.25, 1.11)
        hand = (0.47 * sign, -0.22 if sign < 0 else -0.43, 0.95 if sign < 0 else 1.13)
        joints.update({
            f"hip_{side}": (hip, knee, "root"), f"knee_{side}": (knee, ankle, f"hip_{side}"),
            f"boot_{side}": (ankle, (ankle[0], -0.18, 0.08), f"knee_{side}"),
            f"shoulder_{side}": (shoulder, elbow, "torso"),
            f"elbow_{side}": (elbow, hand, f"shoulder_{side}"),
        })
    # Tool joints follow the arm joints in edit-bone creation order.
    for tool in ("shield", "baton"):
        joints[tool] = joints.pop(tool)
    joints["viewport"] = ((0.36, -0.638, 1.126), (0.36, -0.723, 1.126), "shield")
    rig = armature("enemy_shieldbearer_rig", joints)
    hips = Parts()
    hips.box((0, 0.018, 0.90), (0.60, 0.36, 0.21), "iron", chamfer=0.037)
    hips.box((0, -0.173, 0.88), (0.35, 0.075, 0.16), "hazard", chamfer=0.011)
    mount(rig, "root", hips)
    torso = Parts()
    torso.box((0, 0, 1.27), (0.75, 0.45, 0.51), "steel", chamfer=0.057)
    torso.box((0, -0.251, 1.34), (0.62, 0.104, 0.21), "plate", chamfer=0.031)
    torso.box((0, -0.311, 1.32), (0.204, 0.028, 0.076), "cyan", chamfer=0.013)
    for _, sign in SIDES:
        torso.box((sign * 0.255, 0.227, 1.23), (0.153, 0.141, 0.37), "obsidian", chamfer=0.025)
        torso.box((sign * 0.26, 0.304, 1.28), (0.072, 0.021, 0.16), "cyan", chamfer=0.006)
    mount(rig, "torso", torso)
    head = Parts()
    head.box((0, -0.065, 1.692), (0.36, 0.33, 0.316), "steel", chamfer=0.047)
    head.box((0, -0.241, 1.704), (0.302, 0.065, 0.146), "iron", chamfer=0.018)
    head.box((0, -0.278, 1.718), (0.247, 0.017, 0.039), "cyan", chamfer=0.005)
    head.box((0, -0.264, 1.627), (0.197, 0.038, 0.042), "hazard", chamfer=0.007)
    mount(rig, "head", head)
    for side, sign in SIDES:
        for joint, radius, style in (("hip", 0.127, "steel"), ("knee", 0.14, "steel"),
                                     ("shoulder", 0.15, "plate"), ("elbow", 0.106, "steel")):
            bone = f"{joint}_{side}"
            a, b, _ = joints[bone]
            part = Parts()
            leg(part, a, b, radius, style, stripe="hazard")
            mount(rig, bone, part)
        boot = Parts()
        boot.box((0.25 * sign, -0.066, 0.081), (0.288, 0.403, 0.162), "iron", chamfer=0.032)
        boot.box((0.25 * sign, -0.169, 0.137), (0.218, 0.178, 0.109), "plate", chamfer=0.016)
        mount(rig, f"boot_{side}", boot)
    shield = Parts()
    outline = [(0.02, 0.52), (0.74, 0.52), (0.85, 0.71), (0.85, 1.52), (0.70, 1.68),
               (-0.035, 1.68), (-0.12, 1.54), (-0.12, 0.73)]
    bottom, top = 0.978, 1.245
    left, right = 0.18, 0.54
    for face in (
        [*outline[:3], (0.85, bottom), (-0.12, bottom), outline[-1]],
        [(-0.12, top), (0.85, top), *outline[3:7]],
        [(-0.12, bottom), (left, bottom), (left, top), (-0.12, top)],
        [(right, bottom), (0.85, bottom), (0.85, top), (right, top)],
    ):
        shield.blade(face, -0.47, -0.61, "steel")
    for (x, z), (nx, nz) in zip(outline, outline[1:] + outline[:1]):
        shield.beam((x, -0.624, z), (nx, -0.624, nz), 0.036, "iron", sides=6)
        shield.beam((x, -0.653, z), (nx, -0.653, nz), 0.014, "cyan", sides=6)
    for x in (0.119, 0.601):
        shield.box((x, -0.637, 1.13), (0.122, 0.061, 0.49), "obsidian", chamfer=0.027)
    for z in (0.939, 1.302):
        shield.box((0.36, -0.638, z), (0.44, 0.063, 0.075), "obsidian", chamfer=0.018)
    shield.box((0.36, -0.675, 1.32), (0.63, 0.022, 0.108), "hazard", chamfer=0.012)
    mount(rig, "shield", shield)
    viewport = Parts()
    viewport.box((0.36, -0.574, 1.112), (0.354, 0.146, 0.262), "obsidian", chamfer=0.008)
    for x in (0.23, 0.36, 0.49):
        viewport.box((x, -0.655, 1.114), (0.059, 0.035, 0.212), "plate", chamfer=0.008)
    viewport.box((0.36, -0.667, 1.20), (0.26, 0.020, 0.04), "cyan", chamfer=0.004)
    mount(rig, "viewport", viewport)
    baton = Parts()
    baton.beam((-0.47, -0.183, 0.93), (-0.53, -0.662, 1.27), 0.065, "obsidian", tip=0.054)
    baton.beam((-0.512, -0.507, 1.15), (-0.546, -0.744, 1.318), 0.071, "cyan", tip=0.048, sides=6)
    for dx in (-0.053, 0.053):
        baton.beam((-0.51 + dx, -0.476, 1.16), (-0.55 + dx, -0.757, 1.32), 0.026, "plate", sides=4)
    mount(rig, "baton", baton)
    add_clip(rig, "idle", 56, {
        "torso": {14: Pose(angles=(-3, 0, 2)), 32: Pose(angles=(-4, -2, 0))},
        "shield": {27: Pose(angles=(-3, 0, -3))}, "head": {24: Pose(angles=(3, 0, -8))},
    })
    move = {"root": {8: Pose((0, 0, 0.046), (0, 2, 0)),
                      24: Pose((0, 0, 0.046), (0, -2, 0))},
            "shield": {8: Pose(angles=(2, 0, 2)), 24: Pose(angles=(3, 0, -2))},
            "torso": {8: Pose(angles=(3, 1, -4)), 24: Pose(angles=(3, -1, 4))}}
    for i, (side, _) in enumerate(SIDES):
        for bone, angles in (("hip", (-16, -4, 17, 1)), ("knee", (6, 9, 8, 31)),
                             ("boot", (8, -4, -17, -23))):
            move[f"{bone}_{side}"] = {
                f: Pose(angles=(angles[(j + i * 2) % 4], 0, 0))
                for j, f in enumerate(range(0, 33, 8))
            }
    add_clip(rig, "move", 32, move)
    attack(rig, 23, 19, 5,
           {"root": Pose((0, 0.09, -0.05), (0, 0, -12)),
            "shield": Pose(angles=(0, 0, -36)), "shoulder_R": Pose(angles=(-42, -11, -31)),
            "elbow_R": Pose(angles=(-61, 0, 7)), "baton": Pose(angles=(-17, 0, 0))},
           {"root": Pose((0, -0.21, -0.04), (10, 0, 13)),
            "shield": Pose(angles=(0, 0, 17)), "shoulder_R": Pose(angles=(19, 0, 32)),
            "elbow_R": Pose(angles=(-8, 0, 14)), "baton": Pose(angles=(24, 0, 0))},
           {"root": Pose((0, -0.13, -0.04), (9, 0, 6))})
    reactions(rig, "shieldbearer", 1.85, "head", ("shield", "baton", "hip_L", "hip_R"),
              {"root": Pose((0, 0, -0.08), (8, 0, 0)), "shield": Pose(angles=(4, 2, 64)),
               "head": Pose(angles=(12, -7, 4)), "elbow_L": Pose(angles=(-16, 0, 18)),
               "hip_L": Pose(angles=(-13, 0, 0)), "hip_R": Pose(angles=(-13, 0, 0))},
              {"root": Pose((0.04, 0.17, -0.13), (-31, -10, 6)),
               "shield": Pose((0.12, 0.04, 0.06), (16, -28, 95)),
               "head": Pose((0, 0.005, 0.09), (-50, 18, 8)), "elbow_L": Pose(angles=(4, 0, 12)),
               "baton": Pose(angles=(-29, 22, -15))},
              {"root": Pose((0.19, 0.32, -0.52), (-74, -16, 16), 0.92),
               "shield": Pose((0.35, 0.12, 0.07), (28, -13, 109)),
               "head": Pose((0, 0.035, 0.15), (-71, 32, 19), 0.59),
               "elbow_L": Pose(angles=(29, 0, 21)), "baton": Pose(angles=(-33, 25, -25))})

    pin_enemies.shieldbearer(rig)


def mortar():
    joints = {
        "root": ((0, 0, 0.68), (0, 0, 0.9), None),
        "turret": ((0, 0.04, 1.11), (0, 0.04, 1.39), "root"),
        "barrel": ((0, 0.07, 1.32), (0, -0.75, 1.49), "turret"),
        "muzzle_flash": ((0, -0.766, 1.486), (0, -0.86, 1.501), "barrel"),
    }
    for i, angle in enumerate((35, 155, 275), 1):
        dx, dy = sin(radians(angle)), -cos(radians(angle))
        hip, knee, foot = (0.37 * dx, 0.37 * dy, 0.67), (0.68 * dx, 0.68 * dy, 0.43), (0.88 * dx, 0.88 * dy, 0.10)
        joints[f"leg_{i}"] = (hip, knee, "root")
        joints[f"knee_{i}"] = (knee, foot, f"leg_{i}")
        joints[f"foot_{i}"] = (foot, (foot[0] + dx * 0.10, foot[1] + dy * 0.10, 0.05), f"knee_{i}")
    rig = armature("enemy_mortar_rig", joints)
    base = Parts()
    base.shell((0, 0, 0.70), ((-0.24, 0.41), (-0.10, 0.57), (0.13, 0.57),
                              (0.32, 0.38)), "steel", sides=6)
    base.shell((0, 0, 0.70), ((-0.11, 0.575), (-0.02, 0.575)), "hazard", sides=6)
    base.box((0, -0.507, 0.76), (0.38, 0.105, 0.20), "obsidian", chamfer=0.023)
    for x in (-0.12, 0, 0.12):
        base.box((x, -0.564, 0.784), (0.063, 0.013, 0.071), "amber", chamfer=0.009)
    mount(rig, "root", base)
    turret = Parts()
    turret.shell((0, 0.04, 1.11), ((-0.14, 0.34), (-0.06, 0.39), (0.18, 0.39)), "iron", sides=8)
    turret.box((0, 0.276, 1.432), (0.60, 0.44, 0.436), "rust", chamfer=0.048)
    turret.box((0, 0.20, 1.598), (0.49, 0.37, 0.077), "steel", chamfer=0.024)
    for _, sign in SIDES:
        turret.box((sign * 0.294, 0.231, 1.373), (0.069, 0.32, 0.128), "hazard", chamfer=0.011)
    mount(rig, "turret", turret)
    barrel = Parts()
    barrel.beam((0, 0.18, 1.33), (0, -0.73, 1.48), 0.124, "steel", tip=0.108, sides=8)
    for y, z in ((-0.18, 1.385), (-0.36, 1.417), (-0.54, 1.449)):
        ring(barrel, (0, y, z), 0.119, 0.012, "amber", axis="Y", sides=8)
    barrel.beam((0, -0.63, 1.465), (0, -0.81, 1.488), 0.157, "iron", tip=0.146)
    ring(barrel, (0, -0.816, 1.489), 0.117, 0.013, "amber", axis="Y", sides=8)
    barrel.beam((0, -0.795, 1.488), (0, -0.814, 1.488), 0.095, "amber", sides=8)
    for _, sign in SIDES:
        barrel.beam((sign * 0.148, 0.005, 1.33), (sign * 0.148, -0.61, 1.45), 0.031, "gold", sides=6)
    mount(rig, "barrel", barrel)
    pin_enemies.mount_flash(rig, "muzzle_flash", "amber")
    for i in range(1, 4):
        for joint, radius, style in (("leg", 0.132, "steel"), ("knee", 0.105, "iron")):
            bone = f"{joint}_{i}"
            a, b, _ = joints[bone]
            piece = Parts()
            leg(piece, a, b, radius, style, stripe="hazard")
            mount(rig, bone, piece)
        foot = Parts()
        x, y, _ = joints[f"foot_{i}"][0]
        foot.shell((x, y, 0), ((0, 0.191), (0.047, 0.191), (0.144, 0.114)), "iron", sides=6)
        foot.shell((x, y, 0), ((0.123, 0.12), (0.159, 0.12)), "plate", sides=6)
        mount(rig, f"foot_{i}", foot)
    add_clip(rig, "idle", 60, {
        "turret": {15: Pose(angles=(0, 0, 12)), 42: Pose(angles=(0, 0, -12))},
        "barrel": {29: Pose(angles=(-5, 0, 0))},
    })
    gait = {"root": {5: Pose((0, 0, 0.036), (2, 0, 0)), 15: Pose((0, 0, 0.042), (-1, 2, 0)),
                      25: Pose((0, 0, 0.037), (-1, -2, 0))},
            "turret": {15: Pose(angles=(0, 0, 4)), 25: Pose(angles=(0, 0, -5))}}
    for i in range(1, 4):
        for bone, angles in (("leg", (-13, 2, 12, 7, -2, -13)), ("knee", (23, 3, 1, 4, 7, 19)),
                             ("foot", (-9, -5, -3, -3, 1, -8))):
            gait[f"{bone}_{i}"] = {
                f: Pose(angles=(angles[(j + (i - 1) * 2) % 6], 0, 0))
                for j, f in enumerate(range(0, 31, 5))
            }
    add_clip(rig, "move", 30, gait)
    attack(rig, 29, 20, 4,
           {"root": Pose((0, 0, -0.063)), "turret": Pose(angles=(-8, 0, 0)),
            "barrel": Pose(angles=(-20, 0, 0))},
           {"root": Pose((0, 0.088, -0.028), (-4, 0, 0)),
            "turret": Pose(angles=(-13, 0, 0)), "barrel": Pose((0, 0.245, -0.06), (-25, 0, 0))},
           {"barrel": Pose((0, 0.085, -0.021), (-18, 0, 0)), "root": Pose((0, 0.041, 0))})
    reactions(rig, "mortar", 1.65, "barrel", ("leg_1", "leg_2", "leg_3"),
              {"root": Pose((0, 0, -0.11), (3, 8, 0)), "turret": Pose(angles=(12, 0, 15)),
               "barrel": Pose((0, 0.035, 0), (18, 0, -6))},
              {"root": Pose((0, 0.16, -0.13), (-27, -10, 6)),
               "turret": Pose(angles=(-21, -10, -16)),
               "barrel": Pose((0, 0.24, 0.09), (-45, 0, -18)),
               "leg_1": Pose(angles=(32, 0, 7)), "leg_2": Pose(angles=(29, 0, -7)),
               "leg_3": Pose(angles=(40, 0, 1))},
              {"root": Pose((0.11, 0.35, -0.35), (-65, -16, 17), 0.88),
               "turret": Pose(angles=(-30, -21, -37)),
               "barrel": Pose((0.09, 0.35, 0.14), (-92, 11, -34), 0.76),
               "leg_1": Pose(angles=(40, 0, 9)), "leg_2": Pose(angles=(36, 0, -17)),
               "leg_3": Pose(angles=(52, 0, 8))})

    pin_enemies.mortar(rig)


def siphon():
    center = (0, 0, 0.93)
    joints = {"root": (center, (0, 0, 1.16), None),
              "core": ((0, -0.24, 0.93), (0, -0.46, 0.93), "root"),
              "orbit": (center, (0, 0, 1.12), "root")}
    axes = []
    for i, angle in enumerate((0, 120, 240), 1):
        dx, dy = sin(radians(angle)), -cos(radians(angle))
        axes.append((dx, dy))
        joints[f"fin_{i}"] = ((dx * 0.55, dy * 0.55, 0.93),
                              (dx * 0.78, dy * 0.78, 1.08), "orbit")
        joints[f"tether_{i}"] = ((dx * 0.79, dy * 0.79, 1.01),
                                 (dx * 0.98, dy * 0.98, 1.01), f"fin_{i}")
    rig = armature("enemy_siphon_rig", joints)
    body = Parts()
    body.shell(center, ((-0.64, 0.025), (-0.42, 0.19), (-0.19, 0.34), (0.18, 0.32),
                        (0.37, 0.20), (0.49, 0.08)), "obsidian", sides=6)
    body.shell(center, ((-0.42, 0.192), (-0.33, 0.251)), "violet", sides=6)
    body.shell(center, ((0.343, 0.215), (0.40, 0.175)), "steel", sides=6)
    body.beam((0, -0.18, 0.93), (0, -0.352, 0.93), 0.22, "iron", tip=0.206, sides=6)
    ring(body, (0, -0.357, 0.93), 0.183, 0.017, "gold", axis="Y", sides=6)
    body.box((0, 0, 1.475), (0.14, 0.13, 0.05), "obsidian", chamfer=0.022)
    mount(rig, "root", body)
    eye = Parts()
    octahedron(eye, (0, -0.392, 0.93), 0.17, -0.169, 0.169, "violet")
    eye.beam((0, -0.397, 0.93), (0, -0.53, 0.93), 0.067, "cyan", tip=0.022, sides=4)
    mount(rig, "core", eye)
    for i, (dx, dy) in enumerate(axes, 1):
        fin = Parts()
        a, b, _ = joints[f"fin_{i}"]
        fin.beam(a, b, 0.115, "obsidian", tip=0.103, sides=4)
        fin.beam((dx * 0.66, dy * 0.66, 0.93), (dx * 0.48, dy * 0.48, 1.41),
                 0.103, "obsidian", tip=0.011, sides=4)
        fin.beam((dx * 0.63, dy * 0.63, 0.95), (dx * 0.56, dy * 0.56, 0.55),
                 0.094, "steel", tip=0.012, sides=4)
        fin.beam((dx * 0.715, dy * 0.715, 0.94), (dx * 0.525, dy * 0.525, 1.34),
                 0.025, "violet", tip=0.012, sides=6)
        mount(rig, f"fin_{i}", fin)
        nozzle = Parts()
        p, q, _ = joints[f"tether_{i}"]
        nozzle.beam(p, q, 0.073, "obsidian", tip=0.047, sides=6)
        nozzle.beam(q, (dx * 1.06, dy * 1.06, 1.01), 0.043, "violet", tip=0.008, sides=6)
        mount(rig, f"tether_{i}", nozzle)

    for name, duration, tilt, lift in (("idle", 96, 2, 0.072), ("move", 56, 12, 0.10)):
        motion = {"orbit": {f: Pose(angles=(0, 0, i * 90))
                             for i, f in enumerate(range(0, duration + 1, duration // 4))},
                  "root": {0: Pose(angles=(tilt, 0, 0)),
                           duration // 4: Pose((0, 0, lift), (tilt, 4, 0)),
                           duration * 3 // 4: Pose((0, 0, lift / 2), (tilt, -4, 0)),
                           duration: Pose(angles=(tilt, 0, 0))},
                  "core": {duration // 2: Pose((0, -0.015, 0), scale=1.12)}}
        for i in range(1, 4):
            motion[f"fin_{i}"] = {duration // 4: Pose(angles=(4 * i, 0, -4)),
                                   duration * 3 // 4: Pose(angles=(-4 * i, 0, 4))}
        add_clip(rig, name, duration, motion)
    ready = {"root": Pose((0, 0, 0.12), (-8, 0, 0)),
             "orbit": Pose(angles=(0, 0, 60)), "core": Pose((0, -0.065, 0), scale=1.25)}
    hit = {"root": Pose((0, 0, 0.04), (6, 0, 0)),
           "orbit": Pose(angles=(0, 0, 75)), "core": Pose((0, -0.097, 0), scale=1.42)}
    for i, (dx, dy) in enumerate(axes, 1):
        ready[f"fin_{i}"] = Pose((dx * 0.11, dy * 0.11, 0), (0, 0, 13))
        hit[f"fin_{i}"] = Pose((dx * 0.29, dy * 0.29, 0.02), (0, 0, -9))
        ready[f"tether_{i}"] = Pose(scale=0.7)
        hit[f"tether_{i}"] = Pose((dx * 0.12, dy * 0.12, 0), scale=1.52)
    attack(rig, 24, 23, 5, ready, hit, {"core": Pose((0, -0.07, 0), scale=1.29)})

    contact = {"root": Pose((0, 0.14, -0.08), (-25, 18, 15)),
               "orbit": Pose(angles=(0, 0, -38)),
               "core": Pose((0, -0.21, 0.065), (-23, 0, 0), 1.35)}
    final = {"root": Pose((0.12, 0.28, -0.53), (-39, 29, 22), 0.83),
             "orbit": Pose(angles=(0, 0, -101)), "core": Pose((0, -0.34, 0.13), scale=0.42)}
    for i, (dx, dy) in enumerate(axes, 1):
        contact[f"fin_{i}"] = Pose((dx * 0.19, dy * 0.19, -0.02), (28, 0, 17))
        final[f"fin_{i}"] = Pose((dx * 0.31, dy * 0.31, -0.10), (49, 0, 24), 0.78)
    reactions(rig, "siphon", 1.50, "core", ("fin_1", "fin_2", "fin_3"),
              {"root": Pose((0, 0, -0.19), (10, -8, 4)),
               "core": Pose((0, -0.09, 0), scale=1.26), "orbit": Pose(angles=(0, 0, -12))},
              contact, final)

    pin_enemies.siphon(rig)


ASSETS = {
    "enemy_stalker": stalker, "enemy_shieldbearer": shieldbearer,
    "enemy_mortar": mortar, "enemy_siphon": siphon,
}
