"""Environment interaction kit for selective destruction and runtime-controlled machinery."""

from math import cos, pi, sin, tau

from kit import Form
from machinery import annulus, linear_keys, spin_keys
from production import Asset, xyz
from utils.rigging import Pose, armature


VESSELS = {
    "barrel": (.42, 1.18, 110, "red"),
    "pressure_tank": (.39, 1.72, 160, "yellow"),
    "chemical_cask": (.54, 1.34, 210, "oxide"),
}


def vessel_fragment(out, material):
    asset = Asset(out,"rupture_fragment_"+material,"explosive_container","detached")
    form = Form()
    form.blade([(-.39,-.24),(.08,-.36),(.31,-.17),(.28,.35),(-.16,.20)],.06,-.055,material)
    form.beam((-.22,-.05,-.21),(.28,-.12,.19),.028,"steel",sides=6)
    asset.piece("rupture_shell_shard",form)
    asset.box("shell_shard",(0,0,0),(.63,.17,.54))
    asset.record.update(mass_kg=7.5,center_of_mass=[0,0,0])
    return asset.finish()


def vessel(out, kind, state):
    radius,h,mass,coat = VESSELS[kind]
    asset = Asset(out,f"reactive_{kind}_{state}","explosive_container",state)
    exterior = Form()
    if state != "ruptured":
        profile = ((.05,radius*.82),(.12,radius),(.22,radius),(.34,radius*.93),
                   (h-.30,radius*.93),(h-.16,radius),(h-.083,radius),(h-.02,radius*.78))
        if kind == "pressure_tank":
            profile = ((.11,radius*.64),(.23,radius*.91),(.34,radius),
                       (h-.34,radius),(h-.20,radius*.90),(h-.091,radius*.58),(h-.04,.12))
        exterior.shell((0,0,0),profile,coat,sides=16 if kind != "chemical_cask" else 8)
        for z in (.18,h-.21):
            exterior.beam((0,0,z-.034),(0,0,z+.034),radius*1.028,"steel",sides=16 if kind!="chemical_cask" else 8)
    else:
        for i in range(12):
            a,b = i*tau/12,(i+1)*tau/12
            if (i+2)%7 <= 1:
                continue
            high = .24 + .12*((i*13)%5)
            form = [(r*cos(t),r*sin(t),z) for z in (.09,high) for r,t in
                    ((radius*.84,a),(radius,a),(radius,b),(radius*.84,b))]
            form[5] = (form[5][0],form[5][1],high+.09)
            form[6] = (form[6][0]+.08,form[6][1],high+.21)
            exterior._add(form,[(0,3,2,1),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)],coat)
            exterior._add(form,[(4,5,6,7)],"steel")
    exterior.beam((0,0,0),(0,0,.12),radius*1.01,"iron",sides=16)
    if state != "ruptured":
        for x in (-radius*.72,radius*.72):
            if kind == "chemical_cask":
                exterior.box((x,0,h*.56),(.10,1.01,h*.89),"tread",chamfer=.051)
            exterior.box((x*.77,0,.051),(.15,.67,.103),"iron",chamfer=.028)
        if kind == "pressure_tank":
            exterior.pipe([(0,0,h-.097),(0,0,h+.035),(0,-.17,h+.035)],.048,"steel",False)
            exterior.beam((-.108,0,h+.045),(.108,0,h+.045),.051,"red",sides=8)
        else:
            for x in (-.18,.18):
                exterior.beam((x,0,h-.02),(x,0,h+.015),.078,"iron",sides=6)
                exterior.beam((x,0,h+.015),(x,0,h+.04),.049,"steel",sides=6)
        exterior.panel(0,-radius-.008,h*.58,.46,.44,.052,"rubber",.073)
        exterior.blade([(-.167,h*.58-.133),(.167,h*.58-.133),(0,h*.58+.17)],
                       -radius-.04,-radius-.058,"yellow")
        exterior.box((0,-radius-.071,h*.59),(.039,.016,.117),"iron",chamfer=.009)
        exterior.box((0,-radius-.071,h*.59-.084),(.040,.015,.032),"iron",chamfer=.006)
    asset.piece("container_shell",exterior)
    if state in ("damaged","ruptured"):
        detail = Form()
        for i in range(5):
            x,y=(i%3-1)*.093,-radius-.026-((i*7)%3)*.04
            z=h*.53-i*.047 if state == "damaged" else .02+i%2*.015
            detail.beam((x-.049,y,z+.032),(x+.055,y-.013,z-.023),.019,
                        "steel" if state=="damaged" else "oxide",sides=5)
        if state == "damaged":
            detail.panel(.12,-radius-.078,h*.39,.079,.23,.039,"hot",.021)
            detail.panel(.105,-radius-.079,h*.29,.032,.095,.021,"hot",.012)
        asset.piece("rupture_detail",detail)
    asset.box("container",(0,0,h/2 if state!="ruptured" else .24),
              (radius*1.88,radius*1.88,h if state!="ruptured" else .48))
    asset.socket("explosion_origin",(0,0,h*.52 if state!="ruptured" else .16),"effect")
    asset.socket("leak_origin",(.12,-radius-.079,h*.37),"effect",normal=(0,-1,0))
    asset.socket("fragment_center",(0,0,h*.37),"debris_source")
    asset.record.update(mass_kg=mass if state!="ruptured" else round(mass*.42),
                        center_of_mass=xyz((0,0,h*.48 if state!="ruptured" else .18)),
                        detached=[f"rupture_fragment_{coat}"],
                        material_states={"normal":"unlit", "leak":"light", "critical":"hot",
                                         "imminent":"hot_pulse","destroyed":"unlit"},
                        warning_beacon="reactive_warning_beacon", blast_radius_runtime=True)
    return asset.finish()


