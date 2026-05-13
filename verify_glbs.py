"""Inspect the project's rigid, uncompressed Blender GLBs with standard Python."""

import argparse
import json
import math
import struct
import sys
from functools import cache
from pathlib import Path

from timing import (
    FINISHERS, FPS, LEGACY_FINISHERS, PIN_VIEWMODELS, STEAM_CLIPS, STEAM_FINISHERS,
    STEAM_IMPACTS, STEAM_VIEWMODELS, VIEW_COMBAT, pin_timings,
)

CHARACTERS = {
    "char_reaper_claws": "blade",
    "char_volt_tethers": "coil",
    "char_colossus_hammers": "piston",
}
ENEMIES = {
    "enemy_stalker": (1.35, ("scythe_L", "scythe_R")),
    "enemy_shieldbearer": (1.85, ("shield", "baton")),
    "enemy_mortar": (1.65, ("turret", "barrel")),
    "enemy_siphon": (1.50, ("fin_1", "fin_2", "fin_3", "tether_1", "tether_2", "tether_3")),
}
BOSSES = {
    "boss_warden": (3.4, ("saw_R", "claw_L", "furnace")),
    "boss_overlord": (4.6, ("reactor", "halo", "piston_upper_L", "piston_upper_R",
                            "piston_lower_L", "piston_lower_R")),
}
PROPS = {
    "shrine_blood": (2.2, {"idle_active": 60, "activate": 38, "idle_depleted": 72}),
    "relic_pedestal": (1.8, {"idle_hover": 72, "claim": 32}),
}
ENEMY_CLIPS = {
    "enemy_stalker": (36, 16, 14, 16),
    "enemy_shieldbearer": (56, 32, 23, 19),
    "enemy_mortar": (60, 30, 29, 20),
    "enemy_siphon": (96, 56, 24, 23),
}
BOSS_CLIPS = {
    "boss_warden": (60, 40, 35, 38, 52),
    "boss_overlord": (64, 40, 38, 40, 60),
}
LEGACY_VICTIMS = {
    "swarmer": ("gk_swarmer_", "root"),
    "brute": ("gk_brute_", "root"),
    "volatile_orb": ("gk_orb_", "hover"),
    "player_gauntlets": ("gk_", "view_root"),
}
ORIGINAL_CLIPS = {
    "player_gauntlets": {name: duration for name, duration in VIEW_COMBAT.items()
                         if name != "ability_special"},
    "swarmer": dict(idle=42, run=16, stagger=16, flail=24, stagger_glory_ready=32,
                    ragdoll_tumble=24, ragdoll_wall_splat=10),
    "brute": dict(idle=60, walk=32, windup=30, stagger=22, stagger_glory_ready=40,
                  ragdoll_tumble=28, ragdoll_wall_splat=12),
    "volatile_orb": dict(hover_idle=96, pulse_critical=20, stagger_glory_ready=24,
                         ragdoll_tumble=20, ragdoll_wall_splat=8),
    "lootbox": dict(spawn_drop=18, idle_closed=48, open=24, idle_open=48),
}
ORIGINAL_HEIGHTS = {
    "brute": 2.40, "swarmer": 1.20, "volatile_orb": 1.024, "lootbox": 0.90,
    "spike_pillar": 3.0, "explosive_barrel": 1.20,
}
ORIGINAL_JOINTS = {
    "brute": {"root", "torso", "head", "wrist_L", "wrist_R"},
    "swarmer": {"root", "torso", "head", "jaw", "elbow_L", "elbow_R"},
    "volatile_orb": {"root", "hover", "core", "gyro", "gyro_L", "gyro_R", "core_flash"},
    "lootbox": {"root", "core", "lid"},
    "shrine_blood": {"root", "heart", "cage_L", "cage_R"},
    "relic_pedestal": {"root", "gimbal", "relic"},
}
STATIC_SPANS = {
    "debris_armor_plate": 0.290, "debris_core_shard": 0.189, "debris_piston": 0.276,
    "debris_rusted_cube": 0.184, "debris_spike_cluster": 0.214, "debris_vent": 0.242,
    "gib_hydraulic_heart": 0.335, "gib_ribcage": 0.254, "gib_severed_arm": 0.421,
    "gib_skull_split": 0.243, "gib_spinal_cord": 0.378, "gib_viscera_chunk": 0.218,
    "debris_cryo_shard": 0.45, "debris_reactor_coil": 0.50, "pickup_scrap_cell": 0.42,
}
VIEW_FITTINGS = {
    "char_bastion_shield": {"shield_plate", "buckler_wing_L", "piston_R"},
    "char_vulcan_pilebunker": {"stake_L", "stake_R", "vent_L", "vent_R"},
    "mod_pilebunker_lances": {"lance_L", "lance_R"},
    "mod_gravity_palms": {"ring_L", "ring_R", "emitter_L", "emitter_R"},
    "mod_arc_knuckles": {"coil_L", "coil_R", "arc_tip_L", "arc_tip_R"},
}
STEAM_HEIGHTS = {
    "forge_terminal": 2.40, "biome_portal": 4.80, "shrine_cursed_contract": 2.60,
    "hazard_laser_pylon": 3.20, "hazard_crusher_piston": 4.0, "hazard_gravity_well": 0.88,
    "hazard_cryo_mine": 1.50, "hazard_bounce_bumper": 2.10, "enemy_splitter": 1.70,
    "enemy_phaser": 1.85, "boss_cryo_archon": 4.0, "boss_apex_colossus": 5.20,
}
STEAM_JOINTS = {
    "forge_terminal": {"blueprint", "hammer", "hammer_stage"},
    "biome_portal": {"ring_outer", "ring_inner", "core_iris"},
    "shrine_cursed_contract": {"crystal", "cage_upper", "cage_lower"},
    "hazard_laser_pylon": {"turret_head", "emitter_L", "emitter_R"},
    "hazard_crusher_piston": {"piston_head", "warning_lamp", "ram_stage_upper", "ram_stage_lower"},
    "hazard_gravity_well": {"grav_ring", "singularity_core"},
    "hazard_cryo_mine": {"core_crystal"},
    "hazard_bounce_bumper": {"bumper_ring", "cap"},
    "enemy_splitter": {"shell_L", "shell_R", "core_inner"},
    "enemy_phaser": {"wing_L", "wing_R", "blade_L", "blade_R"},
    "boss_cryo_archon": {"crown", "core_prism", "emitter_L", "emitter_R", *(f"lance_{i}" for i in range(1, 5))},
    "boss_apex_colossus": {"reactor_core", "arm_hammer_L", "arm_claw_R", "mortar_rack_L",
                           "mortar_rack_R", "jaw_visor", "cage_L", "cage_R"},
}
CLIP_MOTION = {
    ("boss_cryo_archon", "phase_transition"): {"crown", "lance_1", "lance_2", "lance_3", "lance_4"},
    ("boss_apex_colossus", "phase_transition"): {"reactor_core", "cage_L", "cage_R",
                                               "mortar_rack_L", "mortar_rack_R"},
    ("forge_terminal", "forge_hammer"): {"hammer", "hammer_stage", "blueprint"},
    ("hazard_crusher_piston", "slam_impact"): {"piston_head", "ram_stage_upper", "ram_stage_lower"},
}
VIEW_PARENT = {
    **{f"shoulder_{side}": "view_root" for side in "LR"},
    **{f"elbow_{side}": f"shoulder_{side}" for side in "LR"},
    **{f"wrist_{side}": f"elbow_{side}" for side in "LR"},
    "grapple_hatch": "wrist_L",
}
HOVER_CLEARANCE = {"boss_overlord": 0.15, "enemy_siphon": 0.15, "volatile_orb": 0.05,
                   "boss_cryo_archon": 0.45}
