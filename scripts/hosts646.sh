#!/usr/bin/env bash
# Two disposable integration trees built from the same commit, in alternating order.
set -eu
base=$(realpath "$1")
candidate=$(realpath "$2")
dest=$(realpath -m "$3")
fixture=$(realpath "$4")
test "$base" != "$candidate"
test -s "$fixture"
mkdir -m 700 "$dest"
unset SOFTWARE HEADED SMOKE GESTURES SINGLE CHROME_ARGS PICK_COUNT PACED COMPOSITOR
export NO_GPU=1
failed=0
run() {
    local name=$1
    local code=0
    shift
    date -u +"%FT%TZ $name start" >>"$dest/runs"
    "$@" >"$dest/$name.out" 2>"$dest/$name.err" || code=$?
    if (( code != 0 )); then failed=1; fi
    date -u +"%FT%TZ $name $code" >>"$dest/runs"
    printf '%s exit %s\n' "$name" "$code"
}
for n in 1 2 3 4 5 6; do
    sides=(base candidate)
    if (( n % 2 == 0 )); then sides=(candidate base); fi
    for side in "${sides[@]}"; do
        cd "${!side}"
        export RESULTS="$dest/$n-$side"
        mkdir "$RESULTS"
        sha256sum dist/{cad,studio}/* >"$RESULTS/assets"
        run "$n-$side-picks" timeout 120 node scripts/pick425.mjs
        run "$n-$side-bench" timeout 600 node scripts/subrack4.mjs bench dist
        if (( n <= 2 )); then
            run "$n-$side-motion" timeout 360 node scripts/gestures3.mjs dist
        fi
        sha256sum -c "$RESULTS/assets" >"$RESULTS/verified"
    done
done
cd "$candidate"
export DIST="$candidate/counted" CYCLES=1500
sha256sum counted/{cad,studio}/* "$fixture" >"$dest/control-assets"
run preview timeout 3600 node scripts/cycles645.mjs "$dest/preview.json" preview
run assembly timeout 3600 node scripts/cycles645.mjs "$dest/assembly.json" assembly "$fixture"
sha256sum -c "$dest/control-assets" >"$dest/control-verified"
cat "$dest/runs"
exit "$failed"
