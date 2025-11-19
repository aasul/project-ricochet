"""Stage and render the Project Ricochet key art.

blender --background --python scripts/render_key_art.py -- --mode preview
blender --background --python scripts/render_key_art.py -- --mode final --only 01,03
"""

import argparse
import json
from math import cos, pi, sin
from pathlib import Path
import random
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from key_art_studio import (
    Models, atmosphere, audit, box, build_settled_pile, camera, facet, light,
    material, rod, select_device, studio,
)

ROOT = Path(__file__).resolve().parents[1]
WARM = (1, .23, .055)
COOL = (.13, .57, 1)
RED = (1, .048, .026)


class Set:
    def __init__(self, scene, seed, asset_dir):
        self.scene = scene
        self.rng = random.Random(seed)
        self.models = Models(asset_dir)
        self.model = self.models.place
        self.steel = material("Blackened forged steel", (.08, .108, .13), metallic=.72, texture=True)
        self.edge = material("Scuffed steel", (.23, .27, .29), metallic=.6, roughness=.32, texture=True)
        self.stone = material("Slag and broken concrete", (.097, .079, .067), metallic=.15, texture=True)
        self.brass = material("Heat stained brass", (.42, .19, .047), metallic=.68, texture=True)
        self.coal = material("Deep oxide", (.027, .036, .043), metallic=.26)
        self.orange = material("Molten orange", (1, .135, .016), emission=6.5)
        self.gold = material("Sparking hot metal", (1, .52, .085), emission=8)
        self.blue = material("Ion cyan", (.035, .46, 1), emission=4.2)
        self.white = material("White-hot arc", (.35, .79, 1), emission=8)

    def floor(self, size=(38, 38), seams=True):
        base = box("Slag floor", (0, 3, -.32), (*size, .64), self.stone, .065)
        if seams:
            for x in (-6, -3.8, 3.8, 6):
                box("Recessed steel track", (x, 1, .004), (.09, 26, .026), self.steel, .01)
                for y in range(-9, 14, 3):
                    box("Recessed track light", (x, y, .024), (.08, .42, .025), self.orange, .01)
        return base

    def frame(self, y, span, height, *, hot=False):
        for side in (-1, 1):
            x = side * span
            box("Foundry pier", (x, y, height / 2), (1.32, 1.52, height), self.steel)
            box("Pier foot", (x, y, .28), (1.85, 2, .56), self.stone)
            box("Architectural light channel", (x - side * .32, y - .77, height * .55),
                (.095, .045, height * .72), self.orange if hot else self.blue)
            rod("Diagonal truss", (x, y, height * .65), (x * .63, y, height), .19, self.edge, sides=4)
            for z in (1.2, height * .48, height * .78):
                box("Pier clamp", (x, y, z), (1.54, 1.67, .2), self.edge)
        box("Overhead crossbeam", (0, y, height), (2 * span + 1.5, 1.38, .52), self.steel)
        box("Crossbeam inset", (0, y - .70, height), (2 * span, .035, .075), self.coal, .012)

    def walls(self, extent=13):
        for x in range(-extent, extent + 1, 2):
            h = self.rng.uniform(6, 11)
            box("Foundry wall panel", (x, 12, h / 2), (1.92, 1.25, h), self.steel)
            box("Vented facade", (x, 11.31, 2.1), (1.25, .12, 1.25), self.coal)
            for z in (1.8, 2.1, 2.4):
                box("Vent louver", (x, 11.22, z), (1.08, .12, .08), self.edge)

    def flicker(self, center, radius, count, *, direction=(0, 0, 1), blue=False, stretch=1):
        """One mesh of individual emissive icosahedra keeps the sparks easy to edit."""
        mesh = bpy.data.meshes.new("Spark geometry")
        source = facet("Spark template", (0, 0, 0), (1, 1, 1), self.gold, 1)
        coords = [v.co.copy() for v in source.data.vertices]
        faces = [tuple(face.vertices) for face in source.data.polygons]
        bpy.data.objects.remove(source, do_unlink=True)
        verts, polygons = [], []
        vector = Vector(direction).normalized()
        rot = vector.to_track_quat("Z", "Y")
        for _ in range(count):
            p = Vector(center) + Vector(tuple(self.rng.gauss(0, d / 2.2) for d in radius))
            s = self.rng.uniform(.012, .044)
            start = len(verts)
            verts.extend(p + rot @ Vector((v.x * s, v.y * s, v.z * s * stretch)) for v in coords)
            polygons.extend(tuple(start + i for i in face) for face in faces)
        mesh.from_pydata(verts, [], polygons)
        obj = bpy.data.objects.new("Ion sparks" if blue else "Airborne embers", mesh)
        bpy.context.collection.objects.link(obj)
        mesh.materials.append(self.white if blue else self.gold)

    def chips(self, center, count, radius, *, airborne=False):
        names = ("debris_armor_plate", "debris_core_shard", "debris_piston",
                 "debris_spike_cluster", "debris_rusted_cube", "debris_vent")
        for _ in range(count):
            theta = self.rng.random() * 2 * pi
            distance = radius * self.rng.random() ** .6
            z = max(.07, center[2] + self.rng.uniform(-1, 1) * distance * .65) if airborne else .006
            self.model(self.rng.choice(names), (center[0] + distance * cos(theta),
                       center[1] + distance * sin(theta), z), scale=self.rng.uniform(.65, 2.35),
                       rotation=tuple(self.rng.uniform(-150, 150) for _ in range(3)), ground=not airborne)

    def smoke(self, center, scale):
        """A soft, noise-broken local plume for barrels and charged props."""
        mat = bpy.data.materials.new("Rising smoke")
        tree = mat.node_tree
        tree.nodes.clear()
        tex = tree.nodes.new("ShaderNodeTexCoord")
        noise = tree.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 4.6
        noise.inputs["Detail"].default_value = 3
        distance = tree.nodes.new("ShaderNodeVectorMath")
        distance.operation = "DISTANCE"
        distance.inputs[1].default_value = (.5, .5, .5)
        falloff = tree.nodes.new("ShaderNodeMapRange")
        falloff.inputs["From Min"].default_value = .15
        falloff.inputs["From Max"].default_value = .49
        falloff.inputs["To Min"].default_value = 1
        falloff.inputs["To Max"].default_value = 0
        multiply = tree.nodes.new("ShaderNodeMath")
        multiply.operation = "MULTIPLY"
        density = tree.nodes.new("ShaderNodeMath")
        density.operation = "MULTIPLY"
        density.inputs[1].default_value = 1.18
        volume = tree.nodes.new("ShaderNodeVolumePrincipled")
        volume.inputs["Color"].default_value = (.36, .41, .49, 1)
        volume.inputs["Anisotropy"].default_value = .5
        out = tree.nodes.new("ShaderNodeOutputMaterial")
        for source, target in ((tex.outputs["Generated"], noise.inputs[0]),
                               (tex.outputs["Generated"], distance.inputs[0]),
                               (distance.outputs["Value"], falloff.inputs[0]),
                               (falloff.outputs[0], multiply.inputs[0]),
                               (noise.outputs["Fac"], multiply.inputs[1]),
                               (multiply.outputs[0], density.inputs[0]),
                               (density.outputs[0], volume.inputs["Density"]),
                               (volume.outputs[0], out.inputs["Volume"])):
            tree.links.new(source, target)
        facet("Smoke plume", center, scale, mat, 3)

    def rig(self, target, *, warm=(-3, -4, 1), cool=(3, 5, 6), power=1,
            fill=True, warm_color=WARM, cool_color=COOL):
        light("Molten underlight", "AREA", warm, warm_color, 2250 * power, target=target, size=3.25)
        light("Hard cyan edge", "SPOT", cool, cool_color, 5100 * power, target=target, size=.34, angle=70)
        if fill:
            light("Cool bounce", "AREA", (target[0] + 4, target[1] - 4, target[2] + 3),
                  (.48, .67, 1), 390 * power, target=target, size=5)

    def air(self, density=.016, *, center=(0, 3, 5), size=(32, 34, 14)):
        atmosphere(center, size, density)

    def hero(self, base, *, yaw=0, plunge=False):
        # The game has first-person weapon meshes. Pose a full-body suit around those gauntlets.
        x, y, z = base
        angle = yaw * pi / 180

        def p(local):
            a, b, c = local
            if plunge:
                a, c = .8 * a + .6 * (c - 1.45), -.6 * a + .8 * (c - 1.45) + 1.45
            return (x + a * cos(angle) - b * sin(angle), y + a * sin(angle) + b * cos(angle), z + c)

        def plate(name, local, size, mat, bevel, tilt=0):
            obj = box(name, p(local), size, mat, bevel)
            obj.rotation_euler = (0, (tilt + (37 if plunge else 0)) * pi / 180, angle)
            return obj

        armor = material("Vanguard / olive ceramic", (.18, .224, .092), roughness=.34, metallic=.51, texture=True)
        dark = self.coal
        plate("Vanguard chest carapace", (0, .035, 2.08), (1.15, .73, .82), armor, .15)
        plate("Vanguard chest inset", (0, -.365, 2.05), (.57, .09, .27), dark, .04)
        plate("Vanguard status bar", (0, -.42, 2.08), (.38, .024, .025), self.blue, .01)
        plate("Vanguard midsection", (0, .015, 1.58), (.72, .57, .33), dark, .11)
        plate("Vanguard belt", (0, .025, 1.45), (.87, .62, .24), armor, .09)
        plate("Vanguard pressure pack", (0, .49, 2.07), (.76, .34, .79), self.steel, .12)
        plate("Vanguard helmet shell", (0, -.035, 2.75), (.64, .65, .56), armor, .14)
        plate("Vanguard face plate", (0, -.378, 2.73), (.51, .105, .28), dark, .06)
        plate("Vanguard visor", (0, -.442, 2.79), (.41, .025, .062), self.blue, .018)
        plate("Vanguard lower mask", (0, -.405, 2.62), (.36, .11, .12), self.edge, .03)
        for side in (-1, 1):
            boot = (side * .41, -.13 + .105 * side, .15)
            knee = (side * .42, -.05 - .12 * side, .69)
            hip = (side * .26, .02, 1.46)
            if plunge:
                boot = (side * .59, .43, .32 + .36 * side)
                knee = (side * .47, .05, .9 + .12 * side)
            rod("Vanguard thigh armor", p(knee), p(hip), .26, armor, sides=8, tip=.28)
            rod("Vanguard shin armor", p(boot), p(knee), .23, self.steel, sides=8, tip=.22)
            plate("Vanguard knee cap", (knee[0], knee[1] - .19, knee[2]), (.34, .23, .33), armor, .06)
            plate("Vanguard foot", boot, (.40, .65, .30), armor, .075)
            shoulder = (side * .72, .015, 2.28)
            elbow = (side * .91, -.14, 1.71 if not plunge else 1.48)
            plate("Vanguard shoulder", shoulder, (.50, .61, .39), armor, .105, side * 12)
            rod("Vanguard upper arm", p(shoulder), p(elbow), .17, dark, sides=8, tip=.18)
            self.model("player_gauntlets", p((side * .95, -.435, elbow[2] - .10)),
                       side="L" if side < 0 else "R", scale=1.36,
                       rotation=(14 if not plunge else 55, side * 9, yaw + side * 8),
                       action="slam_down" if plunge else "idle", phase=.4, ground=False)


