from characters_steam import SIDES, armored_hand, build_viewmodel
from utils.forms import ring, side_blade
from utils.rigging import Pose


def lances():
    width = 0.26

    def model(side, sign, x, forearm, hand, devices):
        armored_hand(hand, x, "steel", "plate")
        forearm.beam((x, -0.24, -0.19), (x, -0.49, -0.102), 0.065, "obsidian", tip=0.061)
        forearm.beam((x, -0.453, -0.102), (x, -0.56, -0.102), 0.055, "steel", tip=0.039)
        for dx in (-0.050, 0.050):
            forearm.beam((x + dx, -0.29, -0.14), (x + dx, -0.49, -0.093),
                         0.014, "plate", sides=4)
        ring(forearm, (x, -0.554, -0.102), 0.035, 0.006, "cyan", axis="Y", sides=8)
        lance = devices[f"lance_{side}"]
        lance.beam((x, -0.411, -0.102), (x, -0.61, -0.102), 0.026, "steel", sides=6)
        lance.beam((x, -0.606, -0.102), (x, -0.758, -0.102), 0.039, "plate", tip=0.002, sides=4)
        side_blade(lance, x, [(-0.615, -0.12), (-0.704, -0.102),
                               (-0.615, -0.086)], 0.045, "cyan")

    build_viewmodel("mod_pilebunker_lances", width, "obsidian", "cyan", {
        f"lance_{side}": ((width * sign, -0.46, -0.102), f"elbow_{side}", side, Pose((0, -0.14, 0)))
        for side, sign in SIDES
    }, model)


def gravity():
    width = 0.285
    fittings = {}
    for side, sign in SIDES:
        at = (width * sign, -0.545, -0.138)
        fittings[f"ring_{side}"] = (at, f"wrist_{side}", side,
                                     Pose(angles=(0, 117 * sign, 13 * sign), scale=1.12))
        fittings[f"emitter_{side}"] = (at, f"wrist_{side}", side, Pose((0, -0.048, 0.012), scale=1.17))

    def model(side, sign, x, forearm, hand, devices):
        forearm.box((x, -0.35, -0.19), (0.15, 0.184, 0.122), "obsidian",
                    chamfer=0.027, rotation=(-0.33, 0, 0))
        forearm.beam((x, -0.27, -0.126), (x, -0.424, -0.078), 0.018, "violet", sides=6)
        hand.box((x, -0.493, -0.164), (0.155, 0.108, 0.081), "obsidian", chamfer=0.018)
        for i, length in enumerate((0.069, 0.087, 0.090, 0.072)):
            px = x + sign * (i - 1.5) * 0.036
            hand.beam((px, -0.536, -0.16), (px, -0.536 - length, -0.187),
                      0.019, "steel", tip=0.014, sides=6)
            hand.box((px, -0.537 - length, -0.182), (0.027, 0.025, 0.031), "plate", chamfer=0.005)
        hand.beam((x - sign * 0.066, -0.49, -0.16), (x - sign * 0.108, -0.54, -0.13),
                  0.020, "steel", sides=6)
        gyro = devices[f"ring_{side}"]
        ring(gyro, (x, -0.545, -0.138), 0.113, 0.010, "violet", axis="Y", sides=10)
        for dx in (-0.112, 0.112):
            gyro.box((x + dx, -0.545, -0.138), (0.034, 0.035, 0.048), "cyan", chamfer=0.008)
        emitter = devices[f"emitter_{side}"]
        emitter.beam((x, -0.527, -0.137), (x, -0.567, -0.137), 0.069, "steel", tip=0.058)
        ring(emitter, (x, -0.572, -0.137), 0.044, 0.009, "cyan", axis="Y", sides=8)
        emitter.beam((x, -0.557, -0.137), (x, -0.585, -0.137), 0.024, "violet", sides=6)

    build_viewmodel("mod_gravity_palms", width, "obsidian", "violet", fittings, model)


def arc_knuckles():
    width = 0.29
    fittings = {}
    for side, sign in SIDES:
        x = width * sign
        fittings[f"coil_{side}"] = ((x, -0.495, -0.106), f"wrist_{side}", side,
                                     Pose((0, -0.035, 0), (0, 26 * sign, 0)))
        fittings[f"arc_tip_{side}"] = ((x, -0.625, -0.11), f"coil_{side}", side,
                                        Pose((0, -0.011, 0.012), scale=1.28))

    def model(side, sign, x, forearm, hand, devices):
        forearm.box((x, -0.347, -0.204), (0.18, 0.19, 0.128), "obsidian",
                    chamfer=0.024, rotation=(-0.37, 0, 0))
        for dx in (-0.054, 0.054):
            forearm.beam((x + dx, -0.267, -0.141), (x + dx, -0.425, -0.092),
                         0.024, "copper", tip=0.014)
        armored_hand(hand, x, "obsidian", "gold")
        coil = devices[f"coil_{side}"]
        tip = devices[f"arc_tip_{side}"]
        for dx in (-0.061, 0.061):
            px = x + dx
            coil.beam((px, -0.438, -0.105), (px, -0.617, -0.105), 0.028, "obsidian", sides=6)
            for y in (-0.474, -0.504, -0.534, -0.564, -0.594):
                ring(coil, (px, y, -0.105), 0.036, 0.007, "copper", axis="Y", sides=8)
            tip.beam((px, -0.604, -0.105), (px, -0.658, -0.103), 0.024, "gold", tip=0.012)
        nodes = [(x - 0.059, -0.657, -0.103), (x - 0.019, -0.672, -0.077),
                 (x + 0.005, -0.684, -0.116), (x + 0.059, -0.657, -0.103)]
        for a, b in zip(nodes, nodes[1:]):
            tip.beam(a, b, 0.007, "cyan", sides=4)

    build_viewmodel("mod_arc_knuckles", width, "obsidian", "copper", fittings, model)


ASSETS = {
    "mod_pilebunker_lances": lances, "mod_gravity_palms": gravity, "mod_arc_knuckles": arc_knuckles,
}
