"""Representative casting-bay layer and editable presentation scenes."""

import bpy

from arenas import camera, collection, light, render_setup, reset, save
from kit import Form
from machinery import FAN, TERMINAL
from production import Asset, select_take, xyz
from structures import DECK, PIER, STATES


ROOM = "roadmap_casting_bay"
ACTOR = "evolution_berserker"


def bay(out):
    asset = Asset(out, ROOM, "arena_reference")
    floor = Form()
    for y in (-6,-2,2,6):
        for x in (-6,-2,2,6):
            floor.box((x,y,-.19),(3.98,3.98,.38),"tread",chamfer=.08)
            for s in (-1,1):
                floor.box((x+s*1.86,y,.005),(.038,3.87,.014),"iron")
    for y in (-3.75,3.75):
        for x in (-6.2,6.2):
            floor.stripes(x,y,.014,1.63,6,floor=True)
    asset.piece("floor_sections",floor)
    asset.box("grade",(0,0,-.19),(16,16,.38))
    for s in (-1,1):
        flank = Form()
        x = s*7.85
        flank.box((x,1.7,2.30),(.30,12.5,4.60),"basalt",chamfer=.092)
        for y in (-4.18,-1.33,1.52,4.37,7.19):
            flank.box((x-s*.11,y,2.24),(.41,.31,4.48),"oxide",chamfer=.06)
            flank.box((x-s*.34,y,3.83),(.12,.14,.88),"light",chamfer=.047)
        for z in (.34,2.95,4.42):
            flank.box((x-s*.16,1.7,z),(.34,12.37,.35),"iron",chamfer=.051)
        asset.piece(f"flank_{s}",flank)
        asset.box(f"flank_{s}",(x,1.7,2.30),(.30,12.5,4.60))
    bulkhead = Form()
    for x in (-6,-2,2,6):
        bulkhead.panel(x,7.84,2.78,3.98,5.55,.33,"basalt",.20)
        bulkhead.panel(x,7.62,2.95,3.68,4.33,.22,"iron",.29)
        bulkhead.panel(x,7.47,2.92,3.37,3.84,.12,"tread",.44)
        for z in (.48,4.35,4.66):
            bulkhead.panel(x,7.34,z,3.13,.11,.19,"oxide",.037)
        bulkhead.panel(x,7.26,4.93,2.01,.088,.064,"light",.032)
    bulkhead.pipe([(-7.4,7.22,5.06),(-6.9,7.22,5.38),(6.8,7.22,5.38),(7.45,7.22,4.70)],.141,"oxide")
    asset.piece("service_bulkhead",bulkhead)
    asset.box("service_bulkhead",(0,7.84,2.78),(16,.33,5.55))
    balcony = Form()
    balcony.box((-6,1.55,3.49),(3.83,3.50,.28),"tread",chamfer=.072)
    for y in (.20,2.90):
        balcony.box((-6.15,y,1.74),(.36,.38,3.47),"oxide",chamfer=.062)
        balcony.box((-6.15,y,.12),(.73,.76,.24),"iron",chamfer=.092)
        balcony.beam((-6.15,y,.58),(-4.32,y,3.38),.087,"steel",sides=8)
    for y in (.17,2.90):
        balcony.beam((-7.62,y,4.60),(-4.11,y,4.60),.048,"steel",sides=8)
        for x in (-7.59,-5.90,-4.11):
            balcony.beam((x,y,3.63),(x,y,4.60),.047,"steel",sides=8)
    asset.piece("independent_landing",balcony)
    asset.box("independent_landing",(-6,1.55,3.49),(3.83,3.50,.28))
    for point in ((-6.15,.2,1.74),(-6.15,2.9,1.74)):
        asset.box(f"landing_foot_{point[1]}",point,(.36,.38,3.48))

    frames = Form()
    for x in (-2.9,2.9):
        frames.box((x,-6.77,.054),(.59,1.48,.108),"yellow",chamfer=.038)
        frames.box((x,-6.77,.066),(.26,1.38,.061),"iron",chamfer=.023)
    asset.piece("approach_marks",frames)
    pier_at, deck_at = (-.48,1.55,0), (-4.08,1.55,3.63)
    instances = [
        dict(id="bay_support", asset=f"{PIER}_intact", origin=xyz(pier_at), role="support"),
        dict(id="bay_catwalk", asset=f"{DECK}_intact", origin=xyz(deck_at), role="supported_deck"),
        dict(id="bay_fan", asset=f"{FAN}_guarded", origin=xyz((4.55,6.46,0)), role="hazard"),
        dict(id="bay_contract", asset=f"{TERMINAL}_blood", origin=xyz((5.58,1.5,0)), role="contract"),
        dict(id="bay_evolution", asset=ACTOR, origin=xyz((2.7,2.9,0)), role="enemy_preview"),
    ]
    asset.socket("bay_entry",(0,-7.2,.02),"entry",normal=(0,-1,0))
    asset.socket("west_egress",(-6.2,-4.5,.02),"egress")
    asset.socket("east_egress",(6.2,-4.5,.02),"egress")
    asset.socket("spawn_east",(3.5,4.0,.02),"spawn")
    asset.socket("spawn_west",(-5.75,5.75,.02),"spawn")
    asset.record.update(instances=instances,
                        supports=[dict(id="bearing_a",provider="bay_support",socket="support_top",
                                       dependent="bay_catwalk",bearing="support_bearing",
                                       retained_hinge="independent_landing",on_failure="invalidate_and_release")],
                        routes=[dict(id="entry_to_east",required=True,min_width_m=2.5,
                                     waypoints=[xyz(p) for p in ((0,-7.2,0),(4,-6.0,0),(6.2,-4.5,0))]),
                                dict(id="entry_to_west",required=True,min_width_m=2.5,
                                     waypoints=[xyz(p) for p in ((0,-7.2,0),(-4,-6.0,0),(-6.2,-4.5,0))]),
                                dict(id="upper_lane",required=False,depends_on=["bearing_a"],
                                     waypoints=[xyz(p) for p in ((-6.2,1.55,3.63),(0.07,1.55,3.63))])])
    return asset.finish()


