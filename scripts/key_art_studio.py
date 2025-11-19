"""Asset import, display, lighting, camera and physics for Project Ricochet stills."""

from itertools import product
from math import radians
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


def role(name):
    if name == "player_gauntlets" or name.startswith("mod_"):
        return "gauntlets and weapons"
    if name.startswith("char_"):
        return "playable character first-person weapon"
    if name.startswith("boss_"):
        return "boss"
    if name.startswith("enemy_") or name in {"brute", "swarmer", "volatile_orb"}:
        return "enemy"
    if name.startswith(("debris_", "gib_")):
        return "debris"
    if name.startswith("hazard_") or name in {"spike_pillar", "explosive_barrel"}:
        return "arena hazard"
    return "arena prop"


def mesh_corners(objects, evaluated=False):
    graph = bpy.context.evaluated_depsgraph_get() if evaluated else None
    points = []
    for obj in objects:
        if obj.type == "MESH":
            mesh = obj.evaluated_get(graph) if graph else obj
            points.extend(mesh.matrix_world @ Vector(p) for p in mesh.bound_box)
    return points


def bounds(points):
    points = tuple(points)
    return tuple(Vector(fn(p[i] for p in points) for i in range(3)) for fn in (min, max))


def import_glb(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    return sorted(set(bpy.data.objects) - before, key=lambda obj: obj.name)


def audit(asset_dir):
    from collections import defaultdict

    report = defaultdict(list)
    for path in sorted(Path(asset_dir).glob("*.glb")):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        objects = import_glb(path)
        bpy.context.view_layer.update()
        lo, hi = bounds(mesh_corners(objects, evaluated=True))
        report[role(path.stem)].append({
            "file": path.name,
            "meshes": sum(obj.type == "MESH" for obj in objects),
            "armatures": [obj.name for obj in objects if obj.type == "ARMATURE"],
            "actions": sorted(action.name for action in bpy.data.actions),
            "world_min": [round(value, 5) for value in lo],
            "world_max": [round(value, 5) for value in hi],
        })
    return dict(sorted(report.items()))


def select_device(scene):
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for backend in ("OPTIX", "CUDA", "HIP"):
        try:
            prefs.compute_device_type = backend
            prefs.refresh_devices()
        except (TypeError, RuntimeError) as error:
            print(f"Cycles {backend}: {error}", flush=True)
            continue
        candidates = [dev for dev in prefs.devices if dev.type == backend]
        print(f"Cycles {backend}: {[dev.name for dev in candidates]}", flush=True)
        if candidates:
            for device in prefs.devices:
                device.use = device.type == backend
            scene.cycles.device = "GPU"
            return backend
    scene.cycles.device = "CPU"
    return "CPU"


def select(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj


class Models:
    """Cache render meshes in local space with the selected glTF pose baked in."""

    def __init__(self, asset_dir):
        self.asset_dir = asset_dir
        self.meshes = {}

    def mesh(self, name, action, phase, side):
        key = (name, action, phase, side)
        if key in self.meshes:
            return self.meshes[key]

        objects = import_glb(self.asset_dir / f"{name}.glb")
        for obj in objects:
            anim = obj.animation_data
            if anim:
                anim.use_nla = False
                anim.action = None
                for track in anim.nla_tracks:
                    if track.name == action and track.strips:
                        strip = track.strips[0]
                        anim.action = strip.action
                        anim.action_slot = strip.action_slot
                        start, end = strip.action.frame_range
                        frame = start + phase * (end - start)
                        break
        if action and not any(
            o.animation_data and o.animation_data.action for o in objects
        ):
            raise ValueError(f"{name} has no action {action}")
        if action:
            bpy.context.scene.frame_set(int(frame), subframe=frame % 1)
        bpy.context.view_layer.update()
        graph = bpy.context.evaluated_depsgraph_get()
        parts = []
        for obj in objects:
            if obj.type != "MESH" or (side and not obj.name.endswith(f"_{side}_mesh")):
                continue
            source = obj.evaluated_get(graph)
            data = bpy.data.meshes.new_from_object(source, preserve_all_data_layers=True, depsgraph=graph)
            data.transform(source.matrix_world)
            part = bpy.data.objects.new(name, data)
            bpy.context.collection.objects.link(part)
            parts.append(part)
        for obj in objects:
            bpy.data.objects.remove(obj, do_unlink=True)
        if not parts:
            raise ValueError(f"No renderable meshes for {name} ({side})")
        select(parts[0])
        for part in parts[1:]:
            part.select_set(True)
        if len(parts) > 1:
            bpy.ops.object.join()
        part = bpy.context.object
        data = part.data
        lo, hi = bounds(v.co for v in data.vertices)
        center = (lo + hi) * 0.5
        data.transform(Matrix.Translation(-center))
        data.name = f"{name} / {action or 'rest'}"
        bpy.data.objects.remove(part, do_unlink=True)
        self.meshes[key] = data
        return data

    def place(self, name, position, *, scale=1.0, rotation=(0, 0, 0),
              action=None, phase=0.45, side=None, ground=True):
        data = self.mesh(name, action, phase, side)
        obj = bpy.data.objects.new(name, data)
        bpy.context.collection.objects.link(obj)
        obj.rotation_euler = tuple(map(radians, rotation))
        obj.scale = (scale,) * 3 if isinstance(scale, (int, float)) else scale
        obj.location = position
        if ground:
            matrix = obj.rotation_euler.to_matrix()
            minimum = min((matrix @ Vector(tuple(v.co[i] * obj.scale[i] for i in range(3)))).z
                          for v in data.vertices)
            obj.location.z -= minimum
        return obj


def material(name, color, *, metallic=0, roughness=0.48, emission=0, texture=False):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*color, 1)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Emission Color"].default_value = (*color, 1)
    bsdf.inputs["Emission Strength"].default_value = emission
    if texture:
        tree = mat.node_tree
        noise = tree.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 6.5
        noise.inputs["Detail"].default_value = 4
        coord = tree.nodes.new("ShaderNodeTexCoord")
        ramp_node = tree.nodes.new("ShaderNodeValToRGB")
        ramp = ramp_node.color_ramp
        ramp.elements[0].position = 0.20
        ramp.elements[0].color = tuple(c * 0.38 for c in color) + (1,)
        ramp.elements[1].position = 0.81
        ramp.elements[1].color = tuple(c * 1.6 for c in color) + (1,)
        bump = tree.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = .22
        bump.inputs["Distance"].default_value = .09
        tree.links.new(coord.outputs["Object"], noise.inputs["Vector"])
        tree.links.new(noise.outputs["Fac"], ramp_node.inputs["Fac"])
        tree.links.new(ramp_node.outputs["Color"], bsdf.inputs["Base Color"])
        tree.links.new(noise.outputs["Fac"], bump.inputs["Height"])
        tree.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def finish(obj, name, mat):
    obj.name = name
    obj.data.materials.append(mat)
    return obj


def box(name, pos, size, mat, bevel=.045):
    bpy.ops.mesh.primitive_cube_add(size=1, location=pos)
    obj = finish(bpy.context.object, name, mat)
    obj.dimensions = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if bevel:
        mod = obj.modifiers.new("Machined edges", "BEVEL")
        mod.width = bevel
        mod.segments = 2
    return obj


def rod(name, start, end, radius, mat, *, sides=10, tip=None):
    a, b = Vector(start), Vector(end)
    vec = b - a
    bpy.ops.mesh.primitive_cone_add(vertices=sides, radius1=radius, radius2=radius if tip is None else tip,
                                   depth=vec.length, location=(a + b) * .5)
    obj = finish(bpy.context.object, name, mat)
    obj.rotation_euler = vec.to_track_quat("Z", "Y").to_euler()
    return obj


def facet(name, p, scale, mat, subdivisions=2):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=subdivisions, radius=1, location=p)
    obj = finish(bpy.context.object, name, mat)
    obj.scale = scale
    return obj


