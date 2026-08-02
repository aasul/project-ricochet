"""Modular enemy evolutions using rigid rigs and original move libraries."""

from functools import partial
from math import cos, pi, sin, tau

from mathutils import Vector

from animation import Frame, ROLES, envelope, smooth, walk
from enemy_assets import finish_actor, load_actor, sampled_clip
from kit import Form
from machinery import annulus
from utils.rigging import Pose


def predator_pose(rig, mode, side, t):
    if mode == "run":
        pose = walk(rig,ROLES["enemy_stalker"],t,1.36)
        pose.pose("thorax",(11,11*side,5*sin(t*tau)))
        pose.pose("head",(-9,-7*side,0))
        return pose
    pose = Frame(rig)
    brace = envelope(t,.26,.13,.56)
    drive = envelope(t,.56,.06,.88)
    sign = -1 if mode == "fail" else 1
    approach = 1-smooth(t/.8) if mode == "land" else 0
    pose.pose("root",(sign*(13*drive+24*approach),14*side*(brace-drive),side*drive*12),
              (side*.07*brace,0,-.044-.13*brace-.15*approach))
    pose.pose("thorax",(21*brace-25*drive,11*side*drive,15*side*drive))
    pose.pose("head",(-14*brace+12*drive,0,-11*side*drive))
    for s,sign in (("L",1),("R",-1)):
        arm = (32*brace-78*drive) if side == sign else (-14*brace-38*drive)
        pose.pose(f"shoulder_{s}",(arm,-17*sign*drive,-12*sign*brace))
        pose.pose(f"elbow_{s}",(-28*brace+38*drive,0,9*sign*drive))
        pose.pose(f"scythe_{s}",(29*brace-24*drive,0,-13*sign*brace))
        pose.pose(f"hip_{s}",(24*brace-36*drive*sign*side,5*sign,0))
        pose.pose(f"knee_{s}",(-23*brace-27*drive,0,0))
        pose.pose(f"hock_{s}",(19*brace+10*drive,0,0))
    return pose


def predator(out):
    asset,rig = load_actor(out,"evolution_predator","enemy_stalker")
    crest = Form()
    crest.panel(0,-.455,1.187,.403,.223,.161,"oxide",.073)
    for s in (-1,1):
        crest.beam((.14*s,-.401,1.266),(.25*s,-.11,1.49),.082,"tread",tip=.012,sides=5)
        crest.beam((.035*s,-.561,1.162),(.161*s,-.537,1.208),.019,"light",sides=6)
        teeth = Form()
        for i in range(3):
            x = s*(.445+i*.057)
            teeth.pipe([(x,-.29,.608),(x,-.52,.582),(x+s*.034,-.66,.50)],.029,"steel",False)
            teeth.beam((x+s*.034,-.66,.50),(x+s*.037,-.57,.441),.028,"oxide",tip=.008,sides=5)
        side = "L" if s > 0 else "R"
        asset.piece(f"climbing_rake_{side}",teeth,bone=(rig,f"scythe_{side}"))
        asset.socket(f"rake_contact_{side}",(s*.505,-.627,.465),"climb_contact",bone=(rig,f"scythe_{side}"))
    asset.piece("predator_reinforced_mask",crest,bone=(rig,"head"))
    asset.box("character",(0,0,.69),(1.05,.73,1.38),role="character_reference")
    asset.record.update(lod_base="vertical/actors/lod/enemy_stalker.glb",
                        inherited_traversal=["pk_ledge_grab","pk_platform_pull","pk_climb_attempt",
                                             "pk_elevated_jump","pk_elevated_land","pk_attack_above"])
    for side,sign in (("left",1),("right",-1)):
        sampled_clip(asset,rig,f"predator_wall_run_{side}",20,"wall","wall",
                     partial(predator_pose,rig,"run",sign),loop=True,events={"wall_foot":3,"wall_foot_followup":13},
                     runtime_ik=("wall_side_foot","palm_offset_and_clearance"))
        sampled_clip(asset,rig,f"predator_wall_jump_{side}",18,"wall","air",
                     partial(predator_pose,rig,"jump",sign),events={"wall_load":4,"push_off":10,"release":12},
                     runtime_ik=("wall_side_foot",))
        sampled_clip(asset,rig,f"predator_lunge_{side}",21,"air","air",
                     partial(predator_pose,rig,"lunge",sign),events={"telegraph":4,"impact":12})
    sampled_clip(asset,rig,"predator_failed_traverse",19,"air","fall",
                 partial(predator_pose,rig,"fail",1),events={"release":3,"ragdoll":18})
    sampled_clip(asset,rig,"predator_land_attack",20,"air","ground",
                 partial(predator_pose,rig,"land",-1),events={"foot_contact":4,"telegraph":8,"impact":12},
                 runtime_ik=("moving_ground_foot",))
    return finish_actor(asset,rig)


