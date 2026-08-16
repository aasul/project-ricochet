"""Authored fracture, load paths and collapse for the representative casting bay."""

from mathutils import Vector

from kit import Form
from production import Asset, xyz
from utils.rigging import Pose, armature


STATES = ("intact", "light_damage", "heavy_damage", "failure", "destroyed")
PIER = "foundry_concrete_pier"
DECK = "foundry_hinged_catwalk"
WIDTH, DEPTH, HEIGHT = 1.36, 1.16, 3.20

# The profiles share boundary vertices. Each chunk has a closed, authored
# aggregate interior and can be swapped for its independently centered GLB.
PIER_GRID = (
    ((-.68, .18), (-.21, .18), (.21, .18), (.68, .18)),
    ((-.68, 1.03), (-.29, .92), (.39, 1.16), (.68, .79)),
    ((-.68, 2.29), (-.12, 1.89), (.25, 2.09), (.68, 2.45)),
    ((-.68, 3.00), (-.36, 3.00), (.39, 3.00), (.68, 3.00)),
)


def fracture_form(outline, gap=1, depth=DEPTH):
    form = Form()
    center = sum((Vector(p) for p in outline), Vector((0, 0))) / len(outline)
    contour = [center.lerp(Vector(p), gap) for p in outline]
    for i, (a, b) in enumerate(zip(contour, contour[1:] + contour[:1])):
        c = center.lerp(a.lerp(b, .48), .96)
        vertices = [(a.x, y, a.y) for y in (depth/2, -depth/2)]
        vertices += [(b.x, y, b.y) for y in (depth/2, -depth/2)]
        vertices += [(c.x, 0, c.y)]
        exterior = abs(outline[i][0]) == WIDTH/2 and outline[i][0] == outline[(i+1) % len(outline)][0]
        form._add(vertices, [(0, 2, 4), (2, 3, 4), (3, 1, 4), (1, 0, 4)],
                  "concrete" if exterior else "aggregate")
    face=(tuple(range(len(contour))),)
    form._add([(p.x, depth/2, p.y) for p in reversed(contour)], face, "concrete")
    form._add([(p.x, -depth/2, p.y) for p in contour], face, "concrete")
    return form


def pier_cells():
    return [(i, j, (row[i], row[i+1], upper[i+1], upper[i]))
            for j, (row, upper) in enumerate(zip(PIER_GRID, PIER_GRID[1:])) for i in range(3)]


def pier_chunk(out, i, j, outline):
    asset = Asset(out, f"pier_debris_{j}{i}", PIER, "detached")
    form = fracture_form(outline, .95)
    center = sum((Vector(p) for p in outline), Vector((0, 0))) / 4
    offset = Vector((center.x, 0, center.y))
    form.vertices = [Vector(v) - offset for v in form.vertices]
    asset.piece("aggregate_chunk", form)
    size = (max(p[0] for p in outline) - min(p[0] for p in outline), DEPTH,
            max(p[1] for p in outline) - min(p[1] for p in outline))
    asset.box("chunk", (0, 0, 0), tuple(.88*s for s in size))
    area = abs(sum(x*z1-x1*z for (x,z), (x1,z1) in zip(outline, outline[1:] + outline[:1]))) / 2
    asset.record.update(mass_kg=round(area*DEPTH*.90*2300), center_of_mass=[0, 0, 0],
                        fracture_slot=f"concrete_{j}{i}", source_position=xyz(offset))
    return asset.finish()


