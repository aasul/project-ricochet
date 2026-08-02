"""Six contract terminals, environmental markers and the reward mechanism."""

from math import cos, sin, tau

from kit import Form
from machinery import CONTRACTS, terminal
from production import Asset, xyz
from utils.rigging import Pose, armature


def reward_case(out):
    asset = Asset(out,"contract_reward_case","contract_reward","sealed")
    rig = armature("contract_case_rig",{
        "case": ((0,0,0),(0,0,.26),None),
        "lid": ((0,.48,.65),(1,.48,.65),"case"),
        "latch": ((0,-.51,.58),(1,-.51,.58),"case"),
    })
    case = Form()
    case.box((0,0,.074),(1.60,1.06,.148),"iron",chamfer=.105)
    case.box((0,.445,.379),(1.49,.146,.62),"tread",chamfer=.046)
    case.box((0,-.446,.379),(1.49,.146,.62),"tread",chamfer=.046)
    for x in (-.675,.675):
        case.box((x,0,.38),(.21,.90,.62),"oxide",chamfer=.064)
        case.beam((x,.5,.65),(x+.13,.50,.65),.079,"steel",sides=8)
        case.box((x,-.543,.36),(.143,.126,.41),"iron",chamfer=.035)
    case.box((0,0,.17),(1.31,.72,.078),"rubber",chamfer=.067)
    for x in (-.32,.32):
        case.box((x,0,.29),(.118,.70,.145),"steel",chamfer=.024)
        case.box((x,0,.36),(.07,.47,.030),"light",chamfer=.010)
    asset.piece("reward_case_body",case,bone=(rig,"case"))
    lid = Form()
    lid.box((0,0,.725),(1.52,1.01,.172),"tread",chamfer=.09)
    lid.box((0,-.488,.739),(1.30,.104,.132),"oxide",chamfer=.048)
    lid.box((0,0,.819),(.53,.278,.055),"iron",chamfer=.069)
    for x in (-.16,0,.16):
        lid.box((x,0,.855),(.073,.165,.028),"yellow",chamfer=.018,rotation=(0,0,.37))
    asset.piece("reward_case_lid",lid,bone=(rig,"lid"))
    latch = Form()
    latch.box((0,-.556,.601),(.243,.121,.24),"steel",chamfer=.045)
    latch.box((0,-.631,.619),(.116,.038,.042),"green",chamfer=.014)
    asset.piece("case_release_latch",latch,bone=(rig,"latch"))
    asset.socket("reward_origin",(0,0,.325),"reward_attachment",bone=(rig,"case"))
    asset.socket("case_interact",(0,-.644,.616),"interaction",bone=(rig,"latch"))
    asset.socket("hinge",(0,.48,.65),"pivot",normal=(1,0,0),bone=(rig,"lid"))
    asset.box("case",(0,0,.338),(1.60,1.06,.66))
    asset.box("lid",(0,0,.725),(1.52,1.01,.172),follows="lid")
    asset.animate(rig,"reward_open",31,{
        "latch":{0:Pose(),4:Pose(angles=(-12,0,0)),9:Pose(angles=(-55,0,0)),31:Pose(angles=(-52,0,0))},
        "lid":{0:Pose(),7:Pose(),14:Pose(angles=(-51,0,0)),24:Pose(angles=(-106,0,0)),
               28:Pose(angles=(-99,0,0)),31:Pose(angles=(-102,0,0))},
    },"sealed","open",events={"latch_release":6,"reward_reveal":20,"interact_reward":28})
    return asset.finish(rig)


