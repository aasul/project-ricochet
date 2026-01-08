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

