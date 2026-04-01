"""Independent-character blocking and authored-map traversal layers."""
from hashlib import sha256
import json
from pathlib import Path
from math import pi

import bpy
from mathutils import Vector

from animation import BUILDERS, FPS, ROLES, bake, smooth
from arenas import camera, collection, export, light, reset, save, xyz
from build import MILESTONE, attach, render, review_setup, set_clip
from kit import Form, palette
import enemy
import environment
import player


# No scenario owns a combined prop or character skeleton. Each row drives one actor.
SCENES = {
    "pair_brace": ("pair","hold"),
    "platform_pursuit": ("platform","pull"),
    "pillar_accumulation": ("pillar","hold"),
    "layer_transfer": ("transfer","pull"),
    "pillar_top": ("top","pull"),
    "support_displaced": ("pillar","shock"),
    "collapse_partial": ("transfer","partial"),
    "collapse_complete": ("pillar","collapse"),
    "meteor_impact": ("platform","meteor"),
}


def actor(key, name, mode, origin, count, end=None, start=0, variant=1, on=None):
    prior=set(bpy.context.scene.objects)
    BUILDERS[key]()
    rig=next(o for o in bpy.context.scene.objects if o not in prior and o.type=="ARMATURE")
    for track in list(rig.animation_data.nla_tracks):
        rig.animation_data.nla_tracks.remove(track)
    rig.name=name
    rig.location=origin
    if key in ROLES:
        contacts=enemy.sockets(rig,key)
        for socket in contacts:
            attach(rig,{**socket,"id":f"{name}.{socket['id']}"})
    if key=="player_gauntlets":
        sample=lambda t: player.sample(rig,player.Take("demo","impulse",count,action="slam"),t)
    else:
        sample=lambda t: enemy.sample(rig,key,mode,t,variant)
    if on:
        support,support_mode,support_start,support_end,support_first = on
        targets={row["id"]:row for row in enemy.sockets(support,"brute")}
        back=targets["PK_Support_UpperBack"]
        lower=targets["PK_Support_LowerBack"]

        def fitted(t):
            pose=enemy.sample(rig,key,mode,t,variant)
            st=smooth((start+t*count-support_first)/26)
            parent=enemy.sample(support,"brute",support_mode,st,1)
            support_at=Vector(support_start).lerp(Vector(support_end or support_start),st)
            climb_at=Vector(origin).lerp(Vector(end or origin),smooth(t))
            offset=support_at-climb_at
            u=1-player.phase(t,.31,.69) if mode=="fall_off" else 1-player.phase(t,.74,.99)
            for idx,(a,b,c) in enumerate(enemy.arm_chains(rig,key)):
                sign=1 if idx==0 else -1
                m=parent.matrix(back["bone"])
                normal=m.to_3x3()@Vector(back["normal"])
                destination=m@Vector(back["translation"])+offset+Vector((sign*.24,.025,.085))
                destination+=normal*.06
                current=pose.matrix(c).translation if c else (
                    pose.matrix(b)@pose.bones[b].matrix_local.inverted()@pose.bones[b].tail_local)
                pose.solve(a,b,c,current.lerp(destination,u),Vector((sign*.73,.35,-.55)))
            for idx,(a,b,c) in enumerate(ROLES[key].legs):
                if not c:
                    continue
                sign=1 if idx==0 else -1
                m=parent.matrix(lower["bone"])
                destination=m@Vector(lower["translation"])+offset+Vector((sign*.29,.043,.095))
                current=pose.matrix(c).translation
                weight=u*(1.0 if idx==0 else player.phase(t,.16,.43))
                pose.solve(a,b,c,current.lerp(destination,weight),Vector((sign*.1,-.72,.22)),
                           orient=pose.bones[c].matrix_local.to_quaternion())
            return pose
        sample=fitted
    bake(rig,name+"_motion",count,sample)
    set_clip(rig,name+"_motion",start)
    for track in rig.animation_data.nla_tracks:
        if not track.mute:
            track.strips[0].extrapolation="HOLD"
    if end:
        for frame,location in ((start,origin),(start+count,end)):
            rig.location=location
            rig.keyframe_insert(data_path="location",frame=frame)
    return rig


