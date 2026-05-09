from enemies_extra import SIDES, attack
from timing import FINISHERS, STEAM_CLIPS
from utils.forms import leg, octahedron, ring, side_blade
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def reactions(rig, name, ready, hit, broken, limbs):
    clips = STEAM_CLIPS[name]
    add_clip(rig, "stagger", clips["stagger"], {
        bone: {4: pose, 9: ready.get(bone, Pose())} for bone, pose in hit.items()
    })
    duration = clips["stagger_glory_ready"]
    add_clip(rig, "stagger_glory_ready", duration, {
        bone: {0: pose, duration // 2: Pose(pose.offset, (pose.angles[0] + 7, *pose.angles[1:]),
                                           pose.scale * 1.04), duration: pose}
        for bone, pose in ready.items()
    })
    duration = clips["ragdoll_tumble"]
    tumble = {"root": {i * duration // 4: Pose((0, 0, 0.09 * (i % 2)), (i * 90, 0, 0))
                       for i in range(5)}}
    wall = {"root": {0: Pose(angles=(-20, 0, 0)),
                     3: Pose((0, 0.17, 0.13), (-77, 13, -8)),
                     12: Pose((0.06, 0.21, 0.03), (-89, 17, -11))}}
    for index, bone in enumerate(limbs):
        sign = (-1) ** index
        tumble[bone] = {5: Pose(angles=(37, sign * 26, 4)), 14: Pose(angles=(-32, -sign * 26, -8))}
        wall[bone] = {3: Pose(angles=(44, sign * 24, 0)), 12: Pose(angles=(34, sign * 19, 10))}
    add_clip(rig, "ragdoll_tumble", duration, tumble)
    add_clip(rig, "ragdoll_wall_splat", clips["ragdoll_wall_splat"], wall)
    finisher = f"gk_{name.removeprefix('enemy_')}_finisher"
    duration, impact = FINISHERS[finisher]
    add_clip(rig, finisher, duration, {
        bone: {0: ready.get(bone, Pose()), impact - 4: ready.get(bone, Pose()),
               impact: pose, duration: broken[bone]}
        for bone, pose in hit.items()
    })


