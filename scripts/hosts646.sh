#!/usr/bin/env bash
# Two disposable integration trees built from the same commit, in alternating order.
set -euo pipefail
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
        find dist/{cad,studio} -type f -print0 | sort -z | xargs -0 sha256sum >"$RESULTS/assets"
        run "$n-$side-picks" timeout 120 node scripts/pick425.mjs
        run "$n-$side-bench" timeout 600 node scripts/subrack4.mjs bench dist
        if (( n <= 2 )); then
            # Keep the 30-round historical harness intact. Each kind has
            # 2 gestures x 4 active intervals per round, so use 40 here.
            variant=$(mktemp --suffix=.mjs scripts/motion646.XXXXXXXX)
            trap 'rm -f -- "$variant"' EXIT
            sed 's/const rounds = smoke ? 3 : 30;/const rounds = smoke ? 3 : 40;/' scripts/gestures3.mjs >"$variant"
            grep -Fq 'const rounds = smoke ? 3 : 40;' "$variant"
            sha256sum "$variant" | cut -d' ' -f1 >"$RESULTS/motion-source"
            run "$n-$side-motion" timeout 360 node "$variant" dist
            rm -f -- "$variant"
            trap - EXIT
        fi
        sha256sum -c "$RESULTS/assets" >"$RESULTS/verified"
    done
done
cd "$candidate"
export DIST="$candidate/counted" CYCLES=1500
find counted/{cad,studio} "$fixture" -type f -print0 | sort -z | xargs -0 sha256sum >"$dest/control-assets"
run preview timeout 3600 node scripts/cycles645.mjs "$dest/preview.json" preview
run assembly timeout 3600 node scripts/cycles645.mjs "$dest/assembly.json" assembly "$fixture"
sha256sum -c "$dest/control-assets" >"$dest/control-verified"
cat "$dest/runs"
exit "$failed"
