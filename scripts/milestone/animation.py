"""Bake first-person upper-body and role-specific enemy motion on the existing rigid rigs."""
from dataclasses import dataclass
import json
from math import cos, pi, radians, sin, sqrt, tau
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
from mathutils import Euler, Matrix, Quaternion, Vector

import bosses
import bosses_steam
import brute
import characters
import characters_steam
import enemies_extra
import enemies_steam
import gauntlet_mods
import player_gauntlets
import swarmer
import volatile_orb
from arenas import camera, collection, light, render_setup, reset, save, xyz
from glb import append_clips, clip_records, hierarchy
from timing import FPS

ROOT=Path(__file__).resolve().parents[2]
BUILDERS = (player_gauntlets.ASSETS | characters.ASSETS | characters_steam.ASSETS | swarmer.ASSETS |
            gauntlet_mods.ASSETS | brute.ASSETS | volatile_orb.ASSETS | enemies_extra.ASSETS | enemies_steam.ASSETS |
            bosses.ASSETS | bosses_steam.ASSETS)

# Stance speed of the authored motion in clip space. Gameplay root motion remains owned by Avian.
# Two-link legs use foot-plant targets. Hover rigs bank and use their own stabilizing appendages.
@dataclass(frozen=True)
class Role:
    body: str
    head: str
    mass: float
    stride: float
    action: str
    legs: tuple = ()


def pair(knee="knee",foot="ankle"):
    return tuple((f"hip_{s}",f"{knee}_{s}",f"{foot}_{s}") for s in ("L","R"))


ROLES = {
    "swarmer":Role("torso","head",.27,.29,"pounce",pair()),
    "brute":Role("torso","head",.86,.48,"hammer",pair()),
    "volatile_orb":Role("hover","core",.26,.0,"pulse"),
    "enemy_stalker":Role("thorax","head",.38,.43,"scythe",pair("knee","hock")),
    "enemy_shieldbearer":Role("torso","head",.72,.39,"shield",pair("knee","boot")),
    "enemy_mortar":Role("turret","barrel",.74,.26,"mortar",
                        tuple((f"leg_{i}",f"knee_{i}",f"foot_{i}") for i in (1,2,3))),
    "enemy_siphon":Role("orbit","core",.32,0,"siphon"),
    "enemy_splitter":Role("chassis","core_inner",.64,.25,"shell",
                          tuple((f"hip_{s}",f"shin_{s}",None) for s in
                                ("front_L","front_R","rear_R","rear_L"))),
    "enemy_phaser":Role("torso","visor",.34,.25,"phase",pair("shin","")),
    "boss_warden":Role("torso","helm",.94,.55,"saw",pair("knee","foot")),
    "boss_overlord":Role("torso","reactor",1.0,.57,"battery",pair("knee","heel")),
    "boss_cryo_archon":Role("thorax","crown",.72,0,"lance"),
    "boss_apex_colossus":Role("torso","jaw_visor",1.0,.52,"mortar",pair("shin","")),
}


def make_rig(key):
    scene=reset()
    scene.render.fps=FPS
    scene.frame_start=0
    BUILDERS[key]()
    rig=next(obj for obj in scene.objects if obj.type=="ARMATURE")
    # The shipping GLB supplies the legacy actions and meshes verbatim. Keep
    # generated legacy Actions in the source as editable reference takes.
    for track in rig.animation_data.nla_tracks:
        track.mute=True
    scene.frame_set(0)
    return scene,rig


def smooth(t):
    t=max(0,min(1,t))
    return t*t*(3-2*t)


def envelope(t, peak, hold=0., off=1.):
    if t<peak:
        return smooth(t/peak)
    return 1-smooth((t-peak-hold)/max(.001,off-peak-hold))