def warning_beacon(out):
    asset = Asset(out, "reactive_warning_beacon", "explosive_container", "warning")
    form = Form()
    annulus(form, (0, 0, 0), .054, .094, .032, "hot", sides=10)
    form.beam((0,-.025,0), (0,-.047,0), .037, "yellow", sides=8)
    asset.piece("warning_emitter", form)
    asset.record.update(presentation_only=True, pulse_hz=dict(critical=2, imminent=7))
    return asset.finish()


def suspension(out, kind, wreck=False):
    asset = Asset(out,f"suspended_{kind}_{'wreck' if wreck else 'rig'}","suspended_machinery",
                  "impact_aftermath" if wreck else "suspended")
    h = 2.62 if kind == "reactor" else 2.30
    mass = {"cargo": 920,"reactor": 1170,"counterweight": 1480}[kind]
    body = Form()
    body_z = .13 if wreck else 1.80
    if kind == "cargo":
        body.box((0,0,body_z+.56),(2.10,1.18,1.12),"tread",chamfer=.098)
        for x in (-.93,.93):
            body.box((x,0,body_z+.57),(.22,1.27,1.18),"oxide",chamfer=.051)
        for x in (-.67,-.34,0,.34,.67):
            body.box((x,-.609,body_z+.56),(.10,.116,.93),"steel",chamfer=.038)
        body.panel(0,-.693,body_z+.64,.40,.242,.075,"iron",.062)
        body.box((0,-.739,body_z+.68),(.27,.032,.042),"yellow",chamfer=.016)
        width,depth,height = 2.14,1.28,1.18
    elif kind == "reactor":
        body.shell((0,0,body_z),((0,.53),(.17,.72),(.39,.79),(.87,.79),(1.15,.58)),"oxide",sides=12)
        for z in (.20,.93):
            body.beam((0,0,body_z+z),(0,0,body_z+z+.11),.83,"steel",sides=12)
        for i in range(8):
            a = tau*i/8
            body.box((.803*cos(a),.803*sin(a),body_z+.63),(.21,.16,.46),"cyan",chamfer=.049,
                     rotation=(0,0,a+pi/2))
        body.beam((0,0,body_z+1.10),(0,0,body_z+1.32),.39,"iron",sides=8)
        width,depth,height = 1.66,1.66,1.32
    else:
        body.box((0,0,body_z+.39),(1.76,.79,.78),"basalt",chamfer=.13)
        for x in (-.64,.64):
            body.box((x,0,body_z+.40),(.27,.98,.80),"steel",chamfer=.079)
            body.beam((x,-.51,body_z+.39),(x,-.64,body_z+.39),.159,"oxide",sides=8)
        body.stripes(0,-.42,body_z+.13,1.12,5)
        width,depth,height = 1.77,1.11,.80
    if wreck:
        damage = Form()
        for i in range(4):
            x = (i-1.5)*.32
            damage.blade([(x-.16,.015),(x+.15,.019),(x+.068,.151),(x-.12,.238)],-.49,-.73,"oxide")
        asset.piece("payload_impact_scrap",damage)
        asset.piece("payload_wreck",body)
        asset.box("wreck",(0,0,body_z+height/2),(width,depth,height))
        asset.record.update(mass_kg=mass,center_of_mass=xyz((0,0,body_z+height*.40)))
        return asset.finish()
    origin = (0,0,h+1.77)
    joint = (0,0,body_z+height*.84)
    rig = armature(f"suspension_{kind}_rig",{
        "ceiling": (origin,(0,0,origin[2]+.18),None),
        "cable_pivot": (origin,(0,0,origin[2]-.30),"ceiling"),
        "payload": (joint,(0,0,joint[2]-.32),"cable_pivot"),
    })
    asset.piece("payload",body,origin=joint,bone=(rig,"payload"))
    mount = Form()
    mount.box((0,0,origin[2]+.027),(1.29,.68,.32),"tread",chamfer=.098)
    mount.beam((-.36,0,origin[2]-.12),(.36,0,origin[2]-.12),.17,"steel",sides=10)
    asset.piece("crane_head",mount,bone=(rig,"ceiling"))
    cables = Form()
    for sign in (-1,1):
        top = (sign*.15,0,origin[2]-.12)
        mid = (sign*.15,0,joint[2]+.46)
        end = (sign*width*.34,0,body_z+height-.014)
        cables.pipe([top,mid,end],.029,"steel",False)
        cables.beam((mid[0],0,mid[2]+.23),mid,.061,"oxide",sides=8)
        cables.beam((end[0],-.19,end[2]),(end[0],.19,end[2]),.072,"iron",sides=8)
    asset.piece("release_cables",cables,bone=(rig,"cable_pivot"))
    asset.socket("ceiling_mount",origin,"structural_support",normal=(0,0,1),bone=(rig,"ceiling"))
    asset.socket("release_pivot",joint,"release",bone=(rig,"payload"))
    asset.socket("impact_origin",(0,0,body_z),"impact",normal=(0,0,-1),bone=(rig,"payload"))
    asset.box("payload",(0,0,body_z+height*.50),(width,depth,height),follows="payload")
    asset.box("crane_head",origin,(1.29,.68,.32),follows="ceiling")
    asset.record.update(mass_kg=mass,center_of_mass=xyz((0,0,body_z+height*.41)),
                        aftermath=f"suspended_{kind}_wreck",detached=["suspension_severed_cable"],
                        physics_release_node="payload",
                        hide_on_release=["release_cables"],support_invalidation="release_ceiling_mount")
    asset.animate(rig,"suspension_idle",84,{"cable_pivot":{0:Pose(),21:Pose(angles=(2,4,0)),
                                                      42:Pose(),63:Pose(angles=(-2,-4,0)),84:Pose()}},
                  "suspended","suspended",loop=True)
    asset.animate(rig,"cable_damage",33,{"cable_pivot":{4:Pose(angles=(2,-7,0)),12:Pose(angles=(4,10,0)),
                                                          21:Pose(angles=(-3,5,0)),33:Pose(angles=(0,4,0))}},
                  "suspended","unstable",events={"support_damage":4,"warning":12})
    asset.animate(rig,"release",18,{"cable_pivot":{0:Pose(angles=(0,4,0)),6:Pose(angles=(-1,7,0)),
                                                     12:Pose(angles=(1,4,0)),18:Pose(angles=(1,4,0))},
                                    "payload":{6:Pose(angles=(0,-4,0)),18:Pose(angles=(0,0,0))}},
                  "unstable","physics_release",events={"cable_failure":9,"detach":10},
                  root_motion="runtime_payload_after_detach")
    return asset.finish(rig)


