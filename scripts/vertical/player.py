"""Reference-space trajectories for the camera-mounted gauntlet rigs."""
from dataclasses import dataclass
from functools import partial
from math import asin, cos, pi, sin

from mathutils import Matrix, Quaternion, Vector

from animation import Frame, envelope, player as combat_pose, smooth
from arenas import xyz


def phase(t, start, stop):
    return smooth((t-start)/(stop-start))


@dataclass(frozen=True)
class Take:
    name: str
    mode: str
    frames: int
    loop: bool = False
    side: int = 1
    amount: float = 1
    entry: str = "air"
    exit: str = "air"
    action: str = ""


T = Take
TAKES = (
    T("climb_up","cycle",28,True,entry="climb",exit="climb"),
    T("mantle_chest","mantle",18,entry="air",exit="ground"),
    T("surface_approach","reach",13,amount=.78,exit="reach"),
    T("grip_left","reach",9,exit="hang_left"),
    T("grip_right","reach",10,side=-1,exit="hang_right"),
    T("attach_both","reach",13,amount=2,exit="hang"),
    T("climb_down","cycle",30,True,amount=-.86,entry="climb",exit="climb"),
    T("climb_left","lateral",27,True,entry="climb",exit="climb"),
    T("climb_right","lateral",27,True,-1,entry="climb",exit="climb"),
    T("hang","hang",29,True,entry="hang",exit="hang"),
    T("hang_one_handed","hang",26,True,amount=.55,entry="hang_left",exit="hang_left"),
    T("reach_higher","reach",15,amount=1.2,entry="hang_right",exit="hang"),
    T("reposition_hands","reach",14,amount=1.6,entry="hang_right",exit="hang"),
    T("climb_pull","pull",15,entry="hang",exit="hang"),
    T("pillar_front","cycle",26,True,amount=.92,entry="climb",exit="climb"),
    T("pillar_alternate","cycle",28,True,side=-1,amount=.84,entry="climb",exit="climb"),
    T("pillar_lateral","lateral",25,True,amount=.78,entry="climb",exit="climb"),
    T("pillar_cylinder","curve",30,True,amount=.71,entry="climb",exit="climb"),
    T("pillar_next_face","turn",19,amount=.75,entry="hang",exit="hang"),
    T("corner_external","turn",21,amount=1,entry="hang",exit="hang"),
    T("corner_internal","turn",18,amount=-1,entry="hang",exit="hang"),
    T("pillar_top_reach","ledge",13,amount=1.12,entry="hang",exit="ledge"),
    T("pillar_top_out","mantle",18,amount=1.12,entry="ledge",exit="ground"),
    T("pillar_launch","release",12,amount=1.15,entry="hang",action="jump"),
    T("grip_fail","release",12,amount=.63,entry="hang",action="hurt"),
    T("climb_release","release",10,amount=.78,entry="hang",action="recovery"),
    T("fall_away","release",14,amount=1.08,entry="hang",action="fall"),
    T("jump_away","release",11,amount=1.22,entry="hang",action="jump"),
    T("emergency_grab","ledge",12,amount=1.35,exit="ledge"),
    T("missed_grip_recovery","reach",12,amount=.89,action="hurt"),
    T("mantle_low","mantle",12,amount=.48,exit="ground"),
    T("mantle_waist","mantle",15,amount=.74,exit="ground"),
    T("ledge_overhead","ledge",15,amount=1.25,exit="ledge"),
    T("hang_to_mantle","mantle",18,amount=1.,entry="ledge",exit="ground"),
    T("running_mantle","mantle",14,amount=.81,entry="ground",exit="ground"),
    T("sprinting_mantle","mantle",12,amount=.72,entry="ground",exit="ground"),
    T("airborne_ledge","ledge",13,amount=1.05,exit="ledge"),
    T("falling_ledge_recovery","ledge",15,amount=1.3,exit="ledge"),
    T("sideways_ledge","ledge",13,side=-1,amount=1.18,exit="ledge"),
    T("one_handed_ledge","ledge",14,amount=.83,exit="ledge_left"),
    T("grapple_to_ledge","ledge",13,amount=1.17,entry="grapple",exit="ledge"),
    T("dash_to_ledge","ledge",10,amount=1.13,entry="dash",exit="ledge"),
    T("ledge_release","release",11,amount=.87,entry="ledge",action="fall"),
    T("vault_low","vault",12,amount=.67,entry="ground"),
    T("vault_running","vault",13,amount=.91,entry="ground"),
    T("vault_sprinting","vault",11,amount=1.21,entry="ground"),
    T("vault_one_handed","vault",12,amount=.79,entry="ground"),
    T("vault_two_handed","vault",15,amount=1.08,entry="ground"),
    T("vault_directional","vault",13,side=-1,amount=.86,entry="ground"),
    T("vault_to_air","impulse",9,amount=.8,action="jump"),
    T("vault_to_land","impulse",10,amount=.71,exit="ground",action="land_light"),
    T("wall_run_left_entry","wall_entry",11,exit="wall_left"),
    T("wall_run_right_entry","wall_entry",11,side=-1,exit="wall_right"),
    T("wall_run_left","wall",18,True,entry="wall_left",exit="wall_left"),
    T("wall_run_right","wall",18,True,-1,entry="wall_right",exit="wall_right"),
    T("wall_run_accelerate","wall_entry",13,amount=1.28,entry="wall_left",exit="wall_left"),
    T("wall_run_release","wall_exit",10,entry="wall_left",action="fall"),
    T("wall_run_jump","wall_exit",12,entry="wall_left",action="jump"),
    T("wall_run_to_grapple","wall_exit",15,entry="wall_left",exit="grapple",action="grapple_fire"),
    T("wall_run_to_mantle","mantle",15,side=-1,entry="wall_right",exit="ground"),
    T("wall_run_to_dash","wall_exit",11,entry="wall_left",exit="dash",action="dash"),
    T("wall_kick_front","kick",11,amount=.94),
    T("wall_kick_left","kick",11,amount=1.12),
    T("wall_kick_right","kick",11,side=-1,amount=1.12),
    T("wall_jump_backward","kick",13,amount=.78),
    T("wall_jump_upward","kick",12,amount=1.27),
    T("wall_jump_directional","kick",12,side=-1,amount=.88),
    T("wall_jump_recovery","impulse",12,action="recovery"),
    T("slide_entry","slide",12,entry="ground",exit="slide"),
    T("slide_hold","slide",22,True,entry="slide",exit="slide"),
    T("slide_left","slide",20,True,amount=1.35,entry="slide",exit="slide"),
    T("slide_right","slide",20,True,-1,1.35,"slide","slide"),
    T("slide_recovery","slide_exit",13,entry="slide",exit="ground",action="recovery"),
    T("slide_to_jump","slide_exit",12,entry="slide",action="jump"),
    T("slide_to_attack","slide_exit",13,entry="slide",exit="combat",action="punch"),
    T("air_speed","air",22,True,amount=1.33),
    T("air_adjust_left","air",13,amount=.83),
    T("air_adjust_right","air",13,side=-1,amount=.83),
    T("air_fall","air",24,True,amount=.72),
    T("air_controlled_descent","air",25,True,amount=.47),
    T("land_light","impulse",11,exit="ground",action="land_light"),
    T("land_heavy","impulse",18,exit="ground",action="land_heavy"),
    T("land_momentum","impulse",10,amount=.64,exit="ground",action="land_light"),
    T("land_to_sprint","land_sprint",16,exit="ground",action="land_light"),
    T("land_to_attack","impact_attack",15,exit="combat",action="punch"),
    T("pillar_launch_attack","release",15,entry="hang",exit="combat",action="punch"),
    T("climb_to_meteor","release",18,entry="hang",exit="combat",action="slam"),
    T("wall_run_to_meteor","wall_exit",17,entry="wall_left",exit="combat",action="slam"),
    T("wall_jump_melee","impact_attack",16,amount=1.2,exit="combat",action="punch"),
    T("grapple_air","impulse",15,exit="grapple",action="grapple_fire"),
    T("grapple_hang","hang_action",17,entry="hang_right",exit="grapple",action="grapple_fire"),
    T("grapple_to_climb","reach",13,amount=2,entry="grapple",exit="hang"),
    T("grapple_to_mantle","mantle",15,amount=1.17,entry="grapple",exit="ground"),
    T("climb_to_dash","release",13,entry="hang",exit="dash",action="dash_forward"),
    T("air_parry","impulse",12,amount=.91,exit="combat",action="parry"),
    T("air_melee_left","impulse",12,exit="combat",action="punch"),
    T("air_melee_right","impulse",12,side=-1,exit="combat",action="punch"),
    T("hang_guard_right","hang_action",12,side=-1,entry="hang_left",exit="hang_left",action="parry"),
    T("elevated_glory_entry","reach",12,amount=.94,exit="execution"),
    T("air_glory_entry","reach",10,side=-1,amount=.96,exit="execution"),
    T("traversal_interrupt","release",14,amount=1.39,entry="hang",action="hurt"),
)

