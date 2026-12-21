#!/bin/sh
# Run inside a fresh Xvfb server. Reuse the same flags as display35.sh.
set -eu
stage=$(realpath "$1")
export HEADED=1 PACED=1 NO_GPU=0
unset SOFTWARE SINGLE SMOKE COMPOSITOR
export CHROME_ARGS='--hide-scrollbars --enable-unsafe-webgpu --enable-features=Vulkan --ignore-gpu-blocklist --use-angle=vulkan --use-vulkan=native'
order="base candidate"
run=virtual
if [ "${REVERSE:-0}" = 1 ]; then
  order="candidate base"
  run=virtual-reverse
fi
for build in $order; do
  (
    cd "$stage/$build"
    export RESULTS="out/$run"
    mkdir "$RESULTS"
    node scripts/gestures3.mjs dist
    python3 -c 'import json, sys; assert json.load(open(sys.argv[1]))["device"]["backend"].startswith("WebGPU")' "$RESULTS/summary.json"
  )
done