class Frame:
    """Pose transforms in armature space, with a sampled rigid two-bone solve."""
    def __init__(self, rig):
        self.bones=rig.data.bones
        self.local={}

    def matrix(self,name):
        bone=self.bones[name]
        rest=bone.matrix_local
        basis=self.local.get(name,Matrix.Identity(4))
        if bone.parent:
            rest=self.matrix(bone.parent.name) @ bone.parent.matrix_local.inverted() @ rest
        return rest @ basis

    def pose(self,name,xyz_angles=(0,0,0),offset=(0,0,0)):
        if not name or name not in self.bones:
            return
        q=self.bones[name].matrix_local.to_quaternion()
        pose=Euler(tuple(map(radians,xyz_angles))).to_quaternion()
        self.local[name]=Matrix.LocRotScale(q.inverted()@Vector(offset),q.inverted()@pose@q,None)

    def set_matrix(self,name,world):
        bone=self.bones[name]
        rest=bone.matrix_local
        if bone.parent:
            rest=self.matrix(bone.parent.name) @ bone.parent.matrix_local.inverted() @ rest
        self.local[name]=rest.inverted() @ world

    def solve(self,a,b,tip,target,pole,*,orient=None,allow_root_slide=0.,end_rest=None):
        upper,lower=self.bones[a],self.bones[b]
        end=end_rest if end_rest is not None else self.bones[tip].head_local if tip else lower.tail_local
        ab=lower.head_local-upper.head_local
        bc=end-lower.head_local
        origin=self.matrix(a).translation
        ray=target-origin
        max_distance=ab.length+bc.length-1e-4
        if ray.length>max_distance and allow_root_slide:
            origin+=ray.normalized()*min(allow_root_slide,ray.length-max_distance)
            ray=target-origin
        direction=ray.normalized()
        distance=min(max_distance,max(abs(ab.length-bc.length)+1e-4,ray.length))
        tangent=pole-direction*pole.dot(direction)
        if tangent.length<1e-5:
            tangent=direction.cross(Vector((1,0,0)))
        cosine=(ab.length**2+distance**2-bc.length**2)/(2*ab.length*distance)
        elbow=origin+ab.length*(direction*cosine+tangent.normalized()*sqrt(max(0,1-cosine*cosine)))
        reach=origin+direction*distance
        for name,p,q,rest_dir in ((a,origin,elbow,ab),(b,elbow,reach,bc)):
            current=self.matrix(name).to_quaternion()
            local_dir=self.bones[name].matrix_local.to_quaternion().inverted()@rest_dir
            rot=(current@local_dir).rotation_difference(q-p)@current
            self.set_matrix(name,Matrix.LocRotScale(p,rot,None))
        if tip and orient is not None:
            self.set_matrix(tip,Matrix.LocRotScale(reach,orient,None))
        return reach


def bake(rig,name,count,sample,events=None,loop=False,**extras):
    animation=rig.animation_data_create()
    action=bpy.data.actions.new(name)
    animation.action=action
    previous={}
    affected=set()
    for i in range(count+1):
        pose=sample(i/count)
        affected.update(pose.local)
        for joint,matrix in pose.local.items():
            bone=rig.pose.bones[joint]
            loc,rot,scale=matrix.decompose()
            if joint in previous:
                rot.make_compatible(previous[joint])
            previous[joint]=rot.copy()
            bone.rotation_mode="QUATERNION"
            bone.location,bone.rotation_quaternion,bone.scale=loc,rot,scale
            bone.keyframe_insert(data_path="location",frame=i,group=joint)
            bone.keyframe_insert(data_path="rotation_quaternion",frame=i,group=joint)
    slot=animation.action_slot
    for curve in action.layers[0].strips[0].channelbag(slot).fcurves:
        for key in curve.keyframe_points:
            key.interpolation="LINEAR"
    markers={key:round(frame/FPS,6) for key,frame in (events or {}).items()}
    action["events_seconds"] = json.dumps(markers)
    for key,frame in (events or {}).items():
        if hasattr(action,"pose_markers"):
            action.pose_markers.new(key).frame=frame
    animation.action=None
    track=animation.nla_tracks.new()
    track.name=name
    strip=track.strips.new(name,0,action)
    strip.action_slot=slot
    strip.extrapolation="NOTHING"
    track.mute=True
    for joint in affected:
        rig.pose.bones[joint].matrix_basis=Matrix.Identity(4)
    return dict(loop=loop,events=markers,**extras)


