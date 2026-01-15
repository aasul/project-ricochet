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


