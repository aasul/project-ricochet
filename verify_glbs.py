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


def scene_bounds(doc, positions):
    nodes = doc["nodes"]

    def vertices(indices, parents):
        for index in indices:
            node = get(nodes, index)
            require(index not in parents, "cyclic scene hierarchy")
            chain = (index, *parents)
            if "mesh" in node:
                for points in positions[node["mesh"]]:
                    for point in points:
                        for ancestor in chain:
                            point = transform(nodes[ancestor], point)
                        yield point
            yield from vertices(node.get("children", ()), chain)

    scene = get(doc["scenes"], doc["scene"])
    axes = list(zip(*vertices(scene["nodes"], ())))
    require(len(axes) == 3, "empty default scene")
    return [(min(axis), max(axis)) for axis in axes]


def contract(stem):
    if stem in CHARACTERS:
        joints = {"view_root", "grapple_hatch"}
        joints.update(f"{part}_{s}" for s in "LR"
                      for part in ("shoulder", "elbow", "wrist", CHARACTERS[stem]))
        durations = dict(idle=48, punch_left=10, punch_right=10, slam_down=22,
                         grapple_fire=18, ability_special=30)
        return durations, LEGACY_FINISHERS | FINISHERS, joints, "view_root"
    if stem in ENEMIES:
        gk = f"gk_{stem.removeprefix('enemy_')}_finisher"
        names = ("idle", "move", "attack_windup", "attack_strike")
        durations = dict(zip(names, ENEMY_CLIPS[stem]))
        durations.update(stagger=16, stagger_glory_ready=32, ragdoll_tumble=24,
                         ragdoll_wall_splat=11)
        return durations, {gk: FINISHERS[gk]}, set(ENEMIES[stem][1]), "root"
    if stem in BOSSES:
        gk = "gk_boss_finisher"
        names = ("idle", "move", "windup_slam", "windup_barrage", "phase_transition")
        durations = dict(zip(names, BOSS_CLIPS[stem]))
        durations.update(stagger_glory_ready=42, death=54, idle_phase_2=48)
        return durations, {gk: FINISHERS[gk]}, set(BOSSES[stem][1]), "root"
    return PROPS[stem][1], {}, {"root"}, "root"


def check_bounds(stem, bounds, nodes_by_name):
    bx, by, bz = bounds
    spans = [hi - lo for lo, hi in bounds]
    require(all(span > 0 and math.isfinite(span) for span in spans), "invalid mesh bounds")
    if stem in PIN_VIEWMODELS:
        root = nodes_by_name["view_root"]
        require(all(close(v, 0) for v in root.get("translation", (0, 0, 0))) and
                by[1] < 0 and bz[0] > 0 and bx[0] < 0 < bx[1] and
                0.5 < spans[0] < 1.1 and 0.2 < spans[1] < 0.6 and 0.4 < spans[2] < 0.85,
                "invalid eye origin, facing, or viewmodel scale")
    elif stem in STATIC_SPANS:
        require(all(close(lo + hi, 0, 0.002) for lo, hi in bounds), "static mesh is off-center")
        require(close(max(spans), STATIC_SPANS[stem], 0.01), "static mesh scale differs from contract")
    else:
        height = ORIGINAL_HEIGHTS.get(stem)
        if height is None:
            height = STEAM_HEIGHTS[stem] if stem in STEAM_HEIGHTS else (ENEMIES | BOSSES | PROPS)[stem][0]
        require(close(by[1], height, 0.05 if stem in STEAM_HEIGHTS else 0.005),
                f"expected {height:.2f}m above origin, exported {by[1]:.3f}m")
        if stem in HOVER_CLEARANCE:
            require(by[0] > HOVER_CLEARANCE[stem], "hover clearance is missing")
        else:
            require(close(by[0], 0, 0.002), f"base is {by[0]:.3f}m above reference floor")
        if stem in STEAM_HEIGHTS:
            require(all(close(v, 0) for v in nodes_by_name["root"].get("translation", (0, 0, 0))),
                    "world rig root is off the ground origin")
    if stem in ("biome_portal", "hazard_gravity_well"):
        width = 4.0 if stem == "biome_portal" else 2.2
        require(close(spans[0], width, 0.075), f"expected {width:.2f}m width, exported {spans[0]:.3f}m")


