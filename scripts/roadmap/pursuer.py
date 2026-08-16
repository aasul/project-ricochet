"""Persistent Pursuer armor and traversal/combat extensions on the brute rig."""

from functools import partial
from math import sin, tau
from random import Random

import bpy
from animation import Frame, ROLES, envelope, reaction, smooth, walk
from enemy_assets import finish_actor, load_actor, sampled_clip
from kit import Form, surface
from production import Asset


ID = "rival_pursuer"


def pursuer_motion(rig, mode, side, t):
    role=ROLES["brute"]
    if mode in ("stalk","sprint","injured"):
        pose=walk(rig,role,t,{"stalk":.55,"sprint":1.18,"injured":.49}[mode])
        lag = .42 if mode == "injured" else 0
        pose.pose("torso",(8+lag*17,lag*24+4*sin(t*tau),8*side*sin(t*tau+.40)))
        pose.pose("head",(-10-lag*5,2*side,-7*side*sin(t*tau+.40)))
        pose.pose("shoulder_L",(-24+19*sin(t*tau),-12,8))
        return pose
    if mode in ("hit","knockback","death","ragdoll","vulnerable"):
        return reaction(rig,role,t,mode,side)
    pose=Frame(rig)
    ready=envelope(t,.24,.16,.56)
    drive=envelope(t,.56,.07,.91)
    release=smooth((t-.50)/.50)
    if mode in ("enter","retreat"):
        phase=1-smooth(t) if mode=="enter" else smooth(t)
        pose.pose("root",(8+11*phase,9*side*phase,-18*side*phase),(0,0,-.16-.052*phase))
        pose.pose("torso",(11*phase,4*side*phase,-19*side*phase))
        pose.pose("head",(-13*phase,0,43*side*phase))
        pose.pose("shoulder_L",(8-17*phase,9*phase,0))
        pose.pose("shoulder_R",(-17*phase,-7*side,0))
        return pose
    if mode in ("grapple","climb","pillar","mantle","ledge","wall_run","wall_jump"):
        drive *= .71 if mode=="ledge" else 1
        pose.pose("root",(11*ready-21*drive,21*side*drive,13*side*drive),
                  (.062*side*ready,0,-.154*ready+.077*drive))
        pose.pose("torso",(18*ready-12*drive,8*side*drive,18*side*drive))
        pose.pose("head",(-9*ready+12*drive,0,-12*side*drive))
        pose.pose("shoulder_L",(-104*drive-28*ready,5*drive,15*ready))
        pose.pose("elbow_L",(-49*ready+25*drive,0,6*drive))
        pose.pose("wrist_L",(20*ready-17*drive,-8*drive,0))
        pose.pose("shoulder_R",(-96*drive if mode in ("mantle","ledge") else 33*drive,-13*drive,-11*drive))
        pose.pose("elbow_R",(-22*ready-43*drive,0,3*drive))
    else:
        power = .60 if mode in ("parry","defend") else 1.04 if mode=="hammer" else .84
        pose.pose("root",(-10*ready+19*drive,6*side*drive,-14*side*ready),
                  (.024*side*drive,0,-.126*ready-.054*drive))
        pose.pose("torso",(-14*ready+27*drive,9*side*ready,29*side*ready-42*side*drive))
        pose.pose("head",(12*ready-22*drive,-6*side*drive,-28*side*ready+25*side*drive))
        lead,other=("L","R") if side>0 else ("R","L")
        pose.pose(f"shoulder_{lead}", (26*ready-104*drive*power,-14*side*ready,19*side*drive))
        pose.pose(f"elbow_{lead}", (-61*ready-29*drive if mode=="parry" else -54*ready+13*drive,0,13*side*drive))
        pose.pose(f"wrist_{lead}", (16*ready-21*drive,12*drive*side,0))
        pose.pose(f"shoulder_{other}",(-28*ready+32*drive,-8*drive,-14*side*drive))
    for s,sign in (("L",1),("R",-1)):
        pose.pose(f"hip_{s}",(22*ready-33*drive*sign*side,7*sign*ready,0))
        pose.pose(f"knee_{s}",(-26*ready-24*drive,0,0))
        pose.pose(f"ankle_{s}",(12*drive-9*release,0,0))
    return pose


