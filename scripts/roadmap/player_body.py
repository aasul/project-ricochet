"""Third-person player body for replays. Contacts share the shipped action clock."""

from functools import partial
from math import cos, pi, sin, tau

from mathutils import Quaternion, Vector

from animation import Frame, Role, envelope, smooth, walk
from enemy_assets import sampled_clip
from kit import Form
from paired_actions import pairs, player_samples
from production import Asset
from utils.rigging import armature


ID = "replay_player_body"
EYE = Vector((0,-.194,1.77))
SIDES = (("L",1),("R",-1))
ROLE = Role("torso","head",.47,.43,"gauntlets",(("hip_L","knee_L","ankle_L"),("hip_R","knee_R","ankle_R")))


def skeleton():
    bones={"root":((0,0,.93),(0,0,1.14),None),
           "torso":((0,0,1.08),(0,.014,1.60),"root"),
           "head":((0,-.009,1.65),(0,-.009,1.91),"torso")}
    for side,s in (("L",1),("R",-1)):
        shoulder,elbow,wrist=(s*.29,0,1.49),(s*.359,-.001,1.168),(s*.39,-.11,.956)
        hip,knee,ankle=(s*.139,.025,.944),(s*.159,-.068,.507),(s*.161,.020,.114)
        bones.update({
            f"hip_{side}":(hip,knee,"root"),f"knee_{side}":(knee,ankle,f"hip_{side}"),
            f"ankle_{side}":(ankle,(s*.162,-.22,.083),f"knee_{side}"),
            f"shoulder_{side}":(shoulder,elbow,"torso"),f"elbow_{side}":(elbow,wrist,f"shoulder_{side}"),
            f"wrist_{side}":(wrist,(s*.393,-.171,.855),f"elbow_{side}"),
        })
    bones["grapple_hatch"]=((.39,-.161,.96),(.39,-.24,.94),"wrist_L")
    return bones


