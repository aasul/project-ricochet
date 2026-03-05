from timing import PIN_CLIPS
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, mount


def mount_flash(rig, bone, style):
    # The rest mesh fits inside its parent. A scale and offset key deploys it for a single beat.
    x, y, z = rig.data.bones[bone].head_local
    parts = Parts()
    for dx, dy, dz in ((0, -0.017, 0), (-0.012, -0.011, 0.003),
                       (0.014, -0.007, 0.002), (0.002, -0.008, 0.012),
                       (-0.008, 0.004, -0.011), (0.006, -0.006, -0.010)):
        parts.beam((x, y, z), (x + dx, y + dy, z + dz), 0.0025, style, tip=0.0005, sides=4)
    mount(rig, bone, parts)


def add_pin(rig, name, motion, start=None):
    duration, _ = PIN_CLIPS[name]
    curves = {bone: {0: pose} for bone, pose in (start or {}).items()}
    if name.endswith("_loop"):
        for bone, poses in curves.items():
            poses[duration] = poses[0]
    for bone, keys in motion.items():
        curves.setdefault(bone, {}).update(keys)
    add_clip(rig, name, duration, curves)


def swarmer(rig):
    guard = {
        "root": Pose((0, -0.11, 0.09), (19, 0, 0)),
        "torso": Pose(angles=(18, 0, 0)), "head": Pose(angles=(-10, 0, 0)),
        "jaw": Pose(angles=(13, 0, 0)),
        "hip_L": Pose(angles=(-29, -13, 0)), "hip_R": Pose(angles=(-29, 13, 0)),
        "knee_L": Pose(angles=(39, 0, 0)), "knee_R": Pose(angles=(39, 0, 0)),
        "shoulder_L": Pose(angles=(-27, -15, -8)), "shoulder_R": Pose(angles=(-27, 15, 8)),
        "elbow_L": Pose(angles=(-26, 0, -13)), "elbow_R": Pose(angles=(-26, 0, 13)),
    }
    add_pin(rig, "pin_swarmer_loop", {
        "root": {3: Pose((0, -0.245, 0.27), (28, -6, 6)),
                 6: Pose((-0.036, -0.36, 0.14), (45, -8, -14)),
                 10: Pose((0, 0.022, 0.11), (10, 0, 0)),
                 14: Pose((0.045, -0.31, 0.15), (39, 9, 13)),
                 17: Pose((0.015, -0.15, 0.12), (22, 5, 4))},
        "torso": {6: Pose(angles=(22, -11, 16)), 10: Pose(angles=(8, 0, 0)),
                  14: Pose(angles=(26, 14, -22))},
        "head": {3: Pose(angles=(-13, -9, 9)), 6: Pose(angles=(14, 13, -15)),
                 10: Pose(angles=(-28, 0, 0)), 14: Pose(angles=(11, -16, 15))},
        "jaw": {3: Pose(angles=(43, 0, 0)), 6: Pose(angles=(2, 0, 0)),
                11: Pose(angles=(37, 0, 0)), 14: Pose(angles=(1, 0, 0))},
        "shoulder_R": {3: Pose(angles=(-83, 18, -22)), 6: Pose(angles=(25, -12, 24)),
                       10: Pose(angles=(-43, 20, 19)), 14: Pose(angles=(-41, 27, 9))},
        "elbow_R": {3: Pose(angles=(-45, 0, 14)), 6: Pose(angles=(39, -28, -9)),
                    10: Pose(angles=(-19, 0, 15))},
        "shoulder_L": {6: Pose(angles=(-43, -29, -12)), 10: Pose(angles=(-81, -15, 21)),
                       14: Pose(angles=(23, 16, -28))},
        "elbow_L": {10: Pose(angles=(-42, 0, -11)), 14: Pose(angles=(37, 30, 11))},
        "knee_L": {3: Pose(angles=(63, 0, 0)), 6: Pose(angles=(48, 0, 0))},
        "knee_R": {3: Pose(angles=(57, 0, 0)), 14: Pose(angles=(56, 0, 0))},
    }, guard)
    add_pin(rig, "pin_swarmer_smash", {
        "root": {4: Pose((0, -0.16, 0.10), (24, 0, 0)),
                 9: Pose((0, -0.19, 0.40), (2, 0, 0)),
                 13: Pose((0, 0.085, 0.62), (-26, 8, -6)),
                 18: Pose((0.08, 1.03, 1.01), (-99, 22, 25)),
                 24: Pose((0.32, 2.21, 0.72), (-180, 20, 31)),
                 30: Pose((0.59, 3.23, 0.18), (-239, -9, 54))},
        "shoulder_L": {6: Pose(angles=(-41, -30, -16)), 9: Pose(angles=(-64, -22, -29)),
                       13: Pose(angles=(-78, -25, -39)), 30: Pose(angles=(61, -40, -34))},
        "shoulder_R": {6: Pose(angles=(-42, 31, 17)), 9: Pose(angles=(-60, 24, 33)),
                       13: Pose(angles=(-75, 30, 46)), 30: Pose(angles=(35, 30, 28))},
        "head": {9: Pose(angles=(8, 0, 0)), 13: Pose(angles=(-35, 4, 13)),
                 30: Pose(angles=(-27, -17, 9))},
        "jaw": {9: Pose(angles=(23, 0, 0)), 17: Pose(angles=(41, 0, 0)), 30: Pose(angles=(32, 0, 0))},
        "hip_R": {13: Pose(angles=(-62, 14, 0)), 29: Pose(angles=(21, 21, 11))},
        "knee_L": {13: Pose(angles=(58, 0, 0)), 30: Pose(angles=(11, 0, 0))},
    }, guard)
    add_pin(rig, "pin_swarmer_gore", {
        "root": {6: Pose((0, -0.18, 0.11), (30, 0, 0)),
                 13: Pose((0, -0.13, 0.16), (13, 4, 4)),
                 18: Pose((0.03, 0.12, -0.08), (45, -11, 9)),
                 25: Pose((0.15, 0.36, -0.38), (71, -22, 18)),
                 34: Pose((0.30, 0.49, -0.50), (84, -26, 31))},
        "torso": {13: Pose(angles=(4, -12, 4)), 18: Pose(angles=(31, 8, 13)),
                  34: Pose(angles=(27, 15, 20))},
        "head": {6: Pose(angles=(3, 0, 6)), 13: Pose((0, -0.03, 0.06), (-29, 0, 7)),
                 18: Pose((0.015, 0.02, -0.12), (59, 12, 16), 0.66),
                 34: Pose((0.07, 0.09, -0.18), (74, 20, 32), 0.42)},
        "jaw": {6: Pose(angles=(34, 0, 6)), 13: Pose((0, -0.03, -0.018), (74, 0, 9)),
                18: Pose((0, 0.06, -0.10), (16, 18, -17), 0.67),
                34: Pose((0, 0.07, -0.12), (28, 34, -23), 0.58)},
        "shoulder_L": {13: Pose(angles=(-48, -35, -34)), 18: Pose(angles=(34, -53, -30)),
                       34: Pose(angles=(61, -55, -23))},
        "shoulder_R": {13: Pose(angles=(-54, 41, 39)), 18: Pose(angles=(26, 47, 38)),
                       34: Pose(angles=(43, 49, 21))},
        "knee_R": {18: Pose(angles=(55, 0, 0)), 34: Pose(angles=(75, 0, 0))},
    }, guard)


