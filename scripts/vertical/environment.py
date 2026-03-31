"""Industrial traversal modules in Blender Z-up meters."""
from math import cos, pi, sin

import bpy
from mathutils import Vector

from arenas import collection, export, xyz
from kit import Form


# Footprint width, depth, height. Origins on grade, centered in plan.
MODULES = {
    "ribbed_pillar": (1.68, 1.68, 4.2, "round"),
    "box_column": (1.35, 1.18, 4.8, "column"),
    "concrete_pier": (2.65, 1.62, 5.1, "concrete"),
    "braced_i_beam": (1.22, .88, 4.0, "beam"),
    "climb_bulkhead": (4.8, .72, 3.5, "wall"),
    "service_framework": (3.8, 1.58, 4.4, "frame"),
    "maintenance_landing": (3.0, 2.4, 2.75, "deck"),
    "cross_braced_catwalk": (5.8, 2.5, 3.15, "deck"),
    "reactor_support": (2.45, 2.45, 5.4, "round"),
    "service_tower": (3.2, 2.8, 6.5, "tower"),
    "actuator_bank": (2.4, 1.22, 4.6, "machine"),
    "vertical_pipe_manifold": (2.8, 1.0, 3.8, "pipe"),
    "vault_barrier": (2.7, .45, .94, "barrier"),
    "mantle_ledge": (2.1, .80, 1.54, "ledge"),
    "wall_run_bulkhead": (8.0, .58, 3.3, "run"),
    "combat_mezzanine": (5.5, 4.1, 3.8, "deck"),
    "damaged_pier": (2.26, 1.39, 4.25, "damaged"),
    "service_shaft": (3.8, 2.6, 5.2, "shaft"),
    "suspended_service_deck": (3.3, 2.7, 3.6, "suspended"),
    "traverse_bridge": (5.2, 2.2, 4.15, "tower"),
}


