"""Pair authoring against the runtime's live bone sockets."""
from math import pi, sin, tau
import re

import bpy
from mathutils import Matrix, Quaternion, Vector
from types import SimpleNamespace
from mathutils.bvhtree import BVHTree

from animation import FPS, ROOT, ROLES, Frame, bake, envelope, export_take, make_rig, smooth
from arenas import camera, collection, light, render_setup, save, xyz
from glb import read_glb

RUNTIME = dict(zip(
    ("Swarmer","Brute","VolatileOrb","Stalker","Shieldbearer","Bombardier","SiphonWeaver",
     "Splitter","Phaser","IronWarden","RicochetOverlord","CryoArchon","ApexColossus"),ROLES))
SOCKETS=("HeadCrown","HeadLeftTemple","HeadRightTemple","JawFront","NeckBack","TorsoChest",
         "TorsoBack","CoreFront","ShoulderLeft","ShoulderRight","ElbowLeft","ElbowRight",
         "SpineMid","WeaponArm")


def bvec(p):
    return Vector((p[0],-p[2],p[1]))


def vec(expression):
    m=re.search(r"Vec3::new\(([^()]*)\)",expression)
    if m:
        value=Vector(tuple(map(float,m[1].split(","))))
    else:
        direction=re.search(r"Vec3::(NEG_)?([XYZ])",expression)
        if not direction:
            raise ValueError(f"Unknown Rust vector {expression}")
        value=Vector((0,0,0))
        value["XYZ".index(direction[2])]=-1 if direction[1] else 1
    if ".normalize()" in expression:
        value.normalize()
    return value


def body(text,start):
    depth=1
    end=start
    while depth:
        char=text[end]
        depth += (char=="{")-(char=="}")
        end+=1
    return text[start:end-1]


def gltf_bones(key):
    doc,_=read_glb(ROOT/"assets"/f"{key}.glb")
    nodes=doc["nodes"]
    parents={child:i for i,node in enumerate(nodes) for child in node.get("children",[])}
    def world(i):
        node=nodes[i]
        x,y,z,w=node.get("rotation",(0,0,0,1))
        local=Matrix.LocRotScale(Vector(node.get("translation",(0,0,0))),Quaternion((w,x,y,z)),
                                 Vector(node.get("scale",(1,1,1))))
        return world(parents[i])@local if i in parents else local
    return {node["name"]:world(i) for i,node in enumerate(nodes) if "mesh" not in node}


def viewmodel_sockets(key):
    bones=gltf_bones(key)
    result=[]
    for kind,bone,offset,normal,radius in (
        ("GripLeft","wrist_L",(0,.013,-.145),(0,0,-1),.06),
        ("GripRight","wrist_R",(0,.013,-.145),(0,0,-1),.06),
        ("GrappleMuzzle","grapple_hatch",(0,.018,-.057),(0,0,-1),.04),
    ):
        if bone in bones:
            translation=bones[bone].to_3x3().inverted()@Vector(offset)
            result.append(dict(id=f"SOCKET_{kind}",kind=kind,bone=bone,offset=list(offset),
                               normal=list(normal),radius_m=radius,translation=list(translation)))
    return result


def socket_specs():
    text=(ROOT/"src/glory_kill.rs").read_text()
    section=text.split("pub fn enemy_socket_anchor",1)[1].split("pub fn primary_torso_bone",1)[0]
    kinds=list(re.finditer(r"EnemyKind::(\w+)\s*=>\s*match socket\s*\{",section))
    results={}
    for kind in kinds:
        key=RUNTIME[kind[1]]
        bones=gltf_bones(key)
        definitions={}
        for match in re.finditer(r"((?:EnemySocketKind::\w+\s*\|\s*)*EnemySocketKind::\w+|_)"
                                 r"\s*=>\s*(?:\{\s*)?SocketAnchor\s*\{",
                                 body(section,kind.end())):
            name_list=re.findall(r"EnemySocketKind::(\w+)",match[1])
            src=body(body(section,kind.end()),match.end())
            bone=re.search(r'bone_name: "(.*?)"',src)[1]
            fallback=re.findall(r'"([^"]+)"',re.search(r"fallback_bones: &\[(.*?)\]",src)[1])
            resolved=next((n for n in (bone,*fallback) if n in bones),None)
            if not resolved:
                raise ValueError(f"{key}/{bone}: missing socket parent")
            normal=vec(src.split("outward_normal:",1)[1].split("surface_radius:",1)[0])
            radius=float(re.search(r"surface_radius:\s*([\d.]+)",src)[1])
            offset=src.split("local_offset:",1)[1].split("outward_normal:",1)[0]
            for name in name_list or ("_",):
                if "match socket" in offset:
                    spec=re.search(rf"EnemySocketKind::{name}\s*=>\s*([^\n]+)",offset)
                    if not spec:
                        spec=re.search(r"_\s*=>\s*([^\n]+)",offset)
                    pos=vec(spec[1])
                else:
                    pos=vec(offset)
                translation=bones[resolved].to_3x3().inverted()@pos
                definitions[name]=dict(bone=resolved,runtime_bone=bone,
                                       fallback_bones=fallback,offset=list(pos),normal=list(normal),
                                       radius_m=radius,translation=list(translation))
        results[key]=[dict(id=f"SOCKET_{s}",kind=s,**definitions.get(s,definitions.get("_",{})))
                      for s in SOCKETS]
        if any("bone" not in s for s in results[key]):
            raise ValueError(f"Missing runtime socket for {key}")
    return results


