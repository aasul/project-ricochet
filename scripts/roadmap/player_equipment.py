"""Rigid third-person equipment derived from the shipped viewmodels."""

import bpy
from mathutils import Matrix, Vector

from arenas import reset
from environment_review import pedestal
from player_body import SIDES, skeleton
from production import Asset, ROOT
from review import append_visual, save_review, studio


DONORS = (
    "char_reaper_claws", "char_volt_tethers", "char_colossus_hammers",
    "char_bastion_shield", "char_vulcan_pilebunker", "mod_pilebunker_lances",
    "mod_gravity_palms", "mod_arc_knuckles",
)


def equipment(out, donor):
    asset = Asset(out,f"replay_gear_{donor}","replay_equipment","mounted")
    path = ROOT / "assets/vertical/source/actors" / f"{donor}.blend"
    with bpy.data.libraries.load(str(path),link=False) as (source,dest):
        dest.objects = [name for name in source.objects if name.endswith(("_mesh","_rig"))]
    rig = next(obj for obj in dest.objects if obj.type == "ARMATURE")
    for track in rig.animation_data.nla_tracks:
        track.mute = True
    for obj in dest.objects:
        asset.scene.collection.objects.link(obj)
    asset.scene.frame_set(0)
    bpy.context.view_layer.update()
    bones = skeleton()
    mounts = []
    for side,sign in SIDES:
        wrist = f"wrist_{side}"
        point,tail,_ = bones[wrist]
        donor_bone = rig.data.bones[wrist]
        scale = Matrix.Scale(.86,4)
        translate = Matrix.Translation(-donor_bone.head_local)
        correction = (donor_bone.tail_local-donor_bone.head_local).rotation_difference(
            Vector(tail)-Vector(point)).to_matrix().to_4x4()
        fit = correction @ scale @ translate
        mount = asset.socket(f"device_{side}",(sign*.29,0,0),"equipment_root")
        mounts.append(dict(node=mount.name, body_socket=f"equipment_wrist_{side}",
                           replace_nodes=[f"player_gauntlet_{side}"]+
                           (["player_grapple_hatch"] if side=="L" else [])))
        for obj in dest.objects:
            if obj.type != "MESH":
                continue
            bone = rig.data.bones[obj.parent_bone]
            if bone.name != wrist and wrist not in {parent.name for parent in bone.parent_recursive}:
                continue
            data = obj.data.copy()
            data.transform(fit @ rig.matrix_world.inverted() @ obj.matrix_world)
            piece = bpy.data.objects.new(f"equipment_{obj.parent_bone}",data)
            asset.visual.objects.link(piece)
            piece.parent = mount
        contact = fit @ donor_bone.tail_local
        socket = asset.socket(f"equipment_contact_{side}",
                              Vector(mount.location)+contact,"reference_contact")
        socket.parent = mount
        socket.location = contact
    for obj in dest.objects:
        bpy.data.objects.remove(obj,do_unlink=True)
    asset.record.update(first_person_base=f"vertical/actors/{donor}.glb",
                        replay_mounts=mounts,visual_only=True,
                        fit_scale=.86,paired_execution_uses_live_contact=True)
    return asset.finish()


def build(out):
    assets = [equipment(out,donor) for donor in DONORS]
    scene = reset()
    pedestal(out,scene,11,6)
    for index,asset in enumerate(assets):
        x,y = 2.0 * (index%4-1.5), 1.65 * (index//4)
        body = append_visual(out,"replay_player_body",(x,y,0),-.16 if index < 4 else -.36,
                             take="body_idle",
                             hidden=("player_gauntlet_L","player_gauntlet_R","player_grapple_hatch"))
        outfit = append_visual(out,asset["id"])
        for mount in asset["replay_mounts"]:
            target = next(obj for obj in body.users_collection[0].objects
                          if obj.name.split(".")[0] == mount["body_socket"])
            device = next(obj for obj in outfit.users_collection[0].objects
                          if obj.name.split(".")[0] == mount["node"])
            device.parent = target
            device.matrix_parent_inverse = Matrix.Identity(4)
            device.matrix_basis = Matrix.Identity(4)
    studio(scene,(1.25,-8.65,5.05),(0,.90,.93),42,1080,540)
    review = save_review(out,scene,"replay_alternate_equipment",[0])
    return dict(assets=assets,reviews=[review])
