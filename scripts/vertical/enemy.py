"""Per-archetype locomotion, load-bearing poses and bone-local contact sockets."""
from functools import partial
from math import cos, sin, pi

from mathutils import Quaternion, Vector
from mathutils.bvhtree import BVHTree

from animation import Frame, ROLES, envelope, reaction, walk
from arenas import xyz
from execution import local_geometry
from player import phase

# Only limbs that can bear or hook load are used for formation contact.
ARMS = {
    "swarmer": ("shoulder","elbow",None),
    "brute": ("shoulder","elbow","wrist"),
    "enemy_stalker": ("shoulder","elbow","scythe"),
    "enemy_shieldbearer": ("shoulder","elbow","baton"),
    "boss_warden": ("shoulder","elbow",None),
}
CLIMBERS = {"swarmer","brute","enemy_stalker"}
SUPPORTS = CLIMBERS | {"enemy_shieldbearer"}
HOVERS = {"volatile_orb","enemy_siphon","boss_cryo_archon"}

VERTICAL = (
    ("elevated_approach","approach",21,True,"ground","ground"),
    ("look_up","look",14,False,"ground","ready"),
    ("reach_up","reach",14,False,"ready","reach"),
    ("climb_attempt","reach",18,False,"ready","brace"),
    ("ledge_grab","grab",15,False,"air","hang"),
    ("platform_pull","pull",23,False,"hang","ground"),
    ("elevated_jump","launch",16,False,"ready","air"),
    ("elevated_land","land",15,False,"air","ground"),
    ("climb_fail","fail",16,False,"brace","air"),
    ("elevated_fall","fall",22,True,"air","air"),
    ("air_impact","hit",13,False,"air","air"),
    ("attack_above","attack",19,False,"ready","combat"),
    ("attack_after_climb","attack",17,False,"ground","combat"),
    ("climb_to_combat","recover",14,False,"ground","combat"),
)
FORMATION = (
    ("brace_wall","brace",16,False,"ground","brace"),
    ("lower_center","brace",15,False,"ground","brace"),
    ("support_crouch","brace",18,False,"ground","brace"),
    ("support_load","load",18,False,"brace","support"),
    ("support_hold","hold",24,True,"support","support"),
    ("support_shift","shift",22,True,"support","support"),
    ("support_balance","balance",28,True,"support","support"),
    ("support_overload","overload",22,False,"support","unstable"),
    ("support_impact","shock",15,False,"support","support"),
    ("support_stumble","stumble",16,False,"support","unstable"),
    ("support_collapse","collapse",17,False,"support","ragdoll"),
    ("stack_approach","approach",19,True,"ground","ground"),
    ("stack_grab","grab",14,False,"ground","hang"),
    ("stack_place_hands","grab",15,False,"reach","hang"),
    ("stack_step_on","step",17,False,"hang","climb"),
    ("stack_pull","pull",23,False,"hang","upper"),
    ("stack_over_shoulders","pull",25,False,"climb","upper"),
    ("stack_reposition_feet","step",16,False,"climb","climb"),
    ("stack_higher_reach","grab",16,False,"climb","hang"),
    ("stack_layer_transition","pull",23,False,"climb","upper"),
    ("stack_platform_exit","pull",24,False,"climb","ground"),
    ("stack_launch","launch",14,False,"upper","air"),
    ("stack_lost_support","fall_off",16,False,"climb","air"),
    ("upper_balance","balance",25,True,"upper","upper"),
    ("upper_reach","reach",15,False,"upper","reach"),
    ("upper_ledge_grab","grab",13,False,"upper","hang"),
    ("upper_lunge","attack",15,False,"upper","air"),
    ("upper_jump","launch",16,False,"upper","air"),
    ("upper_attack","attack",18,False,"upper","combat"),
    ("upper_fall","fall_off",16,False,"upper","air"),
    ("collapse_support_removed","collapse",16,False,"support","ragdoll"),
    ("collapse_knockaway","collapse",15,False,"support","ragdoll"),
    ("collapse_partial","stumble",17,False,"climb","unstable"),
    ("collapse_full","collapse",19,False,"climb","ragdoll"),
    ("collapse_fall_low","fall_off",14,False,"climb","air"),
    ("collapse_fall_high","fall_off",19,False,"upper","air"),
    ("collapse_collision","hit",15,False,"air","air"),
    ("collapse_ragdoll","collapse",12,False,"air","ragdoll"),
    ("collapse_recover","land",22,False,"air","ground"),
    ("collapse_to_combat","recover",17,False,"ground","combat"),
)


