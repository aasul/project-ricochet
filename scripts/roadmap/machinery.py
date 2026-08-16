"""Interactive ventilation and contract assemblies for the foundry."""

from math import cos, pi, sin, tau

from kit import Form
from production import Asset
from utils.rigging import Pose, armature


FAN = "foundry_axial_fan"
TERMINAL = "foundry_contract_terminal"


def annulus(form, center, inner, outer, depth, style, *, sides=24):
    x, y, z = center
    for i in range(sides):
        a, b = tau*i/sides, tau*(i+1)/sides
        form.blade([(x+r*cos(t), z+r*sin(t)) for r,t in
                    ((inner,a),(outer,a),(outer,b),(inner,b))], y+depth/2, y-depth/2, style)


def spin_keys(frames, turns, curve):
    return {i: Pose(angles=(0, turns*360*curve(i/frames), 0)) for i in range(frames+1)}


def linear_keys(action):
    slot = action.slots[0]
    channelbag = action.layers[0].strips[0].channelbag(slot)
    for curve in channelbag.fcurves:
        for key in curve.keyframe_points:
            key.interpolation = "LINEAR"


def fan(out, state):
    asset = Asset(out, f"{FAN}_{state}", FAN, state)
    center = (0, 0, 1.78)
    rig = armature("axial_fan_rig", {"mount": ((0,0,0),(0,0,.36),None),
                                    "rotor": (center,(0,1,1.78),"mount"),
                                    "motor": ((0,.38,1.78),(0,.80,1.78),"mount")})
    housing = Form()
    for y in (-.55, .40):
        annulus(housing, (0,y,1.78), 1.24, 1.62, .21, "tread")
        annulus(housing, (0,y-.125,1.78), 1.27, 1.54, .043, "oxide")
    annulus(housing, (0,-.035,1.78), 1.35, 1.53, .91, "iron")
    for i in range(12):
        a = i*tau/12
        x, z = 1.46*cos(a), 1.78+1.46*sin(a)
        housing.beam((x,-.68,z),(x,-.73,z),.055,"steel",sides=6)
        if i % 3 == 1:
            housing.box((x,.0,z),(.38,1.13,.24),"steel",chamfer=.065,rotation=(0,-a,0))
    for x in (-1.01,1.01):
        housing.box((x,.02,.13),(.70,1.35,.26),"tread",chamfer=.14)
        housing.box((x,.02,.48),(.29,.91,.74),"oxide",chamfer=.09)
        housing.box((x,-.70,.20),(.39,.095,.105),"yellow",chamfer=.023)
    for x in (-1.54, 1.54):
        housing.box((x,-.018,1.22),(.27,.94,.48),"iron",chamfer=.064)
        housing.panel(x,-.526,1.22,.17,.29,.065,"hot",.049)
    asset.piece("venturi_housing", housing, bone=(rig,"mount"))
    motor = Form()
    motor.beam((0,.14,1.78),(0,.90,1.78),.32,"iron",sides=16)
    for y in (.32,.47,.62,.77,.91):
        motor.beam((0,y,1.78),(0,y+.045,1.78),.39,"steel",sides=16)
    motor.box((0,.85,2.14),(.36,.38,.24),"oxide",chamfer=.05)
    for i in range(4):
        a = pi/4+i*pi/2
        motor.beam((.30*cos(a),.41,1.78+.30*sin(a)),(1.31*cos(a),.43,1.78+1.31*sin(a)),
                   .065,"iron",sides=8)
    asset.piece("fan_motor",motor,bone=(rig,"motor"))
    hub = Form()
    hub.beam((0,.10,1.78),(0,-.39,1.78),.33,"tread",tip=.265,sides=12)
    hub.beam((0,-.39,1.78),(0,-.465,1.78),.14,"steel",sides=8)
    asset.piece("impeller_hub",hub,bone=(rig,"rotor"))

    for i in range(5):
        if state == "failed" and i == 1:
            continue
        a = i*tau/5
        blade = Form()
        profile = [(r*cos(a+t),1.78+r*sin(a+t)) for r,t in
                   ((.29,-.24),(.77,-.46),(1.19,-.52),(1.23,-.33),(1.05,.02),(.58,.21),(.30,.26))]
        blade.blade(profile,.12,-.26,"steel" if i else "yellow")
        n0, n1 = (.34,.99) if state != "failed" or i != 2 else (.34,.61)
        blade.beam((n0*cos(a),-.281,1.78+n0*sin(a)),
                   (n1*cos(a-.22),-.281,1.78+n1*sin(a-.22)),.031,"iron",sides=6)
        asset.piece(f"blade_{i}", blade, bone=(rig,"rotor"))
    if state == "guarded":
        guard = Form()
        for radius in (.30,.52,.77,1.01,1.23):
            annulus(guard,(0,-.75,1.78),radius-.016,radius+.016,.035,"iron")
        for i in range(8):
            a = i*tau/8
            guard.beam((.16*cos(a),-.75,1.78+.16*sin(a)),
                       (1.24*cos(a),-.75,1.78+1.24*sin(a)),.026,"steel",sides=8)
        asset.piece("removable_front_guard", guard, bone=(rig,"mount"))
        asset.box("guard",(0,-.75,1.78),(2.49,.12,2.49))
    for x in (-1.44,1.44):
        asset.box(f"shroud_side_{x:+g}",(x,0,1.68),(.42,1.12,3.24))
    for z in (.28,3.22):
        asset.box(f"shroud_edge_{z:g}",(0,0,z),(2.64,1.12,.34))
    asset.box("blade_hazard",(0,-.17,1.78),(2.34,.61,2.34),role="hazard",create_mesh=False)
    asset.socket("drive_axis",center,"pivot",normal=(0,-1,0),bone=(rig,"rotor"))
    asset.socket("rotor_contact",(0,-.40,1.78),"hazard_origin",normal=(0,-1,0))
    asset.socket("motor_sparks",(.22,.61,2.13),"effect",bone=(rig,"motor"))
    asset.socket("service_control",(1.54,-.57,1.24),"interaction",normal=(0,-1,0))
    asset.record.update(hazard_states=["normal", "high_speed", "deceleration"] if state == "exposed" else [],
                        detached=[f"{FAN}_blade"], swept_disk_radius_m=1.23,
                        guarded=state == "guarded")

    sequences = (
        ("startup", 30, 1.75, lambda t:t*t, "stopped", "normal", False, {"telegraph":0,"rotor_live":18}),
        ("normal_rotation", 20, 2, lambda t:t, "normal", "normal", True, {}),
        ("high_speed_rotation", 16, 4, lambda t:t, "high_speed", "high_speed", True, {}),
        ("deceleration", 42, 4.2, lambda t:1-(1-t)**2, "high_speed", "normal", False, {"warning_end":39}),
        ("mechanical_failure", 22, 1.58, lambda t:1-(1-t)**3, "normal", "jammed", False,
         {"telegraph":0,"blade_release":6,"motor_sparks":10,"rotor_stop":21}),
        ("shutdown", 25, 1.4, lambda t:1-(1-t)**2, "normal", "stopped", False, {"rotor_stop":25}),
    )
    for name, frames, turns, curve, entry, exit, loop, events in sequences:
        motion = {"rotor": spin_keys(frames, turns, curve)}
        if name == "mechanical_failure":
            motion["motor"] = {6:Pose((.026,0,.032),(0,0,3)),9:Pose((-.043,0,-.018),(0,0,-7)),
                               15:Pose((.022,0,.006)),22:Pose()}
        action = asset.animate(rig,name,frames,motion,entry,exit,loop=loop,events=events,
                               interruptible=((0,frames),))
        linear_keys(action)
    return asset.finish(rig)


