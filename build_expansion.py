import sys
from pathlib import Path

import bpy

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

import bosses
import characters
import enemies_extra
import shrines
from timing import FINISHERS, FPS, LEGACY_FINISHERS, PIN_VIEWMODELS, STEAM_FINISHERS, pin_timings
from utils.export import export_glb

ASSETS = {**characters.ASSETS, **enemies_extra.ASSETS, **bosses.ASSETS, **shrines.ASSETS}


def check_contact_keys(rig, bone, timings):
    animation = rig.animation_data
    for name, (duration, impact) in timings.items():
        strip = animation.nla_tracks[name].strips[0]
        action = strip.action
        if hasattr(strip, "action_slot"):
            curves = action.layers[0].strips[0].channelbag(strip.action_slot).fcurves
        else:
            curves = action.fcurves
        location = rig.pose.bones[bone].path_from_id("location")
        if strip.action_frame_start != 0 or strip.action_frame_end != duration:
            raise ValueError(f"{rig.name}/{name}: expected frames 0 through {duration}")
        if not any(key.co.x == impact for curve in curves if curve.data_path == location
                   for key in curve.keyframe_points):
            raise ValueError(f"{rig.name}/{name}: missing {bone} position key at frame {impact}")


def build_asset(directory, name, build, *, durations=None, impacts=None):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = FPS
    scene.render.fps_base = 1.0
    scene.frame_start = 0
    scene.frame_set(0)
    build()

    finishers = {}
    contact_keys = {}
    bone = "view_root" if name in PIN_VIEWMODELS else "root"
    if name in characters.ASSETS:
        finishers = LEGACY_FINISHERS | FINISHERS
    elif name in enemies_extra.ASSETS:
        clip = f"gk_{name.removeprefix('enemy_')}_finisher"
        finishers = {clip: FINISHERS[clip]}
    elif name in bosses.ASSETS:
        finishers = {"gk_boss_finisher": FINISHERS["gk_boss_finisher"]}
    elif name == "player_gauntlets":
        finishers = LEGACY_FINISHERS | STEAM_FINISHERS
    elif name in ("swarmer", "brute", "volatile_orb"):
        enemy = "orb" if name == "volatile_orb" else name
        contact_keys = {clip: timing for clip, timing in LEGACY_FINISHERS.items()
                        if clip.startswith(f"gk_{enemy}_")}

    pins = pin_timings(name)
    if durations or pins or finishers or contact_keys or impacts:
        rig = next(obj for obj in scene.objects if obj.type == "ARMATURE")
        if durations or name in PIN_VIEWMODELS:
            tracks = rig.animation_data.nla_tracks
            if durations and set(tracks.keys()) != durations.keys():
                raise ValueError(f"{name}: NLA tracks differ from the timing contract")
            # The exporter unmutes each track in isolation. Keep the scene in rest pose
            # while every track occupies its own frame-zero interval.
            for track in tracks:
                strip, = track.strips
                duration = durations[track.name] if durations else strip.action_frame_end
                if (strip.action_frame_start, strip.action_frame_end) != (0, duration):
                    raise ValueError(f"{name}/{track.name}: expected frames 0 through {duration}")
                strip.frame_start = 0
                strip.frame_end = duration
                if (strip.frame_start, strip.frame_end, strip.scale) != (0, duration, 1):
                    raise ValueError(f"{name}/{track.name}: strip is not aligned to its action")
                track.mute = True
            scene.frame_end = int(max(track.strips[0].frame_end for track in tracks))
        if pins or finishers:
            check_contact_keys(rig, bone, pins | finishers)
        if contact_keys:
            check_contact_keys(rig, "hover" if name == "volatile_orb" else bone, contact_keys)
        for clip, (joint, impact) in (impacts or {}).items():
            check_contact_keys(rig, joint, {clip: (durations[clip], impact)})
    clip_impacts = {clip: impact for clip, (_, impact) in
                    (finishers | pins | (impacts or {})).items()}
    export_glb(directory / f"{name}.glb", clip_impacts=clip_impacts)


def build_all():
    directory = ROOT / "assets"
    directory.mkdir(exist_ok=True)
    for name, build in ASSETS.items():
        build_asset(directory, name, build)


if __name__ == "__main__":
    build_all()
