"""Extend the original rigid actors without retargeting their shipped animations."""

from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
from mathutils import Quaternion, Vector

from animation import bake
from glb import append_clips, nodes_by_name, read_glb, write_glb
from production import Asset, ROOT


def load_actor(out, asset_id, archetype, *, family="enemy_evolution"):
    path = ROOT / "assets/vertical/source/actors" / f"{archetype}.blend"
    bpy.ops.wm.open_mainfile(filepath=str(path))
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    rig = next(obj for obj in scene.objects if obj.type == "ARMATURE")
    for track in list(rig.animation_data.nla_tracks):
        track.strips[0].action.use_fake_user = True
        rig.animation_data.nla_tracks.remove(track)
    asset = Asset(out,asset_id,family,"normal",scene=scene)
    asset.record["base"] = f"vertical/actors/{archetype}.glb"
    donor,_ = read_glb(ROOT / "assets" / asset.record["base"])
    nodes = nodes_by_name(donor)
    parents = {child: p for p,node in enumerate(donor["nodes"]) for child in node.get("children",())}
    for name,i in nodes.items():
        if not name.startswith("SOCKET_") or name in scene.objects:
            continue
        node = donor["nodes"][i]
        joint = donor["nodes"][parents[i]]["name"]
        bone = rig.data.bones[joint]
        obj = bpy.data.objects.new(name,None)
        asset.visual.objects.link(obj)
        obj.parent,obj.parent_type,obj.parent_bone = rig,"BONE",joint
        obj.location = Vector(node.get("translation",(0,0,0))) - Vector((0,bone.length,0))
        x,y,z,w = node.get("rotation",(0,0,0,1))
        obj.rotation_mode = "QUATERNION"
        obj.rotation_quaternion = Quaternion((w,x,y,z))
        obj.empty_display_size = .085
        obj.empty_display_type = "ARROWS"
        for key,value in node.get("extras",{}).items():
            obj[key] = value
    return asset,rig


def sampled_clip(asset, rig, name, frames, entry, exit, sampler, *, events=None, loop=False,
                 runtime_ik=(), interrupts=None):
    bake(rig,name,frames,sampler,events,loop)
    rig.animation_data.nla_tracks[-1].mute = False
    if interrupts is None:
        interrupts = ((max((events or {}).values(),default=0),frames),)
    asset.clip(rig,name,frames,entry,exit,events=events,loop=loop,interruptible=interrupts,
               runtime_ik=runtime_ik,root_motion="in_place_actor_motion_owned_by_runtime")


def finish_actor(asset, rig):
    record = asset.finish(rig)
    base = ROOT / "assets" / record["base"]
    output = asset.out / record["file"]
    donor,_ = read_glb(base)
    base_clips = {clip["name"]: clip.get("extras", {}) for clip in donor["animations"]}
    order = {name:i for i,name in enumerate([*base_clips,*(c["id"] for c in record["clips"])])}
    with TemporaryDirectory() as tmp:
        staged = Path(tmp) / "merged.glb"
        append_clips(output,base,staged,base_clips)
        document,payload = read_glb(staged)
    document["animations"].sort(key=lambda clip:order[clip["name"]])
    write_glb(output,document,payload)
    record["inherited_clips"] = list(base_clips)
    return record
