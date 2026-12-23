#!/usr/bin/env bash
# Serial, offline replay against prebuilt, isolated bundles. Keep failed traces.
set -eu
unset QUALIFY TRACE WEBGPU SNAPSHOT CROPS DPR CHROME_ARGS
export QUALIFY_RELOAD=0
failed=0
viewer=$(realpath "$1")
export REVISION=${2:?full source revision}
dest=$(realpath -m "$3")
mkdir -m 700 "$dest"
cd "$viewer"
export BUNDLE
BUNDLE=$(python3 - <<'PY'
import hashlib
from pathlib import Path
bundle=hashlib.sha256()
base=Path("demo/dist/public")
for path in sorted(base.rglob("*")):
    if path.suffix in (".html",".js",".wasm",".css"):
        bundle.update(str(path.relative_to(base)).encode())
        bundle.update(path.read_bytes())
print(bundle.hexdigest())
PY
)
printf '%s %s\n' "$REVISION" "$BUNDLE" >"$dest/identity"
record() {
    local name=$1
    shift
    local status=0
    date -u +"%FT%TZ $name start" >>"$dest/runs"
    "$@" >"$dest/$name.out" 2>"$dest/$name.err" || status=$?
    if (( status != 0 )); then failed=1; fi
    date -u +"%FT%TZ $name $status" >>"$dest/runs"
    printf '%s exit %s\n' "$name" "$status"
}
trace() {
    local name=$1
    export QUALIFY=$2 FORCE_GC=$3 TRACE="$dest/$name.jsonl"
    record "$name" timeout "$4" node tests/browser.mjs
    record "$name-check" python3 tests/trace.py "$TRACE"
    if test -f "$TRACE"; then sha256sum "$TRACE" >>"$dest/traces"; fi
}
sha256sum demo/dist/public/index.html demo/dist/public/assets/* >"$dest/assets"
sha256sum demo/target/three-d/public/index.html demo/target/three-d/public/assets/* \
    "$CARGO_TARGET_DIR"/release/examples/{scale,occlusion} tests/{measure,qualification,browser}.mjs tests/trace.py >>"$dest/assets"
for n in 1 2 3; do
    record "scale$n" timeout 120 "$CARGO_TARGET_DIR/release/examples/scale"
    record "occlusion$n" timeout 60 "$CARGO_TARGET_DIR/release/examples/occlusion"
done
record wgpu timeout 180 node tests/browser.mjs demo/dist/public wgpu measure
record reference timeout 180 node tests/browser.mjs demo/target/three-d/public three-d measure
trace smoke smoke 1 140
trace motion motion 1 310
trace stress stress 1 2410
trace natural stress 0 2410
trace hour hour 1 3910
sha256sum -c "$dest/assets"
cat "$dest/runs"
exit "$failed"
