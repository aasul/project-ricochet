"""Assemble the handoff and verify Blender's binary exports without modifying them."""
import argparse
import json
from pathlib import Path
import re
import sys

import numpy as np

sys.dont_write_bytecode = True
from glb import duration, hierarchy, nodes_by_name, read_glb

ROOT=Path(__file__).resolve().parents[2]
MAPS=("sunken_foundry","twin_crater_yard","skybridge_citadel","pillar_colosseum")
COMPONENT = {5120:"i1",5121:"u1",5122:"<i2",5123:"<u2",5125:"<u4",5126:"<f4"}
ELEMENTS = {"SCALAR":1,"VEC2":2,"VEC3":3,"VEC4":4,"MAT4":16}


def require(condition,message):
    if not condition:
        raise ValueError(message)


def accessor(doc,payload,i):
    a=doc["accessors"][i]
    view=doc["bufferViews"][a["bufferView"]]
    dt=np.dtype(COMPONENT[a["componentType"]])
    n=ELEMENTS[a["type"]]
    start=view.get("byteOffset",0)+a.get("byteOffset",0)
    stride=view.get("byteStride",dt.itemsize*n)
    end=start+stride*(a["count"]-1)+dt.itemsize*n
    require(end<=view.get("byteOffset",0)+view["byteLength"],f"Accessor {i} exceeds its view")
    return np.ndarray((a["count"],n),dtype=dt,buffer=payload,offset=start,strides=(stride,dt.itemsize))


def node_transform(n):
    if "matrix" in n:
        return np.array(n["matrix"]).reshape(4,4).T
    x,y,z,w=n.get("rotation",(0,0,0,1))
    matrix=np.eye(4)
    matrix[:3,:3]=np.array([
        [1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],
        [2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],
        [2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)],
    ])*np.array(n.get("scale",(1,1,1)))
    matrix[:3,3]=n.get("translation",(0,0,0))
    return matrix


def scene_nodes(doc):
    def walk(i,parent):
        node=doc["nodes"][i]
        matrix=parent @ node_transform(node)
        yield node,matrix
        for child in node.get("children",()):
            yield from walk(child,matrix)
    for i in doc["scenes"][doc.get("scene",0)]["nodes"]:
        yield from walk(i,np.eye(4))


