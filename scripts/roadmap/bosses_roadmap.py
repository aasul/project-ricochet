"""The Hunter, Reactor, Reflection and Architect, with separate arena machines."""

from functools import partial
from math import cos, sin, tau

from animation import Frame, ROLES, envelope, reaction, walk
from arenas import reset
from combinations import sequence
from enemy_assets import finish_actor, load_actor, sampled_clip
from environment_review import pedestal
from evolutions import add_wall_runs, mimic_pose, wall_run_pose
from kit import Form
from machinery import annulus, linear_keys, spin_keys
from production import Asset, xyz
from review import append_visual, save_review, studio
from utils.rigging import Pose, armature


def hunter_motion(rig, mode, side, t):
    role = ROLES["boss_warden"]
    if mode == "run":
        return walk(rig,role,t,1.19)
    if mode in ("strike","recover","hit","death"):
        return reaction(rig,role,t,mode,side)
    pose = Frame(rig)
    prepare = envelope(t,.27,.15,.60)
    drive = envelope(t,.57,.07,.96)
    arm = 1 if mode in ("grapple","mantle") else .70
    pose.pose("root",(11*prepare-18*drive,16*side*drive,11*side*drive),
              (.028*side*prepare,0,-.16*prepare+.09*drive))
    pose.pose("torso",(23*prepare-17*drive,7*side*drive,19*side*drive))
    pose.pose("helm",(-15*prepare+5*drive,0,-10*side*drive))
    pose.pose("shoulder_L",(-arm*101*drive-29*prepare,9*drive,-11*prepare))
    pose.pose("shoulder_R",(-62*drive if mode=="mantle" else 37*drive,0,-14*drive))
    pose.pose("elbow_L",(-42*prepare+28*drive,0,14*prepare))
    pose.pose("claw_L",(22*prepare-19*drive,0,-14*drive))
    for s,sign in (("L",1),("R",-1)):
        pose.pose(f"hip_{s}",(33*prepare-38*drive*sign*side,7*sign*prepare,0))
        pose.pose(f"knee_{s}",(-19*prepare-34*drive,0,0))
        pose.pose(f"foot_{s}",(9*prepare+16*drive,0,0))
    return pose


def hunter(out):
    asset,rig = load_actor(out,"boss_hunter","boss_warden",family="boss_hunter")
    mask = Form()
    mask.panel(0,-.398,2.865,.83,.465,.193,"oxide",.149)
    for x in (-.25,0,.25):
        mask.box((x,-.529,2.89),(.066,.081,.273),"hot",chamfer=.025)
    mask.beam((0,-.38,3.10),(0,.09,3.39),.136,"steel",tip=.060,sides=6)
    asset.piece("hunter_scanning_helm",mask,bone=(rig,"helm"))
    launcher = Form()
    launcher.box((1.18,-.32,1.48),(.51,.74,.47),"oxide",chamfer=.10)
    launcher.beam((1.19,-.34,1.54),(1.2,-.736,1.57),.165,"tread",sides=10)
    launcher.beam((1.2,-.749,1.57),(1.2,-.833,1.58),.102,"hot",sides=8)
    asset.piece("hunter_spool_thrower",launcher,bone=(rig,"claw_L"))
    backpack = Form()
    for x in (-.59,.59):
        backpack.box((x,.41,2.37),(.43,.73,.89),"tread",chamfer=.098)
        backpack.pipe([(x,.49,2.82),(x,.75,3.00),(x,.94,2.82),(x,.93,2.38)],.079,"oxide",False)
        backpack.beam((x,.91,2.28),(x,.95,2.10),.177,"hot",sides=10)
    asset.piece("hunter_traversal_turbines",backpack,bone=(rig,"torso"))
    asset.box("hunter",(0,0,1.54),(2.1,1.12,3.06),role="character_reference")
    asset.socket("hunter_grapple",(1.2,-.834,1.58),"grapple_emitter",bone=(rig,"claw_L"))
    asset.socket("hunter_thrust",(0,.93,2.10),"effect",bone=(rig,"torso"))
    asset.socket("hunter_vulnerability",(0,-.624,2.17),"damage_region",bone=(rig,"furnace"))
    asset.record.update(encounter="arena_hunter_vertical",weak_point="hunter_vulnerability",
                        damage_states=dict(functional=[],damaged=["hunter_traversal_turbines"]))
    for name,mode,frames,entry,exit,loop,events,ik in (
        ("hunter_pursuit","run",25,"ground","ground",True,{"foot_L":0,"foot_R":12},()),
        ("hunter_wall_left","climb",19,"wall_left","air",False,{"wall_contact":4,"release":13},("wall_foot",)),
        ("hunter_wall_right","climb",19,"wall_right","air",False,{"wall_contact":4,"release":13},("wall_foot",)),
        ("hunter_pillar_grip","climb",25,"air","climb",False,{"grip":10,"support":16},("palm","foot")),
        ("hunter_mantle","mantle",25,"climb","ground",False,{"ledge_grip":7,"mantle":15,"release":20},("ledge_hand","mantle_foot")),
        ("hunter_grapple","grapple",24,"air","grapple",False,{"telegraph":6,"grapple_launch":13},("grapple_target",)),
        ("hunter_lunge","strike",22,"air","ground",False,{"telegraph":4,"impact":8},()),
        ("hunter_counter","strike",19,"ground","ground",False,{"telegraph":3,"impact":7},()),
        ("hunter_evasion","recover",19,"ground","ground",False,{"evade":5},()),
        ("hunter_phase_upper","grapple",28,"ground","air",False,{"telegraph":3,"phase":18},("grapple_target",)),
        ("hunter_defeat","death",36,"ground","ragdoll",False,{"vulnerability":17,"ragdoll":31},()),
    ):
        sampled_clip(asset,rig,name,frames,entry,exit,partial(hunter_motion,rig,mode,-1 if name.endswith("right") else 1),
                     events=events,loop=loop,runtime_ik=ik)
    return finish_actor(asset,rig)


