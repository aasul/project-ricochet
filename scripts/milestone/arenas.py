"""Authored scenes for the existing Ricochet archetypes, using Z-up meter input."""
from dataclasses import dataclass
from math import ceil, pi

import bpy
from mathutils import Vector

from kit import CATALOG, Form, palette

HALF_SIZE = 80
ACTS = {
    "sunken_foundry": ("Act1Foundry", "SunkenFoundry", "01 / SINK WORKS", (1,.30,.065)),
    "twin_crater_yard": ("Act1Foundry", "TwinCraterYard", "01 / DUAL SUMP", (.76,.51,.10)),
    "skybridge_citadel": ("Act2CryoVault", "SkybridgeCitadel", "02 / COLD REGISTRY", (.12,.8,1)),
    "pillar_colosseum": ("Act3ReactorCore", "PillarColosseum", "03 / CROWN REACTOR", (.82,.12,.44)),
}


def xyz(p):
    """Convert Blender XYZ to the exported Bevy/glTF basis."""
    return [round(float(p[0]),5),round(float(p[2]),5),round(-float(p[1]),5)]


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    return scene


def collection(name):
    value = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(value)
    return value


def export(path, groups, *, collision=False):
    bpy.ops.object.select_all(action="DESELECT")
    for group in groups:
        for obj in group.objects:
            obj.select_set(True)
    path.parent.mkdir(exist_ok=True, parents=True)
    options = dict(filepath=str(path), export_format="GLB", use_selection=True,
                   export_extras=True, export_animations=False, export_yup=True,
                   export_materials="NONE" if collision else "EXPORT",
                   export_texcoords=not collision)
    if bpy.ops.export_scene.gltf(**options) != {"FINISHED"}:
        raise RuntimeError(f"Could not export {path}")


def save(path):
    path.parent.mkdir(exist_ok=True, parents=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(path), compress=True)


def point_at(obj, target):
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()


def render_setup(scene, samples, width, height):
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 5
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 2
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"


def light(group, name, position, color, power, size, target=None):
    kind = "AREA" if target is not None else "POINT"
    data = bpy.data.lights.new(name, kind)
    data.color = color
    data.energy = power
    if kind == "AREA":
        data.shape = "DISK"
        data.size = size
    else:
        data.shadow_soft_size = size
    obj = bpy.data.objects.new(name,data)
    group.objects.link(obj)
    obj.location = position
    if target is not None:
        point_at(obj,target)
    return obj


def camera(group, name, position, target, lens):
    data = bpy.data.cameras.new(name)
    data.lens = lens
    data.clip_end = 300
    obj = bpy.data.objects.new(name, data)
    group.objects.link(obj)
    obj.location = position
    point_at(obj,target)
    return obj


@dataclass(frozen=True)
class Deck:
    name: str
    x: float
    y: float
    w: float
    d: float
    top: float


