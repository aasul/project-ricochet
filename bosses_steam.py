from math import cos, sin, tau

from bosses import SIDES, finish_clips, phase_clips
from timing import STEAM_CLIPS
from utils.forms import leg, octahedron, ring
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def cryo_archon():
    name = "boss_cryo_archon"
    lances = {f"lance_{i + 1}": (cos(a), sin(a))
              for i, a in enumerate((0.09 * tau, 0.41 * tau, 0.59 * tau, 0.91 * tau))}
    joints = {
        "root": ((0, 0, 0), (0, 0, 0.38), None),
        "thorax": ((0, 0.04, 1.70), (0, 0.04, 2.93), "root"),
        "crown": ((0, 0.07, 3.38), (0, 0.07, 3.70), "thorax"),
        "core_prism": ((0, -0.47, 2.51), (0, -0.69, 2.51), "thorax"),
        "orbit": ((0, 0.06, 2.30), (0, 0.06, 2.60), "root"),
    }
    for side, sign in SIDES:
        shoulder = (sign * 0.64, 0.03, 2.90)
        wrist = (sign * 1.12, -0.33, 2.28)
        joints[f"shoulder_{side}"] = (shoulder, wrist, "thorax")
        joints[f"emitter_{side}"] = (wrist, (wrist[0], -0.80, 2.19), f"shoulder_{side}")
    for bone, (x, y) in lances.items():
        joints[bone] = ((x * 1.45, y * 0.96, 2.24), (x * 1.45, y * 0.96, 2.68), "orbit")
    rig = armature(name + "_rig", joints)

    keel = Parts()
    keel.shell((0, 0.07, 1.43), ((-0.82, 0.071), (-0.42, 0.29), (0.12, 0.54), (0.47, 0.46)),
               "obsidian", sides=6)
    keel.shell((0, 0.07, 0.94), ((-0.26, 0.041), (-0.13, 0.22), (0.08, 0.27)), "cyan", sides=6)
    for side, sign in SIDES:
        keel.beam((sign * 0.41, 0.12, 1.72), (sign * 0.51, -0.14, 1.17),
                  0.16, "steel", tip=0.087, sides=4)
        keel.beam((sign * 0.51, -0.14, 1.17), (sign * 0.32, -0.25, 0.73),
                  0.087, "frost", tip=0.012, sides=4)
    mount(rig, "root", keel)
    torso = Parts()
    torso.shell((0, 0.05, 2.41), ((-0.77, 0.32), (-0.52, 0.47), (0.31, 0.76), (0.63, 0.62),
                                 (0.81, 0.29)), "obsidian", sides=6)
    torso.box((0, -0.145, 3.22), (0.51, 0.61, 0.38), "frost", chamfer=0.087)
    torso.box((0, -0.466, 3.26), (0.29, 0.058, 0.079), "cyan", chamfer=0.013)
    ring(torso, (0, -0.507, 2.51), 0.41, 0.075, "frost", axis="Y", sides=8)
    for _, sign in SIDES:
        torso.blade([(0.25 * sign, 2.00), (0.54 * sign, 2.26), (0.71 * sign, 2.78),
                     (0.46 * sign, 3.02)][::sign], -0.29, -0.48, "frost")
    mount(rig, "thorax", torso)
    core = Parts()
    octahedron(core, (0, -0.65, 2.51), 0.34, -0.45, 0.45, "cyan")
    ring(core, (0, -0.74, 2.51), 0.255, 0.027, "violet", axis="Y", sides=8)
    mount(rig, "core_prism", core)
    crown = Parts()
    ring(crown, (0, 0.07, 3.52), 0.54, 0.062, "steel", sides=8)
    ring(crown, (0, 0.07, 3.571), 0.51, 0.023, "cyan", sides=8)
    for i in range(5):
        a = i * tau / 5
        x, y = cos(a), sin(a)
        crown.beam((x * 0.48, 0.07 + y * 0.48, 3.52),
                   (x * 0.59, 0.07 + y * 0.59, 4.0 if i == 0 else 3.87),
                   0.103, "frost", tip=0.002 if i else 0, sides=4)
    mount(rig, "crown", crown)
    for side, sign in SIDES:
        bone = f"shoulder_{side}"
        a, b, _ = joints[bone]
        arm = Parts()
        leg(arm, a, b, 0.26, "frost", stripe="cyan")
        arm.box((sign * 0.79, 0.02, 2.88), (0.42, 0.58, 0.38), "frost", chamfer=0.09,
                rotation=(0, -sign * 0.4, 0))
        mount(rig, bone, arm)
        cannon = Parts()
        x = b[0]
        cannon.beam((x, -0.15, 2.30), (x, -0.90, 2.24), 0.252, "obsidian", tip=0.208)
        cannon.beam((x, -0.82, 2.246), (x, -1.03, 2.226), 0.239, "frost", tip=0.177)
        ring(cannon, (x, -1.036, 2.226), 0.146, 0.027, "cyan", axis="Y", sides=8)
        cannon.beam((x, -1.02, 2.226), (x, -1.063, 2.226), 0.104, "cyan", tip=0.082)
        for dx in (-0.21, 0.21):
            cannon.beam((x + dx, -0.29, 2.34), (x + dx, -0.84, 2.26),
                        0.046, "steel", sides=6)
        mount(rig, f"emitter_{side}", cannon)
    for bone, (x, y) in lances.items():
        shield = Parts()
        x, y = 1.45 * x, 0.96 * y
        shield.shell((x, y, 2.24), ((-0.86, 0.006), (-0.36, 0.20), (0.12, 0.27),
                                  (0.36, 0.19), (0.94, 0.009)), "frost", sides=5)
        shield.beam((x, y - 0.19, 1.86), (x, y - 0.03, 3.08), 0.057, "cyan", tip=0.009, sides=4)
        ring(shield, (x, y, 2.36), 0.246, 0.036, "steel", sides=6)
        mount(rig, bone, shield)

    clips = STEAM_CLIPS[name]
    for clip, lean, lift in (("idle", 0, 0.095), ("move", 10, 0.21)):
        duration = clips[clip]
        loop = {
            "root": {0: Pose(angles=(lean, 0, 0)), duration // 4: Pose((0, 0, lift), (lean, -4, 0)),
                     duration * 3 // 4: Pose((0, 0, lift * 0.59), (lean, 4, 0)),
                     duration: Pose(angles=(lean, 0, 0))},
            "crown": {i * duration // 4: Pose(angles=(0, 0, 90 * i)) for i in range(5)},
            "orbit": {i * duration // 4: Pose(angles=(0, 0, -90 * i)) for i in range(5)},
            "core_prism": {duration // 2: Pose((0, -0.073, 0), scale=1.14)},
        }
        add_clip(rig, clip, duration, loop)
    for clip, lift, pitch in (("windup_slam", 0.39, -33), ("windup_barrage", 0.14, -13)):
        duration = clips[clip]
        add_clip(rig, clip, duration, {
            "root": {duration // 2: Pose((0, 0, lift), (pitch / 2, 0, 0)),
                     duration: Pose((0, 0, lift * 0.8), (pitch, 0, 0))},
            "core_prism": {duration // 2: Pose((0, -0.10, 0), scale=1.26),
                           duration: Pose((0, -0.14, 0), scale=1.39)},
            **{f"shoulder_{side}": {duration: Pose(angles=(pitch * 2, 0, sign * 33))}
               for side, sign in SIDES},
            **{f"emitter_{side}": {duration - 7: Pose((0, 0.12, 0.08)),
                                  duration: Pose((0, -0.22, 0.055), (-12, 0, 0), 1.11)}
               for side, _ in SIDES},
        })

    open_pose = {bone: Pose((0.54 * x, 0.54 * y, 0.14), (y * 30, -x * 32, 0))
                 for bone, (x, y) in lances.items()}
    open_pose["core_prism"] = Pose((0, -0.18, 0.07), scale=1.29)
    for clip, transition in (("phase_transition", True), ("idle_phase_2", False)):
        duration = clips[clip]
        if transition:
            motion = {bone: {duration // 3: Pose(scale=0.82), duration - 8: pose, duration: pose}
                      for bone, pose in open_pose.items()}
        else:
            motion = {bone: {0: pose, duration // 2: Pose((pose.offset[0], pose.offset[1], pose.offset[2] + 0.08),
                                                        pose.angles, pose.scale * 1.052), duration: pose}
                      for bone, pose in open_pose.items()}
        motion["crown"] = {i * duration // 12: Pose((0, 0, 0.15 * (i / 12 if transition else 1)),
                                                  (0, 0, i * 90)) for i in range(13)}
        add_clip(rig, clip, duration, motion)

    ready = open_pose | {"root": Pose((0, 0, -0.25), (6, 0, 0)),
                         "crown": Pose((0, 0, 0.12), (12, 0, 47))}
    hit = ready | {"root": Pose((0, 0.32, 0.03), (-26, 12, -8)),
                   "crown": Pose((0.03, 0.13, 0.23), (-26, 7, 74)),
                   "core_prism": Pose((0, -0.47, 0.13), (15, 54, 8), 1.42)}
    wreck = hit | {"root": Pose((0.12, 2.02, 0.12), (-71, 19, 12)),
                   "crown": Pose((-0.46, 0.37, 0.29), (-45, 31, 120)),
                   "core_prism": Pose((0.25, -0.66, -0.02), (52, 135, 18), 0.29)}
    for bone, (x, y) in lances.items():
        hit[bone] = Pose((0.68 * x, 0.68 * y, 0.20), (33 * y, -34 * x, 12))
        wreck[bone] = Pose((0.87 * x, 0.87 * y, -0.29), (81 * y, -80 * x, 28))
    finish_clips(rig, ready, hit, wreck, stagger_frames=clips["stagger_glory_ready"],
                 death_frames=clips["death"])

