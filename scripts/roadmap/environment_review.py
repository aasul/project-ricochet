"""Saved review arrangements for the interaction kit."""

from arenas import reset
from kit import Form
from production import Asset
from review import append_visual, save_review, studio


def pedestal(out, scene, width, depth):
    stage = Asset(out,"review_floor","review",scene=scene)
    form = Form()
    form.box((0,0,-.12),(width,depth,.24),"iron",chamfer=.14)
    stage.piece("review_pedestal",form)
    return stage


def build(out):
    results = []
    scene = reset()
    pedestal(out,scene,13,6)
    for x,kind in ((-3.4,"barrel"),(0,"pressure_tank"),(3.4,"chemical_cask")):
        for i,state in enumerate(("normal","damaged","ruptured")):
            append_visual(out,f"reactive_{kind}_{state}",(x+(i-1)*1.02,0,0),.17)
    studio(scene,(2.6,-12.2,4.45),(0,0,.75),40,1160,475)
    results.append(save_review(out,scene,"container_damage_states",[0]))

    scene = reset()
    pedestal(out,scene,14,6)
    for x,kind in ((-4.1,"cargo"),(0,"reactor"),(4.1,"counterweight")):
        append_visual(out,f"suspended_{kind}_rig",(x,0,0),.15,take="release")
        append_visual(out,f"suspended_{kind}_wreck",(x,0,0),-.18)
    studio(scene,(1.0,-16,6.5),(0,0,2.04),40,1120,640)
    results.append(save_review(out,scene,"suspension_release",[2,10]))

    scene = reset()
    pedestal(out,scene,15,7)
    for x,state in ((-5.0,"sealed"),(0,"fractured"),(5.0,"open")):
        append_visual(out,f"maintenance_partition_{state}",(x,0,0),.04)
    studio(scene,(2.4,-18.0,6.4),(0,0,1.25),42,1200,550)
    results.append(save_review(out,scene,"maintenance_reveal",[0]))

    scene = reset()
    pedestal(out,scene,12,5)
    append_visual(out,"power_conduit_switchable",(-2.2,0,0),.16,take="discharge")
    append_visual(out,"power_conduit_broken",(2.0,0,0),-.16)
    append_visual(out,"electrical_arc_strip",(-2.08,-.57,1.53),.03)
    studio(scene,(1.0,-9.4,4.1),(0,0,1.25),44,920,545)
    results.append(save_review(out,scene,"conduit_discharge",[3]))

    scene = reset()
    pedestal(out,scene,12,7)
    append_visual(out,"forge_press_operable",(-2.4,0,0),.22,take="press_cycle")
    append_visual(out,"forge_press_failed",(2.4,0,0),-.22,take="press_jam")
    studio(scene,(1.0,-11.7,5.23),(0,0,2.08),43,1050,640)
    results.append(save_review(out,scene,"press_cycle",[10,36,67]))

    scene = reset()
    stage = pedestal(out,scene,15,6)
    for x,take,angle,kind in ((-4.1,"inverter_stable",.16,"low"),(0,"inverter_overload",.15,"high"),
                              (4.1,"inverter_activate",-.21,"directional")):
        append_visual(out,"gravity_inverter_operable",(x,0,0),angle,take=take)
        signs = Form()
        if kind != "directional":
            direction = 1 if kind == "low" else -1
            for i in range(2):
                z = .90+i*.43
                signs.blade([(x-.25,z),(x,z+.19*direction),(x+.25,z),(x,z+.09*direction)][::direction],
                            -1.3,-1.34,"cyan" if kind=="low" else "hot")
        else:
            for offset in (-.36,0,.36):
                xx = x+offset
                signs.blade([(xx-.10,1.02),(xx+.12,1.20),(xx-.10,1.39),(xx+.02,1.20)],
                            -1.28,-1.36,"violet")
        stage.piece(f"{kind}_field_direction_reference",signs)
    studio(scene,(.3,-15,5.30),(0,0,1.52),39,1170,555)
    results.append(save_review(out,scene,"gravity_field_modes",[12]))
    return {"reviews":results}
