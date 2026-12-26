#!/bin/sh
# Enter devenv shell and set CHROME, PYTHON and ENGINE. Use fresh output paths.
set -eu
mode=${1:-smoke}
case "$mode" in
    summary) exec python3 scripts/summary35.py "${2:-docs/m3.5/evidence}" ;;
    smoke) export SMOKE=1 ;;
    full|soak|hardware|display|release) unset SMOKE ;;
    *) echo "usage: sh scripts/check35.sh smoke|full|soak|hardware|display|release|summary" >&2; exit 2 ;;
esac
mkdir -p out
root=${RESULTS:-$(mktemp -d "$PWD/out/m35.XXXXXXXX")}
mkdir -p "$root"
root=$(realpath "$root")
echo "M3.5 results: $root"
export RESULTS=$root
release=${DIST:-dist}
py=${PYTHON:-python3}
case "$mode" in
    hardware) export DISPLAY_MODE=physical; exec sh scripts/display35.sh "$release" ;;
    display) exec sh scripts/display35.sh "$release" ;;
    release)
        # Must run inside a fresh archive as in docs/m3/testing.md.
        unset NO_GPU RESULTS
        SOFTWARE=1 sh scripts/check3.sh
        RESULTS=out/legacy-reports sh scripts/geometry25.sh
        RESULTS=out/assembly-reports sh scripts/geometry3.sh
        M3=1 xvfb-run -a -s '-screen 0 1600x1100x24' node scripts/compat1.mjs
        exit ;;
esac
"$py" scripts/fixture35.py "$root"
profile=${PROFILE_DIST:-$root/profile}
if [ -z "${PROFILE_DIST:-}" ]; then sh scripts/profile35.sh "$profile" "$release" customizer; fi
NO_GPU=1 node scripts/soak35.mjs "$profile"
mkdir "$root/memory"
for name in attached embedded plain; do
    cp "$root/$name.json" "$root/memory/after-$name.json"
done
if [ "$mode" != smoke ]; then
    python3 scripts/summary35.py "$root"
    mkdir "$root/replacement"
    cp "$root/drilled.step" "$root/replacement/"
    NO_GPU=1 RESULTS="$root/replacement" REPLACE=1 STEPS=8 node scripts/soak35.mjs "$profile" embedded
    cp "$root/replacement/embedded.json" "$root/memory/after-replacement.json"
    python3 scripts/summary35.py "$root"
fi
if [ "$mode" = soak ]; then exit; fi
TOUR=1 NO_GPU=1 RESULTS="$root/tour" node scripts/assembly3.mjs "$release"
NO_GPU=1 RESULTS="$root/reference" M35_FIXTURE="$root/drilled.step" node scripts/reference3.mjs "$release"
"$py" scripts/reference35.py "$root"
NO_GPU=1 node scripts/scale35.mjs "$release"
if [ "$mode" = smoke ]; then
    SINGLE=1 PACED=1 RESULTS="$root/single" node scripts/gestures3.mjs "$release"
    PACED=1 RESULTS="$root/multi" node scripts/gestures3.mjs "$release"
    exit
fi
: "${BASE_DIST:?full needs the complete M3 release directory}"
sh scripts/balanced35.sh "$BASE_DIST" "$release"
DISPLAY_MODE=software sh scripts/display35.sh "$release"
cp -r "$BASE_DIST" "$root/baseline"
cp -r "$release" "$root/candidate"
HISTORICAL_DIR="$root/historical" sh scripts/workload3.sh "$root/baseline" "$root/candidate"
python3 scripts/summary35.py "$root"