class Arena:
    def __init__(self, asset_id, out):
        self.id = asset_id
        self.out = out
        act, archetype, title, self.accent = ACTS[asset_id]
        self.scene = reset()
        self.visuals = collection("Architecture and decals")
        self.collisions = collection("Avian proxy meshes")
        self.markers = collection("Gameplay sockets")
        self.studio = collection("Render cameras and lighting")
        self.materials = palette(out / "textures")
        self.meshes = {}
        self.data = dict(id=asset_id, type="map", act=act, archetype=archetype, title=title,
                         playable_size_m=[160,160], spawns=[], encounters=[], grapple_anchors=[],
                         hazards=[], interactives=[], lights=[], collision_meshes=[], routes=[],
                         surfaces=[], landmarks=[], previews=[])
        self.scene.world = bpy.data.worlds.new("Industrial night")
        self.scene.world.use_nodes = True
        self.scene.world.node_tree.nodes["Background"].inputs[0].default_value = (.042,.060,.095,1)
        self.scene.world.node_tree.nodes["Background"].inputs[1].default_value = .38

    def part(self, name, form, pos=(0,0,0), group=None):
        mesh = form.finish(name,self.materials)
        return self.object(name,mesh,pos,group=group)

    def object(self,name,mesh,pos,angle=0,scale=(1,1,1),group=None):
        obj = bpy.data.objects.new(name,mesh)
        (self.visuals if group is None else group).objects.link(obj)
        obj.location = pos
        obj.rotation_euler.z = angle
        obj.scale = scale
        return obj

    def prop(self,kind,name,pos,angle=0,scale=(1,1,1),solid=None):
        if kind not in self.meshes:
            self.meshes[kind] = CATALOG[kind]().finish(kind,self.materials)
        obj = self.object(name,self.meshes[kind],pos,angle,scale)
        if solid:
            self.box_proxy(name,(pos[0],pos[1],pos[2]+solid[2]/2),solid,angle)
        return obj

    def box_proxy(self,name,pos,size,angle=0,behavior="ricochet"):
        f = Form()
        f.box((0,0,0),size,"rubber")
        key = f"COL_{name}"
        obj = self.part(key,f,pos,self.collisions)
        obj.rotation_euler.z = angle
        obj["surface"] = behavior
        self.data["collision_meshes"].append(
            dict(id=key, shape="cuboid", position=xyz(pos), size_m=xyz_extents(size),
                 yaw_radians=angle, surface=behavior))

    def socket(self, group, key, p, **fields):
        obj = self.object(key,None,p,group=self.markers)
        obj.empty_display_type = "ARROWS"
        obj.empty_display_size = .9
        obj["marker_group"] = group
        for field, value in fields.items():
            obj[field] = value
        self.data[group].append(dict(id=key, position=xyz(p), **fields))

    def lamp(self,key,p,power=5000,color=None,size=1.8,target=None):
        color = color or self.accent
        light(self.studio,key,p,color,power,size,target)
        self.data["lights"].append(dict(id=key,position=xyz(p),color_linear=list(color),
                                        blender_power_w=power,radius_m=size,
                                        target=xyz(target) if target else None,
                                        kind="area" if target else "point"))

    def sign(self,name,caption,p,scale,axis=0,style="ceramic",floor=False):
        font = bpy.data.curves.new(name,type="FONT")
        font.body = caption
        font.size = scale
        font.align_x = "CENTER"
        font.space_character = 1.18
        font.space_line = .84
        font.materials.append(self.materials[style])
        obj = self.object(name,font,p,axis)
        if not floor:
            obj.rotation_euler.x = pi/2
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.convert(target="MESH")
        mesh = obj.data
        if not mesh.uv_layers:
            uv = mesh.uv_layers.new(name="UVMap").uv
            for loop in mesh.loops:
                co = mesh.vertices[loop.vertex_index].co
                uv[loop.index].vector = (co.x/2,co.y/2)

    def ground(self,pits):
        edges_x = sorted({-80,80,*[v for x,y,w,d in pits for v in (x-w/2,x+w/2)]})
        edges_y = sorted({-80,80,*[v for x,y,w,d in pits for v in (y-d/2,y+d/2)]})
        for i,(l,r) in enumerate(zip(edges_x,edges_x[1:])):
            for j,(b,t) in enumerate(zip(edges_y,edges_y[1:])):
                x,y = (l+r)/2,(b+t)/2
                pit = any(abs(x-a)<w/2 and abs(y-c)<d/2 for a,c,w,d in pits)
                top = -2 if pit else 0
                self.deck(Deck(f"grade_{i}_{j}",x,y,r-l,t-b,top),finish="basalt" if pit else "tread")
        for i,(x,y,w,d) in enumerate(pits):
            trim = Form()
            for s in (-1,1):
                trim.box((x+s*w/2,y,-1.01),(.024,d,1.96),"oxide",chamfer=.006)
                trim.box((x,y+s*d/2,-1.01),(w,.024,1.96),"iron",chamfer=.006)
                trim.box((x+s*(w/2-.38),y,-1.92),(.45,d-.08,.16),"iron",chamfer=.08)
                trim.box((x,y+s*(d/2-.38),-1.92),(w-.11,.45,.16),"steel",chamfer=.08)
            self.part(f"trench_skin_{i}",trim)
            for side in (-1,1):
                self.prop("mark_chevron",f"edge_{i}_x_{side}",(x+w/2*side+.4*side,y,.032),
                          pi/2, (d/4.15,.76,1))
                self.prop("mark_chevron",f"edge_{i}_y_{side}",(x,y+d/2*side+.4*side,.032),
                          0, (w/4.15,.76,1))

    def deck(self,d,*,finish="tread",supports=False,guard=False):
        self.data["surfaces"].append(dict(id=d.name, center=xyz((d.x,d.y,d.top)),
                                          width_m=d.w,depth_m=d.d))
        if d.name.startswith("grade_"):
            # Faces at shared patch boundaries stay internal to the slab.
            bottom = -3
        else:
            bottom = d.top - .76
        self.box_proxy(d.name,(d.x,d.y,(bottom+d.top)/2),(d.w,d.d,d.top-bottom))
        f = Form()
        nx,ny = ceil(d.w/8),ceil(d.d/8)
        w,h = d.w/nx,d.d/ny
        for i in range(nx):
            for j in range(ny):
                x,y = d.x - d.w/2 + (i+.5)*w,d.y - d.d/2 + (j+.5)*h
                f.box((x,y,d.top-.19),(w-.045,h-.045,.38),finish,
                      chamfer=.083 if min(w,h)>2 else .032)
                if (i+j)%3 == 0 and min(w,h)>2:
                    f.box((x+w*.40,y,d.top+.008),(.059,h*.81,.012),"iron",chamfer=.021)
        self.part(d.name,f)
        if supports:
            for i in range(max(2,int(d.w/14))):
                x = d.x + (d.w*.8) * (i/max(1,max(2,int(d.w/14))-1)-.5)
                for s in (-1,1):
                    y = d.y + s*d.d*.34
                    self.prop("pillar_buttress",f"{d.name}_support_{i}_{s}",(x,y,0),
                              scale=(.54,.54,(d.top-.6)/12),solid=(1.6,1.6,d.top-.6))
        if guard:
            for s in (-1,1):
                # Guard the long sides. The ends remain open at ramp or bridge connections.
                if d.w >= d.d:
                    self.guard(f"{d.name}_guard_{s}",(d.x,d.y+s*(d.d/2-.12),d.top),d.w)
                else:
                    self.guard(f"{d.name}_guard_{s}",(d.x+s*(d.w/2-.12),d.y,d.top),d.d,pi/2)

    def guard(self,name,p,span,angle=0):
        count = ceil(span/8)
        dx,dy = (1,0) if not angle else (0,1)
        for i in range(count):
            off = (i+.5)*span/count - span/2
            self.prop("rail_guard",f"{name}_{i}",(p[0]+dx*off,p[1]+dy*off,p[2]),
                      angle,(span/count/8,1,1))
        self.box_proxy(name,(p[0],p[1],p[2]+.62),(span,.2,1.24),angle,"guard")

    def ramp(self,name,low,high,width):
        u = Vector(high)-Vector(low)
        n = Vector((-u.y,u.x,0)).normalized() * width/2
        a,b,c,d = Vector(low)-n,Vector(low)+n,Vector(high)+n,Vector(high)-n
        points = [a,b,c,d]
        normal = (b-a).cross(d-a)
        if normal.z < 0:
            points.reverse()
        f = Form()
        f._rings([[p-Vector((0,0,.46)) for p in points],points],"tread")
        self.part(name,f)
        obj = self.part(f"COL_{name}",f,group=self.collisions)
        obj["surface"] = "ricochet"
        self.data["collision_meshes"].append(dict(id=obj.name,shape="trimesh",surface="ricochet"))
        trim = Form()
        for s in (-1,1):
            add = n*s*.91+Vector((0,0,.018))
            trim.beam(Vector(low)+add,Vector(high)+add,.061,"yellow",sides=6)
        self.part(name+"_edge",trim)
        self.data["routes"].append(dict(id=name,kind="ramp",start=xyz(low),end=xyz(high),width_m=width))

    def boundary(self):
        for side in range(4):
            def wallpos(t, inset, z):
                return ((t,79-inset,z),(79-inset,-t,z),(-t,-79+inset,z),(-79+inset,t,z))[side]
            yaw = -side*pi/2
            for i in range(20):
                p = (i-9.5)*8
                kind = "wall_breached" if (i+side*7)%9==3 else "wall_bulkhead"
                self.prop(kind,f"wall_{side}_{i:02}",wallpos(p,0,0),yaw)
                self.prop("beam_girder",f"roof_truss_{side}_{i:02}",wallpos(p,.45,13),yaw)
                self.prop("wall_bulkhead",f"clerestory_{side}_{i:02}",wallpos(p,-1.2,12),
                          yaw,(1,1,.58))
                if i%4==1:
                    self.prop("pillar_buttress",f"abutment_{side}_{i:02}",wallpos(p-3,.2,0),yaw)
            self.box_proxy(f"perimeter_{side}",wallpos(0,-1,9),(160,2,18),yaw)
        for side in (-1,1):
            f = Form()
            for y in (-56,56):
                for i in range(12):
                    x = side*(4.6+i*.41)
                    f.stripes(x,y, .031, .39, 1, floor=True)
            self.part(f"runway_ticks_{side}",f)

    def gantry(self,name,left,y,z,width,style):
        f = Form()
        right = -left
        for x in (left,right):
            f.panel(x,y,z/2,4.7,z,5.2,"basalt",1.25)
            f.panel(x,y-2.78,z*.71,2.72,z*.42,.38,"oxide",.58)
            f.panel(x,y-2.99,z*.70,.28,z*.28,.14,"light",.07)
            self.box_proxy(f"{name}_foot_{x}",(x,y,z/2),(4.7,5.2,z))
        span = right-left+5
        f.box((0,y,z),(span,width,3.0),style,chamfer=1.9)
        for j in range(15):
            x = left + j*(right-left)/14
            f.panel(x,y-width/2-.12,z,2.0,2.75,.32,"steel",.42)
            f.panel(x,y-width/2-.3,z-.22,.28,1.32,.066,"iron",.09)
            if j % 3 == 0:
                f.box((x,y-.3,z-1.54),(3.6,.25,.1),"light",chamfer=.12)
        self.part(name,f)
        self.box_proxy(name,(0,y,z),(span,width,3.0))

    def press(self,name,p,scale):
        self.prop("press_crosshead",name,p,scale=scale)
        x,y,z=p
        w,d,h=scale
        self.box_proxy(f"{name}_bed",(x,y,z+.31*h),(10.7*w,7.6*d,.62*h))
        self.box_proxy(f"{name}_header",(x,y,z+9.6*h),(10.63*w,7.11*d,1.78*h))
        self.box_proxy(f"{name}_ram",(x,y,z+5.96*h),(6.8*w,4.87*d,1.22*h))
        for side in (-1,1):
            for end in (-1,1):
                self.box_proxy(f"{name}_post_{side}_{end}",
                               (x+side*4.13*w,y+end*2.54*d,z+4.7*h),
                               (1.72*w,1.72*d,9.4*h))

    def station(self,key,pos,caption,rot=0):
        x,y,z = pos
        self.prop("terminal_service",key,pos,rot,solid=(1.3,.8,1.65))
        self.socket("interactives","IO_"+key,(x,y-.9,z),kind="terminal",visual=key)
        self.sign(key+"_label",caption,(x,y-.49,z+1.22),.135,rot)

    def anchor(self,key,p,angle=0,size=1.38):
        self.prop("anchor_grapple",key,p,angle,(size,size,size))
        # Ring is centered in front of its mount plate.
        from math import cos,sin
        self.socket("grapple_anchors","GR_"+key,
                    (p[0]+sin(angle)*.34*size,p[1]-cos(angle)*.34*size,p[2]),radius_m=.65*size)

    def marker_grid(self,player,encounters,props):
        self.socket("spawns","SPAWN_player",player,kind="player",yaw_radians=0.)
        for i, (role,p) in enumerate(encounters):
            self.socket("encounters",f"ENC_{i:02}",p,role=role)
        for i, (kind,p) in enumerate(props):
            group = "interactives" if kind in ("jump_pad","shrine","portal","loot") else "hazards"
            self.socket(group,f"SP_{kind}_{i:02}",p,kind=kind)

    def route(self,key,points,width,kind="lane"):
        self.data["routes"].append(dict(id=key,kind=kind,waypoints=[xyz(p) for p in points],
                                        width_m=width))

    def complete(self,views,*,previews,samples):
        asset_id = self.id
        model,collision,blend = (
            f"maps/{asset_id}.glb",f"collision/{asset_id}.glb",f"source/{asset_id}.blend")
        self.data.update(file=model,collision_file=collision,source=blend)
        export(self.out/model,(self.visuals,self.markers))
        export(self.out/collision,(self.collisions,),collision=True)
        self.collisions.hide_render = True
        self.collisions.hide_viewport = True
        render_setup(self.scene,samples,1152,720)
        self.scene.view_settings.exposure = -.25
        for key,(pos,target,lens) in views.items():
            obj = camera(self.studio,key,pos,target,lens)
            self.scene.camera = obj
            path=f"previews/{asset_id}_{key}.png"
            if previews or (self.out/path).is_file():
                self.data["previews"].append(path)
        self.scene.camera = self.studio.objects[tuple(views)[0]]
        save(self.out/blend)
        if previews:
            for key,path in zip(views,self.data["previews"]):
                file = self.out/path
                file.parent.mkdir(exist_ok=True,parents=True)
                self.scene.camera = self.studio.objects[key]
                self.scene.render.filepath = str(file)
                bpy.ops.render.render(write_still=True)
        return self.data