def inspect(path,strict,collision=False):
    doc,payload=read_glb(path)
    require(len(doc["buffers"])==1 and doc["buffers"][0]["byteLength"]<=len(payload),
            f"{path.name}: invalid BIN reference")
    for view in doc["bufferViews"]:
        require(view.get("byteOffset",0)+view["byteLength"]<=len(payload),f"{path.name}: invalid buffer view")
    cache=[accessor(doc,payload,i) for i in range(len(doc.get("accessors",[])))]
    require(all(np.isfinite(a).all() for a in cache),f"{path.name}: nonfinite accessor")
    count=[]
    triangles=[]
    unique_tris=0
    degenerate=0
    duplicates=0
    for mesh in doc.get("meshes",[]):
        pieces=[]
        for p in mesh["primitives"]:
            attrs=p["attributes"]
            ps=cache[attrs["POSITION"]]
            normals=cache[attrs["NORMAL"]]
            require(np.allclose(np.linalg.norm(normals,axis=1),1,atol=.006),f"{path.name}: nonunit normals")
            if not collision:
                require("TEXCOORD_0" in attrs,f"{path.name}: missing UVs")
                require(len(cache[attrs["TEXCOORD_0"]])==len(ps),f"{path.name}: invalid UV length")
            require(p.get("mode",4)==4,f"{path.name}: expected triangles")
            ids=cache[p["indices"]].reshape(-1,3) if "indices" in p else np.arange(len(ps)).reshape(-1,3)
            tri=ps[ids]
            cross=np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0])
            degenerate+=int(np.count_nonzero(np.linalg.norm(cross,axis=1)<1e-9))
            unique_tris+=len(ids)
            pieces.append(tri)
        mesh_tri=np.concatenate(pieces)
        # Account for intentional connected solids at joins. Count only exact,
        # coincident triangles within the same mesh as candidates for review.
        v=np.round(mesh_tri,5)
        order=np.lexsort((v[:,:,2],v[:,:,1],v[:,:,0]),axis=1)
        v=np.take_along_axis(v,order[:,:,None],axis=1).reshape(len(v),9)
        duplicates+=len(v)-len(np.unique(v,axis=0))
        triangles.append(mesh_tri)
        count.append(len(mesh_tri))
    all_tris=[]
    instanced=0
    positions={}
    for node,m in scene_nodes(doc):
        name=node["name"]
        require(name not in positions,f"{path.name}: ambiguous node {name}")
        positions[name]=m[:3,3]
        if "mesh" in node:
            i=node["mesh"]
            instanced+=count[i]
            all_tris.append(triangles[i]@m[:3,:3].T+m[:3,3])
    points=np.concatenate(all_tris)
    bounds=np.round(np.stack((points.min(axis=(0,1)),points.max(axis=(0,1)))),5)
    require(not strict or degenerate==0,f"{path.name}: {degenerate} degenerate triangles")
    filesizes=[]
    for image in doc.get("images",[]):
        view=doc["bufferViews"][image["bufferView"]]
        filesizes.append(view["byteLength"])
    animations={}
    for clip in doc.get("animations",[]):
        name=clip["name"]
        require(name not in animations,f"{path.name}: duplicate clip {name}")
        animations[name]=clip
        for sampler in clip["samplers"]:
            times=cache[sampler["input"]].ravel()
            require(times[0]>=-1e-5 and np.all(np.diff(times)>0),f"{path.name}: invalid time keys {name}")
            expected=len(times)*(3 if sampler.get("interpolation")=="CUBICSPLINE" else 1)
            require(len(cache[sampler["output"]])==expected,f"{path.name}: mismatched samples {name}")
        for channel in clip["channels"]:
            n=doc["nodes"][channel["target"]["node"]]
            if channel["target"]["path"]=="rotation":
                sampler=clip["samplers"][channel["sampler"]]
                rot=cache[sampler["output"]]
                if sampler.get("interpolation")=="CUBICSPLINE":
                    rot=rot[1::3]
                require(np.allclose(np.linalg.norm(rot,axis=1),1,atol=.005),
                        f"{path.name}: nonunit rotation {name}/{n['name']}")
        for marker,event in clip.get("extras",{}).get("events",{}).items():
            require(0<=event<=duration(doc,clip)+1e-5,f"{path.name}: invalid event {name}/{marker}")
    metrics=dict(bytes=path.stat().st_size,mesh_count=len(triangles),nodes=len(positions),
                 unique_mesh_triangles=unique_tris,instanced_triangles=instanced,
                 world_bounds_bevy=bounds.tolist(),dimensions_m=np.round(bounds[1]-bounds[0],5).tolist(),
                 degenerate_triangles=degenerate,coincident_triangles=duplicates,
                 embedded_texture_bytes=sum(filesizes),animation_count=len(animations))
    return doc,payload,positions,points,animations,metrics


def ground_height(tris,x,z,ref):
    a,b,c = tris[:,0],tris[:,1],tris[:,2]
    det=(b[:,2]-c[:,2])*(a[:,0]-c[:,0])+(c[:,0]-b[:,0])*(a[:,2]-c[:,2])
    mask=abs(det)>1e-9
    a,b,c,det=a[mask],b[mask],c[mask],det[mask]
    u=((b[:,2]-c[:,2])*(x-c[:,0])+(c[:,0]-b[:,0])*(z-c[:,2]))/det
    v=((c[:,2]-a[:,2])*(x-c[:,0])+(a[:,0]-c[:,0])*(z-c[:,2]))/det
    w=1-u-v
    h=(u*a[:,1]+v*b[:,1]+w*c[:,1])[(u>=-1e-6)&(v>=-1e-6)&(w>=-1e-6)]
    below=h[h<=ref+.12]
    above=h[h>ref+.12]
    return max(below,default=-999),min(above,default=999)


def compare_original(key,doc,payload,animations):
    source,binary=read_glb(ROOT/"assets"/f"{key}.glb")
    require(payload.startswith(binary),f"{key}: original binary payload changed")
    for name in ("meshes","materials","images","textures","scenes"):
        require(doc.get(name)==source.get(name),f"{key}: original {name} changed")
    for i,original in enumerate(source["nodes"]):
        candidate=doc["nodes"][i]
        require({k:v for k,v in candidate.items() if k!="children"}==
                {k:v for k,v in original.items() if k!="children"},f"{key}: node transform changed")
        require([n for n in candidate.get("children",[]) if n<len(source["nodes"])]==
                original.get("children",[]),f"{key}: original child order changed")
    for original in source["animations"]:
        require(animations[original["name"]]==original,f"{key}: old clip changed")


