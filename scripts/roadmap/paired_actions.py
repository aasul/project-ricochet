"""Read authored wrist motion and event timings from the shipped execution pairs."""

import json

import bpy

from production import ROOT, select_take

MILESTONE = ROOT / "assets" / "milestone"


def pairs():
    return json.loads((MILESTONE / "manifest.json").read_text(encoding="utf-8"))["executions"]


def player_samples(row, frame_numbers, *, local=False):
    with bpy.data.libraries.load(str(MILESTONE / row["source"][1]), link=False) as (source, dest):
        dest.objects = [name for name in source.objects if name == "player_gauntlets_rig"]
    donor, = dest.objects
    scene = bpy.context.scene
    scene.collection.objects.link(donor)
    select_take(donor, row["clip"])
    samples = []
    for frame in frame_numbers:
        scene.frame_set(frame)
        samples.append({bone.name:(bone.matrix_basis if local else bone.matrix).copy()
                        for bone in donor.pose.bones})
    rests = {bone.name: bone.matrix_local.copy() for bone in donor.data.bones}
    bpy.data.objects.remove(donor, do_unlink=True)
    scene.frame_set(0)
    return samples, rests
