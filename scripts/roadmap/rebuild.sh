#!/usr/bin/env bash
set -euo pipefail

pipeline="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
project="$(cd -- "$pipeline/../.." && pwd)"
destination="${RICOCHET_ROADMAP_OUT:-$project/assets/roadmap}"
blender_bin="${RICOCHET_BLENDER:-blender}"
python_bin="${RICOCHET_PYTHON:-python3}"
batches=(structures machinery berserker review environment support_variants environment_review interaction_details \
         contracts evolutions creatures evolution_review combinations collective leviathan \
         bosses_roadmap modules pursuer player_body player_equipment cinematics collapse_layouts)

export ALSOFT_DRIVERS=null
for batch in "${batches[@]}"; do
    "$blender_bin" --background --factory-startup --threads "${RICOCHET_RENDER_THREADS:-6}" \
        --python-exit-code 1 --python "$pipeline/build.py" -- "$batch" --out "$destination"
done
"$python_bin" "$pipeline/validate.py" --out "$destination"
"$blender_bin" --background --factory-startup --python-exit-code 1 \
    --python "$pipeline/reimport.py" -- --out "$destination"
