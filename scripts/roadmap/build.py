"""Build one Project Ricochet roadmap batch with Blender in background mode."""

import argparse
import sys
from importlib import import_module
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(HERE), str(ROOT / "scripts/milestone"), str(ROOT)]
sys.dont_write_bytecode = True

from production import write_json


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", choices=("structures", "machinery", "berserker", "review", "environment",
                                          "environment_review", "contracts", "evolutions", "creatures",
                                          "evolution_review", "combinations", "collective", "leviathan", "bosses_roadmap",
                                          "modules", "pursuer", "player_body", "cinematics", "support_variants",
                                          "interaction_details", "collapse_layouts", "player_equipment"))
    parser.add_argument("--out", type=Path, default=ROOT / "assets/roadmap")
    args = parser.parse_args(sys.argv[sys.argv.index("--")+1:])
    out = args.out.resolve()
    batch = import_module(args.batch)
    records = batch.build(out)
    write_json(out / "records" / f"{args.batch}.json", records)


if __name__ == "__main__":
    main()
