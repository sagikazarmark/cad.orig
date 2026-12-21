#!/bin/sh
# Run after the M3 browser save. The seven historical pairs use geometry25.sh.
set -eu
cad="${CARGO_TARGET_DIR:-target}/release/cad"
py=${PYTHON:-python3}
run=$(mktemp -d out/geometry3.XXXXXXXX)
results=${RESULTS:-$run/reports}
mkdir -p "$results"

verify() {
    "$cad" generate "$2" --format zip,stl --out "$run/$1"
    "$py" scripts/verify3.py "$1" "$2" "$run/$1" ${3:+"$3"} >"$results/$1.json"
    echo "$1: independent poses, STEP, GLB and print checks passed"
}

verify attached examples/attached.json
verify chain examples/chain.json
browser=${M3_BROWSER:-out/m3-browser}
if [ -f "$browser/edited.zip" ]; then
    verify edited "$browser/edited.json" "$browser/edited.zip"
    echo "Edited native/worker parity passed"
else
    verify edited "$browser/edited.json"
    echo "No edited.zip: verified the saved JSON in the CLI only"
fi
"$cad" generate examples/reference.json --format zip --out "$run/reference"
refs=${M3_REFERENCE:-out/reference3}
set -- "$run/reference/bundle.zip"
if [ -f "$refs/reference.zip" ]; then
    "$cad" generate "$refs/reference.json" --format zip --out "$run/imported"
    set -- "$@" "$refs/reference.zip" "$run/imported/bundle.zip"
fi
"$py" scripts/verify_reference3.py "$@" >"$results/reference.json"
echo "Reference orientation and exclusion passed"
echo "M3 reports: $results"
