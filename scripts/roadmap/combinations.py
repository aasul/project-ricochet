"""Authored links between traversal/combat clips, with separate reaction takes."""

from functools import partial
from math import sin, tau
import sys

from animation import Frame, ROLES, envelope, player as combat, reaction, smooth
from enemy_assets import finish_actor, load_actor, sampled_clip
from paired_actions import pairs, player_samples
from production import ROOT

sys.path.append(str(ROOT / "scripts/vertical"))
from player import TAKES, blend_frames, sample as traverse
from enemy import sample as formation


TRAVERSAL = {take.name:take for take in TAKES}


def sequence(rig, frames, segments, t):
    frame = t * frames
    current = None
    for start,end,action in segments:
        if frame < start and current is not None:
            break
        progress = max(0,min(1,(frame-start)/(end-start)))
        pose = action(rig,progress)
        if current is None:
            current = pose
        else:
            previous,previous_end = current
            weight = smooth((frame-start)/max(.01,previous_end-start))
            current = blend_frames(previous,pose,weight)
        current = current,end
    return current[0]


def at_traversal(key):
    take = TRAVERSAL[key]
    return lambda rig,t:traverse(rig,take,t)


def at_combat(key,side=1):
    return lambda rig,t:combat(rig,t,key,side)


def execution_followthroughs(asset,rig):
    for row in pairs():
        samples,_ = player_samples(row,[round(row["events"]["complete"]*24)],local=True)
        def exit_pose(rig,t):
            frame = Frame(rig)
            frame.local = {joint:value.copy() for joint,value in samples[0].items()}
            return frame

        parts = [(0,6,exit_pose),(1,19,at_combat("grapple_fire")),(13,28,at_combat("grapple_pull")),
                 (23,39,at_combat("grapple_release")),(35,44,at_combat("recovery"))]
        name = "combo_execution_grapple_followthrough"
        if row["variant"] != "FrontJawRip":
            name = f"combo_corpse_{row['id'].removeprefix('rc_gk_')}"
        sampled_clip(asset,rig,name,44,"execution_complete","ground",
                     partial(sequence,rig,44,parts),events={"grapple_launch":7,"corpse_attachment":11,
                         "pull":19,"corpse_release":25,"follow_through":27},
                     runtime_ik=("selected_corpse_attachment",),interrupts=((0,6),(26,44)))
        asset.record["clips"][-1].update(execution_pair=row["id"],victim_asset=row["victim_asset"])


def combinations(out):
    asset,rig = load_actor(out,"player_combination_gauntlets","player_gauntlets",family="ability_combination")
    root = "view_root"
    for side,sign in (("left",1),("right",-1)):
        parts = [(0,11,at_traversal(f"wall_kick_{side}")),(7,29,at_combat("slam",sign)),
                 (18,36,at_combat("land_heavy",sign)),(31,40,at_combat("dash_forward",sign))]
        sampled_clip(asset,rig,f"combo_wall_jump_meteor_{side}",40,f"wall_{side}","ground",
                     partial(sequence,rig,40,parts),
                     events={"wall_foot_push":4,"wall_release":7,"slam_telegraph":13,"impact":19,"foot_contact":22},
                     runtime_ik=("wall_side_foot","impact_surface"),interrupts=((0,3),(23,40)))
        parts = [(0,11,at_combat("parry",sign)),(6,19,at_combat("dash",sign)),
                 (15,27,at_combat("punch",-sign)),(23,30,at_combat("recovery",sign))]
        sampled_clip(asset,rig,f"combo_parry_dash_{side}",30,"ground","ground",partial(sequence,rig,30,parts),
                     events={"parry_contact":3,"redirect":9,"dash_entry":10,"counter_impact":20},
                     interrupts=((4,5),(22,30)))
        parts = [(0,15,at_traversal(f"wall_run_{side}")),(6,20,at_combat("punch",-sign)),
                 (15,29,at_combat("fall",sign)),(24,37,at_combat("land_light",sign))]
        sampled_clip(asset,rig,f"combo_wall_run_melee_{side}",37,f"wall_{side}","ground",
                     partial(sequence,rig,37,parts),events={"wall_foot_contact":4,"wall_release":9,
                                                          "impact":12,"ground_contact":28},
                     runtime_ik=("wall_side_foot","landing_surface"),interrupts=((0,3),(18,37)))
    parts = [(0,16,at_traversal("grapple_hang")),(9,25,at_combat("grapple_fire")),
             (19,39,at_combat("grapple_pull")),(35,50,at_combat("grapple_release"))]
    sampled_clip(asset,rig,"combo_grapple_support_pull",50,"hang_right","air",
                 partial(sequence,rig,50,parts),events={"aim":4,"grapple_launch":14,"tension":22,
                                                       "pull":27,"support_disrupted":31,"release":35},
                 runtime_ik=("support_hand_until_grapple_tension","live_enemy_support_socket"),
                 interrupts=((0,13),(35,50)))
    execution_followthroughs(asset,rig)
    parts = [(0,22,at_combat("slam")),(11,30,at_combat("land_heavy")),(23,38,at_combat("hurt",-1)),
             (32,47,at_combat("recovery"))]
    sampled_clip(asset,rig,"combo_meteor_debris",47,"air","ground",partial(sequence,rig,47,parts),
                 events={"telegraph":7,"impact":12,"foot_contact":15,"secondary_response":27},
                 runtime_ik=("ground_contact",),interrupts=((0,6),(31,47)))
    asset.record.update(viewmodel_parent_yaw_radians=3.141592654,viewmodel_origin="camera eye",
                        reference_root=root,execution_pair="rc_gk_swarmer_front_jaw_rip",
                        execution_reference_victim_node="SOCKET_TorsoBack",
                        player_starts_after_legacy_execution_complete=True,
                        reference_effects=["pressure_burst_ground_flash"])
    return finish_actor(asset,rig)


