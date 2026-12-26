#!/bin/sh
# Run from devenv shell. Build matching release UI + worker first.
set -eu
case "${1:-smoke}" in
    summary) exec python3 scripts/summary4.py "${2:-docs/m4/evidence}" ;;
    smoke|full) ;;
    *) echo "usage: sh scripts/check4.sh smoke|full|summary [evidence]" >&2; exit 2 ;;
esac
mkdir -p out
root=${RESULTS:-$(mktemp -d "$PWD/out/m4.XXXXXXXX")}
mkdir -p "$root"
root=$(realpath "$root")
export RESULTS=$root SLICER_INFO_ONLY=1
echo "M4 evidence: $root"
dist=${DIST:-dist}
py=${PYTHON:-python3}
test -s "$dist/cad/cad_worker_bg.wasm"
test -s "$dist/customizer/customizer_bg.wasm"
cargo test --locked --release -p generators -p cad-documents subrack
scripts/verified.sh cargo test --locked --release -p generators -p cad-documents --features kernel subrack
scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad
cad="${CARGO_TARGET_DIR:-target}/release/cad"
"$cad" defaults modular-subrack >"$root/default.json"
cmp examples/subrack.json "$root/default.json"
"$cad" materialize "$root/default.json" >"$root/default-fork.json"
cmp examples/subrack-fork.json "$root/default-fork.json"
"$cad" validate "$root/default-fork.json"
"$cad" interference "$root/default.json" --json >"$root/interference.json"
node scripts/worker4.mjs "$dist"
node scripts/subrack4.mjs tour "$dist"
"$py" scripts/verify4.py "$root"
if [ "${1:-smoke}" = full ]; then
    profile=${PROFILE_DIST:-$root/profile}
    if [ -z "${PROFILE_DIST:-}" ]; then sh scripts/profile35.sh "$profile" "$dist" customizer; fi
    RESULTS="$root/legacy" PROFILE_DIST="$profile" NO_GPU=1 DIST="$dist" sh scripts/check35.sh smoke
    node scripts/subrack4.mjs soak "$profile"
    node scripts/cancel4.mjs "$dist"
    node scripts/subrack4.mjs bench "$dist"
    python3 scripts/summary4.py "$root"
fi