def walk(rig,role,t,rate):
    f=Frame(rig)
    q=t*tau
    m=role.mass
    if not role.legs:
        f.pose("root",(9*rate,9*cos(q)*rate,5*sin(q)),(.11*sin(q),0,.12*sin(q*2)))
        f.pose(role.body,(-6*rate,12*sin(q),9*cos(q)))
        f.pose(role.head,(4,-6*sin(q),-5*cos(q)))
        for i, joint in enumerate(b for b in f.bones.keys() if b.startswith(("fin_","emitter_","gyro_","lance_"))):
            f.pose(joint,(13*sin(q+i*.7),9*cos(q+i*.7),0))
        return f
    legs=role.legs
    support=.64-.15*rate
    f.pose("root",(3+rate*9,2*cos(q),0),(.037*sin(q),0,-.052-.04*cos(2*q)))
    if role.body!="root":
        f.pose(role.body,(3*rate,3*sin(q),-9*sin(q)*(1-m*.36)))
    f.pose(role.head,(-2-5*rate,0,4*sin(q+.18)))
    for i,(a,b,c) in enumerate(legs):
        c=c if c and c in f.bones else None
        foot=f.bones[c].head_local.copy() if c else f.bones[b].tail_local.copy()
        phase=(t+i/len(legs))%1
        stride=role.stride*(.57+rate*.58)
        if phase<support:
            progress=phase/support
            foot.y+=stride*(progress-.5)
        else:
            swing=(phase-support)/(1-support)
            foot.y+=stride*(.5-smooth(swing))
            foot.z+=(.088+.21*rate)*(1-m*.29)*sin(pi*swing)**2
        orientation=f.bones[c].matrix_local.to_quaternion() if c else None
        bend=f.bones[b].head_local-f.bones[a].head_local
        f.solve(a,b,c,foot,bend,orient=orientation)
    for side,sign in (("L",1),("R",-1)):
        phase=q+(0 if sign==1 else pi)-.28
        for shoulder in (f"shoulder_{side}",f"shoulder_upper_{side}",f"shoulder_lower_{side}"):
            arm=(14+13*rate)*(1-m*.32)*cos(phase)
            if role.action=="shield" and side=="L":
                arm*=.20
            f.pose(shoulder,(arm,3*sign,-5*sign))
        f.pose(f"elbow_{side}",(-11+9*sin(phase),0,4*sign))
    return f