def conduit(out, broken=False):
    asset = Asset(out,f"power_conduit_{'broken' if broken else 'switchable'}","electrical_conduit",
                  "destroyed" if broken else "inactive")
    rig = armature("conduit_panel_rig", {
        "frame": ((0,0,0),(0,0,.36),None),
        "breaker": ((-.44,-.35,1.29),(-.44,-.35,1.67),"frame"),
        "warning": ((.39,-.364,1.78),(.39,-.364,2.03),"frame"),
    })
    f = Form()
    f.panel(0,.03,1.45,2.30,2.06,.25,"tread",.19)
    f.panel(.14,-.12,1.53,1.84,1.54,.25,"iron",.17)
    f.panel(.14,-.261,1.52,1.49,1.24,.10,"oxide",.14)
    for x in (-.92,.93):
        f.beam((x,-.315,.70),(x,-.358,.70),.069,"steel",sides=6)
        f.beam((x,-.315,2.23),(x,-.358,2.23),.069,"steel",sides=6)
    for i in range(3):
        x = .12+i*.23
        z = .965-i*.035
        f.pipe([(x,-.144,2.41),(x,-.296,2.29),(x,-.296,1.98)],.044,"steel",False)
        f.pipe([(x,-.276,1.09),(x,-.334,z),(x-.84,-.302,.77),
                (x-.95,-.302,.14)],.047,"oxide",False)
        for zz in (1.10,1.925):
            f.beam((x,-.32,zz-.049),(x,-.32,zz+.049),.078,"ceramic",sides=10)
        z1 = 1.30-i*.045
        f.pipe([(x,-.34,1.105),(x-.069,-.43,z1),(x-.047,-.45,z1+.22)],.025,"oxide",False)
        f.beam((x-.047,-.45,z1+.22),(x-.09,-.50,z1+.278),.018,"steel",sides=6)
    asset.piece("junction_boxes_and_cable_runs",f,bone=(rig,"frame"))
    panel = Form()
    if broken:
        panel.blade([(-.69,1.09),(-.16,1.14),(-.28,1.39),(-.15,1.67),(-.69,1.86)],
                    -.21,-.366,"tread")
    else:
        panel.panel(-.44,-.340,1.61,.43,.84,.112,"tread",.086)
        panel.box((-.44,-.421,1.55),(.233,.086,.147),"yellow",chamfer=.040)
    asset.piece("breaker_cover",panel,bone=(rig,"breaker"))
    w = Form()
    w.panel(.40,-.392,1.86,.70,.20,.067,"iron",.044)
    for x in (.196,.396,.596):
        w.box((x,-.435,1.866),(.119,.053,.083),"hot" if broken else "cyan",chamfer=.025)
    asset.piece("breaker_status_lamps",w,bone=(rig,"warning"))
    asset.box("junction",(0,.03,1.45),(2.30,.58,2.06))
    asset.box("arc_contact",(.38,-.48,1.48),(1.27,.86,.95),role="hazard",create_mesh=False)
    asset.socket("arc_anode",(.06,-.495,1.575),"effect",normal=(0,-1,0))
    asset.socket("arc_cathode",(.53,-.495,1.483),"effect",normal=(0,-1,0))
    asset.socket("floor_conductor",(-.49,-.34,.11),"electrical_contact")
    asset.socket("breaker_control",(-.44,-.455,1.55),"interaction",bone=(rig,"breaker"))
    asset.record.update(hazard_states=["discharging","overload"],effects=["electrical_arc_strip"],
                        indicator=dict(inactive="hidden",powered="steady",charging="ramp",discharging="flash",
                                       overload="strobe",destroyed="hidden"))
    if not broken:
        for name,frames,entry,exit,keys,events,loop in (
            ("energize",16,"inactive","powered",[(0,.1),(9,.28),(16,1)],{"indicator_on":12},False),
            ("charge",24,"powered","charged",[(0,1),(10,.75),(16,1.21),(24,1.4)],{"warning":3},False),
            ("discharge",16,"charged","powered",[(0,1.4),(3,1.6),(7,.33),(12,1.13),(16,1)],
             {"arc_on":3,"arc_off":9},False),
            ("overload",20,"powered","powered",[(0,1),(4,.23),(8,1.47),(12,.2),(16,1.47),(20,1)],
             {"warning":2,"arc_on":8,"arc_off":17},True),
            ("breaker_failure",22,"powered","destroyed",[(0,1),(5,1.5),(11,.13),(22,.10)],
             {"breaker_release":4,"arc_off":11},False),
        ):
            motion = {"warning":{frame:Pose(scale=scale) for frame,scale in keys}}
            if name == "breaker_failure":
                motion["breaker"] = {0:Pose(),4:Pose(angles=(-5,0,0)),9:Pose(angles=(39,0,0)),
                                     22:Pose(angles=(57,0,0))}
            asset.animate(rig,name,frames,motion,entry,exit,events=events,loop=loop)
    return asset.finish(rig)