def splitter():
    name = "enemy_splitter"
    joints = {
        "root": ((0, 0, 0), (0, 0, 0.28), None),
        "chassis": ((0, 0.04, 0.79), (0, 0.04, 1.16), "root"),
        "core_inner": ((0, -0.20, 1.14), (0, -0.39, 1.14), "chassis"),
    }
    for side, sign in SIDES:
        joints[f"shell_{side}"] = ((sign * 0.43, 0.18, 1.42), (sign * 0.46, 0.18, 1.64), "chassis")
        for row, y in (("front", -0.25), ("rear", 0.36)):
            hip, knee, foot = (0.37 * sign, y, 0.83), (0.69 * sign, y, 0.48), (0.61 * sign, y - 0.09, 0.15)
            joints[f"hip_{row}_{side}"] = (hip, knee, "chassis")
            joints[f"shin_{row}_{side}"] = (knee, foot, f"hip_{row}_{side}")
    rig = armature(name + "_rig", joints)
    body = Parts()
    body.box((0, 0.04, 0.79), (0.96, 1.00, 0.38), "iron", chamfer=0.14)
    body.box((0, 0.27, 1.09), (0.64, 0.57, 0.64), "steel", chamfer=0.10)
    body.beam((0, 0.08, 1.13), (0, -0.29, 1.13), 0.35, "obsidian", tip=0.31, sides=8)
    ring(body, (0, -0.31, 1.13), 0.287, 0.031, "copper", axis="Y", sides=8)
    for x in (-0.31, 0.31):
        body.box((x, 0.57, 1.02), (0.18, 0.13, 0.26), "rust", chamfer=0.022)
        body.box((x, 0.645, 1.04), (0.09, 0.032, 0.13), "amber", chamfer=0.01)
    mount(rig, "chassis", body)
    core = Parts()
    octahedron(core, (0, -0.37, 1.16), 0.227, -0.305, 0.30, "amber")
    ring(core, (0, -0.413, 1.16), 0.194, 0.016, "red", axis="Y", sides=8)
    mount(rig, "core_inner", core)

    for side, sign in SIDES:
        shell = Parts()
        for y, z, width, depth, thick in ((-0.29, 1.45, 0.54, 0.42, 0.46),
                                           (0.07, 1.48, 0.58, 0.27, 0.44),
                                           (0.36, 1.36, 0.58, 0.30, 0.42)):
            shell.box((0.32 * sign, y, z), (width, depth, thick), "steel",
                      chamfer=0.073, rotation=(0, 0, -0.13 * sign))
            shell.box((0.52 * sign, y, z - 0.04), (0.21, depth - 0.045, 0.34), "rust", chamfer=0.05)
        shell.box((0.31 * sign, -0.531, 1.38), (0.39, 0.078, 0.168), "iron", chamfer=0.037)
        shell.box((0.25 * sign, -0.576, 1.42), (0.19, 0.026, 0.047), "red", chamfer=0.009)
        shell.box((0.47 * sign, -0.505, 1.24), (0.21, 0.1, 0.10), "hazard", chamfer=0.011)
        mount(rig, f"shell_{side}", shell)
        for row in ("front", "rear"):
            for segment, radius in (("hip", 0.17), ("shin", 0.138)):
                bone = f"{segment}_{row}_{side}"
                a, b, _ = joints[bone]
                part = Parts()
                leg(part, a, b, radius, "steel", stripe="rust")
                if segment == "shin":
                    x, y, _ = b
                    part.box((x, y - 0.055, 0.09), (0.32, 0.36, 0.18), "iron", chamfer=0.052)
                    part.box((x, y - 0.209, 0.09), (0.25, 0.083, 0.095), "steel", chamfer=0.02)
                mount(rig, bone, part)

    clips = STEAM_CLIPS[name]
    add_clip(rig, "idle", clips["idle"], {
        "chassis": {24: Pose((0, 0, 0.028))}, "core_inner": {24: Pose(scale=1.10)},
        "shell_L": {24: Pose(angles=(0, 0, 9))}, "shell_R": {24: Pose(angles=(0, 0, -9))},
    })
    walk = {"chassis": {6: Pose((0, 0, 0.052), (0, -5, 0)),
                        18: Pose((0, 0, 0.052), (0, 5, 0))}}
    for side, sign in SIDES:
        for row, direction in (("front", sign), ("rear", -sign)):
            walk[f"hip_{row}_{side}"] = {6: Pose(angles=(19 * direction, 0, 0)),
                                        18: Pose(angles=(-19 * direction, 0, 0))}
            walk[f"shin_{row}_{side}"] = {6: Pose(angles=(-25 * direction, 0, 0)),
                                         18: Pose(angles=(25 * direction, 0, 0))}
    add_clip(rig, "move", clips["move"], walk)
    ready = {"root": Pose((0, 0.07, 0), (-11, 0, 0)),
             "core_inner": Pose((0, 0.04, 0), scale=1.18)}
    strike = {"root": Pose((0, -0.22, 0.06), (15, 0, 0)),
              "core_inner": Pose((0, -0.18, 0.02), scale=1.26)}
    for side, sign in SIDES:
        ready[f"shell_{side}"] = Pose(angles=(0, sign * 10, sign * 38))
        strike[f"shell_{side}"] = Pose((sign * 0.028, -0.059, 0), (0, 0, sign * -8))
    attack(rig, clips["attack_windup"], clips["attack_strike"], 6, ready, strike, {})

    exposed = {"root": Pose((0, 0, -0.13), (-12, 4, 0)), "core_inner": Pose(scale=1.13)}
    hit = {"root": Pose((0, 0.19, 0.08), (-29, 10, 7)),
           "core_inner": Pose((0, -0.23, 0.08), (22, 0, 0), 1.38)}
    fallen = {"root": Pose((0.09, 0.66, 0.65), (-73, 12, 8)),
              "core_inner": Pose((0.08, -0.47, 0.20), (62, 18, 5), 0.27)}
    for side, sign in SIDES:
        bone = f"shell_{side}"
        exposed[bone] = Pose((sign * 0.06, 0, 0.06), (0, sign * 18, sign * 52))
        hit[bone] = Pose((sign * 0.19, 0.06, 0.10), (0, sign * 23, sign * 73))
        fallen[bone] = Pose((sign * 0.29, 0.12, -0.09), (11, sign * 34, sign * 92))
    reactions(rig, name, exposed, hit, fallen, ("shell_L", "shell_R", "hip_front_L", "hip_front_R"))