def reaction(rig,role,t,kind,direction=1):
    f=Frame(rig)
    m=role.mass
    e=envelope(t,.14, .015)
    lag=envelope(t,.24,.028)
    pitch=0
    yaw=0
    roll=0
    drop=0
    lateral=0
    fore=0
    arms=0
    if kind=="idle":
        wave=sin(t*tau)**2
        pitch=(1.5+1.4*m)*wave; drop=.018*wave
        arms=4*wave; yaw=1.8*sin(t*tau)
    elif kind=="turn":
        yaw=27*direction*envelope(t,.53,.17)
        roll=4*direction*lag; drop=.036*lag; arms=6*lag
    elif kind=="windup":
        k=smooth(t)
        pitch=-20*k; yaw=17*k; drop=(.08+.12*m)*k; fore=.11*k; arms=-33*k
    elif kind=="strike":
        k=envelope(t,.30,.055)
        pitch=-20*(1-smooth(t/.3))+31*k; yaw=-24*k; fore=-.17*k; arms=64*k
        drop=.04*k
    elif kind=="recover":
        k=1-smooth(t)
        pitch=22*k; yaw=-9*k; fore=-.07*k; arms=29*k
    elif kind=="hit":
        roll=-direction*(14-5*m)*e
        yaw=direction*18*e
        pitch=-10*lag; lateral=direction*.055*e; arms=19*lag
    elif kind=="stagger":
        pitch=-19*e+28*envelope(t,.73,.11)
        yaw=12*lag; drop=.20*lag; fore=.14*e; arms=-29*lag
    elif kind=="vulnerable":
        k=.85+.15*sin(t*tau)
        pitch=21*k; drop=.19*k; fore=.08*k
        yaw=3.15*sin(2*tau*t); arms=22*k
    elif kind=="airborne":
        pitch=-7+11*sin(t*tau); roll=10*sin(t*tau); drop=-.065
        arms=30+15*sin(t*tau+.55)
    elif kind=="knockback":
        pitch=-33*lag; yaw=13*e; fore=.13*lag; arms=-41*lag
    elif kind=="death":
        k=smooth(t)
        pitch=39*k; yaw=10*k; roll=24*k; drop=(.32+.19*m)*k; fore=.18*k; arms=52*k
    elif kind=="ragdoll":
        k=1-smooth(t)
        pitch=29*k; yaw=11*k; roll=-28*k; drop=.2*k; arms=42*k
    f.pose("root",(pitch*.61,roll*.51,yaw*.56),(lateral,fore,-drop))
    f.pose(role.body,(pitch*.42,roll*.32,yaw*.48))
    f.pose(role.head,(pitch*.27,roll*.41,yaw*.43))
    action_sign=-1 if role.action in ("saw","scythe") else 1
    for s,sign in (("L",1),("R",-1)):
        k= .38 if role.action=="shield" and s=="L" else (1. if sign==action_sign else .62)
        for joint in (f"shoulder_{s}",f"shoulder_upper_{s}",f"shoulder_lower_{s}",f"arm_hammer_{s}"):
            f.pose(joint,(k*arms,sign*.28*arms,sign*.18*arms))
        f.pose(f"elbow_{s}",(-.61*k*arms,0,sign*.14*arms))
        if kind in ("airborne","knockback"):
            f.pose(f"hip_{s}",((19+8*sign)*lag+10,sign*8,2*sign))
            f.pose(f"knee_{s}",(-34*lag-12,0,0))
    if kind in ("idle","windup","strike","recover","turn","vulnerable","hit","stagger") and role.legs:
        for upper,lower,tip in role.legs:
            tip=tip if tip and tip in f.bones else None
            foot=f.bones[tip].head_local if tip else f.bones[lower].tail_local
            f.solve(upper,lower,tip,foot,f.bones[lower].head_local-f.bones[upper].head_local,
                    orient=f.bones[tip].matrix_local.to_quaternion() if tip else None)
    if role.action=="mortar":
        f.pose("barrel",(-12+pitch*.8,0,0),(0,.145*e,0))
        f.pose("mortar_rack_L",(pitch*.46,0,0))
        f.pose("mortar_rack_R",(pitch*.46,0,0))
    if role.action in ("pulse","siphon","lance"):
        for i,b in enumerate(k for k in f.bones.keys() if k.startswith(("gyro","fin_","lance_","emitter_"))):
            f.pose(b,(arms*.74,arms*sin(i),arms*.37))
    if role.action in ("phase","shell"):
        for prefix in ("wing","shell"):
            for s,sign in (("L",1),("R",-1)):
                f.pose(f"{prefix}_{s}",(0,sign*arms*.78,sign*arms*.22))
    return f