def reflection(out):
    asset,rig = load_actor(out,"boss_reflection","enemy_phaser",family="boss_reflection")
    mask = Form()
    mask.panel(0,-.227,1.663,.423,.243,.122,"rubber",.099)
    for s in (-1,1):
        outline = [(s*.02,1.76),(s*.201,1.748),(s*.267,1.63),(s*.19,1.59),(s*.02,1.64)]
        if s > 0:
            outline.reverse()
        mask.blade(outline,-.29,-.329,"ceramic")
        mask.beam((s*.054,-.348,1.681),(s*.172,-.348,1.635),.018,"violet",sides=7)
    asset.piece("reflection_split_face",mask,bone=(rig,"visor"))
    armor = Form()
    for s,side in ((-1,"R"),(1,"L")):
        blade = Form()
        blade.box((.42*s,-.20,1.028),(.288,.43,.24),"iron",chamfer=.095)
        blade.box((.44*s,-.404,1.034),(.273,.151,.233),"ceramic",chamfer=.075)
        for y in (-.46,-.388,-.31):
            blade.beam((.334*s,y,1.151),(.52*s,y,1.145),.023,"violet",sides=7)
        asset.piece(f"reflection_gauntlet_{side}",blade,bone=(rig,f"blade_{side}"))
        armor.box((.194*s,-.218,1.24),(.226,.167,.459),"ceramic",chamfer=.062,
                  rotation=(0,.39*s,0))
    armor.beam((0,-.323,1.065),(0,-.331,1.34),.038,"violet",sides=8)
    asset.piece("reflection_split_chassis",armor,bone=(rig,"torso"))
    asset.socket("reflection_grapple",(.44,-.488,1.034),"grapple_emitter",bone=(rig,"blade_L"))
    asset.socket("reflection_return",(0,-.337,1.18),"damage_region",bone=(rig,"torso"))
    asset.box("reflection",(0,0,.87),(.86,.57,1.75),role="character_reference")
    asset.record.update(weak_point="reflection_return",cue_material="roadmap_violet",
                        player_contact_timing_family="distinct_hostile_telegraph")
    for name,mode,frames,entry,exit,events in (
        ("loom_grapple","grapple",32,"air","grapple",{"telegraph":8,"grapple_launch":16}),
        ("loom_dash_left","dash_left",22,"ground","ground",{"telegraph":5,"dash":11}),
        ("loom_dash_right","dash_right",22,"ground","ground",{"telegraph":5,"dash":11}),
        ("loom_parry","parry",24,"ground","counter",{"telegraph":5,"parry_contact":12,"vulnerability_open":17}),
        ("loom_counter","dash_right",26,"counter","ground",{"telegraph":4,"impact":13}),
        ("loom_meteor","slam",34,"air","ground",{"telegraph":8,"impact":17}),
        ("loom_climb","climb",26,"air","climb",{"wall_grip":13}),
        ("loom_wall_jump","dash_left",24,"climb","air",{"wall_release":12}),
        ("loom_phase","slam",40,"ground","air",{"telegraph":8,"phase":19}),
    ):
        sampled_clip(asset,rig,f"reflection_{name}",frames,entry,exit,partial(mimic_pose,rig,mode),events=events)
    for name,length,mode,exit in (("stagger",21,"stagger","ground"),("defeat",37,"death","ragdoll")):
        sampled_clip(asset,rig,f"reflection_{name}",length,"ground",exit,
                     lambda t,m=mode:reaction(rig,ROLES["enemy_phaser"],t,m),events={"impact":5,exit:length})
    add_wall_runs(asset,rig,"reflection")
    for side,sign in (("left",1),("right",-1)):
        def pose(mode):
            return lambda rig,t:mimic_pose(rig,mode,t)

        for name,frames,entry,exit,segments,events,ik in (
            ("parry_dash",34,"counter","ground",
             [(0,12,pose("parry")),(8,23,pose(f"dash_{side}")),(19,34,pose("grapple"))],
             {"telegraph":5,"parry_contact":10,"dash":16,"counter_impact":26},()),
            ("wall_meteor",40,f"wall_{side}","ground",
             [(0,16,lambda rig,t:wall_run_pose(rig,sign,t)),(12,24,pose(f"dash_{side}")),
              (20,40,pose("slam"))],
             {"wall_foot_plant":0,"wall_release":16,"telegraph":20,"impact":29},
             ("wall_side_foot","moving_ground_foot")),
        ):
            sampled_clip(asset,rig,f"reflection_{name}_{side}",frames,entry,exit,
                         partial(sequence,rig,frames,segments),events=events,runtime_ik=ik)
    return finish_actor(asset,rig)