def mimic_pose(rig, take, t):
    frame = Frame(rig)
    prepare = envelope(t,.19,.15,.48)
    strike = envelope(t,.49,.05,.81)
    finish = smooth((t-.58)/.42)
    if take == "grapple":
        frame.pose("torso",(6*prepare-22*strike,9*strike,17*strike))
        frame.pose("shoulder_L",(-87*strike-22*prepare,-16*strike,6*prepare))
        frame.pose("blade_L",(-42*prepare+16*strike,0,-10*strike))
        frame.pose("shoulder_R",(24*strike,0,-8*prepare))
        hip = 16*strike
    elif take in ("dash_left","dash_right"):
        side = 1 if take == "dash_left" else -1
        frame.pose("torso",(9*prepare+17*strike,28*side*strike,9*side*prepare))
        frame.pose("shoulder_L",(27*strike,-15*side*strike,11*strike))
        frame.pose("shoulder_R",(-29*strike,-8*side*strike,-7*strike))
        hip = -19*strike
    elif take == "parry":
        frame.pose("torso",(8*prepare-11*strike,0,-18*prepare+22*strike))
        frame.pose("shoulder_L",(-29*prepare-90*strike,13*strike,8*strike))
        frame.pose("blade_L",(-43*prepare-35*strike,0,-12*strike))
        frame.pose("shoulder_R",(-19*prepare-55*strike,0,-16*strike))
        hip = 12*prepare
    elif take == "slam":
        frame.pose("torso",(-21*prepare+39*strike,6*strike,4*prepare))
        frame.pose("shoulder_L",(-131*prepare+18*strike,9*prepare,11*strike))
        frame.pose("shoulder_R",(-115*prepare+24*strike,-6*prepare,-11*strike))
        frame.pose("blade_L",(-48*prepare-53*strike,0,0))
        frame.pose("blade_R",(-42*prepare-59*strike,0,0))
        hip = 38*strike-14*prepare
    else:
        reach = envelope(t,.44,.12,.86)
        frame.pose("torso",(11*prepare-15*reach,9*reach,13*reach))
        frame.pose("shoulder_L",(-95*reach,-19*reach,-8*reach))
        frame.pose("shoulder_R",(-41*prepare+32*reach,16*reach,-8*reach))
        frame.pose("blade_L",(-33*prepare+11*reach,0,-22*reach))
        frame.pose("blade_R",(12*reach,0,9*reach))
        hip = 35*reach-30*finish
    frame.pose("root",(13*strike-8*prepare,0,0),(0,0,-.16*strike-.06*prepare))
    for s,sign in (("L",1),("R",-1)):
        frame.pose(f"hip_{s}",(hip*(1 if sign>0 else .76),7*sign*prepare,0))
        frame.pose(f"shin_{s}",(-hip*.87,0,0))
        frame.pose(f"wing_{s}",(12*prepare,7*sign*strike,-24*sign*strike))
    frame.pose("visor",(10*prepare-16*strike,0,-9*strike))
    return frame


