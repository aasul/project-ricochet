from pin_viewmodels import add_player_pins
from timing import STEAM_FINISHERS, VIEW_COMBAT
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def build():
    joints = {"view_root": ((0, 0, 0), (0, -0.12, 0), None)}
    for side, sign in (("L", 1), ("R", -1)):
        shoulder = (0.245 * sign, -0.045, -0.29)
        elbow = (0.285 * sign, -0.245, -0.265)
        wrist = (0.285 * sign, -0.455, -0.175)
        joints[f"shoulder_{side}"] = (shoulder, elbow, "view_root")
        joints[f"elbow_{side}"] = (elbow, wrist, f"shoulder_{side}")
        joints[f"wrist_{side}"] = (wrist, (wrist[0], -0.60, -0.15), f"elbow_{side}")
    joints["grapple_hatch"] = ((0.378, -0.466, -0.094), (0.378, -0.53, -0.094), "wrist_L")
    rig = armature("player_gauntlets_rig", joints)

    for side, sign in (("L", 1), ("R", -1)):
        shoulder, elbow, _ = joints[f"shoulder_{side}"]
        wrist = joints[f"wrist_{side}"][0]
        upper = Parts()
        upper.beam(shoulder, elbow, 0.074, "iron", tip=0.082)
        upper.box((sign * 0.258, -0.132, -0.262), (0.16, 0.145, 0.124), "steel", chamfer=0.02)
        upper.box((sign * 0.263, -0.134, -0.194), (0.115, 0.109, 0.027), "rust", chamfer=0.013)
        mount(rig, f"shoulder_{side}", upper)

        forearm = Parts()
        forearm.beam(elbow, wrist, 0.082, "iron", tip=0.069)
        forearm.box((sign * 0.282, -0.338, -0.208), (0.195, 0.193, 0.126), "steel",
                    chamfer=0.025, rotation=(-0.40, 0, 0))
        forearm.box((sign * 0.283, -0.338, -0.137), (0.135, 0.145, 0.027), "plate",
                    chamfer=0.014, rotation=(-0.40, 0, 0))
        for x in (sign * 0.391, sign * 0.178):
            forearm.beam((x, -0.27, -0.254), (x, -0.365, -0.217), 0.024, "iron", sides=6)
            forearm.beam((x, -0.353, -0.223), (x, -0.424, -0.194), 0.016, "amber", sides=6)
            forearm.beam((x, -0.415, -0.197), (x, -0.444, -0.183), 0.024, "steel", sides=6)
        mount(rig, f"elbow_{side}", forearm)

        fist = Parts()
        fist.box((sign * 0.285, -0.514, -0.163), (0.202, 0.177, 0.141), "steel", chamfer=0.02)
        fist.box((sign * 0.285, -0.555, -0.099), (0.183, 0.075, 0.042), "hazard", chamfer=0.01)
        for index in range(4):
            x = sign * (0.217 + 0.046 * index)
            fist.box((x, -0.595, -0.149), (0.041, 0.038, 0.081), "iron", chamfer=0.006)
            fist.box((x, -0.613, -0.146), (0.03, 0.009, 0.052), "plate", chamfer=0.003)
        fist.box((sign * 0.186, -0.502, -0.184), (0.040, 0.090, 0.072), "steel", chamfer=0.01)
        if side == "L":
            fist.box((0.322, -0.465, -0.091), (0.097, 0.061, 0.029), "iron", chamfer=0.008)
            fist.box((0.322, -0.465, -0.075), (0.052, 0.038, 0.009), "amber", chamfer=0.006)
        else:
            fist.box((-0.322, -0.465, -0.09), (0.103, 0.071, 0.034), "rust", chamfer=0.009)
        mount(rig, f"wrist_{side}", fist)

    hatch = Parts()
    hatch.box((0.331, -0.466, -0.067), (0.103, 0.067, 0.018), "rust", chamfer=0.009)
    hatch.beam((0.378, -0.435, -0.094), (0.378, -0.497, -0.094), 0.014, "steel", sides=6)
    mount(rig, "grapple_hatch", hatch)

    add_animations(rig)
    add_player_pins(rig)
    add_steam_finishers(rig)