def model(asset,rig,bones):
    pelvis=Form()
    pelvis.box((0,.020,.947),(.42,.31,.29),"rubber",chamfer=.067)
    pelvis.box((0,-.137,.991),(.451,.107,.15),"iron",chamfer=.046)
    pelvis.box((0,-.199,1.011),(.13,.035,.075),"yellow",chamfer=.021)
    asset.piece("player_belt",pelvis,bone=(rig,"root"))
    vest=Form()
    vest.box((0,.01,1.329),(.54,.365,.537),"iron",chamfer=.117)
    for s in (-1,1):
        vest.panel(s*.138,-.198,1.44,.26,.29,.095,"ceramic",.072)
        vest.pipe([(s*.208,-.201,1.27),(s*.231,-.082,1.48),(s*.19,.086,1.59),
                   (s*.16,.245,1.43)],.030,"rubber",False)
    vest.panel(0,-.232,1.259,.31,.122,.077,"tread",.045)
    vest.box((0,.253,1.34),(.426,.22,.45),"oxide",chamfer=.073)
    vest.box((0,.388,1.355),(.291,.070,.335),"tread",chamfer=.062)
    for z in (1.26,1.33,1.4):
        vest.box((0,.437,z),(.166,.030,.032),"cyan",chamfer=.01)
    for side in (-1,1):
        vest.box((side*.12,-.217,1.421),(.031,.062,.177),"yellow",chamfer=.016)
    asset.piece("player_load_vest",vest,bone=(rig,"torso"))
    helmet=Form()
    helmet.shell((0,-.012,1.75),((-.167,.11),(-.124,.153),(.034,.172),(.124,.147),(.172,.091)),"ceramic",sides=10)
    helmet.panel(0,-.157,1.766,.282,.129,.129,"rubber",.047)
    helmet.panel(0,-.231,1.772,.234,.070,.031,"cyan",.028)
    for s in (-1,1):
        helmet.beam((s*.148,.006,1.716),(s*.185,.006,1.722),.069,"iron",sides=8)
        helmet.box((s*.151,.027,1.792),(.118,.137,.087),"yellow",chamfer=.037)
    helmet.panel(0,-.126,1.654,.183,.082,.164,"tread",.032)
    asset.piece("player_helmet",helmet,bone=(rig,"head"))
    for side,s in (("L",1),("R",-1)):
        for joint,radius in (("hip",.103),("knee",.082),("shoulder",.085),("elbow",.068)):
            name=f"{joint}_{side}"
            start,end,_=bones[name]
            a,b=Vector(start),Vector(end)
            limb=Form()
            limb.beam(a,b,radius,"rubber",tip=radius*.82,sides=8)
            limb.beam(a.lerp(b,.18),a.lerp(b,.79),radius*1.13,"tread",tip=radius,sides=8)
            if joint=="shoulder":
                limb.box((s*.303,-.008,1.460),(.212,.239,.205),"ceramic",chamfer=.069,
                         rotation=(0,s*.21,0))
            elif joint=="knee":
                limb.box((s*.159,-.106,.482),(.18,.134,.186),"ceramic",chamfer=.047)
                limb.box((s*.161,-.107,.304),(.159,.116,.235),"tread",chamfer=.039)
            elif joint=="elbow":
                limb.box((s*.384,-.074,1.061),(.195,.213,.239),"tread",chamfer=.049,
                         rotation=(-.32,0,0))
                limb.box((s*.386,-.188,1.048),(.170,.081,.184),"yellow",chamfer=.031,
                         rotation=(-.32,0,0))
            asset.piece(name+"_player_shell",limb,bone=(rig,name))
        glove=Form()
        glove.box((s*.391,-.129,.902),(.168,.168,.152),"rubber",chamfer=.039)
        glove.box((s*.393,-.201,.912),(.171,.093,.111),"steel",chamfer=.031)
        for i in range(4):
            glove.box((s*.393+(i-1.5)*.032,-.260,.918),(.025,.04,.071),"ceramic",chamfer=.009)
        asset.piece(f"player_gauntlet_{side}",glove,bone=(rig,f"wrist_{side}"))
        foot=Form()
        foot.box((s*.161,-.073,.066),(.198,.311,.132),"iron",chamfer=.053)
        foot.box((s*.161,-.179,.111),(.155,.141,.085),"yellow",chamfer=.029)
        asset.piece(f"player_boot_{side}",foot,bone=(rig,f"ankle_{side}"))
        asset.socket(f"player_palm_{side}",(s*.392,-.232,.894),"grip",normal=(0,-1,0),bone=(rig,f"wrist_{side}"))
        asset.socket(f"player_foot_{side}",(s*.162,-.096,.006),"foot",normal=(0,0,-1),bone=(rig,f"ankle_{side}"))
        asset.socket(f"elbow_pole_{side}",(s*.72,.044,1.20),"ik_pole")
        asset.socket(f"knee_pole_{side}",(s*.23,-.57,.49),"ik_pole")
        asset.socket(f"device_mount_{side}",(s*.39,-.09,1.02),"weapon",bone=(rig,f"elbow_{side}"))
        asset.socket(f"equipment_wrist_{side}",bones[f"wrist_{side}"][0],"equipment_mount",
                     bone=(rig,f"wrist_{side}"))
    hatch=Form()
    hatch.box((.39,-.204,.978),(.151,.076,.082),"iron",chamfer=.022)
    hatch.beam((.39,-.223,.973),(.39,-.251,.966),.039,"cyan",sides=8)
    asset.piece("player_grapple_hatch",hatch,bone=(rig,"grapple_hatch"))
    asset.socket("replay_camera_eye",EYE,"camera",normal=(0,-1,0),bone=(rig,"head"))
    asset.socket("player_grapple_muzzle",(.39,-.262,.968),"grapple_origin",normal=(0,-1,0),bone=(rig,"grapple_hatch"))