def module_form(key):
    w, d, h, kind = MODULES[key]
    f = Form()
    solids = []

    def box(name, p, size, mat, bevel=.045):
        f.box(p, size, mat, chamfer=bevel)
        solids.append((name, p, size))

    def brace(a, b, radius, style="steel"):
        f.beam(a, b, radius, style, sides=6)

    def rung(x, length, face, z):
        for x1 in (x-length*.43, x+length*.43):
            f.box((x1, face+.025, z), (.13,.135,.15), "iron", chamfer=.023)
        f.box((x,face-.035,z),(length,.075,.082),"steel",chamfer=.019)
        f.box((x,face-.073,z+.014),(length*.49,.012,.021),"yellow",chamfer=.009)

    if kind == "round":
        radius = w/2
        core = radius-.077
        for z0,z1,r,style in ((0,.16,radius,"iron"),(.16,h-.14,core,"oxide"),
                               (h-.14,h,radius,"tread")):
            f.beam((0,0,z0),(0,0,z1),r,style,sides=24)
        for z in (.44,h*.57,h-.36):
            f.beam((0,0,z-.054),(0,0,z+.054),radius+.004,"steel",sides=24)
        if key=="reactor_support":
            for z in (h*.26,h*.72):
                f.beam((0,0,z-.091),(0,0,z+.091),radius+.035,"iron",sides=24)
                f.beam((0,0,z+.091),(0,0,z+.115),radius+.025,"yellow",sides=24)
        for n in range(8):
            a = n*pi/4
            for z in (.23,h-.25):
                f.beam((core*.92*cos(a),core*.92*sin(a),z),
                       ((radius+.025)*cos(a),(radius+.025)*sin(a),z),.051,"iron",sides=6)
            for z in [0.74+i*.37 for i in range(int((h-1.04)/.37)+1)]:
                mid = Vector(((core+.014)*cos(a),(core+.014)*sin(a),z))
                tangent = Vector((-sin(a),cos(a),0))
                f.beam(mid-.23*tangent,mid+.23*tangent,.035,"steel",sides=8)
            mid = Vector(((core+.025)*cos(a),(core+.025)*sin(a),h*.8))
            f.beam(mid-Vector((0,0,.21)),mid+Vector((0,0,.21)),.032,"light",sides=8)
    elif kind in ("deck","suspended","tower","shaft","frame"):
        deck = kind in ("deck","suspended","tower","shaft")
        if deck:
            box("deck",(0,0,h-.14),(w,d,.28),"tread")
            for x in (-w*.40,w*.40):
                f.box((x,0,h-.30),(.17,d,.21),"oxide",chamfer=.032)
            for i in range(7):
                f.box((w*(i/7-.43),-d/2-.005,h-.155),(.13,.05,.112),"yellow",chamfer=.012)
        spacing = .5 if kind in ("tower","shaft") else .42
        for x in (-w*spacing,w*spacing):
            if kind == "suspended":
                brace((x,-d*.34,h-.08),(x,-d*.34,2*h-.45),.065,"iron")
                brace((x,d*.34,h-.08),(x,d*.34,2*h-.45),.065,"iron")
            else:
                for y in (-d*.36,d*.36):
                    box(f"post_{len(solids)}",(x,y,(h-.25 if deck else h)/2),(.19,.22,h-.25 if deck else h),"oxide")
                    f.box((x,y,.085),(.33,.34,.17),"iron",chamfer=.02)
                brace((x,-d*.36,h*.2),(x,d*.36,h*.84),.066)
        if kind in ("tower","shaft","frame"):
            for i in range(1,int(h/.32)):
                rung(0,w*.86,-d*.36,.32*i)
                solids.append((f"rung_{i}",(0,-d*.36-.035,.32*i),(w*.86,.075,.082)))
            for x in (-w*.4,w*.4):
                f.box((x,-d*.36,h*.75),(.061,.076,h*.28),"light",chamfer=.015)
        else:
            brace((-w*.39,d*.34,h*.3),(w*.39,d*.34,h*.87),.08)
        if kind == "suspended":
            brace((-w*.42,0,2*h-.45),(w*.42,0,2*h-.45),.13,"steel")
    elif kind == "beam":
        box("web",(0,0,h/2),(.22,d-.13,h),"oxide")
        for side in (-1,1):
            box(f"flange_{side}",(0,side*(d*.5-.068),h/2),(w,.136,h),"tread",.025)
        for z in (.15,h*.47,h-.16):
            box(f"stiffener_{z}",(0,0,z),(w*.87,d*.81,.10),"iron",.03)
        for i in range(1,int(h/.34)):
            rung(0,w*.86,-d/2,.34*i)
            solids.append((f"rung_{i}",(0,-d/2-.035,.34*i),(w*.86,.075,.082)))
    elif kind == "pipe":
        box("mount",(0,d*.38,h/2),(w,.18,h),"iron")
        for i in range(5):
            x=w*(i-2)/5
            f.beam((x,0,.19),(x,0,h-.16),.19,"oxide" if i%2 else "tread",sides=16)
            solids.append((f"pipe_{i}",(x,0,h/2),(.38,.38,h-.34)))
            for z in (.27,h*.37,h*.68,h-.27):
                f.beam((x,0,z-.062),(x,0,z+.062),.228,"steel",sides=12)
        box("header",(0,0,h-.16),(w,.64,.29),"oxide")
        box("crosspiece",(0,-.09,h*.62),(w,.58,.135),"steel")
    else:
        style = "basalt" if kind in ("concrete","damaged") else "oxide"
        visible_h=h-.095 if kind in ("barrier","ledge") else h
        f.box((0,0,visible_h/2),(w,d,visible_h),style,chamfer=min(.10,d/8))
        solids.append(("shell",(0,0,h/2),(w,d,h)))
        for x in (-w*.404,w*.404):
            f.box((x,-d/2-.014,h*.50),(.115,.095,h*.90),"iron",chamfer=.02)
            if h>2:
                f.box((x,-d/2-.06,h*.76),(.031,.035,h*.20),"light",chamfer=.008)
        if kind in ("run","wall"):
            for i in range(1,7):
                x = (i/7-.5)*w
                f.box((x,-d/2-.012,h*.5),(.031,.045,h*.86),"iron",chamfer=.011)
            for z in (.19,h-.17):
                f.box((0,-d/2,z),(w,.098,.22),"tread",chamfer=.045)
        if kind in ("column","concrete","machine","damaged","wall"):
            for i in range(1,int((h-.20)/.34)+1):
                rung(0,min(w*.82,1.26),-d/2,i*.34)
                solids.append((f"rung_{i}",(0,-d/2-.035,i*.34),(min(w*.82,1.26),.075,.082)))
        if kind == "machine":
            for x in (-w*.36,w*.36):
                f.beam((x,-d*.53,.3),(x,-d*.53,h*.91),.12,"steel",sides=14)
                f.beam((x,-d*.54,.35),(x,-d*.54,h*.56),.17,"iron",sides=16)
        if kind == "damaged":
            for i in range(4):
                x=-w*.43+i*.09
                brace((x,-d*.54,h*.26),(x+.42,-d*.52,h*.52+i*.12),.024,"steel")
            f.blade([(-w*.48,h*.54),(-w*.49,h*.88),(-w*.19,h*.72),(-w*.24,h*.55)],
                    -d*.50,-d*.509,"iron")
        if kind in ("barrier","ledge"):
            for i in range(7):
                f.box((w*(i/7-.43),-d/2-.017,h-.20),(w/16,.026,.125),
                      "yellow",chamfer=.013,rotation=(0,-.39,0))
            f.box((0,0,h-.06),(w,d+.025,.12),"tread",chamfer=.04)

    return f, solids