def player(rig,t,kind,side=1):
    f=Frame(rig)
    q=t*tau
    k=envelope(t,.24,.06)
    lag=envelope(t,.35,.045)
    pose=(0,0,0)
    offset=(0,0,0)
    hands={}
    if kind in ("breathe","walk","sprint","strafe"):
        amp={"breathe":.013,"walk":.029,"sprint":.057,"strafe":.034}[kind]
        pitch=-9 if kind=="sprint" else 0
        pose=(pitch+amp*63*cos(q*2),side*amp*64*sin(q),amp*87*sin(q))
        offset=(side*amp*.49*sin(q),amp*.32*cos(q),amp*(.55-.45*cos(q*2)))
        for s,sign in (("L",1),("R",-1)):
            hands[s]=(amp*1.2*sign*cos(q), amp*2.2*sign*sin(q-.24),
                      amp*.53*sin(q*2-.37), amp*180*cos(q-.35))
    elif kind in ("jump","fall","land_light","land_heavy","dash","dash_forward","dash_back","hurt","recovery"):
        if kind=="jump":
            pose=(-13*k,0,side*3*k); offset=(0,.062*k,.095*k)
        elif kind=="fall":
            pose=(-6+2*sin(q),4*sin(q),0); offset=(0,.022,.05+.013*cos(q))
        elif kind.startswith("land"):
            a=1. if kind=="land_heavy" else .51
            pose=(21*a*k,0,5*a*lag); offset=(0,.075*a*lag,-.13*a*k)
        elif kind=="dash":
            pose=(-7*k,side*14*k,side*14*lag); offset=(-side*.13*k,.08*k,-.055*lag)
        elif kind=="dash_forward":
            pose=(-11*k,0,-2*lag); offset=(0,.115*k,-.045*lag)
        elif kind=="dash_back":
            pose=(10*k,0,2*lag); offset=(0,-.081*k,.046*lag)
        elif kind=="hurt":
            pose=(-12*k,side*13*k,-side*10*k); offset=(side*.1*k,.095*k,-.051*k)
        else:
            pose=(12*(1-smooth(t)),0,-7*(1-smooth(t))); offset=(0,.06*(1-smooth(t)),0)
        for s,sign in (("L",1),("R",-1)):
            hands[s]=(sign*.027*lag,.048*lag,.05*lag,14*lag)
    elif kind in ("punch","combo","parry","ability"):
        for s,sign in (("L",1),("R",-1)):
            lead= side==sign
            if kind=="combo":
                u=min(1,max(0,(t-(0 if lead else .39))/.58))
                power=envelope(u,.41,.025)
                wind=envelope(u,.16,0,.38)
            elif kind=="punch":
                power=(1 if lead else .09)*envelope(t,.4,.06)
                wind=(1 if lead else .13)*envelope(t,.17,0,.37)
            elif kind=="parry":
                power=(1. if lead else .57)*k; wind=0
            else:
                power=lag; wind=k*.31
            hands[s]=(-sign*(.13*power-.045*wind),-.27*power+.12*wind,
                      (.14 if kind=="parry" else .055)*power,.0-24*power+15*wind)
        turn=hands["L"][1]-hands["R"][1]
        pose=(-3*k,turn*42,turn*29)
        offset=(turn*.065,.051*k-.079*lag,.039*k)
    elif kind in ("grapple_fire","grapple_pull","grapple_release","slam"):
        if kind=="grapple_fire":
            k=envelope(t,.31,.23)
        if kind=="grapple_pull":
            k=.86+.14*sin(q)
        elif kind=="grapple_release":
            k=1-smooth(t)
        if kind=="slam":
            anticipation=envelope(t,.31,0,.51)
            down=envelope(t,.56,.10)
            pose=(-18*anticipation+20*down,0,2.8*down)
            offset=(0,.084*anticipation-.15*down,.168*anticipation-.065*down)
            hands={"L":(-.09*down,-.13*down,.04*anticipation,22*down),
                   "R":(.09*down,-.13*down,.04*anticipation,22*down)}
        else:
            pose=(4*k,-9*k,-10*k)
            offset=(-.07*k,-.063*k,.048*k)
            hands={"L":(-.095*k,-.19*k,.118*k,-17*k),
                   "R":(.018*k,.073*k,-.04*k,12*k)}
            f.pose("grapple_hatch",(0,89*k,0))
    f.pose("view_root",pose,offset)
    for s,sign in (("L",1),("R",-1)):
        a,b,c=(f"{joint}_{s}" for joint in ("shoulder","elbow","wrist"))
        if c not in f.bones:
            continue
        x,y,z,flex=hands.get(s,(0,0,0,0))
        rest=f.bones[c]
        origin=f.matrix(c).translation
        target=origin+Vector((x,y,z))
        q=Quaternion((1,0,0),radians(flex))@f.matrix(c).to_quaternion()
        bend=f.bones[b].head_local-f.bones[a].head_local+Vector((sign*.28,0,-.32))
        f.solve(a,b,c,target,bend,orient=q,allow_root_slide=.245)
    return f


PLAYER_CLIPS=(
    ("breathe",72,"breathe",1,True,{}),("walk",32,"walk",1,True,{}),
    ("sprint",20,"sprint",1,True,{}),("strafe_l",28,"strafe",1,True,{}),
    ("strafe_r",28,"strafe",-1,True,{}),("backpedal",32,"walk",-1,True,{}),
    ("jump",16,"jump",1,False,{}),("fall",30,"fall",1,True,{}),
    ("land_light",11,"land_light",1,False,{"ground_contact":2}),
    ("land_heavy",19,"land_heavy",1,False,{"ground_contact":4}),
    ("punch_l",11,"punch",1,False,{"impact":4}),("punch_r",11,"punch",-1,False,{"impact":4}),
    ("punch_combo",24,"combo",1,False,{"impact_l":6,"impact_r":15}),
    ("parry_l",11,"parry",1,False,{"parry":3}),("parry_r",11,"parry",-1,False,{"parry":3}),
    ("dash_l",13,"dash",1,False,{}),("dash_r",13,"dash",-1,False,{}),
    ("dash_forward",12,"dash_forward",0,False,{}),("dash_back",14,"dash_back",0,False,{}),
    ("grapple_deploy",18,"grapple_fire",1,False,{"launch":6}),
    ("grapple_pull",24,"grapple_pull",1,True,{}),
    ("grapple_release",13,"grapple_release",1,False,{"release":0}),
    ("meteor_slam",22,"slam",1,False,{"impact":12}),
    ("hurt_l",13,"hurt",1,False,{}),("hurt_r",13,"hurt",-1,False,{}),
    ("ability",23,"ability",1,False,{"activate":8}),("recovery",12,"recovery",1,False,{}),
)


