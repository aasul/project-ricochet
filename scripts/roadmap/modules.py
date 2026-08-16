"""Interchangeable bypasses and optional rooms with a shared port profile."""

from math import pi

from arenas import reset
from kit import Form
from production import Asset, xyz
from review import append_visual, save_review, studio


PORT_WIDTH, PORT_HEIGHT = 3.0, 3.30
TYPES = {
    "corridor_straight": (4.6,8.0,4.80,("north","south"),"tread"),
    "corridor_cross": (8.0,8.0,4.80,("north","south","east","west"),"iron"),
    "maintenance_room": (8.0,10.0,5.20,("north","south"),"oxide"),
    "challenge_chamber": (10.0,10.0,5.60,("north","south"),"tread"),
    "secret_vault": (8.0,8.0,4.80,("south",),"iron"),
    "reward_chamber": (8.0,10.0,5.20,("south",),"tread"),
    "traversal_gallery": (8.0,12.0,5.60,("north","south","east"),"oxide"),
    "rare_encounter_bay": (10.0,12.0,6.20,("north","south"),"basalt"),
}
CONDITIONS = {
    "normal_operation": dict(lights="steady",additions=[]),
    "emergency_lockdown": dict(lights="red_flash",additions=["challenge_gate_no_escape"]),
    "containment_failure": dict(lights="red_flash",additions=["maintenance_partition_fractured"]),
    "electrical_overload": dict(lights="cyan_pulse",additions=["power_conduit_switchable"]),
    "structural_damage": dict(lights="amber_partial",additions=["foundry_concrete_pier_heavy_damage"]),
    "gravity_instability": dict(lights="violet_pulse",additions=["gravity_inverter_operable"]),
    "abandoned": dict(lights="off",additions=["maintenance_partition_open"]),
    "active_machinery": dict(lights="amber_telegraph",additions=["forge_press_operable","foundry_axial_fan_guarded"]),
    "post_combat": dict(lights="intermittent",additions=["foundry_concrete_pier_destroyed","reactive_barrel_ruptured"]),
}


