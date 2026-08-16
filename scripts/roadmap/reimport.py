"""Reimport all manifest GLBs with Blender and check scene and animation payloads."""

import argparse
import json
from math import isfinite
from pathlib import Path
import sys

import bpy

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent / "milestone"))

from glb import read_glb


def inspect(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = 24
    if bpy.ops.import_scene.gltf(filepath=str(path)) != {"FINISHED"}:
        raise ValueError("import did not finish")
    doc,_ = read_glb(path)
    visible = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    if not visible or any(not isfinite(c) for o in visible for v in o.data.vertices for c in v.co):
        raise ValueError("missing or non-finite geometry")
    actions = {a.name:a for a in bpy.data.actions if a.users}
    for clip in doc.get("animations",()):
        action = actions.get(clip["name"])
        if action is None:
            raise ValueError(f"missing reimported action {clip['name']}")
        if action.frame_range[1] <= action.frame_range[0]:
            raise ValueError(f"zero-length reimported action {action.name}")
    return dict(meshes=len(visible),actions=len(actions))


def main(out):
    manifest = json.loads((out/"manifest.json").read_text(encoding="utf-8"))
    files = [row[key] for row in manifest["assets"] for key in ("file","collision_file") if row.get(key)]
    passed,errors = {},{}
    for relative in files:
        try:
            passed[relative] = inspect(out/relative)
        except (RuntimeError,ValueError) as exc:
            errors[relative] = str(exc)
    (out/"reimport.json").write_text(json.dumps(dict(blender=bpy.app.version_string,passed=passed,errors=errors),
                                               indent=2)+"\n",encoding="utf-8")
    print(f"Reimported {len(passed)}/{len(files)} GLBs")
    for path,error in errors.items():
        print(f"{path}: {error}")
    if errors:
        raise RuntimeError("Reimport validation failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,default=HERE.parents[1]/"assets/roadmap")
    main(parser.parse_args(sys.argv[sys.argv.index("--")+1:]).out.resolve())