def phaser():
    name = "enemy_phaser"
    joints = {
        "root": ((0, 0, 0), (0, 0, 0.28), None),
        "torso": ((0, 0.015, 0.91), (0, 0, 1.47), "root"),
        "visor": ((0, -0.087, 1.53), (0, -0.21, 1.67), "torso"),
    }
    for side, sign in SIDES:
        shoulder, elbow, wrist = (0.24 * sign, 0, 1.39), (0.35 * sign, 0.04, 1.09), (0.39 * sign, -0.14, 0.93)
        hip, knee, ankle = (0.13 * sign, 0.03, 0.91), (0.18 * sign, -0.067, 0.50), (0.23 * sign, 0.09, 0.12)
        joints.update({
            f"wing_{side}": ((0.41 * sign, 0.24, 1.29), (0.60 * sign, 0.25, 1.58), "torso"),
            f"shoulder_{side}": (shoulder, elbow, "torso"),
            f"blade_{side}": (elbow, wrist, f"shoulder_{side}"),
            f"hip_{side}": (hip, knee, "root"),
            f"shin_{side}": (knee, ankle, f"hip_{side}"),
        })
    rig = armature(name + "_rig", joints)
    body = Parts()
    body.shell((0, 0.015, 1.09), ((-0.27, 0.17), (-0.14, 0.19), (0.21, 0.29), (0.36, 0.203)),
               "obsidian", sides=6)
    body.blade([(-0.20, 1.32), (-0.14, 1.07), (0, 1.00), (0.14, 1.07),
                (0.20, 1.32), (0, 1.432)], -0.14, -0.25, "frost")
    body.beam((0, -0.253, 1.12), (0, -0.26, 1.34), 0.036, "cyan", tip=0.018, sides=4)
    mount(rig, "torso", body)
    head = Parts()
    head.shell((0, -0.075, 1.56), ((-0.10, 0.078), (0, 0.145), (0.15, 0.145),
                                  (0.227, 0.10), (0.29, 0.023)), "frost", sides=6)
    head.box((0, -0.212, 1.64), (0.215, 0.055, 0.087), "obsidian", chamfer=0.027)
    head.beam((-0.078, -0.245, 1.651), (0.078, -0.245, 1.651), 0.016, "cyan", sides=4)
    mount(rig, "visor", head)
    for side, sign in SIDES:
        for part_name, radius, style in (("shoulder", 0.092, "frost"), ("hip", 0.077, "obsidian"),
                                         ("shin", 0.076, "frost")):
            bone = f"{part_name}_{side}"
            a, b, _ = joints[bone]
            part = Parts()
            leg(part, a, b, radius, style)
            if part_name == "shin":
                part.box((b[0], b[1] - 0.078, 0.056), (0.158, 0.244, 0.112), "obsidian", chamfer=0.031)
            mount(rig, bone, part)
        blade = Parts()
        a, b, _ = joints[f"blade_{side}"]
        leg(blade, a, b, 0.075, "steel")
        side_blade(blade, sign * 0.429,
                   [(0.09, 1.09), (-0.18, 0.95), (-0.62, 0.82), (-0.38, 0.99), (-0.05, 1.14)],
                   0.084, "frost")
        side_blade(blade, sign * 0.445, [(-0.65, 0.812), (-0.36, 0.914), (-0.11, 1.07),
                                          (-0.35, 0.97)], 0.051, "cyan")
        mount(rig, f"blade_{side}", blade)
        wing = Parts()
        outline = [(0.43, 1.20), (0.58, 1.13), (0.81, 1.42), (0.94, 1.79),
                   (0.69, 1.70), (0.49, 1.49)]
        outline = [(x * sign, z) for x, z in outline]
        wing.blade(outline if sign > 0 else outline[::-1], 0.34, 0.21, "obsidian")
        for (x, z), (u, v) in zip(outline[1:4], outline[2:5]):
            wing.beam((x, 0.193, z), (u, 0.193, v), 0.023, "cyan", tip=0.013, sides=4)
        wing.beam((sign * 0.47, 0.174, 1.24), (sign * 0.82, 0.205, 1.69),
                  0.082, "frost", tip=0.017, sides=4)
        mount(rig, f"wing_{side}", wing)

    clips = STEAM_CLIPS[name]
    add_clip(rig, "idle", clips["idle"], {
        "torso": {20: Pose((0, 0, 0.032), (0, -3, 0))},
        "wing_L": {10: Pose((0.04, 0, 0.052), (0, 12, 0)), 30: Pose(angles=(0, -8, 0))},
        "wing_R": {10: Pose(angles=(0, 8, 0)), 30: Pose((-0.04, 0, 0.052), (0, -12, 0))},
    })
    stride = {"torso": {4: Pose((0, 0, 0.075), (14, 0, 0)), 13: Pose((0, 0, 0.073), (10, 0, 0))}}
    for side, sign in SIDES:
        stride[f"hip_{side}"] = {4: Pose(angles=(38 * sign, 0, 0)), 13: Pose(angles=(-38 * sign, 0, 0))}
        stride[f"shin_{side}"] = {4 if sign > 0 else 13: Pose(angles=(-48, 0, 0))}
        stride[f"shoulder_{side}"] = {4: Pose(angles=(-31 * sign, 0, 0)),
                                      13: Pose(angles=(31 * sign, 0, 0))}
        stride[f"wing_{side}"] = {9: Pose((0.052 * sign, 0, 0), (17, 0, 13 * sign))}
    add_clip(rig, "move", clips["move"], stride)

    ready = {"root": Pose((0, 0.10, 0.03), (8, 14, 0)),
             "torso": Pose(angles=(0, 0, -27))}
    strike = {"root": Pose((0.16, -0.34, 0.12), (18, -12, 12)),
              "torso": Pose(angles=(8, 0, 43))}
    for side, sign in SIDES:
        ready[f"shoulder_{side}"] = Pose(angles=(-44, sign * 5, sign * 24))
        ready[f"wing_{side}"] = Pose((0.09 * sign, 0.06, 0.07), (0, 0, sign * 33))
        strike[f"shoulder_{side}"] = Pose(angles=(35, sign * 17, sign * -47))
        strike[f"wing_{side}"] = Pose((0.16 * sign, -0.20, 0.04), (0, 0, sign * -55))
    attack(rig, clips["attack_windup"], clips["attack_strike"], 5, ready, strike, {
        "root": Pose((-0.10, -0.25, 0.07), (10, 8, 20)),
        "torso": Pose(angles=(8, 0, 30)),
    })

    exposed = {"root": Pose((0, 0, -0.12), (12, 5, 2)), "visor": Pose(angles=(-24, 0, 0))}
    hit = {"root": Pose((-0.06, 0.16, 0.24), (-23, 19, -14)),
           "visor": Pose((0, -0.03, 0.09), (-41, 5, 11))}
    fallen = {"root": Pose((-0.26, 0.57, 0.52), (-77, 32, 18)),
              "visor": Pose((0.08, -0.12, 0.16), (-58, 22, 17))}
    for side, sign in SIDES:
        exposed[f"wing_{side}"] = Pose((0.12 * sign, 0.05, -0.06), (0, sign * 36, 0))
        hit[f"wing_{side}"] = Pose((0.23 * sign, 0.06, 0.04), (0, sign * 62, 12))
        fallen[f"wing_{side}"] = Pose((0.37 * sign, 0.13, -0.14), (17, sign * 89, 38))
        hit[f"blade_{side}"] = Pose(angles=(24, 19 * sign, 12))
        fallen[f"blade_{side}"] = Pose(angles=(41, 40 * sign, 9))
    reactions(rig, name, exposed, hit, fallen, ("wing_L", "wing_R", "blade_L", "blade_R"))


ASSETS = {"enemy_splitter": splitter, "enemy_phaser": phaser}