def pier_variant(out, state):
    asset = Asset(out, f"{PIER}_{state}", PIER, state)
    index = STATES.index(state)
    lost = (set(), set(), {(1, 1), (2, 1)}, {(i, j) for i in range(3) for j in (1, 2)},
            {(i, j) for i in range(3) for j in (1, 2)} - {(0, 1)})[index]
    base = Form()
    base.box((0, 0, .094), (1.65, 1.43, .188), "oxide", chamfer=.17)
    base.box((0, 0, .188), (1.49, 1.29, .12), "iron", chamfer=.083)
    for x in (-.65, .65):
        for y in (-.53, .53):
            base.beam((x, y, .205), (x, y, .266), .048, "steel", sides=6)
    asset.piece("foundation_shoe", base)
    damage_insets = (1, .99, .98, .94, .87)
    for i, j, outline in pier_cells():
        if (i, j) in lost:
            continue
        form = fracture_form(outline, damage_insets[index])
        if state == "destroyed" and (i, j) == (0, 1):
            form.vertices = [(x, y, (z - .8)*.25 + .87) for x, y, z in form.vertices]
        asset.piece(f"concrete_{j}{i}", form)
    reinforcement = Form()
    for x in (-.48, -.16, .18, .49):
        for y in (-.408, .4):
            if index < 3:
                points = [(x, y, .20), (x, y, 3.12)]
            else:
                t = 1.14 if index == 4 else 1.71
                points = [(x, y, .20), (x, y, .78), (x+.20, y-.14, t-.19),
                          (x+.37, y-.25, t)]
            reinforcement.pipe(points, .027, "steel", False)
            if index == 2:
                for z in (1.10, 1.28, 1.46, 1.64):
                    reinforcement.beam((x, y, z), (x, y, z+.024), .038, "oxide", sides=6)
    asset.piece("reinforcing_cage", reinforcement)
    if index <= 2:
        shoe = Form()
        shoe.box((0, 0, 3.085), (1.58, 1.36, .23), "iron", chamfer=.09)
        shoe.box((0, 0, 2.99), (1.45, 1.26, .07), "steel", chamfer=.045)
        for i in range(6):
            shoe.box((-.56+i*.224,-.694,3.085),(.105,.035,.13),"yellow",chamfer=.018,
                     rotation=(0,.46,0))
        asset.piece("load_head", shoe)
        asset.socket("support_top", (0, 0, HEIGHT), "structural_support", normal=(0, 0, 1))
    if index <= 1:
        access = Form()
        for x in (-.46, .46):
            access.box((x, -.601, 1.62), (.12, .122, 2.34), "iron", chamfer=.02)
        for rung in range(6):
            z = .59 + rung*.36
            access.beam((-.48, -.700, z), (.48, -.700, z), .045, "steel", sides=8)
            access.box((.41, -.743, z), (.11, .038, .063), "yellow", chamfer=.009)
        asset.piece("climb_rungs", access)
        asset.record["traversal"] = [dict(id="service_rungs", modes=["climb"], normal=[0, 0, 1],
                                          boundary=[xyz(p) for p in ((-.48,-.743,.55), (.48,-.743,.55),
                                                    (.48,-.743,2.48), (-.48,-.743,2.48))],
                                          invalidate_on=["heavy_damage", "failure", "destroyed"])]
        asset.box("pier", (0, 0, 1.60), (WIDTH, DEPTH, HEIGHT))
        for rung in range(6):
            asset.box(f"rung_{rung}", (0, -.700, .59+rung*.36), (.96, .1, .1), role="climb")
    elif index == 2:
        for j, (z, height) in enumerate(((.46,.9), (2.62,1.15))):
            asset.box(f"pier_remnant_{j}", (0, 0, z), (WIDTH, DEPTH, height))
        asset.box("pier_spine", (-.45, 0, 1.48), (.38, DEPTH, 1.28))
    else:
        asset.box("stump", (0, 0, .42), (1.45, 1.30, .84))
    asset.socket("damage_core", (.11, -.48, 1.55), "damage_region")
    asset.record.update(supports=DECK if index <= 2 else None,
                        debris=[f"pier_debris_{j}{i}" for i, j in sorted(lost)],
                        damage_region=dict(center=xyz((0, 0, 1.55)), size_m=[1.36, 1.45, 1.16]))
    return asset.finish()


def deck_form(start, end, broken=False):
    length = end-start
    center = (start+end)/2
    form = Form()
    form.box((center, 0, -.10), (length, 2.08, .20), "tread", chamfer=.075)
    for y in (-.95, .95):
        form.box((center,y,-.25), (length,.22,.26), "oxide", chamfer=.055)
        form.box((center,y,-.395), (length,.31,.088), "steel", chamfer=.048)
        for n in range(round(length/.27)):
            x = start+.10+n*.266
            form.box((x,y,-.035),(.114,.235,.078),"yellow",chamfer=.031,
                     rotation=(0,0,.39))
        for i, x in enumerate((start+.15, center, end-.15)):
            if broken and i == 2 and y < 0:
                form.beam((x,y,0),(x+.31,y-.24,.32),.048,"steel",sides=6)
                continue
            form.box((x,y,.07),(.23,.22,.14),"iron",chamfer=.039)
            form.beam((x,y,.11),(x,y,.99),.047,"steel",sides=8)
        endpost = end - (.73 if broken and y < 0 else .10)
        top = .51 if broken and y < 0 else .99
        form.pipe([(start+.12,y,.99),(center,y,.99),(endpost,y,top)],.044,"steel",False)
        form.beam((start+.12,y,.53),(endpost,y,.47 if broken else .53),.030,"oxide",sides=8)
    for i in range(round(length/.27)):
        x = start + .15 + i*.266
        form.box((x,0,.008),(.033,1.50,.016),"iron",chamfer=.01)
    return form