def body_pose(rig,mode,side,t):
    if mode in ("walk","sprint","wall_run"):
        pose=walk(rig,ROLE,t,1.23 if mode!="walk" else .71)
        if mode=="wall_run":
            pose.pose("torso",(13,27*side,-4*side+4*cos(t*tau)))
            pose.pose("head",(-8,-23*side,4*side))
        return pose
    pose=Frame(rig)
    if mode=="idle":
        pose.pose("torso",(1.8*sin(t*tau),1.0*cos(t*tau),.6*sin(t*tau)))
        pose.pose("head",(-1.2*sin(t*tau),0,2*sin(t*tau)))
        return pose
    prep=envelope(t,.23,.06,.49)
    drive=envelope(t,.55,.050,.89)
    if mode in ("jump","fall","land","dash","dash_forward","dash_back","slide","wall_jump"):
        pitch={"jump":-11,"fall":4,"land":24,"dash":19,"dash_forward":23,"dash_back":-19,
               "slide":21,"wall_jump":-16}[mode]
        lead=drive if mode!="fall" else .55+.09*sin(t*tau)
        pose.pose("root",(pitch*lead,13*side*lead if mode in ("dash","wall_jump") else 0,3*side*lead),
                  (.023*side*lead,0,-.36*lead if mode=="slide" else -.18*lead))
        pose.pose("torso",(pitch*.46*lead,4*side*lead,5*side*lead))
        pose.pose("head",(-pitch*.48*lead,-5*side*lead,0))
        for s,sign in (("L",1),("R",-1)):
            pose.pose(f"hip_{s}",(lead*(-62*sign*side if mode=="slide" else -28*sign*side-12),6*sign,0))
            pose.pose(f"knee_{s}",(lead*(35 if mode=="slide" else 30),0,0))
            pose.pose(f"shoulder_{s}",(-lead*42*side*sign,0,14*lead*sign))
            pose.pose(f"elbow_{s}",(-25*lead,0,0))
        return pose
    if mode in ("hurt","death"):
        impact=drive if mode=="hurt" else smooth(t)
        pose.pose("root",(impact*(70 if mode=="death" else -27),22*side*impact,12*side*impact),
                  (.12*side*impact,.02,-.57*impact if mode=="death" else -.20*impact))
        pose.pose("torso",(16*impact,0,9*side*impact))
        pose.pose("head",(-16*impact,9*impact,0))
        for s,sign in (("L",1),("R",-1)):
            pose.pose(f"shoulder_{s}",(-29*impact,18*sign*impact,18*sign*impact))
            pose.pose(f"hip_{s}",(-26*impact+7*sign*impact,0,0))
            pose.pose(f"knee_{s}",(35*impact,0,0))
        return pose

    if mode in ("climb","ledge","mantle"):
        raise_body=.16*drive if mode=="mantle" else 0
        pose.pose("root",(12*drive,0,0),(0,0,-.04+raise_body))
        pose.pose("torso",(-15*drive,1.3*side,8*side*prep))
    else:
        pose.pose("root",(11*drive-10*prep,3*side*drive,8*side*prep),(0,0,-.151*drive))
        pose.pose("torso",(26*drive-24*prep if mode=="slam" else 16*drive-8*prep,0,19*side*prep-27*side*drive))
    for s,sign in (("L",1),("R",-1)):
        upper,lower,tip=(f"{joint}_{s}" for joint in ("shoulder","elbow","wrist"))
        palm=pose.bones[tip].head_local.copy()
        if mode in ("climb","ledge","mantle"):
            k=1 if mode=="ledge" else .75+.25*sin(t*tau+sign*pi/2)
            palm+=Vector((-.083*sign,-.381*k*drive,.40*prep+.44*k*drive))
        elif mode=="slam":
            palm+=Vector((-.15*sign,-.38*drive,.51*prep-.10*drive))
        elif mode=="grapple":
            palm+=Vector((-.116*sign,-.51*drive if s=="L" else -.12*drive,.26*drive))
            if s=="L":
                pose.pose("grapple_hatch",(0,92*drive,0))
        else:
            k=1 if side==sign or mode=="execution" else .35
            palm+=Vector((-.142*sign*k*drive,.079*k*prep-.52*k*drive,.38*k*drive))
        pose.solve(upper,lower,tip,palm,Vector((sign*.45,.25,-.69)),
                   orient=Quaternion((1,0,0),-.58*drive)@pose.bones[tip].matrix_local.to_quaternion())
    for a,b,c in ROLE.legs:
        foot=pose.bones[c].head_local.copy()
        if mode in ("climb","ledge","mantle"):
            shift=.21*drive if a.endswith("L") else .08*prep
            foot+=Vector((0,-.27*drive,shift))
        pose.solve(a,b,c,foot,Vector((0,-1,.1)),orient=pose.bones[c].matrix_local.to_quaternion())
    return pose