def mound(s):
    floor = s.floor()
    enemies = ("brute", "enemy_mortar", "swarmer", "enemy_stalker", "enemy_phaser",
               "enemy_shieldbearer", "enemy_splitter", "volatile_orb")
    releases = [(name, s.rng.uniform(.68, 1.04), "ragdoll_wall_splat") for name in enemies * 2]
    releases.extend((name, s.rng.uniform(2, 3.8), None) for name in (
        "debris_vent", "debris_rusted_cube", "debris_piston", "debris_armor_plate",
        "debris_reactor_coil", "debris_armor_plate", "debris_spike_cluster", "debris_piston"))
    apex = build_settled_pile(s.models, floor, s.stone, releases, s.rng)
    x, y, z = apex
    rod("Standing plate on beam wreckage", (x, y, z - .23), (x, y, z + .04), .84, s.edge, sides=8)
    s.hero((x, y, z + .04), yaw=-8)
    for y_frame, span, h in ((3.8, 4.5, 7.6), (7.8, 6.75, 10), (11.1, 7.45, 11.8)):
        s.frame(y_frame, span, h, hot=y_frame < 4)
    s.walls()
    for x_side in (-1, 1):
        s.model("spike_pillar", (x_side * 4.12, 2.0, 0), scale=1.43)
        s.model("hazard_crusher_piston", (x_side * 5.85, 5.9, 0))
        light("Furnace jet", "POINT", (x_side * 3.4, -.8, .33), WARM, 230, size=.75)
    s.chips((0, 0, 0), 37, 5.4)
    s.flicker((0, .45, 2.6), (10.0, 3.6, 5.3), 107, direction=(.25, .08, 1), stretch=2)
    s.air(.018)
    s.rig((x, y, z + 1.4), warm=(-2.7, -3.6, .55), cool=(3.4, 4.6, 7.4), power=1.45)
    light("Furnace horizon", "AREA", (-3.5, 8.7, 1.2), RED, 2200, target=(0, 0, 1), size=4)
    light("Steel god ray", "SPOT", (-5.2, 5.6, 9.5), COOL, 5400, target=(-.8, .5, 1), angle=44, size=.4)
    camera(s.scene, (2.15, -10.0, .77), (x * .72, .17, (z + 3.1) * .55), 28, (x, y, z + 1.45), fstop=7.1)