def demo(out,key,layout,action,samples,previews,sequence,resume):
    scene=reset()
    review_setup(scene,920,650,samples)
    scene.frame_end=40
    mats=palette(out/"textures")
    geo=collection("Service bay architecture")
    collision=collection("Hidden collision proxies")
    studio=collection("Review lighting")
    ground=Form()
    ground.box((0,0,-.17),(14,14,.34),"tread",chamfer=.13)
    for i in range(-3,4):
        ground.box((i*.58,2.3,.007),(.24,3.2,.011),"yellow",chamfer=.01)
    ground.box((0,-3.2,2.65),(13,.31,5.3),"basalt",chamfer=.13)
    for i in range(-3,4):
        ground.box((i*2,-3.0,2.65),(.12,.18,5.3),"oxide",chamfer=.028)
    stage=bpy.data.objects.new("Foundation",ground.finish("Foundation",mats))
    geo.objects.link(stage)
    environment.module("ribbed_pillar",mats,geo,collision,(0,-.73,0))
    if layout in ("platform","top","transfer"):
        environment.module("maintenance_landing",mats,geo,collision,(.1,-1.45,.04))
    collision.hide_render=True
    collision.hide_viewport=True
    fails=action in ("collapse","partial","meteor","shock")
    support=(0,1.1,0)
    support_end=(.92,1.39,0) if fails else None
    support_mode="collapse" if fails else "hold"
    support_start=8 if fails else 0
    base=actor("brute","A / Leading support",support_mode,support,26,support_end,support_start)
    lift_origin=(.07,1.86,.78)
    lift_end=(.13,1.58,1.14)
    if layout=="top":
        lift_origin=(0,.63,2.94)
        lift_end=(0,.20,4.10)
    if fails:
        lift_end=(.66,2.12,.06)
    actor("swarmer","B / Ascending climber","fall_off" if fails else "pull",
          lift_origin,24,lift_end,10 if fails else 0,
          on=(base,support_mode,support,support_end,support_start) if layout!="top" else None)
    if layout!="pair":
        actor("enemy_stalker","C / Outer climber","hit" if fails else "step",
              (-.87,1.09,.31),24,(-1.35,1.99,.07) if fails else (-.68,.92,.76),12 if fails else 3,-1)
        actor("swarmer","D / Upper climber","fall_off" if action in ("collapse","meteor") else "balance",
              (-.24,1.29,1.56),24,(-.82,2.18,.16) if action in ("collapse","meteor") else None,12)
    if layout=="pillar":
        actor("swarmer","E / Flank approach","approach",(1.51,2.54,0),26,(1.14,1.81,0),0,-1)
        actor("brute","F / Secondary support","brace",(-1.9,.41,0),22,None,4,-1)
        actor("enemy_stalker","G / Flank approach","approach",(-1.12,3.3,0),27,(-1.08,2.79,0),0)
    if action=="meteor":
        p=actor("player_gauntlets","Player / Meteor Slam","slam",(0,2.18,3.92),24,
                (0,1.92,1.9),0)
        p.rotation_euler.x=pi/3.4
    if layout=="pair":
        pos,target,lens=((4.0,4.75,2.45),(0,1.02,1.33),53)
    elif layout=="top":
        pos,target,lens=((5.5,4.9,4.5),(0,.12,3.13),40)
    elif layout=="pillar":
        pos,target,lens=((5.0,6.8,3.42),(0,1.08,1.6),46)
    else:
        pos,target,lens=((4.6,5.28,3.4),(0,.95,1.56),43)
    scene.camera=camera(studio,"Formation view",pos,target,lens)
    light(studio,"Tungsten",(-4.6,3.4,5.7),(1,.54,.26),1600,4,(0,.08,1.25))
    light(studio,"Cool fill",(4.2,5.2,4.6),(.40,.72,1),2000,4,(0,.8,1.5))
    light(studio,"Red warning",(-1.65,-2.56,4.4),(1,.095,.038),680,1.8,(0,.88,1.6))
    if action=="meteor":
        scene.camera.parent=p
        scene.camera.location=(0,0,0)
        scene.camera.rotation_euler=Vector((0,-1,-.08)).to_track_quat("-Z","Y").to_euler()
        scene.camera.data.lens=18
        scene.camera.data.clip_start=.025
    images=[]
    if previews:
        frames=range(37) if sequence and key in ("collapse_complete","pair_brace") else (7,17,27)
        for frame in frames:
            rel=f"previews/demos/{key}/{frame:03}.png"
            if not resume or not (out/rel).is_file():
                render(scene,out,rel,frame)
            images.append(rel)
    scene.frame_set(10)
    s=f"source/demos/{key}.blend"
    save(out/s)
    return dict(id=key,source=s,previews=images,actors=sum(o.type=="ARMATURE" for o in scene.objects),
                staged_placement="independent_rigs",duration_s=40/FPS)


def demos(out,pilot,samples,previews,sequence,resume=False,selection=()):
    keys=selection or (("collapse_complete",) if pilot else SCENES)
    path=out/".records/demos.json"
    previous={row["id"]:row for row in json.loads(path.read_text())} if selection and path.is_file() else {}
    previous.update((key,demo(out,key,*SCENES[key],samples,previews,sequence,resume)) for key in keys)
    return [previous[key] for key in SCENES if key in previous]


