#!/bin/sh
set -eu
case "${1:-}" in
    smoke) ;;
    full) : "${BASE_DIST:?Set BASE_DIST to the frozen pre-project distribution}" ;;
    *) echo "usage: sh scripts/check45.sh smoke|full" >&2; exit 2 ;;
esac
mkdir -p out
RESULTS=${RESULTS:-$(mktemp -d "$PWD/out/project45.XXXXXXXX")}
mkdir -p "$RESULTS"
if [ -n "$(ls -A "$RESULTS")" ]; then
    echo "Use a fresh results directory for disposable browser profiles" >&2
    exit 2
fi
export RESULTS
release=${DIST:-dist}
py=${PYTHON:-python3}
"$py" scripts/fixture35.py "$RESULTS"
node scripts/projects45.mjs smoke "$release"
"$py" scripts/verify45.py "$RESULTS"
if [ "$1" = full ]; then
    profile=${PROFILE_DIST:-$RESULTS/profile}
    if [ -z "${PROFILE_DIST:-}" ]; then sh scripts/profile35.sh "$profile" "$release" customizer; fi
    node scripts/projects45.mjs soak "$profile"
    node scripts/projects45.mjs baseline "$BASE_DIST"
    node scripts/projects45.mjs bench "$release"
    python3 scripts/summary45.py "$RESULTS"
fi
