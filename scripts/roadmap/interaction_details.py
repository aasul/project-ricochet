"""Detachable parts and contact surfaces used by the environmental kits."""

from arenas import reset
from environment_review import pedestal
from kit import Form
from production import Asset, xyz
from review import append_visual, save_review, studio
from structures import fracture_form


def conductive_floor(out,active):
    asset=Asset(out,f"conduit_floor_{'powered' if active else 'inactive'}","electrical_conduit",
                "powered" if active else "inactive")
    base=Form()
    base.box((0,0,-.14),(2.8,2.4,.28),"iron",chamfer=.14)
    for y in (-1.026,1.026):
        base.box((0,y,-.01),(2.69,.29,.15),"tread",chamfer=.067)
        for x in (-1.17,1.17):
            base.beam((x,y,.07),(x,y,.096),.071,"steel",sides=6)
    for s in (-1,1):
        base.box((s*1.31,0,-.003),(.15,2.02,.125),"oxide",chamfer=.052)
        base.box((s*1.31,0,.065),(.091,1.31,.044),"cyan" if active else "rubber",chamfer=.013)
    for col in range(10):
        x=(col-4.5)*.230
        base.box((x,0,-.02),(.136,1.80,.121),"steel",chamfer=.021)
        if col%2==0:
            for y in (-.57,.57):
                base.box((x,y,.050),(.12,.29,.026),"cyan" if active else "oxide",chamfer=.014)
    asset.piece("isolated_bus_floor",base)
    asset.box("grade",(0,0,-.08),(2.8,2.4,.28))
    asset.box("energized_conductor",(0,0,.17),(2.40,1.87,.23),role="hazard",create_mesh=False)
    for side,s in (("L",1),("R",-1)):
        asset.socket(f"floor_bus_{side}",(1.1*s,-.61,.067),"electrical_contact",normal=(0,0,1))
    asset.record.update(hazard_states=["powered"] if active else [],effects=["electrical_arc_strip"],
                        coupling="power_conduit_switchable.floor_conductor")
    return asset.finish()


def broken_cable(out):
    asset=Asset(out,"suspension_severed_cable","suspended_machinery","cable_failure")
    f=Form()
    for s in (-1,1):
        x=s*.16
        end=(x+s*.14,-.109,-1.02)
        f.pipe([(x,0,.39),(x,0,.074),(x-s*.052,.052,-.45),end],.036,"iron",False)
        f.beam((x,0,.26),(x,0,.42),.074,"oxide",sides=8)
        for i in range(4):
            x1=end[0]+(i-1.5)*.032
            f.beam(end,(x1,end[1]-.046*(i%2),end[2]-.102-(i%3)*.029),.008,"steel",tip=.001,sides=6)
    asset.piece("severed_wire_rope",f)
    asset.socket("cable_hang",(0,0,.40),"structural_mount",normal=(0,0,1))
    asset.socket("severance",(0,-.10,-1.02),"effect")
    asset.record.update(gameplay_collision=False,mass_kg=4.7,center_of_mass=xyz((0,0,-.33)))
    return asset.finish()


WALL_CELLS = (
    ((-1.64,.14),(-.61,.14),(-.32,1.17),(-.69,2.94),(-1.64,2.94)),
    ((-.61,.14),(.51,.14),(.28,1.34),(-.32,1.17)),
    ((.51,.14),(1.64,.14),(1.64,2.94),(.69,2.94),(.28,1.34)),
    ((-.32,1.17),(.28,1.34),(.69,2.94),(-.69,2.94)),
)