def stalker(rig):
    guard = {
        "root": Pose((0, -0.11, -0.019), (16, 0, 0)),
        "thorax": Pose(angles=(14, 0, 0)), "head": Pose(angles=(-16, 0, 0)),
        "shoulder_L": Pose(angles=(-31, -18, -29)), "shoulder_R": Pose(angles=(-31, 18, 29)),
        "elbow_L": Pose(angles=(-31, 14, -8)), "elbow_R": Pose(angles=(-31, -14, 8)),
        "scythe_L": Pose(angles=(15, -12, -12)), "scythe_R": Pose(angles=(15, 12, 12)),
        "hip_L": Pose(angles=(-13, -10, 0)), "hip_R": Pose(angles=(-13, 10, 0)),
        "knee_L": Pose(angles=(20, 0, 0)), "knee_R": Pose(angles=(20, 0, 0)),
    }
    add_pin(rig, "pin_stalker_loop", {
        "root": {2: Pose((0, 0.015, 0.027), (5, 0, 4)),
                 5: Pose((-0.03, -0.24, 0.026), (38, -8, -7)),
                 8: Pose((0.009, -0.145, 0.012), (19, 3, 2)),
                 12: Pose((0.026, -0.225, 0.017), (35, 6, 9)),
                 15: Pose((0.008, -0.100, 0.04), (14, 3, 3))},
        "thorax": {5: Pose(angles=(21, -9, 9)), 12: Pose(angles=(21, 11, -9))},
        "head": {5: Pose(angles=(-28, 17, -6)), 12: Pose(angles=(-22, -14, 10))},
        "shoulder_R": {2: Pose(angles=(-67, 31, 26)), 5: Pose(angles=(14, -6, 36)),
                       9: Pose(angles=(-28, 18, 30)), 12: Pose(angles=(-27, 17, 29))},
        "elbow_R": {2: Pose(angles=(-47, -19, 23)), 5: Pose(angles=(12, -5, 8)),
                    7: Pose(angles=(-16, -5, 17))},
        "scythe_R": {2: Pose(angles=(-22, 10, 8)), 5: Pose(angles=(38, -17, 18)),
                     7: Pose((0, -0.10, 0), (25, -17, 13))},
        "spark_R": {4: Pose(), 5: Pose((0, -0.19, -0.11), (6, 23, 0), 11),
                    6: Pose((0, -0.24, -0.15), (19, 29, 3), 6), 7: Pose()},
        "spark_L": {11: Pose(), 12: Pose((0, -0.19, -0.11), (8, -24, 12), 10),
                    13: Pose((0, -0.22, -0.14), (24, -29, 18), 5), 14: Pose()},
        "shoulder_L": {5: Pose(angles=(-34, -22, -38)), 8: Pose(angles=(-64, -28, -25)),
                       12: Pose(angles=(16, 8, -40))},
        "elbow_L": {8: Pose(angles=(-51, 18, -22)), 12: Pose(angles=(16, 6, -12)),
                    14: Pose(angles=(-18, 6, -19))},
        "scythe_L": {8: Pose(angles=(-26, -12, -9)), 12: Pose(angles=(37, 13, -17)),
                     14: Pose((0, -0.09, 0), (27, 13, -12))},
    }, guard)
    add_pin(rig, "pin_stalker_smash", {
        "root": {5: Pose((0, -0.15, 0.03), (20, 0, 0)),
                 9: Pose((0, -0.12, 0.13), (9, 0, 7)),
                 12: Pose((0, 0.16, 0.24), (-35, -9, -9)),
                 18: Pose((-0.11, 1.08, 0.55), (-104, -29, 24)),
                 29: Pose((-0.31, 2.96, 0.02), (-204, 30, 51))},
        "shoulder_L": {8: Pose(angles=(-46, -44, 40)), 12: Pose(angles=(-13, -50, 58)),
                       29: Pose(angles=(41, -34, 65))},
        "shoulder_R": {8: Pose(angles=(-43, 44, -40)), 12: Pose(angles=(-10, 52, -61)),
                       29: Pose(angles=(37, 36, -67))},
        "scythe_L": {8: Pose(angles=(-13, -11, 49)), 12: Pose(angles=(35, -13, 60)),
                     29: Pose(angles=(50, 0, 54))},
        "scythe_R": {8: Pose(angles=(-14, 11, -52)), 12: Pose(angles=(37, 16, -59)),
                     29: Pose(angles=(46, 0, -55))},
        "hip_L": {12: Pose(angles=(-39, -19, 7)), 25: Pose(angles=(52, -13, -16))},
        "knee_R": {12: Pose(angles=(49, 0, 0)), 29: Pose(angles=(39, 0, 0))},
        "hock_L": {12: Pose(angles=(-24, 0, 0)), 22: Pose(angles=(43, 0, 0))},
    }, guard)
    add_pin(rig, "pin_stalker_gore", {
        "root": {6: Pose((0, -0.19, 0.045), (22, 0, 4)),
                 13: Pose((0.04, -0.18, 0.08), (15, 14, 11)),
                 20: Pose((-0.076, 0.13, -0.08), (-29, -16, -16)),
                 26: Pose((-0.16, 0.30, -0.29), (-57, -23, -26)),
                 36: Pose((-0.27, 0.47, -0.46), (-76, -29, -30))},
        "thorax": {13: Pose(angles=(26, 17, 13)), 20: Pose((0, 0.053, -0.043), (-37, -11, -15), 0.87),
                   36: Pose((0, 0.062, -0.070), (-24, -18, -21), 0.77)},
        "elbow_R": {6: Pose(angles=(-33, -12, 15)), 13: Pose(angles=(-36, 29, -21)),
                    20: Pose((0.08, 0.11, 0.19), (-65, -44, 50)),
                    36: Pose((0.03, 0.10, 0.16), (-61, -41, 47))},
        "scythe_R": {6: Pose(angles=(-15, 20, 10)), 13: Pose(angles=(10, -22, 41)),
                     20: Pose(angles=(106, -7, 1)),
                     36: Pose(angles=(95, -18, 4))},
        "shoulder_R": {13: Pose(angles=(-41, 31, -28)), 20: Pose(angles=(-52, -36, 18)),
                       36: Pose(angles=(-46, -38, 22))},
        "scythe_L": {13: Pose(angles=(13, -24, 36)), 20: Pose(angles=(51, -10, 42)),
                     36: Pose(angles=(67, -15, 41))},
        "head": {20: Pose(angles=(-32, -32, 8)), 36: Pose(angles=(27, -41, 19))},
        "knee_L": {20: Pose(angles=(57, 0, 0)), 36: Pose(angles=(74, 0, 0))},
    }, guard)


