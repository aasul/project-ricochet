"""Independent attachable Symbiote and Parasite rigs with explicit handoffs."""

from functools import partial
from math import cos, pi, sin, tau
import struct

from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

from animation import Frame, envelope, smooth
from enemy_assets import sampled_clip
from glb import nodes_by_name, read_glb
from kit import Form
from production import Asset, ROOT, xyz
from utils.rigging import armature


def creature_pose(rig, crawler, mode, t):
    pose = Frame(rig)
    wave = sin(t*tau)
    squeeze = envelope(t,.47,.17,.91)
    close = smooth((t-.19)/.59)
    if mode in ("attached", "support", "shock", "reanimate"):
        close = 1
    if mode in ("detach", "interrupted", "death", "forced"):
        close = 1-smooth(t/.63)
    if mode in ("approach", "fall", "recover"):
        close = 0
    if mode == "approach":
        pose.pose("root",(3*cos(2*t*tau),4*wave,0),(0,0,.026*cos(2*t*tau)))
    elif mode in ("shock","interrupted","forced"):
        pose.pose("root",(-37*squeeze,13*squeeze,-17*squeeze),(0,0,.069*squeeze))
    elif mode in ("detach","fall","death"):
        progress = smooth(t)
        sign = -1 if mode=="death" else 1
        pose.pose("root",(sign*59*progress,22*progress,16*progress),(0,0,-.07*progress))
    elif mode == "recover":
        pose.pose("root",(17*(1-smooth(t)),0,0),(0,0,-.11*(1-smooth(t))))
    else:
        pose.pose("root",(6*squeeze,2*wave,0),(0,0,-.055*close+.022*wave))
    for i in range(6 if crawler else 4):
        side = 1 if i%2 else -1
        row = i//2
        q = t*tau + pi*((i+row)%2)
        drive = .0 if mode != "approach" else sin(q)
        kick = squeeze if mode in ("fall","forced","death","interrupted") else 0
        pose.pose(f"arm_{i}",(9*wave+18*drive,26*side*close-33*side*kick,
                              -15*side*close+20*drive*side))
        pose.pose(f"clamp_{i}",(3*wave-13*drive,side*(31*close-21*kick),17*side*close-8*drive*side))
    signal = 1.0 if mode in ("support","reanimate") else .38
    pose.pose("mantle",(-15*squeeze*signal,12*wave*signal,5*wave))
    return pose


def shell(asset,rig,crawler):
    f = Form()
    if crawler:
        f.shell((0,0,.32),((-.16,.21),(-.09,.34),(.04,.37),(.18,.32),(.26,.16)),"rubber",sides=6)
        f.panel(0,-.35,.37,.45,.28,.14,"oxide",.097)
        for i in range(3):
            y = -.12+i*.14
            f.box((0,y,.516),(.53-i*.038,.092,.143),"tread",chamfer=.051)
            f.beam((0,y-.041,.567),(0,y+.052,.608),.046,"violet",sides=7)
        f.beam((-.14,-.37,.375),(.14,-.37,.375),.035,"violet",sides=8)
        for side in (-1,1):
            f.pipe([(side*.142,-.37,.309),(side*.21,-.52,.285),(side*.084,-.55,.267)],.026,"steel",False)
    else:
        f.shell((0,.05,.48),((-.23,.16),(-.136,.22),(.055,.30),(.18,.25),(.29,.15)),"oxide",sides=8)
        f.box((0,.057,.693),(.35,.42,.13),"tread",chamfer=.069)
        f.box((0,-.15,.46),(.36,.21,.18),"iron",chamfer=.049)
        for x in (-.096,0,.096):
            f.beam((x,-.282,.472),(x,-.306,.472),.036,"green",sides=8)
        for side in (-1,1):
            f.pipe([(side*.19,.12,.61),(side*.24,.24,.54),(side*.10,.38,.39)],.051,"steel",False)
    asset.piece("creature_carapace",f,bone=(rig,"mantle"))