def chamber_gate(out, contract):
    paint,_ = CONTRACTS[contract]
    asset = Asset(out,f"challenge_gate_{contract}","contract_chamber_gate",contract)
    rig = armature("contract_gate_rig",{
        "frame": ((0,0,0),(0,0,.3),None),
        "gate_L": ((.84,0,0),(.84,0,.4),"frame"),
        "gate_R": ((-.84,0,0),(-.84,0,.4),"frame"),
    })
    f = Form()
    for s in (-1,1):
        x = s*1.89
        f.panel(x,.02,1.84,.49,3.68,.69,"oxide",.098)
        f.panel(x,-.389,2.34,.27,2.12,.14,"iron",.086)
        f.panel(x,-.48,2.35,.11,1.77,.105,paint,.038)
        f.box((x,0,.14),(.66,.87,.28),"tread",chamfer=.085)
        asset.box(f"jamb_{s}",(x,.02,1.84),(.49,.69,3.68))
    f.panel(0,.02,3.46,4.21,.54,.68,"tread",.099)
    f.panel(0,-.366,3.48,1.25,.33,.111,"iron",.092)
    f.stripes(0,-.436,3.335,1.02,5)
    asset.piece("challenge_gate_frame",f,bone=(rig,"frame"))
    asset.box("lintel",(0,.02,3.46),(4.21,.68,.54))
    for side,s in (("L",1),("R",-1)):
        pane = Form()
        x = .82*s
        if contract == "containment_breach":
            border = [(.085,.06),(1.57,.06),(1.57,3.17),(.34,3.17),(.68,2.58),(.38,2.02),(.54,1.15),(.08,.82)]
            if s < 0:
                border = [(-xx,zz) for xx,zz in reversed(border)]
            pane.blade(border,.141,-.15,"iron")
            pane.panel(s*1.14,-.168,1.88,.73,2.1,.21,"tread",.19)
            for z in (1.34,1.71,2.09):
                pane.pipe([(s*.55,-.17,z),(s*.43,-.26,z+.15),(s*.23,-.27,z+.33)],.038,"steel",False)
        else:
            pane.panel(x,0,1.62,1.56,3.12,.31,"tread",.080)
            pane.panel(x,-.17,1.58,1.32,2.80,.18,"iron",.23)
            for z in (.42,2.66):
                pane.panel(x,-.278,z,1.19,.24,.13,"oxide",.069)
            for i in range(5):
                zz = 1.01+i*.25
                pane.beam((s*.27,-.291,zz),(s*1.41,-.291,zz+.32*s),.040,"steel",sides=6)
            pane.panel(.199*s,-.333,1.61,.081,.993,.060,paint,.024)
        asset.piece(f"gate_shutter_{side}",pane,bone=(rig,f"gate_{side}"))
        asset.box(f"shutter_{side}",(x,0,1.62),(1.56,.31,3.12),follows=f"gate_{side}")
    asset.socket("challenge_inside",(0,.63,0),"route_exit",normal=(0,1,0))
    asset.socket("challenge_outside",(0,-.63,0),"route_entry",normal=(0,-1,0))
    asset.socket("gate_warning",(0,-.455,3.47),"effect",normal=(0,-1,0))
    asset.record.update(contract=contract,portal_clearance_m=[3.28,3.20,.69],
                        route_policy="optional_chamber_only",replaces_required_route=False)
    shut = {f"gate_{side}":{0:Pose((s*1.58,0,0)),7:Pose((s*1.58,0,0)),
                            31:Pose(),35:Pose((s*.021,0,0)),38:Pose()}
            for side,s in (("L",1),("R",-1))}
    opened = {f"gate_{side}":{0:Pose(),4:Pose((s*.042,0,0)),
                              26:Pose((s*1.63,0,0)),33:Pose((s*1.58,0,0))}
              for side,s in (("L",1),("R",-1))}
    asset.animate(rig,"challenge_lockdown",38,shut,"open","locked",events={"warning":0,"barrier_seated":31})
    asset.animate(rig,"challenge_open",33,opened,"locked","open",events={"gate_clear":26})
    return asset.finish(rig)


