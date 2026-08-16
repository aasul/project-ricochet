"""An articulated mining Leviathan with body-relative traversal geometry."""

from functools import partial
from math import cos, pi, sin, tau

from mathutils import Matrix, Vector

from animation import Frame, bake, envelope, smooth
from arenas import reset
from enemy_assets import sampled_clip
from environment_review import pedestal
from kit import Form
from production import Asset, select_take, xyz
from review import append_visual, save_review, studio
from utils.rigging import Pose, armature


BOSS = "boss_leviathan"
RAILS = ((1.98,-1.08,1.62),(2.32,-.89,2.04),(2.53,-.72,2.54),(2.53,-.66,3.03),
         (2.39,-.61,3.45),(2.23,-.60,3.87))


def skeleton():
    joints = {
        "root": ((0,0,0),(0,0,.49),None),
        "keel": ((0,0,2.53),(0,-1.22,2.62),"root"),
        "neck": ((0,-2.10,2.85),(0,-3.30,2.67),"keel"),
        "head": ((0,-3.30,2.67),(0,-4.43,2.75),"neck"),
        "jaw": ((0,-3.78,2.35),(0,-4.63,2.17),"head"),
        "tail": ((0,2.39,2.48),(0,4.14,2.21),"keel"),
        "tail_tip": ((0,4.14,2.21),(0,5.46,1.53),"tail"),
        "carapace_L": ((1.33,-.60,3.06),(2.28,-.60,3.88),"keel"),
        "carapace_R": ((-1.33,-.60,3.06),(-2.28,-.60,3.88),"keel"),
        "heart": ((0,-.56,3.72),(0,-.56,4.42),"keel"),
    }
    for side,s in (("L",1),("R",-1)):
        for row,y in enumerate((-1.84,.22,2.01)):
            prefix = f"{side}{row}"
            hip = (1.46*s,y,2.18)
            knee = (3.36*s,y+(-.42 if row==0 else .26),1.89)
            pad = (4.28*s,y+(-.09 if row==0 else .46),.39)
            joints[f"hip_{prefix}"] = (hip,knee,"keel")
            joints[f"shin_{prefix}"] = (knee,pad,f"hip_{prefix}")
            joints[f"foot_{prefix}"] = (pad,(pad[0],pad[1]-.49,.18),f"shin_{prefix}")
    return joints