def arm_chains(rig,key):
    pattern=ARMS.get(key)
    if not pattern:
        return ()
    names=[tuple(f"{p}_{side}" if p else None for p in pattern) for side in ("L","R")]
    return tuple(c for c in names if all(x is None or x in rig.data.bones for x in c))


def sample(rig,key,mode,t,variant):
    role=ROLES[key]
    mass=role.mass
    hover=key in HOVERS
    size=rig.data.bones["root"].head_local.z
    osc=sin(t*2*pi)
    lag=envelope(t,.35,.09)
    pulse=envelope(t,.24,.04)
    if mode=="approach":
        pose=walk(rig,role,t,.87 if mass>.62 else 1.09)
        pose.pose(role.head,(-13-10*mass,0,3*osc))
        return pose
    if mode in ("attack","recover","hit") and key not in SUPPORTS:
        return reaction(rig,role,t,{"attack":"strike","recover":"recover","hit":"knockback"}[mode],variant)
    pose=Frame(rig)
    load = 0.
    twist=0.
    pitch=-8.
    gaze=-22.
    reach=0.
    drift=0.
    vertical=0.
    grounded=mode not in ("fall","fall_off","hit","launch","grab","pull")
    if mode=="look":
        gaze=-12-24*lag
    if mode in ("reach","grab","pull","step"):
        reach=phase(t,.04,.46) if mode in ("reach","grab") else 1
        load=(.08+.12*mass)*phase(t,.10,.32)
        pitch=16*lag
        gaze=-26*(1-phase(t,.51,1))
        if mode in ("pull","step"):
            load*=1-phase(t,.43,.96)
            pitch=19+15*lag
            vertical=(.13 if mode=="step" else .20)*phase(t,.41,.87)
            drift=-.12*phase(t,.43,1)
            reach*=1-phase(t,.76,.99) if mode=="pull" else 1
    elif mode in ("brace","load","hold","shift","balance","overload","shock","stumble","collapse"):
        load=(.18+.17*mass)
        if mode=="brace":
            load*=phase(t,0,.70)
        elif mode=="load":
            load*=.63+.37*phase(t,.18,.76)
        elif mode in ("hold","balance","shift"):
            load*=1+.07*cos(2*pi*t)
        elif mode in ("overload","shock"):
            load*=1+lag*(.55 if mode=="overload" else .29)
        elif mode=="stumble":
            load*=1-.68*phase(t,.45,.93)
        elif mode=="collapse":
            load*=(.54+.89*phase(t,.29,.85))
        pitch=13+32*load
        twist = variant*(osc*(7 if mode in ("shift","balance") else 1.7) +
                         (39*phase(t,.32,.98) if mode in ("collapse","stumble") else 0))
        reach=.65+.25*lag
        drift=-.075*phase(t,0,.62) if mode=="brace" else .018*osc
        gaze=-6+9*lag
    elif mode=="launch":
        load=.23*pulse
        reach=.6*lag
        pitch=27*pulse-28*phase(t,.36,.80)
        vertical=.15*phase(t,.35,1)
    elif mode=="land":
        load=(.29+.14*mass)*envelope(t,.24,.08)
        pitch=32*pulse
        gaze=8*lag
    elif mode in ("fall","fall_off","fail","hit"):
        fly=phase(t,.10,.78) if mode!="fall" else 1.
        pitch=14*osc-23*fly
        twist=variant*(7*osc+17*fly)
        gaze=14*lag
        reach=.58*fly
    elif mode=="attack":
        pitch=-15*pulse+42*phase(t,.27,.59)*(1-phase(t,.65,1))
        twist=variant*29*envelope(t,.55,.06,.95)
        reach=envelope(t,.53,.06,.98)
    elif mode=="recover":
        load=.16*(1-phase(t,.14,.86))
        pitch=24*load
    if hover:
        grounded=False
        vertical+=.05*cos(2*pi*t) if mode=="fall" else .13*lag
        load*=.42
    pose.pose("root",(0,twist*.36,0),(size*twist*.001,drift*size,(vertical-load)*size))
    pose.pose(role.body,(pitch,twist*.76,twist*.32))
    pose.pose(role.head,(gaze,0,twist*-.22))
    for i,(a,b,c) in enumerate(role.legs):
        tip=c if c and c in pose.bones else None
        end=pose.bones[tip].head_local if tip else pose.bones[b].tail_local
        bias = 1 if i%2==0 else -1
        plant=grounded or mode=="step"
        if plant:
            target=end.copy()
            if mode=="step":
                u=phase(t,.27 if bias==variant else .55,.72 if bias==variant else .96)
                target+=Vector((0,-size*.20*u,size*(.24*u+.11*sin(pi*u))))
            forward=pose.bones[b].head_local-pose.bones[a].head_local+Vector((0,-.27,.01))
            pose.solve(a,b,tip,target,forward,orient=pose.bones[tip].matrix_local.to_quaternion() if tip else None)
        else:
            pose.pose(a,((25+10*bias)*lag+11,8*bias,2*bias))
            pose.pose(b,(-32*lag-12-9*bias*osc,0,0))
    chains=arm_chains(rig,key)
    for i,(a,b,c) in enumerate(chains):
        s=1 if i==0 else -1
        tip=pose.bones[c].head_local if c else pose.bones[b].tail_local
        shoulder=pose.bones[a].head_local
        length=(pose.bones[b].head_local-shoulder).length+(tip-pose.bones[b].head_local).length
        passive=pose.matrix(b)@(pose.bones[b].matrix_local.inverted()@tip)
        prep=phase(t,.05 if s==variant else .19,.45 if s==variant else .58)
        strength=reach*prep if mode in ("reach","grab") else reach
        z=shoulder.z+length*(.44 if mode in ("reach","grab","pull") else -.08)
        support=Vector((shoulder.x+s*length*.18,shoulder.y-length*.67,z))
        if mode=="attack" and s!=variant:
            strength*=.30
        pose.solve(a,b,c,passive.lerp(support,strength),Vector((s*.53,.21,-.82)),
                   orient=Quaternion((1,0,0),-.44*strength)@pose.bones[c].matrix_local.to_quaternion() if c else None)
    if not chains:
        for i,joint in enumerate(pose.bones.keys()):
            if joint.startswith(("gyro","fin_","lance_","emitter_","wing_","shell_",
                                 "arm_","piston_","shoulder_","barrel")):
                pose.pose(joint,(-22*lag-12*reach,8*sin(i)*lag,twist*.45*cos(i)))
    return pose


