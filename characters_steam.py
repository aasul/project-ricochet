from characters import SIDES, add_expansion_finishers
from pin_viewmodels import add_player_pins
from player_gauntlets import add_animations, add_steam_finishers
from timing import FINISHERS, LEGACY_FINISHERS, PIN_CLIPS, VIEW_COMBAT
from utils.forms import ring
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def build_viewmodel(name, width, shell, accent, fittings, model):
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
    hx = width + 0.066
    joints["grapple_hatch"] = ((hx, -0.475, -0.091), (hx, -0.52, -0.091), "wrist_L")
    joints.update({bone: (pivot, (pivot[0], pivot[1] - 0.08, pivot[2]), parent)
                   for bone, (pivot, parent, _, _) in fittings.items()})
    rig = armature(f"{name}_rig", joints)

    devices = {bone: Parts() for bone in fittings}
    for side, sign in SIDES:
        x = width * sign
        upper, forearm, hand = Parts(), Parts(), Parts()
        a, b, _ = joints[f"shoulder_{side}"]
        upper.beam(a, b, 0.065, "iron", sides=6)
        upper.box((x, -0.15, -0.24), (0.127, 0.153, 0.10), shell, chamfer=0.023)
        upper.box((x, -0.163, -0.187), (0.068, 0.069, 0.017), accent, chamfer=0.008)
        a, b, _ = joints[f"elbow_{side}"]
        forearm.beam(a, b, 0.058, "iron", sides=6)
        model(side, sign, x, forearm, hand, devices)
        for bone, part in (("shoulder", upper), ("elbow", forearm), ("wrist", hand)):
            mount(rig, f"{bone}_{side}", part)
    for bone, part in devices.items():
        mount(rig, bone, part)
    hatch = Parts()
    hatch.box((hx - 0.022, -0.478, -0.082), (0.052, 0.066, 0.021), shell, chamfer=0.008)
    hatch.box((hx - 0.024, -0.481, -0.067), (0.029, 0.032, 0.012), accent, chamfer=0.004)
    mount(rig, "grapple_hatch", hatch)

    def clip(rig, name, duration, motion):
        impact = impacts.get(name)
        for bone, (_, _, side, engaged) in fittings.items():
            if name == "idle" and bone.startswith("ring_"):
                sign = 1 if side == "L" else -1
                motion[bone] = {i * duration // 4: Pose(angles=(0, i * 90 * sign, 0))
                                for i in range(1, 5)}
            elif impact is None:
                motion[bone] = {duration // 2: Pose(
                    tuple(v * 0.12 for v in engaged.offset),
                    tuple(v * 0.12 for v in engaged.angles), 1 + (engaged.scale - 1) * 0.12)}
            else:
                strength = 0.35 if name == ("punch_right" if side == "L" else "punch_left") else 1
                motion[bone] = {
                    impact - 2: Pose(angles=tuple(v * -0.25 for v in engaged.angles)),
                    impact: Pose(tuple(v * strength for v in engaged.offset),
                                 tuple(v * strength for v in engaged.angles),
                                 1 + (engaged.scale - 1) * strength),
                    impact + 2: engaged if name == "ability_special" else Pose(
                        tuple(v * 0.42 for v in engaged.offset),
                        tuple(v * 0.42 for v in engaged.angles), 1 + (engaged.scale - 1) * 0.42),
                }
        add_clip(rig, name, duration, motion)

    impacts = {key: impact for key, (_, impact) in (LEGACY_FINISHERS | FINISHERS | PIN_CLIPS).items()}
    impacts.update(punch_left=4, punch_right=4, slam_down=11, grapple_fire=5, ability_special=15)
    add_animations(rig, clip)
    clip(rig, "ability_special", VIEW_COMBAT["ability_special"], {
        "view_root": {7: Pose((0, 0.075, 0.085), (-13, 0, 0)),
                      15: Pose((0, -0.18, 0.065), (-7, 0, 0)),
                      20: Pose((0, -0.10, 0.04), (5, 0, 0))},
        "shoulder_L": {7: Pose((0.09, 0.015, 0.15), (-23, 0, 16)),
                       15: Pose((-0.11, -0.33, 0.18), (-9, 0, -15))},
        "shoulder_R": {7: Pose((-0.07, 0.045, 0.04), (-14, 0, -12)),
                       15: Pose((0.12, -0.41, 0.09), (8, 0, 18))},
        "wrist_L": {15: Pose(angles=(-27, 0, 0))},
        "wrist_R": {15: Pose(angles=(-21, 0, 0))},
    })
    add_expansion_finishers(rig, clip)
    add_steam_finishers(rig, clip)
    add_player_pins(rig, clip=clip)


def armored_hand(part, x, style, accent):
    part.box((x, -0.506, -0.172), (0.158, 0.142, 0.116), style, chamfer=0.022)
    for offset in (-0.054, -0.018, 0.018, 0.054):
        part.box((x + offset, -0.572, -0.137), (0.029, 0.036, 0.060), accent, chamfer=0.005)


