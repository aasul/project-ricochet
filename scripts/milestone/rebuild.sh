#!/usr/bin/env bash
set -euo pipefail

pipeline="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
project="$(cd -- "$pipeline/../.." && pwd)"
destination="${RICOCHET_MILESTONE_OUT:-$project/assets/milestone}"
blender_bin="${RICOCHET_BLENDER:-blender}"
python_bin="${RICOCHET_PYTHON:-python3}"
jobs=(kit sunken_foundry twin_crater_yard skybridge_citadel pillar_colosseum characters executions)

for job in "${jobs[@]}"; do
    ALSOFT_DRIVERS=null "$blender_bin" --background --factory-startup \
        --threads "${RICOCHET_RENDER_THREADS:-6}" --python-exit-code 1 \
        --python "$pipeline/build.py" -- "$job" --out "$destination" "$@"
done

ALSOFT_DRIVERS=null "$blender_bin" --background --factory-startup --python-exit-code 1 \
    --python "$pipeline/contact_check.py" -- --out "$destination"
"$python_bin" "$pipeline/validate.py" --out "$destination"
"$python_bin" "$pipeline/sheets.py" --out "$destination"
