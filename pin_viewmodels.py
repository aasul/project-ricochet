from dataclasses import dataclass, replace

from timing import PIN_CLIPS
from utils.rigging import Pose, add_clip


@dataclass(frozen=True)
class Arm:
    # Shoulder displacement uses centerline-inward X. The other values describe the arm silhouette.
    inward: float
    reach: float
    lift: float
    pitch: float
    bend: float
    roll: float
    engage: float = 0


SWARMER_GUARD = Arm(0.10, -0.11, 0.11, -16, -24, 22, 0.16)
STALKER_GUARD = Arm(0.04, -0.13, 0.12, -16, -16, 30, 0.20)
BRUTE_GUARD = Arm(0.08, -0.13, 0.14, -18, -29, 24, 0.30)
ORB_GUARD = Arm(0.12, -0.09, 0.045, -7, -21, 18, 0.18)
SIPHON_GUARD = Arm(0.04, -0.10, 0.11, -21, -21, 16, 0.23)
SHIELD_GUARD = Arm(0.15, -0.13, 0.13, -19, -23, 16, 0.22)
MORTAR_GUARD = Arm(0.09, -0.17, 0.12, -21, -17, 22, 0.24)
HANDS_DOWN = Arm(0, 0, 0, 0, 0, 0)

# Each beat poses the camera-relative root, then the left and right arms.
# A shared Arm value makes bilateral contact, while two values create a lead and follow.
def beat(frame, root, left, right=None):
    return frame, root, left, left if right is None else right