def wall_run_pose(rig,side,t):
    role = ROLES["enemy_phaser"]
    frame = walk(rig,role,t,1.05)
    frame.pose("torso",(15,11*side,9*side+4*sin(t*tau)))
    frame.pose("visor",(-11,-8*side,-8*side))
    near = "L" if side>0 else "R"
    other = "R" if side>0 else "L"
    frame.pose(f"shoulder_{near}",(-40+11*cos(t*tau),-13*side,-33*side))
    frame.pose(f"blade_{near}",(-19+21*cos(t*tau),8*side,13*side))
    frame.pose(f"shoulder_{other}",(29*sin(t*tau),0,8*side))
    hip,shin = f"hip_{near}",f"shin_{near}"
    foot = frame.bones[shin].tail_local.copy()
    foot.x = .49*side
    foot.z += .20
    # The stance slides backward in actor space as the controller advances.
    phase = t%1
    if phase < .64:
        foot.y += -.24+.49*(phase/.64)
    else:
        swing = (phase-.64)/.36
        foot.y += .25-.49*smooth(swing)
        foot.x -= .16*side*sin(pi*swing)**2
        foot.z += .17*sin(pi*swing)**2
    frame.solve(hip,shin,None,foot,Vector((-side*.3,-1,.2)))
    return frame


def add_wall_runs(asset, rig, prefix):
    for side,sign,limb in (("left",1,"L"),("right",-1,"R")):
        shin = f"shin_{limb}"
        asset.socket(f"{prefix}_wall_foot_{limb}",rig.data.bones[shin].tail_local,
                     "wall_foot",normal=(sign,0,0),bone=(rig,shin))
        sampled_clip(asset,rig,f"{prefix}_wall_run_{side}",22,f"wall_{side}",f"wall_{side}",
                     partial(wall_run_pose,rig,sign),loop=True,
                     events={"wall_foot_plant":0,"wall_foot_release":14},
                     runtime_ik=("wall_side_palm","wall_side_foot"))


def mimic(out):
    asset,rig = load_actor(out,"evolution_mimic","enemy_phaser")
    face = Form()
    face.panel(0,-.254,1.663,.375,.248,.10,"rubber",.089)
    face.blade([(-.15,1.724),(-.03,1.64),(0,1.63),(.15,1.733),(.108,1.749),(0,1.693),(-.107,1.744)],
               -.301,-.328,"hot")
    capsule = Form()
    capsule.box((.44,-.137,1.056),(.256,.320,.26),"oxide",chamfer=.064)
    capsule.beam((.44,-.091,1.071),(.44,-.423,1.100),.115,"steel",sides=8)
    capsule.beam((.44,-.427,1.10),(.44,-.467,1.101),.072,"hot",sides=8)
    spine = Form()
    spine.box((0,.23,1.24),(.36,.33,.59),"iron",chamfer=.10)
    for x in (-.13,.13):
        spine.pipe([(x,.30,1.54),(x,.36,1.64),(x,.41,1.45),(x,.41,1.18)],.043,"oxide",False)
        spine.beam((x,.42,1.15),(x,.51,1.09),.066,"hot",sides=8)
    asset.piece("mimic_faceplate",face,bone=(rig,"visor"))
    asset.piece("mimic_grapple_thrower",capsule,bone=(rig,"blade_L"))
    asset.piece("mimic_propulsor",spine,bone=(rig,"torso"))
    asset.socket("mimic_grapple_origin",(.44,-.468,1.101),"grapple_emitter",bone=(rig,"blade_L"))
    asset.socket("mimic_slam_origin",(0,-.50,.29),"impact")
    asset.box("mimic",(0,0,.87),(.82,.53,1.72),role="character_reference")
    for name,mode,length,entry,exit,events,ik in (
        ("hostile_grapple","grapple",25,"air","grapple_tension",{"telegraph":4,"grapple_launch":12,"tension":17},("grapple_target",)),
        ("hostile_dash_left","dash_left",16,"ground","ground",{"telegraph":2,"dash":8},()),
        ("hostile_dash_right","dash_right",16,"ground","ground",{"telegraph":2,"dash":8},()),
        ("hostile_parry","parry",18,"ground","counter_ready",{"telegraph":3,"parry_contact":9},()),
        ("hostile_counter","dash_right",18,"counter_ready","ground",{"telegraph":3,"impact":9},()),
        ("hostile_meteor_slam","slam",27,"air","ground",{"telegraph":5,"impact":14,"heavy_land":17},("moving_ground_foot",)),
        ("hostile_climb_reach","climb",22,"air","climb",{"grip":10,"support":15},("wall_climb_hands","wall_climb_feet")),
        ("hostile_wall_release","dash_left",16,"climb","air",{"foot_contact":4,"wall_release":8},("wall_side_foot",)),
        ("hostile_ability_miss","climb",17,"grapple_tension","air",{"grip_failed":9,"release":12},()),
    ):
        sampled_clip(asset,rig,name,length,entry,exit,partial(mimic_pose,rig,mode),events=events,runtime_ik=ik)
    add_wall_runs(asset,rig,"hostile")
    return finish_actor(asset,rig)