def xyz_extents(size):
    return [size[0],size[2],size[1]]


def foundry(a):
    a.ground([(0,0,36,39)])
    for low,high,w in (((0,-10,-2),(0,-19.5,0),7),((0,10,-2),(0,19.5,0),7),
                       ((-9,0,-2),(-18,0,0),6),((9,0,-2),(18,0,0),6)):
        a.ramp(f"sink_ramp_{len(a.data['routes'])}",low,high,w)
    for s in (-1,1):
        a.deck(Deck(f"casting_balcony_{s}",s*43,10,11,62,7),supports=True,guard=True)
        a.ramp(f"casting_access_{s}",(s*43,-41,0),(s*43,-21,7),8)
        a.ramp(f"return_access_{s}",(s*43,60,0),(s*43,41,7),8)
        for i,y in enumerate((-13,13,36)):
            a.anchor(f"balcony_latch_{s}_{i}",(s*37.2,y,7.4),-s*pi/2)
        a.prop("pipe_supply",f"foundry_return_{s}",(s*48.2,33,7.43),pi/2,(4.8,1,1))
        a.station(f"casting_shutdown_{s}",(s*46.6,29,7),"PURGE")
    a.deck(Deck("press_hall",0,43,59,24,2.8),supports=True)
    for x in (-21,21):
        a.ramp(f"press_hall_access_{x}",(x,18,0),(x,31,2.8),6.3)
    a.press("press_no_17",(0,43,2.8),(2.8,1.8,1.91))
    a.sign("press_number","DIE 17", (0,36.09,20.4),3.0)
    a.sign("press_warning","LOCKOUT  /  HEAT EXCHANGER", (0,36.08,19.52),.59,style="yellow")
    for i,x in enumerate((-28,-16,16,28)):
        a.prop("reactor_stack",f"smelter_flue_{i}",(x,62,0),0,(.51,.51,1.12),
               solid=(7.75,7.75,17))
        a.prop("pipe_supply",f"hot_feed_{i}",(x,55,13),pi/2,(1.7,1.31,1.3))
    for i,x in enumerate((-24,24)):
        a.prop("door_blast",f"quench_blast_door_{i}",(x,77,0),0,(1.6,1.2,1.9))
        a.prop("mark_chevron",f"press_hatch_warning_{i}",(x,70,.02))
        a.prop("debris_spall",f"casting_dross_{i}",(x,-27,0),.16,(1.49,1.29,1))
        a.lamp(f"warm_exhaust_{i}",(x,40,9),(5200), (1,.16,.035),2.4)
    a.gantry("melt_hall_crane",-54,71,24,6.8,"oxide")
    a.gantry("exhaust_bridge",-53,58,34,5.9,"iron")
    for s in (-1,1):
        for j,x in enumerate((19,28,55)):
            a.prop("pipe_supply",f"quench_pipe_{s}_{j}",(s*x,50,6.9),
                   pi/2,(4.7,1.75,2))
        a.lamp(f"foundry_heatwash_{s}",(s*26,56,12),28000,(1,.13,.025),11.,(s*12,43,7))
    a.lamp("ram_tungsten",(0,34,16),33700,(1,.34,.077),10,(0,44,5))
    a.prop("decal_blood","drag_mark_south",(9,-24,0),.65,(2.8,1.5,1))
    a.sign("foundry_floor_id","01  /  SINK WORKS",(0,-29,.04),2.9,floor=True)
    a.marker_grid((0,-47,0),[("light",(-23,8,0)),("light",(23,8,0)),
                  ("heavy",(0,24,0)),("ranged",(-43,23,7)),("ranged",(43,23,7)),("boss",(0,7,-2))],
                  [("crusher_piston",(-26,1,0)),("crusher_piston",(26,1,0)),
                   ("explosive_barrel",(-15,26,0)),("explosive_barrel",(15,26,0)),
                   ("pinball_bumper",(-10.2,6.3,-2)),("pinball_bumper",(10.2,-6.3,-2)),
                   ("jump_pad",(-30,-9,0)),("jump_pad",(30,-9,0)),("portal",(0,-64,0))])
    a.route("grade_loop",[(-30,-30,0),(-30,25,0),(30,25,0),(30,-30,0)],10)
    a.route("upper_overwatch",[(43,-21,7),(43,41,7)],10)
    a.data["landmarks"] = ["press_no_17","smelter_flue_0","casting_balcony_1"]
    return dict(overview=((67,-72,54),(0,10,1),32), approach=((13,-35,5),(-1,41,8),28))


