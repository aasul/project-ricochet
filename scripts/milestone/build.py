"""Run from Blender in background mode. Products live under assets/milestone by default."""
import argparse
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(HERE), str(ROOT)]
sys.dont_write_bytecode = True

from arenas import ACTS, build_kit, build_map

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("job", choices=[*ACTS, "kit", "characters", "executions"])
parser.add_argument("--out", type=Path, default=ROOT/"assets/milestone")
parser.add_argument("--samples", type=int, default=12)
parser.add_argument("--no-previews", action="store_true")
args = parser.parse_args(sys.argv[sys.argv.index("--")+1:])
out = args.out.resolve()
out.mkdir(exist_ok=True,parents=True)
preview = not args.no_previews
if args.job == "kit":
    data = build_kit(out,preview,args.samples)
elif args.job in ACTS:
    data = build_map(args.job,out,preview,args.samples)
else:
    from animation import build_characters
    from execution import build_executions
    data = (build_characters if args.job == "characters" else build_executions)(out,preview,args.samples)
records = out/".records"
records.mkdir(exist_ok=True)
(records/f"{args.job}.json").write_text(json.dumps(data,indent=2)+"\n")