def react(rig,kind,side,t):
    if kind == "support":
        first = formation(rig,"swarmer","hold",t*.84,1)
        second = formation(rig,"swarmer","collapse",smooth((t-.25)/.75),side)
        return blend_frames(first,second,smooth((t-.18)/.31))
    if kind == "fall":
        return formation(rig,"swarmer","fall_off",t,side)
    role = ROLES["swarmer"]
    if kind == "debris":
        return reaction(rig,role,t,"knockback",side)
    arc = envelope(t,.23,.10,.72)
    twitch = sin(t*tau*3.5)*arc
    shocked = reaction(rig,role,t,"stagger",side)
    shocked.pose("head",(-18*arc,23*side*twitch,-14*side*arc))
    shocked.pose("shoulder_L",(-28*arc+14*twitch,16*arc,20*arc))
    shocked.pose("shoulder_R",(-35*arc-22*twitch,-23*arc,-18*arc))
    if kind == "electric_death":
        return blend_frames(shocked,reaction(rig,role,t,"death",side),smooth((t-.42)/.56))
    return shocked


def reactions(out):
    asset,rig = load_actor(out,"enemy_combination_swarmer","swarmer",family="ability_combination")
    for name,mode,frames,entry,exit,events in (
        ("combo_stack_support_disrupted","support",22,"support","ragdoll",{"support_loss":5,"support_release":11,"ragdoll":22}),
        ("combo_stack_fall_transition","fall",19,"support","fall",{"contact_release":4,"ragdoll":19}),
        ("combo_debris_knockback","debris",18,"ground","air",{"impact":4,"ragdoll":18}),
        ("combo_electrical_stagger","electric",20,"ground","ground",{"arc_contact":3,"stagger":5,"stagger_clear":16}),
        ("combo_electrical_ragdoll","electric_death",28,"ground","ragdoll",{"arc_contact":4,"stagger":7,"ragdoll":28}),
    ):
        for s,side in ((1,"left"),(-1,"right")):
            sampled_clip(asset,rig,f"{name}_{side}",frames,entry,exit,partial(react,rig,mode,s),events=events)
    asset.socket("electric_contact",(0,-.23,.77),"effect",bone=(rig,"torso"))
    asset.box("swarmer_body",(0,0,.59),(.71,.56,1.18),role="character_reference")
    asset.record.update(effect_attachment="electric_contact",effects=["electrical_arc_strip","pressure_burst_ground_flash"],
                        paired_support_clip="combo_grapple_support_pull",handoff_to_physics=True)
    return finish_actor(asset,rig)


def build(out):
    return [combinations(out),reactions(out)]
