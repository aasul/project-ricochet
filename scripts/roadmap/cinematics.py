"""Editable cinematic review scenes and camera configurations."""

from math import pi

import bpy
from mathutils import Matrix, Vector

from arenas import camera, collection, reset
from environment_review import pedestal
from kit import Form
from leviathan import review as leviathan_climb_review
from paired_actions import MILESTONE, pairs
from player_body import EYE
from production import select_take
from review import append_visual, save_review, studio
from support_variants import FAMILIES


def cameras(scene,target):
    x,y,z=target
    group=collection("Cinematic camera presets")
    presets=(
        ("Wide establishing",(x+11,y-14,z+8),38),
        ("Close combat",(x+3.8,y-4.8,z+1.0),52),
        ("Low boss",(x+4.0,y-6.1,z-1.03),31),
        ("Tracking",(x+5.2,y-6.3,z+1.7),43),
        ("Slow-motion impact",(x+2.7,y-4.1,z+.74),58),
        ("Overhead collapse",(x+.1,y-.8,z+10.6),35),
        ("First-person",(x,y-1.13,z+.37),21),
    )
    names=[]
    for name,point,lens in presets:
        obj=camera(group,name,point,target,lens)
        names.append(obj.name)
    tracking=group.objects["Tracking"]
    tracking.keyframe_insert(data_path="location",frame=0)
    tracking.location.x-=2.7
    tracking.keyframe_insert(data_path="location",frame=36)
    return names


def establish(out):
    scene=reset()
    append_visual(out,"roadmap_casting_bay")
    append_visual(out,"foundry_concrete_pier_light_damage",(-.48,1.55,0))
    append_visual(out,"foundry_hinged_catwalk_intact",(-4.08,1.55,3.63))
    append_visual(out,"foundry_axial_fan_exposed",(4.55,6.46,0),take="startup")
    rival=append_visual(out,"rival_pursuer",(.8,6.0,0),.07,take="pursuer_entrance",
                        hidden=("pursuer_exposed_drive","pursuer_scar_mask"))
    rival.keyframe_insert(data_path="location",frame=0)
    rival.location.y=2.04
    rival.keyframe_insert(data_path="location",frame=39)
    append_visual(out,"replay_player_body",(-2.7,-1.34,0),pi-.31,take="body_idle")
    studio(scene,(4.7,-5.0,3.37),(0,2.64,1.44),34,1100,680)
    names=cameras(scene,(0,2.64,1.44))
    row=save_review(out,scene,"pursuer_entrance",[8,27,39])
    row["cameras"]=names
    return row


def armor_review(out):
    scene=reset()
    pedestal(out,scene,14,7)
    for x,hide,take in (
        (-3.25,("pursuer_exposed_drive","pursuer_scar_mask"),"pursuer_idle"),
        (0,("pursuer_exposed_drive",),"pursuer_injured"),
        (3.25,("pursuer_chest_armor","pursuer_scar_mask","pursuer_shoulder_plate_R",
               "pursuer_tether_launcher"),"pursuer_stagger"),
    ):
        append_visual(out,"rival_pursuer",(x,0,0),-.13,take=take,hidden=hide)
    append_visual(out,"pursuer_armor_fragment",(2.14,-.42,.19),.33)
    studio(scene,(.6,-11.6,4.03),(0,0,1.29),44,1040,570)
    return save_review(out,scene,"pursuer_persistent_damage",[9,17])


def body_review(out):
    scene=reset()
    pedestal(out,scene,13,7)
    for x,take,yaw in ((-4.1,"body_sprint",.22),(-2.0,"body_grapple",.16),(0,"body_meteor_slam",-.20),
                       (2.05,"body_parry_right",-.11),(4.1,"body_mantle",.32)):
        append_visual(out,"replay_player_body",(x,0,0),yaw,take=take)
    studio(scene,(1.0,-12.6,4.02),(0,0,.94),41,1092,573)
    names=cameras(scene,(0,0,.99))
    row=save_review(out,scene,"replay_player_motion",[6,12,17])
    row["cameras"]=names
    return row


def boss_review(out):
    scene=reset()
    pedestal(out,scene,19,12)
    append_visual(out,"boss_hunter",(-5.0,.1,0),.20,take="hunter_grapple")
    append_visual(out,"boss_reflection",(-2.0,-.6,0),.04,take="reflection_loom_meteor")
    append_visual(out,"boss_reactor",(1.1,1.21,0),-.09,take="reactor_overload_expose")
    append_visual(out,"boss_architect",(5.5,.1,0),-.24,take="architect_raise_platform")
    append_visual(out,"architect_arena_bridge",(4.4,2.46,0),-.06,take="bridge_deploy_reference")
    studio(scene,(.25,-17.2,7.7),(.4,0,2.04),40,1240,650)
    return save_review(out,scene,"boss_phase_telegraphs",[8,17,28])