CHAINS = {s:tuple(f"{joint}_{s}" for joint in ("shoulder","elbow","wrist")) for s in ("L","R")}
SIDES = (("L",1),("R",-1))
WALL_Y = -.445
LEDGE_Z = -.18
PILLAR_RADIUS = .84
UP = Vector((0,0,1))
OUT = Vector((0,1,0))


def contact_offset(normal):
    return .099 if normal.z<.5 else .095


def contact_profile(take, s):
    lead = s == take.side
    m = take.mode
    if m in ("cycle","lateral","curve"):
        return [(0,.08),(.40,1)] if lead else [(0,.57),(.88,1)]
    if m == "turn":
        return [(0,.11),(.49,1)] if lead else [(0,.45),(.89,1)]
    if m in ("hang","pull","release","hang_action"):
        if take.entry == "hang_left" and s < 0 or take.entry == "hang_right" and s > 0:
            return []
        return [(0,.21 if m=="release" else 1)]
    if m == "reach":
        if take.exit=="execution" or take.exit in ("reach","air"):
            return []
        if take.entry.startswith("hang_") and ((s<0)==take.entry.endswith("right")):
            return [(0,1)]
        return [(.50 if lead else .73,1)] if lead or take.amount>=1.2 else []
    if m in ("ledge","mantle","vault"):
        two = m != "vault" and take.exit != "ledge_left" or m == "vault" and take.amount >= 1
        if not lead and not two:
            return []
        start = 0 if take.entry=="ledge" else (.31 if lead else .42)
        return [(start,(1 if m=="ledge" else (.70 if lead else .77)))]
    return []