def armor(asset,rig,joints,breached):
    keel = Form()
    keel.box((0,0,2.48),(3.70,5.32,1.78),"iron",chamfer=.56)
    keel.box((0,0,3.07),(4.14,4.65,1.16),"tread",chamfer=.53)
    keel.box((0,.15,2.02),(3.28,4.30,.47),"steel",chamfer=.50)
    for s in (-1,1):
        for y in (-1.85,.25,2.05):
            keel.beam((1.73*s,y,2.54),(2.03*s,y,2.54),.47,"oxide",sides=10)
            keel.beam((1.94*s,y,2.54),(2.09*s,y,2.54),.33,"steel",sides=10)
        for y in (-1.94,1.42):
            keel.box((s*1.57,y,3.48),(.51,.93,.35),"oxide",chamfer=.139)
            for i in range(3):
                keel.box((s*1.57,y+(i-1)*.21,3.676),(.32,.113,.084),"hot",chamfer=.034)
    asset.piece("excavation_chassis",keel,bone=(rig,"keel"))
    for side,s in (("L",1),("R",-1)):
        plate = Form()
        if side == breached:
            for y in (-1.87, .70, 1.93):
                plate.box((s*1.66,y,3.17),(.48,1.08,.83),"steel",
                          chamfer=.139,rotation=(.22,-s*.43,.12*s))
            for y in (-1.27,-.88,-.49,-.10):
                plate.pipe([(s*1.50,y,3.66),(s*1.94,y,3.51),(s*2.11,y-.15,3.21)],
                           .084,"oxide",False)
                plate.beam((s*2.10,y-.15,3.22),(s*2.16,y-.17,3.17),.078,"hot",sides=7)
            asset.piece(f"breached_armor_{side}",plate,bone=(rig,f"carapace_{side}"))
            asset.socket(f"shell_release_{side}",(s*2.02,-.60,3.35),"debris_source",
                         bone=(rig,f"carapace_{side}"))
            continue
        for i,y in enumerate((-1.87,-.62,.70,1.93)):
            plate.box((s*(1.80+.13*(i%2)),y,3.33),(.81,1.22,1.43),"oxide" if i%2 else "tread",
                      chamfer=.174,rotation=(0,-s*.32,0))
            plate.box((s*1.97,y,3.93),(.42,1.02,.22),"steel",chamfer=.07,rotation=(0,-s*.18,0))
        plate.box((s*1.86,-.59,1.62),(.70,1.87,.21),"steel",chamfer=.13)
        for n,(x,y,z) in enumerate(RAILS):
            plate.beam((s*x,y-.42,z),(s*x,y+.42,z),.066,"steel",sides=9)
            for off in (-.37,.37):
                plate.beam((s*(x-.31),y+off,z-.065),(s*x,y+off,z),.065,"iron",sides=8)
            asset.socket(f"flank_{side}_rung_{n}",(s*x,y,z),"climb_contact",normal=(s,0,0),
                         bone=(rig,f"carapace_{side}"))
        plate.box((s*2.09,-.56,4.015),(.74,1.53,.145),"tread",chamfer=.084)
        for y in (-1.13,-.91,-.69,-.47,-.25,-.03):
            plate.box((s*2.32,y,4.102),(.186,.135,.031),"yellow",chamfer=.021)
        asset.piece(f"climbable_armor_{side}",plate,bone=(rig,f"carapace_{side}"))
        asset.socket(f"mantle_deck_{side}",(s*2.12,-.53,4.102),"mantle",normal=(0,0,1),bone=(rig,f"carapace_{side}"))
        for n,(x,y,z) in enumerate(RAILS):
            asset.box(f"rung_{side}_{n}",(s*x,y,z),(.136,.84,.136),role="climb",follows=f"carapace_{side}")
        asset.box(f"mantle_{side}",(s*2.09,-.56,4.015),(.74,1.53,.145),follows=f"carapace_{side}")
    neck = Form()
    neck.beam((0,-1.98,2.87),(0,-3.51,2.66),.80,"rubber",tip=.65,sides=10)
    for y in (-2.27,-2.57,-2.86,-3.09):
        neck.beam((0,y+.075,2.74),(0,y-.078,2.74),.84,"iron",tip=.76,sides=10)
    asset.piece("leviathan_flex_neck",neck,bone=(rig,"neck"))
    head = Form()
    head.box((0,-3.82,2.87),(1.72,1.56,1.06),"tread",chamfer=.35)
    head.panel(0,-4.57,2.78,1.53,.71,.29,"oxide",.235)
    for s in (-1,1):
        head.panel(s*.49,-4.76,2.825,.31,.179,.113,"hot",.052)
        head.box((s*.73,-4.04,3.27),(.33,.79,.32),"steel",chamfer=.117,rotation=(.17,0,s*.15))
    head.beam((0,-4.61,3.03),(0,-4.88,3.16),.178,"iron",tip=.093,sides=8)
    asset.piece("leviathan_sensor_head",head,bone=(rig,"head"))
    jaw = Form()
    jaw.box((0,-4.23,2.28),(1.41,1.19,.39),"iron",chamfer=.23)
    for i in range(5):
        x = (i-2)*.225
        jaw.beam((x,-4.75,2.29),(x,-4.87,2.61),.082,"steel",tip=.022,sides=5)
    asset.piece("excavation_jaw",jaw,bone=(rig,"jaw"))
    for joint,a,b,r in (("tail",(0,2.20,2.52),(0,4.23,2.21),.67),
                        ("tail_tip",(0,4.04,2.22),(0,5.39,1.56),.39)):
        tail = Form()
        tail.beam(a,b,r,"oxide",tip=r*.65,sides=8)
        av,bv = Vector(a),Vector(b)
        for t in (.26,.55,.82):
            tail.beam(av.lerp(bv,t),av.lerp(bv,t+.061),r*(1.09-t*.40),"steel",sides=8)
        asset.piece(joint+"_segments",tail,bone=(rig,joint))
    heart = Form()
    heart.shell((0,-.56,3.53),((0,.37),(.18,.54),(.58,.51),(.73,.32)),"hot",sides=10)
    for y in (-.79,-.34):
        heart.beam((-.54,y,3.87),(.54,y,3.87),.076,"iron",sides=8)
    asset.piece("reactor_heart_exposure",heart,bone=(rig,"heart"))
    for joint,(a,b,_) in joints.items():
        if not joint.startswith(("hip_","shin_","foot_")):
            continue
        form = Form()
        a,b = Vector(a),Vector(b)
        if joint.startswith("foot_"):
            form.box((a.x,a.y-.16,.23),(.80,1.18,.46),"iron",chamfer=.166)
            for off in (-.251,0,.251):
                form.beam((a.x+off,a.y-.46,.18),(a.x+off,a.y-.74,.12),.101,"steel",tip=.059,sides=7)
        else:
            radius = .36 if joint.startswith("hip_") else .27
            form.beam(a,b,radius,"steel",tip=radius*.74,sides=8)
            form.beam(a.lerp(b,.15),a.lerp(b,.79),radius*1.22,"tread",tip=radius*1.04,sides=8)
            form.beam(a.lerp(b,.21)+Vector((0,0,radius*.84)),b.lerp(a,.21)+Vector((0,0,radius*.43)),
                      .098,"oxide",sides=7)
        asset.piece(joint+"_shell",form,bone=(rig,joint))
        asset.box(joint,tuple((a+b)/2),tuple(max(.54,abs(a[i]-b[i])+.32) for i in range(3)),follows=joint)