def synchronized_pose(rig,mode,side,cue,t):
    if cue:
        if t <= cue:
            t = .55*t/cue
        else:
            t = .55+.45*(t-cue)/(1-cue)
    return body_pose(rig,mode,side,t)


def execution_clips(asset, rig):
    for row in pairs():
        frames = round(row["duration_s"]*24)
        events = {key:round(seconds*24) for key,seconds in row["events"].items()}
        samples, rests = player_samples(row, range(frames+1))
        errors = []

        def retarget(t):
            frame = round(t*frames)
            sample = samples[frame]
            pose = body_pose(rig,"execution",1,t)
            wrists = {s:EYE+sample[f"wrist_{s}"].translation for s,_ in SIDES}
            reach_radius = {}
            for s,_ in SIDES:
                a,b,w = (pose.bones[f"{part}_{s}"].head_local for part in ("shoulder","elbow","wrist"))
                reach_radius[s] = (a-b).length+(b-w).length-.015
            original = {s:pose.matrix(f"shoulder_{s}").translation for s,_ in SIDES}
            torso = pose.matrix("torso")
            shift = Vector((0,0,0))
            for _ in range(4):
                for s,_ in SIDES:
                    delta = wrists[s]-original[s]-shift
                    excess = max(0,delta.length-reach_radius[s])
                    shift += delta.normalized()*excess
            pelvis = pose.matrix("root")
            weight_shift = Vector((shift.x*.18,shift.y*.47,min(0,shift.z*.32)))
            if weight_shift.length > .19:
                weight_shift = weight_shift.normalized()*.19
            pelvis.translation += weight_shift
            pose.set_matrix("root",pelvis)
            for a,b,c in ROLE.legs:
                pose.solve(a,b,c,pose.bones[c].head_local.copy(),Vector((0,-1,.1)),
                           orient=pose.bones[c].matrix_local.to_quaternion())
            remaining = shift-weight_shift
            if remaining.length > .28:
                shift = weight_shift+remaining.normalized()*.28
            torso.translation += shift
            pose.set_matrix("torso",torso)
            error = {}
            for s, sign in SIDES:
                a,b,c = (f"{part}_{s}" for part in ("shoulder","elbow","wrist"))
                delta = sample[c].to_quaternion() @ rests[c].to_quaternion().inverted()
                orient = delta @ pose.bones[c].matrix_local.to_quaternion()
                actual = pose.solve(a,b,c,wrists[s],Vector((sign*.55,.15,-.70)),orient=orient)
                error[s] = round((actual-wrists[s]).length,6)
            errors.append(error)
            return pose

        name = "body_execution_jaw_rip" if row["variant"]=="FrontJawRip" else f"body_{row['id']}"
        sampled_clip(asset,rig,name,frames,"execution","ground",retarget,events=events,
                     runtime_ik=("live_paired_wrist_contact",))
        live = errors[events["contact"]:events["release"]+1]
        asset.record["clips"][-1].update(
            first_person_reference=row["clip"], replay_execution_variant=row["variant"],
            contact_frame_max_wrist_error_m={s:max(error[s] for error in live) for s,_ in SIDES},
            paired_victim=row["victim"], paired_eye=row["reference_eye"],
            paired_yaw_radians=row["yaw_radians"])