# Traversal additions occupy grade-level pockets adjacent to the existing upper lanes.
# Each route is directed from an approach area toward the existing arena and back.
PLACEMENT = {
    "sunken_foundry": ((31,-7,0),"casting_balcony_1",(43,7,7),(43,0,44)),
    "twin_crater_yard": ((41,-44,0),"service_overlook_1",(52,6.1,34),(59,0,39)),
    "skybridge_citadel": ((25,-7,0),"registration_bridge",(29,8,-3),(18,0,13)),
    "pillar_colosseum": ((27,14,0),"capacitor_terrace_1_1",(39,6.7,-23),(30,0,-13)),
}


def maps(out,samples,previews):
    source_manifest=json.loads((MILESTONE/"manifest.json").read_text())
    records=[]
    for base in source_manifest["maps"]:
        key=base["id"]
        bpy.ops.wm.open_mainfile(filepath=str(MILESTONE/base["source"]))
        bpy.context.preferences.filepaths.save_version=0
        scene=bpy.context.scene
        visual=collection("Vertical traversal additions")
        proxy=collection("Vertical collision additions")
        markers=collection("Vertical traversal markers")
        studio=collection("Vertical route review")
        existing_mats={m.name:m for m in bpy.data.materials}
        need={"basalt","tread","oxide","iron","steel","rubber","yellow","light"}
        if need-existing_mats.keys():
            raise ValueError(f"{key}: missing palette materials {need-existing_mats.keys()}")
        origin,target,arrival,return_to=PLACEMENT[key]
        x,y,z=origin
        design={
            "sunken_foundry": ("wall_run_bulkhead","box_column"),
            "twin_crater_yard": ("climb_bulkhead","ribbed_pillar"),
            "skybridge_citadel": ("wall_run_bulkhead","concrete_pier"),
            "pillar_colosseum": ("wall_run_bulkhead","reactor_support"),
        }
        wall,pillar=design[key]
        components=(
            ("vault_barrier","staging_barrier",(x-2.2,y-5.8,z)),
            (wall,"run_link",(x-1.4,y-2.7,z)),
            (pillar,"bearing_column",(x+2.2,y+.4,z)),
            ("maintenance_landing","transfer_landing",(x+3.8,y+.4,z)),
            ("traverse_bridge","return_frame",(x+5.2,y+1.68,z)),
        )
        modules=[environment.module(module,existing_mats,visual,proxy,p,name) for module,name,p in components]
        a=xyz((x-2.2,y-7.5,z))
        b=xyz((x+2.2,y-1.35,z))
        c=xyz((x+3.8,y+.4,z+2.75))
        d=xyz((x+5.2,y+1.68,z+4.15))
        chain=[a,b,c,d,arrival,return_to]
        for i,p in enumerate(chain[:-1]):
            obj=bpy.data.objects.new(f"PK_Route_{i:02}",None)
            markers.objects.link(obj)
            obj.location=p[0],-p[2],p[1]
            obj["route_index"]=i
        anchor=bpy.data.objects.new("PK_Grapple_Transfer",None)
        markers.objects.link(anchor)
        anchor.location=(x+5.2,y+1.1,z+4.15)
        anchor.empty_display_type="SPHERE"
        anchor["radius_m"]=.38
        file=f"maps/{key}.glb"
        collision=f"collision/{key}.glb"
        source=f"source/maps/{key}.blend"
        export(out/file,(visual,markers))
        export(out/collision,(proxy,),collision=True)
        proxy.hide_render=True
        proxy.hide_viewport=True
        review_x=x-10 if key=="sunken_foundry" else x+10
        scene.camera=camera(studio,"Traversal route view",(review_x,y-15,z+9.1),(x+1,y,z+2.5),32)
        review_setup(scene,940,580,samples)
        light(studio,"Traversal fixture",(x+1,y-4,z+8),(1,.59,.29),2100,5,(x,y,z+1.4))
        preview=render(scene,out,f"previews/maps/{key}.png") if previews else None
        save(out/source)
        records.append(dict(id=key,file=file,collision_file=collision,source=source,preview=preview,
                            base_visual=f"milestone/{base['file']}",base_collision=f"milestone/{base['collision_file']}",
                            base_visual_sha256=sha256((MILESTONE/base["file"]).read_bytes()).hexdigest(),
                            base_manifest=f"milestone/manifest.json#{key}",basis="map_world",
                            modules=modules,zone=dict(approach=a,stacking=b,collapse_bounds_m=[6,.3,4],
                            rejoin_landmark=target,grapple=xyz(anchor.location),waypoints=chain,
                            segment_modes=["vault_wall_run","climb_mantle","climb","grapple_jump","drop_or_ramp"])))
    return records