def motion(rig, mode, t):
    f = Frame(rig)
    q = t*tau
    k = envelope(t,.36,.09,.91)
    j = envelope(t,.58,.035,.95)
    if mode in ("walk","turn"):
        f.pose("keel",(3*sin(q),2.8*cos(q),9*sin(q) if mode=="turn" else 2*sin(q)),
               (0,0,-.074+.082*cos(2*q)))
    elif mode == "shake":
        f.pose("keel",(6*k*sin(q*1.5),17*k*cos(q*1.5),4*k*sin(q*2)),(0,0,-.26*k))
    elif mode == "collapse":
        end = smooth(t)
        f.pose("keel",(12*end,-13*end,7*end),(0,0,-1.55*end))
    elif mode == "stomp":
        f.pose("keel",(-7*k+12*j,6*k-3*j,0),(0,0,.16*k-.35*j))
    elif mode == "sweep":
        f.pose("keel",(-6*k,4*j,15*k-17*j))
    else:
        f.pose("keel",(1.5*sin(q),2*cos(q),0),(0,0,.045*sin(q)))
    f.pose("head",(13*k-31*j,8*cos(q)*k,34*k-71*j if mode=="sweep" else 10*k))
    f.pose("jaw",(-31*j if mode in ("sweep","stomp") else -5*k,0,0))
    f.pose("tail",(4*sin(q),7*cos(q),11*cos(q)))
    f.pose("tail_tip",(-5*sin(q-.65),0,14*cos(q-.65)))
    for side,s in (("L",1),("R",-1)):
        if mode in ("expose","phase"):
            extent = smooth(t) if mode=="expose" else k
            f.pose(f"carapace_{side}",(0,-39*s*extent,8*s*extent))
        for row in range(3):
            suffix = f"{side}{row}"
            a,b,c = (f"{piece}_{suffix}" for piece in ("hip","shin","foot"))
            foot = f.bones[c].head_local.copy()
            if mode in ("walk","turn"):
                p = (t+((row+(s>0))%2)*.5)%1
                if p < .67:
                    foot.y += (p/.67-.5)*.89
                else:
                    u = (p-.67)/.33
                    foot.y += (.5-smooth(u))*.89
                    foot.z += .53*sin(pi*u)**2
                if mode=="turn":
                    foot.x += .15*s*sin(q)
            if mode=="stomp" and row==0 and s>0:
                foot.y -= .25*k
                foot.z += .80*envelope(t,.38,.06,.59)
            if mode=="collapse":
                foot.x += s*.56*smooth(t)
                foot.y += .27*smooth(t)
            f.solve(a,b,c,foot,Vector((s*.26,-.56,1)),orient=f.bones[c].matrix_local.to_quaternion())
    return f