def reactor(out):
    asset = Asset(out,"boss_reactor","boss_reactor","stable")
    center=(0,0,3.21)
    rig=armature("boss_reactor_rig",{
        "base":((0,0,0),(0,0,.49),None),
        "core":(center,(0,0,3.77),"base"),
        "gimbal":(center,(0,-.49,3.21),"core"),
        "blade_L":((1.18,-.10,3.19),(1.18,-.15,3.73),"core"),
        "blade_R":((-1.18,-.10,3.19),(-1.18,-.15,3.73),"core"),
        "condenser":((0,0,2.14),(0,0,2.62),"base"),
    })
    foundation=Form()
    foundation.shell((0,0,0),((0,2.02),(.27,2.02),(.49,1.78),(.91,1.49),(1.31,.96)),"tread",sides=12)
    for i in range(6):
        a=i*tau/6
        ux,uy=cos(a),sin(a)
        foundation.pipe([(1.88*ux,1.88*uy,.41),(1.72*ux,1.72*uy,1.37),
                         (1.26*ux,1.26*uy,1.89),(.95*ux,.95*uy,2.45)],.12,"oxide",False)
        foundation.box((1.66*ux,1.66*uy,.53),(.38,.39,.78),"iron",chamfer=.098,rotation=(0,0,a))
        foundation.box((1.81*ux,1.81*uy,.74),(.20,.34,.115),"cyan",chamfer=.035,rotation=(0,0,a))
    asset.piece("reactor_anchor_works",foundation,bone=(rig,"base"))
    main=Form()
    main.shell(center,((-1.19,.46),(-.98,.86),(-.59,1.18),(.19,1.37),(.83,1.10),(1.17,.63)),"iron",sides=10)
    main.beam((0,-.44,3.21),(0,-1.42,3.21),1.12,"oxide",tip=.86,sides=12)
    annulus(main,(0,-1.43,3.21),.638,.851,.17,"steel",sides=12)
    main.box((0,-.11,4.44),(1.52,1.28,.38),"tread",chamfer=.22)
    for x in (-.61,-.31,0,.31,.61):
        main.beam((x,.15,4.60),(x,.15,4.88),.103,"iron",sides=8)
        main.beam((x,.15,4.89),(x,.15,5.0),.091,"cyan",sides=8)
    asset.piece("reactor_mass",main,bone=(rig,"core"))
    ring=Form()
    annulus(ring,(0,-1.548,3.21),.50,.76,.089,"tread",sides=12)
    for i in range(6):
        a=i*tau/6
        ring.box((.66*cos(a),-1.612,3.21+.66*sin(a)),(.249,.177,.13),"cyan",chamfer=.037,
                 rotation=(0,-a,0))
    ring.beam((0,-1.523,3.21),(0,-1.768,3.21),.32,"violet",tip=.14,sides=10)
    asset.piece("reactor_gravity_rotor",ring,bone=(rig,"gimbal"))
    for side,s in (("L",1),("R",-1)):
        guard=Form()
        poly=[(.42,2.59),(1.08,2.37),(1.82,2.83),(1.82,3.65),(1.07,4.01),(.42,3.66)]
        if s<0:
            poly=[(-x,z) for x,z in reversed(poly)]
        guard.blade(poly,-.61,-.865,"tread")
        guard.panel(s*1.19,-.93,3.24,.52,.79,.14,"oxide",.143)
        guard.panel(s*1.18,-1.016,3.24,.214,.38,.067,"light",.071)
        asset.piece(f"reactor_interlock_{side}",guard,bone=(rig,f"blade_{side}"))
        asset.box(f"interlock_{side}",(s*1.12,-.79,3.23),(1.38,.28,1.62),follows=f"blade_{side}")
    pump=Form()
    pump.beam((0,0,1.14),(0,0,2.20),.61,"steel",sides=12)
    pump.beam((0,0,2.05),(0,0,2.23),.72,"tread",sides=12)
    asset.piece("reactor_lift_piston",pump,bone=(rig,"condenser"))
    asset.socket("reactor_vulnerable_core",(0,-1.777,3.21),"damage_region",bone=(rig,"gimbal"))
    asset.socket("gravity_center",(0,0,3.21),"field_emitter",bone=(rig,"core"))
    asset.socket("reactor_bus_arc",(.78,-.52,4.36),"effect",bone=(rig,"core"))
    asset.box("reactor_base",(0,0,.54),(4.04,4.04,1.08))
    asset.box("reactor_core",(0,0,3.21),(2.67,2.67,2.37),follows="core")
    asset.record.update(encounter_dependencies=["gravity_inverter_operable","power_conduit_switchable","forge_press_operable"],
                        weak_point="reactor_vulnerable_core",detached=["reactor_interlock_fragment"],
                        wreck_asset="boss_reactor_wreck", wreck_swap_event="settle",
                        damage_states=dict(functional=[],overloaded=["reactor_interlock_L"],destroyed=["reactor_gravity_rotor"]))
    for name,frames,entry,exit,turns,open_degrees,lift,events in (
        ("startup",43,"offline","stable",2,16,.25,{"telegraph":5,"online":33}),
        ("gravity_charge",44,"stable","charged",3,28,.31,{"warning":7,"field_ready":38}),
        ("field_inversion",31,"charged","stable",4,52,.15,{"field_direction_change":16}),
        ("hazard_activate",26,"stable","stable",2,21,.02,{"hazard_warning":4,"hazard_active":16}),
        ("mechanical_pulse",34,"stable","stable",1,49,.29,{"telegraph":5,"impact":19}),
        ("overload_expose",39,"stable","vulnerable",4,95,.31,{"overload":12,"vulnerability_open":26}),
        ("reset_phase",37,"vulnerable","stable",2,95,.17,{"vulnerability_close":24,"phase":30}),
        ("mechanical_failure",36,"vulnerable","failing",1,86,-.32,{"reactor_arc":14,"machinery_stop":27}),
        ("final_destruction",50,"failing","destroyed",1,115,-.76,{"telegraph":8,"final_rupture":28,"settle":46}),
    ):
        mid=round(frames*.56)
        motion={"gimbal":spin_keys(frames,turns,lambda t:t),
                "core":{0:Pose(),mid:Pose((0,0,lift),(3,0,0)),
                        frames:Pose((0,0,lift)) if exit in ("destroyed","failing") else Pose()},
                "condenser":{0:Pose(),mid:Pose((0,0,.52*lift)),frames:Pose()}}
        for side,s in (("L",1),("R",-1)):
            spread=Pose(angles=(0,0,open_degrees*s))
            motion[f"blade_{side}"]={0:spread if entry in ("vulnerable","failing") else Pose(),
                                      mid:spread,frames:spread if exit in ("vulnerable","destroyed","failing") else Pose()}
        linear_keys(asset.animate(rig,f"reactor_{name}",frames,motion,entry,exit,events=events))
    return asset.finish(rig)


