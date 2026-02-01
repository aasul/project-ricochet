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


