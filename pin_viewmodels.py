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
            beat(7, Pose((0, 0.10, -0.06), (11, 0, 0)),
                 Arm(0.12, 0.03, 0.09, -11, -39, 35, 0.78)),
            beat(13, Pose((0, 0.07, -0.08), (13, 0, -5)),
                 Arm(0.03, -0.16, 0.17, -25, -21, 36, 0.83),
                 Arm(0.06, 0.055, -0.039, 16, -44, 29, 1.0)),
            beat(17, Pose((0, -0.19, 0.14), (-18, 0, -7)),
                 Arm(0.06, -0.22, 0.13, -19, -8, 27, 0.75),
                 Arm(0.23, -0.38, 0.31, -38, 13, -22, 1.45)),
            beat(23, Pose((0, -0.08, 0.09), (-11, 0, -4)),
                 bg, Arm(0.12, -0.24, 0.20, -25, -1, -12, 0.62)),
            beat(36, Pose(), HANDS_DOWN),
        ),
        "pin_brute_gore": (
            beat(0, Pose(), bg),
            beat(8, Pose((0.035, -0.05, 0.052), (-7, 0, 9)),
                 Arm(0.14, -0.23, 0.25, -31, -8, 67, 0.52),
                 Arm(0.03, -0.13, 0.098, -14, -18, 18, 0.32)),
            beat(15, Pose((0.068, 0.02, 0.103), (-13, 0, 12)),
                 Arm(-0.19, -0.19, 0.25, -28, -12, 58, 0.74),
                 Arm(0.015, -0.045, 0.115, -21, -31, 15, 0.89)),
            beat(22, Pose((-0.029, -0.19, -0.016), (7, 0, -12)),
                 Arm(-0.17, -0.20, 0.18, -22, -1, 58, 0.75),
                 Arm(0.25, -0.39, 0.105, -8, 16, -10, 1.43)),
            beat(28, Pose((0, -0.10, -0.036), (12, 0, -8)),
                 bg, Arm(0.15, -0.28, 0.076, -1, 5, -18, 0.49)),
            beat(40, Pose(), HANDS_DOWN),
        ),
        "pin_orb_loop": (
            beat(0, Pose(), og),
            beat(4, Pose((0.017, -0.075, -0.019), (4, 0, -5)),
                 Arm(0.145, -0.195, 0.08, -8, -3, 25, 0.36)),
            beat(8, Pose((-0.018, 0.087, -0.068), (13, -4, 6)),
                 Arm(0.135, 0.012, 0.11, -15, -35, 26, 0.59)),
            beat(12, Pose((0.028, -0.031, 0.034), (-5, 5, -8)),
                 Arm(0.11, -0.15, 0.047, -5, -14, 23, 0.35), og),
            beat(17, Pose((-0.019, -0.067, -0.014), (3, -3, 5)),
                 og, Arm(0.13, -0.19, 0.06, -9, -6, 25, 0.40)),
            beat(24, Pose(), og),
        ),
        "pin_orb_gore": (
            beat(0, Pose(), og),
            beat(5, Pose((0, -0.075, 0.026), (-5, 0, 0)),
                 Arm(0.105, -0.26, 0.098, -16, 4, 38, 0.58)),
            beat(11, Pose((0, -0.075, 0.06), (-7, 0, 0)),
                 Arm(-0.11, -0.22, 0.10, -12, -13, 70, 0.87)),
            beat(17, Pose((0, -0.20, 0.056), (-8, 0, -4)),
                 Arm(-0.12, -0.23, 0.10, -17, 1, 57, 0.76),
                 Arm(0.24, -0.42, 0.105, -12, 13, -17, 1.37)),
            beat(22, Pose((0, 0.041, -0.018), (6, 0, 4)),
                 og, Arm(0.14, -0.17, 0.09, -9, -11, -11, 0.34)),
            beat(32, Pose(), HANDS_DOWN),
        ),
        "pin_siphon_loop": (
            beat(0, Pose(), si),
            beat(6, Pose((0, -0.039, 0.059), (-7, 0, -6)),
                 Arm(0.02, -0.23, 0.23, -33, -6, 28, 0.38), si),
            beat(12, Pose((0, 0.085, -0.027), (9, 0, 5)),
                 Arm(0.12, -0.011, 0.20, -26, -33, 31, 0.61)),
            beat(19, Pose((0.025, -0.045, 0.04), (-8, 4, -5)),
                 si, Arm(0.01, -0.22, 0.224, -34, -4, 29, 0.51)),
            beat(26, Pose((-0.022, 0.058, -0.023), (6, -4, -3)),
                 Arm(0.09, -0.024, 0.18, -23, -27, 29, 0.51)),
            beat(32, Pose(), si),
        ),
        "pin_siphon_gore": (
            beat(0, Pose(), si),
            beat(8, Pose((0, -0.10, 0.064), (-10, 0, 0)),
                 Arm(-0.08, -0.24, 0.25, -30, -7, 54, 0.54)),
            beat(15, Pose((0, 0.06, -0.046), (15, 0, 2)),
                 Arm(0.13, -0.13, 0.045, -1, -27, 60, 0.8)),
            beat(21, Pose((-0.047, -0.11, -0.066), (9, 0, -9)),
                 Arm(0.25, -0.32, 0.12, -10, 8, -34, 1.30),
                 Arm(0.01, -0.20, 0.04, 8, -10, 57, 0.72)),
            beat(26, Pose((0, 0.095, -0.044), (7, 0, 8)),
                 Arm(0.16, -0.048, 0.18, -15, -38, -30, 0.91), si),
            beat(37, Pose(), HANDS_DOWN),
        ),
        "pin_shield_crush_counter": (
            beat(0, Pose(), HANDS_DOWN),
            beat(7, Pose((0, -0.039, 0.029), (-8, 0, -4)), SHIELD_GUARD),
            beat(12, Pose((0, 0.12, -0.09), (23, 0, 6)),
                 Arm(0.16, -0.013, 0.22, -24, -36, 38, 0.49)),
            beat(18, Pose((0, 0.053, -0.051), (13, 0, 0)), SHIELD_GUARD),
            beat(23, Pose((0.052, 0.058, 0.052), (-5, 0, 9)),
                 Arm(0.16, -0.25, 0.16, -14, 5, 46, 0.76),
                 Arm(0.04, -0.04, 0.10, -21, -31, 17, 0.81)),
            beat(29, Pose((-0.014, -0.17, 0.046), (-6, 0, -10)),
                 Arm(0.12, -0.24, 0.14, -17, 8, 47, 0.63),
                 Arm(0.26, -0.40, 0.145, -15, 13, -18, 1.42)),
            beat(35, Pose((-0.055, -0.101, 0.022), (5, 0, -12)),
                 SHIELD_GUARD, Arm(-0.09, -0.29, 0.17, -7, 8, -48, 0.88)),
            beat(44, Pose(), HANDS_DOWN),
        ),
        "pin_mortar_press_counter": (
            beat(0, Pose(), HANDS_DOWN),
            beat(7, Pose((0, -0.067, 0.044), (-8, 0, 0)), MORTAR_GUARD),
            beat(13, Pose((0, 0.12, -0.071), (16, 0, 5)),
                 Arm(0.09, -0.01, 0.138, -22, -42, 29, 0.49)),
            beat(20, Pose((0, 0.045, -0.048), (8, 0, 0)), MORTAR_GUARD),
            beat(25, Pose((0, -0.067, 0.055), (-13, 0, 0)),
                 Arm(0.12, -0.29, 0.19, -25, -9, 55, 0.73)),
            beat(31, Pose((0, -0.11, 0.14), (-22, 0, 0)),
                 Arm(0.12, -0.33, 0.24, -31, 14, 34, 1.27),
                 Arm(0.15, -0.29, 0.21, -28, 9, 42, 0.93)),
            beat(36, Pose((0, 0.14, -0.05), (15, 0, 6)),
                 Arm(0.045, 0.04, 0.11, -14, -31, 29, 0.28)),
            beat(48, Pose(), HANDS_DOWN),
        ),
    }