def reactor_wreck(out):
    asset = Asset(out,"boss_reactor_wreck","boss_reactor","destroyed")
    base = Form()
    base.shell((0,0,0),((0,2.02),(.27,2.02),(.49,1.78),(.91,1.49)),"tread",sides=12)
    for i in range(6):
        x,y = cos(i*tau/6),sin(i*tau/6)
        base.pipe([(1.88*x,1.88*y,.42),(1.73*x,1.73*y,1.27),
                   (1.28*x,1.44*y,1.15),(.95*x,1.39*y,.91)],.137,"oxide",False)
    asset.piece("buckled_foundation",base)
    casing = Form()
    casing.box((.89,-.59,1.21),(2.44,2.26,1.65),"oxide",chamfer=.40,rotation=(.36,-.32,-.25))
    annulus(casing,(.72,-1.57,1.33),.47,.855,.31,"steel",sides=10)
    for x,z in ((.18,1.35),(.52,.97),(.97,1.10),(1.13,1.65)):
        casing.pipe([(x,-1.51,z),(x+.10,-1.79,z+.13),(x+.21,-1.59,z+.31)],
                    .104,"iron",False)
    casing.beam((.68,-1.43,1.38),(.74,-1.61,1.39),.26,"rubber",sides=8)
    asset.piece("fallen_reactor_casing",casing)
    slag = Form()
    for x,y,z,a in ((-1.63,-1.31,.28,.34),(-.77,1.02,.51,-.62),(1.88,.90,.23,.93)):
        slag.box((x,y,z),(.82,.59,.23),"iron",chamfer=.089,rotation=(.13,-a,.6*a))
    asset.piece("torn_cooling_baffles",slag)
    asset.box("base",(0,0,.40),(3.66,3.66,.80))
    asset.box("fallen_casing",(.89,-.59,1.16),(2.28,2.11,1.51))
    asset.socket("residual_fume",(.74,-1.57,1.39),"effect")
    asset.record.update(hazards_disabled=True,detached=["reactor_interlock_fragment"])
    return asset.finish()


