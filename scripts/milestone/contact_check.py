"""Inspect wrist mesh contacts in saved aligned Blender scenes at half-frame steps."""
import argparse
import json
from pathlib import Path
import sys

import bpy
from mathutils.bvhtree import BVHTree


def mesh_tree(objects):
    vertices=[]
    polys=[]
    for obj in objects:
        offset=len(vertices)
        vertices.extend(obj.matrix_world@v.co for v in obj.data.vertices)
        polys.extend(tuple(offset+i for i in p.vertices) for p in obj.data.polygons)
    return BVHTree.FromPolygons(vertices,polys)


def check(out):
    path=out/".records/executions.json"
    rows=json.loads(path.read_text())
    for row in rows:
        bpy.ops.wm.open_mainfile(filepath=str(out/row["source"][-1]))
        scene=bpy.context.scene
        player=next(o for o in scene.objects if o.type=="ARMATURE" and o.name.startswith(
            row["player_asset"]+"_rig"))
        victim=next(o for o in scene.objects if o.type=="ARMATURE" and o is not player)
        hands=[next(o for o in player.children if o.type=="MESH" and o.parent_bone==f"wrist_{s}")
               for s in ("L","R")]
        body_parts=[o for o in victim.children if o.type=="MESH"]
        samples=[]
        for i in range(scene.frame_end*2+1):
            frame=i//2
            scene.frame_set(frame,subframe=(i%2)*.5)
            left,right=[mesh_tree((o,)) for o in hands]
            body=mesh_tree(body_parts)
            counts=(len(left.overlap(body)),len(right.overlap(body)),len(left.overlap(right)))
            if any(counts):
                samples.append(dict(frame=i/2,left_victim=counts[0],right_victim=counts[1],
                                    left_right=counts[2]))
            if i==scene.timeline_markers["impact"].frame*2:
                for obj,measurement in zip(hands,row["impact_plane_measurements"]):
                    gap=min(body.find_nearest(obj.matrix_world@v.co)[3] for v in obj.data.vertices)
                    measurement["nearest_victim_surface_m"]=round(gap,4)
        row["wrist_mesh_intersections"]=samples
        print(row["id"],len(samples),flush=True)
    path.write_text(json.dumps(rows,indent=2)+"\n")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,required=True)
    check(parser.parse_args(sys.argv[sys.argv.index("--")+1:]).out.resolve())