def brute(rig):
    guard = {
        "root": Pose((0, -0.10, -0.15), (12, 0, 0)),
        "torso": Pose(angles=(20, 0, 0)), "head": Pose(angles=(-13, 0, 0)),
        "hip_L": Pose(angles=(-19, 0, 0)), "hip_R": Pose(angles=(-19, 0, 0)),
        "knee_L": Pose(angles=(29, 0, 0)), "knee_R": Pose(angles=(29, 0, 0)),
        "shoulder_L": Pose(angles=(-44, -15, -27)), "shoulder_R": Pose(angles=(-44, 15, 27)),
        "elbow_L": Pose(angles=(-40, -5, 7)), "elbow_R": Pose(angles=(-40, 5, -7)),
        "wrist_L": Pose(angles=(11, 0, -6)), "wrist_R": Pose(angles=(11, 0, 6)),
    }
    add_pin(rig, "pin_brute_loop", {
        "root": {5: Pose((0, -0.033, 0.10), (-7, 0, 0)),
                 9: Pose((0, -0.31, -0.27), (33, -4, 1)),
                 14: Pose((0, -0.105, -0.12), (14, 2, 0)),
                 20: Pose((0.057, -0.25, -0.237), (27, 8, -11)),
                 24: Pose((0.034, -0.14, -0.16), (14, 3, -4))},
        "torso": {5: Pose(angles=(-18, 0, 0)), 9: Pose(angles=(35, 0, 0)),
                  20: Pose(angles=(29, -8, 8))},
        "head": {5: Pose(angles=(20, 0, 0)), 9: Pose(angles=(-25, 0, 0)),
                 20: Pose(angles=(-23, 12, -4))},
        "shoulder_L": {5: Pose(angles=(-112, -21, -21)), 9: Pose(angles=(-24, -12, -27)),
                       16: Pose(angles=(-69, -18, -25)), 20: Pose(angles=(-36, -18, -25))},
        "shoulder_R": {5: Pose(angles=(-112, 21, 21)), 9: Pose(angles=(-25, 12, 25)),
                       16: Pose(angles=(-91, 21, 43)), 20: Pose(angles=(-20, 14, 33))},
        "elbow_L": {5: Pose(angles=(-61, 5, -5)), 9: Pose(angles=(5, -3, 0)),
                    20: Pose(angles=(-26, 6, 7))},
        "elbow_R": {5: Pose(angles=(-61, -5, 5)), 9: Pose(angles=(7, 3, 0)),
                    16: Pose(angles=(-56, 2, 5)), 20: Pose(angles=(10, 7, -9))},
        "knee_L": {5: Pose(angles=(13, 0, 0)), 9: Pose(angles=(43, 0, 0)),
                   20: Pose(angles=(40, 0, 0))},
        "knee_R": {5: Pose(angles=(13, 0, 0)), 9: Pose(angles=(43, 0, 0)),
                   20: Pose(angles=(36, 0, 0))},
    }, guard)
    add_pin(rig, "pin_brute_smash", {
        "root": {7: Pose((0, -0.20, -0.24), (27, 0, 0)),
                 13: Pose((0, -0.15, -0.17), (20, 0, -5)),
                 17: Pose((0, 0.12, 0.32), (-31, -11, -9)),
                 22: Pose((-0.11, 0.89, 1.12), (-66, -20, -14)),
                 30: Pose((-0.25, 2.48, 1.42), (-101, -33, -29)),
                 36: Pose((-0.48, 3.69, 0.87), (-127, -36, -33))},
        "torso": {13: Pose(angles=(29, 0, 0)), 17: Pose(angles=(-31, 0, -11)),
                  36: Pose(angles=(-17, 13, -8))},
        "head": {13: Pose(angles=(-4, 0, 0)), 17: Pose(angles=(-52, -16, 12)),
                 36: Pose(angles=(-38, -20, 23))},
        "shoulder_L": {13: Pose(angles=(-35, -24, -31)), 17: Pose(angles=(-14, -40, 62)),
                       36: Pose(angles=(39, -34, 72))},
        "shoulder_R": {13: Pose(angles=(-32, 24, 33)), 17: Pose(angles=(-6, 39, -74)),
                       36: Pose(angles=(48, 29, -71))},
        "elbow_L": {17: Pose(angles=(-6, -23, -8)), 36: Pose(angles=(23, 0, 12))},
        "elbow_R": {17: Pose(angles=(-10, 24, 9)), 36: Pose(angles=(33, 0, -13))},
        "hip_R": {17: Pose(angles=(-43, 18, 0)), 36: Pose(angles=(37, 36, 7))},
        "knee_L": {17: Pose(angles=(61, 0, 0)), 36: Pose(angles=(38, 0, 0))},
    }, guard)
    add_pin(rig, "pin_brute_gore", {
        "root": {8: Pose((0, -0.215, -0.19), (28, 0, -4)),
                 15: Pose((-0.08, -0.15, -0.16), (15, -7, -13)),
                 22: Pose((0.06, 0.14, -0.28), (-32, 11, 8)),
                 29: Pose((0.16, 0.33, -0.53), (-65, 16, 20)),
                 40: Pose((0.29, 0.56, -0.77), (-84, 18, 27))},
        "torso": {8: Pose(angles=(26, 0, 0)), 15: Pose(angles=(7, 11, -13)),
                  22: Pose((0, 0.045, -0.04), (-39, -10, 14), 0.92),
                  40: Pose((0, 0.047, -0.07), (-23, -14, 20), 0.87)},
        "head": {8: Pose(angles=(-10, 0, 0)), 15: Pose(angles=(12, 4, 8)),
                 22: Pose((0, 0.13, -0.11), (-54, 31, -16), 0.63),
                 40: Pose((0.074, 0.21, -0.17), (-78, 41, -26), 0.46)},
        "shoulder_R": {8: Pose(angles=(-71, 8, 27)), 15: Pose(angles=(-83, -33, -53)),
                       22: Pose(angles=(-22, -39, -62)), 40: Pose(angles=(34, -40, -79))},
        "elbow_R": {8: Pose(angles=(-48, 0, -5)), 15: Pose(angles=(33, -14, -11)),
                    22: Pose(angles=(69, -18, -22)), 40: Pose(angles=(76, -17, -26))},
        "wrist_R": {8: Pose(angles=(-5, 0, 11)), 15: Pose((0, -0.18, -0.13), (47, 22, -16)),
                    22: Pose((0, -0.24, -0.20), (82, 25, -31)),
                    40: Pose((0, -0.21, -0.15), (61, 24, -33))},
        "shoulder_L": {15: Pose(angles=(-15, -33, -22)), 22: Pose(angles=(35, 12, 35)),
                       40: Pose(angles=(72, 13, 49))},
        "hip_L": {22: Pose(angles=(-44, -9, -10)), 40: Pose(angles=(-35, -15, -18))},
        "knee_R": {22: Pose(angles=(59, 0, 0)), 40: Pose(angles=(51, 0, 0))},
    }, guard)


