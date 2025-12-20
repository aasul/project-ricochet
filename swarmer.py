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

