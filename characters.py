from pin_viewmodels import add_player_pins
from player_gauntlets import add_animations, add_steam_finishers
from timing import FINISHERS, LEGACY_FINISHERS, STEAM_FINISHERS, VIEW_COMBAT
from utils.forms import octahedron, ring, side_blade
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount

SIDES = (("L", 1), ("R", -1))


def reaper(x, sign, upper, forearm, fist, blade):
    upper.box((x, -0.15, -0.243), (0.106, 0.188, 0.094), "obsidian", chamfer=0.025)
    forearm.box((x, -0.332, -0.211), (0.132, 0.222, 0.103), "obsidian",
                chamfer=0.025, rotation=(-0.4, 0, 0))
    forearm.box((x, -0.336, -0.154), (0.099, 0.19, 0.029), "crimson",
                chamfer=0.015, rotation=(-0.4, 0, 0))
    fist.box((x, -0.505, -0.164), (0.128, 0.145, 0.100), "obsidian", chamfer=0.026)
    fist.box((x, -0.56, -0.117), (0.125, 0.059, 0.038), "crimson", chamfer=0.009)
    for i in range(4):
        px = x + (i - 1.5) * 0.029
        fist.box((px, -0.579, -0.15), (0.023, 0.027, 0.054),
                 "viscera" if i < 3 else "plate", chamfer=0.004)
    for offset, length in ((0.034, 0.076), (-0.032, 0.028)):
        px = x + sign * offset
        front = -0.59 - length
        forearm.beam((px, -0.257, -0.136), (px, -0.435, -0.097),
                     0.021, "iron", tip=0.017, sides=6)
        side_blade(blade, px, [(-0.300, -0.133), (-0.442, -0.124),
                              (front, -0.095), (front + 0.06, -0.056),
                              (-0.483, -0.069), (-0.324, -0.104)], 0.024, "obsidian")
        side_blade(blade, px, [(front, -0.095), (front + 0.064, -0.058),
                              (-0.492, -0.072), (-0.409, -0.096)], 0.012, "plate")
        for y in (-0.48, -0.44, -0.40, -0.36):
            z = -0.081 + (y + 0.48) * -0.28
            side_blade(blade, px, [(y - 0.025, z - 0.014), (y + 0.016, z - 0.012),
                                  (y + 0.012, z + 0.021)], 0.018, "crimson")


def volt(x, sign, upper, forearm, fist, coil):
    upper.box((x, -0.149, -0.249), (0.113, 0.169, 0.088), "steel", chamfer=0.018)
    for offset in (-0.070, 0.070):
        px = x + offset
        forearm.beam((px, -0.254, -0.247), (px, -0.444, -0.159), 0.031, "plate", tip=0.022)
        forearm.beam((px, -0.272, -0.222), (px, -0.441, -0.137), 0.010, "cyan", sides=4)
    forearm.box((x, -0.348, -0.192), (0.117, 0.158, 0.073), "steel",
                chamfer=0.025, rotation=(-0.43, 0, 0))
    for y, z, r in ((-0.308, -0.199, 0.088), (-0.346, -0.181, 0.096),
                    (-0.384, -0.164, 0.087)):
        ring(coil, (x, y, z), r, 0.009, "cyan", axis="Y", sides=8)
    fist.box((x, -0.499, -0.171), (0.138, 0.126, 0.087), "steel", chamfer=0.019)
    for i in range(4):
        fist.box((x + (i - 1.5) * 0.032, -0.567, -0.165), (0.027, 0.040, 0.049),
                 "plate", chamfer=0.006)
    px = x + sign * 0.056
    fist.beam((px, -0.433, -0.103), (px, -0.56, -0.103), 0.036, "obsidian", sides=8)
    ring(fist, (px, -0.566, -0.103), 0.028, 0.006, "cyan", axis="Y", sides=8)
    fist.beam((px, -0.54, -0.103), (px, -0.559, -0.103), 0.018, "cyan", sides=6)


