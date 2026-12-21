#!/bin/sh
set -eu
mkdir -p out
export RESULTS=${RESULTS:-$(mktemp -d "$PWD/out/project45.XXXXXXXX")}
release=${DIST:-dist}
py=${PYTHON:-python3}
"$py" scripts/fixture35.py "$RESULTS"
node scripts/projects45.mjs smoke "$release"
"$py" scripts/verify45.py "$RESULTS"
if [ "$1" = full ]; then
    profile=${PROFILE_DIST:-$RESULTS/profile}
    if [ -z "${PROFILE_DIST:-}" ]; then sh scripts/profile35.sh "$profile" "$release"; fi
    node scripts/projects45.mjs soak "$profile"
    node scripts/projects45.mjs baseline "${BASE_DIST:?Set BASE_DIST to the frozen pre-project distribution}"
    node scripts/projects45.mjs bench "$release"
    python3 scripts/summary45.py "$RESULTS"
fi
