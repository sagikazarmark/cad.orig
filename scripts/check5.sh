#!/bin/sh
set -eu
case "${1:-}" in
    smoke) ;;
    full) : "${M45_DIST:?Use the matching frozen Studio and worker at 3d24059}"
        test -s "$M45_DIST/studio/studio_bg.wasm"
        test -s "$M45_DIST/cad/cad_worker_bg.wasm"
        if cmp -s "$M45_DIST/studio/studio_bg.wasm" "${DIST:-dist}/customizer/customizer_bg.wasm"; then
            echo "Baseline and candidate Studio are identical" >&2
            exit 2
        fi ;;
    *) exit 2 ;;
esac
mkdir -p out
root=${RESULTS:-$(mktemp -d "$PWD/out/m5.XXXXXXXX")}
mkdir -p "$root"
test -z "$(ls -A "$root")" || { echo "Use a fresh directory" >&2; exit 2; }
RESULTS=$(realpath "$root")
export RESULTS SLICER_INFO_ONLY=1
echo "M5 evidence: $RESULTS"
release=${DIST:-dist}
py=${PYTHON:-python3}
python3 scripts/native5.py "$RESULTS"
node scripts/grid5.mjs tour "$release"
"$py" scripts/verify5.py "$RESULTS"
RESULTS="$RESULTS/sample" node scripts/grid5.mjs sample "$release"
node scripts/storage5.mjs "$release"
if [ "$1" = full ]; then
    RESULTS="$RESULTS/rollback" node scripts/grid5.mjs rollback "$release"
    profile=${PROFILE_DIST:-$RESULTS/profile}
    if [ -z "${PROFILE_DIST:-}" ]; then sh scripts/profile35.sh "$profile" "$release" customizer; fi
    node scripts/grid5.mjs soak "$profile"
    node scripts/grid5.mjs bench "$release"
    for build in base candidate; do
        dir="$release"
        if [ "$build" = base ]; then dir="$M45_DIST"; fi
        (
            export RESULTS="$RESULTS/$build"
            # Only the frozen M4.5 control predates the application split.
            export M45_CONTROL="$build"
            "$py" scripts/fixture35.py "$RESULTS"
            node scripts/projects45.mjs bench "$dir"
            node scripts/subrack4.mjs bench "$dir"
        )
    done
    python3 scripts/summary5.py "$RESULTS"
fi
