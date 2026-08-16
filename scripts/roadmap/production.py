"""Shared scene, export and metadata conventions for future-roadmap assets."""

import json
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

from arenas import collection, export, reset, save, xyz
from glb import duration, read_glb, write_glb
from kit import Form, palette, surface
from timing import FPS
from utils.rigging import add_clip

ROOT = Path(__file__).resolve().parents[2]


def write_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def material_set(out):
    materials = palette(out / "textures", texture_size=128)
    for name, color, metal, rough, emission in (
        ("concrete", (.26, .248, .221), .04, .83, 0),
        ("aggregate", (.34, .282, .211), 0, .93, 0),
        ("inclusion", (.09, .073, .058), .02, .90, 0),
        ("cyan", (.055, .59, .77), .20, .36, 2.7),
        ("violet", (.35, .125, .85), .18, .39, 2.4),
        ("green", (.14, .68, .27), .26, .34, 2.5),
    ):
        materials[name] = surface(f"roadmap_{name}", color, metal, rough, emission)
    return materials


def mesh(group, name, form, materials, origin=(0, 0, 0), bone=None):
    data = form.finish(name, materials)
    offset = Vector(origin)
    data.transform(Matrix.Translation(-offset))
    obj = bpy.data.objects.new(name, data)
    group.objects.link(obj)
    obj.location = offset
    if bone:
        rig, joint = bone
        joint_data = rig.data.bones[joint]
        obj.parent = rig
        obj.parent_type = "BONE"
        obj.parent_bone = joint
        obj.matrix_parent_inverse = (
            rig.matrix_world @ joint_data.matrix_local @ Matrix.Translation((0, joint_data.length, 0))
        ).inverted()
    return obj


def select_take(rig, name):
    for track in rig.animation_data.nla_tracks:
        track.mute = track.name != name
        if track.name == name:
            track.strips[0].frame_start = 0


class Asset:
    def __init__(self, out, asset_id, family, state="intact", *, scene=None):
        self.out = out
        self.id = asset_id
        self.scene = reset() if scene is None else scene
        self.scene.render.fps = FPS
        self.scene.frame_start = 0
        self.materials = material_set(out)
        self.visual = collection("Visual")
        self.proxy = collection("Collision")
        self.record = dict(id=asset_id, family=family, state=state,
                           file=f"models/{asset_id}.glb", source=f"source/{asset_id}.blend",
                           collision_file=None, collision=[], sockets=[], clips=[])

    def piece(self, name, form, origin=(0, 0, 0), bone=None):
        return mesh(self.visual, name, form, self.materials, origin, bone)

    def socket(self, name, point, kind, *, normal=None, bone=None):
        obj = bpy.data.objects.new(name, None)
        self.visual.objects.link(obj)
        if bone:
            rig, joint = bone
            joint_data = rig.data.bones[joint]
            obj.parent, obj.parent_type, obj.parent_bone = rig, "BONE", joint
            obj.matrix_parent_inverse = (
                rig.matrix_world @ joint_data.matrix_local @ Matrix.Translation((0, joint_data.length, 0))
            ).inverted()
        obj.location = point
        obj.empty_display_type = "ARROWS"
        obj.empty_display_size = .13
        obj["socket_type"] = kind
        item = dict(id=name, position=xyz(point), kind=kind, space="asset_rest")
        if bone:
            item["bone"] = bone[1]
            item["space"] = "node_transform"
        if normal:
            item["normal"] = xyz(normal)
        self.record["sockets"].append(item)
        return obj

    def box(self, name, center, size, *, role="solid", follows=None, create_mesh=True):
        item = dict(id=f"COL_{name}", shape="cuboid", position=xyz(center),
                    size_m=[size[0], size[2], size[1]], role=role, proxy_mesh=create_mesh)
        if follows:
            item.update(follows=follows, space="asset_rest")
        self.record["collision"].append(item)
        if create_mesh:
            form = Form()
            form.box(center, size, "iron")
            mesh(self.proxy, item["id"], form, self.materials, center)["collision_role"] = role
        return item["id"]

    def animate(self, rig, name, frames, motion, entry, exit, *, events=None, loop=False,
                interruptible=(), runtime_ik=(), root_motion="fixed_asset_origin"):
        add_clip(rig, name, frames, motion)
        self.clip(rig, name, frames, entry, exit, events=events, loop=loop,
                  interruptible=interruptible, runtime_ik=runtime_ik, root_motion=root_motion)
        return rig.animation_data.nla_tracks[-1].strips[0].action

    def clip(self, rig, name, frames, entry, exit, *, events=None, loop=False,
             interruptible=(), runtime_ik=(), root_motion="fixed_asset_origin"):
        item = dict(id=name, source=self.record["source"], file=self.record["file"],
                    skeleton=rig.name, fps=FPS, frames=frames, duration_s=round(frames / FPS, 6),
                    loop=loop, root_motion=root_motion, entry_pose=entry, exit_pose=exit,
                    event_frames=events or {},
                    events={key: round(frame / FPS, 6) for key, frame in (events or {}).items()},
                    interruptible_frames=interruptible, runtime_ik=runtime_ik)
        self.record["clips"].append(item)

    def finish(self, rig=None):
        self.scene.frame_set(0)
        self.scene["roadmap_asset"] = self.id
        for clip in self.record["clips"]:
            clip["compatible_transitions"] = [candidate["id"] for candidate in self.record["clips"]
                                              if candidate["entry_pose"] == clip["exit_pose"]]
        path = self.out / self.record["file"]
        if rig is None:
            export(path, [self.visual])
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            if rig.name not in self.visual.objects:
                self.visual.objects.link(rig)
            for obj in rig.children:
                if obj.name not in self.visual.objects:
                    self.visual.objects.link(obj)
            bpy.ops.object.select_all(action="DESELECT")
            for obj in self.visual.objects:
                obj.select_set(True)
            result = bpy.ops.export_scene.gltf(
                filepath=str(path), use_selection=True, export_format="GLB", export_extras=True,
                export_yup=True, export_animations=True, export_animation_mode="NLA_TRACKS",
                export_frame_range=False, export_anim_slide_to_zero=True, export_force_sampling=True,
                export_skins=False, export_apply=True)
            if result != {"FINISHED"}:
                raise RuntimeError(f"Animation export failed for {self.id}")
            self.record["skeleton"] = rig.name
            self.record["joints"] = {bone.name: bone.parent.name if bone.parent else None
                                     for bone in rig.data.bones}
            doc, payload = read_glb(path)
            clips = {clip["id"]: clip for clip in self.record["clips"]}
            for action in doc.get("animations", ()):
                if action["name"] in clips:
                    clip = clips.pop(action["name"])
                    if abs(duration(doc, action) - clip["duration_s"]) > 2e-6:
                        raise ValueError(f"Incorrect exported duration for {self.id}/{clip['id']}")
                    action.setdefault("extras", {})["events_seconds"] = clip["events"]
            if clips:
                raise ValueError(f"Missing exported animations for {self.id}: {list(clips)}")
            for sampler in doc.get("samplers", ()):
                if sampler.get("magFilter") == 9728:
                    sampler["minFilter"] = 9728
            write_glb(path, doc, payload)
        if self.proxy.objects:
            self.record["collision_file"] = f"collision/{self.id}.glb"
            export(self.out / self.record["collision_file"], [self.proxy], collision=True)
        self.proxy.hide_render = True
        self.proxy.hide_viewport = True
        bpy.ops.object.select_all(action="DESELECT")
        save(self.out / self.record["source"])
        return self.record