PIN_ANATOMY = {
    "pin_swarmer_loop": {"jaw", "shoulder_L", "shoulder_R"},
    "pin_swarmer_smash": {"shoulder_L", "shoulder_R"},
    "pin_swarmer_gore": {"jaw", "head"},
    "pin_stalker_loop": {"scythe_L", "scythe_R", "spark_L", "spark_R"},
    "pin_stalker_smash": {"scythe_L", "scythe_R"},
    "pin_stalker_gore": {"scythe_R", "thorax"},
    "pin_brute_loop": {"shoulder_L", "shoulder_R"},
    "pin_brute_smash": {"torso", "head"},
    "pin_brute_gore": {"wrist_R", "head"},
    "pin_orb_loop": {"hover", "gyro", "core"},
    "pin_orb_gore": {"hover", "gyro_L", "gyro_R", "core", "core_flash"},
    "pin_siphon_loop": {"orbit", "core", "tether_2", "tether_3"},
    "pin_siphon_gore": {"core", "fin_2", "fin_3", "tether_2", "tether_3"},
    "pin_shield_crush_counter": {"shield", "viewport"},
    "pin_mortar_press_counter": {"turret", "barrel", "leg_1", "leg_2", "leg_3", "muzzle_flash"},
}
LOOPS = {"idle", "move", "stagger_glory_ready", "ragdoll_tumble", "idle_phase_2",
         "idle_active", "idle_depleted", "idle_hover", "idle_dormant", "idle_open", "idle_closed",
         "idle_spin", "idle_raised", "idle_pull", "idle_pulse"}
