"""Berserker armor and grounded motion on the original brute skeleton."""

from functools import partial
from math import cos, pi, sin, tau
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
from mathutils import Quaternion, Vector

from animation import Frame, ROLES, bake, envelope, smooth, walk
from glb import append_clips, hierarchy, read_glb, write_glb
from kit import Form
from production import Asset, ROOT, xyz


ACTOR = "evolution_berserker"


def restore_execution_sockets(rig, doc, group):
    parents = hierarchy(doc)
    for node in doc["nodes"]:
        name = node.get("name", "")
        if not name.startswith("SOCKET_"):
            continue
        bone = rig.data.bones[parents[name]]
        obj = bpy.data.objects.new(name,None)
        group.objects.link(obj)
        obj.parent, obj.parent_type, obj.parent_bone = rig, "BONE", bone.name
        obj.location = Vector(node.get("translation",(0,0,0))) - Vector((0,bone.length,0))
        x,y,z,w = node.get("rotation",(0,0,0,1))
        obj.rotation_mode = "QUATERNION"
        obj.rotation_quaternion = Quaternion((w,x,y,z))
        obj.empty_display_size = .085
        obj.empty_display_type = "ARROWS"
        for key,value in node.get("extras",{}).items():
            obj[key] = value


def armor(asset, rig):
    plates = Form()
    for side, sign in (("L", 1), ("R", -1)):
        shoulder = Form()
        profile = [(.62,1.78),(.91,1.81),(1.23,2.28),(1.12,2.54),(.84,2.41),(.61,2.15)]
        if sign < 0:
            profile = [(-x,z) for x,z in reversed(profile)]
        shoulder.blade(profile,.195,-.252,"oxide")
        edge = [(.98,2.24),(1.19,2.29),(1.09,2.51),(1.02,2.45)]
        if sign < 0:
            edge = [(-x,z) for x,z in reversed(edge)]
        shoulder.blade(edge,.193,-.268,"steel")
        for z in (2.12,2.29):
            shoulder.beam((.89*sign,-.252,z),(.89*sign,-.304,z),.046,"iron",sides=6)
        asset.piece(f"rage_pauldron_{side}",shoulder,bone=(rig,f"shoulder_{side}"))
        asset.socket(f"armor_mount_{side}",(.76*sign,.03,1.98),"armor",bone=(rig,f"shoulder_{side}"))
        for z in (1.34,1.57,1.82):
            plates.pipe([(.27*sign,.36,z),(.42*sign,.52,z+.12),(.30*sign,.64,z+.20)],.052,"iron",False)
            plates.beam((.34*sign,.58,z+.145),(.29*sign,.67,z+.212),.057,"hot",sides=8)
    plates.box((0,.53,1.66),(.53,.38,.68),"tread",chamfer=.080)
    for z in (1.45,1.62,1.79):
        plates.box((0,.757,z),(.30,.052,.052),"yellow",chamfer=.018)
    asset.piece("pressure_pack",plates,bone=(rig,"torso"))
    visor = Form()
    visor.panel(0,-.415,2.263,.472,.273,.088,"oxide",.064)
    visor.blade([(-.19,2.31),(.16,2.31),(.13,2.272),(-.037,2.245),(-.19,2.254)],
                -.461,-.482,"hot")
    visor.beam((-.18,-.49,2.31),(.19,-.49,2.31),.021,"iron",sides=6)
    asset.piece("rage_visor",visor,bone=(rig,"head"))
    cage = Form()
    for s in (-1,1):
        cage.pipe([(.235*s,-.445,1.40),(.285*s,-.52,1.59),(.19*s,-.477,1.78)],.038,"steel",False)
    cage.panel(0,-.467,1.65,.35,.24,.045,"oxide",.076)
    for i in range(3):
        x = -.13+i*.12
        cage.beam((x,-.50,1.53),(x+.08,-.50,1.75),.022,"iron",sides=6)
    asset.piece("breakaway_core_guard",cage,bone=(rig,"torso"))
    asset.socket("steam_exhaust",(0,.76,1.93),"effect",bone=(rig,"torso"))
    asset.socket("core_exposure",(0,-.506,1.60),"damage_region",bone=(rig,"torso"))
    asset.record["visual_states"] = {
        "normal": dict(hidden=[]),
        "injured": dict(hidden=["breakaway_core_guard"]),
        "rage": dict(hidden=["breakaway_core_guard"], pose="rage_idle"),
        "heavy_damage": dict(hidden=["breakaway_core_guard", "rage_pauldron_R"], pose="rage_idle"),
    }


