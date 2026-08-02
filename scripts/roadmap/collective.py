"""The Collective's command unit and independently animated formation reference."""

from math import cos, sin, sqrt, tau

import bpy
from mathutils import Matrix, Vector

from animation import Frame, bake
from arenas import reset
from environment_review import pedestal
from kit import Form
from machinery import annulus, linear_keys, spin_keys
from production import Asset, select_take, xyz
from review import append_visual, save_review, studio
from utils.rigging import Pose, armature


CORE = "boss_collective_command"
MEMBER = "evolution_colossus_support"


def command_unit(out):
    asset = Asset(out,CORE,"boss_collective","free")
    rig = armature("collective_command_rig",{
        "root": ((0,0,0),(0,0,.4),None),
        "gimbal": ((0,0,.95),(0,-.32,.95),"root"),
        "claw_L": ((.51,0,.95),(.75,0,.73),"root"),
        "claw_R": ((-.51,0,.95),(-.75,0,.73),"root"),
        "crown": ((0,.19,1.49),(0,.19,1.92),"root"),
    })
    chassis = Form()
    chassis.shell((0,0,.88),((-.47,.21),(-.33,.47),(.14,.66),(.44,.46),(.56,.25)),"tread",sides=8)
    chassis.beam((0,-.495,.96),(0,-.652,.96),.40,"iron",tip=.37,sides=10)
    annulus(chassis,(0,-.69,.96),.307,.389,.095,"oxide",sides=10)
    for i in range(10):
        a = tau*i/10
        p = (.359*cos(a),-.747,.96+.359*sin(a))
        chassis.beam(p,(p[0],-.797,p[2]),.029,"steel",sides=6)
    for s in (-1,1):
        chassis.pipe([(s*.43,.14,1.20),(s*.55,.31,1.06),(s*.38,.38,.63)],.065,"oxide",False)
        chassis.beam((s*.38,.38,.63),(s*.39,.45,.57),.103,"green",sides=8)
    asset.piece("command_hull",chassis,bone=(rig,"root"))
    iris = Form()
    annulus(iris,(0,-.756,.96),.208,.285,.066,"green",sides=9)
    iris.beam((0,-.612,.96),(0,-.797,.96),.244,"glass",tip=.171,sides=9)
    iris.beam((0,-.798,.96),(0,-.86,.96),.109,"white",tip=.057,sides=8)
    asset.piece("formation_iris",iris,bone=(rig,"gimbal"))
    for side,s in (("L",1),("R",-1)):
        claw = Form()
        claw.pipe([(s*.50,.02,.94),(s*.80,.018,.73),(s*.93,-.08,.47),
                   (s*.79,-.21,.17),(s*.57,-.18,.07)],.079,"steel",False)
        claw.box((s*.79,-.04,.74),(.27,.34,.278),"oxide",chamfer=.079)
        claw.beam((s*.81,-.248,.19),(s*.60,-.222,.071),.050,"green",sides=6)
        asset.piece(f"locking_jaw_{side}",claw,bone=(rig,f"claw_{side}"))
        asset.socket(f"jaw_grip_{side}",(s*.60,-.222,.071),"formation_lock",bone=(rig,f"claw_{side}"))
    crown = Form()
    crown.beam((0,.21,1.31),(0,.21,1.53),.177,"steel",sides=8)
    for s in (-1,1):
        crown.pipe([(s*.078,.21,1.47),(s*.23,.27,1.72),(s*.17,.27,1.96)],.047,"iron",False)
        crown.beam((s*.17,.27,1.95),(s*.14,.27,2.04),.052,"green",sides=6)
    asset.piece("formation_signal_array",crown,bone=(rig,"crown"))
    asset.socket("member_saddle_contact",(0,0,.416),"support_bearing",normal=(0,0,-1),bone=(rig,"root"))
    asset.socket("vulnerable_iris",(0,-.869,.96),"damage_region",normal=(0,-1,0),bone=(rig,"gimbal"))
    asset.socket("formation_pulse_origin",(0,.24,1.97),"effect",bone=(rig,"crown"))
    asset.box("core",(0,0,.91),(1.19,1.36,1.15),follows="root")
    asset.box("crown",(0,.21,1.65),(.42,.21,.68),follows="crown")
    asset.record.update(core_only=True,member_archetype=MEMBER,
                        vulnerability_node="formation_iris",rigid_members=True)
    for name,length,start,stop,jaw,events in (
        ("assemble",38,"free","assembled",(41,-31,-3),{"telegraph":7,"members_lock":24}),
        ("formation_scan",48,"assembled","assembled",(-3,-8,-3),{}),
        ("formation_attack",42,"assembled","assembled",(-3,34,-3),{"attack_warning":9,"impact":23}),
        ("support_disrupted",22,"assembled","unbalanced",(-3,46,31),{"unlatched":8,"vulnerable":11}),
        ("partial_collapse",31,"unbalanced","free",(31,57,41),{"support_loss":6,"formation_separated":19}),
        ("rebuild",42,"free","assembled",(41,57,-3),{"rebuild_cue":10,"members_lock":34}),
        ("final_defeat",50,"unbalanced","ragdoll",(31,58,63),{"core_cut":18,"ragdoll":35}),
    ):
        middle = round(length*.55)
        motion = {f"claw_{side}":{0:Pose(angles=(0,sign*jaw[0],0)),middle:Pose(angles=(0,sign*jaw[1],0)),
                                  length:Pose(angles=(0,sign*jaw[2],0))}
                  for side,sign in (("L",1),("R",-1))}
        motion["gimbal"] = spin_keys(length,1 if name in ("formation_scan","rebuild") else .5,
                                     lambda t:t)
        motion["crown"] = {0:Pose(),middle:Pose(angles=(11,0,0)),length:Pose()}
        if name in ("support_disrupted","partial_collapse","final_defeat"):
            motion["root"] = {0:Pose(),6:Pose(angles=(-6,0,9)),middle:Pose(angles=(22,-7,-14)),
                              length:Pose(angles=(39,11,12)) if name=="final_defeat" else Pose()}
        linear_keys(asset.animate(rig,name,length,motion,start,stop,events=events,loop=name=="formation_scan",
                                  root_motion="fixed_asset_origin_runtime_formation"))
    return asset.finish(rig)


