#!/bin/sh
set -eu
mkdir -p out
root=${RESULTS:-$(mktemp -d "$PWD/out/m55.XXXXXXXX")}
mkdir -p "$root"
test -z "$(ls -A "$root")" || { echo "Use a fresh directory" >&2; exit 2; }
root=$(realpath "$root")
echo "M5.5 local evidence: $root"
py=${PYTHON:-python3}
export SLICER_INFO_ONLY=1
case "$1" in
    native) python3 scripts/native55.py "$root" ;;
    fixtures) "$py" scripts/handoff55.py "$root" ;;
    browser|full)
        if [ "$1" = full ]; then
            : "${M5_DIST:?Use the matching frozen Studio and worker at 17e7bd6}"
            test -s "$M5_DIST/cad/cad_worker_bg.wasm"
            test -s "$M5_DIST/studio/studio_bg.wasm"
            python3 scripts/payload55.py "$M5_DIST" "${DIST:-dist}" >"$root/payload.json"
        fi
        python3 scripts/native55.py "$root/native"
        PRIVACY_PROJECT="$root/native/private/project.cadproject.json" RESULTS="$root/browser" node scripts/prepare55.mjs tour
        "$py" scripts/verify55.py "$root/native" "$root/browser" >"$root/geometry.json"
        if [ "$1" = full ]; then
            "$py" scripts/handoff55.py "$root/private"
            scripts/verified.sh cargo run --locked --release -p cad-documents --features kernel --example prepare55 >"$root/native.json"
            RESULTS="$root/browser" node scripts/prepare55.mjs bench
            profile=${PROFILE_DIST:-$root/profile}
            if [ -z "${PROFILE_DIST:-}" ]; then sh scripts/profile35.sh "$profile" "${DIST:-dist}" customizer; fi
            DIST="$profile" RESULTS="$root/browser" node scripts/prepare55.mjs soak
            python3 scripts/summary55.py "$root"
        fi ;;
    *) exit 2 ;;
esac