def view_beats():
    sg, st, bg, og, si = SWARMER_GUARD, STALKER_GUARD, BRUTE_GUARD, ORB_GUARD, SIPHON_GUARD
    return {
        "pin_swarmer_loop": (
            beat(0, Pose(), sg),
            beat(3, Pose((0, -0.035, 0.024), (-3, 0, -4)), replace(sg, reach=-0.26), sg),
            beat(6, Pose((0.032, 0.075, -0.046), (12, 5, 7)),
                 Arm(0.17, 0.035, 0.19, -29, -39, 36, 0.45), sg),
            beat(10, Pose((0.01, -0.075, 0.025), (-5, 0, 2)),
                 Arm(0.12, -0.23, 0.10, -14, 5, 15, 0.34)),
            beat(14, Pose((-0.03, 0.062, -0.031), (10, -4, -8)),
                 sg, Arm(0.19, 0.03, 0.15, -24, -40, 38, 0.43)),
            beat(20, Pose(), sg),
        ),
        "pin_swarmer_smash": (
            beat(0, Pose(), sg),
            beat(4, Pose((0, -0.04, 0.02)), Arm(0.03, -0.26, 0.15, -17, -10, 43, 0.36)),
            beat(9, Pose((0, 0.045, 0.085), (-11, 0, 0)),
                 Arm(0.01, -0.16, 0.19, -23, -27, 40, 0.64)),
            beat(13, Pose((0, -0.18, 0.11), (-13, 0, 0)),
                 Arm(-0.04, -0.32, 0.26, -27, 12, 20, 1.0)),
            beat(19, Pose((0, -0.10, 0.041), (-4, 0, 0)),
                 Arm(-0.08, -0.22, 0.14, -8, 10, 9, 0.28)),
            beat(30, Pose(), HANDS_DOWN),
        ),
        "pin_swarmer_gore": (
            beat(0, Pose(), sg),
            beat(6, Pose((0, -0.06, 0.029)),
                 Arm(0.15, -0.25, 0.10, -10, 2, 47, 0.29),
                 Arm(0.17, -0.23, 0.24, -27, -10, -26, 0.40)),
            beat(13, Pose((0, -0.035, 0.10), (-9, 0, 0)),
                 Arm(0.16, -0.24, 0.025, 13, 5, 48, 0.52),
                 Arm(0.10, -0.095, 0.235, -29, -21, -31, 0.83)),
            beat(18, Pose((0, -0.15, -0.075), (15, -5, -5)),
                 Arm(0.18, -0.26, 0.045, 14, -9, 36, 0.62),
                 Arm(0.23, -0.33, 0.07, 9, 17, -20, 1.30)),
            beat(23, Pose((0, -0.11, -0.039), (9, 0, -4)),
                 sg, Arm(0.15, -0.25, 0.032, 10, 8, -15, 0.61)),
            beat(34, Pose(), HANDS_DOWN),
        ),
        "pin_stalker_loop": (
            beat(0, Pose(), st),
            beat(3, Pose((0.02, -0.02, 0.035), (-5, 0, 7)),
                 Arm(0.02, -0.25, 0.16, -16, 5, 42, 0.28), st),
            beat(5, Pose((0.028, 0.068, -0.048), (12, 4, 10)),
                 Arm(0.11, 0, 0.18, -24, -29, 49, 0.66),
                 Arm(0.03, -0.18, 0.095, -7, -12, 30, 0.24)),
            beat(9, Pose((0, -0.085, 0.019), (-6, 0, 0)),
                 Arm(-0.005, -0.26, 0.15, -14, 5, 45, 0.41)),
            beat(13, Pose((-0.032, 0.06, -0.036), (9, -5, -8)),
                 st, Arm(0.12, 0.012, 0.19, -26, -33, 49, 0.68)),
            beat(18, Pose(), st),
        ),
        "pin_stalker_smash": (
            beat(0, Pose(), st),
            beat(5, Pose((0, -0.065, 0.04), (-7, 0, 0)),
                 Arm(0.175, -0.22, 0.16, -22, -12, 46, 0.61)),
            beat(9, Pose((0, 0.025, 0.045), (-8, 0, 0)),
                 Arm(-0.11, -0.17, 0.21, -25, -17, 51, 0.76)),
            beat(12, Pose((0, -0.17, 0.049), (-10, 0, 0)),
                 Arm(-0.16, -0.26, 0.16, -12, 16, 22, 1.10)),
            beat(17, Pose((0, -0.11, 0.02), (1, 0, 0)),
                 Arm(-0.06, -0.15, 0.09, -10, 2, 15, 0.32)),
            beat(29, Pose(), HANDS_DOWN),
        ),
        "pin_stalker_gore": (
            beat(0, Pose(), st),
            beat(6, Pose((0, -0.075, 0.036), (-4, 0, 5)),
                 Arm(0.015, -0.27, 0.14, -17, -4, 52, 0.43)),
            beat(13, Pose((0.05, 0.028, 0.08), (-6, 0, 11)),
                 Arm(0.12, -0.17, 0.21, -27, -28, 71, 0.76),
                 Arm(0.09, -0.20, 0.08, -7, -13, 42, 0.56)),
            beat(20, Pose((-0.025, -0.16, -0.062), (11, 0, -14)),
                 Arm(0.27, -0.35, 0.105, -9, 9, -32, 1.28),
                 Arm(0.12, -0.27, 0.13, -13, -1, 47, 0.74)),
            beat(25, Pose((-0.035, -0.10, -0.02), (4, 0, -7)),
                 Arm(0.21, -0.22, 0.065, 2, 6, -13, 0.53), st),
            beat(36, Pose(), HANDS_DOWN),
        ),
        "pin_brute_loop": (
            beat(0, Pose(), bg),
            beat(5, Pose((0, -0.05, 0.06), (-11, 0, 0)),
                 Arm(0.11, -0.23, 0.25, -32, -13, 44, 0.49)),
            beat(9, Pose((0, 0.145, -0.10), (23, 0, 3)),
                 Arm(0.15, 0.025, 0.18, -22, -46, 44, 0.79)),
            beat(14, Pose((0, -0.042, 0.033), (-4, 0, 0)),
                 Arm(0.09, -0.22, 0.19, -25, -4, 27, 0.46)),
            beat(20, Pose((0.026, 0.107, -0.083), (14, 5, -6)),
                 Arm(0.15, -0.007, 0.17, -23, -38, 49, 0.69), bg),
            beat(28, Pose(), bg),
        ),
        "pin_brute_smash": (
            beat(0, Pose(), bg),