def orb(rig):
    chassis = Pose((0, -0.14, 0.071), (-8, 0, 0))
    guard = {
        "root": chassis, "hover": chassis, "gyro": Pose((0, -0.225, 0)),
        "core": Pose((0, -0.051, 0), scale=1.18),
    }
    loop = {
        "root": {3: Pose((0.02, -0.186, 0.09), (-4, 5, 4)),
                 6: Pose((-0.026, -0.24, 0.047), (7, -5, -5)),
                 8: Pose((0.025, -0.32, 0.045), (10, 5, 5)),
                 10: Pose((-0.018, -0.13, 0.096), (-14, -7, 4)),
                 13: Pose((0.022, -0.159, 0.106), (-11, 4, -3)),
                 17: Pose((-0.018, -0.23, 0.059), (6, -8, 5)),
                 20: Pose((0.012, -0.123, 0.087), (-10, 3, -6))},
        "gyro": {f: Pose((0, -0.225 - 0.035 * (i % 2), 0), (0, i * 90, 0))
                 for i, f in enumerate(range(0, 25, 3))},
        "core": {5: Pose((0, -0.085, 0), scale=1.28),
                 8: Pose((0, -0.133, 0), scale=1.66),
                 10: Pose((0, -0.037, 0), scale=0.99),
                 17: Pose((0, -0.102, 0), scale=1.43),
                 20: Pose((0, -0.043, 0), scale=1.06)},
    }
    gore = {
        "root": {5: Pose((0, -0.19, 0.089), (7, 0, -5)),
                 11: Pose((-0.047, -0.17, 0.094), (-11, 13, 8)),
                 15: Pose((0.04, -0.20, 0.058), (9, -14, -6)),
                 17: Pose((-0.015, 0.09, 0.134), (-29, 8, 7)),
                 23: Pose((0.07, 1.05, 0.30), (-76, 22, 28)),
                 32: Pose((0.16, 2.59, 0.19), (-157, 41, 53), 0.82)},
        "gyro": {3: Pose((0, -0.225, 0), (0, 90, 0)),
                 5: Pose((0, -0.24, 0), (0, 180, 0)),
                 8: Pose((0, -0.25, 0), (0, 270, 0)),
                 11: Pose((0, -0.26, 0), (0, 360, 0)),
                 17: Pose((0, -0.31, 0.021), (0, 372, 0)),
                 32: Pose((0, -0.36, 0.22), (0, 405, 0))},
        "gyro_L": {7: Pose(), 11: Pose((0.11, -0.052, 0.02), (-16, 2, -31)),
                   17: Pose((0.29, -0.13, 0.06), (-32, 9, -61)),
                   32: Pose((0.71, 0.18, 0.24), (34, 132, -96))},
        "gyro_R": {7: Pose(), 11: Pose((-0.12, -0.072, -0.03), (13, 0, 35)),
                   17: Pose((-0.31, -0.12, -0.06), (34, -9, 69)),
                   32: Pose((-0.59, 0.25, -0.19), (129, -83, 125))},
        "core_flash": {16: Pose(), 17: Pose((0, -0.11, 0.01), scale=9),
                       19: Pose((0, -0.22, 0.01), (9, 19, 3), 23),
                       21: Pose((0, -0.27, 0.02), (16, 45, 4), 0.001), 23: Pose()},
        "core": {5: Pose((0, -0.071, 0), scale=1.25),
                 11: Pose((0, -0.14, 0.011), scale=1.47),
                 15: Pose((0, -0.19, 0.025), scale=1.73),
                 17: Pose((0, -0.29, 0.037), (-14, 0, 0), 1.88),
                 19: Pose((0, -0.31, 0.06), (-30, 7, 0), 0.32),
                 32: Pose((0, -0.39, 0.11), (-85, 21, 0), 0.08)},
    }
    for name, motion in (("pin_orb_loop", loop), ("pin_orb_gore", gore)):
        # Keep the original hover -> core hierarchy and expose the same chassis impulse on root.
        motion["hover"] = motion["root"]
        add_pin(rig, name, motion, guard)