def scar_mask(asset,rig):
    size = 128
    rng = Random(711)
    pixels = [0.0]*(size*size*4)
    for lane in range(4):
        for x in range(11+lane*8,111-lane*3):
            progress = x/size
            y = round(23+lane*15+38*progress+3*sin(x*.096+lane))
            if rng.random() < .12:
                continue
            for offset,color in ((-1,(.54,.37,.25,.82)),(0,(.14,.067,.044,1)),
                                 (1,(.48,.50,.49,.87)),(2,(.27,.29,.28,.55))):
                i = ((y+offset)*size+x)*4
                pixels[i:i+4] = color
    image = bpy.data.images.new("pursuer_armor_scar_mask",width=size,height=size,alpha=True)
    image.pixels.foreach_set(pixels)
    image.pack()
    material = surface("pursuer_scar_mask_material",(.46,.40,.34),.61,.51)
    material.surface_render_method = "DITHERED"
    shader = material.node_tree.nodes.get("Principled BSDF")
    texture = material.node_tree.nodes.new("ShaderNodeTexImage")
    texture.image = image
    texture.extension = "CLIP"
    material.node_tree.links.new(texture.outputs["Color"],shader.inputs["Base Color"])
    material.node_tree.links.new(texture.outputs["Alpha"],shader.inputs["Alpha"])
    asset.materials["scar_mask"] = material
    form = Form()
    form._add([(-.27,-.559,1.52),(.27,-.559,1.52),(.27,-.559,1.87),(-.27,-.559,1.87)],
              [(0,1,2,3)],"scar_mask")
    overlay = asset.piece("pursuer_scar_mask",form,bone=(rig,"torso"))
    for uv,position in zip(overlay.data.uv_layers.active.uv,overlay.data.vertices):
        uv.vector = ((position.co.x+.27)/.54,(position.co.z-1.52)/.35)