def reactor_arena_review(out):
    scene = reset()
    pedestal(out,scene,20,13)
    reactor = append_visual(out,"boss_reactor",(0,1,0),take="reactor_final_destruction")
    append_visual(out,"gravity_inverter_operable",(-4.5,.15,0),take="inverter_shutdown")
    append_visual(out,"power_conduit_switchable",(0,-2.10,0),take="discharge")
    press = append_visual(out,"forge_press_operable",(4.8,1.12,0),take="press_cycle")
    jammed = append_visual(out,"forge_press_failed",(4.8,1.12,0),take="press_jam")
    jam_rig = next(obj for obj in jammed.users_collection[0].objects if obj.type == "ARMATURE")
    track = next(track for track in jam_rig.animation_data.nla_tracks if not track.mute)
    track.strips[0].frame_start = 27
    wreck = append_visual(out,"boss_reactor_wreck",(0,1,0))
    for obj, start, end, swap in ((reactor,1,0,46),(wreck,0,1,46),
                                  (press,1,0,27),(jammed,0,1,27)):
        for frame,value in ((0,start),(swap-1,start),(swap,end)):
            obj.scale = (value,)*3
            obj.keyframe_insert(data_path="scale",frame=frame)
    studio(scene,(6.4,-14.0,8.65),(0,-.12,1.77),43,980,565)
    row = save_review(out,scene,"reactor_arena_shutdown",[8,28,46])
    row["sequence"] = dict(reactor="reactor_final_destruction", final_rupture=28,
                           wreck_swap=46, inverter="inverter_shutdown",
                           conduit="discharge", press_jam=27,
                           review_only=True)
    return row


