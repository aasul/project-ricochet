from math import cos, sin, tau

from bosses import SIDES, finish_clips, phase_clips
from timing import STEAM_CLIPS
from utils.forms import leg, octahedron, ring
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def cryo_archon():
    name = "boss_cryo_archon"
    lances = {f"lance_{i + 1}": (cos(a), sin(a))
              for i, a in enumerate((0.09 * tau, 0.41 * tau, 0.59 * tau, 0.91 * tau))}
    joints = {
        "root": ((0, 0, 0), (0, 0, 0.38), None),
        "thorax": ((0, 0.04, 1.70), (0, 0.04, 2.93), "root"),
        "crown": ((0, 0.07, 3.38), (0, 0.07, 3.70), "thorax"),
        "core_prism": ((0, -0.47, 2.51), (0, -0.69, 2.51), "thorax"),
        "orbit": ((0, 0.06, 2.30), (0, 0.06, 2.60), "root"),
    }
    for side, sign in SIDES:
        shoulder = (sign * 0.64, 0.03, 2.90)
        wrist = (sign * 1.12, -0.33, 2.28)
        joints[f"shoulder_{side}"] = (shoulder, wrist, "thorax")
        joints[f"emitter_{side}"] = (wrist, (wrist[0], -0.80, 2.19), f"shoulder_{side}")
    for bone, (x, y) in lances.items():
        joints[bone] = ((x * 1.45, y * 0.96, 2.24), (x * 1.45, y * 0.96, 2.68), "orbit")
    rig = armature(name + "_rig", joints)

    keel = Parts()
    keel.shell((0, 0.07, 1.43), ((-0.82, 0.071), (-0.42, 0.29), (0.12, 0.54), (0.47, 0.46)),
               "obsidian", sides=6)
    keel.shell((0, 0.07, 0.94), ((-0.26, 0.041), (-0.13, 0.22), (0.08, 0.27)), "cyan", sides=6)
    for side, sign in SIDES:
        keel.beam((sign * 0.41, 0.12, 1.72), (sign * 0.51, -0.14, 1.17),
                  0.16, "steel", tip=0.087, sides=4)
        keel.beam((sign * 0.51, -0.14, 1.17), (sign * 0.32, -0.25, 0.73),
                  0.087, "frost", tip=0.012, sides=4)
    mount(rig, "root", keel)
    torso = Parts()
    torso.shell((0, 0.05, 2.41), ((-0.77, 0.32), (-0.52, 0.47), (0.31, 0.76), (0.63, 0.62),
                                 (0.81, 0.29)), "obsidian", sides=6)
    torso.box((0, -0.145, 3.22), (0.51, 0.61, 0.38), "frost", chamfer=0.087)
    torso.box((0, -0.466, 3.26), (0.29, 0.058, 0.079), "cyan", chamfer=0.013)
    ring(torso, (0, -0.507, 2.51), 0.41, 0.075, "frost", axis="Y", sides=8)
    for _, sign in SIDES:
        torso.blade([(0.25 * sign, 2.00), (0.54 * sign, 2.26), (0.71 * sign, 2.78),
                     (0.46 * sign, 3.02)][::sign], -0.29, -0.48, "frost")
    mount(rig, "thorax", torso)
    core = Parts()
    octahedron(core, (0, -0.65, 2.51), 0.34, -0.45, 0.45, "cyan")
    ring(core, (0, -0.74, 2.51), 0.255, 0.027, "violet", axis="Y", sides=8)
    mount(rig, "core_prism", core)
    crown = Parts()
    ring(crown, (0, 0.07, 3.52), 0.54, 0.062, "steel", sides=8)
    ring(crown, (0, 0.07, 3.571), 0.51, 0.023, "cyan", sides=8)
    for i in range(5):
        a = i * tau / 5
        x, y = cos(a), sin(a)
        crown.beam((x * 0.48, 0.07 + y * 0.48, 3.52),
                   (x * 0.59, 0.07 + y * 0.59, 4.0 if i == 0 else 3.87),
                   0.103, "frost", tip=0.002 if i else 0, sides=4)
    mount(rig, "crown", crown)
    for side, sign in SIDES:
        bone = f"shoulder_{side}"
        a, b, _ = joints[bone]
        arm = Parts()
        leg(arm, a, b, 0.26, "frost", stripe="cyan")
        arm.box((sign * 0.79, 0.02, 2.88), (0.42, 0.58, 0.38), "frost", chamfer=0.09,
                rotation=(0, -sign * 0.4, 0))
        mount(rig, bone, arm)
        cannon = Parts()
        x = b[0]
        cannon.beam((x, -0.15, 2.30), (x, -0.90, 2.24), 0.252, "obsidian", tip=0.208)
        cannon.beam((x, -0.82, 2.246), (x, -1.03, 2.226), 0.239, "frost", tip=0.177)
        ring(cannon, (x, -1.036, 2.226), 0.146, 0.027, "cyan", axis="Y", sides=8)
        cannon.beam((x, -1.02, 2.226), (x, -1.063, 2.226), 0.104, "cyan", tip=0.082)
        for dx in (-0.21, 0.21):
            cannon.beam((x + dx, -0.29, 2.34), (x + dx, -0.84, 2.26),
                        0.046, "steel", sides=6)
        mount(rig, f"emitter_{side}", cannon)
    for bone, (x, y) in lances.items():
        shield = Parts()
        x, y = 1.45 * x, 0.96 * y
        shield.shell((x, y, 2.24), ((-0.86, 0.006), (-0.36, 0.20), (0.12, 0.27),
                                  (0.36, 0.19), (0.94, 0.009)), "frost", sides=5)
        shield.beam((x, y - 0.19, 1.86), (x, y - 0.03, 3.08), 0.057, "cyan", tip=0.009, sides=4)
        ring(shield, (x, y, 2.36), 0.246, 0.036, "steel", sides=6)
        mount(rig, bone, shield)

    clips = STEAM_CLIPS[name]
    for clip, lean, lift in (("idle", 0, 0.095), ("move", 10, 0.21)):
        duration = clips[clip]
        loop = {
            "root": {0: Pose(angles=(lean, 0, 0)), duration // 4: Pose((0, 0, lift), (lean, -4, 0)),
                     duration * 3 // 4: Pose((0, 0, lift * 0.59), (lean, 4, 0)),
                     duration: Pose(angles=(lean, 0, 0))},
            "crown": {i * duration // 4: Pose(angles=(0, 0, 90 * i)) for i in range(5)},
            "orbit": {i * duration // 4: Pose(angles=(0, 0, -90 * i)) for i in range(5)},
            "core_prism": {duration // 2: Pose((0, -0.073, 0), scale=1.14)},
        }
        add_clip(rig, clip, duration, loop)
    for clip, lift, pitch in (("windup_slam", 0.39, -33), ("windup_barrage", 0.14, -13)):
        duration = clips[clip]
        add_clip(rig, clip, duration, {
            "root": {duration // 2: Pose((0, 0, lift), (pitch / 2, 0, 0)),
                     duration: Pose((0, 0, lift * 0.8), (pitch, 0, 0))},
            "core_prism": {duration // 2: Pose((0, -0.10, 0), scale=1.26),
                           duration: Pose((0, -0.14, 0), scale=1.39)},
            **{f"shoulder_{side}": {duration: Pose(angles=(pitch * 2, 0, sign * 33))}
               for side, sign in SIDES},
            **{f"emitter_{side}": {duration - 7: Pose((0, 0.12, 0.08)),
                                  duration: Pose((0, -0.22, 0.055), (-12, 0, 0), 1.11)}
               for side, _ in SIDES},
        })

    open_pose = {bone: Pose((0.54 * x, 0.54 * y, 0.14), (y * 30, -x * 32, 0))
                 for bone, (x, y) in lances.items()}
    open_pose["core_prism"] = Pose((0, -0.18, 0.07), scale=1.29)
    for clip, transition in (("phase_transition", True), ("idle_phase_2", False)):
        duration = clips[clip]
        if transition:
            motion = {bone: {duration // 3: Pose(scale=0.82), duration - 8: pose, duration: pose}
                      for bone, pose in open_pose.items()}
        else:
            motion = {bone: {0: pose, duration // 2: Pose((pose.offset[0], pose.offset[1], pose.offset[2] + 0.08),
                                                        pose.angles, pose.scale * 1.052), duration: pose}
                      for bone, pose in open_pose.items()}
        motion["crown"] = {i * duration // 12: Pose((0, 0, 0.15 * (i / 12 if transition else 1)),
                                                  (0, 0, i * 90)) for i in range(13)}
        add_clip(rig, clip, duration, motion)

    ready = open_pose | {"root": Pose((0, 0, -0.25), (6, 0, 0)),
                         "crown": Pose((0, 0, 0.12), (12, 0, 47))}
    hit = ready | {"root": Pose((0, 0.32, 0.03), (-26, 12, -8)),
                   "crown": Pose((0.03, 0.13, 0.23), (-26, 7, 74)),
                   "core_prism": Pose((0, -0.47, 0.13), (15, 54, 8), 1.42)}
    wreck = hit | {"root": Pose((0.12, 2.02, 0.12), (-71, 19, 12)),
                   "crown": Pose((-0.46, 0.37, 0.29), (-45, 31, 120)),
                   "core_prism": Pose((0.25, -0.66, -0.02), (52, 135, 18), 0.29)}
    for bone, (x, y) in lances.items():
        hit[bone] = Pose((0.68 * x, 0.68 * y, 0.20), (33 * y, -34 * x, 12))
        wreck[bone] = Pose((0.87 * x, 0.87 * y, -0.29), (81 * y, -80 * x, 28))
    finish_clips(rig, ready, hit, wreck, stagger_frames=clips["stagger_glory_ready"],
                 death_frames=clips["death"])


def apex_dreadnought():
    name = "boss_apex_colossus"
    joints = {
        "root": ((0, 0, 0), (0, 0, 0.44), None),
        "torso": ((0, 0.05, 2.08), (0, 0.05, 3.59), "root"),
        "reactor_core": ((0, -0.61, 3.34), (0, -0.86, 3.34), "torso"),
        "jaw_visor": ((0, -0.49, 4.30), (0, -0.87, 4.29), "torso"),
    }
    for side, sign in SIDES:
        shoulder = (sign * 1.16, 0, 3.68)
        elbow = (sign * 1.53, -0.04, 3.07)
        hand = (sign * 1.65, -0.44, 2.51)
        hip, knee, ankle = (sign * 0.55, 0.08, 2.04), (sign * 0.72, -0.17, 1.16), (sign * 0.82, 0.04, 0.32)
        joints.update({
            f"hip_{side}": (hip, knee, "root"),
            f"shin_{side}": (knee, ankle, f"hip_{side}"),
            f"shoulder_{side}": (shoulder, elbow, "torso"),
            f"arm_{'hammer' if side == 'L' else 'claw'}_{side}": (elbow, hand, f"shoulder_{side}"),
            f"mortar_rack_{side}": ((sign * 1.05, 0.22, 4.32), (sign * 1.05, -0.12, 4.48), "torso"),
            f"cage_{side}": ((sign * 0.57, -0.68, 3.40), (sign * 0.57, -0.68, 3.77), "torso"),
        })
    rig = armature(name + "_rig", joints)
    pelvis = Parts()
    pelvis.shell((0, 0.06, 2.04), ((-0.42, 0.55), (-0.23, 0.77), (0.27, 0.76), (0.40, 0.55)),
                 "steel", sides=6)
    pelvis.box((0, -0.53, 1.99), (0.49, 0.24, 0.53), "iron", chamfer=0.07)
    pelvis.box((0, -0.668, 2.04), (0.27, 0.045, 0.21), "hazard", chamfer=0.021)
    mount(rig, "root", pelvis)
    body = Parts()
    body.shell((0, 0.08, 3.29), ((-1.21, 0.52), (-0.82, 0.71), (0.45, 1.18), (0.84, 1.12),
                                 (1.00, 0.69)), "steel")
    body.box((0, -0.08, 4.36), (0.97, 0.87, 0.64), "iron", chamfer=0.13)
    body.box((0, -0.25, 4.65), (0.79, 0.65, 0.24), "steel", chamfer=0.06)
    body.beam((0, -0.54, 3.34), (0, -0.97, 3.34), 0.68, "iron", tip=0.59, sides=12)
    ring(body, (0, -0.996, 3.34), 0.555, 0.061, "copper", axis="Y", sides=12)
    for x in (-0.68, 0.68):
        body.box((x, 0.81, 3.39), (0.40, 0.27, 1.16), "iron", chamfer=0.053)
        for z in (3.15, 3.35, 3.55, 3.75):
            body.box((x, 0.966, z), (0.27, 0.064, 0.08), "amber", chamfer=0.02)
    mount(rig, "torso", body)
    visor = Parts()
    visor.blade([(-0.43, 4.22), (-0.26, 4.07), (0.26, 4.07), (0.43, 4.22),
                 (0.36, 4.44), (-0.36, 4.44)], -0.46, -0.80, "steel")
    visor.box((0, -0.82, 4.35), (0.68, 0.052, 0.095), "obsidian", chamfer=0.021)
    visor.box((0, -0.852, 4.352), (0.58, 0.023, 0.048), "red", chamfer=0.007)
    for x in (-0.24, -0.08, 0.08, 0.24):
        visor.box((x, -0.787, 4.20), (0.08, 0.075, 0.094), "plate", chamfer=0.009)
    mount(rig, "jaw_visor", visor)
    reactor = Parts()
    reactor.beam((0, -0.78, 3.34), (0, -1.052, 3.34), 0.476, "crimson", tip=0.429, sides=12)
    ring(reactor, (0, -1.061, 3.34), 0.348, 0.039, "red", axis="Y", sides=12)
    octahedron(reactor, (0, -1.10, 3.34), 0.31, -0.36, 0.36, "amber")
    for i in range(6):
        a = i * tau / 6
        x, z = cos(a), sin(a)
        reactor.beam((0.30 * x, -1.072, 3.34 + 0.30 * z), (0.44 * x, -1.075, 3.34 + 0.44 * z),
                     0.048, "amber", tip=0.016, sides=4)
    mount(rig, "reactor_core", reactor)

    for side, sign in SIDES:
        cage = Parts()
        for z in (3.02, 3.26, 3.50, 3.74):
            cage.beam((sign * 0.62, -0.83, z), (sign * 0.11, -1.17, z),
                      0.079, "steel", tip=0.046, sides=4)
            cage.box((sign * 0.25, -1.097, z), (0.17, 0.08, 0.061), "hazard", chamfer=0.012)
        cage.beam((sign * 0.56, -0.90, 2.91), (sign * 0.56, -0.90, 3.80),
                  0.075, "copper", sides=6)
        mount(rig, f"cage_{side}", cage)
        rack = Parts()
        x = sign * 1.05
        rack.box((x, 0.21, 4.50), (0.72, 0.95, 0.64), "iron", chamfer=0.073)
        rack.box((x, 0.23, 4.98), (0.82, 0.79, 0.44), "steel", chamfer=0.091)
        rack.box((x, -0.197, 5.012), (0.49, 0.076, 0.21), "hazard", chamfer=0.025)
        for dx in (-0.204, 0.204):
            for z in (4.43, 4.72):
                rack.beam((x + dx, 0.67, z), (x + dx, -0.42, z), 0.133, "steel", tip=0.121)
                rack.beam((x + dx, -0.418, z), (x + dx, -0.465, z), 0.089, "iron")
                ring(rack, (x + dx, -0.47, z), 0.082, 0.014, "amber", axis="Y", sides=6)
        mount(rig, f"mortar_rack_{side}", rack)

        for segment, r, style in (("shoulder", 0.31, "steel"), ("hip", 0.27, "steel"),
                                   ("shin", 0.25, "iron")):
            bone = f"{segment}_{side}"
            a, b, _ = joints[bone]
            part = Parts()
            leg(part, a, b, r, style, stripe="copper")
            if segment == "shin":
                part.box((b[0], -0.14, 0.17), (0.70, 0.95, 0.34), "steel", chamfer=0.11)
                part.box((b[0], -0.61, 0.168), (0.50, 0.14, 0.15), "hazard", chamfer=0.026)
            if segment == "shoulder":
                part.box((a[0], -0.011, 3.81), (0.79, 0.84, 0.51), "steel", chamfer=0.13)
            mount(rig, bone, part)

        bone = f"arm_{'hammer' if side == 'L' else 'claw'}_{side}"
        a, b, _ = joints[bone]
        weapon = Parts()
        leg(weapon, a, b, 0.27, "iron", stripe="copper")
        x, y, z = b
        if side == "L":
            weapon.box((x, y - 0.21, z - 0.17), (0.86, 0.82, 0.78), "steel", chamfer=0.109)
            weapon.box((x, y - 0.639, z - 0.17), (0.70, 0.095, 0.60), "hazard", chamfer=0.043)
            for dx in (-0.26, 0.26):
                weapon.beam((x + dx, y + 0.36, z + 0.46), (x + dx, y - 0.26, z - 0.10),
                            0.092, "plate", sides=6)
        else:
            weapon.box((x, y - 0.23, z - 0.06), (0.70, 0.59, 0.42), "steel", chamfer=0.095)
            for dx in (-0.25, 0.25):
                weapon.beam((x + dx, y - 0.43, z + 0.06), (x + dx, y - 0.73, z - 0.24),
                            0.147, "steel", tip=0.12, sides=4)
                weapon.beam((x + dx, y - 0.73, z - 0.24), (x + 0.50 * dx, y - 0.80, z - 0.48),
                            0.122, "plate", tip=0.015, sides=4)
                weapon.beam((x + dx, y - 0.41, z + 0.14), (x + dx, y - 0.64, z - 0.05),
                            0.026, "amber", sides=4)
        mount(rig, bone, weapon)

    clips = STEAM_CLIPS[name]
    add_clip(rig, "idle", clips["idle"], {
        "torso": {32: Pose((0, 0, 0.05), (4, 0, 0))},
        "reactor_core": {i * 16: Pose(angles=(0, 90 * i, 0), scale=1 + 0.08 * (i % 2))
                         for i in range(5)},
        "jaw_visor": {32: Pose(angles=(8, 0, 0))},
    })
    march = {"torso": {11: Pose((0, 0, 0.13), (6, -6, 0)), 33: Pose((0, 0, 0.13), (6, 6, 0))}}
    for side, sign in SIDES:
        march[f"hip_{side}"] = {11: Pose(angles=(25 * sign, 0, 0)), 33: Pose(angles=(-25 * sign, 0, 0))}
        march[f"shin_{side}"] = {11: Pose(angles=(-31 if sign > 0 else -6, 0, 0)),
                                 33: Pose(angles=(-31 if sign < 0 else -6, 0, 0))}
        march[f"shoulder_{side}"] = {11: Pose(angles=(-19 * sign, 0, 0)),
                                     33: Pose(angles=(19 * sign, 0, 0))}
    add_clip(rig, "move", clips["move"], march)
    add_clip(rig, "windup_slam", clips["windup_slam"], {
        "torso": {17: Pose(angles=(-10, 0, 14)), 38: Pose(angles=(-17, -6, 19))},
        "shoulder_L": {24: Pose(angles=(-74, 0, 22)), 38: Pose(angles=(-104, 0, 30))},
        "arm_hammer_L": {28: Pose(angles=(-45, 0, 0)), 38: Pose(angles=(-49, 0, 0))},
        "shoulder_R": {38: Pose(angles=(18, 0, -12))},
        "jaw_visor": {38: Pose(angles=(27, 0, 0))},
    })
    deployed = {f"mortar_rack_{side}": Pose((sign * 0.31, 0.02, 0.32), (-33, 0, sign * 13))
                for side, sign in SIDES}
    add_clip(rig, "windup_barrage", clips["windup_barrage"], {
        "torso": {22: Pose(angles=(-9, 0, 0)), 40: Pose(angles=(8, 0, -7))},
        "reactor_core": {29: Pose((0, -0.09, 0), (0, 83, 0), 1.18)},
        **{bone: {23: pose, 33: Pose((pose.offset[0], 0.25, 0.39), pose.angles), 40: pose}
           for bone, pose in deployed.items()},
    })
    phase = deployed | {
        "cage_L": Pose((0.12, 0, 0.12), (0, -17, -79)),
        "cage_R": Pose((-0.12, 0, 0.12), (0, 17, 79)),
        "reactor_core": Pose((0, -0.21, 0.02), scale=1.22),
        "jaw_visor": Pose(angles=(26, 0, 0)),
    }
    phase_clips(rig, clips["phase_transition"], phase, {
        "reactor_core": Pose((0, -0.04, 0), (0, 40, 0), 0.82),
        "jaw_visor": Pose(angles=(10, 0, 0)),
    })
    ready = phase | {
        "root": Pose((0, 0.05, -0.11), (7, 0, 0)),
        "torso": Pose(angles=(16, 0, 0)),
        "arm_hammer_L": Pose(angles=(25, 0, 9)),
        "arm_claw_R": Pose(angles=(19, 0, -12)),
    }
    hit = ready | {
        "root": Pose((0.09, 0.23, 0.22), (-21, 8, -8)),
        "torso": Pose(angles=(-16, 0, 0)),
        "jaw_visor": Pose((0, -0.09, 0.03), (41, 0, 0)),
        "reactor_core": Pose((0, -0.55, 0.19), (21, 109, -14), 1.42),
        "arm_hammer_L": Pose((0.15, 0, 0.11), (-26, 17, 18)),
        "arm_claw_R": Pose((-0.09, -0.08, 0.05), (-22, -18, -14)),
    }
    wreck = hit | {
        "root": Pose((0.24, 2.15, 0.70), (-79, 13, -9)),
        "torso": Pose(angles=(14, 0, 4)),
        "reactor_core": Pose((0.17, -0.82, 0.25), (38, 192, 29), 0.23),
        "mortar_rack_L": Pose((0.41, 0.13, 0.29), (-28, 22, 37)),
        "mortar_rack_R": Pose((-0.40, 0.16, 0.25), (-33, -19, -29)),
        "arm_hammer_L": Pose((0.19, 0.16, -0.09), (-29, 40, 35)),
        "arm_claw_R": Pose((-0.22, 0.10, -0.12), (-13, -26, -26)),
    }
    finish_clips(rig, ready, hit, wreck, stagger_frames=clips["stagger_glory_ready"],
                 death_frames=clips["death"])


ASSETS = {"boss_cryo_archon": cryo_archon, "boss_apex_colossus": apex_dreadnought}