def enclosure(out,key):
    width,depth,h,ports,accent=TYPES[key]
    asset=Asset(out,f"run_{key}","run_variation_room")
    f=Form()
    for yan in (-1,1):
        for xan in (-1,1):
            f.box((xan*width/4,yan*depth/4,-.17),(width/2-.019,depth/2-.019,.34),"tread",chamfer=.074)
            for x in (-.33,.33):
                f.box((xan*width/4+x,yan*depth/4,.008),(.043,depth/2-.11,.018),"iron")
    asset.box("floor",(0,0,-.17),(width,depth,.34))
    asset.piece("floor_panels",f)
    port_rows=[]
    for face,swap,sign in (("north",False,1),("south",False,-1),("east",True,1),("west",True,-1)):
        span,dist=(depth,width/2) if swap else (width,depth/2)
        plane=sign*(dist-.16)
        wall=Form()

        def position(u,offset,z):
            return (plane+sign*offset,u,z) if swap else (u,plane+sign*offset,z)

        def block(u,offset,z,w,thick,height,mat,chamfer=.059):
            wall.box(position(u,offset,z),(thick,w,height) if swap else (w,thick,height),mat,chamfer=chamfer)

        def section(name,u,base,w,height):
            block(u,0,base+height/2,w,.32,height,"basalt")
            asset.box(f"{face}_{name}",position(u,0,base+height/2),(.32,w,height) if swap else (w,.32,height))
            trim=min(w-.21,2.5)
            if trim>.29:
                block(u,-.19,base+height*.55,trim,.24,height*.67,accent,.113)
                block(u,-.325,base+height*.78,trim*.70,.069,.098,"steel",.022)
                block(u,-.320,base+height*.89,trim*.49,.062,.091,"light",.022)

        if face in ports:
            gap = (span-PORT_WIDTH)/2
            for s in (-1,1):
                section(f"return_{s}",s*(PORT_WIDTH+gap)/2,0,gap,h)
                block(s*(PORT_WIDTH/2+.12),-.181,1.62,.24,.29,3.22,"oxide",.062)
                block(s*(PORT_WIDTH/2+.10),-.367,1.58,.11,.11,1.17,"cyan",.041)
            section("head",0,PORT_HEIGHT,PORT_WIDTH,h-PORT_HEIGHT)
            port_id=f"port_{face}"
            normal=(sign,0,0) if swap else (0,sign,0)
            p=position(0,.16,0)
            asset.socket(port_id,p,"room_port",normal=normal)
            port_rows.append(dict(id=port_id,origin=xyz(p),forward=xyz(normal),
                                  profile="service3x330",width_m=PORT_WIDTH,height_m=PORT_HEIGHT,
                                  compatible_profiles=["service3x330"],
                                  clearance_id=f"COL_port_clear_{face}"))
            asset.box(f"port_clear_{face}",position(0,-.54,1.59),
                      (1.40,2.83,3.18) if swap else (2.83,1.40,3.18),role="clearance",create_mesh=False)
        else:
            for i in range(3):
                segment=(span-.02)/3
                section(f"span_{i}",(i-1)*segment,0,segment-.013,h)
        asset.piece(f"wall_{face}",wall)

    props=Form()
    mounts=[]
    for s in (-1,1):
        xx=s*(width/2-1.03)
        spawn_y=-depth*.29
        if key in ("maintenance_room","traversal_gallery","rare_encounter_bay"):
            yy=depth/4 if s>0 else -depth/4
            spawn_y=-s*depth*.29
            for i in range(3):
                x=xx-.22+i*.22
                props.pipe([(x,yy-.68,.13),(x,yy-.68,1.40),(x,yy-.41,1.93),(x,yy+.25,1.93)],.053,"oxide",False)
            props.panel(xx,yy+.37,1.58,.68,.59,.54,"iron",.063)
            asset.box(f"manifold_{s}",(xx,yy-.09,1.01),(.76,1.14,1.85))
        elif key in ("secret_vault","reward_chamber","challenge_chamber"):
            yy=depth/2-1.3
            props.box((xx,yy,.29),(1.24,1.13,.58),"iron",chamfer=.114)
            props.box((xx,yy,.60),(.91,.83,.052),accent,chamfer=.073)
            asset.box(f"fixture_plinth_{s}",(xx,yy,.29),(1.24,1.13,.58))
            asset.socket(f"fixture_{s}",(xx,yy,.634),"fixture_anchor")
            mounts.append(f"fixture_{s}")
        asset.socket(f"spawn_{s}",(xx,spawn_y,.02),"spawn")
    if key in ("traversal_gallery","rare_encounter_bay"):
        asset.record["traversal"]=[dict(id="west_wall_run",modes=["wall_run"],normal=[1,0,0],
             boundary=[xyz(p) for p in ((-width/2+.38,-1.5,.4),(-width/2+.38,1.5,.4),
                                        (-width/2+.38,1.5,3.45),(-width/2+.38,-1.5,3.45))])]
        asset.socket("grapple_high",(-width/2+.51,.81,4.24),"grapple_anchor")
    if props.vertices:
        asset.piece("operating_room_fittings",props)
    asset.socket("hazard_mount",(width/2-1.04,depth*.23,0),"hazard_mount")
    asset.record.update(ports=port_rows, footprint_m=[width,depth], ceiling_clearance_m=h,
                        compatible_neighbors=list(TYPES),condition_groups=CONDITIONS,
                        optional_room=key in ("secret_vault","reward_chamber","challenge_chamber","rare_encounter_bay"),
                        spawn_regions=[dict(id=f"spawn_{s}",size_m=[1.2,2.8,1.2]) for s in (-1,1)],
                        enemy_approach_regions=[port["clearance_id"] for port in port_rows],
                        props_mounts=mounts,hazard_regions=["hazard_mount"],
                        required_route=["port_south","port_north"] if "north" in ports else [])
    return asset.finish()


def review(out):
    scene=reset()
    append_visual(out,"run_corridor_cross")
    append_visual(out,"run_maintenance_room",(0,9.0,0))
    append_visual(out,"run_traversal_gallery",(0,-10.0,0))
    append_visual(out,"run_reward_chamber",(-9,0,0),pi/2)
    append_visual(out,"run_challenge_chamber",(9,0,0),-pi/2)
    append_visual(out,"contract_reward_case",(-11.2,0,0),pi/2,take="reward_open")
    append_visual(out,"foundry_contract_terminal_overload",(9.1,1.62,0),-.7,take="present")
    append_visual(out,"power_conduit_switchable",(2.66,12.18,0),pi/2,take="charge")
    studio(scene,(21.0,-26.0,29.3),(0,0,.44),36,1230,790)
    row=save_review(out,scene,"modular_route_crossroads",[24])
    row["connections"]=[
        dict(a="run_corridor_cross.port_north",b="run_maintenance_room.port_south",at=[0,0,-4]),
        dict(a="run_corridor_cross.port_south",b="run_traversal_gallery.port_north",at=[0,0,4]),
        dict(a="run_corridor_cross.port_west",b="run_reward_chamber.port_south",at=[-4,0,0]),
        dict(a="run_corridor_cross.port_east",b="run_challenge_chamber.port_south",at=[4,0,0]),
    ]
    row["optional_routes"]=True
    return row


def build(out):
    return {"assets":[enclosure(out,key) for key in TYPES],"reviews":[review(out)]}