def wrist_pose(rig,take,t,eye,side,s):
    m=take.mode
    lead=s==take.side
    rest=rig.data.bones[CHAINS[side][-1]]
    neutral=rest.head_local.copy()
    neutral.y+=.115
    neutral.z-=.065
    home=rest.matrix_local.to_quaternion()
    normal=OUT
    touch=Vector((s*.265,WALL_Y,-.113))
    orient=Quaternion((1,0,0),-1.40) @ home
    active=1.
    retract=0.
    hooks=contact_profile(take,s)
    if m in ("cycle","lateral","curve"):
        a,b=(.08,.40) if lead else (.57,.88)
        u=phase(t,a,b)
        retract=sin(pi*u)*(.091 if lead else .078)
        delta=Vector((take.side*.23*take.amount,0,0)) if m in ("lateral","curve") else Vector((0,0,.225*take.amount))
        touch.z+=.020 if lead else .060
        touch+=delta*u
        if m=="curve":
            theta=-s*asin(.265/PILLAR_RADIUS)+curve_angle(take,u)
            orbit=Quaternion(UP,theta)
            normal=orbit@OUT
            touch=Vector((0,WALL_Y-PILLAR_RADIUS,touch.z))+normal*PILLAR_RADIUS
            orient=orbit@orient
            retract+=sin(pi*u)*.022
    elif m == "turn":
        u=phase(t,.11 if lead else .45,.49 if lead else .89)
        retract=.101*sin(pi*u)
        normal=Quaternion(UP,take.amount*.66*u)@OUT
        touch.x+=take.amount*.112*u
        touch.y+=abs(take.amount)*.035*u
        orient=Quaternion(UP,take.amount*.66*u)@orient
    elif m in ("ledge","mantle","vault") or m=="release" and take.entry=="ledge":
        normal=UP
        touch=Vector((s*(.27 if m!="vault" else .245),-.451,ledge_height(take)))
        orient=Quaternion((1,0,0),.07 if m=="vault" else -.08)@home
    if m in ("ledge","mantle","vault","reach"):
        start=hooks[0][0] if hooks else (.46 if lead else .69)
        active=phase(t,0,start) if start else 1
        if not hooks:
            active=(.76 if lead else .25)*envelope(t,.53,.035,.96)
        elif hooks[0][1] < 1:
            active*=1-phase(t,hooks[0][1],1)
        if m=="reach":
            touch.z+=(take.amount-1)*.08
    elif m=="release":
        active=1-phase(t,.21,.50 if lead else .63)
    elif m in ("hang","hang_action") and not hooks:
        active=0
    inverse=camera_rotation(take,t).inverted()
    wrist = inverse@(touch + normal*(contact_offset(normal)+retract) - eye)
    return neutral.lerp(wrist,active), home.slerp(inverse@orient,active),touch,normal,active


