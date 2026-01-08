import pin_enemies

from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def build():
    joints = {
        "root": ((0, 0, 0.62), (0, 0, 0.74), None),
        "torso": ((0, 0, 0.65), (0, 0, 1.00), "root"),
        "head": ((0, -0.065, 0.98), (0, -0.065, 1.16), "torso"),
        "jaw": ((0, -0.156, 1.027), (0, -0.245, 1.008), "head"),
    }
    for side, sign in (("L", 1), ("R", -1)):
        hip = (0.152 * sign, 0.024, 0.59)
        knee = (0.177 * sign, -0.116, 0.34)
        ankle = (0.195 * sign, 0.051, 0.106)
        shoulder = (0.255 * sign, 0.005, 0.873)
        elbow = (0.380 * sign, -0.096, 0.649)
        joints.update({
            f"hip_{side}": (hip, knee, "root"),
            f"knee_{side}": (knee, ankle, f"hip_{side}"),
            f"ankle_{side}": (ankle, (ankle[0], -0.105, 0.065), f"knee_{side}"),
            f"shoulder_{side}": (shoulder, elbow, "torso"),
            f"elbow_{side}": (elbow, (0.414 * sign, -0.23, 0.61), f"shoulder_{side}"),
        })
    rig = armature("swarmer_rig", joints)

    hips = Parts()
    hips.box((0, 0.012, 0.602), (0.374, 0.205, 0.145), "iron", chamfer=0.032)
    hips.box((0, -0.089, 0.604), (0.163, 0.035, 0.091), "rust", chamfer=0.01)
    mount(rig, "root", hips)

    torso = Parts()
    torso.box((0, 0.011, 0.814), (0.455, 0.299, 0.323), "steel", chamfer=0.046)
    torso.box((0, 0.16, 0.827), (0.301, 0.106, 0.233), "rust", chamfer=0.025)
    torso.box((0, -0.142, 0.837), (0.315, 0.038, 0.163), "plate", chamfer=0.012)
    for x in (-0.102, 0, 0.102):
        torso.box((x, -0.163, 0.798), (0.063, 0.013, 0.035), "iron")
    for sign in (1, -1):
        torso.beam((sign * 0.198, 0.004, 0.873), (sign * 0.263, 0.004, 0.873), 0.074, "iron")
        torso.box((sign * 0.115, 0.211, 0.825), (0.059, 0.014, 0.108), "iron")
    mount(rig, "torso", torso)

    head = Parts()
    head.box((0, -0.081, 1.079), (0.316, 0.237, 0.242), "steel", chamfer=0.035)
    head.box((0, -0.209, 1.078), (0.286, 0.046, 0.092), "iron", chamfer=0.011)
    head.box((0, -0.236, 1.074), (0.232, 0.018, 0.049), "red", chamfer=0.006)
    head.box((0, -0.213, 1.141), (0.291, 0.041, 0.033), "rust", chamfer=0.01)
    mount(rig, "head", head)
    jaw = Parts()
    jaw.box((0, -0.219, 1.015), (0.175, 0.037, 0.047), "plate", chamfer=0.009)
    mount(rig, "jaw", jaw)

    for side, sign in (("L", 1), ("R", -1)):
        hip, knee, _ = joints[f"hip_{side}"]
        _, ankle, _ = joints[f"knee_{side}"]
        shoulder, elbow, _ = joints[f"shoulder_{side}"]

        thigh = Parts()
        thigh.beam(hip, knee, 0.066, "iron", tip=0.055, sides=6)
        thigh.box((0.164 * sign, -0.071, 0.468), (0.128, 0.125, 0.212), "rust",
                  chamfer=0.016, rotation=(-0.50, 0, 0))
        mount(rig, f"hip_{side}", thigh)

        shin = Parts()
        shin.beam(knee, ankle, 0.059, "steel", tip=0.043, sides=6)
        shin.box((0.179 * sign, -0.146, 0.341), (0.127, 0.082, 0.103), "plate", chamfer=0.012)
        shin.beam((0.226 * sign, -0.088, 0.329), (0.231 * sign, 0.050, 0.125), 0.022,
                  "iron", sides=6)
        mount(rig, f"knee_{side}", shin)

        foot = Parts()
        foot.box((0.195 * sign, -0.005, 0.053), (0.136, 0.226, 0.106), "iron", chamfer=0.022)
        foot.box((0.195 * sign, -0.055, 0.092), (0.111, 0.112, 0.040), "steel", chamfer=0.014)
        mount(rig, f"ankle_{side}", foot)

        upper = Parts()
        upper.beam(shoulder, elbow, 0.058, "iron", tip=0.047, sides=6)
        upper.box((0.303 * sign, -0.006, 0.852), (0.154, 0.192, 0.158), "rust", chamfer=0.023)
        mount(rig, f"shoulder_{side}", upper)

        blade = Parts()
        blade.box((0.391 * sign, -0.118, 0.642), (0.113, 0.138, 0.107), "steel", chamfer=0.015)
        outline = [(0.337, 0.620), (0.491, 0.435), (0.512, 0.549), (0.441, 0.674)]
        outline = [(x * sign, z) for x, z in outline]
        blade.blade(outline if sign > 0 else outline[::-1], -0.151, -0.208, "plate")
        blade.box((0.403 * sign, -0.204, 0.62), (0.061, 0.017, 0.036), "red", chamfer=0.003)
        mount(rig, f"elbow_{side}", blade)

    add_clip(rig, "idle", 42, {
        "torso": {11: Pose(angles=(2, -1, -2)), 21: Pose((0, 0, -0.013), (4, 0, 0)),
                  32: Pose(angles=(1, 1, 2))},
        "head": {11: Pose(angles=(-3, 0, 4)), 32: Pose(angles=(-2, 0, -4))},
        "elbow_L": {21: Pose(angles=(5, 0, 0))},
        "elbow_R": {21: Pose(angles=(5, 0, 0))},
    })
    run = {
        "root": {0: Pose((0, 0, -0.002)), 4: Pose((0, 0, 0.043)),
                 8: Pose((0, 0, -0.002)), 12: Pose((0, 0, 0.043)), 16: Pose((0, 0, -0.002))},
        "torso": {frame: Pose(angles=(19, 0, yaw))
                  for frame, yaw in zip((0, 4, 8, 12, 16), (5, 0, -5, 0, 5))},
        "head": {0: Pose(angles=(-11, 0, 0)), 16: Pose(angles=(-11, 0, 0))},
    }
    for side, phase in (("L", 0), ("R", 2)):
        for bone, angles in (("hip", (-29, 3, 29, 2)), ("knee", (-7, -10, 9, 59)),
                             ("ankle", (10, 7, -21, -28)), ("shoulder", (29, 0, -28, 0)),
                             ("elbow", (-19, -16, -39, -18))):
            run[f"{bone}_{side}"] = {frame: Pose(angles=(angles[(i + phase) % 4], 0, 0))
                                      for i, frame in enumerate((0, 4, 8, 12, 16))}
    add_clip(rig, "run", 16, run)
    add_clip(rig, "stagger", 16, {
        "root": {3: Pose((0, 0.17, 0.085), (-18, 9, 4)),
                 7: Pose((0, 0.115, 0.015), (-11, -3, 0))},
        "head": {4: Pose(angles=(-13, 5, 0)), 9: Pose(angles=(8, 0, 0))},
        "shoulder_L": {4: Pose(angles=(22, -16, 18))},
        "shoulder_R": {4: Pose(angles=(25, 12, -15))},
        "knee_L": {6: Pose(angles=(18, 0, 0))},
    })
    add_clip(rig, "flail", 24, {
        "root": {6: Pose(angles=(90, 0, 0)), 12: Pose(angles=(180, 0, 0)),
                 18: Pose(angles=(270, 0, 0)), 24: Pose(angles=(360, 0, 0))},
        "hip_L": {6: Pose(angles=(-38, -14, 0)), 18: Pose(angles=(29, -9, 0))},
        "hip_R": {6: Pose(angles=(28, 12, 0)), 18: Pose(angles=(-43, 10, 0))},
        "knee_L": {6: Pose(angles=(56, 0, 0)), 18: Pose(angles=(23, 0, 0))},
        "knee_R": {6: Pose(angles=(16, 0, 0)), 18: Pose(angles=(59, 0, 0))},
        "shoulder_L": {6: Pose(angles=(-52, -13, 14)), 18: Pose(angles=(53, -13, 14))},
        "shoulder_R": {6: Pose(angles=(47, 13, -14)), 18: Pose(angles=(-54, 13, -14))},
    })

    # Glory-Ready dazed stagger loop (32f = 1.33s, loop)
    add_clip(rig, "stagger_glory_ready", 32, {
        "root": {0: Pose((0, 0.04, -0.10), (14, -6, 0)),
                 16: Pose((0, 0.06, -0.14), (20, 7, 0)),
                 32: Pose((0, 0.04, -0.10), (14, -6, 0))},
        "torso": {0: Pose(angles=(22, -8, -6)), 16: Pose(angles=(28, 8, 6)), 32: Pose(angles=(22, -8, -6))},
        "head": {0: Pose(angles=(18, 12, -10)), 16: Pose(angles=(26, -12, 10)), 32: Pose(angles=(18, 12, -10))},
        "shoulder_L": {0: Pose(angles=(36, -18, 22)), 16: Pose(angles=(48, -24, 28)), 32: Pose(angles=(36, -18, 22))},
        "shoulder_R": {0: Pose(angles=(32, 18, -22)), 16: Pose(angles=(44, 24, -28)), 32: Pose(angles=(32, 18, -22))},
        "hip_L": {0: Pose(angles=(-26, 0, 0)), 16: Pose(angles=(-32, 0, 0)), 32: Pose(angles=(-26, 0, 0))},
        "hip_R": {0: Pose(angles=(-22, 0, 0)), 16: Pose(angles=(-28, 0, 0)), 32: Pose(angles=(-22, 0, 0))},
        "knee_L": {0: Pose(angles=(44, 0, 0)), 16: Pose(angles=(54, 0, 0)), 32: Pose(angles=(44, 0, 0))},
        "knee_R": {0: Pose(angles=(40, 0, 0)), 16: Pose(angles=(50, 0, 0)), 32: Pose(angles=(40, 0, 0))},
    })

    # Clean multi-axis airborne ragdoll tumble (24f = 1.00s, loop)
    add_clip(rig, "ragdoll_tumble", 24, {
        "root": {0: Pose(angles=(0, 0, 0)),
                 6: Pose((0, 0.05, 0.06), (90, 45, 30)),
                 12: Pose((0, 0.0, 0.0), (180, 90, 60)),
                 18: Pose((0, -0.05, -0.04), (270, 135, 90)),
                 24: Pose(angles=(360, 180, 120))},
        "torso": {6: Pose(angles=(-28, 18, -14)), 18: Pose(angles=(24, -18, 16))},
        "head": {6: Pose(angles=(-34, -22, 18)), 18: Pose(angles=(30, 20, -18))},
        "shoulder_L": {6: Pose(angles=(-85, -35, 42)), 18: Pose(angles=(65, -25, 28))},
        "shoulder_R": {6: Pose(angles=(70, 35, -38)), 18: Pose(angles=(-80, 30, -44))},
        "elbow_L": {6: Pose(angles=(-45, 0, 0)), 18: Pose(angles=(-20, 0, 0))},
        "elbow_R": {6: Pose(angles=(-25, 0, 0)), 18: Pose(angles=(-55, 0, 0))},
        "hip_L": {6: Pose(angles=(-52, -20, 0)), 18: Pose(angles=(42, -16, 0))},
        "hip_R": {6: Pose(angles=(44, 22, 0)), 18: Pose(angles=(-56, 18, 0))},
        "knee_L": {6: Pose(angles=(72, 0, 0)), 18: Pose(angles=(28, 0, 0))},
        "knee_R": {6: Pose(angles=(32, 0, 0)), 18: Pose(angles=(76, 0, 0))},
    })

    # Wall impact splat squash (10f = 0.42s)
    add_clip(rig, "ragdoll_wall_splat", 10, {
        "root": {0: Pose((0, 0.0, 0.0), (-20, 0, 0), 1.0),
                 3: Pose((0, 0.22, 0.05), (-82, 8, -6), 0.92),
                 7: Pose((0, 0.26, -0.08), (-88, 10, -8), 0.88),
                 10: Pose((0, 0.26, -0.14), (-90, 10, -8), 0.86)},
        "torso": {3: Pose(angles=(-24, 0, 0)), 10: Pose(angles=(-28, 0, 0))},
        "head": {3: Pose(angles=(-38, 16, 0)), 10: Pose(angles=(-42, 18, 0))},
        "shoulder_L": {3: Pose(angles=(-45, -72, 35)), 10: Pose(angles=(-50, -76, 38))},
        "shoulder_R": {3: Pose(angles=(-45, 72, -35)), 10: Pose(angles=(-50, 76, -38))},
        "hip_L": {3: Pose(angles=(-24, -38, 0)), 10: Pose(angles=(-26, -42, 0))},
        "hip_R": {3: Pose(angles=(-24, 38, 0)), 10: Pose(angles=(-26, 42, 0))},
    })

    # Synced Glory Kill Victim Clips (matching player_gauntlets.glb frames!)
    # 1. gk_swarmer_jaw_rip (20f, impact @ f11)
    add_clip(rig, "gk_swarmer_jaw_rip", 20, {
        "root": {4: Pose((0, -0.08, -0.04), (10, 0, 0)),
                 11: Pose((0, 0.18, -0.10), (-32, 8, -6)),
                 20: Pose((0, 0.34, -0.46), (-86, 12, -10))},
        "torso": {4: Pose(angles=(14, 0, 0)), 11: Pose(angles=(-36, 0, 0)), 20: Pose(angles=(-44, 0, 0))},
        "head": {4: Pose(angles=(12, 0, 0)), 11: Pose((0, 0.08, 0.16), (-85, 22, -18), 0.72),
                 20: Pose((0, 0.12, 0.22), (-110, 30, -24), 0.45)},
        "shoulder_L": {4: Pose(angles=(42, -28, 22)), 11: Pose(angles=(-68, -44, 35)), 20: Pose(angles=(-80, -52, 40))},
        "shoulder_R": {4: Pose(angles=(42, 28, -22)), 11: Pose(angles=(-68, 44, -35)), 20: Pose(angles=(-80, 52, -40))},
    })

    # 2. gk_swarmer_spine_snap (22f, impact @ f12)
    add_clip(rig, "gk_swarmer_spine_snap", 22, {
        "root": {5: Pose((0, -0.14, 0.04), (14, 0, 0)),
                 12: Pose((0, 0.10, -0.14), (-52, 0, 6)),
                 22: Pose((0, 0.28, -0.48), (-94, 0, 10))},
        "torso": {5: Pose(angles=(24, 0, 0)), 12: Pose(angles=(-82, 0, 0)), 22: Pose(angles=(-95, 0, 0))},
        "head": {5: Pose(angles=(16, 0, 0)), 12: Pose(angles=(-64, 14, 0)), 22: Pose(angles=(-78, 18, 0))},
        "hip_L": {12: Pose(angles=(48, -14, 0)), 22: Pose(angles=(64, -18, 0))},
        "hip_R": {12: Pose(angles=(48, 14, 0)), 22: Pose(angles=(64, 18, 0))},
    })

    # 3. gk_swarmer_piston_curb (20f, impact @ f11)
    add_clip(rig, "gk_swarmer_piston_curb", 20, {
        "root": {4: Pose((0, -0.06, -0.24), (32, 0, 0)),
                 11: Pose((0, 0.08, -0.52), (82, 0, 0), 0.82),
                 20: Pose((0, 0.12, -0.56), (88, 0, 0), 0.72)},
        "head": {4: Pose(angles=(20, 0, 0)), 11: Pose((0, 0, -0.18), (64, 0, 0), 0.35),
                 20: Pose((0, 0, -0.22), (70, 0, 0), 0.25)},
        "knee_L": {4: Pose(angles=(74, 0, 0)), 11: Pose(angles=(96, 0, 0)), 20: Pose(angles=(96, 0, 0))},
        "knee_R": {4: Pose(angles=(74, 0, 0)), 11: Pose(angles=(96, 0, 0)), 20: Pose(angles=(96, 0, 0))},
    })

    # 4. gk_swarmer_arm_beatdown (24f, impact @ f15)
    add_clip(rig, "gk_swarmer_arm_beatdown", 24, {
        "root": {7: Pose((0.12, 0.04, -0.06), (8, -22, 26)),
                 15: Pose((-0.24, 0.22, -0.18), (-34, 38, -56)),
                 24: Pose((-0.34, 0.38, -0.50), (-82, 54, -74))},
        "shoulder_L": {7: Pose((0.18, -0.08, 0.04), (-92, -60, 48), 0.45),
                       15: Pose((0.20, -0.08, 0.04), (-95, -64, 52), 0.30),
                       24: Pose((0.20, -0.08, 0.04), (-95, -64, 52), 0.25)},
        "head": {7: Pose(angles=(14, -28, 18)), 15: Pose(angles=(-42, 68, -46)), 24: Pose(angles=(-52, 74, -54))},
    })

    # 5. gk_swarmer_clap_crush (18f, impact @ f10)
    add_clip(rig, "gk_swarmer_clap_crush", 18, {
        "root": {5: Pose((0, -0.04, 0.02), (6, 0, 0)),
                 10: Pose((0, 0.10, -0.14), (-18, 0, 0), 0.72),
                 18: Pose((0, 0.20, -0.50), (-84, 0, 0), 0.58)},
        "torso": {10: Pose(angles=(0, 0, 0), scale=0.68), 18: Pose(angles=(-22, 0, 0), scale=0.58)},
        "head": {10: Pose((0, 0, -0.12), (-25, 0, 0), 0.25), 18: Pose((0, 0, -0.14), (-30, 0, 0), 0.20)},
        "shoulder_L": {10: Pose((-0.14, 0, 0), (16, 48, -32)), 18: Pose((-0.14, 0, 0), (20, 52, -36))},
        "shoulder_R": {10: Pose((0.14, 0, 0), (16, -48, 32)), 18: Pose((0.14, 0, 0), (20, -52, 36))},
    })

    pin_enemies.swarmer(rig)


ASSETS = {"swarmer": build}
