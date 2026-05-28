"""Meter-scale industrial kit shared by the four arena scenes."""
from math import cos, sin, tau
from random import Random

import bpy
import numpy as np
from mathutils import Vector

from utils.geometry import Parts


def surface(name, color, metal=0, rough=.55, emission=0):
    mat = bpy.data.materials.get(name)
    if mat:
        return mat
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Metallic"].default_value = metal
    shader.inputs["Roughness"].default_value = rough
    shader.inputs["Emission Color"].default_value = (*color, 1)
    shader.inputs["Emission Strength"].default_value = emission
    return mat


def tile_material(name, color, metal, rough, grit, seed, out, *, size=512):
    mat = surface(name, color, metal, rough)
    nodes = mat.node_tree.nodes
    links = mat.node_tree.links
    shader = nodes.get("Principled BSDF")
    rng = np.random.default_rng(seed)
    noise = rng.normal(0, .025, (size, size))
    grid = np.arange(size)
    for spacing, strength in ((64, .19), (16, .08), (4, .043)):
        field = rng.random((size // spacing, size // spacing)) - .5
        k = grid // spacing
        l = (k + 1) % len(field)
        w = grid % spacing / spacing
        w = w * w * (3 - 2 * w)
        columns = field[:, k] * (1 - w) + field[:, l] * w
        noise += strength * (columns[k, :] * (1 - w[:, None]) + columns[l, :] * w[:, None])
    for _ in range(160):
        x, y = rng.integers(0, size, 2)
        length = rng.integers(2, 65)
        noise[y, (x + np.arange(length)) % size] -= rng.uniform(.012, .09)
    height = grit * noise
    dx = np.roll(height, 1, axis=1) - np.roll(height, -1, axis=1)
    dy = np.roll(height, 1, axis=0) - np.roll(height, -1, axis=0)
    normal = np.stack((dx, dy, np.ones_like(dx)), axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    rgb = np.clip(np.asarray(color)[None, None, :] * (1 + 3.0 * noise[..., None]), .005, .9)
    for suffix, values, space in (("base", rgb ** (1 / 2.2), "sRGB"),
                                  ("normal", normal * .5 + .5, "Non-Color")):
        pixels = np.ones((size, size, 4), dtype=np.float32)
        pixels[:, :, :3] = values
        image = bpy.data.images.new(f"{name}_{suffix}", size, size, alpha=False)
        image.colorspace_settings.name = space
        image.pixels.foreach_set(pixels.ravel())
        image.filepath_raw = str(out / f"{name}_{suffix}.png")
        image.file_format = "PNG"
        image.save()
        image.pack()
        node = nodes.new("ShaderNodeTexImage")
        node.image = image
        if suffix == "base":
            links.new(node.outputs["Color"], shader.inputs["Base Color"])
        else:
            normal_map = nodes.new("ShaderNodeNormalMap")
            normal_map.inputs["Strength"].default_value = .48
            links.new(node.outputs["Color"], normal_map.inputs["Color"])
            links.new(normal_map.outputs[0], shader.inputs["Normal"])
    return mat


def palette(out, accent=(.8, .32, .065), *, texture_size=512):
    out.mkdir(exist_ok=True, parents=True)
    materials = {}
    for seed, (name, color, metal, rough, grit) in enumerate((
        ("basalt", (.071, .083, .10), .06, .82, 2.2),
        ("tread", (.115, .135, .15), .55, .61, 1.5),
        ("oxide", (.21, .061, .030), .48, .64, 1.7),
    )):
        materials[name] = tile_material(name, color, metal, rough, grit, seed + 63, out, size=texture_size)
    for name, color, metal, rough, light in (
        ("iron", (.044, .057, .07), .62, .65, 0),
        ("steel", (.29, .32, .34), .68, .42, 0),
        ("ceramic", (.62, .67, .63), .2, .48, 0),
        ("rubber", (.015, .025, .03), .08, .89, 0),
        ("yellow", (.8, .48, .075), .26, .52, 0),
        ("red", (.64, .075, .027), .26, .51, 0),
        ("blood", (.14, .008, .008), .02, .47, 0),
        ("glass", (.09, .32, .36), .70, .27, .13),
        ("light", accent, .16, .4, 3.8),
        ("white", (.59, .83, .88), .05, .4, 2.2),
        ("hot", (1., .17, .032), .04, .38, 4.5),
    ):
        materials[name] = surface(name, color, metal, rough, light)
    return materials


class Form(Parts):
    def finish(self, name, materials):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.vertices, [], self.faces)
        mesh.update()
        slots = {}
        for style in dict.fromkeys(self.styles):
            slots[style] = len(mesh.materials)
            mesh.materials.append(materials[style])
        uv = mesh.uv_layers.new(name="UVMap").uv
        for face, style in zip(mesh.polygons, self.styles):
            face.material_index = slots[style]
            normal_axis = max(range(3), key=lambda axis: abs(face.normal[axis]))
            u, v = ((1, 2), (0, 2), (0, 1))[normal_axis]
            sign = -1 if face.normal[normal_axis] < 0 else 1
            for idx, vi in zip(face.loop_indices, face.vertices):
                co = mesh.vertices[vi].co
                uv[idx].vector = (sign * co[u] / 2, co[v] / 2)
        return mesh

    def panel(self, x, y, z, w, h, depth, style, cut=.24):
        c = min(cut, w * .25, h * .25)
        self.blade([(x-w/2+c,z-h/2),(x+w/2-c,z-h/2),(x+w/2,z-h/2+c),
                    (x+w/2,z+h/2-c),(x+w/2-c,z+h/2),(x-w/2+c,z+h/2),
                    (x-w/2,z+h/2-c),(x-w/2,z-h/2+c)], y + depth/2, y - depth/2, style)

    def pipe(self, points, radius, style, collars=True):
        for a, b in zip(points, points[1:]):
            self.beam(a, b, radius, style, sides=10)
        if collars:
            for a, b in zip(points, points[1:]):
                a, b = Vector(a), Vector(b)
                t = (b - a).normalized()
                self.beam(a + t * .05, a + t * .19, radius * 1.28, "steel", sides=10)

    def stripes(self, x, y, z, width, count, *, floor=False):
        step = width / count
        for i in range(count):
            a = x - width/2 + i*step
            if floor:
                self._add([(a,y,z),(a+step*.50,y,z),(a+step*.94,y+.38,z),
                           (a+step*.44,y+.38,z)], [(0,1,2,3)], "yellow")
            else:
                self.blade([(a,z),(a+step*.50,z),(a+step*.94,z+.38),
                            (a+step*.44,z+.38)], y, y-.012, "yellow")


def wall(damaged=False):
    f = Form()
    f.panel(0, .40, 6, 7.98, 12, .8, "basalt", .52)
    f.panel(0, -.04, 5.2, 6.84, 7.75, .2, "iron", .82)
    for x in (-3.67, 3.67):
        f.panel(x, -.43, 6, .47, 11.6, .83, "oxide", .14)
        f.panel(x, -.62, 1.45, 1.12, 2.9, .97, "iron", .26)
    for z in (.47, 9.42, 11.25):
        f.panel(0, -.34, z, 7.43, .49, .51, "steel", .12)
    for x in (-1.55, 1.55):
        if damaged and x > 0:
            f.blade([(0,2.3),(2.92,2.3),(2.92,4.6),(2.05,4.2),(1.27,5.6),(.03,4.83)],
                    -.25, -.54, "oxide")
            for offset in (0, .25, .5):
                f.pipe([(x+offset,-.4,8.3),(x+.25+offset,-.7,6.9),
                        (x-.45+offset,-.8,5.3)], .068, "steel", False)
        else:
            f.panel(x, -.29, 5.37, 3.02, 6.28, .23, "tread", .53)
            for z in (4.72, 5.04, 5.36, 5.68):
                f.panel(x, -.44, z, 1.75, .105, .11, "rubber", .03)
        for z in (2.43, 8.31):
            f.beam((x,-.43,z), (x,-.54,z), .135, "steel", sides=6)
    f.panel(0, -.67, 10.3, 4.8, .51, .38, "iron")
    f.panel(0, -.89, 10.3, 3.54, .13, .045, "light")
    return f


def floor_panel():
    f = Form()
    f.box((0,0,-.32), (7.98,7.98,.64), "tread", chamfer=.26)
    for s in (-1, 1):
        f.box((0,s*3.78,.011), (7.48,.12,.025), "iron", chamfer=.09)
        for x in (-3.24, 3.24):
            f.shell((x,s*3.49,0), [(-.005,.1),(.012,.085)], "steel", sides=6)
    return f


def pillar():
    f = Form()
    f.shell((0,0,0), [(0,2.15),(.55,2.15),(.84,1.69),(2.3,1.69),(3.1,1.29),
                      (10.3,1.29),(11.48,1.85),(12,1.85)], "basalt", sides=8)
    for x in (-1.14,1.14):
        f.panel(x, -.86, 7.03, .48, 8.7, .35, "oxide")
    f.panel(0,-1.34,8.65,1.28,2.1,.36,"iron")
    f.panel(0,-1.56,8.65,.21,1.5,.09,"light")
    f.shell((0,0,0),[(.09,2.19),(.28,2.19),(.39,2.13)],"steel",sides=8)
    return f


def beam():
    f = Form()
    for z in (.16, 1.62):
        f.box((0,0,z),(8,.73,.31),"steel",chamfer=.14)
    f.box((0,0,.9),(7.93,.25,1.49),"iron",chamfer=.11)
    for x in (-3.72,-1.88,0,1.88,3.72):
        f.box((x,0,.9),(.15,.59,1.33),"oxide",chamfer=.04)
    return f


def door():
    f = Form()
    for x in (-3.39, 3.39):
        f.panel(x, .03, 3.66, 1.16, 7.32, 1.12, "basalt", .45)
        f.panel(x,-.62, 3.22,.64,2.3,.25,"iron")
        f.panel(x,-.78,3.5,.13,1.45,.04,"light")
    f.panel(0,.10,6.83,7.8,1.62,1.21,"basalt",.45)
    f.panel(0,-.61,6.7,3.55,.53,.3,"iron")
    f.stripes(0,-.77,6.51,3.2,8)
    for s in (-1, 1):
        f.panel(s*1.377,.04,3.01,2.73,5.99,.54,"tread",.17)
        f.panel(s*1.41,-.29,3.34,2.25,2.05,.25,"oxide",.57)
        f.panel(s*.23,-.53,3.34,.43,1.15,.25,"steel",.13)
        for z in (1.21,1.51,4.82,5.12):
            f.panel(s*1.39,-.3,z,1.52,.095,.05,"iron",.028)
    return f


def vent():
    f = Form()
    f.panel(0,0,1.57,3.82,3.1,.67,"tread",.45)
    f.panel(0,-.37,1.57,3.23,2.46,.18,"rubber",.24)
    for i in range(9):
        f.box((0,-.48,.53+i*.26),(2.96,.19,.13),"steel",chamfer=.075,rotation=(.34,0,0))
    for x in (-1.65,1.65):
        for z in (.43,2.72):
            f.beam((x,-.36,z),(x,-.47,z),.12,"oxide",sides=6)
    return f


def pipe_rack():
    f = Form()
    for i, r in enumerate((.29,.19,.13)):
        z = .39 + i * .68
        f.pipe([(-4,0,z),(1,0,z),(1.9,.28,z),(4,.28,z)], r, "oxide" if i == 0 else "steel")
        for x in (-2.62, .77, 3.4):
            y = .28 if x > 1.9 else 0
            f.beam((x-.09,y,z),(x+.09,y,z),r*1.34,"iron",sides=10)
    return f


def cable():
    f = Form()
    for i in range(4):
        points = [(x*.8 - 4,(i-1.5)*.13,.33 + 1.38*((x-5)/5)**2)
                  for x in range(11)]
        f.pipe(points,.048,"rubber" if i < 3 else "oxide",False)
    for x in (-3.8,3.8):
        f.box((x,0,1.57),(.39,.78,.29),"steel",chamfer=.08)
    return f


def rail():
    f = Form()
    for x in (-3.88,-1.91,0,1.91,3.88):
        f.box((x,0,.63),(.15,.19,1.26),"oxide",chamfer=.04)
        f.box((x,0,.08),(.38,.38,.16),"iron",chamfer=.07)
    for z in (.22,.67,1.22):
        f.box((0,0,z),(8,.16,.13),"yellow" if z > 1 else "iron",chamfer=.04)
    return f


def catwalk():
    f = beam()
    f.box((0,0,1.79),(7.99,3.95,.21),"tread",chamfer=.17)
    for j in range(16):
        f.box((j*.47-3.52,0,1.898),(.095,2.5,.026),"iron",chamfer=.04)
    for side in (-1,1):
        f.box((0,1.78*side,1.93),(7.98,.22,.12),"yellow",chamfer=.04)
    return f


def stair():
    f = Form()
    for i in range(10):
        z = (i+1)*.22
        f.box((0,i*.38-1.71,z/2),(3.49,.38,z),"tread",chamfer=.045)
        f.box((0,i*.38-1.87,z+.003),(3.2,.065,.015),"yellow",chamfer=.02)
    for x in (-1.64,1.64):
        f.box((x,0,1.02),(.24,4.22,.25),"iron",chamfer=.05,rotation=(.52,0,0))
    return f


def kit_ramp():
    f = Form()
    f._add([(-1.9,-3,0),(1.9,-3,0),(1.9,3,0),(-1.9,3,0),
            (1.9,3,1.8),(-1.9,3,1.8)],
           [(3,2,1,0),(0,1,4,5),(1,2,4),(0,5,3),(2,3,5,4)],"tread")
    for side in (-1,1):
        f.beam((1.76*side,-2.96,.035),(1.76*side,2.96,1.84),.052,"yellow",sides=6)
    return f


def ceiling():
    f = beam()
    f.box((0,0,1.85),(7.97,7.96,.51),"basalt",chamfer=.3)
    for y in (-3,3):
        f.box((0,y,1.37),(7.85,.69,.5),"iron",chamfer=.2)
        f.box((0,y,1.11),(6.31,.24,.047),"white",chamfer=.04)
    return f


def press():
    f = Form()
    f.box((0,0,.31),(10.7,7.6,.62),"iron",chamfer=.71)
    f.box((0,-.25,.72),(7.4,5.8,.26),"oxide",chamfer=.6)
    for x in (-4.13,4.13):
        for y in (-2.54,2.54):
            f.shell((x,y,0),[(.4,1.19),(1.43,1.19),(1.7,.84),
                             (8.72,.84),(9.17,1.17),(9.7,1.17)],"steel",sides=8)
            f.panel(x,y-.86,4.95,.92,5.92,.22,"oxide",.27)
    f.box((0,0,9.6),(10.63,7.11,1.78),"basalt",chamfer=1.07)
    f.shell((0,0,0),[(6.13,1.34),(8.72,1.34),(9.18,2.51)],"steel",sides=12)
    f.box((0,0,5.96),(6.8,4.87,1.22),"oxide",chamfer=.79)
    f.panel(0,-2.57,5.92,5.91,.59,.34,"iron")
    f.stripes(0,-2.76,5.73,5.6,12)
    f.panel(0,-3.56,9.7,7.14,.33,.32,"hot")
    return f


def containment(broken=False):
    f = Form()
    f.shell((0,0,0), [(0,2.35),(.45,2.35),(.83,1.87),(1.09,1.87)], "tread", sides=8)
    f.shell((0,0,0), [(4.66,1.91),(5.11,2.32),(5.62,2.32),(5.95,1.81)], "basalt", sides=8)
    for i in range(8):
        a, b = i*tau/8,tau*(i+1)/8
        x, y = 1.73*cos(a),1.73*sin(a)
        f.beam((x,y,.78),(x,y,5.33),.156,"steel",sides=8)
        if broken and i in (5,6):
            vertices = [(x,y,1.07),(1.68*cos(b),1.68*sin(b),1.07),(x,y,2.53)]
            f._add(vertices, [(0,1,2)], "glass")
        else:
            f._add([(1.68*cos(t),1.68*sin(t),z) for t,z in ((a,1.07),(b,1.07),(b,4.72),(a,4.72))],
                   [(0,1,2,3)],"glass")
        f.beam((x,y,4.4),(x,y,4.66),.19,"white",sides=8)
    f.shell((0,0,0),[(1,.69),(1.28,.69),(1.42,.41)],"iron",sides=8)
    f.panel(0,-2.12,.52,1.32,.25,.15,"hot" if broken else "light")
    return f


def reactor():
    f = Form()
    for style, profile in (
        ("basalt",[(0,7.6),(.76,7.6),(1.33,6.8),(2.26,6.8),(2.9,5.12)]),
        ("iron",[(2.9,5.12),(4.46,5.12),(5.15,4.62),(13.3,4.62),(14.18,5.82)]),
        ("tread",[(14.18,5.82),(15.62,5.82),(16.08,4.9),(16.9,4.9),(17.65,3.5)]),
        ("steel",[(17.65,3.5),(19.2,3.5),(19.82,2.7),(21.55,2.7)]),
    ):
        f.shell((0,0,0),profile,style,sides=12)
    for i in range(12):
        a = (i+.5)*tau/12
        x,y = cos(a),sin(a)
        f.beam((5.27*x,5.27*y,3.28),(5.27*x,5.27*y,14.38),.38,"oxide",sides=6)
        for z in (4.12,7.31,10.50,13.69,16.32,19.62):
            if i == 0:
                radius = 5.14 if z < 14 else (4.8 if z < 17 else 3.54)
                f.shell((0,0,0),[(z-.07,radius),(z+.07,radius)],"steel",sides=12)
        a += .14
        x,y = cos(a),sin(a)
        f.beam((4.69*x,4.69*y,5.05),(4.69*x,4.69*y,13.4),.215,"light",sides=8)
        if i % 3 == 0:
            f.pipe([(7*x,7*y,.65),(8*x,8*y,.65),(9*x,9*y,1.48),(9*x,9*y,3.7)],
                   .52,"steel")
    return f


def terminal():
    f = Form()
    f.box((0,0,.09),(1.3,.87,.18),"iron",chamfer=.15)
    f.panel(0,0,.79,.76,1.52,.63,"tread",.16)
    f.box((0,-.16,1.61),(1.39,.8,.28),"oxide",chamfer=.15,rotation=(.26,0,0))
    f.box((0,-.19,1.76),(1.1,.51,.036),"glass",chamfer=.093,rotation=(.26,0,0))
    for i in range(5):
        f.box((-.35+i*.145,-.36,1.73),(.11,.025,.014),"white",chamfer=.01)
    return f


def anchor():
    f = Form()
    f.box((0,.22,0),(1.4,.42,1.15),"iron",chamfer=.23)
    n=12
    points = [(.51*cos(i*tau/n), -.34, .51*sin(i*tau/n)) for i in range(n)]
    for i, a in enumerate(points):
        f.beam(a, points[(i+1)%n], .106, "light", sides=8)
    f.beam((-.66,0,-.36),(-.28,-.34,-.35),.15,"steel")
    f.beam((.66,0,.36),(.28,-.34,.35),.15,"steel")
    return f


def fixture():
    f = Form()
    f.panel(0,0,0,2.52,.65,.39,"iron",.24)
    f.panel(0,-.24,0,2.16,.28,.09,"white",.12)
    for x in (-1,-.52,0,.52,1):
        f.beam((x,-.26,-.22),(x,-.34,.22),.031,"steel",sides=6)
    return f


def debris():
    f = Form()
    rng = Random(51)
    for i in range(13):
        x,y = rng.uniform(-2,2),rng.uniform(-.9,.9)
        r = rng.uniform(.17,.65)
        verts = [(x+r*cos(a),y+r*sin(a),.018) for a in (0,1.7,3.1,4.6)]
        verts.append((x+r*.45,y+r*.35,r*.64))
        f._add(verts,[(3,2,1,0),(0,1,4),(1,2,4),(2,3,4),(3,0,4)],"basalt")
    f.box((-.55,.19,.41),(2.16,.62,.12),"oxide",chamfer=.24,rotation=(.15,.27,.41))
    f.beam((-.8,.2,.07),(-1.57,.58,.37),.07,"steel",sides=6)
    return f


def splatter():
    f = Form()
    rng = Random(151)
    for i in range(31):
        a = rng.uniform(0,tau)
        r = rng.uniform(.05,1.9) if i else 0
        x,y = r*cos(a),r*.36*sin(a)
        d = rng.uniform(.013,.1) if i else .39
        points = [(x+2*d*rng.uniform(.61,1.2)*cos(t*tau/9),
                   y+d*rng.uniform(.61,1.2)*sin(t*tau/9),.012) for t in range(9)]
        f._add(points,[tuple(range(9))],"blood")
    return f


def stencil():
    f = Form()
    f.box((0,0,-.037),(4.15,.59,.07),"rubber",chamfer=.09)
    f.stripes(0,-.19,.002,3.94,10,floor=True)
    return f


def warning_sign():
    f = Form()
    f.box((0,0,.075),(1.47,.6,.15),"iron",chamfer=.14)
    f.panel(0,0,.85,.19,1.66,.28,"steel",.08)
    f.panel(0,-.1,1.38,1.35,1.14,.17,"rubber",.15)
    f.blade([(-.45,1.02),(.45,1.02),(0,1.86)],-.2,-.23,"yellow")
    f.panel(0,-.25,1.38,.09,.27,.028,"rubber",.018)
    f.beam((0,-.25,1.15),(0,-.28,1.15),.057,"rubber",sides=8)
    return f


CATALOG = {
    "wall_bulkhead": wall, "wall_breached": lambda: wall(True), "floor_tread": floor_panel,
    "ceiling_coffer": ceiling, "door_blast": door, "pillar_buttress": pillar, "beam_girder": beam,
    "stair_service": stair, "ramp_service": kit_ramp, "catwalk_deck": catwalk, "rail_guard": rail,
    "vent_louver": vent, "pipe_supply": pipe_rack, "cable_catenary": cable,
    "press_crosshead": press, "pod_sealed": containment, "pod_breached": lambda: containment(True),
    "reactor_stack": reactor, "terminal_service": terminal, "anchor_grapple": anchor,
    "light_caged": fixture, "debris_spall": debris, "decal_blood": splatter, "mark_chevron": stencil, "sign_warning": warning_sign,
}
