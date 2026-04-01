#!/usr/bin/env bash
set -euo pipefail

pipeline="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
project="$(cd -- "$pipeline/../.." && pwd)"
destination="${RICOCHET_VERTICAL_OUT:-$project/assets/vertical}"
stage="${1:-full}"
if (($#)); then
    shift
fi
threads="${RICOCHET_RENDER_THREADS:-8}"
blender_bin="${RICOCHET_BLENDER:-blender}"

vertical_blender() {
    ALSOFT_DRIVERS=null "$blender_bin" --background --factory-startup --threads "$threads" \
        --python-exit-code 1 --python "$pipeline/$1" -- "${@:2}"
}

vertical_blender audit.py --out "$destination/source_audit.json"
vertical_blender build.py --stage "$stage" --out "$destination" "$@"
vertical_blender contact_review.py --out "$destination/contact_validation.json"
"${RICOCHET_PYTHON:-python3}" -B "$pipeline/verify.py" --out "$destination"