def ledge_height(take):
    return LEDGE_Z + (take.amount-1)*.20


def curve_angle(take,t):
    return -take.side*.25*take.amount*t


def camera_rotation(take,t):
    return Quaternion(UP,curve_angle(take,t) if take.mode=="curve" else 0)


def camera_path(take,t):
    m=take.mode
    if m=="cycle":
        p=.225*take.amount*(.50*phase(t,.13,.46)+.50*phase(t,.56,.96))
        return Vector((.012*sin(2*pi*t),0,p))
    if m=="curve":
        radius=PILLAR_RADIUS-WALL_Y
        orbit=camera_rotation(take,t)@Vector((0,radius,0))
        return orbit-Vector((0,radius,0))+Vector((0,0,.014*sin(2*pi*t)))
    if m=="lateral":
        return Vector((take.side*.23*take.amount*t,.017*sin(pi*t)**2,.016*sin(2*pi*t)))
    if m in ("mantle","vault"):
        lift=phase(t,.42,.83)
        pass_edge=phase(t,.72,1)
        return Vector((.062*(take.side-1)*lift,-.074*lift-.54*pass_edge,
                       (.14+.079*take.amount)*lift))
    if m=="pull":
        return Vector((0,-.045*phase(t,.20,.83),.17*phase(t,.14,.84)))
    if m=="release":
        u=phase(t,.21,1)
        return Vector((0,.20*u,-.095*u*take.amount))
    if m=="turn":
        return Vector((.109*phase(t,.30,.98)*take.amount,0,0))
    if m=="hang":
        return Vector((.012*sin(2*pi*t),.008*cos(2*pi*t)-.008,0))
    return Vector()