def siphon(rig):
    guard = {
        "root": Pose((0, -0.13, 0.15), (12, 0, 0)),
        "orbit": Pose(angles=(0, 0, 180)), "core": Pose((0, -0.063, 0), scale=1.13),
        "fin_2": Pose(angles=(17, 0, -29)), "fin_3": Pose(angles=(17, 0, 29)),
        "tether_2": Pose(scale=1.2), "tether_3": Pose(scale=1.2),
    }
    add_pin(rig, "pin_siphon_loop", {
        "root": {5: Pose((0.045, -0.11, 0.21), (5, -8, -10)),
                 12: Pose((0.018, -0.26, 0.113), (29, 5, 8)),
                 18: Pose((-0.055, -0.08, 0.24), (-3, 10, 14)),
                 26: Pose((-0.025, -0.213, 0.132), (24, -7, -9))},
        "orbit": {8: Pose(angles=(0, 0, 164)), 15: Pose(angles=(0, 0, 189)),
                  22: Pose(angles=(0, 0, 204))},
        "core": {8: Pose((0, -0.13, 0), scale=1.27), 12: Pose((0, -0.16, 0), scale=1.53),
                 19: Pose((0, -0.05, 0), scale=0.97), 26: Pose((0, -0.14, 0), scale=1.42)},
        "fin_1": {12: Pose(angles=(-15, 5, -8)), 26: Pose(angles=(14, -5, 9))},
        "fin_2": {8: Pose(angles=(30, -14, -22)), 12: Pose(angles=(39, -11, -42)),
                  23: Pose(angles=(10, 5, -21)), 26: Pose(angles=(35, -8, -34))},
        "fin_3": {8: Pose(angles=(28, 8, 23)), 12: Pose(angles=(41, 13, 41)),
                  23: Pose(angles=(33, 7, 21)), 26: Pose(angles=(36, 14, 35))},
        "tether_2": {7: Pose((0.075, 0.12, -0.04), scale=1.55),
                     12: Pose((0.14, 0.26, -0.14), scale=2.38),
                     19: Pose(scale=0.95), 25: Pose((0.093, 0.15, -0.08), scale=1.71)},
        "tether_3": {8: Pose((-0.08, 0.12, -0.04), scale=1.56),
                     12: Pose((-0.14, 0.27, -0.14), scale=2.30),
                     19: Pose(scale=1.08), 26: Pose((-0.093, 0.21, -0.12), scale=2.08)},
    }, guard)
    add_pin(rig, "pin_siphon_gore", {
        "root": {8: Pose((0, -0.24, 0.17), (24, 0, -5)),
                 15: Pose((0.028, -0.24, -0.17), (36, 7, 10)),
                 21: Pose((-0.029, 0.045, -0.25), (-22, -13, -13)),
                 27: Pose((-0.09, 0.17, -0.37), (-35, -26, -16)),
                 37: Pose((-0.21, 0.52, -0.61), (-54, -34, -31), 0.91)},
        "orbit": {8: Pose(angles=(0, 0, 169)), 15: Pose(angles=(0, 0, 193)),
                  21: Pose(angles=(0, 0, 214)), 37: Pose(angles=(0, 0, 268))},
        "core": {8: Pose((0, -0.11, 0.02), scale=1.19),
                 15: Pose((0, -0.13, 0.03), (9, 16, 13), 1.24),
                 21: Pose((0, -0.28, 0.07), (32, 37, -11), 1.31),
                 27: Pose((0.067, -0.64, 0.09), (119, 54, -22), 0.81),
                 37: Pose((0.22, -1.01, -0.17), (182, 68, -33), 0.13)},
        "fin_1": {15: Pose(angles=(-27, 0, -15)), 21: Pose(angles=(47, 0, 20)),
                  37: Pose((0, -0.16, 0.15), (91, -36, 28))},
        "fin_2": {8: Pose((0.12, 0.09, -0.06), (29, 19, -16)),
                  15: Pose((-0.17, 0.11, -0.13), (57, 28, -58)),
                  21: Pose((0.32, 0.16, -0.08), (61, 39, 11)),
                  37: Pose((0.62, 0.13, -0.21), (132, 69, 41))},
        "fin_3": {8: Pose((-0.12, 0.09, -0.06), (29, -18, 15)),
                  15: Pose((0.17, 0.11, -0.13), (62, -24, 58)),
                  21: Pose((-0.30, 0.16, -0.08), (63, -41, -13)),
                  37: Pose((-0.51, 0.19, 0.23), (139, -83, -32))},
        "tether_2": {8: Pose((0.13, 0.21, -0.09), scale=2.04),
                     15: Pose((-0.12, 0.035, -0.16), scale=1.28),
                     21: Pose((0.15, -0.045, 0.06), scale=0.63), 37: Pose(scale=0.38)},
        "tether_3": {8: Pose((-0.13, 0.21, -0.09), scale=2.04),
                     15: Pose((0.12, 0.035, -0.16), scale=1.28),
                     21: Pose((-0.15, -0.045, 0.06), scale=0.63), 37: Pose(scale=0.38)},
    }, guard)