def guardian(out):
    asset,rig = load_actor(out,"evolution_guardian","enemy_shieldbearer")
    shield = Form()
    annulus(shield,(.36,-.723,1.115),.318,.477,.064,"oxide",sides=8)
    annulus(shield,(.36,-.765,1.115),.330,.359,.037,"green",sides=8)
    for s in (-1,1):
        for z in (.90,1.37):
            shield.box((.36+s*.375,-.698,z),(.19,.145,.20),"tread",chamfer=.067)
    asset.piece("field_guard_hardware",shield,bone=(rig,"shield"))
    f = Form()
    for s in (-1,1):
        f.box((s*.28,.21,1.36),(.29,.47,.54),"oxide",chamfer=.091)
        f.beam((s*.28,.37,1.48),(s*.29,.54,1.63),.113,"iron",sides=8)
        f.beam((s*.29,.54,1.63),(s*.30,.565,1.66),.092,"green",sides=8)
    asset.piece("guardian_capacitor_pack",f,bone=(rig,"torso"))
    asset.socket("shield_field_origin",(.36,-.78,1.115),"protected_field",normal=(0,-1,0),bone=(rig,"shield"))
    asset.socket("field_fail_sparks",(.29,.56,1.66),"effect",bone=(rig,"torso"))
    asset.box("guardian",(0,0,.93),(1.1,.63,1.86),role="character_reference")
    asset.box("shield_field",(0,0,1.0),(5.2,5.2,2.0),role="field_reference",create_mesh=False)
    asset.record.update(protected_volume_id="COL_shield_field",lod_base="vertical/actors/lod/enemy_shieldbearer.glb")
    deploy = Pose(angles=(-25,4,-18))
    ready = Pose(angles=(-34,0,-12))
    stagger = Pose(angles=(31,-13,19))
    asset.animate(rig,"guard_deploy",22,{"shield":{0:Pose(),8:Pose(angles=(15,0,5)),16:deploy,22:ready},
                                         "shoulder_L":{0:Pose(),8:Pose(angles=(14,0,5)),22:Pose(angles=(-28,-9,14))}},
                  "ground","guarding",events={"telegraph":4,"shield_deployed":16})
    asset.animate(rig,"guard_sustain",34,{"shield":{0:ready,17:deploy,34:ready},
                                          "shoulder_L":{0:Pose(angles=(-28,-9,14)),
                                                         34:Pose(angles=(-28,-9,14))}},
                  "guarding","guarding",loop=True)
    asset.animate(rig,"guard_ally_signal",18,{"shield":{0:ready,18:ready},
                  "shoulder_R":{4:Pose(angles=(-38,0,-25)),12:Pose(angles=(-70,0,-17))},
                  "baton":{5:Pose(angles=(-25,0,39)),12:Pose(angles=(27,0,10))}},
                  "guarding","guarding",events={"protection_signal":11})
    asset.animate(rig,"guard_impact",15,{"shield":{0:ready,4:stagger,11:deploy,15:ready},
                                         "torso":{4:Pose(angles=(-9,0,9)),9:Pose(angles=(5,0,-4))}},
                  "guarding","guarding",events={"impact":4})
    asset.animate(rig,"guard_break",25,{"shield":{0:ready,7:stagger,15:Pose(angles=(63,7,-15)),
                                                     25:Pose(angles=(39,0,-18))},
                                         "torso":{7:Pose(angles=(-16,0,19)),17:Pose(angles=(24,0,17)),
                                                   25:Pose(angles=(16,0,7))}},
                  "guarding","vulnerable",events={"guard_failed":7,"vulnerability_open":8})
    asset.animate(rig,"guard_recover",24,{"shield":{0:Pose(angles=(39,0,-18)),13:stagger},
                                          "torso":{0:Pose(angles=(16,0,7)),13:Pose(angles=(7,0,3))}},
                  "vulnerable","ground",events={"vulnerability_end":21})
    return finish_actor(asset,rig)