def chain(s):
    s.floor()
    s.frame(4.5, 5, 8)
    s.walls()
    impact = (1.45, .15, 1.65)
    s.model("spike_pillar", (2.0, .46, 0), scale=1.28)
    s.model("explosive_barrel", (2.75, -.47, .19), rotation=(19, 35, -9))
    s.model("brute", (.57, -.15, 1.72), scale=1.25, rotation=(8, -72, -20),
            action="ragdoll_wall_splat", phase=.34, ground=False)
    s.model("enemy_splitter", (-3.3, 2.25, 0), rotation=(0, -7, -23), action="stagger", phase=.36)
    s.model("hazard_crusher_piston", (-4.6, 4, 0))
    s.chips(impact, 30, 2.6, airborne=True)
    s.chips((1, 0, 0), 22, 4)
    s.flicker(impact, (4.5, 2.3, 3), 115, direction=(1, -.36, .21), stretch=3)
    s.smoke((2.65, 1.05, 2.15), (1.65, 1.15, 1.55))
    light("Barrel rupture", "POINT", (1.65, .02, 1.48), (1, .12, .018), 440, size=.36)
    s.rig((.55, 0, 1.55), warm=(-2.8, -2.5, 1), cool=(.5, 3.5, 4.6), power=.85)
    s.air(.015)
    camera(s.scene, (4.9, -8.9, 2.44), (.7, .1, 1.65), 34, impact, roll=-12, fstop=4)