def shieldbearer(rig):
    add_pin(rig, "pin_shield_crush_counter", {
        "root": {7: Pose((0, -0.13, -0.045), (7, 0, -8)),
                 12: Pose((0, -0.31, -0.18), (27, 7, -11)),
                 18: Pose((0.021, -0.33, -0.16), (25, 6, -11)),
                 23: Pose((0.024, -0.36, -0.16), (27, 6, -11)),
                 29: Pose((-0.031, 0.16, -0.03), (-26, -13, 15)),
                 35: Pose((-0.23, 0.59, -0.06), (-43, -22, 49)),
                 44: Pose((-0.49, 1.43, -0.27), (-69, -33, 66))},
        "torso": {7: Pose(angles=(12, -9, -11)), 12: Pose(angles=(27, -12, -12)),
                  23: Pose(angles=(27, -13, -13)), 29: Pose(angles=(-28, 8, 21)),
                  44: Pose(angles=(-27, 24, 42))},
        "head": {12: Pose(angles=(-24, 8, 5)), 23: Pose(angles=(-27, 8, 5)),
                 29: Pose(angles=(-29, -13, 18)), 44: Pose(angles=(-38, -19, 27))},
        "shoulder_L": {7: Pose(angles=(-41, -19, 26)), 12: Pose(angles=(-68, -29, 32)),
                       23: Pose(angles=(-71, -30, 31)), 29: Pose(angles=(-19, -42, -39)),
                       44: Pose(angles=(46, -55, -76))},
        "elbow_L": {7: Pose(angles=(-43, 0, 21)), 12: Pose(angles=(-52, 0, 20)),
                    23: Pose(angles=(-55, 0, 20)), 29: Pose(angles=(17, -25, -14)),
                    44: Pose(angles=(33, -36, -24))},
        "shoulder_R": {12: Pose(angles=(23, 18, -18)), 23: Pose(angles=(18, 18, -13)),
                       29: Pose(angles=(3, 22, 54)), 44: Pose(angles=(36, 31, 58))},
        "shield": {7: Pose((-0.15, -0.085, 0.036), (-36, 0, 14)),
                   12: Pose((-0.22, -0.27, 0.015), (-76, -8, 14)),
                   23: Pose((-0.24, -0.31, 0.015), (-78, -8, 14)),
                   29: Pose((0.10, -0.12, 0.025), (-28, 14, -56)),
                   35: Pose((0.28, 0.10, -0.05), (7, -17, -94)),
                   44: Pose((0.48, 0.23, -0.15), (33, -36, -112))},
        "viewport": {28: Pose(), 29: Pose((0, 0.065, 0.049), (18, 12, -14)),
                     34: Pose((0.085, 0.33, 0.23), (74, 22, 41), 0.69),
                     44: Pose((0.26, 0.71, 0.10), (165, 91, 95), 0.46)},
        "hip_L": {12: Pose(angles=(-24, -7, 0)), 23: Pose(angles=(-28, -9, 4)),
                  29: Pose(angles=(-34, -23, 13)), 44: Pose(angles=(-36, -18, 19))},
        "knee_R": {12: Pose(angles=(38, 0, 0)), 23: Pose(angles=(40, 0, 0)),
                   44: Pose(angles=(48, 0, 0))},
    })