def adaptive(out):
    asset,rig = load_actor(out,"evolution_adaptive","enemy_phaser")
    categories = (("strike","hot"),("velocity","cyan"),("field","violet"))
    for s,side in ((-1,"R"),(1,"L")):
        for i,(category,color) in enumerate(categories):
            panel = Form()
            coordinates = [(s*(.44+i*.10),1.39+i*.096),(s*(.68+i*.16),1.36+i*.14),
                           (s*(.89+i*.16),1.64+i*.165),(s*(.69+i*.136),1.74+i*.17)]
            if s < 0:
                coordinates.reverse()
            panel.blade(coordinates,.285,.165,"tread")
            a,b = coordinates[1:3]
            panel.beam((a[0],.153,a[1]),(b[0],.153,b[1]),.027,color,sides=6)
            asset.piece(f"adaptive_{category}_{side}",panel,bone=(rig,f"wing_{side}"))
    band = Form()
    band.panel(0,-.234,1.65,.344,.12,.09,"oxide",.037)
    for i,(_,color) in enumerate(categories):
        band.box((-.103+i*.103,-.291,1.65),(.061,.024,.040),color,chamfer=.009)
    asset.piece("adaptive_category_readout",band,bone=(rig,"visor"))
    asset.box("adaptive_body",(0,0,.85),(.82,.51,1.72),role="character_reference")
    asset.socket("temporary_vulnerability",(0,-.28,1.15),"damage_region",bone=(rig,"torso"))
    asset.record.update(channels=[dict(id=kind,nodes=[f"adaptive_{kind}_L",f"adaptive_{kind}_R"],
                                       emissive=asset.materials[color].name) for kind,color in categories],
                        modifier_is_temporary=True)
    spread = {f"wing_{side}":Pose(angles=(0,24*s,-27*s)) for side,s in (("L",1),("R",-1))}
    asset.animate(rig,"adapt_deploy",21,{bone:{0:Pose(),5:Pose(angles=(7,0,0)),17:p,21:p}
                                         for bone,p in spread.items()},"ground","adapted",
                  events={"telegraph":4,"resistance_shown":17})
    asset.animate(rig,"adapt_sustain",36,{bone:{0:p,18:Pose(angles=(4,*p.angles[1:])),36:p}
                                          for bone,p in spread.items()},"adapted","adapted",loop=True)
    asset.animate(rig,"adapt_chip_impact",14,{bone:{0:p,4:Pose(angles=(-13,-p.angles[1]/2,p.angles[2])),14:p}
                                              for bone,p in spread.items()},"adapted","adapted",
                  events={"armor_impact":4})
    asset.animate(rig,"adapt_expire",24,{bone:{0:p,11:Pose(angles=(0,p.angles[1]*1.10,p.angles[2]*1.10)),24:Pose()}
                                         for bone,p in spread.items()},"adapted","ground",
                  events={"vulnerability_open":16,"armor_retracted":24})
    return finish_actor(asset,rig)