def module(key, mats, visual_group, proxy_group, position=(0,0,0), name=None):
    w,d,h,kind = MODULES[key]
    name = name or key
    form, solids = module_form(key)
    obj = bpy.data.objects.new(name,form.finish(key,mats))
    visual_group.objects.link(obj)
    obj.location = position
    obj["traversal_module"] = key
    proxies = []
    if kind == "round":
        proxy = Form()
        proxy.beam((0,0,0),(0,0,h),w/2,"rubber",sides=16)
        proxies.append((name,proxy,(0,0,0),None))
    for label,center,size in solids:
        proxy = Form()
        proxy.box((0,0,0),size,"rubber")
        proxies.append((f"{name}_{label}",proxy,center,size))
    colliders = []
    for label,proxy,center,size in proxies:
        pid=f"COL_{label}"
        co=bpy.data.objects.new(pid,proxy.finish(pid,mats))
        proxy_group.objects.link(co)
        co.location=Vector(position)+Vector(center)
        co["surface"]="ricochet"
        colliders.append(dict(id=pid, shape="cuboid" if size else "trimesh",
                              position=xyz(co.location),surface="ricochet"))
        if size:
            colliders[-1]["size_m"]=[size[0],size[2],size[1]]
    front = -d/2 if kind not in ("frame","tower","shaft") else -d*.36-.073
    modes = ["climb"]
    if kind in ("deck","suspended"):
        modes = ["ledge","mantle"]
    elif kind == "barrier":
        modes = ["vault","mantle"]
    elif kind == "ledge":
        modes = ["ledge","mantle"]
    elif kind == "run":
        modes = ["wall_run","mantle"]
    elif kind in ("wall","concrete"):
        modes.append("wall_run")
    surface = dict(id=f"{name}.front",modes=modes,normal=xyz((0,-1,0)),
                   boundary=[xyz(p) for p in ((-w*.39,front,.2),(w*.39,front,.2),
                             (w*.39,front,h),( -w*.39,front,h))],
                   climb_height_range_m=[.2,h], hand_contact_inset_m=.055)
    if kind in ("deck","suspended","barrier","ledge"):
        surface["boundary"]=[xyz((x,front,z)) for x,z in
                             ((-w*.45,h-.14),(w*.45,h-.14),(w*.45,h),(-w*.45,h))]
        surface["climb_height_range_m"]=[round(h-.14,3),h]
    if kind == "round":
        surface=dict(id=f"{name}.wrap",modes=["climb"],geometry="cylinder",
                     axis=[0,1,0],radius_m=w/2,climb_height_range_m=[.23,h-.1],
                     grab_radius_m=w/2+.06)
    if kind in ("column","concrete","machine","damaged","wall","frame","tower","shaft","beam"):
        surface["grip_rails"]=[xyz((0,front-.065,z*.34)) for z in
                                range(1,int((h-.20)/.34)+1)] if kind not in ("frame","tower","shaft") else [
                                    xyz((0,front,i*.32)) for i in range(1,int(h/.32))]
    surfaces=[surface]
    if kind in ("column","concrete","damaged"):
        for label,normal,left,right in (
            ("back",(0,1,0),(w*.42,d/2),(-w*.42,d/2)),
            ("left",(-1,0,0),(-w/2,d*.42),(-w/2,-d*.42)),
            ("right",(1,0,0),(w/2,-d*.42),(w/2,d*.42)),
        ):
            surfaces.append(dict(id=f"{name}.{label}",modes=["climb"],normal=xyz(normal),
                                 boundary=[xyz((x,y,z)) for (x,y),z in
                                           ((left,.2),(right,.2),(right,h),(left,h))],
                                 climb_height_range_m=[.2,h],hand_contact_inset_m=.065))
    edge = [[-w*.43,h,-front],[w*.43,h,-front]]
    return dict(id=name,module=key,origin=xyz(position),size_m=[w,h,d],
                surfaces=surfaces,collision=colliders,ledge=edge,
                mantle_target=xyz((0,min(d*.18,.42),h)),
                top_out=xyz((0,min(d*.18,.42),h)),vault_bounds=edge if kind=="barrier" else [],
                clearance=dict(center=xyz((0,front-.58,h+.62)),size_m=[w*.72,1.7,1.08]),
                enemy_approach=xyz((0,front-2.1,0)),
                stacking_region=dict(center=xyz((0,front-1.05,0)),size_m=[max(1.8,w*.75),.18,1.9]),
                support_surface=dict(center=xyz((0,0,h)),size_m=[w,.09,d]),
                safe_exit=xyz((0,front-2.65,0)))


def export_module(key, mats, out):
    form, collision = collection(key), collection(f"{key} collision")
    data = module(key,mats,form,collision)
    data["file"] = f"kit/{key}.glb"
    data["collision_file"] = f"kit_collision/{key}.glb"
    export(out/data["file"],(form,))
    export(out/data["collision_file"],(collision,),collision=True)
    collision.hide_render=True
    collision.hide_viewport=True
    return data,form,collision