def maintenance(a):
    a.ground([(-26,2,24,32),(26,2,24,32)])
    for x in (-26,26):
        for s in (-1,1):
            a.ramp(f"sump_access_{x}_{s}",(x,2+s*7,-2),(x,2+s*16,0),6)
    a.deck(Deck("pump_spine",0,1,10,50,5.5),supports=True,guard=True)
    for s in (-1,1):
        a.ramp(f"spine_access_{s}",(0,1+s*44,0),(0,1+s*25,5.5),8)
        a.deck(Deck(f"service_overlook_{s}",s*52,0,8.0,74,6.1),supports=True)
        a.guard(f"service_outer_rail_{s}",(s*55.88,0,6.1),74,pi/2)
        a.guard(f"service_inner_rail_{s}",(s*48.12,0,6.1),60,pi/2)
        for y in (-16,20):
            a.anchor(f"service_hook_{s}_{y}",(s*47.9,y,6.4),-s*pi/2)
    for s in (-1,1):
        for j,y in enumerate((-32,-24,-16,-8,0,8,16,24,32)):
            x=s*64
            a.prop("ceiling_coffer",f"service_crown_{s}_{j}",(x,y,6.2))
            a.prop("wall_breached" if j in (2,5) else "wall_bulkhead",
                   f"tunnel_skin_{s}_{j}",(s*68,y,0),-s*pi/2,(1,1,.68))
            if j%2==0:
                a.prop("pipe_supply",f"sump_lines_{s}_{j}",(s*61,y,4.88),pi/2,(1.5,1.4,1.22))
                a.lamp(f"tunnel_lamp_{s}_{j}",(s*64,y,6.1),980,(.55,.82,1),.8)
        a.box_proxy(f"tunnel_rear_{s}",(s*68,0,4.5),(1.6,72,9))
        a.box_proxy(f"tunnel_roof_{s}",(s*64,0,8.05),(8,72,.6))
        for y in (-34,34):
            a.ramp(f"overlook_access_{s}_{y}",(s*33,y,0),(s*48,y,6.1),5.5)
        for j,y in enumerate((-31,32)):
            a.prop("vent_louver",f"pump_air_{s}_{j}",(s*66,y,0),-s*pi/2,(1.5,1.35,1.45))
        a.station(f"sump_override_{s}",(s*40,-20,0),"SUMP")
        a.prop("sign_warning",f"intake_warning_{s}",(s*40,28.2,0),0,(1.6,1.6,1.6))
        a.prop("vent_louver",f"intake_face_{s}",(s*27,31,0),0,(4.3,2.4,4.4),solid=(16.4,1.9,13.5))
        a.sign(f"intake_id_{s}",f"INTAKE {'A' if s<0 else 'B'}",(s*27,29.8,10.43),1.66)
        a.lamp(f"intake_signal_{s}",(s*27,27,8),3400,(.85,.33,.055),1.8)
    a.prop("pipe_supply","overhead_feed",(0,37,17),0,(7.8,1.7,1.4))
    a.prop("cable_catenary","overhead_service_lead",(0,36,12),0,(7.7,1.5,2))
    a.gantry("sump_return_gallery",-57,42,17,5.4,"iron")
    a.gantry("intake_crane",-55,48,27,4.9,"basalt")
    for s in (-1,1):
        for j,y in enumerate((-28,-1,23)):
            a.prop("light_caged",f"maintenance_route_light_{s}_{j}",
                   (s*67,y,3.0),-s*pi/2,(1.54,1.1,.88))
        a.lamp(f"maintenance_route_wash_{s}",(s*44,-23,5),3400,(.9,.44,.09),4.2)
    a.prop("decal_blood","drain_trace",(14,-12,0),-1.1,(3,1.2,1))
    a.marker_grid((0,-52,0),[("light",(-31,-6,-2)),("light",(31,-6,-2)),("heavy",(0,30,0)),
                  ("ranged",(0,14,5.5)),("ranged",(-52,12,6.1)),("boss",(11,38,0))],
                  [("crusher_piston",(-26,5,-2)),("crusher_piston",(26,5,-2)),
                   ("explosive_barrel",(11,-18,0)),("explosive_barrel",(-11,-18,0)),
                   ("pinball_bumper",(-31,10,-2)),("pinball_bumper",(31,10,-2)),
                   ("jump_pad",(-40,-10,0)),("jump_pad",(40,-10,0)),("portal",(0,-66,0))])
    a.route("service_bypass",[(64,-35,0),(64,35,0)],7)
    a.route("sump_crossover",[(0,-24,5.5),(0,26,5.5)],9.6)
    a.data["landmarks"] = ["intake_face_-1","intake_face_1","pump_spine"]
    return dict(overview=((-70,-71,48),(0,4,2),32),service=((61,-29,2.8),(65,16,3.42),21))