def sockets(rig,key):
    geometry=local_geometry(rig)
    role=ROLES[key]
    size=rig.data.bones["root"].head_local.z
    rows=[]
    specs=[]
    if key in SUPPORTS:
        specs += [("UpperBack",role.body,(0,1,.67),"support",.22),
                  ("LowerBack","root",(0,1,.23),"support",.19),
                  ("Torso",role.body,(0,-1,.26),"brace",.17)]
        for side in ("L","R"):
            specs.extend(((f"Shoulder_{side}",f"shoulder_{side}",(0,.23,1),"support",.17),
                          (f"Forearm_{side}",f"elbow_{side}",(0,1,.26),"brace",.115)))
    for a,b,c in arm_chains(rig,key):
        side=a[-1]
        specs.append((f"Hand_{side}",c or b,(0,-1,-.13),"grip",.09))
    for i,(a,b,c) in enumerate(role.legs):
        specs.append((f"Foot_{a.split('_',1)[-1]}",c or b,(0,0,-1),"foot",.115))
    for name,bone,direction,kind,radius in specs:
        if bone not in geometry:
            continue
        points,faces=geometry[bone]
        ref=rig.data.bones[bone].matrix_local.to_quaternion()
        normal=ref.inverted()@Vector(direction).normalized()
        center=sum(points,Vector())/len(points)
        tree=BVHTree.FromPolygons(points,faces)
        p,n,_,_=tree.ray_cast(center+normal*size*3,-normal,size*4)
        if p is None:
            p=max(points,key=lambda v: v.dot(normal))
        else:
            normal=n if n.dot(normal)>.45 else normal
        # Blender exports these rigid nodes with the same local axes as their edit bones.
        rot=Vector((0,0,1)).rotation_difference(normal)
        rows.append(dict(id=f"PK_Support_{name}",bone=bone,translation=list(p),
                         rotation=[rot.x,rot.y,rot.z,rot.w],normal=list(normal),kind=kind,
                         usable_dimensions_m=[round(radius*(1+size),3),round(radius*(.8+size),3)],
                         compatible_states=["brace","support","upper"] if kind in ("support","brace")
                                           else (["hang","brace","climb"] if kind=="grip" else ["ground","climb","upper"]),
                         radius_m=radius))
    return rows