def aim(obj, target, roll=0):
    from mathutils import Quaternion
    track = (Vector(target) - obj.location).to_track_quat("-Z", "Y")
    obj.rotation_euler = (track @ Quaternion((0, 0, 1), radians(roll))).to_euler()


def light(name, kind, pos, color, power, *, target=None, size=1.0, angle=45):
    data = bpy.data.lights.new(name, kind)
    data.color = color
    data.energy = power
    if kind == "AREA":
        data.shape = "DISK"
        data.size = size
    elif kind in ("POINT", "SPOT"):
        data.shadow_soft_size = size
    if kind == "SPOT":
        data.spot_size = radians(angle)
        data.spot_blend = .29
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    obj.location = pos
    if target is not None:
        aim(obj, target)
    return obj


def camera(scene, pos, target, lens, focus, *, roll=0, fstop=6.3):
    data = bpy.data.cameras.new("Key art lens")
    data.lens = lens
    data.sensor_fit = "HORIZONTAL"
    obj = bpy.data.objects.new("Key art camera", data)
    bpy.context.collection.objects.link(obj)
    obj.location = pos
    aim(obj, target, roll)
    marker = bpy.data.objects.new("Depth of field focus", None)
    bpy.context.collection.objects.link(marker)
    marker.location = focus
    data.dof.use_dof = True
    data.dof.focus_object = marker
    data.dof.aperture_fstop = fstop
    data.dof.aperture_blades = 7
    scene.camera = obj