def colossus(x, sign, upper, forearm, fist, piston):
    upper.box((x, -0.149, -0.252), (0.207, 0.182, 0.145), "steel", chamfer=0.027)
    upper.box((x, -0.17, -0.173), (0.155, 0.118, 0.033), "hazard", chamfer=0.01)
    forearm.box((x, -0.328, -0.219), (0.243, 0.218, 0.157), "iron",
                chamfer=0.033, rotation=(-0.36, 0, 0))
    for offset in (-0.092, 0.092):
        px = x + offset
        forearm.beam((px, -0.24, -0.22), (px, -0.394, -0.166), 0.038, "hazard", sides=6)
        piston.beam((px, -0.34, -0.19), (px, -0.558, -0.145), 0.023, "plate", sides=6)
    fist.box((x, -0.49, -0.17), (0.245, 0.155, 0.161), "steel", chamfer=0.032)
    fist.box((x, -0.476, -0.084), (0.158, 0.112, 0.028), "iron", chamfer=0.019)
    octahedron(fist, (x, -0.476, -0.067), 0.072, -0.021, 0.041, "amber")
    piston.box((x, -0.568, -0.158), (0.265, 0.094, 0.181), "steel", chamfer=0.018)
    piston.box((x, -0.619, -0.158), (0.252, 0.023, 0.152), "hazard", chamfer=0.015)
    piston.box((x, -0.634, -0.16), (0.12, 0.018, 0.087), "iron", chamfer=0.009)
    for offset in (-0.09, 0.09):
        piston.box((x + offset, -0.635, -0.159), (0.046, 0.015, 0.088),
                   "plate", chamfer=0.007)


def build(name, mechanism, width, shell, accent, model):
    joints = {"view_root": ((0, 0, 0), (0, -0.13, 0), None)}
    for side, sign in SIDES:
        x = width * sign
        shoulder, elbow = (x * 0.86, -0.045, -0.29), (x, -0.245, -0.265)
        wrist = (x, -0.455, -0.175)
        joints.update({
            f"shoulder_{side}": (shoulder, elbow, "view_root"),
            f"elbow_{side}": (elbow, wrist, f"shoulder_{side}"),
            f"wrist_{side}": (wrist, (x, -0.61, -0.15), f"elbow_{side}"),
        })
        parent = "wrist" if mechanism == "piston" else "elbow"
        joints[f"{mechanism}_{side}"] = ((x, -0.398, -0.163), (x, -0.53, -0.163),
                                         f"{parent}_{side}")
    hx = width + 0.066
    joints["grapple_hatch"] = ((hx, -0.475, -0.091), (hx, -0.52, -0.091), "wrist_L")
    rig = armature(f"{name}_rig", joints)

    for side, sign in SIDES:
        upper, forearm, fist, device = Parts(), Parts(), Parts(), Parts()
        shoulder, elbow, _ = joints[f"shoulder_{side}"]
        _, wrist, _ = joints[f"elbow_{side}"]
        upper.beam(shoulder, elbow, width * 0.20, "iron", sides=6)
        forearm.beam(elbow, wrist, width * 0.16, "iron", sides=6)
        model(width * sign, sign, upper, forearm, fist, device)
        for bone, parts in (("shoulder", upper), ("elbow", forearm), ("wrist", fist),
                            (mechanism, device)):
            mount(rig, f"{bone}_{side}", parts)
    hatch = Parts()
    hatch.box((hx - 0.022, -0.478, -0.082), (0.052, 0.066, 0.021), shell, chamfer=0.008)
    hatch.box((hx - 0.024, -0.481, -0.067), (0.029, 0.032, 0.012), accent, chamfer=0.004)
    mount(rig, "grapple_hatch", hatch)
    animate(rig, mechanism)


def device_pose(mechanism, force):
    if mechanism == "blade":
        return Pose((0, -0.165 * force, 0.034 * force))
    if mechanism == "coil":
        return Pose(angles=(0, 32 * force, 0), scale=1 + 0.18 * force)
    return Pose((0, -0.102 * force, 0.012 * force))


