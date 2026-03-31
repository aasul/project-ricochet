"""Inventory the original Blender scenes, rigs and actions without opening them for editing."""
import argparse
import json
from pathlib import Path
import sys

sys.dont_write_bytecode = True

import bpy

ROOT = Path(__file__).resolve().parents[2]


def audit(out):
    paths = sorted(
        p for folder in (ROOT / "assets/milestone", ROOT / "art_renders")
        for p in folder.rglob("*.blend")
    )
    rows = []
    for path in paths:
        with bpy.data.libraries.load(str(path)) as (source, _):
            rows.append(dict(path=str(path.relative_to(ROOT)), scenes=source.scenes,
                             actions=source.actions, armatures=source.armatures,
                             collections=source.collections))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(rows, indent=2) + "\n")
    print(f"Inventoried {len(rows)} Blender libraries")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    audit(parser.parse_args(sys.argv[sys.argv.index("--") + 1:]).out)
