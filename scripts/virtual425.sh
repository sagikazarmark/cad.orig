#!/bin/sh
# Run inside a fresh Xvfb server. Reuse the same flags as display35.sh.
set -eu
stage=$(realpath "$1")
export HEADED=1 PACED=1 NO_GPU=0
unset SOFTWARE SINGLE SMOKE COMPOSITOR
export CHROME_ARGS='--hide-scrollbars --enable-unsafe-webgpu --enable-features=Vulkan --ignore-gpu-blocklist --use-angle=vulkan --use-vulkan=native'
for build in base candidate; do
  (
    cd "$stage/$build"
    mkdir out/virtual
    RESULTS=out/virtual node scripts/gestures3.mjs dist
    python3 -c 'import json; assert json.load(open("out/virtual/summary.json"))["device"]["backend"].startswith("WebGPU")'
  )
done
