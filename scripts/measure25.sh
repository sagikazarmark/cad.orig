#!/bin/sh
# Run from this checkout, on an otherwise idle host. Both inputs are read-only.
set -eu
base=${1:-out/m25-base/dist}
candidate=${2:-dist}
dir=${RESULTS:-out/measure25}
mkdir -p "$dir"
if [ "${SMOKE:-0}" = 1 ]; then
    echo "Smoke runs are unsuitable for the release summary" >&2
    exit 2
fi
NO_GPU=1 node scripts/routes25.mjs "$base" "$candidate" >"$dir/routes.json"
NO_GPU=1 node scripts/retention25.mjs "$base" "$candidate" >"$dir/webgl.json"
RESULTS="$dir/paired" NO_GPU=1 node scripts/bench2.mjs pair "$base" "$candidate"
cp "$dir/paired/m2/results.json" "$dir/m2.json"
cp "$dir/paired/m2.5/results.json" "$dir/m2.5.json"
cp "$dir/paired/comparison.md" "$dir/comparison.md"