def containment(a):
    a.ground([])
    a.deck(Deck("registration_bridge",0,3,74,10,8),supports=True,guard=True)
    for s in (-1,1):
        a.ramp(f"bridge_access_{s}",(s*59,3,0),(s*37,3,8),8.6)
        a.deck(Deck(f"observation_platform_{s}",s*43,25,12,29,5),supports=True,guard=True)
        a.ramp(f"observation_access_{s}",(s*43,-8,0),(s*43,10.5,5),8)
        for y in (-18,18):
            a.socket("hazards",f"ICE_ZONE_{s}_{y}",(s*24,y,0),kind="ice_zone",size_m=[14,.1,25])
            f = Form()
            f.box((s*24,y,.008),(13.92,24.92,.025),"glass",chamfer=.85)
            a.part(f"cryo_ice_{s}_{y}",f)
        for i in range(4):
            x=s*(9+i*5.5)
            name=f"patient_cell_{s}_{i}"
            a.prop("pod_breached" if (i+s)%3==0 else "pod_sealed",name,(x,27,0),0,
                   (1.12,1.12,1.28),solid=(4.04,4.04,6.05))
            a.sign(name+"_serial",f"C {i+1+s*4:+03}",(x,24.32,.42),.31)
            if (i+s)%3==0:
                a.prop("decal_blood",name+"_trail",(x,23,0),pi/2,(1.2,1.01,1))
            a.lamp(name+"_status",(x,24.5,5.2),420,(.07,.7,1) if i%3 else (1,.12,.045),.61)
        for i,x in enumerate((12,31)):
            a.anchor(f"bridge_latch_{s}_{i}",(s*x,-2.22,8.41))
        a.station(f"cell_records_{s}",(s*3,25,0),"BIO FILES")
    a.deck(Deck("observation_glass_base",0,45,48,8,4.5),supports=True)
    f = Form()
    f.panel(0,47,9.5,49,10,1.22,"basalt",.95)
    for i in range(6):
        x=(i-2.5)*7.4
        f.panel(x,46.36,8.75,7.05,5.58,.20,"iron",.55)
        f.panel(x,46.19,8.75,6.44,4.88,.18,"glass",.42)
        f.panel(x,46.,8.62,6.22,.13,.12,"white",.06)
        f.panel(x,46.1,7.44,6.5,.22,.12,"iron",.06)
    a.part("observation_galleries",f)
    a.box_proxy("observation_window",(0,47,9.5),(49,1.33,10))
    a.sign("observation_legend","COLD REGISTRY  /  OBSERVATION",(0,46.28,12.45),1.28)
    a.prop("door_blast","isolation_gate",(0,76,0),0,(2.2,2,1.9))
    a.gantry("quarantine_roof",-46,48,18,7.4,"basalt")
    a.gantry("vent_plenum",-45,64,25,6.8,"iron")
    for s in (-1,1):
        a.prop("wall_breached",f"isolation_screen_{s}",(s*47,43,5),0,(1.7,1.2,1))
        a.prop("cable_catenary",f"ruptured_life_support_{s}",(s*17,22,9.1),0,(2.8,1.5,2.3))
        a.lamp(f"quarantine_red_{s}",(s*23,40,8.7),5400,(1.,.095,.03),3.1)
    a.lamp("underbridge_blue",(0,-.7,6.7),6500,(.08,.50,1),4.1)
    a.prop("cable_catenary","broken_services",(0,26,11),(0), (5.8,2.2,1.28))
    a.marker_grid((0,-46,0),[("light",(-14,12,0)),("light",(14,12,0)),("heavy",(0,20,0)),
                  ("ranged",(-21,3,8)),("ranged",(21,3,8)),("boss",(0,-20,0))],
                  [("laser_pylon",(-28,18,0)),("laser_pylon",(28,18,0)),
                   ("cryo_mine",(-23,-13,0)),("cryo_mine",(23,-13,0)),
                   ("explosive_barrel",(12,-28,0)),("explosive_barrel",(-12,-28,0)),
                   ("pinball_bumper",(-10,-4,0)),("pinball_bumper",(10,-4,0)),
                   ("jump_pad",(-33,-18,0)),("jump_pad",(33,-18,0)),("portal",(0,-66,0))])
    a.route("underbridge",[(0,-34,0),(0,23,0)],10)
    a.route("registration_crossing",[(-37,3,8),(37,3,8)],9.5)
    a.data["landmarks"] = ["observation_galleries","registration_bridge","patient_cell_1_2"]
    return dict(overview=((71,-72,53),(0,8,2),32),ward=((11,12,3.9),(0,33,5.5),22))