def clips(rig,key,pilot):
    role=ROLES[key]
    if pilot:
        records=[r for r in FORMATION if r[0] in (
            ("support_hold","collapse_support_removed") if key=="brute" else ("stack_pull","stack_step_on"))]
    else:
        records=list(VERTICAL)
        if key in SUPPORTS:
            records+=list(FORMATION if key in CLIMBERS else FORMATION[:11]+FORMATION[30:])
    for i,(name,mode,frames,loop,entry,exit) in enumerate(records):
        if key in HOVERS and mode in ("grab","pull","step"):
            mode,entry,exit="launch","air","air"
        elif key not in ARMS and mode in ("grab","pull"):
            mode,entry,exit="launch","ready","air"
        count=round(frames*(.83+role.mass*.31))
        hand = key in ARMS and mode in ("grab","pull","step","brace","load","hold")
        foot = bool(role.legs) and mode in ("approach","land","step","brace","load","hold")
        events={}
        if hand:
            events["grip_L"]=round(count*(.32 if mode=="grab" else 0))
            events["grip_R"]=round(count*(.45 if mode=="grab" else 0))
            if mode=="pull":
                events["release_L"]=round(count*.76)
                events["release_R"]=round(count*.81)
        if foot:
            events["foot_plant"]=round(count*(.73 if mode=="step" else .23 if mode=="land" else 0))
        if mode in ("attack","hit","land"):
            events["impact"]=round(count*(.53 if mode=="attack" else .23))
        if exit=="ragdoll":
            events["ragdoll_handoff"]=round(count*.71)
        yield name,count,partial(sample,rig,key,mode,variant=1 if i%2==0 else -1),events,loop,dict(
            entry_pose=entry,exit_pose=exit,requires_runtime_ik=hand or foot,
            hand_phases_frames={side:[dict(phase="grip_support",
                                           start=events[f"grip_{side}"],
                                           end=events.get(f"release_{side}",count))]
                                for side in ("L","R") if hand},
            foot_placement_frames=[events["foot_plant"]] if foot else [],
            interruptible_frames=[0,count] if not hand else [count],
            runtime_mode=mode,
            contact_chains={"arms":arm_chains(rig,key),"legs":role.legs},
            clearance=dict(radius_m=round(rig.data.bones["root"].head_local.z*.51,3)))