def actor(out, breached=None):
    asset = Asset(out,BOSS if breached is None else f"{BOSS}_breached_{breached.lower()}",
                  BOSS,"operational" if breached is None else f"breached_{breached.lower()}")
    joints = skeleton()
    rig = armature("leviathan_rig",joints)
    armor(asset,rig,joints,breached)
    asset.box("keel",(0,0,2.57),(3.67,5.3,1.49),follows="keel")
    asset.box("head",(0,-3.84,2.77),(1.75,1.61,1.17),follows="head")
    asset.socket("heart_weak_point",(0,-.58,4.21),"damage_region",bone=(rig,"heart"))
    asset.socket("jaw_impact",(0,-4.75,2.36),"impact",bone=(rig,"jaw"))
    asset.socket("dust_origin",(0,-1.55,.10),"effect",bone=(rig,"root"))
    asset.record["moving_surfaces"] = [
        dict(id=f"leviathan_{side}_access",bone=f"carapace_{side}",
             route=[f"flank_{side}_rung_{n}" for n in range(len(RAILS))]+[f"mantle_deck_{side}"],
             modes=["climb","mantle"],sample_space="socket_node_world",clearance_m=.56,
             invalidate_on=["carapace_lost","hard_shake","defeat"])
        for side in ("L","R") if side != breached]
    asset.record.update(wreck_asset=f"{BOSS}_wreck",
                        damage_variants={side: f"{BOSS}_breached_{side.lower()}" for side in ("L","R")},
                        detached=[f"{BOSS}_shell_fragment"],
                        invalidated_surfaces=[f"leviathan_{breached}_access"] if breached else [])
    for name,mode,length,entry,exit,loop,events in (
        ("leviathan_idle","idle",64,"stable","stable",True,{}),
        ("leviathan_heavy_walk","walk",50,"stable","stable",True,{"foot_group_A":0,"foot_group_B":25}),
        ("leviathan_turn","turn",52,"stable","stable",True,{"foot_group_A":0,"foot_group_B":26}),
        ("leviathan_stomp","stomp",42,"stable","stable",False,{"telegraph":6,"impact":25}),
        ("leviathan_sweep","sweep",40,"stable","stable",False,{"telegraph":10,"impact":23}),
        ("leviathan_shake","shake",37,"stable","stable",False,{"warning":8,"hard_shake":16,"regrip_allowed":33}),
        ("leviathan_expose","expose",32,"stable","exposed",False,{"vulnerability_open":23}),
        ("leviathan_phase","phase",38,"stable","stable",False,{"telegraph":4,"phase":23}),
        ("leviathan_stagger","shake",24,"stable","stable",False,{"stagger":8}),
        ("leviathan_collapse","collapse",54,"stable","fallen",False,{"traversal_off":9,"impact":44,"ragdoll":54}),
    ):
        sampled_clip(asset,rig,name,length,entry,exit,partial(motion,rig,mode),events=events,loop=loop,
                     runtime_ik=("bone_relative_climb_contact","foot_sweeps"))
    return asset.finish(rig)


def shell_fragment(out):
    asset = Asset(out,f"{BOSS}_shell_fragment",BOSS,"detached")
    form = Form()
    form.blade([(-.59,-.17),(-.30,-.58),(.26,-.51),(.59,-.08),(.45,.42),(-.36,.57)],
               .15,-.19,"oxide")
    form.pipe([(-.43,-.22,.40),(-.06,-.29,.02),(.43,-.21,-.26)],.063,"steel",False)
    asset.piece("sheared_crawler_shell",form)
    asset.box("shell", (0,0,0), (1.18,.48,1.15))
    asset.record.update(mass_kg=165,center_of_mass=[0,0,0])
    return asset.finish()


