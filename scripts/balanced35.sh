#!/bin/sh
# Run serially after freezing both complete release trees.
set -eu
base=${1:?baseline dist}
candidate=${2:?candidate dist}
dir=${RESULTS:-out/m35}/balanced
mkdir -p "$dir"
export NO_GPU=1
for SEED in 0 1 2; do
    export SEED
    if [ "$SEED" = 1 ]; then set -- candidate base; else set -- base candidate; fi
    for label do
        dist=$candidate
        if [ "$label" = base ]; then dist=$base; fi
        dest=$dir/$label-$SEED
        mkdir "$dest"
        {
            date -u
            uname -srm
            cat /proc/loadavg | cut -d' ' -f1-3
            cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor || :
            nvidia-smi --query-gpu=name,driver_version,pstate,power.draw,display_active --format=csv || :
        } >"$dest/host.txt"
        node scripts/bench2.mjs balanced "$dist" "$dest"
        date -u >>"$dest/host.txt"
    done
    if [ "${SMOKE:-0}" = 1 ]; then break; fi
done