def bind_socket_sources(rig,sockets):
    return [dict(s,blender_local=list(rig.data.bones[s["bone"]].matrix_local.to_quaternion().inverted()
                                    @bvec(s["offset"]))) for s in sockets]


# Existing choreography and clip graph remain authoritative. These synchronized
# takes are candidates for their named variants at the specified reference setup.
SINGLE_HAND_TAKES = {"volatile_orb","enemy_mortar","enemy_siphon"}


PAIRS = (
    ("swarmer","FrontJawRip","front","HeadLeftTemple","JawFront",20),
    ("swarmer","RearSpineSnap","rear","NeckBack","SpineMid",23),
    ("brute","BruteFrontCoreExcision","front","ShoulderLeft","CoreFront",25),
    ("volatile_orb","OrbCoreShove","front","ShoulderLeft","CoreFront",17),
    ("enemy_stalker","StalkerFrontRip","front","HeadLeftTemple","CoreFront",19),
    ("enemy_shieldbearer","ShieldbearerFrontBreach","front","HeadLeftTemple","CoreFront",25),
    ("enemy_mortar","MortarFrontTurretCrush","front","HeadLeftTemple","HeadCrown",27),
    ("enemy_siphon","SiphonAirborneCoreRip","front","ShoulderLeft","CoreFront",21),
    ("enemy_splitter","SplitterFrontShellCrack","front","ShoulderLeft","CoreFront",24),
    ("enemy_phaser","PhaserFrontVisorShatter","front","HeadLeftTemple","JawFront",18),
    ("boss_warden","BossFrontCoreExecution","front","ShoulderLeft","CoreFront",29),
    ("boss_overlord","BossAirborneExecution","front","ShoulderLeft","CoreFront",32),
    ("boss_cryo_archon","BossAirborneExecution","front","ShoulderLeft","CoreFront",28),
    ("boss_apex_colossus","BossFrontCoreExecution","front","ShoulderLeft","CoreFront",32),
)


def surface_for(rig):
    bpy.context.view_layer.update()
    verts=[]
    polys=[]
    owners=[]
    for obj in rig.children:
        if obj.type!="MESH":
            continue
        start=len(verts)
        verts.extend(obj.matrix_world @ v.co for v in obj.data.vertices)
        polys.extend(tuple(start+i for i in f.vertices) for f in obj.data.polygons)
        owners.extend([obj.parent_bone]*len(obj.data.polygons))
    return BVHTree.FromPolygons(verts,polys),owners


def socket_position(pose,socket):
    bone=pose.bones[socket["bone"]]
    rest=bone.matrix_local
    live=pose.matrix(bone.name)
    return live.translation+live.to_quaternion()@rest.to_quaternion().inverted()@bvec(socket["offset"])


