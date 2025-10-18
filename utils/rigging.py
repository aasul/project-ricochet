from dataclasses import dataclass
from math import radians

import bpy
from mathutils import Euler, Matrix, Vector


@dataclass(frozen=True)
class Pose:
    """Relative offsets in meters and XYZ angles in degrees, along model rest axes."""

    offset: tuple[float, float, float] = (0, 0, 0)
    angles: tuple[float, float, float] = (0, 0, 0)
    scale: float = 1.0


def armature(name, joints):
    """Joints map each bone name to its head, tail, and parent bone name."""

    skeleton = bpy.data.armatures.new(name)
    rig = bpy.data.objects.new(name, skeleton)
    bpy.context.scene.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    rig.show_in_front = True
    bpy.ops.object.mode_set(mode="EDIT")
    for bone_name, (head, tail, parent) in joints.items():
        bone = skeleton.edit_bones.new(bone_name)
        bone.head, bone.tail = head, tail
        bone.use_deform = False
        if parent:
            bone.parent = skeleton.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    rig.select_set(False)
    return rig


def mount(rig, bone_name, parts):
    bone = rig.data.bones[bone_name]
    obj = parts.mesh(f"{bone_name}_mesh", bone.head_local)
    obj.parent = rig
    obj.parent_type = "BONE"
    obj.parent_bone = bone_name
    # Blender's object-parent transform starts at the bone tail. Keep the
    # mesh origin at the authored joint while preserving its rest placement.
    tail_matrix = bone.matrix_local @ Matrix.Translation((0, bone.length, 0))
    obj.matrix_parent_inverse = (rig.matrix_world @ tail_matrix).inverted()
    return obj


def add_clip(rig, name, duration, motion):
    """Key poses on frames 0 through duration and place the Action in a named NLA track."""

    animation = rig.animation_data_create()
    action = bpy.data.actions.new(name)
    animation.action = action
    for bone_name, keys in motion.items():
        bone = rig.pose.bones[bone_name]
        bone.rotation_mode = "QUATERNION"
        basis = bone.bone.matrix_local.to_quaternion()
        inverse = basis.inverted()
        frames = {0: Pose(), duration: Pose(), **keys}
        previous = None
        for frame, pose in sorted(frames.items()):
            rotation = Euler(tuple(radians(angle) for angle in pose.angles)).to_quaternion()
            rotation = inverse @ rotation @ basis
            if previous is not None:
                rotation.make_compatible(previous)
            previous = rotation
            bone.location = inverse @ Vector(pose.offset)
            bone.rotation_quaternion = rotation
            bone.scale = (pose.scale,) * 3
            for channel in ("location", "rotation_quaternion", "scale"):
                bone.keyframe_insert(data_path=channel, frame=frame, group=bone_name)
        bone.matrix_basis = Matrix.Identity(4)

    start = 1 + max((int(strip.frame_end) for track in animation.nla_tracks
                     for strip in track.strips), default=0)
    slot = animation.action_slot if hasattr(animation, "action_slot") else None
    animation.action = None
    track = animation.nla_tracks.new()
    track.name = name
    strip = track.strips.new(name, start, action)
    if slot is not None:
        strip.action_slot = slot
    strip.extrapolation = "NOTHING"
    bpy.context.scene.frame_end = int(strip.frame_end)