def pose_preview(scene,rig,clip,frames,out,key,samples,viewmodel=False):
    studio=collection("Preview studio")
    # Use an opaque, neutral stage for reading silhouettes.
    scene.world=bpy.data.worlds.new("Preview world")
    scene.world.color=(.22,.22,.22)
    pos,target,lens=((0,0,0),(0,-1,0),18) if viewmodel else (
        (1.86,-3.15,1.53),(0,0,.68),65)
    if not viewmodel:
        corners=[rig.matrix_world @ (obj.matrix_world @ Vector(v)) for obj in rig.children
                 if obj.type=="MESH" for v in obj.bound_box]
        h=max(v.z for v in corners)
        mag=h/1.35
        pos=tuple(x*mag for x in pos);target=tuple(x*mag for x in target)
    else:
        mag=.44
    scene.camera=camera(studio,"Pose camera",pos,target,lens)
    if not viewmodel:
        from kit import Form, surface
        stage=Form()
        stage.box((0,0,-.10),(h*9,h*9,.18),"stage")
        ground=bpy.data.objects.new("Contact stage",stage.finish(
            "Contact stage",{"stage":surface("stage",(.044,.058,.075),rough=.84)}))
        studio.objects.link(ground)
    light(studio,"Key",(-3*mag,-4*mag,6*mag),(1,.82,.64),490*mag*mag,4*mag,(0,0,0))
    light(studio,"Rim",(2*mag,2*mag,4*mag),(.42,.75,1),620*mag*mag,3*mag,(0,0,0))
    light(studio,"Face",(3*mag,-2*mag,2*mag),(.70,.87,1),160*mag*mag,2*mag,(0,0,0))
    render_setup(scene,min(samples,12),416,280)
    track=rig.animation_data.nla_tracks[clip]
    track.mute=False
    paths=[]
    try:
        for i,frame in enumerate(frames):
            scene.frame_set(frame)
            if viewmodel and clip=="rc_meteor_slam":
                # The runtime slam lowers the eye line during impact.
                from arenas import point_at
                dip=envelope(frame/22,.56,.1)
                point_at(scene.camera,(0,-1,-.40*dip))
            p=out/"previews"/"frames"/f"{key}_{clip}_{i}.png"
            p.parent.mkdir(exist_ok=True,parents=True)
            scene.render.filepath=str(p)
            bpy.ops.render.render(write_still=True)
            paths.append(str(p.relative_to(out)))
    finally:
        track.mute=True
        scene.frame_set(0)
        scene.camera=None
        for obj in list(studio.objects):
            bpy.data.objects.remove(obj,do_unlink=True)
        bpy.data.collections.remove(studio)
    return paths


def export_take(rig,key,out,metadata,subdir="characters",sockets=()):
    for track in list(rig.animation_data.nla_tracks):
        if track.name not in metadata:
            # Retain source Actions for edit/reference without exporting their tracks.
            track.strips[0].action.use_fake_user=True
            rig.animation_data.nla_tracks.remove(track)
    scene=bpy.context.scene
    scene.frame_end=max(int(t.strips[0].frame_end) for t in rig.animation_data.nla_tracks)
    scene.frame_set(0)
    source=f"source/{subdir}/{key}.blend"
    model=f"{subdir}/{key}.glb"
    for socket in sockets:
        parent=rig.data.bones[socket["bone"]]
        empty=bpy.data.objects.new(socket["id"],None)
        scene.collection.objects.link(empty)
        empty.empty_display_type="SPHERE"
        empty.empty_display_size=socket["radius_m"]
        empty.parent=rig
        empty.parent_type="BONE"
        empty.parent_bone=parent.name
        empty.location=socket["blender_local"]
        empty.location.y-=parent.length
    save(out/source)
    with TemporaryDirectory() as folder:
        raw=Path(folder)/"takes.glb"
        if bpy.ops.export_scene.gltf(filepath=str(raw),export_format="GLB",
            export_animations=True,export_animation_mode="NLA_TRACKS",export_frame_range=False,
            export_anim_slide_to_zero=True,export_force_sampling=True,export_skins=False,
            export_apply=True,export_yup=True) != {"FINISHED"}:
            raise RuntimeError(f"Could not export {key}")
        doc=append_clips(ROOT/"assets"/f"{key}.glb",raw,out/model,metadata,sockets)
    return dict(id=key,file=model,source=source,skeleton=rig.name,bones=hierarchy(doc),
                clips=clip_records(doc))


