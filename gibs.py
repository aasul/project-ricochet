import sys
from pathlib import Path

import bpy

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

from utils.export import export_glb
from utils.geometry import Parts


def skull_split():
    part = Parts()
    # Cracked armored cranium + exposed bone dome + torn jaw & red optic shard
    part.box((-0.025, 0.01, 0.03), (0.16, 0.17, 0.14), "bone", chamfer=0.032, rotation=(0.12, -0.18, 0.08))
    part.box((0.045, -0.02, 0.05), (0.12, 0.14, 0.11), "steel", chamfer=0.022, rotation=(-0.08, 0.28, -0.12))
    part.box((0.0, -0.06, 0.01), (0.13, 0.09, 0.08), "crimson", chamfer=0.018)
    part.box((-0.03, -0.085, 0.035), (0.07, 0.02, 0.032), "red", chamfer=0.004)
    part.box((0.01, -0.04, -0.065), (0.11, 0.10, 0.048), "bone", chamfer=0.012, rotation=(0.24, 0.10, -0.18))
    part.mesh("gib_skull_split", origin=None)


def ribcage():
    part = Parts()
    # Biomechanical spine core with curved steel/bone rib arches and arterial center
    part.beam((0, 0.055, -0.12), (0, 0.045, 0.12), 0.034, "bone", sides=6)
    part.box((0, -0.01, 0.0), (0.13, 0.09, 0.17), "viscera", chamfer=0.022)
    for z in (-0.075, -0.015, 0.045, 0.095):
        for sign in (-1, 1):
            part.beam(
                (sign * 0.025, 0.045, z),
                (sign * 0.115, -0.02, z - 0.01),
                0.017,
                "bone",
                tip=0.013,
                sides=6,
            )
            part.beam(
                (sign * 0.115, -0.02, z - 0.01),
                (sign * 0.07, -0.095, z - 0.02),
                0.014,
                "steel" if z > 0.02 else "bone",
                tip=0.010,
                sides=6,
            )
    part.box((0, -0.03, -0.04), (0.08, 0.06, 0.07), "crimson", chamfer=0.014)
    part.mesh("gib_ribcage", origin=None)


def severed_arm():
    part = Parts()
    # Severed cyber-piston forearm with torn crimson shoulder stump & blade claw
    part.beam((0, 0, -0.15), (0, -0.02, 0.02), 0.044, "crimson", tip=0.038, sides=6)
    part.box((0, -0.01, -0.145), (0.072, 0.072, 0.048), "viscera", chamfer=0.015)
    part.beam((0, -0.02, 0.01), (0.01, -0.06, 0.14), 0.042, "iron", tip=0.032, sides=6)
    part.box((0.01, -0.04, 0.06), (0.092, 0.088, 0.095), "rust", chamfer=0.016, rotation=(0.18, 0, 0))
    part.box((0.01, -0.075, 0.15), (0.078, 0.082, 0.068), "steel", chamfer=0.014)
    part.beam((0.01, -0.09, 0.16), (0.02, -0.14, 0.25), 0.024, "plate", tip=0.004, sides=4)
    part.mesh("gib_severed_arm", origin=None)


def spinal_cord():
    part = Parts()
    # Articulated S-curved biomechanical spinal column with arterial conduits
    pts = [
        (0.00, 0.00, -0.17),
        (0.022, -0.018, -0.09),
        (-0.012, 0.012, -0.01),
        (-0.026, -0.015, 0.08),
        (0.015, 0.018, 0.17),
    ]
    for a, b in zip(pts[:-1], pts[1:]):
        part.beam(a, b, 0.024, "crimson", sides=6)
    for idx, (x, y, z) in enumerate(pts):
        part.box((x, y, z), (0.078, 0.064, 0.038), "bone" if idx % 2 == 0 else "steel", chamfer=0.01)
        part.beam((x, y + 0.02, z), (x, y + 0.068, z - 0.015), 0.013, "bone", tip=0.005, sides=4)
    part.mesh("gib_spinal_cord", origin=None)


def viscera_chunk():
    part = Parts()
    # Irregular glossy organic viscera & shredded plate chunk
    part.box((0, 0, 0), (0.17, 0.13, 0.12), "viscera", chamfer=0.035, rotation=(0.25, -0.30, 0.15))
    part.box((0.055, -0.035, 0.04), (0.11, 0.09, 0.09), "crimson", chamfer=0.025, rotation=(-0.3, 0.2, 0.4))
    part.box((-0.055, 0.035, -0.035), (0.095, 0.085, 0.075), "crimson", chamfer=0.02)
    part.box((-0.02, -0.045, 0.055), (0.08, 0.035, 0.06), "bone", chamfer=0.008, rotation=(0.4, 0.2, -0.2))
    part.box((0.04, 0.055, -0.02), (0.09, 0.025, 0.07), "rust", chamfer=0.006, rotation=(-0.2, 0.5, 0.1))
    part.mesh("gib_viscera_chunk", origin=None)


def hydraulic_heart():
    part = Parts()
    # Glowing arterial-amber mechanical heart core with dual hydraulic valves
    part.box((0, 0, 0), (0.145, 0.135, 0.175), "crimson", chamfer=0.038)
    part.box((0, -0.05, 0.01), (0.095, 0.068, 0.105), "amber", chamfer=0.022)
    part.box((0, 0.04, -0.01), (0.11, 0.07, 0.11), "viscera", chamfer=0.025)
    for sign in (-1, 1):
        part.beam((sign * 0.045, 0.0, 0.07), (sign * 0.068, -0.02, 0.155), 0.024, "iron", tip=0.019, sides=6)
        part.beam((sign * 0.068, -0.02, 0.135), (sign * 0.078, -0.03, 0.175), 0.015, "red", sides=6)
    part.beam((0, 0, -0.08), (0, 0.02, -0.15), 0.028, "steel", tip=0.020, sides=6)
    part.mesh("gib_hydraulic_heart", origin=None)


ASSETS = {
    "gib_skull_split": skull_split,
    "gib_ribcage": ribcage,
    "gib_severed_arm": severed_arm,
    "gib_spinal_cord": spinal_cord,
    "gib_viscera_chunk": viscera_chunk,
    "gib_hydraulic_heart": hydraulic_heart,
}


if __name__ == "__main__":
    out_dir = ROOT / "assets"
    out_dir.mkdir(exist_ok=True)
    for name, build_fn in ASSETS.items():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        scene = bpy.context.scene
        scene.unit_settings.system = "METRIC"
        scene.unit_settings.scale_length = 1.0
        scene.render.fps = 24
        scene.render.fps_base = 1.0
        scene.frame_start = 0
        scene.frame_set(0)
        build_fn()
        out_path = out_dir / f"{name}.glb"
        export_glb(out_path)
        print(f"Exported {out_path} ({out_path.stat().st_size} bytes)")