def crown(a):
    a.ground([(0,0,40,40)])
    for s in (-1,1):
        a.ramp(f"piston_trench_x_{s}",(s*12,0,-2),(s*20,0,0),6.6)
        a.ramp(f"piston_trench_y_{s}",(0,s*12,-2),(0,s*20,0),6.6)
        for j,y in enumerate((-29,29)):
            a.deck(Deck(f"capacitor_terrace_{s}_{j}",s*39,y,10,21,6.7),
                   supports=True,guard=True)
            a.ramp(f"terrace_access_{s}_{j}",(s*39,y+(27 if y<0 else -27),0),
                   (s*39,y+(10.5 if y<0 else -10.5),6.7),7)
            a.prop("pillar_buttress",f"field_pier_{s}_{j}",(s*25,y,0),0,
                   (1.55,1.55,1.52),solid=(4.38,4.38,17.7))
            a.anchor(f"pier_latch_{s}_{j}",(s*25,y-2,13.5),size=1.72)
            a.lamp(f"field_mark_{s}_{j}",(s*25,y-3.1,9),3900,(.84,.12,.34),2.2)
    a.prop("reactor_stack","crown_main",(0,0,-2),0,(1.31,1.31,1.24))
    core = Form()
    core.shell((0,0,-2),[(0,9.9),(1.15,9.9),(3.55,6.85),(19.48,7.63),
                         (22.26,4.61),(26.72,3.55)],"rubber",sides=12)
    core_proxy = a.part("COL_crown_main",core,group=a.collisions)
    a.data["collision_meshes"].append(dict(id=core_proxy.name,shape="trimesh",surface="ricochet"))
    for j in range(4):
        from math import cos,sin
        yaw=j*pi/2
        x,y=sin(yaw),-cos(yaw)
        bridge=Deck(f"reactor_service_arm_{j}",x*16,y*16,5.6 if j%2==0 else 16,
                    16 if j%2==0 else 5.6,9.5)
        a.deck(bridge,guard=True)
        a.anchor(f"crown_hook_{j}",(x*7.4,y*7.4,12.4),yaw,size=1.78)
        a.lamp(f"core_column_{j}",(x*8,y*8,11.4),7800,a.accent,2.3)
    a.gantry("busbar_bridge",-57,57,29,7.7,"iron")
    for s in (-1,1):
        a.prop("pipe_supply",f"induction_bus_{s}",(s*29,34,23),0,(6.6,2.55,2.2))
        a.lamp(f"rim_discharge_{s}",(s*32,21,25),21500,a.accent,11,(s*19,-4,4))
    a.press("aux_induction_bay",(0,49,0),(1.7,1.3,1.25))
    a.sign("aux_bay_label","INDUCTION  /  03",(0,44.08,11.7),1.28)
    a.station("load_shedding",(-13,-25,0),"SHED LOAD")
    a.prop("debris_spall","shattered_thermal_shield",(16,-24,0),2.42,(1.6,1.23,1))
    a.marker_grid((0,-47,0),[("light",(-27,-17,0)),("light",(27,-17,0)),("heavy",(0,29,0)),
                  ("ranged",(-39,29,6.7)),("ranged",(39,29,6.7)),("boss",(0,-29,0))],
                  [("gravity_well",(-16,-11,-2)),("gravity_well",(16,11,-2)),
                   ("explosive_barrel",(-24,-16,0)),("explosive_barrel",(24,-16,0)),
                   ("explosive_barrel",(24,16,0)),("explosive_barrel",(-24,16,0)),
                   ("pinball_bumper",(-17,12,-2)),("pinball_bumper",(17,-12,-2)),
                   ("jump_pad",(-16,-23,0)),("jump_pad",(16,23,0)),("portal",(0,-66,0))])
    a.route("slam_perimeter",[(-33,-19,0),(-30,19,0),(30,19,0),(33,-19,0)],8)
    a.route("high_service_transfer",[(39,-29,6.7),(16,0,9.5),(0,16,9.5),(-39,29,6.7)],5.4,
            "grapple_and_jump")
    a.data["landmarks"] = ["crown_main","field_pier_-1_0","aux_induction_bay"]
    return dict(overview=((67,-72,54),(0,0,3),32),pit=((20,-27,4.9),(0,0,11.5),24))