def armor(asset,rig):
    mask=Form()
    mask.panel(0,-.407,2.232,.58,.455,.275,"rubber",.155)
    mask.blade([(-.255,2.35),(-.09,2.44),(.089,2.43),(.27,2.30),(.18,2.13),(-.16,2.13)],
               -.539,-.628,"tread")
    mask.beam((-.181,-.638,2.29),(.183,-.638,2.29),.022,"white",sides=8)
    mask.beam((.093,-.641,2.28),(.18,-.676,2.15),.018,"hot",sides=6)
    mask.box((-.135,.003,2.49),(.13,.23,.36),"oxide",chamfer=.053,rotation=(0,-.22,.08))
    asset.piece("pursuer_split_surveillance_mask",mask,bone=(rig,"head"))
    harness=Form()
    harness.box((0,.49,1.57),(.86,.43,.82),"iron",chamfer=.128)
    for s in (-1,1):
        harness.pipe([(s*.315,.41,1.22),(s*.369,.58,1.65),(s*.31,.65,1.99),
                      (s*.18,.65,2.14)],.062,"oxide",False)
        harness.beam((s*.31,.69,1.69),(s*.31,.76,1.51),.106,"steel",sides=10)
        harness.beam((s*.31,.76,1.51),(s*.31,.82,1.41),.068,"hot",sides=8)
    asset.piece("pursuer_vented_harness",harness,bone=(rig,"torso"))
    upper=Form()
    upper.blade([(-.52,1.77),(-.22,2.03),(.27,2.03),(.54,1.80),(.34,1.43),(-.32,1.42)],
                -.437,-.557,"tread")
    for x in (-.32,.32):
        upper.beam((x,-.569,1.62),(x,-.575,1.86),.031,"steel",sides=7)
    upper.beam((-.21,-.588,1.88),(.21,-.588,1.88),.015,"white",sides=6)
    asset.piece("pursuer_chest_armor",upper,bone=(rig,"torso"))
    scar_mask(asset,rig)
    core=Form()
    core.beam((0,-.416,1.61),(0,-.526,1.61),.247,"oxide",tip=.196,sides=8)
    core.beam((0,-.529,1.61),(0,-.551,1.61),.149,"hot",sides=8)
    asset.piece("pursuer_exposed_drive",core,bone=(rig,"torso"))
    for side,s in (("L",1),("R",-1)):
        steel=Form()
        outline=[(.61,1.69),(1.00,1.71),(1.28,2.11),(1.14,2.26+(.25 if s>0 else 0)),
                 (.83,2.21+(.19 if s>0 else 0)),(.55,1.97)]
        if s<0:
            outline=[(-x,z) for x,z in reversed(outline)]
        steel.blade(outline,.245,-.27,"tread" if s>0 else "oxide")
        steel.box((s*.916,-.296,2.04),(.33,.07,.15),"steel",chamfer=.042)
        asset.piece(f"pursuer_shoulder_plate_{side}",steel,bone=(rig,f"shoulder_{side}"))
        asset.socket(f"armor_release_{side}",(s*.91,-.26,2.03),"armor_detach",bone=(rig,f"shoulder_{side}"))
    launcher=Form()
    launcher.box((.91,-.26,1.05),(.40,.40,.38),"oxide",chamfer=.126)
    launcher.beam((.92,-.30,1.08),(.92,-.61,1.06),.141,"steel",sides=10)
    launcher.beam((.92,-.615,1.06),(.92,-.653,1.055),.078,"hot",sides=8)
    asset.piece("pursuer_tether_launcher",launcher,bone=(rig,"wrist_L"))
    asset.socket("pursuer_tether_muzzle",(.92,-.658,1.055),"grapple_emitter",bone=(rig,"wrist_L"))
    asset.socket("pursuer_vent",(0,.82,1.41),"effect",bone=(rig,"torso"))
    asset.socket("pursuer_chest_damage",(0,-.554,1.62),"damage_region",bone=(rig,"torso"))
    asset.record["damage_states"] = {
        "undamaged":dict(hidden=["pursuer_exposed_drive","pursuer_scar_mask"],pose="pursuer_idle"),
        "scored":dict(hidden=["pursuer_exposed_drive"],visible=["pursuer_scar_mask"]),
        "exposed":dict(hidden=["pursuer_chest_armor","pursuer_scar_mask"],pose="pursuer_injured"),
        "missing_right_shoulder":dict(hidden=["pursuer_shoulder_plate_R"],detached="pursuer_armor_fragment"),
        "compromised_grapple":dict(hidden=["pursuer_tether_launcher"],effect="pursuer_tether_muzzle"),
    }


def fragment(out):
    asset=Asset(out,"pursuer_armor_fragment","rival_pursuer","detached")
    f=Form()
    f.blade([(-.34,-.19),(.20,-.22),(.37,.12),(.19,.35),(-.12,.31),(-.37,.07)],.11,-.104,"oxide")
    f.beam((-.18,-.115,.18),(.27,-.118,.22),.057,"steel",sides=6)
    asset.piece("lost_pauldron",f)
    asset.box("pauldron",(0,0,0),(.70,.24,.54))
    asset.record.update(mass_kg=12,center_of_mass=[0,0,0])
    return asset.finish()


def lod(out,source):
    bpy.ops.wm.open_mainfile(filepath=str(out/source))
    bpy.context.preferences.filepaths.save_version=0
    scene=bpy.context.scene
    visual=bpy.data.collections["Visual"]
    visual.name="High-detail source"
    asset=Asset(out,"rival_pursuer_lod","rival_pursuer","distance",scene=scene)
    for obj in visual.objects:
        asset.visual.objects.link(obj)
        if obj.type=="MESH" and len(obj.data.polygons)>48:
            modifier=obj.modifiers.new("Distant silhouette","DECIMATE")
            modifier.ratio=.58
            bpy.context.view_layer.objects.active=obj
            bpy.ops.object.modifier_apply(modifier=modifier.name)
    asset.record.update(lod_of=ID)
    return asset.finish()