def standoff(s):
    s.floor()
    s.walls()
    s.frame(6.8, 5.15, 10.6)
    s.frame(10.5, 6.85, 13.8, hot=True)
    s.hero((-2.48, -1.35, 0), yaw=149)
    s.model("boss_warden", (1.1, 3.1, 0), scale=2.18, rotation=(0, 0, -14),
            action="windup_slam", phase=.35)
    for x in (-6, 6):
        s.model("spike_pillar", (x, 3, 0), scale=1.55)
    s.air(.021)
    s.rig((.5, 1, 2.5), warm=(-4.2, -1.1, .65), cool=(2, 7.2, 8.4), power=1.5)
    light("Furnace throne", "AREA", (1.4, 7.9, 2), WARM, 3600, target=(.1, -.5, 1), size=3)
    s.flicker((.8, 2, 3), (10, 7, 6), 68, stretch=2)
    camera(s.scene, (-5.55, -10.1, 1.12), (-.35, 2.35, 3.55), 27,
           (.85, 2.65, 4.8), roll=5, fstop=8)


def meteor(s):
    s.floor()
    s.walls()
    s.frame(5, 5.9, 10.8)
    s.frame(9.5, 7.8, 13.2, hot=True)
    s.hero((-.78, .2, 3.0), yaw=12, plunge=True)
    for name, xyz, yaw in (("enemy_shieldbearer", (1, -.85, 0), 30),
                           ("swarmer", (-2.5, .1, 0), -35),
                           ("enemy_stalker", (2.2, 1.05, 0), 16),
                           ("volatile_orb", (-1.58, 1.7, .34), 40)):
        s.model(name, xyz, rotation=(0, 0, yaw), action="stagger_glory_ready", phase=.5)
    for i in range(19):
        t = s.rng.uniform(.22, 1.0)
        x = -1.1 - 3.1 * t + s.rng.uniform(-.69, .69)
        y = .25 + s.rng.uniform(-.65, .65)
        z = 4.15 + 4.25 * t
        rod("Meteor ion trail", (x, y, z), (x - .42 * t, y + .09, z + 1.03 * t),
            s.rng.uniform(.011, .03), s.blue if i % 3 else s.gold, sides=5, tip=0)
    s.flicker((-.9, -.12, 4), (4, 2.5, 4), 85, direction=(.6, -.2, -1), blue=True, stretch=3)
    s.flicker((0, -.2, .54), (6, 5, 1.6), 64, direction=(.5, .1, 1), stretch=2)
    s.chips((0, 0, .66), 20, 3.7, airborne=True)
    s.rig((-.1, .1, 3.2), warm=(1.75, -2.0, .55), cool=(-1, 4.1, 7.3), power=1.3)
    light("Meteor wake", "POINT", (-1.75, .25, 4.9), COOL, 300, size=.45)
    s.air(.017)
    camera(s.scene, (5, -10.5, 1.25), (-.3, .3, 3.35), 29,
           (-.78, .2, 4.35), roll=-13, fstop=6.3)