def append_visual(out, asset_id, position=(0,0,0), yaw=0, take=None, hidden=()):
    with bpy.data.libraries.load(str(out / "source" / f"{asset_id}.blend"), link=False) as (_, dest):
        dest.collections = ["Visual"]
    visual = dest.collections[0]
    bpy.context.scene.collection.children.link(visual)
    visual.name = asset_id
    anchor = bpy.data.objects.new(f"stage_{asset_id}", None)
    visual.objects.link(anchor)
    anchor.location,anchor.rotation_euler.z = position,yaw
    for obj in visual.objects:
        if obj != anchor and obj.parent is None:
            obj.parent = anchor
        name = obj.name.split(".")[0]
        if name in hidden:
            obj.hide_render = True
            obj.hide_set(True)
        if obj.type == "ARMATURE" and obj.animation_data:
            select_take(obj,take)
    return anchor


def studio(scene, position, target, lens, width=1100, height=646):
    render_setup(scene,12,width,height)
    scene.render.fps = 24
    scene.frame_start = 0
    scene.world = bpy.data.worlds.new("Casting bay atmosphere")
    scene.world.use_nodes = True
    background = scene.world.node_tree.nodes.get("Background")
    background.inputs["Color"].default_value = (.17,.24,.33,1)
    background.inputs["Strength"].default_value = .35
    review = collection("Review cameras and lighting")
    scene.camera = camera(review,"Review camera",position,target,lens)
    for name,point,color,energy,size,aim in (
        ("Overhead cold",(4,-2,10),(.66,.82,1),2250,7,(0,2,0)),
        ("Foundry opening",(-4,-5,6),(1,.59,.29),2500,5,(-1,1,1.7)),
        ("Rear edge",(1.5,6,7),(.30,.68,1),3100,4,(1,1,1.6)),
        ("Softbox",(1,-7,4),(.79,.87,1),690,6,(0,2,1.5)),
    ):
        light(review,name,point,color,energy,size,aim)