def wreck(out):
    asset = Asset(out,f"{BOSS}_wreck",BOSS,"wreck")
    rig = armature("leviathan_wreck_rig",{
        "base": ((0,0,0),(0,0,.4),None),
        "ruptured_heart": ((0,-.45,1.17),(0,-.45,1.52),"base"),
        "loose_shell": ((1.55,.64,.46),(1.55,1.12,.46),"base"),
    })
    chassis = Form()
    chassis.box((0,.30,.58),(3.62,4.94,1.16),"tread",chamfer=.48)
    chassis.box((-.28,-.99,1.05),(2.43,1.64,.66),"oxide",chamfer=.32,rotation=(.19,0,-.12))
    chassis.box((.33,-2.89,.57),(1.64,1.51,.99),"iron",chamfer=.28,rotation=(0,.12,-.25))
    chassis.pipe([(-.16,-.57,1.61),(-1.37,-.81,1.44),(-2.01,-1.61,.78),
                  (-2.21,-1.92,.22)],.168,"steel",False)
    for sign in (-1,1):
        for index,y in enumerate((-1.61,.24,1.95)):
            chassis.pipe([(sign*1.40,y,.81),(sign*(2.25+index*.11),y+.42,.38),
                          (sign*(2.43+index*.11),y+.72,.14)],.21,"oxide",False)
    chassis.pipe([(0,2.28,.77),(-.63,3.8,.51),(-1.29,4.81,.25)],.39,"iron",False)
    asset.piece("grounded_crawler_remains",chassis,bone=(rig,"base"))
    heart = Form()
    heart.shell((0,-.45,1.13),((0,.47),(.20,.49),(.39,.38),(.43,.24)),"rubber",sides=9)
    heart.beam((0,-.45,1.43),(0,-.45,1.60),.25,"hot",tip=.17,sides=9)
    asset.piece("exposed_ruptured_heart",heart,bone=(rig,"ruptured_heart"))
    shell = Form()
    shell.box((1.81,.64,.45),(1.31,1.72,.23),"oxide",chamfer=.115,rotation=(0,.24,-.22))
    shell.beam((1.38,.29,.57),(2.18,.80,.51),.072,"steel",sides=6)
    asset.piece("resting_shell_plate",shell,bone=(rig,"loose_shell"))
    asset.box("hull",(0,.30,.58),(3.62,4.94,1.16))
    asset.box("wreck_head",(.33,-2.89,.53),(1.64,1.51,1.05))
    asset.socket("wreck_heat",(0,-.45,1.61),"effect",bone=(rig,"ruptured_heart"))
    asset.animate(rig,"leviathan_wreck_settle",34,{
        "ruptured_heart":{0:Pose(),7:Pose((0,0,.05),(10,0,0)),17:Pose((0,0,-.12),(-7,0,0)),
                          34:Pose((0,0,-.16),(-3,0,0))},
        "loose_shell":{0:Pose(angles=(0,8,-22)),8:Pose(angles=(2,-6,9)),
                       18:Pose(angles=(0,2,-4)),34:Pose()},
    },"fallen","settled",events={"heat_vent":7,"rubble_contact":18,"settled":34},
                  root_motion="local_aftermath_runtime_owns_debris")
    asset.record.update(detached=[f"{BOSS}_shell_fragment"],traversal_disabled=True)
    return asset.finish(rig)


