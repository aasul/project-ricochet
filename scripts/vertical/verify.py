"""Validate the separate parkour asset package and its inherited contracts."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.dont_write_bytecode = True

import numpy as np

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/"scripts/milestone"))

from glb import duration, hierarchy, nodes_by_name, read_glb
from validate import accessor, ground_height, inspect, require

DEFAULT=ROOT/"assets/vertical"
STOCK=ROOT/"assets/milestone"


def actor_contract(row,out):
    path=out/row["file"]
    doc,payload,_,_,clips,metrics=inspect(path,False)
    key=row["id"]
    original=ROOT/"assets"/row["base"]
    base,binary=read_glb(original)
    require(sha256(original.read_bytes()).hexdigest()==row["base_sha256"],f"{key}: base file changed")
    require(payload.startswith(binary),f"{key}: original buffer changed")
    for k in ("meshes","materials","images","textures","scenes","asset"):
        require(doc.get(k)==base.get(k),f"{key}: original {k} changed")
    for i,node in enumerate(base["nodes"]):
        candidate=doc["nodes"][i]
        require({k:v for k,v in candidate.items() if k!="children"}==
                {k:v for k,v in node.items() if k!="children"},f"{key}: node changed: {node['name']}")
        children=[j for j in candidate.get("children",[]) if j<len(base["nodes"])]
        require(children==node.get("children",[]),f"{key}: changed original node children")
    for original in base["animations"]:
        require(clips[original["name"]]==original,f"{key}: prior clip changed: {original['name']}")
    require(len(clips)==len(base["animations"])+len(row["clips"]),f"{key}: unexpected animation count")
    parents=hierarchy(doc)
    for socket in row["sockets"]:
        require(parents[socket["id"]]==socket["bone"],f"{key}: wrong parent for {socket['id']}")
        require(abs(np.linalg.norm(socket["normal"])-1)<.001,f"{key}: invalid contact normal")
        require(abs(np.linalg.norm(socket["rotation"])-1)<.001,f"{key}: invalid contact rotation")
    seams={}
    for spec in row["clips"]:
        name=spec["id"]
        clip=clips[name]
        require(clip["extras"]==spec,f"{key}/{name}: metadata differs from GLB extras")
        require(abs(duration(doc,clip)-spec["duration_s"])<1e-6,f"{key}/{name}: duration mismatch")
        require(abs(spec["frames"]/spec["fps"]-spec["duration_s"])<1e-6,f"{key}/{name}: fps mismatch")
        for windows in spec["hand_phases_frames"].values():
            for phase in windows:
                require(0<=phase["start"]<=phase["end"]<=spec["frames"],f"{key}/{name}: bad contact frame")
        if spec["loop"]:
            pos=0.
            radians=0.
            for channel in clip["channels"]:
                sampler=clip["samplers"][channel["sampler"]]
                values=accessor(doc,payload,sampler["output"])
                if channel["target"]["path"]=="translation":
                    pos=max(pos,float(np.linalg.norm(values[0]-values[-1])))
                elif channel["target"]["path"]=="rotation":
                    dot=abs(float(np.dot(values[0],values[-1])))
                    radians=max(radians,2*float(np.arccos(np.clip(dot,0,1))))
            require(pos<=.002 and radians<=.005,f"{key}/{name}: sampled loop jumps ({pos:.4f}m, {radians:.4f} rad)")
            seams[name]=dict(translation_m=pos,rotation_radians=radians)
    metrics.update(new_clips=len(row["clips"]),preserved_clips=len(base["animations"]),loop_seams=seams)
    for field in ("contact_variant","lod"):
        asset=row.get(field)
        if not asset:
            continue
        variant,_,_,_,variant_clips,variant_metrics=inspect(out/asset,False)
        variant_parents=hierarchy(variant)
        for parent,name in ((p,n) for n,p in parents.items() if n in variant_parents):
            require(parent==variant_parents[name],f"{asset}: path mismatch for {name}")
        if field=="contact_variant":
            require(set(variant_clips)=={c["id"] for c in row["clips"]},f"{asset}: missing clips")
            require(sum(n.startswith("PK_Finger_") for n in variant_parents)==16,
                    f"{asset}: finger nodes missing")
        if field=="lod":
            require(variant_metrics["instanced_triangles"]<metrics["instanced_triangles"],
                    f"{asset}: distant mesh has no reduction")
        metrics[field]=variant_metrics
    return metrics


def verify(out):
    manifest=json.loads((out/"manifest.json").read_text())
    full=manifest["build_stage"]=="full"
    require(len(manifest["modules"])==(20 if full else 3),"Module inventory incomplete")
    require(len(manifest["actors"])==(22 if full else 3),"Actor inventory incomplete")
    require(len(manifest["maps"])==(4 if full else 0),"Map inventory incomplete")
    require(len(manifest["demos"])==(9 if full else 1),"Demo inventory incomplete")
    glbs={}
    def check_asset(path,collision=False):
        result=inspect(out/path,True,collision)
        glbs[path]=result[-1]
        return result
    def check_links(row):
        for rel in (row.get("source"),row.get("preview"),*row.get("previews",())):
            require(not rel or (out/rel).is_file(),f"Missing {rel}")
    for row in manifest["actors"]:
        check_links(row)
        glbs[row["file"]]=actor_contract(row,out)
    for row in manifest["modules"]:
        check_links(row)
        check_asset(row["file"])
        doc,*_=check_asset(row["collision_file"],True)
        require(set(r["id"] for r in row["collision"])<=nodes_by_name(doc).keys(),row["id"])
    routes=[]
    for row in manifest["maps"]:
        check_links(row)
        check_asset(row["file"])
        _,_,_,proxies,*_=check_asset(row["collision_file"],True)
        base_mesh=ROOT/"assets"/row["base_collision"]
        base_vis=ROOT/"assets"/row["base_visual"]
        require(sha256(base_vis.read_bytes()).hexdigest()==row["base_visual_sha256"],f"{row['id']}: base map changed")
        _,_,_,base,*_=inspect(base_mesh,False,collision=True)
        full_proxy=np.concatenate((base,proxies))
        heights=[]
        clearance=[]
        for i,(x,y,z) in enumerate(row["zone"]["waypoints"]):
            h,ceiling=ground_height(full_proxy,x,z,y+.12)
            heights.append(float(h))
            clearance.append(float(ceiling-h) if ceiling<999 else None)
            require(ceiling-h>=1.7,f"{row['id']}: waypoint {i} has inadequate headroom")
            require(abs(h-y)<.32,f"{row['id']}: waypoint {i} expected {y} m, got {h}")
        routes.append(dict(id=row["id"],floor_checks_m=heights,headroom_m=clearance))
    for row in manifest.get("references",[]):
        check_links(row)
    for row in manifest["demos"]:
        check_links(row)
        require(row["actors"]>=2,f"{row['id']}: lacks independent actors")
    return dict(build_stage=manifest["build_stage"],glbs=glbs,map_routes=routes,
                new_clips=sum(len(a["clips"]) for a in manifest["actors"]),
                bytes=sum((out/p).stat().st_size for p in glbs))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,default=DEFAULT)
    args=parser.parse_args()
    result=verify(args.out)
    (args.out/"validation.json").write_text(json.dumps(result,indent=2)+"\n")
    print(f"Validated {len(result['glbs'])} primary GLBs, {result['new_clips']} new takes, "
          f"{len(result['map_routes'])} map routes")
