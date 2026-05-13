import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

import bosses_steam
import characters_steam
import enemies_steam
import gauntlet_mods
import hazards_steam
import props_steam
from build_expansion import build_asset
from timing import FINISHERS, LEGACY_FINISHERS, STEAM_CLIPS, STEAM_IMPACTS, STEAM_VIEWMODELS

ASSETS = {
    **characters_steam.ASSETS, **gauntlet_mods.ASSETS, **props_steam.ASSETS,
    **hazards_steam.ASSETS, **enemies_steam.ASSETS, **bosses_steam.ASSETS,
}


def build_all():
    directory = ROOT / "assets"
    directory.mkdir(exist_ok=True)
    if ASSETS.keys() != STEAM_CLIPS.keys():
        raise ValueError("Steam builders differ from the asset timing table")
    for name, build in ASSETS.items():
        impacts = STEAM_IMPACTS.get(name)
        if name in STEAM_VIEWMODELS:
            impacts = {clip: ("view_root", impact)
                       for clip, (_, impact) in (LEGACY_FINISHERS | FINISHERS).items()}
        build_asset(directory, name, build, durations=STEAM_CLIPS[name], impacts=impacts)


if __name__ == "__main__":
    build_all()