def review(out):
    scene = reset()
    stage = pedestal(out,scene,27,20)
    studio(scene,(14.6,-16,8.8),(0,-.20,2.26),45,1110,658)
    parent = append_visual(out,BOSS,take="leviathan_heavy_walk")
    rig = next(o for o in parent.users_collection[0].objects if o.type=="ARMATURE")
    target = next(o for o in parent.users_collection[0].objects if o.name=="flank_L_rung_3")
    player = append_visual(out,"replay_player_body")
    player.parent = target
    player_origin = Vector((2.83,-.68,1.77))
    player_basis = Matrix.Translation(player_origin) @ Matrix.Rotation(-pi/2,4,"Z")
    player.matrix_basis = Matrix.Translation(-Vector(RAILS[3])) @ player_basis
    player_rig=next(o for o in player.users_collection[0].objects if o.type=="ARMATURE")
    target_transform=player_basis.inverted()
    contacts=[]
    reserves = {}

    def climbing(t):
        f=Frame(player_rig)
        lift=.094*smooth((t-.22)/.76)
        f.pose("root",(4,0,0),(0,0,lift))
        f.pose("torso",(-9,0,4*sin(t*pi)))
        f.pose("head",(-15,0,0))
        for side,s in (("L",1),("R",-1)):
            start=3 if s>0 else 4
            step=smooth((t-.18)/.42) if s>0 else 0
            hand=Vector(RAILS[start]).lerp(Vector(RAILS[start+1]),step)
            hand+=Vector((.088+.08*sin(step*pi),-.19*s,0))
            feet=Vector(RAILS[1]).lerp(Vector(RAILS[2]),smooth((t-.60)/.40) if s>0 else 0)
            feet+=Vector((.10,-.154*s,.055))
            for chain,reference,point,pole in (
                (("shoulder","elbow","wrist"),Vector((.392*s,-.232,.894)),hand,Vector((s*.56,.33,-.5))),
                (("hip","knee","ankle"),Vector((.162*s,-.096,.006)),feet,Vector((s*.12,-1,.14))),
            ):
                a,b,c=(f"{joint}_{side}" for joint in chain)
                joint=player_rig.data.bones[c]
                orient=joint.matrix_local.to_quaternion()
                rest_offset=reference-joint.head_local
                intended=target_transform@point
                reach=f.solve(a,b,c,intended-rest_offset,pole,orient=orient)
                contacts.append(dict(limb=c,time=round(t,5),error_m=round((intended-reach-rest_offset).length,6)))
                socket_name=f"player_{'palm' if c.startswith('wrist') else 'foot'}_{side}"
                reserves.setdefault(round(t*48),{})[socket_name]=point-Vector(RAILS[3])
        return f

    bake(player_rig,"leviathan_review_mounted_step",48,climbing,{"grip_left":29,"foot_left":48})
    select_take(player_rig,"leviathan_review_mounted_step")
    markers = Form()
    markers.beam((3.1,-2.1,0),(3.1,-2.1,.94),.06,"yellow",sides=8)
    stage.piece("scale_reference",markers)
    checks = []
    initial = None
    marker_nodes = {o.name.split(".")[0]:o for o in player.users_collection[0].objects}
    for frame in (0,8,14,20,28,36,48):
        scene.frame_set(frame)
        point = target.matrix_world.translation.copy()
        local = rig.pose.bones["carapace_L"].matrix.inverted() @ rig.matrix_world.inverted() @ point
        if initial is None:
            initial = local.copy()
        errors = {}
        for socket,expected in reserves[frame].items():
            world=target.matrix_world@expected
            errors[socket]=round((marker_nodes[socket].matrix_world.translation-world).length,7)
        checks.append(dict(frame=frame,local_drift_m=round((local-initial).length,7),target=xyz(point),
                           measured_contact_error_m=errors))
    if max(row["local_drift_m"] for row in checks) > .00001:
        raise ValueError("Leviathan contact socket drifts relative to carapace")
    max_contact=max(error for sample in checks for error in sample["measured_contact_error_m"].values())
    if max_contact > .002:
        raise ValueError(f"Leviathan climbing reference contact error is {max_contact:.4f} m")
    result = save_review(out,scene,"leviathan_moving_surface",[0,14,28,48])
    result["socket_checks"] = checks
    result["review_contact_samples"] = contacts
    result["review_max_contact_error_m"] = max_contact
    result["verification_scope"] = "Mechanical mount drift and four evaluated body contact nodes in the editable reference."
    return result


def build(out):
    return [actor(out),actor(out,"L"),actor(out,"R"),shell_fragment(out),wreck(out)]