def add_player_pins(rig, mechanism=None, device_pose=None, *, clip=add_clip):
    for name, beats in view_beats().items():
        duration, _ = PIN_CLIPS[name]
        # Keep the close-up poses within the eye camera during the largest hits.
        root = {}
        for frame, pose, _, _ in beats:
            x, y, z = pose.offset
            pitch, roll, yaw = pose.angles
            root[frame] = Pose((x, y, z * 0.66), (pitch * 0.7, roll, yaw))
        motion = {"view_root": root}
        for idx, (side, sign) in enumerate((("L", 1), ("R", -1)), 2):
            shoulder, elbow, wrist, device = {}, {}, {}, {}
            for item in beats:
                frame, arm = item[0], item[idx]
                force = arm.engage
                inward, reach, lift = arm.inward, arm.reach, arm.lift * 0.64
                pitch, bend, roll = arm.pitch * 0.73, arm.bend * 0.71, arm.roll
                # Piston mass holds wide, coils roll to aim, and the claw tips take over the reach.
                if mechanism == "piston":
                    inward -= 0.065 * force
                    lift -= 0.057 * force
                    reach += 0.065 * force
                    roll *= 0.68
                elif mechanism == "coil":
                    inward -= 0.035 * force
                    roll += 19 * force
                    pitch -= 5 * force
                elif mechanism == "blade":
                    reach += 0.083 * force
                    roll -= 17 * force
                shoulder[frame] = Pose((-sign * inward, reach, lift),
                                       (pitch, -sign * roll * 0.22, -sign * inward * 88))
                elbow[frame] = Pose(angles=(bend, 0, sign * roll * 0.18))
                wrist[frame] = Pose(angles=(-bend * 0.42, sign * roll, sign * roll * -0.23))
                if mechanism:
                    device[frame] = device_pose(mechanism, force)
            motion[f"shoulder_{side}"] = shoulder
            motion[f"elbow_{side}"] = elbow
            motion[f"wrist_{side}"] = wrist
            if mechanism:
                motion[f"{mechanism}_{side}"] = device
        if mechanism == "coil":
            motion["grapple_hatch"] = {frame: Pose(angles=(0, min(96, left.engage * 71), 0))
                                       for frame, _, left, _ in beats}
        clip(rig, name, duration, motion)