def gauntlet(s):
    s.floor(seams=False)
    s.model("mod_pilebunker_lances", (0, 0, 1.23), scale=3.8, rotation=(13, -19, -28),
            action="punch_right", phase=.38, ground=False)
    s.flicker((.45, -.32, 1.34), (3.95, 3.0, 1.8), 60, direction=(1, .4, .5), stretch=2.6)
    s.rig((0, 0, 1.15), warm=(-1.45, -1.5, .50), cool=(1.75, 1.65, 2.5), power=.34)
    light("Thin cobalt reflector", "AREA", (-1, 2, 1.55), (.27, .3, 1), 195, target=(0, 0, 1), size=1.0)
    s.air(.012, center=(0, .4, 2), size=(10, 11, 5))
    camera(s.scene, (3.6, -8.7, 3.05), (0, 0, 1.23), 85, (.20, -.05, 1.23), roll=-7, fstop=3.8)


def arena(s):
    s.floor((24, 25), seams=False)
    box("Cryo vault / arena deck", (0, 0, .08), (16, 12.4, .16), s.steel)
    box("Central vault dais", (0, 0, .51), (5.7, 4.3, .7), s.stone)
    for side in (-1, 1):
        for step in range(4):
            box("Vault stair", (0, side * (2.25 + step * .54), .36 - step * .062),
                (4.2, .55, .66 - step * .13), s.edge)
        box("Vault bridge", (5.7 * side, 0, .48), (2.9, 12.4, .55), s.steel)
        for y in (-4.2, 4.2):
            s.model("hazard_laser_pylon", (side * 5.65, y, .765), scale=.97)
            s.model("hazard_cryo_mine", (side * 2.6, y, .17), scale=.8)
        box("Liquid coolant channel", (side * 3.9, 0, .18), (.25, 12.05, .035), s.blue)
        box("Hazard rail", (side * 7.4, 0, .84), (.16, 12.7, .2), s.brass)
        for y in (-5.1, -1.65, 1.65, 5.1):
            box("Vault railing post", (side * 7.4, y, .42), (.27, .28, .78), s.edge)
    s.model("biome_portal", (0, 5.2, .17), scale=.88)
    s.model("hazard_bounce_bumper", (0, -4.9, .17), scale=.87)
    s.model("relic_pedestal", (0, 0, .86))
    s.model("forge_terminal", (-7.0, 2.3, .76))
    s.model("enemy_phaser", (5.2, -2.1, .76), scale=.8, rotation=(0, 0, -45))
    s.hero((-1.44, -.3, .86), yaw=35)
    s.frame(6.5, 7.6, 5.7)
    s.chips((0, 0, 0), 24, 9)
    s.rig((0, 0, .6), warm=(-6, -5, 2), cool=(5, 6, 9), power=2.2)
    light("Vault beacon", "SPOT", (0, 4, 9), COOL, 5500, target=(0, 0, .4), angle=48, size=.34)
    s.air(.013, size=(29, 31, 16))
    camera(s.scene, (16.5, -22.8, 18.4), (0, .75, .65), 49, (0, 0, .85), fstop=10)