def legacy_variants():
    text=(ROOT/"src/glory_kill.rs").read_text()
    body=text.split("pub fn candidate_variants_for_enemy",1)[1].split("pub fn compute_approach_sector",1)[0]
    result={}
    for cases,items in re.findall(r"((?:EnemyKind::\w+\s*\|\s*)*EnemyKind::\w+)\s*=>\s*&\[([^]]*)\]",body):
        for kind in re.findall(r"EnemyKind::(\w+)",cases):
            result[kind]=[s.strip() for s in items.split(",") if s.strip()]
    return result


def verify_sockets(doc,positions,sockets):
    parents=hierarchy(doc)
    transforms={n["name"]:m for n,m in scene_nodes(doc)}
    for s in sockets:
        parent=s["bone"]
        m=transforms[parent]
        local=m[:3,:3]
        _,d,_=np.linalg.svd(local)
        require(np.allclose(d,1,atol=.001),f"Scaled rest bone {parent}")
        require(s["id"] in positions and parents[s["id"]]==parent,f"Bad socket {s['id']}/{parent}")
        error=positions[s["id"]]-(positions[parent]+np.asarray(s["offset"]))
        require(np.linalg.norm(error)<.0001,f"Socket deviates from runtime {s['id']}/{parent}")


def assemble(out):
    load=lambda job: json.loads((out/".records"/f"{job}.json").read_text())
    maps=list(map(load,MAPS))
    kit=load("kit")
    actors=load("characters")
    executions=load("executions")
    metrics={}
    collisions={}
    warnings=[]
    intersections={}
    for row in maps:
        doc,_,pos,_,_,stats=inspect(out/row["file"],True)
        metrics[row["file"]]=stats
        row["dimensions_m"]=stats["dimensions_m"]
        row["bounds_bevy_m"]=stats["world_bounds_bevy"]
        row["runtime"]=dict(
            scene_label="Scene0", realize_collision=True, instantiate_marker_entities=True,
            procedural_arena_fallback=True, light_hints="calibrate Bevy lights",
            ground_height_source="surfaces and ramp endpoints")
        names=nodes_by_name(doc)
        missing=set(row["landmarks"])-names.keys()
        require(not missing,f"{row['id']}: missing landmarks {missing}")
        _,_,collision_pos,tri,_,stats=inspect(out/row["collision_file"],True,collision=True)
        metrics[row["collision_file"]]=stats
        ids={c["id"] for c in row["collision_meshes"]}
        require(ids==set(collision_pos),f"{row['id']}: proxy list does not match the collider file")
        existing_assets={
            "crusher_piston":"hazard_crusher_piston.glb","laser_pylon":"hazard_laser_pylon.glb",
            "cryo_mine":"hazard_cryo_mine.glb","gravity_well":"hazard_gravity_well.glb",
            "pinball_bumper":"hazard_bounce_bumper.glb","explosive_barrel":"explosive_barrel.glb",
            "portal":"biome_portal.glb",
        }
        for group in ("spawns","encounters","grapple_anchors","hazards","interactives"):
            for item in row[group]:
                if item.get("kind") in existing_assets:
                    item["runtime_visual"]="assets/"+existing_assets[item["kind"]]
                name=item["id"]
                require(name in pos and np.allclose(item["position"],pos[name],atol=1e-4),
                        f"{row['id']}: missing or moved socket {name}")
                if group not in ("grapple_anchors",) and item.get("kind")!="ice_zone":
                    x,y,z=item["position"]
                    low,high=ground_height(tri,x,z,y)
                    require(abs(low-y)<=.12 and high-y>1.9,
                            f"{row['id']}: blocked or floating marker {name}, surface {low}, next {high}")
        collisions[row["id"]]=len(ids)
    for row in kit:
        _,_,_,_,_,stats=inspect(out/row["file"],True)
        metrics[row["file"]]=stats
        require(np.allclose(row["dimensions_m"],stats["dimensions_m"],atol=1e-3),
                f"{row['id']}: module dimensions mismatch")
        row["runtime"]=dict(scene_label="Scene0", instantiate_collision=bool(row["collision"]))
        if row["collision"]:
            path=row["collision"]["file"]
            _,_,pos,_,_,stats=inspect(out/path,True,collision=True)
            require(set(pos)=={row["collision"]["id"]},f"{path}: unexpected proxy")
            metrics[path]=stats
    for row in actors:
        doc,binary,pos,_,animations,stats=inspect(out/row["file"],False)
        metrics[row["file"]]=stats
        compare_original(row["id"],doc,binary,animations)
        verify_sockets(doc,pos,row["attachment_points"])
        row["dimensions_m"]=stats["dimensions_m"]
        row["bounds_bevy_m"]=stats["world_bounds_bevy"]
        row["runtime"]=dict(clip_lookup="by name",root_motion=False,owns_gameplay_events=False,
                            preserve_original_graph_entries=True)
        for clip in row["clips"]:
            require(abs(duration(doc,animations[clip["id"]])-clip["duration_s"])<1e-4,row["id"])
    for pair in executions:
        pair["runtime"]=dict(opt_in=True, synchronize_tracks=True,
                             contact_validation="existing live IK and envelope checks",
                             ragdoll_handoff="existing release phase")
        for side in ("victim","player"):
            path=pair[side]
            doc,binary,pos,_,animations,stats=inspect(out/path,False)
            metrics[path]=stats
            compare_original(pair[f"{side}_asset"],doc,binary,animations)
            if side=="victim":
                verify_sockets(doc,pos,pair["attachment_points"])
            clip=animations[pair["clip"]]
            require(abs(duration(doc,clip)-pair["duration_s"])<1e-5 and
                    pair["events"]==clip["extras"]["events"],f"{path}: pair timing drift")
        pair_checks=pair["wrist_mesh_intersections"]
        if pair_checks:
            intersections[pair["id"]]=pair_checks
        for measurement in pair["impact_plane_measurements"]:
            clearance=measurement["nearest_victim_surface_m"]
            if measurement["role"]=="contact" and clearance>.075:
                warnings.append(dict(pair=pair["id"],hand=measurement["hand"],clearance_m=clearance))
    rows=[*maps,*kit,*actors,*executions]
    for row in rows:
        paths=row["source"] if isinstance(row["source"],list) else (row["source"],)
        for name in (*paths,*row.get("previews",())):
            require((out/name).is_file(),f"{row['id']}: missing file {name}")
    textures=[]
    for file in sorted((out/"textures").glob("*.png")):
        raw=file.read_bytes()
        w=int.from_bytes(raw[16:20],"big")
        h=int.from_bytes(raw[20:24],"big")
        textures.append(dict(file=str(file.relative_to(out)),width=w,height=h,
                             bytes=len(raw),decoded_rgba8_bytes=w*h*4))
    manifest=dict(schema_version=1,units="meters",coordinate_system="right-handed +X right, +Y up, -Z forward",
                  path_base="directory containing manifest.json",fps=24,maps=maps,modules=kit,
                  characters=actors,executions=executions,legacy_execution_variants=legacy_variants(),
                  textures=textures,integration="INTEGRATION.md",validation="VALIDATION.md")
    details=dict(glb_count=len(metrics),files=metrics,collision_counts=collisions,
                 contact_warnings=warnings,wrist_mesh_intersections=intersections,
                 texture_rgba8_bytes=sum(t["decoded_rgba8_bytes"] for t in textures),
                 added_motion_clips=sum(c["id"].startswith("rc_") for a in actors for c in a["clips"]),
                 legacy_motion_clips=sum(not c["id"].startswith("rc_") for a in actors for c in a["clips"]))
    (out/"manifest.json").write_text(json.dumps(manifest,indent=2)+"\n")
    (out/"validation.json").write_text(json.dumps(details,indent=2)+"\n")
    print(f"Verified {len(metrics)} GLBs, {len(maps)} maps, {len(kit)} modules, "
          f"{len(actors)} characters/equipment, {len(executions)} pairs")
    if warnings:
        print(f"Review {len(warnings)} wrist surface gaps in validation.json")
    if intersections:
        print(f"Review sampled wrist mesh overlaps in {len(intersections)} pairs")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,default=ROOT/"assets/milestone")
    assemble(parser.parse_args().out)
