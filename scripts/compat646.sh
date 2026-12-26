#!/usr/bin/env bash
# Supplement the six paired runs with native export, crossover and legacy tests.
# Arguments: isolated run root with orig27, host27, viewer27; new output directory.
set -euo pipefail
umask 077
unset RESULTS DIST SINGLE SMOKE SOFTWARE HEADED COMPOSITOR CHROME_ARGS PROFILE WASM_NAMES ACTION PICK_COUNT PACED NO_GPU
export SLICER_INFO_ONLY=1 PYTHONDONTWRITEBYTECODE=1
test "${CARGO_NET_OFFLINE:-}" = true
test -s "${OCCT_CACHE:?}/occt-8_0_2_rev0-x86_64_unknown_linux_gnu.tar.xz"
test -x "${PYTHON:?}"
test -x "${CHROME:?}"
parent=$PWD
root=$(realpath "$1")
stage=$(realpath -m "$2")
[[ "$stage" != "$parent" && "$stage" != "$parent/"* ]]
mkdir "$stage"
log=$stage/logs
mkdir "$log"
rev=1bd0a963286da67bb9b18b9eebfc40f5e483b0e6
test "$(head -1 "$root/logs/r27-host-source")" = "$rev"
git diff --exit-code "$rev" -- Cargo.lock Cargo.toml crates projects/dioxus-viewport
git show "$rev:scripts/integrate425.py" | sed "s/\"archive\", \"HEAD\"/\"archive\", \"$rev\"/" >"$log/stage.py"
cmp "$log/stage.py" "$root/logs/r27-host-stage.py"
cargo metadata --locked --format-version 1 >"$stage/before.json"
sha256sum scripts/{compat646.sh,worker646.mjs} Cargo.lock >"$log/inputs"
failed=0
run() {
    local name=$1 status=0
    shift
    date -u +"%FT%TZ $name start" >>"$log/runs"
    "$@" >"$log/$name" 2>&1 || status=$?
    date -u +"%FT%TZ $name $status" >>"$log/runs"
    printf '%s exit %s\n' "$name" "$status"
    if ((status)); then failed=1; tail -8 "$log/$name" | cut -c1-144; fi
}
for mode in base candidate; do
    cd "$parent"
    old=$root/orig27
    if [[ $mode == candidate ]]; then old=$root/host27; fi
    python3 -B "$log/stage.py" "$stage/$mode" "$mode" >"$log/$mode-stage"
    cd "$stage/$mode"
    for path in Cargo.toml Cargo.lock crates projects/dioxus-viewport package-lock.json scripts/ui.sh scripts/profile35.sh web; do
        diff -qr "$path" "$old/$path"
    done
    cp -a "$old/dist" "$old/node_modules" .
    diff -qr dist "$old/dist"
    find dist/{studio,cad} -type f -print0 | sort -z | xargs -0 sha256sum >"$log/$mode-assets"
    cmp "$log/$mode-assets" "$root/paired27/1-$mode/assets"
    sha256sum scripts/{check4.sh,check35.sh,verified.sh,occt.sh,occt.sha256,verify4.py,reference35.py,subrack4.mjs,gestures3.mjs,pick425.mjs,editor62.mjs,rack645.mjs,recovery645.mjs} >"$log/$mode-scripts"
    mkdir -p out/quick/soak
    export CARGO_TARGET_DIR="$stage/build-$mode"
    run "$mode-profile" timeout 1200 sh scripts/profile35.sh profile dist
    run "$mode-soak" timeout 900 env RESULTS=out/quick/soak node scripts/subrack4.mjs soak profile
    run "$mode-studio-recovery" timeout 240 env SOFTWARE=1 node scripts/recovery645.mjs "$log/$mode-recovery.json"
    run "$mode-kernel" timeout 1800 scripts/verified.sh cargo test --release --locked \
        -p cad-runtime -p generators -p cad-kit --features generators/kernel
    run "$mode-export" timeout 1800 env RESULTS="$PWD/out/exports" sh scripts/check4.sh smoke
    if [[ $mode == candidate ]]; then
        run legacy timeout 1200 env RESULTS="$PWD/out/legacy" PROFILE_DIST="$PWD/profile" NO_GPU=1 sh scripts/check35.sh smoke
        run native-check timeout 1200 cargo check --locked -p native
        cp "$parent/scripts/worker646.mjs" scripts/
        run worker-packets timeout 600 env ARCHIVED_646=1 node scripts/worker646.mjs "$stage/base/dist" dist "$log/worker-packets.jsonl"
        for part in carrier ear rail; do
            run "editor-$part" timeout 360 env TOUR=1 node scripts/editor62.mjs "out/$part" rack "$part"
        done
        run faults timeout 420 node scripts/editor62.mjs out/faults faults
    fi
    sha256sum --quiet -c "$log/$mode-assets"
    sha256sum --quiet -c "$log/$mode-scripts"
    cmp Cargo.lock "$old/Cargo.lock"
    # Discard intermediate compiler caches only in this fresh target. Retain
    # the CLI for replays, the two complete distributions and all results.
    if [[ -f $CARGO_TARGET_DIR/.rustc_info.json && ! -L $CARGO_TARGET_DIR ]]; then
        rm -rf "$CARGO_TARGET_DIR"/{debug,release/build,release/deps,wasm32-unknown-unknown/release/build,wasm32-unknown-unknown/release/deps}
    fi
done
cd "$stage/candidate"
run geometry-match cmp ../base/out/exports/geometry.json out/exports/geometry.json
run first timeout 1800 sh scripts/compare425.sh "$stage/base" "$stage/candidate"
for side in base candidate; do
    if test -d "$stage/$side/out/paired"; then mv "$stage/$side/out/paired" "$stage/$side/out/first"; fi
done
run reverse timeout 1800 sh scripts/compare425.sh "$stage/candidate" "$stage/base"
run cross timeout 2400 sh scripts/crossover425.sh "$stage"
for order in first paired; do
    dest=$stage/evidence/$order
    run "$order-evidence" python3 -B scripts/evidence425.py "$stage" "$root/viewer27/demo/dist/public" "$dest" "$order"
    run "$order-summary" python3 -B scripts/summary425.py "$dest"
done
for side in base candidate; do
    (cd "$stage/$side"; sha256sum --quiet -c "$log/$side-assets")
done
cd "$parent"
sha256sum --quiet -c "$log/inputs"
cargo metadata --locked --format-version 1 >"$stage/after.json"
run metadata cmp "$stage/before.json" "$stage/after.json"
sha256sum "$stage"/{before,after}.json >"$log/metadata.sha256"
exit "$failed"
