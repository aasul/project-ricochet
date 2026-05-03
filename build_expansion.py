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