def horde(s):
    s.floor()
    slope = box("Foundry access ramp", (0, 3.35, .28), (6.7, 11.7, .59), s.steel)
    slope.rotation_euler.x = -.115
    for x in (-3.52, 3.52):
        box("Corridor wall", (x, 3.8, 2.15), (.65, 13.5, 4.7), s.stone)
        for y in (-1.7, 1.7, 5.1, 8.5):
            box("Blast door buttress", (x, y, 2.5), (.94, .75, 5), s.steel)
            box("Evacuation strip", (x * .84, y, 1.52), (.06, .46, .08), s.orange, .014)
    s.frame(8.7, 3.16, 5.05, hot=True)
    s.walls()
    ranks = (("swarmer", -1.25, -1.45, 1.05), ("enemy_stalker", 1.08, -.65, 1.04),
             ("brute", .1, 1.63, 1.38), ("enemy_splitter", -1.68, 2.15, 1.04),
             ("enemy_shieldbearer", 1.71, 2.98, 1.14))
    for name, x, y, scale in ranks:
        s.model(name, (x, y, max(.07, .59 - (y - 3.35) * .114)), scale=scale,
                rotation=(s.rng.uniform(-10, 8), s.rng.uniform(-13, 13), s.rng.uniform(-19, 22)),
                action="run" if name == "swarmer" else ("walk" if name == "brute" else "move"),
                phase=s.rng.uniform(.25, .75))
    for rank in range(3):
        for i in range(4):
            x = (i - 1.5) * 1.32 + s.rng.uniform(-.23, .23)
            y = 4.55 + rank * 1.37 + s.rng.uniform(-.28, .28)
            s.model("swarmer" if (i + rank) % 3 else "enemy_stalker",
                    (x, y, max(.07, .59 - (y - 3.35) * .114)),
                    scale=s.rng.uniform(.81, 1.24), rotation=(0, 0, s.rng.uniform(-21, 19)))
    s.rig((0, 1.2, 1.64), warm=(-1.65, 6.7, 1.7), cool=(2.55, -3.7, 2.9),
          power=.86, warm_color=RED, fill=False)
    light("Crimson breach", "SPOT", (-.45, 9, 3.11), RED, 3800, target=(0, 1, 1.3), angle=74, size=.42)
    s.flicker((0, 3.4, 1.3), (5.5, 12, 3.7), 72, direction=(0, -1, .5), stretch=2)
    s.air(.022, size=(12, 29, 9))
    camera(s.scene, (.2, -4.84, 1.77), (0, 2.65, 2.08), 24, (-.38, .3, 1.28), roll=5, fstop=5)


def ricochet(s):
    s.floor()
    s.frame(6.5, 6.3, 8.6, hot=True)
    s.walls()
    box("Rebound wall", (-4.2, .7, 2.65), (.78, 10, 5.3), s.steel)
    for y in (-3.1, -.85, 1.4, 3.65):
        box("Rebound armor panel", (-3.77, y, 1.65), (.22, 1.98, 2.53), s.edge)
        box("Wall energy marker", (-3.63, y, .87), (.046, 1.67, .08), s.blue, .016)
    stages = ((-3.63, -.65, 1.77), (-1.57, .43, 1.92), (.62, 1.64, 1.42), (2.83, 2.85, .89))
    s.model("brute", stages[1], scale=1.02, rotation=(14, -64, -12),
            action="ragdoll_tumble", phase=.48, ground=False)
    s.model("enemy_splitter", stages[2], scale=1.05, rotation=(32, -37, -29),
            action="ragdoll_wall_splat", phase=.23, ground=False)
    s.model("enemy_shieldbearer", stages[3], rotation=(0, -17, -31), action="stagger", phase=.4, ground=False)
    s.model("swarmer", (4.35, 3.75, 0), rotation=(0, -9, -21), action="flail", phase=.25)
    for a, b in zip(stages, stages[1:]):
        delta = Vector(b) - Vector(a)
        for line in range(6):
            q = Vector(a) + delta * s.rng.uniform(.08, .56)
            q += Vector(tuple(s.rng.uniform(-.20, .20) for _ in range(3)))
            rod("Rebound trajectory", q, q + delta * s.rng.uniform(.1, .27), .022,
                s.blue if line else s.white, sides=5, tip=0)
        s.flicker(a, (2, 1.8, 1.8), 42, direction=delta, blue=True, stretch=2.5)
    s.chips(stages[0], 23, 2.2, airborne=True)
    light("Wall ricochet flash", "POINT", (-3.31, -.7, 1.7), COOL, 430, size=.32)
    s.rig((-.5, 1, 1.3), warm=(3.7, -2.8, .8), cool=(-2.8, 4.2, 4.5), power=1.2)
    s.air(.015)
    camera(s.scene, (4.9, -10.5, 4.15), (.05, .9, 1.55), 33, (-.8, 1, 1.65), roll=19, fstop=6.3)


