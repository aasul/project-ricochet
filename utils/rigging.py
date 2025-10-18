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