def victim_pose(rig,role,t,impact,release,side):
    f=Frame(rig)
    # Mechanical resistance precedes the break. The release moves the victim
    # away from the camera so its proxy can take over during follow-through.
    resist=envelope(t,impact-.062,.025,impact+.045)
    kicked=envelope(t,impact+.13,.05,1.5)
    freed=smooth((t-release)/(1-release))
    wave=sin(t*4*tau)*resist
    f.pose("root",(-4*resist+8*kicked,side*4*resist,side*9*kicked),
           (-.026*wave,side*(-.019*resist+.078*kicked+.13*freed),-.039*resist-.14*freed))
    f.pose(role.body,(side*(5*resist-15*kicked),7*resist,side*6*wave))
    f.pose(role.head,(side*(8*resist-23*kicked),2*wave,-side*6*kicked))
    if role.action == "shield":
        f.pose("shield",(6*resist,17*kicked,28*kicked))
    elif role.action in ("pulse","siphon","lance"):
        for joint in f.bones.keys():
            if joint.startswith(("gyro","fin_","lance_")):
                f.pose(joint,(18*kicked,11*resist,9*wave))
    elif role.action=="mortar":
        f.pose("barrel",(-8*resist+23*kicked,0,0),(0,.12*kicked,0))
    elif role.action=="shell":
        f.pose("shell_L",(0,-12*resist,24*kicked))
        f.pose("shell_R",(0,12*resist,-24*kicked))
    if "jaw" in f.bones:
        f.pose("jaw",(10*resist+12*kicked,0,0))
    for s,sig in (("L",1),("R",-1)):
        f.pose(f"shoulder_{s}",(-13*resist+9*kicked,sig*6*resist,sig*11*kicked))
        f.pose(f"elbow_{s}",(-9*resist,0,sig*3*wave))
    return f


def local_geometry(rig):
    result={}
    for obj in rig.children:
        if obj.type!="MESH":
            continue
        joint=obj.parent_bone
        rest=rig.data.bones[joint].matrix_local.inverted()@rig.matrix_world.inverted()@obj.matrix_world
        result[joint]=([rest@v.co for v in obj.data.vertices],
                       [tuple(p.vertices) for p in obj.data.polygons])
    return result


def posed_tree(pose,geometry,alignment=None):
    verts=[]
    faces=[]
    for name,(points,polys) in geometry.items():
        m=pose.matrix(name)
        if alignment is not None:
            m=alignment@m
        faces.extend(tuple(len(verts)+i for i in p) for p in polys)
        verts.extend(m@p for p in points)
    return BVHTree.FromPolygons(verts,faces)


def motion_player(rig,t,victim,contacts,alignment,contact,impact,release,
                  victim_geometry,player_geometry,asset_key):
    f=Frame(rig)
    inv=alignment.inverted()
    pressure=envelope(t,impact,.021,release+.04)
    victim_surface=posed_tree(victim,victim_geometry)
    previous_hand=None
    f.pose("view_root",(-3.0*pressure,0,3.6*pressure),(0,.026*pressure,.017*pressure))
    for i,(s,(socket,local_surface,normal,knuckles)) in enumerate(zip(("L","R"),contacts)):
        sign=1 if s=="L" else -1
        a,b,c=(f"{j}_{s}" for j in ("shoulder","elbow","wrist"))
        attack_contact=contact if i==0 else min(.49,impact-.09)
        grip=smooth((t-.04)/max(.01,attack_contact-.04))
        recovery=smooth((t-release)/(1-release))
        grip *= 1-recovery
        if i==1 and asset_key in SINGLE_HAND_TAKES:
            grip=0
        live=victim.matrix(socket["bone"])
        point=inv@(live@local_surface)
        outward=(inv.to_quaternion()@(live.to_quaternion()@normal)).normalized()
        rest=f.bones[c].matrix_local.to_quaternion()
        fist_rotation=Vector((0,-1,0)).rotation_difference(-outward)@rest
        support=max(outward.dot(-(fist_rotation @ q)) for q in knuckles)
        # Center the knuckles on their support plane and let the fist travel
        # away from the plate in the recovery arc.
        safe_margin=.058 if i==0 and victim.bones.get("shield") else .012
        target=point+outward*(support+safe_margin+.010*(1-pressure))
        support_point=min(knuckles,key=lambda q:outward.dot(fist_rotation@q))
        lateral=fist_rotation@support_point+outward*support
        target-=lateral*.46
        retract=envelope(t,.15 if i else .08,0,attack_contact)
        guard=f.matrix(c).translation+Vector((sign*(.03+.055*recovery),.113*retract+.088*recovery,
                                              -.058*retract-.16*recovery))
        target=guard.lerp(target,grip)
        pole=Vector((sign*.57,.11,-.68))
        orient=rest.slerp(fist_rotation,grip)
        rest_pose=f.local.copy()
        for step in range(17):
            retreat=step*.017
            shift=Vector((sign*retreat*.61,retreat,retreat*(.19 if i==0 else -.19)))
            f.local=rest_pose.copy()
            f.solve(a,b,c,target+shift,pole,orient=orient,allow_root_slide=.41*grip)
            hand=posed_tree(f,{c:player_geometry[c]},alignment)
            touches_victim=bool(hand.overlap(victim_surface))
            touches_hand=bool(previous_hand and hand.overlap(previous_hand))
            if not touches_victim and not touches_hand:
                break
        previous_hand=hand
    return f