def fan_blade(out):
    asset = Asset(out,f"{FAN}_blade",FAN,"detached")
    blade = Form()
    blade.blade([(-.42,-.11),(-.14,-.21),(.34,-.25),(.49,.006),(.26,.22),(-.24,.15)],
                .067,-.067,"steel")
    blade.beam((-.33,-.07,0),(.31,-.07,-.08),.025,"iron",sides=6)
    asset.piece("sheared_blade",blade)
    asset.box("blade",(0,0,0),(.88,.14,.37))
    asset.record.update(mass_kg=18, center_of_mass=[0,0,0])
    return asset.finish()


CONTRACTS = {
    "blood": ("hot", (((0,.30),(.24,0)),((.24,0),(0,-.24)),((0,-.24),(-.24,0)),((-.24,0),(0,.30)),
                      ((-.08,.025),(.08,.025)))),
    "overload": ("light", (((.06,.27),(-.18,.015)), ((-.18,.015),(.04,.015)),
                           ((.04,.015),(-.055,-.25)), ((-.055,-.25),(.18,.032)))),
    "containment_breach": ("hot", (((-.24,.20),(-.24,-.20)), ((.24,.20),(.24,-.20)),
                                     ((-.24,.20),(-.04,.20)), ((.24,-.20),(.05,-.20)),
                                     ((-.05,.22),(.06,.03)), ((.06,.03),(-.07,-.10)))),
    "last_stand": ("green", (((-.23,-.19),(.23,-.19)), ((-.15,-.19),(-.15,.12)),
                             ((.15,-.19),(.15,.12)), ((-.15,.12),(0,.26)), ((0,.26),(.15,.12)))),
    "unstable_gravity": ("violet", (((0,-.26),(0,.28)), ((0,.28),(.13,.13)),
                                     ((0,.28),(-.13,.13)), ((0,-.26),(.13,-.11)),
                                     ((0,-.26),(-.13,-.11)), ((-.27,.014),(.27,.014)))),
    "no_escape": ("cyan", (((-.21,-.20),(.21,-.20)), ((.21,-.20),(.21,.20)),
                            ((.21,.20),(-.21,.20)), ((-.21,.20),(-.21,-.20)),
                            ((-.21,-.20),(.21,.20)), ((-.21,.20),(.21,-.20)))),
}