def aftermath(s):
    s.floor()
    s.frame(4.6, 4.85, 8.8)
    s.walls()
    s.model("spike_pillar", (.45, .3, 0), scale=1.55, rotation=(0, -8, 12))
    s.model("enemy_shieldbearer", (.35, .05, 2.53), rotation=(5, 79, 23),
            action="ragdoll_wall_splat", phase=.51, ground=False)
    for i, (x, y) in enumerate(((-2.45, -.15), (-3.11, .6), (2.19, 1.78), (2.66, .7))):
        s.model("explosive_barrel", (x, y, 0), rotation=(0, 72 if i == 1 else 7, 18 * i))
    s.smoke((-2.26, -.07, 2.3), (.76, .73, 1.8))
    s.smoke((2.24, 1.74, 2.45), (.93, .86, 1.6))
    s.chips((.2, .3, 0), 42, 5.8)
    s.flicker((-2.1, .18, 1.7), (1.5, 2.3, 3.1), 20, stretch=1.4)
    s.rig((.45, .2, 1.7), warm=(-2.75, .2, .88), cool=(1.05, 3.95, 7.9), power=.65, fill=False)
    light("Shaft through the breach", "SPOT", (-1.4, 3.15, 7.9), (.62, .81, 1), 4100,
          target=(-1.1, -.28, .3), angle=35, size=.24)
    light("Cold edge on the pinned hull", "SPOT", (2.7, -1.9, 4.6), COOL, 340,
          target=(.3, .05, 2.55), angle=37, size=.28)
    s.air(.023)
    camera(s.scene, (5.42, -10.1, 3.22), (.05, .42, 2.12), 41, (.45, .3, 2.42), fstop=5.6)


def lineup(s):
    s.floor(seams=False)
    s.scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = .026
    for name, x, y, scale, yaw, color in (
        ("boss_cryo_archon", -5.15, 1.3, 1.04, -16, COOL),
        ("boss_warden", -2.29, -.15, 1.16, -8, WARM),
        ("boss_apex_colossus", 1.18, .55, 1.04, 7, (.48, .25, 1)),
        ("boss_overlord", 4.80, 1.2, .95, 17, (.035, .8, 1)),
    ):
        boss = s.model(name, (x, y, 0), scale=scale, rotation=(0, 0, yaw),
                       action="idle_phase_2", phase=.34)
        light(f"{name} edge", "SPOT", (x + .3, y + 2.55, 5.12), color, 2400,
              target=(x, y, 2.0), angle=52, size=.25)
        light(f"{name} side edge", "AREA", (x - 1.2, y + .85, 2.57), color, 280,
              target=boss.location, size=.92)
    s.air(.014, size=(18, 19, 10))
    camera(s.scene, (.05, -17.7, 2.23), (0, .54, 2.37), 44, (0, .5, 2.4), fstop=8)


SHOTS = {
    "01_key_art_mound": (mound, "Key Art Mound"),
    "02_chain_shatter_freeze": (chain, "Chain Shatter Freeze"),
    "03_boss_scale_standoff": (standoff, "Boss Scale Standoff"),
    "04_meteor_slam_descent": (meteor, "Meteor Slam Descent"),
    "05_gauntlet_hero_closeup": (gauntlet, "Gauntlet Hero Closeup"),
    "06_arena_overview_diorama": (arena, "Arena Overview Diorama"),
    "07_horde_overrun": (horde, "Horde Overrun"),
    "08_ricochet_pinball_line": (ricochet, "Ricochet Pinball Line"),
    "09_aftermath_still": (aftermath, "Aftermath Still"),
    "10_roster_or_boss_lineup": (lineup, "Boss Lineup"),
}