def colossus_support(out):
    asset,rig = load_actor(out,"evolution_colossus_support","swarmer")
    saddle = Form()
    saddle.box((0,.17,.81),(.56,.43,.30),"tread",chamfer=.096)
    for x in (-.275,.275):
        saddle.pipe([(x,.034,.81),(x,.23,.88),(x,.39,1.016),(x,.40,1.16)],.051,"steel",False)
        saddle.box((x,.35,.99),(.094,.125,.098),"oxide",chamfer=.029)
    saddle.beam((-.29,.395,1.139),(.29,.395,1.139),.042,"yellow",sides=8)
    asset.piece("colossus_load_saddle",saddle,bone=(rig,"torso"))
    asset.socket("formation_saddle",(0,.393,1.139),"formation_support",normal=(0,0,1),bone=(rig,"torso"))
    for s,side in ((-1,"R"),(1,"L")):
        asset.socket(f"saddle_foot_{side}",(.15*s,.393,1.16),"formation_foot",
                     normal=(0,0,1),bone=(rig,"torso"))
        plate = Form()
        plate.box((.31*s,.035,.33),(.185,.27,.22),"oxide",chamfer=.052)
        plate.beam((.31*s,-.121,.35),(.31*s,-.159,.35),.049,"steel",sides=6)
        asset.piece(f"formation_brace_{side}",plate,bone=(rig,f"knee_{side}"))
    asset.box("support_member",(0,0,.66),(.78,.60,1.24),role="character_reference")
    asset.record.update(lod_base="vertical/actors/lod/swarmer.glb",
                        formation_clips=["pk_support_load","pk_support_hold","pk_support_overload",
                                         "pk_stack_place_hands","pk_stack_layer_transition","pk_collapse_partial",
                                         "pk_collapse_support_removed","pk_collapse_ragdoll","pk_collapse_recover"],
                        formation_members_are_independent=True)
    asset.animate(rig,"saddle_lock",24,{
        "torso":{0:Pose(angles=(18,0,0)),6:Pose(angles=(31,0,0)),18:Pose(angles=(24,0,0)),24:Pose(angles=(25,0,0))},
        "elbow_L":{0:Pose(),9:Pose(angles=(-43,0,-12)),24:Pose(angles=(-27,0,-9))},
        "elbow_R":{0:Pose(),9:Pose(angles=(-43,0,12)),24:Pose(angles=(-27,0,9))},
    },"brace","support",events={"support_lock":16},runtime_ik=("formation_foot", "support_palm"))
    def carry(t):
        phase = sin(t*tau)
        pose = walk(rig,ROLES["swarmer"],t,.58)
        pose.pose("torso",(23,1.5*phase,3*phase))
        for side,sign in (("L",1),("R",-1)):
            pose.pose(f"shoulder_{side}",(-19,7*sign,-11*sign))
            pose.pose(f"elbow_{side}",(-33,0,-9*sign))
        return pose

    sampled_clip(asset,rig,"colossus_load_stride",34,"support","support",carry,loop=True,
                 events={"left_support":0,"right_support":17},
                 runtime_ik=("formation_foot","support_palm"))
    asset.animate(rig,"colossus_formation_hammer",38,{
        "torso":{0:Pose(angles=(23,0,0)),12:Pose(angles=(-17,0,10)),
                 24:Pose(angles=(39,0,-6)),38:Pose(angles=(23,0,0))},
        "shoulder_L":{0:Pose(angles=(-19,7,-11)),12:Pose(angles=(-104,9,12)),
                      24:Pose(angles=(-36,0,-8)),38:Pose(angles=(-19,7,-11))},
        "shoulder_R":{0:Pose(angles=(-19,-7,11)),12:Pose(angles=(-99,-9,-12)),
                      24:Pose(angles=(-33,0,8)),38:Pose(angles=(-19,-7,11))},
        "elbow_L":{0:Pose(angles=(-33,0,-9)),12:Pose(angles=(-47,0,-7)),
                   24:Pose(angles=(-13,0,0)),38:Pose(angles=(-33,0,-9))},
        "elbow_R":{0:Pose(angles=(-33,0,9)),12:Pose(angles=(-48,0,7)),
                   24:Pose(angles=(-15,0,0)),38:Pose(angles=(-33,0,9))},
    },"support","support",events={"telegraph":6,"strike_commit":17,"impact":24,"reset":34},
                  runtime_ik=("formation_foot","retained_support_contacts"))
    return finish_actor(asset,rig)


def build(out):
    return [predator(out),guardian(out),adaptive(out),mimic(out),colossus_support(out)]
