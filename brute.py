import pin_enemies

from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def build():
    joints = {
        "root": ((0, 0, 1.02), (0, 0, 1.20), None),
        "torso": ((0, 0, 1.12), (0, 0, 1.90), "root"),
        "head": ((0, -0.12, 1.98), (0, -0.12, 2.35), "torso"),
    }
    for side, sign in (("L", 1), ("R", -1)):
        hip = (0.297 * sign, 0.034, 0.998)
        knee = (0.345 * sign, -0.110, 0.562)
        ankle = (0.376 * sign, 0.020, 0.181)
        shoulder = (0.601 * sign, 0.006, 1.809)
        elbow = (0.826 * sign, -0.06, 1.355)
        wrist = (0.874 * sign, -0.226, 1.047)
        joints.update({
            f"hip_{side}": (hip, knee, "root"),
            f"knee_{side}": (knee, ankle, f"hip_{side}"),
            f"ankle_{side}": (ankle, (ankle[0], -0.282, 0.125), f"knee_{side}"),
            f"shoulder_{side}": (shoulder, elbow, "torso"),
            f"elbow_{side}": (elbow, wrist, f"shoulder_{side}"),
            f"wrist_{side}": (wrist, (wrist[0], -0.404, 0.872), f"elbow_{side}"),
        })
    rig = armature("brute_rig", joints)

    hips = Parts()
    hips.box((0, 0.038, 1.045), (0.784, 0.444, 0.325), "iron", chamfer=0.073)
    hips.box((0, -0.183, 1.024), (0.435, 0.134, 0.301), "steel", chamfer=0.048)
    hips.box((0, -0.246, 1.09), (0.276, 0.026, 0.081), "hazard", chamfer=0.009)
    mount(rig, "root", hips)

    torso = Parts()
    torso.box((0, 0.02, 1.54), (1.114, 0.665, 0.831), "steel", chamfer=0.10)
    torso.box((0, 0.338, 1.545), (0.748, 0.224, 0.600), "rust", chamfer=0.059)
    torso.box((0, -0.295, 1.60), (0.792, 0.19, 0.579), "iron", chamfer=0.052)
    torso.box((0, -0.391, 1.6), (0.458, 0.065, 0.360), "amber", chamfer=0.025)
    for z in (1.49, 1.60, 1.71):
        torso.box((0, -0.433, z), (0.469, 0.036, 0.036), "iron", chamfer=0.005)
    for sign in (1, -1):
        torso.box((sign * 0.324, -0.357, 1.633), (0.174, 0.155, 0.508), "rust",
                  chamfer=0.028, rotation=(0, sign * -0.16, 0))
        torso.beam((0.482 * sign, 0.006, 1.809), (0.611 * sign, 0.006, 1.809), 0.144, "iron")
        torso.beam((0.375 * sign, 0.314, 1.732), (0.375 * sign, 0.314, 2.08), 0.093, "iron")
        torso.beam((0.375 * sign, 0.314, 2.055), (0.375 * sign, 0.314, 2.114), 0.11, "steel")
        torso.beam((0.375 * sign, 0.314, 2.112), (0.375 * sign, 0.314, 2.119), 0.073, "red")
    torso.box((0, -0.307, 1.263), (0.545, 0.115, 0.147), "plate", chamfer=0.027)
    mount(rig, "torso", torso)

    head = Parts()
    head.box((0, -0.142, 2.182), (0.451, 0.421, 0.436), "iron", chamfer=0.058)
    head.box((0, -0.134, 2.314), (0.461, 0.409, 0.163), "rust", chamfer=0.052)
    head.box((0, -0.363, 2.228), (0.351, 0.058, 0.088), "red", chamfer=0.01)
    head.box((0, -0.385, 2.156), (0.398, 0.095, 0.115), "steel", chamfer=0.019)
    head.box((0, -0.433, 2.141), (0.234, 0.026, 0.060), "plate", chamfer=0.006)
    mount(rig, "head", head)

    for side, sign in (("L", 1), ("R", -1)):
        hip, knee, _ = joints[f"hip_{side}"]
        _, ankle, _ = joints[f"knee_{side}"]
        shoulder, elbow, _ = joints[f"shoulder_{side}"]
        _, wrist, _ = joints[f"elbow_{side}"]

        thigh = Parts()
        thigh.beam(hip, knee, 0.136, "iron", tip=0.122)
        thigh.box((0.32 * sign, -0.045, 0.797), (0.325, 0.282, 0.345), "steel",
                  chamfer=0.042, rotation=(-0.29, 0, 0))
        thigh.box((0.328 * sign, -0.156, 0.815), (0.255, 0.105, 0.246), "rust",
                  chamfer=0.024, rotation=(-0.29, 0, 0))
        mount(rig, f"hip_{side}", thigh)

        shin = Parts()
        shin.beam(knee, ankle, 0.137, "iron", tip=0.125)
        shin.box((0.357 * sign, -0.06, 0.360), (0.295, 0.266, 0.341), "steel",
                 chamfer=0.037, rotation=(0.20, 0, 0))
        shin.box((0.347 * sign, -0.192, 0.545), (0.277, 0.123, 0.181), "plate", chamfer=0.022)
        shin.box((0.367 * sign, -0.177, 0.328), (0.216, 0.063, 0.125), "hazard", chamfer=0.013)
        mount(rig, f"knee_{side}", shin)

        foot = Parts()
        foot.box((0.376 * sign, -0.073, 0.098), (0.367, 0.461, 0.196), "iron", chamfer=0.045)
        foot.box((0.376 * sign, -0.158, 0.185), (0.306, 0.268, 0.103), "steel", chamfer=0.034)
        foot.box((0.376 * sign, -0.285, 0.109), (0.277, 0.061, 0.104), "plate", chamfer=0.015)
        mount(rig, f"ankle_{side}", foot)

        upper = Parts()
        upper.beam(shoulder, elbow, 0.142, "iron", tip=0.136)
        upper.box((0.705 * sign, 0.005, 1.818), (0.473, 0.487, 0.375), "steel", chamfer=0.061)
        upper.box((0.731 * sign, -0.02, 1.962), (0.447, 0.422, 0.191), "rust", chamfer=0.045)
        upper.box((0.725 * sign, -0.238, 1.875), (0.291, 0.07, 0.095), "hazard", chamfer=0.011)
        for y, z in ((-0.135, 2.293), (0.128, 2.235)):
            upper.beam((0.767 * sign, y, 2.015), (0.925 * sign, y, z), 0.067,
                       "plate", tip=0.009, sides=4)
        upper.beam((0.911 * sign, 0.026, 1.902), (1.112 * sign, 0.026, 1.985),
                   0.064, "steel", tip=0.008, sides=4)
        mount(rig, f"shoulder_{side}", upper)

        gauntlet = Parts()
        gauntlet.beam(elbow, wrist, 0.163, "iron", tip=0.150)
        gauntlet.box((0.855 * sign, -0.165, 1.2), (0.343, 0.327, 0.337), "steel",
                     chamfer=0.047, rotation=(-0.41, 0, 0))
        gauntlet.box((0.856 * sign, -0.316, 1.246), (0.271, 0.102, 0.218), "rust",
                     chamfer=0.022, rotation=(-0.41, 0, 0))
        mount(rig, f"elbow_{side}", gauntlet)

        fist = Parts()
        fist.box((0.877 * sign, -0.256, 0.951), (0.377, 0.371, 0.328), "steel", chamfer=0.055)
        fist.box((0.878 * sign, -0.41, 0.959), (0.333, 0.096, 0.241), "iron", chamfer=0.029)
        for i in range(4):
            x = (0.764 + 0.076 * i) * sign
            fist.box((x, -0.456, 0.96), (0.062, 0.044, 0.152), "plate", chamfer=0.008)
        mount(rig, f"wrist_{side}", fist)

    add_clip(rig, "idle", 60, {
        "torso": {15: Pose(angles=(-1.6, 0.5, 0)), 30: Pose((0, 0, 0.019), (-2.5, 0, 0)),
                  45: Pose(angles=(-1.3, -0.5, 0))},
        "head": {30: Pose(angles=(2, 0, 0))},
        "elbow_L": {30: Pose(angles=(-4, 0, 0))},
        "elbow_R": {30: Pose(angles=(-4, 0, 0))},
    })
    walk = {
        "root": {frame: Pose((0, 0, lift), (0, roll, 0))
                 for frame, lift, roll in ((0, 0.022, -1.5), (4, -0.028, -1.7), (9, 0.034, 1.4),
                                            (16, 0.022, 1.5), (20, -0.028, 1.7), (25, 0.034, -1.4),
                                            (32, 0.022, -1.5))},
        "torso": {frame: Pose(angles=(5, 0, yaw))
                  for frame, yaw in ((0, 5), (8, 0), (16, -5), (24, 0), (32, 5))},
    }
    for side, phase in (("L", 0), ("R", 4)):
        for bone, angles in (
            ("hip", (-16, -8, 3, 13, 14, 2, -18, -20)),
            ("knee", (-3, 10, 4, 0, 1, 38, 23, 9)),
            ("ankle", (19, -2, -7, -13, -15, -32, -5, 9)),
            ("shoulder", (16, 12, 1, -10, -14, -8, 0, 8)),
            ("elbow", (-7, -10, -14, -17, -18, -14, -10, -8)),
        ):
            walk[f"{bone}_{side}"] = {frame: Pose(angles=(angles[(i + phase) % 8], 0, 0))
                                       for i, frame in enumerate(range(0, 33, 4))}
    add_clip(rig, "walk", 32, walk)
    ready = {
        "root": Pose((0, 0.074, -0.064)),
        "torso": Pose(angles=(25, -7, 28)),
        "head": Pose(angles=(-15, 4, -24)),
        "shoulder_L": Pose(angles=(-46, 6, -9)),
        "elbow_L": Pose(angles=(-56, 0, -11)),
        "shoulder_R": Pose(angles=(27, -6, -9)),
        "hip_L": Pose(angles=(-17, 0, 0)),
        "hip_R": Pose(angles=(-13, 0, 0)),
        "knee_L": Pose(angles=(26, 0, 0)),
        "knee_R": Pose(angles=(23, 0, 0)),
        "ankle_L": Pose(angles=(-9, 0, 0)),
        "ankle_R": Pose(angles=(-10, 0, 0)),
    }
    windup = {bone: {20: pose, 30: pose} for bone, pose in ready.items()}
    windup["root"][8] = Pose((0, 0.035, -0.022))
    windup["torso"][8] = Pose(angles=(9, 3, 13))
    add_clip(rig, "windup", 30, windup)
    add_clip(rig, "stagger", 22, {
        "root": {4: Pose((0, 0.126, 0.052), (-8, -6, 4)),
                 9: Pose((0, 0.104, 0.04), (-4, 4, -2))},
        "torso": {4: Pose(angles=(-11, 0, -9)), 10: Pose(angles=(6, 0, 4))},
        "head": {5: Pose(angles=(-11, 0, 8)), 11: Pose(angles=(7, 0, 0))},
        "shoulder_L": {5: Pose(angles=(19, -5, -7)), 10: Pose(angles=(8, 0, 4))},
        "shoulder_R": {5: Pose(angles=(13, 3, 11)), 10: Pose(angles=(4, 0, 3))},
    })

    # Glory-Ready dazed stagger loop (40f = 1.67s, loop) — hulking kneel/hunch exposing core & helm
    add_clip(rig, "stagger_glory_ready", 40, {
        "root": {0: Pose((0, 0.08, -0.22), (16, -4, 0)),
                 20: Pose((0, 0.12, -0.28), (22, 5, 0)),
                 40: Pose((0, 0.08, -0.22), (16, -4, 0))},
        "torso": {0: Pose(angles=(24, -6, -5)), 20: Pose(angles=(30, 6, 5)), 40: Pose(angles=(24, -6, -5))},
        "head": {0: Pose(angles=(20, 10, -8)), 20: Pose(angles=(28, -10, 8)), 40: Pose(angles=(20, 10, -8))},
        "shoulder_L": {0: Pose(angles=(32, -16, 18)), 20: Pose(angles=(42, -20, 22)), 40: Pose(angles=(32, -16, 18))},
        "shoulder_R": {0: Pose(angles=(28, 16, -18)), 20: Pose(angles=(38, 20, -22)), 40: Pose(angles=(28, 16, -18))},
        "hip_L": {0: Pose(angles=(-28, 0, 0)), 20: Pose(angles=(-36, 0, 0)), 40: Pose(angles=(-28, 0, 0))},
        "hip_R": {0: Pose(angles=(-24, 0, 0)), 20: Pose(angles=(-32, 0, 0)), 40: Pose(angles=(-24, 0, 0))},
        "knee_L": {0: Pose(angles=(48, 0, 0)), 20: Pose(angles=(60, 0, 0)), 40: Pose(angles=(48, 0, 0))},
        "knee_R": {0: Pose(angles=(44, 0, 0)), 20: Pose(angles=(54, 0, 0)), 40: Pose(angles=(44, 0, 0))},
    })

    # Clean airborne ragdoll tumble (28f = 1.17s, loop)
    add_clip(rig, "ragdoll_tumble", 28, {
        "root": {0: Pose(angles=(0, 0, 0)),
                 7: Pose((0, 0.08, 0.10), (90, -35, 25)),
                 14: Pose((0, 0.0, 0.0), (180, -70, 50)),
                 21: Pose((0, -0.08, -0.06), (270, -105, 75)),
                 28: Pose(angles=(360, -140, 100))},
        "torso": {7: Pose(angles=(-22, 14, -12)), 21: Pose(angles=(20, -14, 12))},
        "head": {7: Pose(angles=(-28, -16, 12)), 21: Pose(angles=(24, 16, -12))},
        "shoulder_L": {7: Pose(angles=(-72, -32, 34)), 21: Pose(angles=(54, -22, 24))},
        "shoulder_R": {7: Pose(angles=(58, 32, -32)), 21: Pose(angles=(-68, 28, -36))},
        "hip_L": {7: Pose(angles=(-42, -16, 0)), 21: Pose(angles=(36, -14, 0))},
        "hip_R": {7: Pose(angles=(38, 16, 0)), 21: Pose(angles=(-44, 14, 0))},
        "knee_L": {7: Pose(angles=(64, 0, 0)), 21: Pose(angles=(24, 0, 0))},
        "knee_R": {7: Pose(angles=(26, 0, 0)), 21: Pose(angles=(66, 0, 0))},
    })

    # Wall impact splat squash (12f = 0.50s)
    add_clip(rig, "ragdoll_wall_splat", 12, {
        "root": {0: Pose((0, 0.0, 0.0), (-16, 0, 0), 1.0),
                 4: Pose((0, 0.34, 0.08), (-78, -6, 5), 0.94),
                 8: Pose((0, 0.40, -0.10), (-86, -8, 6), 0.90),
                 12: Pose((0, 0.42, -0.22), (-90, -8, 6), 0.88)},
        "torso": {4: Pose(angles=(-20, 0, 0)), 12: Pose(angles=(-24, 0, 0))},
        "head": {4: Pose(angles=(-34, -14, 0)), 12: Pose(angles=(-38, -16, 0))},
        "shoulder_L": {4: Pose(angles=(-40, -64, 30)), 12: Pose(angles=(-44, -68, 34))},
        "shoulder_R": {4: Pose(angles=(-40, 64, -30)), 12: Pose(angles=(-44, 68, -34))},
    })

    # Synced Glory Kill Victim Clips (matching player_gauntlets.glb frames!)
    # 6. gk_brute_helm_crusher (26f, impact @ f15)
    add_clip(rig, "gk_brute_helm_crusher", 26, {
        "root": {6: Pose((0, -0.06, -0.36), (22, 0, 0)),
                 15: Pose((0, 0.16, -0.78), (44, 0, 0), 0.88),
                 26: Pose((0, 0.38, -0.96), (86, 0, 0), 0.82)},
        "torso": {6: Pose(angles=(24, 0, 0)), 15: Pose(angles=(46, 0, 0)), 26: Pose(angles=(56, 0, 0))},
        "head": {6: Pose(angles=(12, 0, 0)),
                 15: Pose((0, 0.02, -0.32), (38, 0, 0), 0.35),
                 26: Pose((0, 0.04, -0.38), (44, 0, 0), 0.25)},
        "knee_L": {6: Pose(angles=(72, 0, 0)), 15: Pose(angles=(96, 0, 0)), 26: Pose(angles=(96, 0, 0))},
        "knee_R": {6: Pose(angles=(72, 0, 0)), 15: Pose(angles=(96, 0, 0)), 26: Pose(angles=(96, 0, 0))},
    })

    # 7. gk_brute_arm_breaker (26f, impact @ f15)
    add_clip(rig, "gk_brute_arm_breaker", 26, {
        "root": {6: Pose((0.08, -0.08, -0.18), (12, -16, 18)),
                 15: Pose((-0.18, 0.20, -0.34), (-26, 28, -38)),
                 26: Pose((-0.34, 0.44, -0.86), (-84, 38, -52))},
        "shoulder_L": {6: Pose(angles=(-48, -32, 24)),
                       15: Pose((0.24, -0.10, 0.12), (-118, -72, 58), 0.38),
                       26: Pose((0.26, -0.12, 0.12), (-125, -76, 62), 0.28)},
        "elbow_L": {6: Pose(angles=(42, 0, 0)), 15: Pose(angles=(96, 0, -40)), 26: Pose(angles=(104, 0, -45))},
        "head": {15: Pose(angles=(-36, 32, -26)), 26: Pose(angles=(-48, 38, -32))},
    })

    # 8. gk_brute_core_excision (28f, impact @ f16)
    add_clip(rig, "gk_brute_core_excision", 28, {
        "root": {8: Pose((0, 0.10, -0.16), (18, 0, 0)),
                 12: Pose((0, 0.12, -0.18), (22, 6, -6)),
                 16: Pose((0, 0.30, -0.26), (-42, 0, 0)),
                 28: Pose((0, 0.56, -0.92), (-90, 0, 8))},
        "torso": {8: Pose(angles=(28, 0, 0)), 12: Pose(angles=(32, -10, 8)),
                  16: Pose(angles=(-48, 0, 0)), 28: Pose(angles=(-56, 0, 0))},
        "head": {8: Pose(angles=(24, 0, 0)), 16: Pose(angles=(-54, 0, 0)), 28: Pose(angles=(-62, 14, 0))},
        "shoulder_L": {8: Pose(angles=(36, 24, -18)), 16: Pose(angles=(-62, -48, 34)), 28: Pose(angles=(-76, -54, 38))},
        "shoulder_R": {8: Pose(angles=(36, -24, 18)), 16: Pose(angles=(-62, 48, -34)), 28: Pose(angles=(-76, 54, -38))},
    })

    # 9. gk_brute_uppercut_decap (24f, impact @ f13)
    add_clip(rig, "gk_brute_uppercut_decap", 24, {
        "root": {6: Pose((0, -0.06, -0.22), (16, 0, 0)),
                 13: Pose((0, 0.24, 0.26), (-48, 0, -10)),
                 24: Pose((0, 0.58, -0.88), (-94, 0, -14))},
        "torso": {6: Pose(angles=(18, 0, 0)), 13: Pose(angles=(-44, 0, 0)), 24: Pose(angles=(-52, 0, 0))},
        "head": {6: Pose(angles=(14, 0, 0)),
                 13: Pose((0, 0.18, 0.42), (-118, 20, -18), 0.35),
                 24: Pose((0, 0.26, 0.54), (-135, 28, -24), 0.20)},
        "shoulder_L": {13: Pose(angles=(-74, -40, 32)), 24: Pose(angles=(-86, -46, 36))},
        "shoulder_R": {13: Pose(angles=(-74, 40, -32)), 24: Pose(angles=(-86, 46, -36))},
    })

    pin_enemies.brute(rig)


ASSETS = {"brute": build}
