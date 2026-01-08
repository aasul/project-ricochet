from math import cos, sin, tau

import pin_enemies

from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def build():
    center = (0, 0, 0.54)
    rig = armature("volatile_orb_rig", {
        "hover": (center, (0, 0, 0.77), None),
        "core": ((0, -0.447, 0.56), (0, -0.57, 0.56), "hover"),
        "core_flash": ((0, -0.514, 0.56), (0, -0.57, 0.56), "core"),
        "root": (center, (0, 0, 0.77), None),
        "gyro": ((0, -0.346, 0.56), (0, -0.48, 0.56), "hover"),
        "gyro_L": ((0.17, -0.346, 0.56), (0.17, -0.48, 0.56), "gyro"),
        "gyro_R": ((-0.17, -0.346, 0.56), (-0.17, -0.48, 0.56), "gyro"),
    })

    shell = Parts()
    shell.shell(center, ((-0.45, 0.20), (-0.34, 0.35), (-0.15, 0.46),
                         (0.15, 0.46), (0.35, 0.35), (0.45, 0.21)), "steel")
    shell.shell(center, ((-0.155, 0.461), (-0.079, 0.478), (0.095, 0.478),
                         (0.158, 0.461)), "hazard")
    shell.shell(center, ((0.376, 0.280), (0.456, 0.219), (0.484, 0.146)), "rust")
    shell.shell(center, ((-0.470, 0.174), (-0.424, 0.232)), "iron")

    shell.beam((0, -0.326, 0.56), (0, -0.473, 0.56), 0.283, "iron", tip=0.261)
    shell.beam((0, -0.477, 0.56), (0, -0.489, 0.56), 0.225, "plate")
    shell.beam((0, -0.489, 0.56), (0, -0.495, 0.56), 0.201, "iron")
    for x in (-0.135, 0.135):
        for z in (0.415, 0.705):
            shell.box((x, -0.497, z), (0.042, 0.023, 0.028), "steel", chamfer=0.004)
    for sign in (1, -1):
        shell.box((sign * 0.364, 0.087, 0.493), (0.184, 0.245, 0.240), "iron", chamfer=0.034)
        shell.beam((sign * 0.389, 0.104, 0.491), (sign * 0.518, 0.199, 0.406), 0.124,
                   "rust", tip=0.099, sides=6)
        shell.beam((sign * 0.504, 0.189, 0.415), (sign * 0.547, 0.220, 0.387), 0.112,
                   "steel", sides=6)
        shell.beam((sign * 0.547, 0.220, 0.387), (sign * 0.555, 0.226, 0.381), 0.073,
                   "iron", sides=6)
        shell.beam((sign * 0.555, 0.226, 0.381), (sign * 0.558, 0.228, 0.379), 0.047,
                   "amber", sides=6)
    shell.box((0, 0.415, 0.568), (0.247, 0.049, 0.162), "iron", chamfer=0.013)
    shell.box((0, 0.441, 0.574), (0.165, 0.015, 0.055), "red", chamfer=0.004)
    mount(rig, "hover", shell)

    core = Parts()
    core.beam((0, -0.462, 0.56), (0, -0.532, 0.56), 0.165, "rust")
    core.beam((0, -0.528, 0.56), (0, -0.570, 0.56), 0.149, "amber", tip=0.125)
    core.box((0, -0.573, 0.56), (0.099, 0.012, 0.097), "amber", chamfer=0.009)
    mount(rig, "core", core)
    pin_enemies.mount_flash(rig, "core_flash", "amber")

    # The split ring stows inside the original core collar.
    for side, start in (("L", -3), ("R", 3)):
        ring = Parts()
        for i in range(start, start + 6):
            for y, radius, width, style in ((-0.356, 0.227, 0.018, "steel"),
                                             (-0.371, 0.204, 0.010, "cyan")):
                a, b = (i + 0.05) * tau / 12, (i + 0.95) * tau / 12
                ring.beam((radius * cos(a), y, 0.56 + radius * sin(a)),
                          (radius * cos(b), y, 0.56 + radius * sin(b)), width, style, sides=6)
        mount(rig, f"gyro_{side}", ring)

    add_clip(rig, "hover_idle", 96, {
        "hover": {24: Pose((0, 0, 0.065), (0, 0, 90)),
                  48: Pose((0, 0, 0.012), (0, 0, 180)),
                  72: Pose((0, 0, 0.081), (0, 0, 270)),
                  96: Pose(angles=(0, 0, 360))},
        "core": {24: Pose(scale=1.045), 72: Pose(scale=1.045)},
    })
    add_clip(rig, "pulse_critical", 20, {
        "hover": {3: Pose((0, 0, 0.022), scale=1.07), 6: Pose(scale=0.98),
                  9: Pose((0, 0, 0.030), scale=1.09), 11: Pose(scale=0.97),
                  14: Pose((0, 0, 0.043), scale=1.12), 16: Pose(scale=0.96),
                  20: Pose((0, 0, 0.058), scale=1.21)},
        "core": {3: Pose((0, -0.015, 0), scale=1.16), 6: Pose(scale=0.96),
                 9: Pose((0, -0.020, 0), scale=1.22), 11: Pose(scale=0.94),
                 14: Pose((0, -0.027, 0), scale=1.30), 16: Pose(scale=0.92),
                 20: Pose((0, -0.048, 0), scale=1.49)},
    })

    # Glory-Ready sputtering critical stagger loop (24f = 1.00s, loop)
    add_clip(rig, "stagger_glory_ready", 24, {
        "hover": {0: Pose((0, 0, -0.04), (12, -10, 0), 1.04),
                  6: Pose((0.04, 0, 0.02), (-14, 12, 18), 0.96),
                  12: Pose((-0.04, 0, -0.05), (16, -12, -16), 1.08),
                  18: Pose((0.03, 0, 0.01), (-10, 14, 12), 0.95),
                  24: Pose((0, 0, -0.04), (12, -10, 0), 1.04)},
        "core": {0: Pose((0, -0.03, 0), scale=1.22),
                 12: Pose((0, -0.06, 0), scale=1.46),
                 24: Pose((0, -0.03, 0), scale=1.22)},
    })

    # Airborne ragdoll tumble (20f = 0.83s, loop)
    add_clip(rig, "ragdoll_tumble", 20, {
        "hover": {0: Pose(angles=(0, 0, 0)),
                  5: Pose(angles=(90, 60, 45)),
                  10: Pose(angles=(180, 120, 90)),
                  15: Pose(angles=(270, 180, 135)),
                  20: Pose(angles=(360, 240, 180))},
        "core": {10: Pose((0, -0.04, 0), scale=1.28)},
    })

    # Wall impact splat squash (8f = 0.33s)
    add_clip(rig, "ragdoll_wall_splat", 8, {
        "hover": {0: Pose(scale=1.0), 3: Pose((0, 0.16, 0), (-20, 0, 0), 0.80),
                  8: Pose((0, 0.18, 0), (-24, 0, 0), 0.76)},
        "core": {3: Pose((0, -0.08, 0), scale=1.45), 8: Pose((0, -0.09, 0), scale=1.55)},
    })

    # 10. Synced Glory Kill Victim Clip: gk_orb_core_shove (19f = 0.79s, impact @ f11)
    add_clip(rig, "gk_orb_core_shove", 19, {
        "hover": {5: Pose((0, -0.18, 0.02), (8, -12, 0), 0.94),
                  9: Pose((0, -0.22, 0.04), (14, 14, 0), 0.88),
                  11: Pose((0, 0.28, 0.06), (-28, 0, 18), 1.18),
                  19: Pose((0, 0.44, 0.08), (-36, 0, 36), 1.12)},
        "core": {5: Pose((0, 0.04, 0), scale=0.88),
                 9: Pose((0, 0.08, 0), scale=0.75),
                 11: Pose((0, -0.09, 0), scale=1.55),
                 19: Pose((0, -0.08, 0), scale=1.42)},
    })

    pin_enemies.orb(rig)


ASSETS = {"volatile_orb": build}