def formation_reference(out):
    scene = reset()
    pedestal(out,scene,13,10)
    studio(scene,(4.3,-10.8,5.2),(0,0,1.67),42,1050,630)
    core = append_visual(out,CORE,take="formation_attack")
    slots = {
        "left_anchor": (-.95,-.30,0), "center_anchor": (0,.2,0), "right_anchor": (.95,-.30,0),
        "upper_left": (-.46,.38,1.05), "upper_right": (.52,.32,1.05),
    }
    members = {key:append_visual(out,MEMBER,take="saddle_lock") for key in slots}
    for key,entity in members.items():
        entity.name = key
        entity["member_asset"] = MEMBER
        x,y,z = slots[key]
        for frame,loc in ((0,(x*2.2,y+1.0,0)),(23,(x,y,z)),(44,(x,y,z)),
                          (58,(x+(.94 if x>0 else -.76),y+.70,.02 if z>0 else 0)),
                          (84,(x,y,z)),(107,(x*2.2,y-.60,0))):
            entity.location = loc
            entity.keyframe_insert(data_path="location",frame=frame)
    core.name = "command_core"
    for frame,z,angle in ((0,2.21,.17),(23,2.19,0),(44,2.19,0),(58,1.92,.21),
                          (84,2.19,0),(107,.38,1.1)):
        core.location = (0,.41,z)
        core.rotation_euler.y = angle
        core.keyframe_insert(data_path="location",frame=frame)
        core.keyframe_insert(data_path="rotation_euler",frame=frame)
    review = save_review(out,scene,"collective_formation",[0,23,40,58,84,107])
    review["formation"] = dict(
        slots=[dict(id=key,asset=MEMBER,origin=xyz(p),independent=True) for key,p in slots.items()]
              +[dict(id="command_core",asset=CORE,origin=xyz((0,.41,2.19)),independent=True)],
        support_edges=[dict(supporter="left_anchor",supported="upper_left",socket="formation_saddle"),
                       dict(supporter="right_anchor",supported="upper_right",socket="formation_saddle"),
                       dict(supporter="upper_left",supported="command_core",socket="formation_saddle"),
                       dict(supporter="upper_right",supported="command_core",socket="formation_saddle")],
        reference_frames=dict(assembly=0,assembled=23,attack=40,partial_collapse=58,rebuild=84,defeat=107),
        socket_solver_required=True)
    return review