def bastion():
    def model(side, sign, x, forearm, hand, devices):
        forearm.box((x, -0.35, -0.211), (0.18, 0.20, 0.13), "steel",
                    chamfer=0.029, rotation=(-0.4, 0, 0))
        armored_hand(hand, x, "iron", "plate")
        if side == "L":
            shield = devices["shield_plate"]
            outline = [(0.11, -0.20), (0.20, -0.34), (0.38, -0.33), (0.49, -0.23),
                       (0.48, -0.091), (0.38, -0.028), (0.20, -0.048), (0.12, -0.09)]
            shield.blade(outline, -0.422, -0.478, "steel")
            shield.blade([(0.15, -0.18), (0.23, -0.30), (0.36, -0.28), (0.44, -0.19),
                          (0.43, -0.094), (0.35, -0.065), (0.22, -0.073), (0.16, -0.10)],
                         -0.474, -0.509, "iron")
            shield.box((0.30, -0.528, -0.118), (0.11, 0.071, 0.14), "steel", chamfer=0.016)
            for px in (0.20, 0.40):
                shield.beam((px, -0.514, -0.21), (px, -0.514, -0.09), 0.010, "cyan", sides=4)
                for z in (-0.23, -0.073):
                    shield.beam((px, -0.50, z), (px, -0.531, z), 0.017, "hazard", sides=6)
            wing = devices["buckler_wing_L"]
            wing.blade([(0.46, -0.22), (0.54, -0.17), (0.55, -0.091),
                        (0.48, -0.066), (0.45, -0.11)], -0.428, -0.50, "steel")
            wing.beam((0.49, -0.51, -0.17), (0.52, -0.51, -0.08), 0.011, "cyan", sides=4)
        else:
            piston = devices["piston_R"]
            for px in (x - 0.058, x + 0.058):
                forearm.beam((px, -0.30, -0.16), (px, -0.44, -0.13), 0.032, "iron")
                piston.beam((px, -0.39, -0.14), (px, -0.584, -0.129), 0.024, "plate")
            piston.box((x, -0.61, -0.153), (0.226, 0.086, 0.148), "steel", chamfer=0.019)
            piston.box((x, -0.659, -0.153), (0.165, 0.022, 0.092), "hazard", chamfer=0.012)

    build_viewmodel("char_bastion_shield", 0.30, "steel", "cyan", {
        "shield_plate": ((0.30, -0.42, -0.14), "elbow_L", "L", Pose((0, -0.052, 0.024), (0, 0, -27))),
        "buckler_wing_L": ((0.47, -0.454, -0.12), "shield_plate", "L", Pose(angles=(0, 0, -59))),
        "piston_R": ((-0.30, -0.43, -0.14), "wrist_R", "R", Pose((0, -0.109, 0))),
    }, model)


def vulcan():
    width = 0.275
    fittings = {}
    for side, sign in SIDES:
        x = width * sign
        fittings[f"stake_{side}"] = ((x, -0.48, -0.10), f"elbow_{side}", side, Pose((0, -0.185, 0)))
        fittings[f"vent_{side}"] = ((x, -0.30, -0.092), f"elbow_{side}", side,
                                   Pose((0, 0.033, 0.019), (22, 0, 0)))

    def model(side, sign, x, forearm, hand, devices):
        armored_hand(hand, x, "iron", "rust")
        forearm.beam((x, -0.285, -0.135), (x, -0.542, -0.102), 0.091, "iron", tip=0.081)
        forearm.beam((x, -0.514, -0.102), (x, -0.581, -0.102), 0.082, "steel", tip=0.068)
        for y in (-0.37, -0.41, -0.45, -0.49, -0.53):
            ring(forearm, (x, y, -0.105), 0.075, 0.009, "amber", axis="Y", sides=8)
        for dx in (-0.076, 0.076):
            forearm.beam((x + dx, -0.23, -0.18), (x + dx, -0.488, -0.13),
                         0.023, "rust", tip=0.017, sides=6)
        stake = devices[f"stake_{side}"]
        stake.beam((x, -0.41, -0.102), (x, -0.633, -0.102), 0.043, "rust", sides=6)
        stake.beam((x, -0.629, -0.102), (x, -0.727, -0.102), 0.048, "amber", tip=0.006, sides=4)
        vent = devices[f"vent_{side}"]
        for y in (-0.341, -0.386, -0.431, -0.476):
            vent.box((x, y, -0.030), (0.151, 0.022, 0.034), "steel",
                     chamfer=0.007, rotation=(0.31, 0, 0))
            vent.box((x, y - 0.011, -0.026), (0.109, 0.010, 0.016), "red", chamfer=0.003)

    build_viewmodel("char_vulcan_pilebunker", width, "iron", "amber", fittings, model)


ASSETS = {"char_bastion_shield": bastion, "char_vulcan_pilebunker": vulcan}