def planted_legs(pose, rig, lead=0, weight=0):
    for side, sign in (("L",1),("R",-1)):
        hip,knee,ankle = (f"{joint}_{side}" for joint in ("hip","knee","ankle"))
        point = rig.data.bones[ankle].head_local.copy()
        point.x += sign*.056*weight
        point.y -= sign*lead
        pose.solve(hip,knee,ankle,point,Vector((sign*.13,-1,.13)),
                   orient=rig.data.bones[ankle].matrix_local.to_quaternion())


def motion(rig, mode, t):
    if mode == "sprint":
        pose = walk(rig,ROLES["brute"],t,1.27)
        for side,sign in (("L",1),("R",-1)):
            q = tau*t+sign*pi/2
            pose.pose(f"shoulder_{side}",(-13+31*cos(q),-9*sign,14*sign))
            pose.pose(f"elbow_{side}",(-38+14*sin(q),0,0))
        return pose
    pose = Frame(rig)
    phase = tau*t
    if mode == "activate":
        anticipation = envelope(t,.23,.10,.62)
        recoil = envelope(t,.62,.04,.91)
        settle = smooth(t/.84)
        drop,pitch,roll,yaw = .17*anticipation+.11*settle,-15*recoil+11*settle,0,0
        arms, spread, elbow = 29*anticipation-43*recoil-15*settle, 28*recoil+13*settle, -62*anticipation-21*settle
    elif mode == "idle":
        drop,pitch,roll,yaw = .11+.012*sin(phase),11+2*sin(phase),0,3*sin(phase)
        arms, spread, elbow = -15,13+4*sin(phase),-21-5*sin(phase)
    elif mode in ("hammer", "chain"):
        wind = envelope(t,.29,.12,.57)
        snap = envelope(t,.57,.035,.89)
        counter = envelope(t,.79,.012,.99) if mode == "chain" else 0
        drop,pitch,roll,yaw = .11+.12*wind+.055*snap,11-14*wind+34*snap,4*wind-8*snap,24*wind-34*snap+31*counter
        arms, spread, elbow = -15-55*wind-66*snap,13+17*wind-8*snap,-21-52*wind+11*snap
    elif mode == "stagger":
        jolt = envelope(t,.17,.04)
        drop,pitch,roll,yaw = .11+.18*jolt,11-24*jolt,20*jolt,-26*jolt
        arms, spread, elbow = -15+33*jolt,13+22*jolt,-21+11*jolt
    elif mode == "fall":
        knee = smooth(t/.73)
        tip = smooth((t-.55)/.45)
        drop,pitch,roll,yaw = .11+.38*knee,11+40*knee,-31*tip,-17*knee
        arms, spread, elbow = -15-35*knee,13+21*tip,-21-27*tip
    else:
        k = 1-smooth(t)
        drop,pitch,roll,yaw = .11+.07*k,11+18*k,-6*k,-8*k
        arms, spread, elbow = -15-25*k,13,-21-14*k

    pose.pose("root",(pitch*.44,roll*.56,yaw*.40),(.032*sin(phase),0,-drop))
    pose.pose("torso",(pitch*.62,roll*.62,yaw*.63))
    pose.pose("head",(-pitch*.47,roll*.20,-yaw*.37))
    for side,sign in (("L",1),("R",-1)):
        arm, bend = arms, elbow
        if mode == "chain":
            arm = arms if sign < 0 else -15-82*counter
            bend = elbow if sign < 0 else -21-32*counter
        elif mode == "hammer" and sign < 0:
            arm *= .38
        pose.pose(f"shoulder_{side}",(arm,-spread*sign,-7*sign))
        pose.pose(f"elbow_{side}",(bend,0,3*sign))
    planted_legs(pose,rig,.04*smooth(t/.7) if mode == "fall" else 0,min(1,drop/.11))
    return pose