def render(out, scene, name, frame):
    path = out / "previews" / f"{name}.png"
    path.parent.mkdir(parents=True, exist_ok=True)
    scene.frame_set(frame)
    scene.render.filepath = str(path)
    if bpy.ops.render.render(write_still=True) != {"FINISHED"}:
        raise RuntimeError(f"Render failed for {name}")
    return str(path.relative_to(out))


def save_review(out, scene, name, frames):
    scene.frame_end = max(frames)
    scene.frame_set(frames[0])
    path = f"source/reviews/{name}.blend"
    save(out / path)
    return dict(id=name,source=path,previews=[render(out,scene,f"{name}_{frame:03}",frame) for frame in frames])


def assembly_review(out, room, collapse=False):
    scene = reset()
    append_visual(out,ROOM)
    for item in room["instances"]:
        x,z,y = item["origin"]
        key,take,yaw,hidden = item["asset"],None,0,()
        if item["role"] == "enemy_preview":
            yaw,take,hidden = .21,"rage_activate",("breakaway_core_guard",)
        if item["role"] == "hazard":
            key,take = f"{FAN}_exposed","startup"
        if item["role"] == "contract":
            yaw,take = -.15,"activate"
        if collapse and item["role"] == "support":
            key = f"{PIER}_failure"
        if collapse and item["role"] == "supported_deck":
            key,take = f"{DECK}_damaged","hinged_collapse_reference"
        append_visual(out,key,(x,-y,z),yaw,take,hidden)
    name = "bay_collapse" if collapse else "casting_bay"
    if collapse:
        studio(scene,(4.8,-7.4,4.3),(-2.6,1.55,2.40),50,920,618)
    else:
        studio(scene,(8.7,-16.7,13.9),(-.30,1.4,1.45),43)
    return save_review(out,scene,name,[4,17,31] if collapse else [23])


def details(out):
    results = []
    scene = reset()
    base = Asset(out,"review_floor","review",scene=scene)
    floor = Form()
    floor.box((0,1,-.145),(16,8,.29),"iron",chamfer=.12)
    base.piece("floor",floor)
    for i,state in enumerate(STATES):
        append_visual(out,f"{PIER}_{state}",((i-2)*2.30,0,0),-.12)
    studio(scene,(3.1,-16,6),(0,0,1.43),53,1250,520)
    results.append(save_review(out,scene,"pier_damage_progression",[0]))

    scene = reset()
    base = Asset(out,"review_floor","review",scene=scene)
    floor = Form()
    floor.box((0,.8,-.11),(15,7,.22),"iron",chamfer=.12)
    base.piece("floor",floor)
    for x,state in ((-4,"guarded"),(0,"exposed"),(4,"failed")):
        append_visual(out,f"{FAN}_{state}",(x,0,0),.15,"normal_rotation" if state != "failed" else None)
    studio(scene,(.3,-14.7,5.25),(0,0,1.58),42,1250,530)
    results.append(save_review(out,scene,"fan_assemblies",[5]))

    scene = reset()
    base = Asset(out,"review_floor","review",scene=scene)
    floor = Form()
    floor.box((0,.8,-.11),(12,6,.22),"iron",chamfer=.13)
    base.piece("floor",floor)
    append_visual(out,ACTOR,(-2.6,0,0),.24,"rage_idle")
    append_visual(out,ACTOR,(0,0,0),.15,"rage_activate",("breakaway_core_guard",))
    append_visual(out,ACTOR,(2.6,0,0),-.3,"rage_activate",("breakaway_core_guard","rage_pauldron_R"))
    studio(scene,(.15,-11.8,3.83),(0,0,1.24),48,1120,460)
    results.append(save_review(out,scene,"berserker_rage",[0,21,35]))
    return results


def build(out):
    room = bay(out)
    return {"assets":[room],"reviews":[assembly_review(out,room),assembly_review(out,room,True),*details(out)]}