def contact_reference(out):
    scene = reset()
    pedestal(out,scene,11,8)
    base = [append_visual(out,MEMBER,(s*.58,.32,0),take="saddle_lock") for s in (-1,1)]
    top = [append_visual(out,MEMBER,(s*.58,.55,1.1),take="colossus_formation_hammer") for s in (-1,1)]
    core = append_visual(out,CORE,(0,.69,2.0),take="formation_attack")

    def socket(anchor,name):
        return next(obj for obj in anchor.users_collection[0].objects if obj.name.split(".")[0]==name)

    def fit(anchor,moving,targets,frame):
        moving = [node.matrix_world.translation.copy() for node in moving]
        targets = [node.matrix_world.translation.copy() for node in targets]
        rotation = (moving[1]-moving[0]).rotation_difference(targets[1]-targets[0]).to_matrix().to_4x4()
        point = (targets[0]+targets[1])*.5
        pivot = (moving[0]+moving[1])*.5
        anchor.matrix_world = Matrix.Translation(point) @ rotation @ Matrix.Translation(-pivot) @ anchor.matrix_world
        anchor.keyframe_insert(data_path="location",frame=frame)
        anchor.keyframe_insert(data_path="rotation_euler",frame=frame)
        bpy.context.view_layer.update()

    def fit_feet(feet, seats):
        rig = feet[0].parent
        pose = Frame(rig)
        pose.local = {bone.name: bone.matrix_basis.copy() for bone in rig.pose.bones}
        inverse = rig.matrix_world.inverted()
        for foot, seat in zip(feet, seats):
            side = foot.name.split(".")[0][-1]
            hip, knee = (rig.pose.bones[f"{joint}_{side}"] for joint in ("hip", "knee"))
            local_pad = inverse @ foot.matrix_world.translation
            end_rest = knee.bone.matrix_local @ knee.matrix.inverted() @ local_pad
            pose.solve(hip.name, knee.name, None, inverse @ seat.matrix_world.translation,
                       knee.head - hip.head, end_rest=end_rest)
        return rig, pose

    def fit_jaws(jaws, saddles, frame):
        rig = jaws[0].parent
        bones = [rig.pose.bones[jaw.parent_bone] for jaw in jaws]
        pivots = [rig.matrix_world @ bone.head for bone in bones]
        pads = [jaw.matrix_world.translation for jaw in jaws]
        targets = [saddle.matrix_world.translation for saddle in saddles]
        lengths = [(pad - pivot).length for pad, pivot in zip(pads, pivots)]
        centers = [target - pivot for target, pivot in zip(targets, pivots)]
        delta = centers[1] - centers[0]
        d = delta.length
        a, b = lengths
        if abs(a - b) < d < a + b:
            # Both jaw lengths are preserved on the intersection of the two reach spheres.
            axis = delta / d
            h = (a*a - b*b + d*d) / (2*d)
            circle = centers[0] + axis*h
            tangent = axis*circle.dot(axis) - circle
            if tangent.length < 1e-5:
                tangent = axis.cross(Vector((0, 0, 1)))
            shift = circle + tangent.normalized() * sqrt(max(0, a*a - h*h))
            core.location += shift
            core.keyframe_insert(data_path="location", frame=frame)
            bpy.context.view_layer.update()
        pose = Frame(rig)
        pose.local = {bone.name: bone.matrix_basis.copy() for bone in rig.pose.bones}
        inverse = rig.matrix_world.inverted()
        for bone, jaw, target in zip(bones, jaws, targets):
            pivot = bone.head
            current = inverse @ jaw.matrix_world.translation - pivot
            aimed = inverse @ target - pivot
            rotation = current.rotation_difference(aimed) @ bone.matrix.to_quaternion()
            pose.set_matrix(bone.name, Matrix.LocRotScale(pivot, rotation, None))
        return rig, pose

    def measurements():
        result = []
        for frame in (0,6,12,17,24,31,38):
            scene.frame_set(frame)
            foot_error,jaw_error = [],[]
            for (sources,targets),values in [*((link,foot_error) for link in foot_links),(jaw_links,jaw_error)]:
                values.extend(round((a.matrix_world.translation-b.matrix_world.translation).length,6)
                              for a,b in zip(sources,targets))
            result.append(dict(frame=frame,foot_socket_gaps_m=foot_error,jaw_socket_gaps_m=jaw_error))
        return result

    foot_links = [
        ([socket(upper,f"PK_Support_Foot_{s}") for s in ("R","L")],
         [socket(lower,f"saddle_foot_{s}") for s in ("R","L")])
        for upper,lower in zip(top,base)
    ]
    jaw_links = ([socket(core,f"jaw_grip_{s}") for s in ("R","L")],
                 [socket(upper,"formation_saddle") for upper in top])
    for frame in range(39):
        scene.frame_set(frame)
        for upper,(feet,seats) in zip(top,foot_links):
            fit(upper,feet,seats,frame)
        fit(core,*jaw_links,frame)
    baseline = measurements()
    takes = {}
    for frame in range(39):
        scene.frame_set(frame)
        for feet, seats in foot_links:
            rig, pose = fit_feet(feet, seats)
            takes.setdefault(rig, []).append(pose)
        rig, pose = fit_jaws(*jaw_links, frame)
        takes.setdefault(rig, []).append(pose)
    for rig, samples in takes.items():
        name = "locked_contact_fit"
        events = ({"attack_warning": 9, "impact": 23} if rig == jaw_links[0][0].parent
                  else {"telegraph": 6, "strike_commit": 17, "impact": 24, "reset": 34})
        bake(rig, name, 38, lambda t: samples[round(t * 38)], events=events)
        select_take(rig, name)
    fitted = measurements()
    studio(scene,(3.9,-8.4,4.85),(0,.40,1.88),43,990,585)
    review = save_review(out,scene,"collective_locked_contacts",[6,17,24,38])
    review.update(contact_measurements=fitted, before_fit=baseline,
                  independent_cast=True,root_track_reference_only=True)
    return review


def build(out):
    core = command_unit(out)
    return {"assets":[core],"reviews":[formation_reference(out),contact_reference(out)]}