def dressing(out, contract):
    paint,_ = CONTRACTS[contract]
    asset = Asset(out,f"contract_fixture_{contract}","contract_environment",contract)
    f = Form()
    if contract == "blood":
        f.shell((0,0,0),((0,.79),(.13,.79),(.29,.56),(.80,.48),(.92,.61)),"iron",sides=8)
        for i in range(4):
            a = i*tau/4
            f.beam((.51*cos(a),.51*sin(a),.30),(.66*cos(a),.66*sin(a),.79),.069,"oxide",sides=8)
        f.shell((0,0,0),((.92,.60),(.99,.61),(1.02,.54)),"steel",sides=8)
        f.shell((0,0,0),((1.02,.42),(1.045,.40)),paint,sides=8)
        size, marker = (1.52,1.52,1.05),(0,0,1.05)
    elif contract == "overload":
        f.box((0,0,.11),(1.06,.88,.22),"iron",chamfer=.098)
        f.box((0,0,.57),(.79,.65,.75),"oxide",chamfer=.086)
        for x in (-.33,.33):
            f.beam((x,0,.82),(x,0,1.74),.102,"steel",sides=10)
            for z in (.95,1.11,1.28,1.46,1.67):
                f.beam((x,0,z),(x,0,z+.055),.178,"ceramic",sides=10)
            f.beam((x,0,1.75),(x,0,1.86),.110,paint,sides=8)
        size, marker = (1.06,.88,1.86),(0,0,1.78)
    elif contract == "containment_breach":
        f.box((0,0,.085),(1.81,.89,.17),"tread",chamfer=.093)
        for x in (-.70,.70):
            f.box((x,0,.66),(.24,.33,1.08),"oxide",chamfer=.055)
            f.pipe([(x,0,1.16),(x,-.12,1.30),(x,-.31,1.35)],.066,"steel",False)
            f.beam((x,-.30,1.35),(x,-.55,1.32),.088,paint,sides=8)
        f.panel(0,-.20,.74,1.1,.68,.24,"iron",.12)
        f.stripes(0,-.369,.55,.99,5)
        size, marker = (1.81,.89,1.48),(0,-.34,.96)
    elif contract == "last_stand":
        f.box((0,0,.14),(1.43,.82,.28),"iron",chamfer=.095)
        f.panel(0,.019,.84,1.36,1.32,.64,"tread",.15)
        f.panel(0,-.341,1.16,.90,.33,.14,"rubber",.078)
        f.panel(0,-.433,1.16,.66,.09,.040,"red",.019)
        for s in (-1,1):
            f.beam((.34*s,-.411,.42),(-.34*s,-.411,.93),.046,"oxide",sides=8)
        f.pipe([(-.45,.30,.90),(-.57,.30,1.56),(-.21,.30,1.56)],.047,"steel",False)
        f.beam((.27,.28,1.49),(.43,.28,1.64),.045,paint,sides=6)
        size, marker = (1.43,.82,1.63),(0,-.47,1.16)
    elif contract == "unstable_gravity":
        f.box((0,0,.11),(1.27,1.25,.22),"tread",chamfer=.10)
        for s in (-1,1):
            f.pipe([(s*.48,.25,.19),(s*.60,.25,.89),(s*.36,.25,1.47)],.073,"steel",False)
        f.blade([(-.35,.76),(.03,.85),(.03,.65),(.43,1.13),(.03,1.62),(.03,1.41),(-.35,1.51)],
                .11,-.21,"iron")
        f.beam((-.31,-.24,1.13),(.31,-.24,1.13),.041,paint,sides=6)
        size, marker = (1.27,1.25,1.64),(0,-.29,1.13)
    else:
        f.box((0,0,.065),(1.92,.49,.13),"iron",chamfer=.077)
        for x in (-.82,.82):
            f.box((x,0,.59),(.23,.38,1.18),"oxide",chamfer=.066)
            f.panel(x,-.233,.74,.13,.66,.091,paint,.044)
        for s in (-1,1):
            f.beam((s*.76,0,.27),(-s*.76,0,.78),.037,"steel",sides=8)
        size, marker = (1.92,.49,1.18),(0,-.31,.55)
    asset.piece("challenge_fixture",f)
    asset.box("fixture",(0,0,size[2]/2),size)
    asset.socket("contract_indicator",marker,"effect",normal=(0,-1,0))
    asset.record.update(contract=contract,indicator_material=asset.materials[paint].name,
                        stage_origin=xyz((0,0,0)))
    return asset.finish()


def build(out):
    records = [terminal(out,name) for name in CONTRACTS if name != "blood"]
    records.extend(dressing(out,name) for name in CONTRACTS)
    records.extend(chamber_gate(out,name) for name in ("containment_breach","no_escape"))
    records.append(reward_case(out))
    return records