def effect(out, kind):
    asset = Asset(out,kind,"mesh_effect","reference")
    f = Form()
    if kind == "electrical_arc_strip":
        points = [(0,0,0),(.11,.022,.101),(.21,-.074,-.025),(.30,-.20,.038),
                  (.45,-.072,-.072),(.56,-.022,-.12),(.68,.005,0)]
        f.pipe(points,.012,"white",False)
        f.pipe([points[1],(.17,-.08,.127),(.30,-.07,.14),(.43,-.18,.071)],.006,"cyan",False)
        f.pipe([points[4],(.57,-.08,-.18),(.69,.03,-.14)],.007,"cyan",False)
        asset.socket("arc_start",points[0],"effect")
        asset.socket("arc_end",points[-1],"effect")
    else:
        for i in range(12):
            a = i*tau/12
            p = ((.37*cos(a),.37*sin(a),.012),(.51*cos(a+.096),.51*sin(a+.096),.053),
                 (.77*cos(a+.025),.77*sin(a+.025),.016))
            f._add(p,[(0,1,2)],"light" if i%3 else "hot")
        asset.socket("effect_origin",(0,0,0),"effect")
    asset.piece(kind,f)
    asset.record["gameplay_collision"] = False
    return asset.finish()


def press(out, failed=False):
    asset = Asset(out,"forge_press_failed" if failed else "forge_press_operable","industrial_press",
                  "failure" if failed else "idle")
    rig = armature("forge_press_rig",{
        "frame": ((0,0,0),(0,0,.36),None),
        "ram": ((0,0,2.72),(0,0,2.35),"frame"),
        "warning": ((0,-.67,3.07),(0,-.67,3.39),"frame"),
    })
    f = Form()
    f.box((0,0,.15),(2.98,1.89,.30),"tread",chamfer=.14)
    f.box((0,0,.34),(2.12,1.61,.16),"steel",chamfer=.064)
    f.box((0,.45,3.30),(2.98,.94,.70),"iron",chamfer=.16)
    f.panel(0,-.33,3.27,3.00,.65,.61,"oxide",.16)
    f.stripes(0,-.66,3.08,1.50,7)
    for x in (-1.28,1.28):
        f.box((x,.01,1.71),(.37,1.74,3.20),"oxide",chamfer=.08)
        f.box((x,-.863,1.84),(.240,.17,2.49),"iron",chamfer=.055)
        f.beam((x*.866,-.47,.38),(x*.866,-.47,2.94),.059,"steel",sides=10)
        f.beam((x*.866,.43,.38),(x*.866,.43,2.94),.059,"steel",sides=10)
        f.beam((x*.53,0,2.95),(x*.53,0,5.03),.254,"tread",sides=12)
        f.beam((x*.53,0,4.83),(x*.53,0,5.05),.327,"steel",sides=12)
        f.pipe([(x*.51,.12,4.91),(x*.51,.39,4.94),(x*.95,.39,4.94),
                (x*.98,.50,3.21)],.052,"oxide",False)
    f.panel(1.57,-.64,1.29,.34,.58,.245,"iron",.062)
    f.panel(1.57,-.782,1.47,.16,.085,.071,"glass",.028)
    f.beam((1.57,-.76,1.20),(1.57,-.827,1.20),.061,"red",sides=8)
    asset.piece("press_frame",f,bone=(rig,"frame"))
    die = Form()
    die.box((0,0,2.62),(2.12,1.38,.255),"tread",chamfer=.085)
    die.box((0,0,2.434),(1.96,1.28,.144),"steel",chamfer=.050)
    for x in (-.68,.68):
        die.beam((x,0,2.72),(x,0,4.94),.112,"steel",sides=12)
        die.beam((x,-.621,2.62),(x,-.718,2.62),.072,"oxide",sides=8)
    for x in (-.77,-.51,-.25,0,.25,.51,.77):
        die.box((x,-.704,2.626),(.118,.056,.113),"yellow",chamfer=.025,rotation=(0,.39,0))
    asset.piece("crushing_die_and_pistons",die,bone=(rig,"ram"))
    lamp = Form()
    for x in (-.93,.93):
        lamp.panel(x,-.725,3.25,.19,.194,.118,"hot",.052)
    asset.piece("press_warning",lamp,bone=(rig,"warning"))
    for x in (-1.28,1.28):
        asset.box(f"column_{x:+g}",(x,.01,1.71),(.37,1.74,3.20))
    asset.box("plinth",(0,0,.20),(2.98,1.89,.40))
    asset.box("head",(0,0,3.35),(2.98,1.27,.74))
    asset.box("die",(0,0,2.51),(2.12,1.38,.36),follows="ram")
    asset.box("crushing_volume",(0,0,1.40),(1.94,1.26,1.96),role="hazard",create_mesh=False)
    asset.socket("ram_impact",(0,0,2.362),"contact",normal=(0,0,-1),bone=(rig,"ram"))
    asset.socket("press_bed",(0,0,.42),"contact",normal=(0,0,1))
    asset.socket("press_control",(1.57,-.827,1.20),"interaction",normal=(0,-1,0))
    asset.socket("warning_origin",(0,-.746,3.25),"effect",bone=(rig,"warning"))
    asset.record.update(stroke_m=1.942,axis=[0,-1,0], moving_joint="ram",
                        collider_sync="evaluated animated joint or gameplay actuator")
    shallow, bottom = Pose((0,0,-.07)),Pose((0,0,-1.942))
    if not failed:
        asset.animate(rig,"press_idle",24,{"warning":{12:Pose(scale=.96)}},"idle","idle",loop=True)
        asset.animate(rig,"press_cycle",70,{
            "ram":{0:Pose(),23:Pose(),28:shallow,33:Pose((0,0,-1.22)),36:bottom,44:bottom,
                   51:Pose((0,0,-1.78)),62:Pose((0,0,-.40)),70:Pose()},
            "warning":{0:Pose(scale=.8),5:Pose(scale=1.3),11:Pose(scale=.9),17:Pose(scale=1.3),
                       23:Pose(scale=.9),29:Pose(scale=1.23),45:Pose(scale=1.20),70:Pose(scale=.8)},
        }, "idle","idle",events={"telegraph":5,"descent":27,"impact":36,"hold_end":44,"retracted":70},
          interruptible=((0,22),(54,70)))
    asset.animate(rig,"press_jam",27,{
        "ram":{0:shallow,6:Pose((0,0,-.76)),9:Pose((0,0,-.77),(0,2.6,0)),
               13:Pose((0,0,-.77),(0,-1.1,0)),27:Pose((0,0,-.79),(0,2.1,0))},
        "warning":{3:Pose(scale=1.3),8:Pose(scale=.67),12:Pose(scale=1.4),27:Pose(scale=.65)},
    },"activating","jammed",events={"warning":3,"jam":9,"failure_sparks":12})
    return asset.finish(rig)


