"""Build the vertical combat assets with Blender's Python interpreter."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.dont_write_bytecode = True
from tempfile import TemporaryDirectory

import bpy
from mathutils import Matrix, Quaternion, Vector

ROOT=Path(__file__).resolve().parents[2]
MILESTONE=ROOT/"assets/milestone"
sys.path[:0]=[str(Path(__file__).parent),str(ROOT),str(ROOT/"scripts/milestone")]

from animation import BUILDERS, FPS, ROLES, bake, make_rig
from arenas import camera, collection, export, light, render_setup, reset, save, xyz
from glb import append_clips, duration, nodes_by_name, read_glb, write_glb
from kit import Form, palette
import enemy
from hands import articulate
import environment
import player


def serial(path,data):
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_text(json.dumps(data,indent=2)+"\n")


def set_clip(rig,name,offset=0):
    for track in rig.animation_data.nla_tracks:
        track.mute=track.name!=name and track.name!=f"pk_{name}"
        if not track.mute and offset:
            track.strips[0].frame_start=offset


def target_nodes(rig):
    if rig.name.endswith("_rig") and "view_root" in rig.data.bones:
        rows=[]
        for s,sign in player.SIDES:
            for label,parent,offset,normal,kind in (
                ("Wrist",f"wrist_{s}",(0,0,0),(0,0,-1),"wrist"),
                ("Palm",f"wrist_{s}",(0,-.082,-.064),(0,0,-1),"contact"),
                ("ElbowPole","view_root",(sign*.62,-.065,-.48),(0,0,-1),"pole"),
            ):
                rot=rig.data.bones[parent].matrix_local.to_quaternion().inverted()
                n=rot@Vector(normal)
                q=Vector((0,0,1)).rotation_difference(n)
                rows.append(dict(id=f"PK_{label}_{s}",bone=parent,translation=list(rot@Vector(offset)),
                                 kind=kind,normal=list(n),rotation=[q.x,q.y,q.z,q.w],radius_m=.055))
        for s,sign in player.SIDES:
            ref=rig.data.bones["view_root"].matrix_local.to_quaternion().inverted()
            rows.append(dict(id=f"PK_FootReference_{s}",bone="view_root",
                             translation=list(ref @ Vector((sign*.19,.04,-1.48))),
                             normal=list(ref @ Vector((0,0,1))),rotation=[0,0,0,1],
                             kind="body_foot_reference",radius_m=.11))
        rows.append(dict(id="PK_BodyClearance",bone="view_root",translation=[0,0,0],
                         normal=[0,0,1],rotation=[0,0,0,1],kind="clearance",radius_m=.32))
        return rows
    return []


def attach(rig,socket):
    bone=rig.data.bones[socket["bone"]]
    obj=bpy.data.objects.new(socket["id"],None)
    bpy.context.scene.collection.objects.link(obj)
    obj.parent=rig
    obj.parent_type="BONE"
    obj.parent_bone=bone.name
    obj.location=Vector(socket["translation"])-Vector((0,bone.length,0))
    x,y,z,w=socket["rotation"]
    obj.rotation_mode="QUATERNION"
    obj.rotation_quaternion=Quaternion((w,x,y,z))
    obj.empty_display_type="ARROWS"
    obj.empty_display_size=socket["radius_m"]
    obj["contact_type"]=socket["kind"]


def review_setup(scene,width,height,samples):
    render_setup(scene,samples,width,height)
    scene.cycles.max_bounces=3
    scene.world=bpy.data.worlds.new("Service bay")
    scene.world.use_nodes=True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value=(.12,.17,.25,1)
    scene.world.node_tree.nodes["Background"].inputs[1].default_value=.43
    scene.render.fps=FPS
    scene.render.fps_base=1
    scene.frame_start=0


def first_person_preview(scene,rig,name,frames,out,samples,sequence):
    set_clip(rig,name)
    take=next(t for t in player.TAKES if t.name==name)
    mode=take.mode
    studio=collection("First person review")
    materials=palette(out/"textures")
    review_setup(scene,576,360,samples)
    collision=collection("Contact review proxies")
    if mode in ("ledge","mantle","vault"):
        key="mantle_ledge"
        w,d,h,_=environment.MODULES[key]
        environment.module(key,materials,studio,collision,
                           (0,-.51-d*.5,player.ledge_height(take)-h))
    elif mode=="curve":
        environment.module("ribbed_pillar",materials,studio,collision,(0,player.WALL_Y-player.PILLAR_RADIUS,-1.4))
    elif mode.startswith("wall"):
        obj=environment.module("wall_run_bulkhead",materials,studio,collision,(0,0,-1.55))
        for mesh in studio.objects:
            mesh.rotation_euler.z=1.570796
            mesh.location.x=.65*take.side
    elif mode in ("cycle","lateral","reach","hang","turn","pull","release","hang_action","kick"):
        form=Form()
        form.box((0,player.WALL_Y-.03,-.16),(2.6,.06,3.30),"oxide",chamfer=.035)
        for x in (-.6,0,.6):
            form.box((x,player.WALL_Y+.002,-.16),(.024,.017,3.26),"steel",chamfer=.008)
        for i in range(-5,6):
            form.box((0,player.WALL_Y+.006,-.113+i*.225),(2.54,.014,.03),"tread",chamfer=.009)
        stage=bpy.data.objects.new("Reference bulkhead",form.finish("Reference bulkhead",materials))
        studio.objects.link(stage)
    else:
        form=Form()
        form.box((0,-3.2,-1.75),(11,14,.16),"tread")
        for i in range(-3,4):
            form.box((i*1.2,-8,-.37),(.18,.15,2.6),"oxide",chamfer=.025)
        studio.objects.link(bpy.data.objects.new("Service floor",form.finish("Service floor",materials)))
    collision.hide_render=True
    collision.hide_viewport=True
    lens=17 if mode in ("ledge","mantle","vault","air","wall","kick") else 13
    cam=camera(studio,"Player view",(0,0,0),(0,-1,-.15 if mode in ("cycle","curve") else -.24),lens)
    cam.data.clip_start=.025
    scene.camera=cam
    light(studio,"Warm service light",(-1.05,.22,1.45),(1,.61,.36),180,2.0,(0,-.5,-.10))
    light(studio,"Cold fill",(1,.05,.44),(.29,.62,1),120,1.1,(0,-.52,0))
    light(studio,"Amber bounce",(.04,.25,-.61),(1,.30,.10),19,.45,(0,-.65,-.2))
    pivot=bpy.data.objects.new("Reference eye",None)
    studio.objects.link(pivot)
    rig.parent=pivot
    cam.parent=pivot
    for i in range(take.frames+1):
        pivot.location=player.camera_path(take,i/take.frames)
        pivot.keyframe_insert(data_path="location",frame=i)
        pivot.rotation_euler.z=player.camera_rotation(take,i/take.frames).angle * (
            -take.side if take.mode=="curve" else 1)
        pivot.keyframe_insert(data_path="rotation_euler",frame=i)
    scene.frame_end=take.frames
    scene.frame_set(0)
    save(out/f"source/review/{name}.blend")
    images=[]
    for frame in range(take.frames+1) if sequence else frames:
        images.append(render(scene,out, f"previews/player/{name}/{frame:03}.png", frame))
    rig.parent=None
    rig.matrix_world=Matrix.Identity(4)
    scene.frame_set(0)
    set_clip(rig,"")
    for group in (studio,collision):
        for obj in list(group.objects):
            bpy.data.objects.remove(obj,do_unlink=True)
        bpy.data.collections.remove(group)
    return images


def render(scene,out,rel,frame=0):
    path=out/rel
    path.parent.mkdir(parents=True,exist_ok=True)
    scene.frame_set(frame)
    scene.render.filepath=str(path)
    if bpy.ops.render.render(write_still=True)!={"FINISHED"}:
        raise RuntimeError(f"Could not render {path}")
    return rel


def build_actor(key,out,pilot,samples,previews,sequence,review_filter=()):
    scene,rig=make_rig(key)
    scene.render.fps=FPS
    scene.render.fps_base=1
    articulated=key=="player_gauntlets"
    if articulated:
        articulate(rig)
    source=f"source/actors/{key}.blend"
    dest=f"actors/{key}.glb"
    base=MILESTONE/f"characters/{key}.glb"
    metadata={}
    reviews=[]
    specs=player.clips(rig,pilot) if key not in ROLES else enemy.clips(rig,key,pilot)
    for name,frames,sampler,events,loop,extra in specs:
        clip=f"pk_{name}"
        metadata[clip]=bake(rig,clip,frames,sampler,events,loop,id=clip,source=source,
                            file=dest,skeleton=rig.name,fps=FPS,frames=frames,
                            root_motion="in_place_actor_motion_owned_by_runtime",
                            events_authority="manifest_seconds",**extra)
    review_names=("climb_up","mantle_chest") if pilot else (
        "climb_up","pillar_cylinder","mantle_chest","vault_one_handed","wall_run_left",
        "wall_kick_front","climb_to_meteor","slide_entry","air_parry")
    if key=="player_gauntlets" and previews:
        for name in review_filter or review_names:
            count=metadata[f"pk_{name}"]["frames"]
            reviews+=first_person_preview(scene,rig,name,(round(count*.19),round(count*.46),round(count*.68)),
                                          out,samples,sequence and name in ("climb_up","mantle_chest"))
    for track in list(rig.animation_data.nla_tracks):
        if track.name not in metadata:
            track.strips[0].action.use_fake_user=True
            rig.animation_data.nla_tracks.remove(track)
    scene.frame_end=max(row["frames"] for row in metadata.values())
    set_clip(rig,"")
    scene.frame_set(0)
    source_sockets=target_nodes(rig) if key not in ROLES else enemy.sockets(rig,key)
    exit_map={}
    for clip,row in metadata.items():
        exit_map.setdefault(row["entry_pose"],[]).append(clip)
    for clip,row in metadata.items():
        row["compatible_transitions"]=exit_map.get(row["exit_pose"],[])
        row["duration_s"]=round(row["frames"]/FPS,6)
    # Keep the untouched source takes as reference actions. New NLA tracks overlap
    # at frame zero and can be soloed individually in the editable source.
    for socket in source_sockets:
        attach(rig,socket)
    contact_model=None
    with TemporaryDirectory(prefix="ricochet-vertical-") as tmp:
        donor=Path(tmp)/"takes.glb"
        result=bpy.ops.export_scene.gltf(filepath=str(donor),export_format="GLB",
            export_animations=True,export_animation_mode="NLA_TRACKS",export_frame_range=False,
            export_anim_slide_to_zero=True,export_force_sampling=True,export_skins=False,
            export_apply=True,export_yup=True,export_extras=True)
        if result!={"FINISHED"}:
            raise RuntimeError(f"Could not export {key}")
        if articulated:
            full,payload=read_glb(donor)
            contact_model="actors/player_gauntlets_contact.glb"
            (out/contact_model).parent.mkdir(parents=True,exist_ok=True)
            for clip in full["animations"]:
                clip["extras"]=metadata[clip["name"]]
            write_glb(out/contact_model,full,payload)
            for clip in full["animations"]:
                clip["channels"]=[c for c in clip["channels"] if not full["nodes"][
                    c["target"]["node"]]["name"].startswith(("PK_Finger_","PK_Thumb_"))]
            write_glb(donor,full,payload)
        append_clips(base,donor,out/dest,metadata)
    doc,payload=read_glb(out/dest)
    nodes=nodes_by_name(doc)
    for socket in source_sockets:
        doc["nodes"][nodes[socket["bone"]]].setdefault("children",[]).append(len(doc["nodes"]))
        doc["nodes"].append(dict(name=socket["id"],translation=socket["translation"],
                                 rotation=socket["rotation"],extras={"contact_type":socket["kind"]}))
    write_glb(out/dest,doc,payload)
    for clip in doc["animations"]:
        if clip["name"] in metadata:
            assert abs(duration(doc,clip)-metadata[clip["name"]]["duration_s"])<2e-6,clip["name"]
    lod=None
    if not pilot and key in enemy.SUPPORTS:
        lod=f"actors/lod/{key}.glb"
        (out/lod).parent.mkdir(exist_ok=True,parents=True)
        modifiers=[]
        for obj in rig.children:
            if obj.type=="MESH" and len(obj.data.polygons)>24:
                decimate=obj.modifiers.new("Distant silhouette","DECIMATE")
                decimate.ratio=.60
                modifiers.append((obj,decimate))
        result=bpy.ops.export_scene.gltf(filepath=str(out/lod),export_format="GLB",
            export_animations=False,export_skins=False,export_apply=True,export_yup=True,export_extras=True)
        for obj,modifier in modifiers:
            obj.modifiers.remove(modifier)
        if result!={"FINISHED"}:
            raise RuntimeError(f"Could not export distant model for {key}")
    save(out/source)
    return dict(id=key,file=dest,source=source,skeleton=rig.name,clips=list(metadata.values()),
                sockets=source_sockets,lod=lod,contact_variant=contact_model,previews=reviews,base=f"milestone/characters/{key}.glb",
                base_sha256=sha256(base.read_bytes()).hexdigest(),
                can_climb_formation=key in enemy.CLIMBERS,can_support_formation=key in enemy.SUPPORTS)


def build_kit(out,pilot,samples,previews):
    scene=reset()
    mats=palette(out/"textures")
    rows=[]
    keys=("ribbed_pillar","maintenance_landing","mantle_ledge") if pilot else environment.MODULES
    for idx,key in enumerate(keys):
        row,form,collision=environment.export_module(key,mats,out)
        row["source"]="source/industrial_traversal_kit.blend"
        x,y=(idx%5)*9.6,(idx//5)*9.2
        for group in (form,collision):
            for obj in group.objects:
                obj.location+=Vector((x,y,0))
        rows.append(row)
    if previews:
        studio=collection("Studio")
        review_setup(scene,1100,690,samples)
        from kit import Form
        desk=Form()
        cols,rows_count=(3,1) if pilot else (5,4)
        cx,cy=4.8*(cols-1),4.6*(rows_count-1)
        desk.box((cx,cy,-.28),(cols*9.7,rows_count*9.3,.48),"basalt",chamfer=.28)
        for i in range(rows_count):
            for j in range(cols):
                desk.box((j*9.6,i*9.2,-.033),(8.65,8.44,.055),"tread",chamfer=.32)
        studio.objects.link(bpy.data.objects.new("Kit display floor",desk.finish("Kit display floor",mats)))
        scene.camera=camera(studio,"Catalog",(cx+5,cy-39,43),(cx,cy,1.2),39)
        scene.camera.data.type="ORTHO"
        scene.camera.data.ortho_scale=56 if not pilot else 33
        light(studio,"Softbox",(cx-12,-14,23),(1,.64,.36),25500,20,(cx,cy,0))
        light(studio,"Blue rim",(cx+12,cy+12,19),(.36,.66,1),28100,18,(cx,cy,0))
        rows[0]["catalog_preview"]=render(scene,out,"previews/kit.png")
    save(out/"source/industrial_traversal_kit.blend")
    return rows


def pillar_fixtures(out,samples,previews):
    scene=reset()
    mats=palette(out/"textures")
    geo,proxies,refs,studio=[collection(n) for n in (
        "Reference profiles","Hidden collision","Contact frames","Reference cameras")]
    review_setup(scene,980,615,samples)
    spacing=3.8
    for i,key in enumerate(("ribbed_pillar","box_column","concrete_pier","braced_i_beam")):
        x=spacing*i
        w,d,h,kind=environment.MODULES[key]
        environment.module(key,mats,geo,proxies,(x,0,0))
        for side,sign in player.SIDES:
            for level,z in (("low",1.25),("high",1.67)):
                face=bpy.data.objects.new(f"{key}.{side}.{level}",None)
                refs.objects.link(face)
                face.empty_display_type="ARROWS"
                face.empty_display_size=.20
                nx=sign*min(.28,w*.23)
                front=-(max((w*.5)**2-nx**2,0)**.5) if kind=="round" else -d/2
                face.location=(x+nx,front,z)
                normal=Vector((nx,front,0)).normalized() if kind=="round" else Vector((0,-1,0))
                face.rotation_mode="QUATERNION"
                face.rotation_quaternion=Vector((0,0,1)).rotation_difference(normal)
                face["surface_normal"]=xyz(normal)
                face["wrist_clearance_m"]=.099
                face["compatible_clip"]="pk_pillar_cylinder" if kind=="round" else "pk_pillar_front"
        eye=camera(studio,f"FP / {key}",(x,-d/2-.48,1.54),(x,-d/2,1.48),17)
        eye.data.clip_start=.025
    from kit import Form
    stage=Form()
    stage.box((spacing*1.5,0,-.11),(16.0,4.1,.22),"basalt",chamfer=.06)
    geo.objects.link(bpy.data.objects.new("Calibration floor",stage.finish("Calibration floor",mats)))
    proxies.hide_render=True
    proxies.hide_viewport=True
    scene.camera=camera(studio,"Profile overview",(5.7,-15.8,6.5),(5.7,0,2.4),30)
    light(studio,"Key",(4,-6,7.7),(1,.66,.39),2600,7,(5.7,0,2))
    light(studio,"Fill",(9,2.8,7),(.35,.68,1),2850,7,(5.7,0,2))
    source="source/review/pillar_fixtures.blend"
    preview=render(scene,out,"previews/pillar_fixtures.png") if previews else None
    save(out/source)
    return dict(id="pillar_fixtures",source=source,preview=preview,
                profiles=["ribbed_pillar","box_column","concrete_pier","braced_i_beam"])


def run(args):
    out=args.out.resolve()
    pilot=args.stage=="pilot"
    if args.job in ("all","kit"):
        serial(out/".records/modules.json",build_kit(out,pilot,args.samples,args.previews))
        if not pilot:
            serial(out/".records/references.json",[pillar_fixtures(out,args.samples,args.previews)])
    actors=("player_gauntlets","brute","swarmer") if pilot else tuple(BUILDERS)
    if args.job in ("all","actors"):
        copies=actors
    elif args.job=="viewmodels":
        copies=[key for key in actors if key not in ROLES]
    else:
        copies=[args.job] if args.job in actors else []
    for key in copies:
        row=build_actor(key,out,pilot,args.samples,args.previews,args.sequence,args.preview_take)
        serial(out/f".records/actors/{key}.json",row)
    if args.job in ("all","demos"):
        from scenes import demos
        serial(out/".records/demos.json",demos(out,pilot,args.samples,args.previews,args.sequence,args.resume_frames,args.demo_id))
    if not pilot and args.job in ("all","maps"):
        from scenes import maps
        serial(out/".records/maps.json",maps(out,args.samples,args.previews))
    if args.job not in ("all","manifest"):
        return
    records=out/".records"
    manifest=dict(schema_version=1,units="meters",basis="glTF right-handed XYZ, +Y up",
                  blender_conversion=["X","Z","-Y"],camera_forward=[0,0,-1],
                  raw_viewmodel_forward=[0,0,1],viewmodel_parent_yaw_radians=3.141592654,
                  fps=FPS,path_base="manifest directory",build_stage=args.stage)
    for name in ("modules","demos","maps","references"):
        path=records/f"{name}.json"
        manifest[name]=json.loads(path.read_text()) if path.is_file() else []
    manifest["actors"]=[json.loads(path.read_text()) for path in sorted((records/"actors").glob("*.json"))]
    for row in manifest["actors"]:
        if row["id"]=="player_gauntlets":
            row["previews"]=[path.relative_to(out).as_posix() for path in
                             sorted((out/"previews/player").glob("*/*.png"))]
    serial(out/"manifest.json",manifest)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--stage",choices=("pilot","full"),required=True)
    parser.add_argument("--job",default="all")
    parser.add_argument("--out",type=Path,required=True)
    parser.add_argument("--samples",type=int,default=8)
    parser.add_argument("--previews",action="store_true")
    parser.add_argument("--sequence",action="store_true")
    parser.add_argument("--preview-take",action="append",default=[])
    parser.add_argument("--resume-frames",action="store_true")
    parser.add_argument("--demo-id",action="append",default=[])
    run(parser.parse_args(sys.argv[sys.argv.index("--")+1:]))