def render_settings(scene, mode):
    preview = mode == "preview"
    scene.render.resolution_x, scene.render.resolution_y = ((960, 540) if preview else (2560, 1440))
    scene.render.resolution_percentage = 100
    scene.cycles.samples = 32 if preview else 192
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = .065 if preview else .012
    scene.cycles.adaptive_min_samples = 8 if preview else 24
    scene.render.image_settings.file_format = "PNG"


def contact_sheet(directory):
    from PIL import Image, ImageDraw, ImageFont, ImageOps

    cell_w, cell_h = 480, 310
    sheet = Image.new("RGB", (2 * cell_w, 5 * cell_h), "#11161f")
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default(size=19)
    for i, (name, (_, label)) in enumerate(SHOTS.items()):
        x, y = (i % 2) * cell_w, (i // 2) * cell_h
        with Image.open(directory / f"{name}.png") as preview:
            sheet.paste(ImageOps.fit(preview, (456, 257)), (x + 12, y + 10))
        draw.text((x + 12, y + 273), f"{name[:2]}   {label}", font=font, fill="#dbe8f0")
    sheet.save(directory / "contact_sheet.png")


def cover(path):
    from PIL import Image, ImageOps

    with Image.open(path) as shot:
        image = ImageOps.fit(shot, (630, 500), Image.Resampling.LANCZOS, centering=(.5, .5))
        image.save(path.with_name("itch_cover_630x500.png"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("preview", "final"), default="preview")
    parser.add_argument("--only", metavar="01,03", help="Render specific shot IDs")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    ids = set(args.only.split(",")) if args.only else {key[:2] for key in SHOTS}
    if unknown := ids - {key[:2] for key in SHOTS}:
        parser.error(f"Unknown shot IDs: {', '.join(sorted(unknown))}")

    assets = ROOT / "assets"
    output = ROOT / "art_renders"
    scenes = output / "scenes"
    images = output / ("previews" if args.mode == "preview" else "final")
    scenes.mkdir(parents=True, exist_ok=True)
    images.mkdir(parents=True, exist_ok=True)
    if args.mode == "preview":
        report = output / "asset_audit.json"
        print(f"Auditing Blender {bpy.app.version_string}: {assets}", flush=True)
        info = {
            "blender": bpy.app.version_string,
            "python": sys.version.split()[0],
            "bounds": "World-space Blender units at the imported glTF pose, Z up",
            "assets_by_role": audit(assets),
        }
        report.write_text(json.dumps(info, indent=2) + "\n")
        print(f"Asset audit: {report}", flush=True)

    for name, (stage, _) in SHOTS.items():
        if name[:2] not in ids:
            continue
        print(f"=== {name} ===", flush=True)
        blend = scenes / f"{name}.blend"
        if args.mode == "preview":
            scene = studio(name)
            backend = select_device(scene)
            stage(Set(scene, 8953 + int(name[:2]), assets))
            bpy.ops.file.pack_all()
            missing = [image.name for image in bpy.data.images
                       if image.source == "FILE" and not image.packed_file]
            if missing:
                raise RuntimeError(f"Unpacked textures in {name}: {', '.join(missing)}")
            render_settings(scene, args.mode)
            for screen in bpy.data.screens:
                for area in screen.areas:
                    if area.type == "VIEW_3D":
                        area.spaces.active.region_3d.view_perspective = "CAMERA"
            scene.render.filepath = "//../previews/" + name + ".png"
            bpy.context.preferences.filepaths.save_version = 0
            bpy.ops.wm.save_as_mainfile(filepath=str(blend), compress=True)
        else:
            if not blend.is_file():
                raise FileNotFoundError(f"Stage {name} in preview mode first: {blend}")
            bpy.ops.wm.open_mainfile(filepath=str(blend))
            scene = bpy.context.scene
            backend = select_device(scene)
            render_settings(scene, args.mode)
        print(f"Rendering {name} with {backend} / OpenImageDenoise", flush=True)
        path = images / f"{name}.png"
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        if args.mode == "final" and name.startswith("01_"):
            cover(path)

    if args.mode == "preview" and all((images / f"{name}.png").is_file() for name in SHOTS):
        contact_sheet(images)


if __name__ == "__main__":
    main()