def combat_review(out):
    scene=reset()
    stage=pedestal(out,scene,14,11)
    player=append_visual(out,"replay_player_body",(-1.0,0,1.72),.39,take="body_meteor_slam")
    for i,frame in enumerate((0,7,12,15,22)):
        player.location.z=(1.72,2.13,.31,0,0)[i]
        player.keyframe_insert(data_path="location",frame=frame)
    for i in range(3):
        cast=append_visual(out,"enemy_combination_swarmer",(-.18+i*1.44,.85+.47*i,0),pi-.66,
                           take="combo_debris_knockback_right")
        for frame,x,y,z in ((0,-.18+i*1.44,.85+.47*i,0),
                            (13+i*3,-.18+i*1.44,.85+.47*i,0),
                            (17+i*4,.46+i*1.72,1.07+.55*i,.24+.077*i),
                            (24+i*4,.91+i*1.76,1.7+.61*i,0)):
            cast.location=(x,y,z)
            cast.keyframe_insert(data_path="location",frame=frame)
    for x,y,z,yaw in ((-1.45,.22,1.68,.18),(-.74,-.15,2.03,.61),(-.91,.24,1.55,.73)):
        debris=append_visual(out,"pier_debris_11",(x,y,z),yaw)
        for frame,point in ((0,(x,y,z)),(10,(x,y,z-.12)),(15,(x*.8,y-.30,.77)),
                            (20,(x*.73,y-.57,.21)),(25,(x*.57,y-.81,.31)),(29,(x*.53,y-.93,.21))):
            debris.location=point
            debris.keyframe_insert(data_path="location",frame=frame)
    flash=append_visual(out,"pressure_burst_ground_flash",(-.98,-.04,.03))
    for frame,value in ((0,.001),(11,.001),(14,2.02),(18,.20),(22,.001)):
        flash.scale=(value,value,value)
        flash.keyframe_insert(data_path="scale",frame=frame)
    studio(scene,(5.2,-8.4,4.61),(.30,.68,1.18),40,1120,638)
    names=cameras(scene,(.30,.68,1.18))
    row=save_review(out,scene,"meteor_and_ricochet",[7,14,22,32])
    row["cameras"]=names
    row["preview_motion_only"]=True
    return row


def glory_kill_review(out):
    scene = reset()
    pedestal(out,scene,13,10)
    pair = next(row for row in pairs() if row["variant"] == "BruteFrontCoreExcision")
    start = 8
    frames = {event:start+round(seconds*24) for event,seconds in pair["events"].items()}
    x,y,z = pair["reference_eye"]
    yaw = pair["yaw_radians"]
    eye = Vector((x,-z,y))
    player_origin = eye-Matrix.Rotation(yaw,3,"Z")@EYE
    player = append_visual(out,"replay_player_body",player_origin,yaw,take=f"body_{pair['clip']}")
    with bpy.data.libraries.load(str(MILESTONE/pair["source"][0]),link=False) as (source,dest):
        dest.objects = source.objects
    group = collection("Authored Brute execution")
    for obj in dest.objects:
        group.objects.link(obj)
    victim = next(obj for obj in dest.objects if obj.type=="ARMATURE")
    select_take(victim,pair["clip"])
    player_rig = next(obj for obj in player.users_collection[0].objects if obj.type=="ARMATURE")

    def shift_take(rig, new_start, length):
        track = next(track for track in rig.animation_data.nla_tracks if not track.mute)
        strip = track.strips[0]
        strip.frame_start_ui = new_start
        if abs(strip.frame_end-new_start-length) > .001:
            raise ValueError(f"{track.name} lost its authored duration in the cinematic")

    for rig in (player_rig,victim):
        shift_take(rig,start,frames["complete"]-start)
    for index,side in enumerate((-1,1)):
        point = (side*1.34,.06+index*.49,0)
        extra = append_visual(out,"enemy_combination_swarmer",point,
                              yaw=side*1.15,take="combo_debris_knockback_left")
        rig = next(obj for obj in extra.users_collection[0].objects if obj.type=="ARMATURE")
        cue = frames["impact"]+index*3
        shift_take(rig,cue-4,18)
        for frame,offset in ((0,0),(cue,0),(cue+8,.66),(cue+17,1.22)):
            extra.location = Vector(point)+Vector((side*offset,-offset*.48,.15 if frame==cue+8 else 0))
            extra.keyframe_insert(data_path="location",frame=frame)
        scene.timeline_markers.new(f"reaction_{index+1}",frame=cue)
    for event,frame in frames.items():
        scene.timeline_markers.new(event,frame=frame)
    studio(scene,(4.25,-6.85,4.02),(0,.40,1.16),45,1060,630)
    presets = cameras(scene,(0,.42,1.23))
    result = save_review(out,scene,"synchronized_glory_kill",[frames["contact"],
                         frames["impact"],frames["release"],52])
    result.update(cameras=presets,execution_pair=pair["id"],events=frames,
                  synchronized_cast=["replay_player_body","brute","swarmer","swarmer"])
    return result


def first_person(out):
    scene=reset()
    stage=pedestal(out,scene,9,8)
    fixture=Form()
    fixture.box((-.92,-.44,1.6),(.30,1.92,3.20),"tread",chamfer=.077)
    for i in range(6):
        fixture.beam((-.725,-1.30,.32+i*.38),(-.725,.27,.32+i*.38),.037,"steel",sides=8)
    stage.piece("wall_contact_reference",fixture)
    append_visual(out,"player_combination_gauntlets",(0,0,1.65),take="combo_wall_jump_meteor_left")
    studio(scene,(0,0,1.65),(0,-4.6,1.27),19,1000,576)
    return save_review(out,scene,"first_person_combo_contact",[4,13,19])


def supports(out):
    scene=reset()
    pedestal(out,scene,16,9)
    for i,key in enumerate(FAMILIES):
        append_visual(out,f"{key}_heavy_damage",((i-2)*2.48,.85,0),.13)
        append_visual(out,f"{key}_failure",((i-2)*2.48,-.96,0),-.16)
    studio(scene,(2.06,-14,5.67),(0,0,1.58),37,1210,590)
    return save_review(out,scene,"structural_support_variants",[0])


def build(out):
    return {"reviews":[establish(out),armor_review(out),body_review(out),boss_review(out),combat_review(out),
                       first_person(out),supports(out),leviathan_climb_review(out),glory_kill_review(out)]}
