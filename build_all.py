import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

import brute
import debris
import hazards
import player_gauntlets
import swarmer
import volatile_orb
from build_expansion import build_asset

ASSETS = {**player_gauntlets.ASSETS, **swarmer.ASSETS, **brute.ASSETS, **volatile_orb.ASSETS,
          **debris.ASSETS, **hazards.ASSETS}


def build_all(directory=ROOT / "exports"):
    directory.mkdir(exist_ok=True)
    for name, build in ASSETS.items():
        build_asset(directory, name, build)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Export the original Ricochet asset set.")
    parser.add_argument("--output-dir", type=Path, default=ROOT / "exports")
    arguments = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    try:
        build_all(parser.parse_args(arguments).output_dir)
    except Exception as exc:
        # Also signal failure when invoked without Blender's --python-exit-code.
        import traceback

        traceback.print_exception(exc)
        sys.stdout.flush()
        sys.stderr.flush()
        raise SystemExit(1) from exc