def architect(out):
    asset,rig=load_actor(out,"boss_architect","boss_overlord",family="boss_architect")
    mask=Form()
    mask.panel(0,-.603,3.76,1.07,.45,.197,"tread",.152)
    for x,z in ((-.24,3.77),(0,3.83),(.24,3.77)):
        mask.panel(x,-.726,z,.15,.155,.108,"light",.056)
    mask.box((0,.21,4.18),(.30,.69,.35),"oxide",chamfer=.108)
    asset.piece("architect_survey_optics",mask,bone=(rig,"halo"))
    for side,s in (("L",1),("R",-1)):
        for tier,h,x in (("upper",2.77,1.74),("lower",1.67,1.01)):
            f=Form()
            f.box((x*s,-.61,h),(.53,.67,.42),"tread",chamfer=.114)
            for i in range(3):
                u=x*s+(i-1)*.15
                f.beam((u,-.78,h),(u,-1.05,h+(i-1)*.12),.054,"steel",sides=7)
                f.beam((u,-1.05,h+(i-1)*.12),(u,-1.09,h+(i-1)*.12),.051,"yellow",sides=7)
            part=f"piston_{tier}_{side}"
            asset.piece(f"architect_actuator_{tier}_{side}",f,bone=(rig,part))
            asset.socket(f"command_ray_{tier}_{side}",(x*s,-1.10,h),"geometry_effect",bone=(rig,part))
    asset.box("architect",(0,0,1.94),(2.18,1.33,3.88),role="character_reference")
    asset.socket("architect_vulnerable",(0,-.784,2.88),"damage_region",bone=(rig,"reactor"))
    asset.record.update(arena_device_ids=[f"architect_arena_{kind}" for kind in ("wall","platform","bridge","pillar","barrier")],
                        phase_device_cue="structure_activate")
    for name,length,exit,gain,events in (
        ("survey",43,"ready",.36,{}),
        ("raise_platform",34,"ready",.80,{"telegraph":8,"structure_activate":20}),
        ("rotate_wall",32,"ready",.73,{"telegraph":8,"structure_activate":18}),
        ("deploy_bridge",38,"ready",.91,{"telegraph":8,"structure_activate":22}),
        ("defensive_gate",26,"ready",.54,{"telegraph":5,"structure_activate":15}),
        ("transition",41,"ready",1.13,{"telegraph":10,"phase":25}),
        ("interrupted",24,"vulnerable",-.58,{"break_focus":5,"vulnerability_open":13}),
        ("vulnerability_hold",43,"vulnerable",-.43,{}),
        ("defeat",48,"ragdoll",-.92,{"commands_off":12,"ragdoll":36}),
    ):
        peak=round(length*.58)
        pose={"torso":{peak:Pose(angles=(12*gain,4*gain,-10*gain))},
              "halo":{peak:Pose(angles=(4*gain,0,29*gain))}}
        for side,s in (("L",1),("R",-1)):
            for tier,weight in (("upper",1),("lower",.62)):
                key=f"{tier}_{side}"
                pose[f"shoulder_{key}"]={round(length*.22):Pose(angles=(17*gain,6*s*gain,-19*s*gain)),
                                         peak:Pose(angles=(-54*gain*weight,24*s*gain,15*s*gain))}
                pose[f"elbow_{key}"]={peak:Pose(angles=(-37*gain*weight,13*s*gain,4*s*gain))}
                if exit in ("vulnerable","ragdoll"):
                    pose[f"shoulder_{key}"][length]=Pose(angles=(23,0,13*s))
        asset.animate(rig,f"architect_{name}",length,pose,
                      "vulnerable" if name in ("vulnerability_hold","defeat") else "ready",exit,
                      events=events,loop=name in ("survey","vulnerability_hold"))
    return finish_actor(asset,rig)