def platform(out, state):
    asset = Asset(out, f"{DECK}_{state}", DECK, state)
    if state == "inboard":
        asset.piece("inboard_deck", deck_form(.19,2.11))
        asset.box("deck_inboard",(1.16,0,-.13),(1.94,2.08,.29))
        for y in (-.95,.95):
            asset.box(f"rail_{y:+g}",(1.16,y,.76),(1.94,.10,.45),role="guardrail")
        asset.record.update(mass_kg=455,center_of_mass=xyz((1.16,0,-.10)))
        return asset.finish()
    if state == "detached_section":
        asset.piece("rail_and_deck", deck_form(-1.06, 1.06, True))
        asset.box("deck", (0,0,-.13), (2.12,2.08,.29))
        asset.record.update(mass_kg=455, center_of_mass=xyz((0,0,-.10)))
        return asset.finish()
    if state == "broken_rail":
        rail = Form()
        rail.pipe([(-.68,0,.13),(-.05,-.13,-.04),(.63,.075,.12)],.049,"steel",False)
        rail.beam((-.34,-.08,.012),(-.43,.16,-.34),.045,"oxide",sides=6)
        asset.piece("bent_rail", rail)
        asset.box("rail", (0,0,0), (1.32,.22,.24))
        asset.record.update(mass_kg=21, center_of_mass=xyz((0,0,-.05)))
        return asset.finish()
    rig = armature("catwalk_hinge", {"frame": ((0,0,0),(0,0,.4),None),
                                      "deck_hinge": ((0,0,0),(0,1,0),"frame"),
                                      "deck_split": ((2.12,0,0),(2.12,1,0),"deck_hinge")})
    shoe = Form()
    shoe.box((0,0,-.10),(.48,2.38,.43),"iron",chamfer=.055)
    shoe.beam((0,-1.22,0),(0,1.22,0),.12,"steel",sides=12)
    for y in (-1.13, 1.13):
        shoe.beam((0,y-.05,0),(0,y+.05,0),.185,"oxide",sides=10)
    asset.piece("mounting_hinge", shoe, bone=(rig, "frame"))
    asset.piece("deck_inboard", deck_form(.19,2.11), bone=(rig,"deck_hinge"))
    asset.piece("deck_outboard", deck_form(2.13,4.24,state != "intact"),
                origin=(2.12,0,0), bone=(rig,"deck_split"))
    asset.box("deck_inboard", (1.16,0,-.13), (1.94,2.08,.29), follows="deck_hinge")
    asset.box("deck_outboard", (3.18,0,-.13), (2.12,2.08,.29), follows="deck_split")
    for y in (-.95, .95):
        asset.box(f"rail_inboard_{y:+g}", (1.16,y,.76), (1.94,.10,.45),
                  role="guardrail", follows="deck_hinge")
        if state == "intact" or y > 0:
            asset.box(f"rail_outboard_{y:+g}", (3.18,y,.76), (2.12,.10,.45),
                      role="guardrail", follows="deck_split")
    asset.socket("hinge_axis", (0,0,0), "hinge", normal=(0,1,0), bone=(rig,"frame"))
    asset.socket("support_bearing", (3.60,0,-.43), "structural_bearing", bone=(rig,"deck_split"))
    asset.socket("grapple_end", (4.18,0,-.08), "grapple", bone=(rig,"deck_split"))
    asset.record.update(requires_support=PIER, mass_kg=910, center_of_mass=xyz((2.23,0,-.10)),
                        detached=[f"{DECK}_detached_section", f"{DECK}_broken_rail"],
                        retained_deck=f"{DECK}_inboard", split_origin=xyz((3.18,0,0)),
                        traversal=[dict(id="catwalk_deck", modes=["walk","mantle"], normal=[0,1,0],
                                        boundary=[xyz(p) for p in ((.24,-.84,.015),(4.19,-.84,.015),
                                                  (4.19,.84,.015),(.24,.84,.015))],
                                        invalidate_on=["support_lost", "deck_detached"])],
                        movement_bounds_degrees=[0, 57], runtime_owns_motion=True)
    if state != "intact":
        asset.animate(rig,"hinged_collapse_reference",38,{
            "deck_hinge": {0:Pose(), 3:Pose(angles=(0,-2,0)),7:Pose(angles=(0,3,0)),
                           14:Pose(angles=(0,17,0)), 23:Pose(angles=(0,44,0)),
                           29:Pose(angles=(0,57,0)), 33:Pose(angles=(0,51,0)),
                           38:Pose(angles=(0,53,0))},
            "deck_split": {0:Pose(), 12:Pose(angles=(0,-4,0)), 24:Pose(angles=(0,11,0)),
                           30:Pose(angles=(0,-13,0)), 38:Pose(angles=(0,-9,0))},
        }, "seated", "hanging", events={"support_lost":3,"hinge_stop_impact":29},
          root_motion="reference_only_runtime_hinge_and_detach")
        asset.animate(rig,"partial_collapse_reference",24,{
            "deck_hinge": {0:Pose(), 7:Pose(angles=(0,5,0)), 15:Pose(angles=(0,13,0)),
                           24:Pose(angles=(0,10,0))},
            "deck_split": {0:Pose(), 5:Pose(angles=(0,-3,0)), 14:Pose(angles=(0,62,0)),
                           19:Pose(angles=(0,79,0)),24:Pose(angles=(0,71,0))},
        }, "seated", "outboard_drop", events={"support_lost":2,"deck_split":9},
          root_motion="reference_only_runtime_hinge_and_detach")
    return asset.finish(rig)


def build(out):
    records = [pier_variant(out, state) for state in STATES]
    records.extend(pier_chunk(out, i, j, outline) for i, j, outline in pier_cells())
    records.extend(platform(out, state) for state in ("intact", "damaged", "inboard", "detached_section", "broken_rail"))
    return records
