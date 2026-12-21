#!/bin/sh
set -eu
dest=${RESULTS:-out/m35}/display
mkdir -p "$dest"
dist=${1:-dist}
export PACED=1
case "${DISPLAY_MODE:-physical}" in
    physical)
        if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then echo "Requires a display session" >&2; exit 2; fi
        : "${REFRESH_HZ:?set REFRESH_HZ to the confirmed physical refresh rate}"
        export HEADED=1
        unset SOFTWARE
        ;;
    virtual) export HEADED=1; unset SOFTWARE ;;
    software) export SOFTWARE=1; unset HEADED ;;
    headless) unset HEADED SOFTWARE ;;
    *) exit 2 ;;
esac
label=${DISPLAY_MODE:-physical}
{
    date -u
    uname -srm
    echo "mode=$label session=${XDG_SESSION_TYPE:-unknown} wayland=${WAYLAND_DISPLAY:+yes} refresh=${REFRESH_HZ:-unverified}"
    if command -v xrandr >/dev/null; then xrandr --current | grep -E '\*' || :; fi
    nvidia-smi --query-gpu=name,driver_version,pstate,display_active,power.draw --format=csv || :
    cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor || :
} >"$dest/$label.txt" 2>&1
default_flags='--hide-scrollbars --enable-unsafe-webgpu --enable-features=Vulkan --ignore-gpu-blocklist --use-angle=vulkan --use-vulkan=native'
for backend in ${BACKENDS:-gpu gl}; do
    export NO_GPU=0 CHROME_ARGS="${GPU_ARGS-$default_flags}"
    if [ "$label" = software ]; then export CHROME_ARGS=""; fi
    if [ "$backend" = gl ]; then export NO_GPU=1 CHROME_ARGS="${GL_ARGS:-}"; fi
    for SINGLE in 0 1; do
        export SINGLE
        dir=$dest/$label-$backend-$SINGLE
        mkdir "$dir"
        RESULTS="$dir" node scripts/gestures3.mjs "$dist"
        python3 - "$dir/summary.json" "$backend" "$label" <<'PY'
import json, sys
device = json.load(open(sys.argv[1]))["device"]
assert device["backend"].startswith({"gpu": "WebGPU", "gl": "WebGL2"}[sys.argv[2]]), device
if sys.argv[3] == "physical":
    assert not any(name in str(device["adapter"]).lower() for name in ("swiftshader","llvmpipe","softpipe")), device
PY
    done
    if [ "${TRACE:-1}" = 1 ]; then
        mkdir "$dest/$label-$backend-trace"
        SINGLE=0 SMOKE=1 COMPOSITOR=1 RESULTS="$dest/$label-$backend-trace" node scripts/gestures3.mjs "$dist"
    fi
done