def terminal(out, contract):
    emissive, lines = CONTRACTS[contract]
    asset = Asset(out,f"{TERMINAL}_{contract}",TERMINAL,contract)
    joints = {"base": ((0,0,0),(0,0,.30),None),
              "display": ((0,-.26,1.52),(0,-.26,1.89),"base"),
              "lever": ((.34,-.28,.97),(.34,-.43,1.13),"base"),
              "status": ((0,-.344,1.94),(0,-.344,2.2),"display")}
    rig = armature("contract_console_rig",joints)
    cabinet = Form()
    cabinet.box((0,.05,.099),(1.08,.83,.20),"iron",chamfer=.111)
    cabinet.box((0,.045,.62),(.77,.63,1.02),"tread",chamfer=.094)
    cabinet.panel(0,-.323,.58,.575,.63,.129,"oxide",.093)
    cabinet.panel(0,-.400,.68,.44,.070,.050,"steel",.021)
    cabinet.box((0,-.12,1.13),(.97,.62,.21),"iron",chamfer=.079,rotation=(.20,0,0))
    for side in (-1,1):
        x = side*.35
        cabinet.pipe([(x,.17,1.33),(x,.34,1.16),(x,.34,.37),(x,.40,.28)],.049,"oxide",False)
        for z in (.39,.54,.69,.84):
            cabinet.beam((side*.384,-.16,z),(side*.384,.14,z),.028,"steel",sides=6)
    for i in range(5):
        cabinet.box((-.31+i*.105,-.36,1.215),(.071,.106,.044),"rubber",chamfer=.009)
    cabinet.box((.264,-.36,1.217),(.12,.13,.048),emissive,chamfer=.034)
    asset.piece("console_cabinet",cabinet,bone=(rig,"base"))
    screen = Form()
    screen.panel(0,-.232,1.70,1.06,.81,.193,"iron",.14)
    screen.panel(0,-.344,1.70,.932,.693,.066,"steel",.11)
    screen.panel(0,-.389,1.70,.814,.58,.062,"rubber",.099)
    screen.panel(0,-.427,1.70,.746,.53,.019,"glass",.075)
    for x in (-.431,.431):
        for z in (1.49,1.91):
            screen.beam((x,-.37,z),(x,-.393,z),.025,"iron",sides=6)
    asset.piece("display_bezel",screen,bone=(rig,"display"))
    symbol = Form()
    for a,b in lines:
        symbol.beam((a[0],-.456,1.706+a[1]*.79),(b[0],-.456,1.706+b[1]*.79),
                    .019,emissive,sides=6)
    for x in (-.33,.33):
        symbol.beam((x,-.451,1.53),(x,-.451,1.885),.009,emissive,sides=4)
    asset.piece("contract_glyph",symbol,bone=(rig,"display"))
    lever = Form()
    lever.beam((.34,-.28,1.14),(.34,-.48,1.31),.036,"steel",sides=8)
    lever.box((.34,-.48,1.31),(.13,.123,.094),"yellow",chamfer=.026)
    asset.piece("accept_lever",lever,bone=(rig,"lever"))
    lamp = Form()
    lamp.panel(0,-.351,2.13,.315,.086,.089,"iron",.033)
    lamp.panel(0,-.406,2.135,.235,.054,.031,emissive,.023)
    asset.piece("contract_status_lamp",lamp,bone=(rig,"status"))
    asset.socket("interact",(.34,-.50,1.28),"interaction",bone=(rig,"lever"))
    asset.socket("display_surface",(0,-.459,1.70),"display",normal=(0,-1,0),bone=(rig,"display"))
    asset.socket("status_light",(0,-.432,2.134),"effect",bone=(rig,"status"))
    asset.box("cabinet",(0,.045,.564),(1.08,.83,1.13))
    asset.box("display",(0,-.232,1.70),(1.06,.25,.80),follows="display")
    asset.record.update(contract=contract, indicator_material=asset.materials[emissive].name,
                        glyph_node="contract_glyph", live_states=["presented","accepted","challenge","complete"])
    folded = Pose(angles=(-28,0,0))
    raised = Pose()
    lightoff, lighton = Pose(scale=.12), Pose()
    asset.animate(rig,"activate",24,{"display":{0:folded,4:folded,20:Pose(angles=(4,0,0)),24:raised},
                                     "status":{0:lightoff,17:lightoff,24:lighton}},"off","presented",
                  events={"display_live":18,"interact_enabled":24})
    asset.animate(rig,"present",32,{"status":{0:lighton,15:Pose(scale=.87),32:lighton}},"presented",
                  "presented",loop=True,interruptible=((0,32),))
    asset.animate(rig,"accept",17,{"lever":{4:Pose(angles=(9,0,0)),9:Pose(angles=(-35,0,0)),
                                              14:Pose(angles=(-28,0,0)),17:Pose(angles=(-30,0,0))}},
                  "presented","accepted",events={"accept_indicator":9})
    asset.animate(rig,"reject",15,{"lever":{3:Pose(angles=(16,0,0)),10:Pose(angles=(-7,0,0))},
                                     "status":{5:lightoff,9:lighton}},"presented","presented",
                  events={"reject_indicator":5})
    asset.animate(rig,"challenge_start",18,{"status":{0:lightoff,4:lighton,8:lightoff,12:lighton,
                                                       15:lightoff,18:lighton}},"accepted","challenge",
                  events={"telegraph":0,"challenge_indicator":12})
    asset.animate(rig,"challenge_complete",24,{"lever":{0:Pose(angles=(-30,0,0)),
                       8:Pose(angles=(6,0,0)),24:Pose()}, "status":{4:Pose(scale=1.22),12:lighton}},
                  "challenge","complete",events={"reward_indicator":4})
    asset.animate(rig,"shutdown",22,{"status":{7:lightoff,22:lightoff},
                                      "display":{9:raised,20:Pose(angles=(-30,0,0)),22:folded}},
                  "complete","off",events={"display_dark":7})
    return asset.finish(rig)


def build(out):
    return [*(fan(out,state) for state in ("guarded","exposed","failed")), fan_blade(out),
            terminal(out,"blood")]