def bake_pair(out,key,variant,sector,left,right,count,sockets,player_key="player_gauntlets"):
    scene,victim=make_rig(key)
    role=ROLES[key]
    pose0=Frame(victim)
    by_socket={s["kind"]:s for s in sockets}
    forward=Vector((0,-1 if sector=="front" else 1,0))
    raw=[by_socket[left],by_socket[right]]
    names=(left,right)
    tree,owners=surface_for(victim)
    victim_geometry=local_geometry(victim)
    primary=socket_position(pose0,raw[1])
    center_ray=primary+forward*4
    center_hit,_,_,_=tree.ray_cast(center_ray,-forward,8)
    if center_hit is None:
        center_hit,_,_,_=tree.find_nearest(primary)
    anchored=[]
    visited=[]
    contact_points=[]
    for i,s in enumerate(raw):
        sign=(-1 if sector=="front" else 1)*(1 if i==0 else -1)
        side_offset=.19 if key=="volatile_orb" else .245
        height_offset=(.15 if i==0 else -.09) if key=="volatile_orb" else (.07 if i==0 else -.015)
        preferred=center_hit+Vector((sign*side_offset,0,height_offset))
        candidates=[]
        for ix in range(-4,5):
            for iz in range(-3,4):
                position=preferred+Vector((ix*.035,0,iz*.042))
                start=position+forward*4
                hit,normal,index,_=tree.ray_cast(start,-forward,8)
                if hit is None:
                    continue
                depth=(hit-center_hit).dot(forward)
                cost=(hit-preferred).length_squared + max(0,-depth)*.37
                cost+=max(0,.63-normal.dot(forward))*.065
                candidates.append((cost,hit,normal,index))
        if candidates:
            _,hit,normal,index=min(candidates,key=lambda sample:sample[0])
        else:
            hit,normal,index,_=tree.find_nearest(preferred)
        hit_bone=owners[index]
        normal=(normal*.25+forward*.94).normalized()
        bone=pose0.matrix(hit_bone)
        local_surface=bone.inverted()@hit
        local_normal=bone.to_quaternion().inverted()@normal
        anchored.append((dict(s,bone=hit_bone),local_surface,local_normal))
        contact_points.append(hit)
        if not (i==1 and key in SINGLE_HAND_TAKES):
            visited.append(dict(hand=("L","R")[i],socket=names[i],bone=hit_bone,
                                position=xyz(hit),normal=xyz(normal)))
    center=(contact_points[0]+contact_points[1])*.5
    eye=center+forward*.72+Vector((0,0,.135))
    angle=pi if sector=="front" else 0
    alignment=Matrix.Translation(eye)@Matrix.Rotation(angle,4,"Z")
    frames={"contact":round(count*.25),"impact":round(count*.55),
            "release":round(count*.77),"complete":count}
    c,k,r=(frames[e]/count for e in ("contact","impact","release"))
    sign=1 if sector=="front" else -1
    name=f"rc_gk_{key}_{re.sub(r'(?<!^)(?=[A-Z])','_',variant).lower()}"
    vm=victim_pose
    bake_meta=bake(victim,name,count,lambda t:vm(victim,role,t,k,r,sign),frames,
                   variant=variant,role="victim")
    record=export_take(victim,key,out,{name:bake_meta},subdir=f"executions/{name}/victim",
                       sockets=bind_socket_sources(victim,sockets))
    # Copy bone data by value across the factory reset for the player scene.
    bones={}
    for bone in victim.data.bones:
        bones[bone.name]=SimpleNamespace(name=bone.name,head_local=bone.head_local.copy(),
                                         tail_local=bone.tail_local.copy(),matrix_local=bone.matrix_local.copy(),
                                         parent=bones.get(bone.parent.name) if bone.parent else None)
    proxy=SimpleNamespace(data=SimpleNamespace(bones=bones))
    scene,player_rig=make_rig(player_key)
    bpy.context.view_layer.update()
    player_geometry=local_geometry(player_rig)
    for i,side in enumerate(("L","R")):
        joint=f"wrist_{side}"
        points,faces=player_geometry[joint]
        anchored[i]=(*anchored[i],points)
        center=sum(points,Vector())/len(points)
        # Keep a little clearance around the knuckle volume between keyframes.
        pad=.032 if key=="enemy_siphon" else .018
        player_geometry[joint]=([p+(p-center).normalized()*pad for p in points],faces)
    def player_pose(t):
        return motion_player(player_rig,t,vm(proxy,role,t,k,r,sign),anchored,alignment,c,k,r,
                             victim_geometry,player_geometry,key)
    metrics=[]
    for i,(side,anchor) in enumerate(zip(("L","R"),anchored)):
        socket,local,normal,points=anchor
        time=frames["impact"]/count
        victim_at_impact=vm(proxy,role,time,k,r,sign)
        wrist=alignment@player_pose(time).matrix(f"wrist_{side}")
        plate=victim_at_impact.matrix(socket["bone"])
        contact_point=plate@local
        n=plate.to_quaternion()@normal
        distance=min((wrist@point-contact_point).dot(n) for point in points)
        hand_role="guard" if side=="R" and key in SINGLE_HAND_TAKES else "contact"
        metrics.append(dict(hand=side,role=hand_role,normal_clearance_at_impact_m=round(distance,4)))
    player_meta=bake(player_rig,name,count,player_pose,frames,variant=variant,role="player")
    player_record=export_take(player_rig,player_key,out,{name:player_meta},
                              subdir=f"executions/{name}/player",
                              sockets=bind_socket_sources(player_rig,viewmodel_sockets(player_key)))
    return (dict(id=name,variant=variant,type="execution_pair",victim=record["file"],
                 player=player_record["file"],source=[record["source"],player_record["source"]],
                 victim_asset=key,player_asset=player_key,clip=name,sector=sector,events=bake_meta["events"],
                 duration_s=round(count/FPS,6),reference_eye=xyz(eye),yaw_radians=angle,
                 authored_contacts=visited,impact_plane_measurements=metrics,attachment_points=sockets),
            scene,player_rig,frames,alignment)


