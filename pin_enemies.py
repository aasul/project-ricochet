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