TIME_ERROR = 0.00001
SIZES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
COMPONENTS = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read_glb(path):
    data = path.read_bytes()
    require(len(data) >= 28, "truncated GLB")
    require(struct.unpack_from("<4sII", data) == (b"glTF", 2, len(data)), "invalid GLB header")
    size, tag = struct.unpack_from("<I4s", data, 12)
    end = 20 + size
    require(tag == b"JSON" and size % 4 == 0 and end + 8 <= len(data), "invalid JSON chunk")
    doc = json.loads(data[20:end])
    size, tag = struct.unpack_from("<I4s", data, end)
    require(tag == b"BIN\0" and size % 4 == 0 and end + 8 + size == len(data),
            "invalid BIN chunk")
    require(doc["asset"]["version"] == "2.0", "expected glTF 2.0")
    compression = {"KHR_draco_mesh_compression", "EXT_meshopt_compression", "KHR_meshopt_compression"}
    require(not compression.intersection(doc.get("extensionsUsed", [])),
            "mesh compression is incompatible with the rigid asset contract")
    require(not doc.get("skins"), "expected rigid bone parenting")
    buffer, = doc["buffers"]
    require("uri" not in buffer and 0 <= size - buffer["byteLength"] <= 3, "invalid embedded buffer")
    for view in doc["bufferViews"]:
        offset = view.get("byteOffset", 0)
        require(view["buffer"] == 0 and 0 <= offset < offset + view["byteLength"] <= buffer["byteLength"],
                "bufferView points outside the embedded buffer")
    return doc, memoryview(data)[end + 8:]


def get(items, index):
    require(isinstance(index, int) and 0 <= index < len(items), f"invalid index {index}")
    return items[index]


def check_materials(doc, payload):
    require(doc.get("meshes") and doc.get("materials"), "missing meshes or materials")
    for image in doc["images"]:
        view = get(doc["bufferViews"], image["bufferView"])
        start = view.get("byteOffset", 0)
        require(image["mimeType"] == "image/png" and view["byteLength"] >= 24 and
                payload[start:start + 8] == b"\x89PNG\r\n\x1a\n", "expected embedded PNG")
        width, height = struct.unpack_from(">II", payload, start + 16)
        require(width == height and width in (16, 32), "unexpected pixel texture dimensions")
    for texture in doc["textures"]:
        get(doc["images"], texture["source"])
        sampler = get(doc["samplers"], texture["sampler"])
        require(sampler.get("magFilter") == sampler.get("minFilter") == 9728,
                "texture does not use nearest-neighbor filtering")
    for material in doc["materials"]:
        base = material["pbrMetallicRoughness"]["baseColorTexture"]
        get(doc["textures"], base["index"])
        if "emissiveTexture" in material:
            get(doc["textures"], material["emissiveTexture"]["index"])


def close(a, b, tol=TIME_ERROR):
    return math.isclose(a, b, abs_tol=tol, rel_tol=0)


def same_value(first, last, rotation):
    if rotation:
        return close(abs(sum(a * b for a, b in zip(first, last))), 1, 0.0001)
    return all(close(a, b, 0.0001) for a, b in zip(first, last))


def transform(node, point):
    require("matrix" not in node, "expected Blender TRS node")
    x, y, z = (a * b for a, b in zip(node.get("scale", (1, 1, 1)), point))
    qx, qy, qz, qw = node.get("rotation", (0, 0, 0, 1))
    tx, ty, tz = 2 * (qy * z - qz * y), 2 * (qz * x - qx * z), 2 * (qx * y - qy * x)
    rotation = (x + qw * tx + qy * tz - qz * ty, y + qw * ty + qz * tx - qx * tz,
                z + qw * tz + qx * ty - qy * tx)
    return tuple(a + b for a, b in zip(rotation, node.get("translation", (0, 0, 0))))