BUILDERS = dict(zip(ACTS,(foundry,maintenance,containment,crown)))


def build_map(key,out,previews,samples):
    arena = Arena(key,out)
    arena.boundary()
    views = BUILDERS[key](arena)
    arena.lamp("high_sodium",(-31,-22,45),42000,(.91,.75,.60),24,(-9,8,0))
    arena.lamp("cold_rim",(26,41,36),53000,(.28,.51,1),27,(0,5,5))
    arena.lamp("front_bounce",(33,-46,26),24000,(.52,.67,1),32,(0,4,0))
    arena.lamp("far_wall_bounce",(-28,6,21),19000,(.47,.56,.66),23,(0,72,10))
    return arena.complete(views,previews=previews,samples=samples)


def build_kit(out,previews,samples):
    scene = reset()
    specs = palette(out/"textures")
    models = collection("Environment modules")
    studio = collection("Kit cameras and lighting")
    proxies = collection("Module collision proxies")
    data = []
    placements = [
        ("wall_bulkhead",(-12,7,0)),("wall_breached",(-3.5,7,0)),("door_blast",(6,7,0)),
        ("pillar_buttress",(12.3,7,0)),("press_crosshead",(1,0,0)),("reactor_stack",(15,3,0)),
        ("pod_breached",(-13,0,0)),("pod_sealed",(-8,0,0)),("vent_louver",(-15,-5,0)),
        ("catwalk_deck",(10,-8,0)),("rail_guard",(10,-6,1.85)),("ramp_service",(3.5,-10,0)),
        ("stair_service",(-1.5,-10,0)),("terminal_service",(-5.1,-7.7,0)),("pipe_supply",(-11,-7.5,0)),
        ("debris_spall",(-8.4,-11,0)),("decal_blood",(-12.7,-9,0)),("mark_chevron",(-14,-12,0)),
        ("floor_tread",(11,-14,-.01)),("ceiling_coffer",(-7,6,12.2)),("beam_girder",(0,-14,0)),
        ("light_caged",(-12.5,6.07,8.5)),("anchor_grapple",(-3.5,6.05,8.5)),
        ("cable_catenary",(-3.55,-5,1.7)),("sign_warning",(-3.7,-6.6,.11)),
    ]
    pass_through = {"door_blast","stair_service","ramp_service","catwalk_deck"}
    nonsolid = {"decal_blood","mark_chevron","light_caged","anchor_grapple","cable_catenary","sign_warning"}
    for key,p in placements:
        group = collection(key)
        form = CATALOG[key]()
        model = bpy.data.objects.new(key,form.finish(key,specs))
        group.objects.link(model)
        path = f"kit/{key}.glb"
        export(out/path,(group,))
        verts = zip(*form.vertices)
        bounds = [(float(min(axis)),float(max(axis))) for axis in map(tuple,verts)]
        size = tuple(b-a for a,b in bounds)
        midpoint = tuple((a+b)/2 for a,b in bounds)
        row = dict(id=key,type="module",file=path,source="source/environment_kit.blend",
                   dimensions_m=xyz_extents(size),pivot=[0,0,0],collision=None)
        if key not in nonsolid:
            proxy = Form()
            if key == "ramp_service":
                proxy._add(form.vertices[:6],form.faces[:5],"rubber")
            elif key == "stair_service":
                proxy = Form()
                proxy._add([(-1.75,-1.9,0),(1.75,-1.9,0),(1.75,1.9,0),(-1.75,1.9,0),
                            (1.75,1.9,2.2),(-1.75,1.9,2.2)],
                           [(3,2,1,0),(0,1,4,5),(1,2,4),(0,5,3),(2,3,5,4)],"rubber")
            elif key == "catwalk_deck":
                proxy.box((0,0,1.77),(8,3.95,.23),"rubber")
            else:
                proxy.box(midpoint,size,"rubber")
            export_group = collection(f"Proxy {key}")
            name=f"COL_{key}"
            obj = bpy.data.objects.new(name,proxy.finish(name,specs))
            export_group.objects.link(obj)
            file=f"kit_collision/{key}.glb"
            export(out/file,(export_group,),collision=True)
            obj.location = p
            proxies.objects.link(obj)
            export_group.objects.unlink(obj)
            bpy.data.collections.remove(export_group)
            row["collision"]=dict(file=file,id=name,shape="trimesh" if key in pass_through else "cuboid")
            if key=="door_blast":
                row["collision"]["behavior"]="closed door only"
        model.location = p
        models.objects.link(model)
        group.objects.unlink(model)
        bpy.data.collections.remove(group)
        data.append(row)
    ground = Form()
    ground.box((0,0,-.63),(80,80,1.16),"basalt")
    obj = bpy.data.objects.new("Kit backdrop",ground.finish("Backdrop",specs))
    studio.objects.link(obj)
    scene.world = bpy.data.worlds.new("Studio")
    scene.world.color = (.28,.28,.28)
    render_setup(scene,samples,1260,810)
    light(studio,"Key",(-23,-21,27),(.93,.78,.61),63000,24,(0,0,3))
    light(studio,"Fill",(24,-18,16),(.54,.74,1),48000,19,(0,0,5))
    light(studio,"Rim",(3,15,25),(.67,.82,1),51000,19,(0,0,3))
    scene.camera = camera(studio,"kit_overview",(29,-35,27),(1,0,6.3),27)
    proxies.hide_render = proxies.hide_viewport = True
    save(out/"source/environment_kit.blend")
    if previews:
        (out/"previews").mkdir(exist_ok=True)
        scene.render.filepath = str(out/"previews/environment_kit.png")
        bpy.ops.render.render(write_still=True)
        for obj in (*models.objects,*studio.objects):
            obj.hide_render = True
        review = collection("Isolated module review")
        scene.render.resolution_x = scene.render.resolution_y = 320
        for row in data:
            model=models.objects[row["id"]]
            model.hide_render = False
            saved_position=model.location.copy()
            mesh_center=sum((Vector(v) for v in model.bound_box),Vector())/8
            model.location=-mesh_center
            span=max(row["dimensions_m"])
            scene.camera=camera(review,"Module camera",(span,-span*1.43,span*.84),(0,0,0),40)
            light(review,"Module key",(-span,-span*1.3,span),(.92,.8,.66),96*span**2,
                  span*1.2,(0,0,0))
            light(review,"Module rim",(span,span*.7,span*.8),(.43,.65,1),119*span**2,
                  span,(0,0,0))
            # Thin surface modules read better from steeper overhead.
            if row["id"] in ("floor_tread","decal_blood","mark_chevron"):
                scene.camera.location=(span*.33,-span*.4,span*1.8)
                point_at(scene.camera,(0,0,0))
            file=f"previews/modules/{row['id']}.png"
            (out/file).parent.mkdir(exist_ok=True)
            scene.render.filepath=str(out/file)
            bpy.ops.render.render(write_still=True)
            row["previews"]=[file]
            model.location=saved_position
            model.hide_render=True
            for obj in list(review.objects):
                bpy.data.objects.remove(obj,do_unlink=True)
    return data