def build(out):
    asset=Asset(out,ID,"replay_player","full_body")
    bones=skeleton()
    rig=armature("replay_player_body_rig",bones)
    model(asset,rig,bones)
    asset.box("player_body",(0,0,.94),(.62,.45,1.88),role="character_reference")
    asset.record.update(first_person_base="vertical/actors/player_gauntlets.glb",asset_forward=[0,0,1],
                        dimensions_m=[.81,1.92,.67],eye_visibility="hide_head_for_live_first_person_camera",
                        replay_state_keys=["asset_id","skeleton","clip","clip_seconds","root_transform",
                                           "gear","bone_overrides","attachment","visibility","damage_state"])
    specs=(
        ("idle","idle",72,"ground","ground",True,"rc_breathe",{}),
        ("walk","walk",32,"ground","ground",True,"rc_walk",{}),
        ("sprint","sprint",20,"ground","ground",True,"rc_sprint",{"foot_L":0,"foot_R":10}),
        ("dash_forward","dash_forward",12,"ground","ground",False,"rc_dash_forward",{"dash":3}),
        ("dash_back","dash_back",14,"ground","ground",False,"rc_dash_back",{"dash":4}),
        ("dash_left","dash",13,"ground","ground",False,"rc_dash_l",{"dash":3}),
        ("dash_right","dash",13,"ground","ground",False,"rc_dash_r",{"dash":3}),
        ("jump","jump",16,"ground","air",False,"rc_jump",{"takeoff":4}),
        ("fall","fall",30,"air","air",True,"rc_fall",{}),
        ("land","land",19,"air","ground",False,"rc_land_heavy",{"ground_contact":4}),
        ("slide","slide",12,"ground","slide",False,"pk_slide_entry",{"slide_contact":3}),
        ("wall_run_left","wall_run",18,"wall_left","wall_left",True,"pk_wall_run_left",{"wall_foot_plant":6,"wall_foot_release":11}),
        ("wall_run_right","wall_run",18,"wall_right","wall_right",True,"pk_wall_run_right",{"wall_foot_plant":6,"wall_foot_release":11}),
        ("wall_jump","wall_jump",12,"wall","air",False,"pk_wall_jump_directional",{"wall_foot_push":4}),
        ("pillar_climb","climb",26,"climb","climb",True,"pk_pillar_front",{"hand_L":0,"hand_R":15}),
        ("ledge_grab","ledge",15,"air","ledge",False,"pk_airborne_ledge",{"grip":9}),
        ("mantle","mantle",18,"ledge","ground",False,"pk_hang_to_mantle",{"grip":4,"hand_release":13}),
        ("grapple","grapple",18,"air","grapple",False,"rc_grapple_deploy",{"launch":6}),
        ("punch_left","punch",11,"ground","ground",False,"rc_punch_l",{"impact":4}),
        ("punch_right","punch",11,"ground","ground",False,"rc_punch_r",{"impact":4}),
        ("parry_left","parry",11,"ground","ground",False,"rc_parry_l",{"parry":3}),
        ("parry_right","parry",11,"ground","ground",False,"rc_parry_r",{"parry":3}),
        ("meteor_slam","slam",22,"air","ground",False,"rc_meteor_slam",{"impact":12}),
        ("damage_left","hurt",17,"ground","ground",False,"rc_hurt_l",{"damage":5}),
        ("damage_right","hurt",17,"ground","ground",False,"rc_hurt_r",{"damage":5}),
        ("death","death",33,"ground","ragdoll",False,None,{"ragdoll":28}),
        ("ragdoll_entry","death",17,"air","ragdoll",False,None,{"ragdoll":13}),
    )
    for name,mode,frames,entry,exit,loop,first_person,events in specs:
        side=-1 if any(s in name for s in ("right","back")) else 1
        ik=("palm_and_foot_live_contact",) if mode in ("wall_run","wall_jump","climb","ledge","mantle","execution") else ()
        cue = next((events[key]/frames for key in ("impact","parry","launch","ground_contact","dash")
                    if key in events),None)
        sampled_clip(asset,rig,f"body_{name}",frames,entry,exit,partial(synchronized_pose,rig,mode,side,cue),
                     loop=loop,events=events,runtime_ik=ik)
        asset.record["clips"][-1]["first_person_reference"] = first_person
    execution_clips(asset,rig)
    return [asset.finish(rig)]
