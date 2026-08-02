"""Review six contract glyphs and independent, socket-mounted enemy evolutions."""

from math import pi

import bpy
from mathutils import Matrix
from mathutils.bvhtree import BVHTree

from animation import Frame, bake
from arenas import reset
from environment_review import pedestal
from machinery import CONTRACTS, TERMINAL
from production import select_take, xyz
from review import append_visual, save_review, studio


def mount(out, actor, host, take, *, creature_offset):
    target = next(obj for obj in host.users_collection[0].objects
                  if obj.name.split(".")[0] == "PK_Support_UpperBack")
    entity = append_visual(out,actor,take=take)
    entity.parent = target
    entity.matrix_parent_inverse = Matrix.Identity(4)
    entity.matrix_basis = Matrix.Translation((0,0,-creature_offset))
    return entity


def evaluated_surface(actor):
    vertices,faces = [],[]
    graph = bpy.context.evaluated_depsgraph_get()
    for obj in actor.users_collection[0].objects:
        if obj.type != "MESH" or obj.hide_render:
            continue
        live = obj.evaluated_get(graph)
        offset = len(vertices)
        vertices.extend(live.matrix_world @ vertex.co for vertex in live.data.vertices)
        faces.extend(tuple(offset+i for i in polygon.vertices) for polygon in live.data.polygons)
    return BVHTree.FromPolygons(vertices,faces)


def contact_samples(scene,host,creature,frames):
    pads = [obj for obj in creature.users_collection[0].objects if obj.name.startswith("clamp_pad_")]
    socket = next(obj for obj in creature.users_collection[0].objects if obj.name.startswith("host_mount"))
    result = []
    for frame in frames:
        scene.frame_set(frame)
        surface = evaluated_surface(host)
        to_mount = creature.parent.matrix_world.inverted()
        result.append(dict(frame=frame,
            mount_error_m=round((socket.matrix_world.translation-creature.parent.matrix_world.translation).length,6),
            clamp_surface_gap_m={pad.name.split(".")[0]:round(surface.find_nearest(pad.matrix_world.translation)[3],6)
                                 for pad in pads},
            clamp_in_host_mount_m={pad.name.split(".")[0]: xyz(to_mount @ pad.matrix_world.translation)
                                   for pad in pads}))
    return result


def fit_host_clamps(scene, host, creature, clip, last_frame, events=None):
    pads = [obj for obj in creature.users_collection[0].objects if obj.name.startswith("clamp_pad_")]
    rig = pads[0].parent
    samples = []
    for frame in range(last_frame + 1):
        scene.frame_set(frame)
        surface = evaluated_surface(host)
        pose = Frame(rig)
        pose.local = {bone.name: bone.matrix_basis.copy() for bone in rig.pose.bones}
        inverse = rig.matrix_world.inverted()
        for pad in pads:
            lower = rig.pose.bones[pad.parent_bone]
            upper = lower.parent
            position = inverse @ pad.matrix_world.translation
            end_rest = lower.bone.matrix_local @ lower.matrix.inverted() @ position
            target, _, _, _ = surface.find_nearest(pad.matrix_world.translation)
            # Retain the authored elbow side and keep both rigid segments at their original length.
            pose.solve(upper.name, lower.name, None, inverse @ target,
                       lower.head - upper.head, end_rest=end_rest)
        samples.append(pose)
    bake(rig, clip, last_frame, lambda t: samples[round(t * last_frame)], events=events)
    select_take(rig, clip)


def corpse_reanimation(out):
    scene = reset()
    pedestal(out,scene,14,9)
    samples = []
    for x,key,take in ((-3.4,"evolution_berserker","rage_death"),
                       (0,"evolution_guardian","guard_break"),
                       (3.4,"enemy_combination_swarmer","combo_electrical_ragdoll_left")):
        host = append_visual(out,key,(x,0,0),pi,take=take)
        creature = mount(out,"evolution_parasite",host,"parasite_reanimate",creature_offset=.225)
        for frame,angle in ((0,pi/2),(5,pi/2),(18,1.22),(30,.62),(38,0),(46,0)):
            host.rotation_euler.x = angle
            host.location.z = 0
            scene.frame_set(frame)
            # Evaluate the edited transform before seating the body on the review floor.
            host.rotation_euler.x = angle
            host.location.z = 0
            bpy.context.view_layer.update()
            meshes = [obj for obj in host.users_collection[0].objects if obj.type=="MESH"]
            floor = min((obj.matrix_world @ vertex.co).z for obj in meshes for vertex in obj.data.vertices)
            host.location.z = -floor+.012
            host.keyframe_insert(data_path="location",frame=frame)
            host.keyframe_insert(data_path="rotation_euler",frame=frame)
        frames = [5,18,30,38,46]
        baseline = contact_samples(scene, host, creature, frames)
        fit_host_clamps(scene, host, creature, "reanimate_fitted", 46,
                        {"reanimation_start": 5, "host_controls_live": 38})
        samples.append(dict(host=key, before_fit=baseline,
                            contacts=contact_samples(scene,host,creature,frames)))
    studio(scene,(.48,-11.15,5.55),(0,0,.91),40,1120,555)
    result = save_review(out,scene,"parasite_corpse_host_contacts",[5,18,30,38,46])
    result.update(pairs=samples,host_controls_live_frame=38,verification_scope="Evaluated host mount and pad-to-surface gaps.")
    return result