def secret_partition(out, state):
    asset = Asset(out,f"maintenance_partition_{state}","breakable_wall",state)
    jambs = Form()
    for x in (-1.88,1.88):
        jambs.panel(x,.095,1.63,.54,3.25,.93,"basalt",.099)
        jambs.panel(x,-.472,1.62,.28,3.14,.273,"oxide",.074)
        for z in (.34,2.96):
            jambs.beam((x,-.641,z),(x,-.695,z),.068,"steel",sides=6)
        jambs.panel(x,-.625,2.40,.089,.147,.095,"light",.031)
        asset.box(f"jamb_{x:+g}",(x,.09,1.60),(.54,.93,3.20))
    jambs.panel(0,.092,3.20,4.23,.48,.93,"tread",.092)
    jambs.box((0,0,.075),(3.39,.84,.15),"steel",chamfer=.091)
    asset.box("lintel",(0,.09,3.2),(4.23,.93,.48))
    asset.box("sill",(0,0,.075),(3.39,.84,.15))
    asset.piece("permanent_opening_frame",jambs)

    if state != "open":
        profiles = (
            [(-1.60,.15),(-.68,.15),(-.17,1.48),(-.44,2.95),(-1.60,2.95)],
            [(-.68,.15),(.63,.15),(.34,1.11),(-.17,1.48)],
            [(-.17,1.48),(.34,1.11),(1.60,1.91),(1.60,2.95),(-.44,2.95)],
            [(.63,.15),(1.60,.15),(1.60,1.91),(.34,1.11)],
        )
        for i,outline in enumerate(profiles):
            if state == "fractured" and i in (1,3):
                continue
            form = Form()
            center = (sum(p[0] for p in outline)/len(outline), sum(p[1] for p in outline)/len(outline))
            inset = 1 if state == "sealed" else .983 if state == "cracked" else .932
            outline = [(center[0]+(x-center[0])*inset,center[1]+(z-center[1])*inset) for x,z in outline]
            form.blade(outline,.29,-.267,"iron")
            for z in (.33,2.77):
                for x in (-1.27,1.27):
                    if not ((i == 0 and x < 0) or (i == 3 and x > 0 and z < 1) or
                            (i == 2 and x > 0 and z > 1)):
                        continue
                    form.beam((x,-.272,z),(x,-.303,z),.051,"steel",sides=6)
            asset.piece(f"partition_plate_{i}",form)
        if state != "fractured":
            facing = Form()
            for x in (-.81,.82):
                facing.panel(x,-.303,1.55,1.545,2.63,.071,"tread",.139)
                if state == "cracked":
                    notch = -1 if x < 0 else 1
                    facing.pipe([(x,-.345,.40),(x+.24*notch,-.35,.81),(x+.05*notch,-.35,1.27),
                                 (x+.57*notch,-.352,1.94)],.013,"inclusion",False)
            for i in range(4):
                z = .35+i*.17
                facing.box((1.40,-.36,z),(.13,.037,.041),"oxide",chamfer=.009)
            asset.piece("concealing_panels",facing)
            asset.box("breakable_fill",(0,.01,1.55),(3.24,.62,2.80))
        else:
            asset.box("left_remnant",(-1.13,.01,1.55),(.94,.55,2.80))
            asset.box("high_remnant",(.70,.02,2.43),(1.79,.54,1.06))
    else:
        remnants = Form()
        remnants.blade([(-1.57,.16),(-.81,.15),(-1.24,.43),(-1.55,.65)],.36,-.38,"oxide")
        remnants.blade([(1.15,.15),(1.61,.16),(1.58,.49),(1.43,.40)],.37,-.40,"oxide")
        asset.piece("ground_level_scrap",remnants)
        asset.box("left_scrap",(-1.41,.01,.281),(.42,.54,.31))
        asset.box("right_scrap",(1.50,.01,.246),(.27,.54,.2))
    asset.socket("secret_out",(0,.62,.15),"route_exit",normal=(0,1,0))
    asset.socket("secret_in",(0,-.62,.15),"route_entry",normal=(0,-1,0))
    asset.socket("break_origin",(.04,-.34,1.36),"damage_region",normal=(0,-1,0))
    asset.record.update(revealed_connection="maintenance_vault_optional",
                        route_enabled=state=="open",clearance_m=[2.44,2.68,.93],
                        detached=["maintenance_partition_panel_fragment"])
    return asset.finish()