def build(out):
    asset,rig=load_actor(out,ID,"brute",family="rival_pursuer")
    armor(asset,rig)
    asset.box("pursuer",(0,0,1.21),(1.63,.96,2.61),role="character_reference")
    asset.record.update(lod="rival_pursuer_lod",detached=["pursuer_armor_fragment"],
                        visual_state_scope="current_run",retreat_optional=True)
    specs=(
        ("idle","enter",46,"ground","ground",{},()), ("stalk","stalk",35,"ground","ground",{},()),
        ("sprint","sprint",19,"ground","ground",{"foot_L":0,"foot_R":10},()),
        ("pursuit_left","sprint",20,"ground","ground",{"pursuit_side":0},()),
        ("pursuit_right","sprint",20,"ground","ground",{"pursuit_side":0},()),
        ("climb","climb",21,"climb","climb",{"grip":11,"support":15},("wall_palm","wall_foot")),
        ("pillar_traverse","pillar",25,"climb","climb",{"grip":10,"step":17},("moving_surface",)),
        ("ledge_grab","ledge",20,"air","ledge",{"grip":11},("ledge_hand",)),
        ("mantle","mantle",23,"ledge","ground",{"grip":6,"mantle":13,"release":19},("ledge_hand","landing_foot")),
        ("wall_run","wall_run",18,"wall","wall",{"foot_contact":10},("wall_foot",)),
        ("wall_jump","wall_jump",20,"wall","air",{"wall_load":6,"push_off":11},("wall_foot",)),
        ("grapple","grapple",23,"air","grapple",{"telegraph":5,"grapple_launch":13},("grapple_anchor",)),
        ("airborne_attack","strike",23,"air","ground",{"telegraph":5,"impact":13},()),
        ("left_melee","strike",20,"ground","ground",{"telegraph":4,"impact":11},()),
        ("right_melee","strike",20,"ground","ground",{"telegraph":4,"impact":11},()),
        ("heavy_melee","hammer",31,"ground","ground",{"telegraph":7,"impact":17},()),
        ("counter","defend",22,"ground","ground",{"telegraph":4,"impact":12},()),
        ("defend","defend",22,"ground","ground",{"guard":12},()),
        ("parry_react","parry",18,"ground","ground",{"parry_contact":10},()),
        ("stagger","hit",19,"ground","ground",{"stagger":4},()),
        ("injured","injured",33,"ground","ground",{},()),
        ("reposition","stalk",27,"ground","ground",{},()),
        ("entrance","enter",39,"entering","ground",{"arrival_cue":15},()),
        ("retreat","retreat",31,"ground","air",{"optional_retreat_push":25},()),
        ("defeat","death",38,"ground","ragdoll",{"defeat":19,"ragdoll":35},()),
        ("ragdoll_entry","ragdoll",19,"air","ragdoll",{"ragdoll":18},()),
    )
    for name,mode,frames,entry,exit,events,ik in specs:
        if name=="idle":
            def sample(t):
                f=Frame(rig)
                f.pose("torso",(4+2*sin(t*tau),2.1*sin(t*tau),0))
                f.pose("head",(-7,0,3*sin(t*tau)))
                return f
        else:
            sample=partial(pursuer_motion,rig,mode,-1 if "right" in name else 1)
        sampled_clip(asset,rig,f"pursuer_{name}",frames,entry,exit,sample,events=events,runtime_ik=ik,
                     loop=name in ("idle","stalk","sprint","injured"))
    record=finish_actor(asset,rig)
    return [record,fragment(out),lod(out,record["source"])]