def build_characters(out,previews,samples):
    from execution import bind_socket_sources, socket_specs, viewmodel_sockets
    sockets=socket_specs()
    results=[]
    for key in BUILDERS:
        scene,rig=make_rig(key)
        metadata={}
        preview=[]
        if key not in ROLES:
            for name,count,kind,side,loop,events in PLAYER_CLIPS:
                name="rc_"+name
                metadata[name]=bake(rig,name,count,lambda t:player(rig,t,kind,side),events,loop)
            if previews and key in ("player_gauntlets","char_bastion_shield"):
                for name,frames in (("rc_punch_combo",(2,6,15,21)),("rc_meteor_slam",(4,7,12,18)),
                                    ("rc_grapple_deploy",(1,6,10,15)),("rc_sprint",(0,5,10,15))):
                    preview+=pose_preview(scene,rig,name,frames,out,key,samples,True)
        else:
            role=ROLES[key]
            for name,rate,seconds in (("walk",.23,.68+role.mass*.55),("run",1.,.46+role.mass*.47)):
                clip="rc_"+(("hover_" if not role.legs else "")+name)
                speed=role.stride*(.57+rate*.58)/(seconds*(.64-.15*rate))
                metadata[clip]=bake(rig,clip,round(seconds*FPS),lambda t:walk(rig,role,t,rate),
                                    loop=True,reference_speed_mps=round(speed,3))
            wind=round(9+role.mass*11)
            strikes=(
                ("idle",49,"idle",1,True,{}),("turn_l",16,"turn",1,False,{}),
                ("turn_r",16,"turn",-1,False,{}),("attack_windup",wind,"windup",1,False,{}),
                ("attack_strike",round(11+role.mass*5),"strike",1,False,{"impact":4}),
                ("attack_recover",round(12+role.mass*7),"recover",1,False,{}),
                ("hit_l",13,"hit",1,False,{}),("hit_r",13,"hit",-1,False,{}),
                ("hit_front",13,"knockback",1,False,{}),("hit_back",13,"hit",0,False,{}),
                ("heavy_stagger",23,"stagger",1,False,{}),
                ("glory_ready",34,"vulnerable",1,True,{}),
                ("airborne",22,"airborne",1,True,{}),("knockback",17,"knockback",1,False,{}),
                ("death",34,"death",1,False,{"ragdoll_handoff":19}),
                ("ragdoll_entry",14,"ragdoll",1,False,{"ragdoll_handoff":8}),
            )
            for name,count,kind,side,loop,events in strikes:
                name="rc_"+name
                metadata[name]=bake(rig,name,count,lambda t:reaction(rig,role,t,kind,side),events,loop)
            if previews:
                for name,frames in (("rc_"+("run" if role.legs else "hover_run"),(3,9)),
                                    ("rc_attack_strike",(4,8)),("rc_glory_ready",(7,))):
                    preview+=pose_preview(scene,rig,name,frames,out,key,samples)
        attachments=sockets[key] if key in ROLES else viewmodel_sockets(key)
        row=export_take(rig,key,out,metadata,sockets=bind_socket_sources(rig,attachments))
        if not previews:
            preview=[str(p.relative_to(out)) for p in sorted((out/"previews/frames").glob(f"{key}_rc_*.png"))]
        row.update(type="enemy" if key in ROLES else "viewmodel",previews=preview,
                   attachment_points=attachments,legacy_asset=f"assets/{key}.glb")
        results.append(row)
    return results
