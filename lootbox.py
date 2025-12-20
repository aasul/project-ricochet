import sys
from pathlib import Path

import bpy

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

from utils.export import export_glb
from utils.geometry import Parts
from utils.rigging import Pose, add_clip, armature, mount


def build():
    # Base-centered industrial supply crate (approx 1.15m W x 0.85m D x 0.90m H)
    # Blender +Z is up, -Y is front.
    rig = armature("lootbox_rig", {
        "root": ((0, 0, 0.0), (0, 0, 0.35), None),
        "lid": ((0, 0.38, 0.62), (0, 0.38, 0.85), "root"),
        "core": ((0, 0, 0.36), (0, 0, 0.62), "root"),
    })

    # Base crate chassis
    base = Parts()
    # Reinforced steel base plate
    base.box((0, 0, 0.06), (1.16, 0.88, 0.12), "iron", chamfer=0.025)
    # Main body housing
    base.box((0, 0, 0.36), (1.06, 0.78, 0.50), "steel", chamfer=0.03)
    # Hazard stripe collar around mid-body
    base.box((0, 0, 0.36), (1.09, 0.81, 0.15), "hazard", chamfer=0.01)
    # Four armored corner bumper struts
    for sx in (-1, 1):
        for sy in (-1, 1):
            base.box((sx * 0.50, sy * 0.36, 0.36), (0.14, 0.14, 0.56), "iron", chamfer=0.02)
    # Front kinetic latch + glowing lock indicator
    base.box((0, -0.41, 0.44), (0.30, 0.07, 0.24), "plate", chamfer=0.015)
    base.box((0, -0.445, 0.44), (0.18, 0.025, 0.08), "amber", chamfer=0.005)
    # Side carry handles
    for sx in (-1, 1):
        base.box((sx * 0.56, 0, 0.44), (0.06, 0.34, 0.07), "plate", chamfer=0.01)
    mount(rig, "root", base)

    # Hinged armored lid (hinge at y=+0.38, z=0.62)
    lid = Parts()
    lid.box((0, 0, 0.72), (1.12, 0.84, 0.20), "steel", chamfer=0.035)
    lid.box((0, 0, 0.84), (0.86, 0.58, 0.08), "plate", chamfer=0.02)
    lid.box((0, 0, 0.885), (0.44, 0.22, 0.03), "amber", chamfer=0.006)
    # Rear hinges
    for sx in (-0.34, 0.34):
        lid.box((sx, 0.40, 0.62), (0.14, 0.09, 0.12), "iron", chamfer=0.015)
    # Front clasp tongue
    lid.box((0, -0.42, 0.64), (0.20, 0.06, 0.14), "hazard", chamfer=0.01)
    mount(rig, "lid", lid)

    # Glowing kinetic prism core inside crate
    core = Parts()
    core.beam((0, 0, 0.22), (0, 0, 0.54), 0.22, "amber", tip=0.06, sides=6)
    core.beam((0, 0, 0.54), (0, 0, 0.22), 0.22, "amber", tip=0.06, sides=6)
    core.box((0, 0, 0.38), (0.34, 0.34, 0.07), "plate", chamfer=0.015)
    mount(rig, "core", core)

    # Clip 1: spawn_drop (18 frames) — drops down with snappy impact bounce
    add_clip(rig, "spawn_drop", 18, {
        "root": {
            0: Pose((0, 0, 2.2), (0, 0, 0), 0.92),
            8: Pose((0, 0, 0.0), (0, 0, 0), 1.06),
            12: Pose((0, 0, 0.18), (0, 0, 0), 0.97),
            16: Pose((0, 0, 0.0), (0, 0, 0), 1.02),
            18: Pose((0, 0, 0.0), (0, 0, 0), 1.0),
        },
        "lid": {
            0: Pose((0, 0, 0), (0, 0, 0)),
            9: Pose((0, 0, 0), (8, 0, 0)),
            14: Pose((0, 0, 0), (0, 0, 0)),
            18: Pose((0, 0, 0), (0, 0, 0)),
        },
        "core": {
            0: Pose((0, 0, -0.05), scale=0.8),
            18: Pose((0, 0, 0), scale=0.9),
        },
    })

    # Clip 2: idle_closed (48 frames, loop) — subtle rhythmic energized pulse
    add_clip(rig, "idle_closed", 48, {
        "root": {
            12: Pose((0, 0, 0.025), (0, 0, 0), 1.015),
            24: Pose((0, 0, 0.0), (0, 0, 0), 1.0),
            36: Pose((0, 0, 0.025), (0, 0, 0), 1.015),
        },
        "lid": {
            12: Pose((0, 0, 0), (3.5, 0, 0)),
            24: Pose((0, 0, 0), (0, 0, 0)),
            36: Pose((0, 0, 0), (3.5, 0, 0)),
        },
        "core": {
            24: Pose((0, 0, 0.03), (0, 0, 180), 0.95),
            48: Pose((0, 0, 0.0), (0, 0, 360), 0.95),
        },
    })

    # Clip 3: open (24 frames) — lid snaps open 108 deg back, glowing core launches upward
    add_clip(rig, "open", 24, {
        "root": {
            0: Pose((0, 0, 0), scale=1.0),
            4: Pose((0, 0, 0), scale=1.06),
            10: Pose((0, 0, 0.05), scale=0.98),
            24: Pose((0, 0, 0), scale=1.0),
        },
        "lid": {
            0: Pose((0, 0, 0), (0, 0, 0)),
            6: Pose((0, 0, 0), (-35, 0, 0)),
            14: Pose((0, 0, 0), (-118, 0, 0)),
            20: Pose((0, 0, 0), (-102, 0, 0)),
            24: Pose((0, 0, 0), (-108, 0, 0)),
        },
        "core": {
            0: Pose((0, 0, 0.0), (0, 0, 0), 0.9),
            10: Pose((0, 0, 0.65), (0, 0, 140), 1.25),
            18: Pose((0, 0, 0.92), (0, 0, 280), 1.15),
            24: Pose((0, 0, 0.78), (0, 0, 360), 1.08),
        },
    })

    # Clip 4: idle_open (48 frames, loop) — lid stays open, core gently floats and rotates
    add_clip(rig, "idle_open", 48, {
        "root": {
            0: Pose((0, 0, 0)),
            48: Pose((0, 0, 0)),
        },
        "lid": {
            0: Pose((0, 0, 0), (-108, 0, 0)),
            24: Pose((0, 0, 0), (-105, 0, 0)),
            48: Pose((0, 0, 0), (-108, 0, 0)),
        },
        "core": {
            0: Pose((0, 0, 0.78), (0, 0, 0), 1.08),
            12: Pose((0, 0, 0.88), (0, 0, 90), 1.12),
            24: Pose((0, 0, 0.78), (0, 0, 180), 1.05),
            36: Pose((0, 0, 0.88), (0, 0, 270), 1.12),
            48: Pose((0, 0, 0.78), (0, 0, 360), 1.08),
        },
    })


ASSETS = {"lootbox": build}


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 24
    scene.render.fps_base = 1.0
    scene.frame_start = 0
    scene.frame_set(0)
    build()
    out_path = ROOT / "assets" / "lootbox.glb"
    export_glb(out_path)
    print(f"Exported {out_path} ({out_path.stat().st_size} bytes)")