def lean(rig,t,take):
    m=take.mode
    q=2*pi*t
    if m.startswith("wall"):
        weight=phase(t,0,.52) if m=="wall_entry" else 1
        step=.75*sin(q)+.25*sin(2*q-.5)
        tilt=take.side*(12+3*step)*weight*take.amount
        pose=combat_pose(rig,t,"sprint",take.side)
        pose.pose("view_root",(-5*weight,tilt,4*take.side*weight),
                  (.046*take.side*weight,.024*step,-.032*weight))
        return pose
    if m.startswith("slide"):
        weight=1 if take.loop or m=="slide_exit" else phase(t,0,.60)
        pose=Frame(rig)
        pose.pose("view_root",(12*weight,take.side*9*weight*take.amount,4*take.side),
                  (take.side*.043*weight,.033,-.103*weight+.007*cos(q)))
        for hand,s in SIDES:
            pose.pose(f"shoulder_{hand}",(9*weight,s*6,-s*(8+3*sin(q))))
            pose.pose(f"elbow_{hand}",(-11+s*4*sin(q),0,s*4))
        return pose
    if m=="kick":
        j=envelope(t,.35,.065,.78)*take.amount
        pose=combat_pose(rig,t,"jump",take.side)
        pose.pose("view_root",(-22*j,take.side*11*j,8*take.side*j),
                  (.06*take.side*j,.12*j,.065*j))
        return pose
    if m=="air":
        weight=(.81+.19*cos(q)) if take.loop else envelope(t,.38,.12)
        pose=combat_pose(rig,t,"fall",take.side)
        pose.pose("view_root",(-9*weight*take.amount,9*take.side*weight,6*take.side*weight),
                  (.052*take.side*weight,.044*weight,-.058*weight*take.amount))
        return pose
    return combat_pose(rig,t,take.action or "recovery",take.side)


def blend_frames(first,second,weight):
    for name in first.local.keys() | second.local.keys():
        p,q,s=first.local.get(name,Matrix.Identity(4)).decompose()
        x,y,z=second.local.get(name,Matrix.Identity(4)).decompose()
        first.local[name]=Matrix.LocRotScale(p.lerp(x,weight),q.slerp(y,weight),s.lerp(z,weight))
    return first


def sample(rig,take,t):
    m=take.mode
    if m in ("wall_exit","slide_exit"):
        return blend_frames(lean(rig,t,Take("",m.split("_")[0],0,True,take.side)),
                            combat_pose(rig,phase(t,.19,1),take.action,take.side),phase(t,.08,.50))
    if m in ("land_sprint","impact_attack"):
        first=combat_pose(rig,min(1,t*2.4),"land_light" if m=="land_sprint" else "jump",take.side)
        second=combat_pose(rig,phase(t,.29,1),"sprint" if m=="land_sprint" else take.action,take.side)
        return blend_frames(first,second,phase(t,.28,.53))
    articulated=any(name.startswith("PK_Finger_") for name in rig.data.bones.keys())
    if m in ("impulse","wall","wall_entry","kick","slide","air"):
        return lean(rig,t,take)
    pose=Frame(rig)
    eye=camera_path(take,t)
    push = phase(t,.38,.79) if m in ("mantle","vault") else 0
    strain=sin(2*pi*t)
    pose.pose("view_root",(push*9,2.4*strain,1.7*take.side*strain),
              (.01*strain,-.022*push,-.075*push))
    pose.contacts={}
    for hand,s in SIDES:
        a,b,c=CHAINS[hand]
        if c not in pose.bones:
            continue
        aim,rot,touch,normal,weight=wrist_pose(rig,take,t,eye,hand,s)
        pole=Vector((s*.60,.16,-.75 if m not in ("mantle","vault") else -.94))
        actual=pose.solve(a,b,c,aim,pole,orient=rot,allow_root_slide=.058)
        pose.contacts[hand]=(actual,aim,touch,normal,weight,pole)
        if articulated:
            # Free fingers open during swing; a ledge curls farther than a planar brace.
            active_contact = max(0.,weight - min(1.,(camera_rotation(take,t)@aim+eye-touch-normal*contact_offset(normal)).length*7))
            close = (60 if m in ("ledge","mantle","vault") else 36)*active_contact
            for index in range(4):
                joint=f"PK_Finger_{hand}_{index}"
                bias=(3-index)*2.6
                pose.pose(joint,(close*.64+bias,-s*1.7*index*(1-weight),0))
                pose.pose(joint+"_tip",(close*.80+bias,0,0))
            pose.pose(f"PK_Thumb_{hand}",(close*.60,0,s*(12+weight*18)))
            pose.pose(f"PK_Thumb_{hand}_tip",(close*.68,0,s*3))
    if take.action and m in ("release","hang_action","reach"):
        u=phase(t,.24,.88)
        attack=combat_pose(rig,u,take.action,take.side)
        if m=="hang_action":
            free=CHAINS["L" if take.side>0 else "R"]
            # Preserve the loaded arm and its shoulder frame while the free arm acts.
            for joint in free+("grapple_hatch",):
                if joint in attack.local:
                    base=pose.local.get(joint,Matrix.Identity(4))
                    loc,rot,scale=base.decompose()
                    x,y,z=attack.local[joint].decompose()
                    pose.local[joint]=Matrix.LocRotScale(loc.lerp(x,u),rot.slerp(y,u),scale.lerp(z,u))
        elif m=="release" or take.exit=="air":
            blend_frames(pose,attack,phase(t,.28,.57))
    return pose