def build(out):
    results = []
    scene = reset()
    pedestal(out,scene,15,7)
    for i,kind in enumerate(CONTRACTS):
        x = (i-2.5)*2.12
        append_visual(out,f"{TERMINAL}_{kind}",(x,-.52,0),.03,take="present")
        append_visual(out,f"contract_fixture_{kind}",(x,.98,0),.08)
    studio(scene,(.16,-13.8,4.71),(0,0,1.06),36,1260,502)
    results.append(save_review(out,scene,"contract_display_lineup",[23]))

    scene = reset()
    pedestal(out,scene,13,9)
    append_visual(out,"challenge_gate_containment_breach",(-2.9,.62,0),.11,take="challenge_open")
    append_visual(out,"challenge_gate_no_escape",(2.9,.62,0),-.08,take="challenge_lockdown")
    append_visual(out,"contract_reward_case",(0,-1.4,0),-.15,take="reward_open")
    studio(scene,(.25,-11.4,5.3),(0,0,1.48),41,1120,540)
    results.append(save_review(out,scene,"contract_chamber_lock_and_reward",[7,30]))

    scene = reset()
    pedestal(out,scene,16,7)
    for i,(name,take) in enumerate((
        ("predator","predator_lunge_left"),("berserker","rage_activate"),
        ("colossus_support","saddle_lock"),("guardian","guard_deploy"),
        ("adaptive","adapt_deploy"),("mimic","hostile_grapple"),
    )):
        append_visual(out,f"evolution_{name}",((i-2.5)*2.29,0,0),.16,take=take)
    studio(scene,(.16,-13.45,4.11),(0,0,1.21),35,1260,480)
    results.append(save_review(out,scene,"evolution_roles",[9,18]))

    scene = reset()
    pedestal(out,scene,13,8)
    brute = append_visual(out,"evolution_berserker",(-3.35,0,0),pi+.29)
    predator = append_visual(out,"evolution_predator",(-.70,0,0),pi-.17)
    guardian = append_visual(out,"evolution_guardian",(2.7,0,0),pi-.28)
    brute_creature = mount(out,"evolution_symbiote",brute,"symbiote_strengthen_host",creature_offset=.25)
    predator_creature = mount(out,"evolution_symbiote",predator,"symbiote_attached_idle",creature_offset=.25)
    mount(out,"evolution_parasite",guardian,"parasite_reanimate",creature_offset=.225)
    append_visual(out,"evolution_symbiote",(-1.8,-1.5,0),.27,take="symbiote_approach")
    append_visual(out,"evolution_parasite",(1.2,-1.5,0),-.27,take="parasite_approach")
    studio(scene,(.5,-9.2,4.6),(0,0,1.08),38,1160,520)
    fitted = []
    frames = [0,10,21,30]
    for host, creature, key, length, events in (
        (brute, brute_creature, "evolution_berserker", 34, {"telegraph": 4, "host_boost": 14}),
        (predator, predator_creature, "evolution_predator", 36, None),
    ):
        baseline = contact_samples(scene, host, creature, frames)
        fit_host_clamps(scene, host, creature, "symbiote_fitted", length, events)
        fitted.append(dict(creature="evolution_symbiote", host=key, host_socket="PK_Support_UpperBack",
                           before_fit=baseline, contacts=contact_samples(scene, host, creature, frames)))
    pairs = save_review(out,scene,"paired_evolution_mounts",[10,21])
    pairs["pairs"] = fitted
    results.append(pairs)
    results.append(corpse_reanimation(out))

    scene = reset()
    pedestal(out,scene,13,7)
    for i in (-1,0,1):
        append_visual(out,"evolution_colossus_support",(-3.06+i*.88,0,0),i*.14,take="saddle_lock")
        append_visual(out,"evolution_colossus_support",(2.8+i*.88,0,0),i*.21,take="saddle_lock")
    append_visual(out,"evolution_colossus_support",(2.78,.054,1.13),.03,take="saddle_lock")
    studio(scene,(.4,-9.2,5.4),(0,0,1.16),39,1140,540)
    formation = save_review(out,scene,"colossus_independent_formation",[9,20])
    formation["formation_reference"] = dict(lower_members=["left","center","right"],
        upper_member="upper", supports=[dict(provider="center",dependent="upper",socket="formation_saddle")],
        drive_each_member_independently=True)
    results.append(formation)
    return {"reviews":results}
