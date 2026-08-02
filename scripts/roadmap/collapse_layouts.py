"""Optional bridge and machinery collapse assemblies."""

from math import radians

from arenas import reset
from kit import Form
from production import Asset, xyz
from review import append_visual, save_review, studio
from structures import PIER, deck_form


def released_body(out, kind):
    is_bridge = kind == "bridge"
    half_length = 2.85 if is_bridge else 1.65
    asset = Asset(out, f"foundry_{kind}_release_body", "collapse_body", "seated")
    asset.piece("deck", deck_form(-half_length, half_length))
    asset.box("deck", (0, 0, -.22), (half_length * 2, 2.08, .44))
    for side in (-1, 1):
        asset.box(f"rail_{side}", (0, side * .95, .73), (half_length * 2, .11, .55),
                  role="guardrail")
    if not is_bridge:
        machine = Form()
        machine.box((0, 0, .19), (1.78, 1.39, .38), "oxide", chamfer=.13)
        machine.beam((-.65, 0, .74), (.65, 0, .74), .53, "tread", sides=12)
        for x in (-.71, .71):
            machine.beam((x-.08, 0, .74), (x+.08, 0, .74), .56, "steel", sides=12)
            machine.beam((x, 0, .74), (x*1.32, 0, .74), .29, "oxide", sides=10)
        machine.pipe([(-.45, 0, 1.14), (-.45, -.32, 1.37), (.50, -.32, 1.37),
                      (.58, -.43, 1.03)], .085, "iron", False)
        machine.panel(0, -.53, .78, .47, .22, .077, "yellow", .046)
        asset.piece("pump_and_skid", machine)
        asset.box("pump", (0, 0, .75), (1.78, 1.39, 1.28))
        asset.socket("pump_impact", (0, 0, .75), "impact")
    bearings = (-1.92, 1.92) if is_bridge else (0,)
    for index, x in enumerate(bearings):
        asset.socket(f"seat_{index}", (x, 0, -.44), "structural_bearing")
    asset.socket("grapple_edge", (-half_length+.12, 0, -.08), "grapple")
    asset.record.update(mass_kg=1050 if is_bridge else 1360,
                        center_of_mass=xyz((0, 0, -.10 if is_bridge else .41)),
                        motion_owned_by_runtime=True)
    return asset.finish()


def layout(out, kind):
    asset = Asset(out, f"roadmap_{kind}_collapse", "collapse_layout")
    floor = Form()
    floor.box((0, 0, -.20), (16, 13, .40), "tread", chamfer=.085)
    asset.box("floor", (0, 0, -.20), (16, 13, .40))
    for side in (-1, 1):
        y = side * 4.60
        for x in (-7, -5, -3, -1, 1, 3, 5, 7):
            floor.box((x, y, .008), (.21, .11, .016), "yellow", chamfer=.02)
        asset.socket(f"egress_{side}", (side * 6.8, y, .02), "egress")
    asset.piece("grade_floor_and_bypass_marks", floor)
    is_bridge = kind == "bridge"
    if is_bridge:
        landing = Form()
        for side in (-1, 1):
            x = side * 4.30
            landing.box((x, 0, 3.49), (2.84, 2.42, .30), "iron", chamfer=.08)
            landing.box((x, 0, 1.67), (.46, 1.99, 3.33), "oxide", chamfer=.078)
            asset.box(f"landing_{side}", (x, 0, 3.49), (2.84, 2.42, .30))
            asset.box(f"permanent_leg_{side}", (x, 0, 1.67), (.46, 1.99, 3.33))
        asset.piece("independent_landings", landing)
    instances = [dict(id="release_body", asset=f"foundry_{kind}_release_body",
                      origin=xyz((0, 0, 3.64)), role="supported_deck")]
    supports = []
    for index, x in enumerate((-1.92, 1.92) if is_bridge else (0,)):
        provider = f"pier_{index}"
        instances.append(dict(id=provider, asset=f"{PIER}_intact",
                              origin=xyz((x, 0, 0)), role="support"))
        supports.append(dict(id=f"bearing_{index}", provider=provider, socket="support_top",
                             dependent="release_body", bearing=f"seat_{index}",
                             on_failure="invalidate_and_release"))
    routes = [
        dict(id=f"grade_bypass_{side}", required=True, min_width_m=2.5,
             waypoints=[xyz((x, side * 4.60, 0)) for x in (-6.8, 0, 6.8)])
        for side in (-1, 1)
    ]
    if is_bridge:
        routes.append(dict(id="upper_bridge", required=False,
                           depends_on=[edge["id"] for edge in supports],
                           waypoints=[xyz((x, 0, 3.64)) for x in (-5.2, 5.2)]))
    asset.record.update(instances=instances, supports=supports, routes=routes,
                        release_requires="all_bearings_lost")
    return asset.finish()


def collapse_review(out, room, kind):
    scene = reset()
    append_visual(out, room["id"])
    for item in room["instances"][1:]:
        x, y, z = item["origin"]
        intact = append_visual(out, item["asset"], (x, -z, y))
        damaged = append_visual(out, f"{PIER}_failure", (x, -z, y))
        for anchor, start, end in ((intact, 1, 0), (damaged, 0, 1)):
            for frame, scale in ((0, start), (6, start), (7, end)):
                anchor.scale = (scale,) * 3
                anchor.keyframe_insert(data_path="scale", frame=frame)
    body = append_visual(out, room["instances"][0]["asset"], (0, 0, 3.64))
    drop = ((0, 0, 3.64, 0), (7, 0, 3.64, 0), (15, 1.01, 2.57, -11),
            (24, 1.88, .96, 10), (29, 1.97, .60, -2), (34, 1.98, .44, 0))
    for frame, offset, height, tilt in drop:
        body.location.y, body.location.z = offset, height
        body.rotation_euler.y = radians(tilt)
        body.keyframe_insert(data_path="location", frame=frame)
        body.keyframe_insert(data_path="rotation_euler", frame=frame)
    studio(scene, (6.9, -12, 7.4), (0, 0, 1.75), 43, 850, 525)
    return save_review(out, scene, f"{kind}_support_collapse", [0, 15, 34])


def build(out):
    assets, reviews = [], []
    for kind in ("bridge", "machinery"):
        assets.append(released_body(out, kind))
        room = layout(out, kind)
        assets.append(room)
        reviews.append(collapse_review(out, room, kind))
    return dict(assets=assets, reviews=reviews)
