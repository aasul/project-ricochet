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

    # 2. gk_swarmer_spine_snap (22f = 0.92s, impact @ f12 = 0.50s)
    clip(rig, "gk_swarmer_spine_snap", 22, {
        "view_root": {5: Pose((0, -0.05, 0.04), (-6, 0, 0)),
                      12: Pose((0, -0.12, -0.08), (16, 0, 5)),
                      16: Pose((0, -0.07, -0.04), (8, 0, 2))},
        "shoulder_L": {5: Pose((-0.12, -0.38, 0.12), (-10, 0, -16)),
                       10: Pose((-0.10, -0.16, 0.14), (-18, 0, -12)),
                       12: Pose((-0.16, -0.44, -0.10), (30, 0, -24)),
                       16: Pose((-0.12, -0.36, -0.06), (20, 0, -16))},
        "shoulder_R": {5: Pose((0.12, -0.38, 0.12), (-10, 0, 16)),
                       10: Pose((0.10, -0.16, 0.14), (-18, 0, 12)),
                       12: Pose((0.16, -0.44, -0.10), (30, 0, 24)),
                       16: Pose((0.12, -0.36, -0.06), (20, 0, 16))},
        "elbow_L": {5: Pose(angles=(-26, 0, 0)), 12: Pose(angles=(24, 0, 12))},
        "elbow_R": {5: Pose(angles=(-26, 0, 0)), 12: Pose(angles=(24, 0, -12))},
    })

    # 3. gk_swarmer_piston_curb (20f = 0.83s, impact @ f11 = 0.46s)
    clip(rig, "gk_swarmer_piston_curb", 20, {
        "view_root": {4: Pose((0, -0.04, 0.08), (-10, 0, -3)),
                      11: Pose((0, -0.14, -0.16), (24, 0, 6)),
                      15: Pose((0, -0.10, -0.12), (16, 0, 3))},
        "shoulder_L": {4: Pose((-0.10, -0.30, -0.06), (18, 0, -10)),
                       11: Pose((-0.10, -0.24, -0.14), (24, 0, -8))},
        "shoulder_R": {5: Pose((0.06, 0.04, 0.30), (-36, 0, 10)),
                       11: Pose((0.14, -0.44, -0.22), (38, 0, 18)),
                       14: Pose((0.12, -0.40, -0.18), (32, 0, 14))},
        "elbow_R": {5: Pose(angles=(-42, 0, 0)), 11: Pose(angles=(26, 0, 0))},
    })

    # 4. gk_swarmer_arm_beatdown (24f = 1.00s, impact @ f15 = 0.625s)
    clip(rig, "gk_swarmer_arm_beatdown", 24, {
        "view_root": {7: Pose((0, 0.04, 0.03), (-5, 0, 6)),
                      15: Pose((0, -0.12, -0.04), (12, 0, -10)),
                      19: Pose((0, -0.06, -0.02), (6, 0, -4))},
        "shoulder_L": {5: Pose((-0.14, -0.32, 0.04), (4, 0, -12)),
                       15: Pose((-0.04, -0.14, -0.05), (12, 0, 8))},
        "shoulder_R": {4: Pose((0.14, -0.34, 0.06), (-8, 0, 14)),
                       7: Pose((-0.14, 0.06, 0.22), (-28, 0, -32)),
                       11: Pose((-0.18, 0.12, 0.28), (-34, 0, -38)),
                       15: Pose((0.26, -0.46, 0.02), (18, 0, 34)),
                       18: Pose((0.20, -0.38, -0.02), (14, 0, 26))},
        "elbow_R": {7: Pose(angles=(-36, 0, -14)), 15: Pose(angles=(22, 0, 18))},
    })

    # 5. gk_swarmer_clap_crush (18f = 0.75s, impact @ f10 = 0.42s)
    clip(rig, "gk_swarmer_clap_crush", 18, {
        "view_root": {5: Pose((0, 0.05, 0.03), (-8, 0, 0)),
                      10: Pose((0, -0.16, -0.02), (10, 0, 0)),
                      13: Pose((0, -0.12, -0.01), (6, 0, 0))},
        "shoulder_L": {5: Pose((0.24, -0.14, 0.12), (-10, 0, 34)),
                       10: Pose((-0.24, -0.44, 0.08), (6, 0, -30)),
                       13: Pose((-0.20, -0.38, 0.06), (4, 0, -24))},
        "shoulder_R": {5: Pose((-0.24, -0.14, 0.12), (-10, 0, -34)),
                       10: Pose((0.24, -0.44, 0.08), (6, 0, 30)),
                       13: Pose((0.20, -0.38, 0.06), (4, 0, 24))},
        "wrist_L": {5: Pose(angles=(0, -35, 0)), 10: Pose(angles=(0, -55, 0))},
        "wrist_R": {5: Pose(angles=(0, 35, 0)), 10: Pose(angles=(0, 55, 0))},
    })

    # 6. gk_brute_helm_crusher (26f = 1.08s, impact @ f15 = 0.625s)
    clip(rig, "gk_brute_helm_crusher", 26, {
        "view_root": {8: Pose((0, 0.08, 0.28), (-28, 0, 0)),
                      12: Pose((0, 0.06, 0.30), (-30, 0, 0)),
                      15: Pose((0, -0.18, -0.24), (36, 0, 0)),
                      19: Pose((0, -0.14, -0.18), (28, 0, 0))},
        "shoulder_L": {8: Pose((-0.14, -0.16, 0.26), (-32, 0, -18)),
                       15: Pose((-0.16, -0.46, -0.18), (34, 0, -16))},
        "shoulder_R": {8: Pose((0.14, -0.16, 0.26), (-32, 0, 18)),
                       15: Pose((0.16, -0.46, -0.18), (34, 0, 16))},
        "elbow_L": {8: Pose(angles=(-36, 0, 8)), 15: Pose(angles=(28, 0, 10))},
        "elbow_R": {8: Pose(angles=(-36, 0, -8)), 15: Pose(angles=(28, 0, -10))},
    })

    # 7. gk_brute_arm_breaker (26f = 1.08s, impact @ f15 = 0.625s)
    clip(rig, "gk_brute_arm_breaker", 26, {
        "view_root": {7: Pose((0.04, -0.06, 0.02), (-4, 0, 8)),
                      15: Pose((-0.05, -0.12, -0.06), (14, 0, -12)),
                      19: Pose((-0.03, -0.08, -0.03), (8, 0, -6))},
        "shoulder_L": {6: Pose((-0.16, -0.36, 0.10), (-12, 0, -20)),
                       15: Pose((-0.20, -0.44, -0.06), (22, 0, -28))},
        "shoulder_R": {6: Pose((0.16, -0.32, 0.14), (-16, 0, 18)),
                       11: Pose((0.10, -0.22, 0.22), (-24, 0, 10)),
                       15: Pose((-0.10, -0.16, 0.26), (-32, 0, -28)),
                       19: Pose((-0.06, -0.14, 0.20), (-22, 0, -18))},
        "elbow_R": {6: Pose(angles=(-20, 0, 0)), 15: Pose(angles=(32, 0, -22))},
    })

    # 8. gk_brute_core_excision (28f = 1.17s, impact @ f16 = 0.67s)
    clip(rig, "gk_brute_core_excision", 28, {
        "view_root": {8: Pose((0, -0.14, -0.02), (8, 0, -4)),
                      12: Pose((0, -0.16, -0.03), (10, 0, 5)),
                      16: Pose((0, 0.10, 0.08), (-16, 0, 8)),
                      21: Pose((0, 0.06, 0.05), (-10, 0, 4))},
        "shoulder_L": {8: Pose((-0.14, -0.34, 0.06), (-4, 0, -14)),
                       16: Pose((-0.08, -0.28, 0.04), (6, 0, -8))},
        "shoulder_R": {4: Pose((0.04, 0.10, -0.02), (-16, 0, 8)),
                       8: Pose((0.18, -0.48, 0.08), (12, 0, 18)),
                       12: Pose((0.18, -0.48, 0.08), (12, 30, 18)),
                       16: Pose((0.02, 0.04, 0.18), (-28, -24, -14)),
                       21: Pose((0.04, -0.04, 0.14), (-18, -12, -8))},
        "wrist_R": {8: Pose(angles=(-18, 0, 0)), 12: Pose(angles=(-22, 42, 0)),
                    16: Pose(angles=(-30, -28, 0))},
    })

    # 9. gk_brute_uppercut_decap (24f = 1.00s, impact @ f13 = 0.54s)
    clip(rig, "gk_brute_uppercut_decap", 24, {
        "view_root": {6: Pose((0, 0.06, -0.14), (16, 0, 8)),
                      13: Pose((0, -0.14, 0.24), (-32, 0, -10)),
                      17: Pose((0, -0.08, 0.16), (-22, 0, -5))},
        "shoulder_L": {6: Pose((-0.06, -0.16, -0.06), (12, 0, -10)),
                       13: Pose((0.08, 0.08, -0.10), (16, 0, 12))},
        "shoulder_R": {6: Pose((-0.06, 0.14, -0.24), (36, 0, -16)),
                       13: Pose((0.20, -0.46, 0.34), (-44, 0, 22)),
                       17: Pose((0.14, -0.34, 0.24), (-32, 0, 14))},
        "elbow_R": {6: Pose(angles=(-48, 0, 0)), 13: Pose(angles=(18, 0, 0))},
    })

    # 10. gk_orb_core_shove (19f = 0.79s, impact @ f11 = 0.46s)
    clip(rig, "gk_orb_core_shove", 19, {
        "view_root": {5: Pose((0, -0.05, 0.0), (2, 0, 4)),
                      11: Pose((0, -0.16, 0.02), (-8, 0, -6)),
                      14: Pose((0, -0.10, 0.01), (-4, 0, -3))},
        "shoulder_L": {5: Pose((-0.14, -0.36, 0.08), (-6, 0, -16)),
                       9: Pose((-0.16, -0.34, 0.08), (-8, 0, -18)),
                       11: Pose((0.06, -0.14, 0.04), (-4, 0, 14))},
        "shoulder_R": {5: Pose((-0.06, 0.14, 0.02), (-18, 0, -10)),
                       8: Pose((-0.08, 0.18, 0.04), (-22, 0, -12)),
                       11: Pose((0.20, -0.52, 0.10), (14, 0, 18)),
                       14: Pose((0.16, -0.44, 0.08), (10, 0, 12))},
        "elbow_R": {8: Pose(angles=(-42, 0, 0)), 11: Pose(angles=(20, 0, 0))},
    })


