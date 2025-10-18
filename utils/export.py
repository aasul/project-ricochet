import json
import struct
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy


def _finalize_glb(source, destination, clip_impacts):
    # Blender emits NEAREST_MIPMAP_NEAREST for Closest. Keep the original
    # binary payload and use NEAREST for both GLB sampler filters.
    with source.open("rb") as handle:
        magic, version, _ = struct.unpack("<4sII", handle.read(12))
        length, chunk = struct.unpack("<I4s", handle.read(8))
        if (magic, version, chunk) != (b"glTF", 2, b"JSON"):
            raise ValueError(f"Unexpected GLB header in {source.name}")
        document = json.loads(handle.read(length))
        payload = handle.read()

    for sampler in document.get("samplers", ()):
        if sampler.get("magFilter") == 9728:
            sampler["minFilter"] = 9728
    for animation in document.get("animations", ()):
        name = animation.get("name")
        if name in clip_impacts:
            animation.setdefault("extras", {})["impactFrame"] = clip_impacts[name]
    encoded = json.dumps(document, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    encoded += b" " * (-len(encoded) % 4)
    header = struct.pack("<4sIII4s", magic, version, 20 + len(encoded) + len(payload),
                         len(encoded), b"JSON")
    destination.write_bytes(header + encoded + payload)


def export_glb(path, *, clip_impacts=None):
    """Export the scene and optionally mark clip contact frames relative to frame zero."""
    bpy.context.scene.frame_set(0)
    with TemporaryDirectory(dir=path.parent) as directory:
        raw = Path(directory) / path.name
        fixed = raw.with_suffix(".fixed.glb")
        result = bpy.ops.export_scene.gltf(
            filepath=str(raw),
            check_existing=False,
            export_format="GLB",
            export_image_format="AUTO",
            export_yup=True,
            export_apply=True,
            export_animations=True,
            export_animation_mode="NLA_TRACKS",
            export_frame_range=False,
            export_anim_slide_to_zero=True,
            export_force_sampling=True,
            export_skins=False,
        )
        if result != {"FINISHED"}:
            raise RuntimeError(f"GLB export failed for {path.name}: {result}")
        _finalize_glb(raw, fixed, clip_impacts or {})
        fixed.replace(path)