def mortar(rig):
    motion = {
        "root": {7: Pose((0, -0.15, -0.046), (9, 0, 0)),
                 13: Pose((0, -0.30, -0.12), (23, 0, 0)),
                 20: Pose((0, -0.34, -0.115), (19, 0, 0)),
                 25: Pose((0, -0.36, -0.12), (20, 0, 0)),
                 31: Pose((0, 0.13, 0.18), (-27, 9, 4)),
                 36: Pose((0.11, 0.89, 0.51), (-86, 18, 22)),
                 48: Pose((0.29, 2.30, 0.15), (-158, 36, 32))},
        "turret": {7: Pose(angles=(14, 0, 0)), 13: Pose(angles=(32, 0, 0)),
                   25: Pose(angles=(33, 0, 0)), 31: Pose((0, 0.075, 0.075), (-18, 0, -5)),
                   48: Pose((0.036, 0.10, 0.12), (-37, -13, -32))},
        "muzzle_flash": {30: Pose(), 31: Pose((0, -0.16, 0), scale=24),
                         33: Pose((0, -0.25, -0.02), (6, 0, 0), 14),
                         35: Pose((0, -0.27, -0.03), (10, 0, 0), 0.001), 37: Pose()},
        "barrel": {7: Pose((0, -0.015, 0), (12, 0, 0)),
                   13: Pose((0, -0.12, -0.025), (18, 0, 0)),
                   25: Pose((0, -0.13, -0.021), (20, 0, 0)),
                   28: Pose((0, -0.08, 0.01), (-48, 0, 0)),
                   31: Pose((0.023, 0.27, 0.13), (-86, 5, 8), 1.04),
                   35: Pose((0.15, 0.37, 0.17), (-103, 21, 26), 0.83),
                   48: Pose((0.22, 0.51, 0.19), (-121, 46, 47), 0.77)},
    }
    # The forward tripod foot splays under the receiver while both rear legs brace the recoil.
    for i, spread in ((1, 17), (2, -12), (3, 10)):
        motion[f"leg_{i}"] = {13: Pose(angles=(18 if i == 1 else -12, 0, spread)),
                               25: Pose(angles=(21 if i == 1 else -14, 0, spread)),
                               31: Pose(angles=(-29, 9 * (-1 if i == 2 else 1), spread * 1.8)),
                               48: Pose(angles=(31, 14, spread * 2.5))}
        motion[f"knee_{i}"] = {13: Pose(angles=(37 if i == 1 else 25, 0, 0)),
                                25: Pose(angles=(39 if i == 1 else 28, 0, 0)),
                                31: Pose(angles=(59, 0, 8 * i)), 48: Pose(angles=(74, 0, 8 * i))}
    add_pin(rig, "pin_mortar_press_counter", motion)