def concrete_wall(out,state):
    asset=Asset(out,f"breakable_concrete_bulkhead_{state}","breakable_wall",state)
    frame=Form()
    for x in (-1.82,1.82):
        frame.box((x,.01,1.49),(.33,.80,2.98),"oxide",chamfer=.084)
        frame.box((x,-.41,1.48),(.17,.10,2.65),"tread",chamfer=.054)
        asset.box(f"abutment_{x:+g}",(x,.01,1.49),(.33,.80,2.98))
    frame.box((0,.01,3.03),(3.95,.76,.179),"steel",chamfer=.092)
    frame.box((0,.01,.079),(3.94,.76,.16),"iron",chamfer=.091)
    asset.piece("rebated_bulkhead_frame",frame)
    asset.box("lintel",(0,.01,3.03),(3.95,.76,.179))
    for i,outline in enumerate(WALL_CELLS):
        if state=="open" or (state=="fractured" and i in (1,3)):
            continue
        form=fracture_form(outline,{"closed":1,"cracked":.985,"fractured":.92}[state],.47)
        asset.piece(f"cast_concrete_{i}",form)
    if state in ("closed","cracked"):
        asset.box("cast_infill",(0,0,1.54),(3.28,.47,2.80))
    elif state=="fractured":
        for s in (-1,1):
            asset.box(f"wall_remnant_{s}",(1.12*s,0,1.54),(1.04,.47,2.79))
    else:
        stubs=Form()
        for x in (-1.62,1.55):
            stubs.pipe([(x,0,.14),(x,-.102,.30),(x*.88,-.17,.40),(x*.78,-.18,.30)],.023,"oxide",False)
        asset.piece("bent_root_reinforcement",stubs)
    asset.socket("bulkhead_in",(0,-.55,.16),"route_entry",normal=(0,-1,0))
    asset.socket("bulkhead_out",(0,.55,.16),"route_exit",normal=(0,1,0))
    asset.socket("partition_damage",(0,-.22,1.46),"damage_region",normal=(0,-1,0))
    asset.record.update(clearance_m=[2.77,2.75,.80],revealed_connection="optional_maintenance_bypass",
                        route_enabled=state=="open",detached=["bulkhead_concrete_shard"])
    return asset.finish()


def debris(out,name):
    reactor=name=="reactor_interlock_fragment"
    asset=Asset(out,name,"boss_reactor" if reactor else "breakable_wall","detached")
    f=Form()
    if reactor:
        f.blade([(-.49,-.41),(.34,-.58),(.49,.14),(.36,.61),(-.39,.46)],.168,-.154,"tread")
        f.panel(0,-.156,.11,.54,.47,.19,"oxide",.107)
        f.panel(.011,-.312,.10,.17,.31,.071,"hot",.066)
        f.beam((-.24,.18,-.28),(.37,.28,.39),.070,"steel",sides=8)
    else:
        f=fracture_form(((-.51,-.33),(.39,-.45),(.55,.25),(.18,.52),(-.39,.31)),.93,.51)
        f.pipe([(-.29,.042,.24),(-.32,.081,.39),(-.45,.05,.49)],.028,"steel",False)
    asset.piece("detached_interaction_fragment",f)
    asset.box("fragment",(0,0,0),(.89,.31 if reactor else .49,.97 if reactor else .82))
    asset.record.update(mass_kg=88 if reactor else 130,center_of_mass=[0,0,0])
    return asset.finish()


def review(out):
    scene=reset()
    pedestal(out,scene,17,8)
    for x,state in ((-6,"closed"),(-2,"cracked"),(2,"fractured"),(6,"open")):
        append_visual(out,f"breakable_concrete_bulkhead_{state}",(x,.58,0),.03)
    append_visual(out,"conduit_floor_inactive",(-3.13,-2,0),.06)
    append_visual(out,"conduit_floor_powered",(.06,-2,0),-.06)
    append_visual(out,"reactor_interlock_fragment",(2.48,-2,.50),.11)
    append_visual(out,"suspension_severed_cable",(5.14,-2,1.34),.11)
    studio(scene,(.43,-14.7,7.54),(0,-.42,1.03),35,1210,620)
    return save_review(out,scene,"interactions_contact_and_fracture",[0])


def build(out):
    assets=[conductive_floor(out,False),conductive_floor(out,True),broken_cable(out)]
    assets.extend(concrete_wall(out,state) for state in ("closed","cracked","fractured","open"))
    assets.extend(debris(out,name) for name in ("bulkhead_concrete_shard","reactor_interlock_fragment"))
    return {"assets":assets,"reviews":[review(out)]}