def add_animations(rig, clip=add_clip):
    """Apply the first-person motion shared by compatible gauntlet rigs."""
    clip(rig, "idle", VIEW_COMBAT["idle"], {
        "view_root": {12: Pose((0.005, 0.006, 0.012), (1.1, 0, 0.7)),
                      24: Pose((0, 0.01, 0.019), (1.8, 0, 0)),
                      36: Pose((-0.005, 0.003, 0.011), (0.8, 0, -0.7))},
    })
    for side, other, sign in (("L", "R", 1), ("R", "L", -1)):
        name = "punch_left" if side == "L" else "punch_right"
        clip(rig, name, VIEW_COMBAT[name], {
            f"shoulder_{side}": {
                2: Pose((0.018 * sign, 0.105, 0.035), (-12, 0, 7 * sign)),
                4: Pose((-0.091 * sign, -0.36, 0.10), (6, 0, -8 * sign)),
                6: Pose((-0.10 * sign, -0.40, 0.077), (10, 0, -13 * sign)),
                8: Pose((-0.035 * sign, -0.16, 0.022), (4, 0, -5 * sign)),
            },
            f"elbow_{side}": {2: Pose(angles=(-16, 0, 0)), 4: Pose(angles=(12, 0, 0)),
                              6: Pose(angles=(16, 0, 0))},
            f"wrist_{side}": {4: Pose(angles=(-11, 0, 0)), 6: Pose(angles=(7, 0, 0))},
            f"shoulder_{other}": {4: Pose((0, 0.05, 0.021), (-6, 0, 0))},
        })
    clip(rig, "slam_down", VIEW_COMBAT["slam_down"], {
        "view_root": {7: Pose((0, 0.057, 0.27), (-26, 0, 0)),
                      11: Pose((0, -0.155, -0.22), (32, 0, 0)),
                      14: Pose((0, -0.143, -0.20), (28, 0, 0))},
        "elbow_L": {7: Pose(angles=(-24, 0, 0)), 11: Pose(angles=(23, 0, 6))},
        "elbow_R": {7: Pose(angles=(-24, 0, 0)), 11: Pose(angles=(23, 0, -6))},
    })
    clip(rig, "grapple_fire", VIEW_COMBAT["grapple_fire"], {
        "shoulder_L": {2: Pose((0, 0.065, 0.022), (-8, 0, 0)),
                       5: Pose((-0.09, -0.26, 0.106), (0, 0, -10)),
                       9: Pose((-0.09, -0.25, 0.102), (2, 0, -10)),
                       13: Pose((-0.03, -0.10, 0.042), (4, 0, -4))},
        "wrist_L": {5: Pose(angles=(-19, 0, 0)), 9: Pose(angles=(-16, 0, 0))},
        "grapple_hatch": {2: Pose(), 5: Pose(angles=(0, 103, 0)),
                          10: Pose(angles=(0, 103, 0)), 15: Pose()},
        "shoulder_R": {5: Pose((0, 0.04, -0.035)), 9: Pose((0, 0.04, -0.035))},
    })

    # ------------------------------------------------------------------
    # 10 SYNCED DOOM-STYLE GLORY KILL CLIPS (24 FPS)
    # ------------------------------------------------------------------
    # 1. gk_swarmer_jaw_rip (20f = 0.83s, impact @ f11 = 0.46s)
    clip(rig, "gk_swarmer_jaw_rip", 20, {
        "view_root": {4: Pose((0, -0.06, -0.03), (4, 0, 0)),
                      11: Pose((0, -0.10, 0.04), (-10, 0, -4)),
                      15: Pose((0, -0.06, 0.02), (-5, 0, 0))},
        "shoulder_L": {4: Pose((-0.14, -0.34, 0.08), (-6, 0, -14)),
                       9: Pose((-0.15, -0.36, 0.06), (-12, 0, -16)),
                       11: Pose((0.06, -0.22, -0.14), (24, 0, 26)),
                       15: Pose((0.08, -0.18, -0.12), (18, 0, 22))},
        "shoulder_R": {4: Pose((0.14, -0.34, 0.14), (-14, 0, 14)),
                       9: Pose((0.15, -0.36, 0.16), (-18, 0, 16)),
                       11: Pose((-0.08, -0.20, 0.30), (-34, 0, -28)),
                       15: Pose((-0.10, -0.16, 0.24), (-26, 0, -22))},
        "elbow_L": {4: Pose(angles=(-22, 0, 10)), 11: Pose(angles=(28, 0, -18))},
        "elbow_R": {4: Pose(angles=(-24, 0, -10)), 11: Pose(angles=(-36, 0, 22))},
    })