def pair_preview(out,row,scene,rig,frames,alignment,samples,previews):
    studio=collection("Contact review")
    scene.world=bpy.data.worlds.new("Contact studio")
    scene.world.color=(.22,.22,.22)
    rig.matrix_world=alignment
    eye=alignment.translation
    forward=alignment.to_quaternion()@Vector((0,-1,0))
    scene.camera=camera(studio,"Contact camera",eye,eye+forward,17)
    light(studio,"Side key",eye+Vector((-.9,0,1.4)),(1,.74,.58),100,1.3,eye+forward)
    light(studio,"Fill",eye+Vector((1.2,0,.6)),(.46,.77,1),85,1.2,eye+forward)
    render_setup(scene,min(samples,14),432,292)
    with bpy.data.libraries.load(str(out/row["source"][0])) as (available, imported):
        imported.objects=available.objects
    for obj in imported.objects:
        studio.objects.link(obj)
    victim=next(o for o in imported.objects if o.type=="ARMATURE")
    bpy.context.view_layer.update()
    for actor in (rig,victim):
        actor.animation_data.nla_tracks[row["clip"]].mute=False
    for event,frame in frames.items():
        scene.timeline_markers.new(event,frame=frame)
    scene.frame_set(frames["contact"])
    source=f"source/executions/{row['id']}/aligned_review.blend"
    save(out/source)
    row["source"].append(source)
    result=[]
    if previews:
        for i,frame in enumerate((1,frames["contact"],frames["impact"],frames["complete"]-1)):
            scene.frame_set(frame)
            file=out/"previews"/"frames"/f"{row['id']}_{i}.png"
            file.parent.mkdir(exist_ok=True,parents=True)
            scene.render.filepath=str(file)
            bpy.ops.render.render(write_still=True)
            result.append(str(file.relative_to(out)))
    return result


def build_executions(out,previews,samples):
    sockets=socket_specs()
    result=[]
    for key,variant,sector,left,right,count in PAIRS:
        row,*inputs=bake_pair(out,key,variant,sector,left,right,count,sockets[key])
        row["previews"]=pair_preview(out,row,*inputs,samples,previews)
        if not previews:
            row["previews"]=[str(p.relative_to(out)) for p in
                             sorted((out/"previews/frames").glob(f"{row['id']}_?.png"))]
        result.append(row)
    return result