def torso_surface(host, mesh_name, mount_height):
    doc, payload = read_glb(ROOT / "assets" / "vertical" / "actors" / f"{host}.glb")
    names = nodes_by_name(doc)
    mesh_node, mount_node = (doc["nodes"][names[name]]
                             for name in (mesh_name, "PK_Support_UpperBack"))
    if not any({names[mesh_name], names["PK_Support_UpperBack"]} <= set(node.get("children", ()))
               for node in doc["nodes"]):
        raise ValueError(f"{host}: contact mesh must share the live mount joint")

    def transform(node):
        x,y,z,w = node.get("rotation", (0,0,0,1))
        return Matrix.LocRotScale(node.get("translation", (0,0,0)),
                                  Quaternion((w,x,y,z)), node.get("scale", (1,1,1)))

    def values(index, format):
        accessor = doc["accessors"][index]
        view = doc["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        stride = view.get("byteStride", struct.calcsize(format))
        return (struct.unpack_from(format, payload, start + stride*i)
                for i in range(accessor["count"]))

    to_blender = Matrix.Rotation(pi/2, 4, "X")
    to_rig = to_blender @ Matrix.Translation((0, mount_height, 0)) @ transform(mount_node).inverted() @ transform(mesh_node)
    vertices, faces = [], []
    for primitive in doc["meshes"][mesh_node["mesh"]]["primitives"]:
        offset = len(vertices)
        vertices.extend(to_rig @ Vector(p) for p in values(primitive["attributes"]["POSITION"], "<3f"))
        index = primitive["indices"]
        format = {5121:"<B", 5123:"<H", 5125:"<I"}[doc["accessors"][index]["componentType"]]
        indices = [offset+i for i, in values(index, format)]
        faces.extend(tuple(indices[i:i+3]) for i in range(0, len(indices), 3))
    return BVHTree.FromPolygons(vertices, faces, all_triangles=True)


def fitted_host_clips(asset, rig, pads, specs, crawler):
    fits = []
    name, mount_height, active, cue, hosts = (
        ("parasite", .225, "reanimate", 5/46, (("brute", "torso_mesh"),
         ("enemy_shieldbearer", "torso_mesh"), ("swarmer", "torso_mesh")))
        if crawler else
        ("symbiote", .25, "support", 14/34, (("brute", "torso_mesh"), ("enemy_stalker", "thorax_mesh")))
    )
    for host, torso in hosts:
        surface = torso_surface(host, torso, mount_height)
        contact_pose = creature_pose(rig, crawler, active, cue)
        contacts = []
        for i, rest in enumerate(pads):
            lower = rig.data.bones[f"clamp_{i}"]
            pad = contact_pose.matrix(lower.name) @ lower.matrix_local.inverted() @ rest
            contacts.append(surface.find_nearest(pad)[0])
        fit = dict(host=host, mesh=torso, socket="PK_Support_UpperBack",
                   contact_points_in_mount_m=[xyz(p-Vector((0,0,mount_height))) for p in contacts],
                   clips={})
        for suffix,frames,mode,entry,exit,loop,events in specs:
            if suffix not in ("attach", "attached_idle", "reanimate" if crawler else "strengthen_host"):
                continue
            gaps = []

            def sample(t):
                pose = creature_pose(rig, crawler, mode, t)
                weight = smooth((t*frames-8)/5) if mode=="attach" else 1.
                for i, (rest, target) in enumerate(zip(pads, contacts)):
                    upper, lower = f"arm_{i}", f"clamp_{i}"
                    end = pose.matrix(lower) @ rig.data.bones[lower].matrix_local.inverted() @ rest
                    pole = pose.matrix(lower).translation - pose.matrix(upper).translation
                    pose.solve(upper, lower, None, end.lerp(target, weight), pole, end_rest=rest)
                    if weight == 1.:
                        fitted = pose.matrix(lower) @ rig.data.bones[lower].matrix_local.inverted() @ rest
                        gaps.append((fitted-target).length)
                return pose

            clip = f"{name}_{host}_{suffix}"
            sampled_clip(asset, rig, clip, frames, entry, exit, sample, loop=loop, events=events)
            fit["clips"][suffix] = dict(id=clip, max_locked_gap_m=round(max(gaps), 6))
        fits.append(fit)
    asset.record["host_contact_profiles"] = fits


def creature(out, crawler):
    name = "parasite" if crawler else "symbiote"
    asset = Asset(out,f"evolution_{name}","enemy_evolution","independent")
    joints = {"root":((0,0,0),(0,0,.19),None), "mantle":((0,0,.38),(0,0,.64),"root")}
    colors = ("violet","oxide") if crawler else ("green","steel")
    for i in range(6 if crawler else 4):
        s = 1 if i%2 else -1
        row = i//2
        y = -.20+row*.20 if crawler else -.13+row*.29
        a = (.235*s,y,.36 if crawler else .49)
        b = ((.47-.027*row)*s,y-.09+row*.083,.37 if crawler else .388)
        c = ((.58-.022*row)*s,y-.14+row*.14,.055 if crawler else .115)
        joints[f"arm_{i}"] = (a,b,"mantle")
        joints[f"clamp_{i}"] = (b,c,f"arm_{i}")
    rig = armature(f"{name}_rig",joints)
    shell(asset,rig,crawler)
    pads = []
    for i in range(6 if crawler else 4):
        a,b,_ = joints[f"arm_{i}"]
        _,c,_ = joints[f"clamp_{i}"]
        upper,lower = Form(),Form()
        upper.beam(a,b,.085 if crawler else .082,"rubber",tip=.045,sides=8)
        a,b,c = map(Vector,(a,b,c))
        upper.beam(a.lerp(b,.25),a.lerp(b,.66),.078,colors[1],sides=7)
        lower.beam(b,c,.055 if crawler else .071,"tread",tip=.026,sides=8)
        s = 1 if i%2 else -1
        end = c+Vector((-.097*s,-.044,.028 if crawler else -.012))
        pads.append(end)
        lower.beam(c,end,.041,colors[1],tip=.010,sides=6)
        lower.beam(b.lerp(c,.27),b.lerp(c,.64),.066,colors[0],tip=.042,sides=6)
        asset.piece(f"arm_chitin_{i}",upper,bone=(rig,f"arm_{i}"))
        asset.piece(f"clamp_chitin_{i}",lower,bone=(rig,f"clamp_{i}"))
        asset.socket(f"clamp_pad_{i}",end,"host_contact",normal=(0,0,-1),bone=(rig,f"clamp_{i}"))
    asset.socket("host_mount",(0,0,.225 if crawler else .25),"host_alignment",normal=(0,0,-1))
    asset.socket("host_fx_origin",(0,0,.51),"effect",bone=(rig,"mantle"))
    asset.box("body",(0,0,.29 if crawler else .37),(.72,.74,.60 if crawler else .72),role="character_reference")
    asset.record.update(host=dict(eligible=["brute","enemy_shieldbearer","swarmer"] if crawler else ["brute","enemy_stalker"],
                                  socket="PK_Support_UpperBack",host_state="defeated" if crawler else "alive",
                                  creature_socket="host_mount",align_normal=True,disables_actor_motion_when_attached=True),
                        host_variant="parasite_host_marker" if crawler else None,
                        independent_entity=True,center_of_mass=xyz((0,0,.35)))
    specs = [
        ("approach",24 if crawler else 28,"approach","ground","ground",True,{"foot_contact_a":0,"foot_contact_b":12}),
        ("attach",25,"attach","ground","attached",False,{"clamp_approach":5,"grip":13,"host_parented":18}),
        ("attached_idle",36,"attached","attached","attached",True,{}),
        ("forced_separation",20,"forced","attached","air",False,{"grip_lost":4,"host_released":7,"ragdoll":20}),
        ("detach",21,"detach","attached","air",False,{"release":12}),
        ("fall",24,"fall","air","fall",False,{"release":2,"ragdoll":24}),
        ("recover",20,"recover","fall","ground",False,{"landing":3,"recovery":15}),
    ]
    if crawler:
        specs.extend((
            ("reanimate",46,"reanimate","attached","attached",False,{"reanimation_start":5,"host_controls_live":38}),
            ("reanimation_interrupted",20,"interrupted","attached","air",False,{"interrupt":3,"release":10}),
            ("defeat",22,"death","ground","ragdoll",False,{"collapse":9,"ragdoll":22}),
        ))
    else:
        specs.extend((
            ("strengthen_host",34,"support","attached","attached",False,{"telegraph":4,"host_boost":14}),
            ("host_hit_reaction",17,"shock","attached","attached",False,{"impact":5}),
        ))
    for suffix,frames,mode,entry,exit,loop,events in specs:
        sampled_clip(asset,rig,f"{name}_{suffix}",frames,entry,exit,partial(creature_pose,rig,crawler,mode),
                     loop=loop,events=events,runtime_ik=("host_clamp_pads",) if "attached" in (entry,exit) else ())
    fitted_host_clips(asset, rig, pads, specs, crawler)
    return asset.finish(rig)


def host_marker(out):
    asset = Asset(out,"parasite_host_marker","enemy_evolution_attachment","reanimated")
    f = Form()
    f.box((0,0,.041),(.30,.24,.082),"rubber",chamfer=.061)
    for i in range(6):
        a = tau*i/6
        f.pipe([(.073*cos(a),.073*sin(a),.065),(.17*cos(a),.17*sin(a),.050),
                (.23*cos(a+.24),.23*sin(a+.24),.009)],.018,"violet",False)
    f.shell((0,0,.06),((0,.055),(.045,.084),(.067,.057)),"violet",sides=8)
    asset.piece("host_reanimation_indicator",f)
    asset.socket("mount",(0,0,0),"shared_host_mount")
    asset.record.update(gameplay_collision=False,attachment_to="PK_Support_UpperBack")
    return asset.finish()


def build(out):
    return [creature(out,False),creature(out,True),host_marker(out)]