def atmosphere(center, size, density=.017):
    mat = bpy.data.materials.new("Foundry atmosphere")
    tree = mat.node_tree
    tree.nodes.clear()
    volume = tree.nodes.new("ShaderNodeVolumePrincipled")
    volume.inputs["Color"].default_value = (.55, .66, .75, 1)
    volume.inputs["Density"].default_value = density
    volume.inputs["Anisotropy"].default_value = .5
    output = tree.nodes.new("ShaderNodeOutputMaterial")
    tree.links.new(volume.outputs["Volume"], output.inputs["Volume"])
    return box("Atmospheric scatter", center, size, mat, bevel=0)


def compositor(scene):
    tree = bpy.data.node_groups.new("Bloom and lens falloff", "CompositorNodeTree")
    scene.compositing_node_group = tree
    tree.interface.new_socket(name="Image", in_out="OUTPUT", socket_type="NodeSocketColor")
    layers = tree.nodes.new("CompositorNodeRLayers")
    glare = tree.nodes.new("CompositorNodeGlare")
    glare.inputs["Type"].default_value = "Fog Glow"
    glare.inputs["Strength"].default_value = .38
    glare.inputs["Threshold"].default_value = 1.4
    ellipse = tree.nodes.new("CompositorNodeEllipseMask")
    ellipse.inputs["Size"].default_value = (.91, .8)
    blur = tree.nodes.new("CompositorNodeBlur")
    blur.inputs["Size"].default_value = (190, 190)
    mix = tree.nodes.new("ShaderNodeMixRGB")
    mix.blend_type = "MULTIPLY"
    mix.inputs[1].default_value = (.74, .75, .8, 1)
    mix.inputs[2].default_value = (1, 1, 1, 1)
    multiply = tree.nodes.new("ShaderNodeMixRGB")
    multiply.blend_type = "MULTIPLY"
    multiply.inputs["Factor"].default_value = 1
    output = tree.nodes.new("NodeGroupOutput")
    for node, loc in ((layers, (-470, 180)), (glare, (-190, 180)), (ellipse, (-470, -140)),
                      (blur, (-270, -140)), (mix, (-75, -140)), (multiply, (155, 160)), (output, (370, 160))):
        node.location = loc
    for source, dest in (
        (layers.outputs["Image"], glare.inputs["Image"]),
        (ellipse.outputs["Mask"], blur.inputs["Image"]),
        (blur.outputs["Image"], mix.inputs["Factor"]),
        (mix.outputs[0], multiply.inputs[2]),
        (glare.outputs["Image"], multiply.inputs[1]),
        (multiply.outputs[0], output.inputs["Image"]),
    ):
        tree.links.new(source, dest)


def studio(name):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.name = name
    scene.render.engine = "CYCLES"
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = "OPENIMAGEDENOISE"
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 3
    scene.cycles.volume_bounces = 0
    scene.cycles.volume_step_rate = 2
    scene.cycles.volume_max_steps = 96
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Punchy"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.world = bpy.data.worlds.new("Foundry ambient")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs["Color"].default_value = (.12, .17, .24, 1)
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = .17
    compositor(scene)
    return scene


def body(obj, active):
    select(obj)
    bpy.ops.rigidbody.object_add()
    rigid = obj.rigid_body
    rigid.type = "ACTIVE" if active else "PASSIVE"
    rigid.collision_shape = "CONVEX_HULL" if active else "MESH"
    rigid.friction = .85
    rigid.restitution = 0
    rigid.use_margin = True
    rigid.collision_margin = .006
    if active:
        rigid.linear_damping = .7
        rigid.angular_damping = .88
        rigid.use_deactivation = True


