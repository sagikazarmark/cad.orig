#!/bin/sh
set -eu
: "${M45_DIST:?Use frozen M4.5}" "${M5_DIST:?Use frozen M5}" "${RESULTS:?Choose a new directory}"
root=$RESULTS
mkdir "$root"
python3 - "$M45_DIST" "$M5_DIST" "${DIST:-dist}" <<'PY'
import hashlib,json,sys
from pathlib import Path
frozen=json.loads(Path("docs/m5/evidence/payload.json").read_text())
current=json.loads(Path("docs/m5-followups/evidence/payload.json").read_text())
for name in ("studio/studio_bg.wasm","cad/cad_worker_bg.wasm"):
    for folder,want in zip(sys.argv[1:],[frozen["base"][name]["sha256"],frozen["candidate"][name]["sha256"],current[name]["after"][2]],strict=True):
        if hashlib.sha256((Path(folder)/name).read_bytes()).hexdigest()!=want:
            raise SystemExit(f"Unmatched distribution: {folder}/{name}")
PY
for run in 1-m45 1-m5 1-current 2-current 2-m5 2-m45; do
    case "$run" in
        *-m45) release=$M45_DIST ;;
        *-m5) release=$M5_DIST ;;
        *) release=${DIST:-dist} ;;
    esac
    RESULTS="$root/$run" node scripts/subrack4.mjs rack "$release"
done
python3 scripts/rack55.py "$root"