def add_steam_finishers(rig, clip=add_clip):
    name = "gk_splitter_finisher"
    duration, impact = STEAM_FINISHERS[name]
    clip(rig, name, duration, {
        "view_root": {4: Pose((0, -0.025, 0.07), (-8, 0, 0)),
                      impact: Pose((0, -0.16, -0.05), (15, 0, -7)),
                      16: Pose((0, -0.09, -0.03), (8, 0, -3))},
        "shoulder_L": {5: Pose((-0.16, -0.29, 0.08), (2, 0, -17)),
                       9: Pose((0.09, -0.30, 0.15), (-8, 0, 28)),
                       impact: Pose((0.12, -0.24, 0.16), (-10, 0, 31))},
        "shoulder_R": {7: Pose((-0.07, 0.11, 0.12), (-17, 0, -17)),
                       impact: Pose((0.20, -0.45, 0.06), (12, 0, 22)),
                       16: Pose((0.14, -0.30, 0.02), (5, 0, 13))},
        "elbow_L": {9: Pose(angles=(-28, 0, 19)), impact: Pose(angles=(-20, 0, 24))},
        "elbow_R": {7: Pose(angles=(-37, 0, 0)), impact: Pose(angles=(17, 0, -5))},
    })
    name = "gk_phaser_finisher"
    duration, impact = STEAM_FINISHERS[name]
    clip(rig, name, duration, {
        "view_root": {4: Pose((0.052, 0.028, -0.03), (6, 0, 12)),
                      impact: Pose((-0.045, -0.14, 0.095), (-12, 0, -13)),
                      15: Pose((-0.025, -0.08, 0.07), (-7, 0, -9))},
        "shoulder_L": {5: Pose((0.01, 0.09, -0.01), (8, 0, 14)),
                       impact: Pose((-0.17, -0.38, 0.24), (-20, 0, -24)),
                       15: Pose((-0.09, -0.27, 0.28), (-26, 0, -10))},
        "shoulder_R": {5: Pose((0.14, -0.26, 0.19), (-18, 0, 22)),
                       impact: Pose((-0.01, -0.12, 0.10), (-9, 0, -13))},
        "elbow_L": {5: Pose(angles=(33, 0, 14)), impact: Pose(angles=(-17, 0, -8))},
        "wrist_R": {5: Pose(angles=(0, 39, 8)), impact: Pose(angles=(0, 20, 0))},
    })


ASSETS = {"player_gauntlets": build}