def partition_fragment(out):
    asset = Asset(out,"maintenance_partition_panel_fragment","breakable_wall","detached")
    f = Form()
    outline = [(-.54,-.28),(-.18,-.37),(.46,-.24),(.57,.16),(.28,.33),(-.37,.32)]
    f.blade(outline,.152,-.121,"iron")
    f.blade([(.89*x,.89*z) for x,z in outline],-.122,-.154,"tread")
    for x,z in ((-.26,.18),(.32,-.17)):
        f.beam((x,-.154,z),(x,-.193,z),.045,"steel",sides=6)
    asset.piece("detached_partition_skin",f)
    asset.box("fragment",(0,0,0),(.95,.31,.59))
    asset.record.update(mass_kg=63,center_of_mass=[0,0,0])
    return asset.finish()


def gravity(out, broken=False):
    asset = Asset(out,f"gravity_inverter_{'failed' if broken else 'operable'}","gravity_generator",
                  "failed" if broken else "inactive")
    center = (0,0,2.10)
    rig = armature("gravity_inverter_rig",{
        "frame": ((0,0,0),(0,0,.39),None),
        "azimuth": (center,(0,0,2.55),"frame"),
        "rotor": (center,(0,.42,2.10),"azimuth"),
        "field_light": (center,(0,-.35,2.10),"frame"),
    })
    f = Form()
    f.box((0,0,.16),(2.52,2.40,.32),"tread",chamfer=.16)
    f.shell((0,0,0),((.27,.94),(.48,.94),(.58,.76),(.78,.76)),"oxide",sides=12)
    f.shell((0,0,0),((.61,.77),(.73,.77),(.82,.58)),"steel",sides=12)
    for s in (-1,1):
        f.box((s*.99,.08,.69),(.44,.73,.79),"iron",chamfer=.075)
        f.pipe([(s*.99,.08,.77),(s*1.37,.08,1.08),(s*1.39,.08,2.02),
                (s*1.16,.08,2.36)],.124,"oxide")
        f.beam((s*1.37,.08,2.03),(s*.98,.08,2.03),.22,"tread",sides=10)
    f.panel(0,-1.11,.61,.54,.38,.26,"iron",.097)
    f.panel(0,-1.265,.65,.32,.115,.072,"glass",.037)
    asset.piece("inverter_supports",f,bone=(rig,"frame"))
    outer,inner = Form(),Form()
    annulus(outer,(0,0,2.10),.88,1.12,.22,"tread",sides=20)
    annulus(outer,(0,-.125,2.10),.916,1.025,.06,"oxide",sides=20)
    annulus(inner,(0,0,2.10),.53,.79,.30,"steel" if not broken else "oxide",sides=16)
    annulus(inner,(0,-.175,2.10),.561,.663,.057,"iron",sides=16)
    for i in range(12):
        a = tau*i/12
        x,z = .978*cos(a),2.10+.978*sin(a)
        outer.box((x,-.168,z),(.103,.071,.106),"yellow" if i%3==1 else "steel",
                  chamfer=.019,rotation=(0,-a,0))
        if i%2==0:
            x,z = .62*cos(a),2.10+.62*sin(a)
            inner.beam((x,-.211,z),(x*.96,-.276,2.10+(z-2.10)*.96),.054,
                       "violet" if not broken else "hot",sides=8)
    asset.piece("azimuth_gimbal",outer,bone=(rig,"azimuth"))
    asset.piece("energy_rotor",inner,bone=(rig,"rotor"))
    core = Form()
    core.shell(center,((-.36,.05),(-.23,.23),(-.045,.32),(.17,.30),(.32,.13),(.37,.028)),
               "violet" if not broken else "hot",sides=8)
    for i in range(3):
        a = tau*i/3
        core.beam((.19*cos(a),.19*sin(a),1.82),(.31*cos(a),.31*sin(a),2.15),.025,"steel",sides=6)
    asset.piece("emissive_core",core,bone=(rig,"field_light"))
    asset.box("generator_base",(0,0,.31),(2.52,2.40,.63))
    for s in (-1,1):
        asset.box(f"yoke_{s}",(s*1.32,.08,1.50),(.34,.47,1.68))
    asset.box("ring_guard_envelope",center,(2.21,.55,2.23),follows="azimuth")
    asset.box("gravity_field_reference",(0,0,1.55),(10.0,10.0,3.10),role="hazard",create_mesh=False)
    asset.socket("field_origin",center,"field_emitter",bone=(rig,"frame"))
    asset.socket("ring_axis",center,"pivot",normal=(0,-1,0),bone=(rig,"rotor"))
    asset.socket("console",(0,-1.292,.651),"interaction",normal=(0,-1,0))
    asset.socket("field_direction",(0,-.39,2.10),"direction_reference",normal=(0,-1,0),bone=(rig,"azimuth"))
    asset.record.update(field_modes=["low","high","directional"],field_volume="COL_gravity_field_reference",
                        visual_power_node="emissive_core",world_gravity_owned_by_runtime=True)
    if not broken:
        asset.animate(rig,"inverter_charge",40,{
            "field_light":{0:Pose(scale=.14),11:Pose(scale=.34),26:Pose(scale=.77),40:Pose()},
            "azimuth":{0:Pose(angles=(0,0,-12)),30:Pose(angles=(0,0,19)),40:Pose(angles=(0,0,14))},
            "rotor":spin_keys(40,2,lambda t:t*t),
        },"inactive","charged",events={"telegraph":7,"field_ready":40})
        asset.animate(rig,"inverter_activate",22,{
            "field_light":{5:Pose(scale=1.24),13:Pose(scale=.91),22:Pose()},
            "azimuth":{0:Pose(angles=(0,0,14)),10:Pose(angles=(0,0,-7)),22:Pose()},
            "rotor":spin_keys(22,2,lambda t:t),
        },"charged","active",events={"field_on":5})
        steady = asset.animate(rig,"inverter_stable",48,{
            "field_light":{0:Pose(),24:Pose(scale=1.09),48:Pose()},
            "rotor":spin_keys(48,3,lambda t:t),
        },"active","active",loop=True)
        linear_keys(steady)
        asset.animate(rig,"inverter_overload",34,{
            "field_light":{4:Pose(scale=1.30),8:Pose(scale=.81),14:Pose(scale=1.33),22:Pose(scale=.64),
                           28:Pose(scale=1.43),34:Pose(scale=1.06)},
            "azimuth":{7:Pose(angles=(3,0,-18)),19:Pose(angles=(-3,0,24)),34:Pose(angles=(3,0,-29))},
            "rotor":spin_keys(34,5,lambda t:t),
        },"active","overload",events={"telegraph":4,"overload":14})
        asset.animate(rig,"inverter_shutdown",30,{
            "field_light":{0:Pose(),16:Pose(scale=.6),30:Pose(scale=.14)},
            "rotor":spin_keys(30,1.3,lambda t:1-(1-t)**2),
        },"active","inactive",events={"field_off":16})
    asset.animate(rig,"inverter_failure",25,{
        "field_light":{0:Pose(scale=1.06),4:Pose(scale=1.36),9:Pose(scale=.42),25:Pose(scale=.09)},
        "azimuth":{0:Pose(angles=(3,0,-29)),8:Pose(angles=(-7,0,31)),
                   14:Pose(angles=(9,0,-11)),25:Pose(angles=(13,0,-8))},
    },"overload","failed",events={"field_cut":8,"core_sparks":9,"gimbal_jam":14})
    return asset.finish(rig)


def build(out):
    records = [vessel(out,kind,state) for kind in VESSELS for state in ("normal","damaged","ruptured")]
    records.append(warning_beacon(out))
    records.extend(vessel_fragment(out,style) for _,_,_,style in VESSELS.values())
    records.extend(suspension(out,kind,wreck) for kind in ("cargo","reactor","counterweight") for wreck in (False,True))
    records.extend(conduit(out,broken) for broken in (False, True))
    records.extend(secret_partition(out,state) for state in ("sealed","cracked","fractured","open"))
    records.append(partition_fragment(out))
    records.extend(press(out,failed) for failed in (False,True))
    records.extend(gravity(out,failed) for failed in (False,True))
    records.extend(effect(out,kind) for kind in ("electrical_arc_strip","pressure_burst_ground_flash"))
    return records