def inspect(path):
    stem = path.stem
    doc, payload = read_glb(path)
    check_materials(doc, payload)
    nodes = doc["nodes"]
    nodes_by_name = {node["name"]: node for node in nodes}
    parents = {nodes[child]["name"]: node["name"] for node in nodes for child in node.get("children", ())}
    for node in nodes:
        for key, size in (("translation", 3), ("rotation", 4), ("scale", 3)):
            if key in node:
                values = node[key]
                require(len(values) == size and all(math.isfinite(v) for v in values),
                        f"{node['name']}: invalid {key} transform")

    @cache
    def accessor(index):
        entry = get(doc["accessors"], index)
        view = get(doc["bufferViews"], entry["bufferView"])
        offset = entry.get("byteOffset", 0)
        layout = struct.Struct("<" + COMPONENTS[entry["componentType"]] * SIZES[entry["type"]])
        stride = view.get("byteStride", layout.size)
        count = entry["count"]
        require("sparse" not in entry and stride >= layout.size and count > 0 and
                0 <= offset <= view["byteLength"] - (count - 1) * stride - layout.size,
                f"accessor {index} points outside its bufferView")
        start = view.get("byteOffset", 0) + offset
        return [layout.unpack_from(payload, start + i * stride) for i in range(count)]

    positions = []
    for mesh in doc["meshes"]:
        mesh_points = []
        require(mesh["primitives"], "empty mesh")
        for primitive in mesh["primitives"]:
            attrs = primitive["attributes"]
            get(doc["materials"], primitive["material"])
            points = accessor(attrs["POSITION"])
            normals = accessor(attrs["NORMAL"])
            uvs = accessor(attrs["TEXCOORD_0"])
            require(len(points) == len(normals) == len(uvs) and
                    all(len(p) == 3 for p in points) and
                    all(math.isfinite(v) for rows in (points, normals, uvs) for row in rows for v in row),
                    "invalid mesh vertex attributes")
            indices = accessor(primitive["indices"])
            require(primitive.get("mode", 4) == 4 and len(indices) % 3 == 0 and
                    all(len(i) == 1 and isinstance(i[0], int) and 0 <= i[0] < len(points) for i in indices),
                    "invalid triangle indices")
            mesh_points.append(points)
        positions.append(mesh_points)

    rigs = [node for node in nodes if node.get("name", "").endswith("_rig")]
    joints = set()
    if rigs:
        rig, = rigs
        stack = list(rig["children"])
        while stack:
            node = get(nodes, stack.pop())
            if "mesh" not in node:
                require(node["name"] not in joints, "duplicate joint name")
                joints.add(node["name"])
                stack.extend(node.get("children", ()))

    if stem in (set(CHARACTERS) | ENEMIES.keys() | BOSSES.keys() | PROPS.keys()):
        durations, finishers, required_joints, impact_node = contract(path.stem)
        durations = durations | {name: f for name, (f, _) in finishers.items()}
        required_joints |= ORIGINAL_JOINTS.get(stem, {"root"} if stem not in CHARACTERS else set())
        impacts = {clip: (impact_node, impact) for clip, (_, impact) in finishers.items()}
    elif stem in STEAM_CLIPS:
        durations = STEAM_CLIPS[stem].copy()
        required_joints = {"root"} | STEAM_JOINTS[stem] if stem in STEAM_JOINTS else set()
        impacts = STEAM_IMPACTS.get(stem, {})
        if stem in STEAM_VIEWMODELS:
            required_joints = VIEW_FITTINGS[stem].copy()
            impacts = {clip: ("view_root", impact)
                       for clip, (_, impact) in (LEGACY_FINISHERS | FINISHERS).items()}
    else:
        prefix, impact_node = LEGACY_VICTIMS.get(stem, ("", ""))
        finishers = {name: timing for name, timing in LEGACY_FINISHERS.items()
                     if prefix and name.startswith(prefix)}
        if stem == "player_gauntlets":
            finishers |= STEAM_FINISHERS
        durations = ORIGINAL_CLIPS.get(stem, {}) | {clip: f for clip, (f, _) in finishers.items()}
        impacts = {clip: (impact_node, impact) for clip, (_, impact) in finishers.items()}
        required_joints = ORIGINAL_JOINTS.get(stem, set())
    pins = pin_timings(stem)
    if stem in PIN_VIEWMODELS:
        required_joints |= {"view_root", *VIEW_PARENT}
        require(parents.get("view_root") == f"{stem}_rig" and
                all(parents.get(bone) == parent for bone, parent in VIEW_PARENT.items()),
                "viewmodel arm hierarchy differs from the player rig")
    pin_root = "view_root" if stem in PIN_VIEWMODELS else "root"
    durations.update({name: duration for name, (duration, _) in pins.items()})
    impacts = impacts | {name: (pin_root, impact) for name, (_, impact) in pins.items()}
    require(required_joints <= joints, f"missing joints {required_joints - joints}")
    require(bool(joints) == bool(durations), "unexpected rig or missing rig")
    check_bounds(stem, scene_bounds(doc, positions), nodes_by_name)
    clips = {}
    for animation in doc.get("animations", []):
        name = animation["name"]
        require(name not in clips and animation["channels"], f"{name}: duplicate or empty clip")
        end = 0
        moving = False
        is_pin = name in pins
        if name.startswith("pin_"):
            require(is_pin, f"{name}: clip assigned to the wrong rig")
        contact_bone, impact = impacts.get(name, (None, None))
        contact_sampled = False
        moving_joints = set()
        targets = set()
        for channel in animation["channels"]:
            target = channel["target"]
            node = get(nodes, target["node"])
            target_pair = (target["node"], target["path"])
            require(target_pair not in targets, f"{name}: duplicate channel target {target_pair}")
            targets.add(target_pair)
            sampler = get(animation["samplers"], channel["sampler"])
            times = [time for time, in accessor(sampler["input"])]
            values = accessor(sampler["output"])
            require(sampler.get("interpolation", "LINEAR") in {"STEP", "LINEAR"} and
                    len(times) == len(values) and close(times[0], 0) and
                    all(a < b for a, b in zip(times, times[1:])) and
                    all(math.isfinite(t) and close(t * FPS, round(t * FPS)) for t in times),
                    f"{name}: invalid {FPS} FPS sample times or values")
            path_name = target["path"]
            rotation = path_name == "rotation"
            require(path_name in {"translation", "rotation", "scale"} and node["name"] in joints and
                    all(len(value) == (4 if rotation else 3) and all(math.isfinite(v) for v in value)
                        for value in values), f"{name}: invalid {node['name']} {path_name} samples")
            motion = any(not same_value(values[0], value, rotation) for value in values[1:])
            moving |= motion
            if motion:
                moving_joints.add(node["name"])
            end = max(end, round(times[-1] * FPS))
            if ((stem not in {"swarmer", "brute", "volatile_orb", "lootbox"} and name in LOOPS)
                    or (is_pin and name.endswith("_loop"))):
                require(same_value(values[0], values[-1], rotation),
                        f"{name}: {node.get('name')} {target['path']} has a loop seam")
            if motion and node["name"] == contact_bone and path_name == "translation":
                contact_sampled |= any(close(t * FPS, impact) for t in times)
        require(end > 0 and moving, f"{name}: clip has no timed motion")
        if name in durations:
            require(end == durations[name], f"{name}: expected {durations[name]}f, got {end}f")
        if impact is not None:
            require(contact_sampled, f"{name}: timed motion missing at contact frame {impact}")
            if is_pin or name not in LEGACY_FINISHERS or stem not in {"swarmer", "brute", "volatile_orb"}:
                require(type(animation.get("extras", {}).get("impactFrame")) is int and
                        animation["extras"]["impactFrame"] == impact,
                        f"{name}: missing contact metadata for frame {impact}")
        if is_pin:
            if path.stem in PIN_VIEWMODELS:
                required = {"shoulder_L", "shoulder_R", "elbow_L", "elbow_R", "wrist_L", "wrist_R"}
                mechanism = CHARACTERS.get(path.stem)
                if mechanism:
                    required.update(f"{mechanism}_{side}" for side in "LR")
                required.update(VIEW_FITTINGS.get(stem, ()))
            else:
                required = PIN_ANATOMY[name]
                if path.stem == "volatile_orb":
                    allowed = {"root", "hover", "core", "gyro", "gyro_L", "gyro_R", "core_flash"}
                    require(moving_joints <= allowed, f"{name}: unexpected Orb anatomy")
                elif path.stem == "enemy_siphon":
                    allowed = {"root", "core", "orbit", *(f"fin_{i}" for i in range(1, 4)),
                               *(f"tether_{i}" for i in range(1, 4))}
                    require(moving_joints <= allowed, f"{name}: unexpected Siphon anatomy")
            require(required <= moving_joints, f"{name}: missing motion on {required - moving_joints}")
        required_motion = CLIP_MOTION.get((stem, name), set())
        require(required_motion <= moving_joints, f"{name}: missing motion on {required_motion - moving_joints}")
        clips[name] = end

    require(durations.keys() == clips.keys(),
            f"missing clips {durations.keys() - clips.keys()}; unexpected clips {clips.keys() - durations.keys()}")
    return path.name, path.stat().st_size, len(joints), clips


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets", type=Path, nargs="?", default=Path(__file__).with_name("assets"))
    args = parser.parse_args()
    expected = (set(CHARACTERS) | ENEMIES.keys() | BOSSES.keys() | PROPS.keys() |
                ORIGINAL_HEIGHTS.keys() | STATIC_SPANS.keys() | STEAM_CLIPS.keys() |
                ORIGINAL_CLIPS.keys())
    paths = {path.stem: path for path in args.assets.glob("*.glb")}
    missing = expected - paths.keys()
    if missing:
        parser.error(f"missing exports: {', '.join(sorted(missing))}")
    results = []
    failed = False
    for stem in sorted(expected):
        path = paths[stem]
        try:
            results.append(inspect(path))
        except (OSError, ValueError, IndexError, KeyError, TypeError, struct.error) as exc:
            print(f"{path.name}: {exc}", file=sys.stderr)
            failed = True
    if failed:
        return 1
    print(f"{len(results)}/{len(expected)} GLBs PASS at {FPS} FPS with zero errors.\n")
    print("| GLB | Bytes | Bones | Animation clips (frames) |")
    print("| --- | ---: | ---: | --- |")
    for name, size, bones, clips in results:
        listing = ", ".join(f"`{clip}` ({frames})" for clip, frames in clips.items()) or "—"
        print(f"| `{name}` | {size:,} | {bones} | {listing} |")
    return 0


if __name__ == "__main__":
    sys.exit(main())