def device(out,kind,damaged=False):
    asset_id = f"architect_arena_{kind}"
    asset = Asset(out,f"{asset_id}_damaged" if damaged else asset_id,
                  "architect_arena_device","damaged" if damaged else "retracted")
    anchor=(0,0,0)
    form=Form()
    if kind=="wall":
        anchor=(0,0,1.56)
        form.panel(0,0,1.56,3.83,3.12,.45,"tread",.24)
        for x in (-1.68,0,1.68):
            form.panel(x,-.264,1.56,.26,2.81,.18,"oxide",.083)
            form.panel(x,-.371,1.61,.094,1.41,.076,"light",.036)
        size=(3.83,.54,3.12)
        moved=Pose((3.35,0,0),(0,0,30))
    elif kind=="platform":
        anchor=(0,0,.29)
        form.box((0,0,.29),(3.76,3.05,.58),"tread",chamfer=.20)
        for s in (-1,1):
            form.box((s*1.72,0,.24),(.233,2.82,.35),"oxide",chamfer=.068)
            for y in (-1.05,-.63,-.21,.21,.63,1.05):
                form.box((s*1.82,y,.593),(.12,.19,.036),"yellow",chamfer=.029)
        size=(3.76,3.05,.58)
        moved=Pose((0,0,2.5))
    elif kind=="bridge":
        anchor=(0,0,.27)
        form.box((2.01,0,.27),(4.02,2.44,.36),"tread",chamfer=.13)
        for y in (-1.1,1.1):
            form.box((2.0,y,.24),(4.0,.19,.25),"oxide",chamfer=.062)
            form.beam((.19,y,.39),(3.90,y,.39),.056,"steel",sides=8)
        for x in (.46,.92,1.38,1.84,2.30,2.76,3.22,3.68):
            form.box((x,0,.468),(.18,1.95,.05),"iron",chamfer=.034)
        size=(4.02,2.44,.36)
        moved=Pose(angles=(0,-74,0))
    elif kind=="pillar":
        anchor=(0,0,.10)
        form.shell(anchor,((0,.72),(.33,.71),(2.75,.55),(3.15,.69)),"basalt",sides=10)
        for z in (.45,1.25,2.05,2.85):
            form.beam((0,0,z),(0,0,z+.10),.70,"steel",sides=10)
        for x in (-.36,.36):
            form.panel(x,-.66,2.07,.157,1.45,.166,"oxide",.053)
        size=(1.45,1.45,3.25)
        moved=Pose((1.93,0,.75),(0,0,136))
    else:
        anchor=(0,0,.85)
        for x in (-1.51,1.51):
            form.box((x,0,1.10),(.26,.42,2.2),"iron",chamfer=.054)
            form.panel(x,-.236,1.35,.12,.71,.087,"hot",.041)
        for z in (.24,.67,1.10,1.53,1.99):
            form.beam((-1.51,0,z),(1.51,0,z),.047,"steel",sides=8)
        size=(3.27,.42,2.2)
        moved=Pose((0,0,2.04))
    if damaged:
        # Keep each actuator root at the state-swap origin. The broken part remains
        # within the original solid envelope so a failure cannot enlarge an obstacle.
        form = Form()
        if kind == "wall":
            form.panel(-.98,0,1.53,1.87,3.06,.42,"oxide",.22)
            form.blade([(-.04,0),(1.91,0),(1.81,1.07),(.96,1.41),(-.04,2.49)],
                       .18,-.23,"tread")
        elif kind == "platform":
            form.box((-.65,0,.21),(2.46,3.00,.42),"oxide",chamfer=.14)
            form.box((.83,-.32,.14),(1.15,2.18,.27),"tread",chamfer=.12)
        elif kind == "bridge":
            form.box((1.04,0,.23),(2.08,2.44,.36),"oxide",chamfer=.10)
            for y in (-.97,.97):
                form.beam((1.71,y,.25),(2.76,y,.16),.084,"steel",sides=7)
        elif kind == "pillar":
            form.shell(anchor,((0,.72),(.31,.68),(1.25,.49),(1.52,.37)),"basalt",sides=9)
            for x,y in ((-.19,.19),(.21,.13),(.14,-.26)):
                form.beam((x,y,1.04),(x+.11,y-.09,1.89),.068,"steel",sides=7)
        else:
            for s in (-1,1):
                form.box((s*1.51,0,.54),(.26,.42,1.08),"iron",chamfer=.051)
                for z in (.26,.57,.81):
                    form.beam((s*1.52,0,z),(s*.82,0,z-.13),.053,"steel",sides=7)
        for x in (-.22,.22):
            form.box((anchor[0]+x,-.18,anchor[2]+.06),(.13,.10,.09),"hot",chamfer=.024)
    direction = tuple(a+b for a,b in zip(anchor,(0,0,.38)))
    rig=armature(f"architect_{kind}_rig",{"mount":((0,0,0),(0,0,.21),None),"device":(anchor,direction,"mount")})
    asset.piece(kind,form,bone=(rig,"device"))
    center=(2.01,0,.27) if kind=="bridge" else (0,0,size[2]/2)
    if damaged:
        remnants = {
            "wall": (((-.98,0,1.53),(1.87,.43,3.06)),((.91,0,.53),(1.92,.42,1.06))),
            "platform": (((-.65,0,.21),(2.46,3.0,.42)),((.83,-.32,.14),(1.15,2.18,.28))),
            "bridge": (((1.04,0,.23),(2.08,2.44,.36)),),
            "pillar": (((0,0,.79),(1.44,1.44,1.58)),),
            "barrier": (((-1.51,0,.54),(.26,.42,1.08)),((1.51,0,.54),(.26,.42,1.08))),
        }
        for index,(position,dimensions) in enumerate(remnants[kind]):
            asset.box(f"remnant_{index}",position,dimensions,follows="device")
        asset.socket("failure_sparks",anchor,"effect",bone=(rig,"device"))
        asset.record.update(replaces=asset_id, traversal_disabled=True, actuator_disabled=True)
        return asset.finish(rig)
    asset.box(kind,center,size,follows="device")
    asset.box("movement_clearance",(0,0,1.86),
              (size[0]+abs(moved.offset[0])+1.0,size[1]+.4,size[2]+abs(moved.offset[2])+1.0),
              role="clearance",create_mesh=False)
    asset.socket("actuator_pivot",anchor,"pivot",bone=(rig,"device"))
    asset.socket("actuator_mount",(0,0,0),"structural_mount")
    if kind in ("bridge","platform"):
        asset.socket("walk_surface",(center[0],0,center[2]+size[2]/2),"traversal",normal=(0,0,1),bone=(rig,"device"))
    asset.record.update(config_id=f"architect_{kind}", movement=dict(blender_rotation_degrees=moved.angles,
                                                                       offset=xyz(moved.offset)),
                        clearance_id="COL_movement_clearance",navigation_event="anchor_settled",
                        motion_owned_by_runtime=True, damaged_asset=f"{asset_id}_damaged")
    asset.animate(rig,f"{kind}_deploy_reference",38,{"device":{0:Pose(),7:Pose(),32:moved,38:moved}},
                  "initial","deployed",events={"warning":3,"motion_start":8,"anchor_settled":32})
    asset.animate(rig,f"{kind}_retract_reference",34,{"device":{0:moved,5:moved,29:Pose(),34:Pose()}},
                  "deployed","initial",events={"warning":0,"motion_start":6,"anchor_settled":29})
    return asset.finish(rig)


