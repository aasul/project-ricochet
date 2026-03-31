"""Evaluate reference wall/ledge clip poses and emit operational contact metrics."""
import argparse
import json
from pathlib import Path
import sys

sys.dont_write_bytecode = True

import bpy
from mathutils import Vector

ROOT=Path(__file__).resolve().parents[2]
sys.path[:0]=[str(Path(__file__).parent),str(ROOT),str(ROOT/"scripts/milestone")]

from animation import make_rig
from execution import local_geometry
from hands import articulate
import player


def evaluate():
    _,rig=make_rig("player_gauntlets")
    articulate(rig)
    bpy.context.view_layer.update()
    geo=local_geometry(rig)
    rows={}
    for take in player.TAKES:
        if not any(player.contact_profile(take,s) for _,s in player.SIDES):
            continue
        contacts={}
        for hand,s in player.SIDES:
            gaps=[]
            clamps=[]
            penetrations=[]
            stability=[]
            for start,end in player.contact_profile(take,s):
                points=[]
                for frame in range(take.frames+1):
                    t=frame/take.frames
                    if not start <= t <= end:
                        continue
                    pose=player.sample(rig,take,t)
                    actual,target,anchor,normal,weight,_=pose.contacts[hand]
                    if weight < .985:
                        continue
                    eye=player.camera_path(take,t)
                    orientation=player.camera_rotation(take,t)
                    surface_points=[]
                    for name,(vertices,_) in geo.items():
                        if name==f"wrist_{hand}" or name.startswith((f"PK_Finger_{hand}_",f"PK_Thumb_{hand}")):
                            matrix=pose.matrix(name)
                            surface_points.extend(orientation@(matrix@v)+eye for v in vertices)
                    # Horizontal support exists behind the lip. Ignore tips
                    # curled down the free side of the ledge.
                    if normal.z>.5:
                        surface_points=[p for p in surface_points if p.y<=-.51]
                    if surface_points:
                        clearance=min((p-anchor).dot(normal) for p in surface_points)
                        gaps.append(max(0,clearance))
                        penetrations.append(max(0,-clearance))
                    clamps.append((actual-target).length)
                    points.append(orientation@actual+eye)
                if points:
                    stability.append(max((p-points[0]).length for p in points))
            contacts[hand] = dict(frames=len(clamps),max_gap_m=max(gaps,default=0),
                                  max_plane_penetration_m=max(penetrations,default=0),
                                  max_ik_clamp_m=max(clamps,default=0),
                                  max_loaded_wrist_drift_m=max(stability,default=0))
        rows[take.name]=contacts
    return rows


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,required=True)
    options=parser.parse_args(sys.argv[sys.argv.index("--")+1:])
    options.out.parent.mkdir(parents=True,exist_ok=True)
    options.out.write_text(json.dumps(evaluate(),indent=2)+"\n")
