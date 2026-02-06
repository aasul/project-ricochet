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