def build(out):
    base = ROOT / "assets/vertical/actors/brute.glb"
    donor,_ = read_glb(base)
    bpy.ops.wm.open_mainfile(filepath=str(ROOT / "assets/vertical/source/actors/brute.blend"))
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    rig = next(obj for obj in scene.objects if obj.type == "ARMATURE")
    for track in list(rig.animation_data.nla_tracks):
        track.strips[0].action.use_fake_user = True
        rig.animation_data.nla_tracks.remove(track)
    asset = Asset(out, ACTOR, "enemy_evolution", "normal", scene=scene)
    restore_execution_sockets(rig, donor, asset.visual)
    armor(asset,rig)
    asset.box("body",(0,0,1.23),(1.42,.90,2.40),role="character_reference")
    asset.record.update(base="vertical/actors/brute.glb", center_of_mass=xyz((0,0,1.16)),
                        legacy_execution_ids=["rc_gk_brute_brute_front_core_excision"],
                        lod_base="vertical/actors/lod/brute.glb")
    clips = (
        ("rage_activate",36,"activate","ground","rage_ready",False,{"telegraph":4,"armor_exposed":12,"rage_live":23}),
        ("rage_idle",42,"idle","rage_ready","rage_ready",True,{}),
        ("rage_sprint",18,"sprint","rage_ready","rage_ready",True,{"foot_L_down":0,"foot_R_down":9}),
        ("rage_hammer",28,"hammer","rage_ready","rage_recovery",False,{"telegraph":4,"impact":16}),
        ("rage_chain",40,"chain","rage_ready","rage_recovery",False,{"telegraph":5,"impact":23,"impact_followup":32}),
        ("rage_recover",17,"recover","rage_recovery","rage_ready",False,{"recovery":12}),
        ("rage_stagger",18,"stagger","rage_ready","rage_ready",False,{"stagger":3}),
        ("rage_death",27,"fall","rage_ready","ragdoll",False,{"knee_impact":20,"ragdoll":27}),
    )
    for name,frames,mode,entry,exit,loop,events in clips:
        bake(rig,name,frames,partial(motion,rig,mode),events,loop)
        rig.animation_data.nla_tracks[-1].mute = False
        asset.clip(rig,name,frames,entry,exit,events=events,loop=loop,
                   interruptible=((0,frames),) if loop else ((max(events.values(),default=0),frames),),
                   root_motion="in_place_actor_motion_owned_by_runtime")
    asset.record["authored_foot_contacts"] = dict(method="sampled_two_bone",
                                                    sprint_stride_from="milestone Brute locomotion")
    record = asset.finish(rig)

    # Preserve legacy animation order and channels from the actual shipping GLB.
    output = out / record["file"]
    document,payload = read_glb(output)
    base_parents, new_parents = hierarchy(donor), hierarchy(document)
    for joint,parent in record["joints"].items():
        if joint in base_parents and base_parents[joint] != new_parents[joint]:
            raise ValueError(f"Berserker changed the existing {joint} hierarchy")
    base_clips = {clip["name"]: clip.get("extras", {}) for clip in donor["animations"]}
    order = {name:i for i,name in enumerate([*base_clips,*(c["id"] for c in record["clips"])])}
    with TemporaryDirectory() as tmp:
        merged = out / "models" / f"{ACTOR}.glb"
        staged = Path(tmp) / "merged.glb"
        append_clips(output,base,staged,base_clips)
        document,payload = read_glb(staged)
    document["animations"].sort(key=lambda clip:order[clip["name"]])
    write_glb(merged,document,payload)
    record["inherited_clips"] = list(base_clips)
    return [record]