def build_settled_pile(models, floor, terrain_mat, releases, rng, *, frames=90):
    """Drop an expanding spiral of convex hulls and bake the evaluated Bullet poses."""
    from math import cos, pi, sin, sqrt
    from mathutils.bvhtree import BVHTree

    scene = bpy.context.scene
    scene.frame_set(1)
    vertices = []
    sides = 18
    for radius, elevation in ((3.84, -.02), (2.73, .45), (1.70, 1.09), (0.74, 1.29)):
        for i in range(sides):
            angle = i / sides * 2 * pi
            r = radius * (1 + .11 * sin(i * 2.4))
            vertices.append((r * cos(angle), r * sin(angle), elevation + .085 * sin(i * 4.2)))
    vertices.append((0, 0, 1.34))
    faces = []
    for ring in range(3):
        for i in range(sides):
            a, b = ring * sides + i, ring * sides + (i + 1) % sides
            faces.extend(((a, b, a + sides), (b, b + sides, a + sides)))
    faces.extend((3 * sides + i, 3 * sides + (i + 1) % sides, len(vertices) - 1) for i in range(sides))
    data = bpy.data.meshes.new("Slag terrain")
    data.from_pydata(vertices, [], faces)
    terrain = bpy.data.objects.new("Foundry slag mound", data)
    bpy.context.collection.objects.link(terrain)
    data.materials.append(terrain_mat)
    body(floor, False)
    body(terrain, False)
    world = scene.rigidbody_world
    world.substeps_per_frame = 24
    world.time_scale = 3.2
    world.solver_iterations = 28
    world.point_cache.frame_end = frames
    bodies = []
    angle_step = pi * (3 - sqrt(5))
    for i, (model, scale, action) in enumerate(releases):
        tier, spoke = divmod(i, 8)
        angle = spoke * angle_step + tier * .81 + rng.uniform(-.18, .18)
        radius = (1.65 - .29 * tier) * rng.uniform(.75, 1.18)
        start = (radius * cos(angle), radius * sin(angle), 2.0 + 1.52 * tier + .055 * spoke)
        obj = models.place(model, start, scale=scale, action=action,
                           rotation=(rng.uniform(65, 122), rng.uniform(-30, 30), rng.uniform(-180, 180)),
                           ground=False)
        bodies.append(obj)
    scene.frame_set(1)
    for obj in bodies:
        body(obj, True)
    before = {}
    for frame in range(1, frames + 1):
        scene.frame_set(frame)
        if frame == frames - 8:
            before = {o: o.evaluated_get(bpy.context.evaluated_depsgraph_get()).matrix_world.copy() for o in bodies}
    graph = bpy.context.evaluated_depsgraph_get()
    matrices = {o: o.evaluated_get(graph).matrix_world.copy() for o in bodies}
    drift = max((matrices[o].translation - before[o].translation).length for o in bodies)
    for obj in [*bodies, floor, terrain]:
        select(obj)
        bpy.ops.rigidbody.object_remove()
        if obj in matrices:
            obj.matrix_world = matrices[obj]
    scene.frame_set(1)
    bpy.context.view_layer.update()

    def surface(obj):
        return BVHTree.FromObject(obj, bpy.context.evaluated_depsgraph_get()), obj.matrix_world.copy()

    surfaces = [surface(o) for o in [terrain, *bodies]]
    candidates = []
    for x, y in product((-.65, -.325, 0, .325, .65), repeat=2):
        for tree, matrix in surfaces:
            inverse = matrix.inverted()
            hit, *_ = tree.ray_cast(inverse @ Vector((x, y, 12)), inverse.to_3x3() @ Vector((0, 0, -1)))
            if hit is not None:
                candidates.append(matrix @ hit)
    apex = max(candidates, key=lambda p: p.z)
    print(f"Settled {len(bodies)} bodies over {frames} frames; last 8 frame maximum drift {drift:.3f} m; apex {tuple(apex)}", flush=True)
    scene["Pile maximum final drift (m)"] = drift
    scene["Pile rigid bodies baked"] = len(bodies)
    return apex
