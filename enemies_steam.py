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