def hunter_arena(out):
    asset=Asset(out,"arena_hunter_vertical","boss_encounter_environment")
    shell=Form()
    shell.box((0,0,-.28),(23,19,.56),"tread",chamfer=.30)
    asset.box("grade",(0,0,-.28),(23,19,.56))
    for s in (-1,1):
        shell.panel(0,s*9.1,3.76,22.87,7.76,.56,"basalt",.46)
        asset.box(f"outer_wall_{s}",(0,s*9.1,3.76),(22.87,.56,7.76))
        for x in (-9.75,-6.25,-2.75,.75,4.25,7.75,10.15):
            shell.box((x,s*8.80,3.76),(.24,.34,7.64),"oxide",chamfer=.073)
            shell.box((x,s*8.58,6.68),(.135,.094,.73),"light",chamfer=.042)
    asset.piece("arena_service_silo",shell)
    for x,y,h in ((-7.7,3.8,2.25),(0,5.58,4.55),(7.7,3.12,6.0)):
        platform=Form()
        platform.box((x,y,h-.18),(4.94,3.4,.36),"tread",chamfer=.126)
        for xx in (-1.94,1.94):
            platform.box((x+xx,y,h/2),(.50,.72,h),"oxide",chamfer=.094)
            platform.beam((x+xx,y,h-.34),(x+xx,y+1.41,.47),.14,"steel",sides=8)
            asset.box(f"platform_shoe_{x}_{xx}",(x+xx,y,h/2),(.50,.72,h))
        for n in range(1,round(h/.34)):
            z=.34*n
            platform.beam((x-.50,y-1.65,z),(x+.50,y-1.65,z),.058,"steel",sides=8)
        platform.box((x,y-1.56,h/2),(.97,.32,h-.32),"iron",chamfer=.073)
        asset.piece(f"silo_deck_{h:g}",platform)
        asset.box(f"deck_{h:g}",(x,y,h-.18),(4.94,3.4,.36))
        asset.box(f"ladder_backing_{h:g}",(x,y-1.56,h/2),(.97,.32,h-.32))
        for side in (-1,1):
            asset.socket(f"grapple_{h:g}_{side}",(x+side*1.40,y-1.66,h-.08),"grapple_anchor")
        asset.record.setdefault("traversal",[]).append(dict(id=f"ladder_{h:g}",modes=["climb","mantle"],
            normal=[0,0,1],boundary=[xyz(p) for p in ((x-.5,y-1.73,.32),(x+.5,y-1.73,.32),
                    (x+.5,y-1.73,h),(x-.5,y-1.73,h))]))
    asset.socket("hunter_spawn",(6.92,3.18,6.0),"boss_spawn")
    asset.socket("player_entry",(0,-7.82,0),"entry")
    asset.socket("arena_egress",(-9.8,-7.82,0),"egress")
    asset.record.update(routes=[dict(id="grade_egress",required=True,min_width_m=2.8,
                                    waypoints=[xyz(p) for p in ((0,-7.82,0),(-9.8,-7.82,0))])])
    return asset.finish()


def build(out):
    records=[hunter(out),reflection(out),reactor(out),architect(out),hunter_arena(out),reactor_wreck(out)]
    records.extend(device(out,kind,damaged) for kind in ("wall","platform","bridge","pillar","barrier")
                   for damaged in (False,True))
    return dict(assets=records,reviews=[reactor_arena_review(out)])