def describe(rig,take):
    phases = {}
    references = {}
    events = {}
    for hand,s in SIDES:
        spans=contact_profile(take,s)
        timeline=[]
        last=0
        refs=[]
        for start,end in spans:
            a,b=round(start*take.frames),round(end*take.frames)
            if a>last:
                timeline.append(dict(phase="reposition" if last else "approach",start=last,end=a))
            timeline.append(dict(phase="grip",start=a,end=min(a+1,b)))
            timeline.append(dict(phase="support",start=min(a+1,b),end=b))
            events[f"grip_{hand}_{a}"]=a
            if b<take.frames:
                events[f"release_{hand}_{b}"]=b
            _,rot,contact,normal,_,=wrist_pose(rig,take,start,camera_path(take,start),hand,s)
            refs.append(dict(frame=a,point=xyz(contact),surface_normal=xyz(normal),
                             wrist_to_contact_m=contact_offset(normal),
                             wrist_rotation_xyzw=[round(v,6) for v in (rot.x,rot.z,-rot.y,rot.w)],
                             finger_curl_radians=.94 if take.mode in ("ledge","mantle") else .62))
            last=b
        if last<take.frames:
            timeline.append(dict(phase="release" if last else "free",start=last,end=take.frames))
        phases[hand]=timeline
        references[hand]=refs
    if take.action in ("punch","slam","parry","grapple_fire") or take.mode=="impact_attack":
        events[{"slam":"impact","punch":"impact","parry":"parry","grapple_fire":"launch"}[take.action]]=round(
            take.frames*(.64 if take.mode in ("release","wall_exit","hang_action") else .4))
    if take.name.startswith("land") or take.name=="vault_to_land":
        events["foot_plant"]=max(1,round(take.frames*.22))
    if take.mode=="kick":
        events["wall_foot_push"]=round(take.frames*.35)
    if take.mode in ("wall","wall_entry"):
        events["wall_foot_plant"]=round(take.frames*.35)
        events["wall_foot_release"]=round(take.frames*.60)
    foot=[dict(event=key,frame=frame,reference_node=f"PK_FootReference_{'L' if take.side>0 else 'R'}",
               normal_hint=[take.side,0,0] if key.startswith("wall") else [0,1,0])
          for key,frame in events.items() if "foot_" in key]
    return events, dict(entry_pose=take.entry,exit_pose=take.exit,hand_phases_frames=phases,
                         grip_references=references, reference_eye_track=[
                             xyz(camera_path(take,i/take.frames)) for i in range(take.frames+1)],
                         reference_eye_yaw_rad=[round(curve_angle(take,i/take.frames),5)
                                                if take.mode=="curve" else 0
                                                for i in range(take.frames+1)],
                         interruptible_frames=[0,take.frames] if not any(references.values()) else [take.frames],
                         foot_placements=foot, requires_runtime_ik=bool(foot) or any(references.values()),
                         contact_frame="view_reference",
                         clearance=dict(camera_radius_m=.17,shoulder_radius_m=.30),
                         target_nodes={s:dict(wrist=f"PK_Wrist_{s}",palm=f"PK_Palm_{s}",
                                              elbow=f"PK_ElbowPole_{s}") for s,_ in SIDES})


def clips(rig,pilot):
    for take in TAKES[:2] if pilot else TAKES:
        events,extra=describe(rig,take)
        yield take.name,take.frames,partial(sample,rig,take),events,take.loop,extra
